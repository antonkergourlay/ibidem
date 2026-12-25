use std::path::PathBuf;
use std::sync::Arc;

use super::*;
use crate::import::disk::FreeSpaceProbe;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/archives")
        .join(name)
}

const SPLIT_1: &str = "takeout-20261201T000000Z-001.zip";
const SPLIT_2: &str = "takeout-20261201T000000Z-002.zip";
const ALL_MAIL: &str = "Takeout/Mail/All mail Including Spam and Trash";

fn unlimited() -> FreeSpaceProbe {
    Arc::new(|_| Ok(u64::MAX))
}

fn code(e: &AppError) -> Option<&'static str> {
    e.code().map(ErrorCode::as_str)
}

fn subjects(bytes: &[u8]) -> Vec<String> {
    String::from_utf8_lossy(bytes)
        .lines()
        .filter_map(|l| l.strip_prefix("Subject: "))
        .map(str::to_string)
        .collect()
}

fn part(path: &Path, entry: &str) -> ArchivePart {
    ArchivePart {
        path: path.to_string_lossy().into_owned(),
        entry: entry.to_string(),
    }
}

#[test]
fn names_kinds_and_split_parts() {
    assert_eq!(entry_kind("a/B.MBOX"), Some(ArchiveEntryKind::Mbox));
    assert_eq!(entry_kind("x.mbx"), Some(ArchiveEntryKind::Mbox));
    assert_eq!(
        entry_kind("Mail/A.mbox.gz"),
        Some(ArchiveEntryKind::GzipMbox)
    );
    assert_eq!(entry_kind("Inbox.mbox/mbox"), Some(ArchiveEntryKind::Mbox));
    assert_eq!(entry_kind("Inbox.mbox/"), None);
    assert_eq!(entry_kind("folder/mbox"), None);
    assert_eq!(entry_kind("__MACOSX/a/._B.mbox"), None);
    assert_eq!(entry_kind("a/._B.mbox"), None);
    assert_eq!(entry_kind("a/b.txt"), None);

    assert_eq!(entry_display_name("Takeout/Mail/Work.mbox"), "Work");
    assert_eq!(entry_display_name("A.MBX.GZ"), "A");
    assert_eq!(entry_display_name("Export/Inbox.mbox/mbox"), "Inbox");
    assert_eq!(
        single_entry_name(Path::new("/x/takeout-1.zip"), "Takeout/Mail/Work.mbox", 2),
        "takeout-1: Work"
    );
    assert_eq!(
        single_entry_name(Path::new("/x/takeout-1.zip"), "Takeout/Mail/Work.mbox", 1),
        "Work"
    );

    let zip = Path::new("/x/export.zip");
    assert_eq!(
        split_part(zip, &format!("{ALL_MAIL}-002.mbox")),
        Some((
            ALL_MAIL.to_string(),
            "All mail Including Spam and Trash".to_string(),
            2
        ))
    );
    let takeout = Path::new("/x/Takeout-20261201T000000Z-002.zip");
    assert_eq!(split_part(takeout, "A-001.mbox.gz").map(|p| p.2), Some(1));
    assert_eq!(split_part(takeout, "A-999.mbox").map(|p| p.2), Some(999));
    // Exactly three digits: a year or a longer number is part of the name.
    assert_eq!(split_part(takeout, "A-0001.mbox.gz"), None);
    assert_eq!(split_part(takeout, "Archive-2019.mbox"), None);
    assert_eq!(split_part(takeout, "A-01.mbox"), None);
    assert_eq!(split_part(takeout, "-001.mbox"), None);
    assert_eq!(split_part(takeout, "A-00b.mbox"), None);
    assert_eq!(split_part(takeout, "A-001.mbox/mbox"), None);
    // Outside a Takeout archive, a numbered name is not a part.
    assert_eq!(split_part(zip, "Reports-123.mbox"), None);
    assert_eq!(split_part(zip, "Mail/Reports-123.mbox"), None);
    assert_eq!(
        split_part(zip, "takeout/Mail/A-123.mbox").map(|p| p.2),
        Some(123)
    );
}

