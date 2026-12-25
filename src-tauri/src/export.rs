//! Export of messages (v0.6): one `.mbox` file (mboxrd) or a zip of `.eml` files, written
//! atomically.
//!
//! Contract:
//! - Input: an iterator of [`ExportItem`] (`id`, `subject`, `raw`), `raw` being the message as
//!   stored in the mailbox file (`state` reads it with `mbox::read_message_at`): it may start
//!   with a `From ` envelope line and uses the mbox escaping of its source. An `Err` item
//!   aborts the export.
//! - mbox: every message gets an envelope line (its own, else `From MAILER-DAEMON <date>`
//!   built from its `Date` header), its lines starting with `>*From ` are escaped once more
//!   (mboxrd, after removing one level: the content seen by a reader is unchanged), a final
//!   line break and a blank line.
//! - eml zip: one entry per message named `<id>-<subject>.eml` (subject reduced to letters,
//!   digits, `-` and `_`, at most 80 characters, `message` when empty), envelope removed and
//!   mboxrd escaping undone (RFC 5322 bytes), deflate compression, dated with the message date
//!   in local time (the export time when unknown), clamped to the zip range 1980 to 2107.
//! - Bounds: at most [`MAX_EXPORT_MESSAGES`] messages and [`MAX_EXPORT_BYTES`] bytes of messages
//!   ([`ExportError::TooManyMessages`], [`ExportError::TooLarge`]); nothing is left behind. A
//!   caller can lower the byte bound ([`write_export_bounded`], MCP quota and free space).
//! - Atomic: the file is written to a hidden temporary file of the destination folder, synced,
//!   then moved to `dest`. Without `overwrite`, an existing `dest` is never replaced
//!   ([`ExportError::Exists`], checked before writing and again when publishing, through a
//!   hard link where the file system supports it). The destination folder must exist; the
//!   caller (MCP, command line) validates it and sanitises the file name.

use std::borrow::Cow;
use std::fs::{File, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::AppError;
use crate::mbox::unescape_mboxrd;

/// Maximum number of messages of one export.
pub const MAX_EXPORT_MESSAGES: usize = 10_000;
/// Maximum total size (bytes of raw messages) of one export: 2 GiB.
pub const MAX_EXPORT_BYTES: u64 = 2 * 1024 * 1024 * 1024;
/// Maximum number of characters of the subject part of an `.eml` entry name.
const MAX_NAME_SUBJECT_CHARS: usize = 80;
/// Envelope sender of a message without envelope line.
const DEFAULT_SENDER: &str = "MAILER-DAEMON";

/// Output format of an export.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportFormat {
    Mbox,
    EmlZip,
}

/// A message to export.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportItem {
    /// `MessageSummary.id` (used in the `.eml` entry names).
    pub id: u64,
    pub subject: String,
    /// Unix seconds (UTC) of the message, if known: the date of its `.eml` entry.
    pub date: Option<i64>,
    /// The message as stored in the mailbox file (see the module documentation).
    pub raw: Vec<u8>,
}

/// Result of a successful export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportOutcome {
    /// Written file (`dest`).
    pub path: PathBuf,
    /// Number of exported messages.
    pub messages: u64,
    /// Size of the written file in bytes.
    pub bytes: u64,
}

#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    #[error("too many messages to export (max {max})")]
    TooManyMessages { max: usize },
    #[error("the messages to export exceed {max} bytes")]
    TooLarge { max: u64 },
    #[error("the file already exists: {}", .0.display())]
    Exists(PathBuf),
    #[error(transparent)]
    App(#[from] AppError),
}

impl From<std::io::Error> for ExportError {
    fn from(e: std::io::Error) -> Self {
        ExportError::App(AppError::Io(e))
    }
}

impl From<zip::result::ZipError> for ExportError {
    fn from(e: zip::result::ZipError) -> Self {
        ExportError::App(AppError::Other(format!("zip: {e}")))
    }
}

