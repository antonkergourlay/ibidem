//! Harness shared by the command line integration tests (`mod common;` in each test file): a
//! temporary data directory indexed by the app engine, runs of the built binary with the
//! debug-only `--data-dir`, a snapshot of the data directory, the instance lock held the way the
//! app holds it, and generated mailboxes. Every test file uses a part of it only.

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::io::{BufRead, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, SystemTime};

use mbox_viewer_lib::index::indexer::IndexingProgress;
use mbox_viewer_lib::state::instance::{self, InstanceGuard, LockOwner, OwnerKind};
use mbox_viewer_lib::state::{AppState, Emitter, MailboxInfo, MailboxStatus};
use serde_json::Value;

/// Emitter that records the `mailbox-updated` events (end of an indexing).
#[derive(Default)]
pub struct Ready {
    pub done: Mutex<Vec<MailboxInfo>>,
    pub changed: Condvar,
}

impl Emitter for Ready {
    fn emit_progress(&self, _progress: &IndexingProgress) {}
    fn emit_mailbox(&self, mailbox: &MailboxInfo) {
        self.done.lock().expect("lock").push(mailbox.clone());
        self.changed.notify_all();
    }
}

/// Temporary data directory with copies of the fixture opened and indexed by the app engine:
/// `gmail-takeout-sample` (tagged and filed) and `gmail-takeout-sample-copy` (same messages).
pub struct Env {
    pub _tmp: tempfile::TempDir,
    pub data: PathBuf,
    pub mbox: PathBuf,
    pub id: String,
    pub copy_id: String,
}

/// Opens `path` with the app engine and waits for the end of its indexing; its id.
pub fn open_indexed(state: &AppState, path: &Path) -> String {
    let ready = Arc::new(Ready::default());
    let info = state.open_mailbox(path, ready.clone()).expect("open");
    if info.status != MailboxStatus::Ready {
        let guard = ready.done.lock().expect("lock");
        let (guard, timeout) = ready
            .changed
            .wait_timeout_while(guard, Duration::from_secs(60), |done| {
                !done
                    .iter()
                    .any(|m| m.id == info.id && m.status != MailboxStatus::Indexing)
            })
            .expect("wait");
        assert!(!timeout.timed_out(), "indexing not finished");
        drop(guard);
    }
    info.id
}

/// Canonical form of an existing path as the app gives it: without the `\\?\` prefix of Windows.
pub fn canonical(path: &Path) -> PathBuf {
    let canonical = std::fs::canonicalize(path).expect("canonical");
    match canonical.to_str().and_then(|p| p.strip_prefix(r"\\?\")) {
        Some(simple) => PathBuf::from(simple),
        None => canonical,
    }
}

pub fn env() -> Env {
    let tmp = tempfile::tempdir().expect("tmp");
    let data = tmp.path().join("data");
    let fixture =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/gmail-takeout-sample.mbox");
    let mbox = tmp.path().join("gmail-takeout-sample.mbox");
    let copy = tmp.path().join("gmail-takeout-sample-copy.mbox");
    std::fs::copy(&fixture, &mbox).expect("copy fixture");
    std::fs::copy(&fixture, &copy).expect("copy fixture");
    let state = AppState::new(data.clone());
    let id = open_indexed(&state, &mbox);
    let copy_id = open_indexed(&state, &copy);
    let view = state.create_tag(&id, "urgent", 0).expect("tag");
    let tag_id = view.tags.first().map(|t| t.id.clone()).expect("tag id");
    state
        .set_message_tags(&id, &[0, 1], &[tag_id], &[])
        .expect("tag messages");
    state
        .create_folder(&id, "Invoices", Some("subject:invoice"))
        .expect("folder");
    // v0.7: a dynamic folder (saved search) refreshed by the app.
    state
        .create_dynamic_folder(&id, "Urgent ones", "tag:urgent")
        .expect("dynamic folder");
    drop(state);
    Env {
        _tmp: tmp,
        data,
        mbox,
        id,
        copy_id,
    }
}

impl Env {
    /// Runs the binary with `args` and `--data-dir <data>`.
    pub fn run(&self, args: &[&str]) -> Output {
        self.command(args).output().expect("run mbox-viewer")
    }

    /// Successful run: its stdout.
    pub fn ok(&self, args: &[&str]) -> String {
        let output = self.run(args);
        assert_eq!(
            output.status.code(),
            Some(0),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).expect("UTF-8 stdout")
    }

    /// Successful run with `--json`: the parsed document.
    pub fn json(&self, args: &[&str]) -> Value {
        let mut with_json = args.to_vec();
        with_json.push("--json");
        serde_json::from_str(&self.ok(&with_json)).expect("JSON stdout")
    }

    /// Failed run: its exit code and stderr; stdout stays empty.
    pub fn fails(&self, args: &[&str]) -> (i32, String) {
        let output = self.run(args);
        assert!(
            output.stdout.is_empty(),
            "{args:?}: stdout {:?}",
            String::from_utf8_lossy(&output.stdout)
        );
        (
            output.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&output.stderr).into_owned(),
        )
    }

    /// The binary with `args` and `--data-dir <data>`, not started yet.
    pub fn command(&self, args: &[&str]) -> Command {
        command(&self.data, args)
    }

    /// [`Env::run`] with `stdin` written to the standard input of the process (from a helper
    /// thread, so that a large input never blocks on a full output pipe).
    pub fn run_with_stdin(&self, args: &[&str], stdin: &[u8]) -> Output {
        run_with_stdin(&self.data, args, stdin)
    }

    /// Starts the binary with `args` and `--data-dir <data>`: stdout and stderr piped, stdin
    /// closed (signal and lock tests).
    pub fn spawn(&self, args: &[&str]) -> Child {
        spawn(&self.data, args)
    }
}