#[test]
fn year_suffixes_are_not_split_parts() {
    let listing = |names: &[&str]| ArchiveListing {
        entries: names
            .iter()
            .map(|n| ArchiveEntry {
                name: n.to_string(),
                size: 10,
                kind: ArchiveEntryKind::Mbox,
            })
            .collect(),
    };
    let sources = plan_sources(&[
        (
            PathBuf::from("/x/takeout-1.zip"),
            listing(&["Takeout/Mail/Archive-2019.mbox"]),
        ),
        (
            PathBuf::from("/x/takeout-2.zip"),
            listing(&["Takeout/Mail/Archive-2020.mbox"]),
        ),
    ]);
    let names: Vec<&str> = sources.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Archive-2019", "Archive-2020"]);
    assert!(sources.iter().all(|s| lone_split_part(s).is_none()));
}

#[test]
fn planning_many_entries_is_linear_and_capped() {
    let entries: Vec<ArchiveEntry> = (0..20_000)
        .map(|i| ArchiveEntry {
            name: format!("Takeout/Mail/Box {i}-{:03}.mbox", i % 1000),
            size: 10,
            kind: ArchiveEntryKind::Mbox,
        })
        .collect();
    let started = std::time::Instant::now();
    let sources = plan_sources(&[(
        PathBuf::from("/x/takeout-1.zip"),
        ArchiveListing { entries },
    )]);
    assert_eq!(sources.len(), 20_000);
    assert!(started.elapsed() < std::time::Duration::from_secs(5));
    assert!(check_source_count(MAX_ARCHIVE_MAILBOXES).is_ok());
    assert_eq!(
        code(&check_source_count(MAX_ARCHIVE_MAILBOXES + 1).expect_err("cap")),
        Some("too_many_archive_mailboxes")
    );

    // An archive with more mailbox entries than the cap is refused when listed.
    let tmp = tempfile::tempdir().expect("tempdir");
    let zip_path = tmp.path().join("many.zip");
    {
        let mut zip = zip::ZipWriter::new(File::create(&zip_path).expect("create"));
        let options =
            zip::write::SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        for i in 0..=MAX_ARCHIVE_MAILBOXES {
            zip.start_file(format!("{i}.mbox"), options).expect("start");
        }
        zip.finish().expect("finish");
    }
    assert_eq!(
        code(&list_archive(&zip_path).expect_err("too many")),
        Some("too_many_archive_mailboxes")
    );
}

/// A zip whose only entry `name` (deflate) declares an uncompressed size of `declared` bytes
/// for `data`: both size fields (local header and central directory) are patched.
fn zip_with_declared_size(path: &Path, name: &str, data: &[u8], declared: u32) {
    let mut bytes = Vec::new();
    {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(&mut bytes));
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated);
        zip.start_file(name, options).expect("start");
        zip.write_all(data).expect("write");
        zip.finish().expect("finish");
    }
    let real = u32::try_from(data.len()).expect("small").to_le_bytes();
    let mut patched = 0;
    for signature in [[0x50, 0x4b, 0x03, 0x04], [0x50, 0x4b, 0x01, 0x02]] {
        let at = bytes
            .windows(4)
            .position(|w| w == signature)
            .expect("header");
        // Uncompressed size: offset 22 in a local header, 24 in a central directory header.
        let field = at + if signature[2] == 0x03 { 22 } else { 24 };
        assert_eq!(bytes[field..field + 4], real);
        bytes[field..field + 4].copy_from_slice(&declared.to_le_bytes());
        patched += 1;
    }
    assert_eq!(patched, 2);
    std::fs::write(path, bytes).expect("write");
}

#[test]
fn an_entry_larger_than_declared_stops_at_the_declared_size() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let zip_path = tmp.path().join("bomb.zip");
    let mut data = b"From a@b Mon Jan  1 00:00:00 2024\nSubject: bomb\n\n".to_vec();
    data.resize(8 * 1024 * 1024, b'x');
    zip_with_declared_size(&zip_path, "Bomb.mbox", &data, 1000);
    let listing = list_archive(&zip_path).expect("list");
    assert_eq!(listing.entries[0].size, 1000);
    let parts = [part(&zip_path, "Bomb.mbox")];
    let expected = check_parts(&parts).expect("check");
    assert_eq!(expected, 1000);
    let dest = tmp.path().join("x.mbox");
    let outcome = extract_parts(
        &parts,
        &dest,
        DiskGuard::new(unlimited(), tmp.path(), expected),
        &AtomicBool::new(false),
        &mut |_| {},
    )
    .expect("degraded");
    assert_eq!(outcome.errors, 1);
    assert_eq!(outcome.bytes, 1000);
    assert_eq!(std::fs::metadata(&dest).expect("meta").len(), 1000);
}

