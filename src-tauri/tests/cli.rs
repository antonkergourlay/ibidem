//! Command line end to end: the built binary is run with the debug-only `--data-dir` on a
//! temporary data directory where the Gmail Takeout fixture was indexed by the app engine
//! (`AppState`), for every subcommand in text and JSON, with the exit codes, the mailbox
//! resolution by name prefix and the absence of side effects on the data directory.

mod common;

use std::path::Path;

use common::{
    canonical, env, generated_mbox, hold_lock, open_indexed, snapshot, spawn,
    wait_for_progress_event,
};
use mbox_viewer_lib::state::AppState;
use mbox_viewer_lib::state::instance::{OWNER_FILE, OwnerKind, read_owner};
use serde_json::Value;

#[test]
fn every_subcommand_in_text_and_json_without_side_effects() {
    let env = env();
    let before = snapshot(&env.data);

    // --list-mailboxes
    let list = env.json(&["--list-mailboxes"]);
    let mailboxes = list["mailboxes"].as_array().expect("mailboxes");
    assert_eq!(mailboxes.len(), 2);
    let main = mailboxes
        .iter()
        .find(|m| m["id"] == env.id.as_str())
        .expect("main mailbox");
    assert_eq!(main["name"], "gmail-takeout-sample");
    assert_eq!(main["kind"], "mbox");
    assert_eq!(main["status"], "ready");
    assert_eq!(main["message_count"], 30);
    assert!(
        main["date_min"]
            .as_str()
            .expect("date_min")
            .starts_with("2024-01-08")
    );
    assert!(
        main["date_max"]
            .as_str()
            .expect("date_max")
            .starts_with("2024-09-15")
    );
    let text = env.ok(&["--list-mailboxes"]);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 3, "{text}");
    assert!(lines[0].starts_with("ID") && lines[0].ends_with("PATH"));
    let row = lines.iter().find(|l| l.starts_with(&env.id)).expect("row");
    assert!(row.contains("gmail-takeout-sample ") && row.contains("ready") && row.contains("30"));
    assert!(row.contains("2024-01-08") && row.contains("2024-09-15"));
    assert!(row.ends_with(&canonical(&env.mbox).display().to_string()));

    // --search, by id and by exact name; JSON mirrors search_messages.
    let all = env.json(&["--search", &env.id, ""]);
    assert_eq!(all["total"], 30);
    assert_eq!(all["offset"], 0);
    assert_eq!(all["limit"], 50);
    assert_eq!(all["items"].as_array().map(Vec::len), Some(30));
    assert_eq!(all["next_offset"], Value::Null);
    let first = &all["items"][0];
    for key in ["id", "date", "from", "to", "subject", "snippet"] {
        assert!(first.get(key).is_some(), "{key} in {first}");
    }
    assert!(
        first["date"]
            .as_str()
            .expect("date")
            .starts_with("2024-09-15T"),
        "newest first"
    );
    let by_name = env.json(&[
        "--search",
        "gmail-takeout-sample",
        "--limit",
        "2",
        "--sort",
        "date_asc",
    ]);
    assert_eq!(by_name["total"], 30);
    assert_eq!(by_name["items"].as_array().map(Vec::len), Some(2));
    assert_eq!(by_name["next_offset"], 2);
    assert!(
        by_name["items"][0]["date"]
            .as_str()
            .expect("date")
            .starts_with("2024-01-08T")
    );
    let page = env.json(&[
        "--search",
        "gmail-takeout-sample",
        "--limit=2",
        "--offset=28",
        "--sort=date_asc",
    ]);
    assert_eq!(page["items"].as_array().map(Vec::len), Some(2));
    assert_eq!(page["next_offset"], Value::Null);
    // Tags and folders decorate the results; an unknown tag is a warning.
    let tagged = env.json(&["--search", &env.id, "tag:urgent"]);
    assert_eq!(tagged["total"], 2);
    assert_eq!(tagged["items"][0]["tags"], serde_json::json!(["urgent"]));
    let warned = env.json(&["--search", &env.id, "tag:nope"]);
    assert_eq!(warned["warnings"][0]["code"], "unknown_tag");
    for args in [
        vec!["--search", env.id.as_str(), "tag:nope"],
        vec!["--search", env.id.as_str(), "tag:nope", "--json"],
    ] {
        let output = env.run(&args);
        assert_eq!(output.status.code(), Some(0));
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains("mbox-viewer: warning: unknown_tag: "),
            "{args:?}: {stderr}"
        );
    }
    // A closed stderr (`2>&1 | true`) does not make a warning panic.
    let (reader, writer) = std::io::pipe().expect("pipe");
    drop(reader);
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_mbox-viewer"))
        .args(["--search", &env.id, "tag:nope", "--data-dir"])
        .arg(&env.data)
        .stdout(std::process::Stdio::null())
        .stderr(writer)
        .status()
        .expect("run");
    assert_eq!(status.code(), Some(0));
    // Text: aligned table, one record per line, then the range line.
    let text = env.ok(&["--search", &env.id, "--limit", "3"]);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 5, "{text}");
    assert!(
        lines[0].starts_with("ID")
            && lines[0].contains("DATE")
            && lines[0].contains("FROM")
            && lines[0].ends_with("SUBJECT")
    );
    let subject_col = lines[0].find("SUBJECT").expect("column");
    assert!(lines[1..4].iter().all(|l| l.chars().count() > subject_col));
    assert_eq!(
        lines[4],
        "Messages 1 to 3 of 30. Use --offset 3 for the next page."
    );
    assert_eq!(
        env.ok(&["--search", &env.id, "zzzunmatchedzzz"]),
        "No message matches the query.\n"
    );
    // Several query words are joined with spaces.
    let joined = env.json(&["--search", &env.id, "tag:urgent", "-tag:nope"]);
    assert_eq!(joined["total"], 2);

    // --message: JSON mirrors get_message.
    let id = first["id"].as_u64().expect("id");
    let id_arg = id.to_string();
    let message = env.json(&["--message", &env.id, &id_arg]);
    assert_eq!(message["id"], id);
    assert_eq!(message["max_chars"], 20_000);
    assert_eq!(message["subject"], first["subject"]);
    assert!(!message["text"].as_str().expect("text").is_empty());
    assert_eq!(message["truncated"], false);
    let short = env.json(&["--message", &env.id, &id_arg, "--max-chars", "1000"]);
    assert_eq!(short["max_chars"], 1000);
    let text = env.ok(&["--message", &env.id, &id_arg]);
    assert!(text.starts_with(&format!("Id: {id}\nDate: ")), "{text}");
    assert!(text.contains("\nFrom: ") && text.contains("\nSubject: "));
    assert!(text.contains(
        &format!("\n\n{}", message["text"].as_str().expect("text").lines().next().expect("line"))
    ));

    // Attachments are listed (message 2 of the fixture has one).
    let with_attachment = env.json(&["--message", &env.id, "2"]);
    let attachments = with_attachment["attachments"]
        .as_array()
        .expect("attachments");
    assert!(!attachments.is_empty());
    let text = env.ok(&["--message", &env.id, "2"]);
    let listed = format!("\nAttachments:\n  {}. ", attachments[0]["index"]);
    assert!(text.contains(&listed), "{text}");

    // --thread
    let thread = env.json(&["--thread", &env.id, &id_arg]);
    assert!(thread["total"].as_u64().expect("total") >= 1);
    let members = thread["messages"].as_array().expect("messages");
    assert!(members.iter().any(|m| m["id"] == id));
    let text = env.ok(&["--thread", &env.id, &id_arg]);
    assert!(text.starts_with("Thread "), "{text}");
    assert!(text.contains(&format!("\n--- {id}  ")));

    // --labels
    let labels = env.json(&["--labels", &env.id]);
    let list = labels["labels"].as_array().expect("labels");
    assert!(!list.is_empty());
    let text = env.ok(&["--labels", &env.id]);
    assert!(text.starts_with("LABEL"));
    assert_eq!(text.lines().count(), list.len() + 1);

    // --tags-and-folders
    let annotations = env.json(&["--tags-and-folders", &env.id]);
    assert_eq!(annotations["tags"][0]["name"], "urgent");
    assert_eq!(annotations["tags"][0]["count"], 2);
    assert_eq!(annotations["folders"][0]["name"], "Invoices");
    assert_eq!(annotations["folders"][0]["query"], "subject:invoice");
    assert_eq!(annotations["folders"][0]["kind"], "static");
    assert_eq!(annotations["folders"][1]["name"], "Urgent ones");
    assert_eq!(annotations["folders"][1]["kind"], "dynamic");
    assert_eq!(annotations["folders"][1]["count"], 2);
    assert!(
        annotations["folders"][1].get("stale").is_none(),
        "{annotations}"
    );
    assert!(annotations["folders"][1]["refreshed_at"].is_string());
    let text = env.ok(&["--tags-and-folders", &env.id]);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], "KIND     NAME         COUNT  DETAIL");
    assert!(lines[1].starts_with("tag      urgent") && lines[1].ends_with("color red"));
    assert!(
        lines[2].starts_with("folder   Invoices") && lines[2].ends_with("query subject:invoice")
    );
    assert!(
        lines[3].starts_with("dynamic  Urgent ones") && lines[3].ends_with("query tag:urgent"),
        "{text}"
    );
    assert_eq!(
        env.ok(&["--tags-and-folders", &env.copy_id]),
        "This mailbox has no tag and no folder.\n"
    );

    // Nothing was written: no index, registry, annotation, settings or log file changed.
    assert_eq!(snapshot(&env.data), before);
    assert!(!env.data.join("logs").exists());
}

