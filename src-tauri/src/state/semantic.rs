//! Application side of the local model: install status and commands, the
//! embedding jobs of the mailboxes, and the meaning search modes. Contract: `docs/contracts.md`,
//! section "Local model (v0.9)".
//!
//! - One install at a time, in a background thread ([`AppState::install_model`]); progress and
//!   state changes go out as `model-status` events (at most 10 per second while downloading).
//! - One embedding job at a time, in a worker thread fed by a queue; it waits while the indexing
//!   queue is full, never runs while the mailbox is being indexed (per-mailbox job lock), and is
//!   cancelled by `cancel_embedding`, `remove_mailbox`, a reindex and `uninstall_model`.
//! - Without an installed model none of this runs and `MailboxInfo.semantic` stays `None`.

use std::collections::VecDeque;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError, TryLockError};
use std::time::{Duration, Instant};

use super::{ActivityGuard, AppState, MailboxInfo, MailboxStatus, StatusReason, is_disk_full};
use crate::error::{AppError, Result};
use crate::index::{SearchMode, SearchOptions, SearchResponse, SemanticQuery, SortOrder};
use crate::messages::ErrorCode;
use crate::model::install::{InstallRequest, https_fetcher};
use crate::model::manifest::{Catalog, model_dir, read_installed};
use crate::model::store::store_path;
use crate::model::{
    EmbeddingPhase, EmbeddingProgress, ErrorInfo, ModelHost, ModelState, ModelStatus, SemanticInfo,
    SemanticState,
};
use crate::net::Fetcher;
use crate::settings::{ModelInstallStatus, ModelPrompt, ModelSettings};

/// Least time between two `model-status` events during a download.
const MODEL_EVENT_INTERVAL: Duration = Duration::from_millis(100);
/// Least time between two `embedding-progress` events of a job.
const EMBEDDING_EVENT_INTERVAL: Duration = Duration::from_millis(250);

/// Recipient of the events of the local model.
pub trait SemanticEmitter: Send + Sync {
    /// `model-status` event.
    fn emit_model_status(&self, status: &ModelStatus);
    /// `embedding-progress` event.
    fn emit_embedding(&self, progress: &EmbeddingProgress);
}

/// Install in progress or last install result.
#[derive(Default)]
struct InstallSlot {
    /// Cancellation token of the running install.
    running: Option<Arc<AtomicBool>>,
    /// Number of the install this slot belongs to: an install thread changes the slot and the
    /// settings only while it is still the owner.
    owner: u64,
    state: Option<ModelState>,
    bytes_done: u64,
    download_bytes: u64,
    error: Option<ErrorInfo>,
    fallback_available: bool,
    last_event: Option<Instant>,
}

#[derive(Default)]
struct Jobs {
    queue: VecDeque<String>,
    /// Mailbox of the running job and its cancellation token.
    running: Option<(String, Arc<AtomicBool>)>,
    worker: bool,
    /// Thread of the worker, joined by [`AppState::stop_embedding_worker`].
    handle: Option<std::thread::JoinHandle<()>>,
    /// The worker returns once the queue is empty (see [`AppState::stop_embedding_worker`]).
    stop: bool,
    /// Held while the queue is not empty or a job runs (see `state::Activity`).
    activity: Option<ActivityGuard>,
}

impl Jobs {
    /// Releases the activity guard once nothing is queued or running.
    fn settle(&mut self) {
        if self.queue.is_empty() && self.running.is_none() {
            self.activity = None;
        }
    }
}

/// State of the local model inside [`AppState`].
pub(crate) struct SemanticRuntime {
    host: Arc<ModelHost>,
    /// HTTP client of the install, created on the first install (`None` until then).
    fetcher: Mutex<Option<Arc<dyn Fetcher>>>,
    install: Mutex<InstallSlot>,
    /// Number of the last install started.
    install_seq: std::sync::atomic::AtomicU64,
    jobs: Mutex<Jobs>,
    jobs_changed: Condvar,
    emitter: OnceLock<Arc<dyn SemanticEmitter>>,
    pool: OnceLock<Option<rayon::ThreadPool>>,
    /// The next embedding job panics (tests).
    #[cfg(test)]
    pub(super) panic_next_job: AtomicBool,
    /// `semantic_after_ready` waits until the job it queued is over (tests: the worker then
    /// runs while the indexing thread is still inside it).
    #[cfg(test)]
    pub(super) hold_after_queueing: AtomicBool,
}

impl SemanticRuntime {
    pub(crate) fn new(data_dir: &Path) -> Self {
        Self::with(ModelHost::new(data_dir), None)
    }

    pub(crate) fn with(host: Arc<ModelHost>, fetcher: Option<Arc<dyn Fetcher>>) -> Self {
        SemanticRuntime {
            host,
            fetcher: Mutex::new(fetcher),
            install: Mutex::new(InstallSlot::default()),
            install_seq: std::sync::atomic::AtomicU64::new(0),
            jobs: Mutex::new(Jobs::default()),
            jobs_changed: Condvar::new(),
            emitter: OnceLock::new(),
            pool: OnceLock::new(),
            #[cfg(test)]
            panic_next_job: AtomicBool::new(false),
            #[cfg(test)]
            hold_after_queueing: AtomicBool::new(false),
        }
    }

    fn lock_install(&self) -> MutexGuard<'_, InstallSlot> {
        self.install.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn lock_jobs(&self) -> MutexGuard<'_, Jobs> {
        self.jobs.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn catalog(&self) -> &Catalog {
        self.host.catalog()
    }

    /// Pool of the embedding jobs: `max(1, cores / 2)` threads; `None` when it cannot be built.
    fn pool(&self) -> Option<&rayon::ThreadPool> {
        self.pool
            .get_or_init(|| {
                let threads =
                    std::thread::available_parallelism().map_or(1, |n| (n.get() / 2).max(1));
                rayon::ThreadPoolBuilder::new()
                    .num_threads(threads)
                    .thread_name(|i| format!("embed-{i}"))
                    .build()
                    .inspect_err(|e| log::error!("cannot build the embedding pool: {e}"))
                    .ok()
            })
            .as_ref()
    }
}

impl Default for SemanticRuntime {
    fn default() -> Self {
        Self::new(Path::new(""))
    }
}

impl AppState {
    /// Sets (once) the recipient of the `model-status` and `embedding-progress` events.
    pub fn set_semantic_emitter(&self, emitter: Arc<dyn SemanticEmitter>) {
        if self.semantic.emitter.set(emitter).is_err() {
            log::warn!("semantic emitter already set");
        }
    }

    /// Replaces the model host and the HTTP client (tests: the fake model and an in-memory
    /// server).
    #[cfg(test)]
    pub(crate) fn with_semantic(mut self, host: Arc<ModelHost>, fetcher: Arc<dyn Fetcher>) -> Self {
        self.semantic = Arc::new(SemanticRuntime::with(host, Some(fetcher)));
        self
    }

    /// Host of the installed model (meaning search of this process).
    pub fn model_host(&self) -> &Arc<ModelHost> {
        &self.semantic.host
    }

    fn emit_model_status(&self) {
        let status = self.model_status();
        if let Some(emitter) = self.semantic.emitter.get() {
            emitter.emit_model_status(&status);
        }
    }

