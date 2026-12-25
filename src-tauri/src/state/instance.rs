//! Instance lock of the data folder and its owner note (v0.10, spec
//! `2026-12-06-cli-complete-design.md`, sections 4.3 and 4.7).
//!
//! The holder of `<data_dir>/.lock` ([`super::INSTANCE_LOCK_FILE`], an OS file lock released when
//! the file is closed, a crash included) is the only process that writes the registry, the
//! indexes, the imports, the settings and the model folder. After locking, it writes the note
//! `<data_dir>/.lock-owner.json` ([`OWNER_FILE`]) that says who holds the lock; a process that
//! finds the lock taken reads it to tell the user. The note is informational only: a killed
//! holder leaves it behind, so no decision depends on it, and it is read only after a failed
//! `try_lock` (on Windows the locked `.lock` itself cannot be read).

use std::fs::{File, OpenOptions, TryLockError};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{APP_VERSION, INSTANCE_LOCK_FILE, write_json_atomic};
use crate::error::AppError;

/// File name of the owner note, in the data folder.
pub const OWNER_FILE: &str = ".lock-owner.json";

/// Kind of process holding the data folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OwnerKind {
    /// The desktop app.
    App,
    /// An exclusive command line session.
    CommandLine,
}

/// Content of the owner note.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LockOwner {
    pub kind: OwnerKind,
    pub pid: u32,
    /// Command flag of a command line owner (`--reindex`); `None` for the app.
    pub command: Option<String>,
    /// Unix seconds.
    pub started_at: i64,
    /// Version of the holder.
    pub version: String,
}

impl LockOwner {
    /// The desktop app (this process).
    pub fn app() -> LockOwner {
        LockOwner::current(OwnerKind::App, None)
    }

    /// A command line session of this process running `command` (`--index`).
    pub fn command_line(command: &str) -> LockOwner {
        LockOwner::current(OwnerKind::CommandLine, Some(command.to_string()))
    }

    fn current(kind: OwnerKind, command: Option<String>) -> LockOwner {
        let started_at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX));
        LockOwner {
            kind,
            pid: std::process::id(),
            command,
            started_at,
            version: APP_VERSION.to_string(),
        }
    }
}

/// The data folder held by this process. Dropping it removes the owner note, then closes the
/// lock file, which releases the lock.
#[derive(Debug)]
pub struct InstanceGuard {
    /// Locked `.lock` file (closed after the note is removed: field order of the drop).
    _file: File,
    note: PathBuf,
}

impl Drop for InstanceGuard {
    fn drop(&mut self) {
        if let Err(e) = std::fs::remove_file(&self.note)
            && e.kind() != std::io::ErrorKind::NotFound
        {
            log::warn!("cannot remove {}: {e}", self.note.display());
        }
    }
}

/// Failure of [`try_acquire`].
#[derive(Debug)]
pub enum LockError {
    /// Another process (or another open of this process) holds the lock; its note when one
    /// could be read.
    Busy(Option<LockOwner>),
    /// The data folder or the lock file could not be created, opened or locked.
    Io(AppError),
}

impl std::fmt::Display for LockError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LockError::Busy(_) => f.write_str("the data folder is used by another process"),
            LockError::Io(e) => e.fmt(f),
        }
    }
}

/// Takes the lock of `data_dir` without waiting (the folder is created when needed) and writes
/// the owner note. `Busy` with the note of the holder when the lock is taken.
pub fn try_acquire(data_dir: &Path, owner: &LockOwner) -> Result<InstanceGuard, LockError> {
    let file = open_lock_file(data_dir).map_err(LockError::Io)?;
    match file.try_lock() {
        Ok(()) => Ok(locked(data_dir, file, owner)),
        Err(TryLockError::WouldBlock) => Err(LockError::Busy(read_owner(data_dir))),
        Err(TryLockError::Error(e)) => Err(LockError::Io(e.into())),
    }
}

/// The lock of a data folder taken by [`lock_blocking`], without an owner note yet. Dropping it
/// closes the lock file, which releases the lock, and writes nothing.
#[derive(Debug)]
pub struct HeldLock {
    file: File,
    data_dir: PathBuf,
}