#[test]
fn v06_commands_in_text_and_json() {
    let env = env();
    // A third mailbox with a text attachment (message 0, attachment 1: notes.txt).
    let attachments = env._tmp.path().join("attachments.mbox");
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/attachments.mbox"),
        &attachments,
    )
    .expect("copy fixture");
    let state = AppState::load(env.data.clone());
    let att_id = open_indexed(&state, &attachments);
    drop(state);
    let before = snapshot(&env.data);

    // --stats
    let senders = env.json(&["--stats", &env.id, "--group-by", "sender", "--limit", "3"]);
    assert_eq!(senders["total"], 30);
    assert_eq!(senders["group_by"], "sender");
    assert_eq!(senders["buckets"].as_array().map(Vec::len), Some(3));
    let tagged = env.json(&["--stats", &env.id, "tag:urgent", "--group-by", "month"]);
    assert_eq!(tagged["total"], 2);
    let text = env.ok(&["--stats", &env.id, "--group-by", "weekday"]);
    assert!(text.starts_with("WEEKDAY"), "{text}");
    assert!(
        text.lines()
            .last()
            .is_some_and(|l| l.starts_with("30 messages match the query.")),
        "{text}"
    );
    assert!(
        [
            "Monday",
            "Tuesday",
            "Wednesday",
            "Thursday",
            "Friday",
            "Saturday",
            "Sunday"
        ]
        .iter()
        .any(|d| text.contains(d))
    );
    assert_eq!(
        env.ok(&["--stats", &env.id, "zzzunmatchedzzz", "--group-by", "label"]),
        "No message matches the query.\n"
    );

    // --similar
    let similar = env.json(&["--similar", &env.id, "0"]);
    assert_eq!(similar["id"], 0);
    assert!(
        similar["items"]
            .as_array()
            .is_some_and(|i| i.len() <= 10 && i.iter().all(|m| m["id"] != 0))
    );
    let text = env.ok(&["--similar", &env.id, "0"]);
    assert!(
        text.starts_with("ID") || text == "No similar message was found.\n",
        "{text}"
    );
    let (code, stderr) = env.fails(&["--similar", &env.id, "999999"]);
    assert_eq!(code, 1);
    assert!(
        stderr.starts_with("mbox-viewer: message not found: 999999\n"),
        "{stderr}"
    );

    // --attachment-text
    let notes = env.json(&["--attachment-text", &att_id, "0", "1"]);
    assert_eq!(notes["status"], "text", "{notes}");
    assert_eq!(notes["filename"], "notes.txt");
    assert_eq!(notes["text"], "Some plain text notes, as an attachment.");
    let text = env.ok(&["--attachment-text", &att_id, "0", "1"]);
    assert!(
        text.starts_with("Message: 0\nAttachment: 1\nFile: notes.txt\n"),
        "{text}"
    );
    assert!(
        text.ends_with("\n\nSome plain text notes, as an attachment.\n"),
        "{text}"
    );
    let image = env.json(&["--attachment-text", &att_id, "1", "0"]);
    assert_eq!(image["status"], "unsupported", "{image}");
    let (code, stderr) = env.fails(&["--attachment-text", &att_id, "0", "9"]);
    assert_eq!(code, 1);
    assert!(
        stderr.starts_with("mbox-viewer: attachment not found: 9\n"),
        "{stderr}"
    );
    let (code, stderr) = env.fails(&["--attachment-text", &att_id, "77", "0"]);
    assert_eq!(code, 1);
    assert!(
        stderr.starts_with("mbox-viewer: message not found: 77\n"),
        "{stderr}"
    );

    // --search-all: every ready mailbox, merged.
    let all = env.json(&["--search-all", "subject:kickoff"]);
    let single = env.json(&["--search", &env.id, "subject:kickoff"]);
    assert_eq!(
        all["total"].as_u64(),
        single["total"].as_u64().map(|t| t * 2),
        "{all}"
    );
    assert_eq!(all["mailboxes"].as_array().map(Vec::len), Some(3));
    let mailboxes: std::collections::HashSet<&str> = all["items"]
        .as_array()
        .expect("items")
        .iter()
        .filter_map(|i| i["mailbox"].as_str())
        .collect();
    assert!(mailboxes.contains(env.id.as_str()) && mailboxes.contains(env.copy_id.as_str()));
    let text = env.ok(&["--search-all", "subject:kickoff", "--limit", "2"]);
    let lines: Vec<&str> = text.lines().collect();
    assert!(
        lines[0].starts_with("MAILBOX") && lines[0].ends_with("SUBJECT"),
        "{text}"
    );
    assert!(lines[1].starts_with("gmail-takeout-sample"), "{text}");
    assert_eq!(lines.len(), 4, "{text}");
    assert!(lines[3].starts_with("Messages 1 to 2 of "), "{text}");

    // Nothing was written in the data directory so far.
    assert_eq!(snapshot(&env.data), before);

    // --export: one file in --out, never replaced without --overwrite.
    let out = env._tmp.path().join("out");
    std::fs::create_dir_all(&out).expect("mkdir");
    let out_arg = out.to_string_lossy().into_owned();
    let exported = env.json(&[
        "--export",
        &env.id,
        "--query",
        "tag:urgent",
        "--out",
        &out_arg,
    ]);
    assert_eq!(exported["messages"], 2, "{exported}");
    assert_eq!(exported["file_name"], "gmail-takeout-sample export.mbox");
    let path = std::fs::canonicalize(&out)
        .expect("canonical")
        .join("gmail-takeout-sample export.mbox");
    assert_eq!(exported["path"], path.to_string_lossy().as_ref());
    let bytes = std::fs::read(&path).expect("export");
    assert_eq!(mbox_viewer_lib::mbox::split_mbox_bytes(&bytes).len(), 2);
    let (code, stderr) = env.fails(&[
        "--export",
        &env.id,
        "--query",
        "tag:urgent",
        "--out",
        &out_arg,
    ]);
    assert_eq!(code, 4, "{stderr}");
    assert!(
        stderr.contains("already exists: pass --overwrite"),
        "{stderr}"
    );
    let text = env.ok(&[
        "--export",
        &env.id,
        "--ids",
        "0,1,2,999999",
        "--out",
        &out_arg,
        "--overwrite",
    ]);
    assert!(text.starts_with("Exported 3 messages to "), "{text}");
    let output = env.run(&[
        "--export",
        &env.id,
        "--ids",
        "0,999999",
        "--out",
        &out_arg,
        "--file-name",
        "one",
        "--format",
        "eml_zip",
    ]);
    assert_eq!(output.status.code(), Some(0));
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("warning: message_not_found: these ids were not found: 999999")
    );
    assert!(out.join("one.zip").is_file());
    let (code, _) = env.fails(&["--export", &env.id, "--ids", "999999", "--out", &out_arg]);
    assert_eq!(code, 1);
    // v0.7: the messages of a folder, by name or id.
    let by_folder = env.json(&[
        "--export",
        &env.id,
        "--folder",
        "urgent ONES",
        "--out",
        &out_arg,
        "--file-name",
        "urgent",
    ]);
    assert_eq!(by_folder["messages"], 2, "{by_folder}");
    assert!(out.join("urgent.mbox").is_file());
    let (code, stderr) = env.fails(&["--export", &env.id, "--folder", "Nope", "--out", &out_arg]);
    assert_eq!(code, 1, "{stderr}");
    assert!(stderr.contains("no folder named \"Nope\""), "{stderr}");
    let (code, stderr) = env.fails(&[
        "--export", &env.id, "--folder", "Invoices", "--out", &out_arg,
    ]);
    assert_eq!(code, 1, "{stderr}");
    assert!(stderr.contains("the folder has no messages"), "{stderr}");
    let (code, _) = env.fails(&[
        "--export",
        &env.id,
        "--query",
        "zzzunmatchedzzz",
        "--out",
        &out_arg,
        "--file-name",
        "none",
    ]);
    assert_eq!(code, 1);
    let data_arg = env.data.to_string_lossy().into_owned();
    let (code, stderr) = env.fails(&["--export", &env.id, "--ids", "0", "--out", &data_arg]);
    assert_eq!(code, 2, "{stderr}");
    assert!(stderr.contains("inside the data folder"), "{stderr}");
    let missing = env
        ._tmp
        .path()
        .join("missing")
        .to_string_lossy()
        .into_owned();
    let (code, _) = env.fails(&["--export", &env.id, "--ids", "0", "--out", &missing]);
    assert_eq!(code, 2);
    let (code, _) = env.fails(&[
        "--export",
        &env.id,
        "--ids",
        "0",
        "--out",
        &out_arg,
        "--file-name",
        "../up",
    ]);
    assert_eq!(code, 2);
    assert!(!env._tmp.path().join("up.mbox").exists());
    let leftovers: Vec<String> = std::fs::read_dir(&out)
        .expect("ls")
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with('.'))
        .collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");
    // The exports never touched the data directory.
    assert_eq!(snapshot(&env.data), before);
}