    fn emit_embedding(&self, mailbox_id: &str, phase: EmbeddingPhase, done: u64, total: u64) {
        if let Some(emitter) = self.semantic.emitter.get() {
            emitter.emit_embedding(&EmbeddingProgress {
                mailbox_id: mailbox_id.to_string(),
                phase,
                done,
                total,
            });
        }
    }

    /// Changes the stored model settings (best effort: a write failure is logged). When
    /// `settings.json` could not be read at startup, the change stays in memory: these automatic
    /// writes never replace the user's file with defaults.
    fn update_model_settings(&self, change: impl FnOnce(&mut crate::settings::ModelSettings)) {
        let mut current = self.lock_settings();
        let mut next = current.clone();
        change(&mut next.model);
        if next == *current {
            return;
        }
        if self.settings_unparsed.load(Ordering::SeqCst) {
            log::warn!("settings.json could not be read: the model state is not saved");
            *current = next;
            return;
        }
        match crate::settings::save(&self.data_dir, &next) {
            Ok(()) => *current = next,
            Err(e) => log::error!("cannot save the model settings: {e}"),
        }
    }

    /// Status of the model (no hashing: only the sizes of the installed files are checked).
    pub fn model_status(&self) -> ModelStatus {
        let settings = self.settings().model;
        let installed = self.semantic.host.installed();
        let slot = self.semantic.lock_install();
        let mut status = base_status(&settings, self.semantic.catalog(), slot.fallback_available);
        if slot.running.is_some() {
            status.state = slot.state.unwrap_or(ModelState::Downloading);
            status.bytes_done = slot.bytes_done;
            status.download_bytes = slot.download_bytes;
        } else if slot.state == Some(ModelState::Failed) {
            status.state = ModelState::Failed;
            status.error = slot.error.clone();
            if slot.fallback_available {
                status.download_bytes = self.semantic.catalog().download_bytes(true);
            }
        } else {
            apply_disk(&mut status, installed, settings.status);
        }
        status
    }

    /// Stores the startup proposal preference.
    pub fn set_model_prompt(
        &self,
        prompt: ModelPrompt,
        snoozed_until: Option<i64>,
    ) -> Result<ModelStatus> {
        {
            let mut current = self.lock_settings();
            let mut next = current.clone();
            next.model.prompt = prompt;
            next.model.snoozed_until = snoozed_until;
            crate::settings::save(&self.data_dir, &next)?;
            self.settings_unparsed.store(false, Ordering::SeqCst);
            *current = next;
        }
        Ok(self.model_status())
    }

    /// Starts the download and installation of the model in the background; returns at once.
    /// `fallback`: the official f32 table instead of the int8 copy (only after the user
    /// confirmed its size). `model_install_running` while an install runs.
    /// Refused with `AppError::Cancelled` after [`AppState::cancel_all`].
    pub fn install_model(&self, fallback: bool) -> Result<ModelStatus> {
        let (cancel, owner) = {
            let mut slot = self.semantic.lock_install();
            if slot.running.is_some() {
                return Err(AppError::coded(ErrorCode::ModelInstallRunning, []));
            }
            // Checked under the slot lock, which `cancel_all` takes after setting its flag.
            if self.is_cancelled() {
                return Err(AppError::Cancelled);
            }
            let cancel = Arc::new(AtomicBool::new(false));
            if fallback && !slot.fallback_available {
                return Err(AppError::Other(
                    "the original model is downloaded only after the usual copy is gone".into(),
                ));
            }
            let owner = self.semantic.install_seq.fetch_add(1, Ordering::SeqCst) + 1;
            let keep_fallback = slot.fallback_available;
            *slot = InstallSlot {
                running: Some(Arc::clone(&cancel)),
                owner,
                state: Some(ModelState::Downloading),
                download_bytes: self.semantic.catalog().download_bytes(fallback),
                fallback_available: keep_fallback,
                ..InstallSlot::default()
            };
            (cancel, owner)
        };
        self.update_model_settings(|m| m.status = ModelInstallStatus::Installing);
        let state = self.clone();
        // Dropped when the thread ends, after it queued the ready mailboxes.
        let activity = self.activity.begin();
        let spawned = std::thread::Builder::new()
            .name("model-install".into())
            .spawn(move || {
                let _activity = activity;
                // Dropped before the guard: once idle, no clone of the state is left here.
                let state = state;
                state.run_install(owner, fallback, &cancel);
            });
        if let Err(e) = spawned {
            let mut slot = self.semantic.lock_install();
            slot.running = None;
            slot.state = Some(ModelState::Failed);
            let error = AppError::coded(ErrorCode::ModelDownloadFailed, [("error", e.to_string())]);
            slot.error = Some(ErrorInfo::from(&error));
            drop(slot);
            self.update_model_settings(|m| m.status = ModelInstallStatus::Failed);
            return Err(error);
        }
        let status = self.model_status();
        if let Some(emitter) = self.semantic.emitter.get() {
            emitter.emit_model_status(&status);
        }
        Ok(status)
    }