/// English text for the variants without a code (the surfaces map the variants to their own
/// coded errors).
impl From<ExportError> for AppError {
    fn from(e: ExportError) -> Self {
        match e {
            ExportError::App(inner) => inner,
            other => AppError::Other(other.to_string()),
        }
    }
}

type ExportResult<T> = std::result::Result<T, ExportError>;

#[derive(Debug, Clone, Copy)]
struct Limits {
    messages: usize,
    bytes: u64,
}

const LIMITS: Limits = Limits {
    messages: MAX_EXPORT_MESSAGES,
    bytes: MAX_EXPORT_BYTES,
};

/// Writes `items` to `dest` in `format` (see [`write_mbox`] and [`write_eml_zip`]).
pub fn write_export<I>(
    format: ExportFormat,
    items: I,
    dest: &Path,
    overwrite: bool,
) -> ExportResult<ExportOutcome>
where
    I: IntoIterator<Item = crate::error::Result<ExportItem>>,
{
    write_export_bounded(format, items, dest, overwrite, MAX_EXPORT_BYTES)
}

/// [`write_export`] with at most `max_bytes` bytes of messages (never more than
/// [`MAX_EXPORT_BYTES`]).
pub fn write_export_bounded<I>(
    format: ExportFormat,
    items: I,
    dest: &Path,
    overwrite: bool,
    max_bytes: u64,
) -> ExportResult<ExportOutcome>
where
    I: IntoIterator<Item = crate::error::Result<ExportItem>>,
{
    let limits = Limits {
        messages: MAX_EXPORT_MESSAGES,
        bytes: max_bytes.min(MAX_EXPORT_BYTES),
    };
    match format {
        ExportFormat::Mbox => write_mbox_with(items, dest, overwrite, limits),
        ExportFormat::EmlZip => write_eml_zip_with(items, dest, overwrite, limits),
    }
}

/// Writes `items` as one mbox file (mboxrd) at `dest`. See the module documentation.
pub fn write_mbox<I>(items: I, dest: &Path, overwrite: bool) -> ExportResult<ExportOutcome>
where
    I: IntoIterator<Item = crate::error::Result<ExportItem>>,
{
    write_mbox_with(items, dest, overwrite, LIMITS)
}

fn write_mbox_with<I>(
    items: I,
    dest: &Path,
    overwrite: bool,
    limits: Limits,
) -> ExportResult<ExportOutcome>
where
    I: IntoIterator<Item = crate::error::Result<ExportItem>>,
{
    write_atomic(dest, overwrite, |file| {
        let mut out = BufWriter::new(file);
        let count = for_each_bounded(items, limits, |item| {
            append_mbox_message(&mut out, &item.raw)?;
            Ok(())
        })?;
        out.flush()?;
        Ok(count)
    })
}

/// Writes `items` as a zip of `.eml` files at `dest`. See the module documentation.
pub fn write_eml_zip<I>(items: I, dest: &Path, overwrite: bool) -> ExportResult<ExportOutcome>
where
    I: IntoIterator<Item = crate::error::Result<ExportItem>>,
{
    write_eml_zip_with(items, dest, overwrite, LIMITS)
}

fn write_eml_zip_with<I>(
    items: I,
    dest: &Path,
    overwrite: bool,
    limits: Limits,
) -> ExportResult<ExportOutcome>
where
    I: IntoIterator<Item = crate::error::Result<ExportItem>>,
{
    write_atomic(dest, overwrite, |file| {
        let mut zip = zip::ZipWriter::new(BufWriter::new(file));
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .unix_permissions(0o644);
        let now = chrono::Utc::now().timestamp();
        let count = for_each_bounded(items, limits, |item| {
            let options = options.last_modified_time(zip_time(item.date.unwrap_or(now)));
            zip.start_file(eml_name(item.id, &item.subject), options)?;
            zip.write_all(&eml_bytes(&item.raw))?;
            Ok(())
        })?;
        let mut inner = zip.finish()?;
        inner.flush()?;
        Ok(count)
    })
}

