//! Maildir folders, zip archives and gzip files (v0.8), through `AppState`.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use super::*;
use crate::import::disk::FreeSpaceProbe;
use crate::import::{MailboxKind, import_path, staging_import_path};

/// Longest wait for a mailbox event: a safety net against a hang, generous enough for a loaded CI
/// runner where the whole suite competes for a few cores.
const EVENT_TIMEOUT: Duration = Duration::from_secs(180);

#[derive(Default)]
struct Events {
    mailboxes: Mutex<Vec<MailboxInfo>>,
    /// Progress events, kept so that a timeout says where the job stalled.
    progress: Mutex<Vec<IndexingProgress>>,
    changed: Condvar,
}

impl Events {
    /// Mailbox events and the last progress events, for a failure message.
    fn describe(&self) -> String {
        let mailboxes = self.mailboxes.lock().expect("lock");
        let progress = self.progress.lock().expect("lock");
        let last: Vec<&IndexingProgress> = progress.iter().rev().take(3).collect();
        format!(
            "mailboxes {mailboxes:?}, {} progress events, last ones {last:?}",
            progress.len()
        )
    }

    /// Waits for a mailbox event satisfying `pred`; `None` after [`EVENT_TIMEOUT`].
    fn try_wait(&self, pred: impl Fn(&MailboxInfo) -> bool) -> Option<MailboxInfo> {
        let guard = self.mailboxes.lock().expect("lock");
        let (guard, timeout) = self
            .changed
            .wait_timeout_while(guard, EVENT_TIMEOUT, |events| !events.iter().any(&pred))
            .expect("wait");
        if timeout.timed_out() {
            return None;
        }
        guard.iter().rev().find(|m| pred(m)).cloned()
    }

    fn wait(&self, pred: impl Fn(&MailboxInfo) -> bool) -> MailboxInfo {
        let guard = self.mailboxes.lock().expect("lock");
        let (guard, timeout) = self
            .changed
            .wait_timeout_while(guard, EVENT_TIMEOUT, |events| !events.iter().any(&pred))
            .expect("wait");
        if timeout.timed_out() {
            drop(guard);
            panic!(
                "expected event not received after {EVENT_TIMEOUT:?}: {}",
                self.describe()
            );
        }
        guard
            .iter()
            .rev()
            .find(|m| pred(m))
            .cloned()
            .expect("event")
    }
}

impl Emitter for Events {
    fn emit_progress(&self, progress: &IndexingProgress) {
        self.progress.lock().expect("lock").push(progress.clone());
    }
    fn emit_mailbox(&self, mailbox: &MailboxInfo) {
        self.mailboxes.lock().expect("lock").push(mailbox.clone());
        self.changed.notify_all();
    }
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

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/archives")
        .join(name)
}

/// Copies the fixture `name` (file or folder) into the work folder.
fn copy(env: &Env, name: &str) -> PathBuf {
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
    let dest = env.work.join(name);
    copy_tree(&fixture(name), &dest);
    dest
}

/// What the state knows about `id` and its job, read with `try_lock` only (never blocks).
fn state_dump(state: &AppState, id: &str) -> String {
    let entry = match state.mailboxes.try_lock() {
        Ok(map) => map.get(id).map_or("no entry".to_string(), |e| {
            format!(
                "status {:?}, progress {:?}, cancel flag {:?}, index {}",
                e.info.status,
                e.info
                    .progress
                    .as_ref()
                    .map(|p| (p.phase, p.messages, p.bytes_read)),
                e.cancel.as_ref().map(|c| c.load(Ordering::SeqCst)),
                if e.index.is_some() { "some" } else { "none" }
            )
        }),
        Err(_) => "map locked".to_string(),
    };
    let queue = match state.indexing_queue.state.try_lock() {
        Ok(q) => format!("running {}, waiting {:?}", q.running, q.waiting),
        Err(_) => "queue locked".to_string(),
    };
    let locks = match state.job_locks.try_lock() {
        Ok(locks) => locks
            .iter()
            .map(|(k, l)| {
                format!(
                    "{k}: {}",
                    if l.try_lock().is_ok() { "free" } else { "held" }
                )
            })
            .collect::<Vec<_>>()
            .join(", "),
        Err(_) => "job locks map locked".to_string(),
    };
    format!("entry: {entry}; queue: {queue}; job locks: [{locks}]")
}

