//! Conversion of message files into one mbox file (mboxrd).
//!
//! For each file, in the order given: the message is read as a stream (the `.emlx` byte count
//! line bounds it, the XML property list after it is ignored; a count that does not end where
//! the property list starts is replaced by the start of the list, and the file is counted as an
//! error; a UTF-8 BOM and a leading mbox `From ` line are dropped), an envelope `From <sender> <asctime date>` is written (sender:
//! `Return-Path`, else the `From` address, else `MAILER-DAEMON`; date: the `Date` header, else
//! the file mtime, in UTC), then the message with mboxrd escaping (one `>` added in front of
//! every line matching `^>*From `), a final line break if missing and a blank line. Only the
//! header block (at most [`MAX_HEADER_BYTES`]) and one read buffer are held in memory.
//!
//! A file with a label (a Maildir message, v0.8) gets an `X-Mbox-Viewer-Labels: <label>` header
//! right after its envelope, as its first header (with the line ending of its first line; a label
//! holding a comma or a quotation mark is quoted, its own quotation marks removed). Any
//! `X-Mbox-Viewer-Labels` header of the file itself (continuation lines included) is dropped from
//! the header block kept in memory, with or without a label; only the first header of a message
//! is read as labels, so one left in a header block longer than [`MAX_HEADER_BYTES`] is never
//! read either.
//!
//! A file that cannot be read, or that does not start with a header block, is skipped and
//! counted in [`ImportOutcome::errors`]; a write failure aborts the import. `cancel` is checked
//! before each file and after each chunk of [`READ_BUFFER`] bytes, so a large file never delays
//! a cancellation, and progress is reported inside a file too.

use std::io::{BufRead, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use super::{
    LABELS_HEADER, MailboxKind, SourceFile, is_header_field, looks_like_message, message_kind,
    parse_byte_count,
};
use crate::error::{AppError, Result};

/// Bytes of the header block kept to build the envelope; beyond it, the rest is streamed.
pub const MAX_HEADER_BYTES: usize = 1024 * 1024;
/// Sender of the envelope when the message gives none.
pub const DEFAULT_SENDER: &str = "MAILER-DAEMON";
/// Longest `>…>From ` prefix examined at the start of a line (beyond it, the line is copied
/// as is).
const MAX_PENDING: usize = 64 * 1024;
const READ_BUFFER: usize = 256 * 1024;
/// End of an `.emlx` file searched for the start of its property list when the byte count is
/// wrong.
const PLIST_SEARCH_BYTES: u64 = 1024 * 1024;
const PLIST_START: &[u8] = b"<?xml";
const MAX_SENDER_LEN: usize = 256;
const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);
const UTF8_BOM: &[u8] = b"\xEF\xBB\xBF";
const FROM_: &[u8] = b"From ";

/// Progress of an import (reported at most ~10 times per second, inside a file too, and after
/// the last file).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ImportProgress {
    /// Files handled (imported or skipped).
    pub files_read: u64,
    /// Bytes of the source files handled.
    pub bytes_read: u64,
    /// Files skipped (unreadable or not a message).
    pub errors: u64,
}

/// Result of an import.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ImportOutcome {
    /// Messages written.
    pub messages: u64,
    /// Files skipped (unreadable or not a message), or cut by a read error.
    pub errors: u64,
}

/// Writes the messages of `files` into a new mbox file `dest` (created or truncated, synced).
/// `cancel` is checked before each file and after each chunk read (`AppError::Cancelled`).
pub fn write_import(
    files: &[SourceFile],
    dest: &Path,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(ImportProgress),
) -> Result<ImportOutcome> {
    write_import_every(files, dest, cancel, on_progress, PROGRESS_INTERVAL)
}