/// Calls `write` for every item, enforcing `limits`; returns the number of items.
fn for_each_bounded<I, F>(items: I, limits: Limits, mut write: F) -> ExportResult<u64>
where
    I: IntoIterator<Item = crate::error::Result<ExportItem>>,
    F: FnMut(&ExportItem) -> ExportResult<()>,
{
    let mut count = 0usize;
    let mut bytes = 0u64;
    for item in items {
        let item = item?;
        count += 1;
        if count > limits.messages {
            return Err(ExportError::TooManyMessages {
                max: limits.messages,
            });
        }
        bytes = bytes.saturating_add(item.raw.len() as u64);
        if bytes > limits.bytes {
            return Err(ExportError::TooLarge { max: limits.bytes });
        }
        write(&item)?;
    }
    Ok(count as u64)
}

/// Zip entry time of a Unix timestamp: local time (what archive tools show), clamped to the
/// range of the zip format (1980 to 2107).
fn zip_time(timestamp: i64) -> zip::DateTime {
    use chrono::{Datelike, Local, TimeZone, Timelike};
    let local = Local.timestamp_opt(timestamp, 0).single();
    let fields = local.map(|d| {
        (
            d.year(),
            d.month(),
            d.day(),
            d.hour(),
            d.minute(),
            d.second(),
        )
    });
    let (year, month, day, hour, minute, second) = match fields {
        Some((y, ..)) if y < 1980 => (1980, 1, 1, 0, 0, 0),
        Some((y, ..)) if y > 2107 => (2107, 12, 31, 23, 59, 58),
        Some(f) => f,
        None => (1980, 1, 1, 0, 0, 0),
    };
    let narrow = |v: u32| u8::try_from(v).unwrap_or(0);
    zip::DateTime::from_date_and_time(
        u16::try_from(year).unwrap_or(1980),
        narrow(month),
        narrow(day),
        narrow(hour),
        narrow(minute),
        narrow(second),
    )
    .unwrap_or_default()
}

/// Splits `raw` into its `From ` envelope line (with its line break) and the message.
fn split_envelope(raw: &[u8]) -> (Option<&[u8]>, &[u8]) {
    if !raw.starts_with(b"From ") {
        return (None, raw);
    }
    match memchr::memchr(b'\n', raw) {
        Some(eol) => (raw.get(..=eol), raw.get(eol + 1..).unwrap_or_default()),
        None => (Some(raw), &[]),
    }
}

/// asctime date in UTC (`Mon Jan  2 15:04:05 2006`), the epoch when unknown or out of range.
fn asctime(timestamp: Option<i64>) -> String {
    use chrono::Datelike;
    timestamp
        .and_then(|t| chrono::DateTime::from_timestamp(t, 0))
        .filter(|d| (1000..=9999).contains(&d.year()))
        .map(|d| d.format("%a %b %e %H:%M:%S %Y").to_string())
        .unwrap_or_else(|| "Thu Jan  1 00:00:00 1970".to_string())
}

fn append_mbox_message<W: Write>(out: &mut W, raw: &[u8]) -> std::io::Result<()> {
    let (envelope, content) = split_envelope(raw);
    match envelope {
        Some(line) => {
            out.write_all(line)?;
            if !line.ends_with(b"\n") {
                out.write_all(b"\n")?;
            }
        }
        None => {
            let date = crate::mbox::parse_message(content).date;
            writeln!(out, "From {DEFAULT_SENDER} {}", asctime(date))?;
        }
    }
    let unescaped = unescape_mboxrd(content);
    for line in unescaped.split_inclusive(|b| *b == b'\n') {
        let quotes = line.iter().take_while(|b| **b == b'>').count();
        if line
            .get(quotes..)
            .is_some_and(|rest| rest.starts_with(b"From "))
        {
            out.write_all(b">")?;
        }
        out.write_all(line)?;
    }
    // Messages read from an mbox file already end with the blank separator line: add only
    // what is missing, so that an exported mailbox re-exports identically.
    if !unescaped.ends_with(b"\n") {
        out.write_all(b"\n\n")?;
    } else if !(unescaped.ends_with(b"\n\n") || unescaped.ends_with(b"\n\r\n")) {
        out.write_all(b"\n")?;
    }
    Ok(())
}