#[test]
fn export_never_replaces_or_writes_into_the_mail_of_a_mailbox() {
    let env = env();
    // A folder mailbox registered next to the mbox mailboxes.
    let mails = env._tmp.path().join("mails");
    std::fs::create_dir_all(&mails).expect("mkdir");
    let eml = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/eml/simple.eml");
    std::fs::copy(&eml, mails.join("simple.eml")).expect("copy eml");
    let state = AppState::load(env.data.clone());
    open_indexed(&state, &mails);
    drop(state);
    let source_before = std::fs::read(&env.mbox).expect("mbox");
    let mbox_dir = env
        .mbox
        .parent()
        .expect("parent")
        .to_string_lossy()
        .into_owned();
    let mbox_name = env
        .mbox
        .file_name()
        .expect("name")
        .to_string_lossy()
        .into_owned();
    for selection in [["--ids", "0"], ["--folder", "Urgent ones"]] {
        let (code, stderr) = env.fails(&[
            "--export",
            &env.id,
            selection[0],
            selection[1],
            "--out",
            &mbox_dir,
            "--file-name",
            &mbox_name,
            "--overwrite",
        ]);
        assert_eq!(code, 1, "{stderr}");
        assert!(stderr.contains("the mail of a mailbox"), "{stderr}");
    }
    assert_eq!(std::fs::read(&env.mbox).expect("mbox"), source_before);
    let mails_arg = mails.to_string_lossy().into_owned();
    let (code, stderr) = env.fails(&[
        "--export",
        &env.id,
        "--ids",
        "0",
        "--out",
        &mails_arg,
        "--overwrite",
    ]);
    assert_eq!(code, 1, "{stderr}");
    assert!(stderr.contains("inside a folder of messages"), "{stderr}");
    let names: Vec<String> = std::fs::read_dir(&mails)
        .expect("ls")
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, vec!["simple.eml".to_string()]);
}

