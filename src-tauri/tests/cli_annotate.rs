//! Command line tag and folder commands (annotation class, spec
//! `docs/superpowers/specs/2026-12-06-cli-complete-design.md` sections 4.5, 5.2, 7 and 8): the
//! built binary is run with the debug-only `--data-dir` on the indexed Gmail Takeout fixture
//! (tag "urgent" on messages 0 and 1, static folder "Invoices", dynamic folder "Urgent ones" on
//! `tag:urgent`). Every command in text and JSON, the four selections, `--dry-run`, `--yes`, the
//! exit codes, the coexistence with a running app and with parallel commands, and no instance
//! lock ever touched.

mod common;

use std::io::Write as _;
use std::process::Stdio;

use common::{Env, env, hold_lock, snapshot};
use mbox_viewer_lib::annotations::{AnnotationStore, lock_file};
use mbox_viewer_lib::state::AppState;
use mbox_viewer_lib::state::instance::{OWNER_FILE, OwnerKind};
use serde_json::Value;

/// Number of messages of the main mailbox matching `query`.
fn count(env: &Env, query: &str) -> u64 {
    env.json(&["--search", &env.id, query])["total"]
        .as_u64()
        .expect("total")
}

/// The `--tags-and-folders` document of the main mailbox.
fn annotations(env: &Env) -> Value {
    env.json(&["--tags-and-folders", &env.id])
}

/// The tag or folder named `name` in `list` (`tags` or `folders`) of `--tags-and-folders`.
fn item(env: &Env, list: &str, name: &str) -> Option<Value> {
    annotations(env)[list]
        .as_array()
        .expect("list")
        .iter()
        .find(|t| t["name"] == name)
        .cloned()
}

/// Bytes of the annotation file of the main mailbox.
fn annotation_bytes(env: &Env) -> Vec<u8> {
    std::fs::read(AnnotationStore::path_for(&env.data, &env.id)).expect("annotations file")
}

/// The instance lock and its owner note were never created.
fn no_instance_lock(env: &Env) {
    assert!(!env.data.join(".lock").exists(), "instance lock created");
    assert!(!env.data.join(OWNER_FILE).exists(), "owner note created");
}

