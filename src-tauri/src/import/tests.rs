use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use super::writer::{envelope_for_tests, escape_for_tests};
use super::*;
use crate::mbox::{MboxSplitter, envelope_date, parse_message, unescape_mboxrd};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/eml")
        .join(name)
}

fn copy(name: &str, dest: &Path) {
    if let Some(dir) = dest.parent() {
        std::fs::create_dir_all(dir).expect("mkdir");
    }
    std::fs::copy(fixture(name), dest).expect("copy fixture");
}

fn never() -> AtomicBool {
    AtomicBool::new(false)
}

/// Imports `files` into a new mbox file and returns its raw messages.
fn import(files: &[SourceFile]) -> (Vec<Vec<u8>>, ImportOutcome) {
    let tmp = tempfile::tempdir().expect("tmp");
    let dest = tmp.path().join("out.mbox");
    let outcome = write_import(files, &dest, &never(), &mut |_| {}).expect("import");
    let messages = MboxSplitter::open(&dest)
        .expect("open")
        .map(|m| m.expect("message").bytes)
        .collect();
    (messages, outcome)
}

fn source(path: &Path) -> Vec<SourceFile> {
    list_source(
        path,
        message_kind(path).unwrap_or(MailboxKind::Eml),
        &[],
        &never(),
    )
    .expect("list")
    .files
}

fn names(files: &[SourceFile], root: &Path) -> Vec<String> {
    files
        .iter()
        .map(|f| {
            f.path
                .strip_prefix(root)
                .expect("inside")
                .to_string_lossy()
                .replace('\\', "/")
        })
        .collect()
}

fn header<'a>(m: &'a crate::mbox::ParsedMessage, name: &str) -> Option<&'a str> {
    m.headers
        .iter()
        .find(|h| h.name.eq_ignore_ascii_case(name))
        .map(|h| h.value.as_str())
}

// ------------------------------------------------------------------------ detection

#[test]
fn kinds_follow_the_extension_or_the_directory() {
    let tmp = tempfile::tempdir().expect("tmp");
    let cases = [
        ("a.eml", Some(MailboxKind::Eml)),
        ("b.EMLX", Some(MailboxKind::Emlx)),
        ("c.mbox", Some(MailboxKind::Mbox)),
        ("d.MBX", Some(MailboxKind::Mbox)),
        ("Inbox", Some(MailboxKind::Mbox)),
        ("e.pdf", None),
    ];
    for (name, expected) in cases {
        let path = tmp.path().join(name);
        std::fs::write(&path, b"x").expect("write");
        match (detect_kind(&path), expected) {
            (Ok(kind), Some(expected)) => assert_eq!(kind, expected, "{name}"),
            (Err(e), None) => {
                assert_eq!(e.code(), Some(ErrorCode::UnsupportedFile), "{name}");
                assert_eq!(
                    e.to_string(),
                    crate::messages::ErrorCode::UnsupportedFile
                        .render(&crate::messages::params([("extension", "pdf".to_string())]))
                );
            }
            (other, _) => panic!("{name}: {other:?}"),
        }
    }
    assert_eq!(detect_kind(tmp.path()).expect("dir"), MailboxKind::Folder);
    assert!(matches!(
        detect_kind(&tmp.path().join("absent.eml")),
        Err(AppError::Io(_))
    ));
}

#[test]
fn message_detection_tolerates_bom_crlf_and_an_envelope() {
    assert!(looks_like_message(b"From: a@b.c\nSubject: x\n\nbody"));
    assert!(looks_like_message(
        b"\xEF\xBB\xBFReturn-Path: <a@b.c>\r\nFrom: a@b.c\r\n"
    ));
    assert!(looks_like_message(
        b"From a@b.c Mon Jan  1 10:00:00 2024\nFrom: a@b.c\n"
    ));
    assert!(looks_like_message(b"Subject : obsolete space\n"));
    assert!(!looks_like_message(
        b"These are plain notes, not an email.\n"
    ));
    assert!(!looks_like_message(b""));
    assert!(!looks_like_message(b": no name\n"));
    assert!(!looks_like_message(b"\x00\x01binary"));
}

#[test]
fn message_files_are_checked_before_import() {
    check_message_file(&fixture("simple.eml"), MailboxKind::Eml).expect("eml");
    check_message_file(&fixture("crlf-bom.eml"), MailboxKind::Eml).expect("crlf");
    check_message_file(&fixture("apple.emlx"), MailboxKind::Emlx).expect("emlx");
    let err = check_message_file(&fixture("not-mail.eml"), MailboxKind::Eml).expect_err("notes");
    assert_eq!(err.code(), Some(ErrorCode::UnsupportedFile));
    // An emlx without its byte count line is not an emlx.
    let err = check_message_file(&fixture("simple.eml"), MailboxKind::Emlx).expect_err("no count");
    assert_eq!(err.code(), Some(ErrorCode::UnsupportedFile));
}

// ------------------------------------------------------------------------ writing