#[test]
fn mailbox_resolution_and_exit_codes() {
    let env = env();
    // A unique prefix (case-insensitive) resolves; a shared prefix is a usage error listing the
    // candidates; an exact name wins over longer names.
    assert_eq!(
        env.ok(&["--tags-and-folders", "GMAIL-TAKEOUT-SAMPLE-C"]),
        "This mailbox has no tag and no folder.\n"
    );
    let (code, stderr) = env.fails(&["--labels", "gmail"]);
    assert_eq!(code, 2, "{stderr}");
    assert!(
        stderr.contains("\"gmail\" matches several mailboxes"),
        "{stderr}"
    );
    assert!(stderr.contains(&env.id) && stderr.contains(&env.copy_id));
    let exact = env.json(&["--search", "gmail-takeout-sample", "tag:urgent"]);
    assert_eq!(exact["total"], 2, "the exact name is the tagged mailbox");

    // Not found or not ready: 1.
    let (code, stderr) = env.fails(&["--labels", "nothing"]);
    assert_eq!(code, 1);
    assert!(
        stderr.starts_with("mbox-viewer: mailbox not found: nothing\n"),
        "{stderr}"
    );
    let (code, stderr) = env.fails(&["--message", &env.id, "999999"]);
    assert_eq!(code, 1);
    assert!(
        stderr.starts_with("mbox-viewer: message not found: 999999\n"),
        "{stderr}"
    );
    let (code, _) = env.fails(&["--thread", &env.id, "999999"]);
    assert_eq!(code, 1);

    // Usage errors: 2.
    for args in [
        vec!["--bogus"],
        vec!["--json", "--list-mailboxes"],
        vec!["--list-mailboxes", "--verbose"],
        vec!["--search"],
        vec!["--search", "x", "--limit", "0"],
        vec!["--search", "x", "--limit", "1001"],
        vec!["--search", "x", "--sort", "size"],
        vec!["--message", "x", "abc"],
        vec!["--message", "x", "1", "--max-chars", "50"],
        vec!["--labels", "x", "--limit", "5"],
        vec!["--list-mailboxes", "--labels", "x"],
    ] {
        let (code, stderr) = env.fails(&args);
        assert_eq!(code, 2, "{args:?}: {stderr}");
        assert!(stderr.starts_with("mbox-viewer: "), "{stderr}");
        assert!(stderr.contains("--help"), "{stderr}");
    }

    // Help and version.
    let help = env.run(&["--help"]);
    assert_eq!(
        help.status.code(),
        Some(2),
        "--data-dir is not accepted by --help"
    );
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_mbox-viewer"))
        .arg("--help")
        .output()
        .expect("run");
    assert_eq!(output.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&output.stdout).contains("Usage:"));
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_mbox-viewer"))
        .arg("--version")
        .output()
        .expect("run");
    let suffix = if cfg!(feature = "gui") {
        ""
    } else {
        " (headless)"
    };
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        format!("mbox-viewer {}{suffix}\n", env!("CARGO_PKG_VERSION"))
    );

    // An error with a closed stderr keeps its exit code instead of panicking (101).
    let (reader, writer) = std::io::pipe().expect("pipe");
    drop(reader);
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_mbox-viewer"))
        .args(["--labels", "nothing", "--data-dir"])
        .arg(&env.data)
        .stderr(writer)
        .status()
        .expect("run");
    assert_eq!(status.code(), Some(1));

    // Unreadable tags and folders: an error (1) in text and JSON, with no hint for an agent.
    let annotations = env
        .data
        .join("annotations")
        .join(format!("{}.json", env.id));
    let saved = std::fs::read(&annotations).expect("annotations");
    std::fs::write(&annotations, "{ corrupt").expect("write");
    for args in [
        vec!["--tags-and-folders", env.id.as_str()],
        vec!["--tags-and-folders", env.id.as_str(), "--json"],
    ] {
        let (code, stderr) = env.fails(&args);
        assert_eq!(code, 1, "{args:?}: {stderr}");
        assert!(
            stderr.starts_with("mbox-viewer: the tags and folders of mailbox \"gmail-takeout-sample\" cannot be read."),
            "{stderr}"
        );
        assert!(!stderr.contains("Ask the user"), "{stderr}");
    }
    std::fs::write(&annotations, saved).expect("restore");

    // A modified mbox file: the mailbox is not ready (coded message), 1.
    let mut bytes = std::fs::read(&env.mbox).expect("read");
    bytes.extend_from_slice(b"\n");
    std::fs::write(&env.mbox, bytes).expect("write");
    let (code, stderr) = env.fails(&["--search", &env.id, ""]);
    assert_eq!(code, 1);
    assert!(
        stderr.starts_with("mbox-viewer: mailbox_not_ready: mailbox \"gmail-takeout-sample\" is not ready (stale)\n"),
        "{stderr}"
    );
    let list = env.json(&["--list-mailboxes"]);
    let main = list["mailboxes"]
        .as_array()
        .expect("list")
        .iter()
        .find(|m| m["id"] == env.id.as_str())
        .cloned();
    assert_eq!(main.expect("main")["status"], "stale");

    // An unreadable registry: 3.
    std::fs::write(env.data.join("mailboxes.json"), "[{ corrupt").expect("write");
    let (code, stderr) = env.fails(&["--list-mailboxes"]);
    assert_eq!(code, 3, "{stderr}");
    let (code, _) = env.fails(&["--search", &env.id, ""]);
    assert_eq!(code, 3);
}

