//! Headless session of the exclusive and private commands (spec
//! `docs/superpowers/specs/2026-12-06-cli-complete-design.md`, sections 4.3, 4.6 and 6.3).
//!
//! A [`Session`] holds the lock of its data folder, an [`AppState`] built without a window, the
//! [`Reporter`] installed as its emitters and the signal handling of section 6.5:
//! - [`Session::exclusive`] takes the instance lock of the user's data folder (exit 5 when the
//!   app or another command holds it, or waits with `--wait`), migrates a legacy data folder,
//!   refuses a `mailboxes.json` that cannot be read (exit 3), loads the registry with
//!   [`AppState::load_headless`] and removes orphan indexes;
//! - [`Session::private`] works in its own `mbox-viewer-extract-<random>` folder, locked, and
//!   deletes it at the end.
//!
//! The command does its work, calls [`Session::wait`] (idle, or interrupted by a signal), reads
//! the result from `state().list()`, then [`Session::finish`]: wait for the jobs, drop the state,
//! empty the private folder (lock still held), remove the owner note, close the lock, delete the
//! private folder. Only then does `run()` write
//! stdout, so a slow pipe reader never keeps the app from starting. Dropping a session that was
//! not finished (an early return) does the same cleanup.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::thread::JoinHandle;
use std::time::Duration;

use super::signals::{self, Hub, Interrupts, Signal};
use super::{CliError, Command, Invocation, MailboxesCmd, Reporter};
use crate::error::AppError;
use crate::mcp::paths::{Dirs, legacy_data_dirs};
use crate::mcp::tools::Ctx;
use crate::model::ModelStatus;
use crate::state::instance::{self, HeldLock, InstanceGuard, LockError, LockOwner, OwnerKind};
use crate::state::{AppState, Emitter};

/// Name prefix of the private work folders of `--extract`.
pub const WORK_DIR_PREFIX: &str = "mbox-viewer-extract-";

/// Line printed by the first signal.
const CANCELLING: &str = "cancelling, press Ctrl-C again to stop at once";

/// How [`Session::wait`] ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Waited {
    /// Every job is over.
    Idle,
    /// A signal arrived: the jobs were cancelled, then waited for.
    Interrupted(Signal),
}

/// The session's place in the signal handling: the process hub it is attached to (none for
/// [`Session::with_state`]) and its own record of the signals.
struct Attachment {
    hub: Option<&'static Hub>,
    interrupts: Arc<Interrupts>,
}

impl Attachment {
    fn attached() -> Attachment {
        let interrupts = Interrupts::new();
        let hub = signals::hub();
        hub.attach(&interrupts);
        Attachment {
            hub: Some(hub),
            interrupts,
        }
    }

    #[cfg(test)]
    fn detached() -> Attachment {
        Attachment {
            hub: None,
            interrupts: Interrupts::new(),
        }
    }

    /// The callback (and the state it holds) is released, after a running one returns; a first
    /// signal is still recorded and a second one still exits.
    fn quiet(&self) {
        self.interrupts.set_on_first(None);
    }

    /// [`Attachment::quiet`], and later signals exit at once.
    fn release(&self) {
        if let Some(hub) = self.hub {
            hub.detach(&self.interrupts);
        }
        self.quiet();
    }
}

impl Drop for Attachment {
    fn drop(&mut self) {
        self.release();
    }
}

/// Called by [`Session::close`] once the private folder is emptied (tests).
#[cfg(test)]
type EmptiedHook = Box<dyn Fn(&Path) + Send + Sync>;

/// A headless session (see the module documentation).
pub struct Session {
    state: AppState,
    reporter: Arc<Reporter>,
    dirs: Dirs,
    attachment: Attachment,
    guard: Option<InstanceGuard>,
    /// Folder of a private session, deleted at the end.
    private_dir: Option<PathBuf>,
    /// Thread of the cancellation started by the first signal, joined by [`Session::close`].
    cancelling: Arc<Mutex<Option<JoinHandle<()>>>>,
    closed: bool,
    /// Called once the private folder is emptied, before its lock is released (tests).
    #[cfg(test)]
    on_emptied: Option<EmptiedHook>,
}

impl Session {
    /// Exclusive session on the user's data folder (spec section 4.3), for `command` (its flag,
    /// written in the owner note).
    pub fn exclusive(invocation: &Invocation, command: &'static str) -> Result<Session, CliError> {
        Session::exclusive_with(invocation, command, &|| {})
    }

    /// [`Session::exclusive`]; `waiting` runs once the wait for the lock has started (tests).
    fn exclusive_with(
        invocation: &Invocation,
        command: &'static str,
        waiting: &dyn Fn(),
    ) -> Result<Session, CliError> {
        let dirs = Dirs::resolve(invocation.data_dir.as_deref()).ok_or_else(|| {
            CliError::DataDir("cannot locate the user data directory".to_string())
        })?;
        let data_dir = dirs.data.clone();
        let reporter = Arc::new(Reporter::new(invocation.progress));
        let attachment = Attachment::attached();
        let owner = LockOwner::command_line(command);
        let guard = match instance::try_acquire(&data_dir, &owner) {
            Ok(guard) => guard,
            Err(LockError::Io(e)) => return Err(lock_failed(&data_dir, &e)),
            Err(LockError::Busy(holder)) => {
                let Some(limit) = invocation.wait else {
                    return Err(busy(invocation, command, &data_dir, holder, None));
                };
                reporter.say(&format!(
                    "waiting for {} to release the data folder…",
                    holder_text(holder.as_ref())
                ));
                let (outcome, _helper) =
                    wait_for_lock(&data_dir, &owner, limit, &attachment.interrupts, waiting);
                match outcome {
                    LockWait::Locked(guard) => guard,
                    LockWait::Expired => {
                        return Err(busy(invocation, command, &data_dir, holder, Some(limit)));
                    }
                    LockWait::Interrupted(signal) => {
                        return Err(CliError::Interrupted {
                            signal,
                            detail: "the data folder was still in use, so nothing was changed."
                                .to_string(),
                        });
                    }
                    LockWait::Failed(e) => return Err(lock_failed(&data_dir, &e)),
                }
            }
        };
        if invocation.data_dir.is_none() {
            crate::state::migrate_data_dir(&legacy_data_dirs(), &data_dir);
        }
        // A registry that cannot be read is refused (exit 3) before the state exists: the state
        // would take it for an empty list, write that list over it at the first change, and the
        // next session would delete every other mailbox's index and annotations as orphans.
        // Returning drops the guard: nothing was written, the lock is released.
        super::load(invocation)?;
        let state = AppState::load_headless(data_dir);
        let session = Session::assemble(state, reporter, dirs, attachment, Some(guard), None);
        session.state.cleanup_orphan_indexes();
        Ok(session)
    }

