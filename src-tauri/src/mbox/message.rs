//! MIME parsing of a raw message (mail-parser) into a normalised structure.
//!
//! Contract:
//! - `parse_message` never returns an error: an unreadable message gives a degraded
//!   `ParsedMessage` (empty fields, `subject = None`); the caller decides what to do.
//! - The `From ` envelope line at the start of `raw` is removed before parsing; its (asctime)
//!   date is the fallback for `date` if the `Date:` header is missing/invalid.
//! - mboxrd unescaping: the `>From `, `>>From `… lines lose one `>`.
//! - `date` is in Unix seconds, UTC. `text_body` = concatenation of the `text/plain` parts
//!   (separated by `\n`); if there are none, derived from `html_body` via HTML→text conversion.
//! - `labels` = `X-Gmail-Labels` header split on `,` outside quotes, control characters turned
//!   into spaces, trimmed, deduplicated, order preserved, followed by the labels of an
//!   `X-Mbox-Viewer-Labels` header (v0.8, same syntax, read as written: no RFC 2047 decoding)
//!   when it is the FIRST header of the message, where the import of a Maildir writes it. That
//!   first header is left out of `headers` (never shown as a user header); any other
//!   `X-Mbox-Viewer-Labels` header is an ordinary header, shown and not read as labels.
//! - Addresses are decoded (RFC 2047); `address` is lowercase.
//! - `attachments` lists, in order of appearance, every non-body part (attachments and inline
//!   images with a `content_id`); `index` = position in this Vec. An attached message
//!   (`message/rfc822`) without a name takes `<subject>.eml` as `filename`.
//! - `attached_text`: searchable text of the attached messages (forwarded "as attachment",
//!   bounces): subject, addresses, body, names of their attachments, recursively and bounded.
//!   It is not displayed (`text_body` stays the body of the message itself); the index searches
//!   it together with the body.
//!
//! Implementation details (compatible with the contract):
//! - Identifiers (`message_id`, `in_reply_to`, `references`) without `<>` angle brackets.
//! - `text_body`/`html_body`: CRLF line endings normalised to LF in `text_body`; `text/plain`
//!   parts that are all empty count as "none" (HTML fallback). `html_body` = concatenation of
//!   the `text/html` parts of the body, with the meta charset rewritten to UTF-8.
//! - Empty or blank `subject` → `None`.
//! - A message without any parsable header keeps its content (UTF-8 lossy) in `text_body` to
//!   stay searchable; every other field stays empty.
//! - `Attachment::is_inline` = image (`image/*`) whose `Content-ID` is referenced by `cid:` in
//!   the HTML of the body (case-insensitive comparison, `%XX` decoded, RFC 2392), hence
//!   displayed in the body. The `inline` disposition alone is not enough: a part that is not
//!   referenced (Apple Mail "inline" photo in a text message, PDF of a `multipart/related`…)
//!   or that is not an image stays a real attachment.

use std::borrow::Cow;
use std::collections::HashSet;
use std::sync::LazyLock;

use mail_parser::decoders::charsets::Charset;
use mail_parser::{
    AddressList, HeaderForm, HeaderName, MessageParser, MessagePart, MessageRef, PartId, PartKind,
};
use memchr::memmem;
use serde::{Deserialize, Serialize};

use super::envelope::envelope_timestamp;
use crate::error::{AppError, Result};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Address {
    pub name: Option<String>,
    pub address: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attachment {
    pub index: usize,
    pub filename: Option<String>,
    pub mime_type: String,
    pub size: u64,
    pub content_id: Option<String>,
    pub is_inline: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Header {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParsedMessage {
    pub message_id: Option<String>,
    pub in_reply_to: Option<String>,
    pub references: Vec<String>,
    /// Value of `X-GM-THRID` if present (Gmail export).
    pub gmail_thread_id: Option<String>,
    pub from: Vec<Address>,
    pub to: Vec<Address>,
    pub cc: Vec<Address>,
    pub bcc: Vec<Address>,
    pub reply_to: Vec<Address>,
    pub subject: Option<String>,
    /// Unix seconds, UTC (Date header, else envelope date).
    pub date: Option<i64>,
    pub date_raw: Option<String>,
    pub labels: Vec<String>,
    pub text_body: Option<String>,
    /// `text_body` was converted from the HTML body (no usable `text/plain` part): it may contain
    /// text the user does not see (hidden with CSS).
    pub text_from_html: bool,
    pub html_body: Option<String>,
    pub attachments: Vec<Attachment>,
    /// Searchable text of the attached messages (`message/rfc822`), not displayed.
    pub attached_text: Option<String>,
    /// Text extracted from the real attachments (PDF, Office, OpenDocument, text…, see
    /// `mbox::extract`), joined by blank lines and bounded by [`MAX_MESSAGE_ATTACHMENT_TEXT`].
    /// Only filled by [`parse_message_for_index`]; `None` from [`parse_message`].
    pub attachment_text: Option<String>,
    /// Every header, decoded, in message order.
    pub headers: Vec<Header>,
    /// Size of the raw message in bytes.
    pub size: u64,
}

/// Shared parser (`Send + Sync`, default mail-parser configuration).
static PARSER: LazyLock<MessageParser> = LazyLock::new(MessageParser::new);

const GMAIL_LABELS: &str = "X-Gmail-Labels";
const GMAIL_THREAD_ID: &str = "X-GM-THRID";
/// Maximum size kept as `text_body` for a message without a parsable header.
const MAX_DEGRADED_TEXT: usize = 1024 * 1024;
/// Maximum size (bytes) of `attached_text`.
const MAX_ATTACHED_TEXT: usize = 1024 * 1024;
/// Maximum depth of explored attached messages (attached message inside an attached message…).
const MAX_ATTACHED_DEPTH: usize = 3;

/// Removes one level of `>` in front of the `>From ` lines (mboxrd). Returns `Borrowed` if there is nothing to do.
pub fn unescape_mboxrd(raw: &[u8]) -> Cow<'_, [u8]> {
    if memmem::find(raw, b">From ").is_none() {
        return Cow::Borrowed(raw);
    }
    let mut out: Option<Vec<u8>> = None;
    let mut line_start = 0usize;
    while let Some(rest) = raw.get(line_start..).filter(|r| !r.is_empty()) {
        let line_len = memchr::memchr(b'\n', rest).map_or(rest.len(), |i| i + 1);
        let line = rest.get(..line_len).unwrap_or(rest);
        let quotes = line.iter().take_while(|b| **b == b'>').count();
        let escaped = quotes > 0 && line.get(quotes..).is_some_and(|l| l.starts_with(b"From "));
        if escaped {
            let buf = out.get_or_insert_with(|| {
                let mut v = Vec::with_capacity(raw.len());
                v.extend_from_slice(raw.get(..line_start).unwrap_or_default());
                v
            });
            buf.extend_from_slice(line.get(1..).unwrap_or_default());
        } else if let Some(buf) = out.as_mut() {
            buf.extend_from_slice(line);
        }
        line_start += line_len;
    }
    out.map_or(Cow::Borrowed(raw), Cow::Owned)
}

/// Maximum total size (bytes) of `ParsedMessage::attachment_text` for one message.
pub const MAX_MESSAGE_ATTACHMENT_TEXT: usize = 8 * 1024 * 1024;
/// Maximum number of attachments of one message whose text is extracted.
pub const MAX_EXTRACTED_ATTACHMENTS: usize = 64;
/// Reading time allowed for all the attachments of one message (safety net, see
/// `mbox::extract::TIME_BUDGET`): the attachment being read when it runs out is cut, and no
/// further attachment is read.
const MESSAGE_EXTRACTION_BUDGET: std::time::Duration = std::time::Duration::from_secs(30);

/// Parses a raw message (optional `From ` envelope at the start). Never returns an error.
pub fn parse_message(raw: &[u8]) -> ParsedMessage {
    parse_message_with(raw, false)
}

/// [`parse_message`] plus `attachment_text`: the text of the real attachments (not the images
/// shown in the body), extracted by `mbox::extract::attachment_text` in the same parse. Used by
/// the indexer. Never returns an error and never panics on a corrupt attachment.
pub fn parse_message_for_index(raw: &[u8]) -> ParsedMessage {
    parse_message_with(raw, true)
}

fn parse_message_with(raw: &[u8], with_attachment_text: bool) -> ParsedMessage {
    let (envelope, content) = prepare(raw);
    let envelope_date = envelope.and_then(envelope_timestamp);
    let mut parsed = ParsedMessage {
        size: raw.len() as u64,
        date: envelope_date,
        ..ParsedMessage::default()
    };

    let Some(message) = PARSER.parse(content.as_ref()) else {
        // No header and no blank line: keep the (bounded) text so that it stays searchable.
        parsed.text_body = degraded_text(&content);
        return parsed;
    };
    let root = message.root();
    let headers = root.headers();
    // The import writes its label header first, right after the envelope: only that one counts.
    let app_labels = headers
        .iter()
        .next()
        .filter(|h| {
            h.raw_name()
                .eq_ignore_ascii_case(crate::import::LABELS_HEADER)
        })
        .map(|h| raw_header_text(&h));

    parsed.headers = headers
        .iter()
        .skip(usize::from(app_labels.is_some()))
        .map(|h| Header {
            name: h.raw_name().to_owned(),
            value: decode_header_text(&h),
        })
        .collect();
    parsed.message_id = non_empty(root.message_id());
    parsed.in_reply_to = root.in_reply_to().and_then(|list| non_empty(list.first()));
    parsed.references = root
        .references()
        .map(|list| list.iter().filter_map(|id| non_empty(Some(id))).collect())
        .unwrap_or_default();
    parsed.gmail_thread_id = headers
        .get(GMAIL_THREAD_ID)
        .map(|h| decode_header_text(&h))
        .filter(|v| !v.is_empty());
    parsed.from = addresses(root.from());
    parsed.to = addresses(root.to());
    parsed.cc = addresses(root.cc());
    parsed.bcc = addresses(root.bcc());
    parsed.reply_to = addresses(root.reply_to());
    parsed.subject = non_empty(root.subject());
    parsed.date_raw = headers
        .get(HeaderName::Date)
        .map(|h| decode_header_text(&h))
        .filter(|v| !v.is_empty());
    parsed.date = root
        .date()
        .filter(|d| d.is_valid())
        .map(|d| d.to_timestamp())
        .or(envelope_date);
    parsed.labels = headers
        .get(GMAIL_LABELS)
        .map(|h| split_labels(&decode_header_text(&h)))
        .unwrap_or_default();
    if let Some(value) = &app_labels {
        for label in split_labels(value) {
            if !parsed.labels.contains(&label) {
                parsed.labels.push(label);
            }
        }
    }

    let html = html_body(root);
    let (text, from_html) = text_body_with_source(root, html.as_deref());
    parsed.text_body = text;
    parsed.text_from_html = from_html;
    if parsed.headers.is_empty() && parsed.text_body.is_none() {
        parsed.text_body = degraded_text(&content);
    }
    let attachments = collect_attachments(root, html.as_deref());
    if with_attachment_text {
        parsed.attachment_text = extract_attachments_text(&message, &attachments);
    }
    parsed.attachments = attachments.into_iter().map(|(_, a)| a).collect();
    parsed.html_body = html;
    let mut attached = String::new();
    collect_attached_text(root, 1, &mut attached);
    if !attached.trim().is_empty() {
        parsed.attached_text = Some(attached);
    }
    parsed
}

/// Text of the real attachments of `message` (see [`parse_message_for_index`]).
fn extract_attachments_text(
    message: &mail_parser::Message<'_>,
    attachments: &[(PartId, Attachment)],
) -> Option<String> {
    let mut out = String::new();
    for (_, content) in read_attachments(message, attachments) {
        let AttachmentContent::Text { text, .. } = content else {
            continue;
        };
        if !out.is_empty() {
            out.push_str("\n\n");
        }
        let room = MAX_MESSAGE_ATTACHMENT_TEXT.saturating_sub(out.len());
        let mut end = text.len().min(room);
        while end > 0 && !text.is_char_boundary(end) {
            end -= 1;
        }
        out.push_str(text.get(..end).unwrap_or_default());
    }
    let trimmed = out.trim_end().len();
    out.truncate(trimmed);
    (!out.is_empty()).then_some(out)
}

/// What could be read in one attachment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AttachmentContent {
    /// `truncated`: the end of the file was not read.
    Text { text: String, truncated: bool },
    /// The file opens but holds no text: a scanned document.
    NoText,
    /// Format without a reader, damaged or protected file, or limits of the message reached.
    Unread,
}

/// The real attachments of a message (not the images shown in the body), in order, each with its
/// own text: [`ParsedMessage::attachment_text`] file by file, under the same limits.
pub fn attachment_contents(raw: &[u8]) -> Vec<(Attachment, AttachmentContent)> {
    let (_, content) = prepare(raw);
    let Some(message) = PARSER.parse(content.as_ref()) else {
        return Vec::new();
    };
    let root = message.root();
    let html = html_body(root);
    let attachments = collect_attachments(root, html.as_deref());
    read_attachments(&message, &attachments)
        .into_iter()
        .map(|(a, content)| (a.clone(), content))
        .collect()
}

fn read_attachments<'a>(
    message: &mail_parser::Message<'_>,
    attachments: &'a [(PartId, Attachment)],
) -> Vec<(&'a Attachment, AttachmentContent)> {
    let mut spent = std::time::Duration::ZERO;
    let (mut extracted, mut size) = (0usize, 0usize);
    attachments
        .iter()
        .filter(|(_, a)| !a.is_inline)
        .map(|(part_id, attachment)| {
            if extracted >= MAX_EXTRACTED_ATTACHMENTS
                || size >= MAX_MESSAGE_ATTACHMENT_TEXT
                || spent >= MESSAGE_EXTRACTION_BUDGET
            {
                return (attachment, AttachmentContent::Unread);
            }
            let content = match read_attachment(message, *part_id, attachment, &mut spent) {
                None => AttachmentContent::Unread,
                Some(found) => {
                    extracted += 1;
                    if found.text.trim().is_empty() {
                        AttachmentContent::NoText
                    } else {
                        size += found.text.len();
                        AttachmentContent::Text {
                            text: found.text,
                            truncated: found.truncated,
                        }
                    }
                }
            };
            (attachment, content)
        })
        .collect()
}

