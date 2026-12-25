//! Read commands of the complete command line (v0.10): `--count`, `--raw`, `--save-attachment`,
//! `--suggest-senders` and `--list-archive`, run as the built binary with the debug-only
//! `--data-dir` on the indexed Gmail Takeout fixture, in text and JSON. They are class R: the
//! data folder is identical before and after every command, no lock file or owner note appears,
//! and every command works while the app holds the data folder.

mod common;

use std::io::Write as _;
use std::path::{Path, PathBuf};

use common::{Env, env, hold_lock, snapshot};
use mbox_viewer_lib::state::AppState;
use mbox_viewer_lib::state::instance::{OWNER_FILE, OwnerKind, read_owner};
use serde_json::Value;

/// Message of the fixture with an attachment (index 0: `budget-atlas-2024.pdf`).
const WITH_ATTACHMENT: u64 = 2;

/// What the app engine answers for the same data, computed before the commands run.
struct Expected {
    raw: Vec<u8>,
    attachment_name: String,
    attachment: Vec<u8>,
    suggestions: Vec<(String, u64)>,
}

fn expected(env: &Env) -> Expected {
    let state = AppState::load_headless(env.data.clone());
    let raw = state.raw_bytes(&env.id, WITH_ATTACHMENT).expect("raw");
    let (attachment, bytes) = state
        .attachment(&env.id, WITH_ATTACHMENT, 0)
        .expect("attachment");
    let suggestions = state
        .suggest(&env.id, "ali")
        .expect("suggest")
        .into_iter()
        .map(|s| (s.value, s.count))
        .collect();
    Expected {
        raw,
        attachment_name: attachment.filename.expect("file name"),
        attachment: bytes,
        suggestions,
    }
}

/// Bytes of message `n` of an mbox file: from its `From ` line to the next one.
fn fixture_slice(mbox: &Path, n: usize) -> Vec<u8> {
    let bytes = std::fs::read(mbox).expect("read mbox");
    let mut starts: Vec<usize> = Vec::new();
    for (i, _) in bytes.iter().enumerate() {
        if bytes[i..].starts_with(b"From ") && (i == 0 || bytes[i - 1] == b'\n') {
            starts.push(i);
        }
    }
    let end = starts.get(n + 1).copied().unwrap_or(bytes.len());
    bytes[starts[n]..end].to_vec()
}

/// A zip with two mbox entries and one other file, written with the zip crate.
fn two_mailbox_zip(path: &Path) {
    let file = std::fs::File::create(path).expect("create zip");
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    let mbox = b"From a@example.com Mon Jan  1 00:00:00 2024\nFrom: a@example.com\nSubject: one\n\nbody\n\n";
    for (name, bytes) in [
        ("Takeout/Mail/Inbox.mbox", &mbox[..]),
        ("Takeout/Mail/Archived.mbox", &mbox[..]),
        ("Takeout/archive_browser.html", b"<html></html>"),
    ] {
        zip.start_file(name, options).expect("entry");
        zip.write_all(bytes).expect("write entry");
    }
    zip.finish().expect("finish zip");
}

/// Asserts that a run left no lock file or owner note in the data folder.
fn no_lock_files(data: &Path) {
    assert!(!data.join(".lock").exists(), ".lock created");
    assert!(!data.join(OWNER_FILE).exists(), "owner note created");
}