    /// Private session (spec section 4.6): a new `mbox-viewer-extract-<random>` folder (mode
    /// 0700 on Unix) under `work_root` or the system temporary folder, locked by this process,
    /// with an empty state. Work folders left by dead processes (their lock can be taken) are
    /// deleted first.
    pub fn private(
        invocation: &Invocation,
        command: &'static str,
        work_root: Option<&Path>,
    ) -> Result<Session, CliError> {
        let root = match work_root {
            Some(root) if !root.is_dir() => {
                return Err(CliError::Usage(format!(
                    "--work-dir must be an existing folder (got {})",
                    super::clean(&root.display().to_string())
                )));
            }
            Some(root) => root.to_path_buf(),
            None => std::env::temp_dir(),
        };
        let reporter = Arc::new(Reporter::new(invocation.progress));
        let attachment = Attachment::attached();
        sweep_dead_work_dirs(&root);
        let work_dir = create_work_dir(&root).map_err(|e| {
            CliError::Output(format!(
                "cannot create a work folder in {}: {e}",
                root.display()
            ))
        })?;
        let guard = match instance::try_acquire(&work_dir, &LockOwner::command_line(command)) {
            Ok(guard) => guard,
            Err(e) => {
                remove_dir_quietly(&work_dir);
                return Err(CliError::Output(format!(
                    "cannot lock the work folder {}: {e}",
                    work_dir.display()
                )));
            }
        };
        let logs = Dirs::resolve(invocation.data_dir.as_deref())
            .map_or_else(|| work_dir.join("logs"), |dirs| dirs.logs);
        let dirs = Dirs {
            data: work_dir.clone(),
            logs,
        };
        let state = AppState::new(work_dir.clone()).with_temp_dir(work_dir.join("attachments"));
        Ok(Session::assemble(
            state,
            reporter,
            dirs,
            attachment,
            Some(guard),
            Some(work_dir),
        ))
    }

    /// Session over `state` without a lock and without signal handlers (unit tests of the
    /// command packages). [`Session::simulate_signal`] stands for a signal.
    #[cfg(test)]
    pub(crate) fn with_state(state: AppState, progress: super::Progress) -> Session {
        let dirs = Dirs::resolve(Some(&state.data_dir)).unwrap_or_else(|| Dirs {
            data: state.data_dir.clone(),
            logs: state.data_dir.join("logs"),
        });
        Session::assemble(
            state,
            Arc::new(Reporter::new(progress)),
            dirs,
            Attachment::detached(),
            None,
            None,
        )
    }

    /// [`Session::with_state`] reporting to `reporter` (tests of the signal handling).
    #[cfg(test)]
    fn with_reporter(state: AppState, reporter: Reporter) -> Session {
        let dirs = Dirs {
            data: state.data_dir.clone(),
            logs: state.data_dir.join("logs"),
        };
        Session::assemble(
            state,
            Arc::new(reporter),
            dirs,
            Attachment::detached(),
            None,
            None,
        )
    }

    /// Installs the reporter as the emitters of `state` and the cancellation of the first
    /// signal.
    fn assemble(
        state: AppState,
        reporter: Arc<Reporter>,
        dirs: Dirs,
        attachment: Attachment,
        guard: Option<InstanceGuard>,
        private_dir: Option<PathBuf>,
    ) -> Session {
        state.set_status_emitter(reporter.clone());
        state.set_semantic_emitter(reporter.clone());
        reporter.watch(&state);
        let cancel_state = state.clone();
        let cancel_reporter = reporter.clone();
        let cancelling = Arc::new(Mutex::new(None));
        let slot = cancelling.clone();
        // The cancellation runs on its own thread: `cancel_all` can wait for the end of an
        // embedding batch, and the signal thread must go straight back to waiting for a second
        // signal, which stops the process at once.
        attachment
            .interrupts
            .set_on_first(Some(Box::new(move |_signal| {
                let state = cancel_state.clone();
                let reporter = cancel_reporter.clone();
                let spawned = std::thread::Builder::new()
                    .name("cli-cancel".to_string())
                    .spawn(move || {
                        reporter.say(CANCELLING);
                        state.cancel_all();
                    });
                match spawned {
                    Ok(handle) => {
                        *slot.lock().unwrap_or_else(PoisonError::into_inner) = Some(handle);
                    }
                    Err(e) => {
                        log::warn!("cannot start the cancellation thread: {e}");
                        cancel_reporter.say(CANCELLING);
                        cancel_state.cancel_all();
                    }
                }
            })));
        Session {
            state,
            reporter,
            dirs,
            attachment,
            guard,
            private_dir,
            cancelling,
            closed: false,
            #[cfg(test)]
            on_emptied: None,
        }
    }

    pub fn state(&self) -> &AppState {
        &self.state
    }

    /// The data folder of the session (the private work folder for [`Session::private`]).
    pub fn data_dir(&self) -> &Path {
        &self.dirs.data
    }

    /// Context of the catalog views and `tools::mailbox_item` (no token: the local user runs
    /// the command).
    pub fn ctx(&self) -> Ctx {
        Ctx {
            dirs: self.dirs.clone(),
            token: String::new(),
            written: Default::default(),
        }
    }

    /// The reporter, as the emitter to pass to the state's openings and checks.
    pub fn emitter(&self) -> Arc<dyn Emitter> {
        self.reporter.clone()
    }

    /// The reporter itself (notes on stderr, latest mailbox payloads).
    pub fn reporter(&self) -> &Reporter {
        &self.reporter
    }

    /// `--no-embed` turns it off (see [`AppState::set_auto_embedding`]).
    pub fn set_auto_embedding(&self, on: bool) {
        self.state.set_auto_embedding(on);
    }

    /// The first signal received, if any. A command checks it before starting each target:
    /// the cancellation of the first signal does not reach work started after it.
    pub fn interrupted(&self) -> Option<Signal> {
        self.attachment.interrupts.received()
    }

