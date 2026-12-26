//! Format detection: file name extension, then MIME type, then magic bytes.

use super::AttachmentFormat;
use super::zipped::Package;

/// What the name and the MIME type say about an attachment, before reading its bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Candidate {
    /// Known format.
    Known(AttachmentFormat),
    /// Generic type (`application/octet-stream`…): the bytes must be sniffed.
    Sniff,
    /// Not a supported format (image, archive, audio…): skip without decoding.
    Unsupported,
}

/// MIME types that say nothing about the content.
const GENERIC_MIMES: &[&str] = &[
    "",
    "application/octet-stream",
    "application/x-download",
    "application/force-download",
    "application/download",
    "application/unknown",
    "application/binary",
    "binary/octet-stream",
];

/// Classification from the name and the MIME type only.
pub(crate) fn candidate(mime: &str, filename: Option<&str>) -> Candidate {
    if let Some(format) = filename.and_then(by_extension) {
        return Candidate::Known(format);
    }
    let mime = essence(mime);
    if let Some(format) = by_mime(&mime) {
        return Candidate::Known(format);
    }
    if GENERIC_MIMES.contains(&mime.as_str()) {
        Candidate::Sniff
    } else {
        Candidate::Unsupported
    }
}

/// Format of an attachment from its file name extension, its MIME type, then its content
/// (only for generic MIME types such as `application/octet-stream`); `None` if unsupported.
pub fn detect_format(bytes: &[u8], mime: &str, filename: Option<&str>) -> Option<AttachmentFormat> {
    match candidate(mime, filename) {
        Candidate::Known(format) => Some(format),
        Candidate::Sniff => by_magic(bytes),
        Candidate::Unsupported => None,
    }
}

/// `type/subtype` in lowercase, without parameters.
fn essence(mime: &str) -> String {
    mime.split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase()
}

fn by_extension(filename: &str) -> Option<AttachmentFormat> {
    let name = filename.trim().trim_end_matches(['.', ' ']);
    let (_, ext) = name.rsplit_once('.')?;
    Some(match ext.to_ascii_lowercase().as_str() {
        "pdf" => AttachmentFormat::Pdf,
        "doc" | "dot" => AttachmentFormat::Doc,
        "docx" | "docm" | "dotx" | "dotm" => AttachmentFormat::Docx,
        "xlsx" | "xlsm" | "xltx" | "xltm" => AttachmentFormat::Xlsx,
        "pptx" | "pptm" | "potx" | "potm" | "ppsx" | "ppsm" => AttachmentFormat::Pptx,
        "odt" | "ott" => AttachmentFormat::Odt,
        "ods" | "ots" => AttachmentFormat::Ods,
        "odp" | "otp" => AttachmentFormat::Odp,
        "txt" | "text" | "log" | "ics" | "vcf" => AttachmentFormat::Text,
        "csv" | "tsv" => AttachmentFormat::Csv,
        "md" | "markdown" => AttachmentFormat::Markdown,
        "html" | "htm" | "xhtml" => AttachmentFormat::Html,
        "eml" => AttachmentFormat::Eml,
        "rtf" => AttachmentFormat::Rtf,
        _ => return None,
    })
}

fn by_mime(mime: &str) -> Option<AttachmentFormat> {
    Some(match mime {
        "application/pdf" | "application/x-pdf" => AttachmentFormat::Pdf,
        "application/msword" | "application/vnd.ms-word" => AttachmentFormat::Doc,
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
        | "application/vnd.openxmlformats-officedocument.wordprocessingml.template"
        | "application/vnd.ms-word.document.macroenabled.12" => AttachmentFormat::Docx,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
        | "application/vnd.openxmlformats-officedocument.spreadsheetml.template"
        | "application/vnd.ms-excel.sheet.macroenabled.12" => AttachmentFormat::Xlsx,
        "application/vnd.openxmlformats-officedocument.presentationml.presentation"
        | "application/vnd.openxmlformats-officedocument.presentationml.slideshow"
        | "application/vnd.ms-powerpoint.presentation.macroenabled.12" => AttachmentFormat::Pptx,
        "application/vnd.oasis.opendocument.text" => AttachmentFormat::Odt,
        "application/vnd.oasis.opendocument.spreadsheet" => AttachmentFormat::Ods,
        "application/vnd.oasis.opendocument.presentation" => AttachmentFormat::Odp,
        "text/csv" | "text/tab-separated-values" | "application/csv" => AttachmentFormat::Csv,
        "text/markdown" | "text/x-markdown" => AttachmentFormat::Markdown,
        "text/html" | "application/xhtml+xml" => AttachmentFormat::Html,
        "message/rfc822" => AttachmentFormat::Eml,
        "application/rtf" | "text/rtf" | "text/richtext" => AttachmentFormat::Rtf,
        other if other.starts_with("text/") => AttachmentFormat::Text,
        _ => return None,
    })
}