#[test]
fn lists_the_mailbox_entries_of_a_takeout_archive() {
    let listing = list_archive(&fixture("takeout-two-mailboxes.zip")).expect("list");
    let names: Vec<(&str, ArchiveEntryKind)> = listing
        .entries
        .iter()
        .map(|e| (e.name.as_str(), e.kind))
        .collect();
    assert_eq!(
        names,
        [
            ("Takeout/Mail/Inbox.mbox", ArchiveEntryKind::Mbox),
            ("Takeout/Mail/Work.mbox", ArchiveEntryKind::Mbox),
        ]
    );
    assert!(listing.entries.iter().all(|e| e.size > 100));
    let json = serde_json::to_value(&listing).expect("json");
    assert_eq!(json["entries"][0]["kind"], "mbox");

    let gz = list_archive(&fixture("gzip-entry.zip")).expect("list");
    assert_eq!(gz.entries.len(), 1);
    assert_eq!(gz.entries[0].name, "Mail/Archive.mbox.gz");
    assert_eq!(
        serde_json::to_value(gz.entries[0].kind).expect("json"),
        "gzip_mbox"
    );

    // zip64 headers (Work.mbox of the first part).
    let split = list_archive(&fixture(SPLIT_1)).expect("list");
    assert_eq!(split.entries.len(), 2);
}

#[test]
fn listing_errors() {
    assert_eq!(
        code(&list_archive(&fixture("no-mailbox.zip")).expect_err("none")),
        Some("archive_has_no_mailbox")
    );
    assert_eq!(
        code(&list_archive(&fixture("truncated.zip")).expect_err("truncated")),
        Some("archive_unreadable")
    );
    assert_eq!(
        code(&list_archive(&fixture("inbox.mbox.gz")).expect_err("not a zip name")),
        Some("unsupported_file")
    );
    let tmp = tempfile::tempdir().expect("tempdir");
    let fake = tmp.path().join("fake.zip");
    std::fs::write(&fake, "From a@b Mon Jan  1 00:00:00 2024\n\nnot a zip\n").expect("write");
    assert_eq!(
        code(&list_archive(&fake).expect_err("not a zip")),
        Some("archive_unreadable")
    );
    assert!(matches!(
        list_archive(&tmp.path().join("missing.zip")),
        Err(AppError::Io(_))
    ));
}

#[test]
fn resolves_the_entry_to_open() {
    let listing = list_archive(&fixture("takeout-two-mailboxes.zip")).expect("list");
    let e = resolve_entry(&listing, None).expect_err("several");
    assert_eq!(code(&e), Some("archive_entry_required"));
    assert_eq!(
        e.to_string(),
        "The archive contains 2 mailboxes: choose the one to open"
    );
    assert_eq!(
        resolve_entry(&listing, Some("Takeout/Mail/Work.mbox"))
            .expect("found")
            .name,
        "Takeout/Mail/Work.mbox"
    );
    let e = resolve_entry(&listing, Some("Work.mbox")).expect_err("full name required");
    assert_eq!(code(&e), Some("archive_entry_not_found"));
    let single = list_archive(&fixture("gzip-entry.zip")).expect("list");
    assert_eq!(
        resolve_entry(&single, None).expect("single").name,
        "Mail/Archive.mbox.gz"
    );
}

#[test]
fn plans_split_parts_as_one_source() {
    let listings: Vec<(PathBuf, ArchiveListing)> = [SPLIT_2, SPLIT_1, SPLIT_2]
        .iter()
        .map(|name| (fixture(name), list_archive(&fixture(name)).expect("list")))
        .collect();
    let sources = plan_sources(&listings);
    assert_eq!(sources.len(), 2);
    assert_eq!(sources[0].name, "All mail Including Spam and Trash");
    assert_eq!(
        sources[0].parts,
        vec![
            part(&fixture(SPLIT_1), &format!("{ALL_MAIL}-001.mbox")),
            part(&fixture(SPLIT_2), &format!("{ALL_MAIL}-002.mbox")),
        ]
    );
    assert_eq!(lone_split_part(&sources[0]), None);
    assert_eq!(sources[1].name, "takeout-20261201T000000Z-001: Work");
    assert_eq!(lone_split_part(&sources[1]), None);

    // A part alone keeps the name of a single entry and is flagged.
    let alone = plan_sources(&[(
        fixture(SPLIT_2),
        list_archive(&fixture(SPLIT_2)).expect("list"),
    )]);
    assert_eq!(alone.len(), 1);
    assert_eq!(alone[0].name, "All mail Including Spam and Trash-002");
    assert_eq!(lone_split_part(&alone[0]), Some(2));
}

