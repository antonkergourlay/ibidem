//! Vector store of a mailbox: `indexes/<mailbox_id>/vectors.bin`, deleted with the index.
//!
//! - Header of [`HEADER_BYTES`]: magic `MBXVEC01`, `u32` LE JSON length, the JSON
//!   [`StoreHeader`], zero padded.
//! - Records from offset [`HEADER_BYTES`], fixed size `24 + dim`, little endian, append-only:
//!   `id: u64`, `fingerprint: u64` (of the recipe text), `scale: f32`, `flags: u32` (bit 0 =
//!   empty text, never matches), `vector: [i8; dim]`. The last record of an id wins. A trailing
//!   partial record (crash) is ignored and cut by the next writer.
//!
//! A header naming another model, dimension, dtype or recipe means "no vectors" (the job
//! rebuilds the file). Reads stream the file through a bounded buffer.

use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{MODEL_ID, RECIPE_VERSION};
use crate::error::{AppError, Result};

pub const STORE_FILE: &str = "vectors.bin";
pub const HEADER_BYTES: usize = 4096;
const MAGIC: &[u8; 8] = b"MBXVEC01";
pub const FORMAT: u32 = 1;
/// Bytes read at once when scanning the records.
const READ_CHUNK: usize = 8 * 1024 * 1024;
/// Flag of a record whose recipe text gives no token.
pub const FLAG_EMPTY: u32 = 1;

/// Path of the store of the index directory `index_dir`.
pub fn store_path(index_dir: &Path) -> PathBuf {
    index_dir.join(STORE_FILE)
}

/// JSON header of the store.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoreHeader {
    pub format: u32,
    pub model_id: String,
    pub dim: usize,
    pub dtype: String,
    pub recipe: u32,
    /// Generation of the index the records were checked against (hex of
    /// `MailboxIndex::generation`).
    pub index_generation: String,
    /// Messages of that generation with a valid record, when the last job ended.
    #[serde(default)]
    pub done: u64,
    /// Stored documents of that generation that could not be read or embedded, when the last job
    /// ended.
    #[serde(default)]
    pub failed: u64,
    /// The last job walked every message of that generation (`done + failed` covers the index):
    /// no new job runs before the generation changes.
    #[serde(default)]
    pub complete: bool,
}

impl StoreHeader {
    pub fn new(dim: usize, generation: u64) -> Self {
        StoreHeader {
            format: FORMAT,
            model_id: MODEL_ID.to_string(),
            dim,
            dtype: "i8".to_string(),
            recipe: RECIPE_VERSION,
            index_generation: generation_hex(generation),
            done: 0,
            failed: 0,
            complete: false,
        }
    }

    /// Same model, dimension, dtype, recipe and format as the running app.
    pub fn compatible(&self, dim: usize) -> bool {
        self.format == FORMAT
            && self.model_id == MODEL_ID
            && self.dim == dim
            && self.dtype == "i8"
            && self.recipe == RECIPE_VERSION
    }
}

pub fn generation_hex(generation: u64) -> String {
    format!("{generation:016x}")
}

fn record_len(dim: usize) -> usize {
    24 + dim
}

/// One record of the store.
#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    pub id: u64,
    pub fingerprint: u64,
    pub scale: f32,
    pub flags: u32,
    pub vector: Vec<i8>,
}

impl Record {
    fn encode(&self, dim: usize, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.id.to_le_bytes());
        out.extend_from_slice(&self.fingerprint.to_le_bytes());
        out.extend_from_slice(&self.scale.to_le_bytes());
        out.extend_from_slice(&self.flags.to_le_bytes());
        for i in 0..dim {
            out.push(self.vector.get(i).copied().unwrap_or(0) as u8);
        }
    }
}

/// A record as seen by a scan (the vector borrowed from the read buffer).
#[derive(Debug, Clone, Copy)]
pub struct RecordRef<'a> {
    pub id: u64,
    pub fingerprint: u64,
    pub scale: f32,
    pub flags: u32,
    /// `i8` values stored as bytes.
    pub vector: &'a [u8],
}