#[test]
fn single_eml_becomes_one_mbox_message_with_an_envelope() {
    let (messages, outcome) = import(&source(&fixture("simple.eml")));
    assert_eq!(
        outcome,
        ImportOutcome {
            messages: 1,
            errors: 0
        }
    );
    assert_eq!(
        messages.len(),
        1,
        "the From line of the body must not split"
    );
    let raw = &messages[0];
    let first_line = raw.split(|b| *b == b'\n').next().expect("line");
    assert_eq!(
        first_line,
        b"From alice@example.com Tue Jan  2 09:00:00 2024"
    );
    assert!(
        raw.windows(18).any(|w| w == b"\n>From bob@example"),
        "envelope-like line escaped"
    );
    assert!(
        raw.windows(9).any(|w| w == b"\n>>From a"),
        "quoted line escaped once more"
    );
    let parsed = parse_message(raw);
    assert_eq!(parsed.subject.as_deref(), Some("Simple message"));
    assert_eq!(parsed.message_id.as_deref(), Some("simple-1@example.com"));
}

#[test]
fn round_trip_keeps_headers_and_body() {
    for name in ["simple.eml", "crlf-bom.eml"] {
        let original = std::fs::read(fixture(name)).expect("read");
        let original = original.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&original);
        let (messages, _) = import(&source(&fixture(name)));
        let before = parse_message(original);
        let after = parse_message(&messages[0]);
        assert_eq!(after.headers, before.headers, "{name}");
        assert_eq!(after.subject, before.subject, "{name}");
        assert_eq!(after.from, before.from, "{name}");
        assert_eq!(after.date, before.date, "{name}");
        // The body as written in the file (parsing the bare file would unescape its `>From`).
        let text = String::from_utf8_lossy(original).replace("\r\n", "\n");
        let body = text
            .split_once("\n\n")
            .map(|(_, body)| body.trim_end())
            .expect("body");
        assert_eq!(
            after.text_body.as_deref().map(str::trim_end),
            Some(body),
            "{name}"
        );
        // Byte for byte once unescaped: envelope + original + separator.
        let unescaped = unescape_mboxrd(&messages[0]).into_owned();
        let eol = unescaped
            .iter()
            .position(|b| *b == b'\n')
            .expect("envelope")
            + 1;
        assert_eq!(&unescaped[eol..unescaped.len() - 1], original, "{name}");
    }
}

#[test]
fn crlf_message_with_bom_uses_the_return_path() {
    let (messages, _) = import(&source(&fixture("crlf-bom.eml")));
    let raw = &messages[0];
    assert!(raw.starts_with(b"From bounce@lists.example Wed Jan  3 08:30:00 2024\n"));
    assert!(!raw.windows(3).any(|w| w == b"\xEF\xBB\xBF"), "BOM dropped");
    let parsed = parse_message(raw);
    assert_eq!(parsed.subject.as_deref(), Some("CRLF with a BOM"));
    assert_eq!(
        header(&parsed, "Return-Path"),
        Some("<bounce@lists.example>")
    );
    assert!(
        parsed
            .text_body
            .as_deref()
            .is_some_and(|t| t.contains("Second line of the body."))
    );
}

#[test]
fn emlx_message_is_bounded_by_its_byte_count_and_the_plist_is_ignored() {
    let (messages, outcome) = import(&source(&fixture("apple.emlx")));
    assert_eq!(outcome.messages, 1);
    let raw = &messages[0];
    assert!(raw.starts_with(b"From claire@example.org Thu Jan  4 17:45:00 2024\n"));
    assert!(
        !raw.windows(6).any(|w| w == b"<plist"),
        "plist must not be imported"
    );
    let parsed = parse_message(raw);
    assert_eq!(parsed.subject.as_deref(), Some("Apple Mail message"));
    assert_eq!(
        parsed.text_body.as_deref().map(str::trim_end),
        Some("Sent from Apple Mail, stored as an emlx file.")
    );
}

#[test]
fn envelope_falls_back_to_mailer_daemon_and_the_file_date() {
    // 2024-03-05 06:07:08 UTC
    let mtime = 1_709_618_828;
    let line = envelope_for_tests(b"Subject: no sender, no date\n\n", mtime);
    assert_eq!(line, "From MAILER-DAEMON Tue Mar  5 06:07:08 2024\n");
    assert_eq!(envelope_date(line.trim_end()), Some(mtime));
    // Bounce Return-Path `<>` and an invalid From address: MAILER-DAEMON too.
    let line = envelope_for_tests(b"Return-Path: <>\nFrom: Nobody\nDate: garbage\n\n", mtime);
    assert!(line.starts_with("From MAILER-DAEMON Tue Mar  5"), "{line}");
    // Every generated envelope is recognised by the splitter's parser.
    let line = envelope_for_tests(
        b"From: a@b.example\nDate: Sat, 1 Feb 2003 4:05:06 -0700\n\n",
        0,
    );
    assert_eq!(line, "From a@b.example Sat Feb  1 11:05:06 2003\n");
    assert!(envelope_date(line.trim_end()).is_some());
}