fn settle(state: &AppState, events: &Events, info: MailboxInfo) -> MailboxInfo {
    let id = info.id.clone();
    let done = if info.status == MailboxStatus::Indexing {
        match events.try_wait(|m| m.id == id && m.status != MailboxStatus::Indexing) {
            Some(done) => done,
            None => panic!(
                "{id} still indexing after {EVENT_TIMEOUT:?}; {}; events {}",
                state_dump(state, &id),
                events.describe()
            ),
        }
    } else {
        info
    };
    assert_eq!(done.status, MailboxStatus::Ready, "{done:?}");
    done
}

fn open_entry(env: &Env, path: &Path, entry: Option<&str>) -> MailboxInfo {
    let events = Arc::new(Events::default());
    let info = env
        .state
        .open_mailbox_entry(path, entry, events.clone())
        .expect("open");
    settle(&env.state, &events, info)
}

fn subjects(state: &AppState, id: &str, query: &str) -> Vec<String> {
    let mut out: Vec<String> = state
        .search(id, query, 0, 50, None)
        .expect("search")
        .items
        .into_iter()
        .map(|m| m.subject)
        .collect();
    out.sort();
    out
}

fn labels(info: &MailboxInfo) -> Vec<(String, u64)> {
    let mut out: Vec<(String, u64)> = info
        .labels
        .iter()
        .map(|l| (l.label.clone(), l.count))
        .collect();
    out.sort();
    out
}

fn code(e: &AppError) -> Option<&'static str> {
    e.code().map(ErrorCode::as_str)
}

fn registry(env: &Env) -> serde_json::Value {
    let bytes = std::fs::read(env.data.join(REGISTRY_FILE)).expect("registry");
    serde_json::from_slice(&bytes).expect("json")
}

const ALL_MAIL: &str = "Takeout/Mail/All mail Including Spam and Trash";
const SPLIT_1: &str = "takeout-20261201T000000Z-001.zip";
const SPLIT_2: &str = "takeout-20261201T000000Z-002.zip";

#[test]
fn maildir_opens_with_its_folders_as_labels() {
    let env = env();
    let root = copy(&env, "maildir");
    let info = open_entry(&env, &root, None);
    assert_eq!(info.kind, MailboxKind::Maildir);
    assert_eq!(info.name, "maildir");
    assert_eq!(info.message_count, 6);
    assert_eq!(info.error_count, 0);
    assert_eq!(
        labels(&info),
        [
            ("Archive/2020".to_string(), 1),
            ("Envoyés".to_string(), 1),
            ("Inbox".to_string(), 2),
            ("Projects/Alpha".to_string(), 1),
            ("Sent".to_string(), 1),
        ]
    );
    assert_eq!(subjects(&env.state, &info.id, "label:sent"), ["Sent reply"]);
    // `in:sent` also covers the French name of the folder (`Envoyés`).
    assert_eq!(
        subjects(&env.state, &info.id, "in:sent"),
        ["Envoye", "Sent reply"]
    );
    assert_eq!(
        subjects(&env.state, &info.id, "label:archive-2020"),
        ["Archived 2020"]
    );
    assert!(subjects(&env.state, &info.id, "Loose").is_empty());
    let page = env
        .state
        .search(&info.id, "in:inbox", 0, 10, None)
        .expect("search");
    let detail = env
        .state
        .get_message(&info.id, page.items[0].id)
        .expect("message");
    assert!(
        detail
            .headers
            .iter()
            .all(|h| !h.name.eq_ignore_ascii_case("X-Mbox-Viewer-Labels")),
        "{:?}",
        detail.headers
    );
    assert_eq!(registry(&env)[0]["kind"], "maildir");

    // A new message: the Maildir is imported again when opened on purpose.
    std::fs::write(
        root.join(".Sent")
            .join("cur")
            .join("1764583299.M9P1.example"),
        "From: a@example.com\nSubject: Sent later\n\nbody\n",
    )
    .expect("write");
    let events = Arc::new(Events::default());
    env.state
        .open_mailbox(&root, events.clone())
        .expect("open again");
    let id = info.id.clone();
    let again = events.wait(|m| m.id == id && m.status == MailboxStatus::Ready);
    assert_eq!(again.message_count, 7);
}

