//! The attached files of an email, for the model: the text of each one under its own name, and the
//! names of those that could not be read, so that the user is told instead of the model guessing.

use serde::{Deserialize, Serialize};

use crate::mbox::{Attachment, AttachmentContent, attachment_contents};
use crate::mcp::sanitize::{Hygiene, truncate_chars};

/// Longest name shown, in characters.
const NAME_CHARS: usize = 100;
/// Files that come with an email without being a document: signatures, invitations, cards.
const NOT_DOCUMENTS: &[&str] = &["p7s", "p7m", "asc", "sig", "ics", "vcf"];

/// A file whose text was read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileText {
    /// Position in the attachments of the email, as in `ParsedMessage::attachments`.
    pub index: usize,
    pub name: String,
    pub text: String,
    /// The end of the file was not read.
    pub truncated: bool,
}

/// Why a file gave no text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    /// A document made of pictures of its pages.
    Scan,
    /// A photo or a drawing.
    Picture,
    /// A format that the app does not read, a damaged or a protected file.
    Format,
}

/// A file that the model did not get.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Unread {
    pub name: String,
    pub reason: Reason,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Files {
    pub read: Vec<FileText>,
    pub unread: Vec<Unread>,
}

/// The attached files of a raw email. Never fails: an email that breaks the parser has none.
pub fn of(raw: &[u8]) -> Files {
    let found = std::panic::catch_unwind(|| attachment_contents(raw)).unwrap_or_default();
    let mut files = Files::default();
    for (attachment, content) in found {
        if !is_document(&attachment) {
            continue;
        }
        let mut h = Hygiene::default();
        let name = match attachment
            .filename
            .as_deref()
            .map(|n| h.line(n, NAME_CHARS))
        {
            Some(name) if !name.trim().is_empty() => name,
            _ => format!("({})", h.line(&attachment.mime_type, NAME_CHARS)),
        };
        let reason = match content {
            AttachmentContent::Text { text, truncated } => {
                let text = h.text(&text).trim().to_string();
                if !text.is_empty() {
                    files.read.push(FileText {
                        index: attachment.index,
                        name,
                        text,
                        truncated,
                    });
                    continue;
                }
                Reason::Scan
            }
            AttachmentContent::NoText => Reason::Scan,
            AttachmentContent::Unread if attachment.mime_type.starts_with("image/") => {
                Reason::Picture
            }
            AttachmentContent::Unread => Reason::Format,
        };
        files.unread.push(Unread { name, reason });
    }
    files
}

fn is_document(attachment: &Attachment) -> bool {
    let name = attachment.filename.as_deref().unwrap_or_default();
    let extension = name.rsplit_once('.').map(|(_, e)| e.trim().to_lowercase());
    let mime = attachment.mime_type.to_lowercase();
    !(extension.is_some_and(|e| NOT_DOCUMENTS.contains(&e.as_str()))
        || mime.ends_with("-signature")
        || mime == "text/calendar"
        || mime.ends_with("vcard"))
}

/// The text in `most` characters: the beginning and, for a quarter, the end, where the reports
/// have their conclusion. True when something was left out.
pub fn shorten(text: &str, most: usize) -> (String, bool) {
    let length = text.chars().count();
    if length <= most {
        return (text.to_string(), false);
    }
    let end = most / 4;
    let (start, _) = truncate_chars(text, most - end);
    let tail: String = text.chars().skip(length - end).collect();
    (
        format!("{}\n[…]\n{}", start.trim_end(), tail.trim_start()),
        true,
    )
}