#[test]
fn a_missing_data_directory_lists_no_mailbox() {
    let tmp = tempfile::tempdir().expect("tmp");
    let data = tmp.path().join("never-started");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_mbox-viewer"))
        .args(["--list-mailboxes", "--data-dir"])
        .arg(&data)
        .output()
        .expect("run");
    assert_eq!(output.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&output.stdout).starts_with("No mailbox is registered yet."));
    assert!(!data.exists(), "nothing is created");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_mbox-viewer"))
        .args(["--search", "inbox", "x", "--data-dir"])
        .arg(&data)
        .output()
        .expect("run");
    assert_eq!(output.status.code(), Some(1));
}

/// The shared harness: a generated mailbox, the lock held as the app holds it (read commands
/// neither need nor touch it), a run with a standard input and a spawned process.
#[test]
fn the_harness_generates_mailboxes_and_holds_the_lock_like_the_app() {
    let env = env();
    let generated = env._tmp.path().join("generated.mbox");
    generated_mbox(&generated, 7);
    let state = AppState::load(env.data.clone());
    let id = open_indexed(&state, &generated);
    let info = state
        .list()
        .into_iter()
        .find(|m| m.id == id)
        .expect("generated mailbox");
    assert_eq!(info.message_count, 7);
    let subjects = state
        .search(&id, "subject:generated", 0, 50, None)
        .expect("search");
    assert_eq!(subjects.total, 7);
    drop(state);

    let guard = hold_lock(&env.data, OwnerKind::App);
    assert_eq!(read_owner(&env.data).map(|o| o.kind), Some(OwnerKind::App));
    let before = snapshot(&env.data);
    let list = env.json(&["--list-mailboxes"]);
    assert_eq!(list["mailboxes"].as_array().map(Vec::len), Some(3));
    let output = env.run_with_stdin(&["--search", &id, "", "--json"], b"ignored input");
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let found: Value = serde_json::from_slice(&output.stdout).expect("JSON stdout");
    assert_eq!(found["total"], 7);
    let child = env.spawn(&["--list-mailboxes"]);
    let output = child.wait_with_output().expect("wait");
    assert_eq!(output.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&output.stdout).contains("generated"));
    assert_eq!(snapshot(&env.data), before);
    drop(guard);
    assert!(!env.data.join(OWNER_FILE).exists());
}