impl HeldLock {
    /// The guard of this lock, after writing the owner note.
    pub fn into_guard(self, owner: &LockOwner) -> InstanceGuard {
        locked(&self.data_dir, self.file, owner)
    }
}

/// Takes the lock of `data_dir`, blocking until the holder releases it, and writes nothing else:
/// the caller writes the owner note with [`HeldLock::into_guard`] only if it still wants the lock.
/// Run it on a helper thread when the wait must be bounded or interruptible: a wait abandoned
/// meanwhile drops the [`HeldLock`] and leaves no trace in the folder.
pub fn lock_blocking(data_dir: &Path) -> Result<HeldLock, AppError> {
    let file = open_lock_file(data_dir)?;
    file.lock()?;
    Ok(HeldLock {
        file,
        data_dir: data_dir.to_path_buf(),
    })
}

/// The owner note of `data_dir`; `None` when it is missing or cannot be parsed.
pub fn read_owner(data_dir: &Path) -> Option<LockOwner> {
    let bytes = std::fs::read(data_dir.join(OWNER_FILE)).ok()?;
    serde_json::from_slice(&bytes).ok()
}

fn open_lock_file(data_dir: &Path) -> Result<File, AppError> {
    std::fs::create_dir_all(data_dir)?;
    Ok(OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(data_dir.join(INSTANCE_LOCK_FILE))?)
}