#[test]
fn extracts_and_joins_the_parts() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let dest = tmp.path().join("imports").join("x.mbox");
    let parts = [
        part(&fixture(SPLIT_1), &format!("{ALL_MAIL}-001.mbox")),
        part(&fixture(SPLIT_2), &format!("{ALL_MAIL}-002.mbox")),
    ];
    let expected = check_parts(&parts).expect("check");
    let mut reports = Vec::new();
    let outcome = extract_parts(
        &parts,
        &dest,
        DiskGuard::new(unlimited(), tmp.path(), expected),
        &AtomicBool::new(false),
        &mut |n| reports.push(n),
    )
    .expect("extract");
    let bytes = std::fs::read(&dest).expect("read");
    assert_eq!(outcome.bytes, bytes.len() as u64);
    assert_eq!(outcome.bytes, expected);
    assert_eq!(outcome.errors, 0);
    assert_eq!(reports.last(), Some(&expected));
    assert_eq!(
        subjects(&bytes),
        ["Part one first", "Part one second", "Part two"]
    );

    // zip64 entry, gzip entry.
    let work = [part(&fixture(SPLIT_1), "Takeout/Mail/Work.mbox")];
    extract_parts(
        &work,
        &dest,
        DiskGuard::new(unlimited(), tmp.path(), 0),
        &AtomicBool::new(false),
        &mut |_| {},
    )
    .expect("zip64");
    assert_eq!(
        subjects(&std::fs::read(&dest).expect("read")),
        ["Work only"]
    );
    let gz = [part(&fixture("gzip-entry.zip"), "Mail/Archive.mbox.gz")];
    extract_parts(
        &gz,
        &dest,
        DiskGuard::new(unlimited(), tmp.path(), 0),
        &AtomicBool::new(false),
        &mut |_| {},
    )
    .expect("gzip entry");
    assert_eq!(
        subjects(&std::fs::read(&dest).expect("read")),
        ["Gzip entry one", "Gzip entry two"]
    );
}

#[test]
fn part_errors_and_signature() {
    let missing = [part(&fixture(SPLIT_1), "Takeout/Mail/Nope.mbox")];
    assert_eq!(
        code(&check_parts(&missing).expect_err("missing")),
        Some("archive_entry_not_found")
    );
    let tmp = tempfile::tempdir().expect("tempdir");
    let dest = tmp.path().join("x.mbox");
    let e = extract_parts(
        &missing,
        &dest,
        DiskGuard::new(unlimited(), tmp.path(), 0),
        &AtomicBool::new(false),
        &mut |_| {},
    )
    .expect_err("missing");
    assert_eq!(code(&e), Some("archive_entry_not_found"));
    assert!(!dest.exists());

    let parts = [
        part(&fixture(SPLIT_1), &format!("{ALL_MAIL}-001.mbox")),
        part(&fixture(SPLIT_1), "Takeout/Mail/Work.mbox"),
        part(&fixture(SPLIT_2), &format!("{ALL_MAIL}-002.mbox")),
    ];
    let sig = parts_signature(&parts).expect("signature");
    let size = |name: &str| std::fs::metadata(fixture(name)).expect("meta").len();
    assert_eq!(sig.files, 2);
    assert_eq!(sig.size, size(SPLIT_1) + size(SPLIT_2));
    let gone = [part(&tmp.path().join("gone.zip"), "a.mbox")];
    assert!(parts_signature(&gone).is_err());
}

#[test]
fn gzip_files() {
    let path = fixture("inbox.mbox.gz");
    let hint = gzip_size_hint(&path).expect("hint");
    assert!(hint >= std::fs::metadata(&path).expect("meta").len());
    assert_eq!(
        code(&gzip_size_hint(&fixture("takeout-two-mailboxes.zip")).expect_err("not gzip")),
        Some("unsupported_file")
    );
    assert_eq!(gzip_name_kind(Path::new("a.mbox.gz")), Some(true));
    assert_eq!(gzip_name_kind(Path::new("Inbox.GZ")), Some(true));
    assert_eq!(gzip_name_kind(Path::new("a.tar.gz")), Some(false));
    assert_eq!(gzip_name_kind(Path::new("a.mbox")), None);

    let tmp = tempfile::tempdir().expect("tempdir");
    let dest = tmp.path().join("x.mbox");
    let outcome = extract_gzip(
        &path,
        &dest,
        DiskGuard::new(unlimited(), tmp.path(), hint),
        &AtomicBool::new(false),
        &mut |_| {},
    )
    .expect("gunzip");
    assert_eq!(outcome.errors, 0);
    // Both members of the multi-member file.
    assert_eq!(
        subjects(&std::fs::read(&dest).expect("read")),
        ["Gzip one", "Gzip two"]
    );
}