/// RFC 5322 bytes of a stored message: envelope removed, mboxrd escaping undone.
fn eml_bytes(raw: &[u8]) -> Cow<'_, [u8]> {
    let (_, content) = split_envelope(raw);
    unescape_mboxrd(content)
}

/// `<id>-<subject>.eml`, the subject reduced to letters, digits, `-` and `_`.
pub fn eml_name(id: u64, subject: &str) -> String {
    let mut cleaned = String::new();
    for c in subject.chars() {
        let c = if c.is_alphanumeric() || c == '-' {
            c
        } else {
            '_'
        };
        if c == '_' && (cleaned.is_empty() || cleaned.ends_with('_')) {
            continue;
        }
        cleaned.push(c);
        if cleaned.chars().count() >= MAX_NAME_SUBJECT_CHARS {
            break;
        }
    }
    let cleaned = cleaned.trim_matches('_');
    let subject = if cleaned.is_empty() {
        "message"
    } else {
        cleaned
    };
    format!("{id}-{subject}.eml")
}

/// Hidden temporary file next to `dest`, created exclusively.
fn create_temp(dest: &Path) -> ExportResult<(PathBuf, File)> {
    let parent = dest
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let name = dest
        .file_name()
        .ok_or_else(|| AppError::Other(format!("invalid export path: {}", dest.display())))?
        .to_string_lossy()
        .into_owned();
    for _ in 0..16 {
        let mut random = [0u8; 6];
        getrandom::fill(&mut random)
            .map_err(|e| AppError::Other(format!("random generator: {e}")))?;
        let suffix: String = random.iter().map(|b| format!("{b:02x}")).collect();
        let path = parent.join(format!(".{name}.{suffix}.part"));
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => return Ok((path, file)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        }
    }
    Err(AppError::Other("cannot create a temporary export file".into()).into())
}

/// Moves the finished temporary file to `dest` (never replacing it without `overwrite`).
fn publish(temp: &Path, dest: &Path, overwrite: bool) -> ExportResult<()> {
    if overwrite {
        std::fs::rename(temp, dest)?;
        return Ok(());
    }
    match std::fs::hard_link(temp, dest) {
        Ok(()) => {
            if let Err(e) = std::fs::remove_file(temp) {
                log::warn!(
                    "cannot remove the temporary export file {}: {e}",
                    temp.display()
                );
            }
            Ok(())
        }
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            Err(ExportError::Exists(dest.to_path_buf()))
        }
        Err(_) => {
            // File system without hard links (FAT, some network shares): check, then rename.
            if dest.exists() {
                return Err(ExportError::Exists(dest.to_path_buf()));
            }
            std::fs::rename(temp, dest)?;
            Ok(())
        }
    }
}

/// Creates the temporary file, lets `write` fill it, syncs and publishes it; the temporary
/// file is removed on any failure.
fn write_atomic<F>(dest: &Path, overwrite: bool, write: F) -> ExportResult<ExportOutcome>
where
    F: FnOnce(&mut File) -> ExportResult<u64>,
{
    if dest.is_dir() {
        return Err(
            AppError::Other(format!("the export path is a folder: {}", dest.display())).into(),
        );
    }
    if !overwrite && dest.exists() {
        return Err(ExportError::Exists(dest.to_path_buf()));
    }
    let (temp, mut file) = create_temp(dest)?;
    let result = (|| {
        let messages = write(&mut file)?;
        file.sync_all()?;
        let bytes = file.metadata()?.len();
        drop(file);
        publish(&temp, dest, overwrite)?;
        Ok(ExportOutcome {
            path: dest.to_path_buf(),
            messages,
            bytes,
        })
    })();
    if result.is_err() {
        match std::fs::remove_file(&temp) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => log::warn!(
                "cannot remove the temporary export file {}: {e}",
                temp.display()
            ),
        }
    }
    result
}

