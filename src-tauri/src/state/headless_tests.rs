//! Tests of the engine hooks of the headless sessions (v0.10): `load_headless`, the activity
//! counter (`wait_idle`, `cancel_all`, `shutdown`), `check_source_now`, `queue_embedding`,
//! `set_auto_embedding` and `model_status_readonly`. Waits are event-driven (the activity
//! counter, channels); a deadline is only a safety net against a hang.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use super::semantic::tests::{env as model_env, fake_semantic, install};
use super::*;
use crate::model::store::store_path;
use crate::model::{ModelState, SemanticState};
use crate::settings::ModelInstallStatus;

/// Safety net of the waits (a loaded CI runner).
const PATIENCE: Duration = Duration::from_secs(180);

fn deadline() -> Option<Instant> {
    Some(Instant::now() + PATIENCE)
}

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

struct Env {
    _tmp: tempfile::TempDir,
    data: PathBuf,
    work: PathBuf,
    state: AppState,
}

fn env_with(probe: Option<FreeSpaceProbe>) -> Env {
    let tmp = tempfile::tempdir().expect("tempdir");
    let data = tmp.path().join("data");
    let work = tmp.path().join("work");
    std::fs::create_dir_all(&work).expect("mkdir");
    let mut state = AppState::new(data.clone()).with_temp_dir(tmp.path().join("tmp"));
    if let Some(probe) = probe {
        state = state.with_free_space(probe);
    }
    Env {
        _tmp: tmp,
        data,
        work: canonical_path(&work).expect("canonical"),
        state,
    }
}

fn env() -> Env {
    env_with(None)
}

fn copy(work: &Path, from: &Path) -> PathBuf {
    let dest = work.join(from.file_name().expect("name"));
    std::fs::copy(from, &dest).expect("copy");
    dest
}

fn noop() -> Arc<dyn Emitter> {
    Arc::new(NoopEmitter)
}

fn info(state: &AppState, id: &str) -> MailboxInfo {
    state
        .list()
        .into_iter()
        .find(|m| m.id == id)
        .expect("registered")
}

fn idle(state: &AppState) {
    assert!(state.wait_idle(deadline()), "still busy after {PATIENCE:?}");
}

/// Opens `path` and waits until every job it started is over.
fn open_idle(state: &AppState, path: &Path) -> MailboxInfo {
    let opened = state.open_mailbox(path, noop()).expect("open");
    idle(state);
    info(state, &opened.id)
}

const EXTRA_MESSAGE: &str = "From extra@example.com Mon Jan  1 00:00:00 2024\n\
From: extra@example.com\n\
Subject: Added later\n\
Message-ID: <added-later@example.com>\n\
\n\
A message appended after indexing.\n";

fn append_message(path: &Path) {
    use std::io::Write as _;
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .open(path)
        .expect("open");
    file.write_all(b"\n").expect("write");
    file.write_all(EXTRA_MESSAGE.as_bytes()).expect("write");
}

/// No `<id>.staging` folder and no staging import left for `id`.
fn assert_no_staging(env: &Env, id: &str) {
    assert!(!env.state.staging_dir(id).exists());
    assert!(!crate::import::staging_import_path(&env.data, id).exists());
}

// ------------------------------------------------------------------- activity

#[test]
fn wait_idle_is_immediate_without_activity_and_honours_its_deadline() {
    let env = env();
    assert!(env.state.wait_idle(None));
    assert!(env.state.wait_idle(Some(Instant::now())));
    let guard = env.state.activity.begin();
    assert!(!env.state.wait_idle(Some(Instant::now())));
    assert_eq!(env.state.activity.count(), 1);
    // A clone shares the counter.
    let clone = env.state.clone();
    let (tx, rx) = mpsc::channel();
    let waiter = std::thread::spawn(move || tx.send(clone.wait_idle(None)).expect("send"));
    drop(guard);
    assert_eq!(rx.recv_timeout(PATIENCE), Ok(true));
    waiter.join().expect("join");
    assert_eq!(env.state.activity.count(), 0);
}