/// Characters for each text so that they fit in `budget`: the short ones stay whole and leave
/// their room to the long ones.
pub fn share(lengths: &[usize], budget: usize) -> Vec<usize> {
    let mut order: Vec<usize> = (0..lengths.len()).collect();
    order.sort_by_key(|i| lengths.get(*i).copied().unwrap_or(0));
    let mut out = vec![0; lengths.len()];
    let mut left = budget;
    for (done, i) in order.into_iter().enumerate() {
        let fair = left / (lengths.len() - done);
        let given = lengths.get(i).copied().unwrap_or(0).min(fair);
        left -= given;
        if let Some(slot) = out.get_mut(i) {
            *slot = given;
        }
    }
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use base64::Engine;

    use super::*;

    /// An email from Zoe with files: `(name, mime, bytes)`.
    pub(crate) fn mail(n: u32, body: &str, files: &[(&str, &str, &[u8])]) -> String {
        let mut out = format!(
            "From a@b Mon Oct  5 00:00:00 2026\nFrom: Zoe <zoe@x.example>\nTo: marc@example.com\n\
             Date: {n} Jan 2001 09:00:00 +0000\nSubject: Sujet {n}\nMessage-ID: <{n}@z>\n\
             MIME-Version: 1.0\nContent-Type: multipart/mixed; boundary=\"b\"\n\n\
             --b\nContent-Type: text/plain; charset=utf-8\n\n{body}\n"
        );
        for (name, mime, bytes) in files {
            let coded = base64::engine::general_purpose::STANDARD.encode(bytes);
            let lines: Vec<&str> = (0..coded.len())
                .step_by(76)
                .filter_map(|i| coded.get(i..(i + 76).min(coded.len())))
                .collect();
            out.push_str(&format!(
                "--b\nContent-Type: {mime}; name=\"{name}\"\nContent-Transfer-Encoding: base64\n\
                 Content-Disposition: attachment; filename=\"{name}\"\n\n{}\n",
                lines.join("\n")
            ));
        }
        out.push_str("--b--\n\n");
        out
    }

    /// A PDF page without any text, as a scanner makes it.
    pub(crate) const SCAN: &[u8] = b"%PDF-1.4\n1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n\
        2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj\n\
        3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 99 99]>>endobj\n\
        trailer<</Root 1 0 R>>\n%%EOF";

    #[test]
    fn each_file_has_its_name_or_the_reason_it_was_not_read() {
        let pdf = include_bytes!("../../tests/fixtures/attachments/sample.pdf");
        let raw = mail(
            1,
            "Voir les pièces jointes.",
            &[
                ("CR visite.txt", "text/plain", "Fissure de 3 mm.".as_bytes()),
                ("plan.dwg", "application/acad", b"AC1015"),
                ("rapport.pdf", "application/pdf", pdf),
                ("scan.pdf", "application/pdf", SCAN),
                ("pile.jpg", "image/jpeg", b"\xff\xd8\xff"),
                ("smime.p7s", "application/pkcs7-signature", b"xx"),
            ],
        );
        let files = of(raw.as_bytes());
        let read: Vec<_> = files
            .read
            .iter()
            .map(|f| (f.index, f.name.as_str()))
            .collect();
        assert_eq!(read, [(0, "CR visite.txt"), (2, "rapport.pdf")]);
        assert_eq!(files.read[0].text, "Fissure de 3 mm.");
        let unread: Vec<_> = files
            .unread
            .iter()
            .map(|f| (f.name.as_str(), f.reason))
            .collect();
        assert_eq!(
            unread,
            [
                ("plan.dwg", Reason::Format),
                ("scan.pdf", Reason::Scan),
                ("pile.jpg", Reason::Picture)
            ]
        );
        assert_eq!(of(b"\xff\x00 not an email"), Files::default());
    }

    #[test]
    fn the_room_is_shared_and_the_end_of_a_report_kept() {
        assert_eq!(share(&[100, 9000, 4000], 6000), [100, 2950, 2950]);
        assert_eq!(share(&[100, 200], 6000), [100, 200]);
        assert_eq!(share(&[], 10), Vec::<usize>::new());
        let text = format!("Début. {} Conclusion.", "x".repeat(500));
        let (short, cut) = shorten(&text, 100);
        assert!(cut && short.starts_with("Début.") && short.ends_with("Conclusion."));
        assert!(short.chars().count() <= 105);
        assert_eq!(shorten("court", 100), ("court".to_string(), false));
    }
}