#[test]
fn read_commands_in_text_and_json_without_side_effects() {
    let env = env();
    let expected = expected(&env);
    let out = env._tmp.path().join("out");
    std::fs::create_dir(&out).expect("out folder");
    no_lock_files(&env.data);
    let before = snapshot(&env.data);
    let id = env.id.as_str();

    // --count: only the number, the same total as --search, tag: resolved.
    assert_eq!(env.ok(&["--count", id]), "30\n");
    for query in [
        vec![],
        vec!["tag:urgent"],
        vec!["from:alice", "has:attachment"],
        vec!["folder:Invoices"],
    ] {
        let mut count_args = vec!["--count", id];
        count_args.extend(&query);
        let joined = query.join(" ");
        let search = env.json(&["--search", id, &joined]);
        let count = env.json(&count_args);
        assert_eq!(count["total"], search["total"], "{query:?}");
        assert!(count.get("warnings").is_none(), "{count}");
    }
    assert_eq!(env.ok(&["--count", id, "tag:urgent"]), "2\n");
    let unknown_tag = env.run(&["--count", id, "tag:nope", "--json"]);
    assert_eq!(unknown_tag.status.code(), Some(0));
    let document: Value = serde_json::from_slice(&unknown_tag.stdout).expect("JSON");
    assert_eq!(document["total"], 0);
    let warning = &document["warnings"][0];
    assert!(warning["code"].as_str().is_some_and(|c| !c.is_empty()));
    assert!(warning["message"].as_str().is_some());
    let stderr = String::from_utf8_lossy(&unknown_tag.stderr);
    assert!(stderr.starts_with("mbox-viewer: warning: "), "{stderr}");
    let text = env.run(&["--count", id, "tag:nope"]);
    assert_eq!(text.stdout, b"0\n");
    assert!(String::from_utf8_lossy(&text.stderr).contains("warning: "));

    // --raw: the exact bytes, those of the app engine and of the file.
    let raw = env.run(&["--raw", id, "2"]);
    assert_eq!(raw.status.code(), Some(0));
    assert!(
        raw.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&raw.stderr)
    );
    assert_eq!(raw.stdout, expected.raw);
    let slice = fixture_slice(&env.mbox, 2);
    assert!(
        slice.starts_with(&raw.stdout),
        "raw bytes are the file slice"
    );
    assert!(
        slice[raw.stdout.len()..]
            .iter()
            .all(|b| *b == b'\n' || *b == b'\r'),
        "only the separator is left"
    );
    let document = env.json(&["--raw", id, "2"]);
    assert_eq!(document["id"], 2);
    assert_eq!(document["size"], expected.raw.len());
    assert_eq!(
        document["raw"].as_str(),
        Some(String::from_utf8_lossy(&expected.raw).as_ref())
    );

    // --raw --out: written once, refused again without --overwrite, replaced with it.
    let eml = out.join("message.eml");
    let eml_arg = eml.to_str().expect("path");
    let saved = env.ok(&["--raw", id, "2", "--out", eml_arg]);
    assert!(saved.starts_with("Saved "), "{saved}");
    assert!(saved.ends_with(").\n"), "{saved}");
    assert!(saved.contains("message.eml"), "{saved}");
    assert_eq!(std::fs::read(&eml).expect("eml"), expected.raw);
    let (code, stderr) = env.fails(&["--raw", id, "2", "--out", eml_arg]);
    assert_eq!(code, 4, "{stderr}");
    assert!(stderr.contains("--overwrite"), "{stderr}");
    std::fs::write(&eml, b"old").expect("old content");
    let (code, _) = env.fails(&["--raw", id, "2", "--out", eml_arg]);
    assert_eq!(code, 4);
    assert_eq!(std::fs::read(&eml).expect("eml"), b"old");
    let document = env.json(&["--raw", id, "2", "--out", eml_arg, "--overwrite"]);
    assert_eq!(document["id"], 2);
    assert_eq!(document["size"], expected.raw.len());
    assert!(
        document["path"]
            .as_str()
            .is_some_and(|p| p.ends_with("message.eml"))
    );
    assert_eq!(std::fs::read(&eml).expect("eml"), expected.raw);
    let inside = env.data.join("message.eml");
    let (code, stderr) = env.fails(&["--raw", id, "2", "--out", inside.to_str().expect("path")]);
    assert_eq!(code, 2, "{stderr}");
    assert!(stderr.contains("data folder"), "{stderr}");
    assert!(!inside.exists());
    let source = env.mbox.to_str().expect("path");
    let mbox_before = std::fs::read(&env.mbox).expect("mbox");
    let (code, stderr) = env.fails(&["--raw", id, "2", "--out", source, "--overwrite"]);
    assert_eq!(code, 1, "{stderr}");
    assert!(stderr.contains("never replaces mail"), "{stderr}");
    assert_eq!(std::fs::read(&env.mbox).expect("mbox"), mbox_before);
    let nowhere = out.join("missing").join("m.eml");
    let (code, _) = env.fails(&["--raw", id, "2", "--out", nowhere.to_str().expect("path")]);
    assert_eq!(code, 2);
    let (code, _) = env.fails(&["--raw", id, "2", "--out", out.to_str().expect("path")]);
    assert_eq!(code, 4, "a folder is not a file");

    // --save-attachment into a folder, then to standard output.
    let out_arg = out.to_str().expect("path");
    let document = env.json(&["--save-attachment", id, "2", "0", "--out", out_arg]);
    assert_eq!(document["file_name"], expected.attachment_name.as_str());
    assert_eq!(document["size"], expected.attachment.len());
    let saved_path = PathBuf::from(document["path"].as_str().expect("path"));
    assert_eq!(
        saved_path,
        std::fs::canonicalize(&out)
            .expect("canonical")
            .join(&expected.attachment_name)
    );
    assert_eq!(
        std::fs::read(&saved_path).expect("saved"),
        expected.attachment
    );
    let (code, stderr) = env.fails(&["--save-attachment", id, "2", "0", "--out", out_arg]);
    assert_eq!(code, 4, "{stderr}");
    assert!(stderr.contains("--overwrite"), "{stderr}");
    let text = env.ok(&[
        "--save-attachment",
        id,
        "2",
        "0",
        "--out",
        out_arg,
        "--overwrite",
    ]);
    assert!(
        text.starts_with("Saved ") && text.ends_with(").\n"),
        "{text}"
    );
    let renamed = env.json(&[
        "--save-attachment",
        id,
        "2",
        "0",
        "--out",
        out_arg,
        "--file-name",
        "budget.pdf",
    ]);
    assert_eq!(renamed["file_name"], "budget.pdf");
    assert_eq!(
        std::fs::read(out.join("budget.pdf")).expect("renamed"),
        expected.attachment
    );
    let piped = env.run(&["--save-attachment", id, "2", "0", "--out", "-"]);
    assert_eq!(piped.status.code(), Some(0));
    assert_eq!(piped.stdout, expected.attachment);
    let (code, stderr) = env.fails(&["--save-attachment", id, "2", "9", "--out", out_arg]);
    assert_eq!(code, 1);
    assert!(stderr.contains("attachment not found: 9"), "{stderr}");
    let (code, stderr) = env.fails(&["--save-attachment", id, "999", "0", "--out", "-"]);
    assert_eq!(code, 1);
    assert!(stderr.contains("999"), "{stderr}");
    let data_arg = env.data.to_str().expect("path");
    let (code, stderr) = env.fails(&["--save-attachment", id, "2", "0", "--out", data_arg]);
    assert_eq!(code, 2, "{stderr}");
    let missing = out.join("missing");
    let (code, _) = env.fails(&[
        "--save-attachment",
        id,
        "2",
        "0",
        "--out",
        missing.to_str().expect("path"),
    ]);
    assert_eq!(code, 2);

    // --suggest-senders: the suggestions of the app engine.
    let document = env.json(&["--suggest-senders", id, "ali"]);
    let got: Vec<(String, u64)> = document["suggestions"]
        .as_array()
        .expect("suggestions")
        .iter()
        .map(|s| {
            (
                s["value"].as_str().expect("value").to_string(),
                s["count"].as_u64().expect("count"),
            )
        })
        .collect();
    assert_eq!(got, expected.suggestions);
    assert_eq!(got[0].0, "alice.martin@example.fr");
    let text = env.ok(&["--suggest-senders", id, "ali"]);
    let lines: Vec<&str> = text.lines().collect();
    assert!(
        lines[0].starts_with("ADDRESS") && lines[0].contains("NAME") && lines[0].ends_with("COUNT"),
        "{text}"
    );
    assert!(
        lines[1].starts_with("alice.martin@example.fr") && lines[1].contains("Alice Martin"),
        "{text}"
    );
    assert!(lines[1].ends_with(&got[0].1.to_string()), "{text}");
    let none = env.json(&["--suggest-senders", id, "zzz"]);
    assert_eq!(none["suggestions"], Value::Array(Vec::new()));

    // --list-archive: the mailbox entries of a zip, without reading the data folder.
    let zip_path = out.join("takeout.zip");
    two_mailbox_zip(&zip_path);
    let zip_arg = zip_path.to_str().expect("path");
    let listing = env.json(&["--list-archive", zip_arg]);
    let entries = listing["entries"].as_array().expect("entries");
    assert_eq!(entries.len(), 2, "{listing}");
    assert_eq!(entries[0]["name"], "Takeout/Mail/Archived.mbox");
    assert_eq!(entries[1]["name"], "Takeout/Mail/Inbox.mbox");
    assert_eq!(entries[0]["kind"], "mbox");
    assert!(entries[0]["size"].as_u64().is_some_and(|s| s > 0));
    let text = env.ok(&["--list-archive", zip_arg]);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 3, "{text}");
    assert!(
        lines[0].starts_with("ENTRY") && lines[0].contains("KIND") && lines[0].ends_with("SIZE"),
        "{text}"
    );
    assert!(lines[1].starts_with("Takeout/Mail/Archived.mbox") && lines[1].contains("mbox"));
    let broken = out.join("broken.zip");
    std::fs::write(&broken, b"this is not a zip file").expect("broken zip");
    let (code, stderr) = env.fails(&["--list-archive", broken.to_str().expect("path")]);
    assert_eq!(code, 1, "{stderr}");
    assert!(
        stderr.starts_with("mbox-viewer: archive_unreadable: "),
        "{stderr}"
    );
    let (code, _) = env.fails(&[
        "--list-archive",
        out.join("none.zip").to_str().expect("path"),
    ]);
    assert_eq!(code, 1);

    no_lock_files(&env.data);
    assert_eq!(before, snapshot(&env.data), "the data folder changed");
}