#[test]
fn mboxrd_escaping_is_exact_whatever_the_chunking() {
    let input: &[u8] = b"From x\n>From y\n>>From z\nFromage\n>Fro\nx From y\n>\nFrom";
    // `From` without a space at the end of the input stays unescaped: it is not `From `.
    let expected = b">From x\n>>From y\n>>>From z\nFromage\n>Fro\nx From y\n>\nFrom\n\n".to_vec();
    assert_eq!(escape_for_tests(&[input]), expected);
    let bytes: Vec<&[u8]> = input.chunks(1).collect();
    assert_eq!(escape_for_tests(&bytes), expected, "byte by byte");
    let split: Vec<&[u8]> = input.chunks(3).collect();
    assert_eq!(escape_for_tests(&split), expected, "by 3");
    assert_eq!(
        unescape_mboxrd(&expected).as_ref(),
        [input, b"\n\n"].concat().as_slice()
    );
}

#[test]
fn files_that_are_not_messages_or_unreadable_are_counted_as_errors() {
    let tmp = tempfile::tempdir().expect("tmp");
    let notes = tmp.path().join("notes.eml");
    copy("not-mail.eml", &notes);
    let mut files = source(&notes);
    files.extend(source(&fixture("simple.eml")));
    files.push(SourceFile {
        path: tmp.path().join("vanished.eml"),
        size: 10,
        mtime: 0,
        label: None,
    });
    let (messages, outcome) = import(&files);
    assert_eq!(
        outcome,
        ImportOutcome {
            messages: 1,
            errors: 2
        }
    );
    assert_eq!(messages.len(), 1);
}

#[test]
fn import_reports_progress_and_can_be_cancelled() {
    let files = [
        source(&fixture("simple.eml")),
        source(&fixture("apple.emlx")),
    ]
    .concat();
    let tmp = tempfile::tempdir().expect("tmp");
    let mut reports = Vec::new();
    write_import(&files, &tmp.path().join("a.mbox"), &never(), &mut |p| {
        reports.push(p)
    })
    .expect("import");
    let last = reports.last().expect("final report");
    assert_eq!(last.files_read, 2);
    assert_eq!(last.bytes_read, files.iter().map(|f| f.size).sum::<u64>());
    let cancel = AtomicBool::new(true);
    let err = write_import(&files, &tmp.path().join("b.mbox"), &cancel, &mut |_| {});
    assert!(matches!(err, Err(AppError::Cancelled)));
}

// ------------------------------------------------------------------------ folders

/// root/
///   b.eml, a.EML, notes.txt, .hidden.eml
///   sub/c.emlx, sub/deeper/d.eml
///   .git/e.eml (hidden folder)
fn sample_tree(root: &Path) {
    copy("simple.eml", &root.join("b.eml"));
    copy("crlf-bom.eml", &root.join("a.EML"));
    copy("not-mail.eml", &root.join("notes.txt"));
    copy("simple.eml", &root.join(".hidden.eml"));
    copy("apple.emlx", &root.join("sub/c.emlx"));
    copy("simple.eml", &root.join("sub/deeper/d.eml"));
    copy("simple.eml", &root.join(".git/e.eml"));
}

#[test]
fn folder_lists_mail_files_recursively_sorted_and_skips_hidden_and_other_files() {
    let tmp = tempfile::tempdir().expect("tmp");
    sample_tree(tmp.path());
    let files = list_source(tmp.path(), MailboxKind::Folder, &[], &never())
        .expect("list")
        .files;
    assert_eq!(
        names(&files, tmp.path()),
        ["a.EML", "b.eml", "sub/c.emlx", "sub/deeper/d.eml"]
    );
    let (messages, outcome) = import(&files);
    assert_eq!(
        outcome,
        ImportOutcome {
            messages: 4,
            errors: 0
        }
    );
    let subjects: Vec<Option<String>> = messages.iter().map(|m| parse_message(m).subject).collect();
    assert_eq!(
        subjects,
        [
            Some("CRLF with a BOM".to_string()),
            Some("Simple message".to_string()),
            Some("Apple Mail message".to_string()),
            Some("Simple message".to_string()),
        ]
    );
}

#[cfg(unix)]
#[test]
fn symbolic_links_are_never_followed() {
    let tmp = tempfile::tempdir().expect("tmp");
    let root = tmp.path().join("root");
    let outside = tmp.path().join("outside");
    copy("simple.eml", &root.join("inside.eml"));
    copy("simple.eml", &outside.join("secret.eml"));
    std::os::unix::fs::symlink(&outside, root.join("link-dir")).expect("dir link");
    std::os::unix::fs::symlink(outside.join("secret.eml"), root.join("link.eml"))
        .expect("file link");
    let files = list_source(&root, MailboxKind::Folder, &[], &never())
        .expect("list")
        .files;
    assert_eq!(names(&files, &root), ["inside.eml"]);
    // A selection never follows a link either.
    let files = list_source(
        &root,
        MailboxKind::Folder,
        &[
            root.join("inside.eml"),
            root.join("link.eml"),
            outside.join("secret.eml"),
        ],
        &never(),
    )
    .expect("members")
    .files;
    assert_eq!(names(&files, &root), ["inside.eml"]);
}

