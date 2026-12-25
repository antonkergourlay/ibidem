//! Mailbox commands of the command line (`--index`, `--update`, `--reindex`, `--remove`,
//! `--embed`; spec `docs/superpowers/specs/2026-12-06-cli-complete-design.md`, sections 4.3, 6.6,
//! 6.7, 7 and 8): the built binary runs with the debug-only `--data-dir` on a temporary data
//! folder. Every wait reads a pipe of the child process: no sleep.

mod common;

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{ChildStderr, Output};

use common::{command, env, generated_mbox, hold_lock, snapshot, spawn};
use mbox_viewer_lib::state::instance::{self, LockOwner, OWNER_FILE, OwnerKind};
use serde_json::Value;

const FIXTURE: &str = "tests/fixtures/gmail-takeout-sample.mbox";

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(name)
}

/// A fresh temporary folder: `data` (not created) and a copy of the Takeout fixture.
struct Fresh {
    tmp: tempfile::TempDir,
    data: PathBuf,
    mbox: PathBuf,
}

fn fresh() -> Fresh {
    let tmp = tempfile::tempdir().expect("tmp");
    let data = tmp.path().join("data");
    let mbox = tmp.path().join("inbox.mbox");
    std::fs::copy(fixture(FIXTURE), &mbox).expect("copy fixture");
    Fresh { tmp, data, mbox }
}

fn run(data: &Path, args: &[&str]) -> Output {
    command(data, args).output().expect("run mbox-viewer")
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// Run with `--json`: exit code, parsed stdout and stderr.
fn json(data: &Path, args: &[&str]) -> (i32, Value, String) {
    let mut with_json = args.to_vec();
    with_json.push("--json");
    let output = run(data, &with_json);
    let value = serde_json::from_slice(&output.stdout).unwrap_or_else(|e| {
        panic!(
            "{args:?}: stdout is not JSON ({e}): {:?} / stderr {}",
            String::from_utf8_lossy(&output.stdout),
            stderr(&output)
        )
    });
    (output.status.code().unwrap_or(-1), value, stderr(&output))
}

/// Successful run with `--json`: the results.
fn results(data: &Path, args: &[&str]) -> Vec<Value> {
    let (code, value, err) = json(data, args);
    assert_eq!(code, 0, "{args:?}: {err}");
    value["results"].as_array().expect("results").clone()
}

fn s(path: &Path) -> &str {
    path.to_str().expect("UTF-8 path")
}

/// The lock of `data` is free and no owner note is left.
fn released(data: &Path) {
    assert!(!data.join(OWNER_FILE).exists(), "owner note left");
    let guard = instance::try_acquire(data, &LockOwner::command_line("--test"));
    assert!(guard.is_ok(), "the lock is still held");
}

/// Reads the stderr of a child line by line until a line contains `needle` (no sleep: the read
/// blocks until the child writes); that line. Panics when the child ends first.
fn read_until(err: &mut BufReader<ChildStderr>, needle: &str) -> String {
    let mut line = String::new();
    loop {
        line.clear();
        let read = err.read_line(&mut line).expect("read stderr");
        assert!(read > 0, "the command ended before writing {needle:?}");
        if line.contains(needle) {
            return line;
        }
    }
}

/// Reads the `--progress json` stderr of a child until the first NDJSON line of the event
/// `event` (for example `indexing-progress`); that line.
fn wait_for_progress_event(err: &mut BufReader<ChildStderr>, event: &str) -> String {
    read_until(err, &format!("\"event\":\"{event}\""))
}

/// The registry file of `data`, as JSON.
fn registry(data: &Path) -> Vec<Value> {
    let bytes = std::fs::read(data.join("mailboxes.json")).expect("read registry");
    let value: Value = serde_json::from_slice(&bytes).expect("registry JSON");
    value.as_array().expect("registry list").clone()
}

fn write_registry(data: &Path, entries: &[Value]) {
    let bytes = serde_json::to_vec_pretty(entries).expect("registry JSON");
    std::fs::write(data.join("mailboxes.json"), bytes).expect("write registry");
}

/// Makes the AI search model look installed in `data` (a manifest and files of the pinned sizes)
/// while its files are zeros: every load fails its checksum, so every preparation for AI search
/// ends `failed`.
fn install_broken_model(data: &Path) {
    use mbox_viewer_lib::model::MODEL_ID;
    use mbox_viewer_lib::model::manifest::{
        Catalog, MANIFEST_FILE, Manifest, ManifestFile, TABLE_FILE, TOKENIZER_FILE, model_dir,
    };
    let dir = model_dir(data);
    std::fs::create_dir_all(&dir).expect("model dir");
    let catalog = Catalog::potion();
    let mut files = Vec::new();
    for (name, pinned) in [
        (TABLE_FILE, &catalog.table),
        (TOKENIZER_FILE, &catalog.tokenizer),
    ] {
        let file = std::fs::File::create(dir.join(name)).expect("model file");
        file.set_len(pinned.size).expect("size");
        files.push(ManifestFile {
            name: name.to_string(),
            size: pinned.size,
            sha256: pinned.sha256.clone(),
        });
    }
    let manifest = Manifest {
        model_id: MODEL_ID.to_string(),
        files,
        installed_at: 1_700_000_000,
        app_version: "0.0.0".to_string(),
        source: "copy".to_string(),
    };
    let bytes = serde_json::to_vec(&manifest).expect("manifest JSON");
    std::fs::write(dir.join(MANIFEST_FILE), bytes).expect("manifest");
}

fn staging_left(data: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(data.join("indexes")) else {
        return Vec::new();
    };
    entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.to_string_lossy().ends_with(".staging"))
        .collect()
}

