//! Zip archives (Gmail Takeout) and gzip files (v0.8).
//!
//! Contract:
//! - [`list_archive`]: the mailbox entries of a `.zip` file (names ending in `.mbox` / `.mbx`,
//!   `.mbox.gz` / `.mbx.gz`, any case, or an Apple Mail bundle `X.mbox/mbox`), read from the
//!   central directory only, sorted by name; directories, `__MACOSX/` entries and `._` files are
//!   skipped. Not a zip, truncated or damaged → `archive_unreadable`; no mailbox entry →
//!   `archive_has_no_mailbox`.
//! - [`resolve_entry`]: the entry opened by `open_mailbox(path, entry)` (`archive_entry_required`
//!   without `entry` when there are several, `archive_entry_not_found`, `archive_unreadable` for
//!   an encrypted entry or a compression method other than stored or deflate).
//! - At most [`MAX_ARCHIVE_MAILBOXES`] mailbox entries per archive (`list_archive`) and per
//!   `open_archives` call (sources after grouping): `too_many_archive_mailboxes` above.
//! - Names ([`entry_display_name`], [`single_entry_name`]) and split exports ([`split_part`],
//!   [`plan_sources`]): an entry of a Google Takeout archive (an archive named `takeout-…`, or
//!   an entry under a `Takeout/` folder) whose name without extension ends in `-` and exactly
//!   three digits (`-001` to `-999`) is a part of a split export; two or more parts with the
//!   same folder and base name, opened together, form one source named after the base, parts in
//!   ascending number order.
//! - Extraction ([`extract_parts`], [`extract_gzip`]): streamed in [`CHUNK`] bytes (never a whole
//!   entry in memory; zip64 supported), cancellable after every chunk, disk space checked by a
//!   [`DiskGuard`]. A read error in the middle of an entry keeps what was written and counts one
//!   error, and so does an `mbox` entry whose data goes past the uncompressed size declared by
//!   the archive (extraction of that entry stops at the declared size); an archive or entry that cannot be opened, a write failure, a full disk or a
//!   cancellation fail the extraction and remove the partial file. Parts are joined by plain
//!   concatenation, with a line break added only when a part does not end with one and the next
//!   starts with a `From ` line.

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{BufRead, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use zip::CompressionMethod;
use zip::ZipArchive;
use zip::result::ZipError;

use super::disk::DiskGuard;
use super::{SourceSignature, io_error, mtime_secs, unsupported_file};
use crate::error::{AppError, Result};
use crate::messages::ErrorCode;

/// Bytes copied between two cancellation checks.
pub const CHUNK: usize = 256 * 1024;
const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);
const GZIP_MAGIC: [u8; 2] = [0x1f, 0x8b];
/// Number of digits of a split part suffix (`-001`).
const PART_DIGITS: usize = 3;
/// Most mailbox entries of one archive, and most sources of one `open_archives` call.
pub const MAX_ARCHIVE_MAILBOXES: usize = 500;

/// Kind of a mailbox entry of an archive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArchiveEntryKind {
    Mbox,
    GzipMbox,
}

/// A mailbox entry of an archive (`list_archive`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArchiveEntry {
    /// Full name inside the archive, as stored (`/` separators).
    pub name: String,
    /// Uncompressed size of the entry, bytes (for a `gzip_mbox`, the size of the `.gz` data).
    pub size: u64,
    pub kind: ArchiveEntryKind,
}

/// Answer of `list_archive`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ArchiveListing {
    pub entries: Vec<ArchiveEntry>,
}

/// One entry of an archive, part of an `archive_zip` mailbox.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ArchivePart {
    /// Path of the `.zip` file.
    pub path: String,
    /// Name of the entry inside it; empty when `path` is itself an mbox file (`join_archives`).
    pub entry: String,
}

/// Source of an `archive_zip` mailbox (`MailboxMeta.archive`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArchiveSource {
    /// Display name of the mailbox.
    pub name: String,
    /// Entries joined in this order (one, or the parts of a split export).
    pub parts: Vec<ArchivePart>,
}

/// Result of an extraction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ExtractOutcome {
    /// Bytes written.
    pub bytes: u64,
    /// Entries cut by a read error (damaged data, CRC mismatch).
    pub errors: u64,
}

/// Is `path` named like a zip archive (`.zip`, any case)?
pub fn is_zip_name(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("zip"))
}

