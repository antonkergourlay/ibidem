//! Shared application state: mailbox registry, open indexes, indexing jobs.
//!
//! Persistence: `app_data_dir/mailboxes.json` (list of `MailboxMeta`),
//! `app_data_dir/indexes/<id>/` (tantivy index + `mailbox-meta.json`) and
//! `app_data_dir/annotations/<id>.json` (tags and virtual folders, see [`crate::annotations`]) and
//! `app_data_dir/imports/<id>.mbox` (messages of a `.eml` / `.emlx` / folder source, see
//! [`crate::import`]).
//! `mailbox_id` = first 16 hex digits of blake3(canonical path) (of the folder and the sorted
//! files for several message files opened at once).
//!
//! Every operation is usable without a Tauri runtime: events go through the [`Emitter`] trait
//! (implemented by `AppHandle` in `commands`, by a collector in tests). `AppState` is a handle
//! that is cheap to clone (shared state behind `Arc`s): commands clone it to work inside
//! `spawn_blocking`, indexing jobs inside their own thread.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet, VecDeque};
use std::io::Write;
use std::panic::AssertUnwindSafe;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError, Weak};

use base64::Engine as _;
use serde::{Deserialize, Serialize};

use crate::annotations::{
    ANNOTATIONS_DIR, AnnotationStore, AnnotationsView, FOLDER_ADD_CAP, FolderInfo,
    REMOVED_ANNOTATIONS_DIR, RefreshScope,
};
use crate::error::{AppError, Result};
use crate::export::{
    DestinationConflict, ExportError, ExportFormat, ExportItem, ExportOutcome, MAX_EXPORT_BYTES,
    MAX_EXPORT_MESSAGES, ProtectedSource,
};
use crate::import::archive::{ArchivePart, ArchiveSource};
use crate::import::disk::FreeSpaceProbe;
use crate::import::{DataSignature, MailboxKind, SourceSignature};
use crate::index::indexer::{
    IndexingPhase, IndexingProgress, index_joined_mailbox, index_mailbox, read_meta,
};
use crate::index::people;
use crate::index::schema::INDEX_FORMAT_VERSION;
use crate::index::{
    GroupBy, LabelCount, MAX_SEARCH_LIMIT, MailboxIndex, MatchingKeys, MessageSummary,
    PeopleFilter, PeopleResponse, SearchOptions, SearchResponse, SortOrder, Stats, Suggestion,
};
use crate::mbox::{
    Address, Attachment, Header, MAX_MESSAGE_BYTES, attachment_bytes, attachments_bytes,
    list_attachments, parse_message, read_message_at,
};
use crate::messages::{ErrorCode, WarningCode};
use crate::query::Warning;
use crate::settings::Settings;

/// Application version (informative in the metadata; the compatibility of an index is decided
/// by [`INDEX_FORMAT_VERSION`]).
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
/// Maximum number of sender suggestions.
pub const SUGGEST_LIMIT: usize = 10;
/// Maximum number of thread messages returned with a message.
pub const THREAD_LIMIT: usize = 200;
/// Maximum size of an inline image encoded as a data URL.
pub const INLINE_IMAGE_MAX_BYTES: usize = 2 * 1024 * 1024;
/// Maximum number of inline images returned with a message.
pub const INLINE_IMAGES_MAX_COUNT: usize = 200;
/// Total budget (decoded bytes) of the inline images returned with a message.
pub const INLINE_IMAGES_TOTAL_MAX_BYTES: usize = 20 * 1024 * 1024;
/// Maximum size (bytes) of the `text_body` and `html_body` returned by `get_message`; beyond
/// it, the body is cut and ends with [`TRUNCATION_MARKER`].
pub const MAX_DISPLAYED_BODY_BYTES: usize = 8 * 1024 * 1024;
/// Maximum size of a truncated message (larger than [`MAX_MESSAGE_BYTES`]) whose attachments
/// `get_message` lists over the whole message (LC-2); beyond it, only those of the first 64 MiB
/// are listed (`MessageDetail.truncated` reports it).
pub const MAX_ATTACHMENT_SCAN_BYTES: u64 = 256 * 1024 * 1024;
/// Marker appended to a cut body (plain text; a `<p>` paragraph in the HTML).
pub const TRUNCATION_MARKER: &str = "[… content truncated …]";
/// Address given to an image left out of an HTML body that is too large (`drop_large_data_urls`).
pub const OMITTED_DATA_URL: &str = "data:,";
/// A smaller `data:` URL is never left out: icons and pixels are not what makes a body large.
const OMITTED_DATA_URL_MIN_BYTES: usize = 16 * 1024;
/// Exclusive lock of the data directory (a single instance of the application).
pub const INSTANCE_LOCK_FILE: &str = ".lock";
/// Maximum number of simultaneous indexing jobs (CONC-5): each one uses the rayon pool, a
/// 256 MiB tantivy writer and 64 MiB batches. The next ones wait in the `queued` phase
/// (cancellable while waiting).
pub const MAX_CONCURRENT_INDEXING: usize = 2;

pub(crate) const REGISTRY_FILE: &str = "mailboxes.json";
pub(crate) const INDEXES_DIR: &str = "indexes";
/// Sentences written by the local model about the people of each mailbox (`chat::person`).
const SUMMARIES_DIR: &str = "summaries";
/// Suffix of the directory where an index is built before replacing the current index.
pub(crate) const STAGING_SUFFIX: &str = ".staging";
/// Suffix of the old index while it is being replaced.
const OLD_SUFFIX: &str = ".old";
const TEMP_SUBDIR: &str = "mbox-viewer-attachments";
/// Folder of the application under the per-user Linux roots (the Tauri identifier).
#[cfg(any(target_os = "linux", test))]
const APP_DIR_NAME: &str = "com.mboxchat.app";
/// Attempts at a free temporary name in [`write_atomic_with`] (a leftover of a crashed process
/// or a planted entry is skipped).
const TMP_ATTEMPTS: u64 = 16;
/// Maximum number of directories tried to write an attachment to open.
const TEMP_SLOTS: usize = 32;
/// Application written into the macOS quarantine attribute.
#[cfg(target_os = "macos")]
const QUARANTINE_AGENT: &str = "Ibidem";

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);
/// Age below which a leftover temporary annotations file is kept at startup (it may be an
/// in-flight write of the MCP server).
const TEMP_FILE_GRACE: std::time::Duration = std::time::Duration::from_secs(10 * 60);
const MSG_CANCELLED: &str = "Indexing cancelled";
const MSG_MISSING: &str = "File not found";
const MSG_MODIFIED: &str = "File modified since indexing";
const MSG_INCOMPLETE: &str = "Indexing incomplete";
const MSG_OLD_FORMAT: &str = "Index format outdated";
const MSG_UNREADABLE_INDEX: &str = "Index unreadable";
const MSG_INTERNAL: &str = "Internal error during indexing";
const MSG_NO_MAIL_FILES: &str = "No .eml or .emlx file left in the folder";
const MSG_TOO_MANY_FILES: &str = "Too many mail files in the folder";
const MSG_NOT_ENOUGH_DISK_SPACE: &str = "Not enough disk space to extract or index this mailbox";
/// Minimum delay between two background checks of a folder source triggered by a search.
const SOURCE_CHECK_INTERVAL: std::time::Duration = std::time::Duration::from_secs(60);

pub mod instance;
pub mod semantic;
pub use self::semantic::SemanticEmitter;

#[cfg(test)]
mod headless_tests;

/// Stable reason of a `stale` / `error` / `missing` status (`MailboxInfo.status_reason`),
/// translated by the UI; `status_message` keeps the English text ([`StatusReason::message`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StatusReason {
    Cancelled,
    Missing,
    Modified,
    Incomplete,
    OldFormat,
    UnreadableIndex,
    Internal,
    /// Folder source without any mail file left.
    NoMailFiles,
    /// Folder source above [`crate::import::MAX_IMPORT_FILES`] mail files.
    TooManyFiles,
    /// Extraction or indexing stopped by a full disk (v0.8).
    NotEnoughDiskSpace,
}

impl StatusReason {
    pub const ALL: [StatusReason; 10] = [
        StatusReason::Cancelled,
        StatusReason::Missing,
        StatusReason::Modified,
        StatusReason::Incomplete,
        StatusReason::OldFormat,
        StatusReason::UnreadableIndex,
        StatusReason::Internal,
        StatusReason::NoMailFiles,
        StatusReason::TooManyFiles,
        StatusReason::NotEnoughDiskSpace,
    ];

    /// English `status_message` of the reason (`MSG_*`).
    pub fn message(self) -> &'static str {
        match self {
            StatusReason::Cancelled => MSG_CANCELLED,
            StatusReason::Missing => MSG_MISSING,
            StatusReason::Modified => MSG_MODIFIED,
            StatusReason::Incomplete => MSG_INCOMPLETE,
            StatusReason::OldFormat => MSG_OLD_FORMAT,
            StatusReason::UnreadableIndex => MSG_UNREADABLE_INDEX,
            StatusReason::Internal => MSG_INTERNAL,
            StatusReason::NoMailFiles => MSG_NO_MAIL_FILES,
            StatusReason::TooManyFiles => MSG_TOO_MANY_FILES,
            StatusReason::NotEnoughDiskSpace => MSG_NOT_ENOUGH_DISK_SPACE,
        }
    }

    /// Reason whose `MSG_*` text is exactly `message` (an error message that went through an
    /// `AppError`, such as [`MSG_INTERNAL`] after a panic); `None` for any other text.
    fn from_message(message: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|r| r.message() == message)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MailboxStatus {
    /// Indexing in progress (`progress` filled in).
    Indexing,
    Ready,
    /// File not found when reopening.
    Missing,
    /// File modified since indexing (different size/mtime).
    Stale,
    Error,
}

/// View of a mailbox sent to the frontend.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailboxInfo {
    pub id: String,
    /// Source path as opened by the user (mbox file, message file or folder), never the import.
    pub path: String,
    /// File name without extension (folder name for a `folder`).
    pub name: String,
    /// Source of the mailbox (v0.5; missing in an older registry = `mbox`).
    #[serde(default)]
    pub kind: MailboxKind,
    /// Size of the file (total size of the mail files for a `folder`).
    pub size_bytes: u64,
    /// mtime of the file, Unix seconds (newest mail file for a `folder`).
    pub modified_at: i64,
    pub status: MailboxStatus,
    /// English text of the status (logs, fallback display).
    pub status_message: Option<String>,
    /// Stable reason, set whenever `status_message` is one of the `MSG_*` texts, `None`
    /// otherwise.
    #[serde(default)]
    pub status_reason: Option<StatusReason>,
    pub message_count: u64,
    pub error_count: u64,
    pub indexed_at: Option<i64>,
    pub date_min: Option<i64>,
    pub date_max: Option<i64>,
    pub labels: Vec<LabelCount>,
    /// Filled in during indexing: `indexing` status, or `ready` while reindexing a still valid
    /// index (the old index stays browsable until it is replaced).
    pub progress: Option<IndexingProgress>,
    /// Number of files of a selection (several message files opened at once, `folder` kind),
    /// `None` otherwise: tells a selection from the whole folder, which has the same name.
    #[serde(default)]
    pub selected_files: Option<u64>,
    /// Warnings about the source (v0.8): `takeout_split_part` for a single part of a split
    /// Takeout export. Derived from the source, never stored.
    #[serde(default)]
    pub warnings: Vec<Warning>,
    /// Entries of an `archive_zip` mailbox, in join order (v0.8; empty for every other kind):
    /// tells the mailboxes of one archive, and a joined split export, apart.
    #[serde(default)]
    pub archive_parts: Vec<ArchivePart>,
    /// Preparation for meaning search (local model); `None` when the model is
    /// not installed.
    #[serde(default)]
    pub semantic: Option<crate::model::SemanticInfo>,
    /// Bookkeeping of an imported source (never sent to the frontend).
    #[serde(skip)]
    pub source: SourceState,
}

/// Internal state of the source of a mailbox, kept with its [`MailboxInfo`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceState {
    /// Number of mail files of the source (1 for a file).
    pub files: u64,
    /// Folder layout of a Maildir source ([`SourceSignature::layout`]).
    pub layout: u64,
    /// Files of a selection (several message files opened at once), empty otherwise.
    pub members: Arc<Vec<PathBuf>>,
    /// Signature of the imported mbox file the index was built from (imported kinds).
    pub import: Option<DataSignature>,
    /// Entries of an `archive_zip` source (v0.8).
    pub archive: Option<Arc<ArchiveSource>>,
}

impl Default for SourceState {
    fn default() -> Self {
        SourceState {
            files: 1,
            layout: 0,
            members: Arc::default(),
            import: None,
            archive: None,
        }
    }
}

/// Persisted metadata (`mailboxes.json` and `indexes/<id>/mailbox-meta.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailboxMeta {
    pub id: String,
    pub path: String,
    pub size_bytes: u64,
    pub modified_at: i64,
    pub message_count: u64,
    pub error_count: u64,
    pub indexed_at: i64,
    /// Version of the application that built the index (informative).
    pub app_version: String,
    /// [`INDEX_FORMAT_VERSION`] of the index (missing = 0: index older than v0.2).
    #[serde(default)]
    pub index_format: u32,
    /// Source of the mailbox (v0.5; missing = `mbox`). For the other kinds, `path` is the
    /// source, `size_bytes` / `modified_at` its signature, and the messages are read from
    /// `imports/<id>.mbox`.
    #[serde(default)]
    pub kind: MailboxKind,
    /// Number of mail files of the source, part of its signature (missing = 1).
    #[serde(default = "one")]
    pub source_files: u64,
    /// Folder layout of a Maildir source, part of its signature
    /// ([`SourceSignature::layout`]; v0.8, omitted when 0).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub source_layout: u64,
    /// Several message files opened at once (`folder` kind): their list is kept in
    /// `imports/<id>.members.json` ([`crate::import::members_path`]), not here, so that the
    /// registry stays small.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub selection: bool,
    /// Signature of the imported mbox file the index was built from (imported kinds).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub import: Option<DataSignature>,
    /// Name and entries of an `archive_zip` source (v0.8; omitted for the other kinds).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub archive: Option<ArchiveSource>,
}

fn one() -> u64 {
    1
}

fn is_zero(n: &u64) -> bool {
    *n == 0
}

impl MailboxMeta {
    /// Signature of the source recorded in this metadata.
    pub fn source_signature(&self) -> SourceSignature {
        SourceSignature {
            size: self.size_bytes,
            mtime: self.modified_at,
            files: self.source_files,
            layout: self.source_layout,
        }
    }

    /// File the messages are read from: the mbox file itself, or the import of the source.
    pub fn data_path(&self, data_dir: &Path) -> PathBuf {
        if self.kind.is_imported() {
            crate::import::import_path(data_dir, &self.id)
        } else {
            PathBuf::from(&self.path)
        }
    }
}

/// Mailbox loaded in memory.
pub struct MailboxEntry {
    pub info: MailboxInfo,
    pub index: Option<Arc<MailboxIndex>>,
    /// Token of the running indexing job (also used to recognise a replaced job).
    pub cancel: Option<Arc<AtomicBool>>,
}

/// Recipient of the backend → frontend events.
pub trait Emitter: Send + Sync {
    /// `indexing-progress` event.
    fn emit_progress(&self, progress: &IndexingProgress);
    /// `mailbox-updated` event.
    fn emit_mailbox(&self, mailbox: &MailboxInfo);
    /// `people-progress` event (v0.13); ignored unless implemented.
    fn emit_people_progress(&self, _progress: &PeopleProgress) {}
}

/// Payload of the `people-progress` event (v0.13): `done` of `total` documents scanned by the
/// first computation of the people directory of a mailbox.
#[derive(Debug, Clone, Serialize)]
pub struct PeopleProgress {
    pub mailbox_id: String,
    pub done: u64,
    pub total: u64,
}

/// Emitter that ignores everything (openings at startup without a window, tests).
pub struct NoopEmitter;

impl Emitter for NoopEmitter {
    fn emit_progress(&self, _progress: &IndexingProgress) {}
    fn emit_mailbox(&self, _mailbox: &MailboxInfo) {}
}

type JobLocks = HashMap<String, Arc<Mutex<()>>>;

/// Global queue of indexing jobs: at most [`MAX_CONCURRENT_INDEXING`] at the same time, served
/// in order of arrival (tickets, LC-3). Waits on a condition variable (no polling), woken up
/// when a slot is released or by [`IndexingQueue::wake`] after a cancellation; a cancelled
/// ticket leaves the queue without blocking it.
/// Lock order: the queue lock is never held while taking another lock.
#[derive(Default)]
struct IndexingQueue {
    state: Mutex<QueueState>,
    changed: Condvar,
}

#[derive(Default)]
struct QueueState {
    /// Running jobs (occupied slots).
    running: usize,
    /// Next ticket handed out.
    next_ticket: u64,
    /// Waiting tickets, in order of arrival.
    waiting: VecDeque<u64>,
}

impl QueueState {
    fn has_free_slot(&self) -> bool {
        self.running < MAX_CONCURRENT_INDEXING
    }
}

/// Slot obtained in [`IndexingQueue`], given back when dropped.
struct QueuePermit {
    queue: Arc<IndexingQueue>,
}

impl IndexingQueue {
    fn lock(&self) -> MutexGuard<'_, QueueState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Should a new job wait (slots occupied or jobs already waiting)?
    fn is_full(&self) -> bool {
        let state = self.lock();
        !state.has_free_slot() || !state.waiting.is_empty()
    }

    /// Obtains a slot, waiting for its turn if needed; `on_wait` is called (without holding the
    /// lock) before starting to wait. `None` if `cancel` is (or becomes) set.
    fn acquire(
        self: &Arc<Self>,
        cancel: &AtomicBool,
        on_wait: impl FnOnce(),
    ) -> Option<QueuePermit> {
        let ticket = {
            let mut state = self.lock();
            if cancel.load(Ordering::SeqCst) {
                return None;
            }
            if state.has_free_slot() && state.waiting.is_empty() {
                state.running += 1;
                return Some(QueuePermit {
                    queue: Arc::clone(self),
                });
            }
            let ticket = state.next_ticket;
            state.next_ticket += 1;
            state.waiting.push_back(ticket);
            ticket
        };
        on_wait();
        let mut state = self.lock();
        loop {
            if cancel.load(Ordering::SeqCst) {
                state.waiting.retain(|t| *t != ticket);
                // This ticket was perhaps at the head: the next one can go.
                self.changed.notify_all();
                return None;
            }
            if state.has_free_slot() && state.waiting.front() == Some(&ticket) {
                state.waiting.pop_front();
                state.running += 1;
                // Another slot may be free for the next ticket.
                self.changed.notify_all();
                return Some(QueuePermit {
                    queue: Arc::clone(self),
                });
            }
            state = self
                .changed
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// Waits while every slot is taken or jobs are waiting (an embedding job lets the indexing
    /// go first); returns at once when `cancel` is set. Woken like the indexing jobs.
    fn wait_for_room(&self, cancel: &AtomicBool) {
        let mut state = self.lock();
        while !cancel.load(Ordering::SeqCst)
            && (!state.has_free_slot() || !state.waiting.is_empty())
        {
            state = self
                .changed
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// Wakes up the waiting jobs (call it after setting a cancellation token: the lock taken
    /// here guarantees that no wake-up is lost).
    fn wake(&self) {
        let _state = self.lock();
        self.changed.notify_all();
    }
}

impl Drop for QueuePermit {
    fn drop(&mut self) {
        let mut state = self.queue.lock();
        state.running = state.running.saturating_sub(1);
        self.queue.changed.notify_all();
    }
}

/// Index substitutions in progress (end of a reindexing, R5): the entry is detached from the
/// old index while the new one is moved into place and opened. Reads of the current index
/// ([`AppState::get_index`], annotations) wait for the end of the substitution instead of
/// failing with "mailbox not ready". Lock order: `promotions` → `mailboxes` (never the
/// reverse).
#[derive(Default)]
struct IndexPromotions {
    state: Mutex<PromotionState>,
    changed: Condvar,
}

#[derive(Default)]
struct PromotionState {
    /// Mailboxes whose index is being substituted.
    pending: HashSet<String>,
    /// Reads waiting for a substitution (observability and tests).
    waiters: usize,
}

impl IndexPromotions {
    fn lock(&self) -> MutexGuard<'_, PromotionState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Lock of the state, once any substitution in progress for `mailbox_id` is over.
    fn wait_idle(&self, mailbox_id: &str) -> MutexGuard<'_, PromotionState> {
        let mut state = self.lock();
        if state.pending.contains(mailbox_id) {
            state.waiters += 1;
            self.changed.notify_all();
            while state.pending.contains(mailbox_id) {
                state = self
                    .changed
                    .wait(state)
                    .unwrap_or_else(PoisonError::into_inner);
            }
            state.waiters -= 1;
        }
        state
    }
}

/// Substitution in progress, completed (and the reads woken up) when dropped.
struct PromotionGuard {
    promotions: Arc<IndexPromotions>,
    mailbox_id: String,
}

impl Drop for PromotionGuard {
    fn drop(&mut self) {
        let mut state = self.promotions.lock();
        state.pending.remove(&self.mailbox_id);
        self.promotions.changed.notify_all();
    }
}

/// Activity counter of the state (v0.10): the number of live [`ActivityGuard`]s. A guard is moved
/// into every thread the state spawns (indexing jobs, source checks, the model install) and held
/// by the embedding worker while its queue is not empty or a job runs, so that
/// [`AppState::wait_idle`] can tell when every job is over (events cannot: a reused index or an
/// unchanged semantic state emits nothing). Linked jobs hand over without the counter touching
/// zero: the next guard is taken before the previous one is dropped.
/// Lock order: the counter lock is never held while taking another lock.
#[derive(Default)]
struct Activity {
    count: Mutex<usize>,
    idle: Condvar,
}

impl Activity {
    fn lock(&self) -> MutexGuard<'_, usize> {
        self.count.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A new guard (the counter goes up at once, on the calling thread).
    fn begin(self: &Arc<Self>) -> ActivityGuard {
        *self.lock() += 1;
        ActivityGuard {
            activity: Arc::clone(self),
        }
    }

    /// Live guards (tests).
    #[cfg(test)]
    fn count(&self) -> usize {
        *self.lock()
    }

    /// Blocks until no guard is alive; `false` when `deadline` passed first.
    fn wait_idle(&self, deadline: Option<std::time::Instant>) -> bool {
        let mut count = self.lock();
        while *count > 0 {
            match deadline {
                None => {
                    count = self
                        .idle
                        .wait(count)
                        .unwrap_or_else(PoisonError::into_inner);
                }
                Some(deadline) => {
                    let now = std::time::Instant::now();
                    if now >= deadline {
                        return false;
                    }
                    count = self
                        .idle
                        .wait_timeout(count, deadline - now)
                        .unwrap_or_else(PoisonError::into_inner)
                        .0;
                }
            }
        }
        true
    }
}

/// One unit of activity of [`Activity`], released when dropped.
pub(crate) struct ActivityGuard {
    activity: Arc<Activity>,
}

impl Drop for ActivityGuard {
    fn drop(&mut self) {
        let mut count = self.activity.lock();
        *count = count.saturating_sub(1);
        if *count == 0 {
            self.activity.idle.notify_all();
        }
    }
}

/// Loaded annotations of a mailbox and the index for which their keys are resolved.
struct AnnotationSlot {
    store: AnnotationStore,
    /// Index for which `store` is resolved (weak: does not prevent it from being closed).
    resolved_for: Option<Weak<MailboxIndex>>,
    /// Mailbox removed: no more reads or writes.
    removed: bool,
}

type AnnotationSlots = HashMap<String, Arc<Mutex<AnnotationSlot>>>;

#[derive(Default, Clone)]
pub struct AppState {
    pub data_dir: PathBuf,
    pub mailboxes: Arc<Mutex<HashMap<String, MailboxEntry>>>,
    /// Temporary directory of opened attachments (empty → system temporary directory).
    temp_dir: PathBuf,
    /// One lock per mailbox, held during any operation that writes/deletes its index.
    job_locks: Arc<Mutex<JobLocks>>,
    /// Recipient of spontaneous status changes (file modified or gone, detected while reading a
    /// message), outside any command that provides its own emitter.
    status_emitter: Arc<OnceLock<Arc<dyn Emitter>>>,
    /// `true` if `mailboxes.json` was read and parsed successfully by [`AppState::load`].
    registry_loaded: Arc<AtomicBool>,
    /// Annotations per mailbox, loaded on first use. Lock order: `annotations` → `mailboxes`
    /// allowed (never the reverse); no `AnnotationSlot` is locked while `mailboxes` or
    /// `annotations` is held.
    annotations: Arc<Mutex<AnnotationSlots>>,
    /// Queue of indexing jobs (at most [`MAX_CONCURRENT_INDEXING`] at the same time).
    indexing_queue: Arc<IndexingQueue>,
    /// Index substitutions in progress (see [`IndexPromotions`]).
    promotions: Arc<IndexPromotions>,
    /// User settings (`settings.json`), restored by [`AppState::load`].
    settings: Arc<Mutex<Settings>>,
    /// `settings.json` exists but could not be read at startup: the automatic writes of the local
    /// model keep their changes in memory instead of saving defaults over the user's file, until
    /// a user action saves the settings.
    settings_unparsed: Arc<AtomicBool>,
    /// Background checks of folder sources (see [`AppState::schedule_source_check`]).
    source_checks: Arc<Mutex<HashMap<String, SourceCheckSlot>>>,
    /// Export destinations: chosen in the native "Save as" dialog (accepted once by
    /// `export_messages_to_file`), and written (may be revealed) during this session.
    export_paths: Arc<Mutex<ExportPaths>>,
    /// Reads the free space of the data directory before and during an extraction (v0.8);
    /// `None`: the real one ([`crate::import::disk::system_probe`]).
    free_space: Option<FreeSpaceProbe>,
    /// Space promised to the extractions in progress (v0.8): counted as used by every check.
    disk_reservations: crate::import::disk::Reservations,
    /// Local model: install, embedding jobs, meaning search.
    semantic: Arc<semantic::SemanticRuntime>,
    /// Jobs and threads in progress (see [`Activity`]).
    activity: Arc<Activity>,
    /// `true` when ready mailboxes are not prepared for AI search on their own (see
    /// [`AppState::set_auto_embedding`]; stored negated so that the default is "on").
    no_auto_embedding: Arc<AtomicBool>,
    /// Set by [`AppState::cancel_all`] and never cleared: work registered afterwards starts
    /// already cancelled (see [`AppState::cancel_token`]).
    cancelled: Arc<AtomicBool>,
    /// Result of the last successful update check of this session (`check_for_update` or
    /// `startup_update_check`), `None` before the first one.
    #[cfg(feature = "gui")]
    last_update_check: Arc<Mutex<Option<crate::update::UpdateCheck>>>,
    /// Called by [`AppState::remove`] just before it takes the cross-process lock of the
    /// annotations of the mailbox (tests).
    #[cfg(test)]
    annotations_lock_hook: Option<AnnotationsLockHook>,
}

/// See `AppState::annotations_lock_hook` (tests): called with the id of the mailbox.
#[cfg(test)]
type AnnotationsLockHook = Arc<dyn Fn(&str) + Send + Sync>;

/// See [`AppState::remember_export_destination`].
#[derive(Debug, Default)]
struct ExportPaths {
    picked: HashSet<PathBuf>,
    written: HashSet<PathBuf>,
}

/// Result of [`AppState::check_source_now`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceCheck {
    /// The source matches its index: nothing to do.
    Unchanged,
    /// A job rebuilds the index (started by the check, or already running): wait for idle.
    Reindexing,
    /// The source is gone: the mailbox is now `missing`.
    Missing,
}

/// Last check of a folder source (background, or synchronous through
/// [`AppState::check_source_now`]).
struct SourceCheckSlot {
    /// Set to stop the walk (mailbox removed).
    cancel: Arc<AtomicBool>,
    running: bool,
    started: std::time::Instant,
}

/// Full message for the reading pane.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessageDetail {
    pub summary: MessageSummary,
    pub bcc: Vec<Address>,
    pub reply_to: Vec<Address>,
    pub in_reply_to: Option<String>,
    pub references: Vec<String>,
    pub date_raw: Option<String>,
    pub headers: Vec<Header>,
    pub text_body: Option<String>,
    /// Raw HTML (not sanitised: the frontend goes through DOMPurify + sandboxed iframe).
    pub html_body: Option<String>,
    pub attachments: Vec<Attachment>,
    /// Inline images (`cid:`) encoded as data URIs, limited to 2 MB each.
    pub inline_images: Vec<InlineImage>,
    /// Other messages of the same thread (ascending date), the current message included.
    pub thread: Vec<MessageSummary>,
    /// Message larger than `mbox::MAX_MESSAGE_BYTES` (64 MiB): headers, body and inline images
    /// only come from its beginning (the UI reports it). `attachments` is read over the whole
    /// message as long as it does not exceed `state::MAX_ATTACHMENT_SCAN_BYTES`.
    #[serde(default)]
    pub truncated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InlineImage {
    pub content_id: String,
    pub mime_type: String,
    pub data_url: String,
}

impl AppState {
    /// Empty state (no disk read). See [`AppState::load`] to restore the registry.
    pub fn new(data_dir: PathBuf) -> Self {
        AppState {
            mailboxes: Arc::new(Mutex::new(HashMap::new())),
            temp_dir: default_attachments_root(),
            job_locks: Arc::new(Mutex::new(HashMap::new())),
            status_emitter: Arc::new(OnceLock::new()),
            registry_loaded: Arc::new(AtomicBool::new(false)),
            annotations: Arc::new(Mutex::new(HashMap::new())),
            indexing_queue: Arc::new(IndexingQueue::default()),
            promotions: Arc::new(IndexPromotions::default()),
            settings: Arc::new(Mutex::new(Settings::default())),
            settings_unparsed: Arc::new(AtomicBool::new(false)),
            source_checks: Arc::new(Mutex::new(HashMap::new())),
            export_paths: Arc::new(Mutex::new(ExportPaths::default())),
            free_space: None,
            disk_reservations: crate::import::disk::Reservations::default(),
            semantic: Arc::new(semantic::SemanticRuntime::new(&data_dir)),
            activity: Arc::new(Activity::default()),
            no_auto_embedding: Arc::new(AtomicBool::new(false)),
            cancelled: Arc::new(AtomicBool::new(false)),
            #[cfg(feature = "gui")]
            last_update_check: Arc::new(Mutex::new(None)),
            #[cfg(test)]
            annotations_lock_hook: None,
            data_dir,
        }
    }

    /// Sets (once) the emitter of spontaneous status changes.
    pub fn set_status_emitter(&self, emitter: Arc<dyn Emitter>) {
        if self.status_emitter.set(emitter).is_err() {
            log::warn!("status emitter already set");
        }
    }

    /// State restored from `mailboxes.json` (`ready` / `missing` / `stale` statuses) and
    /// `settings.json` (defaults if missing or corrupt).
    pub fn load(data_dir: PathBuf) -> Self {
        Self::new(data_dir).restored(false)
    }

    /// [`AppState::load`] for a command line session (v0.10): the settings and the registry are
    /// restored and the recorded model state is reconciled with the disk
    /// ([`AppState::semantic_reconcile`]), but no embedding job is queued.
    pub fn load_headless(data_dir: PathBuf) -> Self {
        Self::new(data_dir).restored(true)
    }

    /// Restores the settings and the registry into this empty state, then the model state
    /// (`headless`: reconciled only, nothing queued).
    fn restored(self, headless: bool) -> Self {
        let (settings, unparsed) = crate::settings::load_checked(&self.data_dir);
        *self.lock_settings() = settings;
        self.settings_unparsed.store(unparsed, Ordering::SeqCst);
        self.restore();
        if headless {
            self.semantic_reconcile();
        } else {
            self.semantic_startup();
        }
        self
    }

    /// Whether mailboxes that become ready (an indexing ends, the model install ends) are
    /// prepared for AI search on their own (default `true`). The command line `--no-embed`
    /// turns it off; [`AppState::queue_embedding`] still works.
    pub fn set_auto_embedding(&self, on: bool) {
        self.no_auto_embedding.store(!on, Ordering::SeqCst);
    }

    fn auto_embedding(&self) -> bool {
        !self.no_auto_embedding.load(Ordering::SeqCst)
    }

    /// Blocks until no job of this state runs any more (indexing, source checks, model install,
    /// embedding queue; see [`Activity`]). `false` when `deadline` passed first; `None` waits
    /// for as long as it takes.
    pub fn wait_idle(&self, deadline: Option<std::time::Instant>) -> bool {
        self.activity.wait_idle(deadline)
    }

    /// Signals every cancellation token: the indexing jobs (running or queued), the source
    /// checks (background and [`AppState::check_source_now`]), the embedding jobs and the model
    /// install, then returns without waiting for any of them: see [`AppState::wait_idle`].
    /// The cancellation is sticky: work registered after this call starts already cancelled
    /// (indexing jobs, source checks, embedding jobs) and a model install is refused
    /// (`AppError::Cancelled`). A command line session ends after it; the app calls it only
    /// when it quits.
    pub fn cancel_all(&self) {
        // Set before the tokens are collected, each under the lock its registration holds: a
        // job registered meanwhile either sees the flag or has its token collected.
        self.cancelled.store(true, Ordering::SeqCst);
        let tokens: Vec<Arc<AtomicBool>> = self
            .lock_map()
            .values()
            .filter_map(|e| e.cancel.clone())
            .collect();
        for cancel in &tokens {
            self.signal_cancel(cancel);
        }
        for check in self.lock_source_checks().values() {
            check.cancel.store(true, Ordering::SeqCst);
        }
        self.stop_embedding_jobs();
        self.cancel_model_install();
    }

    /// Whether [`AppState::cancel_all`] was called.
    fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    /// Cancellation token of new work: already set after [`AppState::cancel_all`]. Created
    /// under the lock that registers the work (the one `cancel_all` takes to collect it).
    fn cancel_token(&self) -> Arc<AtomicBool> {
        Arc::new(AtomicBool::new(self.is_cancelled()))
    }

    /// Live handles of this state: its clones plus the activity guards of running work (each
    /// shares one counter). After [`AppState::shutdown`] or [`AppState::shutdown_interrupted`],
    /// no engine thread holds a clone: 1 when the caller holds the only handle.
    pub fn live_handles(&self) -> usize {
        Arc::strong_count(&self.activity)
    }

    /// One unit of activity held by the caller: a job that does not stop until it is dropped
    /// (tests of the desktop app build: its only caller is in `gui.rs`).
    #[cfg(all(test, feature = "gui"))]
    pub(crate) fn begin_activity(&self) -> ActivityGuard {
        self.activity.begin()
    }

    /// End of a finished session: waits until every job is over (nothing is cancelled), then
    /// stops the embedding worker. On return no engine thread holds a clone of the state:
    /// dropping the caller's handles closes every index (see [`AppState::live_handles`]).
    pub fn shutdown(&self) {
        self.wait_idle(None);
        self.stop_embedding_worker();
    }

    /// End of an interrupted session: [`AppState::cancel_all`], then
    /// [`AppState::shutdown`].
    pub fn shutdown_interrupted(&self) {
        self.cancel_all();
        self.shutdown();
    }

    fn lock_settings(&self) -> MutexGuard<'_, Settings> {
        self.settings.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Current user settings.
    pub fn settings(&self) -> Settings {
        self.lock_settings().clone()
    }

    /// Persists `settings` (atomic write) then keeps them in memory; returns the stored value.
    /// On a write failure, the previous settings stay in force. The MCP policy follows the
    /// backend-owned rules of [`crate::settings::merge_incoming`] (token ignored, generated when
    /// enabling, export directory validated).
    ///
    /// A shared mailbox id is kept only if it is registered or already shared: a stale copy of
    /// the settings held by the frontend can never share a removed mailbox again (its id is a
    /// hash of the path, so reopening the file would expose it silently). Lock order: settings,
    /// then the registry; `remove` drops the registry entry before unsharing, so a concurrent
    /// removal is honoured in either order.
    pub fn set_settings(&self, mut settings: Settings) -> Result<Settings> {
        let mut current = self.lock_settings();
        {
            let map = self.lock_map();
            let stored = &current.mcp.allowed_mailboxes;
            settings
                .mcp
                .allowed_mailboxes
                .retain(|id| map.contains_key(id) || stored.contains(id));
        }
        let rules = crate::settings::ExportDirRules::for_data_dir(&self.data_dir);
        let next = crate::settings::merge_incoming(&current, settings, &rules)?;
        crate::settings::save(&self.data_dir, &next)?;
        self.settings_unparsed.store(false, Ordering::SeqCst);
        *current = next.clone();
        Ok(next)
    }

    /// Replaces the MCP token with a new random one (other settings unchanged), persists and
    /// returns the settings. Every client configuration copied before stops working.
    pub fn regenerate_mcp_token(&self) -> Result<Settings> {
        let mut current = self.lock_settings();
        let mut next = current.clone();
        next.mcp.token = Some(crate::settings::generate_mcp_token()?);
        crate::settings::save(&self.data_dir, &next)?;
        self.settings_unparsed.store(false, Ordering::SeqCst);
        *current = next.clone();
        Ok(next)
    }

    /// Removes `mailbox_id` from the mailboxes shared with the MCP server (the id is a hash of
    /// the path: reopening the same file later must not silently share it again).
    fn unshare_from_mcp(&self, mailbox_id: &str) {
        let mut current = self.lock_settings();
        if !current
            .mcp
            .allowed_mailboxes
            .iter()
            .any(|id| id == mailbox_id)
        {
            return;
        }
        let mut next = current.clone();
        next.mcp.allowed_mailboxes.retain(|id| id != mailbox_id);
        match crate::settings::save(&self.data_dir, &next) {
            Ok(()) => *current = next,
            Err(e) => log::error!("cannot stop sharing {mailbox_id} with the MCP server: {e}"),
        }
    }

    /// Stores `updates.last_checked = now` (owned by the backend: `set_settings` keeps the
    /// stored value) and persists it. The value is kept in memory even when the write fails
    /// (logged), or is skipped because `settings.json` could not be read at startup (so the
    /// defaults never replace the user's file).
    #[cfg(feature = "gui")]
    pub fn set_update_last_checked(&self, now: i64) {
        let mut current = self.lock_settings();
        let mut next = current.clone();
        next.updates.last_checked = Some(now);
        if self.settings_unparsed.load(Ordering::SeqCst) {
            log::warn!(
                "settings.json could not be read: the time of the update check is not saved"
            );
        } else if let Err(e) = crate::settings::save(&self.data_dir, &next) {
            log::warn!("cannot save the time of the update check: {e}");
        }
        *current = next;
    }

    /// Result of the last successful update check of this session.
    #[cfg(feature = "gui")]
    pub fn last_update_check(&self) -> Option<crate::update::UpdateCheck> {
        self.last_update_check
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// One update check through `fetcher` (`check_for_update`): `last_checked` is written
    /// whatever the outcome (a failed request counts as a check), a success is kept as the
    /// last result, an error is returned unchanged.
    #[cfg(feature = "gui")]
    pub(crate) fn run_update_check(
        &self,
        fetcher: &dyn crate::net::Fetcher,
        now: i64,
    ) -> Result<crate::update::UpdateCheck> {
        let result = crate::update::run(fetcher, APP_VERSION, now);
        self.set_update_last_checked(now);
        if let Ok(check) = &result {
            *self
                .last_update_check
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = Some(check.clone());
        }
        result
    }

    /// The startup check (`startup_update_check`): `None` without any request when
    /// [`crate::update::should_check`] says no; otherwise [`AppState::run_update_check`], whose
    /// failure is logged and answers `None`.
    #[cfg(feature = "gui")]
    pub(crate) fn startup_update_check(
        &self,
        fetcher: &dyn crate::net::Fetcher,
        now: i64,
    ) -> Option<crate::update::UpdateCheck> {
        let updates = self.settings().updates;
        if !crate::update::should_check(&updates, now) {
            if updates.check {
                log::info!("update check skipped: checked less than 24 hours ago");
            } else {
                log::info!("update check skipped: off");
            }
            return None;
        }
        match self.run_update_check(fetcher, now) {
            Ok(check) => {
                if check.newer {
                    log::info!("update check: {} is out", check.latest);
                } else {
                    log::info!("update check: {} is current", check.current);
                }
                Some(check)
            }
            Err(e) => {
                log::warn!("update check failed: {e}");
                None
            }
        }
    }

    /// Changes the temporary directory of attachments (tests).
    pub fn with_temp_dir(mut self, temp_dir: PathBuf) -> Self {
        self.temp_dir = temp_dir;
        self
    }

    /// Changes how the free space of the data directory is read (tests).
    pub fn with_free_space(mut self, probe: FreeSpaceProbe) -> Self {
        self.free_space = Some(probe);
        self
    }

    /// See `annotations_lock_hook` (tests).
    #[cfg(test)]
    fn with_annotations_lock_hook(mut self, hook: AnnotationsLockHook) -> Self {
        self.annotations_lock_hook = Some(hook);
        self
    }

    fn free_space_probe(&self) -> FreeSpaceProbe {
        self.free_space
            .clone()
            .unwrap_or_else(crate::import::disk::system_probe)
    }

    /// Stable identifier of a mailbox from its path (canonicalised if possible).
    pub fn mailbox_id_for(path: &Path) -> String {
        let canonical = canonical_path(path).unwrap_or_else(|_| path.to_path_buf());
        let hash = blake3::hash(canonical.to_string_lossy().as_bytes());
        let hex = hash.to_hex();
        hex.as_str().get(..16).unwrap_or(hex.as_str()).to_string()
    }

    pub fn index_dir(&self, mailbox_id: &str) -> PathBuf {
        self.data_dir.join(INDEXES_DIR).join(mailbox_id)
    }

    /// Sentences about the people of a mailbox: outside the index, which is built again.
    pub fn summaries_path(&self, mailbox_id: &str) -> PathBuf {
        self.data_dir
            .join(SUMMARIES_DIR)
            .join(format!("{mailbox_id}.json"))
    }

    /// Directory where the index is built before replacing [`AppState::index_dir`].
    fn staging_dir(&self, mailbox_id: &str) -> PathBuf {
        self.data_dir
            .join(INDEXES_DIR)
            .join(format!("{mailbox_id}{STAGING_SUFFIX}"))
    }

    /// Deletes the directories of `indexes/` and the files of `annotations/` that belong to no
    /// registered mailbox (removed mailbox whose deletion failed, index being built or replaced
    /// during an abrupt shutdown). Call it only at startup, with the instance holding the data
    /// directory lock and no job running yet.
    /// No effect if `mailboxes.json` could not be read (missing or unreadable): indexes are
    /// never deleted on the strength of an unknown registry.
    pub fn cleanup_orphan_indexes(&self) {
        if !self.registry_loaded.load(Ordering::SeqCst) {
            return;
        }
        let known: HashSet<String> = self.lock_map().keys().cloned().collect();
        self.cleanup_orphan_index_dirs(&known);
        self.cleanup_orphan_annotations(&known);
        self.cleanup_orphan_imports(&known);
    }

    /// Deletes from `imports/` the imports of an unknown mailbox and the staging imports left
    /// by an interrupted job.
    fn cleanup_orphan_imports(&self, known: &HashSet<String>) {
        let root = self.data_dir.join(crate::import::IMPORTS_DIR);
        let Ok(entries) = std::fs::read_dir(&root) else {
            return;
        };
        for entry in entries.filter_map(std::result::Result::ok) {
            let name = entry.file_name().to_string_lossy().into_owned();
            let owner = name.split('.').next().unwrap_or_default();
            let orphan = !known.contains(owner);
            let staging = name.ends_with(crate::import::STAGING_IMPORT_SUFFIX);
            if !(orphan || staging) || !entry.path().is_file() {
                continue;
            }
            log::info!("deleting the orphan import {}", entry.path().display());
            remove_file_if_exists(&entry.path());
        }
    }

    fn cleanup_orphan_index_dirs(&self, known: &HashSet<String>) {
        let root = self.data_dir.join(INDEXES_DIR);
        let entries = match std::fs::read_dir(&root) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
            Err(e) => {
                log::warn!("cannot read {}: {e}", root.display());
                return;
            }
        };
        for entry in entries.filter_map(std::result::Result::ok) {
            let name = entry.file_name().to_string_lossy().into_owned();
            if known.contains(&name) {
                continue;
            }
            let path = entry.path();
            log::info!("deleting the orphan index {}", path.display());
            let removed = if path.is_dir() {
                remove_dir_if_exists(&path)
            } else {
                std::fs::remove_file(&path).map_err(AppError::from)
            };
            if let Err(e) = removed {
                log::warn!("cannot delete {}: {e}", path.display());
            }
        }
    }

    /// Deletes from `annotations/` the files of an unknown mailbox (`.bak-*` backups included)
    /// and the temporary files left by an abrupt shutdown.
    fn cleanup_orphan_annotations(&self, known: &HashSet<String>) {
        let root = self.data_dir.join(ANNOTATIONS_DIR);
        let entries = match std::fs::read_dir(&root) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
            Err(e) => {
                log::warn!("cannot read {}: {e}", root.display());
                return;
            }
        };
        for entry in entries.filter_map(std::result::Result::ok) {
            let name = entry.file_name().to_string_lossy().into_owned();
            // Lock files are never deleted (another process may hold them).
            if name.ends_with(crate::annotations::LOCK_SUFFIX) {
                continue;
            }
            // A recent temporary file may be an in-flight write of the MCP server.
            let leftover_tmp = name.starts_with('.')
                && name.ends_with(".tmp")
                && is_older_than(&entry.path(), TEMP_FILE_GRACE);
            let owner = name.split('.').next().unwrap_or_default();
            let orphan = is_valid_mailbox_id(owner) && !known.contains(owner);
            if !(leftover_tmp || orphan) || !entry.path().is_file() {
                continue;
            }
            log::info!("deleting the orphan annotations {}", entry.path().display());
            if let Err(e) = std::fs::remove_file(entry.path()) {
                log::warn!("cannot delete {}: {e}", entry.path().display());
            }
        }
    }

    /// Directory where the attachments opened with the default application are written.
    pub fn attachments_temp_dir(&self) -> PathBuf {
        if self.temp_dir.as_os_str().is_empty() {
            default_attachments_root()
        } else {
            self.temp_dir.clone()
        }
    }

    /// Deletes the temporary attachments of a previous session.
    pub fn cleanup_temp(&self) {
        remove_dir_if_exists(&self.attachments_temp_dir())
            .unwrap_or_else(|e| log::warn!("cannot clean the temporary directory: {e}"));
    }

    // ---------------------------------------------------------------- registry

    /// Opens (registers) a mailbox: an mbox file, a `.eml` / `.emlx` message or a folder of
    /// them ([`crate::import::detect_kind`]; another extension → `unsupported_file`). The index
    /// is reused if it is up to date, otherwise indexing (preceded by the import of a message
    /// source) runs in the background. Returns immediately (`ready` or `indexing`).
    /// An Apple Mail export bundle (`Name.mbox/` folder holding a `mbox` file) opens its inner
    /// mbox file ([`crate::import::apple_mail_export`]).
    pub fn open_mailbox(&self, path: &Path, emitter: Arc<dyn Emitter>) -> Result<MailboxInfo> {
        self.open_mailbox_entry(path, None, emitter)
    }

    /// [`AppState::open_mailbox`] with the entry to open inside a `.zip` archive (v0.8,
    /// `open_mailbox(path, entry)`): required when the archive holds several mailbox entries
    /// (`archive_entry_required`), ignored for any other source.
    pub fn open_mailbox_entry(
        &self,
        path: &Path,
        entry: Option<&str>,
        emitter: Arc<dyn Emitter>,
    ) -> Result<MailboxInfo> {
        let canonical = canonical_or_error(path)?;
        let canonical = crate::import::apple_mail_export(&canonical).unwrap_or(canonical);
        let kind = crate::import::detect_kind(&canonical)?;
        if kind == MailboxKind::ArchiveZip {
            let listing = crate::import::archive::list_archive(&canonical)?;
            let chosen = crate::import::archive::resolve_entry(&listing, entry)?;
            let source = ArchiveSource {
                name: crate::import::archive::single_entry_name(
                    &canonical,
                    &chosen.name,
                    listing.entries.len(),
                ),
                parts: vec![ArchivePart {
                    path: canonical.to_string_lossy().into_owned(),
                    entry: chosen.name.clone(),
                }],
            };
            return self.open_archive_source(source, emitter);
        }
        self.open_source(&canonical, kind, Vec::new(), None, emitter)
    }

    /// Mailbox entries of a `.zip` archive (`list_archive`, v0.8).
    pub fn list_archive(&self, path: &Path) -> Result<crate::import::archive::ArchiveListing> {
        let canonical = canonical_or_error(path)?;
        crate::import::archive::list_archive(&canonical)
    }

    /// Opens every mailbox entry of several `.zip` archives at once (`open_archives`, v0.8):
    /// the parts of a split Takeout export become ONE mailbox named after their base name
    /// ([`crate::import::archive::plan_sources`]). Every path must be a readable archive holding
    /// a mailbox entry, checked before anything is opened. A mailbox that cannot be opened does
    /// not stop the others: the first error is returned after the opened mailboxes are announced
    /// with `mailbox-updated`.
    pub fn open_archives(
        &self,
        paths: &[PathBuf],
        emitter: Arc<dyn Emitter>,
    ) -> Result<Vec<MailboxInfo>> {
        let mut listings = Vec::with_capacity(paths.len());
        for path in paths {
            let canonical = canonical_or_error(path)?;
            if crate::import::detect_kind(&canonical)? != MailboxKind::ArchiveZip {
                return Err(crate::import::unsupported_file(
                    canonical.extension().unwrap_or_default(),
                ));
            }
            if listings.iter().any(|(p, _)| *p == canonical) {
                continue;
            }
            let listing = crate::import::archive::list_archive(&canonical)?;
            listings.push((canonical, listing));
        }
        let sources = crate::import::archive::plan_sources(&listings);
        crate::import::archive::check_source_count(sources.len())?;
        let mut opened = Vec::new();
        let mut first_error = None;
        for source in sources {
            let name = source.name.clone();
            match self.open_archive_source(source, Arc::clone(&emitter)) {
                Ok(info) => opened.push(info),
                Err(e) => {
                    log::warn!("{name}: {e}");
                    first_error.get_or_insert(e);
                }
            }
        }
        match first_error {
            None => Ok(opened),
            Some(e) => {
                for info in &opened {
                    emitter.emit_mailbox(info);
                }
                Err(e)
            }
        }
    }

    /// Opens ONE mailbox named `name` with every message of the `mbox` and `archive_zip` mailboxes
    /// `ids`, read again from their files (a message found several times is kept once). The mailboxes
    /// themselves are left as they are: the caller removes them once the new one is ready. The
    /// same mailboxes always give the same new one (no double indexing).
    pub fn join_archives(
        &self,
        ids: &[String],
        name: &str,
        emitter: Arc<dyn Emitter>,
    ) -> Result<MailboxInfo> {
        let known = self.list();
        let mut parts = Vec::new();
        for id in ids {
            let info = known
                .iter()
                .find(|m| m.id == *id)
                .ok_or_else(|| AppError::MailboxNotFound(id.clone()))?;
            match info.kind {
                MailboxKind::Mbox => parts.push(ArchivePart {
                    path: info.path.clone(),
                    entry: String::new(),
                }),
                MailboxKind::ArchiveZip => parts.extend(info.archive_parts.iter().cloned()),
                _ => {
                    return Err(AppError::Other(format!(
                        "\"{}\" is neither an mbox file nor a zip archive and cannot be joined",
                        info.name
                    )));
                }
            }
        }
        let source = crate::import::archive::join_sources(name.trim(), &parts);
        self.open_archive_source(source, emitter)
    }

    /// Opens the `archive_zip` source `source` (one entry, or the parts of a split export),
    /// after checking that its entries can be extracted.
    fn open_archive_source(
        &self,
        source: ArchiveSource,
        emitter: Arc<dyn Emitter>,
    ) -> Result<MailboxInfo> {
        let first = source
            .parts
            .first()
            .map(|part| PathBuf::from(&part.path))
            .ok_or_else(|| AppError::coded(ErrorCode::ArchiveHasNoMailbox, []))?;
        self.open_source(
            &first,
            MailboxKind::ArchiveZip,
            Vec::new(),
            Some(source),
            emitter,
        )
    }

    /// Opens several `.eml` / `.emlx` files as ONE mailbox: a `folder` mailbox on their common
    /// parent folder (its name) that imports only these files. A single file is opened like
    /// [`AppState::open_mailbox`]. A folder among the paths (its name may end in `.eml`) is
    /// opened as its own mailbox, announced with `mailbox-updated`. Another kind of path →
    /// `unsupported_file`, checked before anything is opened; files whose only common folder is
    /// the root of a disk → `files_in_different_folders`. The content of each file is checked
    /// by the import (a file without a header block is counted as an error), not here.
    /// Returns the mailbox of the files (of the first folder when there is no file), or the
    /// first error.
    pub fn open_messages(
        &self,
        paths: &[PathBuf],
        emitter: Arc<dyn Emitter>,
    ) -> Result<MailboxInfo> {
        let mut files = Vec::with_capacity(paths.len());
        let mut folders = Vec::new();
        for path in paths {
            let canonical = canonical_or_error(path)?;
            let kind = crate::import::detect_kind(&canonical)?;
            match kind {
                MailboxKind::Eml | MailboxKind::Emlx => files.push(canonical),
                MailboxKind::Folder | MailboxKind::Maildir => folders.push(canonical),
                MailboxKind::Mbox | MailboxKind::ArchiveZip | MailboxKind::Gzip => {
                    return Err(crate::import::unsupported_file(
                        canonical.extension().unwrap_or_default(),
                    ));
                }
            }
        }
        files.sort();
        files.dedup();
        let parent = match files.as_slice() {
            [] | [_] => None,
            _ => Some(
                crate::import::common_parent(&files)
                    .ok_or_else(|| AppError::coded(ErrorCode::FilesInDifferentFolders, []))?,
            ),
        };
        let mut first_error = None;
        let mut first_folder = None;
        folders.dedup();
        for folder in &folders {
            match self.open_mailbox(folder, Arc::clone(&emitter)) {
                Ok(info) => {
                    emitter.emit_mailbox(&info);
                    first_folder.get_or_insert(info);
                }
                Err(e) => {
                    log::warn!("{}: {e}", folder.display());
                    first_error.get_or_insert(e);
                }
            }
        }
        let opened = match (files.as_slice(), parent) {
            ([], _) => match first_folder {
                Some(info) => Ok(info),
                None => Err(first_error
                    .take()
                    .unwrap_or_else(|| AppError::coded(ErrorCode::NoMailFilesInFolder, []))),
            },
            ([single], _) => crate::import::detect_kind(single).and_then(|kind| {
                self.open_source(single, kind, Vec::new(), None, Arc::clone(&emitter))
            }),
            (_, Some(parent)) => self.open_source(
                &parent,
                MailboxKind::Folder,
                files,
                None,
                Arc::clone(&emitter),
            ),
            (_, None) => Err(AppError::coded(ErrorCode::FilesInDifferentFolders, [])),
        };
        match (opened, first_error) {
            (Ok(info), None) => Ok(info),
            (Ok(info), Some(e)) => {
                emitter.emit_mailbox(&info);
                Err(e)
            }
            (Err(e), _) => Err(e),
        }
    }

    /// Opens the paths received at once from the system (argv, Finder, File > Open menu) the
    /// way the frontend does with the same `open-files` list: in order, one mailbox per path,
    /// except the `.eml` / `.emlx` files when there are two or more, opened together as ONE
    /// mailbox ([`AppState::open_messages`]) at the place of the first one, and the `.zip`
    /// archives when there are two or more, opened together ([`AppState::open_archives`]) at the
    /// place of the first one.
    pub fn open_paths(
        &self,
        paths: &[PathBuf],
        emitter: Arc<dyn Emitter>,
    ) -> Vec<(PathBuf, Result<MailboxInfo>)> {
        let is_message = |p: &PathBuf| p.is_file() && crate::import::message_kind(p).is_some();
        let is_archive = |p: &PathBuf| p.is_file() && crate::import::archive::is_zip_name(p);
        let messages: Vec<PathBuf> = paths.iter().filter(|p| is_message(p)).cloned().collect();
        let archives: Vec<PathBuf> = paths.iter().filter(|p| is_archive(p)).cloned().collect();
        let grouped = messages.len() >= 2;
        let archives_grouped = archives.len() >= 2;
        let mut results = Vec::with_capacity(paths.len());
        for path in paths {
            if grouped && is_message(path) {
                if messages.first() == Some(path) {
                    results.push((
                        path.clone(),
                        self.open_messages(&messages, Arc::clone(&emitter)),
                    ));
                }
                continue;
            }
            if archives_grouped && is_archive(path) {
                if archives.first() == Some(path) {
                    match self.open_archives(&archives, Arc::clone(&emitter)) {
                        Ok(infos) => {
                            results.extend(infos.into_iter().map(|info| (path.clone(), Ok(info))));
                        }
                        Err(e) => results.push((path.clone(), Err(e))),
                    }
                }
                continue;
            }
            results.push((path.clone(), self.open_mailbox(path, Arc::clone(&emitter))));
        }
        results
    }

    /// Registers the source `canonical` of kind `kind` (`members`: selection of a `folder`).
    /// A file is checked at once (a `stat`). A folder is never walked here: it is only probed
    /// for a first mail file ([`crate::import::probe_folder`]); an index already built for it
    /// is reused with the signature it recorded and checked by a background walk, and a new
    /// import lists the folder inside the indexing job (cancellable, with progress).
    fn open_source(
        &self,
        canonical: &Path,
        kind: MailboxKind,
        members: Vec<PathBuf>,
        archive: Option<ArchiveSource>,
        emitter: Arc<dyn Emitter>,
    ) -> Result<MailboxInfo> {
        let selection = !members.is_empty();
        let archive = archive.map(Arc::new);
        let id = match &archive {
            Some(archive) => archive_id(&archive.parts),
            None if selection => selection_id(canonical, &members),
            None => Self::mailbox_id_for(canonical),
        };
        // Size of a compressed source once extracted (checked against the free space before an
        // extraction).
        let mut expected = None;
        let signature = match kind {
            MailboxKind::Folder => {
                if selection {
                    require_folder(canonical)?;
                } else {
                    crate::import::probe_folder(canonical)?;
                }
                None
            }
            MailboxKind::Maildir => {
                crate::import::maildir::probe(canonical)?;
                None
            }
            MailboxKind::ArchiveZip => {
                let parts = archive
                    .as_ref()
                    .map(|a| a.parts.as_slice())
                    .unwrap_or_default();
                expected = Some(crate::import::archive::check_parts(parts)?);
                Some(crate::import::archive::parts_signature(parts)?)
            }
            MailboxKind::Gzip => {
                expected = Some(crate::import::archive::gzip_size_hint(canonical)?);
                Some(crate::import::source_signature(
                    canonical,
                    kind,
                    &[],
                    &AtomicBool::new(false),
                )?)
            }
            MailboxKind::Eml | MailboxKind::Emlx => {
                crate::import::check_message_file(canonical, kind)?;
                Some(crate::import::source_signature(
                    canonical,
                    kind,
                    &[],
                    &AtomicBool::new(false),
                )?)
            }
            MailboxKind::Mbox => {
                crate::import::check_mbox_file(canonical)?;
                Some(crate::import::source_signature(
                    canonical,
                    kind,
                    &[],
                    &AtomicBool::new(false),
                )?)
            }
        };
        if selection {
            crate::import::write_members(&self.data_dir, &id, &members)?;
        }
        let source = SourceSpec {
            kind,
            members: Arc::new(members),
            archive,
        };

        let mut map = self.lock_map();
        if let Some(entry) = map.get(&id) {
            let up_to_date = signature.is_none_or(|sig| info_signature(&entry.info) == sig);
            match entry.info.status {
                MailboxStatus::Indexing => return Ok(entry.info.clone()),
                MailboxStatus::Ready if up_to_date && entry.index.is_some() => {
                    let info = entry.info.clone();
                    drop(map);
                    if kind.is_folder() {
                        // Opened again on purpose: a changed folder is imported again.
                        self.schedule_source_check(&id, true, Some(emitter));
                    }
                    return Ok(info);
                }
                _ => {}
            }
        }

        let known = map.contains_key(&id);
        // A folder not registered yet: the signature recorded with its index on disk stands for
        // it until the background check.
        let signature = signature.or_else(|| {
            (!known)
                .then(|| read_meta(&self.index_dir(&id)).map(|meta| meta.source_signature()))
                .flatten()
        });
        let reused = match signature {
            Some(sig) => self.try_reuse_index(&id, canonical, kind, sig, &source.members),
            None => Err(StatusReason::Incomplete),
        };
        // A compressed source to extract must fit on the disk; refused before anything is
        // registered or adopted.
        if let (Err(_), Some(expected)) = (&reused, expected) {
            crate::import::disk::check_before(
                &self.free_space_probe(),
                &self.data_dir,
                expected,
                &self.disk_reservations,
            )?;
        }
        if let (false, Some(sig)) = (known, signature) {
            self.adopt_annotations(&map, &id, sig.size, sig.mtime);
        }
        let (info, check) = match reused {
            Ok((info, index)) => {
                log::info!("{}: existing index reused", canonical.display());
                map.insert(
                    id.clone(),
                    MailboxEntry {
                        info: info.clone(),
                        index: Some(index),
                        cancel: None,
                    },
                );
                (info, kind.is_folder())
            }
            Err(reason) => {
                log::info!("{}: indexing ({})", canonical.display(), reason.message());
                let signature = signature.unwrap_or_default();
                let info = self.start_job(
                    &mut map,
                    &id,
                    canonical,
                    &source,
                    signature,
                    Arc::clone(&emitter),
                    false,
                )?;
                (info, false)
            }
        };
        self.persist(&map);
        drop(map);
        if check {
            self.schedule_source_check(&id, true, Some(emitter));
        }
        Ok(info)
    }

    /// Known mailboxes, sorted by name.
    pub fn list(&self) -> Vec<MailboxInfo> {
        let map = self.lock_map();
        let mut out: Vec<MailboxInfo> = map.values().map(|e| e.info.clone()).collect();
        out.sort_by(|a, b| {
            a.name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then_with(|| a.path.cmp(&b.path))
        });
        out
    }

    /// Forgets the mailbox: cancels its indexing, deletes its index and its persisted entry.
    /// Blocks until the possible indexing job is over (it stops at the next batch).
    pub fn remove(&self, mailbox_id: &str) -> Result<()> {
        let entry = {
            let mut map = self.lock_map();
            let entry = map
                .remove(mailbox_id)
                .ok_or_else(|| AppError::MailboxNotFound(mailbox_id.to_string()))?;
            self.persist(&map);
            entry
        };
        if let Some(cancel) = &entry.cancel {
            self.signal_cancel(cancel);
        }
        if let Some(check) = self.lock_source_checks().remove(mailbox_id) {
            check.cancel.store(true, Ordering::SeqCst);
        }
        // The embedding job (if any) stops at its next batch, before the index is deleted.
        self.cancel_embedding_job(mailbox_id);
        let signature = (entry.info.size_bytes, entry.info.modified_at);
        drop(entry);
        let lock = self.job_lock(mailbox_id);
        let _guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
        for dir in [self.index_dir(mailbox_id), self.staging_dir(mailbox_id)] {
            // On Windows, an index still opened by a running search cannot be deleted: the
            // mailbox is forgotten anyway, and the remaining (orphan) directory is deleted at
            // the next startup (`cleanup_orphan_indexes`).
            if let Err(e) = remove_dir_if_exists(&dir) {
                log::warn!(
                    "cannot delete {} ({e}): postponed to the next startup",
                    dir.display()
                );
            }
        }
        // Imported copy of a message source (any kind: a leftover is never kept).
        for file in [
            crate::import::import_path(&self.data_dir, mailbox_id),
            crate::import::staging_import_path(&self.data_dir, mailbox_id),
            crate::import::members_path(&self.data_dir, mailbox_id),
            self.summaries_path(mailbox_id),
        ] {
            remove_file_if_exists(&file);
        }
        self.remove_annotations(mailbox_id, signature);
        self.unshare_from_mcp(mailbox_id);
        log::info!("mailbox {mailbox_id} removed");
        Ok(())
    }

    /// Forgets the annotations of a removed mailbox and sets their file aside
    /// (`annotations/removed/<id>.<size>.<mtime>.json`, `signature` = size and modification
    /// date of the mbox file) instead of deleting it: removing a `missing` entry after moving
    /// the archive does not destroy the tags and folders (ANN-R2). Taken back by
    /// [`AppState::adopt_annotations`] if a file with the same signature is reopened.
    fn remove_annotations(&self, mailbox_id: &str, signature: (u64, i64)) {
        let slot = self.lock_annotations().remove(mailbox_id);
        // Slot lock held until the move: no concurrent write recreates the file.
        let _guard = slot.as_ref().map(|slot| {
            let mut guard = lock_slot(slot);
            guard.removed = true;
            guard
        });
        let path = self.annotations_path(mailbox_id);
        #[cfg(test)]
        if let Some(hook) = &self.annotations_lock_hook {
            hook(mailbox_id);
        }
        // Cross-process lock (MCP server, command line), taken before looking for the file: a
        // write whose check passed before the registry lost the mailbox holds it, so its file
        // exists once the lock is ours and is set aside; any later write sees the registry
        // without the mailbox and is refused.
        let _file_lock = lock_annotations_target(&path);
        if !path.is_file() {
            return;
        }
        let dest = self
            .removed_annotations_dir()
            .join(format!("{mailbox_id}.{}.{}.json", signature.0, signature.1));
        let moved = std::fs::create_dir_all(self.removed_annotations_dir())
            .and_then(|()| std::fs::rename(&path, &dest));
        match moved {
            Ok(()) => log::info!("annotations of {mailbox_id} set aside: {}", dest.display()),
            Err(e) => {
                log::warn!("cannot set {} aside ({e}): deleting it", path.display());
                if let Err(e) = std::fs::remove_file(&path) {
                    log::warn!("cannot delete {}: {e}", path.display());
                }
            }
        }
    }

    fn removed_annotations_dir(&self) -> PathBuf {
        self.data_dir
            .join(ANNOTATIONS_DIR)
            .join(REMOVED_ANNOTATIONS_DIR)
    }

    /// New mailbox without annotations: takes over those of a moved or renamed file (ANN-R2),
    /// recognised by its signature (size and modification date, preserved by a move): first a
    /// registered mailbox that cannot be found (`missing`), whose annotation file is copied (it
    /// keeps its own); otherwise the annotations set aside when a mailbox was removed (the most
    /// recent ones), moved. The keys (`mid:`, `h:`) do not depend on the path. A failure is
    /// logged, without effect on the opening.
    fn adopt_annotations(
        &self,
        map: &HashMap<String, MailboxEntry>,
        id: &str,
        size: u64,
        mtime: i64,
    ) {
        let target = self.annotations_path(id);
        if target.exists() {
            return;
        }
        let mut moved_from: Vec<&str> = map
            .values()
            .filter(|e| {
                e.info.status == MailboxStatus::Missing
                    && e.info.id != id
                    && e.info.size_bytes == size
                    && e.info.modified_at == mtime
            })
            .map(|e| e.info.id.as_str())
            .collect();
        moved_from.sort_unstable();
        for source_id in moved_from {
            let source = self.annotations_path(source_id);
            let bytes = match std::fs::read(&source) {
                Ok(bytes) => bytes,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => {
                    log::warn!("cannot read {}: {e}", source.display());
                    continue;
                }
            };
            // Original modification date preserved: it dates the last annotation (migration of
            // the position keys, see `migrate_legacy_position_keys`).
            let source_mtime = std::fs::metadata(&source).and_then(|m| m.modified()).ok();
            // Cross-process lock of the target (MCP server writes follow the same protocol).
            let _file_lock = lock_annotations_target(&target);
            if target.exists() {
                return;
            }
            let copied = target
                .parent()
                .map_or(Ok(()), |dir| {
                    std::fs::create_dir_all(dir).map_err(AppError::from)
                })
                .and_then(|()| write_atomic(&target, &bytes));
            if let (Ok(()), Some(time)) = (&copied, source_mtime) {
                let kept = std::fs::File::options()
                    .write(true)
                    .open(&target)
                    .and_then(|file| file.set_modified(time));
                if let Err(e) = kept {
                    log::debug!(
                        "modification date of {} not preserved: {e}",
                        target.display()
                    );
                }
            }
            match copied {
                Ok(()) => {
                    log::info!("annotations of {source_id} (file not found) taken over by {id}")
                }
                Err(e) => log::warn!("cannot take over the annotations of {source_id}: {e}"),
            }
            return;
        }

        let suffix = format!(".{size}.{mtime}.json");
        let Ok(entries) = std::fs::read_dir(self.removed_annotations_dir()) else {
            return;
        };
        let latest = entries
            .filter_map(std::result::Result::ok)
            .filter(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                name.strip_suffix(&suffix).is_some_and(is_valid_mailbox_id)
                    && entry.path().is_file()
            })
            .max_by_key(|entry| entry.metadata().and_then(|m| m.modified()).ok());
        if let Some(entry) = latest {
            let source = entry.path();
            let _file_lock = lock_annotations_target(&target);
            if target.exists() {
                return;
            }
            let restored = target
                .parent()
                .map_or(Ok(()), std::fs::create_dir_all)
                .and_then(|()| std::fs::rename(&source, &target));
            match restored {
                Ok(()) => log::info!(
                    "annotations set aside {} taken over by {id}",
                    source.display()
                ),
                Err(e) => log::warn!("cannot take over {}: {e}", source.display()),
            }
        }
    }

    /// Rebuilds the index (cancels a possible running job).
    pub fn reindex(&self, mailbox_id: &str, emitter: Arc<dyn Emitter>) -> Result<MailboxInfo> {
        let (path, source) = self
            .with_entry(mailbox_id, |entry| {
                (PathBuf::from(&entry.info.path), SourceSpec::of(&entry.info))
            })
            .ok_or_else(|| AppError::MailboxNotFound(mailbox_id.to_string()))?;
        // A folder is not walked here: the job lists it (cancellable), and a folder found empty
        // or too large ends in `error` (`no_mail_files` / `too_many_files`).
        let signature = if source.kind.is_folder() {
            require_folder(&path).map(|()| SourceSignature::default())
        } else {
            current_signature(&path, &source, &AtomicBool::new(false))
        };
        // A compressed source is extracted again: it must still be readable and fit on the disk
        // (the mailbox is left unchanged otherwise).
        if signature.is_ok() {
            let expected = match source.kind {
                MailboxKind::ArchiveZip => Some(crate::import::archive::check_parts(
                    source
                        .archive
                        .as_ref()
                        .map(|a| a.parts.as_slice())
                        .unwrap_or_default(),
                )?),
                MailboxKind::Gzip => Some(crate::import::archive::gzip_size_hint(&path)?),
                _ => None,
            };
            if let Some(expected) = expected {
                crate::import::disk::check_before(
                    &self.free_space_probe(),
                    &self.data_dir,
                    expected,
                    &self.disk_reservations,
                )?;
            }
        }
        let mut map = self.lock_map();
        let entry = map
            .get_mut(mailbox_id)
            .ok_or_else(|| AppError::MailboxNotFound(mailbox_id.to_string()))?;
        let signature = match signature {
            Ok(_) if source.kind.is_folder() => info_signature(&entry.info),
            Ok(sig) => sig,
            Err(e) => {
                entry.info.status = MailboxStatus::Missing;
                set_reason(&mut entry.info, StatusReason::Missing);
                entry.info.progress = None;
                entry.index = None;
                let info = entry.info.clone();
                self.persist(&map);
                drop(map);
                emitter.emit_mailbox(&info);
                return Err(e);
            }
        };
        if let Some(cancel) = entry.cancel.take() {
            self.signal_cancel(&cancel);
        }
        // A still valid index stays browsable during the rebuild and is kept if the rebuild is
        // cancelled or fails: an unchanged mbox file, or any imported source (its messages are
        // read from the import, owned by the app, which is only replaced with the new index).
        let keep_previous = entry.info.status == MailboxStatus::Ready
            && entry.index.is_some()
            && (source.kind.is_imported() || info_signature(&entry.info) == signature);
        if !keep_previous {
            entry.index = None;
        }
        let info = self.start_job(
            &mut map,
            mailbox_id,
            &path,
            &source,
            signature,
            emitter,
            keep_previous,
        )?;
        self.persist(&map);
        Ok(info)
    }

    /// Requests the running indexing to stop (idempotent).
    pub fn cancel(&self, mailbox_id: &str) -> Result<()> {
        let map = self.lock_map();
        let entry = map
            .get(mailbox_id)
            .ok_or_else(|| AppError::MailboxNotFound(mailbox_id.to_string()))?;
        if let Some(cancel) = &entry.cancel {
            self.signal_cancel(cancel);
        }
        Ok(())
    }

    // ---------------------------------------------------------- folder sources

    /// Walks the folder source of a ready mailbox again in a background thread and applies the
    /// result ([`AppState::check_source`]). Without `reimport`: never while a check of the
    /// mailbox is running and, unless `force`, at most once per [`SOURCE_CHECK_INTERVAL`]. With
    /// `reimport` (the mailbox is opened again on purpose): a changed folder is imported again
    /// at once (reindex) instead of becoming `stale`, and a check still running (the walk
    /// started by a search, typically) is cancelled and superseded, so that the opening is never
    /// skipped in silence. Other kinds: no effect (a file is checked on each read).
    pub fn schedule_source_check(
        &self,
        mailbox_id: &str,
        force: bool,
        reimport: Option<Arc<dyn Emitter>>,
    ) {
        let is_folder = self
            .lock_map()
            .get(mailbox_id)
            .is_some_and(|e| e.info.kind.is_folder());
        if !is_folder {
            return;
        }
        let cancel = if reimport.is_some() {
            self.begin_superseding_check(mailbox_id)
        } else {
            match self.begin_source_check(mailbox_id, force) {
                Some(cancel) => cancel,
                None => return,
            }
        };
        let state = self.clone();
        let id = mailbox_id.to_string();
        let job_cancel = Arc::clone(&cancel);
        // A reindex started by the check takes its own guard before this one is dropped.
        let activity = self.activity.begin();
        let spawned = std::thread::Builder::new()
            .name(format!("source-check-{id}"))
            .spawn(move || {
                let _activity = activity;
                // Dropped before the guard: once idle, no clone of the state is left here.
                let state = state;
                state.check_source(&id, &job_cancel, reimport);
                state.end_source_check(&id, &job_cancel);
            });
        if let Err(e) = spawned {
            log::warn!("cannot check the source of {mailbox_id}: {e}");
            self.end_source_check(mailbox_id, &cancel);
        }
    }

    /// Walks the source of every ready folder mailbox, one after the other (started in a
    /// background thread after the registry is restored, which trusts the recorded signatures).
    pub fn check_folder_sources(&self) {
        let ids: Vec<String> = self
            .lock_map()
            .values()
            .filter(|e| e.info.kind.is_folder() && e.index.is_some())
            .map(|e| e.info.id.clone())
            .collect();
        for id in ids {
            if let Some(cancel) = self.begin_source_check(&id, true) {
                self.check_source(&id, &cancel, None);
                self.end_source_check(&id, &cancel);
            }
        }
    }

    /// Token of a new check of `mailbox_id`; `None` if one is running or, unless `force`, ran
    /// less than [`SOURCE_CHECK_INTERVAL`] ago.
    fn begin_source_check(&self, mailbox_id: &str, force: bool) -> Option<Arc<AtomicBool>> {
        let mut checks = self.lock_source_checks();
        if let Some(check) = checks.get(mailbox_id)
            && (check.running || (!force && check.started.elapsed() < SOURCE_CHECK_INTERVAL))
        {
            return None;
        }
        let cancel = self.cancel_token();
        checks.insert(
            mailbox_id.to_string(),
            SourceCheckSlot {
                cancel: Arc::clone(&cancel),
                running: true,
                started: std::time::Instant::now(),
            },
        );
        Some(cancel)
    }

    fn end_source_check(&self, mailbox_id: &str, cancel: &Arc<AtomicBool>) {
        if let Some(check) = self.lock_source_checks().get_mut(mailbox_id)
            && Arc::ptr_eq(&check.cancel, cancel)
        {
            check.running = false;
        }
    }

    /// Compares the folder source of a ready mailbox with the signature its index was built
    /// from (walk outside the registry lock, stopped by `cancel`). Changed: `stale` /
    /// `modified` (or a reindex with `reimport`); gone: `missing`; no mail file left or above the
    /// cap: `error` / `no_mail_files` or `too_many_files`.
    fn check_source(
        &self,
        mailbox_id: &str,
        cancel: &AtomicBool,
        reimport: Option<Arc<dyn Emitter>>,
    ) {
        let checked = {
            let map = self.lock_map();
            map.get(mailbox_id)
                .filter(|e| e.info.kind.is_folder() && e.info.status == MailboxStatus::Ready)
                .and_then(|e| {
                    let index = e.index.clone()?;
                    Some((
                        PathBuf::from(&e.info.path),
                        e.info.kind,
                        Arc::clone(&e.info.source.members),
                        index,
                        info_signature(&e.info),
                    ))
                })
        };
        let Some((path, kind, members, index, recorded)) = checked else {
            return;
        };
        let current = crate::import::source_signature(&path, kind, &members, cancel);
        match current {
            Ok(sig) if sig == recorded => {}
            Ok(sig) => match reimport {
                Some(emitter) => {
                    log::info!("{}: folder changed, imported again", path.display());
                    if let Err(e) = self.reindex(mailbox_id, emitter) {
                        log::warn!("{}: {e}", path.display());
                    }
                }
                None => self.invalidate(
                    mailbox_id,
                    &index,
                    MailboxStatus::Stale,
                    StatusReason::Modified,
                    Some(sig),
                ),
            },
            Err(AppError::Cancelled) => {}
            Err(AppError::Coded {
                code: ErrorCode::NoMailFilesInFolder,
                ..
            }) => {
                self.invalidate(
                    mailbox_id,
                    &index,
                    MailboxStatus::Error,
                    StatusReason::NoMailFiles,
                    None,
                );
            }
            Err(AppError::Coded {
                code: ErrorCode::TooManyFiles,
                ..
            }) => {
                self.invalidate(
                    mailbox_id,
                    &index,
                    MailboxStatus::Error,
                    StatusReason::TooManyFiles,
                    None,
                );
            }
            Err(AppError::Io(e)) if e.kind() == std::io::ErrorKind::NotFound => {
                self.invalidate(
                    mailbox_id,
                    &index,
                    MailboxStatus::Missing,
                    StatusReason::Missing,
                    None,
                );
            }
            Err(e) => log::warn!("cannot check {}: {e}", path.display()),
        }
    }

    /// Compares the source of a mailbox with the signature of its index now, on the calling
    /// thread (v0.10, command line `--update` and `--index`; a folder is walked here, and
    /// [`AppState::cancel_all`] stops the walk with `cancelled`). The source changed, or the
    /// mailbox is `stale`, `error` or `missing` with its source present: a reindex starts
    /// ([`AppState::reindex`]) and `Reindexing` is returned, as it is while a job already runs.
    /// The source is gone: the mailbox becomes `missing` (registry and `mailbox-updated`
    /// through `emitter`). A folder left without mail files, or above the cap, is reindexed: the
    /// job ends in `error` with its reason.
    pub fn check_source_now(
        &self,
        mailbox_id: &str,
        emitter: Arc<dyn Emitter>,
    ) -> Result<SourceCheck> {
        let (path, source, status, running, recorded) = self
            .with_entry(mailbox_id, |e| {
                (
                    PathBuf::from(&e.info.path),
                    SourceSpec::of(&e.info),
                    e.info.status,
                    e.cancel.is_some(),
                    info_signature(&e.info),
                )
            })
            .ok_or_else(|| AppError::MailboxNotFound(mailbox_id.to_string()))?;
        if running || status == MailboxStatus::Indexing {
            return Ok(SourceCheck::Reindexing);
        }
        let cancel = self.begin_superseding_check(mailbox_id);
        let current = current_signature(&path, &source, &cancel);
        self.end_source_check(mailbox_id, &cancel);
        match current {
            Ok(sig) if sig == recorded && status == MailboxStatus::Ready => {
                Ok(SourceCheck::Unchanged)
            }
            Ok(_)
            | Err(AppError::Coded {
                code: ErrorCode::NoMailFilesInFolder | ErrorCode::TooManyFiles,
                ..
            }) => {
                log::info!("{}: source changed, indexed again", path.display());
                self.reindex(mailbox_id, emitter)?;
                Ok(SourceCheck::Reindexing)
            }
            Err(AppError::Io(e)) if e.kind() == std::io::ErrorKind::NotFound => {
                self.mark_missing(mailbox_id, emitter.as_ref());
                Ok(SourceCheck::Missing)
            }
            Err(e) => Err(e),
        }
    }

    /// Registers a check of `mailbox_id` that takes precedence (the synchronous check of
    /// [`AppState::check_source_now`], or the check of a folder opened again on purpose), so
    /// that [`AppState::cancel_all`] reaches it and no background check starts meanwhile; a
    /// check still walking is cancelled, superseded by this one. Released by
    /// [`AppState::end_source_check`].
    fn begin_superseding_check(&self, mailbox_id: &str) -> Arc<AtomicBool> {
        let mut checks = self.lock_source_checks();
        let cancel = self.cancel_token();
        let previous = checks.insert(
            mailbox_id.to_string(),
            SourceCheckSlot {
                cancel: Arc::clone(&cancel),
                running: true,
                started: std::time::Instant::now(),
            },
        );
        if let Some(previous) = previous
            && previous.running
        {
            previous.cancel.store(true, Ordering::SeqCst);
        }
        cancel
    }

    /// The source of `mailbox_id` is gone: `missing` (any job abandoned, index closed),
    /// recorded and announced. No effect when it is already `missing`.
    fn mark_missing(&self, mailbox_id: &str, emitter: &dyn Emitter) {
        let info = {
            let mut map = self.lock_map();
            let Some(entry) = map.get_mut(mailbox_id) else {
                return;
            };
            if entry.info.status == MailboxStatus::Missing && entry.index.is_none() {
                return;
            }
            if let Some(cancel) = entry.cancel.take() {
                self.signal_cancel(&cancel);
            }
            entry.index = None;
            entry.info.status = MailboxStatus::Missing;
            entry.info.progress = None;
            set_reason(&mut entry.info, StatusReason::Missing);
            let info = entry.info.clone();
            self.persist(&map);
            info
        };
        log::warn!("{}: source gone ({mailbox_id})", info.path);
        emitter.emit_mailbox(&info);
    }

    /// Open index of a ready mailbox.
    /// During the substitution that ends a reindexing, waits for the new index.
    pub fn get_index(&self, mailbox_id: &str) -> Result<Arc<MailboxIndex>> {
        self.get_index_stamped(mailbox_id).map(|(index, _)| index)
    }

    /// [`AppState::get_index`] with the `indexed_at` of the index (the one of its
    /// `MailboxMeta`), read together.
    fn get_index_stamped(&self, mailbox_id: &str) -> Result<(Arc<MailboxIndex>, i64)> {
        self.with_entry(mailbox_id, |entry| {
            entry
                .index
                .clone()
                .map(|index| (index, entry.info.indexed_at.unwrap_or(0)))
                .ok_or_else(|| {
                    AppError::coded(
                        ErrorCode::MailboxNotReady,
                        [
                            ("name", entry.info.name.clone()),
                            ("status", status_label(entry.info.status).to_string()),
                        ],
                    )
                })
        })
        .unwrap_or_else(|| Err(AppError::MailboxNotFound(mailbox_id.to_string())))
    }

    /// Applies `f` to the entry of the mailbox (`None` if unknown), after the end of a possible
    /// index substitution in progress (R5).
    fn with_entry<T>(&self, mailbox_id: &str, f: impl FnOnce(&MailboxEntry) -> T) -> Option<T> {
        let _idle = self.promotions.wait_idle(mailbox_id);
        let map = self.lock_map();
        map.get(mailbox_id).map(f)
    }

    // -------------------------------------------------------------- search

    /// Gmail-style search (empty `query` → every message). `limit` bounded to 200.
    pub fn search(
        &self,
        mailbox_id: &str,
        query: &str,
        offset: usize,
        limit: usize,
        sort: Option<SortOrder>,
    ) -> Result<SearchResponse> {
        let index = self.get_index(mailbox_id)?;
        if offset == 0 {
            // A new search on a folder: its source is walked again in the background, at most
            // once per `SOURCE_CHECK_INTERVAL`.
            self.schedule_source_check(mailbox_id, false, None);
        }
        let mut parsed = crate::query::parse(query);
        let warnings = self.resolve_annotation_nodes(mailbox_id, &index, &mut parsed.root)?;
        let opts = SearchOptions {
            offset,
            limit: limit.min(MAX_SEARCH_LIMIT),
            sort: sort.unwrap_or_default(),
            with_snippets: true,
        };
        let mut response = index.search(&parsed, &opts)?;
        for warning in warnings {
            crate::query::push_warning(&mut response.warnings, warning);
        }
        self.decorate(mailbox_id, &index, response.items.iter_mut());
        Ok(response)
    }

    /// Message counts of the results of `query` grouped by `group_by` (v0.6, `get_statistics`):
    /// `tag:` and `folder:` resolved like [`AppState::search`], their warnings added to the
    /// result; `limit` clamped by the index to `1..=MAX_STATS_LIMIT`.
    pub fn statistics(
        &self,
        mailbox_id: &str,
        query: &str,
        group_by: GroupBy,
        limit: usize,
    ) -> Result<Stats> {
        let index = self.get_index(mailbox_id)?;
        let mut parsed = crate::query::parse(query);
        let warnings = self.resolve_annotation_nodes(mailbox_id, &index, &mut parsed.root)?;
        // Months and weekdays in the zone of the `after:` / `before:` bounds of the query.
        let zone = crate::query::ParseContext::local().zone;
        let mut stats = index.statistics(&parsed, group_by, limit, zone)?;
        for warning in warnings {
            crate::query::push_warning(&mut stats.warnings, warning);
        }
        Ok(stats)
    }

    /// People directory of the mailbox (v0.13, `get_people`), filtered, sorted and paged by
    /// `filter`. Served from `people.json` when it was computed from the current index (same
    /// `indexed_at`); otherwise the index is scanned, with a `people-progress` event through
    /// `emitter` at each progress step, and the cache is rewritten (best effort: a write
    /// failure is logged and the result returned anyway).
    pub fn people(
        &self,
        mailbox_id: &str,
        filter: &PeopleFilter,
        emitter: Option<Arc<dyn Emitter>>,
    ) -> Result<PeopleResponse> {
        let (index, indexed_at) = self.get_index_stamped(mailbox_id)?;
        let dir = self.index_dir(mailbox_id);
        if let Some(directory) = people::load_cache(&dir, indexed_at) {
            return Ok(directory.select(filter));
        }
        let mut progress = |done, total| {
            if let Some(emitter) = &emitter {
                emitter.emit_people_progress(&PeopleProgress {
                    mailbox_id: mailbox_id.to_string(),
                    done,
                    total,
                });
            }
        };
        let directory = index.people(indexed_at, &mut progress)?;
        if let Err(e) = people::write_cache(&dir, &directory) {
            log::warn!("people cache of {mailbox_id} not written: {e}");
        }
        Ok(directory.select(filter))
    }

    /// Messages similar to `id` (v0.6, `search_similar`), best first, decorated with their tags
    /// and folders like search results; `limit` clamped by the index to
    /// `1..=MAX_SIMILAR_LIMIT`. Unknown `id`: `MessageNotFound`.
    pub fn similar(&self, mailbox_id: &str, id: u64, limit: usize) -> Result<Vec<MessageSummary>> {
        let index = self.get_index(mailbox_id)?;
        let mut items = self.similar_items(&index, mailbox_id, id, limit)?;
        self.decorate(mailbox_id, &index, items.iter_mut());
        Ok(items)
    }

    /// Sender suggestions (≤ 10).
    pub fn suggest(&self, mailbox_id: &str, prefix: &str) -> Result<Vec<Suggestion>> {
        self.get_index(mailbox_id)?
            .suggest_senders(prefix, SUGGEST_LIMIT)
    }

    // --------------------------------------------------------------- messages

    /// Raw bytes of the message (envelope included), reread from the mbox file.
    pub fn raw_bytes(&self, mailbox_id: &str, id: u64) -> Result<Vec<u8>> {
        self.raw_bytes_capped(mailbox_id, id, u64::MAX)
    }

    /// The message that a stable key designates (`annotations::message_key`), `None` when it is
    /// not in the mailbox any more.
    pub fn message_for_key(&self, mailbox_id: &str, key: &str) -> Result<Option<u64>> {
        let found = self.get_index(mailbox_id)?.ids_for_keys(&[key.to_string()])?;
        Ok(found.first().map(|(id, _)| *id))
    }

    /// Like [`AppState::raw_bytes`], limited to the first `cap` bytes of the message.
    pub(crate) fn raw_bytes_capped(&self, mailbox_id: &str, id: u64, cap: u64) -> Result<Vec<u8>> {
        let ready = self.ready_mailbox(mailbox_id)?;
        let (index, path) = (ready.index, ready.data_path);
        let (offset, length) = index.location(id)?.ok_or(AppError::MessageNotFound(id))?;
        let length = length.min(cap);
        let actual = file_signature(&path);
        // A single message file is checked like an mbox file (a `stat`), so the app and the MCP
        // server agree on its status.
        if let Some((source, expected)) = &ready.source_file {
            match file_signature(source) {
                Ok(sig) if sig == *expected => {}
                Ok((size, mtime)) => {
                    let sig = SourceSignature {
                        size,
                        mtime,
                        files: 1,
                        layout: 0,
                    };
                    self.invalidate(
                        mailbox_id,
                        &index,
                        MailboxStatus::Stale,
                        StatusReason::Modified,
                        Some(sig),
                    );
                    return Err(AppError::coded(
                        ErrorCode::SourceModified,
                        [("path", source.display().to_string())],
                    ));
                }
                Err(AppError::Io(e)) if e.kind() == std::io::ErrorKind::NotFound => {
                    self.invalidate(
                        mailbox_id,
                        &index,
                        MailboxStatus::Missing,
                        StatusReason::Missing,
                        None,
                    );
                    return Err(AppError::Io(e));
                }
                Err(e) => return Err(e),
            }
        }
        if ready.imported {
            // The import (owned by the app) changed or vanished: it is rebuilt by a reindex,
            // started by the frontend as soon as the mailbox is opened (`incomplete`).
            if !matches!((&actual, ready.expected), (Ok(sig), Some(expected)) if *sig == expected) {
                self.invalidate(
                    mailbox_id,
                    &index,
                    MailboxStatus::Stale,
                    StatusReason::Incomplete,
                    None,
                );
                return Err(AppError::coded(
                    ErrorCode::SourceModified,
                    [("path", path.display().to_string())],
                ));
            }
            return read_message_at(&path, offset, length);
        }
        match actual {
            Ok(sig) if Some(sig) == ready.expected => {}
            Ok((size, mtime)) => {
                let sig = SourceSignature {
                    size,
                    mtime,
                    files: 1,
                    layout: 0,
                };
                self.invalidate(
                    mailbox_id,
                    &index,
                    MailboxStatus::Stale,
                    StatusReason::Modified,
                    Some(sig),
                );
                return Err(AppError::coded(
                    ErrorCode::SourceModified,
                    [("path", path.display().to_string())],
                ));
            }
            Err(AppError::Io(e)) if e.kind() == std::io::ErrorKind::NotFound => {
                self.invalidate(
                    mailbox_id,
                    &index,
                    MailboxStatus::Missing,
                    StatusReason::Missing,
                    None,
                );
                return Err(AppError::Io(e));
            }
            Err(e) => return Err(e),
        }
        read_message_at(&path, offset, length)
    }

    /// Source modified (`Stale`, new signature), gone (`Missing`) or no longer importable
    /// (`Error`), discovered while rereading a message or by a background check of a folder:
    /// the index is removed, a possible running job is abandoned, the registry is updated and
    /// `mailbox-updated` is emitted.
    /// No effect if the entry changed in the meantime (index different from `index`).
    fn invalidate(
        &self,
        mailbox_id: &str,
        index: &Arc<MailboxIndex>,
        status: MailboxStatus,
        reason: StatusReason,
        signature: Option<SourceSignature>,
    ) {
        let info = {
            let mut map = self.lock_map();
            let Some(entry) = map.get_mut(mailbox_id) else {
                return;
            };
            if !entry.index.as_ref().is_some_and(|i| Arc::ptr_eq(i, index)) {
                return;
            }
            if let Some(cancel) = entry.cancel.take() {
                self.signal_cancel(&cancel);
            }
            entry.index = None;
            entry.info.status = status;
            entry.info.progress = None;
            set_reason(&mut entry.info, reason);
            if let Some(sig) = signature {
                entry.info.size_bytes = sig.size;
                entry.info.modified_at = sig.mtime;
                entry.info.source.files = sig.files;
                entry.info.source.layout = sig.layout;
            }
            let info = entry.info.clone();
            self.persist(&map);
            info
        };
        log::warn!("{}: {:?} ({})", info.path, info.status, mailbox_id);
        if let Some(emitter) = self.status_emitter.get() {
            emitter.emit_mailbox(&info);
        }
    }

    /// Source of the message (UTF-8 lossy), envelope included.
    pub fn raw_message(&self, mailbox_id: &str, id: u64) -> Result<String> {
        let bytes = self.raw_bytes(mailbox_id, id)?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }

    /// Full message for the reading pane. Bounds (MBX-8): only the first [`MAX_MESSAGE_BYTES`]
    /// bytes of the message are read and parsed, and `text_body` / `html_body` are cut at
    /// [`MAX_DISPLAYED_BODY_BYTES`] ([`TRUNCATION_MARKER`] marker). Longer message: `truncated`,
    /// and attachments listed over the whole message (up to [`MAX_ATTACHMENT_SCAN_BYTES`]) so
    /// that none is invisible (LC-2).
    pub fn get_message(&self, mailbox_id: &str, id: u64) -> Result<MessageDetail> {
        let index = self.get_index(mailbox_id)?;
        let mut summary = index.summary(id)?.ok_or(AppError::MessageNotFound(id))?;
        let length = index.location(id)?.map_or(0, |(_, length)| length);
        let truncated = length > MAX_MESSAGE_BYTES as u64;
        let raw = self.raw_bytes_capped(mailbox_id, id, MAX_MESSAGE_BYTES as u64)?;
        let parsed = parse_message(&raw);
        let inline_images = inline_images(&raw, parsed.html_body.as_deref(), &parsed.attachments);
        let attachments = if truncated && length <= MAX_ATTACHMENT_SCAN_BYTES {
            let all = list_attachments(&self.raw_bytes(mailbox_id, id)?);
            // Same rules as the index (`is_real_attachment`): images displayed in the body excluded.
            let real: Vec<&Attachment> = all.iter().filter(|a| !a.is_inline).collect();
            summary.attachment_count = u32::try_from(real.len()).unwrap_or(u32::MAX);
            summary.has_attachment = !real.is_empty();
            summary.attachment_names = real
                .iter()
                .filter_map(|a| {
                    a.filename
                        .as_deref()
                        .map(str::trim)
                        .filter(|n| !n.is_empty())
                })
                .map(str::to_string)
                .collect();
            all
        } else {
            parsed.attachments
        };
        let mut thread = index.thread(&summary.thread_id, THREAD_LIMIT)?;
        self.decorate(
            mailbox_id,
            &index,
            std::iter::once(&mut summary).chain(thread.iter_mut()),
        );
        Ok(MessageDetail {
            summary,
            bcc: parsed.bcc,
            reply_to: parsed.reply_to,
            in_reply_to: parsed.in_reply_to,
            references: parsed.references,
            date_raw: parsed.date_raw,
            headers: parsed.headers,
            text_body: parsed
                .text_body
                .map(|text| truncate_text_body(text, MAX_DISPLAYED_BODY_BYTES)),
            html_body: parsed
                .html_body
                .map(|html| drop_large_data_urls(html, MAX_DISPLAYED_BODY_BYTES))
                .map(|html| truncate_html_body(html, MAX_DISPLAYED_BODY_BYTES)),
            attachments,
            inline_images,
            thread,
            truncated,
        })
    }

    /// Decoded attachment (`attachment_index` = position in `MessageDetail.attachments`).
    pub fn attachment(
        &self,
        mailbox_id: &str,
        id: u64,
        attachment_index: usize,
    ) -> Result<(Attachment, Vec<u8>)> {
        let raw = self.raw_bytes(mailbox_id, id)?;
        attachment_bytes(&raw, attachment_index)
    }

    /// Saves an attachment where `choose(sanitised name)` says (native "Save as" dialog on the
    /// command side; `None` = cancelled → `Ok(None)`, nothing is written).
    /// The attachment is decoded before `choose` (error without a dialog if it does not exist).
    /// Atomic write (temporary file then rename); the file is marked as downloaded (macOS
    /// quarantine / Windows Mark-of-the-Web). Returns the written path.
    pub fn save_attachment(
        &self,
        mailbox_id: &str,
        id: u64,
        attachment_index: usize,
        choose: impl FnOnce(&str) -> Option<PathBuf>,
    ) -> Result<Option<PathBuf>> {
        let (attachment, bytes) = self.attachment(mailbox_id, id, attachment_index)?;
        let name = sanitize_filename(
            attachment.filename.as_deref(),
            &attachment.mime_type,
            attachment_index,
        );
        let Some(dest) = choose(&name) else {
            return Ok(None);
        };
        write_atomic_with(&dest, &bytes, mark_downloaded_best_effort)?;
        Ok(Some(dest))
    }

    /// Writes an attachment into the temporary directory of the app and returns its path.
    /// Refuses executable or mountable types (to be saved explicitly rather than opened) and
    /// the types that require a confirmation (see
    /// [`AppState::write_attachment_to_temp_confirmed`]).
    pub fn write_attachment_to_temp(
        &self,
        mailbox_id: &str,
        id: u64,
        attachment_index: usize,
    ) -> Result<PathBuf> {
        self.write_attachment_to_temp_confirmed(mailbox_id, id, attachment_index, |_| false)?
            .ok_or_else(|| AppError::coded(ErrorCode::AttachmentOpenDeclined, []))
    }

    /// Like [`AppState::write_attachment_to_temp`], but `confirm(name)` is consulted for the
    /// risky types ([`AttachmentRisk::Confirm`]: archives, documents with macros, HTML…);
    /// `Ok(None)` if the user declines. The written file is marked as downloaded.
    /// An attachment already written identically is reused (no rewrite of a file that may be
    /// open, and locked on Windows, in another application); if the existing file differs,
    /// another directory is used.
    pub fn write_attachment_to_temp_confirmed(
        &self,
        mailbox_id: &str,
        id: u64,
        attachment_index: usize,
        confirm: impl FnOnce(&str) -> bool,
    ) -> Result<Option<PathBuf>> {
        let (attachment, bytes) = self.attachment(mailbox_id, id, attachment_index)?;
        let name = sanitize_filename(
            attachment.filename.as_deref(),
            &attachment.mime_type,
            attachment_index,
        );
        match attachment_risk(&name) {
            AttachmentRisk::Blocked => {
                return Err(AppError::coded(
                    ErrorCode::AttachmentRefused,
                    [("name", name)],
                ));
            }
            AttachmentRisk::Confirm if !confirm(&name) => return Ok(None),
            AttachmentRisk::Confirm | AttachmentRisk::Safe => {}
        }
        let safe_id: String = mailbox_id
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .collect();
        let base = format!("{safe_id}-{id}-{attachment_index}");
        // The root and each folder are private to the user and never symlinks: nobody else can
        // read the attachment, plant a file or swap it before the default application opens it.
        let root = self.attachments_temp_dir();
        ensure_private_dir(&root)?;
        for slot in 0..TEMP_SLOTS {
            let dir_name = if slot == 0 {
                base.clone()
            } else {
                format!("{base}-{slot}")
            };
            let dir = root.join(dir_name);
            let path = dir.join(&name);
            match same_content(&path, &bytes) {
                Ok(Some(true)) => return Ok(Some(path)),
                Ok(Some(false)) => continue,
                Ok(None) => {}
                Err(e) => {
                    log::debug!(
                        "{} unreadable ({e}): trying another directory",
                        path.display()
                    );
                    continue;
                }
            }
            ensure_private_dir(&dir)?;
            write_private_atomic_with(&path, &bytes, mark_downloaded_best_effort)?;
            return Ok(Some(path));
        }
        Err(AppError::coded(
            ErrorCode::TooManyAttachmentVersions,
            [("name", name)],
        ))
    }

    // ----------------------------------------------------------- annotations

    /// Annotation file of a mailbox (`annotations/<id>.json`).
    pub fn annotations_path(&self, mailbox_id: &str) -> PathBuf {
        AnnotationStore::path_for(&self.data_dir, mailbox_id)
    }

    /// Tags and folders of the mailbox. Ready mailbox: `count` = messages resolved in the
    /// index; otherwise the number of annotated keys.
    pub fn get_annotations(&self, mailbox_id: &str) -> Result<AnnotationsView> {
        self.with_annotations(mailbox_id, |slot, _| Ok(slot.store.view(mailbox_id)))
    }

    pub fn create_tag(&self, mailbox_id: &str, name: &str, color: u8) -> Result<AnnotationsView> {
        self.with_annotations(mailbox_id, |slot, _| {
            slot.store.create_tag(name, color)?;
            Ok(slot.store.view(mailbox_id))
        })
    }

    /// `None` = field unchanged.
    pub fn update_tag(
        &self,
        mailbox_id: &str,
        tag_id: &str,
        name: Option<&str>,
        color: Option<u8>,
    ) -> Result<AnnotationsView> {
        self.with_annotations(mailbox_id, |slot, _| {
            slot.store.update_tag(tag_id, name, color)?;
            Ok(slot.store.view(mailbox_id))
        })
    }

    /// Deletes the tag and removes it from every message.
    pub fn delete_tag(&self, mailbox_id: &str, tag_id: &str) -> Result<AnnotationsView> {
        self.with_annotations(mailbox_id, |slot, _| {
            slot.store.delete_tag(tag_id)?;
            Ok(slot.store.view(mailbox_id))
        })
    }

    pub fn create_folder(
        &self,
        mailbox_id: &str,
        name: &str,
        query: Option<&str>,
    ) -> Result<AnnotationsView> {
        self.with_annotations(mailbox_id, |slot, _| {
            slot.store.create_folder(name, query)?;
            Ok(slot.store.view(mailbox_id))
        })
    }

    pub fn rename_folder(
        &self,
        mailbox_id: &str,
        folder_id: &str,
        name: &str,
    ) -> Result<AnnotationsView> {
        self.with_annotations(mailbox_id, |slot, _| {
            slot.store.rename_folder(folder_id, name)?;
            Ok(slot.store.view(mailbox_id))
        })
    }

    /// Deletes the folder and removes it from every message.
    pub fn delete_folder(&self, mailbox_id: &str, folder_id: &str) -> Result<AnnotationsView> {
        self.with_annotations(mailbox_id, |slot, _| {
            slot.store.delete_folder(folder_id)?;
            Ok(slot.store.view(mailbox_id))
        })
    }

    /// Applies `add` then removes `remove` on the messages `ids` (unknown ids ignored; unknown
    /// tag → error, nothing is modified). Ready mailbox required.
    pub fn set_message_tags(
        &self,
        mailbox_id: &str,
        ids: &[u64],
        add: &[String],
        remove: &[String],
    ) -> Result<AnnotationsView> {
        self.with_annotations(mailbox_id, |slot, index| {
            let index = self.ready_index(mailbox_id, index)?;
            let keys = crate::annotations::unique_keys(index.keys_for_ids(ids)?);
            let added = slot.store.set_tags(&keys, add, remove)?;
            resolve_new_keys(slot, &index, &added)?;
            Ok(slot.store.view(mailbox_id))
        })
    }

    /// Adds the messages `ids` to the folder (idempotent; unknown ids ignored).
    pub fn add_to_folder(
        &self,
        mailbox_id: &str,
        folder_id: &str,
        ids: &[u64],
    ) -> Result<AnnotationsView> {
        self.with_annotations(mailbox_id, |slot, index| {
            let index = self.ready_index(mailbox_id, index)?;
            let keys = crate::annotations::unique_keys(index.keys_for_ids(ids)?);
            let added = slot.store.add_to_folder(folder_id, &keys)?;
            resolve_new_keys(slot, &index, &added)?;
            Ok(slot.store.view(mailbox_id))
        })
    }

    /// Removes the messages `ids` from the folder (idempotent).
    pub fn remove_from_folder(
        &self,
        mailbox_id: &str,
        folder_id: &str,
        ids: &[u64],
    ) -> Result<AnnotationsView> {
        self.with_annotations(mailbox_id, |slot, index| {
            let index = self.ready_index(mailbox_id, index)?;
            let keys = crate::annotations::unique_keys(index.keys_for_ids(ids)?);
            slot.store.remove_from_folder(folder_id, &keys)?;
            Ok(slot.store.view(mailbox_id))
        })
    }

    /// Adds to the folder EVERY message matching `query` (`tag:`/`folder:` included).
    /// More than [`FOLDER_ADD_CAP`] results → error, nothing is added.
    pub fn add_search_to_folder(
        &self,
        mailbox_id: &str,
        folder_id: &str,
        query: &str,
    ) -> Result<AnnotationsView> {
        self.add_search_to_folder_capped(mailbox_id, folder_id, query, FOLDER_ADD_CAP)
    }

    fn add_search_to_folder_capped(
        &self,
        mailbox_id: &str,
        folder_id: &str,
        query: &str,
        cap: usize,
    ) -> Result<AnnotationsView> {
        self.with_annotations(mailbox_id, |slot, index| {
            let index = self.ready_index(mailbox_id, index)?;
            match slot.store.data().folders.iter().find(|f| f.id == folder_id) {
                None => return Err(crate::annotations::folder_not_found(folder_id)),
                Some(folder) if !folder.is_static() => {
                    return Err(crate::annotations::dynamic_folder_not_editable(
                        &folder.name,
                    ));
                }
                Some(_) => {}
            }
            let mut parsed = crate::query::parse(query);
            slot.store.resolve_query(&mut parsed.root);
            let pairs = match index.keys_matching(&parsed, cap)? {
                MatchingKeys::Found(pairs) => pairs,
                MatchingKeys::TooMany(total) => {
                    return Err(AppError::coded(
                        ErrorCode::FolderCap,
                        [("count", total.to_string()), ("max", cap.to_string())],
                    ));
                }
            };
            let keys = crate::annotations::unique_keys(pairs);
            let added = slot.store.add_to_folder(folder_id, &keys)?;
            resolve_new_keys(slot, &index, &added)?;
            Ok(slot.store.view(mailbox_id))
        })
    }

    // --------------------------------------------------- dynamic folders (v0.7)

    /// Creates a dynamic folder (saved search) and refreshes it once. More than
    /// [`FOLDER_ADD_CAP`] results: `folder_cap`, nothing is created. Ready mailbox required.
    pub fn create_dynamic_folder(
        &self,
        mailbox_id: &str,
        name: &str,
        query: &str,
    ) -> Result<FolderInfo> {
        self.create_dynamic_folder_capped(mailbox_id, name, query, FOLDER_ADD_CAP)
    }

    fn create_dynamic_folder_capped(
        &self,
        mailbox_id: &str,
        name: &str,
        query: &str,
        cap: usize,
    ) -> Result<FolderInfo> {
        self.with_annotations(mailbox_id, |slot, index| {
            let index = self.ready_index(mailbox_id, index)?;
            let id = slot.store.transact(|s| {
                // `tag:` / `folder:` of the query counted with every membership resolved.
                s.ensure_resolution(&*index)?;
                let id = s.create_dynamic_folder(name, query, |s, q| {
                    crate::annotations::check_folder_cap(s, &index, q, cap)
                })?;
                s.refresh_dynamic_folders(&*index, RefreshScope::Folder(&id), cap)?;
                Ok(id)
            })?;
            crate::annotations::folder_info(&slot.store, mailbox_id, &id)
        })
    }

    /// Replaces the query of a dynamic folder and refreshes it (`folder_not_dynamic` for a
    /// static folder; `folder_cap` above [`FOLDER_ADD_CAP`] results, nothing is changed).
    pub fn set_folder_query(
        &self,
        mailbox_id: &str,
        folder_id: &str,
        query: &str,
    ) -> Result<FolderInfo> {
        self.with_annotations(mailbox_id, |slot, index| {
            let index = self.ready_index(mailbox_id, index)?;
            slot.store.transact(|s| {
                s.ensure_resolution(&*index)?;
                s.set_folder_query(folder_id, query, |s, q| {
                    crate::annotations::check_folder_cap(s, &index, q, FOLDER_ADD_CAP)
                })?;
                s.refresh_dynamic_folders(&*index, RefreshScope::Folder(folder_id), FOLDER_ADD_CAP)
            })?;
            crate::annotations::folder_info(&slot.store, mailbox_id, folder_id)
        })
    }

    /// Runs the query of a dynamic folder again (after the stale folders it depends on). A
    /// failed query is returned in `refresh_error`, not as an error.
    pub fn refresh_dynamic_folder(&self, mailbox_id: &str, folder_id: &str) -> Result<FolderInfo> {
        self.with_annotations(mailbox_id, |slot, index| {
            let index = self.ready_index(mailbox_id, index)?;
            slot.store.dynamic_folder(folder_id)?;
            slot.store.refresh_dynamic_folders(
                &*index,
                RefreshScope::Folder(folder_id),
                FOLDER_ADD_CAP,
            )?;
            crate::annotations::folder_info(&slot.store, mailbox_id, folder_id)
        })
    }

    /// Refreshes the stale dynamic folders (none stale: no lock, no write) and returns every
    /// folder, sorted like [`AnnotationsView::folders`]. A mailbox that is not ready gets its
    /// folders without any refresh.
    pub fn sync_dynamic_folders(&self, mailbox_id: &str) -> Result<Vec<FolderInfo>> {
        self.with_annotations(mailbox_id, |slot, index| {
            if let Some(index) = index
                && slot.store.has_stale_dynamic_folders()
            {
                slot.store
                    .refresh_dynamic_folders(&*index, RefreshScope::Stale, FOLDER_ADD_CAP)?;
            }
            Ok(slot.store.view(mailbox_id).folders)
        })
    }

    /// Number of messages matching `query` (live count of the query dialog), `tag:` and
    /// `folder:` resolved like [`AppState::search`], with the warnings of the search.
    pub fn preview_query_count(&self, mailbox_id: &str, query: &str) -> Result<QueryCount> {
        let index = self.get_index(mailbox_id)?;
        let mut parsed = crate::query::parse(query);
        let annotation_warnings =
            self.resolve_annotation_nodes(mailbox_id, &index, &mut parsed.root)?;
        let opts = SearchOptions {
            offset: 0,
            limit: 0,
            sort: SortOrder::default(),
            with_snippets: false,
        };
        let mut response = index.search(&parsed, &opts)?;
        for warning in annotation_warnings {
            crate::query::push_warning(&mut response.warnings, warning);
        }
        Ok(QueryCount {
            total: response.total,
            warnings: response.warnings,
        })
    }

    // ------------------------------------------------------------- export (v0.7)

    /// Remembers a destination chosen in the native "Save as" dialog: accepted once by
    /// [`AppState::take_export_destination`].
    pub fn remember_export_destination(&self, path: &Path) {
        self.lock_export_paths().picked.insert(path.to_path_buf());
    }

    /// `true` (and forgotten) if `path` was chosen in the "Save as" dialog of this session.
    pub fn take_export_destination(&self, path: &Path) -> bool {
        self.lock_export_paths().picked.remove(path)
    }

    /// `true` if `path` was written by [`AppState::export_to_file`] during this session.
    pub fn was_exported(&self, path: &Path) -> bool {
        self.lock_export_paths().written.contains(path)
    }

    fn lock_export_paths(&self) -> MutexGuard<'_, ExportPaths> {
        self.export_paths
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Writes the messages of `selection` to `dest` as one `.mbox` file or a zip of `.eml`
    /// files (`crate::export`, atomic, replacing an existing file), then marks it as
    /// downloaded. Errors: `export_empty`, `export_too_many`, `export_too_large`,
    /// `export_destination_refused` (see `docs/contracts.md`, "Export to a file").
    pub fn export_to_file(
        &self,
        mailbox_id: &str,
        selection: &ExportSelection,
        format: ExportFormat,
        dest: &Path,
    ) -> Result<ExportOutcome> {
        self.export_to_file_bounded(mailbox_id, selection, format, dest, MAX_EXPORT_BYTES)
    }

    fn export_to_file_bounded(
        &self,
        mailbox_id: &str,
        selection: &ExportSelection,
        format: ExportFormat,
        dest: &Path,
        max_bytes: u64,
    ) -> Result<ExportOutcome> {
        let ids = self.export_ids(mailbox_id, selection)?;
        self.check_export_destination(dest)?;
        let index = self.get_index(mailbox_id)?;
        let items = ids.iter().map(|&id| -> Result<ExportItem> {
            let raw = self.raw_bytes(mailbox_id, id)?;
            let (subject, date) = match format {
                ExportFormat::EmlZip => index
                    .summary(id)?
                    .map(|s| (s.subject, s.date))
                    .unwrap_or_default(),
                ExportFormat::Mbox => (String::new(), None),
            };
            Ok(ExportItem {
                id,
                subject,
                date,
                raw,
            })
        });
        let outcome = crate::export::write_export_bounded(format, items, dest, true, max_bytes)
            .map_err(|e| match e {
                ExportError::TooManyMessages { max } => export_too_many(max),
                ExportError::TooLarge { .. } => AppError::coded(ErrorCode::ExportTooLarge, []),
                ExportError::Exists(_) => AppError::coded(ErrorCode::ExportDestinationRefused, []),
                ExportError::App(e) => e,
            })?;
        if let Err(e) = mark_downloaded_best_effort(&outcome.path) {
            log::warn!("{} not marked as downloaded: {e}", outcome.path.display());
        }
        self.lock_export_paths()
            .written
            .insert(outcome.path.clone());
        log::info!(
            "exported {} messages of {mailbox_id} ({} bytes)",
            outcome.messages,
            outcome.bytes
        );
        Ok(outcome)
    }

    /// Ids of the messages of `selection` that exist, ascending, without duplicates.
    fn export_ids(&self, mailbox_id: &str, selection: &ExportSelection) -> Result<Vec<u64>> {
        let index = self.get_index(mailbox_id)?;
        let mut ids = match selection.resolve()? {
            SelectionRef::Ids(ids) => {
                let mut ids = ids.to_vec();
                ids.sort_unstable();
                ids.dedup();
                if ids.len() > MAX_EXPORT_MESSAGES {
                    return Err(export_too_many(MAX_EXPORT_MESSAGES));
                }
                index
                    .keys_for_ids(&ids)?
                    .into_iter()
                    .map(|(id, _)| id)
                    .collect()
            }
            SelectionRef::Folder(folder_id) => self.with_annotations(mailbox_id, |slot, _| {
                if slot.store.data().folders.iter().all(|f| f.id != folder_id) {
                    return Err(crate::annotations::folder_not_found(folder_id));
                }
                Ok(slot.store.ids_in_folder(folder_id))
            })?,
            SelectionRef::Query(query) => {
                let mut parsed = crate::query::parse(query);
                self.resolve_annotation_nodes(mailbox_id, &index, &mut parsed.root)?;
                match index.keys_matching(&parsed, MAX_EXPORT_MESSAGES)? {
                    MatchingKeys::TooMany(_) => return Err(export_too_many(MAX_EXPORT_MESSAGES)),
                    MatchingKeys::Found(pairs) => pairs.into_iter().map(|(id, _)| id).collect(),
                }
            }
        };
        ids.sort_unstable();
        ids.dedup();
        if ids.is_empty() {
            return Err(AppError::coded(ErrorCode::ExportEmpty, []));
        }
        if ids.len() > MAX_EXPORT_MESSAGES {
            return Err(export_too_many(MAX_EXPORT_MESSAGES));
        }
        Ok(ids)
    }

    /// `export_destination_refused` unless `dest` is an absolute path to a file (not a folder)
    /// of an existing folder outside the app data folder; `export_destination_mailbox` (with the
    /// mailbox name) for the mail of a registered mailbox
    /// ([`crate::export::destination_conflict`]).
    fn check_export_destination(&self, dest: &Path) -> Result<()> {
        let refused = || AppError::coded(ErrorCode::ExportDestinationRefused, []);
        if !dest.is_absolute() || dest.file_name().is_none() || dest.is_dir() {
            return Err(refused());
        }
        let parent = dest.parent().ok_or_else(refused)?;
        let folder = canonical_path(parent).map_err(|_| refused())?;
        if !folder.is_dir() {
            return Err(refused());
        }
        let data_dir = canonical_path(&self.data_dir).unwrap_or_else(|_| self.data_dir.clone());
        if folder.starts_with(&data_dir) {
            return Err(refused());
        }
        let sources: Vec<ProtectedSource> = self
            .lock_map()
            .values()
            .map(|entry| ProtectedSource {
                name: entry.info.name.clone(),
                path: PathBuf::from(&entry.info.path),
                is_folder: entry.info.kind.is_folder(),
                members: match &entry.info.source.archive {
                    Some(archive) => archive_paths(archive),
                    None => entry.info.source.members.to_vec(),
                },
            })
            .collect();
        match crate::export::destination_conflict(dest, &sources) {
            None => Ok(()),
            Some((
                DestinationConflict::SourceFile | DestinationConflict::InsideSourceFolder,
                source,
            )) => Err(AppError::coded(
                ErrorCode::ExportDestinationMailbox,
                [("name", source.name.clone())],
            )),
        }
    }

    /// Runs `f` on the annotations of the mailbox (loaded if needed), resolved for the current
    /// index if it exists (passed to `f`).
    fn with_annotations<T>(
        &self,
        mailbox_id: &str,
        f: impl FnOnce(&mut AnnotationSlot, Option<Arc<MailboxIndex>>) -> Result<T>,
    ) -> Result<T> {
        let slot = self.annotation_slot(mailbox_id)?;
        let mut guard = lock_slot(&slot);
        // Checked with the slot lock held: a concurrent removal can no longer be followed by a
        // write that would recreate the file.
        let index = match self.with_entry(mailbox_id, |entry| entry.index.clone()) {
            Some(index) if !guard.removed => index,
            _ => {
                guard.removed = true;
                return Err(AppError::MailboxNotFound(mailbox_id.to_string()));
            }
        };
        // Changes written by the MCP server become visible (resolution rebuilt if needed).
        guard.store.refresh();
        match &index {
            Some(index) => self.ensure_resolved(mailbox_id, &mut guard, index)?,
            None => {
                guard.store.clear_resolution();
                guard.resolved_for = None;
            }
        }
        f(&mut guard, index)
    }

    /// Annotations of the mailbox (loaded from disk on first use).
    /// The mailbox check and the insertion happen under the `annotations` lock: a removal
    /// (`mailboxes` then `annotations`, never nested) cannot leave behind a slot loaded before
    /// the file was deleted.
    fn annotation_slot(&self, mailbox_id: &str) -> Result<Arc<Mutex<AnnotationSlot>>> {
        let mut slots = self.lock_annotations();
        if !self.lock_map().contains_key(mailbox_id) {
            return Err(AppError::MailboxNotFound(mailbox_id.to_string()));
        }
        let slot = slots.entry(mailbox_id.to_string()).or_insert_with(|| {
            Arc::new(Mutex::new(AnnotationSlot {
                store: AnnotationStore::load(self.annotations_path(mailbox_id)),
                resolved_for: None,
                removed: false,
            }))
        });
        Ok(Arc::clone(slot))
    }

    /// Current index (already obtained) or a "mailbox not ready" error.
    fn ready_index(
        &self,
        mailbox_id: &str,
        index: Option<Arc<MailboxIndex>>,
    ) -> Result<Arc<MailboxIndex>> {
        match index {
            Some(index) => Ok(index),
            None => self.get_index(mailbox_id),
        }
    }

    /// Replaces the `tag:` / `folder:` terms of the query with the ids of their messages;
    /// returns the warnings (unknown names).
    fn resolve_annotation_nodes(
        &self,
        mailbox_id: &str,
        index: &Arc<MailboxIndex>,
        root: &mut crate::query::Node,
    ) -> Result<Vec<crate::query::Warning>> {
        if !contains_annotation_node(root) {
            return Ok(Vec::new());
        }
        let slot = self.annotation_slot(mailbox_id)?;
        let mut guard = lock_slot(&slot);
        guard.store.refresh();
        self.ensure_resolved(mailbox_id, &mut guard, index)?;
        Ok(guard.store.resolve_query(root))
    }

    /// Fills in `tag_ids` / `folder_ids` of the summaries (a failure is logged, summaries are
    /// left without annotations: displaying the message must not depend on them).
    fn decorate<'a>(
        &self,
        mailbox_id: &str,
        index: &Arc<MailboxIndex>,
        summaries: impl Iterator<Item = &'a mut MessageSummary>,
    ) {
        let result = self.annotation_slot(mailbox_id).and_then(|slot| {
            let mut guard = lock_slot(&slot);
            guard.store.refresh();
            self.ensure_resolved(mailbox_id, &mut guard, index)?;
            for summary in summaries {
                guard.store.decorate(summary);
            }
            Ok(())
        });
        if let Err(e) = result {
            log::warn!("annotations of {mailbox_id} unavailable: {e}");
        }
    }

    /// Resolves the annotated keys for `index` if not done yet (index opened or replaced since
    /// the last resolution: opening, reindexing), after migrating the legacy position keys.
    fn ensure_resolved(
        &self,
        mailbox_id: &str,
        slot: &mut AnnotationSlot,
        index: &Arc<MailboxIndex>,
    ) -> Result<()> {
        slot.store.set_index_generation(Some(index.generation()));
        let current = slot
            .resolved_for
            .as_ref()
            .is_some_and(|weak| std::ptr::eq(weak.as_ptr(), Arc::as_ptr(index)));
        if current && slot.store.is_resolved() {
            return Ok(());
        }
        if !slot.store.legacy_position_keys().is_empty() {
            let indexed_mtime = read_meta(&self.index_dir(mailbox_id)).map(|meta| meta.modified_at);
            migrate_legacy_position_keys(slot, index, indexed_mtime);
        }
        let keys = slot.store.annotated_keys();
        let pairs = index.ids_for_keys(&keys)?;
        slot.store.set_resolution(pairs);
        slot.resolved_for = Some(Arc::downgrade(index));
        Ok(())
    }

    // -------------------------------------------------------------- internals

    /// Cancels an indexing job (running or waiting in the queue).
    fn signal_cancel(&self, cancel: &AtomicBool) {
        cancel.store(true, Ordering::SeqCst);
        self.indexing_queue.wake();
    }

    fn lock_map(&self) -> MutexGuard<'_, HashMap<String, MailboxEntry>> {
        self.mailboxes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn lock_source_checks(&self) -> MutexGuard<'_, HashMap<String, SourceCheckSlot>> {
        self.source_checks
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn lock_annotations(&self) -> MutexGuard<'_, AnnotationSlots> {
        self.annotations
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn job_lock(&self, mailbox_id: &str) -> Arc<Mutex<()>> {
        let mut locks = self
            .job_locks
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        locks
            .entry(mailbox_id.to_string())
            .or_insert_with(|| Arc::new(Mutex::new(())))
            .clone()
    }

    /// Index of a ready mailbox and the file its messages are read from.
    fn ready_mailbox(&self, mailbox_id: &str) -> Result<ReadyData> {
        let index = self.get_index(mailbox_id)?;
        let map = self.lock_map();
        let entry = map
            .get(mailbox_id)
            .ok_or_else(|| AppError::MailboxNotFound(mailbox_id.to_string()))?;
        let imported = entry.info.kind.is_imported();
        let recorded = (entry.info.size_bytes, entry.info.modified_at);
        Ok(if imported {
            ReadyData {
                index,
                data_path: crate::import::import_path(&self.data_dir, mailbox_id),
                expected: entry
                    .info
                    .source
                    .import
                    .map(|s| (s.size_bytes, s.modified_at)),
                imported,
                source_file: single_source_file(&entry.info)
                    .then(|| (PathBuf::from(&entry.info.path), recorded)),
            }
        } else {
            ReadyData {
                index,
                data_path: PathBuf::from(&entry.info.path),
                expected: Some(recorded),
                imported,
                source_file: None,
            }
        })
    }

    /// Reuses the index on disk if `mailbox-meta.json` matches the source (and, for an imported
    /// source, its import is intact); otherwise the reason.
    fn try_reuse_index(
        &self,
        id: &str,
        path: &Path,
        kind: MailboxKind,
        signature: SourceSignature,
        members: &Arc<Vec<PathBuf>>,
    ) -> std::result::Result<(MailboxInfo, Arc<MailboxIndex>), StatusReason> {
        let index_dir = self.index_dir(id);
        let meta = read_meta(&index_dir).ok_or(StatusReason::Incomplete)?;
        if meta.source_signature() != signature || meta.kind != kind {
            return Err(StatusReason::Modified);
        }
        if meta.index_format != INDEX_FORMAT_VERSION {
            return Err(StatusReason::OldFormat);
        }
        if meta.id != id {
            return Err(StatusReason::UnreadableIndex);
        }
        if kind.is_imported() {
            let import = crate::import::import_path(&self.data_dir, id);
            let intact = file_signature(&import).ok().is_some_and(|(size, mtime)| {
                meta.import
                    == Some(DataSignature {
                        size_bytes: size,
                        modified_at: mtime,
                    })
            });
            if !intact {
                return Err(StatusReason::Incomplete);
            }
        }
        let index = MailboxIndex::open(&index_dir).map_err(|e| {
            log::warn!("{}: {e}", index_dir.display());
            StatusReason::UnreadableIndex
        })?;
        let info =
            ready_info(id, path, &meta, &index, members).ok_or(StatusReason::UnreadableIndex)?;
        Ok((info, Arc::new(index)))
    }

    /// Registers the entry with the `indexing` status and starts the job in a dedicated thread.
    /// `keep_previous`: the current entry (`ready` status, open index) stays browsable during
    /// the rebuild; it keeps its status, with `progress` filled in.
    #[allow(clippy::too_many_arguments)]
    fn start_job(
        &self,
        map: &mut HashMap<String, MailboxEntry>,
        id: &str,
        path: &Path,
        source: &SourceSpec,
        signature: SourceSignature,
        emitter: Arc<dyn Emitter>,
        keep_previous: bool,
    ) -> Result<MailboxInfo> {
        let size = signature.size;
        let previous = map.get_mut(id).and_then(|entry| {
            // A job still running for this mailbox is replaced.
            if let Some(cancel) = entry.cancel.take() {
                self.signal_cancel(&cancel);
            }
            if keep_previous {
                entry.index.clone().map(|index| (entry.info.clone(), index))
            } else {
                None
            }
        });
        let cancel = self.cancel_token();
        let mut info = match &previous {
            Some((info, _)) => info.clone(),
            None => {
                let mut info = base_info(id, path, source.kind, size, signature.mtime);
                info.source.files = signature.files;
                info.source.layout = signature.layout;
                set_members(&mut info, Arc::clone(&source.members));
                if let Some(archive) = &source.archive {
                    set_archive(&mut info, Arc::clone(archive));
                }
                info.status = MailboxStatus::Indexing;
                info
            }
        };
        let phase = if self.indexing_queue.is_full() {
            IndexingPhase::Queued
        } else if source.kind.is_compressed() {
            IndexingPhase::Extracting
        } else {
            IndexingPhase::Scanning
        };
        info.progress = Some(initial_progress(id, phase, size));

        let state = self.clone();
        let job_id = id.to_string();
        let job_path = path.to_path_buf();
        let job_source = source.clone();
        let job_cancel = Arc::clone(&cancel);
        // Taken here, dropped when the thread ends (or at once if it cannot start); the
        // embedding that follows takes its own guard before (`semantic_after_ready`).
        let activity = self.activity.begin();
        std::thread::Builder::new()
            .name(format!("indexer-{id}"))
            .spawn(move || {
                let _activity = activity;
                // Dropped before the guard: once idle, no clone of the state is left here.
                let state = state;
                let job = Job {
                    id: &job_id,
                    path: &job_path,
                    source: &job_source,
                    size,
                    cancel: &job_cancel,
                    emitter: emitter.as_ref(),
                    keep_previous,
                };
                state.run_job(&job);
            })
            .map_err(|e| {
                AppError::coded(ErrorCode::IndexingStartFailed, [("error", e.to_string())])
            })?;

        // The job waits for the map lock (held by the caller) before publishing anything: the
        // entry is therefore always in place when it starts.
        map.insert(
            id.to_string(),
            MailboxEntry {
                info: info.clone(),
                index: previous.map(|(_, index)| index),
                cancel: Some(cancel),
            },
        );
        Ok(info)
    }

    /// Body of the indexing thread. The index is built in a separate directory
    /// (`<id>.staging`) then substituted for the current index once complete: cancelling,
    /// failing or quitting during a reindexing leaves the previous index intact. A ready
    /// mailbox is queued for AI search once the job lock is released: the embedding worker
    /// gives up a job whose mailbox it finds locked.
    fn run_job(&self, job: &Job<'_>) {
        if self.run_job_locked(job) {
            self.semantic_after_ready(job.id);
        }
    }

    /// [`AppState::run_job`] under the job lock of the mailbox; `true` when it ends ready.
    fn run_job_locked(&self, job: &Job<'_>) -> bool {
        let Job {
            id,
            path,
            source,
            size,
            cancel,
            emitter,
            keep_previous,
        } = *job;
        // An embedding job of this mailbox stops at its next batch (it holds the job lock).
        self.cancel_embedding_job(id);
        let lock = self.job_lock(id);
        let _guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
        let index_dir = self.index_dir(id);
        let staging_dir = self.staging_dir(id);

        // Slot in the global queue (waiting in the `queued` phase, cancellable), given back as
        // soon as the indexing itself is over.
        let permit = self.indexing_queue.acquire(cancel, || {
            self.on_job_progress(
                id,
                cancel,
                initial_progress(id, IndexingPhase::Queued, size),
                emitter,
            );
        });
        let result = if permit.is_none() || cancel.load(Ordering::SeqCst) {
            Err(AppError::Cancelled)
        } else {
            if !keep_previous {
                // Outdated or incomplete index: no point keeping it during indexing.
                if let Err(e) = remove_dir_if_exists(&index_dir) {
                    log::warn!("cannot delete {}: {e}", index_dir.display());
                }
            }
            // A panic (bug) must not leave the mailbox stuck in `indexing`.
            std::panic::catch_unwind(AssertUnwindSafe(|| {
                if source.kind.is_imported() {
                    self.import_and_index(job, &staging_dir)
                } else {
                    index_mailbox(id, path, &staging_dir, cancel, &mut |progress| {
                        self.on_job_progress(id, cancel, progress, emitter);
                    })
                    .map(drop)
                }
            }))
            .unwrap_or_else(|panic| {
                log::error!(
                    "panic while indexing {id}: {}",
                    panic_message(panic.as_ref())
                );
                if let Err(e) = remove_dir_if_exists(&staging_dir) {
                    log::warn!("cannot delete {}: {e}", staging_dir.display());
                }
                Err(AppError::Other(MSG_INTERNAL.to_string()))
            })
        };
        let staging_import = crate::import::staging_import_path(&self.data_dir, id);
        if result.is_err() {
            remove_file_if_exists(&staging_import);
        }
        drop(permit);

        // Index substitution: the entry is first detached from the old index (closed as soon as
        // the running searches end; required on Windows before moving its files). Reads of the
        // index wait for the end of the substitution (`promotion`, released after the entry is
        // updated).
        let mut promotion: Option<PromotionGuard> = None;
        let promoted = match result {
            Ok(_) => {
                {
                    let mut promotions = self.promotions.lock();
                    let mut map = self.lock_map();
                    let Some(entry) = map.get_mut(id).filter(|e| is_current(e, cancel)) else {
                        drop(map);
                        drop(promotions);
                        discard_staging(&staging_dir);
                        remove_file_if_exists(&staging_import);
                        return false; // mailbox removed or job replaced in the meantime
                    };
                    if entry.index.take().is_some() {
                        entry.info.status = MailboxStatus::Indexing;
                        promotions.pending.insert(id.to_string());
                        promotion = Some(PromotionGuard {
                            promotions: Arc::clone(&self.promotions),
                            mailbox_id: id.to_string(),
                        });
                    }
                }
                // The index is opened outside the map lock. The import goes first: its offsets
                // are those of the new index (a failure leaves a signature mismatch, detected
                // on the next read).
                // The vectors follow the index: records whose text did not change stay valid.
                crate::model::store::carry_over(&index_dir, &staging_dir);
                promote_staged_import(source.kind, &staging_import, &self.data_dir, id)
                    .and_then(|()| promote_staged_index(&index_dir, &staging_dir))
                    .map(|()| {
                        let meta = read_meta(&index_dir);
                        let index = MailboxIndex::open(&index_dir);
                        let info = match (&meta, &index) {
                            (Some(meta), Ok(index)) => {
                                ready_info(id, path, meta, index, &source.members)
                            }
                            _ => None,
                        };
                        (meta, index, info)
                    })
            }
            Err(e) => Err(e),
        };
        if promoted.is_err() {
            remove_file_if_exists(&staging_import);
            // The previous index stays: its vectors go back with it before the staging folder
            // is discarded.
            crate::model::store::carry_over(&staging_dir, &index_dir);
        }

        // The previous index was detached but the swap failed (Windows: another process, such as
        // the MCP server, has files of the index open): the intact index is reopened and stays
        // in service instead of an error.
        let restored = match (&promoted, &promotion) {
            (Err(e), Some(_)) => {
                log::warn!("index swap of {id} failed ({e}): previous index kept");
                discard_staging(&staging_dir);
                let meta = read_meta(&index_dir);
                match (meta, MailboxIndex::open(&index_dir)) {
                    (Some(meta), Ok(index)) => ready_info(id, path, &meta, &index, &source.members)
                        .map(|info| (info, Arc::new(index))),
                    _ => None,
                }
            }
            _ => None,
        };

        let mut map = self.lock_map();
        let Some(entry) = map.get_mut(id).filter(|e| is_current(e, cancel)) else {
            drop(map);
            drop(promotion);
            discard_staging(&staging_dir);
            remove_file_if_exists(&staging_import);
            return false; // mailbox removed or job replaced in the meantime
        };
        entry.cancel = None;
        entry.info.progress = None;
        if let Some((info, index)) = restored {
            entry.info = info;
            entry.index = Some(index);
            let info = entry.info.clone();
            self.persist(&map);
            drop(map);
            drop(promotion);
            emitter.emit_mailbox(&info);
            return true;
        }
        match promoted {
            Ok((_, Ok(index), Some(info))) => {
                entry.info = info;
                entry.index = Some(Arc::new(index));
            }
            Ok((None, _, _)) => set_error(entry, MSG_INCOMPLETE.to_string()),
            Ok((_, Err(e), _)) => set_error(entry, e.to_string()),
            Ok((Some(_), Ok(_), None)) => set_error(entry, MSG_UNREADABLE_INDEX.to_string()),
            // The folder can no longer be imported: shown even if a previous index was kept.
            Err(AppError::Coded {
                code: ErrorCode::NoMailFilesInFolder,
                ..
            }) => {
                set_error(entry, MSG_NO_MAIL_FILES.to_string());
            }
            Err(AppError::Coded {
                code: ErrorCode::TooManyFiles,
                ..
            }) => {
                set_error(entry, MSG_TOO_MANY_FILES.to_string());
            }
            // Reindexing cancelled or failed: the previous, intact index stays in service.
            Err(e) if entry.index.is_some() => {
                if !matches!(e, AppError::Cancelled) {
                    log::warn!("reindexing of {id} failed, previous index kept: {e}");
                }
            }
            Err(AppError::Cancelled) => set_error(entry, MSG_CANCELLED.to_string()),
            Err(e) if is_disk_full(&e) => {
                log::warn!("indexing of {id} stopped: {e}");
                set_error(entry, MSG_NOT_ENOUGH_DISK_SPACE.to_string());
            }
            Err(e) => set_error(entry, e.to_string()),
        }
        let info = entry.info.clone();
        self.persist(&map);
        drop(map);
        drop(promotion);
        emitter.emit_mailbox(&info);
        info.status == MailboxStatus::Ready
    }

    /// Indexing of an imported source: the mail files are listed again (signature taken before
    /// reading them: a change during the import makes the index outdated at the next opening),
    /// written into the staging import (phase `scanning`, `messages` = files read; a compressed
    /// source is extracted there instead, phase `extracting`), indexed, and
    /// `mailbox-meta.json` records the source and the signature of the import.
    fn import_and_index(&self, job: &Job<'_>, staging_dir: &Path) -> Result<()> {
        let Job {
            id,
            path,
            source,
            size,
            cancel,
            emitter,
            ..
        } = *job;
        let started = std::time::Instant::now();
        let first_phase = if source.kind.is_compressed() {
            IndexingPhase::Extracting
        } else {
            IndexingPhase::Scanning
        };
        self.on_job_progress(id, cancel, initial_progress(id, first_phase, size), emitter);
        let staging_import = crate::import::staging_import_path(&self.data_dir, id);
        let (signature, import_errors) = if source.kind.is_compressed() {
            self.extract_source(job, &staging_import, started)?
        } else {
            let listing = crate::import::list_source(path, source.kind, &source.members, cancel)?;
            let files = listing.files;
            let signature = crate::import::signature_of(&files);
            if source.kind.is_folder() {
                // The signature of a folder is only known now: annotations set aside for it (or
                // left by a moved folder) are taken back as `open_source` does for a file.
                let map = self.lock_map();
                if map.get(id).is_some_and(|e| is_current(e, cancel)) {
                    self.adopt_annotations(&map, id, signature.size, signature.mtime);
                }
            }
            let outcome = crate::import::write_import(&files, &staging_import, cancel, &mut |p| {
                let mut progress = initial_progress(id, IndexingPhase::Scanning, signature.size);
                progress.bytes_read = p.bytes_read;
                progress.messages = p.files_read;
                progress.errors = p.errors.saturating_add(listing.unreadable);
                progress.elapsed_ms =
                    u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
                self.on_job_progress(id, cancel, progress, emitter);
            })?;
            log::info!(
                "{}: {} file(s) imported, {} skipped, {} unreadable entries",
                path.display(),
                outcome.messages,
                outcome.errors,
                listing.unreadable
            );
            (signature, outcome.errors.saturating_add(listing.unreadable))
        };
        let joined = source.archive.as_ref().is_some_and(|a| a.parts.len() > 1);
        index_joined_mailbox(
            id,
            &staging_import,
            staging_dir,
            joined,
            cancel,
            &mut |progress| self.on_job_progress(id, cancel, progress, emitter),
        )?;
        let recorded = (|| -> Result<()> {
            let mut meta = read_meta(staging_dir)
                .ok_or_else(|| AppError::Other(MSG_INCOMPLETE.to_string()))?;
            let (import_size, import_mtime) = file_signature(&staging_import)?;
            meta.path = path.to_string_lossy().into_owned();
            meta.size_bytes = signature.size;
            meta.modified_at = signature.mtime;
            meta.source_files = signature.files;
            meta.source_layout = signature.layout;
            meta.kind = source.kind;
            meta.selection = !source.members.is_empty();
            meta.archive = source.archive.as_deref().cloned();
            meta.import = Some(DataSignature {
                size_bytes: import_size,
                modified_at: import_mtime,
            });
            meta.error_count = meta.error_count.saturating_add(import_errors);
            write_json_atomic(&staging_dir.join(crate::index::indexer::META_FILE), &meta)
        })();
        if recorded.is_err() {
            discard_staging(staging_dir);
        }
        recorded
    }

    /// Extraction of a compressed source (`archive_zip`, `gzip`) into the staging import (phase
    /// `extracting`, `bytes_read` / `total_bytes` = bytes written / expected size), free space
    /// checked while writing. Returns the signature of the source, taken before reading it, and
    /// the number of entries cut by a read error.
    fn extract_source(
        &self,
        job: &Job<'_>,
        staging_import: &Path,
        started: std::time::Instant,
    ) -> Result<(SourceSignature, u64)> {
        let Job {
            id,
            path,
            source,
            cancel,
            emitter,
            ..
        } = *job;
        let signature = current_signature(path, source, cancel)?;
        let parts = source
            .archive
            .as_ref()
            .map(|a| a.parts.as_slice())
            .unwrap_or_default();
        let expected = match source.kind {
            MailboxKind::ArchiveZip => crate::import::archive::check_parts(parts)?,
            _ => crate::import::archive::gzip_size_hint(path)?,
        };
        // Reserved until the extraction ends: a parallel extraction counts it as used.
        let guard = crate::import::disk::DiskGuard::start(
            self.free_space_probe(),
            &self.data_dir,
            expected,
            &self.disk_reservations,
        )?;
        let mut on_progress = |written: u64| {
            let mut progress =
                initial_progress(id, IndexingPhase::Extracting, expected.max(written));
            progress.bytes_read = written;
            progress.elapsed_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
            self.on_job_progress(id, cancel, progress, emitter);
        };
        let outcome = if source.kind == MailboxKind::ArchiveZip {
            crate::import::archive::extract_parts(
                parts,
                staging_import,
                guard,
                cancel,
                &mut on_progress,
            )?
        } else {
            crate::import::archive::extract_gzip(
                path,
                staging_import,
                guard,
                cancel,
                &mut on_progress,
            )?
        };
        log::info!(
            "{}: {} bytes extracted, {} damaged entries",
            path.display(),
            outcome.bytes,
            outcome.errors
        );
        Ok((signature, outcome.errors))
    }

    /// Records the progress (if the job is still the current job) and emits it.
    fn on_job_progress(
        &self,
        id: &str,
        cancel: &Arc<AtomicBool>,
        progress: IndexingProgress,
        emitter: &dyn Emitter,
    ) {
        {
            let mut map = self.lock_map();
            let Some(entry) = map.get_mut(id) else {
                return;
            };
            if !entry
                .cancel
                .as_ref()
                .is_some_and(|c| Arc::ptr_eq(c, cancel))
            {
                return;
            }
            entry.info.progress = Some(progress.clone());
        }
        emitter.emit_progress(&progress);
    }

    /// Restores the persistent registry.
    fn restore(&self) {
        let path = self.data_dir.join(REGISTRY_FILE);
        let metas: Vec<MailboxMeta> = match std::fs::read(&path) {
            Ok(bytes) => match serde_json::from_slice(&bytes) {
                Ok(metas) => {
                    self.registry_loaded.store(true, Ordering::SeqCst);
                    metas
                }
                Err(e) => {
                    log::warn!("{} unreadable, ignored: {e}", path.display());
                    Vec::new()
                }
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => {
                log::warn!("{} unreadable, ignored: {e}", path.display());
                Vec::new()
            }
        };
        let mut map = self.lock_map();
        for meta in metas {
            // The identifier is used as a directory name (index_dir): an altered registry must
            // never designate a directory outside `indexes/` (`../..`, absolute path…).
            if !is_valid_mailbox_id(&meta.id) {
                log::warn!(
                    "entry of {} ignored: invalid identifier {:?}",
                    path.display(),
                    meta.id
                );
                continue;
            }
            let entry = self.restored_entry(&meta);
            map.insert(meta.id.clone(), entry);
        }
        log::info!("{} mailbox(es) restored", map.len());
    }

    /// Entry of a registered mailbox. A file is checked at once (a `stat`); a folder is never
    /// walked here (the map lock is held and the app is starting): it only has to exist, its
    /// recorded signature is trusted, and [`AppState::check_folder_sources`] walks it in the
    /// background.
    fn restored_entry(&self, registered: &MailboxMeta) -> MailboxEntry {
        let path = PathBuf::from(&registered.path);
        let kind = registered.kind;
        let members = if registered.selection {
            match crate::import::read_members(&self.data_dir, &registered.id) {
                Ok(members) => Some(members),
                Err(e) => {
                    log::warn!("files of the selection {} unreadable: {e}", registered.id);
                    None
                }
            }
        } else {
            Some(Vec::new())
        };
        let mut info = base_info(
            &registered.id,
            &path,
            kind,
            registered.size_bytes,
            registered.modified_at,
        );
        info.message_count = registered.message_count;
        info.error_count = registered.error_count;
        info.indexed_at = (registered.indexed_at > 0).then_some(registered.indexed_at);
        info.source = SourceState {
            files: registered.source_files,
            layout: registered.source_layout,
            members: Arc::default(),
            import: registered.import,
            archive: None,
        };
        if let Some(archive) = &registered.archive {
            set_archive(&mut info, Arc::new(archive.clone()));
        }
        let signature = match (kind, members) {
            (_, None) => None,
            (MailboxKind::Folder | MailboxKind::Maildir, Some(members)) => {
                set_members(&mut info, Arc::new(members));
                path.is_dir().then(|| registered.source_signature())
            }
            (_, Some(_)) => {
                current_signature(&path, &SourceSpec::of(&info), &AtomicBool::new(false)).ok()
            }
        };
        let Some(signature) = signature else {
            info.status = MailboxStatus::Missing;
            set_reason(&mut info, StatusReason::Missing);
            return MailboxEntry {
                info,
                index: None,
                cancel: None,
            };
        };
        let members = Arc::clone(&info.source.members);
        match self.try_reuse_index(&registered.id, &path, kind, signature, &members) {
            Ok((ready, index)) => MailboxEntry {
                info: ready,
                index: Some(index),
                cancel: None,
            },
            Err(reason) => {
                info.size_bytes = signature.size;
                info.modified_at = signature.mtime;
                info.source.files = signature.files;
                info.source.layout = signature.layout;
                info.status = MailboxStatus::Stale;
                set_reason(&mut info, reason);
                MailboxEntry {
                    info,
                    index: None,
                    cancel: None,
                }
            }
        }
    }

    /// Writes `mailboxes.json` (called with the map lock held: serialised writes).
    fn persist(&self, map: &HashMap<String, MailboxEntry>) {
        let mut metas: Vec<MailboxMeta> = map
            .values()
            .map(|e| MailboxMeta {
                id: e.info.id.clone(),
                path: e.info.path.clone(),
                size_bytes: e.info.size_bytes,
                modified_at: e.info.modified_at,
                message_count: e.info.message_count,
                error_count: e.info.error_count,
                indexed_at: e.info.indexed_at.unwrap_or(0),
                app_version: APP_VERSION.to_string(),
                index_format: INDEX_FORMAT_VERSION,
                kind: e.info.kind,
                source_files: e.info.source.files,
                source_layout: e.info.source.layout,
                selection: !e.info.source.members.is_empty(),
                import: e.info.source.import,
                archive: e.info.source.archive.as_deref().cloned(),
            })
            .collect();
        metas.sort_by(|a, b| a.path.cmp(&b.path).then_with(|| a.id.cmp(&b.id)));
        let result = std::fs::create_dir_all(&self.data_dir)
            .map_err(AppError::from)
            .and_then(|()| write_json_atomic(&self.data_dir.join(REGISTRY_FILE), &metas));
        if let Err(e) = result {
            log::error!("cannot write {REGISTRY_FILE}: {e}");
        }
    }
}

// ------------------------------------------------------------------ helpers

/// Answer of `preview_query_count` (TS `QueryCount`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueryCount {
    pub total: u64,
    pub warnings: Vec<crate::query::Warning>,
}

/// Messages exported by `export_messages_to_file` (TS `ExportSelection`): exactly one of the
/// three fields.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExportSelection {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ids: Option<Vec<u64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query: Option<String>,
}

/// The one selector of an [`ExportSelection`].
enum SelectionRef<'a> {
    Ids(&'a [u64]),
    Folder(&'a str),
    Query(&'a str),
}

impl ExportSelection {
    fn resolve(&self) -> Result<SelectionRef<'_>> {
        match (&self.ids, &self.folder_id, &self.query) {
            (Some(ids), None, None) => Ok(SelectionRef::Ids(ids)),
            (None, Some(folder), None) => Ok(SelectionRef::Folder(folder)),
            (None, None, Some(query)) => Ok(SelectionRef::Query(query)),
            _ => Err(AppError::Other(
                "export selection: pass exactly one of ids, folder_id and query".to_string(),
            )),
        }
    }
}

fn export_too_many(max: usize) -> AppError {
    AppError::coded(ErrorCode::ExportTooMany, [("max", max.to_string())])
}

fn lock_slot(slot: &Mutex<AnnotationSlot>) -> MutexGuard<'_, AnnotationSlot> {
    slot.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Migrates the v0.2.0 position keys `seq:<id>` (ANN-R1) to the content key `h:` of the message
/// occupying that position in `index`, but only if the indexed mbox file has not been modified
/// since the annotations were last written (the positions then designate the same messages).
/// Otherwise, or if the position is empty or occupied by a message with a Message-ID, the key
/// becomes `orphan:seq:<id>`: kept in the file, never resolved (no annotation is given to
/// another message). A failure is logged and retried on the next access.
fn migrate_legacy_position_keys(
    slot: &mut AnnotationSlot,
    index: &MailboxIndex,
    indexed_mtime: Option<i64>,
) {
    use crate::annotations::{CONTENT_KEY_PREFIX, ORPHAN_KEY_PREFIX};
    let legacy = slot.store.legacy_position_keys();
    if legacy.is_empty() {
        return;
    }
    let unchanged = matches!(
        (indexed_mtime, slot.store.file_mtime()),
        (Some(mbox), Some(annotations)) if mbox <= annotations
    );
    let targets: HashMap<u64, String> = if unchanged {
        let ids: Vec<u64> = legacy.iter().map(|(_, id)| *id).collect();
        match index.keys_for_ids(&ids) {
            Ok(pairs) => pairs.into_iter().collect(),
            Err(e) => {
                log::warn!("migration of the annotation keys postponed: {e}");
                return;
            }
        }
    } else {
        HashMap::new()
    };
    let renames: Vec<(String, String)> = legacy
        .into_iter()
        .map(|(key, id)| match targets.get(&id) {
            Some(target) if target.starts_with(CONTENT_KEY_PREFIX) => (key, target.clone()),
            _ => {
                let orphan = format!("{ORPHAN_KEY_PREFIX}{key}");
                (key, orphan)
            }
        })
        .collect();
    let orphans = renames
        .iter()
        .filter(|(_, to)| to.starts_with(ORPHAN_KEY_PREFIX))
        .count();
    match slot.store.rename_keys(&renames) {
        Ok(()) if orphans > 0 => log::warn!(
            "{orphans} annotation(s) of messages without Message-ID kept but ignored: {}",
            if unchanged {
                "message not found at its position"
            } else {
                "mbox file modified since they were saved"
            }
        ),
        Ok(()) => log::info!("{} annotation key(s) migrated", renames.len()),
        Err(e) => log::warn!("cannot migrate the annotation keys: {e}"),
    }
}

/// Resolves the newly annotated keys (all their messages, duplicated Message-ID included).
/// On failure, the resolution is invalidated (rebuilt on the next access).
fn resolve_new_keys(
    slot: &mut AnnotationSlot,
    index: &MailboxIndex,
    keys: &[String],
) -> Result<()> {
    if keys.is_empty() {
        return Ok(());
    }
    match index.ids_for_keys(keys) {
        Ok(pairs) => {
            slot.store.extend_resolution(pairs);
            Ok(())
        }
        Err(e) => {
            slot.store.clear_resolution();
            slot.resolved_for = None;
            Err(e)
        }
    }
}

/// Does the query contain a `tag:` or a `folder:`?
fn contains_annotation_node(node: &crate::query::Node) -> bool {
    use crate::query::Node;
    match node {
        Node::Tag(_) | Node::Folder(_) => true,
        Node::And(children) | Node::Or(children) => children.iter().any(contains_annotation_node),
        Node::Not(inner) => contains_annotation_node(inner),
        _ => false,
    }
}

/// `1234567` → `1 234 567` (space-separated groups of three digits).
/// `(size, mtime in Unix seconds)` of a file.
pub fn file_signature(path: &Path) -> Result<(u64, i64)> {
    let meta = std::fs::metadata(path).map_err(|e| {
        AppError::Io(std::io::Error::new(
            e.kind(),
            format!("{}: {e}", path.display()),
        ))
    })?;
    Ok((meta.len(), crate::import::mtime_secs(&meta)))
}

/// Serialises `value` as JSON into `path` atomically.
pub fn write_json_atomic<T: Serialize + ?Sized>(path: &Path, value: &T) -> Result<()> {
    let bytes = serde_json::to_vec_pretty(value)?;
    write_atomic(path, &bytes)
}

/// Writes `bytes` into `path` via a temporary file in the same directory, then `rename`.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    write_atomic_with(path, bytes, |_| Ok(()))
}

/// [`write_atomic`] with `before_rename(temporary file)` called right before the `rename`: an
/// attribute set at that moment (quarantine…) is present as soon as `path` exists.
/// The temporary name is unique (process + counter): concurrent writes to the same destination
/// do not step on each other. The temporary file is created exclusively (`O_EXCL`): an entry
/// already at that name, such as a planted symlink, is skipped and never written through.
pub fn write_atomic_with(
    path: &Path,
    bytes: &[u8],
    before_rename: impl FnOnce(&Path) -> Result<()>,
) -> Result<()> {
    write_atomic_mode(path, bytes, None, before_rename)
}

/// [`write_atomic_with`] with a file readable and writable by its owner only (mode 0600 from its
/// creation on Unix; the user profile protects it on Windows).
pub(crate) fn write_private_atomic_with(
    path: &Path,
    bytes: &[u8],
    before_rename: impl FnOnce(&Path) -> Result<()>,
) -> Result<()> {
    write_atomic_mode(path, bytes, Some(0o600), before_rename)
}

/// Temporary sibling of `path` used by the atomic writes: `.<name>.<pid>.<counter>.tmp`.
fn temp_sibling(path: &Path, counter: u64) -> Result<PathBuf> {
    let file_name = path
        .file_name()
        .ok_or_else(|| AppError::Other(format!("invalid path: {}", path.display())))?;
    let mut tmp_name = std::ffi::OsString::from(".");
    tmp_name.push(file_name);
    tmp_name.push(format!(".{}.{counter}.tmp", std::process::id()));
    Ok(path.with_file_name(tmp_name))
}

/// Creates a new temporary sibling of `path` (never an existing entry), with `mode` on Unix
/// (default 0666 minus the umask).
fn create_temp_sibling(path: &Path, mode: Option<u32>) -> Result<(PathBuf, std::fs::File)> {
    for _ in 0..TMP_ATTEMPTS {
        let tmp = temp_sibling(path, TMP_COUNTER.fetch_add(1, Ordering::Relaxed))?;
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(mode.unwrap_or(0o666));
        }
        #[cfg(not(unix))]
        let _ = mode;
        match options.open(&tmp) {
            Ok(file) => return Ok((tmp, file)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                log::warn!("{} already exists: trying another name", tmp.display());
            }
            Err(e) => return Err(e.into()),
        }
    }
    Err(AppError::Other(format!(
        "cannot create a temporary file next to {}",
        path.display()
    )))
}

fn write_atomic_mode(
    path: &Path,
    bytes: &[u8],
    mode: Option<u32>,
    before_rename: impl FnOnce(&Path) -> Result<()>,
) -> Result<()> {
    let (tmp, mut file) = create_temp_sibling(path, mode)?;
    let result = (|| -> Result<()> {
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        before_rename(&tmp)?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

/// Default root of the attachments opened with the default application. macOS and Windows: a
/// folder in the temporary directory, which is per-user there. Linux, where `/tmp` is shared by
/// every account: see [`linux_attachments_root`].
fn default_attachments_root() -> PathBuf {
    #[cfg(target_os = "linux")]
    {
        // SAFETY: geteuid has no precondition and cannot fail.
        let uid = unsafe { libc::geteuid() };
        linux_attachments_root(
            std::env::var_os("XDG_RUNTIME_DIR"),
            dirs::cache_dir(),
            &std::env::temp_dir(),
            uid,
        )
    }
    #[cfg(not(target_os = "linux"))]
    {
        std::env::temp_dir().join(TEMP_SUBDIR)
    }
}

/// Linux root of the opened attachments, private to the user: `$XDG_RUNTIME_DIR/<identifier>/
/// attachments` (a tmpfs folder of the user, mode 0700) when the variable names an absolute
/// existing directory, else `<cache directory>/<identifier>/attachments`, else a folder named
/// after the user id in the temporary directory. [`ensure_private_dir`] checks the root on use.
#[cfg(any(target_os = "linux", test))]
fn linux_attachments_root(
    runtime_dir: Option<std::ffi::OsString>,
    cache_dir: Option<PathBuf>,
    temp_dir: &Path,
    uid: u32,
) -> PathBuf {
    let runtime = runtime_dir
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute() && dir.is_dir());
    match runtime.or(cache_dir) {
        Some(base) => base.join(APP_DIR_NAME).join("attachments"),
        None => temp_dir.join(format!("{TEMP_SUBDIR}-{uid}")),
    }
}

/// Creates `dir` and its missing parents. On Unix the folders created get mode 0700, and `dir`
/// must then be a real directory (not a symlink) owned by the current user; group and other
/// permissions on it are removed. Anything else is refused, so that a folder planted by another
/// account in a shared location is never used.
fn ensure_private_dir(dir: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)?;
        let meta = std::fs::symlink_metadata(dir)?;
        // SAFETY: geteuid has no precondition and cannot fail.
        let uid = unsafe { libc::geteuid() };
        if !meta.file_type().is_dir() || meta.uid() != uid {
            return Err(AppError::coded(
                ErrorCode::AttachmentFolderUnsafe,
                [("path", dir.display().to_string())],
            ));
        }
        if meta.mode() & 0o077 != 0 {
            std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
        }
    }
    #[cfg(not(unix))]
    std::fs::create_dir_all(dir)?;
    Ok(())
}

/// Marks `path` as downloaded from the Internet, as mail clients do: `com.apple.quarantine`
/// attribute on macOS (Gatekeeper, propagated by Archive Utility), `Zone.Identifier` stream
/// (Mark-of-the-Web, Internet zone) on Windows (SmartScreen, Protected View and blocking of
/// Office macros). No effect on other systems.
pub fn mark_as_downloaded(path: &Path) -> Result<()> {
    #[cfg(target_os = "macos")]
    {
        use std::ffi::CString;
        use std::os::unix::ffi::OsStrExt;

        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let value = format!("0081;{now:x};{QUARANTINE_AGENT};");
        let c_path = CString::new(path.as_os_str().as_bytes())
            .map_err(|_| AppError::Other(format!("invalid path: {}", path.display())))?;
        let c_name = c"com.apple.quarantine";
        // SAFETY: valid NUL-terminated C strings; `value` lives during the call and its length
        // is passed explicitly.
        let rc = unsafe {
            libc::setxattr(
                c_path.as_ptr(),
                c_name.as_ptr(),
                value.as_ptr().cast(),
                value.len(),
                0,
                0,
            )
        };
        if rc != 0 {
            return Err(AppError::Io(std::io::Error::last_os_error()));
        }
    }
    #[cfg(windows)]
    {
        let mut stream = path.as_os_str().to_owned();
        stream.push(":Zone.Identifier");
        std::fs::write(PathBuf::from(stream), b"[ZoneTransfer]\r\nZoneId=3\r\n")?;
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    let _ = path;
    Ok(())
}

/// [`mark_as_downloaded`] without failure: a file system that does not support the attribute
/// (FAT, network share…) must not prevent saving or opening.
pub(crate) fn mark_downloaded_best_effort(path: &Path) -> Result<()> {
    if let Err(e) = mark_as_downloaded(path) {
        log::warn!("cannot mark {} as downloaded: {e}", path.display());
    }
    Ok(())
}

/// `Some(true)` if `path` exists with exactly `bytes`, `Some(false)` if it exists with other
/// content, `None` if it does not exist.
fn same_content(path: &Path, bytes: &[u8]) -> std::io::Result<Option<bool>> {
    match std::fs::metadata(path) {
        Ok(meta) if meta.len() != bytes.len() as u64 => Ok(Some(false)),
        Ok(_) => Ok(Some(std::fs::read(path)? == bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// Parameters of an indexing job (dedicated thread).
#[derive(Clone, Copy)]
struct Job<'a> {
    id: &'a str,
    /// Source path (mbox file, message file or folder).
    path: &'a Path,
    source: &'a SourceSpec,
    /// Size of the file (pending progress).
    size: u64,
    cancel: &'a Arc<AtomicBool>,
    emitter: &'a dyn Emitter,
    /// The current index stays in service until it is replaced.
    keep_previous: bool,
}

/// Progress of a job that has not read anything yet.
fn initial_progress(id: &str, phase: IndexingPhase, total_bytes: u64) -> IndexingProgress {
    IndexingProgress {
        mailbox_id: id.to_string(),
        phase,
        bytes_read: 0,
        total_bytes,
        messages: 0,
        errors: 0,
        elapsed_ms: 0,
        message: None,
    }
}

/// Is the job identified by `cancel` still the job of the entry?
fn is_current(entry: &MailboxEntry, cancel: &Arc<AtomicBool>) -> bool {
    entry
        .cancel
        .as_ref()
        .is_some_and(|c| Arc::ptr_eq(c, cancel))
}

fn discard_staging(staging_dir: &Path) {
    if let Err(e) = remove_dir_if_exists(staging_dir) {
        log::warn!("cannot delete {}: {e}", staging_dir.display());
    }
}

/// Replaces `index_dir` with `staging_dir` (complete index). On failure, the old index is put
/// back if possible. An old directory that cannot be deleted (Windows: files still open) is
/// left as an orphan, deleted at the next startup.
fn promote_staged_index(index_dir: &Path, staging_dir: &Path) -> Result<()> {
    let mut old_name = index_dir.as_os_str().to_owned();
    old_name.push(OLD_SUFFIX);
    let old_dir = PathBuf::from(old_name);
    remove_dir_if_exists(&old_dir)?;
    let had_previous = index_dir.exists();
    if had_previous {
        std::fs::rename(index_dir, &old_dir)?;
    }
    if let Err(e) = std::fs::rename(staging_dir, index_dir) {
        if had_previous && let Err(restore) = std::fs::rename(&old_dir, index_dir) {
            log::error!("cannot restore {}: {restore}", index_dir.display());
        }
        return Err(e.into());
    }
    if had_previous && let Err(e) = remove_dir_if_exists(&old_dir) {
        log::warn!(
            "cannot delete the old index {} ({e}): postponed to the next startup",
            old_dir.display()
        );
    }
    Ok(())
}

fn panic_message(panic: &(dyn std::any::Any + Send)) -> String {
    panic
        .downcast_ref::<&str>()
        .map(|s| (*s).to_string())
        .or_else(|| panic.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "unknown cause".to_string())
}

/// Well-formed mailbox identifier: 16 lowercase hexadecimal digits.
pub fn is_valid_mailbox_id(id: &str) -> bool {
    id.len() == 16 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Moves the data from a former location (`legacy`, in order of preference) to `data_dir` if
/// the latter does not contain a registry yet. No effect if no former directory has a
/// `mailboxes.json`. Failures are logged: at worst, the mailboxes have to be reopened.
pub fn migrate_data_dir(legacy: &[PathBuf], data_dir: &Path) {
    if data_dir.join(REGISTRY_FILE).exists() {
        return;
    }
    let Some(source) = legacy
        .iter()
        .find(|dir| dir.as_path() != data_dir && dir.join(REGISTRY_FILE).is_file())
    else {
        return;
    };
    log::info!(
        "migrating the data from {} to {}",
        source.display(),
        data_dir.display()
    );
    if let Err(e) = std::fs::create_dir_all(data_dir) {
        log::warn!("cannot create {}: {e}", data_dir.display());
        return;
    }
    // Indexes and annotations first: the registry is only moved once they are in place.
    for name in [
        INDEXES_DIR,
        ANNOTATIONS_DIR,
        crate::import::IMPORTS_DIR,
        REGISTRY_FILE,
    ] {
        let from = source.join(name);
        let to = data_dir.join(name);
        if !from.exists() {
            continue;
        }
        if let Err(e) = remove_dir_if_exists(&to).and_then(|()| Ok(std::fs::rename(&from, &to)?)) {
            log::warn!(
                "cannot migrate {} ({e}): the mailboxes will have to be reopened",
                from.display()
            );
            return;
        }
    }
}

/// Cross-process lock of an annotation file about to be created (logged, not fatal).
fn lock_annotations_target(target: &Path) -> Option<std::fs::File> {
    crate::annotations::lock_file(target)
        .inspect_err(|e| log::warn!("cannot lock {}: {e}", target.display()))
        .ok()
}

/// `true` if `path` was last modified more than `age` ago (unknown date: `true`).
fn is_older_than(path: &Path, age: std::time::Duration) -> bool {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_none_or(|elapsed| elapsed > age)
}

/// Deletes a file; a missing file is fine, another failure is logged.
fn remove_file_if_exists(path: &Path) {
    match std::fs::remove_file(path) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => log::warn!("cannot delete {}: {e}", path.display()),
    }
}

/// Puts the import written by a job in place (imported kinds only).
fn promote_staged_import(
    kind: MailboxKind,
    staging: &Path,
    data_dir: &Path,
    id: &str,
) -> Result<()> {
    if !kind.is_imported() {
        return Ok(());
    }
    std::fs::rename(staging, crate::import::import_path(data_dir, id))?;
    Ok(())
}

/// Source of a mailbox as given to an indexing job.
#[derive(Debug, Clone)]
struct SourceSpec {
    kind: MailboxKind,
    /// Selection of a `folder` (several files opened at once), empty otherwise.
    members: Arc<Vec<PathBuf>>,
    /// Entries of an `archive_zip` source.
    archive: Option<Arc<ArchiveSource>>,
}

impl SourceSpec {
    fn of(info: &MailboxInfo) -> Self {
        SourceSpec {
            kind: info.kind,
            members: Arc::clone(&info.source.members),
            archive: info.source.archive.clone(),
        }
    }
}

/// Current signature of a non-folder source (the archives of the parts for `archive_zip`, the
/// file itself otherwise).
fn current_signature(
    path: &Path,
    source: &SourceSpec,
    cancel: &AtomicBool,
) -> Result<SourceSignature> {
    match (&source.archive, source.kind) {
        (Some(archive), MailboxKind::ArchiveZip) => {
            crate::import::archive::parts_signature(&archive.parts)
        }
        _ => crate::import::source_signature(path, source.kind, &source.members, cancel),
    }
}

/// Is the source a single file checked on each read (a message file, a gzip file, an archive
/// whose parts are all in one file)?
fn single_source_file(info: &MailboxInfo) -> bool {
    match info.kind {
        MailboxKind::Eml | MailboxKind::Emlx | MailboxKind::Gzip => true,
        MailboxKind::ArchiveZip => info.source.archive.as_ref().is_some_and(|a| {
            a.parts
                .iter()
                .all(|p| Path::new(&p.path) == Path::new(&info.path))
        }),
        MailboxKind::Mbox | MailboxKind::Folder | MailboxKind::Maildir => false,
    }
}

/// Distinct archive files of an `archive_zip` source.
fn archive_paths(archive: &ArchiveSource) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = Vec::new();
    for part in &archive.parts {
        let path = PathBuf::from(&part.path);
        if !paths.contains(&path) {
            paths.push(path);
        }
    }
    paths
}

/// Identifier of an `archive_zip` mailbox: its archives and entries, distinct from the
/// identifier of the archive file itself.
fn archive_id(parts: &[ArchivePart]) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"zip");
    for part in parts {
        hasher.update(b"\n");
        hasher.update(part.path.as_bytes());
        hasher.update(b"\0");
        hasher.update(part.entry.as_bytes());
    }
    let hex = hasher.finalize().to_hex();
    hex.as_str().get(..16).unwrap_or(hex.as_str()).to_string()
}

/// Index of a ready mailbox and the file its messages are reread from.
struct ReadyData {
    index: Arc<MailboxIndex>,
    /// mbox file, or import of a message source.
    data_path: PathBuf,
    /// Expected `(size, mtime)` of `data_path` (`None`: unknown import, to rebuild).
    expected: Option<(u64, i64)>,
    imported: bool,
    /// Single message source (`eml`, `emlx`) and its expected `(size, mtime)`.
    source_file: Option<(PathBuf, (u64, i64))>,
}

/// Source signature recorded in `info`.
fn info_signature(info: &MailboxInfo) -> SourceSignature {
    SourceSignature {
        size: info.size_bytes,
        mtime: info.modified_at,
        files: info.source.files,
        layout: info.source.layout,
    }
}

/// Identifier of a selection of message files (`members`) in the folder `parent`: distinct
/// from the identifier of the folder itself.
fn selection_id(parent: &Path, members: &[PathBuf]) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(parent.to_string_lossy().as_bytes());
    for member in members {
        hasher.update(b"\n");
        hasher.update(member.to_string_lossy().as_bytes());
    }
    let hex = hasher.finalize().to_hex();
    hex.as_str().get(..16).unwrap_or(hex.as_str()).to_string()
}

/// Canonical path of `path`, as an I/O error naming the path otherwise.
fn canonical_or_error(path: &Path) -> Result<PathBuf> {
    canonical_path(path).map_err(|e| {
        AppError::Io(std::io::Error::new(
            e.kind(),
            format!("{}: {e}", path.display()),
        ))
    })
}

fn remove_dir_if_exists(dir: &Path) -> Result<()> {
    match std::fs::remove_dir_all(dir) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
    }
}

/// Canonical path, without the `\\?\` prefix on Windows.
pub(crate) fn canonical_path(path: &Path) -> std::io::Result<PathBuf> {
    canonical_path_with(path, |p| std::fs::canonicalize(p))
}

/// [`canonical_path`] with the canonicalisation function injected (tests). If it fails while
/// the file is accessible (RAM disk, virtual drive or share on Windows, where
/// `GetFinalPathNameByHandleW` is not supported), falls back to the absolute path.
fn canonical_path_with(
    path: &Path,
    canonicalize: impl FnOnce(&Path) -> std::io::Result<PathBuf>,
) -> std::io::Result<PathBuf> {
    let canonical = match canonicalize(path) {
        Ok(canonical) => canonical,
        Err(e) => {
            if std::fs::metadata(path).is_err() {
                return Err(e);
            }
            log::debug!(
                "{}: cannot canonicalise ({e}), using the absolute path",
                path.display()
            );
            std::path::absolute(path)?
        }
    };
    #[cfg(windows)]
    {
        if let Some(simple) = strip_verbatim_prefix(&canonical.to_string_lossy()) {
            return Ok(PathBuf::from(simple));
        }
    }
    Ok(canonical)
}

/// `\\?\C:\x` → `C:\x`; `\\?\UNC\srv\share` → `\\srv\share`; otherwise `None`.
#[cfg_attr(not(windows), allow(dead_code))]
fn strip_verbatim_prefix(path: &str) -> Option<String> {
    let rest = path.strip_prefix(r"\\?\")?;
    if let Some(unc) = rest.strip_prefix(r"UNC\") {
        return Some(format!(r"\\{unc}"));
    }
    let bytes = rest.as_bytes();
    let is_drive = bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';
    is_drive.then(|| rest.to_string())
}

pub(crate) fn file_stem_name(path: &Path) -> String {
    path.file_stem()
        .or_else(|| path.file_name())
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string_lossy().into_owned())
}

/// Display name of a mailbox: file name without extension, folder name for a `folder`.
/// The `mbox` file inside an Apple Mail export bundle (`Inbox.mbox/mbox`) is named after the
/// bundle (`Inbox`).
pub(crate) fn display_name(path: &Path, kind: MailboxKind) -> String {
    match (kind, path.file_name()) {
        (MailboxKind::Folder | MailboxKind::Maildir, Some(name)) => {
            name.to_string_lossy().into_owned()
        }
        (MailboxKind::Gzip, Some(_)) => {
            // `Inbox.mbox.gz` → `Inbox`, `Inbox.gz` → `Inbox`.
            let inner = Path::new(path.file_stem().unwrap_or_default());
            let known = inner
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("mbox") || e.eq_ignore_ascii_case("mbx"));
            if known {
                file_stem_name(inner)
            } else {
                inner.to_string_lossy().into_owned()
            }
        }
        (MailboxKind::Mbox, Some(name)) if name == "mbox" => match path.parent() {
            Some(bundle)
                if bundle
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("mbox")) =>
            {
                file_stem_name(bundle)
            }
            _ => file_stem_name(path),
        },
        _ => file_stem_name(path),
    }
}

fn base_info(id: &str, path: &Path, kind: MailboxKind, size: u64, mtime: i64) -> MailboxInfo {
    MailboxInfo {
        id: id.to_string(),
        path: path.to_string_lossy().into_owned(),
        name: display_name(path, kind),
        kind,
        size_bytes: size,
        modified_at: mtime,
        status: MailboxStatus::Error,
        status_message: None,
        status_reason: None,
        message_count: 0,
        error_count: 0,
        indexed_at: None,
        date_min: None,
        date_max: None,
        labels: Vec::new(),
        progress: None,
        selected_files: None,
        warnings: Vec::new(),
        archive_parts: Vec::new(),
        semantic: None,
        source: SourceState::default(),
    }
}

/// `ready` info of a complete index; `None` if the index is inconsistent with `mailbox-meta.json`.
fn ready_info(
    id: &str,
    path: &Path,
    meta: &MailboxMeta,
    index: &MailboxIndex,
    members: &Arc<Vec<PathBuf>>,
) -> Option<MailboxInfo> {
    let stats = index
        .stats()
        .inspect_err(|e| log::warn!("statistics of index {id}: {e}"))
        .ok()?;
    if stats.num_docs != meta.message_count {
        log::warn!(
            "index {id} inconsistent: {} documents for {} messages",
            stats.num_docs,
            meta.message_count
        );
        return None;
    }
    let labels = index.label_counts().unwrap_or_else(|e| {
        log::warn!("labels of index {id}: {e}");
        Vec::new()
    });
    let mut info = base_info(id, path, meta.kind, meta.size_bytes, meta.modified_at);
    info.source = SourceState {
        files: meta.source_files,
        layout: meta.source_layout,
        members: Arc::default(),
        import: meta.import,
        archive: None,
    };
    set_members(&mut info, Arc::clone(members));
    if let Some(archive) = &meta.archive {
        set_archive(&mut info, Arc::new(archive.clone()));
    }
    info.status = MailboxStatus::Ready;
    info.message_count = meta.message_count;
    info.error_count = meta.error_count;
    info.indexed_at = Some(meta.indexed_at);
    info.date_min = stats.date_min;
    info.date_max = stats.date_max;
    info.labels = labels;
    Some(info)
}

/// Entries of an `archive_zip` source: its name and its warnings (a single split part).
fn set_archive(info: &mut MailboxInfo, archive: Arc<ArchiveSource>) {
    info.name = archive.name.clone();
    info.archive_parts = archive.parts.clone();
    info.warnings = crate::import::archive::lone_split_part(&archive)
        .map(|part| Warning::new(WarningCode::TakeoutSplitPart, [("part", part.to_string())]))
        .into_iter()
        .collect();
    info.source.archive = Some(archive);
}

/// Files of a selection (empty otherwise), and their number sent to the frontend.
fn set_members(info: &mut MailboxInfo, members: Arc<Vec<PathBuf>>) {
    info.selected_files = (!members.is_empty()).then_some(members.len() as u64);
    info.source.members = members;
}

/// `Ok` if `path` is a folder, an I/O error (`NotFound` if it is something else) otherwise.
fn require_folder(path: &Path) -> Result<()> {
    let meta = std::fs::metadata(path).map_err(|e| {
        AppError::Io(std::io::Error::new(
            e.kind(),
            format!("{}: {e}", path.display()),
        ))
    })?;
    if meta.is_dir() {
        Ok(())
    } else {
        Err(AppError::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("{} is not a folder", path.display()),
        )))
    }
}

/// Sets the English text and the stable reason of the status.
fn set_reason(info: &mut MailboxInfo, reason: StatusReason) {
    info.status_message = Some(reason.message().to_string());
    info.status_reason = Some(reason);
}

/// Error of a job stopped by a full disk: `not_enough_disk_space`, or a write that failed with
/// `StorageFull` (in the indexer too).
fn is_disk_full(e: &AppError) -> bool {
    match e {
        AppError::Coded {
            code: ErrorCode::NotEnoughDiskSpace,
            ..
        } => true,
        AppError::Io(io) => io.kind() == std::io::ErrorKind::StorageFull,
        _ => false,
    }
}

/// `error` status with `message` (its reason if it is one of the `MSG_*` texts).
fn set_error(entry: &mut MailboxEntry, message: String) {
    entry.index = None;
    entry.info.status = MailboxStatus::Error;
    entry.info.status_reason = StatusReason::from_message(&message);
    entry.info.status_message = Some(message);
    entry.info.message_count = 0;
    entry.info.error_count = 0;
    entry.info.indexed_at = None;
    entry.info.date_min = None;
    entry.info.date_max = None;
    entry.info.labels = Vec::new();
}

fn status_label(status: MailboxStatus) -> &'static str {
    match status {
        MailboxStatus::Indexing => "indexing",
        MailboxStatus::Ready => "ready",
        MailboxStatus::Missing => "missing",
        MailboxStatus::Stale => "stale",
        MailboxStatus::Error => "error",
    }
}

/// Inline images as base64 data URLs: `image/*` parts with a `Content-ID` actually referenced by
/// `cid:` in the HTML, ≤ 2 MB each, at most [`INLINE_IMAGES_MAX_COUNT`] images and
/// [`INLINE_IMAGES_TOTAL_MAX_BYTES`] in total (beyond that, the image stays broken). The
/// message is parsed only once, whatever the number of images (linear cost).
fn inline_images(raw: &[u8], html: Option<&str>, attachments: &[Attachment]) -> Vec<InlineImage> {
    let referenced = cid_references(html.unwrap_or_default());
    if referenced.is_empty() {
        return Vec::new();
    }
    // Candidates (position, Content-ID, MIME type), within the announced budget (decoded size).
    let mut seen: HashSet<String> = HashSet::new();
    let mut wanted: Vec<(usize, &str, String)> = Vec::new();
    let mut announced = 0usize;
    // Referenced but omitted images (count, unit size or total budget exceeded).
    let mut omitted = 0usize;
    for (position, attachment) in attachments.iter().enumerate() {
        let Some(content_id) = attachment.content_id.as_deref().filter(|c| !c.is_empty()) else {
            continue;
        };
        let key = normalize_cid(content_id);
        if !referenced.contains(&key) || seen.contains(&key) {
            continue;
        }
        let mime = attachment.mime_type.trim().to_ascii_lowercase();
        let mime_ok = mime.starts_with("image/")
            && mime
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'.' | b'+' | b'-'));
        if !mime_ok {
            continue;
        }
        let size = usize::try_from(attachment.size).unwrap_or(usize::MAX);
        if wanted.len() >= INLINE_IMAGES_MAX_COUNT
            || size > INLINE_IMAGE_MAX_BYTES
            || announced.saturating_add(size) > INLINE_IMAGES_TOTAL_MAX_BYTES
        {
            omitted += 1;
            continue;
        }
        announced += size;
        seen.insert(key);
        wanted.push((position, content_id, mime));
    }
    if omitted > 0 {
        log::info!(
            "{omitted} inline image(s) omitted: at most {INLINE_IMAGES_MAX_COUNT} images, \
             {INLINE_IMAGE_MAX_BYTES} bytes each and {INLINE_IMAGES_TOTAL_MAX_BYTES} in total"
        );
    }
    if wanted.is_empty() {
        return Vec::new();
    }

    // A single parse of the message for all the images.
    let positions: Vec<usize> = wanted.iter().map(|(position, _, _)| *position).collect();
    let decoded = attachments_bytes(raw, &positions);
    let mut out = Vec::with_capacity(wanted.len());
    let mut total = 0usize;
    for ((_, content_id, mime), result) in wanted.into_iter().zip(decoded) {
        match result {
            Ok((_, bytes))
                if bytes.len() <= INLINE_IMAGE_MAX_BYTES
                    && total.saturating_add(bytes.len()) <= INLINE_IMAGES_TOTAL_MAX_BYTES =>
            {
                total += bytes.len();
                let data = base64::engine::general_purpose::STANDARD.encode(&bytes);
                out.push(InlineImage {
                    content_id: content_id.to_string(),
                    data_url: format!("data:{mime};base64,{data}"),
                    mime_type: mime,
                });
            }
            Ok(_) => log::info!("inline image {content_id} omitted: budget exceeded"),
            Err(e) => log::debug!("inline image {content_id} ignored: {e}"),
        }
    }
    out
}

/// Largest character boundary ≤ `max`.
fn char_floor(s: &str, max: usize) -> usize {
    let mut end = max.min(s.len());
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    end
}

/// Text body cut at `max` bytes (character boundary) followed by [`TRUNCATION_MARKER`].
fn truncate_text_body(mut text: String, max: usize) -> String {
    if text.len() <= max {
        return text;
    }
    text.truncate(char_floor(&text, max));
    text.push_str("\n\n");
    text.push_str(TRUNCATION_MARKER);
    text
}

/// Images written inside the HTML (`data:` URLs) are left out before anything is cut, largest
/// first, until the body fits in `max` bytes: the text of the message matters more. The page shows
/// a note in place of an image whose address is [`OMITTED_DATA_URL`].
fn drop_large_data_urls(html: String, max: usize) -> String {
    if html.len() <= max {
        return html;
    }
    let bytes = html.as_bytes();
    let mut urls: Vec<std::ops::Range<usize>> = Vec::new();
    let mut from = 0;
    while let Some(start) = memchr::memmem::find(&bytes[from..], b"data:").map(|at| from + at) {
        // Base64 may be folded over several lines: only the closing delimiter ends the URL.
        let rest = &bytes[start..];
        let length = match start.checked_sub(1).map(|before| bytes[before]) {
            Some(quote @ (b'"' | b'\'')) => memchr::memchr(quote, rest),
            Some(b'(') => memchr::memchr(b')', rest),
            _ => rest
                .iter()
                .position(|b| b.is_ascii_whitespace() || b"\"')&>".contains(b)),
        }
        .unwrap_or(rest.len());
        if length >= OMITTED_DATA_URL_MIN_BYTES {
            urls.push(start..start + length);
        }
        from = start + length.max(b"data:".len());
    }
    urls.sort_by_key(|url| std::cmp::Reverse(url.len()));
    let mut size = html.len();
    let needed = urls
        .iter()
        .take_while(|url| {
            let over = size > max;
            size = size.saturating_sub(url.len() - OMITTED_DATA_URL.len());
            over
        })
        .count();
    urls.truncate(needed);
    urls.sort_by_key(|url| url.start);
    let mut out = String::with_capacity(max.min(html.len()));
    let mut done = 0;
    for url in urls {
        out.push_str(html.get(done..url.start).unwrap_or_default());
        out.push_str(OMITTED_DATA_URL);
        done = url.end;
    }
    out.push_str(html.get(done..).unwrap_or_default());
    out
}

/// HTML body cut at `max` bytes, without a started tag (cut before an unclosed `<`), followed
/// by a [`TRUNCATION_MARKER`] paragraph.
fn truncate_html_body(mut html: String, max: usize) -> String {
    if html.len() <= max {
        return html;
    }
    let mut end = char_floor(&html, max);
    let kept = html.get(..end).unwrap_or_default();
    if let Some(open) = kept.rfind('<')
        && kept.rfind('>').is_none_or(|close| close < open)
    {
        end = open;
    }
    html.truncate(end);
    html.push_str("\n<p>");
    html.push_str(TRUNCATION_MARKER);
    html.push_str("</p>");
    html
}

/// `cid:` identifiers referenced in the HTML (normalised like [`normalize_cid`]), in a single
/// scan.
fn cid_references(html: &str) -> HashSet<String> {
    let bytes = html.as_bytes();
    let mut out = HashSet::new();
    let mut pos = 0;
    while let Some(found) = memchr::memchr2(b'c', b'C', bytes.get(pos..).unwrap_or_default()) {
        let start = pos + found;
        pos = start + 1;
        let is_cid = bytes
            .get(start..start + 4)
            .is_some_and(|w| w.eq_ignore_ascii_case(b"cid:"));
        if !is_cid {
            continue;
        }
        let value_start = start + 4;
        let rest = bytes.get(value_start..).unwrap_or_default();
        // `cid:<id>`: up to the closing `>`; otherwise up to an attribute or URL delimiter.
        let len = match rest.first() {
            Some(b'<') => memchr::memchr(b'>', rest).map_or(rest.len(), |end| end + 1),
            _ => rest
                .iter()
                .position(|b| {
                    b.is_ascii_whitespace() || matches!(b, b'"' | b'\'' | b'>' | b'<' | b')')
                })
                .unwrap_or(rest.len()),
        };
        if let Some(value) = html.get(value_start..value_start + len) {
            let key = normalize_cid(value);
            if !key.is_empty() {
                out.insert(key);
            }
        }
        pos = value_start + len;
    }
    out
}

/// Same normalisation as the frontend (`src/lib/sanitize.ts`): `%XX` decoding, without `<>` or
/// edge spaces, lowercase.
fn normalize_cid(value: &str) -> String {
    let decoded = percent_decode(value.trim());
    decoded
        .trim()
        .trim_start_matches('<')
        .trim_end_matches('>')
        .trim()
        .to_lowercase()
}

/// `%XX` decoding; value unchanged if a sequence is invalid (like a failing
/// `decodeURIComponent`).
pub(crate) fn percent_decode(value: &str) -> Cow<'_, str> {
    if !value.contains('%') {
        return Cow::Borrowed(value);
    }
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = bytes
                .get(i + 1..i + 3)
                .and_then(|h| std::str::from_utf8(h).ok())
                .and_then(|h| u8::from_str_radix(h, 16).ok());
            match hex {
                Some(b) => {
                    out.push(b);
                    i += 3;
                    continue;
                }
                None => return Cow::Borrowed(value),
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).map_or(Cow::Borrowed(value), Cow::Owned)
}

/// Maximum length (bytes) of a file name written to disk.
const MAX_FILENAME_BYTES: usize = 200;

/// Safe file name: without separators, `..`, control characters or characters forbidden on
/// Windows; never empty; Windows reserved names prefixed.
pub fn sanitize_filename(name: Option<&str>, mime_type: &str, index: usize) -> String {
    let base = name
        .map(|n| n.rsplit(['/', '\\']).next().unwrap_or(n))
        .unwrap_or("");
    let cleaned: String = base
        .chars()
        .map(|c| {
            if c.is_control()
                || is_invisible_format_char(c)
                || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
            {
                '_'
            } else {
                c
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches(|c: char| c == '.' || c.is_whitespace());
    let mut out = if trimmed.is_empty() {
        format!("attachment-{}{}", index + 1, extension_for_mime(mime_type))
    } else {
        trimmed.to_string()
    };
    if out.len() > MAX_FILENAME_BYTES {
        out = truncate_keeping_extension(&out, MAX_FILENAME_BYTES);
    }
    let stem_upper = out
        .split('.')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_uppercase();
    // COM0-9 / LPT0-9 are covered below; the superscript digits are reserved too.
    const RESERVED: [&str; 12] = [
        "CON",
        "PRN",
        "AUX",
        "NUL",
        "CONIN$",
        "CONOUT$",
        "COM\u{B9}",
        "COM\u{B2}",
        "COM\u{B3}",
        "LPT\u{B9}",
        "LPT\u{B2}",
        "LPT\u{B3}",
    ];
    let reserved = RESERVED.contains(&stem_upper.as_str())
        || ((stem_upper.starts_with("COM") || stem_upper.starts_with("LPT"))
            && stem_upper.len() == 4
            && stem_upper.as_bytes()[3].is_ascii_digit());
    if reserved {
        out.insert(0, '_');
    }
    out
}

/// Invisible formatting characters (Unicode category Cf): bidirectional controls
/// (`photo\u{202E}gpj.iso` displays as "photoosi.jpg"), zero-width spaces and joiners, soft
/// hyphen, BOM.
pub(crate) fn is_invisible_format_char(c: char) -> bool {
    matches!(
        c,
        '\u{00AD}'
            | '\u{061C}'
            | '\u{180E}'
            | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{206F}'
            | '\u{FEFF}'
            | '\u{FFF9}'..='\u{FFFB}'
    )
}

fn truncate_keeping_extension(name: &str, max: usize) -> String {
    let (stem, ext) = match name.rfind('.') {
        Some(dot) if name.len() - dot <= 16 && dot > 0 => (&name[..dot], &name[dot..]),
        _ => (name, ""),
    };
    let budget = max.saturating_sub(ext.len());
    let mut end = budget.min(stem.len());
    while end > 0 && !stem.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}{}", &stem[..end], ext)
}

fn extension_for_mime(mime: &str) -> &'static str {
    match mime.trim().to_ascii_lowercase().as_str() {
        "application/pdf" => ".pdf",
        "image/png" => ".png",
        "image/jpeg" | "image/jpg" => ".jpg",
        "image/gif" => ".gif",
        "image/webp" => ".webp",
        "text/plain" => ".txt",
        "text/html" => ".html",
        "text/calendar" => ".ics",
        "message/rfc822" => ".eml",
        "application/zip" => ".zip",
        _ => ".bin",
    }
}

/// Extensions refused by `open_attachment`: executables, scripts, shortcuts, installers, Office
/// add-ins, mountable disk images (classic quarantine bypass).
const DANGEROUS_EXTENSIONS: &[&str] = &[
    "accda",
    "accde",
    "accdr",
    "ade",
    "adp",
    "afploc",
    "app",
    "appimage",
    "application",
    "appinstaller",
    "appref-ms",
    "applescript",
    "appx",
    "appxbundle",
    "atloc",
    "bash",
    "bat",
    "chm",
    "cmd",
    "cnt",
    "com",
    "command",
    "cpl",
    "csh",
    "deskthemepack",
    "desktop",
    "diagcab",
    "dll",
    "dmg",
    "exe",
    "fileloc",
    "ftploc",
    "gadget",
    "hlp",
    "hta",
    "img",
    "inf",
    "inetloc",
    "ins",
    "iqy",
    "iso",
    "isp",
    "jar",
    "jnlp",
    "js",
    "jse",
    "ksh",
    "library-ms",
    "lnk",
    "mailloc",
    "mcf",
    "mda",
    "mde",
    "mpkg",
    "msc",
    "msi",
    "msix",
    "msixbundle",
    "msp",
    "mst",
    "msu",
    "ocx",
    "pif",
    "pkg",
    "pl",
    "ppam",
    "ps1",
    "ps1xml",
    "psc1",
    "psd1",
    "psm1",
    "py",
    "pyw",
    "pyz",
    "pyzw",
    "rb",
    "rdp",
    "reg",
    "run",
    "scf",
    "sct",
    "scpt",
    "scptd",
    "scr",
    "search-ms",
    "searchconnector-ms",
    "settingcontent-ms",
    "sh",
    "shb",
    "shs",
    "slk",
    "sparsebundle",
    "sparseimage",
    "sys",
    "terminal",
    "theme",
    "themepack",
    "tool",
    "url",
    "vb",
    "vbe",
    "vbs",
    "vhd",
    "vhdx",
    "webloc",
    "website",
    "workflow",
    "ws",
    "wsb",
    "wsc",
    "wsf",
    "wsh",
    "xbap",
    "xlam",
    "xll",
    "xnk",
    "xpi",
    "zsh",
];

/// Extensions opened only after confirmation: archives (arbitrary content), documents with
/// macros, HTML/SVG (opened in the browser with JavaScript enabled, without the protections of
/// the reading pane), certificates, OneNote, cabinets.
const CONFIRM_EXTENSIONS: &[&str] = &[
    "7z", "cab", "cer", "crt", "der", "docm", "dotm", "htm", "html", "mht", "mhtml", "one", "p7b",
    "potm", "ppsm", "pptm", "rar", "shtml", "sldm", "svg", "svgz", "xht", "xhtml", "xlsb", "xlsm",
    "xltm", "zip",
];

/// Risk of a direct opening (default application of the system).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttachmentRisk {
    /// Direct opening.
    Safe,
    /// Opening after explicit confirmation by the user.
    Confirm,
    /// Direct opening refused (save first).
    Blocked,
}

/// Risk of directly opening a file named `name` (final extension, case and trailing dots or
/// spaces ignored).
pub fn attachment_risk(name: &str) -> AttachmentRisk {
    let lower = name.trim_end_matches(['.', ' ']).to_ascii_lowercase();
    let Some((_, ext)) = lower.rsplit_once('.') else {
        return AttachmentRisk::Safe;
    };
    if DANGEROUS_EXTENSIONS.contains(&ext) {
        AttachmentRisk::Blocked
    } else if CONFIRM_EXTENSIONS.contains(&ext) {
        AttachmentRisk::Confirm
    } else {
        AttachmentRisk::Safe
    }
}

/// `true` if directly opening the file could run code.
pub fn is_dangerous_filename(name: &str) -> bool {
    attachment_risk(name) == AttachmentRisk::Blocked
}

#[cfg(test)]
mod import_tests;

#[cfg(test)]
mod archive_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::indexer::META_FILE;
    use std::sync::Condvar;
    use std::time::Duration;

    #[derive(Debug, Clone, PartialEq)]
    enum Event {
        Progress(IndexingProgress),
        Mailbox(Box<MailboxInfo>),
    }

    /// Test emitter: collects the events and wakes up the waits.
    #[derive(Default)]
    struct Collector {
        events: Mutex<Vec<Event>>,
        changed: Condvar,
    }

    impl Collector {
        fn push(&self, e: Event) {
            self.events.lock().expect("lock").push(e);
            self.changed.notify_all();
        }

        /// Waits (without polling) for a `mailbox-updated` event satisfying `pred`.
        fn wait_mailbox(&self, pred: impl Fn(&MailboxInfo) -> bool) -> MailboxInfo {
            let guard = self.events.lock().expect("lock");
            let (guard, timeout) = self
                .changed
                .wait_timeout_while(guard, Duration::from_secs(60), |events| {
                    !events
                        .iter()
                        .any(|e| matches!(e, Event::Mailbox(m) if pred(m)))
                })
                .expect("wait");
            assert!(
                !timeout.timed_out(),
                "expected event not received: {guard:?}"
            );
            guard
                .iter()
                .find_map(|e| match e {
                    Event::Mailbox(m) if pred(m) => Some(MailboxInfo::clone(m)),
                    _ => None,
                })
                .expect("event")
        }

        fn progress(&self) -> Vec<IndexingProgress> {
            self.events
                .lock()
                .expect("lock")
                .iter()
                .filter_map(|e| match e {
                    Event::Progress(p) => Some(p.clone()),
                    Event::Mailbox(_) => None,
                })
                .collect()
        }

        fn mailbox_events(&self) -> usize {
            self.events
                .lock()
                .expect("lock")
                .iter()
                .filter(|e| matches!(e, Event::Mailbox(_)))
                .count()
        }
    }

    impl Emitter for Collector {
        fn emit_progress(&self, progress: &IndexingProgress) {
            self.push(Event::Progress(progress.clone()));
        }
        fn emit_mailbox(&self, mailbox: &MailboxInfo) {
            self.push(Event::Mailbox(Box::new(mailbox.clone())));
        }
    }

    fn fixture(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("fixtures")
            .join(name)
    }

    struct Env {
        _tmp: tempfile::TempDir,
        data: PathBuf,
        work: PathBuf,
        state: AppState,
    }

    fn env() -> Env {
        let tmp = tempfile::tempdir().expect("tempdir");
        let data = tmp.path().join("data");
        let work = tmp.path().join("work");
        std::fs::create_dir_all(&work).expect("mkdir");
        let state = AppState::new(data.clone()).with_temp_dir(tmp.path().join("tmp"));
        Env {
            _tmp: tmp,
            data,
            work,
            state,
        }
    }

    /// Copies a fixture into the work directory (so that it can be modified).
    fn copy_fixture(env: &Env, name: &str) -> PathBuf {
        let dest = env.work.join(name);
        std::fs::copy(fixture(name), &dest).expect("copy");
        dest
    }

    fn open_ready(env: &Env, path: &Path) -> (MailboxInfo, Arc<Collector>) {
        let collector = Arc::new(Collector::default());
        let info = env
            .state
            .open_mailbox(path, collector.clone())
            .expect("open");
        let ready = if info.status == MailboxStatus::Ready {
            info
        } else {
            assert_eq!(info.status, MailboxStatus::Indexing);
            collector.wait_mailbox(|m| m.id == info.id && m.status != MailboxStatus::Indexing)
        };
        assert_eq!(ready.status, MailboxStatus::Ready, "{ready:?}");
        (ready, collector)
    }

    #[test]
    fn mailbox_id_is_16_hex_and_stable_across_path_spellings() {
        let env = env();
        let path = copy_fixture(&env, "bom.mbox");
        let id = AppState::mailbox_id_for(&path);
        assert_eq!(id.len(), 16);
        assert!(id.chars().all(|c| c.is_ascii_hexdigit()));
        let indirect = env.work.join(".").join("bom.mbox");
        assert_eq!(AppState::mailbox_id_for(&indirect), id);
        let other = copy_fixture(&env, "crlf.mbox");
        assert_ne!(AppState::mailbox_id_for(&other), id);
        // Non-existent path: no panic, an identifier all the same.
        assert_eq!(
            AppState::mailbox_id_for(Path::new("/nope/x.mbox")).len(),
            16
        );
    }

    #[test]
    fn strips_windows_verbatim_prefix() {
        assert_eq!(
            strip_verbatim_prefix(r"\\?\C:\Users\a\b.mbox").as_deref(),
            Some(r"C:\Users\a\b.mbox")
        );
        assert_eq!(
            strip_verbatim_prefix(r"\\?\UNC\srv\share\b.mbox").as_deref(),
            Some(r"\\srv\share\b.mbox")
        );
        assert_eq!(strip_verbatim_prefix("/usr/x"), None);
        assert_eq!(strip_verbatim_prefix(r"\\?\Volume{x}\y"), None);
    }

    #[test]
    fn open_indexes_in_background_then_becomes_ready() {
        let env = env();
        let path = copy_fixture(&env, "gmail-takeout-sample.mbox");
        let collector = Arc::new(Collector::default());
        let info = env
            .state
            .open_mailbox(&path, collector.clone())
            .expect("open");
        assert_eq!(info.status, MailboxStatus::Indexing);
        assert_eq!(info.name, "gmail-takeout-sample");
        assert_eq!(info.id, AppState::mailbox_id_for(&path));
        assert!(info.progress.is_some());

        let ready = collector.wait_mailbox(|m| m.status == MailboxStatus::Ready);
        assert_eq!(ready.message_count, 30);
        assert_eq!(ready.error_count, 0);
        assert!(ready.indexed_at.is_some());
        assert!(ready.date_min.is_some() && ready.date_max >= ready.date_min);
        assert!(ready.progress.is_none());
        let inbox = ready
            .labels
            .iter()
            .find(|l| l.label == "Inbox")
            .expect("Inbox");
        assert_eq!(inbox.count, 13);

        let progress = collector.progress();
        assert_eq!(progress.last().map(|p| p.phase), Some(IndexingPhase::Done));
        assert!(progress.iter().all(|p| p.mailbox_id == info.id));
        assert!(env.state.index_dir(&info.id).join(META_FILE).is_file());
        assert_eq!(env.state.list(), vec![ready]);
    }

    #[test]
    fn reopening_known_ready_path_does_not_reindex() {
        let env = env();
        let path = copy_fixture(&env, "gmail-takeout-sample.mbox");
        let (ready, first) = open_ready(&env, &path);
        let collector = Arc::new(Collector::default());
        let again = env
            .state
            .open_mailbox(&path, collector.clone())
            .expect("open");
        assert_eq!(again, ready);
        assert!(collector.progress().is_empty());
        assert_eq!(first.mailbox_events(), 1);
    }

    #[test]
    fn opening_twice_while_indexing_starts_a_single_job() {
        let env = env();
        let path = copy_fixture(&env, "gmail-takeout-sample.mbox");
        let collector = Arc::new(Collector::default());
        let a = env.state.open_mailbox(&path, collector.clone()).expect("a");
        let b = env.state.open_mailbox(&path, collector.clone()).expect("b");
        assert_eq!(a.id, b.id);
        collector.wait_mailbox(|m| m.status == MailboxStatus::Ready);
        let dones = collector
            .progress()
            .iter()
            .filter(|p| p.phase == IndexingPhase::Done)
            .count();
        assert_eq!(dones, 1);
    }

    #[test]
    fn existing_index_is_reused_by_a_new_state() {
        let env = env();
        let path = copy_fixture(&env, "gmail-takeout-sample.mbox");
        let (ready, _) = open_ready(&env, &path);

        // New state, registry missing: the index on disk is reused instantly.
        std::fs::remove_file(env.data.join(REGISTRY_FILE)).expect("rm registry");
        let fresh = AppState::new(env.data.clone());
        let collector = Arc::new(Collector::default());
        let info = fresh.open_mailbox(&path, collector.clone()).expect("open");
        assert_eq!(info.status, MailboxStatus::Ready);
        assert_eq!(info.message_count, 30);
        assert_eq!(info.labels, ready.labels);
        assert!(collector.progress().is_empty());
    }

    #[test]
    fn registry_restores_ready_missing_and_stale() {
        let env = env();
        let ready_path = copy_fixture(&env, "gmail-takeout-sample.mbox");
        let missing_path = copy_fixture(&env, "crlf.mbox");
        let stale_path = copy_fixture(&env, "dates.mbox");
        let mut ids = HashMap::new();
        for p in [&ready_path, &missing_path, &stale_path] {
            let (info, _) = open_ready(&env, p);
            ids.insert(p.clone(), info.id);
        }
        std::fs::remove_file(&missing_path).expect("rm");
        let mut data = std::fs::read(&stale_path).expect("read");
        data.extend_from_slice(b"\nFrom a@b Mon Jan  8 09:15:00 2024\nSubject: new\n\nhello\n");
        std::fs::write(&stale_path, data).expect("write");

        let restored = AppState::load(env.data.clone());
        let list = restored.list();
        assert_eq!(list.len(), 3);
        let status_of = |p: &Path| {
            list.iter()
                .find(|m| Some(&m.id) == ids.get(p))
                .map(|m| (m.status, m.message_count))
                .expect("mailbox")
        };
        assert_eq!(status_of(&ready_path), (MailboxStatus::Ready, 30));
        assert_eq!(status_of(&missing_path).0, MailboxStatus::Missing);
        assert_eq!(status_of(&stale_path).0, MailboxStatus::Stale);
        let reason_of = |p: &Path| {
            list.iter()
                .find(|m| Some(&m.id) == ids.get(p))
                .map(|m| (m.status_reason, m.status_message.clone()))
                .expect("mailbox")
        };
        assert_eq!(reason_of(&ready_path), (None, None));
        assert_eq!(
            reason_of(&missing_path),
            (Some(StatusReason::Missing), Some(MSG_MISSING.to_string()))
        );
        assert_eq!(
            reason_of(&stale_path),
            (Some(StatusReason::Modified), Some(MSG_MODIFIED.to_string()))
        );
        let ready_id = AppState::mailbox_id_for(&ready_path);
        assert_eq!(
            restored
                .search(&ready_id, "", 0, 50, None)
                .expect("search")
                .total,
            30
        );

        // Reopening an outdated path restarts indexing.
        let collector = Arc::new(Collector::default());
        let info = restored
            .open_mailbox(&stale_path, collector.clone())
            .expect("open stale");
        assert_eq!(info.status, MailboxStatus::Indexing);
        let ready = collector.wait_mailbox(|m| m.status == MailboxStatus::Ready);
        assert_eq!(ready.message_count, 4);
    }

    #[test]
    fn index_format_change_forces_reindex_but_app_version_is_informative() {
        let env = env();
        let path = copy_fixture(&env, "gmail-takeout-sample.mbox");
        let (ready, _) = open_ready(&env, &path);
        let meta_path = env.state.index_dir(&ready.id).join(META_FILE);
        let mut meta: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&meta_path).expect("read")).expect("json");
        assert_eq!(meta["index_format"], INDEX_FORMAT_VERSION);

        // Another version of the application, same index format: reused.
        meta["app_version"] = "0.0.1".into();
        std::fs::write(&meta_path, meta.to_string()).expect("write");
        let restored = AppState::load(env.data.clone());
        assert_eq!(
            restored.list().pop().map(|m| m.status),
            Some(MailboxStatus::Ready)
        );

        // v0.1 index (no `index_format`): outdated, reindexed on reopening.
        meta.as_object_mut().expect("object").remove("index_format");
        std::fs::write(&meta_path, meta.to_string()).expect("write");
        let restored = AppState::load(env.data.clone());
        let info = restored.list().pop().expect("mailbox");
        assert_eq!(info.status, MailboxStatus::Stale);
        assert_eq!(info.status_message.as_deref(), Some(MSG_OLD_FORMAT));
        assert_eq!(info.status_reason, Some(StatusReason::OldFormat));
        let collector = Arc::new(Collector::default());
        let reopened = restored
            .open_mailbox(&path, collector.clone())
            .expect("open");
        assert_eq!(reopened.status, MailboxStatus::Indexing);
        let again = collector.wait_mailbox(|m| m.status == MailboxStatus::Ready);
        assert_eq!(again.message_count, 30);
    }

    #[test]
    fn status_reasons_serialise_in_snake_case_and_map_the_msg_texts() {
        let names: Vec<String> = StatusReason::ALL
            .iter()
            .map(|r| {
                serde_json::to_value(r)
                    .expect("json")
                    .as_str()
                    .unwrap_or_default()
                    .to_string()
            })
            .collect();
        assert_eq!(
            names,
            [
                "cancelled",
                "missing",
                "modified",
                "incomplete",
                "old_format",
                "unreadable_index",
                "internal",
                "no_mail_files",
                "too_many_files",
                "not_enough_disk_space"
            ]
        );
        for reason in StatusReason::ALL {
            assert_eq!(StatusReason::from_message(reason.message()), Some(reason));
        }
        assert_eq!(StatusReason::from_message("I/O: disk full"), None);
        // `docs/messages.md` lists each constant with its reason and its text.
        let doc = include_str!("../../docs/messages.md");
        for (constant, reason) in [
            ("MSG_CANCELLED", StatusReason::Cancelled),
            ("MSG_MISSING", StatusReason::Missing),
            ("MSG_MODIFIED", StatusReason::Modified),
            ("MSG_INCOMPLETE", StatusReason::Incomplete),
            ("MSG_OLD_FORMAT", StatusReason::OldFormat),
            ("MSG_UNREADABLE_INDEX", StatusReason::UnreadableIndex),
            ("MSG_INTERNAL", StatusReason::Internal),
            ("MSG_NO_MAIL_FILES", StatusReason::NoMailFiles),
            ("MSG_TOO_MANY_FILES", StatusReason::TooManyFiles),
            (
                "MSG_NOT_ENOUGH_DISK_SPACE",
                StatusReason::NotEnoughDiskSpace,
            ),
        ] {
            let name = serde_json::to_value(reason).expect("json");
            let row = format!(
                "| `{constant}` | `{}` | `{}` |",
                name.as_str().unwrap_or_default(),
                reason.message()
            );
            assert!(doc.contains(&row), "{row}");
        }
    }

    #[test]
    fn mailbox_info_serialises_status_reason() {
        let mut info = base_info(
            "0123456789abcdef",
            Path::new("/x/inbox.mbox"),
            MailboxKind::Mbox,
            1,
            2,
        );
        let json = serde_json::to_value(&info).expect("json");
        assert_eq!(json["status_reason"], serde_json::Value::Null);
        info.status = MailboxStatus::Stale;
        set_reason(&mut info, StatusReason::OldFormat);
        let json = serde_json::to_value(&info).expect("json");
        assert_eq!(json["status_reason"], "old_format");
        assert_eq!(json["status_message"], "Index format outdated");
    }

    #[test]
    fn set_error_derives_the_reason_from_the_message() {
        let mut entry = MailboxEntry {
            info: base_info(
                "0123456789abcdef",
                Path::new("/x/inbox.mbox"),
                MailboxKind::Mbox,
                1,
                2,
            ),
            index: None,
            cancel: None,
        };
        set_error(&mut entry, MSG_INTERNAL.to_string());
        assert_eq!(entry.info.status_reason, Some(StatusReason::Internal));
        set_error(&mut entry, "I/O: disk full".to_string());
        assert_eq!(entry.info.status_reason, None);
        assert_eq!(entry.info.status_message.as_deref(), Some("I/O: disk full"));
    }

    #[test]
    fn settings_are_persisted_and_restored() {
        use crate::settings::Language;
        let env = env();
        assert_eq!(env.state.settings(), Settings::default());
        let fr = Settings {
            language: Language::Fr,
            ..Settings::default()
        };
        assert_eq!(env.state.set_settings(fr.clone()).expect("set"), fr);
        assert_eq!(env.state.settings(), fr);
        assert_eq!(AppState::load(env.data.clone()).settings(), fr);
        // Corrupt file: defaults.
        std::fs::write(env.data.join(crate::settings::SETTINGS_FILE), b"{oops").expect("write");
        assert_eq!(
            AppState::load(env.data.clone()).settings(),
            Settings::default()
        );
    }

    #[test]
    fn failed_settings_write_keeps_previous_settings() {
        use crate::settings::Language;
        let tmp = tempfile::tempdir().expect("tmp");
        // The data "directory" is a file: the write fails.
        let data = tmp.path().join("data");
        std::fs::write(&data, b"").expect("write");
        let state = AppState::new(data);
        let fr = Settings {
            language: Language::Fr,
            ..Settings::default()
        };
        assert!(state.set_settings(fr).is_err());
        assert_eq!(state.settings(), Settings::default());
    }

    /// `latest.json` of a release newer than any real version.
    #[cfg(feature = "gui")]
    const LATEST_BODY: &[u8] = br#"{"version":"99.0.0","date":"2026-12-09","url":"https://github.com/baptgb/mbox-viewer/releases/tag/v99.0.0"}"#;

    #[cfg(feature = "gui")]
    fn update_fetcher() -> crate::net::FakeFetcher {
        crate::net::FakeFetcher::default().with_answer(
            crate::update::LATEST_URL,
            200,
            &[],
            LATEST_BODY,
        )
    }

    #[cfg(feature = "gui")]
    fn requests(fetcher: &crate::net::FakeFetcher) -> usize {
        fetcher.requests.lock().expect("lock").len()
    }

    #[cfg(feature = "gui")]
    #[test]
    fn update_last_checked_is_persisted_with_the_other_settings_kept() {
        use crate::settings::{Language, UpdateSettings};
        let env = env();
        let mut settings = Settings {
            language: Language::Fr,
            ..Settings::default()
        };
        settings.updates = UpdateSettings {
            check: true,
            skipped: Some("0.12.0".into()),
            last_checked: None,
        };
        env.state.set_settings(settings.clone()).expect("set");

        env.state.set_update_last_checked(1_700_000_000);
        settings.updates.last_checked = Some(1_700_000_000);
        assert_eq!(env.state.settings(), settings);
        assert_eq!(AppState::load(env.data.clone()).settings(), settings);
        // A later `set_settings` (frontend copy without the value) keeps it.
        let mut frontend = settings.clone();
        frontend.updates.last_checked = None;
        let stored = env.state.set_settings(frontend).expect("set");
        assert_eq!(stored.updates.last_checked, Some(1_700_000_000));
    }

    #[cfg(feature = "gui")]
    #[test]
    fn update_last_checked_never_replaces_an_unreadable_settings_file() {
        let env = env();
        std::fs::create_dir_all(&env.data).expect("mkdir");
        let file = env.data.join(crate::settings::SETTINGS_FILE);
        std::fs::write(&file, b"{oops").expect("write");
        let state = AppState::load(env.data.clone());
        state.set_update_last_checked(42);
        assert_eq!(state.settings().updates.last_checked, Some(42));
        assert_eq!(std::fs::read(&file).expect("read"), b"{oops");
    }

    #[cfg(feature = "gui")]
    #[test]
    fn update_last_checked_write_failure_is_not_an_error() {
        let tmp = tempfile::tempdir().expect("tmp");
        let data = tmp.path().join("data");
        std::fs::write(&data, b"").expect("write");
        let state = AppState::new(data);
        state.set_update_last_checked(42);
        assert_eq!(state.settings().updates.last_checked, Some(42));
    }

    #[cfg(feature = "gui")]
    #[test]
    fn an_update_check_records_its_time_and_keeps_the_last_result() {
        let env = env();
        assert!(env.state.last_update_check().is_none());
        let fetcher = update_fetcher();
        let check = env.state.run_update_check(&fetcher, 1_000).expect("check");
        assert_eq!(check.current, APP_VERSION);
        assert_eq!(check.latest, "99.0.0");
        assert!(check.newer);
        assert_eq!(check.checked_at, 1_000);
        assert_eq!(env.state.settings().updates.last_checked, Some(1_000));
        assert_eq!(
            env.state.last_update_check().map(|c| c.latest),
            Some("99.0.0".to_string())
        );

        // A failure passes through, counts as a check and keeps the previous result.
        let failing = crate::net::FakeFetcher::default();
        let err = env
            .state
            .run_update_check(&failing, 2_000)
            .expect_err("404");
        assert_eq!(err.code(), Some(ErrorCode::UpdateCheckFailed));
        assert_eq!(env.state.settings().updates.last_checked, Some(2_000));
        assert_eq!(
            env.state.last_update_check().map(|c| c.checked_at),
            Some(1_000)
        );
    }

    #[cfg(feature = "gui")]
    #[test]
    fn startup_update_check_follows_the_setting_and_the_interval() {
        use crate::update::CHECK_INTERVAL_SECS;
        let env = env();
        let fetcher = update_fetcher();
        // Off (the default): no request, nothing written.
        assert!(env.state.startup_update_check(&fetcher, 10_000).is_none());
        assert_eq!(requests(&fetcher), 0);
        assert_eq!(env.state.settings().updates.last_checked, None);

        let mut settings = env.state.settings();
        settings.updates.check = true;
        env.state.set_settings(settings).expect("set");
        let check = env
            .state
            .startup_update_check(&fetcher, 10_000)
            .expect("checked");
        assert_eq!(check.checked_at, 10_000);
        assert_eq!(requests(&fetcher), 1);
        assert_eq!(env.state.settings().updates.last_checked, Some(10_000));
        assert_eq!(
            env.state.last_update_check().map(|c| c.checked_at),
            Some(10_000)
        );

        // Within 24 hours: no request.
        let soon = 10_000 + CHECK_INTERVAL_SECS - 1;
        assert!(env.state.startup_update_check(&fetcher, soon).is_none());
        assert_eq!(requests(&fetcher), 1);

        // Due again; a failure answers None but still counts as a check.
        let due = 10_000 + CHECK_INTERVAL_SECS;
        let failing = crate::net::FakeFetcher::default();
        assert!(env.state.startup_update_check(&failing, due).is_none());
        assert_eq!(requests(&failing), 1);
        assert_eq!(env.state.settings().updates.last_checked, Some(due));
        assert_eq!(
            env.state.last_update_check().map(|c| c.checked_at),
            Some(10_000)
        );
    }

    #[test]
    fn mcp_token_is_regenerated_and_removed_mailboxes_are_unshared() {
        let env = env();
        let path = copy_fixture(&env, "gmail-takeout-sample.mbox");
        let (info, _) = open_ready(&env, &path);
        let mut settings = env.state.settings();
        settings.mcp.enabled = true;
        settings.mcp.allowed_mailboxes = vec![info.id.clone(), "fedcba9876543210".into()];
        let stored = env.state.set_settings(settings).expect("set");
        // An id that is neither registered nor already shared is never added.
        assert_eq!(stored.mcp.allowed_mailboxes, vec![info.id.clone()]);
        let token = stored.mcp.token.clone().expect("token generated");
        let regenerated = env.state.regenerate_mcp_token().expect("regenerate");
        let new_token = regenerated.mcp.token.clone().expect("token");
        assert_ne!(new_token, token);
        assert!(crate::settings::is_valid_mcp_token(&new_token));
        assert_eq!(
            regenerated.mcp.allowed_mailboxes,
            stored.mcp.allowed_mailboxes
        );
        env.state.remove(&info.id).expect("remove");
        let after = env.state.settings();
        assert!(after.mcp.allowed_mailboxes.is_empty());
        assert_eq!(crate::settings::load(&env.data), after, "persisted");
    }

    #[test]
    fn stale_settings_copy_cannot_share_a_removed_mailbox_again() {
        use crate::settings::Language;
        let env = env();
        let path = copy_fixture(&env, "gmail-takeout-sample.mbox");
        let (info, _) = open_ready(&env, &path);
        let mut settings = env.state.settings();
        settings.mcp.enabled = true;
        settings.mcp.allowed_mailboxes = vec![info.id.clone()];
        // The frontend keeps this copy of the settings while the mailbox is removed.
        let frontend_copy = env.state.set_settings(settings).expect("share");
        assert_eq!(frontend_copy.mcp.allowed_mailboxes, vec![info.id.clone()]);
        env.state.remove(&info.id).expect("remove");
        assert!(env.state.settings().mcp.allowed_mailboxes.is_empty());
        // Any later setting change sends the stale list back.
        let stored = env
            .state
            .set_settings(Settings {
                language: Language::Fr,
                ..frontend_copy
            })
            .expect("language change");
        assert!(stored.mcp.allowed_mailboxes.is_empty(), "{stored:?}");
        assert!(
            crate::settings::load(&env.data)
                .mcp
                .allowed_mailboxes
                .is_empty()
        );
        // Reopening the same file (same id) does not share it again.
        let (reopened, _) = open_ready(&env, &path);
        assert_eq!(reopened.id, info.id);
        assert!(env.state.settings().mcp.allowed_mailboxes.is_empty());
        // An id saved before this rule (stored but no longer registered) is kept until unticked.
        let mut legacy = env.state.settings();
        legacy.mcp.allowed_mailboxes = vec!["fedcba9876543210".into()];
        crate::settings::save(&env.data, &legacy).expect("save");
        let state = AppState::load(env.data.clone());
        let kept = state.set_settings(state.settings()).expect("set");
        assert_eq!(
            kept.mcp.allowed_mailboxes,
            vec!["fedcba9876543210".to_string()]
        );
    }

    #[cfg(unix)]
    #[test]
    fn failed_index_swap_keeps_the_previous_index_in_service() {
        use std::os::unix::fs::PermissionsExt;
        let env = env();
        let path = copy_fixture(&env, "gmail-takeout-sample.mbox");
        let (ready, _) = open_ready(&env, &path);
        // An undeletable `<id>.old` makes the swap fail after the old index was detached (the
        // situation of Windows when another process has files of the index open).
        let mut old = env.state.index_dir(&ready.id).into_os_string();
        old.push(OLD_SUFFIX);
        let old = PathBuf::from(old);
        std::fs::create_dir_all(&old).expect("mkdir");
        std::fs::write(old.join("held"), b"x").expect("write");
        std::fs::set_permissions(&old, std::fs::Permissions::from_mode(0o500)).expect("chmod");
        // The vectors of the local model move with a reindex: they must come back with the
        // previous index.
        let vectors = crate::model::store::store_path(&env.state.index_dir(&ready.id));
        drop(crate::model::store::StoreWriter::open(&vectors, 8, 1).expect("vectors"));
        let collector = Arc::new(Collector::default());
        env.state
            .reindex(&ready.id, collector.clone())
            .expect("reindex");
        let done = collector.wait_mailbox(|m| m.id == ready.id);
        std::fs::set_permissions(&old, std::fs::Permissions::from_mode(0o700)).expect("chmod");
        assert!(
            vectors.is_file(),
            "the vectors were lost with the staging folder"
        );
        assert_eq!(done.status, MailboxStatus::Ready, "{done:?}");
        assert_eq!(done.message_count, ready.message_count);
        assert_eq!(
            env.state
                .search(&ready.id, "", 0, 0, None)
                .expect("search")
                .total,
            ready.message_count
        );
        assert!(!env.state.staging_dir(&ready.id).exists());
    }

    // ------------------------------------------------------------ annotations

    fn tag_id(view: &AnnotationsView, name: &str) -> String {
        view.tags
            .iter()
            .find(|t| t.name == name)
            .map(|t| t.id.clone())
            .expect("tag")
    }

    fn folder_id(view: &AnnotationsView, name: &str) -> String {
        view.folders
            .iter()
            .find(|f| f.name == name)
            .map(|f| f.id.clone())
            .expect("folder")
    }

    fn result_ids(resp: &SearchResponse) -> Vec<u64> {
        let mut ids: Vec<u64> = resp.items.iter().map(|s| s.id).collect();
        ids.sort_unstable();
        ids
    }

    #[test]
    fn tags_are_searchable_and_decorate_results_and_messages() {
        let env = env();
        let path = copy_fixture(&env, "gmail-takeout-sample.mbox");
        let (ready, _) = open_ready(&env, &path);
        let id = ready.id.as_str();
        let view = env.state.create_tag(id, "Urgent", 0).expect("tag");
        let urgent = tag_id(&view, "Urgent");
        let view = env.state.create_tag(id, "Atlas", 3).expect("tag");
        let atlas = tag_id(&view, "Atlas");
        let view = env
            .state
            .set_message_tags(id, &[0, 2, 9999], &[atlas.clone(), urgent.clone()], &[])
            .expect("set");
        assert_eq!(
            view.tags.iter().map(|t| t.count).collect::<Vec<_>>(),
            vec![2, 2]
        );

        let resp = env
            .state
            .search(id, "tag:urgent", 0, 50, None)
            .expect("search");
        assert_eq!(result_ids(&resp), vec![0, 2]);
        assert!(resp.highlight_terms.is_empty());
        // Order of the tag_ids = creation order (Urgent before Atlas), not the order of application.
        assert!(
            resp.items
                .iter()
                .all(|s| s.tag_ids == vec![urgent.clone(), atlas.clone()])
        );

        // Negation and combination with other operators.
        let resp = env
            .state
            .search(id, "-tag:Urgent", 0, 50, None)
            .expect("not");
        assert_eq!(resp.total, 28);
        assert!(resp.items.iter().all(|s| s.tag_ids.is_empty()));
        let resp = env
            .state
            .search(id, "tag:Atlas has:attachment", 0, 50, None)
            .expect("has");
        assert_eq!(result_ids(&resp), vec![2]);
        let resp = env
            .state
            .search(id, "tag:Atlas from:alice", 0, 50, None)
            .expect("from");
        assert!(
            !resp.items.is_empty() && resp.total < 2,
            "{:?}",
            result_ids(&resp)
        );
        assert!(resp.items.iter().all(|s| {
            s.from
                .iter()
                .any(|a| a.address.as_deref().unwrap_or("").contains("alice"))
        }));

        // Unknown tag: no result + warning.
        let resp = env
            .state
            .search(id, "tag:Nope", 0, 50, None)
            .expect("unknown");
        assert_eq!(resp.total, 0);
        assert!(
            resp.warnings.iter().any(|w| w.code == "unknown_tag"
                && w.params.get("name").map(String::as_str) == Some("Nope")
                && w.message == "Unknown tag: \"Nope\""),
            "{:?}",
            resp.warnings
        );

        // get_message: summary and thread decorated.
        let detail = env.state.get_message(id, 0).expect("message");
        assert_eq!(detail.summary.tag_ids, vec![urgent.clone(), atlas.clone()]);
        let in_thread: Vec<(u64, Vec<String>)> = detail
            .thread
            .iter()
            .map(|s| (s.id, s.tag_ids.clone()))
            .collect();
        assert!(in_thread.contains(&(0, vec![urgent.clone(), atlas.clone()])));
        assert!(in_thread.contains(&(1, Vec::new())));
        assert!(in_thread.contains(&(2, vec![urgent.clone(), atlas.clone()])));

        // Removing a tag from a message.
        let view = env
            .state
            .set_message_tags(id, &[2], &[], std::slice::from_ref(&urgent))
            .expect("rm");
        assert_eq!(
            view.tags.iter().find(|t| t.id == urgent).map(|t| t.count),
            Some(1)
        );
        assert!(
            env.state
                .set_message_tags(id, &[2], &["t_nope".into()], &[])
                .is_err()
        );
    }

    #[test]
    fn dynamic_folders_follow_their_query_and_refresh_when_stale() {
        let env = env();
        let path = copy_fixture(&env, "gmail-takeout-sample.mbox");
        let (ready, _) = open_ready(&env, &path);
        let id = ready.id.as_str();
        let news_query = "from:newsletter@techweekly.example";
        // Above the cap: nothing is created.
        let err = env
            .state
            .create_dynamic_folder_capped(id, "News", news_query, 4)
            .expect_err("cap");
        assert_eq!(err.code(), Some(ErrorCode::FolderCap));
        assert!(
            env.state
                .get_annotations(id)
                .expect("view")
                .folders
                .is_empty()
        );

        let news = env
            .state
            .create_dynamic_folder(id, "News", news_query)
            .expect("dynamic");
        assert_eq!(news.kind, crate::annotations::FolderKind::Dynamic);
        assert_eq!(news.count, 5);
        assert_eq!(news.query.as_deref(), Some(news_query));
        assert!(!news.stale && news.refreshed_at.is_some());
        let resp = env
            .state
            .search(id, "folder:News", 0, 50, None)
            .expect("search");
        assert_eq!(result_ids(&resp), vec![12, 13, 14, 15, 16]);

        // Hand edits are refused with a code.
        for err in [
            env.state
                .add_to_folder(id, &news.id, &[0])
                .expect_err("add"),
            env.state
                .remove_from_folder(id, &news.id, &[12])
                .expect_err("remove"),
            env.state
                .add_search_to_folder(id, &news.id, "")
                .expect_err("add search"),
        ] {
            assert_eq!(err.code(), Some(ErrorCode::DynamicFolderNotEditable));
        }

        // A dynamic folder over a tag and another dynamic folder.
        let view = env.state.create_tag(id, "Keep", 0).expect("tag");
        let keep = tag_id(&view, "Keep");
        let kept = env
            .state
            .create_dynamic_folder(id, "Kept news", "tag:Keep folder:News")
            .expect("kept");
        assert_eq!(kept.count, 0);
        env.state
            .set_message_tags(id, &[0, 13], std::slice::from_ref(&keep), &[])
            .expect("tag");
        let folders = env.state.get_annotations(id).expect("view").folders;
        assert!(folders.iter().any(|f| f.id == kept.id && f.stale));
        assert!(folders.iter().any(|f| f.id == news.id && !f.stale));
        let synced = env.state.sync_dynamic_folders(id).expect("sync");
        let kept_now = synced.iter().find(|f| f.id == kept.id).expect("kept");
        assert_eq!((kept_now.count, kept_now.stale), (1, false));
        assert_eq!(synced.len(), 2);
        // Nothing stale: the file is not rewritten.
        let file = env.state.annotations_path(id);
        let before = std::fs::read(&file).expect("read");
        env.state.sync_dynamic_folders(id).expect("sync");
        assert_eq!(std::fs::read(&file).expect("read"), before);

        // A new query; a static folder has none to edit.
        let edited = env
            .state
            .set_folder_query(id, &news.id, "from:newsletter@techweekly.example tag:Keep")
            .expect("edit");
        assert_eq!(edited.count, 1);
        let synced = env.state.sync_dynamic_folders(id).expect("sync");
        assert!(synced.iter().all(|f| !f.stale));
        let view = env.state.create_folder(id, "Plain", None).expect("plain");
        let plain = folder_id(&view, "Plain");
        assert_eq!(
            env.state
                .set_folder_query(id, &plain, "x")
                .expect_err("static")
                .code(),
            Some(ErrorCode::FolderNotDynamic)
        );
        assert_eq!(
            env.state
                .refresh_dynamic_folder(id, &plain)
                .expect_err("static")
                .code(),
            Some(ErrorCode::FolderNotDynamic)
        );
        let refreshed = env
            .state
            .refresh_dynamic_folder(id, &news.id)
            .expect("refresh");
        assert_eq!(refreshed.count, 1);

        // A reindex gives a new index generation: every dynamic folder is stale until synced.
        reindex_ready(&env, id);
        let folders = env.state.get_annotations(id).expect("view").folders;
        assert!(
            folders
                .iter()
                .filter(|f| f.kind == crate::annotations::FolderKind::Dynamic)
                .all(|f| f.stale)
        );
        let synced = env.state.sync_dynamic_folders(id).expect("sync");
        assert!(synced.iter().all(|f| !f.stale));
        assert_eq!(
            synced.iter().find(|f| f.id == kept.id).map(|f| f.count),
            Some(1)
        );
    }

    #[test]
    fn query_counts_resolve_annotations_and_report_warnings() {
        let env = env();
        let path = copy_fixture(&env, "gmail-takeout-sample.mbox");
        let (ready, _) = open_ready(&env, &path);
        let id = ready.id.as_str();
        let count = env
            .state
            .preview_query_count(id, "from:newsletter@techweekly.example")
            .expect("count");
        assert_eq!(count.total, 5);
        assert!(count.warnings.is_empty());
        let unknown = env
            .state
            .preview_query_count(id, "tag:Nope")
            .expect("count");
        assert_eq!(unknown.total, 0);
        assert_eq!(unknown.warnings[0].code, "unknown_tag");
        let json = serde_json::to_value(&unknown).expect("json");
        assert!(json["total"].is_u64() && json["warnings"].is_array());
    }

    #[test]
    fn exports_write_a_file_outside_the_mail() {
        let env = env();
        let path = copy_fixture(&env, "gmail-takeout-sample.mbox");
        let (ready, _) = open_ready(&env, &path);
        let id = ready.id.as_str();
        let out = env.work.join("out");
        std::fs::create_dir_all(&out).expect("out");
        let news = env
            .state
            .create_dynamic_folder(id, "News", "from:newsletter@techweekly.example")
            .expect("dynamic");
        let folder = ExportSelection {
            folder_id: Some(news.id.clone()),
            ..ExportSelection::default()
        };
        let dest = out.join("news.mbox");
        let outcome = env
            .state
            .export_to_file(id, &folder, ExportFormat::Mbox, &dest)
            .expect("export");
        assert_eq!((outcome.path.clone(), outcome.messages), (dest.clone(), 5));
        let bytes = std::fs::read(&dest).expect("read");
        assert_eq!(bytes.len() as u64, outcome.bytes);
        assert_eq!(crate::mbox::split_mbox_bytes(&bytes).len(), 5);
        assert!(env.state.was_exported(&dest));
        // Replaced on a second export (the dialog asked).
        let ids = ExportSelection {
            ids: Some(vec![16, 12, 12, 999_999]),
            ..ExportSelection::default()
        };
        let outcome = env
            .state
            .export_to_file(id, &ids, ExportFormat::EmlZip, &dest)
            .expect("zip");
        assert_eq!(outcome.messages, 2);
        assert_eq!(&std::fs::read(&dest).expect("zip")[..2], b"PK");
        // Selections without messages, or too many.
        let none = ExportSelection {
            query: Some("from:nobody@nowhere.example".into()),
            ..ExportSelection::default()
        };
        let code = |sel: &ExportSelection, dest: &Path| {
            env.state
                .export_to_file(id, sel, ExportFormat::Mbox, dest)
                .expect_err("refused")
                .code()
        };
        assert_eq!(
            code(&none, &out.join("x.mbox")),
            Some(ErrorCode::ExportEmpty)
        );
        let many = ExportSelection {
            ids: Some((0..10_001).collect()),
            ..ExportSelection::default()
        };
        assert_eq!(
            code(&many, &out.join("x.mbox")),
            Some(ErrorCode::ExportTooMany)
        );
        let two = ExportSelection {
            folder_id: Some(news.id.clone()),
            query: Some(String::new()),
            ..ExportSelection::default()
        };
        assert!(
            env.state
                .export_to_file(id, &two, ExportFormat::Mbox, &out.join("x.mbox"))
                .is_err()
        );
        // The mail itself: refused with the name of the mailbox.
        let err = env
            .state
            .export_to_file(id, &folder, ExportFormat::Mbox, &path)
            .expect_err("source");
        assert_eq!(err.code(), Some(ErrorCode::ExportDestinationMailbox));
        match &err {
            AppError::Coded { params, .. } => assert_eq!(params.get("name"), Some(&ready.name)),
            other => panic!("{other:?}"),
        }
        // Refused destinations: the app data, a folder, a relative path.
        for refused in [
            env.data.join("annotations").join("x.mbox"),
            out.clone(),
            PathBuf::from("relative.mbox"),
            out.join("missing").join("x.mbox"),
        ] {
            if let Some(parent) = refused.parent()
                && refused.starts_with(&env.data)
            {
                std::fs::create_dir_all(parent).expect("dir");
            }
            assert_eq!(
                code(&folder, &refused),
                Some(ErrorCode::ExportDestinationRefused),
                "{}",
                refused.display()
            );
        }
        assert!(!out.join("x.mbox").exists());
        // Over the byte bound: nothing is left behind.
        let err = env
            .state
            .export_to_file_bounded(id, &folder, ExportFormat::Mbox, &out.join("big.mbox"), 10)
            .expect_err("too large");
        assert_eq!(err.code(), Some(ErrorCode::ExportTooLarge));
        assert_eq!(
            std::fs::read_dir(&out).expect("out").count(),
            1,
            "only news.mbox"
        );
        // Destinations picked in the dialog are accepted once.
        let picked = out.join("picked.mbox");
        assert!(!env.state.take_export_destination(&picked));
        env.state.remember_export_destination(&picked);
        assert!(env.state.take_export_destination(&picked));
        assert!(!env.state.take_export_destination(&picked));
        // The JSON shape of the selection (TS `ExportSelection`).
        let parsed: ExportSelection =
            serde_json::from_value(serde_json::json!({ "folder_id": "f_x" })).expect("json");
        assert_eq!(parsed.folder_id.as_deref(), Some("f_x"));
        assert!(serde_json::from_value::<ExportSelection>(serde_json::json!({ "id": 1 })).is_err());
    }

    #[test]
    fn a_selection_protects_its_files_not_their_common_folder() {
        let env = env();
        let home = env.work.join("home");
        let eml = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/eml/simple.eml");
        let mut files = Vec::new();
        for folder in ["Downloads", "Desktop", "Documents"] {
            std::fs::create_dir_all(home.join(folder)).expect("dir");
        }
        for (folder, name) in [("Downloads", "a.eml"), ("Desktop", "b.eml")] {
            let file = home.join(folder).join(name);
            std::fs::copy(&eml, &file).expect("copy");
            files.push(file);
        }
        let collector = Arc::new(Collector::default());
        let info = env
            .state
            .open_messages(&files, collector.clone())
            .expect("open");
        let ready = if info.status == MailboxStatus::Ready {
            info
        } else {
            collector.wait_mailbox(|m| m.id == info.id && m.status != MailboxStatus::Indexing)
        };
        assert_eq!(ready.status, MailboxStatus::Ready, "{ready:?}");
        assert_eq!(ready.kind, MailboxKind::Folder);
        let all = ExportSelection {
            query: Some(String::new()),
            ..ExportSelection::default()
        };
        for dest in [
            home.join("Documents").join("out.mbox"),
            home.join("Downloads").join("out.mbox"),
        ] {
            let outcome = env
                .state
                .export_to_file(&ready.id, &all, ExportFormat::Mbox, &dest)
                .expect("export below the common folder of a selection");
            assert_eq!(outcome.messages, 2);
        }
        let before = std::fs::read(&files[0]).expect("member");
        let err = env
            .state
            .export_to_file(&ready.id, &all, ExportFormat::Mbox, &files[0])
            .expect_err("member");
        assert_eq!(err.code(), Some(ErrorCode::ExportDestinationMailbox));
        assert_eq!(std::fs::read(&files[0]).expect("member"), before);
    }

    #[test]
    fn folders_from_search_respect_the_cap_and_are_searchable() {
        let env = env();
        let path = copy_fixture(&env, "gmail-takeout-sample.mbox");
        let (ready, _) = open_ready(&env, &path);
        let id = ready.id.as_str();
        let view = env
            .state
            .create_folder(
                id,
                "Newsletters",
                Some("from:newsletter@techweekly.example"),
            )
            .expect("folder");
        let folder = folder_id(&view, "Newsletters");
        // Cap exceeded: clear error, nothing is added.
        let err = env
            .state
            .add_search_to_folder_capped(id, &folder, "from:newsletter@techweekly.example", 4)
            .expect_err("cap");
        assert_eq!(err.kind(), "other");
        assert_eq!(err.to_string(), "Too many results (5) for a folder (max 4)");
        let json = serde_json::to_value(&err).expect("json");
        assert_eq!(json["code"], "folder_cap");
        assert_eq!(
            json["params"],
            serde_json::json!({ "count": "5", "max": "4" })
        );
        let missing = env
            .state
            .add_search_to_folder(id, "f-nope", "x")
            .expect_err("unknown folder");
        assert_eq!(missing.code(), Some(ErrorCode::FolderNotFound));
        assert_eq!(
            env.state.get_annotations(id).expect("view").folders[0].count,
            0
        );

        let view = env
            .state
            .add_search_to_folder(id, &folder, "from:newsletter@techweekly.example")
            .expect("add");
        assert_eq!(view.folders[0].count, 5);
        assert_eq!(
            view.folders[0].query.as_deref(),
            Some("from:newsletter@techweekly.example")
        );
        let resp = env
            .state
            .search(id, "folder:newsletters", 0, 50, None)
            .expect("search");
        assert_eq!(result_ids(&resp), vec![12, 13, 14, 15, 16]);
        assert!(
            resp.items
                .iter()
                .all(|s| s.folder_ids == vec![folder.clone()])
        );
        // Idempotent; manual addition then removal.
        let view = env
            .state
            .add_search_to_folder(id, &folder, "from:newsletter@techweekly.example")
            .expect("again");
        assert_eq!(view.folders[0].count, 5);
        env.state
            .add_to_folder(id, &folder, &[0, 0, 777])
            .expect("manual");
        let view = env
            .state
            .remove_from_folder(id, &folder, &[12, 13])
            .expect("remove");
        assert_eq!(view.folders[0].count, 4);
        let resp = env
            .state
            .search(id, "folder:Newsletters -folder:Other", 0, 50, None)
            .expect("not");
        assert_eq!(result_ids(&resp), vec![0, 14, 15, 16]);
        assert!(
            resp.warnings.iter().any(|w| w.code == "unknown_folder"
                && w.params.get("name").map(String::as_str) == Some("Other")
                && w.message == "Unknown folder: \"Other\""),
            "{:?}",
            resp.warnings
        );
        // Folder from a query that contains a tag.
        let view = env.state.create_tag(id, "T", 1).expect("tag");
        let t = tag_id(&view, "T");
        env.state
            .set_message_tags(id, &[3, 4], &[t], &[])
            .expect("tags");
        let view = env
            .state
            .create_folder(id, "From tag", None)
            .expect("folder");
        let from_tag = folder_id(&view, "From tag");
        let view = env
            .state
            .add_search_to_folder(id, &from_tag, "tag:T")
            .expect("add");
        assert_eq!(
            view.folders
                .iter()
                .find(|f| f.id == from_tag)
                .map(|f| f.count),
            Some(2)
        );
        assert!(env.state.add_search_to_folder(id, "f_nope", "").is_err());
    }

    #[test]
    fn annotation_commands_check_mailbox_and_readiness() {
        let env = env();
        assert!(matches!(
            env.state.get_annotations("0123456789abcdef"),
            Err(AppError::MailboxNotFound(_))
        ));
        assert!(matches!(
            env.state.create_tag("0123456789abcdef", "x", 0),
            Err(AppError::MailboxNotFound(_))
        ));
        let path = copy_fixture(&env, "gmail-takeout-sample.mbox");
        let (ready, _) = open_ready(&env, &path);
        let view = env.state.create_tag(&ready.id, "x", 0).expect("tag");
        let x = tag_id(&view, "x");
        env.state
            .set_message_tags(&ready.id, &[1], std::slice::from_ref(&x), &[])
            .expect("set");
        // File deleted: `missing` mailbox, tag management possible, assignment impossible.
        std::fs::remove_file(&path).expect("rm");
        assert!(env.state.get_message(&ready.id, 1).is_err());
        let view = env.state.get_annotations(&ready.id).expect("view");
        assert_eq!(view.tags[0].count, 1, "without index: one unit per key");
        env.state
            .update_tag(&ready.id, &x, Some("y"), None)
            .expect("rename");
        assert!(
            env.state
                .set_message_tags(&ready.id, &[1], &[x], &[])
                .is_err()
        );
    }

    #[test]
    fn annotations_persist_and_follow_mailbox_removal() {
        let env = env();
        let path = copy_fixture(&env, "gmail-takeout-sample.mbox");
        let (ready, _) = open_ready(&env, &path);
        let view = env.state.create_tag(&ready.id, "Kept", 5).expect("tag");
        let kept = tag_id(&view, "Kept");
        env.state
            .set_message_tags(&ready.id, &[7], std::slice::from_ref(&kept), &[])
            .expect("set");
        let file = env.state.annotations_path(&ready.id);
        assert!(file.is_file());

        // New state (restart): annotations reread and resolved.
        let restored = AppState::load(env.data.clone());
        let resp = restored
            .search(&ready.id, "tag:kept", 0, 50, None)
            .expect("search");
        assert_eq!(result_ids(&resp), vec![7]);
        assert_eq!(resp.items[0].tag_ids, vec![kept]);

        restored.remove(&ready.id).expect("remove");
        assert!(!file.exists());
        assert!(matches!(
            restored.get_annotations(&ready.id),
            Err(AppError::MailboxNotFound(_))
        ));
    }

    fn open_ready_in(state: &AppState, path: &Path) -> MailboxInfo {
        let collector = Arc::new(Collector::default());
        let info = state.open_mailbox(path, collector.clone()).expect("open");
        if info.status == MailboxStatus::Ready {
            return info;
        }
        let ready =
            collector.wait_mailbox(|m| m.id == info.id && m.status != MailboxStatus::Indexing);
        assert_eq!(ready.status, MailboxStatus::Ready, "{ready:?}");
        ready
    }

    fn removed_backups(env: &Env) -> Vec<String> {
        let dir = env.data.join(ANNOTATIONS_DIR).join(REMOVED_ANNOTATIONS_DIR);
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .map(|entries| {
                entries
                    .filter_map(std::result::Result::ok)
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        names
    }

    #[test]
    fn annotations_follow_a_moved_or_renamed_mailbox_file() {
        // ANN-R2: the archive is stored elsewhere and renamed; the old entry becomes `missing`,
        // then the user removes it.
        let env = env();
        let path = copy_fixture(&env, "gmail-takeout-sample.mbox");
        let (ready, _) = open_ready(&env, &path);
        let client = tag_id(
            &env.state.create_tag(&ready.id, "Client", 3).expect("tag"),
            "Client",
        );
        env.state
            .set_message_tags(&ready.id, &[0, 1], std::slice::from_ref(&client), &[])
            .expect("set");
        let moved = env.work.join("Archives").join("2026 café renamed.mbox");
        std::fs::create_dir_all(moved.parent().expect("parent")).expect("mkdir");
        std::fs::rename(&path, &moved).expect("move");

        let restored = AppState::load(env.data.clone());
        assert_eq!(restored.list()[0].status, MailboxStatus::Missing);
        let info = open_ready_in(&restored, &moved);
        assert_ne!(info.id, ready.id);
        let view = restored.get_annotations(&info.id).expect("view");
        assert_eq!(view.tags.len(), 1);
        assert_eq!(
            (view.tags[0].name.as_str(), view.tags[0].count),
            ("Client", 2)
        );
        let resp = restored
            .search(&info.id, "tag:Client", 0, 50, None)
            .expect("search");
        assert_eq!(result_ids(&resp), vec![0, 1]);
        // Removing the old entry does not touch the annotations taken over.
        restored.remove(&ready.id).expect("remove old");
        assert_eq!(
            restored.get_annotations(&info.id).expect("view").tags[0].count,
            2
        );
        assert!(restored.annotations_path(&info.id).is_file());
    }

    #[test]
    fn removed_mailbox_annotations_are_set_aside_and_restored_on_reopen() {
        let env = env();
        let path = copy_fixture(&env, "gmail-takeout-sample.mbox");
        let (ready, _) = open_ready(&env, &path);
        let tag = tag_id(
            &env.state.create_tag(&ready.id, "Kept", 1).expect("tag"),
            "Kept",
        );
        env.state
            .set_message_tags(&ready.id, &[2], std::slice::from_ref(&tag), &[])
            .expect("set");
        let file = env.state.annotations_path(&ready.id);

        // Removing sets the file aside instead of deleting it.
        env.state.remove(&ready.id).expect("remove");
        assert!(!file.exists());
        let backups = removed_backups(&env);
        assert_eq!(backups.len(), 1, "{backups:?}");
        assert!(
            backups[0].starts_with(&format!("{}.", ready.id)),
            "{backups:?}"
        );
        // Cleaning up the orphans at startup does not touch the backups.
        let restarted = AppState::load(env.data.clone());
        restarted.cleanup_orphan_indexes();
        drop(restarted);
        assert_eq!(removed_backups(&env).len(), 1);

        // Reopening the same (unchanged) file: annotations taken over.
        let (again, _) = open_ready(&env, &path);
        assert_eq!(again.id, ready.id);
        assert_eq!(
            env.state.get_annotations(&again.id).expect("view").tags[0].count,
            1
        );
        assert!(removed_backups(&env).is_empty(), "backup consumed");

        // File modified between the removal and the reopening: nothing is taken over.
        env.state.remove(&again.id).expect("remove");
        let mut data = std::fs::read(&path).expect("read");
        data.extend_from_slice(
            b"From x@y Mon Jan  1 00:00:00 2024\nMessage-ID: <new@x>\nSubject: n\n\nx\n\n",
        );
        std::fs::write(&path, data).expect("write");
        let (third, _) = open_ready(&env, &path);
        assert!(
            env.state
                .get_annotations(&third.id)
                .expect("view")
                .tags
                .is_empty()
        );
        assert_eq!(removed_backups(&env).len(), 1);
    }

    #[test]
    fn reads_and_assignments_wait_for_the_index_swap_ending_a_reindex() {
        // R5: during the index substitution of a reindexing (unchanged file), an assignment or
        // a search waits for the new index instead of failing.
        let env = env();
        let path = copy_fixture(&env, "gmail-takeout-sample.mbox");
        let (ready, _) = open_ready(&env, &path);
        let id = ready.id.clone();
        let tag = tag_id(&env.state.create_tag(&id, "T", 0).expect("tag"), "T");
        // Start of the substitution, like `run_job`: substitution reported, index detached.
        let (index, guard) = {
            let mut promotions = env.state.promotions.lock();
            let mut map = env.state.lock_map();
            let entry = map.get_mut(&id).expect("entry");
            promotions.pending.insert(id.clone());
            entry.info.status = MailboxStatus::Indexing;
            let guard = PromotionGuard {
                promotions: Arc::clone(&env.state.promotions),
                mailbox_id: id.clone(),
            };
            (entry.index.take().expect("index"), guard)
        };
        let tagger = {
            let (state, id, tag) = (env.state.clone(), id.clone(), tag.clone());
            std::thread::spawn(move || state.set_message_tags(&id, &[0], &[tag], &[]))
        };
        let searcher = {
            let (state, id) = (env.state.clone(), id.clone());
            std::thread::spawn(move || state.search(&id, "", 0, 10, None))
        };
        {
            let pending = env.state.promotions.lock();
            let (_pending, wait) = env
                .state
                .promotions
                .changed
                .wait_timeout_while(pending, std::time::Duration::from_secs(20), |p| {
                    p.waiters < 2
                })
                .expect("wait");
            assert!(
                !wait.timed_out(),
                "both reads must wait for the substitution"
            );
        }
        // End of the substitution: index put (back) in place, then reads woken up.
        {
            let mut map = env.state.lock_map();
            let entry = map.get_mut(&id).expect("entry");
            entry.index = Some(index);
            entry.info.status = MailboxStatus::Ready;
        }
        drop(guard);
        let view = tagger
            .join()
            .expect("join")
            .expect("assignment without a \"not ready\" error");
        assert_eq!(view.tags[0].count, 1);
        assert!(
            !searcher
                .join()
                .expect("join")
                .expect("search")
                .items
                .is_empty()
        );
        assert_eq!(
            env.state.get_annotations(&id).expect("view").tags[0].count,
            1
        );
    }

    #[test]
    fn orphan_annotation_files_are_cleaned_with_a_trusted_registry() {
        let env = env();
        let path = copy_fixture(&env, "gmail-takeout-sample.mbox");
        let (ready, _) = open_ready(&env, &path);
        env.state.create_tag(&ready.id, "x", 0).expect("tag");
        let dir = env.data.join(ANNOTATIONS_DIR);
        let orphan = dir.join("fedcba9876543210.json");
        let orphan_bak = dir.join("fedcba9876543210.json.bak-20260101T000000");
        let leftover = dir.join(".0123456789abcdef.json.123.4.tmp");
        let unrelated = dir.join("notes.txt");
        let own_bak = dir.join(format!("{}.json.bak-20260101T000000", ready.id));
        let in_flight = dir.join(".0123456789abcdef.json.999.0.tmp");
        let orphan_lock = dir.join("fedcba9876543210.json.lock");
        for f in [
            &orphan,
            &orphan_bak,
            &leftover,
            &unrelated,
            &own_bak,
            &in_flight,
            &orphan_lock,
        ] {
            std::fs::write(f, b"{}").expect("write");
        }
        let an_hour_ago = std::time::SystemTime::now() - Duration::from_secs(3600);
        std::fs::File::options()
            .write(true)
            .open(&leftover)
            .and_then(|f| f.set_modified(an_hour_ago))
            .expect("age the leftover");
        let restored = AppState::load(env.data.clone());
        restored.cleanup_orphan_indexes();
        assert!(!orphan.exists() && !orphan_bak.exists() && !leftover.exists());
        assert!(unrelated.exists() && own_bak.exists());
        // A recent temporary file (in-flight write of the MCP server) and lock files are kept.
        assert!(in_flight.exists() && orphan_lock.exists());
        assert!(env.state.annotations_path(&ready.id).is_file());
    }

    #[test]
    fn annotations_are_remapped_after_reindexing_a_modified_file() {
        let env = env();
        let path = copy_fixture(&env, "gmail-takeout-sample.mbox");
        let (ready, _) = open_ready(&env, &path);
        let id = ready.id.as_str();
        let original = env.state.get_message(id, 4).expect("msg").summary;
        let view = env.state.create_tag(id, "Follow-up", 2).expect("tag");
        let suivi = tag_id(&view, "Follow-up");
        env.state
            .set_message_tags(id, &[4], std::slice::from_ref(&suivi), &[])
            .expect("set");
        assert_eq!(
            result_ids(
                &env.state
                    .search(id, "tag:Follow-up", 0, 50, None)
                    .expect("s")
            ),
            vec![4]
        );

        // A message added at the top: every id is shifted by 1.
        let mut data = b"From x@y Mon Jan  1 00:00:00 2024\nMessage-ID: <prepended@x>\nSubject: first\n\nhello\n\n".to_vec();
        data.extend(std::fs::read(&path).expect("read"));
        std::fs::write(&path, data).expect("write");
        let collector = Arc::new(Collector::default());
        env.state.reindex(id, collector.clone()).expect("reindex");
        let again = collector.wait_mailbox(|m| m.status == MailboxStatus::Ready);
        assert_eq!(again.message_count, 31);

        let resp = env
            .state
            .search(id, "tag:Follow-up", 0, 50, None)
            .expect("after");
        assert_eq!(result_ids(&resp), vec![5]);
        assert_eq!(resp.items[0].subject, original.subject);
        assert_eq!(resp.items[0].tag_ids, vec![suivi]);
        assert_eq!(
            env.state.get_annotations(id).expect("view").tags[0].count,
            1
        );
    }

    /// mbox message without a Message-ID (draft, notification…).
    fn no_mid_message(subject: &str) -> String {
        format!(
            "From x@y Mon Jan  1 00:00:00 2024\nFrom: a@b.c\nSubject: {subject}\n\
             Date: Mon, 1 Jan 2024 00:00:00 +0000\n\nbody {subject}\n\n"
        )
    }

    fn reindex_ready(env: &Env, id: &str) -> MailboxInfo {
        let collector = Arc::new(Collector::default());
        env.state.reindex(id, collector.clone()).expect("reindex");
        collector.wait_mailbox(|m| m.status != MailboxStatus::Indexing && m.progress.is_none())
    }

    fn subjects(resp: &SearchResponse) -> Vec<String> {
        let mut out: Vec<String> = resp.items.iter().map(|m| m.subject.clone()).collect();
        out.sort();
        out
    }

    #[test]
    fn annotations_without_message_id_follow_their_message_when_the_file_changes() {
        // ANN-R1: addition at the top then Thunderbird compaction (deleted message removed).
        let env = env();
        let path = env.work.join("drafts.mbox");
        let expunged = "From - Mon Jan  1 00:00:00 2024\nX-Mozilla-Status: 0009\n\
                        Message-ID: <gone@x>\nSubject: deleted\n\nx\n\n";
        std::fs::write(
            &path,
            [
                expunged.to_string(),
                no_mid_message("Alpha"),
                no_mid_message("Bravo"),
            ]
            .concat(),
        )
        .expect("write");
        let (ready, _) = open_ready(&env, &path);
        let id = ready.id.as_str();
        let tag = tag_id(&env.state.create_tag(id, "Keep", 0).expect("tag"), "Keep");
        let folder = folder_id(
            &env.state.create_folder(id, "Follow-up", None).expect("f"),
            "Follow-up",
        );
        // Alpha is at position 1 (the deleted message occupies position 0).
        env.state
            .set_message_tags(id, &[1], std::slice::from_ref(&tag), &[])
            .expect("tag");
        env.state.add_to_folder(id, &folder, &[2]).expect("folder");
        assert_eq!(
            subjects(&env.state.search(id, "tag:Keep", 0, 50, None).expect("s")),
            ["Alpha"]
        );

        // Compaction: the deleted message disappears, the positions change.
        std::fs::write(
            &path,
            [no_mid_message("Alpha"), no_mid_message("Bravo")].concat(),
        )
        .expect("compact");
        assert_eq!(reindex_ready(&env, id).status, MailboxStatus::Ready);
        assert_eq!(
            subjects(&env.state.search(id, "tag:Keep", 0, 50, None).expect("s")),
            ["Alpha"]
        );
        assert_eq!(
            subjects(
                &env.state
                    .search(id, "folder:Follow-up", 0, 50, None)
                    .expect("s")
            ),
            ["Bravo"]
        );

        // Addition at the top of another message without a Message-ID.
        let mut data = no_mid_message("Zulu").into_bytes();
        data.extend(std::fs::read(&path).expect("read"));
        std::fs::write(&path, data).expect("prepend");
        assert_eq!(reindex_ready(&env, id).status, MailboxStatus::Ready);
        let resp = env.state.search(id, "tag:Keep", 0, 50, None).expect("s");
        assert_eq!(subjects(&resp), ["Alpha"]);
        assert_eq!(resp.items[0].id, 1);
        assert_eq!(
            subjects(
                &env.state
                    .search(id, "folder:Follow-up", 0, 50, None)
                    .expect("s")
            ),
            ["Bravo"]
        );
        let view = env.state.get_annotations(id).expect("view");
        assert_eq!((view.tags[0].count, view.folders[0].count), (1, 1));
    }

    #[test]
    fn legacy_position_keys_are_migrated_only_when_the_file_is_unchanged() {
        let env = env();
        let path = env.work.join("v020.mbox");
        let with_mid =
            "From x@y Mon Jan  1 00:00:00 2024\nMessage-ID: <c@x>\nSubject: Charlie\n\nc\n\n";
        std::fs::write(
            &path,
            [
                no_mid_message("Alpha"),
                no_mid_message("Bravo"),
                with_mid.to_string(),
            ]
            .concat(),
        )
        .expect("write");
        let (ready, _) = open_ready(&env, &path);
        let id = ready.id.clone();
        // Annotation file written by v0.2.0: position keys `seq:<id>`.
        let legacy = serde_json::json!({
            "version": 1,
            "tags": [{"id": "t_1", "name": "Keep", "color": 0}],
            "folders": [{"id": "f_1", "name": "Follow-up"}],
            "messages": {
                "seq:1": {"tags": ["t_1"]},
                "seq:2": {"folders": ["f_1"]},
                "seq:9": {"folders": ["f_1"]}
            }
        });
        let json_path = env.state.annotations_path(&id);
        let write_legacy = || {
            std::fs::create_dir_all(json_path.parent().expect("parent")).expect("mkdir");
            std::fs::write(&json_path, legacy.to_string()).expect("json");
        };
        let keys_on_disk = || -> Vec<String> {
            let v: serde_json::Value =
                serde_json::from_slice(&std::fs::read(&json_path).expect("read")).expect("json");
            let mut keys: Vec<String> = v["messages"]
                .as_object()
                .expect("messages")
                .keys()
                .cloned()
                .collect();
            keys.sort();
            keys
        };

        // mbox file unchanged since the annotations were last written: migration.
        write_legacy();
        let restored = AppState::load(env.data.clone());
        let resp = restored
            .search(&id, "tag:Keep", 0, 50, None)
            .expect("search");
        assert_eq!(subjects(&resp), ["Bravo"]);
        let keys = keys_on_disk();
        assert!(keys.iter().any(|k| k.starts_with("h:")), "{keys:?}");
        // Position occupied by a message with a Message-ID, or missing: key kept, ignored.
        assert!(
            keys.contains(&"orphan:seq:2".to_string())
                && keys.contains(&"orphan:seq:9".to_string())
        );
        assert!(!keys.iter().any(|k| k.starts_with("seq:")), "{keys:?}");
        assert_eq!(
            restored.get_annotations(&id).expect("view").folders[0].count,
            0
        );
        drop(restored);

        // mbox file modified after the last write: no attribution by position.
        write_legacy();
        let past = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_600_000_000);
        std::fs::File::options()
            .write(true)
            .open(&json_path)
            .and_then(|f| f.set_modified(past))
            .expect("mtime");
        let restored = AppState::load(env.data.clone());
        let resp = restored
            .search(&id, "tag:Keep", 0, 50, None)
            .expect("search");
        assert!(resp.items.is_empty(), "{:?}", subjects(&resp));
        assert_eq!(
            keys_on_disk(),
            ["orphan:seq:1", "orphan:seq:2", "orphan:seq:9"].map(String::from)
        );
        // Later (new write, more recent annotation file): still ignored.
        restored.create_tag(&id, "Other", 1).expect("tag");
        let again = AppState::load(env.data.clone());
        assert!(
            again
                .search(&id, "tag:Keep", 0, 50, None)
                .expect("s")
                .items
                .is_empty()
        );
    }

    #[test]
    fn duplicate_message_ids_share_annotations() {
        let env = env();
        let path = copy_fixture(&env, "duplicate-message-id.mbox");
        let (ready, _) = open_ready(&env, &path);
        let view = env
            .state
            .create_tag(&ready.id, "Duplicate", 0)
            .expect("tag");
        let t = tag_id(&view, "Duplicate");
        let view = env
            .state
            .set_message_tags(&ready.id, &[0], &[t], &[])
            .expect("set");
        assert_eq!(view.tags[0].count, 2);
        let resp = env
            .state
            .search(&ready.id, "tag:Duplicate", 0, 50, None)
            .expect("search");
        assert_eq!(result_ids(&resp), vec![0, 1]);
    }

    #[test]
    fn corrupt_registry_is_ignored() {
        let env = env();
        std::fs::create_dir_all(&env.data).expect("mkdir");
        std::fs::write(env.data.join(REGISTRY_FILE), b"{not json").expect("write");
        assert!(AppState::load(env.data.clone()).list().is_empty());
    }

    #[test]
    fn interrupted_index_without_meta_is_stale() {
        let env = env();
        let path = copy_fixture(&env, "gmail-takeout-sample.mbox");
        let (ready, _) = open_ready(&env, &path);
        std::fs::remove_file(env.state.index_dir(&ready.id).join(META_FILE)).expect("rm meta");
        let restored = AppState::load(env.data.clone());
        let info = restored.list().pop().expect("mailbox");
        assert_eq!(info.status, MailboxStatus::Stale);
        assert_eq!(info.status_message.as_deref(), Some(MSG_INCOMPLETE));
        assert_eq!(info.status_reason, Some(StatusReason::Incomplete));
        let err = restored
            .search(&info.id, "", 0, 10, None)
            .expect_err("not ready");
        assert_eq!(err.kind(), "index");
        assert_eq!(
            serde_json::to_value(&err).expect("json"),
            serde_json::json!({
                "kind": "index",
                "message": format!("mailbox \"{}\" is not ready (stale)", info.name),
                "code": "mailbox_not_ready",
                "params": { "name": info.name, "status": "stale" }
            })
        );
    }

    #[test]
    fn remove_forgets_mailbox_and_deletes_index() {
        let env = env();
        let path = copy_fixture(&env, "gmail-takeout-sample.mbox");
        let (ready, _) = open_ready(&env, &path);
        let dir = env.state.index_dir(&ready.id);
        assert!(dir.is_dir());
        env.state.remove(&ready.id).expect("remove");
        assert!(!dir.exists());
        assert!(env.state.list().is_empty());
        assert!(AppState::load(env.data.clone()).list().is_empty());
        assert!(matches!(
            env.state.remove(&ready.id),
            Err(AppError::MailboxNotFound(_))
        ));
        assert!(matches!(
            env.state.search(&ready.id, "", 0, 10, None),
            Err(AppError::MailboxNotFound(_))
        ));
    }

    #[test]
    fn remove_and_reindex_release_the_index_before_deleting_it() {
        let env = env();
        let path = copy_fixture(&env, "dates.mbox");
        let (ready, _) = open_ready(&env, &path);
        // File modified: reindexing starts from scratch and deletes the old index; it must no
        // longer be opened by the state (otherwise it cannot be deleted on Windows).
        let old = Arc::downgrade(&env.state.get_index(&ready.id).expect("index"));
        let mut data = std::fs::read(&path).expect("read");
        data.extend_from_slice(b"\nFrom a@b Mon Jan  8 09:15:00 2024\nSubject: new\n\nhello\n");
        std::fs::write(&path, data).expect("write");
        let collector = Arc::new(Collector::default());
        let info = env
            .state
            .reindex(&ready.id, collector.clone())
            .expect("reindex");
        assert_eq!(info.status, MailboxStatus::Indexing);
        assert!(
            old.upgrade().is_none(),
            "old index released as soon as reindexing starts"
        );
        collector.wait_mailbox(|m| m.status == MailboxStatus::Ready);

        let current = Arc::downgrade(&env.state.get_index(&ready.id).expect("index"));
        env.state.remove(&ready.id).expect("remove");
        assert!(current.upgrade().is_none(), "index released by remove");
        assert!(!env.state.index_dir(&ready.id).exists());
    }

    #[test]
    fn indexing_jobs_beyond_the_limit_wait_queued_and_can_be_cancelled() {
        let env = env();
        // Every slot occupied (indexing running elsewhere).
        let permits: Vec<QueuePermit> = (0..MAX_CONCURRENT_INDEXING)
            .map(|_| {
                env.state
                    .indexing_queue
                    .acquire(&AtomicBool::new(false), || {})
                    .expect("free slot")
            })
            .collect();
        let first = copy_fixture(&env, "dates.mbox");
        let second = copy_fixture(&env, "crlf.mbox");
        let collector = Arc::new(Collector::default());
        let a = env
            .state
            .open_mailbox(&first, collector.clone())
            .expect("open a");
        let b = env
            .state
            .open_mailbox(&second, collector.clone())
            .expect("open b");
        for info in [&a, &b] {
            assert_eq!(info.status, MailboxStatus::Indexing);
            assert_eq!(
                info.progress.as_ref().map(|p| p.phase),
                Some(IndexingPhase::Queued)
            );
        }
        // Cancellation while waiting.
        env.state.cancel(&b.id).expect("cancel");
        let cancelled = collector.wait_mailbox(|m| m.id == b.id);
        assert_eq!(cancelled.status, MailboxStatus::Error);
        assert_eq!(cancelled.status_message.as_deref(), Some(MSG_CANCELLED));
        assert_eq!(cancelled.status_reason, Some(StatusReason::Cancelled));
        assert_eq!(collector.mailbox_events(), 1, "a is still waiting");
        assert_eq!(
            env.state
                .list()
                .iter()
                .find(|m| m.id == a.id)
                .map(|m| m.status),
            Some(MailboxStatus::Indexing)
        );
        // A slot is released: a starts and finishes.
        drop(permits);
        let ready = collector.wait_mailbox(|m| m.id == a.id);
        assert_eq!(
            (ready.status, ready.message_count),
            (MailboxStatus::Ready, 3)
        );
        let phases: Vec<IndexingPhase> = collector
            .progress()
            .into_iter()
            .filter(|p| p.mailbox_id == a.id)
            .map(|p| p.phase)
            .collect();
        assert_eq!(phases.first(), Some(&IndexingPhase::Queued), "{phases:?}");
        assert_eq!(phases.last(), Some(&IndexingPhase::Done), "{phases:?}");
        assert!(!env.state.indexing_queue.is_full());
    }

    #[test]
    fn indexing_queue_admits_at_most_the_limit_and_wakes_waiters() {
        let queue = Arc::new(IndexingQueue::default());
        let never = AtomicBool::new(false);
        let held: Vec<QueuePermit> = (0..MAX_CONCURRENT_INDEXING)
            .map(|_| queue.acquire(&never, || {}).expect("slot"))
            .collect();
        assert!(queue.is_full());
        let (tx, rx) = std::sync::mpsc::channel();
        let waiter = {
            let queue = Arc::clone(&queue);
            std::thread::spawn(move || {
                let cancel = AtomicBool::new(false);
                let permit = queue.acquire(&cancel, || tx.send("waiting").expect("send"));
                permit.is_some()
            })
        };
        // The job waits ("waiting" notification received) as long as no slot is free.
        assert_eq!(rx.recv().expect("wait"), "waiting");
        drop(held);
        assert!(waiter.join().expect("join"), "slot obtained after release");
        assert!(!queue.is_full());
        // Token already cancelled: immediate refusal, even with a free slot.
        assert!(queue.acquire(&AtomicBool::new(true), || {}).is_none());
    }

    #[test]
    fn indexing_queue_serves_waiters_in_arrival_order_and_skips_cancelled_ones() {
        // LC-3: waiting mailboxes start in the order they were opened.
        const WAITERS: usize = 8;
        let queue = Arc::new(IndexingQueue::default());
        let never = AtomicBool::new(false);
        let mut held: Vec<QueuePermit> = (0..MAX_CONCURRENT_INDEXING)
            .map(|_| queue.acquire(&never, || {}).expect("slot"))
            .collect();
        let cancels: Vec<Arc<AtomicBool>> = (0..WAITERS)
            .map(|_| Arc::new(AtomicBool::new(false)))
            .collect();
        let (started_tx, started_rx) = std::sync::mpsc::channel::<usize>();
        let (release_tx, release_rx) = std::sync::mpsc::channel::<()>();
        let release_rx = Arc::new(Mutex::new(release_rx));
        let mut waiters = Vec::new();
        for (n, cancel) in cancels.iter().enumerate() {
            let (waiting_tx, waiting_rx) = std::sync::mpsc::channel();
            let queue = Arc::clone(&queue);
            let cancel = Arc::clone(cancel);
            let started_tx = started_tx.clone();
            let release_rx = Arc::clone(&release_rx);
            waiters.push(std::thread::spawn(move || {
                let permit = queue.acquire(&cancel, || waiting_tx.send(()).expect("send"));
                if permit.is_some() {
                    started_tx.send(n).expect("started");
                    // Keeps its slot until the next signal of the test.
                    let _ = release_rx.lock().expect("rx").recv();
                }
            }));
            // The next one only arrives once this one is waiting.
            waiting_rx.recv().expect("waiting");
        }
        // No. 2 is cancelled while waiting: it must never block the queue.
        cancels[2].store(true, Ordering::SeqCst);
        queue.wake();
        // A single slot is released at each step: exactly one job is admitted.
        let mut order = Vec::new();
        held.pop();
        order.push(started_rx.recv().expect("admitted"));
        held.pop();
        order.push(started_rx.recv().expect("admitted"));
        while order.len() < WAITERS - 1 {
            release_tx.send(()).expect("release");
            order.push(started_rx.recv().expect("admitted"));
        }
        for _ in 0..MAX_CONCURRENT_INDEXING {
            release_tx.send(()).expect("release");
        }
        for waiter in waiters {
            waiter.join().expect("join");
        }
        let expected: Vec<usize> = (0..WAITERS).filter(|n| *n != 2).collect();
        assert_eq!(order, expected);
        assert!(!queue.is_full());
    }

    #[test]
    fn remove_during_indexing_cancels_and_cleans_up() {
        let env = env();
        let path = env.work.join("big.mbox");
        write_synthetic(&path, 20_000);
        let collector = Arc::new(Collector::default());
        let info = env
            .state
            .open_mailbox(&path, collector.clone())
            .expect("open");
        env.state.remove(&info.id).expect("remove");
        assert!(!env.state.index_dir(&info.id).exists());
        assert!(env.state.list().is_empty());
        // The replaced job does not emit mailbox-updated for a removed mailbox.
        assert_eq!(collector.mailbox_events(), 0);
    }

    #[test]
    fn cancel_marks_mailbox_cancelled_and_is_idempotent() {
        let env = env();
        let path = env.work.join("big.mbox");
        write_synthetic(&path, 20_000);
        let collector = Arc::new(Collector::default());
        let info = env
            .state
            .open_mailbox(&path, collector.clone())
            .expect("open");
        env.state.cancel(&info.id).expect("cancel");
        env.state.cancel(&info.id).expect("cancel again");
        let done = collector.wait_mailbox(|m| m.status != MailboxStatus::Indexing);
        // Depending on the speed, indexing may have finished before the cancellation.
        if done.status == MailboxStatus::Error {
            assert_eq!(done.status_message.as_deref(), Some(MSG_CANCELLED));
            assert_eq!(done.status_reason, Some(StatusReason::Cancelled));
            assert!(!env.state.index_dir(&info.id).exists());
        } else {
            assert_eq!(done.status, MailboxStatus::Ready);
        }
        env.state.cancel(&info.id).expect("cancel after end");
        assert!(matches!(
            env.state.cancel("unknown"),
            Err(AppError::MailboxNotFound(_))
        ));
    }

    #[test]
    fn reindex_rebuilds_and_handles_modified_and_missing_files() {
        let env = env();
        let path = copy_fixture(&env, "dates.mbox");
        let (ready, _) = open_ready(&env, &path);
        assert_eq!(ready.message_count, 3);
        let mut data = std::fs::read(&path).expect("read");
        data.extend_from_slice(b"\nFrom a@b Mon Jan  8 09:15:00 2024\nSubject: new\n\nhello\n");
        std::fs::write(&path, data).expect("write");

        // Message reread from a modified file → explicit error (outdated positions).
        assert!(env.state.get_message(&ready.id, 0).is_err());

        let collector = Arc::new(Collector::default());
        let info = env
            .state
            .reindex(&ready.id, collector.clone())
            .expect("reindex");
        assert_eq!(info.status, MailboxStatus::Indexing);
        let again = collector.wait_mailbox(|m| m.status == MailboxStatus::Ready);
        assert_eq!(again.message_count, 4);

        std::fs::remove_file(&path).expect("rm");
        let collector = Arc::new(Collector::default());
        assert!(env.state.reindex(&ready.id, collector.clone()).is_err());
        assert_eq!(
            env.state.list().pop().map(|m| m.status),
            Some(MailboxStatus::Missing)
        );
    }

    #[test]
    fn reindex_while_indexing_supersedes_previous_job() {
        let env = env();
        let path = env.work.join("big.mbox");
        write_synthetic(&path, 5_000);
        let collector = Arc::new(Collector::default());
        let info = env
            .state
            .open_mailbox(&path, collector.clone())
            .expect("open");
        env.state
            .reindex(&info.id, collector.clone())
            .expect("reindex");
        let ready = collector.wait_mailbox(|m| m.status == MailboxStatus::Ready);
        assert_eq!(ready.message_count, 5_000);
        assert_eq!(
            collector.mailbox_events(),
            1,
            "only the current job publishes"
        );
        assert_eq!(
            env.state
                .search(&info.id, "", 0, 0, None)
                .expect("search")
                .total,
            5_000
        );
    }

    #[test]
    fn open_rejects_missing_path_and_directories() {
        let env = env();
        let collector: Arc<dyn Emitter> = Arc::new(NoopEmitter);
        assert!(matches!(
            env.state
                .open_mailbox(&env.work.join("absent.mbox"), collector.clone()),
            Err(AppError::Io(_))
        ));
        assert!(env.state.open_mailbox(&env.work, collector).is_err());
    }

    #[test]
    fn search_get_message_attachment_and_suggest() {
        let env = env();
        let path = copy_fixture(&env, "gmail-takeout-sample.mbox");
        let (ready, _) = open_ready(&env, &path);
        let id = ready.id.as_str();

        let all = env.state.search(id, "", 0, 1000, None).expect("all");
        assert_eq!(all.total, 30);
        assert_eq!(all.items.len(), 30);
        // Default sort: descending date.
        assert!(all.items.windows(2).all(|w| w[0].date >= w[1].date));

        let resp = env
            .state
            .search(id, "has:attachment filename:pdf", 0, 50, None)
            .expect("search");
        assert_eq!(resp.total, 4);

        let atlas = env
            .state
            .search(id, "from:alice budget", 0, 50, Some(SortOrder::DateAsc))
            .expect("search");
        assert!(atlas.total >= 1);

        let detail = env.state.get_message(id, 2).expect("message 2");
        assert_eq!(detail.summary.id, 2);
        assert_eq!(detail.attachments.len(), 1);
        assert!(detail.headers.iter().any(|h| h.name == "Subject"));
        assert!(
            detail
                .text_body
                .as_deref()
                .is_some_and(|b| b.contains("From my side"))
        );
        assert_eq!(detail.thread.len(), 4);
        assert!(detail.thread.iter().any(|m| m.id == 2));

        let (attachment, bytes) = env.state.attachment(id, 2, 0).expect("attachment");
        assert_eq!(
            attachment.filename.as_deref(),
            Some("budget-atlas-2024.pdf")
        );
        assert!(bytes.starts_with(b"%PDF"));
        assert!(matches!(
            env.state.attachment(id, 2, 5),
            Err(AppError::AttachmentNotFound(5))
        ));

        let dest = env.work.join("out.pdf");
        env.state
            .save_attachment(id, 2, 0, |_| Some(dest.clone()))
            .expect("save");
        assert_eq!(std::fs::read(&dest).expect("read"), bytes);
        // No leftover temporary file.
        let leftovers = std::fs::read_dir(&env.work)
            .expect("ls")
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .count();
        assert_eq!(leftovers, 0);

        let temp = env.state.write_attachment_to_temp(id, 2, 0).expect("temp");
        assert!(temp.starts_with(env.state.attachments_temp_dir()));
        assert_eq!(
            temp.file_name().and_then(|n| n.to_str()),
            Some("budget-atlas-2024.pdf")
        );
        env.state.cleanup_temp();
        assert!(!env.state.attachments_temp_dir().exists());

        let raw = env.state.raw_message(id, 2).expect("raw");
        assert!(raw.starts_with("From "));
        assert!(raw.contains(">From my side"));

        assert!(matches!(
            env.state.get_message(id, 999),
            Err(AppError::MessageNotFound(999))
        ));

        let suggestions = env.state.suggest(id, "").expect("suggest");
        assert!(!suggestions.is_empty() && suggestions.len() <= SUGGEST_LIMIT);
        let alice = env.state.suggest(id, "ali").expect("suggest");
        assert!(alice.iter().all(|s| s.value.starts_with("ali")));
        assert!(!alice.is_empty());
    }

    #[test]
    fn inline_images_become_data_urls() {
        let env = env();
        let path = copy_fixture(&env, "multipart-nested.mbox");
        let (ready, _) = open_ready(&env, &path);
        let detail = env.state.get_message(&ready.id, 0).expect("message");
        assert_eq!(detail.inline_images.len(), 1, "{:?}", detail.attachments);
        let image = &detail.inline_images[0];
        assert_eq!(image.mime_type, "image/png");
        assert!(image.data_url.starts_with("data:image/png;base64,"));
        assert!(!image.content_id.contains('<'));
        assert!(detail.html_body.is_some());
    }

    #[test]
    fn search_limit_is_capped() {
        let env = env();
        let path = env.work.join("big.mbox");
        write_synthetic(&path, 500);
        let (ready, _) = open_ready(&env, &path);
        let resp = env
            .state
            .search(&ready.id, "", 0, 10_000, None)
            .expect("search");
        assert_eq!(resp.total, 500);
        assert_eq!(resp.items.len(), MAX_SEARCH_LIMIT);
    }

    #[test]
    fn statistics_resolve_tags_and_report_unknown_ones() {
        let env = env();
        let path = copy_fixture(&env, "gmail-takeout-sample.mbox");
        let (ready, _) = open_ready(&env, &path);
        let id = ready.id.as_str();
        let all = env
            .state
            .statistics(id, "", GroupBy::Sender, 100)
            .expect("all");
        assert_eq!(all.total, 30);
        assert!(!all.buckets.is_empty());
        let view = env.state.create_tag(id, "Urgent", 0).expect("tag");
        let urgent = tag_id(&view, "Urgent");
        env.state
            .set_message_tags(id, &[0, 2], &[urgent], &[])
            .expect("set");
        let tagged = env
            .state
            .statistics(id, "tag:urgent", GroupBy::Month, 20)
            .expect("tagged");
        assert_eq!(tagged.total, 2);
        assert_eq!(tagged.buckets.iter().map(|b| b.count).sum::<u64>(), 2);
        let unknown = env
            .state
            .statistics(id, "tag:nope", GroupBy::Label, 20)
            .expect("unknown");
        assert_eq!(unknown.total, 0);
        assert!(
            unknown.warnings.iter().any(|w| w.code == "unknown_tag"),
            "{:?}",
            unknown.warnings
        );
        assert!(matches!(
            env.state
                .statistics("0000000000000000", "", GroupBy::Sender, 20),
            Err(AppError::MailboxNotFound(_))
        ));
    }

    /// Test emitter that keeps the `people-progress` events.
    #[derive(Default)]
    struct PeopleEvents(Mutex<Vec<PeopleProgress>>);

    impl PeopleEvents {
        fn take(&self) -> Vec<PeopleProgress> {
            std::mem::take(&mut *self.0.lock().expect("lock"))
        }
    }

    impl Emitter for PeopleEvents {
        fn emit_progress(&self, _progress: &IndexingProgress) {}
        fn emit_mailbox(&self, _mailbox: &MailboxInfo) {}
        fn emit_people_progress(&self, progress: &PeopleProgress) {
            self.0.lock().expect("lock").push(progress.clone());
        }
    }

    #[test]
    fn people_computes_then_reads_the_cache() {
        let env = env();
        let path = copy_fixture(&env, "gmail-takeout-sample.mbox");
        let (ready, _) = open_ready(&env, &path);
        let id = ready.id.as_str();
        let dir = env.state.index_dir(id);
        let indexed_at = read_meta(&dir).expect("meta").indexed_at;
        let events = Arc::new(PeopleEvents::default());
        let emitter: Arc<dyn Emitter> = events.clone();
        let all = PeopleFilter::default();

        let first = env
            .state
            .people(id, &all, Some(emitter.clone()))
            .expect("first");
        assert_eq!(first.total, 11);
        assert_eq!(first.indexed_at, indexed_at);
        let progress = events.take();
        assert_eq!(
            progress
                .last()
                .map(|p| (p.mailbox_id.as_str(), p.done, p.total)),
            Some((id, 30, 30)),
            "{progress:?}"
        );
        let cached = people::load_cache(&dir, indexed_at).expect("cache written");
        assert_eq!(cached.indexed_at, indexed_at);
        assert_eq!(cached.people.len(), 11);

        // Cache hit: the same answer, without a scan (no progress).
        let second = env
            .state
            .people(id, &all, Some(emitter.clone()))
            .expect("second");
        assert_eq!(second, first);
        assert!(events.take().is_empty());

        // Unreadable cache: computed again and rewritten.
        std::fs::write(dir.join(people::CACHE_FILE), "{}").expect("truncate");
        let third = env.state.people(id, &all, Some(emitter)).expect("third");
        assert_eq!(third.total, 11);
        assert!(!events.take().is_empty());
        assert!(people::load_cache(&dir, indexed_at).is_some());
    }

    #[test]
    fn people_cache_is_rewritten_after_a_rebuild() {
        let env = env();
        let path = copy_fixture(&env, "gmail-takeout-sample.mbox");
        let (ready, _) = open_ready(&env, &path);
        let id = ready.id.as_str();
        let dir = env.state.index_dir(id);
        let cache = dir.join(people::CACHE_FILE);
        let all = PeopleFilter::default();
        let before = env.state.people(id, &all, None).expect("before");
        assert!(cache.is_file());

        let rebuilt = reindex_ready(&env, id);
        assert_eq!(rebuilt.status, MailboxStatus::Ready, "{rebuilt:?}");
        // The cache went away with the replaced index directory.
        assert!(!cache.exists());
        let indexed_at = read_meta(&dir).expect("meta").indexed_at;
        let after = env.state.people(id, &all, None).expect("after");
        assert_eq!(after.total, 11);
        assert_eq!(after.people, before.people);
        assert_eq!(after.indexed_at, indexed_at);
        assert_eq!(
            people::load_cache(&dir, indexed_at).map(|d| d.indexed_at),
            Some(indexed_at)
        );

        // A cache computed from another index is never served.
        let mut stale = people::load_cache(&dir, indexed_at).expect("cache");
        stale.indexed_at = indexed_at - 1;
        stale.people.clear();
        people::write_cache(&dir, &stale).expect("write");
        let again = env.state.people(id, &all, None).expect("again");
        assert_eq!(again.total, 11);
        assert!(people::load_cache(&dir, indexed_at).is_some());

        // Removing the mailbox deletes the cache with the index directory.
        env.state.remove(id).expect("remove");
        assert!(!cache.exists());
    }

    #[test]
    fn people_of_an_unknown_mailbox_is_mailbox_not_found() {
        let env = env();
        assert!(matches!(
            env.state
                .people("0000000000000000", &PeopleFilter::default(), None),
            Err(AppError::MailboxNotFound(_))
        ));
    }

    #[test]
    fn people_passes_the_filter_through() {
        let env = env();
        let path = copy_fixture(&env, "gmail-takeout-sample.mbox");
        let (ready, _) = open_ready(&env, &path);
        let filter = PeopleFilter {
            query: Some("github".to_string()),
            ..PeopleFilter::default()
        };
        let resp = env.state.people(&ready.id, &filter, None).expect("people");
        assert_eq!(resp.total, 1);
        assert_eq!(resp.people.len(), 1);
        assert_eq!(resp.people[0].address, "notifications@github.example");
    }

    #[test]
    fn similar_messages_are_decorated_with_their_tags() {
        let env = env();
        let path = copy_fixture(&env, "gmail-takeout-sample.mbox");
        let (ready, _) = open_ready(&env, &path);
        let id = ready.id.as_str();
        let view = env.state.create_tag(id, "Seen", 0).expect("tag");
        let seen = tag_id(&view, "Seen");
        let every: Vec<u64> = (0..30).collect();
        env.state
            .set_message_tags(id, &every, std::slice::from_ref(&seen), &[])
            .expect("set");
        let (source, similar) = every
            .iter()
            .find_map(|&m| {
                let found = env.state.similar(id, m, 10).expect("similar");
                (!found.is_empty()).then_some((m, found))
            })
            .expect("a message with similar messages");
        assert!(similar.len() <= 10);
        assert!(similar.iter().all(|s| s.id != source));
        assert!(
            similar.iter().all(|s| s.tag_ids == vec![seen.clone()]),
            "{similar:?}"
        );
        assert!(matches!(
            env.state.similar(id, 999, 10),
            Err(AppError::MessageNotFound(999))
        ));
    }

    #[test]
    fn sanitize_filename_blocks_traversal_and_reserved_names() {
        assert_eq!(sanitize_filename(Some("../../etc/passwd"), "", 0), "passwd");
        assert_eq!(sanitize_filename(Some(r"..\..\win.ini"), "", 0), "win.ini");
        assert_eq!(
            sanitize_filename(Some(".."), "application/pdf", 0),
            "attachment-1.pdf"
        );
        assert_eq!(sanitize_filename(None, "image/png", 2), "attachment-3.png");
        assert_eq!(
            sanitize_filename(Some("a\u{0}b\nc:d?.txt"), "", 0),
            "a_b_c_d_.txt"
        );
        assert_eq!(sanitize_filename(Some("CON.txt"), "", 0), "_CON.txt");
        assert_eq!(sanitize_filename(Some("com1"), "", 0), "_com1");
        for reserved in [
            "CONIN$",
            "conout$.txt",
            "COM0",
            "lpt0.log",
            "COM\u{B9}",
            "lpt\u{B3}.txt",
        ] {
            assert!(
                sanitize_filename(Some(reserved), "", 0).starts_with('_'),
                "{reserved}"
            );
        }
        assert_eq!(sanitize_filename(Some("COMPANY.txt"), "", 0), "COMPANY.txt");
        assert_eq!(
            sanitize_filename(Some("  report.pdf. "), "", 0),
            "report.pdf"
        );
        let long = format!("{}.pdf", "é".repeat(300));
        let cut = sanitize_filename(Some(&long), "", 0);
        assert!(cut.len() <= MAX_FILENAME_BYTES && cut.ends_with(".pdf"));
    }

    #[test]
    fn dangerous_extensions_are_detected() {
        for name in [
            "setup.exe",
            "invoice.pdf.EXE",
            "x.command",
            "a.js",
            "b.app",
            "run.sh.",
        ] {
            assert!(is_dangerous_filename(name), "{name}");
        }
        for name in ["invoice.pdf", "photo.jpg", "notes", "archive.zip"] {
            assert!(!is_dangerous_filename(name), "{name}");
        }
    }

    #[test]
    fn write_atomic_replaces_existing_file() {
        let env = env();
        let dest = env.work.join("f.bin");
        write_atomic(&dest, b"one").expect("write");
        write_atomic(&dest, b"two").expect("write");
        assert_eq!(std::fs::read(&dest).expect("read"), b"two");
        assert!(write_atomic(&env.work.join("absent-dir").join("f"), b"x").is_err());
    }

    /// MIME `multipart/mixed` message: `parts` = (part headers, base64 content).
    fn mime_message(subject: &str, html: Option<&str>, parts: &[(String, Vec<u8>)]) -> String {
        let mut out = format!(
            "From a@example.com Mon Jan  8 09:15:00 2024\n\
             From: A <a@example.com>\n\
             Subject: {subject}\n\
             Date: Mon, 8 Jan 2024 09:15:00 +0000\n\
             MIME-Version: 1.0\n\
             Content-Type: multipart/related; boundary=\"BOUNDARY\"\n\n"
        );
        match html {
            Some(html) => out.push_str(&format!(
                "--BOUNDARY\nContent-Type: text/html; charset=utf-8\n\n{html}\n"
            )),
            None => out.push_str("--BOUNDARY\nContent-Type: text/plain; charset=utf-8\n\nBody.\n"),
        }
        for (headers, content) in parts {
            let data = base64::engine::general_purpose::STANDARD.encode(content);
            out.push_str(&format!(
                "--BOUNDARY\n{headers}\nContent-Transfer-Encoding: base64\n\n{data}\n"
            ));
        }
        out.push_str("--BOUNDARY--\n\n");
        out
    }

    fn attachment_part(filename: &str, mime: &str, content: &[u8]) -> (String, Vec<u8>) {
        (
            format!(
                "Content-Type: {mime}; name=\"{filename}\"\n\
                 Content-Disposition: attachment; filename=\"{filename}\""
            ),
            content.to_vec(),
        )
    }

    /// Ready mailbox with a single message containing the attachments `parts`.
    fn ready_single(
        env: &Env,
        name: &str,
        html: Option<&str>,
        parts: &[(String, Vec<u8>)],
    ) -> String {
        let path = env.work.join(name);
        std::fs::write(&path, mime_message("pj", html, parts)).expect("write");
        open_ready(env, &path).0.id
    }

    #[cfg(target_os = "macos")]
    fn quarantine_of(path: &Path) -> Option<String> {
        use std::os::unix::ffi::OsStrExt;
        let c_path = std::ffi::CString::new(path.as_os_str().as_bytes()).expect("path");
        let mut buf = vec![0u8; 256];
        // SAFETY: valid buffer of `buf.len()` bytes, NUL-terminated C strings.
        let len = unsafe {
            libc::getxattr(
                c_path.as_ptr(),
                c"com.apple.quarantine".as_ptr(),
                buf.as_mut_ptr().cast(),
                buf.len(),
                0,
                0,
            )
        };
        let len = usize::try_from(len).ok()?;
        buf.truncate(len);
        String::from_utf8(buf).ok()
    }

    #[test]
    fn saved_and_opened_attachments_are_marked_as_downloaded() {
        let env = env();
        let path = copy_fixture(&env, "gmail-takeout-sample.mbox");
        let (ready, _) = open_ready(&env, &path);
        let saved = env.work.join("saved.pdf");
        let written = env
            .state
            .save_attachment(&ready.id, 2, 0, |_| Some(saved.clone()))
            .expect("save");
        assert_eq!(written.as_deref(), Some(saved.as_path()));
        let temp = env
            .state
            .write_attachment_to_temp(&ready.id, 2, 0)
            .expect("temp");
        for file in [&saved, &temp] {
            #[cfg(target_os = "macos")]
            {
                let q = quarantine_of(file).unwrap_or_default();
                assert!(q.starts_with("0081;"), "{}: {q:?}", file.display());
                assert!(q.contains(";Ibidem;"), "{q:?}");
            }
            #[cfg(windows)]
            {
                let zone = std::fs::read_to_string(format!("{}:Zone.Identifier", file.display()))
                    .expect("Zone.Identifier");
                assert!(zone.contains("ZoneId=3"), "{zone:?}");
            }
            assert!(file.is_file());
        }
        // The registry is not marked (generic write_atomic unchanged).
        #[cfg(target_os = "macos")]
        assert_eq!(quarantine_of(&env.data.join(REGISTRY_FILE)), None);
    }

    #[test]
    fn save_attachment_proposes_a_sanitized_name_and_handles_cancel() {
        let env = env();
        let id = ready_single(
            &env,
            "save.mbox",
            None,
            &[attachment_part(
                "../..\\report\u{202E}fdp.exe",
                "application/pdf",
                b"%PDF-1.4",
            )],
        );
        // Cancelled: nothing is written, no error.
        let mut proposed = None;
        let cancelled = env
            .state
            .save_attachment(&id, 0, 0, |name| {
                proposed = Some(name.to_string());
                None
            })
            .expect("cancellation");
        assert_eq!(cancelled, None);
        // Sanitised name (without separators or bidi characters), proposed to the dialog.
        assert_eq!(proposed.as_deref(), Some("report_fdp.exe"));
        assert_eq!(
            std::fs::read_dir(&env.work).expect("ls").count(),
            1,
            "only the mbox"
        );

        let dest = env.work.join("chosen.pdf");
        let written = env
            .state
            .save_attachment(&id, 0, 0, |_| Some(dest.clone()))
            .expect("save");
        assert_eq!(written, Some(dest.clone()));
        assert_eq!(std::fs::read(&dest).expect("read"), b"%PDF-1.4");
        // Missing attachment: error before any dialog.
        let mut asked = false;
        assert!(
            env.state
                .save_attachment(&id, 0, 9, |_| {
                    asked = true;
                    None
                })
                .is_err()
        );
        assert!(!asked);
    }

    #[test]
    fn concurrent_opens_of_the_same_attachment_all_succeed() {
        let env = env();
        let path = copy_fixture(&env, "gmail-takeout-sample.mbox");
        let (ready, _) = open_ready(&env, &path);
        let results: Vec<Result<PathBuf>> = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..8)
                .map(|_| scope.spawn(|| env.state.write_attachment_to_temp(&ready.id, 2, 0)))
                .collect();
            handles
                .into_iter()
                .map(|h| h.join().expect("join"))
                .collect()
        });
        let expected = env.state.attachment(&ready.id, 2, 0).expect("attachment").1;
        for result in results {
            let path = result.expect("concurrent write");
            assert_eq!(std::fs::read(&path).expect("read"), expected);
        }
        // Concurrent atomic writes to the same destination.
        let dest = env.work.join("same.bin");
        std::thread::scope(|scope| {
            for i in 0..8u8 {
                let dest = &dest;
                scope.spawn(move || write_atomic(dest, &[i; 64]).expect("write_atomic"));
            }
        });
        assert_eq!(std::fs::read(&dest).expect("read").len(), 64);
    }

    #[test]
    fn reopening_an_attachment_reuses_the_file_or_a_new_folder() {
        let env = env();
        let path = copy_fixture(&env, "gmail-takeout-sample.mbox");
        let (ready, _) = open_ready(&env, &path);
        let first = env
            .state
            .write_attachment_to_temp(&ready.id, 2, 0)
            .expect("temp");
        // The already open file (perhaps locked by Acrobat on Windows) is not rewritten: a
        // marker set on it survives the reopening.
        let marker = std::fs::metadata(&first)
            .expect("meta")
            .modified()
            .expect("mtime");
        let again = env
            .state
            .write_attachment_to_temp(&ready.id, 2, 0)
            .expect("again");
        assert_eq!(again, first);
        assert_eq!(
            std::fs::metadata(&again)
                .expect("meta")
                .modified()
                .expect("mtime"),
            marker
        );
        // Modified by the application that opened it: a fresh copy, elsewhere.
        std::fs::write(&first, b"edited").expect("edit");
        let fresh = env
            .state
            .write_attachment_to_temp(&ready.id, 2, 0)
            .expect("fresh");
        assert_ne!(fresh, first);
        assert_eq!(fresh.file_name(), first.file_name());
        assert_eq!(std::fs::read(&first).expect("read"), b"edited");
        assert!(std::fs::read(&fresh).expect("read").starts_with(b"%PDF"));
    }

    #[test]
    fn risky_attachments_need_confirmation_and_executables_are_refused() {
        let env = env();
        let id = ready_single(
            &env,
            "risky.mbox",
            None,
            &[
                attachment_part("invoice.zip", "application/zip", b"PK\x03\x04"),
                attachment_part("invoice.docm", "application/octet-stream", b"docm"),
                attachment_part("image.iso", "application/octet-stream", b"iso"),
                attachment_part("page.html", "text/html", b"<script>x</script>"),
                attachment_part("photo.jpg", "image/jpeg", b"\xff\xd8\xff"),
            ],
        );
        for index in [0, 1, 3] {
            let mut asked = None;
            let refused = env
                .state
                .write_attachment_to_temp_confirmed(&id, 0, index, |name| {
                    asked = Some(name.to_string());
                    false
                })
                .expect("refusal");
            assert_eq!(refused, None, "attachment {index}");
            assert!(asked.is_some(), "confirmation requested for {index}");
            let declined = env
                .state
                .write_attachment_to_temp(&id, 0, index)
                .expect_err("declined");
            assert_eq!(declined.code(), Some(ErrorCode::AttachmentOpenDeclined));
            assert_eq!(declined.to_string(), "attachment opening not confirmed");
            let accepted = env
                .state
                .write_attachment_to_temp_confirmed(&id, 0, index, |_| true)
                .expect("accepted")
                .expect("path");
            assert!(accepted.is_file());
        }
        // Disk image: never opened directly, even when confirmed.
        assert!(
            env.state
                .write_attachment_to_temp_confirmed(&id, 0, 2, |_| true)
                .is_err()
        );
        // Image: neither refusal nor question.
        let photo = env
            .state
            .write_attachment_to_temp_confirmed(&id, 0, 4, |_| panic!("no question"))
            .expect("photo");
        assert!(photo.is_some());
    }

    #[test]
    fn attachment_risk_covers_mountable_macro_and_shortcut_types() {
        for name in [
            "a.dmg",
            "a.iso",
            "a.img",
            "a.vhd",
            "a.vhdx",
            "a.msix",
            "a.appx",
            "a.appinstaller",
            "a.chm",
            "a.jnlp",
            "a.fileloc",
            "a.scptd",
            "a.xll",
            "a.library-ms",
            "a.search-ms",
            "a.diagcab",
            "a.wsb",
            "a.website",
            "a.xbap",
            "A.EXE",
            "a.exe.",
            "a.exe ",
            "invoice.pdf.exe",
            "update.msu",
            "a.mst",
            "tool.pyw",
            "a.pyz",
            "a.pyzw",
            "access.ade",
            "a.adp",
            "a.mde",
            "a.mda",
            "a.accde",
            "a.accdr",
            "a.accda",
            "query.iqy",
            "sheet.slk",
            "x.theme",
            "x.themepack",
            "x.deskthemepack",
            "a.shs",
            "a.xnk",
            "a.hlp",
            "a.ocx",
            "a.cnt",
            "a.mcf",
            "x.afploc",
            "x.ftploc",
            "x.mailloc",
            "x.atloc",
        ] {
            assert_eq!(attachment_risk(name), AttachmentRisk::Blocked, "{name}");
            assert!(is_dangerous_filename(name), "{name}");
        }
        for name in [
            "a.zip", "a.docm", "a.xlsm", "a.pptm", "a.html", "a.svg", "a.mht", "a.cer", "a.cab",
            "a.one", "a.7z",
        ] {
            assert_eq!(attachment_risk(name), AttachmentRisk::Confirm, "{name}");
        }
        for name in [
            "a.pdf", "a.jpg", "a.png", "a.txt", "a.ics", "a.eml", "a.docx", "notes",
        ] {
            assert_eq!(attachment_risk(name), AttachmentRisk::Safe, "{name}");
        }
    }

    #[test]
    fn sanitize_filename_neutralizes_bidi_and_invisible_characters() {
        let name = sanitize_filename(Some("photo\u{202E}gpj.iso"), "", 0);
        assert_eq!(name, "photo_gpj.iso");
        assert_eq!(attachment_risk(&name), AttachmentRisk::Blocked);
        assert_eq!(
            sanitize_filename(Some("a\u{200B}b\u{2066}c\u{FEFF}d\u{00AD}.pdf"), "", 0),
            "a_b_c_d_.pdf"
        );
        // Non-Latin letters stay intact.
        assert_eq!(sanitize_filename(Some("فاتورة.pdf"), "", 0), "فاتورة.pdf");
    }

    #[test]
    fn inline_images_are_referenced_only_bounded_and_linear() {
        let env = env();
        const TOTAL: usize = 3_000;
        const REFERENCED: usize = 2_500;
        let mut html = String::from("<html><body>");
        for i in 0..REFERENCED {
            // Case and encoding variants, as the frontend normalises them.
            if i % 2 == 0 {
                html.push_str(&format!("<img src=\"cid:img{i}@x\">"));
            } else {
                html.push_str(&format!("<img src='CID:IMG{i}%40x'>"));
            }
        }
        html.push_str("</body></html>");
        let parts: Vec<(String, Vec<u8>)> = (0..TOTAL)
            .map(|i| {
                (
                    format!("Content-Type: image/png\nContent-ID: <img{i}@x>"),
                    b"\x89PNG\r\n\x1a\n".to_vec(),
                )
            })
            .collect();
        let id = ready_single(&env, "inline.mbox", Some(&html), &parts);

        let started = std::time::Instant::now();
        let detail = env.state.get_message(&id, 0).expect("message");
        let elapsed = started.elapsed();
        // Before: a full parse of the message per image (quadratic, ~40 s in release for
        // 3,000 images).
        assert!(
            elapsed < Duration::from_secs(10),
            "get_message in {elapsed:?}"
        );
        assert_eq!(detail.inline_images.len(), INLINE_IMAGES_MAX_COUNT);
        for image in &detail.inline_images {
            let n: usize = image
                .content_id
                .trim_start_matches("img")
                .trim_end_matches("@x")
                .parse()
                .expect("cid");
            assert!(
                n < REFERENCED,
                "unreferenced image returned: {}",
                image.content_id
            );
            assert!(image.data_url.starts_with("data:image/png;base64,"));
        }
    }

    #[test]
    fn inline_images_respect_total_budget_and_skip_unreferenced() {
        let env = env();
        let big = vec![7u8; INLINE_IMAGE_MAX_BYTES - 1024];
        let count = INLINE_IMAGES_TOTAL_MAX_BYTES / big.len() + 3;
        let mut html = String::new();
        for i in 0..count {
            html.push_str(&format!("<img src=\"cid:big{i}\">"));
        }
        let mut parts: Vec<(String, Vec<u8>)> = (0..count)
            .map(|i| {
                (
                    format!("Content-Type: image/png\nContent-ID: <big{i}>"),
                    big.clone(),
                )
            })
            .collect();
        parts.push((
            "Content-Type: image/png\nContent-ID: <unused>".to_string(),
            b"png".to_vec(),
        ));
        let id = ready_single(&env, "budget.mbox", Some(&html), &parts);
        let detail = env.state.get_message(&id, 0).expect("message");
        let total: usize = detail.inline_images.iter().map(|i| i.data_url.len()).sum();
        assert!(!detail.inline_images.is_empty());
        assert!(detail.inline_images.len() < count);
        assert!(
            total <= INLINE_IMAGES_TOTAL_MAX_BYTES / 3 * 4 + 4096 * count,
            "{total}"
        );
        assert!(
            detail
                .inline_images
                .iter()
                .all(|i| i.content_id != "unused")
        );
        // Without HTML, no inline image is useful.
        let plain = ready_single(&env, "plain.mbox", None, &parts[..2]);
        assert!(
            env.state
                .get_message(&plain, 0)
                .expect("plain")
                .inline_images
                .is_empty()
        );
    }

    #[test]
    fn displayed_bodies_are_cut_with_a_marker() {
        let text = "é".repeat(10);
        assert_eq!(truncate_text_body(text.clone(), 20), text);
        let cut = truncate_text_body(text, 7);
        assert_eq!(cut, format!("éé\u{e9}\n\n{TRUNCATION_MARKER}"));

        let html = "<p>abc</p><a href=\"https://x.fr/long\">link</a>".to_string();
        assert_eq!(truncate_html_body(html.clone(), 1_000), html);
        // Cut in the middle of a tag: the started tag is removed.
        assert_eq!(
            truncate_html_body(html.clone(), 20),
            format!("<p>abc</p>\n<p>{TRUNCATION_MARKER}</p>")
        );
        // Cut inside text.
        assert_eq!(
            truncate_html_body(html, 12),
            format!("<p>abc</p>\n<p>{TRUNCATION_MARKER}</p>")
        );
        assert_eq!(
            truncate_html_body("<b>été</b>".to_string(), 5),
            format!("<b>é\n<p>{TRUNCATION_MARKER}</p>")
        );
    }

    #[test]
    fn a_large_embedded_image_is_left_out_before_the_text() {
        let image = |size: usize| format!("data:image/png;base64,{}", "A".repeat(size));
        let html = format!(
            "<p>été</p><img src=\"{}\"><img src='{}\n'><p>fin</p><img src={}><i style=\"x:url({})\">",
            image(100_000),
            image(50_000),
            image(20_000),
            image(10),
        );
        // Fits: unchanged.
        assert_eq!(drop_large_data_urls(html.clone(), html.len()), html);
        // The largest one is enough.
        let one = drop_large_data_urls(html.clone(), 90_000);
        assert!(one.starts_with("<p>été</p><img src=\"data:,\"><img src='data:image/png"));
        assert!(one.contains("<p>fin</p><img src=data:image/png"));
        // All of them, the small one excepted.
        assert_eq!(
            drop_large_data_urls(html, 100),
            format!(
                "<p>été</p><img src=\"data:,\"><img src='data:,'><p>fin</p><img src=data:,><i style=\"x:url({})\">",
                image(10)
            )
        );
        // An address that never ends.
        assert_eq!(
            drop_large_data_urls(format!("a<img src=\"{}", image(20_000)), 10),
            "a<img src=\"data:,"
        );
    }

    #[test]
    fn huge_text_body_is_truncated_for_display_only() {
        let env = env();
        let line = format!("{} end\n", "word".repeat(60));
        let body = line.repeat(MAX_DISPLAYED_BODY_BYTES / line.len() + 1_000);
        assert!(body.len() > MAX_DISPLAYED_BODY_BYTES);
        let path = env.work.join("long-body.mbox");
        std::fs::write(
            &path,
            format!(
                "From a@example.com Mon Jan  8 09:15:00 2024\nFrom: A <a@example.com>\n\
                 Subject: long\n\n{body}"
            ),
        )
        .expect("write");
        let (ready, _) = open_ready(&env, &path);
        assert_eq!(ready.error_count, 0);
        let detail = env.state.get_message(&ready.id, 0).expect("message");
        let text = detail.text_body.expect("text");
        assert!(text.len() <= MAX_DISPLAYED_BODY_BYTES + TRUNCATION_MARKER.len() + 2);
        assert!(text.ends_with(TRUNCATION_MARKER));
        assert!(text.starts_with(&line));
        // The source stays complete.
        assert!(env.state.raw_message(&ready.id, 0).expect("raw").len() > body.len());
    }

    #[test]
    fn oversized_message_is_indexed_from_its_head_and_counted_as_error() {
        let env = env();
        let path = env.work.join("huge.mbox");
        let attachment_lines = MAX_MESSAGE_BYTES / 77 + 50_000;
        {
            let mut out = std::io::BufWriter::new(std::fs::File::create(&path).expect("create"));
            write!(
                out,
                "From a@example.com Mon Jan  8 09:15:00 2024\n\
                 From: A <a@example.com>\n\
                 Subject: Large archive\n\
                 MIME-Version: 1.0\n\
                 Content-Type: multipart/mixed; boundary=\"B\"\n\n\
                 --B\nContent-Type: text/plain; charset=utf-8\n\nStart of the body, orchid.\n\
                 --B\nContent-Type: application/octet-stream; name=\"big.bin\"\n\
                 Content-Disposition: attachment; filename=\"big.bin\"\n\
                 Content-Transfer-Encoding: base64\n\n"
            )
            .expect("write");
            let line = format!("{}\n", "A".repeat(76));
            for _ in 0..attachment_lines {
                out.write_all(line.as_bytes()).expect("write");
            }
            // Attachment located entirely after the first 64 MiB (LC-2).
            write!(
                out,
                "--B\nContent-Type: text/plain; name=\"end.txt\"\n\
                 Content-Disposition: attachment; filename=\"end.txt\"\n\n\
                 last part\n\
                 --B--\n\nFrom b@example.com Tue Jan  9 09:15:00 2024\n\
                 From: B <b@example.com>\nSubject: Next\n\nNext message, tulip.\n"
            )
            .expect("write");
            out.flush().expect("flush");
        }
        let file_len = std::fs::metadata(&path).expect("meta").len();
        assert!(file_len > MAX_MESSAGE_BYTES as u64);
        let (ready, _) = open_ready(&env, &path);
        assert_eq!((ready.message_count, ready.error_count), (2, 1));
        let hit = env
            .state
            .search(&ready.id, "orchid", 0, 10, None)
            .expect("search");
        assert_eq!(hit.items.iter().map(|m| m.id).collect::<Vec<_>>(), vec![0]);
        // Real size, not the size of the parsed part.
        assert!(hit.items[0].size > MAX_MESSAGE_BYTES as u64);
        // Exact positions: the next message is intact.
        let next = env
            .state
            .search(&ready.id, "tulip", 0, 10, None)
            .expect("search");
        assert_eq!(next.items.iter().map(|m| m.id).collect::<Vec<_>>(), vec![1]);
        assert_eq!(
            env.state
                .get_message(&ready.id, 1)
                .expect("message 1")
                .summary
                .subject,
            "Next"
        );
        // Bounded read: headers and start of the body available.
        let detail = env.state.get_message(&ready.id, 0).expect("message 0");
        assert_eq!(detail.summary.subject, "Large archive");
        assert!(
            detail
                .text_body
                .as_deref()
                .is_some_and(|t| t.contains("orchid"))
        );
        // LC-2: truncation reported; attachments listed over the whole message (even those
        // located after the limit), with their real size and usable indices.
        assert!(detail.truncated);
        assert!(
            !env.state
                .get_message(&ready.id, 1)
                .expect("message 1")
                .truncated
        );
        let names: Vec<Option<&str>> = detail
            .attachments
            .iter()
            .map(|a| a.filename.as_deref())
            .collect();
        assert_eq!(names, vec![Some("big.bin"), Some("end.txt")]);
        assert_eq!(detail.summary.attachment_count, 2);
        assert!(detail.summary.has_attachment);
        assert_eq!(detail.summary.attachment_names, vec!["big.bin", "end.txt"]);
        let (big, big_bytes) = env.state.attachment(&ready.id, 0, 0).expect("big.bin");
        assert_eq!(detail.attachments[0].size, big_bytes.len() as u64);
        assert_eq!(big.size, detail.attachments[0].size);
        let (last, bytes) = env.state.attachment(&ready.id, 0, 1).expect("end.txt");
        assert_eq!(last.filename.as_deref(), Some("end.txt"));
        assert_eq!(String::from_utf8_lossy(&bytes).trim(), "last part");
    }

    #[test]
    fn cid_references_are_normalized_like_the_frontend() {
        let refs = cid_references(
            "<img src=\"cid:Foo%40Bar\"><img src='cid:<a@b>'> url(cid:css-1) cid: cid:%zz",
        );
        assert!(refs.contains("foo@bar"));
        assert!(refs.contains("a@b"));
        assert!(refs.contains("css-1"));
        assert!(refs.contains("%zz"));
        assert_eq!(normalize_cid(" <Foo@Bar> "), "foo@bar");
    }

    #[test]
    fn tampered_registry_ids_never_escape_the_index_folder() {
        let env = env();
        let victim = env.data.join("precious-victim");
        std::fs::create_dir_all(&victim).expect("mkdir");
        std::fs::write(victim.join("x"), b"x").expect("write");
        std::fs::create_dir_all(env.data.join(INDEXES_DIR)).expect("mkdir");
        let registry = serde_json::json!([
            {"id": "../precious-victim", "path": "/nonexistent.mbox", "size_bytes": 0,
             "modified_at": 0, "message_count": 0, "error_count": 0, "indexed_at": 0,
             "app_version": APP_VERSION},
            {"id": "/tmp", "path": "/nonexistent2.mbox", "size_bytes": 0,
             "modified_at": 0, "message_count": 0, "error_count": 0, "indexed_at": 0,
             "app_version": APP_VERSION},
        ]);
        std::fs::write(env.data.join(REGISTRY_FILE), registry.to_string()).expect("write");
        let state = AppState::load(env.data.clone());
        assert!(state.list().is_empty());
        assert!(matches!(
            state.remove("../precious-victim"),
            Err(AppError::MailboxNotFound(_))
        ));
        assert!(victim.join("x").is_file());
        assert!(is_valid_mailbox_id("0123456789abcdef"));
        assert!(!is_valid_mailbox_id("0123456789ABCDEF"));
        assert!(!is_valid_mailbox_id("0123456789abcde"));
        assert!(!is_valid_mailbox_id("../../../../etc"));
    }

    #[test]
    fn reindex_keeps_previous_index_until_replaced_and_after_cancel() {
        let env = env();
        let path = env.work.join("big.mbox");
        write_synthetic(&path, 20_000);
        let (ready, _) = open_ready(&env, &path);
        let collector = Arc::new(Collector::default());
        let info = env
            .state
            .reindex(&ready.id, collector.clone())
            .expect("reindex");
        // Unchanged file: the current index stays browsable during the rebuild.
        assert_eq!(info.status, MailboxStatus::Ready);
        assert!(info.progress.is_some());
        assert_eq!(
            env.state
                .search(&ready.id, "", 0, 0, None)
                .expect("search")
                .total,
            20_000
        );
        env.state.cancel(&ready.id).expect("cancel");
        let done = collector.wait_mailbox(|m| m.id == ready.id);
        assert_eq!(done.status, MailboxStatus::Ready, "{done:?}");
        assert!(done.progress.is_none());
        assert_eq!(done.message_count, 20_000);
        assert_eq!(
            env.state
                .search(&ready.id, "", 0, 0, None)
                .expect("search")
                .total,
            20_000
        );
        assert!(
            env.state
                .index_dir(&ready.id)
                .join(crate::index::indexer::META_FILE)
                .is_file()
        );
        assert!(!env.state.staging_dir(&ready.id).exists());
        // Restart: the kept index is reused as is.
        let restored = AppState::load(env.data.clone());
        assert_eq!(
            restored.list().pop().map(|m| m.status),
            Some(MailboxStatus::Ready)
        );

        // Reindexing completed: new index in place, temporary directory deleted.
        let collector = Arc::new(Collector::default());
        env.state
            .reindex(&ready.id, collector.clone())
            .expect("reindex");
        let again = collector.wait_mailbox(|m| m.id == ready.id);
        assert_eq!(
            (again.status, again.message_count),
            (MailboxStatus::Ready, 20_000)
        );
        assert!(again.progress.is_none());
        assert!(!env.state.staging_dir(&ready.id).exists());
        assert_eq!(
            env.state
                .search(&ready.id, "", 0, 0, None)
                .expect("search")
                .total,
            20_000
        );
    }

    #[test]
    fn file_modified_or_deleted_at_runtime_becomes_stale_or_missing() {
        let env = env();
        let status_events = Arc::new(Collector::default());
        env.state.set_status_emitter(status_events.clone());
        let stale_path = copy_fixture(&env, "dates.mbox");
        let missing_path = copy_fixture(&env, "crlf.mbox");
        let (stale, _) = open_ready(&env, &stale_path);
        let (missing, _) = open_ready(&env, &missing_path);

        let mut data = std::fs::read(&stale_path).expect("read");
        data.extend_from_slice(b"\nFrom a@b Mon Jan  8 09:15:00 2024\nSubject: new\n\nhello\n");
        std::fs::write(&stale_path, &data).expect("write");
        assert!(env.state.get_message(&stale.id, 0).is_err());
        let event = status_events.wait_mailbox(|m| m.id == stale.id);
        assert_eq!(event.status, MailboxStatus::Stale);
        assert_eq!(event.status_message.as_deref(), Some(MSG_MODIFIED));
        assert_eq!(event.status_reason, Some(StatusReason::Modified));
        assert_eq!(event.size_bytes, data.len() as u64);

        std::fs::remove_file(&missing_path).expect("rm");
        assert!(env.state.raw_message(&missing.id, 0).is_err());
        let event = status_events.wait_mailbox(|m| m.id == missing.id);
        assert_eq!(event.status, MailboxStatus::Missing);
        assert_eq!(event.status_reason, Some(StatusReason::Missing));

        let statuses: HashMap<String, MailboxStatus> = env
            .state
            .list()
            .into_iter()
            .map(|m| (m.id, m.status))
            .collect();
        assert_eq!(statuses[&stale.id], MailboxStatus::Stale);
        assert_eq!(statuses[&missing.id], MailboxStatus::Missing);
        // Persisted: same state after a restart.
        let restored: HashMap<String, MailboxStatus> = AppState::load(env.data.clone())
            .list()
            .into_iter()
            .map(|m| (m.id, m.status))
            .collect();
        assert_eq!(restored[&stale.id], MailboxStatus::Stale);
        assert_eq!(restored[&missing.id], MailboxStatus::Missing);
    }

    /// Emitter that panics on the first indexing progress (simulated bug).
    #[derive(Default)]
    struct PanickingEmitter {
        inner: Collector,
    }

    impl Emitter for PanickingEmitter {
        fn emit_progress(&self, progress: &IndexingProgress) {
            if progress.phase == IndexingPhase::Indexing {
                panic!("faulty emitter");
            }
            self.inner.emit_progress(progress);
        }
        fn emit_mailbox(&self, mailbox: &MailboxInfo) {
            self.inner.emit_mailbox(mailbox);
        }
    }

    #[test]
    fn panic_in_indexing_job_ends_in_error_instead_of_stuck_indexing() {
        let env = env();
        let path = env.work.join("big.mbox");
        write_synthetic(&path, 5_000);
        let emitter = Arc::new(PanickingEmitter::default());
        let info = env
            .state
            .open_mailbox(&path, emitter.clone())
            .expect("open");
        let done = emitter.inner.wait_mailbox(|m| m.id == info.id);
        assert_eq!(done.status, MailboxStatus::Error);
        assert_eq!(done.status_message.as_deref(), Some(MSG_INTERNAL));
        assert_eq!(done.status_reason, Some(StatusReason::Internal));
        assert!(!env.state.staging_dir(&info.id).exists());
        // Unblocked: reopening restarts indexing.
        let collector = Arc::new(Collector::default());
        let again = env
            .state
            .open_mailbox(&path, collector.clone())
            .expect("reopen");
        assert_eq!(again.status, MailboxStatus::Indexing);
        assert_eq!(
            collector.wait_mailbox(|m| m.id == info.id).status,
            MailboxStatus::Ready
        );
    }

    #[test]
    fn canonicalization_failure_falls_back_to_absolute_path() {
        let env = env();
        let path = copy_fixture(&env, "dates.mbox");
        let failing = |_: &Path| -> std::io::Result<PathBuf> {
            Err(std::io::Error::other(
                "GetFinalPathNameByHandleW not supported",
            ))
        };
        let resolved = canonical_path_with(&path, failing).expect("fallback");
        assert!(resolved.is_absolute());
        assert!(resolved.is_file());
        assert!(canonical_path_with(&env.work.join("absent.mbox"), failing).is_err());
    }

    #[test]
    fn data_dir_migration_moves_registry_and_indexes_once() {
        let env = env();
        let path = copy_fixture(&env, "dates.mbox");
        let (ready, _) = open_ready(&env, &path);
        // The app migrates at startup, before it opens any index: Windows refuses to move the
        // folder of an open one.
        let Env {
            _tmp,
            data,
            work,
            state,
        } = env;
        drop(state);
        let new_dir = work.join("local");
        migrate_data_dir(&[work.join("absent"), data.clone()], &new_dir);
        assert!(new_dir.join(REGISTRY_FILE).is_file());
        assert!(!data.join(REGISTRY_FILE).exists());
        let migrated = AppState::load(new_dir.clone());
        let info = migrated.list().pop().expect("mailbox");
        assert_eq!(
            (info.id.as_str(), info.status),
            (ready.id.as_str(), MailboxStatus::Ready)
        );
        // Already migrated: no effect.
        std::fs::write(data.join(REGISTRY_FILE), b"[]").expect("write");
        migrate_data_dir(std::slice::from_ref(&data), &new_dir);
        assert!(data.join(REGISTRY_FILE).is_file());
        assert_eq!(AppState::load(new_dir).list().len(), 1);
    }

    #[test]
    fn orphan_indexes_are_cleaned_only_with_a_trusted_registry() {
        let env = env();
        let path = copy_fixture(&env, "dates.mbox");
        let (ready, _) = open_ready(&env, &path);
        let indexes = env.data.join(INDEXES_DIR);
        for orphan in ["0123456789abcdef", "0123456789abcdef.staging", "x.old"] {
            std::fs::create_dir_all(indexes.join(orphan)).expect("mkdir");
        }
        // Unreadable registry: nothing is touched.
        let registry = std::fs::read(env.data.join(REGISTRY_FILE)).expect("registry");
        std::fs::write(env.data.join(REGISTRY_FILE), b"{corrupt").expect("write");
        AppState::load(env.data.clone()).cleanup_orphan_indexes();
        assert!(indexes.join("0123456789abcdef").is_dir());
        assert!(env.state.index_dir(&ready.id).is_dir());

        std::fs::write(env.data.join(REGISTRY_FILE), registry).expect("write");
        let state = AppState::load(env.data.clone());
        state.cleanup_orphan_indexes();
        let remaining: Vec<String> = std::fs::read_dir(&indexes)
            .expect("ls")
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(remaining, vec![ready.id.clone()]);
        assert_eq!(
            state.list().pop().map(|m| m.status),
            Some(MailboxStatus::Ready)
        );
    }

    #[test]
    fn linux_attachment_root_is_per_user() {
        let temp = PathBuf::from("/tmp");
        let cache = Some(PathBuf::from("/home/ann/.cache"));
        let runtime = tempfile::tempdir().expect("tmp");
        // $XDG_RUNTIME_DIR wins when it is an absolute existing directory.
        assert_eq!(
            linux_attachments_root(Some(runtime.path().into()), cache.clone(), &temp, 1000),
            runtime.path().join(APP_DIR_NAME).join("attachments")
        );
        // A relative or missing runtime directory falls back to the cache directory.
        for bad in ["relative/run", "/nonexistent/run/user/1000", ""] {
            assert_eq!(
                linux_attachments_root(Some(bad.into()), cache.clone(), &temp, 1000),
                PathBuf::from("/home/ann/.cache")
                    .join(APP_DIR_NAME)
                    .join("attachments"),
                "{bad}"
            );
        }
        // Last resort: a per-user name in the shared temporary directory (checked on use).
        assert_eq!(
            linux_attachments_root(None, None, &temp, 1000),
            PathBuf::from("/tmp/mbox-viewer-attachments-1000")
        );
        assert_ne!(
            linux_attachments_root(None, None, &temp, 1000),
            temp.join(TEMP_SUBDIR)
        );
    }

    #[cfg(unix)]
    #[test]
    fn private_directories_are_owner_only_and_never_symlinks() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().expect("tmp");
        let mode = |p: &Path| {
            std::fs::symlink_metadata(p)
                .expect("meta")
                .permissions()
                .mode()
                & 0o777
        };
        let fresh = tmp.path().join("a").join("b");
        ensure_private_dir(&fresh).expect("create");
        assert_eq!(mode(&fresh), 0o700);
        // An existing folder of the user with group or other bits is tightened.
        let loose = tmp.path().join("loose");
        std::fs::create_dir(&loose).expect("mkdir");
        std::fs::set_permissions(&loose, std::fs::Permissions::from_mode(0o777)).expect("chmod");
        ensure_private_dir(&loose).expect("tighten");
        assert_eq!(mode(&loose), 0o700);
        // A symlink planted at the folder name is refused, even when it points to a directory.
        let target = tmp.path().join("target");
        std::fs::create_dir(&target).expect("mkdir");
        let link = tmp.path().join("link");
        std::os::unix::fs::symlink(&target, &link).expect("symlink");
        assert!(ensure_private_dir(&link).is_err());
        // A file at the folder name is refused.
        let file = tmp.path().join("file");
        std::fs::write(&file, b"x").expect("write");
        assert!(ensure_private_dir(&file).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn atomic_writes_never_follow_a_planted_temporary_name() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().expect("tmp");
        let victim = tmp.path().join("victim");
        std::fs::write(&victim, b"keep").expect("write");
        let dest = tmp.path().join("out.txt");
        // Symlinks at the next temporary names: the write must skip them, not write through.
        let next = TMP_COUNTER.load(Ordering::Relaxed);
        for counter in next..next + 4 {
            std::os::unix::fs::symlink(&victim, temp_sibling(&dest, counter).expect("name"))
                .expect("plant");
        }
        write_private_atomic_with(&dest, b"new", |_| Ok(())).expect("write");
        assert_eq!(std::fs::read(&victim).expect("read"), b"keep");
        assert_eq!(std::fs::read(&dest).expect("read"), b"new");
        assert_eq!(
            std::fs::metadata(&dest).expect("meta").permissions().mode() & 0o777,
            0o600
        );
    }

    #[cfg(unix)]
    #[test]
    fn opened_attachments_are_private_to_the_user() {
        use std::os::unix::fs::PermissionsExt;
        let env = env();
        let path = copy_fixture(&env, "gmail-takeout-sample.mbox");
        let (ready, _) = open_ready(&env, &path);
        let temp = env
            .state
            .write_attachment_to_temp(&ready.id, 2, 0)
            .expect("temp");
        let mode = |p: &Path| std::fs::metadata(p).expect("meta").permissions().mode() & 0o777;
        assert_eq!(mode(&temp), 0o600);
        assert_eq!(mode(temp.parent().expect("dir")), 0o700);
        assert_eq!(mode(&env.state.attachments_temp_dir()), 0o700);
        // A root replaced by a symlink is refused rather than written through.
        env.state.cleanup_temp();
        let elsewhere = env.work.join("elsewhere");
        std::fs::create_dir(&elsewhere).expect("mkdir");
        std::os::unix::fs::symlink(&elsewhere, env.state.attachments_temp_dir()).expect("plant");
        assert!(env.state.write_attachment_to_temp(&ready.id, 2, 0).is_err());
        assert_eq!(std::fs::read_dir(&elsewhere).expect("ls").count(), 0);
    }

    fn write_synthetic(path: &Path, n: usize) {
        let mut out = String::new();
        for i in 0..n {
            out.push_str(&format!(
                "From s{i}@example.com Mon Jan  8 09:15:00 2024\n\
                 From: Sender {i} <s{i}@example.com>\n\
                 Subject: Message {i}\n\
                 Date: Mon, 8 Jan 2024 09:15:00 +0000\n\
                 \n\
                 Body {i}.\n\n"
            ));
        }
        std::fs::write(path, out).expect("write");
    }
}