impl RecordRef<'_> {
    pub fn is_empty_text(&self) -> bool {
        self.flags & FLAG_EMPTY != 0
    }

    /// Dot product with a unit query vector.
    pub fn dot(&self, query: &[f32]) -> f32 {
        let mut sum = 0f32;
        for (q, v) in query.iter().zip(self.vector) {
            sum += q * f32::from(*v as i8);
        }
        sum * self.scale
    }

    pub fn to_record(&self) -> Record {
        Record {
            id: self.id,
            fingerprint: self.fingerprint,
            scale: self.scale,
            flags: self.flags,
            vector: self.vector.iter().map(|b| *b as i8).collect(),
        }
    }
}

fn parse_record(bytes: &[u8]) -> Option<RecordRef<'_>> {
    let u64_at = |at: usize| -> Option<u64> {
        Some(u64::from_le_bytes(bytes.get(at..at + 8)?.try_into().ok()?))
    };
    let u32_at = |at: usize| -> Option<[u8; 4]> { bytes.get(at..at + 4)?.try_into().ok() };
    Some(RecordRef {
        id: u64_at(0)?,
        fingerprint: u64_at(8)?,
        scale: f32::from_le_bytes(u32_at(16)?),
        flags: u32::from_le_bytes(u32_at(20)?),
        vector: bytes.get(24..)?,
    })
}

fn read_header_from(file: &mut File) -> Option<StoreHeader> {
    let mut head = vec![0u8; HEADER_BYTES];
    file.seek(SeekFrom::Start(0)).ok()?;
    file.read_exact(&mut head).ok()?;
    if &head[..8] != MAGIC {
        return None;
    }
    let len = u32::from_le_bytes(head[8..12].try_into().ok()?) as usize;
    let json = head.get(12..12 + len)?;
    serde_json::from_slice(json).ok()
}

/// Header of the store at `path`, `None` when missing or unreadable.
pub fn read_header(path: &Path) -> Option<StoreHeader> {
    let mut file = File::open(path).ok()?;
    read_header_from(&mut file)
}

fn header_bytes(header: &StoreHeader) -> Result<Vec<u8>> {
    let json = serde_json::to_vec(header)?;
    if 12 + json.len() > HEADER_BYTES {
        return Err(AppError::Other("vector store header too long".into()));
    }
    let mut out = Vec::with_capacity(HEADER_BYTES);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&(json.len() as u32).to_le_bytes());
    out.extend_from_slice(&json);
    out.resize(HEADER_BYTES, 0);
    Ok(out)
}