/// Is `path` named like a gzip mbox (`.mbox.gz`, `.mbx.gz`, or `.gz` without an inner
/// extension)? `None` when it is not a `.gz` name at all.
pub fn gzip_name_kind(path: &Path) -> Option<bool> {
    if !path.extension()?.eq_ignore_ascii_case("gz") {
        return None;
    }
    let inner = Path::new(path.file_stem()?);
    Some(match inner.extension() {
        None => true,
        Some(ext) => ext.eq_ignore_ascii_case("mbox") || ext.eq_ignore_ascii_case("mbx"),
    })
}

/// Kind of the entry `name` when it is a mailbox entry (see the module contract).
pub fn entry_kind(name: &str) -> Option<ArchiveEntryKind> {
    if name.ends_with('/') || name.starts_with("__MACOSX/") || name.contains("/__MACOSX/") {
        return None;
    }
    let file = name.rsplit('/').next().unwrap_or(name);
    if file.starts_with("._") {
        return None;
    }
    let lower = file.to_lowercase();
    if lower.ends_with(".mbox.gz") || lower.ends_with(".mbx.gz") {
        Some(ArchiveEntryKind::GzipMbox)
    } else if lower.ends_with(".mbox")
        || lower.ends_with(".mbx")
        || (file == "mbox" && bundle_name(name).is_some())
    {
        Some(ArchiveEntryKind::Mbox)
    } else {
        None
    }
}

/// `X` for an Apple Mail bundle entry `…/X.mbox/mbox`.
fn bundle_name(name: &str) -> Option<&str> {
    let mut components = name.rsplit('/');
    let file = components.next()?;
    if file != "mbox" {
        return None;
    }
    let folder = components.next()?;
    let len = folder.len();
    if len > 5 && folder.get(len - 5..)?.eq_ignore_ascii_case(".mbox") {
        folder.get(..len - 5)
    } else {
        None
    }
}

/// Entry file name without its folders and its mailbox extension (`.mbox`, `.mbx`, `.mbox.gz`,
/// `.mbx.gz`); the bundle name for `X.mbox/mbox`.
pub fn entry_display_name(name: &str) -> String {
    if let Some(bundle) = bundle_name(name) {
        return bundle.to_string();
    }
    let file = name.rsplit('/').next().unwrap_or(name);
    let lower = file.to_lowercase();
    for ext in [".mbox.gz", ".mbx.gz", ".mbox", ".mbx"] {
        if lower.ends_with(ext) {
            return file
                .get(..file.len() - ext.len())
                .unwrap_or(file)
                .to_string();
        }
    }
    file.to_string()
}

/// Name of a mailbox made of the single entry `entry` of the archive `archive`, which holds
/// `entries` mailbox entries.
pub fn single_entry_name(archive: &Path, entry: &str, entries: usize) -> String {
    let name = entry_display_name(entry);
    if entries > 1 {
        let stem = archive
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        format!("{stem}: {name}")
    } else {
        name
    }
}

/// Split part of the entry `name` of the archive `archive`: `(group key, base name, part
/// number)` when the archive is a Google Takeout archive (named `takeout-…`, or the entry sits
/// under a `Takeout/` folder) and the entry name without extension ends in `-` and exactly three
/// digits; the key is the folder plus the base name.
pub fn split_part(archive: &Path, name: &str) -> Option<(String, String, u32)> {
    if bundle_name(name).is_some() || !is_takeout(archive, name) {
        return None;
    }
    let stem = entry_display_name(name);
    let (base, digits) = stem.rsplit_once('-')?;
    if base.is_empty() || digits.len() != PART_DIGITS || !digits.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let part = digits.parse().ok()?;
    let folder = name.rsplit_once('/').map_or("", |(folder, _)| folder);
    Some((format!("{folder}/{base}"), base.to_string(), part))
}

/// Is the entry `name` of `archive` part of a Google Takeout export (archive named
/// `takeout-…`, or entry under a `Takeout/` folder, any case)?
fn is_takeout(archive: &Path, name: &str) -> bool {
    let archive_named = archive
        .file_name()
        .and_then(|n| n.to_str())
        .and_then(|n| n.get(..8))
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("takeout-"));
    archive_named
        || name
            .split('/')
            .rev()
            .skip(1)
            .any(|folder| folder.eq_ignore_ascii_case("takeout"))
}