#[test]
fn index_a_file_then_again_unchanged_without_touching_the_index() {
    let f = fresh();
    let found = results(&f.data, &["--index", s(&f.mbox)]);
    assert_eq!(found.len(), 1, "{found:?}");
    let first = &found[0];
    assert_eq!(first["input"], s(&f.mbox));
    assert_eq!(first["action"], "indexed");
    assert_eq!(first["messages"], 30);
    assert_eq!(first["mailbox"]["status"], "ready");
    assert_eq!(first["mailbox"]["message_count"], 30);
    assert_eq!(first["mailbox"]["name"], "inbox");
    assert!(first.get("error").is_none());
    released(&f.data);

    let id = first["mailbox"]["id"].as_str().expect("id").to_string();
    let index = f.data.join("indexes").join(&id);
    let before = snapshot(&index);
    let again = results(&f.data, &["--index", s(&f.mbox)]);
    assert_eq!(again.len(), 1);
    assert_eq!(again[0]["action"], "unchanged");
    assert_eq!(again[0]["mailbox"]["id"], id.as_str());
    assert_eq!(snapshot(&index), before);

    // Text: the table and the closing sentence.
    let output = run(&f.data, &["--index", s(&f.mbox)]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let text = String::from_utf8(output.stdout).expect("UTF-8");
    let mut lines = text.lines();
    let header: Vec<&str> = lines.next().expect("header").split_whitespace().collect();
    assert_eq!(
        header,
        ["ACTION", "NAME", "STATUS", "MESSAGES", "ERRORS", "PATH"]
    );
    let row = lines.next().expect("row");
    assert!(row.starts_with("unchanged"), "{row}");
    assert!(row.contains("inbox") && row.contains("ready") && row.contains("30"));
    assert!(text.trim_end().ends_with('.'), "{text}");
    assert!(text.contains("1 mailbox unchanged (30 messages)"), "{text}");
    released(&f.data);
}

#[test]
fn two_message_files_make_one_mailbox() {
    let f = fresh();
    let dir = f.tmp.path().join("messages");
    std::fs::create_dir(&dir).expect("dir");
    let a = dir.join("simple.eml");
    let b = dir.join("crlf-bom.eml");
    std::fs::copy(fixture("tests/fixtures/eml/simple.eml"), &a).expect("copy");
    std::fs::copy(fixture("tests/fixtures/eml/crlf-bom.eml"), &b).expect("copy");
    let found = results(&f.data, &["--index", s(&a), s(&b)]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0]["action"], "indexed");
    assert_eq!(found[0]["input"], s(&a));
    assert_eq!(found[0]["mailbox"]["kind"], "folder");
    assert_eq!(found[0]["messages"], 2);
    released(&f.data);
}