/// [`write_import`] reporting the progress at most once per `interval`.
pub(super) fn write_import_every(
    files: &[SourceFile],
    dest: &Path,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(ImportProgress),
    interval: Duration,
) -> Result<ImportOutcome> {
    if let Some(dir) = dest.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let file = std::fs::File::create(dest)?;
    let mut out = MboxWriter::new(BufWriter::with_capacity(READ_BUFFER, file));
    let mut outcome = ImportOutcome::default();
    let mut tracker = Tracker {
        cancel,
        on_progress,
        interval,
        progress: ImportProgress::default(),
        last_report: Instant::now(),
    };
    for source in files {
        if cancel.load(Ordering::SeqCst) {
            return Err(AppError::Cancelled);
        }
        let kind = message_kind(&source.path).unwrap_or(MailboxKind::Eml);
        let bytes_before = tracker.progress.bytes_read;
        let file = FileToAppend {
            path: &source.path,
            kind,
            mtime: source.mtime,
            label: source.label.as_deref(),
        };
        match append_message(&mut out, &file, &mut tracker) {
            Ok(Appended::Message) => outcome.messages += 1,
            Ok(Appended::Recovered) => {
                log::warn!(
                    "{}: wrong byte count, message cut where its property list starts",
                    source.path.display()
                );
                outcome.messages += 1;
                outcome.errors += 1;
            }
            Ok(Appended::NotAMessage) => {
                log::warn!("{} skipped: not an email message", source.path.display());
                outcome.errors += 1;
            }
            Err(Failure::Read(e, written)) => {
                log::warn!("{} skipped: {e}", source.path.display());
                outcome.errors += 1;
                if written {
                    outcome.messages += 1;
                }
            }
            Err(Failure::Write(e)) => return Err(e.into()),
            Err(Failure::Cancelled) => return Err(AppError::Cancelled),
        }
        tracker.progress.files_read += 1;
        tracker.progress.bytes_read = bytes_before.saturating_add(source.size);
        tracker.progress.errors = outcome.errors;
        tracker.maybe_report();
    }
    tracker.report();
    let file = out
        .into_inner()
        .into_inner()
        .map_err(|e| AppError::Io(e.into_error()))?;
    file.sync_all()?;
    Ok(outcome)
}

/// Progress and cancellation shared by the files of an import.
struct Tracker<'a> {
    cancel: &'a AtomicBool,
    on_progress: &'a mut dyn FnMut(ImportProgress),
    interval: Duration,
    progress: ImportProgress,
    last_report: Instant,
}

impl Tracker<'_> {
    fn report(&mut self) {
        self.last_report = Instant::now();
        (self.on_progress)(self.progress);
    }

    fn maybe_report(&mut self) {
        if self.last_report.elapsed() >= self.interval {
            self.report();
        }
    }

    /// `n` more bytes of the current file copied; `Failure::Cancelled` if the import is
    /// cancelled.
    fn advance(&mut self, n: usize) -> std::result::Result<(), Failure> {
        self.progress.bytes_read = self.progress.bytes_read.saturating_add(n as u64);
        if self.cancel.load(Ordering::SeqCst) {
            return Err(Failure::Cancelled);
        }
        self.maybe_report();
        Ok(())
    }
}

enum Appended {
    Message,
    /// `.emlx` message written, its wrong byte count replaced by the start of the property list.
    Recovered,
    NotAMessage,
}

/// Read failure (the bool: part of the message was already written, and closed), write
/// failure (fatal) or cancellation.
enum Failure {
    Read(std::io::Error, bool),
    Write(std::io::Error),
    Cancelled,
}

/// A message file to append.
struct FileToAppend<'a> {
    path: &'a Path,
    kind: MailboxKind,
    mtime: i64,
    label: Option<&'a str>,
}

/// Appends the message of the file `source` to `out`.
fn append_message<W: Write>(
    out: &mut MboxWriter<W>,
    source: &FileToAppend<'_>,
    tracker: &mut Tracker<'_>,
) -> std::result::Result<Appended, Failure> {
    let FileToAppend {
        path,
        kind,
        mtime,
        label,
    } = *source;
    let mut file = std::fs::File::open(path).map_err(|e| Failure::Read(e, false))?;
    if kind != MailboxKind::Emlx {
        return append_stream(
            out,
            BufReader::with_capacity(READ_BUFFER, file),
            mtime,
            label,
            tracker,
        );
    }
    let Some(bounds) = emlx_bounds(&mut file).map_err(|e| Failure::Read(e, false))? else {
        return Ok(Appended::NotAMessage);
    };
    file.seek(SeekFrom::Start(bounds.start))
        .map_err(|e| Failure::Read(e, false))?;
    let reader = BufReader::with_capacity(READ_BUFFER, file).take(bounds.end - bounds.start);
    match append_stream(out, reader, mtime, label, tracker)? {
        Appended::Message if !bounds.count_ok => Ok(Appended::Recovered),
        appended => Ok(appended),
    }
}