// ---------------------------------------------------------------------------------------------
// Destination guard (v0.7, shared by the app, the MCP tools and the command line)

/// The mail of a registered mailbox, which an export never replaces or writes into.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProtectedSource {
    /// Name of the mailbox (shown in a refusal).
    pub name: String,
    /// Source as registered: mbox or message file, or folder of messages.
    pub path: PathBuf,
    /// `true` for a `folder` mailbox (nothing may be written inside it).
    pub is_folder: bool,
    /// Files of a selection (several message files opened at once), empty otherwise.
    pub members: Vec<PathBuf>,
}

/// Why a destination is refused by [`destination_conflict`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DestinationConflict {
    /// The destination is the source file of a mailbox (or a member of a selection).
    SourceFile,
    /// The destination folder lies inside the source folder of a `folder` mailbox.
    InsideSourceFolder,
}

/// `true` if `a` and `b` name the same existing file (canonical paths, and on Unix the same
/// device and inode, which also covers case-insensitive file systems).
pub fn same_file(a: &Path, b: &Path) -> bool {
    if let (Ok(x), Ok(y)) = (std::fs::canonicalize(a), std::fs::canonicalize(b))
        && x == y
    {
        return true;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if let (Ok(x), Ok(y)) = (std::fs::metadata(a), std::fs::metadata(b)) {
            return x.dev() == y.dev() && x.ino() == y.ino();
        }
    }
    false
}