    /// Blocks until every job is over, or until the first signal (which cancels the jobs: they
    /// are cancelled once more, for a job started meanwhile, and waited for).
    pub fn wait(&self) -> Waited {
        self.state.wait_idle(None);
        match self.interrupted() {
            None => Waited::Idle,
            Some(signal) => {
                self.state.cancel_all();
                self.state.wait_idle(None);
                Waited::Interrupted(signal)
            }
        }
    }

    /// Latest `model-status` event of the session.
    pub fn last_model_status(&self) -> Option<ModelStatus> {
        self.reporter.model_status()
    }

    /// Ends the session: waits for the jobs (cancelled first after a signal), drops the state,
    /// empties the private folder while the lock is held, removes the owner note, closes the lock
    /// and deletes what is left of the private folder.
    pub fn finish(mut self) -> Result<(), CliError> {
        self.close(false);
        Ok(())
    }

    /// Stands for a signal received by the session (the first one cancels the jobs).
    #[cfg(test)]
    pub(crate) fn simulate_signal(&self, signal: Signal) -> bool {
        self.attachment.interrupts.deliver(signal)
    }

    /// Waits until the cancellation started by the first signal is done (its thread joined):
    /// a test that releases a held download after a signal needs the cancel flags set first.
    #[cfg(test)]
    pub(crate) fn wait_cancellation(&self) {
        let handle = self
            .cancelling
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(handle) = handle {
            handle.join().expect("cancellation thread");
        }
    }

    /// See [`Session::finish`]. After an early return (`early`), a private session cancels its
    /// jobs: nothing of its work is kept.
    fn close(&mut self, early: bool) {
        if self.closed {
            return;
        }
        self.closed = true;
        let cancel = self.interrupted().is_some() || (early && self.private_dir.is_some());
        if cancel {
            self.state.shutdown_interrupted();
        } else {
            self.state.shutdown();
        }
        self.reporter.clear();
        // The callback of the first signal and its cancellation thread hold clones of the state.
        // The session stays attached: a signal from here on is recorded, a second one exits.
        self.attachment.quiet();
        let cancelling = self
            .cancelling
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(handle) = cancelling
            && handle.join().is_err()
        {
            log::warn!("the cancellation thread panicked");
        }
        // Every index handle goes with the state (Windows cannot delete mapped files):
        // `shutdown` returns once no engine thread holds a clone, so this is the last one.
        drop(std::mem::take(&mut self.state));
        let Some(dir) = self.private_dir.take() else {
            self.attachment.release();
            drop(self.guard.take());
            return;
        };
        // The files go while the lock is held and the signals are still handled: an interruption
        // or a crash meanwhile leaves a folder with its lock file and owner note, which the
        // sweep of a later run deletes. Then the lock, and the folder with its lock file.
        let emptied = empty_work_dir(&dir);
        #[cfg(test)]
        if let Some(hook) = &self.on_emptied {
            hook(&dir);
        }
        self.attachment.release();
        drop(self.guard.take());
        let removed = emptied.and_then(|()| match std::fs::remove_dir_all(&dir) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            other => other,
        });
        if let Err(e) = removed {
            self.reporter.say(&format!(
                "the work folder {} cannot be deleted ({e}); delete it by hand",
                dir.display()
            ));
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.close(true);
    }
}

/// Result of [`wait_for_lock`].
enum LockWait {
    Locked(InstanceGuard),
    Expired,
    Interrupted(Signal),
    Failed(AppError),
}

enum Wake {
    Locked(Result<HeldLock, AppError>),
    Signal(Signal),
}

/// `--wait`: a helper thread blocks on the lock while this thread waits on a channel, for at
/// most `limit`, or until the first signal. The helper only takes the raw lock and sends it; this
/// thread writes the owner note when it receives the lock in time. A helper still blocked when
/// this returns releases the lock as soon as it gets it and writes nothing (its lock has no
/// receiver). Also returns the helper thread (tests join it; the commands leave it).
fn wait_for_lock(
    data_dir: &Path,
    owner: &LockOwner,
    limit: Duration,
    interrupts: &Interrupts,
    waiting: &dyn Fn(),
) -> (LockWait, Option<JoinHandle<()>>) {
    let (tx, rx) = mpsc::channel::<Wake>();
    let on_signal = tx.clone();
    interrupts.set_on_first(Some(Box::new(move |signal| {
        let _ = on_signal.send(Wake::Signal(signal));
    })));
    let mut helper = None;
    let outcome = (|| {
        if let Some(signal) = interrupts.received() {
            return LockWait::Interrupted(signal);
        }
        let dir = data_dir.to_path_buf();
        let spawned = std::thread::Builder::new()
            .name("cli-lock-wait".to_string())
            .spawn(move || {
                // Without a receiver, the lock comes back and is dropped (released) here.
                let _ = tx.send(Wake::Locked(instance::lock_blocking(&dir)));
            });
        match spawned {
            Ok(handle) => helper = Some(handle),
            Err(e) => return LockWait::Failed(e.into()),
        }
        waiting();
        match rx.recv_timeout(limit) {
            Ok(Wake::Locked(Ok(held))) => LockWait::Locked(held.into_guard(owner)),
            Ok(Wake::Locked(Err(e))) => LockWait::Failed(e),
            Ok(Wake::Signal(signal)) => LockWait::Interrupted(signal),
            Err(mpsc::RecvTimeoutError::Timeout) => LockWait::Expired,
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                LockWait::Failed(AppError::Other("the wait for the lock ended".to_string()))
            }
        }
    })();
    interrupts.set_on_first(None);
    // A lock sent after the timeout is dropped with the channel: released, no note.
    drop(rx);
    (outcome, helper)
}

fn lock_failed(data_dir: &Path, error: &AppError) -> CliError {
    CliError::DataDir(format!(
        "the data folder {} cannot be locked: {error}",
        data_dir.display()
    ))
}