/// Text of one attachment, `None` when it cannot be read; adds the reading time to `spent`.
fn read_attachment(
    message: &mail_parser::Message<'_>,
    part_id: PartId,
    attachment: &Attachment,
    spent: &mut std::time::Duration,
) -> Option<super::extract::ExtractedText> {
    use super::extract::{Candidate, MAX_INPUT_BYTES, candidate, detect_format, extract_within};

    let known = candidate(&attachment.mime_type, attachment.filename.as_deref());
    if known == Candidate::Unsupported {
        return None;
    }
    let part = message.part(part_id)?;
    if let Candidate::Known(format) = known
        && !format.reads_prefix()
        && part.decoded_len() > MAX_INPUT_BYTES
    {
        // Too large to be read: not even decoded.
        return None;
    }
    let bytes = part.decoded();
    let format = match known {
        Candidate::Known(format) => format,
        _ => detect_format(&bytes, "", None)?,
    };
    let left = MESSAGE_EXTRACTION_BUDGET.saturating_sub(*spent);
    let (text, took) = extract_within(format, &bytes, left);
    *spent += took;
    text
}

/// Appends to `out` (bounded by `MAX_ATTACHED_TEXT`) the text of the messages attached to `message`.
fn collect_attached_text(message: MessageRef<'_>, depth: usize, out: &mut String) {
    if depth > MAX_ATTACHED_DEPTH {
        return;
    }
    for part in message.parts() {
        if out.len() >= MAX_ATTACHED_TEXT {
            return;
        }
        let Some(nested) = part.nested() else {
            continue;
        };
        let mut pieces: Vec<String> = Vec::new();
        pieces.extend(non_empty(nested.subject()));
        for list in [nested.from(), nested.to(), nested.cc()] {
            for a in addresses(list) {
                pieces.extend(a.name);
                pieces.extend(a.address);
            }
        }
        let html = html_body(nested);
        pieces.extend(text_body(nested, html.as_deref()));
        pieces.extend(
            collect_attachments(nested, html.as_deref())
                .into_iter()
                .filter_map(|(_, a)| a.filename),
        );
        for piece in pieces {
            push_bounded(out, &piece);
        }
        collect_attached_text(nested, depth + 1, out);
    }
}

fn push_bounded(out: &mut String, text: &str) {
    if out.len() >= MAX_ATTACHED_TEXT {
        return;
    }
    if !out.is_empty() {
        out.push('\n');
    }
    let room = MAX_ATTACHED_TEXT.saturating_sub(out.len());
    let mut end = text.len().min(room);
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    out.push_str(text.get(..end).unwrap_or_default());
}

/// Attachments of the message (same positions and descriptions as
/// `ParsedMessage::attachments`), without extracting the displayable text and HTML bodies.
pub fn list_attachments(raw: &[u8]) -> Vec<Attachment> {
    let (_, content) = prepare(raw);
    let Some(message) = PARSER.parse(content.as_ref()) else {
        return Vec::new();
    };
    let root = message.root();
    let html = html_body(root);
    collect_attachments(root, html.as_deref())
        .into_iter()
        .map(|(_, a)| a)
        .collect()
}

/// Decodes the attachment `index` (position in `ParsedMessage::attachments`).
pub fn attachment_bytes(raw: &[u8], index: usize) -> Result<(Attachment, Vec<u8>)> {
    attachments_bytes(raw, &[index])
        .pop()
        .unwrap_or(Err(AppError::AttachmentNotFound(index)))
}

/// Decodes several attachments in **a single** parse of the message (instead of one parse per
/// call to [`attachment_bytes`]). One result per requested index, in the same order.
pub fn attachments_bytes(raw: &[u8], indices: &[usize]) -> Vec<Result<(Attachment, Vec<u8>)>> {
    let (_, content) = prepare(raw);
    let Some(message) = PARSER.parse(content.as_ref()) else {
        return indices
            .iter()
            .map(|i| Err(AppError::AttachmentNotFound(*i)))
            .collect();
    };
    let root = message.root();
    let html = html_body(root);
    let attachments = collect_attachments(root, html.as_deref());
    indices
        .iter()
        .map(|&index| {
            let (part_id, attachment) = attachments
                .get(index)
                .ok_or(AppError::AttachmentNotFound(index))?;
            let part = message
                .part(*part_id)
                .ok_or(AppError::AttachmentNotFound(index))?;
            Ok((attachment.clone(), part.decoded().into_owned()))
        })
        .collect()
}

/// Status header of Thunderbird folders (hexadecimal flags).
const MOZILLA_STATUS: &[u8] = b"x-mozilla-status";
/// "Expunged" flag of `X-Mozilla-Status`: deleted message, folder not compacted.
const MOZILLA_EXPUNGED: u32 = 0x0008;
/// Header bytes examined at most by [`is_expunged`].
const MAX_STATUS_SCAN: usize = 256 * 1024;

/// Message deleted by Thunderbird but still present in the file (folder not compacted): an
/// `X-Mozilla-Status` header (case ignored, `X-Mozilla-Status2` excluded) whose hexadecimal
/// value carries the `0x0008` bit. Only the headers (before the first blank line, at most
/// 256 KiB) are examined; an unreadable value means "not deleted".
pub fn is_expunged(raw: &[u8]) -> bool {
    let (_, content) = split_envelope(raw);
    let headers = content
        .get(..content.len().min(MAX_STATUS_SCAN))
        .unwrap_or(content);
    for line in headers.split(|b| *b == b'\n') {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        if line.is_empty() {
            break;
        }
        let Some(colon) = memchr::memchr(b':', line) else {
            continue;
        };
        let (name, value) = (
            line.get(..colon).unwrap_or_default(),
            line.get(colon + 1..).unwrap_or_default(),
        );
        if !name.trim_ascii_end().eq_ignore_ascii_case(MOZILLA_STATUS) {
            continue;
        }
        let flags = std::str::from_utf8(value.trim_ascii())
            .ok()
            .filter(|v| !v.is_empty() && v.len() <= 8)
            .and_then(|v| u32::from_str_radix(v, 16).ok());
        return flags.is_some_and(|f| f & MOZILLA_EXPUNGED != 0);
    }
    false
}

/// Fallback charset of undeclared 8-bit bytes (usual superset of ISO-8859-1).
const FALLBACK_CHARSET: &[u8] = b"windows-1252";

/// Decodes `bytes`: UTF-8 if it is valid, else `fallback` (windows-1252 by default).
fn decode_8bit<'a>(bytes: Cow<'a, [u8]>, fallback: Option<Charset>) -> Cow<'a, str> {
    let fallback = fallback.or_else(|| Charset::from_label(FALLBACK_CHARSET));
    match bytes {
        Cow::Borrowed(b) => match std::str::from_utf8(b) {
            Ok(text) => Cow::Borrowed(text),
            Err(_) => match fallback {
                Some(charset) => Cow::Owned(charset.decode(b).into_owned()),
                None => String::from_utf8_lossy(b),
            },
        },
        Cow::Owned(v) => match String::from_utf8(v) {
            Ok(text) => Cow::Owned(text),
            Err(e) => {
                let b = e.into_bytes();
                Cow::Owned(match fallback {
                    Some(charset) => charset.decode(&b).into_owned(),
                    None => String::from_utf8_lossy(&b).into_owned(),
                })
            }
        },
    }
}