#[test]
fn usage_errors_and_unknown_mailboxes_or_messages() {
    let env = env();
    let before = snapshot(&env.data);
    let id = env.id.as_str();
    for args in [
        vec!["--count"],
        vec!["--raw", id],
        vec!["--raw", id, "x"],
        vec!["--raw", id, "2", "--overwrite"],
        vec!["--save-attachment", id, "2", "0"],
        vec!["--save-attachment", id, "2", "0", "--out", "-", "--json"],
        vec!["--suggest-senders", id],
        vec!["--list-archive"],
        vec!["--count", id, "--limit", "3"],
    ] {
        let (code, stderr) = env.fails(&args);
        assert_eq!(code, 2, "{args:?}: {stderr}");
        assert!(stderr.contains("--help"), "{args:?}: {stderr}");
    }
    for args in [
        vec!["--count", "nope"],
        vec!["--raw", "nope", "2"],
        vec!["--save-attachment", "nope", "2", "0", "--out", "-"],
        vec!["--suggest-senders", "nope", "a"],
    ] {
        let (code, stderr) = env.fails(&args);
        assert_eq!(code, 1, "{args:?}: {stderr}");
        assert!(stderr.contains("--list-mailboxes"), "{args:?}: {stderr}");
    }
    let (code, stderr) = env.fails(&["--raw", id, "999"]);
    assert_eq!(code, 1);
    assert!(stderr.contains("999"), "{stderr}");
    no_lock_files(&env.data);
    assert_eq!(before, snapshot(&env.data));
}