#[test]
fn wait_idle_covers_an_indexing_job_until_it_ends() {
    let env = env();
    let path = copy(&env.work, &fixture("gmail-takeout-sample.mbox"));
    let id = AppState::mailbox_id_for(&path);
    // The job waits for the job lock held here: the state stays busy.
    let lock = env.state.job_lock(&id);
    let held = lock.lock().expect("lock");
    env.state.open_mailbox(&path, noop()).expect("open");
    assert!(!env.state.wait_idle(Some(Instant::now())));
    assert!(env.state.activity.count() >= 1);
    drop(held);
    idle(&env.state);
    let ready = info(&env.state, &id);
    assert_eq!(ready.status, MailboxStatus::Ready);
    assert!(ready.message_count > 0);
}

#[test]
fn shutdown_waits_for_the_running_jobs() {
    let env = env();
    let path = copy(&env.work, &fixture("gmail-takeout-sample.mbox"));
    let opened = env.state.open_mailbox(&path, noop()).expect("open");
    env.state.shutdown();
    assert_eq!(env.state.activity.count(), 0);
    assert_eq!(info(&env.state, &opened.id).status, MailboxStatus::Ready);
}

#[test]
fn an_interrupted_shutdown_cancels_and_waits() {
    let env = env();
    let path = copy(&env.work, &fixture("gmail-takeout-sample.mbox"));
    let id = AppState::mailbox_id_for(&path);
    let lock = env.state.job_lock(&id);
    let held = lock.lock().expect("lock");
    env.state.open_mailbox(&path, noop()).expect("open");
    let state = env.state.clone();
    let (tx, rx) = mpsc::channel();
    let stopper = std::thread::spawn(move || {
        state.shutdown_interrupted();
        tx.send(()).expect("send");
    });
    // The job is still blocked on the lock held here: the shutdown cannot be over.
    assert!(rx.try_recv().is_err());
    drop(held);
    rx.recv_timeout(PATIENCE).expect("shut down");
    stopper.join().expect("join");
    let after = info(&env.state, &id);
    assert_eq!(after.status, MailboxStatus::Error, "{after:?}");
    assert_eq!(after.status_reason, Some(StatusReason::Cancelled));
    assert_no_staging(&env, &id);
}

/// A probe that stops the second free space check made by an indexing thread (the first check
/// while the extraction writes) until the test releases it.
fn blocking_probe() -> (FreeSpaceProbe, mpsc::Receiver<()>, mpsc::Sender<()>) {
    let (reached_tx, reached_rx) = mpsc::channel::<()>();
    let (release_tx, release_rx) = mpsc::channel::<()>();
    let calls = Arc::new(AtomicU64::new(0));
    let release_rx = Arc::new(Mutex::new(release_rx));
    let reached_tx = Mutex::new(reached_tx);
    let probe: FreeSpaceProbe = Arc::new(move |_| {
        let indexer = std::thread::current()
            .name()
            .is_some_and(|n| n.starts_with("indexer-"));
        if indexer && calls.fetch_add(1, Ordering::SeqCst) == 1 {
            reached_tx.lock().expect("lock").send(()).expect("send");
            release_rx
                .lock()
                .expect("lock")
                .recv_timeout(PATIENCE)
                .expect("released");
        }
        Ok(u64::MAX / 4)
    });
    (probe, reached_rx, release_tx)
}

#[test]
fn cancel_all_during_an_extraction_leaves_no_staging_folder() {
    let (probe, reached, release) = blocking_probe();
    let env = env_with(Some(probe));
    let path = copy(&env.work, &fixture("archives/understated.mbox.gz"));
    let opened = env.state.open_mailbox(&path, noop()).expect("open");
    reached.recv_timeout(PATIENCE).expect("extraction started");
    assert!(crate::import::staging_import_path(&env.data, &opened.id).exists());
    env.state.cancel_all();
    release.send(()).expect("release");
    idle(&env.state);
    let after = info(&env.state, &opened.id);
    assert_eq!(after.status, MailboxStatus::Error, "{after:?}");
    assert_eq!(after.status_reason, Some(StatusReason::Cancelled));
    assert_no_staging(&env, &opened.id);
    assert!(!crate::import::import_path(&env.data, &opened.id).exists());
}