/// Reliable declared charset (known, other than US-ASCII, which misconfigured mailers announce
/// for UTF-8 or Latin-1).
fn reliable_charset(label: Option<&str>) -> Option<Charset> {
    let label = label?.trim().trim_matches('"');
    let unreliable = label.is_empty()
        || ["us-ascii", "ascii", "us_ascii", "ansi_x3.4-1968"]
            .iter()
            .any(|l| l.eq_ignore_ascii_case(label));
    if unreliable {
        return None;
    }
    Charset::from_label(label.as_bytes())
}

/// Text of a part: the declared charset if it is reliable; otherwise (missing, US-ASCII,
/// unknown) UTF-8 if the bytes are UTF-8, windows-1252 failing that.
fn part_text<'m>(part: &MessagePart<'m>) -> Option<Cow<'m, str>> {
    let label = part.content_type().and_then(|ct| ct.attribute("charset"));
    if reliable_charset(label).is_some() || !part.is_text() {
        return part.text();
    }
    Some(decode_8bit(part.decoded(), None))
}

/// Raw 8-bit header lines (outside RFC 2047) that are not valid UTF-8 are converted from the
/// charset of the root part if it is reliable, else from windows-1252.
fn transcode_raw_headers(content: Cow<'_, [u8]>) -> Cow<'_, [u8]> {
    let header_end = memmem::find(&content, b"\n\n")
        .or_else(|| memmem::find(&content, b"\n\r\n"))
        .map_or(content.len(), |i| i + 1);
    let Some(headers) = content.get(..header_end) else {
        return content;
    };
    if std::str::from_utf8(headers).is_ok() {
        return content;
    }
    let fallback = root_charset(headers).filter(|c| *c != Charset::Utf8);
    let mut fixed = Vec::with_capacity(content.len() + 64);
    for line in headers.split_inclusive(|b| *b == b'\n') {
        if std::str::from_utf8(line).is_ok() {
            fixed.extend_from_slice(line);
        } else {
            fixed.extend_from_slice(decode_8bit(Cow::Borrowed(line), fallback).as_bytes());
        }
    }
    fixed.extend_from_slice(content.get(header_end..).unwrap_or_default());
    Cow::Owned(fixed)
}

/// `charset=` of the root `Content-Type`, if it is reliable.
fn root_charset(headers: &[u8]) -> Option<Charset> {
    let lower = headers.to_ascii_lowercase();
    let ct = memmem::find(&lower, b"\ncontent-type:")
        .map(|i| i + 1)
        .or_else(|| lower.starts_with(b"content-type:").then_some(0))?;
    let rest = lower.get(ct..)?;
    // Value of the header, continuation lines included.
    let mut end = 0usize;
    while let Some(nl) = rest.get(end..).and_then(|r| memchr::memchr(b'\n', r)) {
        end += nl + 1;
        if !rest.get(end).is_some_and(|b| *b == b' ' || *b == b'\t') {
            break;
        }
    }
    let value = rest.get(..end.max(1)).unwrap_or(rest);
    let at = memmem::find(value, b"charset=")? + b"charset=".len();
    let label: Vec<u8> = value
        .get(at..)?
        .iter()
        .copied()
        .skip_while(|b| *b == b'"')
        .take_while(|b| !matches!(b, b'"' | b';') && !b.is_ascii_whitespace())
        .collect();
    reliable_charset(std::str::from_utf8(&label).ok())
}

/// Text (UTF-8 lossy, bounded) of a message without a parsable header; `None` if it is blank.
fn degraded_text(content: &[u8]) -> Option<String> {
    let bounded = content
        .get(..content.len().min(MAX_DEGRADED_TEXT))
        .unwrap_or_default();
    let text = String::from_utf8_lossy(bounded);
    (!text.trim().is_empty()).then(|| normalize_newlines(text.into_owned()))
}

/// `name: value` header line (name without spaces or controls, spaces tolerated before `:`).
fn is_header_line(line: &[u8]) -> bool {
    let name_len = line
        .iter()
        .position(|b| *b == b':' || *b <= b' ' || *b == 0x7f)
        .unwrap_or(line.len());
    name_len > 0
        && line
            .get(name_len..)
            .map(|rest| rest.trim_ascii_start())
            .is_some_and(|rest| rest.starts_with(b":"))
}

/// Guarantees a blank line between the headers and the body: if the header block ends with a
/// line that is neither a header, nor a continuation, nor blank (body stuck to the headers,
/// MIME boundary right after `Content-Type`), a blank line is inserted before it, otherwise
/// mail-parser would drop those lines. Without any header, `content` is unchanged.
fn ensure_header_separator(content: Cow<'_, [u8]>) -> Cow<'_, [u8]> {
    let mut line_start = 0usize;
    let mut seen_header = false;
    let split_at = loop {
        let Some(rest) = content.get(line_start..).filter(|r| !r.is_empty()) else {
            return content;
        };
        let line_len = memchr::memchr(b'\n', rest).map_or(rest.len(), |i| i + 1);
        let line = rest.get(..line_len).unwrap_or(rest);
        let trimmed = line
            .strip_suffix(b"\n")
            .map(|l| l.strip_suffix(b"\r").unwrap_or(l))
            .unwrap_or(line);
        if trimmed.is_empty() {
            return content;
        }
        let continuation = seen_header && matches!(trimmed.first(), Some(b' ' | b'\t'));
        if !continuation && !is_header_line(trimmed) {
            if !seen_header {
                // No header: degraded message, handled by the `degraded_text` fallback.
                return content;
            }
            break line_start;
        }
        seen_header = true;
        line_start += line_len;
    };
    let newline: &[u8] = if memmem::find(&content, b"\r\n").is_some() {
        b"\r\n"
    } else {
        b"\n"
    };
    let mut fixed = Vec::with_capacity(content.len() + 2);
    fixed.extend_from_slice(content.get(..split_at).unwrap_or_default());
    fixed.extend_from_slice(newline);
    fixed.extend_from_slice(content.get(split_at..).unwrap_or_default());
    Cow::Owned(fixed)
}

/// Optional envelope and content ready for mail-parser (mboxrd unescaping, guaranteed blank
/// line between headers and body, 8-bit headers converted). Shared by `parse_message` and
/// `attachments_bytes` so that the attachment indices match.
fn prepare(raw: &[u8]) -> (Option<&[u8]>, Cow<'_, [u8]>) {
    let (envelope, content) = split_envelope(raw);
    let content = transcode_raw_headers(ensure_header_separator(unescape_mboxrd(content)));
    (envelope, content)
}

/// Separates the envelope line (content after `From `, without line ending) from the rest of
/// the message. A first `From:`/`From :` line (RFC 5322 header) is not an envelope.
fn split_envelope(raw: &[u8]) -> (Option<&[u8]>, &[u8]) {
    let Some(rest) = raw.strip_prefix(b"From ") else {
        return (None, raw);
    };
    if rest.iter().find(|b| **b != b' ' && **b != b'\t') == Some(&b':') {
        return (None, raw);
    }
    let (line, content) = match memchr::memchr(b'\n', rest) {
        Some(eol) => (
            rest.get(..eol).unwrap_or_default(),
            rest.get(eol + 1..).unwrap_or_default(),
        ),
        None => (rest, &[][..]),
    };
    let line_len = line.iter().rposition(|b| *b != b'\r').map_or(0, |i| i + 1);
    (Some(line.get(..line_len).unwrap_or_default()), content)
}

/// Unfolded header value, RFC 2047 encoded words decoded, edge spaces removed.
fn decode_header_text(header: &mail_parser::Header<'_>) -> String {
    let parsed = header.parse_as(HeaderForm::Text);
    parsed
        .value()
        .as_text()
        .map(|t| t.trim().to_owned())
        .unwrap_or_default()
}

/// Header value as written (no RFC 2047 decoding), unfolded, edge spaces removed.
fn raw_header_text(header: &mail_parser::Header<'_>) -> String {
    String::from_utf8_lossy(header.raw_value())
        .replace(['\r', '\n'], "")
        .trim()
        .to_owned()
}

fn non_empty(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_owned)
}

fn addresses(list: Option<AddressList<'_>>) -> Vec<Address> {
    let Some(list) = list else {
        return Vec::new();
    };
    list.mailboxes()
        .map(|mailbox| Address {
            name: non_empty(mailbox.name()),
            address: non_empty(mailbox.address()).map(|a| a.to_lowercase()),
        })
        .filter(|a| a.name.is_some() || a.address.is_some())
        .collect()
}

/// Splits `X-Gmail-Labels` on the commas outside quotes; control characters turned into spaces,
/// trimmed, without empty values, deduplicated.
fn split_labels(value: &str) -> Vec<String> {
    let mut labels: Vec<String> = Vec::new();
    let mut push = |label: &str| {
        let clean: String = label
            .chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect();
        let label = clean.trim();
        if !label.is_empty() && !labels.iter().any(|l| l == label) {
            labels.push(label.to_owned());
        }
    };
    let mut current = String::new();
    let mut in_quotes = false;
    for c in value.chars() {
        match c {
            '"' => in_quotes = !in_quotes,
            ',' if !in_quotes => {
                push(&current);
                current.clear();
            }
            _ => current.push(c),
        }
    }
    push(&current);
    labels
}

fn normalize_newlines(text: String) -> String {
    if text.contains('\r') {
        text.replace("\r\n", "\n")
    } else {
        text
    }
}

fn html_body(root: MessageRef<'_>) -> Option<String> {
    let parts: Vec<String> = root
        .html_body()
        .filter(|p| matches!(p.kind(), PartKind::Html))
        .filter_map(|p| part_text(&p))
        .map(|html| mail_parser::strip_charset_meta(&html).into_owned())
        .collect();
    (!parts.is_empty()).then(|| parts.join("\n"))
}

fn text_body(root: MessageRef<'_>, html: Option<&str>) -> Option<String> {
    text_body_with_source(root, html).0
}

/// Text body and whether it was converted from the HTML body.
fn text_body_with_source(root: MessageRef<'_>, html: Option<&str>) -> (Option<String>, bool) {
    let parts: Vec<Cow<'_, str>> = root
        .text_body()
        .filter(|p| matches!(p.kind(), PartKind::Text))
        .filter_map(|p| part_text(&p))
        .collect();
    if parts.iter().any(|p| !p.trim().is_empty()) {
        return (Some(normalize_newlines(parts.join("\n"))), false);
    }
    let Some(html) = html else {
        return (None, false);
    };
    let text = mail_parser::html_to_text(html);
    if text.trim().is_empty() {
        (None, false)
    } else {
        (Some(normalize_newlines(text)), true)
    }
}

/// Non-body parts of the root message, in document order (nested messages: the
/// `message/rfc822` part itself, not its content).
fn collect_attachments(root: MessageRef<'_>, html: Option<&str>) -> Vec<(PartId, Attachment)> {
    // A single pass over the HTML (rather than one search per part: O(parts × HTML)).
    let referenced = html.map(referenced_cids).unwrap_or_default();
    root.parts()
        .filter(|part| match part.kind() {
            PartKind::Multipart => false,
            // Text/HTML: an attachment only if it is not displayed as the body.
            PartKind::Text | PartKind::Html => {
                part.is_attachment() && !part.in_text_body() && !part.in_html_body()
            }
            PartKind::Binary | PartKind::InlineBinary | PartKind::Message(_) => true,
        })
        .enumerate()
        .map(|(index, part)| (part.id(), describe_attachment(index, &part, &referenced)))
        .collect()
}

fn describe_attachment(
    index: usize,
    part: &MessagePart<'_>,
    referenced: &HashSet<String>,
) -> Attachment {
    let content_id = non_empty(
        part.content_id()
            .map(|id| id.trim_matches(|c| c == '<' || c == '>')),
    );
    let mime_type = mime_type(part);
    let cid_referenced = content_id
        .as_deref()
        .is_some_and(|id| referenced.contains(&id.to_lowercase()));
    let filename = non_empty(part.attachment_name()).or_else(|| {
        let subject = part.nested().and_then(|m| non_empty(m.subject()))?;
        // Default file name of an attached message: its subject, without path separators.
        let safe: String = subject
            .chars()
            .map(|c| {
                if matches!(c, '/' | '\\') || c.is_control() {
                    '_'
                } else {
                    c
                }
            })
            .take(120)
            .collect();
        Some(format!("{safe}.eml"))
    });
    Attachment {
        index,
        filename,
        is_inline: cid_referenced && mime_type.starts_with("image/"),
        mime_type,
        size: part.decoded_len() as u64,
        content_id,
    }
}

/// Characters that end a `cid:` URL in HTML/CSS.
fn ends_cid(b: u8) -> bool {
    b.is_ascii_whitespace() || matches!(b, b'"' | b'\'' | b'(' | b')' | b'<' | b'>' | b'\\')
}

/// Set of the `Content-ID`s referenced by a `cid:` URL in `html`, lowercase; each reference is
/// added as is and `%XX`-decoded (RFC 2392).
fn referenced_cids(html: &str) -> HashSet<String> {
    let bytes = html.as_bytes();
    let mut out = HashSet::new();
    let mut pos = 0usize;
    while let Some(found) = bytes
        .get(pos..)
        .and_then(|rest| memchr::memchr2(b'c', b'C', rest))
    {
        let start = pos + found;
        pos = start + 1;
        let is_cid = bytes
            .get(start..start + 4)
            .is_some_and(|w| w.eq_ignore_ascii_case(b"cid:"));
        if !is_cid {
            continue;
        }
        let value_start = start + 4;
        let rest = bytes.get(value_start..).unwrap_or_default();
        let len = rest.iter().position(|b| ends_cid(*b)).unwrap_or(rest.len());
        let value = rest.get(..len).unwrap_or_default();
        pos = value_start + len;
        if value.is_empty() {
            continue;
        }
        let raw = String::from_utf8_lossy(value).to_lowercase();
        let decoded = String::from_utf8_lossy(&percent_decode(value)).to_lowercase();
        if decoded != raw {
            out.insert(decoded);
        }
        out.insert(raw);
    }
    out
}

/// Decodes the `%XX` sequences (malformed `%` are kept as is).
fn percent_decode(input: &[u8]) -> Cow<'_, [u8]> {
    if !input.contains(&b'%') {
        return Cow::Borrowed(input);
    }
    let hex = |b: u8| {
        char::from(b)
            .to_digit(16)
            .and_then(|d| u8::try_from(d).ok())
    };
    let mut out = Vec::with_capacity(input.len());
    let mut i = 0usize;
    while let Some(&b) = input.get(i) {
        let pair = input
            .get(i + 1)
            .and_then(|h| hex(*h))
            .zip(input.get(i + 2).and_then(|l| hex(*l)));
        match pair {
            Some((h, l)) if b == b'%' => {
                out.push(h * 16 + l);
                i += 3;
            }
            _ => {
                out.push(b);
                i += 1;
            }
        }
    }
    Cow::Owned(out)
}