    /// Body of the install thread number `owner`.
    fn run_install(&self, owner: u64, fallback: bool, cancel: &AtomicBool) {
        let fetcher: Arc<dyn Fetcher> = Arc::clone(
            self.semantic
                .fetcher
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .get_or_insert_with(|| Arc::new(https_fetcher())),
        );
        let probe = self.free_space_probe();
        let reserved = self.disk_reservations.total();
        let free_space = move |path: &Path| -> Option<u64> {
            std::fs::create_dir_all(path).ok()?;
            probe(path).ok().map(|n| n.saturating_sub(reserved))
        };
        let catalog = self.semantic.catalog().clone();
        let request = InstallRequest {
            data_dir: &self.data_dir,
            catalog: &catalog,
            fetcher: fetcher.as_ref(),
            fallback,
            cancel,
            free_space: &free_space,
        };
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            crate::model::install::install(&request, &mut |state, bytes| {
                let emit = {
                    let mut slot = self.semantic.lock_install();
                    if slot.owner != owner {
                        return;
                    }
                    let changed = slot.state != Some(state);
                    slot.state = Some(state);
                    slot.bytes_done = bytes;
                    let due = slot
                        .last_event
                        .is_none_or(|t| t.elapsed() >= MODEL_EVENT_INTERVAL);
                    if changed || due {
                        slot.last_event = Some(Instant::now());
                    }
                    changed || due
                };
                if emit {
                    self.emit_model_status();
                }
            })
        }))
        .unwrap_or_else(|_| {
            log::error!("panic while installing the model");
            Err(AppError::Other("internal error while installing the model".into()).into())
        });
        self.semantic.host.forget();
        let mut slot = self.semantic.lock_install();
        if slot.owner != owner {
            log::warn!("model install {owner} ended after it was replaced");
            return;
        }
        match result {
            Ok(manifest) => {
                log::info!("meaning search model installed ({})", manifest.source);
                *slot = InstallSlot {
                    owner,
                    ..InstallSlot::default()
                };
                drop(slot);
                self.update_model_settings(|m| {
                    m.status = ModelInstallStatus::Installed;
                    m.installed_at = Some(manifest.installed_at);
                });
                self.emit_model_status();
                if self.auto_embedding() {
                    self.queue_all_ready();
                }
            }
            Err(e) if matches!(e.error, AppError::Cancelled) => {
                log::info!("model install cancelled");
                let fallback_available = slot.fallback_available;
                *slot = InstallSlot {
                    owner,
                    fallback_available,
                    ..InstallSlot::default()
                };
                drop(slot);
                self.update_model_settings(|m| m.status = ModelInstallStatus::NotInstalled);
                self.emit_model_status();
            }
            Err(e) => {
                log::warn!("model install failed: {}", e.error);
                let fallback_available = slot.fallback_available || e.fallback_available;
                *slot = InstallSlot {
                    owner,
                    state: Some(ModelState::Failed),
                    error: Some(ErrorInfo::from(&e.error)),
                    fallback_available,
                    ..InstallSlot::default()
                };
                drop(slot);
                self.update_model_settings(|m| m.status = ModelInstallStatus::Failed);
                self.emit_model_status();
            }
        }
    }

    /// Stops a running install (idempotent); the partial files are kept for a later resume.
    pub fn cancel_model_install(&self) -> ModelStatus {
        if let Some(cancel) = &self.semantic.lock_install().running {
            cancel.store(true, Ordering::SeqCst);
        }
        self.model_status()
    }

    /// "Download again": deletes the installed model folder (the vectors stay valid: same
    /// model id) and starts a new install.
    pub fn reinstall_model(&self) -> Result<ModelStatus> {
        if self.semantic.lock_install().running.is_some() {
            return Err(AppError::coded(ErrorCode::ModelInstallRunning, []));
        }
        self.cancel_all_embedding();
        self.semantic.host.forget();
        crate::model::install::remove_installed(&self.data_dir)?;
        {
            let mut slot = self.semantic.lock_install();
            slot.state = None;
            slot.error = None;
        }
        self.install_model(false)
    }

    /// Removes the model: cancels the embedding jobs, drops the loaded model, deletes `models/`
    /// and the vectors of every mailbox, and stops proposing the model at startup (the user
    /// removed it on purpose; the setting can be ticked again). `model_install_running` while an
    /// install runs: cancel it first (its thread still holds the files of the download).
    pub fn uninstall_model(&self) -> Result<ModelStatus> {
        if self.semantic.lock_install().running.is_some() {
            return Err(AppError::coded(ErrorCode::ModelInstallRunning, []));
        }
        self.cancel_all_embedding();
        self.semantic.host.forget();
        crate::model::install::remove_all(&self.data_dir)?;
        let ids: Vec<String> = self.lock_map().keys().cloned().collect();
        for id in &ids {
            crate::model::store::remove(&self.index_dir(id));
        }
        {
            let mut slot = self.semantic.lock_install();
            let owner = slot.owner;
            *slot = InstallSlot {
                owner,
                ..InstallSlot::default()
            };
        }
        self.update_model_settings(|m| {
            m.status = ModelInstallStatus::NotInstalled;
            m.installed_at = None;
            m.prompt = ModelPrompt::Never;
            m.snoozed_until = None;
        });
        for id in &ids {
            self.set_semantic(id, None, true);
        }
        self.emit_model_status();
        Ok(self.model_status())
    }

    /// Reconciles the recorded install state with the disk and queues the mailboxes whose
    /// vectors are incomplete (app startup).
    pub fn semantic_startup(&self) {
        if self.semantic_reconcile() {
            self.queue_all_ready();
        }
    }

    /// First half of [`AppState::semantic_startup`] (also run by
    /// [`AppState::load_headless`]): the recorded install state follows the disk (installed
    /// files: `installed`; an install interrupted by the end of a process: `not_installed`).
    /// Returns whether the model is installed. Queues nothing.
    pub(super) fn semantic_reconcile(&self) -> bool {
        let installed = self.semantic.host.is_installed();
        let recorded = self.settings().model.status;
        match (installed, recorded) {
            (true, ModelInstallStatus::Installed) => {}
            (true, _) => self.update_model_settings(|m| {
                m.status = ModelInstallStatus::Installed;
            }),
            // An install interrupted by the end of the app: nothing installed.
            (false, ModelInstallStatus::Installing) => {
                self.update_model_settings(|m| m.status = ModelInstallStatus::NotInstalled);
            }
            (false, _) => {}
        }
        installed
    }

    /// Prepares one ready mailbox for AI search (command line `--embed`), whatever
    /// [`AppState::set_auto_embedding`] says: marked ready at once when its vectors cover the
    /// index, queued otherwise. `model_not_installed` without the model; `mailbox_not_found` /
    /// `mailbox_not_ready` as [`AppState::get_index`].
    pub fn queue_embedding(&self, mailbox_id: &str) -> Result<()> {
        if !self.semantic.host.is_installed() {
            return Err(crate::model::not_installed());
        }
        let index = self.get_index(mailbox_id)?;
        let total = self
            .with_entry(mailbox_id, |e| e.info.message_count)
            .unwrap_or_default();
        self.schedule_embedding_with(mailbox_id, total, Some(&index));
        Ok(())
    }

    /// [`AppState::queue_embedding`] for every ready mailbox (those already covered are only
    /// marked ready). `model_not_installed` without the model.
    pub fn queue_missing_embeddings(&self) -> Result<()> {
        if !self.semantic.host.is_installed() {
            return Err(crate::model::not_installed());
        }
        self.queue_all_ready();
        Ok(())
    }

    /// Sets the semantic info of every ready mailbox and queues those with missing vectors.
    fn queue_all_ready(&self) {
        let ready: Vec<(String, u64, Option<Arc<crate::index::MailboxIndex>>)> = {
            let map = self.lock_map();
            let mut entries: Vec<&super::MailboxEntry> = map
                .values()
                .filter(|e| e.info.status == MailboxStatus::Ready && e.index.is_some())
                .collect();
            entries.sort_by_key(|e| e.info.name.to_lowercase());
            entries
                .into_iter()
                .map(|e| (e.info.id.clone(), e.info.message_count, e.index.clone()))
                .collect()
        };
        for (id, total, index) in ready {
            self.schedule_embedding_with(&id, total, index.as_deref());
        }
    }

    /// After a mailbox became ready: queues its embedding job when the model is installed and
    /// [`AppState::set_auto_embedding`] is on. Called by the indexing thread before it ends: the
    /// queue takes its activity guard first.
    pub(super) fn semantic_after_ready(&self, mailbox_id: &str) {
        if !self.auto_embedding() || !self.semantic.host.is_installed() {
            return;
        }
        let found = self
            .with_entry(mailbox_id, |e| {
                if e.info.status != MailboxStatus::Ready {
                    return None;
                }
                e.index.clone().map(|index| (e.info.message_count, index))
            })
            .flatten();
        if let Some((total, index)) = found {
            self.schedule_embedding_with(mailbox_id, total, Some(&index));
        }
        #[cfg(test)]
        if self.semantic.hold_after_queueing.load(Ordering::SeqCst) {
            let mut jobs = self.semantic.lock_jobs();
            while jobs.queue.iter().any(|id| id == mailbox_id)
                || jobs
                    .running
                    .as_ref()
                    .is_some_and(|(id, _)| id == mailbox_id)
            {
                jobs = self
                    .semantic
                    .jobs_changed
                    .wait(jobs)
                    .unwrap_or_else(PoisonError::into_inner);
            }
        }
    }

    /// Marks the mailbox ready when its store covers the index (header only), queues it
    /// otherwise.
    fn schedule_embedding_with(
        &self,
        mailbox_id: &str,
        total: u64,
        index: Option<&crate::index::MailboxIndex>,
    ) {
        let dim = self.semantic.catalog().spec.dim;
        let store = store_path(&self.index_dir(mailbox_id));
        let coverage = index.and_then(|index| {
            crate::model::job::recorded_coverage(&store, dim, index.generation())
        });
        // Settled for this generation (documents that failed included): no new walk.
        if let Some(coverage) = coverage
            && coverage.settled(total)
        {
            let state = if coverage.failed == 0 && coverage.done >= total {
                SemanticState::Ready
            } else {
                SemanticState::Partial
            };
            self.set_semantic(
                mailbox_id,
                Some(SemanticInfo {
                    state,
                    done: coverage.done.min(total),
                    total,
                    failed: coverage.failed,
                    reason: None,
                }),
                true,
            );
            return;
        }
        let done = coverage.map_or(0, |c| c.done.min(total));
        self.set_semantic(
            mailbox_id,
            Some(SemanticInfo {
                state: SemanticState::Queued,
                done,
                total,
                failed: 0,
                reason: None,
            }),
            true,
        );
        self.emit_embedding(mailbox_id, EmbeddingPhase::Queued, done, total);
        self.enqueue(mailbox_id, false);
    }

    fn enqueue(&self, mailbox_id: &str, front: bool) {
        let mut jobs = self.semantic.lock_jobs();
        if jobs
            .running
            .as_ref()
            .is_some_and(|(id, _)| id == mailbox_id)
        {
            return;
        }
        jobs.queue.retain(|id| id != mailbox_id);
        if front {
            jobs.queue.push_front(mailbox_id.to_string());
        } else {
            jobs.queue.push_back(mailbox_id.to_string());
        }
        if jobs.activity.is_none() {
            jobs.activity = Some(self.activity.begin());
        }
        if !jobs.worker {
            let state = self.clone();
            match std::thread::Builder::new()
                .name("embedding".into())
                .spawn(move || state.embedding_worker())
            {
                Ok(handle) => {
                    jobs.worker = true;
                    jobs.handle = Some(handle);
                }
                Err(e) => {
                    log::error!("cannot start the embedding worker: {e}");
                    // Nothing runs the queue until the next attempt: not an activity.
                    jobs.activity = None;
                }
            }
        }
        self.semantic.jobs_changed.notify_all();
    }

    /// Worker thread: runs the queued jobs one at a time, waiting on the queue (no polling),
    /// until [`AppState::stop_embedding_worker`] finds it with an empty queue. A job that
    /// panics (a bug) ends `failed` and the worker goes on: `running` and the activity guard
    /// are always released.
    fn embedding_worker(&self) {
        loop {
            let (id, cancel) = {
                let mut jobs = self.semantic.lock_jobs();
                let id = loop {
                    if let Some(id) = jobs.queue.pop_front() {
                        break id;
                    }
                    if jobs.stop {
                        jobs.worker = false;
                        return;
                    }
                    jobs = self
                        .semantic
                        .jobs_changed
                        .wait(jobs)
                        .unwrap_or_else(PoisonError::into_inner);
                };
                // Under the jobs lock, which `cancel_all` takes after setting its flag.
                let cancel = self.cancel_token();
                jobs.running = Some((id.clone(), Arc::clone(&cancel)));
                (id, cancel)
            };
            let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                self.run_embedding(&id, &cancel);
            }));
            if let Err(panic) = run {
                log::error!(
                    "panic while preparing {id} for AI search: {}",
                    super::panic_message(panic.as_ref())
                );
                let (done, total) = self
                    .with_entry(&id, |e| e.info.semantic.as_ref().map(|s| (s.done, s.total)))
                    .flatten()
                    .unwrap_or_default();
                self.end_failed(&id, done, total, 0, StatusReason::Internal);
            }
            let mut jobs = self.semantic.lock_jobs();
            jobs.running = None;
            jobs.settle();
            self.semantic.jobs_changed.notify_all();
        }
    }

    /// Stops the embedding worker and joins its thread, so that it no longer holds a clone of
    /// the state (and through it every index handle). Call it once idle: the worker ends the
    /// jobs still queued first. A later job starts a new worker.
    pub(super) fn stop_embedding_worker(&self) {
        let handle = {
            let mut jobs = self.semantic.lock_jobs();
            jobs.stop = true;
            self.semantic.jobs_changed.notify_all();
            jobs.handle.take()
        };
        if let Some(handle) = handle
            && handle.thread().id() != std::thread::current().id()
            && handle.join().is_err()
        {
            log::error!("the embedding worker ended with a panic");
        }
        let mut jobs = self.semantic.lock_jobs();
        jobs.stop = false;
        if jobs.handle.is_none() {
            jobs.worker = false;
        }
    }

    /// One embedding job.
    fn run_embedding(&self, mailbox_id: &str, cancel: &AtomicBool) {
        #[cfg(test)]
        if self.semantic.panic_next_job.swap(false, Ordering::SeqCst) {
            panic!("injected panic in the embedding job of {mailbox_id}");
        }
        if !self.semantic.host.is_installed() {
            return;
        }
        // Indexing first: wait while the indexing queue is full.
        self.indexing_queue.wait_for_room(cancel);
        if cancel.load(Ordering::SeqCst) {
            self.end_cancelled(mailbox_id);
            return;
        }
        let lock = self.job_lock(mailbox_id);
        let _guard = match lock.try_lock() {
            Ok(guard) => guard,
            Err(TryLockError::Poisoned(p)) => p.into_inner(),
            // Being indexed: the end of the indexing queues the job again.
            Err(TryLockError::WouldBlock) => return,
        };
        let Ok(index) = self.get_index(mailbox_id) else {
            return;
        };
        let total = index.stats().map_or(0, |s| s.num_docs);
        let model = match self.semantic.host.get() {
            Ok(model) => model,
            Err(e) => {
                self.model_unusable(&e);
                self.end_failed(mailbox_id, 0, total, 0, StatusReason::Internal);
                return;
            }
        };
        let Some(pool) = self.semantic.pool() else {
            self.end_failed(mailbox_id, 0, total, 0, StatusReason::Internal);
            return;
        };
        self.set_semantic(
            mailbox_id,
            Some(SemanticInfo {
                state: SemanticState::Running,
                done: 0,
                total,
                failed: 0,
                reason: None,
            }),
            true,
        );
        self.emit_embedding(mailbox_id, EmbeddingPhase::Embedding, 0, total);
        let store = store_path(&self.index_dir(mailbox_id));
        let mut last = Instant::now();
        let result = crate::model::job::embed_mailbox(
            &index,
            &store,
            &model,
            pool,
            cancel,
            &mut |done, total| {
                if last.elapsed() >= EMBEDDING_EVENT_INTERVAL {
                    last = Instant::now();
                    self.set_semantic_progress(mailbox_id, done, total);
                    self.emit_embedding(mailbox_id, EmbeddingPhase::Embedding, done, total);
                }
            },
        );
        drop(model);
        self.semantic.host.touch();
        match result {
            Ok(outcome) => {
                let state = if outcome.complete() {
                    SemanticState::Ready
                } else {
                    SemanticState::Partial
                };
                self.set_semantic(
                    mailbox_id,
                    Some(SemanticInfo {
                        state,
                        done: outcome.done,
                        total: outcome.total,
                        failed: outcome.failed,
                        reason: None,
                    }),
                    true,
                );
                self.emit_embedding(
                    mailbox_id,
                    EmbeddingPhase::Done,
                    outcome.done,
                    outcome.total,
                );
            }
            Err(AppError::Cancelled) => self.end_cancelled(mailbox_id),
            Err(e) => {
                log::warn!("embedding of {mailbox_id} stopped: {e}");
                let reason = if is_disk_full(&e) {
                    StatusReason::NotEnoughDiskSpace
                } else {
                    StatusReason::Internal
                };
                let done = crate::model::store::read_header(&store).map_or(0, |h| h.done);
                self.end_failed(mailbox_id, done, total, 0, reason);
            }
        }
    }

    /// The installed model could not be loaded (`model_unreadable`: its files fail the checks):
    /// the install state becomes `failed` with that error and a `model-status` event goes out, so
    /// that the app searches by keywords and Settings offers "Download again". Nothing while an
    /// install runs (it replaces the files).
    fn model_unusable(&self, e: &AppError) {
        log::warn!("meaning search model unavailable: {e}");
        {
            let mut slot = self.semantic.lock_install();
            if slot.running.is_some() {
                return;
            }
            slot.state = Some(ModelState::Failed);
            slot.error = Some(ErrorInfo::from(e));
        }
        self.update_model_settings(|m| m.status = ModelInstallStatus::Failed);
        self.emit_model_status();
    }

    fn end_cancelled(&self, mailbox_id: &str) {
        let current = self
            .with_entry(mailbox_id, |e| e.info.semantic.clone())
            .flatten();
        let Some(mut info) = current else { return };
        if !self.semantic.host.is_installed() {
            return;
        }
        info.state = SemanticState::Cancelled;
        let (done, total) = (info.done, info.total);
        self.set_semantic(mailbox_id, Some(info), true);
        self.emit_embedding(mailbox_id, EmbeddingPhase::Cancelled, done, total);
    }

    fn end_failed(
        &self,
        mailbox_id: &str,
        done: u64,
        total: u64,
        failed: u64,
        reason: StatusReason,
    ) {
        self.set_semantic(
            mailbox_id,
            Some(SemanticInfo {
                state: SemanticState::Failed,
                done,
                total,
                failed,
                reason: Some(reason),
            }),
            true,
        );
        self.emit_embedding(mailbox_id, EmbeddingPhase::Failed, done, total);
    }

    /// Sets `MailboxInfo.semantic` (and emits `mailbox-updated` when `emit`).
    fn set_semantic(&self, mailbox_id: &str, info: Option<SemanticInfo>, emit: bool) {
        let updated: Option<MailboxInfo> = {
            let mut map = self.lock_map();
            map.get_mut(mailbox_id).and_then(|entry| {
                if entry.info.semantic == info {
                    return None;
                }
                entry.info.semantic = info;
                Some(entry.info.clone())
            })
        };
        if emit
            && let Some(info) = updated
            && let Some(emitter) = self.status_emitter.get()
        {
            emitter.emit_mailbox(&info);
        }
    }

    fn set_semantic_progress(&self, mailbox_id: &str, done: u64, total: u64) {
        let mut map = self.lock_map();
        if let Some(info) = map
            .get_mut(mailbox_id)
            .and_then(|e| e.info.semantic.as_mut())
        {
            info.done = done;
            info.total = total;
        }
    }

    /// Cancels the embedding job of a mailbox (running or queued), without waiting.
    pub(super) fn cancel_embedding_job(&self, mailbox_id: &str) -> bool {
        let mut jobs = self.semantic.lock_jobs();
        let queued = jobs.queue.len();
        jobs.queue.retain(|id| id != mailbox_id);
        let mut found = jobs.queue.len() != queued;
        if let Some((id, cancel)) = &jobs.running
            && id == mailbox_id
        {
            cancel.store(true, Ordering::SeqCst);
            found = true;
        }
        jobs.settle();
        drop(jobs);
        self.indexing_queue.wake();
        found
    }

    /// `cancel_embedding` command: stops the job of the mailbox (idempotent); the mailbox keeps
    /// the vectors written so far.
    pub fn cancel_embedding(&self, mailbox_id: &str) -> Result<()> {
        if self.with_entry(mailbox_id, |_| ()).is_none() {
            return Err(AppError::MailboxNotFound(mailbox_id.to_string()));
        }
        let was_queued = {
            let jobs = self.semantic.lock_jobs();
            jobs.queue.iter().any(|id| id == mailbox_id)
        };
        self.cancel_embedding_job(mailbox_id);
        if was_queued {
            self.end_cancelled(mailbox_id);
        }
        Ok(())
    }

    /// Cancels every embedding job and waits for the running one to stop (it stops at the end
    /// of its batch).
    pub(super) fn cancel_all_embedding(&self) {
        self.stop_embedding_jobs();
        let mut jobs = self.semantic.lock_jobs();
        while jobs.running.is_some() {
            jobs = self
                .semantic
                .jobs_changed
                .wait(jobs)
                .unwrap_or_else(PoisonError::into_inner);
        }
        jobs.settle();
    }

    /// Empties the embedding queue and signals the running job, without waiting for it (it
    /// stops at the end of its batch; the activity guard goes with it).
    pub(super) fn stop_embedding_jobs(&self) {
        let mut jobs = self.semantic.lock_jobs();
        jobs.queue.clear();
        if let Some((_, cancel)) = &jobs.running {
            cancel.store(true, Ordering::SeqCst);
        }
        jobs.settle();
        drop(jobs);
        self.indexing_queue.wake();
    }

    /// The model of the search by meaning is installed (`semantic` and `hybrid` searches work).
    #[cfg(feature = "gui")]
    pub(crate) fn meaning_ready(&self) -> bool {
        self.semantic.host.is_installed()
    }

    /// Search in a mode (`search` command): `keyword` is [`AppState::search`]; `semantic` and
    /// `hybrid` need the model (`model_not_installed`), fall back to keywords with the warning
    /// `semantic_query_empty` when the query has no free text, and move the mailbox to the
    /// front of the embedding queue.
    pub fn search_mode(
        &self,
        mailbox_id: &str,
        query: &str,
        offset: usize,
        limit: usize,
        sort: Option<SortOrder>,
        mode: Option<SearchMode>,
    ) -> Result<SearchResponse> {
        let mode = mode.unwrap_or_default();
        if mode == SearchMode::Keyword {
            return self.search(mailbox_id, query, offset, limit, sort);
        }
        if !self.semantic.host.is_installed() {
            return Err(crate::model::not_installed());
        }
        let index = self.get_index(mailbox_id)?;
        {
            let jobs = self.semantic.lock_jobs();
            let queued = jobs.queue.iter().any(|id| id == mailbox_id);
            drop(jobs);
            if queued {
                self.enqueue(mailbox_id, true);
            }
        }
        let mut parsed = crate::query::parse(query);
        let warnings = self.resolve_annotation_nodes(mailbox_id, &index, &mut parsed.root)?;
        let opts = SearchOptions {
            offset,
            limit: limit.min(crate::index::MAX_SEARCH_LIMIT),
            sort: sort.unwrap_or_default(),
            with_snippets: true,
        };
        let meaning =
            crate::model::query_meaning(&self.semantic.host, &parsed).inspect_err(|e| {
                if e.code() == Some(ErrorCode::ModelUnreadable) {
                    self.model_unusable(e);
                }
            })?;
        let mut response = match meaning {
            crate::model::Meaning::Vector(vector) => {
                let store = store_path(&self.index_dir(mailbox_id));
                index.search_meaning(
                    &parsed,
                    &opts,
                    mode,
                    &SemanticQuery {
                        vector: &vector,
                        store: &store,
                    },
                )?
            }
            crate::model::Meaning::Empty => {
                let mut response = index.search(&parsed, &opts)?;
                crate::query::push_warning(
                    &mut response.warnings,
                    crate::index::semantic::query_empty_warning(),
                );
                response
            }
        };
        for warning in warnings {
            crate::query::push_warning(&mut response.warnings, warning);
        }
        self.decorate(mailbox_id, &index, response.items.iter_mut());
        Ok(response)
    }

    /// Similar messages through the vectors when the model is installed and the message has
    /// one; the v0.8 list otherwise.
    pub(super) fn similar_items(
        &self,
        index: &crate::index::MailboxIndex,
        mailbox_id: &str,
        id: u64,
        limit: usize,
    ) -> Result<Vec<crate::index::MessageSummary>> {
        if self.semantic.host.is_installed() {
            let store = store_path(&self.index_dir(mailbox_id));
            if store.is_file() {
                return index.similar_meaning(id, limit, &store, self.semantic.catalog().spec.dim);
            }
        }
        index.similar(id, limit)
    }
}