#[test]
fn a_file_without_messages_is_not_a_mailbox() {
    let tmp = tempfile::tempdir().expect("tmp");
    let path = tmp.path().join("Notes.mbox");
    let check = |content: &[u8]| {
        std::fs::write(&path, content).expect("write");
        check_mbox_file(&path)
    };
    let message = b"From a@example.com Mon Jan  1 10:00:00 2024\nSubject: a\n\nb\n";
    check(message).expect("mbox");
    check(b"").expect("an empty mailbox");
    check(b"\n\n").expect("an empty mailbox");
    // The end of a message cut from another file, longer than the first read.
    let mut cut = vec![b'x'; SNIFF_BYTES as usize + 10];
    cut.extend_from_slice(b"\n\n");
    cut.extend_from_slice(message);
    check(&cut).expect("cut mbox");
    for other in [
        &b"Shopping list\nFrom here on, nothing\n"[..],
        b"\x89PNG\r\n\x1a\n\0\0",
    ] {
        let err = check(other).expect_err("not a mailbox");
        assert_eq!(err.code(), Some(ErrorCode::NotAMailbox));
        assert_eq!(
            err.to_string(),
            "\"Notes.mbox\" is not a mailbox: no message was found in it"
        );
    }
}

#[test]
fn folder_without_mail_files_is_refused_with_a_code() {
    let tmp = tempfile::tempdir().expect("tmp");
    copy("not-mail.eml", &tmp.path().join("notes.txt"));
    copy("simple.eml", &tmp.path().join(".hidden.eml"));
    let err = list_source(tmp.path(), MailboxKind::Folder, &[], &never()).expect_err("empty");
    assert_eq!(err.code(), Some(ErrorCode::NoMailFilesInFolder));
    assert_eq!(err.to_string(), "The folder contains no .eml or .emlx file");
}

#[test]
fn folder_above_the_file_cap_is_refused_with_a_code() {
    let tmp = tempfile::tempdir().expect("tmp");
    for i in 0..4 {
        copy("simple.eml", &tmp.path().join(format!("{i}.eml")));
    }
    assert_eq!(
        walk_folder(tmp.path(), 4, &never())
            .expect("at the cap")
            .files
            .len(),
        4
    );
    let err = walk_folder(tmp.path(), 3, &never()).expect_err("above");
    assert_eq!(err.code(), Some(ErrorCode::TooManyFiles));
    assert_eq!(
        err.to_string(),
        "The folder contains more than 3 mail files"
    );
    assert_eq!(MAX_IMPORT_FILES, 500_000);
}

#[test]
fn folder_signature_counts_files_sizes_and_newest_mtime() {
    let tmp = tempfile::tempdir().expect("tmp");
    sample_tree(tmp.path());
    let before =
        source_signature(tmp.path(), MailboxKind::Folder, &[], &never()).expect("signature");
    let files = list_source(tmp.path(), MailboxKind::Folder, &[], &never())
        .expect("list")
        .files;
    assert_eq!(before.files, 4);
    assert_eq!(before.size, files.iter().map(|f| f.size).sum::<u64>());
    assert_eq!(
        before.mtime,
        files.iter().map(|f| f.mtime).max().unwrap_or(0)
    );
    // A non-mail file does not change it; a new message does.
    copy("not-mail.eml", &tmp.path().join("other.txt"));
    assert_eq!(
        source_signature(tmp.path(), MailboxKind::Folder, &[], &never()).expect("same"),
        before
    );
    copy("apple.emlx", &tmp.path().join("sub/new.emlx"));
    let after = source_signature(tmp.path(), MailboxKind::Folder, &[], &never()).expect("after");
    assert_eq!(after.files, 5);
    assert_ne!(after, before);
    // A single file: size, mtime, one file.
    let single =
        source_signature(&fixture("simple.eml"), MailboxKind::Eml, &[], &never()).expect("eml");
    assert_eq!(single.files, 1);
    assert_eq!(
        single.size,
        std::fs::metadata(fixture("simple.eml"))
            .expect("meta")
            .len()
    );
}

#[test]
fn several_files_share_their_deepest_common_parent() {
    let root = Path::new("/mail");
    assert_eq!(
        common_parent(&[root.join("a/x.eml"), root.join("a/y.eml")]),
        Some(root.join("a"))
    );
    assert_eq!(
        common_parent(&[
            root.join("a/b/x.eml"),
            root.join("a/c/y.eml"),
            root.join("a/b/d/z.eml")
        ]),
        Some(root.join("a"))
    );
    assert_eq!(
        common_parent(&[root.join("x.eml")]),
        Some(root.to_path_buf())
    );
    assert_eq!(common_parent(&[]), None);
}

