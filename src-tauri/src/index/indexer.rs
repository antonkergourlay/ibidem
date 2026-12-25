//! Indexing pipeline: mbox → `MboxSplitter` → `parse_message_for_index` (parallel, attachment
//! text included) → index.
//!
//! Contract:
//! - Progress emitted via `on_progress` at most ~10 times per second, then one last time with
//!   the final phase (`Done`, `Cancelled` or `Failed`).
//! - `cancel` checked regularly; if set → `Err(AppError::Cancelled)` and the index directory
//!   is deleted.
//! - An unreadable message never interrupts indexing: it is indexed degraded and counted in
//!   `errors`.
//!
//! Implementation: messages are read in batches (≤ 256 messages and ≤ 64 MiB) in the calling
//! thread, parsed and added to the index in parallel (rayon), with an intermediate commit
//! every ~20,000 messages or ~20 s. At the end of indexing, `META_FILE` (`MailboxMeta`) is
//! written into `index_dir`: its presence means "complete index".
//! (It is not called `meta.json`: that name is reserved by tantivy in the same directory.)

use std::collections::HashSet;
use std::panic::AssertUnwindSafe;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use super::{IndexWriterHandle, IndexedMessage, MailboxIndex};
use crate::error::{AppError, Result};
use crate::mbox::{MboxSplitter, ParsedMessage, RawMessage, is_expunged, parse_message_for_index};
use crate::state::{APP_VERSION, MailboxMeta, file_signature, write_json_atomic};

/// Name of the metadata file written into the index directory once indexing is over.
pub const META_FILE: &str = "mailbox-meta.json";
/// Memory budget of the tantivy writer.
pub const WRITER_HEAP_BYTES: usize = 256 << 20;
/// Subject given to a message none of whose headers could be parsed.
pub const UNREADABLE_SUBJECT: &str = "(unreadable message)";