// ---------------------------------------------------------- check_source_now

#[test]
fn check_source_now_on_a_file_source() {
    let env = env();
    let path = copy(&env.work, &fixture("gmail-takeout-sample.mbox"));
    let ready = open_idle(&env.state, &path);
    assert_eq!(ready.status, MailboxStatus::Ready);

    // Unchanged.
    let check = env
        .state
        .check_source_now(&ready.id, noop())
        .expect("check");
    assert_eq!(check, SourceCheck::Unchanged);
    assert_eq!(env.state.activity.count(), 0);
    assert_eq!(info(&env.state, &ready.id).indexed_at, ready.indexed_at);

    // Changed: reindexed.
    append_message(&path);
    let check = env
        .state
        .check_source_now(&ready.id, noop())
        .expect("check");
    assert_eq!(check, SourceCheck::Reindexing);
    idle(&env.state);
    let after = info(&env.state, &ready.id);
    assert_eq!(after.status, MailboxStatus::Ready);
    assert_eq!(after.message_count, ready.message_count + 1);

    // Gone: missing, recorded in the registry.
    std::fs::remove_file(&path).expect("rm");
    let check = env
        .state
        .check_source_now(&ready.id, noop())
        .expect("check");
    assert_eq!(check, SourceCheck::Missing);
    let missing = info(&env.state, &ready.id);
    assert_eq!(missing.status, MailboxStatus::Missing);
    assert_eq!(missing.status_reason, Some(StatusReason::Missing));
    assert!(env.state.get_index(&ready.id).is_err());
    let restored = AppState::load(env.data.clone());
    assert_eq!(info(&restored, &ready.id).status, MailboxStatus::Missing);

    // Back again: rebuilt.
    std::fs::copy(fixture("gmail-takeout-sample.mbox"), &path).expect("copy");
    let check = env
        .state
        .check_source_now(&ready.id, noop())
        .expect("check");
    assert_eq!(check, SourceCheck::Reindexing);
    idle(&env.state);
    assert_eq!(info(&env.state, &ready.id).status, MailboxStatus::Ready);

    let err = env
        .state
        .check_source_now("0123456789abcdef", noop())
        .expect_err("unknown");
    assert!(matches!(err, AppError::MailboxNotFound(_)), "{err:?}");
}

#[test]
fn check_source_now_rebuilds_a_stale_mailbox() {
    let env = env();
    let path = copy(&env.work, &fixture("gmail-takeout-sample.mbox"));
    let ready = open_idle(&env.state, &path);
    append_message(&path);
    // Restored after the change: `stale`, with the current signature recorded.
    let restored = AppState::load(env.data.clone());
    assert_eq!(info(&restored, &ready.id).status, MailboxStatus::Stale);
    let check = restored.check_source_now(&ready.id, noop()).expect("check");
    assert_eq!(check, SourceCheck::Reindexing);
    idle(&restored);
    let after = info(&restored, &ready.id);
    assert_eq!(after.status, MailboxStatus::Ready);
    assert_eq!(after.message_count, ready.message_count + 1);
}