#[test]
fn tags_are_created_updated_and_deleted_in_text_and_json() {
    let env = env();

    // Created once, then found by name (any case): created false, nothing written.
    let created = env.json(&["--create-tag", &env.id, "Todo"]);
    assert_eq!(created["created"], true);
    assert_eq!(created["tag"]["name"], "Todo");
    // Default colour: the number of tags modulo 16 (one tag existed).
    assert_eq!(created["tag"]["color"], 1);
    let tag_id = created["tag"]["id"].as_str().expect("id").to_string();
    assert!(tag_id.starts_with("t_"));
    let bytes = annotation_bytes(&env);
    let again = env.json(&["--create-tag", &env.id, "todo", "--color", "red"]);
    assert_eq!(again["created"], false);
    assert_eq!(again["tag"]["id"], tag_id.as_str());
    assert_eq!(again["tag"]["color"], 1);
    assert_eq!(annotation_bytes(&env), bytes);
    let text = env.ok(&[
        "--create-tag",
        "gmail-takeout-sample",
        "Later",
        "--color",
        "blue",
    ]);
    assert_eq!(text, "Created the tag \"Later\".\n");
    assert_eq!(item(&env, "tags", "Later").expect("later")["color"], 10);
    let text = env.ok(&["--create-tag", &env.id, "later"]);
    assert_eq!(
        text,
        "The tag \"Later\" already exists; nothing was changed.\n"
    );

    // Update: rename and recolour, by id or by name; the list item comes back.
    let updated = env.json(&[
        "--update-tag",
        &env.id,
        &tag_id,
        "--name",
        "Follow up",
        "--color",
        "green",
    ]);
    assert_eq!(updated["tag"]["id"], tag_id.as_str());
    assert_eq!(updated["tag"]["name"], "Follow up");
    assert_eq!(updated["tag"]["color"], 5);
    assert_eq!(updated["tag"]["count"], 0);
    let text = env.ok(&["--update-tag", &env.id, "FOLLOW UP", "--name", "Follow-up"]);
    assert_eq!(text, "Updated the tag \"Follow-up\".\n");
    let urgent = env.json(&["--update-tag", &env.id, "urgent", "--color", "0"]);
    assert_eq!(urgent["tag"]["count"], 2);

    // Conflicts and unknown tags exit 1; name rules exit 2; nothing is written.
    let bytes = annotation_bytes(&env);
    let (code, err) = env.fails(&["--update-tag", &env.id, "Later", "--name", "URGENT"]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("tag_exists"), "{err}");
    let (code, err) = env.fails(&["--update-tag", &env.id, "nope", "--color", "1"]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("tag_not_found"), "{err}");
    for (name, code_name) in [
        ("   ", "name_empty"),
        ("say \"hi\"", "name_quotes"),
        ("t_abc123", "name_reserved"),
    ] {
        let (code, err) = env.fails(&["--create-tag", &env.id, name]);
        assert_eq!(code, 2, "{name}: {err}");
        assert!(err.contains(code_name), "{name}: {err}");
    }
    let (code, err) = env.fails(&["--update-tag", &env.id, "Later", "--name", "a\u{7}b"]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("name_control_chars"), "{err}");
    assert_eq!(annotation_bytes(&env), bytes);

    // Delete: without --yes, exit 2 with what would be lost and nothing changed.
    let before = snapshot(&env.data);
    let (code, err) = env.fails(&["--delete-tag", &env.id, "urgent"]);
    assert_eq!(code, 2, "{err}");
    assert!(
        err.contains(
            "--delete-tag would remove the tag \"urgent\" from 2 messages. Run the command again \
             with --yes to confirm."
        ),
        "{err}"
    );
    assert_eq!(snapshot(&env.data), before);
    let (code, err) = env.fails(&["--delete-tag", &env.id, "missing", "--yes"]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("tag_not_found"), "{err}");
    let deleted = env.json(&["--delete-tag", &env.id, "urgent", "--yes"]);
    assert_eq!(deleted["deleted"], true);
    assert_eq!(deleted["tag"]["name"], "urgent");
    assert_eq!(deleted["tag"]["count"], 2);
    assert!(item(&env, "tags", "urgent").is_none());
    assert_eq!(count(&env, "tag:urgent"), 0);
    let text = env.ok(&["--delete-tag", &env.id, "Later", "--yes"]);
    assert_eq!(text, "Deleted the tag \"Later\" (it was on no message).\n");
    no_instance_lock(&env);
}