const BATCH_MAX_MESSAGES: usize = 256;
const BATCH_MAX_BYTES: u64 = 64 << 20;
const COMMIT_EVERY_MESSAGES: u64 = 20_000;
const COMMIT_EVERY: Duration = Duration::from_secs(20);
const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IndexingPhase {
    /// Waiting for a slot in the indexing queue (`state::MAX_CONCURRENT_INDEXING`).
    Queued,
    /// Extraction of a compressed source (`archive_zip`, `gzip`) before it is read (v0.8).
    Extracting,
    Scanning,
    Indexing,
    Committing,
    Done,
    Cancelled,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndexingProgress {
    pub mailbox_id: String,
    pub phase: IndexingPhase,
    pub bytes_read: u64,
    pub total_bytes: u64,
    pub messages: u64,
    pub errors: u64,
    pub elapsed_ms: u64,
    /// Error message in the `Failed` phase.
    pub message: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndexingSummary {
    pub messages: u64,
    pub errors: u64,
    pub elapsed_ms: u64,
    pub total_bytes: u64,
}

/// Fully indexes `mbox_path` into `index_dir` (created/emptied).
pub fn index_mailbox(
    mailbox_id: &str,
    mbox_path: &Path,
    index_dir: &Path,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(IndexingProgress),
) -> Result<IndexingSummary> {
    index_joined_mailbox(mailbox_id, mbox_path, index_dir, false, cancel, on_progress)
}

/// [`index_mailbox`]; with `once`, a message found several times (same content, envelope line
/// aside) is indexed once. For the mailboxes made of several exported files: Google Takeout writes
/// a message in the file of each of its labels.
pub fn index_joined_mailbox(
    mailbox_id: &str,
    mbox_path: &Path,
    index_dir: &Path,
    once: bool,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(IndexingProgress),
) -> Result<IndexingSummary> {
    let mut reporter = Reporter::new(mailbox_id, on_progress);
    let mut index_created = false;
    let result = run(
        mailbox_id,
        mbox_path,
        index_dir,
        once,
        cancel,
        &mut reporter,
        &mut index_created,
    );
    // Here, the writer, the index and the file mmap are released (required on Windows before
    // deleting the directory).
    match result {
        Ok(summary) => {
            reporter.emit(IndexingPhase::Done, None);
            Ok(summary)
        }
        Err(error) => {
            if index_created {
                remove_index_dir(index_dir);
            }
            match error {
                AppError::Cancelled => {
                    log::info!("indexing of {mailbox_id} cancelled");
                    reporter.emit(IndexingPhase::Cancelled, None);
                }
                ref other => {
                    log::error!("indexing of {mailbox_id} failed: {other}");
                    reporter.emit(IndexingPhase::Failed, Some(other.to_string()));
                }
            }
            Err(error)
        }
    }
}

/// Reads `META_FILE` in `index_dir` (None if missing or unreadable).
pub fn read_meta(index_dir: &Path) -> Option<MailboxMeta> {
    let bytes = std::fs::read(index_dir.join(META_FILE)).ok()?;
    match serde_json::from_slice(&bytes) {
        Ok(meta) => Some(meta),
        Err(e) => {
            log::warn!("{} unreadable: {e}", index_dir.join(META_FILE).display());
            None
        }
    }
}

fn run(
    mailbox_id: &str,
    mbox_path: &Path,
    index_dir: &Path,
    once: bool,
    cancel: &AtomicBool,
    reporter: &mut Reporter<'_>,
    index_created: &mut bool,
) -> Result<IndexingSummary> {
    // Signature recorded BEFORE reading: a modification during indexing will make the index
    // "outdated" at the next opening.
    let (size_bytes, modified_at) = file_signature(mbox_path)?;
    let mut splitter = MboxSplitter::open(mbox_path)?;
    reporter.total_bytes = splitter.total_bytes();
    reporter.emit(IndexingPhase::Scanning, None);
    check_cancel(cancel)?;

    *index_created = true;
    let index = MailboxIndex::create(index_dir)?;
    let mut writer = index.writer(WRITER_HEAP_BYTES)?;

    let fed = feed(&mut splitter, &mut writer, once, cancel, reporter).and_then(|()| {
        reporter.bytes_read = splitter.total_bytes();
        check_cancel(cancel)
    });
    drop(splitter);
    if let Err(error) = fed {
        // Cancellation or error (WIN-3): uncommitted documents abandoned and segment merges
        // finished, so that no file of the directory is open or mapped any more when the
        // caller deletes it (impossible on Windows otherwise).
        if let Err(e) = writer.abort() {
            log::warn!("abandoning the index write of {mailbox_id}: {e}");
        }
        return Err(error);
    }
    reporter.emit(IndexingPhase::Committing, None);
    writer.finish()?;
    drop(index);
    check_cancel(cancel)?;

    let meta = MailboxMeta {
        id: mailbox_id.to_string(),
        path: mbox_path.to_string_lossy().into_owned(),
        size_bytes,
        modified_at,
        message_count: reporter.messages,
        error_count: reporter.errors,
        indexed_at: chrono::Utc::now().timestamp(),
        app_version: APP_VERSION.to_string(),
        index_format: super::schema::INDEX_FORMAT_VERSION,
        kind: crate::import::MailboxKind::Mbox,
        source_files: 1,
        source_layout: 0,
        selection: false,
        import: None,
        archive: None,
    };
    write_json_atomic(&index_dir.join(META_FILE), &meta)?;
    log::info!(
        "indexing of {mailbox_id} done: {} messages, {} errors, {} deleted (Thunderbird) and {} duplicates skipped, {} ms",
        reporter.messages,
        reporter.errors,
        reporter.expunged,
        reporter.duplicates,
        reporter.elapsed_ms()
    );
    Ok(IndexingSummary {
        messages: reporter.messages,
        errors: reporter.errors,
        elapsed_ms: reporter.elapsed_ms(),
        total_bytes: reporter.total_bytes,
    })
}

/// Reads, parses and adds every message of the file (intermediate commits).
fn feed(
    splitter: &mut MboxSplitter,
    writer: &mut IndexWriterHandle,
    once: bool,
    cancel: &AtomicBool,
    reporter: &mut Reporter<'_>,
) -> Result<()> {
    let mut batch: Vec<RawMessage> = Vec::with_capacity(BATCH_MAX_MESSAGES);
    let mut seen: Option<HashSet<[u8; 32]>> = once.then(HashSet::new);
    let mut since_commit = 0u64;
    let mut last_commit = Instant::now();
    loop {
        check_cancel(cancel)?;
        fill_batch(splitter, &mut batch)?;
        if batch.is_empty() {
            return Ok(());
        }
        if let Some(seen) = &mut seen {
            let before = batch.len();
            drop_seen(&mut batch, seen);
            reporter.duplicates += (before - batch.len()) as u64;
        }
        let stats = index_batch(writer, &batch)?;
        reporter.messages += stats.indexed;
        reporter.errors += stats.errors;
        reporter.expunged += stats.expunged;
        reporter.bytes_read = splitter.bytes_read();
        since_commit += stats.indexed;
        if since_commit >= COMMIT_EVERY_MESSAGES || last_commit.elapsed() >= COMMIT_EVERY {
            check_cancel(cancel)?;
            writer.commit()?;
            since_commit = 0;
            last_commit = Instant::now();
        }
        reporter.maybe_emit(IndexingPhase::Indexing);
    }
}

fn check_cancel(cancel: &AtomicBool) -> Result<()> {
    if cancel.load(Ordering::SeqCst) {
        Err(AppError::Cancelled)
    } else {
        Ok(())
    }
}

/// Fills `batch` (emptied first) with at most `BATCH_MAX_MESSAGES` messages / ~64 MiB.
fn fill_batch(splitter: &mut MboxSplitter, batch: &mut Vec<RawMessage>) -> Result<()> {
    batch.clear();
    let mut bytes = 0u64;
    while batch.len() < BATCH_MAX_MESSAGES && bytes < BATCH_MAX_BYTES {
        match splitter.next() {
            Some(Ok(raw)) => {
                bytes = bytes.saturating_add(raw.length);
                batch.push(raw);
            }
            Some(Err(e)) => return Err(e),
            None => break,
        }
    }
    Ok(())
}

/// Removes from `batch` the messages already in `seen` and records the others. Their ids stay
/// unused, like those of the messages deleted by Thunderbird.
fn drop_seen(batch: &mut Vec<RawMessage>, seen: &mut HashSet<[u8; 32]>) {
    let keys: Vec<[u8; 32]> = batch.par_iter().map(content_key).collect();
    let mut keys = keys.into_iter();
    batch.retain(|_| keys.next().is_none_or(|key| seen.insert(key)));
}

/// Digest of a message without its envelope line nor the blank lines that end it.
fn content_key(raw: &RawMessage) -> [u8; 32] {
    let content = if raw.bytes.starts_with(b"From ") {
        raw.bytes
            .iter()
            .position(|b| *b == b'\n')
            .and_then(|end| raw.bytes.get(end + 1..))
            .unwrap_or_default()
    } else {
        &raw.bytes
    };
    let mut hasher = blake3::Hasher::new();
    hasher.update(content.trim_ascii_end());
    if raw.is_truncated() {
        // only its start was compared: the length must match too
        hasher.update(&raw.length.to_le_bytes());
    }
    *hasher.finalize().as_bytes()
}

/// Summary of a batch.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct BatchStats {
    /// Messages added to the index.
    indexed: u64,
    /// Messages indexed degraded (unreadable).
    errors: u64,
    /// Messages deleted (Thunderbird) skipped.
    expunged: u64,
}

impl BatchStats {
    fn merge(self, other: Self) -> Self {
        BatchStats {
            indexed: self.indexed + other.indexed,
            errors: self.errors + other.errors,
            expunged: self.expunged + other.expunged,
        }
    }
}

/// Parses and adds a batch in parallel. A message deleted by Thunderbird ([`is_expunged`]) is
/// not indexed: its id (position in the file) stays unused.
fn index_batch(writer: &IndexWriterHandle, batch: &[RawMessage]) -> Result<BatchStats> {
    batch
        .par_iter()
        .map(|raw| {
            if is_expunged(&raw.bytes) {
                log::debug!(
                    "message {} (byte {}) deleted (X-Mozilla-Status): not indexed",
                    raw.index,
                    raw.offset
                );
                return Ok(BatchStats {
                    expunged: 1,
                    ..BatchStats::default()
                });
            }
            let (parsed, degraded) = parse_raw(raw);
            writer.add(&IndexedMessage {
                id: raw.index,
                offset: raw.offset,
                length: raw.length,
                parsed,
            })?;
            Ok(BatchStats {
                indexed: 1,
                errors: u64::from(degraded),
                expunged: 0,
            })
        })
        .try_reduce(BatchStats::default, |a, b| Ok(a.merge(b)))
}

/// Parses a message; `true` if the message is counted as an error: unreadable (no usable
/// header) or truncated (larger than `MAX_MESSAGE_BYTES`: only its beginning is parsed, its
/// size stays the real size).
fn parse_raw(raw: &RawMessage) -> (ParsedMessage, bool) {
    let truncated = raw.is_truncated();
    if truncated {
        log::warn!(
            "message {} (byte {}) truncated: {} bytes, only the first {} are parsed",
            raw.index,
            raw.offset,
            raw.length,
            raw.bytes.len()
        );
    }
    // `parse_message_for_index` must not panic (attachment readers run under their own
    // `catch_unwind`); we still guard against a mail-parser bug on a pathological input (no
    // effect if panic = "abort").
    match std::panic::catch_unwind(AssertUnwindSafe(|| parse_message_for_index(&raw.bytes))) {
        Ok(mut parsed) => {
            let degraded = parsed.headers.is_empty();
            if degraded && parsed.subject.is_none() {
                parsed.subject = Some(UNREADABLE_SUBJECT.to_string());
            }
            if truncated {
                parsed.size = raw.length;
            }
            (parsed, degraded || truncated)
        }
        Err(_) => {
            log::warn!(
                "cannot parse message {} (byte {}): indexed degraded",
                raw.index,
                raw.offset
            );
            let parsed = ParsedMessage {
                size: raw.length,
                subject: Some(UNREADABLE_SUBJECT.to_string()),
                ..ParsedMessage::default()
            };
            (parsed, true)
        }
    }
}

fn remove_index_dir(index_dir: &Path) {
    match std::fs::remove_dir_all(index_dir) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => log::warn!(
            "cannot delete the partial index {}: {e}",
            index_dir.display()
        ),
    }
}

