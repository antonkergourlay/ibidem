//! `--extract` end to end (spec `docs/superpowers/specs/2026-12-06-cli-complete-design.md`,
//! sections 4.6 and 6.9): the built binary indexes mail files or zip archives in a private work
//! folder, exports the matching messages, and leaves no trace, neither in the user's data folder
//! (also while the app holds it) nor under `--work-dir`. Sources already registered and ready in
//! the user's data folder are exported from their indexes without a work folder.

mod common;

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use common::{Env, Ready, env, hold_lock, snapshot};
use mbox_viewer_lib::state::instance::{self, LockOwner, OwnerKind};
use mbox_viewer_lib::state::{AppState, MailboxStatus};
use serde_json::Value;

const WORK_PREFIX: &str = "mbox-viewer-extract-";
const QUERY: &str = "subject:report";

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/gmail-takeout-sample.mbox")
}

/// Folders of a test: `out` (export destination), `work` (`--work-dir`) and `src` (sources that
/// are not registered), all empty, inside the temporary folder of `env`.
struct Dirs {
    out: PathBuf,
    work: PathBuf,
    src: PathBuf,
}

fn dirs(env: &Env) -> Dirs {
    let root = env._tmp.path();
    let dirs = Dirs {
        out: root.join("out"),
        work: root.join("work"),
        src: root.join("src"),
    };
    for dir in [&dirs.out, &dirs.work, &dirs.src] {
        std::fs::create_dir_all(dir).expect("mkdir");
    }
    dirs
}

/// A zip holding the fixture twice, as `Takeout/Mail/Inbox.mbox` and `Takeout/Mail/Work.mbox`:
/// two mailboxes.
fn two_entry_zip(path: &Path) {
    let bytes = std::fs::read(fixture()).expect("fixture");
    let file = std::fs::File::create(path).expect("create zip");
    let mut zip = zip::ZipWriter::new(file);
    let options =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for entry in ["Takeout/Mail/Inbox.mbox", "Takeout/Mail/Work.mbox"] {
        zip.start_file(entry, options).expect("start entry");
        zip.write_all(&bytes).expect("write entry");
    }
    zip.finish().expect("finish zip");
}

fn s(path: &Path) -> &str {
    path.to_str().expect("UTF-8 path")
}

/// Names of the work folders left under `work`.
fn work_folders(work: &Path) -> Vec<String> {
    std::fs::read_dir(work)
        .expect("read work")
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with(WORK_PREFIX))
        .collect()
}

