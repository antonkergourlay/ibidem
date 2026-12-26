//! Text extraction from attachments (v0.6), local and pure Rust: PDF, DOC, DOCX, XLSX, PPTX, ODT,
//! ODS, ODP, plain text, CSV, Markdown, HTML, EML and RTF.
//!
//! Contract ([`attachment_text`]):
//! - The format comes from the file name extension, then the MIME type, then the content
//!   (magic bytes) for generic types such as `application/octet-stream` ([`detect_format`]).
//! - At most [`MAX_INPUT_BYTES`] of the attachment are read. A larger PDF, Office or
//!   OpenDocument file is skipped (`None`); a larger text file is read on its first
//!   [`MAX_INPUT_BYTES`] (`truncated: true`).
//! - At most [`MAX_TEXT_BYTES`] of text are returned (cut on a character boundary,
//!   `truncated: true`).
//! - Deterministic: the work is bounded by sizes and counts (pages, zip entries, decompressed
//!   bytes, XML events, and for a PDF a decompression budget for the whole document). A
//!   wall-clock safety net ([`TIME_BUDGET`]) also stops the extraction of a pathological file;
//!   it is never reached by ordinary files.
//! - At most [`MAX_CONCURRENT_CONTAINER_EXTRACTIONS`] PDF, Office or OpenDocument files are read
//!   at once in the process, whatever the number of indexing threads, so that the transient
//!   memory of these readers does not grow with the number of cores.
//! - Text the reader of the document does not see (Word runs marked hidden, white or tiny
//!   text, OpenDocument text with `display: none`, PDF text in the invisible render mode) sets
//!   [`ExtractedText::hidden_text_suspected`]. Hidden Word and OpenDocument text is left out.
//! - Never panics: every parser runs under `catch_unwind`; a corrupt, encrypted or unreadable
//!   file gives `None`.
//! - The text keeps line breaks (`\n`) and tabs; other control characters, `\r` and the
//!   invisible format characters (bidi controls, zero-width characters, tag characters) are
//!   removed (`\r\n` and a lone `\r` become `\n`).

mod detect;
mod office;
mod pdf;
mod pdf_text;
mod rtf;
mod sink;
mod text;
mod word97;
mod xml;
mod zipped;

#[cfg(test)]
pub(crate) mod tests;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

pub use detect::detect_format;
pub(crate) use detect::{Candidate, candidate};

use self::sink::Sink;

/// Maximum number of bytes of an attachment read by the extraction (20 MiB).
pub const MAX_INPUT_BYTES: usize = 20 * 1024 * 1024;
/// Maximum number of bytes of extracted text per attachment (2 MiB).
pub const MAX_TEXT_BYTES: usize = 2 * 1024 * 1024;
/// Wall-clock safety net of one extraction (see the module documentation).
pub const TIME_BUDGET: Duration = Duration::from_secs(10);
/// Maximum number of PDF, Office and OpenDocument extractions running at once (see the module
/// documentation).
pub const MAX_CONCURRENT_CONTAINER_EXTRACTIONS: usize = 2;

/// Format of an attachment whose text can be extracted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttachmentFormat {
    Pdf,
    Doc,
    Docx,
    Xlsx,
    Pptx,
    Odt,
    Ods,
    Odp,
    Text,
    Csv,
    Markdown,
    Html,
    Eml,
    Rtf,
}

impl AttachmentFormat {
    /// Text formats can be read on a prefix; containers (PDF, zip) cannot.
    pub(crate) fn reads_prefix(self) -> bool {
        matches!(
            self,
            AttachmentFormat::Text
                | AttachmentFormat::Csv
                | AttachmentFormat::Markdown
                | AttachmentFormat::Html
                | AttachmentFormat::Rtf
        )
    }

    /// Stable lowercase name (`pdf`, `docx`…), the serde name.
    pub fn as_str(self) -> &'static str {
        match self {
            AttachmentFormat::Pdf => "pdf",
            AttachmentFormat::Doc => "doc",
            AttachmentFormat::Docx => "docx",
            AttachmentFormat::Xlsx => "xlsx",
            AttachmentFormat::Pptx => "pptx",
            AttachmentFormat::Odt => "odt",
            AttachmentFormat::Ods => "ods",
            AttachmentFormat::Odp => "odp",
            AttachmentFormat::Text => "text",
            AttachmentFormat::Csv => "csv",
            AttachmentFormat::Markdown => "markdown",
            AttachmentFormat::Html => "html",
            AttachmentFormat::Eml => "eml",
            AttachmentFormat::Rtf => "rtf",
        }
    }
}

/// Text extracted from an attachment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtractedText {
    /// Plain text (may be empty: a scanned PDF has no text layer).
    pub text: String,
    /// The input or the text was cut ([`MAX_INPUT_BYTES`], [`MAX_TEXT_BYTES`], a structural
    /// bound or the safety net).
    pub truncated: bool,
    pub format: AttachmentFormat,
    /// The file holds text its reader does not see (see the module documentation).
    #[serde(default)]
    pub hidden_text_suspected: bool,
    /// Invisible format characters were removed from the text.
    #[serde(default)]
    pub invisible_chars_removed: bool,
}