#[test]
fn check_source_now_on_a_folder_source() {
    let env = env();
    let folder = env.work.join("letters");
    std::fs::create_dir_all(&folder).expect("mkdir");
    copy(&folder, &fixture("eml/simple.eml"));
    let ready = open_idle(&env.state, &folder);
    assert_eq!(ready.status, MailboxStatus::Ready, "{ready:?}");
    assert_eq!(ready.message_count, 1);

    let check = env
        .state
        .check_source_now(&ready.id, noop())
        .expect("check");
    assert_eq!(check, SourceCheck::Unchanged);
    assert_eq!(env.state.activity.count(), 0);

    copy(&folder, &fixture("eml/crlf-bom.eml"));
    let check = env
        .state
        .check_source_now(&ready.id, noop())
        .expect("check");
    assert_eq!(check, SourceCheck::Reindexing);
    idle(&env.state);
    let after = info(&env.state, &ready.id);
    assert_eq!(after.status, MailboxStatus::Ready);
    assert_eq!(after.message_count, 2);

    std::fs::remove_dir_all(&folder).expect("rm");
    let check = env
        .state
        .check_source_now(&ready.id, noop())
        .expect("check");
    assert_eq!(check, SourceCheck::Missing);
    assert_eq!(info(&env.state, &ready.id).status, MailboxStatus::Missing);
}

/// The synchronous check is registered like a background one: `cancel_all` reaches it, and a
/// background check started meanwhile is skipped.
#[test]
fn a_synchronous_check_is_registered_and_released() {
    let env = env();
    let folder = env.work.join("letters");
    std::fs::create_dir_all(&folder).expect("mkdir");
    copy(&folder, &fixture("eml/simple.eml"));
    let ready = open_idle(&env.state, &folder);
    let cancel = env.state.begin_superseding_check(&ready.id);
    assert!(env.state.begin_source_check(&ready.id, true).is_none());
    env.state.cancel_all();
    assert!(cancel.load(Ordering::SeqCst));
    env.state.end_source_check(&ready.id, &cancel);
    assert!(env.state.begin_source_check(&ready.id, true).is_some());
}

/// Opening a folder again on purpose supersedes a background check still walking it (one is
/// started by every new search): the folder is imported again at once instead of being skipped
/// in silence. The race showed in CI on a loaded runner, where the check thread spawned by a
/// search was still running when the test opened the Maildir again.
#[test]
fn opening_a_folder_again_supersedes_a_running_background_check() {
    let env = env();
    let folder = env.work.join("letters");
    std::fs::create_dir_all(&folder).expect("mkdir");
    copy(&folder, &fixture("eml/simple.eml"));
    let ready = open_idle(&env.state, &folder);
    assert_eq!(ready.message_count, 1);
    // A background check registered as running (as the thread of a search-triggered check is
    // while it walks the folder).
    let background = env
        .state
        .begin_source_check(&ready.id, false)
        .expect("background check");
    copy(&folder, &fixture("eml/crlf-bom.eml"));
    env.state.open_mailbox(&folder, noop()).expect("open again");
    assert!(
        background.load(Ordering::SeqCst),
        "the background check is cancelled by the opening on purpose"
    );
    idle(&env.state);
    let after = info(&env.state, &ready.id);
    assert_eq!(after.status, MailboxStatus::Ready, "{after:?}");
    assert_eq!(after.message_count, 2);
}

// ---------------------------------------------------------------- embeddings

#[test]
fn queue_embedding_without_a_model_is_model_not_installed() {
    let env = env();
    let path = copy(&env.work, &fixture("gmail-takeout-sample.mbox"));
    let ready = open_idle(&env.state, &path);
    let err = env.state.queue_embedding(&ready.id).expect_err("no model");
    assert_eq!(err.code(), Some(ErrorCode::ModelNotInstalled));
    let err = env.state.queue_missing_embeddings().expect_err("no model");
    assert_eq!(err.code(), Some(ErrorCode::ModelNotInstalled));
    assert_eq!(env.state.activity.count(), 0);
}

#[test]
fn wait_idle_covers_the_embedding_that_follows_an_indexing() {
    let env = model_env();
    install(&env);
    idle(&env.state);
    let path = copy(&env.work, &fixture("gmail-takeout-sample.mbox"));
    let opened = env.state.open_mailbox(&path, noop()).expect("open");
    idle(&env.state);
    let after = info(&env.state, &opened.id);
    assert_eq!(after.status, MailboxStatus::Ready);
    let semantic = after.semantic.expect("semantic");
    assert_eq!(semantic.state, SemanticState::Ready, "{semantic:?}");
    assert_eq!(semantic.done, after.message_count);
    assert!(store_path(&env.state.index_dir(&opened.id)).is_file());
}

