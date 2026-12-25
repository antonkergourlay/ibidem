//! Splitting of an mbox file into raw messages, streamed (buffered reads + memchr).
//!
//! Splitting semantics (contract):
//! - A message starts at a `From ` envelope line (start of the file or preceded by a blank
//!   line) whose rest looks like `<sender> <asctime date>`; a `From ` line that does not meet
//!   this criterion (e.g. "From here on, …" in a body) does NOT split.
//! - `offset` = position of the first byte of the envelope line; `length` = number of bytes up
//!   to the next envelope line (excluded) or the end of the file.
//! - `bytes` = exactly `file[offset..offset+length]`, envelope line included, no unescaping
//!   (`>From` stays as is: `parse_message` does the unescaping).
//! - LF or CRLF line endings accepted. Empty file → no message. Bytes before the first
//!   envelope (e.g. BOM, folder headers) → ignored.
//! - Never panics on arbitrary content.
//!
//! Implementation detail: the *first* envelope of the file does not require a blank line
//! before it (it may follow a UTF-8 BOM or stray text at the start of the file); all the
//! following ones do.
//!
//! Oversized messages (MBX-8): only the first [`MAX_MESSAGE_BYTES`] bytes of a message are
//! kept in `bytes` (`offset`/`length` stay exact); beyond that, the end of the message is
//! searched without accumulating its bytes (sliding window), so memory stays bounded.
//! [`RawMessage::is_truncated`] reports it.
//!
//! The file is read in blocks into a buffer (no mmap): if the file shrinks during the read
//! (overwritten, synchronised, volume unplugged), the iterator returns an I/O error instead of
//! killing the process (SIGBUS). Reading stops at the size recorded when the file was opened.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use memchr::memmem;

use super::envelope::{MAX_ENVELOPE_LINE, is_envelope_rest};
use crate::error::{AppError, Result};

const ENVELOPE_PREFIX: &[u8] = b"From ";
const UTF8_BOM: &[u8] = b"\xEF\xBB\xBF";
/// Bytes needed after the start of a `From ` line to decide whether it is an envelope.
const ENVELOPE_LOOKAHEAD: usize = ENVELOPE_PREFIX.len() + MAX_ENVELOPE_LINE + 2;
/// Size of one read from the file.
const DEFAULT_CHUNK_BYTES: usize = 4 * 1024 * 1024;
/// Bytes of a message kept at most in [`RawMessage::bytes`] (headers and start of the body).
pub const MAX_MESSAGE_BYTES: usize = 64 * 1024 * 1024;
/// Bytes kept before the resume point of the envelope search when an oversized message is no
/// longer accumulated (context of the previous line and of the part headers).
const SPILL_WINDOW: usize = 64 * 1024;

/// Raw message as split from the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawMessage {
    /// Sequential number (0-based) in the file.
    pub index: u64,
    /// Position of the first byte of the `From ` envelope line.
    pub offset: u64,
    /// Length in bytes of the message (envelope included).
    pub length: u64,
    /// Content of the envelope line after `From ` (without line ending), if present.
    pub from_line: Option<String>,
    /// Raw bytes of the message: `file[offset..offset+min(length, MAX_MESSAGE_BYTES)]`.
    pub bytes: Vec<u8>,
}

impl RawMessage {
    /// `bytes` only contains the start of the message (message larger than [`MAX_MESSAGE_BYTES`]).
    pub fn is_truncated(&self) -> bool {
        (self.bytes.len() as u64) < self.length
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    /// First envelope not found yet.
    Start,
    /// `buf[pos..]` starts with the envelope of the next message.
    InMessage,
    /// End of file reached or error already reported.
    Done,
}

/// Streaming iterator over the messages of an mbox file.
pub struct MboxSplitter {
    file: File,
    /// Size of the file when opened: reading stops there.
    total: u64,
    /// Bytes already read from the file.
    read_pos: u64,
    /// Bytes of the file from position `buf_base`.
    buf: Vec<u8>,
    buf_base: u64,
    /// Start, in `buf`, of the bytes not consumed yet.
    pos: usize,
    chunk: usize,
    /// Bytes kept at most per message ([`MAX_MESSAGE_BYTES`]).
    max_message: usize,
    /// Window kept while searching for the end of an oversized message.
    window: usize,
    state: State,
    next_index: u64,
    bytes_read: u64,
}

/// Result of an envelope search in a possibly incomplete buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Search {
    Found(usize),
    /// No envelope up to the end of the (complete) data.
    Missing,
    /// Not enough data: resume the search with `from = resume` after reading more.
    Incomplete {
        resume: usize,
    },
}

impl MboxSplitter {
    /// Opens the file for reading. Error if the file does not exist.
    pub fn open(path: &Path) -> Result<Self> {
        let file = File::open(path)?;
        let total = file.metadata()?.len();
        Ok(Self {
            file,
            total,
            read_pos: 0,
            buf: Vec::new(),
            buf_base: 0,
            pos: 0,
            chunk: DEFAULT_CHUNK_BYTES,
            max_message: MAX_MESSAGE_BYTES,
            window: SPILL_WINDOW,
            state: State::Start,
            next_index: 0,
            bytes_read: 0,
        })
    }

    /// Reduced read size (tests of block boundaries).
    #[cfg(test)]
    fn with_chunk_size(mut self, chunk: usize) -> Self {
        self.chunk = chunk.max(1);
        self
    }