/// Error of a format reader: the container cannot be read at all. Bounds reached are not
/// errors (the sink is marked truncated).
#[derive(Debug)]
pub(crate) struct ReadError(pub String);

impl<E: std::fmt::Display> From<E> for ReadError {
    fn from(e: E) -> Self {
        ReadError(e.to_string())
    }
}

type ReadResult = std::result::Result<(), ReadError>;

/// Text of an attachment (decoded bytes, MIME type, file name), or `None` if the format is not
/// supported or the file cannot be read. See the module documentation.
pub fn attachment_text(bytes: &[u8], mime: &str, filename: Option<&str>) -> Option<ExtractedText> {
    let format = detect_format(bytes, mime, filename)?;
    extract_as(format, bytes)
}

/// Text of `bytes` read as `format` (no detection).
pub(crate) fn extract_as(format: AttachmentFormat, bytes: &[u8]) -> Option<ExtractedText> {
    extract_within(format, bytes, TIME_BUDGET).0
}

/// Running container extractions, see [`MAX_CONCURRENT_CONTAINER_EXTRACTIONS`].
static RUNNING: Mutex<usize> = Mutex::new(0);
static RUNNING_CHANGED: Condvar = Condvar::new();

/// Slot of a container extraction, released on drop.
struct Permit;

impl Permit {
    fn acquire() -> Permit {
        let mut running = RUNNING.lock().unwrap_or_else(PoisonError::into_inner);
        while *running >= MAX_CONCURRENT_CONTAINER_EXTRACTIONS {
            running = RUNNING_CHANGED
                .wait(running)
                .unwrap_or_else(PoisonError::into_inner);
        }
        *running += 1;
        Permit
    }
}

impl Drop for Permit {
    fn drop(&mut self) {
        let mut running = RUNNING.lock().unwrap_or_else(PoisonError::into_inner);
        *running = running.saturating_sub(1);
        RUNNING_CHANGED.notify_one();
    }
}

/// [`extract_as`] with a time budget of at most `budget` (capped by [`TIME_BUDGET`]), counted
/// from the start of the reading (not while waiting for a container slot). Also returns the
/// time spent reading.
pub(crate) fn extract_within(
    format: AttachmentFormat,
    bytes: &[u8],
    budget: Duration,
) -> (Option<ExtractedText>, Duration) {
    let _permit = (!format.reads_prefix()).then(Permit::acquire);
    let started = Instant::now();
    let out = extract_now(format, bytes, started + budget.min(TIME_BUDGET));
    (out, started.elapsed())
}

fn extract_now(format: AttachmentFormat, bytes: &[u8], deadline: Instant) -> Option<ExtractedText> {
    let mut input_truncated = false;
    let input = if bytes.len() > MAX_INPUT_BYTES {
        if !format.reads_prefix() {
            log::debug!(
                "{} attachment of {} bytes not extracted (limit {MAX_INPUT_BYTES})",
                format.as_str(),
                bytes.len()
            );
            return None;
        }
        input_truncated = true;
        bytes.get(..MAX_INPUT_BYTES).unwrap_or(bytes)
    } else {
        bytes
    };
    let mut sink = Sink::new(MAX_TEXT_BYTES, deadline);
    let outcome = catch_unwind(AssertUnwindSafe(|| read(format, input, &mut sink)));
    match outcome {
        Ok(Ok(())) => {}
        Ok(Err(ReadError(e))) => {
            log::debug!("unreadable {} attachment: {e}", format.as_str());
            return None;
        }
        Err(_) => {
            log::warn!(
                "{} attachment reader panicked: attachment skipped",
                format.as_str()
            );
            return None;
        }
    }
    let hidden_text_suspected = sink.hidden();
    let invisible_chars_removed = sink.invisible_removed();
    let (text, truncated) = sink.finish();
    Some(ExtractedText {
        text,
        truncated: truncated || input_truncated,
        format,
        hidden_text_suspected,
        invisible_chars_removed,
    })
}

fn read(format: AttachmentFormat, bytes: &[u8], sink: &mut Sink) -> ReadResult {
    match format {
        AttachmentFormat::Pdf => pdf::read(bytes, sink),
        AttachmentFormat::Doc => word97::read(bytes, sink),
        AttachmentFormat::Docx => office::docx(bytes, sink),
        AttachmentFormat::Xlsx => office::xlsx(bytes, sink),
        AttachmentFormat::Pptx => office::pptx(bytes, sink),
        AttachmentFormat::Odt | AttachmentFormat::Ods | AttachmentFormat::Odp => {
            office::opendocument(bytes, sink)
        }
        AttachmentFormat::Text | AttachmentFormat::Csv | AttachmentFormat::Markdown => {
            text::plain(bytes, sink);
            Ok(())
        }
        AttachmentFormat::Html => {
            text::html(bytes, sink);
            Ok(())
        }
        AttachmentFormat::Eml => {
            text::eml(bytes, sink);
            Ok(())
        }
        AttachmentFormat::Rtf => {
            rtf::read(bytes, sink);
            Ok(())
        }
    }
}