/// Status of the model read from the data folder only (command line `--model-status`, which
/// takes no lock): `installed` when the model files are present, `failed` when the settings say
/// installed but the files are gone or incomplete, `not_installed` otherwise. Never reports a
/// download running in another process; creates and writes nothing.
pub fn model_status_readonly(data_dir: &Path) -> ModelStatus {
    model_status_readonly_with(data_dir, &Catalog::potion())
}

/// [`model_status_readonly`] against `catalog` (tests: the fake model).
pub(crate) fn model_status_readonly_with(data_dir: &Path, catalog: &Catalog) -> ModelStatus {
    let settings = crate::settings::load(data_dir).model;
    let dir = model_dir(data_dir);
    let installed = read_installed(&dir, catalog).map(|m| (dir, m.installed_at));
    let mut status = base_status(&settings, catalog, false);
    apply_disk(&mut status, installed, settings.status);
    status
}

/// `not_installed` status with the stored preferences.
fn base_status(
    settings: &ModelSettings,
    catalog: &Catalog,
    fallback_available: bool,
) -> ModelStatus {
    ModelStatus {
        state: ModelState::NotInstalled,
        model_id: crate::model::MODEL_ID,
        download_bytes: catalog.download_bytes(false),
        bytes_done: 0,
        installed_at: None,
        error: None,
        fallback_available,
        prompt: settings.prompt,
        snoozed_until: settings.snoozed_until,
        model_dir: None,
    }
}

