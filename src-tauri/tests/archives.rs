//! Archives and Maildir (v0.8) end to end: a Maildir folder, the two archives of a split Google
//! Takeout export and a `.mbox.gz` file are opened by the app engine (`AppState`), then read by
//! the command line, which lists the new kinds with the same shape (`kind` string) and searches
//! the labels of the Maildir folders.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use mbox_viewer_lib::index::indexer::IndexingProgress;
use mbox_viewer_lib::state::{AppState, Emitter, MailboxInfo, MailboxStatus};
use serde_json::Value;

#[derive(Default)]
struct Ready {
    done: Mutex<Vec<MailboxInfo>>,
    changed: Condvar,
}

impl Emitter for Ready {
    fn emit_progress(&self, _progress: &IndexingProgress) {}
    fn emit_mailbox(&self, mailbox: &MailboxInfo) {
        self.done.lock().expect("lock").push(mailbox.clone());
        self.changed.notify_all();
    }
}

impl Ready {
    fn settle(&self, info: &MailboxInfo) {
        if info.status == MailboxStatus::Ready {
            return;
        }
        let guard = self.done.lock().expect("lock");
        let (guard, timeout) = self
            .changed
            .wait_timeout_while(guard, Duration::from_secs(60), |done| {
                !done
                    .iter()
                    .any(|m| m.id == info.id && m.status == MailboxStatus::Ready)
            })
            .expect("wait");
        assert!(!timeout.timed_out(), "indexing not finished: {guard:?}");
    }
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/archives")
        .join(name)
}

fn copy_tree(from: &Path, to: &Path) {
    if from.is_dir() {
        std::fs::create_dir_all(to).expect("mkdir");
        for entry in std::fs::read_dir(from).expect("read_dir") {
            let entry = entry.expect("entry");
            copy_tree(&entry.path(), &to.join(entry.file_name()));
        }
    } else {
        std::fs::copy(from, to).expect("copy");
    }
}

fn cli(data: &Path, args: &[&str]) -> Value {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_mbox-viewer"))
        .args(args)
        .arg("--json")
        .arg("--data-dir")
        .arg(data)
        .output()
        .expect("run mbox-viewer");
    assert_eq!(
        output.status.code(),
        Some(0),
        "{args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("JSON stdout")
}

#[test]
fn new_sources_are_listed_and_searched_by_the_command_line() {
    let tmp = tempfile::tempdir().expect("tmp");
    let data = tmp.path().join("data");
    let work = tmp.path().join("work");
    for name in [
        "maildir",
        "takeout-20261201T000000Z-001.zip",
        "takeout-20261201T000000Z-002.zip",
        "inbox.mbox.gz",
    ] {
        copy_tree(&fixture(name), &work.join(name));
    }
    let state = AppState::new(data.clone());
    let ready = Arc::new(Ready::default());
    let maildir = state
        .open_mailbox(&work.join("maildir"), ready.clone())
        .expect("maildir");
    let archives = state
        .open_archives(
            &[
                work.join("takeout-20261201T000000Z-001.zip"),
                work.join("takeout-20261201T000000Z-002.zip"),
            ],
            ready.clone(),
        )
        .expect("archives");
    let gzip = state
        .open_mailbox(&work.join("inbox.mbox.gz"), ready.clone())
        .expect("gzip");
    for info in archives.iter().chain([&maildir, &gzip]) {
        ready.settle(info);
    }

    let list = cli(&data, &["--list-mailboxes"]);
    let mut seen: Vec<(String, String, u64)> = list["mailboxes"]
        .as_array()
        .expect("mailboxes")
        .iter()
        .map(|m| {
            assert_eq!(m["status"], "ready", "{m}");
            (
                m["kind"].as_str().expect("kind").to_string(),
                m["name"].as_str().expect("name").to_string(),
                m["message_count"].as_u64().expect("count"),
            )
        })
        .collect();
    seen.sort();
    assert_eq!(
        seen,
        [
            (
                "archive_zip".to_string(),
                "All mail Including Spam and Trash".to_string(),
                3
            ),
            (
                "archive_zip".to_string(),
                "takeout-20261201T000000Z-001: Work".to_string(),
                1
            ),
            ("gzip".to_string(), "inbox".to_string(), 2),
            ("maildir".to_string(), "maildir".to_string(), 6),
        ]
    );

    let found = cli(&data, &["--search", &maildir.id, "label:archive-2020"]);
    let subjects: Vec<&str> = found["items"]
        .as_array()
        .expect("items")
        .iter()
        .filter_map(|m| m["subject"].as_str())
        .collect();
    assert_eq!(subjects, ["Archived 2020"], "{found}");
}