/// The busy error of `command`, with the hint of `--index` (open the files in the running app).
fn busy(
    invocation: &Invocation,
    command: &'static str,
    data_dir: &Path,
    owner: Option<LockOwner>,
    waited: Option<Duration>,
) -> CliError {
    let hint = match &invocation.command {
        Command::Mailboxes(MailboxesCmd::Index { paths, .. }) if !paths.is_empty() => {
            let quoted: Vec<String> = paths
                .iter()
                .map(|path| format!("\"{}\"", path.display()))
                .collect();
            Some(format!(
                "To open the file in the running app instead, run: mbox-viewer {}",
                quoted.join(" ")
            ))
        }
        _ => None,
    };
    CliError::Busy {
        command,
        data_dir: data_dir.to_path_buf(),
        owner: owner.map(Box::new),
        hint,
        waited,
    }
}

/// Who holds the data folder, for the messages: `Mbox Viewer (process 4242)`, `the command
/// "mbox-viewer --index" (process 5151, started at 14:02)` or `another Mbox Viewer process`.
pub(crate) fn holder_text(owner: Option<&LockOwner>) -> String {
    match owner {
        None => "another Mbox Viewer process".to_string(),
        Some(owner) if owner.kind == OwnerKind::App => {
            format!("Mbox Viewer (process {})", owner.pid)
        }
        Some(owner) => {
            let command = match owner.command.as_deref() {
                Some(flag) => format!("{} {}", super::PROGRAM, super::clean(flag)),
                None => super::PROGRAM.to_string(),
            };
            format!(
                "the command \"{command}\" (process {}, started at {})",
                owner.pid,
                clock_time(owner.started_at, chrono::Local::now())
            )
        }
    }
}

/// Text of [`CliError::Busy`] (spec section 8).
pub(crate) fn busy_text(
    command: &str,
    data_dir: &Path,
    owner: Option<&LockOwner>,
    hint: Option<&str>,
    waited: Option<Duration>,
) -> String {
    if let Some(waited) = waited {
        return format!(
            "the data folder is still in use after waiting {}, so nothing was changed.",
            duration_text(waited)
        );
    }
    let path = data_dir.display();
    match owner {
        Some(owner) if owner.kind == OwnerKind::App => {
            let mut text = format!(
                "the data folder {path} is in use by {}. {command} {}, so it runs only while the \
                 app is closed. Quit Mbox Viewer and run the command again, or add --wait \
                 <duration> to start as soon as it quits.",
                holder_text(Some(owner)),
                what_changes(command)
            );
            if let Some(hint) = hint {
                text.push('\n');
                text.push_str(hint);
            }
            text
        }
        Some(owner) => format!(
            "the data folder {path} is in use by {}. Wait for it to end, or add --wait <duration>.",
            holder_text(Some(owner))
        ),
        None => format!(
            "the data folder {path} is in use by another Mbox Viewer process, probably the app. \
             Quit it and run the command again, or add --wait <duration>."
        ),
    }
}

/// What an exclusive command changes, for the busy text.
fn what_changes(command: &str) -> &'static str {
    match command {
        "--index" | "--update" | "--reindex" | "--remove" => {
            "changes the mailbox list and the indexes"
        }
        "--embed" => "changes the AI search data of the mailboxes",
        "--set-settings" | "--share" | "--unshare" | "--regenerate-mcp-token" => {
            "changes the settings"
        }
        "--install-model" | "--reinstall-model" | "--uninstall-model" => {
            "changes the AI search model"
        }
        _ => "changes the data folder",
    }
}

/// `14:02` when `unix` is on the day of `now`, `2026-12-05 14:02` another day (local time).
fn clock_time(unix: i64, now: chrono::DateTime<chrono::Local>) -> String {
    use chrono::TimeZone;
    match chrono::Local.timestamp_opt(unix, 0).single() {
        Some(time) if time.date_naive() == now.date_naive() => time.format("%H:%M").to_string(),
        Some(time) => time.format("%Y-%m-%d %H:%M").to_string(),
        None => "an unknown time".to_string(),
    }
}

/// A `--wait` duration in the unit it was most likely given in: `6h`, `90m`, `2d`, `45s`
/// (`250ms` below a second).
fn duration_text(duration: Duration) -> String {
    let secs = duration.as_secs();
    if secs == 0 || duration.subsec_nanos() != 0 {
        return format!("{}ms", duration.as_millis());
    }
    if secs.is_multiple_of(86_400) {
        format!("{}d", secs / 86_400)
    } else if secs.is_multiple_of(3_600) {
        format!("{}h", secs / 3_600)
    } else if secs.is_multiple_of(60) {
        format!("{}m", secs / 60)
    } else {
        format!("{secs}s")
    }
}