/// Builds and emits the `IndexingProgress`, with rate limiting.
struct Reporter<'a> {
    mailbox_id: &'a str,
    started: Instant,
    last_emit: Option<Instant>,
    last_phase: Option<IndexingPhase>,
    on_progress: &'a mut dyn FnMut(IndexingProgress),
    total_bytes: u64,
    bytes_read: u64,
    messages: u64,
    errors: u64,
    /// Messages deleted (Thunderbird) skipped: log only.
    expunged: u64,
    /// Messages found several times in the files of a joined mailbox: log only.
    duplicates: u64,
}

impl<'a> Reporter<'a> {
    fn new(mailbox_id: &'a str, on_progress: &'a mut dyn FnMut(IndexingProgress)) -> Self {
        Reporter {
            mailbox_id,
            started: Instant::now(),
            last_emit: None,
            last_phase: None,
            on_progress,
            total_bytes: 0,
            bytes_read: 0,
            messages: 0,
            errors: 0,
            expunged: 0,
            duplicates: 0,
        }
    }

    fn elapsed_ms(&self) -> u64 {
        u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    /// Unconditional emission (phase change, final phase).
    fn emit(&mut self, phase: IndexingPhase, message: Option<String>) {
        let progress = IndexingProgress {
            mailbox_id: self.mailbox_id.to_string(),
            phase,
            bytes_read: self.bytes_read,
            total_bytes: self.total_bytes,
            messages: self.messages,
            errors: self.errors,
            elapsed_ms: self.elapsed_ms(),
            message,
        };
        self.last_emit = Some(Instant::now());
        self.last_phase = Some(phase);
        (self.on_progress)(progress);
    }

    /// Immediate emission on every phase change, otherwise at most one every
    /// `PROGRESS_INTERVAL`.
    fn maybe_emit(&mut self, phase: IndexingPhase) {
        let due = self
            .last_emit
            .is_none_or(|last| last.elapsed() >= PROGRESS_INTERVAL);
        if due || self.last_phase != Some(phase) {
            self.emit(phase, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::path::PathBuf;

    use super::*;
    use crate::index::SearchOptions;
    use crate::query;

    fn fixture(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("fixtures")
            .join(name)
    }

    fn run_index(
        mbox: &Path,
        index_dir: &Path,
        cancel: &AtomicBool,
    ) -> (Result<IndexingSummary>, Vec<IndexingProgress>) {
        let mut events = Vec::new();
        let result = index_mailbox("test-id", mbox, index_dir, cancel, &mut |p| events.push(p));
        (result, events)
    }

    fn count_all(index_dir: &Path) -> u64 {
        let index = MailboxIndex::open(index_dir).expect("open");
        let opts = SearchOptions {
            limit: 0,
            ..SearchOptions::default()
        };
        index
            .search(&query::parse(""), &opts)
            .expect("search")
            .total
    }

    /// Generates a synthetic mbox of `n` messages.
    fn synthetic_mbox(dir: &Path, n: usize) -> PathBuf {
        let path = dir.join("synthetic.mbox");
        let mut f = std::io::BufWriter::new(std::fs::File::create(&path).expect("create"));
        for i in 0..n {
            write!(
                f,
                "From sender{i}@example.com Mon Jan  8 09:15:00 2024\n\
                 From: Sender {i} <sender{i}@example.com>\n\
                 To: owner@example.net\n\
                 Subject: Message number {i}\n\
                 Message-ID: <msg-{i}@example.com>\n\
                 Date: Mon, 8 Jan 2024 09:15:00 +0000\n\
                 \n\
                 Body of message {i}, with a bit of text for the search.\n\n"
            )
            .expect("write");
        }
        f.flush().expect("flush");
        path
    }

    #[test]
    fn indexes_takeout_sample_completely() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let index_dir = tmp.path().join("idx");
        let mbox = fixture("gmail-takeout-sample.mbox");
        let (result, events) = run_index(&mbox, &index_dir, &AtomicBool::new(false));
        let summary = result.expect("indexing");
        assert_eq!(summary.messages, 30);
        assert_eq!(summary.errors, 0);
        let total = std::fs::metadata(&mbox).expect("meta").len();
        assert_eq!(summary.total_bytes, total);

        // Phases: Scanning first, Done last, complete final progress.
        assert_eq!(
            events.first().map(|e| e.phase),
            Some(IndexingPhase::Scanning)
        );
        let last = events.last().expect("at least one event");
        assert_eq!(last.phase, IndexingPhase::Done);
        assert_eq!(last.messages, 30);
        assert_eq!(last.bytes_read, total);
        assert_eq!(last.total_bytes, total);
        assert_eq!(last.mailbox_id, "test-id");
        assert!(events.iter().any(|e| e.phase == IndexingPhase::Committing));

        // Complete meta.json and usable index.
        let meta = read_meta(&index_dir).expect("meta.json");
        assert_eq!(meta.id, "test-id");
        assert_eq!(meta.message_count, 30);
        assert_eq!(meta.error_count, 0);
        assert_eq!(meta.size_bytes, total);
        assert_eq!(meta.app_version, APP_VERSION);
        assert_eq!(
            meta.index_format,
            crate::index::schema::INDEX_FORMAT_VERSION
        );
        assert!(meta.indexed_at > 0);
        assert_eq!(count_all(&index_dir), 30);

        let index = MailboxIndex::open(&index_dir).expect("open");
        let resp = index
            .search(
                &query::parse("from:alice paella OR kickoff"),
                &SearchOptions::default(),
            )
            .expect("search");
        assert!(resp.total >= 1);
        // The identifier of a message is its position in the file.
        let loc = index.location(2).expect("location").expect("message 2");
        assert!(loc.1 > 0);
    }

    #[test]
    fn empty_file_yields_empty_index() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let index_dir = tmp.path().join("idx");
        let (result, events) = run_index(
            &fixture("empty-file.mbox"),
            &index_dir,
            &AtomicBool::new(false),
        );
        let summary = result.expect("indexing");
        assert_eq!(summary.messages, 0);
        assert_eq!(events.last().map(|e| e.phase), Some(IndexingPhase::Done));
        assert_eq!(read_meta(&index_dir).expect("meta").message_count, 0);
        assert_eq!(count_all(&index_dir), 0);
    }

    #[test]
    fn exact_message_counts_on_all_fixtures() {
        let cases = [
            ("mboxrd-escaped-from.mbox", 2),
            ("from-in-body.mbox", 2),
            ("crlf.mbox", 3),
            ("multipart-nested.mbox", 1),
            ("rfc2047-subjects.mbox", 3),
            ("legacy-charsets.mbox", 2),
            ("attachments.mbox", 2),
            ("dates.mbox", 3),
            ("duplicate-message-id.mbox", 2),
            ("gmail-labels.mbox", 2),
            ("empty-message.mbox", 3),
            ("non-utf8.mbox", 1),
            ("long-line.mbox", 2),
            ("leading-garbage.mbox", 2),
            ("bom.mbox", 1),
            ("no-final-newline.mbox", 2),
            ("envelope-variants.mbox", 4),
            ("thunderbird-expunged.mbox", 3),
        ];
        for (name, expected) in cases {
            let tmp = tempfile::tempdir().expect("tempdir");
            let index_dir = tmp.path().join("idx");
            let (result, _) = run_index(&fixture(name), &index_dir, &AtomicBool::new(false));
            let summary = result.unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(summary.messages, expected, "{name}");
            assert_eq!(count_all(&index_dir), expected, "{name}");
        }
    }

    #[test]
    fn thunderbird_expunged_messages_are_skipped_and_ids_keep_file_order() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let index_dir = tmp.path().join("idx");
        let mbox = fixture("thunderbird-expunged.mbox");
        let (result, events) = run_index(&mbox, &index_dir, &AtomicBool::new(false));
        let summary = result.expect("indexing");
        // 5 messages in the file, 2 deleted (not indexed, not errors).
        assert_eq!((summary.messages, summary.errors), (3, 0));
        assert_eq!(events.last().map(|e| e.messages), Some(3));
        assert_eq!(read_meta(&index_dir).expect("meta").message_count, 3);
        let index = MailboxIndex::open(&index_dir).expect("open");
        let all = index
            .search(
                &query::parse(""),
                &SearchOptions {
                    sort: crate::index::SortOrder::DateAsc,
                    ..SearchOptions::default()
                },
            )
            .expect("search");
        // Ids = position in the file, with gaps.
        assert_eq!(
            all.items.iter().map(|m| m.id).collect::<Vec<_>>(),
            vec![0, 2, 4]
        );
        assert!(index.summary(1).expect("summary").is_none());
        assert!(index.summary(3).expect("summary").is_none());
        let fantome = index
            .search(&query::parse("vanishedghost"), &SearchOptions::default())
            .expect("search");
        assert_eq!(fantome.total, 0);
        // The position of message 4 does designate the 5th message of the file.
        let (offset, length) = index.location(4).expect("location").expect("message 4");
        let raw = crate::mbox::read_message_at(&mbox, offset, length).expect("raw");
        assert!(String::from_utf8_lossy(&raw).contains("Invalid status"));
    }

    #[test]
    fn unreadable_messages_are_indexed_degraded_and_counted() {
        // Message 0 of empty-message.mbox = envelope only: no header.
        let tmp = tempfile::tempdir().expect("tempdir");
        let index_dir = tmp.path().join("idx");
        let (result, events) = run_index(
            &fixture("empty-message.mbox"),
            &index_dir,
            &AtomicBool::new(false),
        );
        let summary = result.expect("indexing");
        assert_eq!(summary.messages, 3);
        assert_eq!(summary.errors, 1);
        assert_eq!(events.last().map(|e| e.errors), Some(1));
        assert_eq!(read_meta(&index_dir).expect("meta").error_count, 1);

        let index = MailboxIndex::open(&index_dir).expect("open");
        let summary0 = index.summary(0).expect("summary").expect("message 0");
        assert_eq!(summary0.subject, UNREADABLE_SUBJECT);
        let resp = index
            .search(&query::parse("unreadable"), &SearchOptions::default())
            .expect("search");
        assert_eq!(resp.items.iter().map(|m| m.id).collect::<Vec<_>>(), vec![0]);
    }

    #[test]
    fn garbage_file_never_fails() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let mbox = tmp.path().join("garbage.mbox");
        let mut data = b"From x@y Mon Jan  8 09:15:00 2024\n".to_vec();
        data.extend((0..200_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8));
        std::fs::write(&mbox, &data).expect("write");
        let index_dir = tmp.path().join("idx");
        let (result, _) = run_index(&mbox, &index_dir, &AtomicBool::new(false));
        let summary = result.expect("indexing");
        assert!(summary.messages >= 1);
    }