#[test]
fn registry_values_of_the_kind_are_snake_case() {
    assert_eq!(
        serde_json::to_string(&MailboxKind::Folder).expect("json"),
        "\"folder\""
    );
    assert_eq!(
        serde_json::to_string(&MailboxKind::Emlx).expect("json"),
        "\"emlx\""
    );
    assert_eq!(MailboxKind::default(), MailboxKind::Mbox);
    assert!(!MailboxKind::Mbox.is_imported());
    assert!(MailboxKind::Eml.is_imported());
    for (kind, value) in [
        (MailboxKind::Maildir, "\"maildir\""),
        (MailboxKind::ArchiveZip, "\"archive_zip\""),
        (MailboxKind::Gzip, "\"gzip\""),
    ] {
        assert_eq!(serde_json::to_string(&kind).expect("json"), value);
        assert!(kind.is_imported());
    }
    assert!(MailboxKind::Maildir.is_folder() && MailboxKind::Folder.is_folder());
    assert!(!MailboxKind::Gzip.is_folder() && MailboxKind::Gzip.is_compressed());
    assert!(MailboxKind::ArchiveZip.is_compressed() && !MailboxKind::Folder.is_compressed());
}

// ------------------------------------------------------------------------ v0.8 sources

#[test]
fn archives_gzip_and_maildir_kinds() {
    let tmp = tempfile::tempdir().expect("tmp");
    for (name, expected) in [
        ("t.zip", Ok(MailboxKind::ArchiveZip)),
        ("T.ZIP", Ok(MailboxKind::ArchiveZip)),
        ("a.mbox.gz", Ok(MailboxKind::Gzip)),
        ("a.mbx.GZ", Ok(MailboxKind::Gzip)),
        ("Inbox.gz", Ok(MailboxKind::Gzip)),
        ("a.tar.gz", Err("tar.gz")),
        ("a.EML.gz", Err("eml.gz")),
    ] {
        let path = tmp.path().join(name);
        std::fs::write(&path, b"x").expect("write");
        match (detect_kind(&path), expected) {
            (Ok(kind), Ok(expected)) => assert_eq!(kind, expected, "{name}"),
            (Err(AppError::Coded { code, params }), Err(ext)) => {
                assert_eq!(code, ErrorCode::UnsupportedFile, "{name}");
                assert_eq!(params.get("extension").map(String::as_str), Some(ext));
            }
            (other, _) => panic!("{name}: {other:?}"),
        }
    }
    // A folder with `cur/` or `new/` is a Maildir, even with loose .eml files.
    let maildir = tmp.path().join("box");
    std::fs::create_dir_all(maildir.join("new")).expect("mkdir");
    std::fs::write(maildir.join("loose.eml"), "From: a\n\nb\n").expect("write");
    assert_eq!(detect_kind(&maildir).expect("dir"), MailboxKind::Maildir);
    // Subfolders holding cur/ without one at the root: a folder of .eml files.
    let parent = tmp.path().join("parent");
    std::fs::create_dir_all(parent.join(".Sent").join("cur")).expect("mkdir");
    assert_eq!(detect_kind(&parent).expect("dir"), MailboxKind::Folder);
}

#[test]
fn compressed_sources_are_listed_as_one_file() {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/archives/inbox.mbox.gz");
    let listing = list_source(&path, MailboxKind::Gzip, &[], &never()).expect("list");
    assert_eq!(listing.files.len(), 1);
    assert_eq!(listing.files[0].path, path);
    let maildir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/archives/maildir");
    let sig = source_signature(&maildir, MailboxKind::Maildir, &[], &never()).expect("sig");
    assert_eq!(sig.files, 6);
}

#[test]
fn labels_are_written_into_the_import_and_read_back() {
    let tmp = tempfile::tempdir().expect("tmp");
    let root = tmp.path().join("box");
    std::fs::create_dir_all(root.join("cur")).expect("mkdir");
    std::fs::create_dir_all(root.join(".Sent, old").join("cur")).expect("mkdir");
    std::fs::write(
        root.join("cur").join("1.a"),
        "From: a@example.com\r\nX-Mbox-Viewer-Labels: Forged,\r\n Other\r\nSubject: crlf\r\n\r\nbody\r\n",
    )
    .expect("write");
    std::fs::write(
        root.join(".Sent, old").join("cur").join("2.a"),
        "From: b@example.com\nSubject: sent\nX-Gmail-Labels: Starred\n\nbody\n",
    )
    .expect("write");
    let listing = list_source(&root, MailboxKind::Maildir, &[], &never()).expect("list");
    let (mut messages, outcome) = import(&listing.files);
    assert_eq!(outcome.messages, 2);
    // Sorted by path: `.Sent, old/` comes before `cur/`.
    messages.reverse();
    let first = String::from_utf8_lossy(&messages[0]).into_owned();
    assert!(
        first.contains("\nX-Mbox-Viewer-Labels: Inbox\r\nFrom: a@example.com\r\n"),
        "{first:?}"
    );
    assert!(
        !first.contains("Forged") && !first.contains(" Other"),
        "{first:?}"
    );
    let parsed = crate::mbox::parse_message(&messages[0]);
    assert_eq!(parsed.labels, ["Inbox"]);
    assert!(header(&parsed, "X-Mbox-Viewer-Labels").is_none());
    assert_eq!(parsed.subject.as_deref(), Some("crlf"));
    let second = crate::mbox::parse_message(&messages[1]);
    assert_eq!(second.labels, ["Starred", "Sent, old"]);
    let raw = String::from_utf8_lossy(&messages[1]).into_owned();
    assert!(
        raw.contains("X-Mbox-Viewer-Labels: \"Sent, old\"\n"),
        "{raw:?}"
    );
}