/// Checks the file `dest` against the mail of the registered mailboxes, whatever `overwrite`
/// says: `dest` must not be a source file (mbox, `.eml`, `.emlx`, or a member of a selection),
/// and its folder must not lie inside the source folder of a `folder` mailbox. A selection
/// (several message files opened at once) protects only its files: its import never reads
/// anything else below their common parent folder. Returns the conflict and the mailbox that
/// causes it.
pub fn destination_conflict<'a>(
    dest: &Path,
    sources: impl IntoIterator<Item = &'a ProtectedSource>,
) -> Option<(DestinationConflict, &'a ProtectedSource)> {
    let dir = dest.parent().unwrap_or(Path::new(""));
    let canonical_dir = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    for source in sources {
        if !source.members.is_empty() {
            if source.members.iter().any(|member| same_file(member, dest)) {
                return Some((DestinationConflict::SourceFile, source));
            }
            continue;
        }
        if source.is_folder {
            let folder =
                std::fs::canonicalize(&source.path).unwrap_or_else(|_| source.path.clone());
            if canonical_dir.starts_with(&folder) {
                return Some((DestinationConflict::InsideSourceFolder, source));
            }
        }
        if same_file(&source.path, dest) {
            return Some((DestinationConflict::SourceFile, source));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use std::io::Read;

    use super::*;

    fn item(id: u64, subject: &str, raw: &str) -> crate::error::Result<ExportItem> {
        Ok(ExportItem {
            id,
            subject: subject.to_string(),
            // 2024-01-02 03:04:05 UTC.
            date: Some(1_704_164_645),
            raw: raw.as_bytes().to_vec(),
        })
    }

    fn sample() -> Vec<crate::error::Result<ExportItem>> {
        vec![
            item(
                0,
                "Hello world",
                "From a@x Mon Jan  1 10:00:00 2024\nFrom: a@x\nSubject: Hello world\n\nLine one\n>From quoted once\nFrom here on, unescaped\n",
            ),
            item(
                3,
                "No envelope",
                "From: b@x\nSubject: No envelope\nDate: Tue, 2 Jan 2024 08:00:00 +0000\n\nBody without final newline",
            ),
            item(
                7,
                "Re: Q3 / budget?",
                "From c@x Wed Jan  3 10:00:00 2024\r\nFrom: c@x\r\nSubject: Re: Q3 / budget?\r\n\r\nCRLF body\r\n",
            ),
        ]
    }

    fn files_in(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .expect("read_dir")
            .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn mbox_round_trip_keeps_count_and_content() {
        let dir = tempfile::tempdir().expect("tempdir");
        let dest = dir.path().join("out.mbox");
        let outcome = write_mbox(sample(), &dest, false).expect("export");
        assert_eq!(outcome.messages, 3);
        let data = std::fs::read(&dest).expect("read");
        assert_eq!(outcome.bytes, data.len() as u64);
        let spans = crate::mbox::split_mbox_bytes(&data);
        assert_eq!(spans.len(), 3);
        let parsed: Vec<_> = spans
            .iter()
            .map(|(o, l)| crate::mbox::parse_message(&data[*o as usize..(*o + *l) as usize]))
            .collect();
        assert_eq!(parsed[0].subject.as_deref(), Some("Hello world"));
        // The stored `>From` line reads `From` (mboxrd); the blank separator line belongs to
        // the preceding message, as in any mbox file.
        assert_eq!(
            body(&parsed[0]),
            "Line one\nFrom quoted once\nFrom here on, unescaped"
        );
        assert_eq!(parsed[1].subject.as_deref(), Some("No envelope"));
        assert_eq!(body(&parsed[1]), "Body without final newline");
        assert_eq!(body(&parsed[2]), "CRLF body");
        let text = String::from_utf8_lossy(&data);
        assert!(
            text.contains("From MAILER-DAEMON Tue Jan  2 08:00:00 2024\n"),
            "{text}"
        );
        assert!(
            text.contains("\n>From quoted once\n>From here on"),
            "{text}"
        );
        // Re-exporting the exported mailbox gives the same bytes.
        let again: Vec<_> = spans
            .iter()
            .map(|(o, l)| {
                Ok(ExportItem {
                    id: 0,
                    subject: String::new(),
                    date: None,
                    raw: data[*o as usize..(*o + *l) as usize].to_vec(),
                })
            })
            .collect();
        let second = dir.path().join("again.mbox");
        write_mbox(again, &second, false).expect("export again");
        assert_eq!(std::fs::read(&second).expect("read"), data);
    }

    fn body(parsed: &crate::mbox::ParsedMessage) -> &str {
        parsed.text_body.as_deref().unwrap_or("").trim_end()
    }

    #[test]
    fn mbox_round_trip_of_real_fixtures() {
        for name in [
            "mboxrd-escaped-from.mbox",
            "from-in-body.mbox",
            "crlf.mbox",
            "attachments.mbox",
        ] {
            let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures")
                .join(name);
            let data = std::fs::read(&path).expect("fixture");
            let spans = crate::mbox::split_mbox_bytes(&data);
            let items: Vec<_> = spans
                .iter()
                .enumerate()
                .map(|(i, (o, l))| {
                    Ok(ExportItem {
                        id: i as u64,
                        subject: String::new(),
                        date: None,
                        raw: data[*o as usize..(*o + *l) as usize].to_vec(),
                    })
                })
                .collect();
            let dir = tempfile::tempdir().expect("tempdir");
            let dest = dir.path().join("x.mbox");
            write_mbox(items, &dest, false).expect("export");
            let out = std::fs::read(&dest).expect("read");
            let out_spans = crate::mbox::split_mbox_bytes(&out);
            assert_eq!(out_spans.len(), spans.len(), "{name}");
            for ((o, l), (oo, ol)) in spans.iter().zip(&out_spans) {
                let before = crate::mbox::parse_message(&data[*o as usize..(*o + *l) as usize]);
                let after = crate::mbox::parse_message(&out[*oo as usize..(*oo + *ol) as usize]);
                assert_eq!(before.subject, after.subject, "{name}");
                assert_eq!(body(&before), body(&after), "{name}");
                assert_eq!(before.attachments, after.attachments, "{name}");
            }
        }
    }

    #[test]
    fn eml_zip_entries_are_valid_messages() {
        let dir = tempfile::tempdir().expect("tempdir");
        let dest = dir.path().join("out.zip");
        let outcome = write_eml_zip(sample(), &dest, false).expect("export");
        assert_eq!(outcome.messages, 3);
        let mut archive = zip::ZipArchive::new(File::open(&dest).expect("open")).expect("zip");
        let names: Vec<String> = archive.file_names().map(|n| n.expect("entry name").into_owned()).collect();
        assert_eq!(
            names,
            vec![
                "0-Hello_world.eml",
                "3-No_envelope.eml",
                "7-Re_Q3_budget.eml"
            ]
        );
        let mut first = Vec::new();
        archive
            .by_name("0-Hello_world.eml")
            .expect("entry")
            .read_to_end(&mut first)
            .expect("read");
        assert!(
            first.starts_with(b"From: a@x\n"),
            "{}",
            String::from_utf8_lossy(&first)
        );
        let parsed = crate::mbox::parse_message(&first);
        assert_eq!(parsed.subject.as_deref(), Some("Hello world"));
        // Entries carry the message date in local time, not the 1980 zip epoch.
        let modified = archive
            .by_name("3-No_envelope.eml")
            .expect("entry")
            .last_modified()
            .expect("date");
        assert_eq!(modified, zip_time(1_704_164_645));
        assert_eq!(modified.year(), {
            use chrono::{Datelike, TimeZone};
            u16::try_from(
                chrono::Local
                    .timestamp_opt(1_704_164_645, 0)
                    .unwrap()
                    .year(),
            )
            .unwrap()
        });
        assert_eq!(zip_time(0).year(), 1980);
        assert_eq!(zip_time(i64::from(i32::MAX) * 3).year(), 2107);
        assert_eq!(
            parsed.text_body.as_deref(),
            Some("Line one\nFrom quoted once\nFrom here on, unescaped\n")
        );
    }

    #[test]
    fn existing_file_is_kept_unless_overwrite() {
        let dir = tempfile::tempdir().expect("tempdir");
        let dest = dir.path().join("out.mbox");
        std::fs::write(&dest, b"keep me").expect("write");
        assert!(matches!(
            write_mbox(sample(), &dest, false),
            Err(ExportError::Exists(_))
        ));
        assert_eq!(std::fs::read(&dest).expect("read"), b"keep me");
        write_mbox(sample(), &dest, true).expect("overwrite");
        assert_ne!(std::fs::read(&dest).expect("read"), b"keep me");
        assert_eq!(files_in(dir.path()), vec!["out.mbox"]);
        let folder = dir.path().join("folder");
        std::fs::create_dir(&folder).expect("mkdir");
        assert!(write_mbox(sample(), &folder, true).is_err());
    }

    #[test]
    fn limits_and_item_errors_leave_nothing_behind() {
        let dir = tempfile::tempdir().expect("tempdir");
        let dest = dir.path().join("out.zip");
        let small = Limits {
            messages: 2,
            bytes: 1_000_000,
        };
        assert!(matches!(
            write_eml_zip_with(sample(), &dest, false, small),
            Err(ExportError::TooManyMessages { max: 2 })
        ));
        let tiny = Limits {
            messages: 10,
            bytes: 100,
        };
        assert!(matches!(
            write_eml_zip_with(sample(), &dest, false, tiny),
            Err(ExportError::TooLarge { max: 100 })
        ));
        let failing = vec![
            item(0, "a", "From: a@x\n\nx\n"),
            Err(AppError::MessageNotFound(9)),
        ];
        assert!(matches!(
            write_mbox(failing, &dest, false),
            Err(ExportError::App(AppError::MessageNotFound(9)))
        ));
        assert!(
            files_in(dir.path()).is_empty(),
            "{:?}",
            files_in(dir.path())
        );
        let too_many = (0..=MAX_EXPORT_MESSAGES as u64).map(|i| item(i, "s", "From: a@x\n\nx\n"));
        assert!(matches!(
            write_mbox(too_many, &dest, false),
            Err(ExportError::TooManyMessages {
                max: MAX_EXPORT_MESSAGES
            })
        ));
        assert!(files_in(dir.path()).is_empty());
    }

    #[test]
    fn eml_names_are_sanitized() {
        assert_eq!(
            eml_name(5, "  Re: Hello / World!  "),
            "5-Re_Hello_World.eml"
        );
        assert_eq!(eml_name(1, "../../etc/passwd"), "1-etc_passwd.eml");
        assert_eq!(eml_name(2, ""), "2-message.eml");
        assert_eq!(eml_name(3, "Café déjà-vu"), "3-Café_déjà-vu.eml");
        assert_eq!(
            eml_name(4, &"x".repeat(500)),
            format!("4-{}.eml", "x".repeat(80))
        );
    }

    #[test]
    fn export_format_serde_names() {
        assert_eq!(
            serde_json::to_string(&ExportFormat::EmlZip).expect("json"),
            "\"eml_zip\""
        );
        assert_eq!(
            serde_json::from_str::<ExportFormat>("\"mbox\"").expect("json"),
            ExportFormat::Mbox
        );
    }

    #[test]
    fn destinations_never_touch_the_mail_of_a_mailbox() {
        let dir = tempfile::tempdir().expect("tmp");
        let mbox = dir.path().join("inbox.mbox");
        std::fs::write(&mbox, "From a@x\n").expect("mbox");
        let mails = dir.path().join("mails");
        std::fs::create_dir_all(mails.join("sub")).expect("folder");
        let picked = dir.path().join("picked");
        std::fs::create_dir_all(picked.join("other")).expect("selection folder");
        let member = picked.join("picked.eml");
        std::fs::write(&member, "Subject: x\n\nx\n").expect("member");
        let source =
            |name: &str, path: &Path, is_folder: bool, members: Vec<PathBuf>| ProtectedSource {
                name: name.to_string(),
                path: path.to_path_buf(),
                is_folder,
                members,
            };
        let sources = [
            source("Inbox", &mbox, false, Vec::new()),
            source("Mails", &mails, true, Vec::new()),
            source("Picked", &picked, true, vec![member.clone()]),
        ];
        let check = |dest: &Path| {
            destination_conflict(dest, &sources).map(|(conflict, s)| (conflict, s.name.clone()))
        };
        let refused = |conflict, name: &str| Some((conflict, name.to_string()));
        assert_eq!(
            check(&mbox),
            refused(DestinationConflict::SourceFile, "Inbox")
        );
        // Another spelling of the same file.
        assert_eq!(
            check(&dir.path().join("mails").join("..").join("inbox.mbox")),
            refused(DestinationConflict::SourceFile, "Inbox")
        );
        assert_eq!(
            check(&member),
            refused(DestinationConflict::SourceFile, "Picked")
        );
        assert_eq!(
            check(&mails.join("sub").join("export.mbox")),
            refused(DestinationConflict::InsideSourceFolder, "Mails")
        );
        // A selection protects its files only, not the rest of their common folder.
        assert_eq!(check(&picked.join("export.mbox")), None);
        assert_eq!(check(&picked.join("other").join("export.mbox")), None);
        assert_eq!(check(&dir.path().join("export.mbox")), None);
        assert!(same_file(&mbox, &dir.path().join(".").join("inbox.mbox")));
        assert!(!same_file(&mbox, &dir.path().join("missing")));
    }
}