#[test]
fn a_zip_opens_every_mailbox_entry_or_the_one_named_by_entry() {
    let f = fresh();
    let zip = f.tmp.path().join("takeout.zip");
    std::fs::copy(
        fixture("tests/fixtures/archives/takeout-two-mailboxes.zip"),
        &zip,
    )
    .expect("copy");
    let found = results(&f.data, &["--index", s(&zip)]);
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found.iter().all(|r| r["action"] == "indexed"));
    assert!(found.iter().all(|r| r["input"] == s(&zip)));
    assert!(found.iter().all(|r| r["mailbox"]["kind"] == "archive_zip"));

    let other = f.tmp.path().join("other-data");
    let one = results(
        &other,
        &["--index", s(&zip), "--entry", "Takeout/Mail/Work.mbox"],
    );
    assert_eq!(one.len(), 1, "{one:?}");
    assert_eq!(one[0]["action"], "indexed");
    assert_eq!(one[0]["mailbox"]["status"], "ready");
    released(&other);
}

#[test]
fn update_reindexes_a_grown_file_and_reports_a_deleted_one_missing() {
    let f = fresh();
    let first = results(&f.data, &["--index", s(&f.mbox)]);
    let id = first[0]["mailbox"]["id"].as_str().expect("id").to_string();

    // One more message at the end of the file.
    let extra = f.tmp.path().join("extra.mbox");
    generated_mbox(&extra, 1);
    let mut bytes = std::fs::read(&f.mbox).expect("read");
    if !bytes.ends_with(b"\n\n") {
        bytes.extend_from_slice(b"\n");
    }
    bytes.extend_from_slice(&std::fs::read(&extra).expect("read extra"));
    std::fs::write(&f.mbox, bytes).expect("append");

    let updated = results(&f.data, &["--update"]);
    assert_eq!(updated.len(), 1, "{updated:?}");
    assert_eq!(updated[0]["action"], "reindexed");
    assert_eq!(updated[0]["input"], id.as_str());
    assert_eq!(updated[0]["messages"], 31);
    assert_eq!(updated[0]["mailbox"]["message_count"], 31);

    let unchanged = results(&f.data, &["--update", &id]);
    assert_eq!(unchanged[0]["action"], "unchanged");

    std::fs::remove_file(&f.mbox).expect("delete");
    let (code, value, err) = json(&f.data, &["--update", "inbox"]);
    assert_eq!(code, 6, "{err}");
    let missing = &value["results"][0];
    assert_eq!(missing["action"], "missing");
    assert_eq!(missing["input"], "inbox");
    assert_eq!(missing["status_reason"], "missing");
    assert_eq!(missing["error"]["code"], "missing");
    assert!(err.contains("inbox: missing: "), "{err}");
    released(&f.data);
}

#[test]
fn reindex_rebuilds_the_index() {
    let env = env();
    let meta = env
        .data
        .join("indexes")
        .join(&env.id)
        .join("mailbox-meta.json");
    let before = std::fs::metadata(&meta)
        .expect("meta")
        .modified()
        .expect("mtime");
    let registry: Value =
        serde_json::from_slice(&std::fs::read(env.data.join("mailboxes.json")).expect("read"))
            .expect("registry");
    let indexed_at = |registry: &Value| {
        registry
            .as_array()
            .expect("list")
            .iter()
            .find(|m| m["id"] == env.id.as_str())
            .and_then(|m| m["indexed_at"].as_i64())
            .expect("indexed_at")
    };
    let old = indexed_at(&registry);

    let found = results(&env.data, &["--reindex", &env.id]);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["action"], "reindexed");
    assert_eq!(found[0]["messages"], 30);
    let after = std::fs::metadata(&meta)
        .expect("meta")
        .modified()
        .expect("mtime");
    assert!(after > before, "the index was not rebuilt");
    let registry: Value =
        serde_json::from_slice(&std::fs::read(env.data.join("mailboxes.json")).expect("read"))
            .expect("registry");
    assert!(indexed_at(&registry) >= old);
    released(&env.data);
}