#[test]
fn bulk_tags_take_every_selection_and_a_dry_run_changes_nothing() {
    let env = env();
    env.ok(&["--create-tag", &env.id, "review"]);

    // --ids: unknown ids are reported, the known ones tagged; the search sees the tag.
    let tagged = env.json(&["--add-tag", &env.id, "review", "--ids", "2,3,999"]);
    assert_eq!(tagged["updated"], 2);
    assert_eq!(tagged["matched"], 2);
    assert_eq!(tagged["unknown_ids"], serde_json::json!([999]));
    assert_eq!(count(&env, "tag:review"), 2);
    // Idempotent: nothing more to change.
    let again = env.json(&["--add-tag", &env.id, "review", "--ids", "2,3"]);
    assert_eq!(again["updated"], 0);
    assert_eq!(again["matched"], 2);
    let output = env.run(&["--add-tag", &env.id, "review", "--ids", "4,1000"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "Tagged 1 message with \"review\".\n"
    );
    assert!(String::from_utf8_lossy(&output.stderr).contains("1000"));

    // --query, with tag: resolved: the two urgent messages, both tags at once.
    env.ok(&["--create-tag", &env.id, "second"]);
    let text = env.ok(&[
        "--add-tag",
        &env.id,
        "review",
        "second",
        "--query",
        "tag:urgent",
    ]);
    assert_eq!(
        text, "Tagged 2 messages with \"review\" and \"second\".\n",
        "{text}"
    );
    assert_eq!(count(&env, "tag:review"), 5);
    assert_eq!(count(&env, "tag:second"), 2);

    // --folder: the members of a folder (the dynamic "Urgent ones" here).
    let removed = env.json(&["--remove-tag", &env.id, "second", "--folder", "Urgent ones"]);
    assert_eq!(removed["updated"], 2);
    assert_eq!(removed["matched"], 2);
    assert_eq!(count(&env, "tag:second"), 0);

    // --ids - from standard input.
    let output = env.run_with_stdin(
        &["--add-tag", &env.id, "second", "--ids", "-", "--json"],
        b"5\n6, 7 8\n",
    );
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let from_stdin: Value = serde_json::from_slice(&output.stdout).expect("JSON");
    assert_eq!(from_stdin["updated"], 4);
    assert_eq!(count(&env, "tag:second"), 4);

    // --dry-run: the count, and the data folder byte for byte as it was.
    let before = snapshot(&env.data);
    let dry = env.json(&[
        "--add-tag",
        &env.id,
        "review",
        "--query",
        "subject:atlas",
        "--dry-run",
    ]);
    assert_eq!(dry["matched"], 8);
    assert_eq!(dry["dry_run"], true);
    assert_eq!(dry["unknown_ids"], serde_json::json!([]));
    assert!(dry.get("updated").is_none());
    let text = env.ok(&[
        "--remove-tag",
        &env.id,
        "review",
        "--query",
        "subject:atlas",
        "--dry-run",
    ]);
    assert_eq!(text, "8 messages match; nothing was changed (--dry-run).\n");
    assert_eq!(snapshot(&env.data), before);

    // A query that matches nothing is a no-op; unknown tags and all-unknown ids exit 1.
    let none = env.json(&["--add-tag", &env.id, "review", "--query", "subject:zzzzzz"]);
    assert_eq!(none["updated"], 0);
    assert_eq!(none["matched"], 0);
    let (code, err) = env.fails(&["--add-tag", &env.id, "nope", "--ids", "1"]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("tag_not_found"), "{err}");
    let (code, err) = env.fails(&["--add-tag", &env.id, "review", "--ids", "900,901"]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("none of the given ids"), "{err}");
    let (code, err) = env.fails(&["--add-tag", &env.id, "review", "--folder", "Nope"]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("folder_not_found"), "{err}");
    assert_eq!(snapshot(&env.data), before);

    let text = env.ok(&["--remove-tag", &env.id, "review", "--ids", "2,3"]);
    assert_eq!(text, "Took \"review\" off 2 messages.\n");
    no_instance_lock(&env);
}

#[test]
fn folders_are_created_filed_and_deleted_in_text_and_json() {
    let env = env();

    // --create-folder: idempotent by name; --query records the query and files its matches.
    let created = env.json(&[
        "--create-folder",
        &env.id,
        "Atlas",
        "--query",
        "subject:atlas",
    ]);
    assert_eq!(created["created"], true);
    assert_eq!(created["folder"]["name"], "Atlas");
    assert_eq!(created["folder"]["query"], "subject:atlas");
    assert_eq!(created["added"], 8);
    assert_eq!(count(&env, "folder:Atlas"), 8);
    let again = env.json(&["--create-folder", &env.id, "atlas"]);
    assert_eq!(again["created"], false);
    assert_eq!(again["folder"]["id"], created["folder"]["id"]);
    assert!(again.get("added").is_none());
    let text = env.ok(&["--create-folder", &env.id, "Later"]);
    assert_eq!(text, "Created the folder \"Later\".\n");
    let text = env.ok(&[
        "--create-folder",
        &env.id,
        "Kickoff",
        "--query",
        "subject:kickoff",
    ]);
    assert_eq!(
        text,
        "Created the folder \"Kickoff\" and filed 4 messages in it.\n"
    );

    // --rename-folder: the list item; conflicts exit 1, name rules exit 2.
    let renamed = env.json(&["--rename-folder", &env.id, "Later", "Someday"]);
    assert_eq!(renamed["folder"]["name"], "Someday");
    assert_eq!(renamed["folder"]["kind"], "static");
    assert_eq!(renamed["folder"]["count"], 0);
    let text = env.ok(&["--rename-folder", &env.id, "someday", "Some day"]);
    assert_eq!(text, "Renamed the folder \"Someday\" to \"Some day\".\n");
    let (code, err) = env.fails(&["--rename-folder", &env.id, "Some day", "invoices"]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("folder_exists"), "{err}");
    let (code, err) = env.fails(&["--rename-folder", &env.id, "Some day", "f_00aa11"]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("name_reserved"), "{err}");

    // --add-to-folder and --remove-from-folder with each selection.
    let added = env.json(&[
        "--add-to-folder",
        &env.id,
        "Some day",
        "--ids",
        "10,11,12345",
    ]);
    assert_eq!(added["updated"], 2);
    assert_eq!(added["unknown_ids"], serde_json::json!([12345]));
    let text = env.ok(&[
        "--add-to-folder",
        &env.id,
        "Some day",
        "--folder",
        "Kickoff",
    ]);
    assert_eq!(text, "Filed 4 messages in \"Some day\".\n");
    let text = env.ok(&[
        "--add-to-folder",
        &env.id,
        "Some day",
        "--query",
        "subject:holiday",
    ]);
    assert_eq!(text, "Filed 2 messages in \"Some day\".\n");
    assert_eq!(count(&env, "folder:\"Some day\""), 8);
    let output = env.run_with_stdin(
        &[
            "--remove-from-folder",
            &env.id,
            "Some day",
            "--ids",
            "-",
            "--json",
        ],
        b"10 11",
    );
    assert_eq!(output.status.code(), Some(0));
    let out: Value = serde_json::from_slice(&output.stdout).expect("JSON");
    assert_eq!(out["updated"], 2);
    let before = snapshot(&env.data);
    let dry = env.json(&[
        "--remove-from-folder",
        &env.id,
        "Some day",
        "--query",
        "subject:kickoff",
        "--dry-run",
    ]);
    assert_eq!(dry["matched"], 4);
    assert_eq!(snapshot(&env.data), before);
    let text = env.ok(&[
        "--remove-from-folder",
        &env.id,
        "Some day",
        "--query",
        "subject:kickoff",
    ]);
    assert_eq!(text, "Took 4 messages out of \"Some day\".\n");
    assert_eq!(count(&env, "folder:\"Some day\""), 2);
    let before = snapshot(&env.data);

    // A dynamic folder's membership cannot be edited (exit 1, nothing written).
    let (code, err) = env.fails(&["--add-to-folder", &env.id, "Urgent ones", "--ids", "3"]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("dynamic_folder_not_editable"), "{err}");
    let (code, err) = env.fails(&[
        "--remove-from-folder",
        &env.id,
        "Urgent ones",
        "--ids",
        "0",
        "--dry-run",
    ]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("dynamic_folder_not_editable"), "{err}");
    assert_eq!(snapshot(&env.data), before);

    // --delete-folder: --yes required; the messages stay in the mailbox.
    let (code, err) = env.fails(&["--delete-folder", &env.id, "Atlas"]);
    assert_eq!(code, 2, "{err}");
    assert!(
        err.contains("--delete-folder would delete the folder \"Atlas\", which holds 8 messages"),
        "{err}"
    );
    assert!(err.contains("--yes"), "{err}");
    assert_eq!(snapshot(&env.data), before);
    let deleted = env.json(&["--delete-folder", &env.id, "Atlas", "--yes"]);
    assert_eq!(deleted["deleted"], true);
    assert_eq!(deleted["folder"]["name"], "Atlas");
    assert_eq!(deleted["folder"]["count"], 8);
    assert!(item(&env, "folders", "Atlas").is_none());
    assert_eq!(count(&env, "subject:atlas"), 8);
    let text = env.ok(&["--delete-folder", &env.id, "Kickoff", "--yes"]);
    assert_eq!(
        text,
        "Deleted the folder \"Kickoff\" (it held 4 messages).\n"
    );
    let (code, err) = env.fails(&["--delete-folder", &env.id, "Kickoff", "--yes"]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("folder_not_found"), "{err}");
    no_instance_lock(&env);
}

#[test]
fn dynamic_folders_are_created_changed_and_refreshed() {
    let env = env();

    let created = env.json(&[
        "--create-dynamic-folder",
        &env.id,
        "Holidays",
        "--query",
        "subject:holiday",
    ]);
    assert_eq!(created["folder"]["name"], "Holidays");
    assert_eq!(created["folder"]["kind"], "dynamic");
    assert_eq!(created["folder"]["query"], "subject:holiday");
    assert_eq!(created["folder"]["count"], 2);
    assert!(created["folder"].get("stale").is_none());
    // Same name and query: nothing changes; another query is a conflict (exit 1).
    let bytes = annotation_bytes(&env);
    let again = env.json(&[
        "--create-dynamic-folder",
        &env.id,
        "holidays",
        "--query",
        " subject:holiday ",
    ]);
    assert_eq!(again["folder"]["id"], created["folder"]["id"]);
    assert_eq!(annotation_bytes(&env), bytes);
    let (code, err) = env.fails(&[
        "--create-dynamic-folder",
        &env.id,
        "Holidays",
        "--query",
        "subject:dinner",
    ]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("folder_exists"), "{err}");
    // Query rules exit 2.
    let (code, err) = env.fails(&[
        "--create-dynamic-folder",
        &env.id,
        "Loop",
        "--query",
        "folder:Loop",
    ]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("dynamic_folder_self_reference"), "{err}");
    let text = env.ok(&[
        "--create-dynamic-folder",
        &env.id,
        "Dinners",
        "--query",
        "subject:dinner",
    ]);
    assert_eq!(
        text,
        "Created the dynamic folder \"Dinners\" (3 messages).\n"
    );

    // --set-folder-query: refreshed at once; a static folder exits 1.
    let changed = env.json(&[
        "--set-folder-query",
        &env.id,
        "Holidays",
        "--query",
        "subject:kickoff",
    ]);
    assert_eq!(changed["folder"]["query"], "subject:kickoff");
    assert_eq!(changed["folder"]["count"], 4);
    assert_eq!(count(&env, "folder:Holidays"), 4);
    let text = env.ok(&[
        "--set-folder-query",
        &env.id,
        "Holidays",
        "--query",
        "subject:holiday",
    ]);
    assert_eq!(
        text,
        "Changed the query of the dynamic folder \"Holidays\" (2 messages).\n"
    );
    let (code, err) = env.fails(&[
        "--set-folder-query",
        &env.id,
        "Invoices",
        "--query",
        "subject:x",
    ]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("folder_not_dynamic"), "{err}");

    // "Urgent ones" (tag:urgent) is stale once the tag changes; --refresh-folders brings it up to
    // date, with or without naming it.
    env.ok(&["--add-tag", &env.id, "urgent", "--ids", "5"]);
    let stale = item(&env, "folders", "Urgent ones").expect("urgent ones");
    assert_eq!(stale["stale"], true);
    assert_eq!(stale["count"], 2);
    let refreshed = env.json(&["--refresh-folders", &env.id]);
    let folders = refreshed["folders"].as_array().expect("folders");
    assert_eq!(folders.len(), 1, "{refreshed}");
    assert_eq!(folders[0]["name"], "Urgent ones");
    assert_eq!(folders[0]["count"], 3);
    assert!(folders[0].get("stale").is_none());
    let text = env.ok(&["--refresh-folders", &env.id]);
    assert_eq!(
        text,
        "Every dynamic folder is up to date; nothing was changed.\n"
    );
    let text = env.ok(&["--refresh-folders", &env.id, "Urgent ones", "dinners"]);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 3, "{text}");
    assert!(
        lines[0].starts_with("KIND") && lines[0].contains("COUNT"),
        "{text}"
    );
    assert!(lines[1].starts_with("dynamic  Urgent ones"), "{text}");
    assert!(lines[2].starts_with("dynamic  Dinners"), "{text}");
    let (code, err) = env.fails(&["--refresh-folders", &env.id, "Invoices"]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("folder_not_dynamic"), "{err}");
    let (code, err) = env.fails(&["--refresh-folders", &env.id, "Nope"]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("folder_not_found"), "{err}");
    no_instance_lock(&env);
}