/// Number of leading bytes searched for the `%PDF-` signature (some generators put junk first).
const PDF_SIGNATURE_WINDOW: usize = 1024;

fn by_magic(bytes: &[u8]) -> Option<AttachmentFormat> {
    let head = bytes.get(..PDF_SIGNATURE_WINDOW).unwrap_or(bytes);
    if memchr::memmem::find(head, b"%PDF-").is_some() {
        return Some(AttachmentFormat::Pdf);
    }
    if bytes.starts_with(b"{\\rtf") {
        return Some(AttachmentFormat::Rtf);
    }
    if bytes.starts_with(b"PK\x03\x04") {
        return zip_format(bytes);
    }
    // Also the signature of old Excel and PowerPoint files, which the reader refuses.
    if bytes.starts_with(super::word97::SIGNATURE) {
        return Some(AttachmentFormat::Doc);
    }
    None
}

/// Office or OpenDocument package, recognised by its entries.
fn zip_format(bytes: &[u8]) -> Option<AttachmentFormat> {
    let mut package = Package::open(bytes).ok()?;
    if package.contains("word/document.xml") {
        return Some(AttachmentFormat::Docx);
    }
    if package.contains("xl/workbook.xml") {
        return Some(AttachmentFormat::Xlsx);
    }
    if package.contains("ppt/presentation.xml") {
        return Some(AttachmentFormat::Pptx);
    }
    let mimetype = package.read("mimetype")?;
    match String::from_utf8_lossy(&mimetype).trim() {
        "application/vnd.oasis.opendocument.text" => Some(AttachmentFormat::Odt),
        "application/vnd.oasis.opendocument.spreadsheet" => Some(AttachmentFormat::Ods),
        "application/vnd.oasis.opendocument.presentation" => Some(AttachmentFormat::Odp),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extension_wins_then_mime_then_generic_sniffing() {
        assert_eq!(
            candidate("application/octet-stream", Some("Report.PDF")),
            Candidate::Known(AttachmentFormat::Pdf)
        );
        assert_eq!(
            candidate("Application/PDF; name=x", Some("noext")),
            Candidate::Known(AttachmentFormat::Pdf)
        );
        assert_eq!(
            candidate("text/calendar", None),
            Candidate::Known(AttachmentFormat::Text)
        );
        assert_eq!(
            candidate("application/octet-stream", Some("blob")),
            Candidate::Sniff
        );
        assert_eq!(
            candidate("image/png", Some("photo.png")),
            Candidate::Unsupported
        );
        assert_eq!(
            candidate("application/zip", Some("a.zip")),
            Candidate::Unsupported
        );
    }

    #[test]
    fn magic_bytes_of_generic_attachments() {
        assert_eq!(
            detect_format(b"%PDF-1.4\n", "application/octet-stream", None),
            Some(AttachmentFormat::Pdf)
        );
        assert_eq!(
            detect_format(b"{\\rtf1 x}", "application/octet-stream", None),
            Some(AttachmentFormat::Rtf)
        );
        assert_eq!(
            detect_format(b"GIF89a", "application/octet-stream", None),
            None
        );
        assert_eq!(detect_format(b"PK\x03\x04garbage", "", None), None);
        // A PNG is never sniffed (unsupported type).
        assert_eq!(detect_format(b"%PDF-1.4", "image/png", None), None);
    }
}