/// Warning part number of a source made of a single split part, `None` otherwise.
pub fn lone_split_part(source: &ArchiveSource) -> Option<u32> {
    match source.parts.as_slice() {
        [single] => split_part(Path::new(&single.path), &single.entry).map(|(_, _, part)| part),
        _ => None,
    }
}

/// `too_many_archive_mailboxes` error.
fn too_many_mailboxes() -> AppError {
    AppError::coded(
        ErrorCode::TooManyArchiveMailboxes,
        [("max", MAX_ARCHIVE_MAILBOXES.to_string())],
    )
}

/// Checks the number of sources of one `open_archives` call.
pub fn check_source_count(count: usize) -> Result<()> {
    if count > MAX_ARCHIVE_MAILBOXES {
        Err(too_many_mailboxes())
    } else {
        Ok(())
    }
}

/// ONE source out of the entries of several mailboxes: archives in the order of their paths, the
/// parts of a split export kept in their own order. The same entries always give the same source,
/// whatever the order they come in.
pub fn join_sources(name: &str, parts: &[ArchivePart]) -> ArchiveSource {
    let mut archives: std::collections::BTreeMap<&str, std::collections::BTreeSet<&str>> =
        Default::default();
    for part in parts {
        archives.entry(&part.path).or_default().insert(&part.entry);
    }
    let listings: Vec<(PathBuf, ArchiveListing)> = archives
        .into_iter()
        .map(|(path, entries)| {
            let entries = entries
                .into_iter()
                .map(|entry| ArchiveEntry {
                    name: entry.to_string(),
                    size: 0,
                    kind: entry_kind(entry).unwrap_or(ArchiveEntryKind::Mbox),
                })
                .collect();
            (PathBuf::from(path), ArchiveListing { entries })
        })
        .collect();
    ArchiveSource {
        name: name.to_string(),
        parts: plan_sources(&listings)
            .into_iter()
            .flat_map(|source| source.parts)
            .collect(),
    }
}

/// `next` continues the split mailbox of `previous`: a message may go on from one to the other.
fn continues(previous: &ArchivePart, next: &ArchivePart) -> bool {
    let key = |p: &ArchivePart| split_part(Path::new(&p.path), &p.entry).map(|(key, _, _)| key);
    key(previous).is_some_and(|k| key(next) == Some(k))
}

type Zip = ZipArchive<BufReader<File>>;

fn unreadable(path: &Path, e: impl std::fmt::Display) -> AppError {
    log::warn!("{}: {e}", path.display());
    AppError::coded(ErrorCode::ArchiveUnreadable, [])
}

/// Opens the archive `path` (its central directory).
fn open_zip(path: &Path) -> Result<Zip> {
    let file = File::open(path).map_err(|e| io_error(path, e))?;
    ZipArchive::new(BufReader::new(file)).map_err(|e| match e {
        ZipError::Io(io) if io.kind() != std::io::ErrorKind::UnexpectedEof => io_error(path, io),
        other => unreadable(path, other),
    })
}

/// Mailbox entries of the `.zip` file `path` (see the module contract).
pub fn list_archive(path: &Path) -> Result<ArchiveListing> {
    let meta = std::fs::metadata(path).map_err(|e| io_error(path, e))?;
    if !meta.is_file() || !is_zip_name(path) {
        return Err(unsupported_file(path.extension().unwrap_or_default()));
    }
    let mut zip = open_zip(path)?;
    let mut entries = Vec::new();
    for index in 0..zip.len() {
        // zip 9 returns an error for a name it cannot decode: such an entry is skipped.
        let Some(name) = zip
            .name_for_index(index)
            .and_then(|n| n.ok())
            .map(|n| n.into_owned())
        else {
            continue;
        };
        let Some(kind) = entry_kind(&name) else {
            continue;
        };
        let file = zip.by_index_raw(index).map_err(|e| unreadable(path, e))?;
        if file.is_dir() {
            continue;
        }
        entries.push(ArchiveEntry {
            name,
            size: file.size(),
            kind,
        });
        if entries.len() > MAX_ARCHIVE_MAILBOXES {
            return Err(too_many_mailboxes());
        }
    }
    if entries.is_empty() {
        return Err(AppError::coded(ErrorCode::ArchiveHasNoMailbox, []));
    }
    entries.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(ArchiveListing { entries })
}