#[test]
fn a_corrupt_annotations_file_is_refused_and_kept_byte_for_byte() {
    let env = env();
    let path = AnnotationStore::path_for(&env.data, &env.id);
    std::fs::write(&path, b"{ not json").expect("corrupt");
    let before = snapshot(&env.data);
    for args in [
        vec!["--create-tag", &env.id, "x"],
        vec!["--add-tag", &env.id, "urgent", "--ids", "1"],
        vec!["--delete-folder", &env.id, "Invoices", "--yes"],
        vec!["--refresh-folders", &env.id],
    ] {
        let (code, err) = env.fails(&args);
        assert_eq!(code, 1, "{args:?}: {err}");
        assert!(err.contains("cannot be read"), "{args:?}: {err}");
    }
    assert_eq!(std::fs::read(&path).expect("file"), b"{ not json");
    assert_eq!(snapshot(&env.data), before);
}

/// The mailbox is removed from `mailboxes.json` after the command resolved it and before it
/// writes: the registry recheck under the annotations lock refuses the write.
#[test]
fn a_mailbox_removed_before_the_write_is_refused() {
    let env = env();
    let path = AnnotationStore::path_for(&env.data, &env.id);
    let before = std::fs::read(&path).expect("annotations");
    // Held by the test: the command stops at its transaction.
    let lock = lock_file(&path).expect("annotations lock");
    let mut child = env
        .command(&["--add-tag", &env.id, "urgent", "--ids", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn");
    // The ids are read after the mailbox is resolved; an input much larger than a pipe buffer
    // is only written once the command reads it, so the registry was read before the change.
    let mut input = child.stdin.take().expect("stdin");
    let mut payload = b"5".to_vec();
    payload.extend(std::iter::repeat_n(b' ', 4 * 1024 * 1024));
    input.write_all(&payload).expect("write ids");
    drop(input);
    let registry = env.data.join("mailboxes.json");
    let entries: Vec<Value> =
        serde_json::from_slice(&std::fs::read(&registry).expect("registry")).expect("JSON");
    let kept: Vec<Value> = entries
        .into_iter()
        .filter(|m| m["id"] != env.id.as_str())
        .collect();
    std::fs::write(&registry, serde_json::to_vec(&kept).expect("JSON")).expect("rewrite");
    drop(lock);
    let output = child.wait_with_output().expect("wait");
    let err = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{err}");
    assert!(output.stdout.is_empty());
    assert!(err.contains("was removed"), "{err}");
    assert_eq!(std::fs::read(&path).expect("annotations"), before);
}

/// The app runs (instance lock held, its own `AppState`): the commands still write, the app
/// sees their changes at its next read, and its own writes between two commands are kept.
#[test]
fn annotation_commands_work_while_the_app_runs() {
    let env = env();
    let guard = hold_lock(&env.data, OwnerKind::App);
    let state = AppState::load(env.data.clone());
    let before = state.get_annotations(&env.id).expect("view");
    assert_eq!(before.tags.len(), 1);

    let others = snapshot(&env.data);
    env.ok(&["--create-tag", &env.id, "cli"]);
    env.ok(&["--add-tag", &env.id, "cli", "--ids", "3,4"]);
    // Only the annotation file changed.
    let after = snapshot(&env.data);
    let changed: Vec<_> = after
        .iter()
        .filter(|(path, meta)| others.get(*path) != Some(meta))
        .map(|(path, _)| path.clone())
        .collect();
    assert_eq!(
        changed,
        [std::path::PathBuf::from("annotations").join(format!("{}.json", env.id))]
    );
    let view = state.get_annotations(&env.id).expect("view");
    let cli = view.tags.iter().find(|t| t.name == "cli").expect("cli tag");
    assert_eq!(cli.count, 2);

    // A write by the app between two command line writes is kept.
    let app_view = state.create_tag(&env.id, "from app", 2).expect("app tag");
    assert!(app_view.tags.iter().any(|t| t.name == "from app"));
    env.ok(&["--add-tag", &env.id, "from app", "--ids", "6"]);
    env.ok(&["--create-folder", &env.id, "From the command line"]);
    let view = state.get_annotations(&env.id).expect("view");
    let app_tag = view
        .tags
        .iter()
        .find(|t| t.name == "from app")
        .expect("app tag kept");
    assert_eq!(app_tag.count, 1);
    assert!(
        view.folders
            .iter()
            .any(|f| f.name == "From the command line")
    );
    drop(state);
    drop(guard);
    assert!(!env.data.join(OWNER_FILE).exists());
}

#[test]
fn parallel_commands_adding_different_tags_all_persist() {
    let env = env();
    let names: Vec<String> = (0..8).map(|i| format!("parallel {i}")).collect();
    for name in &names {
        env.ok(&["--create-tag", &env.id, name]);
    }
    let children: Vec<_> = names
        .iter()
        .map(|name| env.spawn(&["--add-tag", &env.id, name, "--ids", "9,10"]))
        .collect();
    for child in children {
        let output = child.wait_with_output().expect("wait");
        assert_eq!(
            output.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let view = annotations(&env);
    for name in &names {
        let tag = view["tags"]
            .as_array()
            .expect("tags")
            .iter()
            .find(|t| t["name"] == name.as_str())
            .expect("tag");
        assert_eq!(tag["count"], 2, "{name}");
    }
    no_instance_lock(&env);
}