#[test]
fn zip_entry_opens_by_name_and_is_restored() {
    let env = env();
    let zip = copy(&env, "takeout-two-mailboxes.zip");
    let events = Arc::new(Events::default());
    let e = env
        .state
        .open_mailbox_entry(&zip, None, events.clone())
        .expect_err("several entries");
    assert_eq!(code(&e), Some("archive_entry_required"));
    let e = env
        .state
        .open_mailbox_entry(&zip, Some("Nope.mbox"), events)
        .expect_err("unknown entry");
    assert_eq!(code(&e), Some("archive_entry_not_found"));
    assert!(env.state.list().is_empty());

    let listing = env.state.list_archive(&zip).expect("list");
    assert_eq!(listing.entries.len(), 2);
    let work = open_entry(&env, &zip, Some("Takeout/Mail/Work.mbox"));
    assert_eq!(work.kind, MailboxKind::ArchiveZip);
    assert_eq!(work.name, "takeout-two-mailboxes: Work");
    assert_eq!(work.path, zip.to_string_lossy());
    assert_eq!(work.message_count, 1);
    assert!(work.warnings.is_empty());
    let inbox = open_entry(&env, &zip, Some("Takeout/Mail/Inbox.mbox"));
    assert_ne!(inbox.id, work.id);
    assert_eq!(
        subjects(&env.state, &inbox.id, "label:starred"),
        ["Inbox second"]
    );
    // Same entry again: same mailbox, no new indexing.
    let again = open_entry(&env, &zip, Some("Takeout/Mail/Work.mbox"));
    assert_eq!(again.id, work.id);
    assert!(import_path(&env.data, &work.id).is_file());

    let json = serde_json::to_value(&work).expect("json");
    assert_eq!(json["kind"], "archive_zip");
    assert_eq!(json["warnings"], serde_json::json!([]));
    let stored = registry(&env);
    let entry = stored
        .as_array()
        .expect("array")
        .iter()
        .find(|m| m["id"] == work.id.as_str())
        .expect("registered");
    assert_eq!(entry["archive"]["name"], "takeout-two-mailboxes: Work");
    assert_eq!(
        entry["archive"]["parts"][0]["entry"],
        "Takeout/Mail/Work.mbox"
    );

    // Restored at the next start, with its name; seen by the MCP catalog.
    let restored = AppState::load(env.data.clone());
    let back = restored
        .list()
        .into_iter()
        .find(|m| m.id == work.id)
        .expect("restored");
    assert_eq!(back.status, MailboxStatus::Ready);
    assert_eq!(back.name, "takeout-two-mailboxes: Work");
    let catalog = crate::mcp::catalog::Registry::load(&env.data);
    let meta = catalog.get(&work.id).expect("catalog");
    assert_eq!(
        crate::mcp::catalog::name_of(meta),
        "takeout-two-mailboxes: Work"
    );
    assert_eq!(crate::mcp::catalog::status_of(&env.data, meta), "ready");
}

#[test]
fn split_takeout_parts_opened_together_form_one_mailbox() {
    let env = env();
    let first = copy(&env, SPLIT_1);
    let second = copy(&env, SPLIT_2);
    let events = Arc::new(Events::default());
    let opened = env
        .state
        .open_archives(&[second.clone(), first.clone()], events.clone())
        .expect("open");
    let opened: Vec<MailboxInfo> = opened
        .into_iter()
        .map(|i| settle(&env.state, &events, i))
        .collect();
    let names: Vec<&str> = opened.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "All mail Including Spam and Trash",
            "takeout-20261201T000000Z-001: Work"
        ]
    );
    let all = &opened[0];
    assert_eq!(all.message_count, 3);
    assert!(all.warnings.is_empty());
    assert_eq!(all.path, first.to_string_lossy());
    assert_eq!(all.source.files, 2);
    let parts: Vec<(&str, &str)> = all
        .archive_parts
        .iter()
        .map(|p| (p.path.as_str(), p.entry.as_str()))
        .collect();
    let first_path = first.to_string_lossy();
    let second_path = second.to_string_lossy();
    assert_eq!(
        parts,
        [
            (first_path.as_ref(), format!("{ALL_MAIL}-001.mbox").as_str()),
            (
                second_path.as_ref(),
                format!("{ALL_MAIL}-002.mbox").as_str()
            ),
        ]
    );
    let json = serde_json::to_value(all).expect("json");
    assert_eq!(
        json["archive_parts"][1]["entry"],
        format!("{ALL_MAIL}-002.mbox")
    );
    assert_eq!(
        subjects(&env.state, &all.id, ""),
        ["Part one first", "Part one second", "Part two"]
    );

    // The catalog checks both archives; a changed part makes the mailbox stale.
    let catalog = crate::mcp::catalog::Registry::load(&env.data);
    let meta = catalog.get(&all.id).expect("catalog");
    assert_eq!(crate::mcp::catalog::status_of(&env.data, meta), "ready");
    let mut bytes = std::fs::read(&second).expect("read");
    bytes.extend_from_slice(b"\0");
    std::fs::write(&second, &bytes).expect("write");
    assert_eq!(crate::mcp::catalog::status_of(&env.data, meta), "stale");
    let restored = AppState::load(env.data.clone());
    let back = restored
        .list()
        .into_iter()
        .find(|m| m.id == all.id)
        .expect("restored");
    assert_eq!(
        (back.status, back.status_reason),
        (MailboxStatus::Stale, Some(StatusReason::Modified))
    );
}