/// Calls `f` for every complete record of the store at `path`, in file order (a later record of
/// an id supersedes the earlier ones). Returns the header, or `None` (and calls nothing) when the
/// store is missing or incompatible with `dim`.
pub fn scan(path: &Path, dim: usize, f: impl FnMut(RecordRef<'_>)) -> Result<Option<StoreHeader>> {
    scan_if(path, dim, |_| true, f)
}

/// [`scan`] of the records checked against the index generation `generation` only: a store
/// whose header names another generation (a reindex not yet walked by the embedding job: its ids
/// may point to other messages) gives `None` and calls nothing. The readers of the vectors
/// (meaning search, similar messages, in the app, the MCP server and the command line) use this.
pub fn scan_current(
    path: &Path,
    dim: usize,
    generation: u64,
    f: impl FnMut(RecordRef<'_>),
) -> Result<Option<StoreHeader>> {
    let expected = generation_hex(generation);
    scan_if(path, dim, |h| h.index_generation == expected, f)
}

fn scan_if(
    path: &Path,
    dim: usize,
    accept: impl Fn(&StoreHeader) -> bool,
    mut f: impl FnMut(RecordRef<'_>),
) -> Result<Option<StoreHeader>> {
    let mut file = match File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    let Some(header) = read_header_from(&mut file).filter(|h| h.compatible(dim) && accept(h))
    else {
        return Ok(None);
    };
    let len = record_len(dim);
    let per_chunk = (READ_CHUNK / len).max(1);
    let mut buf = vec![0u8; per_chunk * len];
    loop {
        let mut filled = 0;
        while filled < buf.len() {
            match file.read(&mut buf[filled..]) {
                Ok(0) => break,
                Ok(n) => filled += n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e.into()),
            }
        }
        let whole = filled / len * len;
        for chunk in buf[..whole].chunks_exact(len) {
            if let Some(record) = parse_record(chunk) {
                f(record);
            }
        }
        if filled < buf.len() {
            break;
        }
    }
    Ok(Some(header))
}

/// Latest `(fingerprint, flags)` of every id of a store.
pub type LatestRecords = HashMap<u64, (u64, u32)>;

/// Latest record of every id, and the number of records read (superseded ones included).
pub fn latest(path: &Path, dim: usize) -> Result<Option<(StoreHeader, LatestRecords, u64)>> {
    let mut map = HashMap::new();
    let mut count = 0u64;
    let header = scan(path, dim, |r| {
        count += 1;
        map.insert(r.id, (r.fingerprint, r.flags));
    })?;
    Ok(header.map(|h| (h, map, count)))
}

/// Writer of a store (the embedding job only; the MCP server and the command line never write).
pub struct StoreWriter {
    path: PathBuf,
    file: File,
    dim: usize,
    header: StoreHeader,
}

impl StoreWriter {
    /// Opens the store for appending. A missing, unreadable or incompatible file is replaced by
    /// an empty store with `header`; a trailing partial record is cut. The header of an existing
    /// compatible store is kept until [`StoreWriter::finish`].
    pub fn open(path: &Path, dim: usize, generation: u64) -> Result<StoreWriter> {
        let existing = OpenOptions::new().read(true).write(true).open(path);
        if let Ok(mut file) = existing
            && let Some(header) = read_header_from(&mut file).filter(|h| h.compatible(dim))
        {
            let size = file.metadata()?.len();
            let len = record_len(dim) as u64;
            let records = size.saturating_sub(HEADER_BYTES as u64) / len;
            let end = HEADER_BYTES as u64 + records * len;
            if end != size {
                file.set_len(end)?;
            }
            file.seek(SeekFrom::End(0))?;
            return Ok(StoreWriter {
                path: path.to_path_buf(),
                file,
                dim,
                header,
            });
        }
        let header = StoreHeader::new(dim, generation);
        let mut file = File::create(path)?;
        file.write_all(&header_bytes(&header)?)?;
        file.sync_data()?;
        Ok(StoreWriter {
            path: path.to_path_buf(),
            file,
            dim,
            header,
        })
    }

    pub fn header(&self) -> &StoreHeader {
        &self.header
    }

    /// Appends `records` and flushes them to disk.
    pub fn append(&mut self, records: &[Record]) -> Result<()> {
        if records.is_empty() {
            return Ok(());
        }
        let mut bytes = Vec::with_capacity(records.len() * record_len(self.dim));
        for r in records {
            r.encode(self.dim, &mut bytes);
        }
        self.file.write_all(&bytes)?;
        self.file.sync_data()?;
        Ok(())
    }

    /// Rewrites the header with the state reached by a job that checked every record against
    /// `generation`: from now on the readers trust the records.
    pub fn finish(
        &mut self,
        generation: u64,
        done: u64,
        failed: u64,
        complete: bool,
    ) -> Result<()> {
        self.header.index_generation = generation_hex(generation);
        self.header.done = done;
        self.header.failed = failed;
        self.header.complete = complete;
        self.write_header()
    }

    /// Records the progress of an interrupted job (cancelled or failed) without changing the
    /// generation of the header: records not walked yet were not checked against a newer
    /// generation, so the readers must not trust them for it.
    pub fn record_progress(&mut self, done: u64, failed: u64) -> Result<()> {
        self.header.done = done;
        self.header.failed = failed;
        self.header.complete = false;
        self.write_header()
    }

    fn write_header(&mut self) -> Result<()> {
        self.file.seek(SeekFrom::Start(0))?;
        self.file.write_all(&header_bytes(&self.header)?)?;
        self.file.seek(SeekFrom::End(0))?;
        self.file.sync_data()?;
        Ok(())
    }

    /// Rewrites the store through a temporary file and a rename, keeping only the latest record
    /// of the ids for which `keep` is true (two streaming passes: memory in the number of ids,
    /// not of vectors). Returns the new writer; on failure the store is left as it was and the
    /// writer is lost (reopen it).
    pub fn compact(self, keep: impl Fn(u64) -> bool) -> Result<StoreWriter> {
        let StoreWriter {
            path,
            file,
            dim,
            header,
        } = self;
        // Closed before the rename (Windows refuses to replace an open file).
        drop(file);
        let mut last: HashMap<u64, u64> = HashMap::new();
        let mut ordinal = 0u64;
        scan(&path, dim, |r| {
            last.insert(r.id, ordinal);
            ordinal += 1;
        })?;
        let mut tmp_name = path.as_os_str().to_owned();
        tmp_name.push(".tmp");
        let tmp = PathBuf::from(tmp_name);
        let written = (|| -> Result<()> {
            let mut out = std::io::BufWriter::new(File::create(&tmp)?);
            out.write_all(&header_bytes(&header)?)?;
            let mut bytes = Vec::with_capacity(record_len(dim));
            let mut failure: Option<std::io::Error> = None;
            let mut ordinal = 0u64;
            scan(&path, dim, |r| {
                let latest = last.get(&r.id) == Some(&ordinal);
                ordinal += 1;
                if failure.is_some() || !latest || !keep(r.id) {
                    return;
                }
                bytes.clear();
                r.to_record().encode(dim, &mut bytes);
                if let Err(e) = out.write_all(&bytes) {
                    failure = Some(e);
                }
            })?;
            if let Some(e) = failure {
                return Err(e.into());
            }
            let file = out.into_inner().map_err(|e| e.into_error())?;
            file.sync_all()?;
            Ok(())
        })();
        if let Err(e) = written {
            let _ = std::fs::remove_file(&tmp);
            return Err(e);
        }
        if let Err(e) = std::fs::rename(&tmp, &path) {
            let _ = std::fs::remove_file(&tmp);
            return Err(e.into());
        }
        let mut file = OpenOptions::new().read(true).write(true).open(&path)?;
        file.seek(SeekFrom::End(0))?;
        Ok(StoreWriter {
            path,
            file,
            dim,
            header,
        })
    }
}

/// Moves the store of `from_dir` into `to_dir` (reindex swap); nothing when there is none.
pub fn carry_over(from_dir: &Path, to_dir: &Path) {
    let from = store_path(from_dir);
    if !from.is_file() {
        return;
    }
    if let Err(e) = std::fs::rename(&from, store_path(to_dir)) {
        log::warn!("cannot keep the vectors of {}: {e}", from_dir.display());
    }
}

/// Deletes the store of `index_dir`, if any.
pub fn remove(index_dir: &Path) {
    let path = store_path(index_dir);
    if let Err(e) = std::fs::remove_file(&path)
        && e.kind() != std::io::ErrorKind::NotFound
    {
        log::warn!("cannot delete {}: {e}", path.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(id: u64, fingerprint: u64, v: i8) -> Record {
        Record {
            id,
            fingerprint,
            scale: 0.5,
            flags: 0,
            vector: vec![v; 4],
        }
    }

    fn all(path: &Path) -> Vec<(u64, u64, i8)> {
        let mut out = Vec::new();
        scan(path, 4, |r| {
            out.push((r.id, r.fingerprint, r.vector[0] as i8))
        })
        .expect("scan");
        out
    }

    #[test]
    fn records_are_written_and_read_back() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = store_path(dir.path());
        let mut writer = StoreWriter::open(&path, 4, 7).expect("open");
        writer
            .append(&[record(1, 10, 1), record(2, 20, -2)])
            .expect("append");
        writer.finish(7, 2, 0, true).expect("finish");
        drop(writer);
        assert_eq!(all(&path), vec![(1, 10, 1), (2, 20, -2)]);
        let header = read_header(&path).expect("header");
        assert_eq!(header.index_generation, generation_hex(7));
        assert_eq!((header.done, header.complete), (2, true));
        assert_eq!(
            std::fs::metadata(&path).expect("meta").len(),
            (HEADER_BYTES + 2 * 28) as u64
        );
        let mut dot = 0.0;
        scan(&path, 4, |r| {
            if r.id == 2 {
                dot = r.dot(&[0.5, 0.5, 0.5, 0.5]);
            }
        })
        .expect("scan");
        assert!((dot + 2.0).abs() < 1e-6);
    }

    #[test]
    fn readers_trust_only_the_records_of_the_current_generation() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = store_path(dir.path());
        let mut writer = StoreWriter::open(&path, 4, 7).expect("open");
        writer.append(&[record(1, 10, 1)]).expect("append");
        writer.finish(7, 1, 0, true).expect("finish");
        let mut seen = 0;
        assert!(
            scan_current(&path, 4, 7, |_| seen += 1)
                .expect("scan")
                .is_some()
        );
        assert_eq!(seen, 1);
        // Another generation: no records at all.
        assert!(
            scan_current(&path, 4, 8, |_| seen += 1)
                .expect("scan")
                .is_none()
        );
        assert_eq!(seen, 1);
        // An interrupted job records its progress under the generation it started from.
        writer.record_progress(3, 2).expect("progress");
        drop(writer);
        let header = read_header(&path).expect("header");
        assert_eq!(header.index_generation, generation_hex(7));
        assert_eq!((header.done, header.failed, header.complete), (3, 2, false));
    }

    #[test]
    fn a_partial_trailing_record_is_ignored_then_cut() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = store_path(dir.path());
        let mut writer = StoreWriter::open(&path, 4, 1).expect("open");
        writer.append(&[record(1, 10, 1)]).expect("append");
        drop(writer);
        let mut file = OpenOptions::new().append(true).open(&path).expect("open");
        file.write_all(&[9u8; 13]).expect("garbage");
        drop(file);
        assert_eq!(all(&path), vec![(1, 10, 1)]);
        let mut writer = StoreWriter::open(&path, 4, 1).expect("reopen");
        writer.append(&[record(2, 20, 2)]).expect("append");
        drop(writer);
        assert_eq!(all(&path), vec![(1, 10, 1), (2, 20, 2)]);
    }

    #[test]
    fn later_records_supersede_and_compaction_keeps_the_latest() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = store_path(dir.path());
        let mut writer = StoreWriter::open(&path, 4, 1).expect("open");
        writer
            .append(&[
                record(1, 10, 1),
                record(2, 20, 2),
                record(1, 11, 3),
                record(5, 50, 5),
            ])
            .expect("append");
        let (_, map, count) = latest(&path, 4).expect("latest").expect("store");
        assert_eq!(count, 4);
        assert_eq!(map[&1], (11, 0));
        let writer = writer.compact(|id| id != 5).expect("compact");
        drop(writer);
        // The latest record of each kept id, in file order.
        assert_eq!(all(&path), vec![(2, 20, 2), (1, 11, 3)]);
    }

    #[test]
    fn an_incompatible_header_means_no_vectors_and_is_replaced() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = store_path(dir.path());
        let mut writer = StoreWriter::open(&path, 4, 1).expect("open");
        writer.append(&[record(1, 10, 1)]).expect("append");
        drop(writer);
        // Another dimension: no vectors.
        assert!(scan(&path, 8, |_| {}).expect("scan").is_none());
        let mut header = read_header(&path).expect("header");
        header.model_id = "other".into();
        let mut file = OpenOptions::new().write(true).open(&path).expect("open");
        file.write_all(&header_bytes(&header).expect("bytes"))
            .expect("write");
        drop(file);
        assert!(scan(&path, 4, |_| {}).expect("scan").is_none());
        let writer = StoreWriter::open(&path, 4, 3).expect("replace");
        assert_eq!(writer.header().model_id, MODEL_ID);
        drop(writer);
        assert!(all(&path).is_empty());
        // Garbage file.
        std::fs::write(&path, b"garbage").expect("write");
        assert!(read_header(&path).is_none());
        assert!(scan(&path, 4, |_| {}).expect("scan").is_none());
        assert!(
            scan(&dir.path().join("missing"), 4, |_| {})
                .expect("scan")
                .is_none()
        );
    }

    #[test]
    fn the_store_moves_with_a_reindex_and_is_removed_with_the_index() {
        let dir = tempfile::tempdir().expect("tempdir");
        let old = dir.path().join("old");
        let new = dir.path().join("new");
        std::fs::create_dir_all(&old).expect("mkdir");
        std::fs::create_dir_all(&new).expect("mkdir");
        StoreWriter::open(&store_path(&old), 4, 1).expect("open");
        carry_over(&old, &new);
        assert!(!store_path(&old).exists());
        assert!(store_path(&new).is_file());
        carry_over(&old, &new);
        remove(&new);
        assert!(!store_path(&new).exists());
        remove(&new);
    }
}