/// A `mailboxes.json` that cannot be parsed is refused before anything is written: taken for an
/// empty list, it would be rewritten with the new mailbox only, and the next exclusive command
/// would delete the indexes and annotations of every other mailbox as orphans.
#[test]
fn an_unreadable_registry_refuses_an_exclusive_command_and_changes_nothing() {
    let env = env();
    let registry = env.data.join("mailboxes.json");
    std::fs::write(&registry, b"garbage{").expect("corrupt registry");
    let other = env._tmp.path().join("other.mbox");
    generated_mbox(&other, 3);
    let before = snapshot(&env.data);
    for args in [
        &["--index", other.to_str().expect("path")][..],
        &["--update"][..],
    ] {
        let (code, stderr) = env.fails(args);
        assert_eq!(code, 3, "{args:?}: {stderr}");
        assert!(
            stderr.contains("the list of mailboxes cannot be read"),
            "{stderr}"
        );
        assert_eq!(std::fs::read(&registry).expect("registry"), b"garbage{");
        assert_eq!(snapshot(&env.data), before, "{args:?}: nothing written");
        assert!(env.data.join("indexes").join(&env.id).is_dir());
        assert!(!env.data.join(OWNER_FILE).exists(), "the lock is released");
    }
    drop(hold_lock(&env.data, OwnerKind::App));
}