    #[test]
    fn cancel_before_start_removes_index_and_reports_cancelled() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let index_dir = tmp.path().join("idx");
        let (result, events) = run_index(
            &fixture("gmail-takeout-sample.mbox"),
            &index_dir,
            &AtomicBool::new(true),
        );
        assert!(matches!(result, Err(AppError::Cancelled)));
        assert_eq!(
            events.last().map(|e| e.phase),
            Some(IndexingPhase::Cancelled)
        );
        assert!(!index_dir.exists());
    }

    #[test]
    fn cancel_during_indexing_stops_and_removes_partial_index() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let mbox = synthetic_mbox(tmp.path(), 3_000);
        let index_dir = tmp.path().join("idx");
        let cancel = AtomicBool::new(false);
        let mut events = Vec::new();
        // Cancellation as soon as the first batch is indexed.
        let result = index_mailbox("test-id", &mbox, &index_dir, &cancel, &mut |p| {
            if p.phase == IndexingPhase::Indexing {
                cancel.store(true, Ordering::SeqCst);
            }
            events.push(p);
        });
        assert!(matches!(result, Err(AppError::Cancelled)));
        let last = events.last().expect("events");
        assert_eq!(last.phase, IndexingPhase::Cancelled);
        assert!(
            last.messages < 3_000,
            "effective stop: {} messages",
            last.messages
        );
        assert!(!index_dir.exists());
    }

    #[test]
    fn read_error_during_indexing_aborts_writer_and_removes_partial_index() {
        let tmp = tempfile::tempdir().expect("tempdir");
        // > 4 MiB: the file is not read in a single block.
        let mbox = synthetic_mbox(tmp.path(), 30_000);
        assert!(std::fs::metadata(&mbox).expect("meta").len() > 5 << 20);
        let index_dir = tmp.path().join("idx");
        let mut events = Vec::new();
        let mut truncated = false;
        let result = index_mailbox(
            "test-id",
            &mbox,
            &index_dir,
            &AtomicBool::new(false),
            &mut |p| {
                if p.phase == IndexingPhase::Indexing && !truncated {
                    // File truncated while being read (synchronisation, volume unplugged).
                    let file = std::fs::OpenOptions::new()
                        .write(true)
                        .open(&mbox)
                        .expect("open");
                    file.set_len(1 << 20).expect("truncate");
                    truncated = true;
                }
                events.push(p);
            },
        );
        assert!(matches!(result, Err(AppError::Io(_))), "{result:?}");
        assert_eq!(events.last().map(|e| e.phase), Some(IndexingPhase::Failed));
        assert!(
            !index_dir.exists(),
            "partial index deleted after the writer was abandoned"
        );
    }

    #[test]
    fn missing_file_fails_with_io_error_and_keeps_existing_dir() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let index_dir = tmp.path().join("idx");
        std::fs::create_dir_all(&index_dir).expect("mkdir");
        let (result, events) = run_index(
            &tmp.path().join("absent.mbox"),
            &index_dir,
            &AtomicBool::new(false),
        );
        assert!(matches!(result, Err(AppError::Io(_))));
        let last = events.last().expect("Failed event");
        assert_eq!(last.phase, IndexingPhase::Failed);
        assert!(last.message.is_some());
        assert!(
            index_dir.exists(),
            "nothing was created: the existing directory is kept"
        );
    }

    #[test]
    fn reindexing_into_same_dir_is_idempotent() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let index_dir = tmp.path().join("idx");
        let mbox = fixture("gmail-takeout-sample.mbox");
        for _ in 0..2 {
            let (result, _) = run_index(&mbox, &index_dir, &AtomicBool::new(false));
            assert_eq!(result.expect("indexing").messages, 30);
            assert_eq!(count_all(&index_dir), 30);
        }
    }

    #[test]
    fn progress_is_throttled_and_monotonic() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let mbox = synthetic_mbox(tmp.path(), 5_000);
        let index_dir = tmp.path().join("idx");
        let started = Instant::now();
        let (result, events) = run_index(&mbox, &index_dir, &AtomicBool::new(false));
        let elapsed_ms = u64::try_from(started.elapsed().as_millis()).expect("ms");
        assert_eq!(result.expect("indexing").messages, 5_000);
        // ≤ 10/s for the Indexing phase, plus Scanning, Committing and Done.
        let indexing = events
            .iter()
            .filter(|e| e.phase == IndexingPhase::Indexing)
            .count() as u64;
        // +1 for the immediate emission when entering the Indexing phase.
        assert!(
            indexing <= elapsed_ms / 100 + 2,
            "{indexing} events in {elapsed_ms} ms"
        );
        for pair in events.windows(2) {
            assert!(pair[0].messages <= pair[1].messages);
            assert!(pair[0].bytes_read <= pair[1].bytes_read);
        }
        let last = events.last().expect("Done");
        assert_eq!(last.phase, IndexingPhase::Done);
        assert_eq!(last.messages, 5_000);
        assert_eq!(count_all(&index_dir), 5_000);
    }
}