#[test]
fn remove_needs_yes_then_sets_the_annotations_aside() {
    let env = env();
    let before = snapshot(&env.data);
    let (code, err) = env.fails(&["--remove", &env.id]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("--yes"), "{err}");
    assert!(err.contains("gmail-takeout-sample"), "{err}");
    assert!(err.contains("30 messages"), "{err}");
    assert!(err.contains("tags and folders"), "{err}");
    assert_eq!(snapshot(&env.data), before);

    let found = results(&env.data, &["--remove", &env.id, "--yes"]);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["action"], "removed");
    assert_eq!(found[0]["mailbox"]["id"], env.id.as_str());
    assert!(!env.data.join("indexes").join(&env.id).exists());
    let removed: Vec<String> = std::fs::read_dir(env.data.join("annotations/removed"))
        .expect("annotations set aside")
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        removed.iter().any(|n| n.starts_with(&env.id)),
        "{removed:?}"
    );
    let list = env.json(&["--list-mailboxes"]);
    assert_eq!(list["mailboxes"].as_array().map(Vec::len), Some(1));
    released(&env.data);
}

#[test]
fn an_unknown_mailbox_starts_nothing() {
    let env = env();
    let before = snapshot(&env.data);
    for args in [
        &["--update", "nothing-like-this"][..],
        &["--reindex", "nothing-like-this"],
        &["--remove", "nothing-like-this", "--yes"],
        &["--embed", "nothing-like-this"],
    ] {
        let (code, err) = env.fails(args);
        assert_eq!(code, 1, "{args:?}: {err}");
        assert!(err.contains("nothing-like-this"), "{err}");
    }
    assert_eq!(snapshot(&env.data), before);
}

#[test]
fn a_path_that_does_not_exist_fails_while_the_other_one_is_indexed() {
    let f = fresh();
    let absent = f.tmp.path().join("absent.mbox");
    let (code, value, err) = json(&f.data, &["--index", s(&absent), s(&f.mbox)]);
    assert_eq!(code, 6, "{err}");
    let found = value["results"].as_array().expect("results");
    assert_eq!(found.len(), 2, "{found:?}");
    let failed = found
        .iter()
        .find(|r| r["input"] == s(&absent))
        .expect("missing entry");
    assert_eq!(failed["action"], "missing");
    assert!(failed["mailbox"].is_null());
    assert_eq!(failed["error"]["code"], "missing");
    let message = failed["error"]["message"].as_str().expect("message");
    assert!(message.contains(s(&absent)), "{message}");
    let indexed = found
        .iter()
        .find(|r| r["input"] == s(&f.mbox))
        .expect("indexed entry");
    assert_eq!(indexed["action"], "indexed");
    assert!(err.contains(&format!("{}: missing: ", s(&absent))), "{err}");
    released(&f.data);
}

#[test]
fn paths_that_all_do_not_exist_are_missing_without_a_session() {
    let f = fresh();
    let absent = f.tmp.path().join("absent.mbox");
    let (code, value, err) = json(&f.data, &["--index", s(&absent)]);
    assert_eq!(code, 6, "{err}");
    let found = value["results"].as_array().expect("results");
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0]["action"], "missing");
    assert_eq!(found[0]["error"]["code"], "missing");
    assert!(err.contains(&format!("{}: missing: ", s(&absent))), "{err}");
    // No session: the data folder was not even created.
    assert!(!f.data.exists());
}

#[test]
fn embed_without_the_model_is_refused() {
    let env = env();
    let (code, err) = env.fails(&["--embed"]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("model_not_installed"), "{err}");
    released(&env.data);
}

#[test]
fn every_command_is_refused_while_the_app_holds_the_data_folder() {
    let env = env();
    let guard = hold_lock(&env.data, OwnerKind::App);
    let before = snapshot(&env.data);
    let mbox = s(&env.mbox).to_string();
    for args in [
        vec!["--index", mbox.as_str()],
        vec!["--update"],
        vec!["--reindex", env.id.as_str()],
        vec!["--remove", env.id.as_str(), "--yes"],
        vec!["--embed"],
    ] {
        let (code, err) = env.fails(&args);
        assert_eq!(code, 5, "{args:?}: {err}");
        assert!(err.contains("Mbox Viewer (process"), "{args:?}: {err}");
        assert_eq!(snapshot(&env.data), before, "{args:?}");
    }
    let (_, err) = env.fails(&["--index", mbox.as_str()]);
    assert!(
        err.contains("To open the file in the running app instead"),
        "{err}"
    );
    drop(guard);
}