// `?` is not allowed in Windows file names.
#[cfg(unix)]
#[test]
fn folder_names_written_as_encoded_words_stay_one_literal_label() {
    let tmp = tempfile::tempdir().expect("tmp");
    let root = tmp.path().join("box");
    std::fs::create_dir_all(root.join("cur")).expect("mkdir");
    for folder in ["=?utf-8?q?a=2Cb?=", ".=?utf-8?b?QQ0KWC1FdmlsOiAx?="] {
        std::fs::create_dir_all(root.join(folder).join("cur")).expect("mkdir");
        std::fs::write(
            root.join(folder).join("cur").join("1.a"),
            "From: a@example.com\nSubject: s\n\nbody\n",
        )
        .expect("write");
    }
    let listing = list_source(&root, MailboxKind::Maildir, &[], &never()).expect("list");
    let (messages, outcome) = import(&listing.files);
    assert_eq!(outcome.messages, 2);
    let mut labels: Vec<Vec<String>> = messages
        .iter()
        .map(|m| crate::mbox::parse_message(m).labels)
        .collect();
    labels.sort();
    assert_eq!(
        labels,
        [
            vec!["=?utf-8?b?QQ0KWC1FdmlsOiAx?=".to_string()],
            vec!["=?utf-8?q?a=2Cb?=".to_string()],
        ]
    );
}

#[test]
fn a_label_header_of_an_eml_file_is_dropped() {
    let tmp = tempfile::tempdir().expect("tmp");
    let path = tmp.path().join("a.eml");
    std::fs::write(
        &path,
        "X-Mbox-Viewer-Labels: Forged\nFrom: a@example.com\nSubject: s\n\nbody\n",
    )
    .expect("write");
    let (messages, outcome) = import(&source(&path));
    assert_eq!(outcome.messages, 1);
    let text = String::from_utf8_lossy(&messages[0]).into_owned();
    assert!(!text.contains("Forged"), "{text:?}");
    let parsed = crate::mbox::parse_message(&messages[0]);
    assert!(parsed.labels.is_empty());
    assert_eq!(parsed.subject.as_deref(), Some("s"));
}

// `:` is not allowed in Windows file names.
#[cfg(unix)]
#[test]
fn moving_a_maildir_message_changes_the_signature_but_a_flag_change_does_not() {
    let tmp = tempfile::tempdir().expect("tmp");
    let root = tmp.path().join("box");
    for folder in ["cur", ".Sent/cur", ".Archive/cur"] {
        std::fs::create_dir_all(root.join(folder)).expect("mkdir");
    }
    std::fs::write(root.join("cur").join("1.a:2,"), "From: a\n\nb\n").expect("write");
    let moved = root.join(".Sent").join("cur").join("2.a:2,S");
    std::fs::write(&moved, "From: b\n\nc\n").expect("write");
    let sig =
        |root: &Path| source_signature(root, MailboxKind::Maildir, &[], &never()).expect("sig");
    let before = sig(&root);
    assert_ne!(before.layout, 0);
    // Flag change: a rename inside the same folder.
    let flagged = root.join(".Sent").join("cur").join("2.a:2,RS");
    std::fs::rename(&moved, &flagged).expect("rename");
    assert_eq!(sig(&root), before);
    // Filed into another folder: same files, sizes and dates, other label.
    std::fs::rename(&flagged, root.join(".Archive").join("cur").join("2.a:2,RS")).expect("move");
    let after = sig(&root);
    assert_eq!(
        (after.size, after.mtime, after.files),
        (before.size, before.mtime, before.files)
    );
    assert_ne!(after, before);
    // Other sources have no layout.
    let eml = tmp.path().join("a.eml");
    std::fs::write(&eml, "From: a\n\nb\n").expect("write");
    assert_eq!(
        source_signature(&eml, MailboxKind::Eml, &[], &never())
            .expect("sig")
            .layout,
        0
    );
}

// ------------------------------------------------------------------------ review fixes (v0.5)