    /// Reduced limits for oversized messages (tests).
    #[cfg(test)]
    fn with_message_limits(mut self, max_message: usize, window: usize) -> Self {
        self.max_message = max_message;
        self.window = window.max(4);
        self
    }

    /// Total size of the file in bytes (recorded when opened).
    pub fn total_bytes(&self) -> u64 {
        self.total
    }

    /// Bytes already consumed (for progress).
    pub fn bytes_read(&self) -> u64 {
        self.bytes_read
    }

    /// Is the whole file (up to the size at opening) in the buffer?
    fn complete(&self) -> bool {
        self.read_pos >= self.total
    }

    /// Unconsumed bytes of the buffer.
    fn pending(&self) -> &[u8] {
        self.buf.get(self.pos..).unwrap_or_default()
    }

    /// Reads the next block (after compacting the buffer). Error if the file is shorter than
    /// when it was opened, or unreadable.
    fn fill(&mut self) -> Result<()> {
        if self.pos > 0 {
            self.buf.drain(..self.pos);
            self.buf_base += self.pos as u64;
            self.pos = 0;
        }
        let remaining = self.total.saturating_sub(self.read_pos);
        let want = usize::try_from(remaining).map_or(self.chunk, |r| r.min(self.chunk));
        let old_len = self.buf.len();
        self.buf.resize(old_len + want, 0);
        let result = loop {
            match self
                .file
                .read(self.buf.get_mut(old_len..).unwrap_or_default())
            {
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                other => break other,
            }
        };
        let got = match result {
            Ok(n) => n,
            Err(e) => {
                self.buf.truncate(old_len);
                return Err(e.into());
            }
        };
        self.buf.truncate(old_len + got);
        if got == 0 && want > 0 {
            return Err(AppError::Io(std::io::Error::new(
                std::io::ErrorKind::UnexpectedEof,
                format!(
                    "file modified during indexing: {} bytes read out of {} expected",
                    self.read_pos, self.total
                ),
            )));
        }
        self.read_pos += got as u64;
        Ok(())
    }

    /// Positions `pos` on the first envelope; `false` if there is none.
    fn find_first(&mut self) -> Result<bool> {
        while !self.complete() && self.pending().len() < UTF8_BOM.len() + ENVELOPE_LOOKAHEAD {
            self.fill()?;
        }
        let data = self.pending();
        if is_envelope_at(data, 0) {
            return Ok(true);
        }
        if data.starts_with(UTF8_BOM) && is_envelope_at(data, UTF8_BOM.len()) {
            self.pos += UTF8_BOM.len();
            return Ok(true);
        }
        let mut from = 1usize;
        loop {
            match find_line_start_envelope(self.pending(), from, None, self.complete()) {
                Search::Found(p) => {
                    self.pos += p;
                    return Ok(true);
                }
                Search::Missing => return Ok(false),
                Search::Incomplete { resume } => {
                    // The stray bytes before `resume - 1` are no longer needed: forget them.
                    let skip = resume.saturating_sub(1);
                    self.pos += skip;
                    from = resume - skip;
                    self.fill()?;
                }
            }
        }
    }

    /// End (relative to `pos` on return) of the message starting at `pos` on entry.
    ///
    /// Oversized message: as soon as more than `max_message` bytes are pending, their start is
    /// copied (`Some(head)`), then the buffer only keeps a window before the resume point
    /// (`pos` moves forward); the MIME boundaries declared in `head` are still taken into account.
    fn find_message_end(&mut self) -> Result<(usize, Option<Vec<u8>>)> {
        let mut from = 1usize;
        let mut head: Option<Vec<u8>> = None;
        loop {
            let search = find_line_start_envelope_with(
                self.pending(),
                from,
                Some(0),
                self.complete(),
                head.as_deref().unwrap_or_default(),
            );
            match search {
                Search::Found(p) => return Ok((p, head)),
                Search::Missing => return Ok((self.pending().len(), head)),
                Search::Incomplete { resume } => {
                    from = resume;
                    let oversized = head.is_some() || self.pending().len() > self.max_message;
                    if oversized && resume > self.window.saturating_mul(2) {
                        if head.is_none() {
                            head = self.pending().get(..self.max_message).map(<[u8]>::to_vec);
                        }
                        let skip = resume - self.window;
                        self.pos += skip;
                        from -= skip;
                    }
                    self.fill()?;
                }
            }
        }
    }

    fn advance(&mut self) -> Result<Option<RawMessage>> {
        if self.state == State::Start {
            if !self.find_first()? {
                self.state = State::Done;
                return Ok(None);
            }
            self.state = State::InMessage;
        }
        if self.state == State::Done {
            return Ok(None);
        }
        let offset = self.buf_base + self.pos as u64;
        let (end, head) = self.find_message_end()?;
        let end_offset = self.buf_base + self.pos as u64 + end as u64;
        let bytes = match head {
            Some(head) => head,
            None => {
                let kept = end.min(self.max_message);
                self.pending().get(..kept).unwrap_or_default().to_vec()
            }
        };
        let message = RawMessage {
            index: self.next_index,
            offset,
            length: end_offset - offset,
            from_line: envelope_line(&bytes),
            bytes,
        };
        self.pos += end;
        self.next_index += 1;
        self.bytes_read = offset + message.length;
        if self.pending().is_empty() && self.complete() {
            self.state = State::Done;
        }
        Ok(Some(message))
    }
}

impl Iterator for MboxSplitter {
    type Item = Result<RawMessage>;