/// The entry of `listing` opened by `open_mailbox(path, entry)` (see the module contract).
pub fn resolve_entry<'a>(
    listing: &'a ArchiveListing,
    entry: Option<&str>,
) -> Result<&'a ArchiveEntry> {
    match (entry, listing.entries.as_slice()) {
        (Some(name), entries) => entries.iter().find(|e| e.name == name).ok_or_else(|| {
            AppError::coded(
                ErrorCode::ArchiveEntryNotFound,
                [("entry", name.to_string())],
            )
        }),
        (None, [single]) => Ok(single),
        (None, entries) => Err(AppError::coded(
            ErrorCode::ArchiveEntryRequired,
            [("count", entries.len().to_string())],
        )),
    }
}

/// Checks that the entries of `parts` can be extracted (present, not encrypted, stored or
/// deflate) and returns their total uncompressed size.
pub fn check_parts(parts: &[ArchivePart]) -> Result<u64> {
    let mut total = 0u64;
    let mut current: Option<(PathBuf, Zip)> = None;
    for part in parts {
        let path = PathBuf::from(&part.path);
        if part.entry.is_empty() {
            let meta = std::fs::metadata(&path).map_err(|e| io_error(&path, e))?;
            total = total.saturating_add(meta.len());
            continue;
        }
        if current.as_ref().is_none_or(|(p, _)| *p != path) {
            current = Some((path.clone(), open_zip(&path)?));
        }
        let Some((_, zip)) = current.as_mut() else {
            continue;
        };
        let index = zip.index_for_name(&part.entry).ok_or_else(|| {
            AppError::coded(
                ErrorCode::ArchiveEntryNotFound,
                [("entry", part.entry.clone())],
            )
        })?;
        let file = zip.by_index_raw(index).map_err(|e| unreadable(&path, e))?;
        if file.encrypted() {
            return Err(unreadable(&path, format!("{} is encrypted", part.entry)));
        }
        if !matches!(
            file.compression(),
            CompressionMethod::Stored | CompressionMethod::Deflated
        ) {
            return Err(unreadable(
                &path,
                format!("{}: unsupported compression method", part.entry),
            ));
        }
        total = total.saturating_add(file.size());
    }
    Ok(total)
}

/// Signature of the archives of `parts`: total size, newest mtime, number of distinct files.
pub fn parts_signature(parts: &[ArchivePart]) -> Result<SourceSignature> {
    let mut seen: Vec<&str> = Vec::new();
    let mut signature = SourceSignature::default();
    for part in parts {
        if seen.contains(&part.path.as_str()) {
            continue;
        }
        seen.push(&part.path);
        let path = Path::new(&part.path);
        let meta = std::fs::metadata(path).map_err(|e| io_error(path, e))?;
        if !meta.is_file() {
            return Err(AppError::Io(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("{} is not a file", path.display()),
            )));
        }
        signature.size = signature.size.saturating_add(meta.len());
        signature.mtime = if signature.files == 0 {
            mtime_secs(&meta)
        } else {
            signature.mtime.max(mtime_secs(&meta))
        };
        signature.files += 1;
    }
    Ok(signature)
}

/// Sources of the archives opened together (`open_archives`): `listings` in the order given,
/// split parts grouped (see the module contract), in the order of their first entry.
pub fn plan_sources(listings: &[(PathBuf, ArchiveListing)]) -> Vec<ArchiveSource> {
    enum Planned {
        Single(ArchiveSource),
        Group {
            base: String,
            /// (part number, archive path, entry, entries of its archive)
            parts: Vec<(u32, String, String, usize)>,
        },
    }
    let mut planned: Vec<Planned> = Vec::new();
    // Group key → index in `planned`; (archive, entry) already planned.
    let mut groups: HashMap<String, usize> = HashMap::new();
    let mut seen: HashSet<(String, String)> = HashSet::new();
    for (archive, listing) in listings {
        let count = listing.entries.len();
        let archive_path = archive.to_string_lossy().into_owned();
        for entry in &listing.entries {
            if !seen.insert((archive_path.clone(), entry.name.clone())) {
                continue;
            }
            match split_part(archive, &entry.name) {
                Some((key, base, number)) => {
                    let item = (number, archive_path.clone(), entry.name.clone(), count);
                    match groups.get(&key).and_then(|i| planned.get_mut(*i)) {
                        Some(Planned::Group { parts, .. }) => parts.push(item),
                        _ => {
                            groups.insert(key, planned.len());
                            planned.push(Planned::Group {
                                base,
                                parts: vec![item],
                            });
                        }
                    }
                }
                None => planned.push(Planned::Single(ArchiveSource {
                    name: single_entry_name(archive, &entry.name, count),
                    parts: vec![ArchivePart {
                        path: archive_path.clone(),
                        entry: entry.name.clone(),
                    }],
                })),
            }
        }
    }
    planned
        .into_iter()
        .map(|p| match p {
            Planned::Single(source) => source,
            Planned::Group { base, mut parts } => {
                parts.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
                let name = match parts.as_slice() {
                    [(_, path, entry, count)] => single_entry_name(Path::new(path), entry, *count),
                    _ => base,
                };
                ArchiveSource {
                    name,
                    parts: parts
                        .into_iter()
                        .map(|(_, path, entry, _)| ArchivePart { path, entry })
                        .collect(),
                }
            }
        })
        .collect()
}