fn entries(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .expect("read_dir")
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// Message ids of an `eml_zip` export (entries named `<id>-<subject>.eml`), ascending.
fn zip_ids(path: &Path) -> Vec<u64> {
    let archive =
        zip::ZipArchive::new(std::fs::File::open(path).expect("open export")).expect("read export");
    let mut ids: Vec<u64> = archive
        .file_names()
        .map(|name| {
            let name = name.expect("entry name");
            name.split('-')
                .next()
                .and_then(|id| id.parse().ok())
                .unwrap_or_else(|| panic!("entry name {name}"))
        })
        .collect();
    ids.sort_unstable();
    ids
}

/// Ids that `--search` finds for `query` in the indexed copy of the fixture, ascending.
fn search_ids(env: &Env, query: &str) -> Vec<u64> {
    let found = env.json(&["--search", &env.copy_id, query]);
    let mut ids: Vec<u64> = found["items"]
        .as_array()
        .expect("items")
        .iter()
        .map(|item| item["id"].as_u64().expect("id"))
        .collect();
    ids.sort_unstable();
    ids
}

fn names(list: &Value) -> Vec<String> {
    let mut names: Vec<String> = list
        .as_array()
        .expect("array")
        .iter()
        .map(|item| item["name"].as_str().expect("name").to_string())
        .collect();
    names.sort();
    names
}

#[test]
fn a_zip_is_indexed_privately_and_its_matching_messages_exported_without_a_trace() {
    let env = env();
    let dirs = dirs(&env);
    let zip = dirs.src.join("export.zip");
    two_entry_zip(&zip);
    let expected = search_ids(&env, QUERY);
    assert!(expected.len() >= 2, "the query matches: {expected:?}");
    let before = snapshot(&env.data);

    let result = env.json(&[
        "--extract",
        s(&zip),
        "--query",
        QUERY,
        "--out",
        s(&dirs.out),
        "--format",
        "eml_zip",
        "--work-dir",
        s(&dirs.work),
        "--progress",
        "none",
    ]);

    assert_eq!(result["indexed"], true);
    let sources = &result["sources"];
    assert_eq!(names(sources), ["export: Inbox", "export: Work"]);
    for source in sources.as_array().expect("sources") {
        assert_eq!(source["status"], "ready");
        assert_eq!(source["kind"], "archive_zip");
        assert_eq!(source["message_count"], 30);
    }
    let exports = result["exports"].as_array().expect("exports");
    assert_eq!(exports.len(), 2, "{result}");
    for export in exports {
        assert_eq!(export["format"], "eml_zip");
        assert_eq!(export["messages"], expected.len());
        let path = PathBuf::from(export["path"].as_str().expect("path"));
        assert_eq!(
            path.parent().map(Path::to_path_buf),
            Some(std::fs::canonicalize(&dirs.out).expect("out"))
        );
        assert_eq!(zip_ids(&path), expected);
    }
    assert_eq!(entries(&dirs.out).len(), 2);
    assert_eq!(snapshot(&env.data), before, "the data folder is untouched");
    assert!(work_folders(&dirs.work).is_empty(), "work folder deleted");
}

#[test]
fn extraction_works_while_the_app_holds_the_data_folder() {
    let env = env();
    let dirs = dirs(&env);
    let zip = dirs.src.join("export.zip");
    two_entry_zip(&zip);
    let _app = hold_lock(&env.data, OwnerKind::App);
    let before = snapshot(&env.data);

    let text = env.ok(&[
        "--extract",
        s(&zip),
        "--query",
        QUERY,
        "--out",
        s(&dirs.out),
        "--work-dir",
        s(&dirs.work),
        "--progress",
        "none",
    ]);

    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2, "{text}");
    for line in lines {
        assert!(line.starts_with("Exported 4 messages to "), "{line}");
        assert!(line.contains(".mbox ("), "{line}");
    }
    assert_eq!(entries(&dirs.out).len(), 2);
    assert_eq!(snapshot(&env.data), before);
    assert!(work_folders(&dirs.work).is_empty());
}

#[test]
fn a_registered_ready_source_is_exported_from_its_index_without_a_work_folder() {
    let env = env();
    let dirs = dirs(&env);
    let before = snapshot(&env.data);

    let result = env.json(&[
        "--extract",
        s(&env.mbox),
        "--query",
        QUERY,
        "--out",
        s(&dirs.out),
        "--work-dir",
        s(&dirs.work),
    ]);

    assert_eq!(result["indexed"], false);
    let sources = result["sources"].as_array().expect("sources");
    assert_eq!(sources.len(), 1);
    assert_eq!(sources[0]["id"], env.id.as_str());
    assert_eq!(sources[0]["status"], "ready");
    let exports = result["exports"].as_array().expect("exports");
    assert_eq!(exports.len(), 1);
    assert_eq!(exports[0]["messages"], search_ids(&env, QUERY).len());
    assert_eq!(exports[0]["file_name"], "gmail-takeout-sample export.mbox");
    assert!(entries(&dirs.work).is_empty(), "no work folder at all");
    assert_eq!(snapshot(&env.data), before);
}