#[test]
fn a_single_part_opened_alone_carries_a_warning() {
    let env = env();
    let second = copy(&env, SPLIT_2);
    let info = open_entry(&env, &second, None);
    assert_eq!(info.name, "All mail Including Spam and Trash-002");
    assert_eq!(info.message_count, 1);
    let json = serde_json::to_value(&info).expect("json");
    assert_eq!(json["warnings"][0]["code"], "takeout_split_part");
    assert_eq!(json["warnings"][0]["params"]["part"], "2");
    assert_eq!(
        json["warnings"][0]["message"],
        "This is part 2 of a Google Takeout export split into several files: open all the parts \
         together to see every message"
    );
    let restored = AppState::load(env.data.clone());
    let back = restored.list().pop().expect("restored");
    assert_eq!(back.warnings.len(), 1);
}

#[test]
fn archives_are_checked_before_anything_is_opened() {
    let env = env();
    let good = copy(&env, SPLIT_1);
    let events: Arc<dyn Emitter> = Arc::new(Events::default());
    for (name, expected) in [
        ("no-mailbox.zip", "archive_has_no_mailbox"),
        ("truncated.zip", "archive_unreadable"),
        ("inbox.mbox.gz", "unsupported_file"),
    ] {
        let bad = copy(&env, name);
        let e = env
            .state
            .open_archives(&[good.clone(), bad], Arc::clone(&events))
            .expect_err(name);
        assert_eq!(code(&e), Some(expected), "{name}");
        assert!(env.state.list().is_empty(), "{name}");
    }
    let e = env
        .state
        .open_mailbox(&copy(&env, "truncated.zip"), events)
        .expect_err("truncated");
    assert_eq!(code(&e), Some("archive_unreadable"));
}

#[test]
fn gzip_file_opens_and_a_change_is_seen_on_the_next_read() {
    let env = env();
    let path = copy(&env, "inbox.mbox.gz");
    let info = open_entry(&env, &path, None);
    assert_eq!(
        (info.kind, info.name.as_str(), info.message_count),
        (MailboxKind::Gzip, "inbox", 2)
    );
    assert_eq!(subjects(&env.state, &info.id, ""), ["Gzip one", "Gzip two"]);
    assert_eq!(registry(&env)[0]["kind"], "gzip");
    let mut bytes = std::fs::read(&path).expect("read");
    bytes.extend_from_slice(&bytes.clone());
    std::fs::write(&path, &bytes).expect("write");
    assert!(env.state.get_message(&info.id, 0).is_err());
    let after = env.state.list().pop().expect("listed");
    assert_eq!(after.status, MailboxStatus::Stale);
}