#[test]
fn wait_starts_once_the_app_releases_the_data_folder() {
    let env = env();
    let guard = hold_lock(&env.data, OwnerKind::App);
    let mut child = spawn(&env.data, &["--update", "--wait", "30s", "--json"]);
    let mut err = BufReader::new(child.stderr.take().expect("stderr"));
    let line = read_until(&mut err, "waiting for");
    assert!(line.contains("Mbox Viewer (process"), "{line}");
    drop(guard);
    let mut rest = String::new();
    std::io::Read::read_to_string(&mut err, &mut rest).expect("stderr");
    let output = child.wait_with_output().expect("wait");
    assert_eq!(output.status.code(), Some(0), "{rest}");
    let value: Value = serde_json::from_slice(&output.stdout).expect("JSON");
    let found = value["results"].as_array().expect("results");
    assert_eq!(found.len(), 2);
    assert!(
        found.iter().all(|r| r["action"] == "unchanged"),
        "{found:?}"
    );
    released(&env.data);
}

#[test]
fn update_with_wait_processes_the_mailboxes_registered_once_the_lock_is_taken() {
    let env = env();
    // A third mailbox, indexed, then left out of the list: the app "adds" it during the wait.
    let without_third = registry(&env.data);
    assert_eq!(without_third.len(), 2);
    let third = env._tmp.path().join("third.mbox");
    std::fs::copy(fixture(FIXTURE), &third).expect("copy");
    // A state that starts empty: it writes a list holding the third mailbox only.
    let state = mbox_viewer_lib::state::AppState::new(env.data.clone());
    let third_id = common::open_indexed(&state, &third);
    drop(state);
    let third_entry = registry(&env.data)
        .into_iter()
        .find(|m| m["id"] == third_id.as_str())
        .expect("third entry");
    write_registry(&env.data, &without_third);

    let guard = hold_lock(&env.data, OwnerKind::App);
    let mut child = spawn(&env.data, &["--update", "--wait", "30s", "--json"]);
    let mut err = BufReader::new(child.stderr.take().expect("stderr"));
    read_until(&mut err, "waiting for");
    // While the command waits, the app removes the copy and adds the third mailbox.
    let mut during: Vec<Value> = without_third
        .into_iter()
        .filter(|m| m["id"] != env.copy_id.as_str())
        .collect();
    during.push(third_entry);
    write_registry(&env.data, &during);
    drop(guard);

    let mut rest = String::new();
    std::io::Read::read_to_string(&mut err, &mut rest).expect("stderr");
    let output = child.wait_with_output().expect("wait");
    assert_eq!(output.status.code(), Some(0), "{rest}");
    let value: Value = serde_json::from_slice(&output.stdout).expect("JSON");
    let found = value["results"].as_array().expect("results");
    let ids: Vec<&str> = found
        .iter()
        .map(|r| r["mailbox"]["id"].as_str().expect("id"))
        .collect();
    assert_eq!(ids.len(), 2, "{found:?}");
    assert!(ids.contains(&env.id.as_str()), "{found:?}");
    assert!(ids.contains(&third_id.as_str()), "{found:?}");
    assert!(
        found.iter().all(|r| r["action"] == "unchanged"),
        "{found:?}"
    );
    assert!(!rest.contains(&env.copy_id), "{rest}");
    released(&env.data);
}

#[test]
fn remove_with_wait_resolves_its_names_once_the_lock_is_taken() {
    let env = env();
    let guard = hold_lock(&env.data, OwnerKind::App);
    let mut child = spawn(
        &env.data,
        &["--remove", &env.copy_id, "--yes", "--wait", "30s", "--json"],
    );
    let mut err = BufReader::new(child.stderr.take().expect("stderr"));
    read_until(&mut err, "waiting for");
    // The app removes the mailbox while the command waits.
    let left: Vec<Value> = registry(&env.data)
        .into_iter()
        .filter(|m| m["id"] != env.copy_id.as_str())
        .collect();
    write_registry(&env.data, &left);
    drop(guard);
    let mut rest = String::new();
    std::io::Read::read_to_string(&mut err, &mut rest).expect("stderr");
    let output = child.wait_with_output().expect("wait");
    // The same answer as without --wait: an unknown mailbox, nothing done.
    assert_eq!(output.status.code(), Some(1), "{rest}");
    assert!(output.stdout.is_empty());
    assert!(rest.contains(&env.copy_id), "{rest}");
    assert_eq!(registry(&env.data).len(), 1);
    assert!(env.data.join("indexes").join(&env.id).exists());
    released(&env.data);
}