    fn next(&mut self) -> Option<Self::Item> {
        let result = self.advance();
        match result {
            Ok(Some(message)) => Some(Ok(message)),
            Ok(None) => {
                self.bytes_read = self.total;
                None
            }
            Err(e) => {
                // A single error, then the end of the iteration.
                self.state = State::Done;
                self.buf = Vec::new();
                self.pos = 0;
                Some(Err(e))
            }
        }
    }
}

impl std::iter::FusedIterator for MboxSplitter {}

/// Pure splitting: returns the `(offset, length)` of every message of `data`.
/// Same semantics as the iterator; used by the tests and the implementation.
pub fn split_mbox_bytes(data: &[u8]) -> Vec<(u64, u64)> {
    let mut out = Vec::new();
    let mut cursor = first_envelope(data);
    while let Some(start) = cursor {
        cursor = next_envelope_after(data, start);
        let end = cursor.unwrap_or(data.len());
        out.push((start as u64, end.saturating_sub(start) as u64));
    }
    out
}

/// Rereads the raw bytes of a message from its position (envelope included).
pub fn read_message_at(path: &Path, offset: u64, length: u64) -> Result<Vec<u8>> {
    let mut file = File::open(path)?;
    let file_len = file.metadata()?.len();
    let end = offset.checked_add(length).filter(|end| *end <= file_len).ok_or_else(|| {
        AppError::Io(std::io::Error::new(
            std::io::ErrorKind::UnexpectedEof,
            format!(
                "range {offset}+{length} outside the file ({file_len} bytes): the mbox may have been modified"
            ),
        ))
    })?;
    let len = usize::try_from(end - offset)
        .map_err(|_| AppError::Other(format!("message too large ({length} bytes)")))?;
    file.seek(SeekFrom::Start(offset))?;
    let mut buf = vec![0u8; len];
    file.read_exact(&mut buf)?;
    Ok(buf)
}

/// Content of the envelope line (after `From `, without `\r\n`) if `message` starts with one.
fn envelope_line(message: &[u8]) -> Option<String> {
    let rest = message.strip_prefix(ENVELOPE_PREFIX)?;
    let line = match memchr::memchr(b'\n', rest) {
        Some(eol) => rest.get(..eol)?,
        None => rest,
    };
    Some(String::from_utf8_lossy(trim_trailing_cr(line)).into_owned())
}

/// Position of the first envelope: at the start of the file (possibly after a BOM), or at any
/// line start afterwards (stray text tolerated, no blank line required).
fn first_envelope(data: &[u8]) -> Option<usize> {
    if is_envelope_at(data, 0) {
        return Some(0);
    }
    if data.starts_with(UTF8_BOM) && is_envelope_at(data, UTF8_BOM.len()) {
        return Some(UTF8_BOM.len());
    }
    found(find_line_start_envelope(data, 1, None, true))
}

/// Position of the envelope following the message starting at `start` (blank line required).
fn next_envelope_after(data: &[u8], start: usize) -> Option<usize> {
    found(find_line_start_envelope(
        data,
        start.saturating_add(1),
        Some(start),
        true,
    ))
}

fn found(search: Search) -> Option<usize> {
    match search {
        Search::Found(p) => Some(p),
        Search::Missing | Search::Incomplete { .. } => None,
    }
}

/// Finds the first position `p >= from` at a line start where a valid envelope begins.
///
/// `message_start`: start of the current message. If given, the line preceding the envelope
/// must be blank (LF or CRLF), and a line directly following the headers of a MIME part of
/// this message (`git format-patch` patch attached in clear in an unescaped mbox) is not an
/// envelope.
///
/// `complete`: `data` goes up to the end of the file. Otherwise, a candidate too close to the
/// end of the data to be judged (or the absence of a candidate) gives `Incomplete`.
fn find_line_start_envelope(
    data: &[u8],
    from: usize,
    message_start: Option<usize>,
    complete: bool,
) -> Search {
    find_line_start_envelope_with(data, from, message_start, complete, &[])
}

/// [`find_line_start_envelope`], where `declared` (start of an oversized message no longer in
/// `data`) also counts for the `boundary=` declarations.
fn find_line_start_envelope_with(
    data: &[u8],
    from: usize,
    message_start: Option<usize>,
    complete: bool,
    declared: &[u8],
) -> Search {
    let finder = memmem::Finder::new(b"\nFrom ");
    // The `\n` preceding the line may be right before `from`.
    let mut search = from.saturating_sub(1);
    loop {
        let hit = data
            .get(search..)
            .and_then(|haystack| finder.find(haystack));
        let Some(hit) = hit else {
            return if complete {
                Search::Missing
            } else {
                // A `\nFrom ` cut at the end of the buffer starts here at the earliest.
                Search::Incomplete {
                    resume: from.max(data.len().saturating_sub(ENVELOPE_PREFIX.len())),
                }
            };
        };
        let newline = search + hit;
        let candidate = newline + 1;
        if !complete && candidate.saturating_add(ENVELOPE_LOOKAHEAD) > data.len() {
            return Search::Incomplete {
                resume: candidate.max(from),
            };
        }
        let accepted = candidate >= from
            && match message_start {
                None => is_envelope_at(data, candidate),
                Some(start) => {
                    line_before_is_blank(data, newline)
                        && is_envelope_at(data, candidate)
                        && !follows_mime_part_headers(data, start, newline, declared)
                }
            };
        if accepted {
            return Search::Found(candidate);
        }
        search = candidate;
    }
}