/// Opens the archive entries `entry` (every entry when `None`) of `zip` with the app engine
/// and waits until they are ready.
fn register_zip(state: &AppState, zip: &Path, entry: Option<&str>) {
    let ready = Arc::new(Ready::default());
    let infos = match entry {
        Some(entry) => vec![
            state
                .open_mailbox_entry(zip, Some(entry), ready.clone())
                .expect("open entry"),
        ],
        None => state
            .open_archives(&[zip.to_path_buf()], ready.clone())
            .expect("open archives"),
    };
    let guard = ready.done.lock().expect("lock");
    let (_guard, timeout) = ready
        .changed
        .wait_timeout_while(guard, Duration::from_secs(60), |done| {
            !infos.iter().all(|info| {
                info.status == MailboxStatus::Ready
                    || done
                        .iter()
                        .any(|m| m.id == info.id && m.status == MailboxStatus::Ready)
            })
        })
        .expect("wait");
    assert!(!timeout.timed_out(), "indexing not finished");
}

#[test]
fn a_registered_zip_is_reused_whole_or_by_entry_and_a_partly_registered_one_is_indexed() {
    let env = env();
    let dirs = dirs(&env);
    let both = dirs.src.join("both.zip");
    two_entry_zip(&both);
    let partly = dirs.src.join("partly.zip");
    two_entry_zip(&partly);
    // The registry of `env` is kept: the state restores it before adding the archives.
    let state = AppState::load_headless(env.data.clone());
    register_zip(&state, &both, None);
    register_zip(&state, &partly, Some("Takeout/Mail/Work.mbox"));
    state.shutdown();
    drop(state);
    assert_eq!(
        env.json(&["--list-mailboxes"])["mailboxes"]
            .as_array()
            .map(Vec::len),
        Some(5)
    );
    let before = snapshot(&env.data);
    let run = |args: &[&str]| {
        let mut all = args.to_vec();
        all.extend([
            "--query",
            QUERY,
            "--out",
            s(&dirs.out),
            "--overwrite",
            "--work-dir",
            s(&dirs.work),
            "--progress",
            "none",
        ]);
        env.json(&all)
    };

    let whole = run(&["--extract", s(&both)]);
    assert_eq!(whole["indexed"], false);
    assert_eq!(names(&whole["sources"]), ["both: Inbox", "both: Work"]);
    assert_eq!(whole["exports"].as_array().map(Vec::len), Some(2));

    let one = run(&["--extract", s(&both), "--entry", "Takeout/Mail/Work.mbox"]);
    assert_eq!(one["indexed"], false);
    assert_eq!(names(&one["sources"]), ["both: Work"]);

    let registered_entry = run(&["--extract", s(&partly), "--entry", "Takeout/Mail/Work.mbox"]);
    assert_eq!(registered_entry["indexed"], false);
    let all_entries = run(&["--extract", s(&partly)]);
    assert_eq!(all_entries["indexed"], true);
    assert_eq!(
        names(&all_entries["sources"]),
        ["partly: Inbox", "partly: Work"]
    );

    assert_eq!(snapshot(&env.data), before);
    assert!(work_folders(&dirs.work).is_empty());
}

#[test]
fn dead_work_folders_are_swept_and_live_ones_kept() {
    let env = env();
    let dirs = dirs(&env);
    let dead = dirs.work.join(format!("{WORK_PREFIX}dead"));
    let live = dirs.work.join(format!("{WORK_PREFIX}live"));
    // A folder whose owner died: its lock file and owner note exist (a killed process leaves
    // its note), nobody holds the lock.
    drop(instance::try_acquire(&dead, &LockOwner::command_line("--extract")).expect("dead"));
    std::fs::write(dead.join(instance::OWNER_FILE), b"{}").expect("note of a killed owner");
    std::fs::write(dead.join("leftover"), b"x").expect("leftover");
    let _live = instance::try_acquire(&live, &LockOwner::command_line("--extract")).expect("live");
    let source = dirs.src.join("fresh.mbox");
    std::fs::copy(fixture(), &source).expect("copy");

    env.ok(&[
        "--extract",
        s(&source),
        "--out",
        s(&dirs.out),
        "--work-dir",
        s(&dirs.work),
        "--progress",
        "none",
    ]);

    assert_eq!(work_folders(&dirs.work), [format!("{WORK_PREFIX}live")]);
    assert_eq!(entries(&dirs.out), ["fresh export.mbox"]);
}