#[test]
fn remove_says_a_shared_mailbox_stops_being_shared() {
    let env = env();
    let output = env.run(&["--share", &env.id]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let (code, err) = env.fails(&["--remove", &env.id]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("no longer shared with AI assistants"), "{err}");
    assert!(err.contains("--share"), "{err}");
    let (code, err) = env.fails(&["--remove", &env.copy_id]);
    assert_eq!(code, 2, "{err}");
    assert!(!err.contains("AI assistants"), "{err}");
}

#[test]
fn a_failed_preparation_for_ai_search_exits_6() {
    let f = fresh();
    install_broken_model(&f.data);
    let (code, value, err) = json(&f.data, &["--index", s(&f.mbox)]);
    assert_eq!(code, 6, "{err}");
    let row = &value["results"][0];
    assert_eq!(row["action"], "indexed", "{value}");
    assert_eq!(row["mailbox"]["status"], "ready");
    assert_eq!(row["ai_search"]["state"], "failed", "{value}");
    assert_eq!(row["ai_search"]["error"]["code"], "internal", "{value}");
    assert!(row["ai_search"]["error"]["message"].is_string(), "{value}");
    assert!(row.get("error").is_none(), "{value}");
    assert!(
        err.contains("preparing \"inbox\" for AI search failed"),
        "{err}"
    );
    released(&f.data);

    // --no-embed: no preparation, no ai_search key, exit 0.
    let (code, value, err) = json(&f.data, &["--reindex", "inbox", "--no-embed"]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(value["results"][0]["action"], "reindexed");
    assert!(value["results"][0].get("ai_search").is_none(), "{value}");
    released(&f.data);
}

#[test]
fn a_wrong_entry_of_a_registered_zip_reports_only_the_failure() {
    let f = fresh();
    let zip = f.tmp.path().join("takeout.zip");
    std::fs::copy(
        fixture("tests/fixtures/archives/takeout-two-mailboxes.zip"),
        &zip,
    )
    .expect("copy");
    let found = results(&f.data, &["--index", s(&zip)]);
    assert_eq!(found.len(), 2, "{found:?}");
    let (code, value, err) = json(&f.data, &["--index", s(&zip), "--entry", "Nothing.mbox"]);
    assert_eq!(code, 6, "{err}");
    let found = value["results"].as_array().expect("results");
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0]["action"], "failed");
    assert_eq!(found[0]["input"], s(&zip));
    assert!(found[0]["mailbox"].is_null());
    released(&f.data);
}

#[cfg(unix)]
#[test]
fn an_interrupt_cancels_the_indexing_cleanly() {
    let f = fresh();
    let big = f.tmp.path().join("big.mbox");
    // Large enough that the job has seconds left after its first progress event (about 0.8 s
    // for 20,000 messages in a debug build), so the signal always lands while it runs.
    generated_mbox(&big, 120_000);
    let mut child = spawn(&f.data, &["--index", s(&big), "--progress", "json"]);
    let mut err = BufReader::new(child.stderr.take().expect("stderr"));
    wait_for_progress_event(&mut err, "indexing-progress");
    let pid = libc::pid_t::try_from(child.id()).expect("pid");
    // SAFETY: sends SIGINT to the child process started above, which is still running (its
    // stderr is open).
    let sent = unsafe { libc::kill(pid, libc::SIGINT) };
    assert_eq!(sent, 0, "kill");
    let mut rest = String::new();
    std::io::Read::read_to_string(&mut err, &mut rest).expect("stderr");
    let output = child.wait_with_output().expect("wait");
    assert_eq!(output.status.code(), Some(130), "{rest}");
    assert!(output.stdout.is_empty());
    assert!(rest.contains("interrupted: "), "{rest}");
    let line = rest
        .lines()
        .find(|l| l.contains("interrupted: "))
        .expect("interrupted line");
    assert!(line.contains("indexing of \"big\" was cancelled"), "{line}");
    let list = command(&f.data, &["--list-mailboxes", "--json"])
        .output()
        .expect("list");
    let list: Value = serde_json::from_slice(&list.stdout).expect("JSON");
    assert_ne!(list["mailboxes"][0]["status"], "ready", "{list}");
    assert!(
        staging_left(&f.data).is_empty(),
        "{:?}",
        staging_left(&f.data)
    );
    released(&f.data);
}