/// Creates `<root>/mbox-viewer-extract-<16 hex>` (mode 0700 on Unix; a new name if it exists).
fn create_work_dir(root: &Path) -> std::io::Result<PathBuf> {
    loop {
        let mut random = [0u8; 8];
        getrandom::fill(&mut random).map_err(|e| std::io::Error::other(e.to_string()))?;
        let dir = root.join(format!(
            "{WORK_DIR_PREFIX}{}",
            crate::model::manifest::hex(&random)
        ));
        #[cfg(unix)]
        let builder = {
            let mut builder = std::fs::DirBuilder::new();
            std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
            builder
        };
        #[cfg(not(unix))]
        let builder = std::fs::DirBuilder::new();
        match builder.create(&dir) {
            Ok(()) => return Ok(dir),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
}

/// Deletes the work folders of `root` whose lock can be taken: their owner is dead. Only a
/// folder with both its lock file and its owner note is considered: an owner writes the note
/// once it holds the lock, so a folder without a note belongs to an owner still setting it up
/// (it has created `.lock` but not locked it yet) and is left alone. The residue this accepts:
/// a process killed between taking its lock and writing its note, or at the very end of a
/// session (after its note is removed, before its folder is), leaves a folder that is never
/// swept (empty but for the lock file in the second case).
fn sweep_dead_work_dirs(root: &Path) {
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let dir = entry.path();
        let is_work_dir = entry
            .file_name()
            .to_str()
            .is_some_and(|name| name.starts_with(WORK_DIR_PREFIX));
        let is_dir = entry.file_type().is_ok_and(|kind| kind.is_dir());
        if !is_work_dir
            || !is_dir
            || !dir.join(crate::state::INSTANCE_LOCK_FILE).is_file()
            || !dir.join(instance::OWNER_FILE).is_file()
        {
            continue;
        }
        let Ok(guard) = instance::try_acquire(&dir, &LockOwner::command_line("--extract")) else {
            continue;
        };
        if let Err(e) = empty_work_dir(&dir) {
            log::warn!("cannot empty {}: {e}", dir.display());
        }
        drop(guard);
        remove_dir_quietly(&dir);
    }
}

/// Deletes everything in a locked work folder but the lock file and the owner note (Windows
/// cannot delete an open file; the note keeps the folder sweepable). Tries every entry; the
/// first error.
fn empty_work_dir(dir: &Path) -> std::io::Result<()> {
    let mut first = None;
    for child in std::fs::read_dir(dir)?.flatten() {
        let name = child.file_name();
        if name == crate::state::INSTANCE_LOCK_FILE || name == instance::OWNER_FILE {
            continue;
        }
        let path = child.path();
        let removed = if child.file_type().is_ok_and(|kind| kind.is_dir()) {
            std::fs::remove_dir_all(&path)
        } else {
            std::fs::remove_file(&path)
        };
        if let Err(e) = removed {
            log::warn!("cannot remove {}: {e}", path.display());
            first.get_or_insert(e);
        }
    }
    first.map_or(Ok(()), Err)
}

fn remove_dir_quietly(dir: &Path) {
    if let Err(e) = std::fs::remove_dir_all(dir)
        && e.kind() != std::io::ErrorKind::NotFound
    {
        log::warn!("cannot remove {}: {e}", dir.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::Progress;
    use crate::state::MailboxStatus;
    use crate::state::instance::{OWNER_FILE, read_owner, try_acquire};

    fn invocation(data: &Path, command: Command) -> Invocation {
        Invocation {
            command,
            json: false,
            data_dir: Some(data.to_path_buf()),
            progress: Progress::None,
            wait: None,
        }
    }

    fn reindex(data: &Path) -> Invocation {
        invocation(
            data,
            Command::Mailboxes(MailboxesCmd::Reindex {
                mailboxes: Vec::new(),
                embed: false,
            }),
        )
    }

    fn fixture() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/gmail-takeout-sample.mbox")
    }

    #[test]
    fn an_exclusive_session_holds_the_lock_and_its_note_until_finish() {
        let tmp = tempfile::tempdir().expect("tmp");
        let data = tmp.path().join("data");
        let session = Session::exclusive(&reindex(&data), "--reindex").expect("session");
        assert_eq!(session.data_dir(), data);
        assert_eq!(session.ctx().dirs.data, data);
        assert!(session.ctx().token.is_empty());
        let note = read_owner(&data).expect("owner note");
        assert_eq!(note.kind, OwnerKind::CommandLine);
        assert_eq!(note.command.as_deref(), Some("--reindex"));
        assert_eq!(note.pid, std::process::id());
        assert!(matches!(
            try_acquire(&data, &LockOwner::app()),
            Err(LockError::Busy(Some(_)))
        ));
        assert_eq!(session.wait(), Waited::Idle);
        assert!(session.interrupted().is_none());
        session.finish().expect("finish");
        assert!(!data.join(OWNER_FILE).exists(), "note removed");
        drop(try_acquire(&data, &LockOwner::app()).expect("lock released"));
    }

    #[test]
    fn an_exclusive_session_restores_the_registry_and_reports_its_jobs() {
        let tmp = tempfile::tempdir().expect("tmp");
        let data = tmp.path().join("data");
        let mbox = tmp.path().join("box.mbox");
        std::fs::copy(fixture(), &mbox).expect("copy");
        let id = {
            let session = Session::exclusive(&reindex(&data), "--index").expect("session");
            let info = session
                .state()
                .open_mailbox(&mbox, session.emitter())
                .expect("open");
            assert_eq!(session.wait(), Waited::Idle);
            let listed = session.state().list();
            assert_eq!(listed.len(), 1);
            assert_eq!(listed[0].status, MailboxStatus::Ready);
            assert_eq!(
                session.reporter().mailbox(&info.id).map(|m| m.status),
                Some(MailboxStatus::Ready)
            );
            session.finish().expect("finish");
            info.id
        };
        // An orphan index is removed by the next session, the registered one is kept.
        let orphan = data.join("indexes").join("0123456789abcdef");
        std::fs::create_dir_all(&orphan).expect("orphan");
        let session = Session::exclusive(&reindex(&data), "--update").expect("session");
        assert_eq!(session.state().list()[0].id, id);
        assert!(!orphan.exists(), "orphan index removed");
        assert!(data.join("indexes").join(&id).exists());
        session.finish().expect("finish");
    }

    #[test]
    fn busy_with_the_app_names_it_and_the_index_hint() {
        let tmp = tempfile::tempdir().expect("tmp");
        let data = tmp.path().join("data");
        let _app = try_acquire(&data, &LockOwner::app()).expect("app lock");
        let index = invocation(
            &data,
            Command::Mailboxes(MailboxesCmd::Index {
                paths: vec![PathBuf::from("/m/Takeout.mbox")],
                entry: None,
                embed: true,
            }),
        );
        let Err(error) = Session::exclusive(&index, "--index") else {
            panic!("busy expected");
        };
        assert!(matches!(error, CliError::Busy { waited: None, .. }));
        assert_eq!(error.exit_code(), super::super::EXIT_BUSY);
        assert_eq!(
            error.text(),
            format!(
                "the data folder {} is in use by Mbox Viewer (process {}). --index changes the \
                 mailbox list and the indexes, so it runs only while the app is closed. Quit \
                 Mbox Viewer and run the command again, or add --wait <duration> to start as \
                 soon as it quits.\nTo open the file in the running app instead, run: \
                 mbox-viewer \"/m/Takeout.mbox\"",
                data.display(),
                std::process::id()
            )
        );
        let Err(error) = Session::exclusive(&reindex(&data), "--set-settings") else {
            panic!("busy expected");
        };
        assert!(error.text().contains(
            "(process {pid}). --set-settings changes the settings, so it runs only while the app \
             is closed."
                .replace("{pid}", &std::process::id().to_string())
                .as_str()
        ));
        assert!(!error.text().contains("To open the file"));
        assert!(read_owner(&data).is_some_and(|o| o.kind == OwnerKind::App));
    }

    #[test]
    fn busy_with_a_command_or_an_unknown_holder() {
        let tmp = tempfile::tempdir().expect("tmp");
        let data = tmp.path().join("data");
        let holder = try_acquire(&data, &LockOwner::command_line("--index")).expect("lock");
        let note = read_owner(&data).expect("note");
        let before = chrono::Local::now();
        let Err(error) = Session::exclusive(&reindex(&data), "--reindex") else {
            panic!("busy expected");
        };
        let after = chrono::Local::now();
        assert_eq!(error.exit_code(), 5);
        // The text read the clock between `before` and `after`: one of them gives its day.
        let expected = |now| {
            format!(
                "the data folder {} is in use by the command \"mbox-viewer --index\" (process {}, \
                 started at {}). Wait for it to end, or add --wait <duration>.",
                data.display(),
                std::process::id(),
                clock_time(note.started_at, now)
            )
        };
        assert!(
            [expected(before), expected(after)].contains(&error.text()),
            "{}",
            error.text()
        );

        std::fs::remove_file(data.join(OWNER_FILE)).expect("remove note");
        let Err(error) = Session::exclusive(&reindex(&data), "--reindex") else {
            panic!("busy expected");
        };
        assert_eq!(
            error.text(),
            format!(
                "the data folder {} is in use by another Mbox Viewer process, probably the app. \
                 Quit it and run the command again, or add --wait <duration>.",
                data.display()
            )
        );
        drop(holder);
    }

    #[test]
    fn wait_starts_once_the_holder_releases_the_folder() {
        let tmp = tempfile::tempdir().expect("tmp");
        let data = tmp.path().join("data");
        let holder = try_acquire(&data, &LockOwner::app()).expect("app lock");
        let mut waiting = reindex(&data);
        waiting.wait = Some(Duration::from_secs(120));
        let (started_tx, started) = mpsc::channel();
        let (done_tx, done) = mpsc::channel();
        let worker = std::thread::spawn(move || {
            let result = Session::exclusive_with(&waiting, "--reindex", &move || {
                let _ = started_tx.send(());
            });
            let note = read_owner(&waiting.data_dir.clone().expect("data"));
            let ok = result.map(|session| session.finish().is_ok());
            let _ = done_tx.send((ok, note));
        });
        started.recv().expect("the session waits");
        drop(holder);
        let (ok, note) = done.recv().expect("session result");
        assert_eq!(ok, Ok(true));
        assert_eq!(
            note.and_then(|n| n.command),
            Some("--reindex".to_string()),
            "the waiting session wrote its own note"
        );
        worker.join().expect("worker");
        assert!(!data.join(OWNER_FILE).exists());
    }

    #[test]
    fn an_expired_wait_changes_nothing() {
        let tmp = tempfile::tempdir().expect("tmp");
        let data = tmp.path().join("data");
        let _holder = try_acquire(&data, &LockOwner::app()).expect("app lock");
        let mut waiting = reindex(&data);
        waiting.wait = Some(Duration::from_millis(50));
        let Err(error) = Session::exclusive(&waiting, "--reindex") else {
            panic!("busy expected");
        };
        assert_eq!(error.exit_code(), 5);
        assert_eq!(
            error.text(),
            "the data folder is still in use after waiting 50ms, so nothing was changed."
        );
        assert!(read_owner(&data).is_some_and(|o| o.kind == OwnerKind::App));
    }

    #[test]
    fn an_abandoned_lock_wait_releases_the_lock_and_writes_nothing() {
        let tmp = tempfile::tempdir().expect("tmp");
        let data = tmp.path().join("data");
        let holder = try_acquire(&data, &LockOwner::app()).expect("app lock");
        let (outcome, helper) = wait_for_lock(
            &data,
            &LockOwner::command_line("--reindex"),
            Duration::from_millis(20),
            &Interrupts::new(),
            &|| {},
        );
        assert!(matches!(outcome, LockWait::Expired));
        drop(holder);
        // The helper gets the lock now, finds nobody to give it to and releases it.
        helper.expect("helper").join().expect("helper ends");
        let mut names: Vec<String> = std::fs::read_dir(&data)
            .expect("data")
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(names, vec![crate::state::INSTANCE_LOCK_FILE.to_string()]);
        drop(try_acquire(&data, &LockOwner::app()).expect("lock released"));
    }

    #[test]
    fn a_signal_ends_the_wait_at_once() {
        let tmp = tempfile::tempdir().expect("tmp");
        let data = tmp.path().join("data");
        let _holder = try_acquire(&data, &LockOwner::app()).expect("app lock");
        let interrupts = Interrupts::new();
        let signaller = interrupts.clone();
        let (outcome, _helper) = wait_for_lock(
            &data,
            &LockOwner::command_line("--reindex"),
            Duration::from_secs(120),
            &interrupts,
            &move || {
                signaller.deliver(Signal::Terminate);
            },
        );
        assert!(matches!(outcome, LockWait::Interrupted(Signal::Terminate)));
        let error = CliError::Interrupted {
            signal: Signal::Terminate,
            detail: "the data folder was still in use, so nothing was changed.".to_string(),
        };
        assert_eq!(error.exit_code(), 143);
        assert_eq!(
            error.text(),
            "interrupted: the data folder was still in use, so nothing was changed."
        );
    }

    #[test]
    fn durations_and_times_of_the_texts() {
        assert_eq!(duration_text(Duration::from_secs(6 * 3600)), "6h");
        assert_eq!(duration_text(Duration::from_secs(2 * 86_400)), "2d");
        assert_eq!(duration_text(Duration::from_secs(90 * 60)), "90m");
        assert_eq!(duration_text(Duration::from_secs(45)), "45s");
        assert_eq!(duration_text(Duration::from_millis(1500)), "1500ms");
        let now = chrono::Local::now();
        assert_eq!(
            clock_time(now.timestamp(), now),
            now.format("%H:%M").to_string()
        );
        let next_day = now + chrono::Duration::days(1);
        assert_eq!(
            clock_time(now.timestamp(), next_day),
            now.format("%Y-%m-%d %H:%M").to_string()
        );
        assert_eq!(clock_time(0, now).len(), "1970-01-01 00:00".len());
        assert_eq!(holder_text(None), "another Mbox Viewer process");
    }

    #[cfg(unix)]
    fn mode(path: &Path) -> u32 {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(path)
            .expect("metadata")
            .permissions()
            .mode()
            & 0o777
    }

    #[test]
    fn a_private_session_works_in_its_own_locked_folder_and_deletes_it() {
        let tmp = tempfile::tempdir().expect("tmp");
        let user = tmp.path().join("user-data");
        let inv = reindex(&user);
        let session = Session::private(&inv, "--extract", Some(tmp.path())).expect("private");
        let dir = session.data_dir().to_path_buf();
        assert_eq!(dir.parent(), Some(tmp.path()));
        assert!(dir.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
            n.starts_with(WORK_DIR_PREFIX) && n.len() == WORK_DIR_PREFIX.len() + 16
        }));
        #[cfg(unix)]
        assert_eq!(mode(&dir), 0o700);
        assert_eq!(session.state().data_dir, dir);
        assert_eq!(session.ctx().dirs.logs, user.join("logs"));
        assert!(read_owner(&dir).is_some_and(|o| o.command.as_deref() == Some("--extract")));
        assert!(!user.exists(), "the user's data folder is never touched");
        let mbox = tmp.path().join("box.mbox");
        std::fs::copy(fixture(), &mbox).expect("copy");
        session
            .state()
            .open_mailbox(&mbox, session.emitter())
            .expect("open");
        assert_eq!(session.wait(), Waited::Idle);
        assert!(dir.join("indexes").exists());
        session.finish().expect("finish");
        assert!(!dir.exists(), "work folder deleted");
        assert!(!user.exists());
    }

    #[test]
    fn a_private_folder_is_deleted_after_an_early_return_too() {
        fn body(inv: &Invocation, root: &Path) -> Result<PathBuf, (CliError, PathBuf)> {
            let session = Session::private(inv, "--extract", Some(root)).expect("private");
            let dir = session.data_dir().to_path_buf();
            Err((CliError::Refused("early".to_string()), dir))
        }
        let tmp = tempfile::tempdir().expect("tmp");
        let Err((_, dir)) = body(&reindex(&tmp.path().join("d")), tmp.path()) else {
            panic!("early return expected");
        };
        assert!(!dir.exists());
    }

    #[test]
    fn dead_work_folders_are_swept_and_live_ones_kept() {
        let tmp = tempfile::tempdir().expect("tmp");
        // A dead owner: lock file and owner note, nobody holds the lock.
        let dead = tmp.path().join(format!("{WORK_DIR_PREFIX}dead"));
        std::fs::create_dir_all(dead.join("indexes/x")).expect("dead");
        std::fs::write(dead.join(crate::state::INSTANCE_LOCK_FILE), b"").expect("lock file");
        std::fs::write(dead.join(OWNER_FILE), b"{}").expect("note");
        // A live owner: both files, the lock held.
        let live = tmp.path().join(format!("{WORK_DIR_PREFIX}live"));
        let live_guard = try_acquire(&live, &LockOwner::command_line("--extract")).expect("live");
        // An owner in its setup window: the lock file exists but is not locked yet, no note.
        let starting = tmp.path().join(format!("{WORK_DIR_PREFIX}starting"));
        std::fs::create_dir_all(starting.join("indexes")).expect("starting");
        std::fs::write(starting.join(crate::state::INSTANCE_LOCK_FILE), b"").expect("lock file");
        // Not even a lock file yet.
        let created = tmp.path().join(format!("{WORK_DIR_PREFIX}created"));
        std::fs::create_dir_all(&created).expect("created");
        let other = tmp.path().join("something-else");
        std::fs::create_dir_all(&other).expect("other");

        let session = Session::private(
            &reindex(&tmp.path().join("d")),
            "--extract",
            Some(tmp.path()),
        )
        .expect("private");
        assert!(!dead.exists(), "dead work folder swept");
        assert!(live.exists() && live.join(OWNER_FILE).is_file());
        assert!(
            starting.join("indexes").exists(),
            "a folder without a note is kept"
        );
        assert!(created.exists() && other.exists());
        session.finish().expect("finish");
        drop(live_guard);
    }

    #[test]
    fn a_missing_work_root_is_a_usage_error() {
        let tmp = tempfile::tempdir().expect("tmp");
        let Err(error) = Session::private(
            &reindex(&tmp.path().join("d")),
            "--extract",
            Some(&tmp.path().join("nope")),
        ) else {
            panic!("usage error expected");
        };
        assert_eq!(error.exit_code(), 2);
        assert!(
            error
                .text()
                .starts_with("--work-dir must be an existing folder")
        );
    }

    #[test]
    fn with_state_serves_the_command_tests_and_signals_cancel_the_jobs() {
        let tmp = tempfile::tempdir().expect("tmp");
        let data = tmp.path().join("data");
        let session = Session::with_state(AppState::new(data.clone()), Progress::None);
        assert_eq!(session.data_dir(), data);
        assert_eq!(session.state().data_dir, data);
        assert!(session.last_model_status().is_none());
        session.set_auto_embedding(false);
        assert_eq!(session.wait(), Waited::Idle);
        assert!(session.simulate_signal(Signal::Interrupt));
        assert!(!session.simulate_signal(Signal::Terminate), "second signal");
        assert_eq!(session.interrupted(), Some(Signal::Interrupt));
        assert_eq!(session.wait(), Waited::Interrupted(Signal::Interrupt));
        session.finish().expect("finish");
        assert!(!data.join(OWNER_FILE).exists());
    }

    #[test]
    fn a_signal_cancels_a_running_indexing() {
        let tmp = tempfile::tempdir().expect("tmp");
        let data = tmp.path().join("data");
        let mbox = tmp.path().join("big.mbox");
        let mut text = String::new();
        for i in 0..3_000 {
            text.push_str(&format!(
                "From sender{i}@example.com Mon Jan  1 00:00:00 2024\nFrom: sender{i}@example.com\n\
                 Subject: Generated message {i}\nDate: Mon, 1 Jan 2024 00:00:00 +0000\n\n\
                 Body {i}\n\n"
            ));
        }
        std::fs::write(&mbox, text).expect("mbox");
        let session = Session::with_state(AppState::new(data), Progress::None);
        let info = session
            .state()
            .open_mailbox(&mbox, session.emitter())
            .expect("open");
        session.simulate_signal(Signal::Interrupt);
        assert_eq!(session.wait(), Waited::Interrupted(Signal::Interrupt));
        let listed = session.state().list();
        assert_eq!(listed[0].id, info.id);
        assert_ne!(listed[0].status, MailboxStatus::Indexing);
        session.finish().expect("finish");
    }

    #[test]
    fn an_unreadable_registry_refuses_the_exclusive_session() {
        let tmp = tempfile::tempdir().expect("tmp");
        let data = tmp.path().join("data");
        std::fs::create_dir_all(&data).expect("data");
        let registry = data.join(crate::state::REGISTRY_FILE);
        std::fs::write(&registry, b"garbage{").expect("corrupt registry");
        let Err(error) = Session::exclusive(&reindex(&data), "--index") else {
            panic!("a corrupt registry must refuse the session");
        };
        assert_eq!(error.exit_code(), super::super::EXIT_DATA_DIR);
        assert!(
            error
                .text()
                .contains("the list of mailboxes cannot be read"),
            "{}",
            error.text()
        );
        assert_eq!(std::fs::read(&registry).expect("registry"), b"garbage{");
        assert!(!data.join("indexes").exists());
        assert!(!data.join(OWNER_FILE).exists());
        drop(try_acquire(&data, &LockOwner::app()).expect("lock released"));
    }

    #[test]
    fn a_private_folder_is_emptied_while_its_lock_is_held() {
        let tmp = tempfile::tempdir().expect("tmp");
        let mut session = Session::private(
            &reindex(&tmp.path().join("d")),
            "--extract",
            Some(tmp.path()),
        )
        .expect("private");
        let dir = session.data_dir().to_path_buf();
        std::fs::create_dir_all(dir.join("imports/big")).expect("imports");
        std::fs::write(dir.join("imports/big/a.mbox"), b"x").expect("file");
        let (seen_tx, seen) = mpsc::channel();
        session.on_emptied = Some(Box::new(move |dir: &Path| {
            let mut names: Vec<String> = std::fs::read_dir(dir)
                .expect("read")
                .flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            let locked = matches!(
                try_acquire(dir, &LockOwner::app()),
                Err(LockError::Busy(Some(_)))
            );
            let _ = seen_tx.send((names, locked));
        }));
        session.finish().expect("finish");
        let (names, locked) = seen.recv().expect("emptied");
        assert_eq!(
            names,
            vec![
                crate::state::INSTANCE_LOCK_FILE.to_string(),
                OWNER_FILE.to_string()
            ]
        );
        assert!(locked, "the lock and its note are kept while the files go");
        assert!(!dir.exists(), "then the folder goes");
    }

    /// Output that blocks every write until the test opens it.
    #[derive(Clone, Default)]
    struct Gate(Arc<(Mutex<GateState>, std::sync::Condvar)>);

    /// Whether the gate is open, and what was written through it.
    type GateState = (bool, Vec<u8>);

    impl Gate {
        fn open(&self) {
            self.0.0.lock().expect("gate").0 = true;
            self.0.1.notify_all();
        }
        fn text(&self) -> String {
            String::from_utf8_lossy(&self.0.0.lock().expect("gate").1).into_owned()
        }
    }

    impl std::io::Write for Gate {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            let (lock, opened) = &*self.0;
            let mut inner = opened
                .wait_while(lock.lock().expect("gate"), |(open, _)| !*open)
                .expect("gate");
            inner.1.extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn the_first_signal_returns_at_once_so_a_second_one_can_stop_the_process() {
        let tmp = tempfile::tempdir().expect("tmp");
        let gate = Gate::default();
        let reporter = Reporter::with_output(
            Progress::Text,
            false,
            Box::new(gate.clone()),
            Box::new(std::time::Instant::now),
        );
        let session = Session::with_reporter(AppState::new(tmp.path().join("data")), reporter);
        let interrupts = session.attachment.interrupts.clone();
        let (delivered_tx, delivered) = mpsc::channel();
        let deliverer = std::thread::spawn(move || {
            let first = interrupts.deliver(Signal::Interrupt);
            let second = interrupts.deliver(Signal::Interrupt);
            let _ = delivered_tx.send((first, second));
        });
        // The cancellation (its note blocked on the output here) must not hold the delivery.
        let outcome = delivered.recv_timeout(Duration::from_secs(60));
        gate.open();
        assert_eq!(
            outcome,
            Ok((true, false)),
            "the second signal is delivered at once"
        );
        deliverer.join().expect("deliverer");
        assert_eq!(session.wait(), Waited::Interrupted(Signal::Interrupt));
        session.finish().expect("finish");
        assert!(gate.text().contains(CANCELLING), "{}", gate.text());
    }

    #[test]
    fn finish_drops_the_last_clone_of_the_state() {
        let tmp = tempfile::tempdir().expect("tmp");
        let mbox = tmp.path().join("box.mbox");
        std::fs::copy(fixture(), &mbox).expect("copy");
        for signalled in [false, true] {
            let data = tmp.path().join(format!("data-{signalled}"));
            let session = Session::with_state(AppState::new(data), Progress::None);
            let registry = Arc::downgrade(&session.state().mailboxes);
            session
                .state()
                .open_mailbox(&mbox, session.emitter())
                .expect("open");
            if signalled {
                session.simulate_signal(Signal::Interrupt);
            }
            session.wait();
            session.finish().expect("finish");
            assert!(
                registry.upgrade().is_none(),
                "an index handle outlives the session (signalled: {signalled})"
            );
        }
    }

    /// `AppState::shutdown` stops and joins the embedding worker, so no engine thread keeps a
    /// clone of the state once the session is finished.
    #[test]
    fn finish_drops_the_state_clone_of_the_embedding_worker() {
        use crate::state::semantic::tests::fake_semantic;
        let tmp = tempfile::tempdir().expect("tmp");
        let data = tmp.path().join("data");
        let mbox = tmp.path().join("box.mbox");
        std::fs::copy(fixture(), &mbox).expect("copy");
        let (host, server) = fake_semantic(&data);
        let state = AppState::new(data).with_semantic(host, server);
        let session = Session::with_state(state, Progress::None);
        session.state().install_model(false).expect("install");
        assert_eq!(session.wait(), Waited::Idle);
        session
            .state()
            .open_mailbox(&mbox, session.emitter())
            .expect("open");
        assert_eq!(session.wait(), Waited::Idle);
        let registry = Arc::downgrade(&session.state().mailboxes);
        session.finish().expect("finish");
        assert!(
            registry.upgrade().is_none(),
            "the worker still holds the state"
        );
    }
}