#[test]
fn a_file_name_for_several_mailboxes_is_a_usage_error_and_writes_nothing() {
    let env = env();
    let dirs = dirs(&env);
    let zip = dirs.src.join("export.zip");
    two_entry_zip(&zip);

    let (code, stderr) = env.fails(&[
        "--extract",
        s(&zip),
        "--out",
        s(&dirs.out),
        "--file-name",
        "all",
        "--work-dir",
        s(&dirs.work),
        "--progress",
        "none",
    ]);

    assert_eq!(code, 2, "{stderr}");
    assert!(stderr.contains("--file-name"), "{stderr}");
    assert!(entries(&dirs.out).is_empty());
    assert!(work_folders(&dirs.work).is_empty());
}

#[test]
fn an_export_never_replaces_a_registered_mailbox_file_nor_goes_into_the_data_folder() {
    let env = env();
    let dirs = dirs(&env);
    let source = dirs.src.join("fresh.mbox");
    std::fs::copy(fixture(), &source).expect("copy");
    let registered = std::fs::read(&env.mbox).expect("registered mbox");
    let parent = env.mbox.parent().expect("parent");

    let (code, stderr) = env.fails(&[
        "--extract",
        s(&source),
        "--query",
        QUERY,
        "--out",
        s(parent),
        "--file-name",
        "gmail-takeout-sample",
        "--overwrite",
        "--work-dir",
        s(&dirs.work),
        "--progress",
        "none",
    ]);
    assert_eq!(code, 1, "{stderr}");
    assert!(stderr.contains("never replaces mail"), "{stderr}");
    assert_eq!(std::fs::read(&env.mbox).expect("mbox"), registered);
    assert!(work_folders(&dirs.work).is_empty());

    let (code, stderr) = env.fails(&[
        "--extract",
        s(&source),
        "--out",
        s(&env.data),
        "--work-dir",
        s(&dirs.work),
    ]);
    assert_eq!(code, 2, "{stderr}");
    assert!(stderr.contains("data folder"), "{stderr}");
    assert!(work_folders(&dirs.work).is_empty());
}

#[test]
fn a_missing_path_fails_with_exit_6_and_the_other_sources_are_still_exported() {
    let env = env();
    let dirs = dirs(&env);
    let source = dirs.src.join("fresh.mbox");
    std::fs::copy(fixture(), &source).expect("copy");
    let missing = dirs.src.join("missing.mbox");

    let output = env.run(&[
        "--extract",
        s(&missing),
        s(&source),
        "--query",
        QUERY,
        "--out",
        s(&dirs.out),
        "--work-dir",
        s(&dirs.work),
        "--progress",
        "none",
        "--json",
    ]);

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(6), "{stderr}");
    assert!(stderr.contains("missing.mbox"), "{stderr}");
    let result: Value = serde_json::from_slice(&output.stdout).expect("JSON stdout");
    assert_eq!(result["indexed"], true);
    assert_eq!(names(&result["sources"]), ["fresh"]);
    assert_eq!(result["exports"].as_array().map(Vec::len), Some(1));
    assert_eq!(entries(&dirs.out), ["fresh export.mbox"]);
    assert!(work_folders(&dirs.work).is_empty());

    let (code, stderr) = env.fails(&[
        "--extract",
        s(&missing),
        "--out",
        s(&dirs.out),
        "--work-dir",
        s(&dirs.work),
        "--progress",
        "none",
    ]);
    assert_eq!(code, 6, "{stderr}");
    assert!(work_folders(&dirs.work).is_empty());
}