/// Is the line ending with the `\n` located at `newline` blank (`\r` tolerated)?
fn line_before_is_blank(data: &[u8], newline: usize) -> bool {
    let Some(before) = data.get(..newline) else {
        return false;
    };
    let before = trim_trailing_cr(before);
    before.is_empty() || before.ends_with(b"\n")
}

fn trim_trailing_cr(line: &[u8]) -> &[u8] {
    let len = line.iter().rposition(|b| *b != b'\r').map_or(0, |i| i + 1);
    line.get(..len).unwrap_or_default()
}

/// Maximum number of MIME part header lines examined when walking back.
const MAX_PART_HEADER_LINES: usize = 64;

/// Does the blank line ending at `newline` directly follow a MIME boundary (`--boundary`, not
/// closing, declared by `boundary=` in the message starting at `message_start`) and optional
/// part headers? Then what follows is the content of the part, not a new envelope.
fn follows_mime_part_headers(
    data: &[u8],
    message_start: usize,
    newline: usize,
    declared: &[u8],
) -> bool {
    let Some(region) = data.get(message_start..newline) else {
        return false;
    };
    // `region` ends with the blank line (without its `\n`): walk back before it.
    let Some(mut end) = memchr::memrchr(b'\n', region) else {
        return false;
    };
    for _ in 0..MAX_PART_HEADER_LINES {
        let line_start = region
            .get(..end)
            .and_then(|r| memchr::memrchr(b'\n', r))
            .map_or(0, |i| i + 1);
        let line = trim_trailing_cr(region.get(line_start..end).unwrap_or_default());
        if let Some(token) = line.strip_prefix(b"--") {
            let is_delimiter = !token.is_empty()
                && !token.ends_with(b"--")
                && !token.iter().any(u8::is_ascii_whitespace);
            return is_delimiter
                && (boundary_is_declared(region.get(..line_start).unwrap_or_default(), token)
                    || boundary_is_declared(declared, token));
        }
        let is_header = line.first().is_some_and(|b| *b == b' ' || *b == b'\t')
            || line.iter().position(|b| *b == b':').is_some_and(|colon| {
                colon > 0
                    && line
                        .get(..colon)
                        .is_some_and(|name| name.iter().all(|b| b.is_ascii_graphic()))
            });
        if !is_header || line_start == 0 {
            return false;
        }
        end = line_start - 1;
    }
    false
}

/// Does `region` contain `boundary=<token>` (optional quotes, case ignored)?
fn boundary_is_declared(region: &[u8], token: &[u8]) -> bool {
    memmem::find_iter(region, token).any(|at| {
        let before = region.get(..at).unwrap_or_default();
        let before = before.strip_suffix(b"\"").unwrap_or(before);
        let declared = before.len() >= 9
            && before
                .get(before.len() - 9..)
                .is_some_and(|b| b.eq_ignore_ascii_case(b"boundary="));
        let ends = region
            .get(at + token.len())
            .is_none_or(|b| matches!(b, b'"' | b';') || b.is_ascii_whitespace());
        declared && ends
    })
}