/// Guard of the locked `file`, after writing the note (atomically: a reader never sees half a
/// note). A note that cannot be written is logged: it is informational only.
fn locked(data_dir: &Path, file: File, owner: &LockOwner) -> InstanceGuard {
    let note = data_dir.join(OWNER_FILE);
    if let Err(e) = write_json_atomic(&note, owner) {
        log::warn!("cannot write {}: {e}", note.display());
    }
    InstanceGuard { _file: file, note }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn busy_owner(result: Result<InstanceGuard, LockError>) -> Option<LockOwner> {
        match result {
            Err(LockError::Busy(owner)) => owner,
            other => panic!("expected Busy, got {other:?}"),
        }
    }

    #[test]
    fn the_note_is_written_on_acquire_and_names_the_owner() {
        let dir = tempfile::tempdir().expect("tempdir");
        let data = dir.path().join("data");
        let owner = LockOwner::command_line("--index");
        let _guard = try_acquire(&data, &owner).expect("lock");
        assert!(data.join(INSTANCE_LOCK_FILE).is_file());
        assert_eq!(read_owner(&data), Some(owner.clone()));
        assert_eq!(owner.kind, OwnerKind::CommandLine);
        assert_eq!(owner.pid, std::process::id());
        assert_eq!(owner.version, APP_VERSION);
        assert!(owner.started_at > 1_700_000_000);
        let raw: serde_json::Value =
            serde_json::from_slice(&std::fs::read(data.join(OWNER_FILE)).expect("note"))
                .expect("json");
        assert_eq!(raw["kind"], "command_line");
        assert_eq!(raw["command"], "--index");
        let app = LockOwner::app();
        assert_eq!((app.kind, app.command), (OwnerKind::App, None));
        assert_eq!(
            serde_json::to_value(OwnerKind::App).expect("json"),
            serde_json::json!("app")
        );
    }

    #[test]
    fn a_second_acquire_is_busy_with_the_owner() {
        let dir = tempfile::tempdir().expect("tempdir");
        let owner = LockOwner::app();
        let _guard = try_acquire(dir.path(), &owner).expect("lock");
        let second = try_acquire(dir.path(), &LockOwner::command_line("--reindex"));
        assert_eq!(busy_owner(second), Some(owner.clone()));
        // The losing attempt did not touch the note.
        assert_eq!(read_owner(dir.path()), Some(owner));
    }

    #[test]
    fn busy_without_a_note_has_no_owner() {
        let dir = tempfile::tempdir().expect("tempdir");
        let _guard = try_acquire(dir.path(), &LockOwner::app()).expect("lock");
        std::fs::remove_file(dir.path().join(OWNER_FILE)).expect("rm");
        let second = try_acquire(dir.path(), &LockOwner::command_line("--index"));
        assert_eq!(busy_owner(second), None);
    }

    #[test]
    fn a_garbage_note_reads_as_no_owner() {
        let dir = tempfile::tempdir().expect("tempdir");
        assert_eq!(read_owner(dir.path()), None);
        std::fs::write(dir.path().join(OWNER_FILE), b"{\"kind\": 12").expect("write");
        assert_eq!(read_owner(dir.path()), None);
        std::fs::write(
            dir.path().join(OWNER_FILE),
            b"{\"kind\":\"robot\",\"pid\":1}",
        )
        .expect("write");
        assert_eq!(read_owner(dir.path()), None);
    }

    #[test]
    fn dropping_the_guard_removes_the_note_and_frees_the_lock() {
        let dir = tempfile::tempdir().expect("tempdir");
        let guard = try_acquire(dir.path(), &LockOwner::app()).expect("lock");
        drop(guard);
        assert!(!dir.path().join(OWNER_FILE).exists());
        assert!(dir.path().join(INSTANCE_LOCK_FILE).is_file());
        let again = try_acquire(dir.path(), &LockOwner::command_line("--update")).expect("free");
        assert_eq!(
            read_owner(dir.path()).and_then(|o| o.command),
            Some("--update".to_string())
        );
        drop(again);
    }

    #[test]
    fn lock_blocking_returns_once_the_holder_drops_its_guard_and_writes_no_note() {
        let dir = tempfile::tempdir().expect("tempdir");
        let data = dir.path().to_path_buf();
        let holder = try_acquire(&data, &LockOwner::app()).expect("lock");
        let (tx, rx) = std::sync::mpsc::channel();
        let waiter = {
            let data = data.clone();
            std::thread::spawn(move || {
                let held = lock_blocking(&data);
                // Locked, but nobody asked for a note yet.
                tx.send((held.is_ok(), data.join(OWNER_FILE).exists()))
                    .expect("send");
                held
            })
        };
        // Still held: the waiter cannot have finished.
        assert!(rx.try_recv().is_err());
        drop(holder);
        let (ok, note) = rx.recv_timeout(Duration::from_secs(60)).expect("released");
        assert!(ok);
        assert!(!note, "lock_blocking writes no owner note");
        let held = waiter.join().expect("join").expect("held");
        assert!(matches!(
            try_acquire(&data, &LockOwner::app()),
            Err(LockError::Busy(None))
        ));
        let guard = held.into_guard(&LockOwner::command_line("--index"));
        assert_eq!(
            read_owner(&data).map(|o| o.kind),
            Some(OwnerKind::CommandLine)
        );
        drop(guard);
        assert!(!data.join(OWNER_FILE).exists());
    }

    #[test]
    fn an_unwanted_held_lock_is_released_without_a_trace() {
        let dir = tempfile::tempdir().expect("tempdir");
        let held = lock_blocking(dir.path()).expect("lock");
        drop(held);
        assert!(!dir.path().join(OWNER_FILE).exists());
        drop(try_acquire(dir.path(), &LockOwner::app()).expect("free"));
    }

    /// The lock of the versions before 0.10 (a bare `try_lock` of the same file, no note) and
    /// this one are the same OS lock.
    #[test]
    fn the_legacy_lock_and_this_one_exclude_each_other() {
        let dir = tempfile::tempdir().expect("tempdir");
        let legacy_lock = |dir: &Path| -> std::io::Result<File> {
            let file = OpenOptions::new()
                .create(true)
                .truncate(false)
                .write(true)
                .open(dir.join(INSTANCE_LOCK_FILE))?;
            file.try_lock().map_err(std::io::Error::from)?;
            Ok(file)
        };
        let legacy = legacy_lock(dir.path()).expect("legacy");
        let second = try_acquire(dir.path(), &LockOwner::command_line("--index"));
        assert_eq!(busy_owner(second), None);
        drop(legacy);
        let guard = try_acquire(dir.path(), &LockOwner::command_line("--index")).expect("free");
        assert!(legacy_lock(dir.path()).is_err());
        drop(guard);
    }
}