#[test]
fn a_query_that_matches_nothing_exports_nothing() {
    let env = env();
    let dirs = dirs(&env);
    let source = dirs.src.join("fresh.mbox");
    std::fs::copy(fixture(), &source).expect("copy");

    let (code, stderr) = env.fails(&[
        "--extract",
        s(&source),
        "--query",
        "subject:zzzznothing",
        "--out",
        s(&dirs.out),
        "--work-dir",
        s(&dirs.work),
        "--progress",
        "none",
    ]);

    assert_eq!(code, 1, "{stderr}");
    assert!(stderr.contains("no message matches"), "{stderr}");
    assert!(entries(&dirs.out).is_empty());
    assert!(work_folders(&dirs.work).is_empty());
}

/// Arguments of an extraction of `paths` into `out`, matching `QUERY`, in the work folder
/// `work`, without progress lines.
fn extract_args<'a>(paths: &[&'a str], out: &'a str, work: &'a str) -> Vec<&'a str> {
    let mut args = vec!["--extract"];
    args.extend_from_slice(paths);
    args.extend([
        "--query",
        QUERY,
        "--out",
        out,
        "--work-dir",
        work,
        "--progress",
        "none",
    ]);
    args
}

#[test]
fn an_existing_destination_of_the_second_mailbox_writes_nothing() {
    let env = env();
    let dirs = dirs(&env);
    let zip = dirs.src.join("export.zip");
    two_entry_zip(&zip);
    // A first extraction into another folder gives the names of both export files.
    let first_out = dirs.src.join("first");
    std::fs::create_dir(&first_out).expect("mkdir");
    let first = env.json(&extract_args(&[s(&zip)], s(&first_out), s(&dirs.work)));
    let exports = first["exports"].as_array().expect("exports");
    assert_eq!(exports.len(), 2, "{first}");
    let second = exports[1]["file_name"].as_str().expect("file name");
    std::fs::write(dirs.out.join(second), b"keep me").expect("existing file");

    let (code, stderr) = env.fails(&extract_args(&[s(&zip)], s(&dirs.out), s(&dirs.work)));

    assert_eq!(code, 4, "{stderr}");
    assert!(stderr.contains(second), "{stderr}");
    assert!(stderr.contains("already exists"), "{stderr}");
    assert!(stderr.contains("nothing was exported"), "{stderr}");
    assert_eq!(
        entries(&dirs.out),
        [second],
        "the first file is not written"
    );
    assert_eq!(
        std::fs::read(dirs.out.join(second)).expect("existing"),
        b"keep me"
    );
    assert!(work_folders(&dirs.work).is_empty());
}

#[test]
fn two_mailboxes_with_one_export_name_write_nothing() {
    let env = env();
    let dirs = dirs(&env);
    // Two zips with the same file name hold mailboxes with the same names.
    let (a, b) = (dirs.src.join("a"), dirs.src.join("b"));
    std::fs::create_dir(&a).expect("mkdir a");
    std::fs::create_dir(&b).expect("mkdir b");
    two_entry_zip(&a.join("export.zip"));
    two_entry_zip(&b.join("export.zip"));
    let (zip_a, zip_b) = (a.join("export.zip"), b.join("export.zip"));

    let (code, stderr) = env.fails(&extract_args(
        &[s(&zip_a), s(&zip_b)],
        s(&dirs.out),
        s(&dirs.work),
    ));

    assert_eq!(code, 4, "{stderr}");
    assert!(stderr.contains("would both be exported to"), "{stderr}");
    assert!(entries(&dirs.out).is_empty(), "{:?}", entries(&dirs.out));
    assert!(work_folders(&dirs.work).is_empty());

    // --overwrite does not let the second file replace the first one either.
    let mut args = extract_args(&[s(&zip_a), s(&zip_b)], s(&dirs.out), s(&dirs.work));
    args.push("--overwrite");
    let (code, stderr) = env.fails(&args);
    assert_eq!(code, 4, "{stderr}");
    assert!(entries(&dirs.out).is_empty(), "{:?}", entries(&dirs.out));
}