#[test]
fn read_commands_work_while_the_app_holds_the_data_folder() {
    let env = env();
    let out = env._tmp.path().join("out");
    std::fs::create_dir(&out).expect("out folder");
    let zip_path = out.join("takeout.zip");
    two_mailbox_zip(&zip_path);
    let guard = hold_lock(&env.data, OwnerKind::App);
    let before = snapshot(&env.data);
    let id = env.id.as_str();
    let out_arg = out.to_str().expect("path");
    let eml = out.join("m.eml");
    for args in [
        vec!["--count", id, "tag:urgent"],
        vec!["--raw", id, "2"],
        vec!["--raw", id, "2", "--out", eml.to_str().expect("path")],
        vec!["--save-attachment", id, "2", "0", "--out", out_arg],
        vec!["--save-attachment", id, "2", "0", "--out", "-"],
        vec!["--suggest-senders", id, "ali"],
        vec!["--list-archive", zip_path.to_str().expect("path")],
    ] {
        let output = env.run(&args);
        assert_eq!(
            output.status.code(),
            Some(0),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(!output.stdout.is_empty(), "{args:?}");
    }
    assert_eq!(
        read_owner(&env.data).map(|o| o.kind),
        Some(OwnerKind::App),
        "the note of the app is untouched"
    );
    assert_eq!(before, snapshot(&env.data));
    drop(guard);
    no_lock_files_after_release(&env.data);
}

/// After the app released the folder, its note is gone and no command left one.
fn no_lock_files_after_release(data: &Path) {
    assert!(!data.join(OWNER_FILE).exists());
}

#[test]
fn people_json_and_text() {
    let env = env();
    let before = snapshot(&env.data);
    let id = env.id.as_str();
    let document = env.json(&["--people", id]);
    assert_eq!(document["total"], 11, "{document}");
    assert_eq!(document["offset"], 0);
    assert_eq!(document["limit"], 50);
    let first = &document["people"][0];
    assert_eq!(first["address"], "sam.owner@example.net", "{document}");
    assert_eq!(first["from"], 5, "{first}");
    assert!(first.get("from_count").is_none(), "{first}");
    let page = env.json(&[
        "--people", id, "--sort", "address", "--order", "desc", "--offset", "1", "--limit", "2",
    ]);
    assert_eq!(page["total"], 11);
    assert_eq!(page["people"].as_array().map(Vec::len), Some(2), "{page}");
    assert_eq!(page["next_offset"], 3, "{page}");
    assert!(document.get("next_offset").is_none(), "{document}");
    let addresses: Vec<&str> = page["people"]
        .as_array()
        .expect("people")
        .iter()
        .filter_map(|p| p["address"].as_str())
        .collect();
    assert!(addresses[0] > addresses[1], "{addresses:?}");
    let sam = env.json(&["--people", id, "--query", "Sam Owner"]);
    assert_eq!(sam["total"], 1, "{sam}");
    let text = env.ok(&["--people", id]);
    assert!(text.contains("Sam Owner"), "{text}");
    assert!(text.contains("11 people"), "{text}");
    let header = text.lines().next().expect("header");
    for column in [
        "NAME",
        "ADDRESS",
        "MESSAGES",
        "FROM",
        "TO",
        "FIRST",
        "LAST",
        "THREADS",
        "ATTACHMENTS",
    ] {
        assert!(header.contains(column), "{header}");
    }
    let none = env.ok(&["--people", id, "--query", "nobody-matches-this"]);
    assert_eq!(none, "No person matches the query.\n");
    // A read command: the data folder is left as it was (no cache file written).
    no_lock_files(&env.data);
    assert_eq!(before, snapshot(&env.data), "the data folder changed");
}

#[test]
fn people_of_an_empty_mailbox() {
    let tmp = tempfile::tempdir().expect("tmp");
    let data = tmp.path().join("data");
    let mbox = tmp.path().join("empty-file.mbox");
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/empty-file.mbox");
    std::fs::copy(&fixture, &mbox).expect("copy fixture");
    let state = AppState::new(data.clone());
    let id = common::open_indexed(&state, &mbox);
    drop(state);
    let output = common::command(&data, &["--people", &id])
        .output()
        .expect("run");
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "No person in this mailbox.\n"
    );
    let output = common::command(&data, &["--people", &id, "--query", "sam"])
        .output()
        .expect("run");
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "No person matches the query.\n"
    );
}

#[test]
fn people_rejects_an_unknown_sort() {
    let env = env();
    let id = env.id.as_str();
    for (args, named) in [
        (vec!["--people", id, "--sort", "date_desc"], "--sort"),
        (vec!["--people", id, "--order", "up"], "--order"),
        (vec!["--people", id, "--limit", "1001"], "--limit"),
        (vec!["--people", id, "extra"], "extra"),
        (vec!["--search", id, "--order", "asc"], "--order"),
    ] {
        let (code, stderr) = env.fails(&args);
        assert_eq!(code, 2, "{args:?}: {stderr}");
        assert!(stderr.contains(named), "{args:?}: {stderr}");
    }
    let (code, stderr) = env.fails(&["--people", "nope"]);
    assert_eq!(code, 1, "{stderr}");
}