/// The binary with `args` and `--data-dir <data>`, not started yet.
pub fn command(data: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_mbox-viewer"));
    command.args(args).arg("--data-dir").arg(data);
    command
}

/// [`Env::run_with_stdin`] on any data directory.
pub fn run_with_stdin(data: &Path, args: &[&str], stdin: &[u8]) -> Output {
    let mut child = command(data, args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run mbox-viewer");
    let mut input = child.stdin.take().expect("stdin");
    let bytes = stdin.to_vec();
    // A process that exits without reading its input closes the pipe: not an error here.
    let writer = std::thread::spawn(move || {
        let _ = input.write_all(&bytes);
    });
    let output = child.wait_with_output().expect("wait mbox-viewer");
    writer.join().expect("stdin writer");
    output
}

/// [`Env::spawn`] on any data directory.
pub fn spawn(data: &Path, args: &[&str]) -> Child {
    command(data, args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("start mbox-viewer")
}

/// Reads the stderr of a child started with `--progress json` (wrapped in a `BufReader`, kept by
/// the caller so that it can read on) until the NDJSON line of `event` (`indexing-progress`,
/// `mailbox-updated`, `model-status`, `embedding-progress`) and returns that event's payload.
/// Other lines (notes, other events) are skipped. Panics when stderr ends first: the command
/// ended without sending the event. Use it to act (send a signal, release a lock) at a known
/// point of a job, instead of a sleep.
pub fn wait_for_progress_event(stderr: &mut impl BufRead, event: &str) -> Value {
    let mut line = String::new();
    loop {
        line.clear();
        let read = stderr.read_line(&mut line).expect("read stderr");
        assert!(read > 0, "the command ended before sending {event}");
        if let Ok(value) = serde_json::from_str::<Value>(&line)
            && value["event"] == event
        {
            return value["payload"].clone();
        }
    }
}

/// Takes the instance lock of `data` the way the app (`OwnerKind::App`) or an exclusive command
/// line session (`OwnerKind::CommandLine`, command `--index`) does, owner note included: held
/// until the guard is dropped.
pub fn hold_lock(data: &Path, kind: OwnerKind) -> InstanceGuard {
    let owner = match kind {
        OwnerKind::App => LockOwner::app(),
        OwnerKind::CommandLine => LockOwner::command_line("--index"),
    };
    match instance::try_acquire(data, &owner) {
        Ok(guard) => guard,
        Err(e) => panic!("cannot hold the lock of {}: {e}", data.display()),
    }
}

/// Writes at `path` an mbox of `n` small distinct messages (sender, subject, date one minute
/// apart, Message-ID and body numbered from 0).
pub fn generated_mbox(path: &Path, n: usize) {
    let mut out = String::new();
    for i in 0..n {
        let seconds = 1_704_067_200 + 60 * i64::try_from(i).expect("count");
        let date = chrono::DateTime::from_timestamp(seconds, 0)
            .expect("date")
            .to_rfc2822();
        out.push_str(&format!(
            "From sender{i}@example.com Mon Jan  1 00:00:00 2024\n\
             From: Sender {i} <sender{i}@example.com>\n\
             To: me@example.com\n\
             Subject: Generated message {i}\n\
             Date: {date}\n\
             Message-ID: <generated-{i}@example.com>\n\
             \n\
             Body of generated message number {i}.\n\
             \n"
        ));
    }
    std::fs::write(path, out).expect("write mbox");
}

/// Every file of the data directory with its size and mtime (tantivy reader lock files apart).
pub fn snapshot(dir: &Path) -> BTreeMap<PathBuf, (u64, SystemTime)> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<PathBuf, (u64, SystemTime)>) {
        for entry in std::fs::read_dir(dir)
            .expect("read_dir")
            .filter_map(Result::ok)
        {
            let path = entry.path();
            let meta = entry.metadata().expect("metadata");
            if meta.is_dir() {
                walk(root, &path, out);
            } else if !path.to_string_lossy().ends_with(".lock") {
                let rel = path.strip_prefix(root).expect("prefix").to_path_buf();
                out.insert(rel, (meta.len(), meta.modified().expect("mtime")));
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}