/// Checks that the file at `path` starts with the gzip magic bytes (`unsupported_file`
/// otherwise) and returns the expected size of its content: the size stored in its trailer
/// (modulo 4 GiB) or the compressed size when larger.
pub fn gzip_size_hint(path: &Path) -> Result<u64> {
    let mut file = File::open(path).map_err(|e| io_error(path, e))?;
    let len = file.metadata().map_err(|e| io_error(path, e))?.len();
    let mut magic = [0u8; 2];
    let is_gzip = len >= 18 && file.read_exact(&mut magic).is_ok() && magic == GZIP_MAGIC;
    if !is_gzip {
        return Err(unsupported_file(path.extension().unwrap_or_default()));
    }
    let mut trailer = [0u8; 4];
    file.seek(SeekFrom::End(-4))
        .and_then(|_| file.read_exact(&mut trailer))
        .map_err(|e| io_error(path, e))?;
    Ok(u64::from(u32::from_le_bytes(trailer)).max(len))
}

/// Reader of a zip entry that fails (`InvalidData`) as soon as its data goes past the
/// uncompressed size declared by the archive, after giving exactly that many bytes.
struct DeclaredSize<R> {
    inner: R,
    left: u64,
}

impl<R: Read> DeclaredSize<R> {
    fn new(inner: R, declared: u64) -> Self {
        DeclaredSize {
            inner,
            left: declared,
        }
    }
}

impl<R: Read> Read for DeclaredSize<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        if self.left == 0 {
            let mut extra = [0u8; 1];
            return match self.inner.read(&mut extra)? {
                0 => Ok(0),
                _ => Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "entry larger than the size declared by the archive",
                )),
            };
        }
        let max = usize::try_from(self.left)
            .unwrap_or(usize::MAX)
            .min(buf.len());
        let n = self.inner.read(buf.get_mut(..max).unwrap_or_default())?;
        self.left = self.left.saturating_sub(n as u64);
        Ok(n)
    }
}

/// Writer of an extraction: chunks, progress, cancellation and disk space.
struct Extractor<'a> {
    out: BufWriter<File>,
    guard: DiskGuard,
    cancel: &'a AtomicBool,
    on_progress: &'a mut dyn FnMut(u64),
    last_report: Instant,
    last_byte: Option<u8>,
    errors: u64,
}