#[test]
fn understated_gzip_stops_when_the_disk_fills_and_removes_the_partial_file() {
    let path = fixture("understated.mbox.gz");
    let hint = gzip_size_hint(&path).expect("hint");
    // The trailer claims 1 KiB: only the compressed size is known.
    assert_eq!(hint, std::fs::metadata(&path).expect("meta").len());
    let tmp = tempfile::tempdir().expect("tempdir");
    let dest = tmp.path().join("imports").join("x.mbox");
    // 24 MB free before the extraction, minus what it writes.
    let watched = dest.clone();
    let probe: FreeSpaceProbe = Arc::new(move |_| {
        let used = std::fs::metadata(&watched).map(|m| m.len()).unwrap_or(0);
        Ok(24_000_000u64.saturating_sub(used))
    });
    crate::import::disk::check_before(
        &probe,
        tmp.path(),
        hint,
        &crate::import::disk::Reservations::default(),
    )
    .expect("fits at first");
    let e = extract_gzip(
        &path,
        &dest,
        DiskGuard::new(probe, tmp.path(), hint),
        &AtomicBool::new(false),
        &mut |_| {},
    )
    .expect_err("disk full");
    assert_eq!(code(&e), Some("not_enough_disk_space"));
    assert!(!dest.exists());
}

#[test]
fn cancel_removes_the_partial_file() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let dest = tmp.path().join("x.mbox");
    let e = extract_gzip(
        &fixture("understated.mbox.gz"),
        &dest,
        DiskGuard::new(unlimited(), tmp.path(), 0),
        &AtomicBool::new(true),
        &mut |_| {},
    )
    .expect_err("cancelled");
    assert!(matches!(e, AppError::Cancelled));
    assert!(!dest.exists());
}

#[test]
fn damaged_data_keeps_what_was_read_and_counts_an_error() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let mut bytes = std::fs::read(fixture("inbox.mbox.gz")).expect("read");
    // Second member: its compressed data is damaged (the first one stays intact).
    let second = bytes
        .windows(3)
        .skip(2)
        .position(|w| w == [0x1f, 0x8b, 0x08])
        .map(|p| p + 2)
        .expect("second member");
    for b in bytes.iter_mut().skip(second + 12).take(8) {
        *b ^= 0xff;
    }
    let damaged = tmp.path().join("damaged.mbox.gz");
    std::fs::write(&damaged, &bytes).expect("write");
    let dest = tmp.path().join("x.mbox");
    let outcome = extract_gzip(
        &damaged,
        &dest,
        DiskGuard::new(unlimited(), tmp.path(), 0),
        &AtomicBool::new(false),
        &mut |_| {},
    )
    .expect("degraded");
    assert_eq!(outcome.errors, 1);
    assert_eq!(
        subjects(&std::fs::read(&dest).expect("read"))[0],
        "Gzip one"
    );
}

#[test]
fn parts_without_a_final_line_break_are_joined_on_a_new_line() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let zip_path = tmp.path().join("takeout-a.zip");
    {
        let file = File::create(&zip_path).expect("create");
        let mut zip = zip::ZipWriter::new(file);
        let options =
            zip::write::SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        zip.start_file("A-001.mbox", options).expect("start");
        zip.write_all(b"From a@b Mon Jan  1 00:00:00 2024\nSubject: one\n\nend without break")
            .expect("write");
        zip.start_file("A-002.mbox", options).expect("start");
        zip.write_all(b"From a@b Mon Jan  1 00:00:00 2024\nSubject: two\n\nbody\n")
            .expect("write");
        zip.finish().expect("finish");
    }
    let listing = list_archive(&zip_path).expect("list");
    let sources = plan_sources(&[(zip_path.clone(), listing)]);
    assert_eq!(sources.len(), 1);
    assert_eq!(sources[0].name, "A");
    let dest = tmp.path().join("x.mbox");
    extract_parts(
        &sources[0].parts,
        &dest,
        DiskGuard::new(unlimited(), tmp.path(), 0),
        &AtomicBool::new(false),
        &mut |_| {},
    )
    .expect("extract");
    let text = std::fs::read_to_string(&dest).expect("read");
    assert!(text.contains("end without break\nFrom a@b"), "{text}");
}