/// Does a valid envelope line start at `pos`?
fn is_envelope_at(data: &[u8], pos: usize) -> bool {
    let Some(rest) = data
        .get(pos..)
        .and_then(|d| d.strip_prefix(ENVELOPE_PREFIX))
    else {
        return false;
    };
    // Bounded window: a line longer than MAX_ENVELOPE_LINE is not an envelope.
    let window = rest
        .get(..rest.len().min(MAX_ENVELOPE_LINE + 2))
        .unwrap_or(rest);
    let line = match memchr::memchr(b'\n', window) {
        Some(eol) => window.get(..eol).unwrap_or(window),
        None if window.len() == rest.len() => window,
        None => return false,
    };
    is_envelope_rest(line)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::path::PathBuf;

    const ENV_A: &str = "From alice@example.com Mon Jan  1 10:00:00 2024\n";
    const ENV_B: &str = "From bob@example.com Tue Jan  2 11:00:00 2024\n";

    fn fixture(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name)
    }

    fn slices<'a>(data: &'a [u8], parts: &[(u64, u64)]) -> Vec<&'a [u8]> {
        parts
            .iter()
            .map(|(o, l)| &data[*o as usize..(*o + *l) as usize])
            .collect()
    }

    /// Tested block sizes: tiny, around `ENVELOPE_LOOKAHEAD`, default.
    const CHUNKS: [usize; 5] = [
        5,
        64,
        ENVELOPE_LOOKAHEAD - 1,
        ENVELOPE_LOOKAHEAD + 7,
        DEFAULT_CHUNK_BYTES,
    ];

    fn collect_with_chunk(path: &Path, chunk: usize) -> Vec<RawMessage> {
        MboxSplitter::open(path)
            .expect("open")
            .with_chunk_size(chunk)
            .collect::<Result<Vec<_>>>()
            .expect("messages")
    }

    /// Checks that the iterator gives exactly the same positions as `split_mbox_bytes`,
    /// whatever the size of the blocks read.
    fn assert_iterator_matches(data: &[u8]) -> Vec<RawMessage> {
        let mut file = tempfile::NamedTempFile::new().expect("tempfile");
        file.write_all(data).expect("write");
        file.flush().expect("flush");
        let expected = split_mbox_bytes(data);
        let mut result = Vec::new();
        for chunk in CHUNKS {
            let messages = collect_with_chunk(file.path(), chunk);
            let from_iter: Vec<(u64, u64)> =
                messages.iter().map(|m| (m.offset, m.length)).collect();
            assert_eq!(from_iter, expected, "block of {chunk} bytes");
            for (i, m) in messages.iter().enumerate() {
                assert_eq!(m.index, i as u64);
                assert_eq!(
                    m.bytes,
                    &data[m.offset as usize..(m.offset + m.length) as usize]
                );
            }
            result = messages;
        }
        result
    }

    #[test]
    fn empty_input_has_no_message() {
        assert!(split_mbox_bytes(b"").is_empty());
        assert!(assert_iterator_matches(b"").is_empty());
    }

    #[test]
    fn input_without_envelope_has_no_message() {
        assert!(split_mbox_bytes(b"Subject: hi\n\nbody\n").is_empty());
        assert!(split_mbox_bytes(b"From here on, nothing\n").is_empty());
    }

    #[test]
    fn splits_two_messages_and_covers_the_file() {
        let data = format!("{ENV_A}Subject: a\n\nbody a\n\n{ENV_B}Subject: b\n\nbody b\n");
        let parts = split_mbox_bytes(data.as_bytes());
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[0].0, 0);
        assert_eq!(parts[0].0 + parts[0].1, parts[1].0);
        assert_eq!(parts[1].0 + parts[1].1, data.len() as u64);
        let s = slices(data.as_bytes(), &parts);
        assert!(s[1].starts_with(b"From bob@example.com"));
        assert_iterator_matches(data.as_bytes());
    }

    #[test]
    fn from_line_in_body_without_blank_line_does_not_split() {
        let data = format!(
            "{ENV_A}Subject: a\n\nline one\nFrom bob@example.com Tue Jan  2 11:00:00 2024\nline three\n"
        );
        assert_eq!(split_mbox_bytes(data.as_bytes()).len(), 1);
    }

    #[test]
    fn non_envelope_from_line_after_blank_line_does_not_split() {
        let data =
            format!("{ENV_A}Subject: a\n\nIntro\n\nFrom here on, we do things differently.\n");
        assert_eq!(split_mbox_bytes(data.as_bytes()).len(), 1);
    }

    #[test]
    fn escaped_from_is_not_a_boundary_and_bytes_are_untouched() {
        let data =
            format!("{ENV_A}Subject: a\n\n>From alice@example.com Mon Jan  1 10:00:00 2024\n");
        let parts = split_mbox_bytes(data.as_bytes());
        assert_eq!(parts, vec![(0, data.len() as u64)]);
        let messages = assert_iterator_matches(data.as_bytes());
        assert!(messages[0].bytes.windows(6).any(|w| w == b">From "));
    }

    #[test]
    fn crlf_line_endings_are_supported() {
        let data = "From a@x Mon Jan  1 10:00:00 2024\r\nSubject: a\r\n\r\nbody\r\n\r\n\
                    From b@x Tue Jan  2 11:00:00 2024\r\nSubject: b\r\n\r\nbody\r\n";
        let messages = assert_iterator_matches(data.as_bytes());
        assert_eq!(messages.len(), 2);
        assert_eq!(
            messages[0].from_line.as_deref(),
            Some("a@x Mon Jan  1 10:00:00 2024")
        );
        assert_eq!(
            messages[1].from_line.as_deref(),
            Some("b@x Tue Jan  2 11:00:00 2024")
        );
    }

    #[test]
    fn leading_bom_and_garbage_are_skipped() {
        let mut data = UTF8_BOM.to_vec();
        data.extend_from_slice(ENV_A.as_bytes());
        data.extend_from_slice(b"Subject: a\n\nx\n");
        assert_eq!(split_mbox_bytes(&data), vec![(3, data.len() as u64 - 3)]);

        let data = format!("garbage line\nanother one\n{ENV_A}Subject: a\n\nx\n");
        let parts = split_mbox_bytes(data.as_bytes());
        assert_eq!(parts.len(), 1);
        assert_eq!(parts[0].0, "garbage line\nanother one\n".len() as u64);
        assert_iterator_matches(data.as_bytes());
    }

    #[test]
    fn last_message_without_trailing_newline() {
        let data = format!("{ENV_A}Subject: a\n\nx\n\n{ENV_B}Subject: b\n\nno newline at end");
        let parts = split_mbox_bytes(data.as_bytes());
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[1].0 + parts[1].1, data.len() as u64);
    }

    #[test]
    fn file_that_is_only_an_envelope_line() {
        let data = b"From a@x Mon Jan  1 10:00:00 2024";
        let messages = assert_iterator_matches(data);
        assert_eq!(messages.len(), 1);
        assert_eq!(
            messages[0].from_line.as_deref(),
            Some("a@x Mon Jan  1 10:00:00 2024")
        );
    }

    #[test]
    fn consecutive_envelopes_separated_by_blank_line_give_empty_messages() {
        let data = format!("{ENV_A}\n{ENV_B}\n");
        let messages = assert_iterator_matches(data.as_bytes());
        assert_eq!(messages.len(), 2);
    }

    #[test]
    fn huge_line_is_handled() {
        let mut data = format!("{ENV_A}Subject: a\n\n").into_bytes();
        data.extend(std::iter::repeat_n(b'x', 2 * 1024 * 1024));
        data.extend_from_slice(format!("\n\n{ENV_B}Subject: b\n\nb\n").as_bytes());
        assert_eq!(assert_iterator_matches(&data).len(), 2);
    }

    #[test]
    fn huge_from_line_is_not_an_envelope() {
        let mut data = format!("{ENV_A}Subject: a\n\nx\n\nFrom ").into_bytes();
        data.extend(std::iter::repeat_n(b'y', 10_000));
        data.extend_from_slice(b" Mon Jan  1 10:00:00 2024\n");
        assert_eq!(split_mbox_bytes(&data).len(), 1);
    }

    #[test]
    fn bytes_read_progresses_to_total() {
        let data = format!("junk\n{ENV_A}a\n\n{ENV_B}b\n");
        let mut file = tempfile::NamedTempFile::new().expect("tempfile");
        file.write_all(data.as_bytes()).expect("write");
        let mut splitter = MboxSplitter::open(file.path()).expect("open");
        assert_eq!(splitter.total_bytes(), data.len() as u64);
        assert_eq!(splitter.bytes_read(), 0);
        let first = splitter.next().expect("1").expect("ok");
        assert_eq!(splitter.bytes_read(), first.offset + first.length);
        let _ = splitter.next().expect("2").expect("ok");
        assert_eq!(splitter.bytes_read(), data.len() as u64);
        assert!(splitter.next().is_none());
        assert!(splitter.next().is_none());
        assert_eq!(splitter.bytes_read(), splitter.total_bytes());
    }

    #[test]
    fn quoted_multi_word_sender_and_rfc2822_envelopes_split() {
        let data = "From \"Jean Pierre de la Fontaine\" Mon Jan  1 10:00:00 2024\nSubject: a\n\nx\n\n\
                    From b@x Mon, 01 Jan 2024 00:00:00 +0000\nSubject: b\n\ny\n\n\
                    From c@x Mon Jan  1 10:00:00 2024 -0700 (PDT)\nSubject: c\n\nz\n";
        assert_eq!(assert_iterator_matches(data.as_bytes()).len(), 3);
    }

    #[test]
    fn git_patch_attached_in_clear_does_not_split() {
        let data = format!(
            "{ENV_A}Subject: p\nContent-Type: multipart/mixed; boundary=\"BB\"\n\n--BB\n\
             Content-Type: text/plain\n\nsee patch\n--BB\nContent-Type: text/x-patch; name=a.patch\n\
             Content-Disposition: attachment; filename=a.patch\n\n\
             From 1234567890abcdef1234567890abcdef12345678 Mon Sep 17 00:00:00 2001\n\
             From: Dev <d@x>\nSubject: [PATCH] fix\n\n---\n a | 1 +\n--BB\n\n\
             From 0000000000abcdef1234567890abcdef12345678 Mon Sep 17 00:00:00 2001\nSubject: [PATCH] two\n\
             --BB--\n\n{ENV_B}Subject: real2\n\nx\n"
        );
        let messages = assert_iterator_matches(data.as_bytes());
        assert_eq!(messages.len(), 2);
        assert!(messages[1].bytes.starts_with(ENV_B.as_bytes()));
    }

    #[test]
    fn envelope_after_undeclared_boundary_like_line_still_splits() {
        // `--x` is not a boundary declared by the message: normal split.
        let data = format!("{ENV_A}Subject: a\n\n--x\n\n{ENV_B}Subject: b\n\ny\n");
        assert_eq!(assert_iterator_matches(data.as_bytes()).len(), 2);
    }

    #[test]
    fn doubled_carriage_returns_are_tolerated() {
        let data = "From a@x Mon Jan  1 10:00:00 2024\r\r\nSubject: a\r\r\n\r\r\nbody\r\r\n\r\r\n\
                    From b@x Tue Jan  2 11:00:00 2024\r\r\nSubject: b\r\r\n\r\r\nbody\r\r\n";
        let messages = assert_iterator_matches(data.as_bytes());
        assert_eq!(messages.len(), 2);
        assert_eq!(
            messages[1].from_line.as_deref(),
            Some("b@x Tue Jan  2 11:00:00 2024")
        );
    }

    #[test]
    fn envelope_split_across_chunk_boundaries() {
        // Every possible cut position around `\n\nFrom ` and the envelope line.
        let first = format!("{ENV_A}Subject: a\n\nbody a\n\n");
        let data = format!("{first}{ENV_B}Subject: b\n\nbody b\n\nFrom here on, not an envelope\n");
        let mut file = tempfile::NamedTempFile::new().expect("tempfile");
        file.write_all(data.as_bytes()).expect("write");
        let expected = split_mbox_bytes(data.as_bytes());
        assert_eq!(expected.len(), 2);
        for chunk in 1..=first.len() + ENV_B.len() + 3 {
            let got: Vec<(u64, u64)> = collect_with_chunk(file.path(), chunk)
                .iter()
                .map(|m| (m.offset, m.length))
                .collect();
            assert_eq!(got, expected, "block of {chunk} bytes");
        }
    }

    #[test]
    fn oversized_messages_keep_their_head_and_exact_positions() {
        const MAX: usize = 1_000;
        const WINDOW: usize = 64;
        let mut data = format!("{ENV_A}Subject: big\n\n").into_bytes();
        for i in 0..2_000 {
            data.extend_from_slice(format!("line {i} of the oversized body\n").as_bytes());
        }
        // `From ` line without a blank line before it (not an envelope), far into the message.
        data.extend_from_slice(
            format!("From x Mon Jan  1 10:00:00 2024\n\n{ENV_B}Subject: b\n\nb\n").as_bytes(),
        );
        data.extend_from_slice(format!("\n{ENV_A}Subject: c\n\n").as_bytes());
        data.extend(std::iter::repeat_n(b'z', 5_000));
        let expected = split_mbox_bytes(&data);
        assert_eq!(expected.len(), 3);
        let mut file = tempfile::NamedTempFile::new().expect("tempfile");
        file.write_all(&data).expect("write");
        file.flush().expect("flush");
        for chunk in [5, 64, ENVELOPE_LOOKAHEAD + 7, 3_000, DEFAULT_CHUNK_BYTES] {
            let messages: Vec<RawMessage> = MboxSplitter::open(file.path())
                .expect("open")
                .with_chunk_size(chunk)
                .with_message_limits(MAX, WINDOW)
                .collect::<Result<Vec<_>>>()
                .expect("messages");
            let positions: Vec<(u64, u64)> =
                messages.iter().map(|m| (m.offset, m.length)).collect();
            assert_eq!(positions, expected, "block of {chunk} bytes");
            for m in &messages {
                let start = m.offset as usize;
                let kept = (m.length as usize).min(MAX);
                assert_eq!(
                    m.bytes,
                    &data[start..start + kept],
                    "block of {chunk} bytes"
                );
                assert_eq!(m.is_truncated(), m.length as usize > MAX);
            }
            assert!(messages[0].is_truncated() && !messages[1].is_truncated());
            assert!(messages[2].is_truncated());
            assert_eq!(
                messages[0].from_line.as_deref(),
                Some(ENV_A[5..].trim_end())
            );
        }
    }

    #[test]
    fn oversized_message_keeps_mime_boundaries_declared_in_its_head() {
        // Patch attached in clear after a boundary declared in the headers, very far into an
        // oversized message: the `From ` line following the part headers is not an envelope,
        // even when the declaration has left the search window.
        let mut data = format!(
            "{ENV_A}Content-Type: multipart/mixed; boundary=\"XYZ\"\n\n--XYZ\nContent-Type: text/plain\n\n"
        )
        .into_bytes();
        data.extend(std::iter::repeat_n(b'a', 10_000));
        data.extend_from_slice(
            format!("\n--XYZ\nContent-Type: text/x-patch\n\n{ENV_B}Subject: patch\n\n--XYZ--\n\n{ENV_B}Subject: b\n\nb\n")
                .as_bytes(),
        );
        let expected = split_mbox_bytes(&data);
        assert_eq!(expected.len(), 2);
        let mut file = tempfile::NamedTempFile::new().expect("tempfile");
        file.write_all(&data).expect("write");
        file.flush().expect("flush");
        for chunk in [7, 512] {
            let positions: Vec<(u64, u64)> = MboxSplitter::open(file.path())
                .expect("open")
                .with_chunk_size(chunk)
                .with_message_limits(500, 64)
                .map(|m| m.map(|m| (m.offset, m.length)))
                .collect::<Result<Vec<_>>>()
                .expect("messages");
            assert_eq!(positions, expected, "block of {chunk} bytes");
        }
    }

    #[test]
    fn long_leading_garbage_is_skipped_without_buffering_it() {
        let mut data = "stray text without envelope\n".repeat(20_000).into_bytes();
        let garbage = data.len() as u64;
        data.extend_from_slice(format!("{ENV_A}Subject: a\n\nx\n").as_bytes());
        let messages = assert_iterator_matches(&data);
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0].offset, garbage);
    }

    /// 2 MiB of small messages.
    fn many_messages() -> Vec<u8> {
        let mut data = Vec::new();
        let mut i = 0;
        while data.len() < 2 * 1024 * 1024 {
            data.extend_from_slice(
                format!("{ENV_A}Subject: m{i}\n\n{}\n\n", "text ".repeat(100)).as_bytes(),
            );
            i += 1;
        }
        data
    }

    #[test]
    fn truncation_during_iteration_yields_error_not_crash() {
        let data = many_messages();
        let mut file = tempfile::NamedTempFile::new().expect("tempfile");
        file.write_all(&data).expect("write");
        file.flush().expect("flush");
        let mut splitter = MboxSplitter::open(file.path())
            .expect("open")
            .with_chunk_size(64 * 1024);
        for _ in 0..10 {
            splitter.next().expect("message").expect("ok");
        }
        file.as_file().set_len(100).expect("truncation");
        let rest: Vec<Result<RawMessage>> = splitter.by_ref().collect();
        let errors: Vec<&AppError> = rest.iter().filter_map(|r| r.as_ref().err()).collect();
        assert_eq!(errors.len(), 1, "a single error expected");
        assert_eq!(errors[0].kind(), "io");
        assert!(errors[0].to_string().contains("modified"), "{}", errors[0]);
        assert!(
            rest.last().is_some_and(Result::is_err),
            "the error ends the iteration"
        );
        assert!(splitter.next().is_none());
    }

    #[test]
    fn file_growing_after_open_is_read_up_to_its_initial_size() {
        let data = format!("{ENV_A}Subject: a\n\nx\n");
        let mut file = tempfile::NamedTempFile::new().expect("tempfile");
        file.write_all(data.as_bytes()).expect("write");
        file.flush().expect("flush");
        let splitter = MboxSplitter::open(file.path()).expect("open");
        file.write_all(format!("\n{ENV_B}Subject: b\n\ny\n").as_bytes())
            .expect("append");
        file.flush().expect("flush");
        let messages: Vec<RawMessage> = splitter.collect::<Result<_>>().expect("ok");
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0].bytes, data.as_bytes());
    }

    #[test]
    fn open_missing_file_is_an_io_error() {
        let err = MboxSplitter::open(Path::new("/definitely/not/here.mbox"))
            .err()
            .expect("error");
        assert_eq!(err.kind(), "io");
    }

    #[test]
    fn read_message_at_roundtrip_and_out_of_range() {
        let data = format!("{ENV_A}Subject: a\n\nx\n\n{ENV_B}Subject: b\n\ny\n");
        let mut file = tempfile::NamedTempFile::new().expect("tempfile");
        file.write_all(data.as_bytes()).expect("write");
        for (offset, length) in split_mbox_bytes(data.as_bytes()) {
            let bytes = read_message_at(file.path(), offset, length).expect("read");
            assert_eq!(
                bytes,
                &data.as_bytes()[offset as usize..(offset + length) as usize]
            );
        }
        let len = data.len() as u64;
        assert_eq!(
            read_message_at(file.path(), len, 0).expect("empty"),
            Vec::<u8>::new()
        );
        assert_eq!(
            read_message_at(file.path(), len - 1, 2)
                .expect_err("outside the file")
                .kind(),
            "io"
        );
        assert_eq!(
            read_message_at(file.path(), u64::MAX, 2)
                .expect_err("overflow")
                .kind(),
            "io"
        );
        assert_eq!(
            read_message_at(Path::new("/nope/x.mbox"), 0, 1)
                .expect_err("missing")
                .kind(),
            "io"
        );
    }

    #[test]
    fn random_bytes_never_panic_and_partition_the_tail() {
        let mut state = 0x2545_F491_4F6C_DD1Du64;
        let alphabet: &[u8] = b"From \n\r>:0123456789 MonJan2024@x\xff\x00";
        for round in 0..300 {
            let len = (round * 37) % 2_000;
            let mut data = Vec::with_capacity(len + ENV_A.len());
            if round % 2 == 0 {
                data.extend_from_slice(ENV_A.as_bytes());
            }
            for _ in 0..len {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                data.push(alphabet[(state % alphabet.len() as u64) as usize]);
            }
            if round % 3 == 0 {
                data.extend_from_slice(format!("\n\n{ENV_B}x").as_bytes());
            }
            let parts = split_mbox_bytes(&data);
            // Messages are contiguous and end at the end of the file.
            for pair in parts.windows(2) {
                assert_eq!(pair[0].0 + pair[0].1, pair[1].0);
            }
            if let Some(last) = parts.last() {
                assert_eq!(last.0 + last.1, data.len() as u64);
            }
            for (o, _) in &parts {
                assert!(data[*o as usize..].starts_with(b"From "));
            }
        }
    }

    #[test]
    fn fixtures_iterator_and_pure_split_agree() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        let mut checked = 0;
        for entry in std::fs::read_dir(dir).expect("fixtures") {
            let path = entry.expect("entry").path();
            if path.extension().and_then(|e| e.to_str()) != Some("mbox") {
                continue;
            }
            let data = std::fs::read(&path).expect("read");
            let pure = split_mbox_bytes(&data);
            let iter: Vec<(u64, u64)> = MboxSplitter::open(&path)
                .expect("open")
                .map(|m| m.map(|m| (m.offset, m.length)))
                .collect::<Result<_>>()
                .expect("ok");
            assert_eq!(pure, iter, "{}", path.display());
            checked += 1;
        }
        assert!(checked >= 15, "missing fixtures ({checked})");
    }

    /// Expected number of messages for each fixture.
    #[test]
    fn fixture_message_counts() {
        let expected = [
            ("empty-file.mbox", 0),
            ("mboxrd-escaped-from.mbox", 2),
            ("from-in-body.mbox", 2),
            ("crlf.mbox", 3),
            ("multipart-nested.mbox", 1),
            ("rfc2047-subjects.mbox", 3),
            ("legacy-charsets.mbox", 2),
            ("cjk-charsets.mbox", 5),
            ("attachments.mbox", 2),
            ("dates.mbox", 3),
            ("duplicate-message-id.mbox", 2),
            ("gmail-labels.mbox", 2),
            ("empty-message.mbox", 3),
            ("non-utf8.mbox", 1),
            ("long-line.mbox", 2),
            ("leading-garbage.mbox", 2),
            ("bom.mbox", 1),
            ("no-final-newline.mbox", 2),
            ("envelope-variants.mbox", 4),
            ("thunderbird-expunged.mbox", 5),
            ("gmail-takeout-sample.mbox", 30),
        ];
        for (name, count) in expected {
            let data = std::fs::read(fixture(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(split_mbox_bytes(&data).len(), count, "{name}");
        }
    }

    #[test]
    fn from_in_body_fixture_keeps_body_lines() {
        let data = std::fs::read(fixture("from-in-body.mbox")).expect("read");
        let parts = split_mbox_bytes(&data);
        let first = slices(&data, &parts)[0];
        let text = String::from_utf8_lossy(first);
        assert!(text.contains("\nFrom the archives of"), "{text}");
        assert!(
            text.contains("\nFrom jane@example.org Wed Mar  6 09:00:00 2024\n"),
            "{text}"
        );
    }
}