/// `.emlx` file whose first line announces `count` bytes for `message`, followed by a plist.
fn emlx_with_count(path: &Path, message: &[u8], count: usize) {
    let mut bytes = format!("{count}\n").into_bytes();
    bytes.extend_from_slice(message);
    bytes.extend_from_slice(
        b"<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\">\n<dict/>\n</plist>\n",
    );
    std::fs::write(path, bytes).expect("write");
}

const EMLX_MESSAGE: &[u8] = b"From: a@example.org\nSubject: counted\n\nbody line\n";

#[test]
fn wrong_emlx_byte_counts_are_recovered_at_the_plist_and_counted_as_errors() {
    let tmp = tempfile::tempdir().expect("tmp");
    let len = EMLX_MESSAGE.len();
    for (name, count) in [
        ("big.emlx", len + 60),
        ("small.emlx", len - 6),
        ("huge.emlx", len + 100_000),
    ] {
        let path = tmp.path().join(name);
        emlx_with_count(&path, EMLX_MESSAGE, count);
        let (messages, outcome) = import(&source(&path));
        assert_eq!(
            outcome,
            ImportOutcome {
                messages: 1,
                errors: 1
            },
            "{name}"
        );
        let parsed = parse_message(&messages[0]);
        assert_eq!(
            parsed.text_body.as_deref().map(str::trim_end),
            Some("body line"),
            "{name}"
        );
        assert!(
            !messages[0].windows(5).any(|w| w == b"<?xml"),
            "{name}: plist imported"
        );
    }
    // The exact count, with or without blank space before the plist: no error.
    let exact = tmp.path().join("exact.emlx");
    emlx_with_count(&exact, EMLX_MESSAGE, len);
    assert_eq!(
        import(&source(&exact)).1,
        ImportOutcome {
            messages: 1,
            errors: 0
        }
    );
    // A count of zero holds no message.
    let zero = tmp.path().join("zero.emlx");
    emlx_with_count(&zero, EMLX_MESSAGE, 0);
    assert_eq!(
        import(&source(&zero)).1,
        ImportOutcome {
            messages: 0,
            errors: 1
        }
    );
}

#[test]
fn emlx_check_reads_only_within_the_byte_count_and_refuses_zero() {
    let tmp = tempfile::tempdir().expect("tmp");
    let zero = tmp.path().join("zero.emlx");
    emlx_with_count(&zero, EMLX_MESSAGE, 0);
    let err = check_message_file(&zero, MailboxKind::Emlx).expect_err("zero count");
    assert_eq!(err.code(), Some(ErrorCode::UnsupportedFile));
    let three = tmp.path().join("three.emlx");
    emlx_with_count(&three, EMLX_MESSAGE, 3);
    let err =
        check_message_file(&three, MailboxKind::Emlx).expect_err("count inside the first header");
    assert_eq!(err.code(), Some(ErrorCode::UnsupportedFile));
}

/// Message file of `size` bytes: a header block, then a body of `x` lines.
fn big_message(path: &Path, size: usize) {
    let mut bytes = b"From: big@example.org\nSubject: big\n\n".to_vec();
    let line = [b'x'; 1023];
    while bytes.len() < size {
        bytes.extend_from_slice(&line);
        bytes.push(b'\n');
    }
    std::fs::write(path, bytes).expect("write");
}

#[test]
fn a_large_file_reports_bytes_and_can_be_cancelled_while_it_is_copied() {
    let tmp = tempfile::tempdir().expect("tmp");
    let path = tmp.path().join("big.eml");
    big_message(&path, 4 * 1024 * 1024);
    let files = source(&path);
    let size = files[0].size;
    // Every chunk is reported (no throttling): bytes grow inside the file.
    let mut reports = Vec::new();
    writer::write_import_every(
        &files,
        &tmp.path().join("a.mbox"),
        &never(),
        &mut |p| reports.push(p),
        std::time::Duration::ZERO,
    )
    .expect("import");
    assert!(
        reports
            .iter()
            .any(|p| p.files_read == 0 && p.bytes_read > 0 && p.bytes_read < size),
        "{reports:?}"
    );
    assert_eq!(
        reports.last().map(|p| (p.files_read, p.bytes_read)),
        Some((1, size))
    );
    // Cancelled during the copy of the only file: stops before its end.
    let cancel = AtomicBool::new(false);
    let mut seen = 0u64;
    let err = writer::write_import_every(
        &files,
        &tmp.path().join("b.mbox"),
        &cancel,
        &mut |p| {
            seen = p.bytes_read;
            cancel.store(true, std::sync::atomic::Ordering::SeqCst);
        },
        std::time::Duration::ZERO,
    );
    assert!(matches!(err, Err(AppError::Cancelled)), "{err:?}");
    assert!(seen < size, "cancelled after {seen} of {size} bytes");
}