fn mime_type(part: &MessagePart<'_>) -> String {
    match part.content_type() {
        Some(ct) => match ct.subtype() {
            Some(subtype) => format!("{}/{}", ct.ctype(), subtype).to_lowercase(),
            None => default_mime(part).to_owned(),
        },
        None => default_mime(part).to_owned(),
    }
}

fn default_mime(part: &MessagePart<'_>) -> &'static str {
    match part.kind() {
        PartKind::Text => "text/plain",
        PartKind::Html => "text/html",
        PartKind::Message(_) => "message/rfc822",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mbox::split_mbox_bytes;
    use std::path::PathBuf;

    fn fixture_bytes(name: &str) -> Vec<u8> {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name);
        std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    }

    fn fixture_messages(name: &str) -> Vec<Vec<u8>> {
        let data = fixture_bytes(name);
        split_mbox_bytes(&data)
            .into_iter()
            .map(|(o, l)| data[o as usize..(o + l) as usize].to_vec())
            .collect()
    }

    fn parse_fixture(name: &str) -> Vec<ParsedMessage> {
        fixture_messages(name)
            .iter()
            .map(|m| parse_message(m))
            .collect()
    }

    fn utc(y: i32, mo: u32, d: u32, h: u32, mi: u32, s: u32) -> i64 {
        chrono::NaiveDate::from_ymd_opt(y, mo, d)
            .and_then(|date| date.and_hms_opt(h, mi, s))
            .map(|n| n.and_utc().timestamp())
            .expect("valid date")
    }

    fn header<'a>(m: &'a ParsedMessage, name: &str) -> Option<&'a str> {
        m.headers
            .iter()
            .find(|h| h.name.eq_ignore_ascii_case(name))
            .map(|h| h.value.as_str())
    }

    fn xorshift(state: &mut u64) -> u64 {
        *state ^= *state << 13;
        *state ^= *state >> 7;
        *state ^= *state << 17;
        *state
    }

    // ---------------------------------------------------------------- unescape_mboxrd

    #[test]
    fn unescape_is_borrowed_when_nothing_to_do() {
        let raw = b"Subject: x\n\nFrom the start, nothing escaped.\n>Fromage\n";
        assert!(matches!(unescape_mboxrd(raw), Cow::Borrowed(_)));
    }

    #[test]
    fn unescape_removes_exactly_one_level() {
        let raw = b">From a\n>>From b\n>>>From c\nx >From d\n>Fromage\n>From";
        let out = unescape_mboxrd(raw);
        assert_eq!(
            out.as_ref(),
            b"From a\n>From b\n>>From c\nx >From d\n>Fromage\n>From".as_slice()
        );
    }

    #[test]
    fn unescape_handles_crlf_and_last_line_without_newline() {
        let out = unescape_mboxrd(b"a\r\n>From x\r\n>>From y");
        assert_eq!(out.as_ref(), b"a\r\nFrom x\r\n>From y".as_slice());
    }

    // ---------------------------------------------------------------- splitting / envelope

    #[test]
    fn mboxrd_fixture_body_is_unescaped() {
        let messages = parse_fixture("mboxrd-escaped-from.mbox");
        let body = messages[0].text_body.as_deref().expect("body");
        assert!(
            body.contains("\nFrom the beginning, it was escaped once."),
            "{body}"
        );
        assert!(body.contains("\n>From here, escaped twice."), "{body}");
        assert!(body.contains("\n>>From three levels."), "{body}");
        assert!(body.contains("a line with >From in the middle"), "{body}");
        assert_eq!(
            messages[1].in_reply_to.as_deref(),
            Some("mboxrd-1@example.com")
        );
    }

    #[test]
    fn from_lines_in_body_stay_in_the_body() {
        let messages = parse_fixture("from-in-body.mbox");
        let body = messages[0].text_body.as_deref().expect("body");
        assert!(body.contains("From the archives of the project"));
        assert!(body.contains("From jane@example.org Wed Mar  6 09:00:00 2024\nmust stay"));
        assert!(body.contains("From here on, we do things differently"));
        assert_eq!(messages[1].subject.as_deref(), Some("Second message"));
    }

    #[test]
    fn crlf_messages_are_parsed_and_normalized() {
        let messages = parse_fixture("crlf.mbox");
        assert_eq!(messages.len(), 3);
        assert_eq!(messages[0].subject.as_deref(), Some("CRLF one"));
        assert_eq!(
            messages[0].text_body.as_deref().map(str::trim_end),
            Some("Body one\nsecond line")
        );
        let second = messages[1].text_body.as_deref().expect("body");
        assert!(second.contains("\nFrom escaped in CRLF"), "{second:?}");
        assert!(!second.contains('\r'));
        assert_eq!(messages[2].date, Some(utc(2024, 2, 7, 12, 0, 0)));
    }

    #[test]
    fn envelope_variants_give_fallback_dates() {
        let messages = parse_fixture("envelope-variants.mbox");
        let dates: Vec<Option<i64>> = messages.iter().map(|m| m.date).collect();
        assert_eq!(
            dates,
            vec![
                Some(utc(2024, 1, 1, 0, 0, 0)),
                Some(utc(2024, 1, 1, 0, 0, 0)),
                Some(utc(2011, 7, 8, 12, 8, 34)),
                Some(utc(1996, 1, 3, 1, 5, 34)),
            ]
        );
        assert_eq!(
            messages[2].from[0].address.as_deref(),
            Some("mailer-daemon@example.com")
        );
    }

    #[test]
    fn message_without_envelope_is_parsed() {
        let m = parse_message(b"From: A <a@x.org>\r\nSubject: eml\r\n\r\nBody\r\n");
        assert_eq!(m.subject.as_deref(), Some("eml"));
        assert_eq!(m.from[0].address.as_deref(), Some("a@x.org"));
        assert_eq!(m.text_body.as_deref(), Some("Body\n"));
        assert_eq!(m.date, None);
    }

    #[test]
    fn obsolete_from_header_with_space_is_not_taken_for_an_envelope() {
        let m = parse_message(b"From : a@x.org\nSubject: obs\n\nb\n");
        assert_eq!(m.subject.as_deref(), Some("obs"));
    }

    #[test]
    fn size_is_raw_length_including_envelope() {
        for raw in fixture_messages("dates.mbox") {
            assert_eq!(parse_message(&raw).size, raw.len() as u64);
        }
    }

    // ---------------------------------------------------------------- headers

    #[test]
    fn rfc2047_subjects_and_names_are_decoded() {
        let m = parse_fixture("rfc2047-subjects.mbox");
        assert_eq!(
            m[0].subject.as_deref(),
            Some("Réunion de l'équipe — été 2024")
        );
        assert_eq!(m[0].from[0].name.as_deref(), Some("François Pérez"));
        assert_eq!(
            m[0].from[0].address.as_deref(),
            Some("francois.perez@example.fr")
        );
        assert_eq!(m[0].to[0].name.as_deref(), Some("Renée Duböis"));
        assert_eq!(m[1].subject.as_deref(), Some("Café crème à la terrasse"));
        assert_eq!(
            m[1].from,
            vec![Address {
                name: None,
                address: Some("renee@example.de".into())
            }]
        );
        assert_eq!(m[2].subject.as_deref(), Some("Première partie et suite ✓"));
        assert_eq!(m[2].from[0].name.as_deref(), Some("Éloïse"));
    }

    #[test]
    fn headers_are_decoded_and_in_order() {
        let m = &parse_fixture("rfc2047-subjects.mbox")[0];
        let names: Vec<&str> = m.headers.iter().map(|h| h.name.as_str()).collect();
        assert_eq!(names, vec!["From", "To", "Subject", "Date", "Message-ID"]);
        assert_eq!(header(m, "Subject"), Some("Réunion de l'équipe — été 2024"));
        assert_eq!(
            header(m, "From"),
            Some("François Pérez <Francois.Perez@Example.FR>")
        );
        assert_eq!(
            m.date_raw.as_deref(),
            Some("Fri, 10 May 2024 09:00:00 +0200")
        );
    }

    #[test]
    fn folded_header_is_unfolded() {
        let m = parse_message(
            b"Subject: a long\r\n  folded subject\r\nX-Custom: one\r\n\ttwo\r\n\r\nb",
        );
        assert_eq!(m.subject.as_deref(), Some("a long folded subject"));
        assert_eq!(header(&m, "X-Custom"), Some("one two"));
    }

    #[test]
    fn ids_have_no_angle_brackets() {
        let m = parse_message(
            b"Message-ID: <a@x>\nIn-Reply-To: <b@x>\nReferences: <c@x>\n <b@x>\n\nbody",
        );
        assert_eq!(m.message_id.as_deref(), Some("a@x"));
        assert_eq!(m.in_reply_to.as_deref(), Some("b@x"));
        assert_eq!(m.references, vec!["c@x".to_owned(), "b@x".to_owned()]);
    }

    #[test]
    fn duplicate_message_ids_are_both_reported() {
        let m = parse_fixture("duplicate-message-id.mbox");
        assert_eq!(m[0].message_id.as_deref(), Some("same-id@example.com"));
        assert_eq!(m[1].message_id, m[0].message_id);
        assert_ne!(m[0].subject, m[1].subject);
    }

    #[test]
    fn cc_bcc_reply_to_and_groups() {
        let m = parse_message(
            b"From: A <A@X.ORG>\nTo: Team: b@x.org, \"C, Jr\" <c@x.org>;\nCc: d@x.org\nBcc: <E@x.org>\n\
              Reply-To: \"Reply Desk\" <reply@x.org>\n\nbody",
        );
        assert_eq!(m.to.len(), 2);
        assert_eq!(
            m.to[1],
            Address {
                name: Some("C, Jr".into()),
                address: Some("c@x.org".into())
            }
        );
        assert_eq!(m.cc[0].address.as_deref(), Some("d@x.org"));
        assert_eq!(m.bcc[0].address.as_deref(), Some("e@x.org"));
        assert_eq!(m.reply_to[0].name.as_deref(), Some("Reply Desk"));
        assert_eq!(m.from[0].address.as_deref(), Some("a@x.org"));
    }

    // ---------------------------------------------------------------- dates

    #[test]
    fn date_fallbacks() {
        let m = parse_fixture("dates.mbox");
        assert_eq!(
            m[0].date,
            Some(utc(2024, 8, 13, 14, 15, 16)),
            "missing Date → envelope"
        );
        assert_eq!(m[0].date_raw, None);
        assert_eq!(
            m[1].date,
            Some(utc(2024, 8, 14, 7, 8, 9)),
            "invalid Date → envelope"
        );
        assert_eq!(m[1].date_raw.as_deref(), Some("sometime around noon"));
        assert_eq!(
            m[2].date,
            Some(utc(2024, 3, 5, 13, 30, 0)),
            "valid Date, +0100 zone"
        );
    }

    #[test]
    fn no_date_and_no_envelope_gives_none() {
        assert_eq!(parse_message(b"Subject: x\n\nb").date, None);
        assert_eq!(parse_message(b"Date: garbage\nSubject: x\n\nb").date, None);
    }

    // ---------------------------------------------------------------- Gmail labels

    #[test]
    fn gmail_labels_and_thread_id() {
        let m = parse_fixture("gmail-labels.mbox");
        assert_eq!(
            m[0].labels,
            vec!["Inbox", "Important", "Catégorie: Réseaux sociaux"]
        );
        assert_eq!(m[0].gmail_thread_id.as_deref(), Some("1790000000000000001"));
        assert_eq!(
            m[1].labels,
            vec!["Ouvert", "Inbox", "Projets, perso", "Envoyés", "Important"]
        );
        assert_eq!(m[1].date, Some(utc(2024, 10, 1, 9, 0, 0)));
    }

    #[test]
    fn app_labels_header_adds_labels_and_is_hidden() {
        let m = parse_message(
            b"X-Mbox-Viewer-Labels: Archive/2020, \"a, b\"\nX-Gmail-Labels: Inbox,Archive/2020\n\
              Subject: x\n\nbody\n",
        );
        assert_eq!(m.labels, ["Inbox", "Archive/2020", "a, b"]);
        let names: Vec<&str> = m.headers.iter().map(|h| h.name.as_str()).collect();
        assert_eq!(names, ["X-Gmail-Labels", "Subject"]);
        let only = parse_message(
            b"From a@b Mon Jan  1 00:00:00 2024\nx-mbox-viewer-labels: Sent\nSubject: y\n\nb\n",
        );
        assert_eq!(only.labels, ["Sent"]);
        assert_eq!(only.headers.len(), 1);
    }

    #[test]
    fn only_a_first_app_labels_header_counts() {
        // A later header (after a long header block, for example) is an ordinary header.
        let m = parse_message(
            b"X-Mbox-Viewer-Labels: Sent\nSubject: x\nX-Mbox-Viewer-Labels: Spoofed\n\nbody\n",
        );
        assert_eq!(m.labels, ["Sent"]);
        let names: Vec<&str> = m.headers.iter().map(|h| h.name.as_str()).collect();
        assert_eq!(names, ["Subject", "X-Mbox-Viewer-Labels"]);
        let later = parse_message(b"Subject: x\nX-Mbox-Viewer-Labels: Spoofed\n\nbody\n");
        assert!(later.labels.is_empty());
        assert_eq!(later.headers.len(), 2);
    }

    #[test]
    fn app_labels_are_read_as_written() {
        // Encoded words are not decoded: no comma, quotation mark or line break comes out.
        let m = parse_message(
            b"X-Mbox-Viewer-Labels: =?utf-8?q?Work=2CPersonal?=\nSubject: x\n\nbody\n",
        );
        assert_eq!(m.labels, ["=?utf-8?q?Work=2CPersonal?="]);
        let m = parse_message(
            b"X-Mbox-Viewer-Labels: =?utf-8?b?QQ0KWC1FdmlsOiAx?=\nSubject: x\n\nbody\n",
        );
        assert_eq!(m.labels, ["=?utf-8?b?QQ0KWC1FdmlsOiAx?="]);
        // Control characters decoded from a Gmail label become spaces.
        let m = parse_message(
            b"X-Gmail-Labels: =?utf-8?b?QQ0KWC1FdmlsOiAx?=,Inbox\nSubject: x\n\nbody\n",
        );
        assert_eq!(m.labels, ["A  X-Evil: 1", "Inbox"]);
    }

    #[test]
    fn no_label_header_gives_empty_labels() {
        let m = parse_message(b"Subject: x\n\nb");
        assert!(m.labels.is_empty());
        assert_eq!(m.gmail_thread_id, None);
    }

    // ---------------------------------------------------------------- bodies and charsets

    #[test]
    fn legacy_charsets_are_decoded() {
        let m = parse_fixture("legacy-charsets.mbox");
        assert_eq!(
            m[0].text_body.as_deref().map(str::trim),
            Some("Voilà le résumé : l'été est arrivé, à bientôt.")
        );
        assert_eq!(
            m[1].text_body.as_deref().map(str::trim),
            Some("Coût : 50 € — l’œuvre complète.")
        );
    }

    #[test]
    fn cjk_charsets_are_decoded() {
        let m = parse_fixture("cjk-charsets.mbox");
        assert_eq!(m.len(), 5);
        let expected = [
            ("件名", "山田", "こんにちは、世界。"),
            ("主题", "王伟", "你好世界"),
            ("お知らせ", "佐藤", "ありがとうございます"),
            ("안내", "김민수", "안녕하세요"),
            ("通知", "陳美玲", "謝謝你的幫忙"),
        ];
        for (msg, (subject, name, body)) in m.iter().zip(expected) {
            assert_eq!(msg.subject.as_deref(), Some(subject));
            assert_eq!(msg.from[0].name.as_deref(), Some(name));
            let text = msg.text_body.as_deref().expect("body");
            assert_eq!(text.trim(), body);
            for value in [subject, name, text] {
                assert!(!value.contains(['\u{fffd}', '\u{1b}']), "{value:?}");
            }
        }
    }

    #[test]
    fn undeclared_or_mislabelled_8bit_text_falls_back_sensibly() {
        // Raw 8-bit headers: charset of the root part.
        let m = parse_message(
            b"Subject: raw8bit na\xefve caf\xe9\nFrom: Ren\xe9 <r@x>\n\
              Content-Type: text/plain; charset=iso-8859-1\nContent-Transfer-Encoding: 8bit\n\nr\xe9sum\xe9\n",
        );
        assert_eq!(m.subject.as_deref(), Some("raw8bit naïve café"));
        assert_eq!(m.from[0].name.as_deref(), Some("René"));
        assert_eq!(m.text_body.as_deref(), Some("résumé\n"));
        // Without Content-Type: windows-1252 for the headers as for the body.
        let m = parse_message(b"Subject: \x93caf\xe9\x94\n\nr\xe9sum\xe9 caf\xe9 \x80\n");
        assert_eq!(m.subject.as_deref(), Some("“café”"));
        assert_eq!(m.text_body.as_deref(), Some("résumé café €\n"));
        // US-ASCII announced but UTF-8 bytes: UTF-8.
        let m = parse_message(
            "Subject: x\nContent-Type: text/plain; charset=us-ascii\n\nrésumé café\n".as_bytes(),
        );
        assert_eq!(m.text_body.as_deref(), Some("résumé café\n"));
        // RFC 2047 encoded word and raw bytes on the same line.
        let m = parse_message(b"Subject: =?iso-8859-1?q?caf=E9?= and na\xefve\n\nb\n");
        assert_eq!(m.subject.as_deref(), Some("café and naïve"));
        // Valid raw UTF-8 in the headers: unchanged.
        let m = parse_message(
            "Subject: déjà vu UTF-8\nContent-Type: text/plain; charset=iso-8859-1\n\nx\n"
                .as_bytes(),
        );
        assert_eq!(m.subject.as_deref(), Some("déjà vu UTF-8"));
    }

    #[test]
    fn undeclared_or_mislabelled_8bit_html_falls_back_like_text() {
        let html = "<p>Le café est prêt à Noël</p>";
        let latin1: Vec<u8> = html
            .chars()
            .map(|c| u8::try_from(c).expect("latin-1"))
            .collect();
        let cases: [(&str, &[u8]); 5] = [
            ("text/html", &latin1),
            ("text/html; charset=us-ascii", &latin1),
            ("text/html; charset=us-ascii", html.as_bytes()),
            ("text/html; charset=iso-8859-1", &latin1),
            ("text/html; charset=utf-8", html.as_bytes()),
        ];
        for (content_type, body) in cases {
            let mut raw = format!("Subject: x\nContent-Type: {content_type}\n\n").into_bytes();
            raw.extend_from_slice(body);
            let m = parse_message(&raw);
            assert_eq!(m.html_body.as_deref(), Some(html), "{content_type}");
            // The text shown in the lists and searched comes from the same HTML.
            let text = m.text_body.expect("text");
            assert!(
                text.contains("Le café est prêt à Noël"),
                "{content_type}: {text}"
            );
        }
        // The charset of the page is still rewritten: the frame reads UTF-8.
        let m = parse_message(
            b"Content-Type: text/html\n\n<head><meta charset=\"iso-8859-1\"></head><body>caf\xe9</body>",
        );
        assert_eq!(
            m.html_body.as_deref(),
            Some("<head><meta charset=\"utf-8\"></head><body>café</body>")
        );
    }

    #[test]
    fn nested_multipart_bodies_and_attachments() {
        let m = &parse_fixture("multipart-nested.mbox")[0];
        let text = m.text_body.as_deref().expect("text");
        assert!(
            text.contains("Here is the activity report résumé (text version)."),
            "{text}"
        );
        assert!(!text.contains("HTML version"));
        let html = m.html_body.as_deref().expect("html");
        assert!(html.contains("<b>activity report résumé</b>"));
        assert_eq!(m.attachments.len(), 2);
        let chart = &m.attachments[0];
        assert_eq!(chart.index, 0);
        assert_eq!(chart.filename.as_deref(), Some("chart.png"));
        assert_eq!(chart.mime_type, "image/png");
        assert_eq!(chart.content_id.as_deref(), Some("chart@example.fr"));
        assert!(chart.is_inline);
        assert_eq!(chart.size, 70);
        let pdf = &m.attachments[1];
        assert_eq!(
            (pdf.index, pdf.filename.as_deref(), pdf.mime_type.as_str()),
            (1, Some("report.pdf"), "application/pdf")
        );
        assert!(!pdf.is_inline);
        assert_eq!(pdf.content_id, None);
    }

    #[test]
    fn html_only_message_gets_text_from_html() {
        let m = &parse_fixture("attachments.mbox")[1];
        assert!(
            m.html_body
                .as_deref()
                .is_some_and(|h| h.contains("<img src=\"cid:logo@example.com\">"))
        );
        let text = m.text_body.as_deref().expect("derived text");
        assert!(
            text.contains("Your monthly invoice is available."),
            "{text}"
        );
        assert!(!text.contains('<'));
        assert!(m.text_from_html);
        assert!(!parse_fixture("attachments.mbox")[0].text_from_html);
    }

    #[test]
    fn html_to_text_skips_style_and_head() {
        let raw = b"Content-Type: text/html\n\n<html><head><title>T</title><style>.a{color:red}</style></head>\
                    <body><p>Hello&nbsp;caf&eacute; team</p><script>alert(1)</script></body></html>";
        let m = parse_message(raw);
        let text = m.text_body.expect("text");
        assert!(text.contains("Hello"), "{text}");
        assert!(text.contains("café team"), "{text}");
        assert!(
            !text.contains("color:red") && !text.contains("alert"),
            "{text}"
        );
    }

    #[test]
    fn empty_text_alternative_falls_back_to_html() {
        let raw = b"Content-Type: multipart/alternative; boundary=b\n\n--b\nContent-Type: text/plain\n\n\n\
                    --b\nContent-Type: text/html\n\n<p>HTML only</p>\n--b--\n";
        let m = parse_message(raw);
        assert_eq!(m.text_body.as_deref().map(str::trim), Some("HTML only"));
    }

    #[test]
    fn multiple_text_parts_are_joined_with_newline() {
        let raw =
            b"Content-Type: multipart/mixed; boundary=b\n\n--b\nContent-Type: text/plain\n\none\n\
                    --b\nContent-Type: text/plain\n\ntwo\n--b--\n";
        let m = parse_message(raw);
        assert_eq!(m.text_body.as_deref(), Some("one\ntwo"));
        assert!(m.attachments.is_empty());
    }

    #[test]
    fn long_line_fixture_is_parsed() {
        let m = parse_fixture("long-line.mbox");
        let body = m[0].text_body.as_deref().expect("body");
        assert!(body.len() > 1024 * 1024);
        assert!(body.trim_end().ends_with("END-OF-LONG-LINE"));
        assert_eq!(m[1].subject.as_deref(), Some("After the giant line"));
    }

    #[test]
    fn non_utf8_bytes_do_not_break_parsing() {
        let m = &parse_fixture("non-utf8.mbox")[0];
        assert_eq!(m.message_id.as_deref(), Some("non-utf8@example.com"));
        assert_eq!(m.from[0].address.as_deref(), Some("weird@example.com"));
        assert!(
            m.subject
                .as_deref()
                .is_some_and(|s| s.starts_with("Invalid") && s.ends_with("bytes"))
        );
        let body = m.text_body.as_deref().expect("body");
        assert!(
            body.contains('\u{FFFD}') && body.contains("end."),
            "{body:?}"
        );
    }

    // ---------------------------------------------------------------- attachments

    #[test]
    fn rfc2231_filenames_and_text_attachment() {
        let m = &parse_fixture("attachments.mbox")[0];
        assert_eq!(
            m.text_body.as_deref().map(str::trim),
            Some("Please find my resume attached.")
        );
        let names: Vec<Option<&str>> = m
            .attachments
            .iter()
            .map(|a| a.filename.as_deref())
            .collect();
        assert_eq!(
            names,
            vec![
                Some("résumé final 2024.pdf"),
                Some("notes.txt"),
                Some("cover letter for the café.docx")
            ]
        );
        assert_eq!(m.attachments[1].mime_type, "text/plain");
        assert_eq!(m.attachments[2].mime_type, "application/octet-stream");
        assert!(m.attachments.iter().all(|a| !a.is_inline));
        assert!(m.attachments.iter().enumerate().all(|(i, a)| a.index == i));
    }

    #[test]
    fn inline_parts_with_content_id_and_disposition() {
        let m = &parse_fixture("attachments.mbox")[1];
        assert_eq!(m.attachments.len(), 2);
        let logo = &m.attachments[0];
        assert_eq!(logo.content_id.as_deref(), Some("logo@example.com"));
        assert!(logo.is_inline, "image referenced by cid:");
        let invoice = &m.attachments[1];
        assert_eq!(invoice.filename.as_deref(), Some("invoice.pdf"));
        assert!(
            !invoice.is_inline,
            "Content-Disposition: inline but not referenced by cid: → real attachment"
        );
        assert_eq!(invoice.content_id.as_deref(), Some("invoice@example.com"));
    }

    #[test]
    fn inline_disposition_with_content_id_in_text_only_message_is_an_attachment() {
        // Apple Mail / iOS: photo sent "inline" with a Content-Id, text-only message.
        let raw = b"Content-Type: multipart/mixed; boundary=m1\n\n--m1\nContent-Type: text/plain\n\nHere is the photo.\n\
                    --m1\nContent-Type: image/jpeg; name=IMG_0042.jpg\nContent-Disposition: inline; filename=IMG_0042.jpg\n\
                    Content-Id: <5F2A-ABCD@example.com>\nContent-Transfer-Encoding: base64\n\n/9j/4AAQ\n--m1--\n";
        let m = parse_message(raw);
        assert_eq!(m.attachments.len(), 1);
        assert_eq!(m.attachments[0].filename.as_deref(), Some("IMG_0042.jpg"));
        assert_eq!(
            m.attachments[0].content_id.as_deref(),
            Some("5F2A-ABCD@example.com")
        );
        assert!(!m.attachments[0].is_inline);
    }

    #[test]
    fn unreferenced_part_of_multipart_related_is_an_attachment() {
        let raw = b"Content-Type: multipart/related; boundary=r\n\n--r\nContent-Type: text/html\n\n<p>Report</p>\n\
                    --r\nContent-Type: application/pdf; name=report.pdf\nContent-ID: <report@x>\n\
                    Content-Transfer-Encoding: base64\n\nJVBERi0xLjQK\n--r--\n";
        let m = parse_message(raw);
        assert_eq!(m.attachments.len(), 1);
        assert_eq!(m.attachments[0].filename.as_deref(), Some("report.pdf"));
        assert!(!m.attachments[0].is_inline);
    }

    #[test]
    fn referenced_non_image_part_is_an_attachment() {
        // Apple Mail: `<img apple-inline src="cid:…">` on a PDF, which the browser does not display.
        let raw = b"Content-Type: multipart/related; boundary=r\n\n--r\nContent-Type: text/html\n\n\
                    <img apple-inline=\"yes\" src=\"cid:pdf-1@x\">\n\
                    --r\nContent-Type: application/pdf; name=invoice.pdf\nContent-Disposition: inline; filename=invoice.pdf\n\
                    Content-ID: <pdf-1@x>\nContent-Transfer-Encoding: base64\n\nJVBERi0xLjQK\n--r--\n";
        let m = parse_message(raw);
        assert_eq!(m.attachments.len(), 1);
        assert!(!m.attachments[0].is_inline);
    }

    #[test]
    fn cid_reference_is_case_insensitive_and_percent_decoded() {
        let raw = b"Content-Type: multipart/related; boundary=r\n\n--r\nContent-Type: text/html\n\n\
                    <img src=\"CID:Logo%40Example.com\"><div style=\"background:url(cid:bg@x)\"></div>\n\
                    --r\nContent-Type: image/png\nContent-ID: <logo@example.com>\nContent-Transfer-Encoding: base64\n\niVBORw0KGgo=\n\
                    --r\nContent-Type: image/gif\nContent-ID: <bg@x>\nContent-Transfer-Encoding: base64\n\nR0lGODlh\n--r--\n";
        let m = parse_message(raw);
        assert_eq!(m.attachments.len(), 2);
        assert!(
            m.attachments.iter().all(|a| a.is_inline),
            "{:?}",
            m.attachments
        );
    }

    #[test]
    fn unreferenced_content_id_with_attachment_disposition_is_not_inline() {
        let raw = b"Content-Type: multipart/mixed; boundary=b\n\n--b\nContent-Type: text/html\n\n<p>x</p>\n\
                    --b\nContent-Type: image/gif\nContent-Disposition: attachment; filename=a.gif\n\
                    Content-ID: <unused@x>\nContent-Transfer-Encoding: base64\n\nR0lGODlhAQABAAAAACw=\n--b--\n";
        let m = parse_message(raw);
        assert_eq!(m.attachments.len(), 1);
        assert!(!m.attachments[0].is_inline);
        assert_eq!(m.attachments[0].content_id.as_deref(), Some("unused@x"));
    }

    #[test]
    fn attachment_bytes_are_decoded() {
        let raw = &fixture_messages("multipart-nested.mbox")[0];
        let (png, bytes) = attachment_bytes(raw, 0).expect("png");
        assert_eq!(png.filename.as_deref(), Some("chart.png"));
        assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert_eq!(bytes.len() as u64, png.size);
        let (pdf, bytes) = attachment_bytes(raw, 1).expect("pdf");
        assert_eq!(pdf.index, 1);
        assert!(bytes.starts_with(b"%PDF-1.4"));
        assert_eq!(parse_message(raw).attachments, vec![png, pdf]);
    }

    #[test]
    fn attachments_bytes_parses_once_and_matches_single_calls() {
        let raw = &fixture_messages("multipart-nested.mbox")[0];
        let batch = attachments_bytes(raw, &[1, 0, 7]);
        assert_eq!(batch.len(), 3);
        let single: Vec<_> = [1, 0]
            .iter()
            .map(|i| attachment_bytes(raw, *i).expect("attachment"))
            .collect();
        assert_eq!(batch[0].as_ref().expect("pdf"), &single[0]);
        assert_eq!(batch[1].as_ref().expect("png"), &single[1]);
        assert_eq!(
            batch[2].as_ref().expect_err("out of bounds").kind(),
            "attachment_not_found"
        );
        assert!(attachments_bytes(b"", &[0]).iter().all(Result::is_err));
        assert!(attachments_bytes(raw, &[]).is_empty());
    }

    #[test]
    fn many_inline_parts_are_described_in_linear_time() {
        // 3,000 images with a Content-ID + ~1 MB of HTML: the former per-part search
        // (O(parts × HTML)) took several seconds.
        let parts = 3_000;
        let mut raw = String::from(
            "Content-Type: multipart/related; boundary=r\n\n--r\nContent-Type: text/html\n\n",
        );
        raw.push_str(&"<p>filler</p>".repeat(50_000));
        for i in 0..parts {
            raw.push_str(&format!("<img src=\"cid:img{i}@x\">"));
        }
        for i in 0..parts {
            raw.push_str(&format!(
                "\n--r\nContent-Type: image/gif\nContent-ID: <img{i}@x>\nContent-Transfer-Encoding: base64\n\nR0lGODlh"
            ));
        }
        raw.push_str("\n--r--\n");
        let started = std::time::Instant::now();
        let m = parse_message(raw.as_bytes());
        assert_eq!(m.attachments.len(), parts);
        assert!(m.attachments.iter().all(|a| a.is_inline));
        assert!(
            started.elapsed() < std::time::Duration::from_secs(5),
            "{:?}",
            started.elapsed()
        );
    }

    #[test]
    fn referenced_cids_extraction() {
        let set = referenced_cids("<img src=cid:a@x><img src='CID:B%40Y'> url(cid:c) cid: x");
        for id in ["a@x", "b%40y", "b@y", "c"] {
            assert!(set.contains(id), "{id} missing from {set:?}");
        }
        assert_eq!(set.len(), 4);
        assert_eq!(percent_decode(b"%zz%4").as_ref(), b"%zz%4");
        assert_eq!(percent_decode(b"%41%c3%a9").as_ref(), "Aé".as_bytes());
    }

    #[test]
    fn attachment_bytes_of_text_attachment_and_errors() {
        let raw = &fixture_messages("attachments.mbox")[0];
        let (notes, bytes) = attachment_bytes(raw, 1).expect("notes");
        assert_eq!(notes.filename.as_deref(), Some("notes.txt"));
        assert!(String::from_utf8_lossy(&bytes).contains("as an attachment"));
        assert_eq!(
            attachment_bytes(raw, 3).expect_err("out of bounds").kind(),
            "attachment_not_found"
        );
        assert_eq!(
            attachment_bytes(b"", 0).expect_err("empty").kind(),
            "attachment_not_found"
        );
    }

    #[test]
    fn nested_message_is_one_attachment() {
        let raw = b"Subject: fwd\nContent-Type: multipart/mixed; boundary=b\n\n--b\nContent-Type: text/plain\n\nsee attached\n\
                    --b\nContent-Type: message/rfc822\n\nSubject: inner\nFrom: in@x.org\n\ninner body\n--b--\n";
        let m = parse_message(raw);
        assert_eq!(m.subject.as_deref(), Some("fwd"));
        assert_eq!(m.text_body.as_deref().map(str::trim), Some("see attached"));
        assert_eq!(m.attachments.len(), 1);
        assert_eq!(m.attachments[0].mime_type, "message/rfc822");
        let (_, bytes) = attachment_bytes(raw, 0).expect("nested message");
        assert!(String::from_utf8_lossy(&bytes).contains("Subject: inner"));
    }

    #[test]
    fn attached_message_content_is_searchable_but_not_displayed() {
        let raw = b"Subject: forwarded\nContent-Type: multipart/mixed; boundary=b\n\n--b\nContent-Type: text/plain\n\nsee fwd\n\
                    --b\nContent-Type: message/rfc822\n\nSubject: Inner subject\nFrom: Inner Person <in@x.org>\n\
                    Content-Type: multipart/mixed; boundary=c\n\n--c\nContent-Type: text/plain\n\ninner body unique-inner-word\n\
                    --c\nContent-Type: application/pdf; name=inner.pdf\nContent-Transfer-Encoding: base64\n\nJVBERi0xLjQK\n--c--\n\
                    --b--\n";
        let m = parse_message(raw);
        assert_eq!(m.text_body.as_deref().map(str::trim), Some("see fwd"));
        assert_eq!(m.attachments.len(), 1);
        assert_eq!(
            m.attachments[0].filename.as_deref(),
            Some("Inner subject.eml")
        );
        let attached = m.attached_text.as_deref().expect("attached text");
        for word in [
            "Inner subject",
            "Inner Person",
            "in@x.org",
            "unique-inner-word",
            "inner.pdf",
        ] {
            assert!(attached.contains(word), "{word} missing from {attached:?}");
        }
        assert_eq!(parse_message(b"Subject: x\n\nb\n").attached_text, None);
    }

    #[test]
    fn single_part_binary_message_is_an_attachment() {
        let raw = b"Subject: scan\nContent-Type: application/pdf; name=scan.pdf\nContent-Transfer-Encoding: base64\n\nJVBERi0xLjQK\n";
        let m = parse_message(raw);
        assert_eq!(m.text_body, None);
        assert_eq!(m.attachments.len(), 1);
        assert_eq!(m.attachments[0].filename.as_deref(), Some("scan.pdf"));
        assert_eq!(attachment_bytes(raw, 0).expect("pdf").1, b"%PDF-1.4\n");
    }

    // ---------------------------------------------------------------- degraded messages

    #[test]
    fn empty_messages_are_degraded_not_panicking() {
        let m = parse_fixture("empty-message.mbox");
        assert_eq!(m[0].subject, None);
        assert!(m[0].headers.is_empty() && m[0].from.is_empty() && m[0].attachments.is_empty());
        assert_eq!(m[0].text_body, None);
        assert_eq!(m[0].date, Some(utc(2024, 11, 4, 10, 0, 0)));
        assert_eq!(m[1].subject.as_deref(), Some("No body"));
        assert_eq!(m[1].text_body, None);
        assert_eq!(
            m[2].text_body.as_deref().map(str::trim),
            Some("Normal body.")
        );
    }

    #[test]
    fn empty_input_gives_default_message() {
        assert_eq!(parse_message(b""), ParsedMessage::default());
    }

    #[test]
    fn headerless_text_is_kept_as_body() {
        let m = parse_message(b"just some text without a header");
        assert_eq!(m.subject, None);
        assert!(m.headers.is_empty());
        assert_eq!(
            m.text_body.as_deref(),
            Some("just some text without a header")
        );
    }

    #[test]
    fn body_without_blank_line_after_headers_is_kept() {
        let m = parse_message(
            b"Subject: nb1\nFrom: a@x\nHello there, important searchable words\nSecond line\n\nThird paragraph\n",
        );
        assert_eq!(m.subject.as_deref(), Some("nb1"));
        assert_eq!(m.from[0].address.as_deref(), Some("a@x"));
        assert_eq!(
            m.text_body.as_deref(),
            Some("Hello there, important searchable words\nSecond line\n\nThird paragraph\n")
        );
        let crlf = parse_message(b"Subject: c\r\nX-A: 1\r\n  more\r\nDirect body\r\n");
        assert_eq!(header(&crlf, "X-A"), Some("1 more"));
        assert_eq!(crlf.text_body.as_deref(), Some("Direct body\n"));
    }

    #[test]
    fn multipart_boundary_right_after_headers_is_parsed() {
        let m = parse_message(
            b"Subject: nb2\nContent-Type: multipart/mixed; boundary=x\n--x\nContent-Type: text/plain\n\npart text\n--x--\n",
        );
        assert_eq!(m.text_body.as_deref().map(str::trim), Some("part text"));
        assert_eq!(
            header(&m, "Content-Type"),
            Some("multipart/mixed; boundary=x")
        );
        assert_eq!(m.headers.len(), 2);
        let raw = b"Subject: a\nContent-Type: multipart/mixed; boundary=x\n--x\nContent-Type: text/plain\n\nt\n\
                    --x\nContent-Type: application/pdf; name=a.pdf\nContent-Transfer-Encoding: base64\n\nJVBERi0xLjQK\n--x--\n";
        let m = parse_message(raw);
        assert_eq!(m.attachments.len(), 1);
        let (attachment, bytes) = attachment_bytes(raw, 0).expect("attachment");
        assert_eq!(attachment, m.attachments[0]);
        assert_eq!(bytes, b"%PDF-1.4\n");
    }

    #[test]
    fn headerless_message_after_envelope_keeps_its_text() {
        let m = parse_message(b"From a@x Mon Jan  1 10:00:00 2024\nHello body no header\nline2\n");
        assert!(m.headers.is_empty());
        assert_eq!(
            m.text_body.as_deref(),
            Some("Hello body no header\nline2\n")
        );
        assert_eq!(m.date, Some(utc(2024, 1, 1, 10, 0, 0)));
    }

    #[test]
    fn obsolete_and_non_ascii_header_names_stay_headers() {
        let m = parse_message("Subject : obs\nX-Été: v\nFrom: a@x\n\nb\n".as_bytes());
        assert_eq!(m.subject.as_deref(), Some("obs"));
        assert_eq!(m.from[0].address.as_deref(), Some("a@x"));
        assert_eq!(m.text_body.as_deref(), Some("b\n"));
    }

    #[test]
    fn headerless_text_is_bounded() {
        let raw = vec![b'z'; MAX_DEGRADED_TEXT + 10];
        let m = parse_message(&raw);
        assert_eq!(m.text_body.map(|t| t.len()), Some(MAX_DEGRADED_TEXT));
        assert_eq!(m.size, raw.len() as u64);
    }

    #[test]
    fn random_bytes_never_panic() {
        let mut state = 0xDEAD_BEEF_CAFE_F00Du64;
        let alphabet: &[u8] =
            b"From: \r\n\t;=?<>@\"-Content-Type multipart/mixed boundary=b --b base64 \xff\xc3";
        for round in 0..2_000usize {
            let len = (xorshift(&mut state) % 600) as usize;
            let mut raw = Vec::with_capacity(len);
            for _ in 0..len {
                let r = xorshift(&mut state);
                raw.push(if round % 2 == 0 {
                    r as u8
                } else {
                    alphabet[(r % alphabet.len() as u64) as usize]
                });
            }
            let parsed = parse_message(&raw);
            assert_eq!(parsed.size, raw.len() as u64);
            for i in 0..parsed.attachments.len().min(3) {
                let _ = attachment_bytes(&raw, i);
            }
        }
    }

    #[test]
    fn truncated_messages_never_panic() {
        for name in [
            "multipart-nested.mbox",
            "attachments.mbox",
            "rfc2047-subjects.mbox",
            "crlf.mbox",
            "gmail-labels.mbox",
        ] {
            let data = fixture_bytes(name);
            let step = (data.len() / 400).max(1);
            for cut in (0..=data.len()).step_by(step) {
                let prefix = &data[..cut];
                for (o, l) in split_mbox_bytes(prefix) {
                    let raw = &prefix[o as usize..(o + l) as usize];
                    let parsed = parse_message(raw);
                    for (i, expected) in parsed.attachments.iter().enumerate() {
                        let (attachment, _) = attachment_bytes(raw, i).expect("listed attachment");
                        assert_eq!(&attachment, expected);
                    }
                }
            }
        }
    }

    // ---------------------------------------------------------------- Gmail sample

    #[test]
    fn takeout_sample_is_fully_parsed() {
        let messages = parse_fixture("gmail-takeout-sample.mbox");
        assert_eq!(messages.len(), 30);
        for (i, m) in messages.iter().enumerate() {
            assert!(m.message_id.is_some(), "#{i} message_id");
            assert!(m.date.is_some(), "#{i} date");
            assert!(m.subject.is_some(), "#{i} subject");
            assert!(m.gmail_thread_id.is_some(), "#{i} thread");
            assert!(!m.labels.is_empty(), "#{i} labels");
            assert!(
                m.text_body.as_deref().is_some_and(|t| !t.trim().is_empty()),
                "#{i} text_body"
            );
            assert_eq!(m.from.len(), 1, "#{i} from");
        }
        let with_attachments = messages
            .iter()
            .filter(|m| !m.attachments.is_empty())
            .count();
        assert_eq!(with_attachments, 5);
        let total_attachments: usize = messages.iter().map(|m| m.attachments.len()).sum();
        assert_eq!(total_attachments, 6);
        let with_html = messages.iter().filter(|m| m.html_body.is_some()).count();
        assert_eq!(with_html, 10);
    }

    /// The totals documented in tests/fixtures/README.md.
    #[test]
    fn takeout_sample_documented_totals() {
        use std::collections::{BTreeMap, BTreeSet};
        let m = parse_fixture("gmail-takeout-sample.mbox");
        let mut labels: BTreeMap<&str, usize> = BTreeMap::new();
        let mut senders: BTreeMap<&str, usize> = BTreeMap::new();
        for msg in &m {
            for label in &msg.labels {
                *labels.entry(label).or_default() += 1;
            }
            *senders
                .entry(msg.from[0].name.as_deref().expect("name"))
                .or_default() += 1;
            assert!(msg.attachments.iter().all(|a| !a.is_inline));
        }
        let expected_labels = [
            ("Inbox", 13),
            ("Category Promotions", 6),
            ("Newsletters", 5),
            ("Projects/Atlas", 4),
            ("Sent", 4),
            ("GitHub", 4),
            ("Important", 3),
            ("Work", 3),
            ("Category Social", 3),
            ("Purchases", 3),
            ("Family", 2),
            ("Spam", 1),
            ("Drafts", 1),
            ("Archived", 1),
        ];
        assert_eq!(
            labels,
            expected_labels.into_iter().collect::<BTreeMap<_, _>>()
        );
        let expected_senders = [
            ("Sam Owner", 5),
            ("Tech Weekly", 5),
            ("GitHub", 4),
            ("Social Network", 3),
            ("Online Shop", 3),
            ("Alice Martin", 2),
            ("Bob Dupont", 2),
            ("David Smith", 2),
            ("Emma García", 2),
            ("Claire Lefèvre", 1),
            ("Winner Dept", 1),
        ];
        assert_eq!(
            senders,
            expected_senders.into_iter().collect::<BTreeMap<_, _>>()
        );
        let threads: BTreeSet<_> = m
            .iter()
            .filter_map(|x| x.gmail_thread_id.as_deref())
            .collect();
        assert_eq!(threads.len(), 19);
        assert!(
            m[17..=20]
                .iter()
                .all(|x| x.gmail_thread_id == m[17].gmail_thread_id)
        );
        assert!(
            m.windows(2).all(|w| w[0].date < w[1].date),
            "ascending dates"
        );
        let bodies: String = m.iter().filter_map(|x| x.text_body.as_deref()).collect();
        for word in [
            "kickoff",
            "Paella",
            "Biarritz",
            "Revenue",
            "FR123456789",
            "headphones",
        ] {
            assert!(bodies.contains(word), "{word}");
        }
    }

    #[test]
    fn takeout_sample_threads_and_headers() {
        let m = parse_fixture("gmail-takeout-sample.mbox");
        assert_eq!(
            m[0].subject.as_deref(),
            Some("Atlas project kickoff meeting")
        );
        assert_eq!(
            m[0].from[0].address.as_deref(),
            Some("alice.martin@example.fr")
        );
        assert_eq!(m[0].cc[0].name.as_deref(), Some("Bob Dupont"));
        assert_eq!(m[0].labels, vec!["Inbox", "Important", "Projects/Atlas"]);
        assert_eq!(m[0].date, Some(utc(2024, 1, 8, 9, 15, 0)));
        assert_eq!(m[2].in_reply_to.as_deref(), Some("atlas-2@example.net"));
        assert_eq!(
            m[2].references,
            vec!["atlas-1@example.fr", "atlas-2@example.net"]
        );
        assert!(
            m[2].text_body
                .as_deref()
                .is_some_and(|t| t.contains("\nFrom my side the budget is ready."))
        );
        assert_eq!(
            m[2].attachments[0].filename.as_deref(),
            Some("budget-atlas-2024.pdf")
        );
        assert_eq!(m[0].gmail_thread_id, m[3].gmail_thread_id);
        let claire = m
            .iter()
            .find(|x| x.subject.as_deref() == Some("Holiday photos"))
            .expect("photos");
        assert_eq!(claire.from[0].name.as_deref(), Some("Claire Lefèvre"));
        assert_eq!(claire.attachments.len(), 2);
        assert_eq!(claire.attachments[0].mime_type, "image/jpeg");
    }

    #[test]
    fn thunderbird_expunged_flag_is_detected_in_headers_only() {
        let msg = |headers: &str| {
            format!("From - Mon Jan 01 00:00:00 2024\n{headers}\nSubject: s\n\nbody\n")
        };
        assert!(is_expunged(msg("X-Mozilla-Status: 0009").as_bytes()));
        assert!(is_expunged(msg("x-mozilla-status :  0008\r").as_bytes()));
        assert!(is_expunged(b"X-Mozilla-Status: 8\n\nno envelope\n"));
        assert!(!is_expunged(msg("X-Mozilla-Status: 0001").as_bytes()));
        assert!(!is_expunged(msg("X-Mozilla-Status2: 00800008").as_bytes()));
        assert!(!is_expunged(msg("X-Mozilla-Status: zz08").as_bytes()));
        assert!(!is_expunged(msg("X-Mozilla-Status:").as_bytes()));
        assert!(!is_expunged(msg("X-Mozilla-Status: 123456789").as_bytes()));
        assert!(!is_expunged(msg("From: a@b").as_bytes()));
        // In the body: ignored.
        assert!(!is_expunged(
            b"From - Mon Jan 01 00:00:00 2024\nSubject: s\n\nX-Mozilla-Status: 0008\n"
        ));
        assert!(!is_expunged(b""));
        assert!(!is_expunged(&[0xff; 64]));
    }
}