#[test]
fn not_enough_disk_space_refuses_the_opening_and_the_reindex() {
    let env = env_with(Some(Arc::new(|_| Ok(10))));
    let events: Arc<dyn Emitter> = Arc::new(Events::default());
    let zip = copy(&env, "takeout-two-mailboxes.zip");
    let e = env
        .state
        .open_mailbox_entry(&zip, Some("Takeout/Mail/Inbox.mbox"), Arc::clone(&events))
        .expect_err("no space");
    assert_eq!(code(&e), Some("not_enough_disk_space"));
    let gz = copy(&env, "inbox.mbox.gz");
    let e = env
        .state
        .open_mailbox(&gz, Arc::clone(&events))
        .expect_err("no space");
    assert_eq!(code(&e), Some("not_enough_disk_space"));
    let AppError::Coded { params, .. } = &e else {
        panic!("{e:?}")
    };
    assert_eq!(params.get("available").map(String::as_str), Some("10"));
    assert!(env.state.list().is_empty());
    // Maildir and mbox sources are not extracted: no check.
    let maildir = copy(&env, "maildir");
    assert_eq!(open_entry(&env, &maildir, None).message_count, 6);

    // A mailbox already extracted is reindexed only when it fits.
    let roomy = env_with(None);
    let gz = copy(&roomy, "inbox.mbox.gz");
    let info = open_entry(&roomy, &gz, None);
    let tight = AppState::load(roomy.data.clone()).with_free_space(Arc::new(|_| Ok(10)));
    let e = tight
        .reindex(&info.id, Arc::new(Events::default()))
        .expect_err("no space");
    assert_eq!(code(&e), Some("not_enough_disk_space"));
    assert_eq!(
        tight.list().pop().expect("listed").status,
        MailboxStatus::Ready
    );
}

#[test]
fn an_extraction_that_fills_the_disk_stops_and_leaves_nothing_behind() {
    let tmp_probe = Arc::new(Mutex::new(PathBuf::new()));
    let watched = Arc::clone(&tmp_probe);
    // 24 MB free, minus the staging import being written.
    let probe: FreeSpaceProbe = Arc::new(move |_| {
        let path = watched.lock().expect("lock").clone();
        let used = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        Ok(24_000_000u64.saturating_sub(used))
    });
    let env = env_with(Some(probe));
    let path = copy(&env, "understated.mbox.gz");
    let id = AppState::mailbox_id_for(&path);
    *tmp_probe.lock().expect("lock") = staging_import_path(&env.data, &id);
    let events = Arc::new(Events::default());
    let info = env
        .state
        .open_mailbox(&path, events.clone())
        .expect("fits at first");
    assert_eq!(info.id, id);
    let failed = events.wait(|m| m.id == id && m.status == MailboxStatus::Error);
    // Translated by the UI from its reason.
    assert_eq!(
        failed.status_reason,
        Some(StatusReason::NotEnoughDiskSpace),
        "{failed:?}"
    );
    assert_eq!(
        failed.status_message.as_deref(),
        Some("Not enough disk space to extract or index this mailbox")
    );
    assert!(!staging_import_path(&env.data, &id).exists());
    assert!(!import_path(&env.data, &id).exists());
}

#[test]
fn zip_archives_received_together_are_opened_together() {
    let env = env();
    let first = copy(&env, SPLIT_1);
    let second = copy(&env, SPLIT_2);
    let results = env
        .state
        .open_paths(&[first.clone(), second], Arc::new(Events::default()));
    let names: Vec<String> = results
        .iter()
        .map(|(_, r)| r.as_ref().expect("opened").name.clone())
        .collect();
    assert_eq!(
        names,
        [
            "All mail Including Spam and Trash",
            "takeout-20261201T000000Z-001: Work"
        ]
    );
    assert!(results.iter().all(|(p, _)| *p == first));
    // An entry name of the archive is never a part of the id of another archive.
    assert_eq!(
        archive_id(&[ArchivePart {
            path: first.to_string_lossy().into_owned(),
            entry: format!("{ALL_MAIL}-001.mbox"),
        }])
        .len(),
        16
    );
}

fn zip_of(path: &Path, entry: &str, mbox: &str) {
    use std::io::Write;
    let mut zip = zip::ZipWriter::new(std::fs::File::create(path).expect("create"));
    zip.start_file(entry, zip::write::SimpleFileOptions::default())
        .expect("entry");
    zip.write_all(mbox.as_bytes()).expect("write");
    zip.finish().expect("finish");
}