#[test]
fn without_auto_embedding_nothing_is_prepared_until_asked() {
    let env = model_env();
    env.state.set_auto_embedding(false);
    let first = copy(&env.work, &fixture("gmail-takeout-sample.mbox"));
    let first = open_idle(&env.state, &first);
    // The install does not queue the ready mailboxes.
    install(&env);
    idle(&env.state);
    // Indexing does not queue its mailbox either.
    let second = copy(&env.work, &fixture("gmail-labels.mbox"));
    let second = open_idle(&env.state, &second);
    for id in [&first.id, &second.id] {
        assert!(!store_path(&env.state.index_dir(id)).exists());
        assert!(info(&env.state, id).semantic.is_none());
    }
    // One mailbox on request.
    env.state.queue_embedding(&first.id).expect("queue");
    idle(&env.state);
    let one = info(&env.state, &first.id).semantic.expect("semantic");
    assert_eq!(one.state, SemanticState::Ready);
    assert!(info(&env.state, &second.id).semantic.is_none());
    // Every mailbox still missing its vectors.
    env.state.queue_missing_embeddings().expect("queue");
    idle(&env.state);
    let two = info(&env.state, &second.id).semantic.expect("semantic");
    assert_eq!(two.state, SemanticState::Ready);
    // Unknown and not ready mailboxes are refused.
    let err = env
        .state
        .queue_embedding("0123456789abcdef")
        .expect_err("unknown");
    assert!(matches!(err, AppError::MailboxNotFound(_)), "{err:?}");
}

#[test]
fn load_headless_reconciles_the_model_and_queues_no_embedding() {
    let env = model_env();
    env.state.set_auto_embedding(false);
    install(&env);
    let path = copy(&env.work, &fixture("gmail-takeout-sample.mbox"));
    let ready = open_idle(&env.state, &path);
    assert!(!store_path(&env.state.index_dir(&ready.id)).exists());
    // An install interrupted by the end of a process: the settings say `installing`.
    {
        let mut settings = crate::settings::load(&env.data);
        settings.model.status = ModelInstallStatus::Installing;
        crate::settings::save(&env.data, &settings).expect("save");
    }

    let (host, server) = fake_semantic(&env.data);
    let headless = AppState::new(env.data.clone())
        .with_semantic(host, server)
        .restored(true);
    // Reconciled with the disk: the model is there.
    assert_eq!(
        headless.settings().model.status,
        ModelInstallStatus::Installed
    );
    assert_eq!(headless.model_status().state, ModelState::Installed);
    // Nothing queued: the embedding queue holds an activity guard while it is not empty.
    assert_eq!(headless.activity.count(), 0);
    assert!(info(&headless, &ready.id).semantic.is_none());
    assert!(headless.wait_idle(Some(Instant::now())));

    // The app startup queues it.
    let (host, server) = fake_semantic(&env.data);
    let app = AppState::new(env.data.clone())
        .with_semantic(host, server)
        .restored(false);
    idle(&app);
    assert!(store_path(&app.index_dir(&ready.id)).is_file());
}

// ------------------------------------------------------- model_status_readonly

#[test]
fn model_status_readonly_reads_the_disk_and_writes_nothing() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let absent = tmp.path().join("absent");
    let status = semantic::model_status_readonly(&absent);
    assert_eq!(status.state, ModelState::NotInstalled);
    assert!(!absent.exists());

    let env = model_env();
    let catalog = env.state.model_host().catalog().clone();
    assert_eq!(
        semantic::model_status_readonly_with(&env.data, &catalog).state,
        ModelState::NotInstalled
    );
    install(&env);
    let installed = semantic::model_status_readonly_with(&env.data, &catalog);
    assert_eq!(installed.state, ModelState::Installed);
    assert!(installed.installed_at.is_some() && installed.model_dir.is_some());
    // The real catalog does not recognise the fake model.
    assert_ne!(
        semantic::model_status_readonly(&env.data).state,
        ModelState::Installed
    );

    std::fs::remove_dir_all(crate::model::manifest::model_dir(&env.data)).expect("rm");
    let settings_before = std::fs::read(env.data.join(crate::settings::SETTINGS_FILE)).ok();
    let failed = semantic::model_status_readonly_with(&env.data, &catalog);
    assert_eq!(failed.state, ModelState::Failed);
    assert_eq!(
        failed.error.as_ref().and_then(|e| e.code),
        Some("model_unreadable")
    );
    assert_eq!(
        std::fs::read(env.data.join(crate::settings::SETTINGS_FILE)).ok(),
        settings_before
    );
}