impl Extractor<'_> {
    /// Copies `reader` to the output; a read error keeps what was written and counts one error.
    /// `separate`: another mailbox than the one just copied; its first message needs a blank line
    /// before it to be seen as a message.
    fn copy(&mut self, label: &str, reader: impl Read, separate: bool) -> Result<()> {
        let mut reader = BufReader::with_capacity(CHUNK, reader);
        if separate
            && self.last_byte.is_some()
            && reader
                .fill_buf()
                .is_ok_and(|head| head.starts_with(b"From "))
        {
            self.write(b"\n\n")?;
        }
        if self.last_byte.is_some_and(|b| b != b'\n')
            && reader
                .fill_buf()
                .is_ok_and(|head| head.starts_with(b"From "))
        {
            self.write(b"\n")?;
        }
        loop {
            if self.cancel.load(Ordering::SeqCst) {
                return Err(AppError::Cancelled);
            }
            let chunk = match reader.fill_buf() {
                Ok([]) => return Ok(()),
                Ok(chunk) => chunk,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => {
                    log::warn!("{label}: read error, extraction cut here: {e}");
                    self.errors += 1;
                    return Ok(());
                }
            };
            let n = chunk.len();
            self.guard.before_write(n)?;
            self.out
                .write_all(chunk)
                .map_err(|e| self.guard.write_error(e))?;
            self.last_byte = chunk.last().copied();
            reader.consume(n);
            self.guard.after_write(n);
            if self.last_report.elapsed() >= PROGRESS_INTERVAL {
                self.last_report = Instant::now();
                (self.on_progress)(self.guard.written());
            }
        }
    }

    fn write(&mut self, bytes: &[u8]) -> Result<()> {
        self.guard.before_write(bytes.len())?;
        self.out
            .write_all(bytes)
            .map_err(|e| self.guard.write_error(e))?;
        self.guard.after_write(bytes.len());
        self.last_byte = bytes.last().copied();
        Ok(())
    }

    fn finish(self) -> Result<ExtractOutcome> {
        (self.on_progress)(self.guard.written());
        let file = self
            .out
            .into_inner()
            .map_err(|e| self.guard.write_error(e.into_error()))?;
        file.sync_all().map_err(|e| self.guard.write_error(e))?;
        Ok(ExtractOutcome {
            bytes: self.guard.written(),
            errors: self.errors,
        })
    }
}

/// Runs `body` on a new extractor writing `dest`; the partial file is removed on failure.
fn with_extractor(
    dest: &Path,
    guard: DiskGuard,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(u64),
    body: impl FnOnce(&mut Extractor<'_>) -> Result<()>,
) -> Result<ExtractOutcome> {
    if let Some(dir) = dest.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let file = File::create(dest).map_err(|e| io_error(dest, e))?;
    let mut extractor = Extractor {
        out: BufWriter::with_capacity(CHUNK, file),
        guard,
        cancel,
        on_progress,
        last_report: Instant::now(),
        last_byte: None,
        errors: 0,
    };
    let result = body(&mut extractor).and_then(|()| extractor.finish());
    if result.is_err()
        && let Err(e) = std::fs::remove_file(dest)
        && e.kind() != std::io::ErrorKind::NotFound
    {
        log::warn!("cannot delete {}: {e}", dest.display());
    }
    result
}

/// Extracts the entries `parts` (in order, joined) into `dest` (see the module contract).
pub fn extract_parts(
    parts: &[ArchivePart],
    dest: &Path,
    guard: DiskGuard,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(u64),
) -> Result<ExtractOutcome> {
    with_extractor(dest, guard, cancel, on_progress, |extractor| {
        let mut previous: Option<&ArchivePart> = None;
        for part in parts {
            let separate = previous.is_some_and(|p| !continues(p, part));
            previous = Some(part);
            let path = Path::new(&part.path);
            if part.entry.is_empty() {
                let file = File::open(path).map_err(|e| io_error(path, e))?;
                extractor.copy(&part.path, file, separate)?;
                continue;
            }
            let mut zip = open_zip(path)?;
            let label = format!("{}: {}", path.display(), part.entry);
            let file = zip.by_name(&part.entry).map_err(|e| match e {
                ZipError::FileNotFound => AppError::coded(
                    ErrorCode::ArchiveEntryNotFound,
                    [("entry", part.entry.clone())],
                ),
                other => unreadable(path, other),
            })?;
            match entry_kind(&part.entry) {
                // Unbounded by the archive: the disk guard keeps a reserve past the expected size.
                Some(ArchiveEntryKind::GzipMbox) => {
                    extractor.copy(&label, flate2::read::MultiGzDecoder::new(file), separate)?;
                }
                _ => {
                    let declared = file.size();
                    extractor.copy(&label, DeclaredSize::new(file, declared), separate)?;
                }
            }
        }
        Ok(())
    })
}

/// Decompresses the gzip file `path` into `dest` (see the module contract).
pub fn extract_gzip(
    path: &Path,
    dest: &Path,
    guard: DiskGuard,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(u64),
) -> Result<ExtractOutcome> {
    let file = File::open(path).map_err(|e| io_error(path, e))?;
    with_extractor(dest, guard, cancel, on_progress, |extractor| {
        let label = path.display().to_string();
        extractor.copy(
            &label,
            flate2::read::MultiGzDecoder::new(BufReader::with_capacity(CHUNK, file)),
            false,
        )
    })
}

#[cfg(test)]
mod tests;
