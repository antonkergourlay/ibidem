//! Mailboxes imported from `.eml` / `.emlx` files and folders (v0.5), through `AppState`.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use super::*;
use crate::import::{IMPORTS_DIR, MailboxKind, import_path, staging_import_path};

/// Test emitter: keeps the `mailbox-updated` events and the progress, wakes up the waits.
#[derive(Default)]
struct Events {
    mailboxes: Mutex<Vec<MailboxInfo>>,
    progress: Mutex<Vec<IndexingProgress>>,
    changed: Condvar,
}

impl Events {
    fn wait(&self, pred: impl Fn(&MailboxInfo) -> bool) -> MailboxInfo {
        let guard = self.mailboxes.lock().expect("lock");
        let (guard, timeout) = self
            .changed
            .wait_timeout_while(guard, Duration::from_secs(60), |events| {
                !events.iter().any(&pred)
            })
            .expect("wait");
        assert!(
            !timeout.timed_out(),
            "expected event not received: {guard:?}"
        );
        guard.iter().find(|m| pred(m)).cloned().expect("event")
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

fn env() -> Env {
    let tmp = tempfile::tempdir().expect("tempdir");
    let data = tmp.path().join("data");
    let work = tmp.path().join("work");
    std::fs::create_dir_all(&work).expect("mkdir");
    let state = AppState::new(data.clone()).with_temp_dir(tmp.path().join("tmp"));
    Env {
        _tmp: tmp,
        data,
        work: canonical_path(&work).expect("canonical"),
        state,
    }
}

fn copy(name: &str, dest: &Path) -> PathBuf {
    if let Some(dir) = dest.parent() {
        std::fs::create_dir_all(dir).expect("mkdir");
    }
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/eml")
        .join(name);
    std::fs::copy(source, dest).expect("copy");
    dest.to_path_buf()
}

/// work/archive: b.eml, a.eml (CRLF + BOM), notes.txt, .hidden.eml, sub/c.emlx, sub/deeper/d.eml
fn archive(env: &Env) -> PathBuf {
    let root = env.work.join("archive");
    copy("simple.eml", &root.join("b.eml"));
    copy("crlf-bom.eml", &root.join("a.eml"));
    copy("not-mail.eml", &root.join("notes.txt"));
    copy("simple.eml", &root.join(".hidden.eml"));
    copy("apple.emlx", &root.join("sub/c.emlx"));
    copy("simple.eml", &root.join("sub/deeper/d.eml"));
    root
}

fn settle(events: &Events, info: MailboxInfo) -> MailboxInfo {
    let id = info.id.clone();
    let done = if info.status == MailboxStatus::Indexing {
        events.wait(|m| m.id == id && m.status != MailboxStatus::Indexing)
    } else {
        info
    };
    assert_eq!(done.status, MailboxStatus::Ready, "{done:?}");
    done
}

fn open_ready(state: &AppState, path: &Path) -> MailboxInfo {
    let events = Arc::new(Events::default());
    let info = state.open_mailbox(path, events.clone()).expect("open");
    settle(&events, info)
}

fn reindex_ready(state: &AppState, id: &str) -> MailboxInfo {
    let events = Arc::new(Events::default());
    let info = state.reindex(id, events.clone()).expect("reindex");
    settle(&events, info)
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

fn registry(env: &Env) -> serde_json::Value {
    let bytes = std::fs::read(env.data.join(REGISTRY_FILE)).expect("registry");
    serde_json::from_slice(&bytes).expect("json")
}

#[test]
fn single_eml_is_imported_indexed_and_readable() {
    let env = env();
    let path = copy("simple.eml", &env.work.join("Hello.eml"));
    let info = open_ready(&env.state, &path);
    assert_eq!(info.kind, MailboxKind::Eml);
    assert_eq!(info.name, "Hello");
    assert_eq!(info.path, path.to_string_lossy());
    assert_eq!(info.message_count, 1);
    assert_eq!(
        info.size_bytes,
        std::fs::metadata(&path).expect("meta").len()
    );
    assert!(import_path(&env.data, &info.id).is_file());
    assert!(!staging_import_path(&env.data, &info.id).exists());

    let page = env
        .state
        .search(&info.id, "from:alice", 0, 10, None)
        .expect("search");
    assert_eq!(page.total, 1);
    let detail = env
        .state
        .get_message(&info.id, page.items[0].id)
        .expect("message");
    assert_eq!(detail.summary.subject, "Simple message");
    assert!(
        detail
            .text_body
            .as_deref()
            .is_some_and(|t| t.contains(">From a quoted line"))
    );
    let raw = env
        .state
        .raw_message(&info.id, page.items[0].id)
        .expect("raw");
    assert!(
        raw.starts_with("From alice@example.com Tue Jan  2 09:00:00 2024\n"),
        "{raw}"
    );

    let json = serde_json::to_value(&info).expect("json");
    assert_eq!(json["kind"], "eml");
    assert!(json.get("source").is_none(), "internal state is never sent");
    assert_eq!(registry(&env)[0]["kind"], "eml");
    assert_eq!(registry(&env)[0]["path"], path.to_string_lossy().as_ref());
}

#[test]
fn single_emlx_is_imported_without_its_plist() {
    let env = env();
    let path = copy("apple.emlx", &env.work.join("12345.emlx"));
    let info = open_ready(&env.state, &path);
    assert_eq!(
        (info.kind, info.name.as_str(), info.message_count),
        (MailboxKind::Emlx, "12345", 1)
    );
    assert_eq!(
        subjects(&env.state, &info.id, "plist"),
        Vec::<String>::new()
    );
    assert_eq!(
        subjects(&env.state, &info.id, "Apple"),
        ["Apple Mail message"]
    );
}

#[test]
fn folder_end_to_end_search_message_and_tags() {
    let env = env();
    let root = archive(&env);
    let events = Arc::new(Events::default());
    let info = env.state.open_mailbox(&root, events.clone()).expect("open");
    assert_eq!(info.kind, MailboxKind::Folder);
    assert_eq!(info.name, "archive");
    let info = settle(&events, info);
    assert_eq!(info.message_count, 4);
    assert_eq!(info.error_count, 0);
    let mail_sizes: u64 = ["a.eml", "b.eml", "sub/c.emlx", "sub/deeper/d.eml"]
        .iter()
        .map(|f| std::fs::metadata(root.join(f)).expect("meta").len())
        .sum();
    assert_eq!(info.size_bytes, mail_sizes);
    // The import is reported in the scanning phase, files read as `messages`.
    let progress = events.progress.lock().expect("lock").clone();
    assert!(
        progress.iter().any(|p| p.phase == IndexingPhase::Scanning
            && p.messages == 4
            && p.total_bytes == mail_sizes),
        "{progress:?}"
    );

    assert_eq!(
        subjects(&env.state, &info.id, ""),
        [
            "Apple Mail message",
            "CRLF with a BOM",
            "Simple message",
            "Simple message"
        ]
    );
    let page = env
        .state
        .search(&info.id, "subject:apple", 0, 10, None)
        .expect("search");
    assert_eq!(page.total, 1);
    let apple = page.items[0].id;
    let detail = env.state.get_message(&info.id, apple).expect("message");
    assert_eq!(
        detail.summary.from[0].address.as_deref(),
        Some("claire@example.org")
    );

    let view = env.state.create_tag(&info.id, "Keep", 3).expect("tag");
    let tag = view.tags[0].id.clone();
    env.state
        .set_message_tags(&info.id, &[apple], std::slice::from_ref(&tag), &[])
        .expect("assign");
    assert_eq!(
        subjects(&env.state, &info.id, "tag:Keep"),
        ["Apple Mail message"]
    );
    let detail = env.state.get_message(&info.id, apple).expect("message");
    assert_eq!(detail.summary.tag_ids, vec![tag]);
}

#[test]
fn folder_without_mail_files_and_other_extensions_are_refused_with_codes() {
    let env = env();
    let empty = env.work.join("empty");
    copy("not-mail.eml", &empty.join("notes.txt"));
    let none: Arc<dyn Emitter> = Arc::new(NoopEmitter);
    let err = env
        .state
        .open_mailbox(&empty, none.clone())
        .expect_err("empty");
    assert_eq!(err.code(), Some(ErrorCode::NoMailFilesInFolder));
    let pdf = env.work.join("doc.pdf");
    std::fs::write(&pdf, b"%PDF").expect("write");
    let err = env.state.open_mailbox(&pdf, none.clone()).expect_err("pdf");
    assert_eq!(err.code(), Some(ErrorCode::UnsupportedFile));
    let notes = copy("not-mail.eml", &env.work.join("notes.eml"));
    let err = env
        .state
        .open_mailbox(&notes, none)
        .expect_err("not a message");
    assert_eq!(err.code(), Some(ErrorCode::UnsupportedFile));
    assert!(env.state.list().is_empty());
}

#[test]
fn several_eml_files_make_one_mailbox_named_after_their_folder() {
    let env = env();
    let root = archive(&env);
    let picked = vec![root.join("sub/deeper/d.eml"), root.join("a.eml")];
    let events = Arc::new(Events::default());
    let info = env
        .state
        .open_messages(&picked, events.clone())
        .expect("open");
    let info = settle(&events, info);
    assert_eq!(
        (info.kind, info.name.as_str()),
        (MailboxKind::Folder, "archive")
    );
    assert_eq!(info.message_count, 2, "only the picked files");
    assert_ne!(
        info.id,
        AppState::mailbox_id_for(&root),
        "not the whole folder"
    );
    assert_eq!(
        subjects(&env.state, &info.id, ""),
        ["CRLF with a BOM", "Simple message"]
    );
    // Same selection in another order: same mailbox.
    let again = env.state.open_messages(
        &[root.join("a.eml"), root.join("sub/deeper/d.eml")],
        events.clone(),
    );
    assert_eq!(again.expect("again").id, info.id);
    // The selection survives a restart.
    let restored = AppState::load(env.data.clone());
    let back = restored
        .list()
        .into_iter()
        .find(|m| m.id == info.id)
        .expect("restored");
    assert_eq!((back.status, back.message_count), (MailboxStatus::Ready, 2));
    // One file: a plain `eml` mailbox; anything else is refused.
    let one = env
        .state
        .open_messages(&[root.join("b.eml")], events.clone())
        .expect("one");
    assert_eq!(one.kind, MailboxKind::Eml);
    let err = env
        .state
        .open_messages(&[root.join("b.eml"), root.join("notes.txt")], events)
        .expect_err("mixed");
    assert_eq!(err.code(), Some(ErrorCode::UnsupportedFile));
}

#[test]
fn adding_a_mail_file_makes_the_folder_stale_and_reindexing_imports_it() {
    let env = env();
    let root = archive(&env);
    let info = open_ready(&env.state, &root);
    // A non-mail file changes nothing.
    std::fs::write(root.join("todo.txt"), b"x").expect("write");
    let restored = AppState::load(env.data.clone());
    assert_eq!(restored.list()[0].status, MailboxStatus::Ready);

    copy("apple.emlx", &root.join("sub/new.emlx"));
    let restored = AppState::load(env.data.clone());
    // Startup trusts the recorded signature (no walk under the registry lock); the background
    // check started by the app then finds the change.
    assert_eq!(restored.list()[0].status, MailboxStatus::Ready);
    restored.check_folder_sources();
    let stale = restored.list().remove(0);
    assert_eq!(stale.status, MailboxStatus::Stale);
    assert_eq!(stale.status_reason, Some(StatusReason::Modified));
    let ready = reindex_ready(&restored, &info.id);
    assert_eq!(ready.message_count, 5);
    assert_eq!(subjects(&restored, &info.id, "subject:apple").len(), 2);
    // Reopening the folder after another change reimports it too: the open returns at once
    // (no walk) and the background check starts the reimport.
    copy("simple.eml", &root.join("z.eml"));
    let events = Arc::new(Events::default());
    let reopened = restored
        .open_mailbox(&root, events.clone())
        .expect("reopen");
    assert_eq!(
        (reopened.status, reopened.message_count),
        (MailboxStatus::Ready, 5)
    );
    let done = events.wait(|m| m.id == info.id && m.progress.is_none() && m.message_count == 6);
    assert_eq!(done.status, MailboxStatus::Ready);
}

#[test]
fn changed_or_missing_import_is_detected_and_rebuilt() {
    let env = env();
    let path = copy("simple.eml", &env.work.join("one.eml"));
    let info = open_ready(&env.state, &path);
    let import = import_path(&env.data, &info.id);
    let mut bytes = std::fs::read(&import).expect("read");
    bytes.extend_from_slice(b"tampered\n");
    std::fs::write(&import, bytes).expect("write");
    let events = Arc::new(Events::default());
    env.state.set_status_emitter(events.clone());
    assert!(env.state.get_message(&info.id, 0).is_err());
    let stale = events.wait(|m| m.id == info.id);
    assert_eq!(stale.status, MailboxStatus::Stale);
    assert_eq!(stale.status_reason, Some(StatusReason::Incomplete));

    // At startup, a missing import is `incomplete` too (the frontend reindexes it at once).
    std::fs::remove_file(&import).expect("rm");
    let restored = AppState::load(env.data.clone());
    assert_eq!(
        restored.list()[0].status_reason,
        Some(StatusReason::Incomplete)
    );
    let ready = reindex_ready(&restored, &info.id);
    assert_eq!(ready.message_count, 1);
    assert!(import.is_file());
}

#[test]
fn removing_an_imported_mailbox_deletes_its_import() {
    let env = env();
    let root = archive(&env);
    let info = open_ready(&env.state, &root);
    let import = import_path(&env.data, &info.id);
    assert!(import.is_file());
    std::fs::write(staging_import_path(&env.data, &info.id), b"leftover").expect("write");
    env.state.remove(&info.id).expect("remove");
    assert!(!import.exists());
    assert!(!staging_import_path(&env.data, &info.id).exists());
    assert!(root.join("b.eml").is_file(), "the source is never touched");
}

#[test]
fn registry_without_kind_is_read_as_mbox() {
    let env = env();
    std::fs::create_dir_all(&env.data).expect("mkdir");
    let mbox = env.work.join("old.mbox");
    std::fs::write(
        &mbox,
        b"From a@b Mon Jan  1 00:00:00 2024\nSubject: x\n\nbody\n",
    )
    .expect("write");
    let old = serde_json::json!([{
        "id": "0123456789abcdef",
        "path": mbox.to_string_lossy(),
        "size_bytes": 1,
        "modified_at": 2,
        "message_count": 1,
        "error_count": 0,
        "indexed_at": 3,
        "app_version": "0.4.1",
        "index_format": INDEX_FORMAT_VERSION,
    }]);
    std::fs::write(env.data.join(REGISTRY_FILE), old.to_string()).expect("write");
    let meta: Vec<MailboxMeta> = serde_json::from_value(old).expect("meta");
    assert_eq!((meta[0].kind, meta[0].source_files), (MailboxKind::Mbox, 1));
    assert!(!meta[0].selection && meta[0].import.is_none());
    let restored = AppState::load(env.data.clone());
    let info = restored.list().remove(0);
    assert_eq!(info.kind, MailboxKind::Mbox);
    assert_eq!(info.status, MailboxStatus::Stale);
    // A `MailboxInfo` without `kind` (older frontend cache, mock) is an mbox too.
    let mut json = serde_json::to_value(&info).expect("json");
    json.as_object_mut().expect("object").remove("kind");
    let back: MailboxInfo = serde_json::from_value(json).expect("info");
    assert_eq!(back.kind, MailboxKind::Mbox);
    // Loading never rewrites the registry.
    assert_eq!(registry(&env)[0].get("kind"), None);
}

#[test]
fn imported_mailboxes_are_restored_ready_and_orphan_imports_are_cleaned() {
    let env = env();
    let root = archive(&env);
    let info = open_ready(&env.state, &root);
    let imports = env.data.join(IMPORTS_DIR);
    std::fs::write(imports.join("fedcba9876543210.mbox"), b"orphan").expect("write");
    std::fs::write(staging_import_path(&env.data, &info.id), b"interrupted").expect("write");
    let restored = AppState::load(env.data.clone());
    restored.cleanup_orphan_indexes();
    let mut left: Vec<String> = std::fs::read_dir(&imports)
        .expect("ls")
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    left.sort();
    assert_eq!(left, [format!("{}.mbox", info.id)]);
    let back = restored.list().remove(0);
    assert_eq!(
        (back.status, back.kind, back.name.as_str()),
        (MailboxStatus::Ready, MailboxKind::Folder, "archive")
    );
    assert_eq!(
        subjects(&restored, &info.id, "subject:CRLF"),
        ["CRLF with a BOM"]
    );
}

#[test]
fn mcp_catalog_reads_imported_mailboxes() {
    use crate::mcp::catalog::{ReadyMailbox, Registry, name_of, status_of};
    let env = env();
    let root = archive(&env);
    let info = open_ready(&env.state, &root);
    let registry = Registry::load(&env.data);
    let meta = registry.get(&info.id).expect("registered");
    assert_eq!(meta.kind, MailboxKind::Folder);
    assert_eq!(name_of(meta), "archive");
    assert_eq!(status_of(&env.data, meta), "ready");
    let mailbox = ReadyMailbox::open(&env.data, meta).expect("ready");
    let (bytes, _) = mailbox.read(0, u64::MAX).expect("read");
    assert!(bytes.starts_with(b"From "), "read from the import");
    // A tampered import is never read.
    let import = import_path(&env.data, &info.id);
    std::fs::write(&import, b"From x Mon Jan  1 00:00:00 2024\n\n").expect("write");
    assert_eq!(status_of(&env.data, meta), "stale");
    assert!(mailbox.read(0, 16).is_err());
    std::fs::remove_dir_all(&root).expect("rm");
    assert_eq!(status_of(&env.data, meta), "missing");
}

#[test]
fn paths_received_together_group_their_message_files() {
    let env = env();
    let root = archive(&env);
    let mbox = env.work.join("dates.mbox");
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/dates.mbox"),
        &mbox,
    )
    .expect("copy");
    let events = Arc::new(Events::default());
    let results = env.state.open_paths(
        &[root.join("a.eml"), mbox.clone(), root.join("b.eml")],
        events.clone(),
    );
    assert_eq!(results.len(), 2);
    let infos: Vec<MailboxInfo> = results
        .into_iter()
        .map(|(_, r)| settle(&events, r.expect("open")))
        .collect();
    // The group takes the place of the first message file.
    assert_eq!(
        (
            infos[0].kind,
            infos[0].name.as_str(),
            infos[0].message_count
        ),
        (MailboxKind::Folder, "archive", 2)
    );
    assert_eq!(
        (infos[1].kind, infos[1].message_count),
        (MailboxKind::Mbox, 3)
    );
    assert_eq!(env.state.list().len(), 2);
}

// ------------------------------------------------------------------------ review fixes (v0.5)

#[test]
fn a_changed_or_deleted_message_file_is_detected_on_the_next_read_like_an_mbox() {
    use crate::mcp::catalog::{Registry, status_of};
    let env = env();
    let path = copy("simple.eml", &env.work.join("one.eml"));
    let info = open_ready(&env.state, &path);
    let events = Arc::new(Events::default());
    env.state.set_status_emitter(events.clone());
    let mut bytes = std::fs::read(&path).expect("read");
    bytes.extend_from_slice(b"one more line\n");
    std::fs::write(&path, bytes).expect("write");
    assert!(env.state.raw_message(&info.id, 0).is_err());
    let stale = events.wait(|m| m.id == info.id);
    assert_eq!(
        (stale.status, stale.status_reason),
        (MailboxStatus::Stale, Some(StatusReason::Modified))
    );
    assert_eq!(
        stale.size_bytes,
        std::fs::metadata(&path).expect("meta").len()
    );
    // The MCP server says the same.
    let registry = Registry::load(&env.data);
    assert_eq!(
        status_of(&env.data, registry.get(&info.id).expect("meta")),
        "stale"
    );

    let ready = reindex_ready(&env.state, &info.id);
    assert_eq!(ready.status, MailboxStatus::Ready);
    std::fs::remove_file(&path).expect("rm");
    assert!(env.state.get_message(&info.id, 0).is_err());
    let missing = events.wait(|m| m.id == info.id && m.status == MailboxStatus::Missing);
    assert_eq!(missing.status_reason, Some(StatusReason::Missing));
}

#[test]
fn a_search_walks_the_folder_again_in_the_background() {
    let env = env();
    let root = archive(&env);
    let info = open_ready(&env.state, &root);
    let restored = AppState::load(env.data.clone());
    let events = Arc::new(Events::default());
    restored.set_status_emitter(events.clone());
    copy("simple.eml", &root.join("added.eml"));
    assert_eq!(
        restored
            .search(&info.id, "", 0, 10, None)
            .expect("search")
            .total,
        4
    );
    let stale = events.wait(|m| m.id == info.id);
    assert_eq!(
        (stale.status, stale.status_reason),
        (MailboxStatus::Stale, Some(StatusReason::Modified))
    );
    assert_eq!(stale.message_count, 4);
}

#[test]
fn a_folder_left_without_mail_files_ends_in_error_with_its_reason() {
    let env = env();
    let root = archive(&env);
    let info = open_ready(&env.state, &root);
    for file in ["a.eml", "b.eml", "sub/c.emlx", "sub/deeper/d.eml"] {
        std::fs::remove_file(root.join(file)).expect("rm");
    }
    // Background check (startup): `error` / `no_mail_files`, not "file not found".
    let restored = AppState::load(env.data.clone());
    restored.check_folder_sources();
    let checked = restored.list().remove(0);
    assert_eq!(
        (checked.status, checked.status_reason),
        (MailboxStatus::Error, Some(StatusReason::NoMailFiles))
    );
    // A reindex lists the folder in its job and ends the same way.
    let events = Arc::new(Events::default());
    let started = env
        .state
        .reindex(&info.id, events.clone())
        .expect("reindex starts");
    assert!(started.progress.is_some());
    let done = events.wait(|m| m.id == info.id && m.progress.is_none());
    assert_eq!(
        (done.status, done.status_reason),
        (MailboxStatus::Error, Some(StatusReason::NoMailFiles))
    );
    // The folder itself gone: `missing`.
    std::fs::remove_dir_all(&root).expect("rm");
    let err = env
        .state
        .reindex(&info.id, events.clone())
        .expect_err("gone");
    assert!(matches!(err, AppError::Io(_)), "{err:?}");
    assert_eq!(env.state.list()[0].status, MailboxStatus::Missing);
}

#[test]
fn a_folder_known_to_its_index_reopens_ready_without_waiting_for_a_walk() {
    let env = env();
    let root = archive(&env);
    let info = open_ready(&env.state, &root);
    // Registry lost, index kept: reused with the signature it recorded.
    std::fs::remove_file(env.data.join(REGISTRY_FILE)).expect("rm");
    let fresh = AppState::new(env.data.clone());
    let events = Arc::new(Events::default());
    let reopened = fresh.open_mailbox(&root, events).expect("open");
    assert_eq!(
        (reopened.id, reopened.status, reopened.message_count),
        (info.id, MailboxStatus::Ready, 4)
    );
}

#[test]
fn a_folder_named_like_a_message_dropped_with_message_files_opens_as_its_own_mailbox() {
    let env = env();
    let saved = env.work.join("dotdir/Saved.eml");
    copy("simple.eml", &saved.join("inner.eml"));
    let single = copy("crlf-bom.eml", &env.work.join("dotdir/b.eml"));
    let events = Arc::new(Events::default());
    let info = env
        .state
        .open_messages(&[saved.clone(), single.clone()], events.clone())
        .expect("open");
    assert_eq!((info.kind, info.name.as_str()), (MailboxKind::Eml, "b"));
    settle(&events, info);
    let folder = events.wait(|m| m.kind == MailboxKind::Folder);
    assert_eq!(folder.name, "Saved.eml");
    settle(&events, folder);
    assert_eq!(env.state.list().len(), 2);
}

#[test]
fn a_selection_keeps_its_files_out_of_the_registry_and_is_told_apart_from_the_folder() {
    let env = env();
    let root = archive(&env);
    let bad = copy("not-mail.eml", &root.join("notes.eml"));
    let picked = vec![root.join("a.eml"), root.join("b.eml"), bad];
    let events = Arc::new(Events::default());
    // A file without a header block no longer refuses the whole selection: it is an import error.
    let info = settle(
        &events,
        env.state
            .open_messages(&picked, events.clone())
            .expect("open"),
    );
    assert_eq!(
        (info.message_count, info.error_count, info.selected_files),
        (2, 1, Some(3))
    );
    let whole = open_ready(&env.state, &root);
    assert_eq!(whole.selected_files, None);
    let json = serde_json::to_value(&info).expect("json");
    assert_eq!(json["selected_files"], 3);

    let registry = registry(&env);
    let entry = registry
        .as_array()
        .and_then(|a| a.iter().find(|m| m["id"] == info.id.as_str()))
        .expect("entry");
    assert_eq!(entry.get("members"), None);
    assert_eq!(entry["selection"], true);
    let members = crate::import::members_path(&env.data, &info.id);
    assert!(members.is_file());
    let restored = AppState::load(env.data.clone());
    let back = restored
        .list()
        .into_iter()
        .find(|m| m.id == info.id)
        .expect("restored");
    assert_eq!(
        (back.status, back.selected_files),
        (MailboxStatus::Ready, Some(3))
    );
    restored.remove(&info.id).expect("remove");
    assert!(!members.exists());
}

#[test]
fn an_apple_mail_export_bundle_opens_its_mbox_file_named_after_the_bundle() {
    let env = env();
    let bundle = env.work.join("Inbox.mbox");
    std::fs::create_dir_all(&bundle).expect("mkdir");
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/dates.mbox"),
        bundle.join("mbox"),
    )
    .expect("copy");
    std::fs::write(bundle.join("table_of_contents"), b"toc").expect("write");
    let info = open_ready(&env.state, &bundle);
    assert_eq!(
        (info.kind, info.name.as_str(), info.message_count),
        (MailboxKind::Mbox, "Inbox", 3)
    );
    assert_eq!(info.path, bundle.join("mbox").to_string_lossy());
}