// ------------------------------------------------------ sticky cancellation

/// After `cancel_all` (the first signal of a command line session), work registered later
/// starts already cancelled: the rest of a multi-source `--index` does not run to completion.
#[test]
fn work_registered_after_cancel_all_starts_cancelled() {
    let env = env();
    let folder = env.work.join("letters");
    std::fs::create_dir_all(&folder).expect("mkdir");
    copy(&folder, &fixture("eml/simple.eml"));
    let letters = open_idle(&env.state, &folder);
    assert_eq!(letters.status, MailboxStatus::Ready);

    env.state.cancel_all();

    // A new indexing job.
    let path = copy(&env.work, &fixture("gmail-takeout-sample.mbox"));
    let opened = open_idle(&env.state, &path);
    assert_eq!(opened.status, MailboxStatus::Error, "{opened:?}");
    assert_eq!(opened.status_reason, Some(StatusReason::Cancelled));
    assert_no_staging(&env, &opened.id);
    // A synchronous source check.
    copy(&folder, &fixture("eml/crlf-bom.eml"));
    let err = env
        .state
        .check_source_now(&letters.id, noop())
        .expect_err("cancelled");
    assert!(matches!(err, AppError::Cancelled), "{err:?}");
    // A background source check.
    let token = env
        .state
        .begin_source_check(&letters.id, true)
        .expect("token");
    assert!(token.load(Ordering::SeqCst));
    env.state.end_source_check(&letters.id, &token);
    idle(&env.state);
    assert_eq!(info(&env.state, &letters.id).message_count, 1);
}

#[test]
fn the_model_install_is_refused_after_cancel_all() {
    let env = model_env();
    env.state.cancel_all();
    let err = env.state.install_model(false).expect_err("refused");
    assert!(matches!(err, AppError::Cancelled), "{err:?}");
    idle(&env.state);
    assert_eq!(env.state.model_status().state, ModelState::NotInstalled);
    assert!(!crate::model::manifest::models_dir(&env.data).exists());
}

#[test]
fn an_embedding_queued_after_cancel_all_ends_cancelled() {
    let env = model_env();
    env.state.set_auto_embedding(false);
    install(&env);
    let path = copy(&env.work, &fixture("gmail-takeout-sample.mbox"));
    let ready = open_idle(&env.state, &path);
    env.state.cancel_all();
    env.state.queue_embedding(&ready.id).expect("queue");
    idle(&env.state);
    let semantic = info(&env.state, &ready.id).semantic.expect("semantic");
    assert_eq!(semantic.state, SemanticState::Cancelled, "{semantic:?}");
    assert!(!store_path(&env.state.index_dir(&ready.id)).exists());
}

// ------------------------------------------------------- embedding worker

/// The worker reaches the job queued by an indexing while the indexing thread is still in
/// `semantic_after_ready`: the job lock must already be free, or the job is dropped.
#[test]
fn the_embedding_queued_by_an_indexing_is_never_dropped() {
    let env = model_env();
    install(&env);
    idle(&env.state);
    env.state
        .semantic
        .hold_after_queueing
        .store(true, Ordering::SeqCst);
    let path = copy(&env.work, &fixture("gmail-takeout-sample.mbox"));
    let opened = open_idle(&env.state, &path);
    assert_eq!(opened.status, MailboxStatus::Ready);
    let semantic = opened.semantic.expect("semantic");
    assert_eq!(semantic.state, SemanticState::Ready, "{semantic:?}");
    assert!(store_path(&env.state.index_dir(&opened.id)).is_file());
}