#[test]
fn mailboxes_of_several_archives_are_joined_into_one_without_duplicates() {
    let env = env();
    let mail = |envelope: &str, n: u32| {
        format!(
            "From {envelope}@xxx Mon Jan  1 00:00:00 2024\nSubject: Mail {n}\nMessage-ID: <{n}@x>\n\
             Date: Mon, {n} Jan 2024 10:00:00 +0000\n\nBody {n}\n"
        )
    };
    let dir = tempfile::tempdir().expect("tmp");
    // The same message is in the files of two labels; the first file ends without a blank line.
    let boxes = [
        (
            "a.zip",
            "Takeout/Mail/Inbox.mbox",
            format!("{}\n{}", mail("1", 1), mail("2", 2)),
        ),
        (
            "b.zip",
            "Takeout/Mail/Work.mbox",
            format!("{}\n{}", mail("9", 2), mail("3", 3)),
        ),
    ];
    let events = Arc::new(Events::default());
    let mut ids = Vec::new();
    for (name, entry, mbox) in &boxes {
        let path = dir.path().join(name);
        zip_of(&path, entry, mbox);
        ids.push(open_entry(&env, &path, None).id);
    }
    let join = |ids: &[String]| {
        let info = env
            .state
            .join_archives(ids, "Tous les mails", events.clone())
            .expect("join");
        settle(&env.state, &events, info)
    };
    let all = join(&ids);
    assert_eq!(all.name, "Tous les mails");
    assert_eq!((all.status, all.message_count), (MailboxStatus::Ready, 3));
    assert_eq!(
        subjects(&env.state, &all.id, ""),
        ["Mail 1", "Mail 2", "Mail 3"]
    );
    // Each message is read back at its own place.
    for item in env
        .state
        .search(&all.id, "", 0, 10, None)
        .expect("search")
        .items
    {
        let body = env
            .state
            .get_message(&all.id, item.id)
            .expect("message")
            .text_body
            .expect("body");
        assert_eq!(body.trim(), item.subject.replace("Mail", "Body"));
    }
    // The separate mailboxes are still there; joining again, in another order, changes nothing.
    assert_eq!(env.state.list().len(), 3);
    ids.reverse();
    ids.push(all.id.clone());
    assert_eq!(join(&ids).id, all.id);
    assert_eq!(env.state.list().len(), 3);
}

#[test]
fn joined_split_parts_stay_in_order_and_other_sources_are_refused() {
    let env = env();
    let events = Arc::new(Events::default());
    let mut ids = Vec::new();
    for name in [SPLIT_2, SPLIT_1] {
        let path = copy(&env, name);
        for info in env
            .state
            .open_archives(&[path], events.clone())
            .expect("open")
        {
            ids.push(settle(&env.state, &events, info).id);
        }
    }
    let info = env
        .state
        .join_archives(&ids, "All", events.clone())
        .expect("join");
    let entries: Vec<&str> = info
        .archive_parts
        .iter()
        .map(|p| p.entry.as_str())
        .collect();
    assert_eq!(
        entries,
        [
            format!("{ALL_MAIL}-001.mbox").as_str(),
            format!("{ALL_MAIL}-002.mbox").as_str(),
            "Takeout/Mail/Work.mbox",
        ]
    );
    assert_eq!(settle(&env.state, &events, info).message_count, 4);
    // An mbox file joins too; a folder of messages does not.
    let mbox = env.data.with_file_name("plain.mbox");
    std::fs::write(
        &mbox,
        "From a@b Mon Jan  1 00:00:00 2024\nSubject: Plain\n\ny\n",
    )
    .expect("write");
    let plain = env.state.open_mailbox(&mbox, events.clone()).expect("open");
    let plain = settle(&env.state, &events, plain);
    ids.push(plain.id);
    let info = env
        .state
        .join_archives(&ids, "All", events.clone())
        .expect("join");
    let all = settle(&env.state, &events, info);
    assert_eq!(all.message_count, 5);
    assert_eq!(subjects(&env.state, &all.id, "plain"), ["Plain"]);
    let back = AppState::load(env.data.clone())
        .list()
        .into_iter()
        .find(|m| m.id == all.id)
        .expect("restored");
    assert_eq!(back.status, MailboxStatus::Ready);
    let maildir = env
        .state
        .open_mailbox(&fixture("maildir"), events.clone())
        .expect("open");
    assert!(
        env.state
            .join_archives(&[maildir.id], "All", events.clone())
            .is_err()
    );
}