/// `common::wait_for_progress_event` follows the NDJSON progress of a running command.
#[test]
fn the_progress_of_a_command_can_be_followed_event_by_event() {
    let tmp = tempfile::tempdir().expect("tmp");
    let data = tmp.path().join("data");
    let mbox = tmp.path().join("one.mbox");
    generated_mbox(&mbox, 1);
    let mut child = spawn(
        &data,
        &[
            "--index",
            mbox.to_str().expect("path"),
            "--progress",
            "json",
        ],
    );
    let mut stderr = std::io::BufReader::new(child.stderr.take().expect("stderr"));
    let progress = wait_for_progress_event(&mut stderr, "indexing-progress");
    let id = progress["mailbox_id"]
        .as_str()
        .expect("mailbox id")
        .to_string();
    loop {
        let mailbox = wait_for_progress_event(&mut stderr, "mailbox-updated");
        if mailbox["id"] == id.as_str() && mailbox["status"] == "ready" {
            assert_eq!(mailbox["message_count"], 1);
            break;
        }
    }
    let output = child.wait_with_output().expect("wait");
    assert_eq!(output.status.code(), Some(0));
}

/// The headless build (`--no-default-features`) has no window: a start without a command, or
/// with only a file path, is a usage error (exit 2, stdout empty, the text points to `--help`).
#[cfg(not(feature = "gui"))]
#[test]
fn headless_build_without_a_command_is_a_usage_error() {
    let no_args: &[&str] = &[];
    for args in [no_args, &["Inbox.mbox"]] {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_mbox-viewer"))
            .args(args)
            .output()
            .expect("run");
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.starts_with("mbox-viewer: this build of Ibidem has no window"),
            "{stderr}"
        );
        assert!(stderr.contains("--help"), "{stderr}");
    }
}