#[test]
fn a_panic_in_an_embedding_job_fails_it_and_frees_the_waits() {
    let env = model_env();
    install(&env);
    idle(&env.state);
    env.state
        .semantic
        .panic_next_job
        .store(true, Ordering::SeqCst);
    let path = copy(&env.work, &fixture("gmail-takeout-sample.mbox"));
    let opened = open_idle(&env.state, &path);
    let semantic = opened.semantic.expect("semantic");
    assert_eq!(semantic.state, SemanticState::Failed, "{semantic:?}");
    assert_eq!(semantic.reason, Some(StatusReason::Internal));
    // The worker still runs the next job.
    env.state.queue_embedding(&opened.id).expect("queue");
    idle(&env.state);
    let semantic = info(&env.state, &opened.id).semantic.expect("semantic");
    assert_eq!(semantic.state, SemanticState::Ready, "{semantic:?}");
}

/// `shutdown` and `shutdown_interrupted` return once no engine thread holds a clone of the
/// state (the embedding worker included): the index handles go with the last one.
#[test]
fn shutdown_stops_the_embedding_worker_and_leaves_no_clone() {
    let env = model_env();
    install(&env);
    let path = copy(&env.work, &fixture("gmail-takeout-sample.mbox"));
    let opened = env.state.open_mailbox(&path, noop()).expect("open");
    env.state.shutdown();
    assert_eq!(env.state.live_handles(), 1);
    let semantic = info(&env.state, &opened.id).semantic.expect("semantic");
    assert_eq!(semantic.state, SemanticState::Ready, "{semantic:?}");

    // A later job starts a new worker; an interrupted shutdown stops it too.
    std::fs::remove_file(store_path(&env.state.index_dir(&opened.id))).expect("rm");
    env.state.queue_embedding(&opened.id).expect("queue");
    idle(&env.state);
    assert_eq!(
        info(&env.state, &opened.id).semantic.map(|s| s.state),
        Some(SemanticState::Ready)
    );
    env.state.shutdown_interrupted();
    assert_eq!(env.state.live_handles(), 1);
}

// ------------------------------------------------------------- removal

/// A command line write whose check passed (the mailbox was still registered) holds the
/// annotations lock while the mailbox is removed: the removal waits for it and sets the file
/// aside, so no annotations of a removed mailbox are left in place.
#[test]
fn a_removal_waits_for_an_annotations_write_in_progress() {
    let (tx, rx) = mpsc::channel::<&'static str>();
    let hook_tx = tx.clone();
    let mut env = env();
    env.state = env
        .state
        .clone()
        .with_annotations_lock_hook(Arc::new(move |_| {
            let _ = hook_tx.send("locking");
        }));
    let path = copy(&env.work, &fixture("gmail-takeout-sample.mbox"));
    let ready = open_idle(&env.state, &path);
    let target = env.state.annotations_path(&ready.id);
    assert!(!target.exists());

    // The writer: lock taken, check passed.
    let lock = crate::annotations::lock_file(&target).expect("lock");
    let state = env.state.clone();
    let id = ready.id.clone();
    let remover = std::thread::spawn(move || {
        state.remove(&id).expect("remove");
        let _ = tx.send("removed");
    });
    // The removal either waits for the lock, or (the defect) is already over.
    let first = rx.recv_timeout(PATIENCE).expect("removal progressed");
    std::fs::write(&target, b"{\"tags\":[]}").expect("write");
    drop(lock);
    remover.join().expect("join");

    assert!(!target.exists(), "left in place (first step: {first})");
    let removed = std::fs::read_dir(env.state.removed_annotations_dir())
        .expect("removed dir")
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().starts_with(&ready.id))
        .count();
    assert_eq!(removed, 1);
}