/// Byte range of the message of an `.emlx` file.
struct EmlxBounds {
    start: u64,
    end: u64,
    /// The byte count of the first line ends the message where the property list starts (or
    /// at the end of the file).
    count_ok: bool,
}

/// Message of an `.emlx` file: after the byte count line, for `count` bytes if the property
/// list starts right after them (blank space tolerated) or the file ends there; otherwise up to
/// the last `<?xml` line of the file (or its end). `None` if the first line is not a byte count
/// or the count is zero.
fn emlx_bounds(file: &mut std::fs::File) -> std::io::Result<Option<EmlxBounds>> {
    let len = file.metadata()?.len();
    let mut head = Vec::with_capacity(64);
    (&mut *file).take(64).read_to_end(&mut head)?;
    let Some(eol) = memchr::memchr(b'\n', &head) else {
        return Ok(None);
    };
    let Some(count) = head
        .get(..eol)
        .and_then(parse_byte_count)
        .filter(|c| *c > 0)
    else {
        return Ok(None);
    };
    let start = eol as u64 + 1;
    let available = len.saturating_sub(start);
    if count <= available {
        let end = start + count;
        if end == len || starts_with_plist(&read_at(file, end, 64)?) {
            return Ok(Some(EmlxBounds {
                start,
                end,
                count_ok: true,
            }));
        }
    }
    let window_start = len.saturating_sub(PLIST_SEARCH_BYTES).max(start);
    let window_len = usize::try_from(len - window_start).unwrap_or(usize::MAX);
    let window = read_at(file, window_start, window_len)?;
    let end =
        memchr::memmem::rfind(&window, b"\n<?xml").map_or(len, |pos| window_start + pos as u64 + 1);
    Ok(Some(EmlxBounds {
        start,
        end,
        count_ok: false,
    }))
}

/// Does `bytes` start with `<?xml`, after blank space?
fn starts_with_plist(bytes: &[u8]) -> bool {
    bytes.trim_ascii_start().starts_with(PLIST_START)
}