/// A failure found only while writing (the second source cannot be read) after a file was
/// written: exit 6, the written file listed on stdout and on stderr with the failing mailbox.
#[cfg(unix)]
#[test]
fn a_failed_export_after_a_written_file_exits_6_and_lists_the_written_file() {
    use std::os::unix::fs::PermissionsExt as _;

    let env = env();
    let dirs = dirs(&env);
    let copy = env._tmp.path().join("gmail-takeout-sample-copy.mbox");
    let mode = std::fs::metadata(&copy).expect("copy").permissions().mode();
    std::fs::set_permissions(&copy, std::fs::Permissions::from_mode(0o000)).expect("chmod");
    if std::fs::File::open(&copy).is_ok() {
        // Running as root: the file stays readable, the failure cannot be simulated.
        std::fs::set_permissions(&copy, std::fs::Permissions::from_mode(mode)).expect("chmod");
        eprintln!("skipped: an unreadable file can still be read by this user");
        return;
    }
    let mut args = extract_args(&[s(&env.mbox), s(&copy)], s(&dirs.out), s(&dirs.work));
    args.push("--json");

    let output = env.run(&args);
    std::fs::set_permissions(&copy, std::fs::Permissions::from_mode(mode)).expect("chmod");

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(6), "{stderr}");
    let result: Value = serde_json::from_slice(&output.stdout).expect("JSON stdout");
    assert_eq!(result["indexed"], false);
    let exports = result["exports"].as_array().expect("exports");
    assert_eq!(exports.len(), 1, "{result}");
    assert_eq!(exports[0]["file_name"], "gmail-takeout-sample export.mbox");
    let written = exports[0]["path"].as_str().expect("path");
    assert!(
        stderr.contains("\"gmail-takeout-sample-copy\" was not exported"),
        "{stderr}"
    );
    // The mailbox is ready: the text names the unreadable file, not an indexing.
    assert!(
        stderr.contains("mailbox \"gmail-takeout-sample-copy\" is ready, but its mail file "),
        "{stderr}"
    );
    assert!(
        stderr.contains("gmail-takeout-sample-copy.mbox cannot be read: "),
        "{stderr}"
    );
    assert!(!stderr.contains("(indexing)"), "{stderr}");
    assert!(
        stderr.contains(&format!("already written: {written}.")),
        "{stderr}"
    );
    assert_eq!(entries(&dirs.out), ["gmail-takeout-sample export.mbox"]);
}

/// Ctrl-C during the indexing: exit 130, nothing on stdout, nothing exported, the work folder
/// deleted. The signal is sent once the first progress event shows the job running.
#[cfg(unix)]
#[test]
fn an_interrupted_extraction_deletes_its_work_folder() {
    use std::io::Read as _;

    let env = env();
    let dirs = dirs(&env);
    let source = dirs.src.join("large.mbox");
    // Large enough that the indexing has seconds left after its first progress event (about
    // 0.8 s for 20,000 messages in a debug build), so the signal always lands while it runs.
    common::generated_mbox(&source, 150_000);

    let mut child = env.spawn(&[
        "--extract",
        s(&source),
        "--out",
        s(&dirs.out),
        "--work-dir",
        s(&dirs.work),
        "--progress",
        "json",
    ]);
    let mut stderr = std::io::BufReader::new(child.stderr.take().expect("stderr"));
    common::wait_for_progress_event(&mut stderr, "indexing-progress");
    let pid = libc::pid_t::try_from(child.id()).expect("pid");
    // SAFETY: sends SIGINT to the child process started above, which is still running (its
    // stderr is open).
    let sent = unsafe { libc::kill(pid, libc::SIGINT) };
    assert_eq!(sent, 0, "kill");
    let mut rest = String::new();
    stderr.read_to_string(&mut rest).expect("stderr");
    let output = child.wait_with_output().expect("wait");

    assert_eq!(output.status.code(), Some(130), "{rest}");
    assert!(output.stdout.is_empty());
    assert!(rest.contains("interrupted:"), "{rest}");
    assert!(entries(&dirs.out).is_empty());
    assert!(work_folders(&dirs.work).is_empty());
}