#[cfg(target_os = "macos")]
#[test]
fn macos_hidden_flag_skips_files_and_folders() {
    let tmp = tempfile::tempdir().expect("tmp");
    let root = tmp.path();
    copy("simple.eml", &root.join("visible.eml"));
    copy("simple.eml", &root.join("flagged.eml"));
    copy("simple.eml", &root.join("Library/inside.eml"));
    for name in ["flagged.eml", "Library"] {
        let status = std::process::Command::new("chflags")
            .arg("hidden")
            .arg(root.join(name))
            .status()
            .expect("chflags");
        assert!(status.success());
    }
    let listing = list_source(root, MailboxKind::Folder, &[], &never()).expect("list");
    assert_eq!(names(&listing.files, root), ["visible.eml"]);
    assert_eq!(listing.unreadable, 0, "hidden entries are not errors");
}

#[cfg(unix)]
#[test]
fn unreadable_subfolders_are_counted_not_silently_dropped() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = tempfile::tempdir().expect("tmp");
    let root = tmp.path();
    copy("simple.eml", &root.join("top.eml"));
    copy("simple.eml", &root.join("locked/inner.eml"));
    let locked = root.join("locked");
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).expect("chmod");
    let readable_anyway = std::fs::read_dir(&locked).is_ok(); // running as root
    let listing = list_source(root, MailboxKind::Folder, &[], &never());
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).expect("chmod back");
    let listing = listing.expect("list");
    if !readable_anyway {
        assert_eq!(names(&listing.files, root), ["top.eml"]);
        assert_eq!(listing.unreadable, 1);
    }
}

#[test]
fn reserved_windows_device_names_are_recognised() {
    for name in [
        "CON.eml",
        "aux.eml",
        "Nul.emlx",
        "COM1.eml",
        "lpt9.eml",
        "prn",
        "COM1 .eml",
        "COM\u{b9}.eml",
    ] {
        assert!(is_reserved_device_name(OsStr::new(name)), "{name}");
    }
    for name in [
        "CONSOLE.eml",
        "COM0.eml",
        "COM10.eml",
        "a.eml",
        "nul-report.eml",
        "LPT.eml",
    ] {
        assert!(!is_reserved_device_name(OsStr::new(name)), "{name}");
    }
}

#[test]
fn probe_stops_at_the_first_mail_file_and_refuses_an_empty_folder() {
    let tmp = tempfile::tempdir().expect("tmp");
    sample_tree(tmp.path());
    probe_folder(tmp.path()).expect("has mail");
    let empty = tempfile::tempdir().expect("tmp");
    copy("not-mail.eml", &empty.path().join("notes.txt"));
    copy("simple.eml", &empty.path().join(".hidden/x.eml"));
    let err = probe_folder(empty.path()).expect_err("empty");
    assert_eq!(err.code(), Some(ErrorCode::NoMailFilesInFolder));
    let err = probe_folder(&empty.path().join("nope")).expect_err("missing");
    assert!(
        matches!(err, AppError::Io(ref e) if e.kind() == std::io::ErrorKind::NotFound),
        "{err:?}"
    );
}

#[test]
fn files_without_a_common_folder_below_the_root_have_no_common_parent() {
    assert_eq!(
        common_parent(&[PathBuf::from("/a/x.eml"), PathBuf::from("/b/y.eml")]),
        None
    );
    assert_eq!(
        common_parent(&[PathBuf::from("a.eml"), PathBuf::from("/x/b.eml")]),
        None
    );
    assert_eq!(
        common_parent(&[PathBuf::from("/x.eml"), PathBuf::from("/y.eml")]),
        None
    );
}

#[test]
fn apple_mail_export_bundles_open_their_inner_mbox_file() {
    let tmp = tempfile::tempdir().expect("tmp");
    let bundle = tmp.path().join("Inbox.mbox");
    std::fs::create_dir_all(&bundle).expect("mkdir");
    std::fs::write(
        bundle.join("mbox"),
        b"From a@b Mon Jan  1 00:00:00 2024\n\nx\n",
    )
    .expect("write");
    std::fs::write(bundle.join("table_of_contents"), b"x").expect("write");
    assert_eq!(apple_mail_export(&bundle), Some(bundle.join("mbox")));
    // Any other folder stays a folder of messages.
    let plain = tmp.path().join("Inbox");
    std::fs::create_dir_all(&plain).expect("mkdir");
    std::fs::write(plain.join("mbox"), b"x").expect("write");
    assert_eq!(apple_mail_export(&plain), None);
    assert_eq!(apple_mail_export(&tmp.path().join("Empty.mbox")), None);
}

#[test]
fn selection_members_round_trip_through_their_own_file() {
    let tmp = tempfile::tempdir().expect("tmp");
    let members = vec![PathBuf::from("/m/a.eml"), PathBuf::from("/m/sub/b.emlx")];
    write_members(tmp.path(), "0123456789abcdef", &members).expect("write");
    assert!(members_path(tmp.path(), "0123456789abcdef").is_file());
    assert_eq!(
        read_members(tmp.path(), "0123456789abcdef").expect("read"),
        members
    );
    assert!(read_members(tmp.path(), "fedcba9876543210").is_err());
}