/// Up to `len` bytes of `file` from `offset`.
fn read_at(file: &mut std::fs::File, offset: u64, len: usize) -> std::io::Result<Vec<u8>> {
    file.seek(SeekFrom::Start(offset))?;
    let mut bytes = Vec::with_capacity(len.min(READ_BUFFER));
    (&mut *file).take(len as u64).read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// Appends the message read from `reader` (see the module contract).
fn append_stream<W: Write>(
    out: &mut MboxWriter<W>,
    mut reader: impl BufRead,
    mtime: i64,
    label: Option<&str>,
    tracker: &mut Tracker<'_>,
) -> std::result::Result<Appended, Failure> {
    let read = |e| Failure::Read(e, false);
    if reader.fill_buf().map_err(read)?.starts_with(UTF8_BOM) {
        reader.consume(UTF8_BOM.len());
    }
    let mut head = read_header_block(&mut reader).map_err(read)?;
    if !looks_like_message(&head) {
        return Ok(Appended::NotAMessage);
    }
    let envelope = envelope_line(&head, mtime);
    out.write_raw(envelope.as_bytes()).map_err(Failure::Write)?;
    let eol: &[u8] = match memchr::memchr(b'\n', &head) {
        Some(i) if i > 0 && head.get(i - 1) == Some(&b'\r') => b"\r\n",
        _ => b"\n",
    };
    head = without_header(&head, LABELS_HEADER);
    if let Some(label) = label {
        let mut line = format!("{LABELS_HEADER}: {}", label_value(label)).into_bytes();
        line.extend_from_slice(eol);
        out.write_escaped(&line).map_err(Failure::Write)?;
    }
    out.write_escaped(&head).map_err(Failure::Write)?;
    let copied = loop {
        let chunk = match reader.fill_buf() {
            Ok([]) => break Ok(()),
            Ok(chunk) => chunk,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => break Err(Failure::Read(e, true)),
        };
        out.write_escaped(chunk).map_err(Failure::Write)?;
        let n = chunk.len();
        reader.consume(n);
        if let Err(cancelled) = tracker.advance(n) {
            break Err(cancelled);
        }
    };
    out.end_message().map_err(Failure::Write)?;
    copied.map(|()| Appended::Message)
}

/// Header block: lines up to and including the first blank line, at most about
/// [`MAX_HEADER_BYTES`] (the rest stays in `reader`). A leading mbox `From ` line is dropped.
fn read_header_block(reader: &mut impl BufRead) -> std::io::Result<Vec<u8>> {
    let mut head = Vec::new();
    let mut first = true;
    loop {
        let start = head.len();
        let budget = (MAX_HEADER_BYTES.saturating_sub(start) as u64).max(1);
        let n = reader.by_ref().take(budget).read_until(b'\n', &mut head)?;
        if n == 0 {
            break;
        }
        let line = head.get(start..).unwrap_or_default();
        if first && line.starts_with(FROM_) && !is_header_field(line) {
            head.truncate(start);
            first = false;
            continue;
        }
        first = false;
        let blank = matches!(line, b"\n" | b"\r\n");
        if blank || !line.ends_with(b"\n") || head.len() >= MAX_HEADER_BYTES {
            break;
        }
    }
    Ok(head)
}

/// Value of a label header: one line, quoted when it holds a comma (its quotation marks
/// removed), as `X-Gmail-Labels` is split.
fn label_value(label: &str) -> String {
    let clean: String = label
        .chars()
        .filter(|c| *c != '"')
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let clean = clean.trim();
    if clean.contains(',') {
        format!("\"{clean}\"")
    } else {
        clean.to_string()
    }
}

/// `head` without the header fields named `name` (case-insensitive), continuation lines
/// included; everything after the first blank line is kept as is.
fn without_header(head: &[u8], name: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(head.len());
    let mut skipping = false;
    let mut in_body = false;
    for line in head.split_inclusive(|b| *b == b'\n') {
        if in_body {
            out.extend_from_slice(line);
            continue;
        }
        if matches!(line, b"\n" | b"\r\n") {
            in_body = true;
            out.extend_from_slice(line);
            continue;
        }
        if line.starts_with(b" ") || line.starts_with(b"\t") {
            if !skipping {
                out.extend_from_slice(line);
            }
            continue;
        }
        skipping = line
            .get(..name.len())
            .is_some_and(|n| n.eq_ignore_ascii_case(name.as_bytes()))
            && line
                .get(name.len()..)
                .is_some_and(|rest| rest.trim_ascii_start().starts_with(b":"));
        if !skipping {
            out.extend_from_slice(line);
        }
    }
    out
}

/// `From <sender> <asctime date>\n` for the message whose header block is `head`.
fn envelope_line(head: &[u8], mtime: i64) -> String {
    let mut block = head.to_vec();
    if !(block.ends_with(b"\n\n") || block.ends_with(b"\r\n\r\n")) {
        block.extend_from_slice(b"\n\n");
    }
    let parsed = crate::mbox::parse_message(&block);
    let return_path = parsed
        .headers
        .iter()
        .find(|h| h.name.eq_ignore_ascii_case("Return-Path"))
        .and_then(|h| envelope_sender(&h.value));
    let from = parsed
        .from
        .iter()
        .filter_map(|a| a.address.as_deref())
        .find_map(envelope_sender);
    let sender = return_path
        .or(from)
        .unwrap_or_else(|| DEFAULT_SENDER.to_string());
    let date = parsed
        .date
        .and_then(asctime)
        .or_else(|| asctime(mtime))
        .unwrap_or_else(|| "Thu Jan  1 00:00:00 1970".to_string());
    format!("From {sender} {date}\n")
}

/// Address usable as an envelope sender: `<a@b>` brackets removed, printable ASCII without
/// spaces, at most 256 bytes.
fn envelope_sender(value: &str) -> Option<String> {
    let value = value.trim();
    let value = value
        .strip_prefix('<')
        .and_then(|v| v.strip_suffix('>'))
        .unwrap_or(value)
        .trim();
    let valid = !value.is_empty()
        && value.len() <= MAX_SENDER_LEN
        && value
            .bytes()
            .all(|b| b.is_ascii_graphic() && b != b'<' && b != b'>' && b != b'"');
    valid.then(|| value.to_string())
}

/// asctime date in UTC (`Mon Jan  2 15:04:05 2006`); `None` for a year without 4 digits.
fn asctime(timestamp: i64) -> Option<String> {
    use chrono::Datelike;
    let date = chrono::DateTime::from_timestamp(timestamp, 0)?;
    (1000..=9999)
        .contains(&date.year())
        .then(|| date.format("%a %b %e %H:%M:%S %Y").to_string())
}

/// Writer of an mbox file applying the mboxrd escaping line by line, whatever the chunking of
/// the input.
struct MboxWriter<W: Write> {
    out: W,
    /// Start of the current line, kept while it may still become `>*From `.
    pending: Vec<u8>,
    /// The next byte starts a line.
    at_line_start: bool,
    /// Last byte written of the current message.
    last: Option<u8>,
}

enum Decision {
    Undecided,
    Escape,
    Copy,
}

impl<W: Write> MboxWriter<W> {
    fn new(out: W) -> Self {
        MboxWriter {
            out,
            pending: Vec::new(),
            at_line_start: true,
            last: None,
        }
    }

    fn into_inner(self) -> W {
        self.out
    }

    /// Writes `bytes` as is (envelope line, ending with a line break).
    fn write_raw(&mut self, bytes: &[u8]) -> std::io::Result<()> {
        self.out.write_all(bytes)?;
        self.at_line_start = true;
        self.last = bytes.last().copied();
        Ok(())
    }

    /// Writes message bytes, escaping the `>*From ` lines.
    fn write_escaped(&mut self, mut data: &[u8]) -> std::io::Result<()> {
        while !data.is_empty() {
            if self.at_line_start {
                let Some((&byte, rest)) = data.split_first() else {
                    break;
                };
                data = rest;
                self.pending.push(byte);
                match decide(&self.pending) {
                    Decision::Undecided => continue,
                    Decision::Escape => {
                        self.out.write_all(b">")?;
                        self.flush_pending()?;
                    }
                    Decision::Copy => self.flush_pending()?,
                }
                self.at_line_start = byte == b'\n';
                continue;
            }
            let (line, rest) = match memchr::memchr(b'\n', data) {
                Some(eol) => data.split_at(eol + 1),
                None => (data, &[][..]),
            };
            self.out.write_all(line)?;
            self.last = line.last().copied();
            self.at_line_start = line.ends_with(b"\n");
            data = rest;
        }
        Ok(())
    }

    fn flush_pending(&mut self) -> std::io::Result<()> {
        self.out.write_all(&self.pending)?;
        self.last = self.pending.last().copied().or(self.last);
        self.pending.clear();
        Ok(())
    }

    /// Ends the message: undecided bytes written as is, final line break if missing, blank
    /// line before the next envelope.
    fn end_message(&mut self) -> std::io::Result<()> {
        self.flush_pending()?;
        if self.last != Some(b'\n') {
            self.out.write_all(b"\n")?;
        }
        self.out.write_all(b"\n")?;
        self.at_line_start = true;
        self.last = Some(b'\n');
        Ok(())
    }
}

/// Escaping decision for the start of a line.
fn decide(pending: &[u8]) -> Decision {
    let quotes = pending.iter().take_while(|b| **b == b'>').count();
    let rest = pending.get(quotes..).unwrap_or_default();
    if rest.len() >= FROM_.len() {
        return if rest.starts_with(FROM_) {
            Decision::Escape
        } else {
            Decision::Copy
        };
    }
    if pending.len() < MAX_PENDING && FROM_.starts_with(rest) {
        Decision::Undecided
    } else {
        Decision::Copy
    }
}

#[cfg(test)]
pub(super) fn escape_for_tests(chunks: &[&[u8]]) -> Vec<u8> {
    let mut writer = MboxWriter::new(Vec::new());
    for chunk in chunks {
        writer.write_escaped(chunk).expect("write");
    }
    writer.end_message().expect("end");
    writer.into_inner()
}

#[cfg(test)]
pub(super) fn envelope_for_tests(head: &[u8], mtime: i64) -> String {
    envelope_line(head, mtime)
}