/// Status when no install runs and none failed in this process: the installed model (folder and
/// install date), or `failed` when it was installed once and is now missing or damaged.
fn apply_disk(
    status: &mut ModelStatus,
    installed: Option<(std::path::PathBuf, i64)>,
    recorded: ModelInstallStatus,
) {
    if let Some((dir, installed_at)) = installed {
        status.state = ModelState::Installed;
        status.installed_at = Some(installed_at);
        status.bytes_done = status.download_bytes;
        status.model_dir = Some(dir.to_string_lossy().into_owned());
    } else if recorded == ModelInstallStatus::Installed {
        // Installed once, now missing or damaged: "Download again".
        status.state = ModelState::Failed;
        status.error = Some(ErrorInfo::from(&crate::model::unreadable()));
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::collections::HashMap;
    use std::path::PathBuf;

    use super::*;
    use crate::model::manifest::{PinnedFile, TABLE_FILE, TOKENIZER_FILE, hex};
    use crate::model::test_support::{fake_spec, fixtures};
    use crate::net::{FetchError, Fetched};
    use crate::state::{Emitter, IndexingProgress};

    /// In-memory server of the fake model files.
    pub(crate) struct Server(HashMap<String, Vec<u8>>);

    impl Fetcher for Server {
        fn get(
            &self,
            url: &str,
            from: u64,
            _cancel: &AtomicBool,
        ) -> std::result::Result<Fetched, FetchError> {
            let data = self.0.get(url).ok_or(FetchError::Gone(404))?;
            let start = usize::try_from(from).unwrap_or(0).min(data.len());
            Ok(Fetched {
                partial: from > 0,
                body: Box::new(std::io::Cursor::new(data[start..].to_vec())),
            })
        }
    }

    #[derive(Debug, Clone)]
    pub(crate) enum Event {
        Mailbox(Box<MailboxInfo>),
        Model(ModelState),
        Embedding(EmbeddingProgress),
    }

    #[derive(Default)]
    pub(crate) struct Events {
        pub(crate) list: Mutex<Vec<Event>>,
        changed: Condvar,
    }

    impl Events {
        pub(crate) fn push(&self, e: Event) {
            self.list.lock().expect("lock").push(e);
            self.changed.notify_all();
        }

        /// Waits (without polling) for an event satisfying `pred`. The timeout is a safety net
        /// against a hang, generous enough for a loaded CI runner.
        pub(crate) fn wait(&self, what: &str, pred: impl Fn(&Event) -> bool) -> Event {
            let guard = self.list.lock().expect("lock");
            let (guard, timeout) = self
                .changed
                .wait_timeout_while(guard, Duration::from_secs(180), |list| {
                    !list.iter().any(&pred)
                })
                .expect("wait");
            assert!(
                !timeout.timed_out(),
                "{what} not received after 180 s: {guard:?}"
            );
            guard.iter().find(|e| pred(e)).cloned().expect("event")
        }

        pub(crate) fn semantic_of(&self, id: &str, state: SemanticState) -> SemanticInfo {
            match self.wait(&format!("{id} {state:?}"), |e| {
                matches!(e, Event::Mailbox(m) if m.id == id
                    && m.semantic.as_ref().is_some_and(|s| s.state == state))
            }) {
                Event::Mailbox(m) => m.semantic.clone().expect("semantic"),
                _ => unreachable!(),
            }
        }
    }

    impl Emitter for Events {
        fn emit_progress(&self, _progress: &IndexingProgress) {}
        fn emit_mailbox(&self, mailbox: &MailboxInfo) {
            self.push(Event::Mailbox(Box::new(mailbox.clone())));
        }
    }

    impl SemanticEmitter for Events {
        fn emit_model_status(&self, status: &ModelStatus) {
            self.push(Event::Model(status.state));
        }
        fn emit_embedding(&self, progress: &EmbeddingProgress) {
            self.push(Event::Embedding(progress.clone()));
        }
    }

    pub(crate) struct Env {
        pub(crate) _tmp: tempfile::TempDir,
        pub(crate) data: PathBuf,
        pub(crate) work: PathBuf,
        pub(crate) state: AppState,
        pub(crate) events: Arc<Events>,
    }

    fn sha(bytes: &[u8]) -> String {
        use sha2::Digest;
        hex(&sha2::Sha256::digest(bytes))
    }

    /// Host of the fake model under `data` and an in-memory server of its files.
    pub(crate) fn fake_semantic(data: &Path) -> (Arc<ModelHost>, Arc<dyn Fetcher>) {
        let table = std::fs::read(fixtures().join("fake/model.safetensors")).expect("table");
        let tokenizer = std::fs::read(fixtures().join("fake/tokenizer.json")).expect("tok");
        let mut catalog = Catalog::potion();
        catalog.spec = fake_spec();
        catalog.table = PinnedFile {
            name: TABLE_FILE.into(),
            url: "https://huggingface.co/fake/model".into(),
            size: table.len() as u64,
            sha256: sha(&table),
        };
        catalog.tokenizer = PinnedFile {
            name: TOKENIZER_FILE.into(),
            url: "https://huggingface.co/fake/tokenizer".into(),
            size: tokenizer.len() as u64,
            sha256: sha(&tokenizer),
        };
        let server = Server(HashMap::from([
            (catalog.table.url.clone(), table),
            (catalog.tokenizer.url.clone(), tokenizer),
        ]));
        let host = ModelHost::with(data, catalog, Duration::from_secs(300));
        (host, Arc::new(server))
    }

    pub(crate) fn env() -> Env {
        let tmp = tempfile::tempdir().expect("tempdir");
        let data = tmp.path().join("data");
        let work = tmp.path().join("work");
        std::fs::create_dir_all(&work).expect("mkdir");
        let (host, server) = fake_semantic(&data);
        let state = AppState::new(data.clone())
            .with_temp_dir(tmp.path().join("tmp"))
            .with_semantic(host, server);
        let events = Arc::new(Events::default());
        state.set_status_emitter(events.clone());
        state.set_semantic_emitter(events.clone());
        Env {
            _tmp: tmp,
            data,
            work,
            state,
            events,
        }
    }

    pub(crate) fn open(env: &Env, name: &str) -> MailboxInfo {
        let dest = env.work.join(name);
        std::fs::copy(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures")
                .join(name),
            &dest,
        )
        .expect("copy");
        let info = env
            .state
            .open_mailbox(&dest, env.events.clone())
            .expect("open");
        match env.events.wait("ready", |e| {
            matches!(e, Event::Mailbox(m) if m.id == info.id && m.status == MailboxStatus::Ready)
        }) {
            Event::Mailbox(m) => *m,
            _ => unreachable!(),
        }
    }

    pub(crate) fn install(env: &Env) {
        let status = env.state.install_model(false).expect("install");
        assert!(matches!(
            status.state,
            ModelState::Downloading | ModelState::Verifying | ModelState::Installed
        ));
        env.events.wait("installed", |e| {
            matches!(e, Event::Model(ModelState::Installed))
        });
        assert_eq!(env.state.model_status().state, ModelState::Installed);
    }

    #[test]
    fn without_the_model_meaning_modes_are_refused_and_nothing_changes() {
        let env = env();
        let info = open(&env, "gmail-takeout-sample.mbox");
        assert!(info.semantic.is_none());
        let status = env.state.model_status();
        assert_eq!(status.state, ModelState::NotInstalled);
        assert_eq!(
            status.download_bytes,
            env.state.semantic.catalog().download_bytes(false)
        );
        assert_eq!(status.model_id, crate::model::MODEL_ID);
        for mode in [SearchMode::Semantic, SearchMode::Hybrid] {
            let err = env
                .state
                .search_mode(&info.id, "invoice", 0, 10, None, Some(mode))
                .expect_err("not installed");
            assert_eq!(err.code(), Some(ErrorCode::ModelNotInstalled));
        }
        let keyword = env
            .state
            .search_mode(&info.id, "rust", 0, 10, None, None)
            .expect("keyword");
        let plain = env
            .state
            .search(&info.id, "rust", 0, 10, None)
            .expect("plain");
        assert_eq!(
            keyword.items.iter().map(|i| i.id).collect::<Vec<_>>(),
            plain.items.iter().map(|i| i.id).collect::<Vec<_>>()
        );
        assert!(!crate::model::manifest::models_dir(&env.data).exists());
    }

    #[test]
    fn install_prepares_the_mailboxes_and_enables_meaning_search() {
        let env = env();
        let info = open(&env, "gmail-takeout-sample.mbox");
        install(&env);
        let ready = env.events.semantic_of(&info.id, SemanticState::Ready);
        assert_eq!(
            (ready.done, ready.total),
            (info.message_count, info.message_count)
        );
        assert!(store_path(&env.state.index_dir(&info.id)).is_file());
        // The Done progress event is emitted after the Ready mailbox event: wait for it.
        env.events.wait("embedding done", |e| {
            matches!(e, Event::Embedding(p) if p.mailbox_id == info.id && p.phase == EmbeddingPhase::Done)
        });
        let hybrid = env
            .state
            .search_mode(&info.id, "release", 0, 50, None, Some(SearchMode::Hybrid))
            .expect("hybrid");
        assert!(!hybrid.items.is_empty());
        assert!(hybrid.warnings.is_empty(), "{:?}", hybrid.warnings);
        // Operators only: keywords with a warning.
        let only = env
            .state
            .search_mode(
                &info.id,
                "has:attachment",
                0,
                50,
                None,
                Some(SearchMode::Semantic),
            )
            .expect("operators");
        assert_eq!(
            only.warnings,
            vec![crate::index::semantic::query_empty_warning()]
        );
        let status = env.state.model_status();
        assert!(status.model_dir.is_some() && status.installed_at.is_some());
        assert_eq!(
            env.state.settings().model.status,
            ModelInstallStatus::Installed
        );

        // Similar messages through the vectors still answer.
        env.state.similar(&info.id, 0, 5).expect("similar");
        // A second scheduling finds the store complete from its header: no new job.
        env.events.list.lock().expect("lock").clear();
        env.state.semantic_after_ready(&info.id);
        assert!(
            !env.events
                .list
                .lock()
                .expect("lock")
                .iter()
                .any(|e| matches!(
                    e,
                    Event::Embedding(p) if p.phase == EmbeddingPhase::Queued
                ))
        );
    }

    #[test]
    fn uninstall_removes_the_model_and_every_vector_file() {
        let env = env();
        let info = open(&env, "gmail-takeout-sample.mbox");
        install(&env);
        env.events.semantic_of(&info.id, SemanticState::Ready);
        let status = env.state.uninstall_model().expect("uninstall");
        assert_eq!(status.state, ModelState::NotInstalled);
        assert!(!crate::model::manifest::models_dir(&env.data).exists());
        assert!(!store_path(&env.state.index_dir(&info.id)).exists());
        let listed = env.state.list();
        assert!(listed.iter().all(|m| m.semantic.is_none()));
        assert_eq!(
            env.state.settings().model.status,
            ModelInstallStatus::NotInstalled
        );
        let err = env
            .state
            .search_mode(&info.id, "invoice", 0, 10, None, Some(SearchMode::Hybrid))
            .expect_err("gone");
        assert_eq!(err.code(), Some(ErrorCode::ModelNotInstalled));
    }

    #[test]
    fn the_prompt_preference_is_stored() {
        let env = env();
        let status = env
            .state
            .set_model_prompt(ModelPrompt::Never, Some(1_900_000_000))
            .expect("prompt");
        assert_eq!(status.prompt, ModelPrompt::Never);
        assert_eq!(status.snoozed_until, Some(1_900_000_000));
        let stored = crate::settings::load(&env.data);
        assert_eq!(stored.model.prompt, ModelPrompt::Never);
        // set_settings cannot change it.
        let mut incoming = env.state.settings();
        incoming.model.prompt = ModelPrompt::Ask;
        let after = env.state.set_settings(incoming).expect("settings");
        assert_eq!(after.model.prompt, ModelPrompt::Never);
    }

    #[test]
    fn a_reindex_keeps_the_vectors_and_remove_deletes_them() {
        let env = env();
        install(&env);
        let info = open(&env, "gmail-takeout-sample.mbox");
        env.events.semantic_of(&info.id, SemanticState::Ready);
        let store = store_path(&env.state.index_dir(&info.id));
        let records_before = std::fs::metadata(&store).expect("store").len();
        env.events.list.lock().expect("lock").clear();
        env.state
            .reindex(&info.id, env.events.clone())
            .expect("reindex");
        let ready = env.events.semantic_of(&info.id, SemanticState::Ready);
        assert_eq!(ready.done, info.message_count);
        // Unchanged texts: no record was added.
        assert_eq!(
            std::fs::metadata(&store).expect("store").len(),
            records_before
        );
        env.state.cancel_embedding(&info.id).expect("idempotent");
        env.state.remove(&info.id).expect("remove");
        assert!(!store.exists());
        assert!(env.state.cancel_embedding(&info.id).is_err());
    }

    #[test]
    fn an_install_while_another_runs_is_refused() {
        let env = env();
        // Holding the install slot simulates a running install.
        env.state.semantic.lock_install().running = Some(Arc::new(AtomicBool::new(false)));
        let err = env.state.install_model(false).expect_err("running");
        assert_eq!(err.code(), Some(ErrorCode::ModelInstallRunning));
        assert_eq!(env.state.model_status().state, ModelState::Downloading);
        let status = env.state.cancel_model_install();
        assert_eq!(status.state, ModelState::Downloading);
    }

    #[test]
    fn a_damaged_model_found_by_a_search_is_reported_as_failed() {
        let env = env();
        let info = open(&env, "gmail-takeout-sample.mbox");
        install(&env);
        env.events.semantic_of(&info.id, SemanticState::Ready);
        // As after a restart: nothing loaded, then one byte of the table changes on disk.
        env.state.semantic.host.forget();
        let table = crate::model::manifest::model_dir(&env.data).join(TABLE_FILE);
        let mut bytes = std::fs::read(&table).expect("read");
        bytes[0] ^= 1;
        std::fs::write(&table, bytes).expect("write");
        env.events.list.lock().expect("lock").clear();
        let err = env
            .state
            .search_mode(&info.id, "release", 0, 10, None, Some(SearchMode::Hybrid))
            .expect_err("unreadable");
        assert_eq!(err.code(), Some(ErrorCode::ModelUnreadable));
        env.events
            .wait("failed", |e| matches!(e, Event::Model(ModelState::Failed)));
        let status = env.state.model_status();
        assert_eq!(status.state, ModelState::Failed);
        assert_eq!(
            status.error.as_ref().and_then(|e| e.code),
            Some("model_unreadable")
        );
        assert_eq!(
            env.state.settings().model.status,
            ModelInstallStatus::Failed
        );
        // "Download again" repairs it.
        env.state.reinstall_model().expect("reinstall");
        env.events.wait("installed", |e| {
            matches!(e, Event::Model(ModelState::Installed))
        });
        env.state
            .search_mode(&info.id, "release", 0, 10, None, Some(SearchMode::Hybrid))
            .expect("hybrid");
    }

    #[test]
    fn uninstall_stops_the_startup_proposal_and_waits_for_a_running_install() {
        let env = env();
        install(&env);
        env.state
            .set_model_prompt(ModelPrompt::Ask, Some(1_900_000_000))
            .expect("prompt");
        env.state.semantic.lock_install().running = Some(Arc::new(AtomicBool::new(false)));
        let err = env.state.uninstall_model().expect_err("install running");
        assert_eq!(err.code(), Some(ErrorCode::ModelInstallRunning));
        assert!(crate::model::manifest::model_dir(&env.data).exists());
        env.state.semantic.lock_install().running = None;
        let status = env.state.uninstall_model().expect("uninstall");
        assert_eq!(status.prompt, ModelPrompt::Never);
        assert_eq!(status.snoozed_until, None);
        assert_eq!(
            crate::settings::load(&env.data).model.prompt,
            ModelPrompt::Never
        );
    }

    #[test]
    fn the_fallback_download_needs_a_gone_copy_first() {
        let env = env();
        let err = env.state.install_model(true).expect_err("no fallback");
        assert!(err.code().is_none(), "{err}");
        assert_eq!(env.state.model_status().state, ModelState::NotInstalled);
        assert!(!crate::model::manifest::models_dir(&env.data).exists());
    }

    #[test]
    fn a_finished_install_that_lost_its_slot_changes_nothing() {
        let env = env();
        // An install thread whose slot now belongs to a newer install.
        env.state.semantic.lock_install().owner = 7;
        env.state.run_install(3, false, &AtomicBool::new(true));
        assert_eq!(env.state.semantic.lock_install().owner, 7);
        assert_eq!(env.state.model_status().state, ModelState::NotInstalled);
        assert_eq!(
            env.state.settings().model.status,
            ModelInstallStatus::NotInstalled
        );
    }

    #[test]
    fn automatic_model_writes_never_replace_an_unreadable_settings_file() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let data = tmp.path().join("data");
        std::fs::create_dir_all(&data).expect("mkdir");
        let path = data.join(crate::settings::SETTINGS_FILE);
        std::fs::write(&path, b"{ truncated").expect("write");
        let state = AppState::load(data.clone());
        state.update_model_settings(|m| m.status = ModelInstallStatus::Installed);
        assert_eq!(std::fs::read(&path).expect("read"), b"{ truncated");
        assert_eq!(state.settings().model.status, ModelInstallStatus::Installed);
        // A user action saves the settings again.
        state
            .set_model_prompt(ModelPrompt::Never, None)
            .expect("prompt");
        let stored = crate::settings::load(&data);
        assert_eq!(stored.model.prompt, ModelPrompt::Never);
        assert_eq!(stored.model.status, ModelInstallStatus::Installed);
        state.update_model_settings(|m| m.status = ModelInstallStatus::Failed);
        assert_eq!(
            crate::settings::load(&data).model.status,
            ModelInstallStatus::Failed
        );
    }

    #[test]
    fn a_vanished_model_is_reported_as_failed() {
        let env = env();
        install(&env);
        std::fs::remove_dir_all(crate::model::manifest::model_dir(&env.data)).expect("rm");
        let status = env.state.model_status();
        assert_eq!(status.state, ModelState::Failed);
        assert_eq!(
            status.error.as_ref().and_then(|e| e.code),
            Some("model_unreadable")
        );
    }
}
