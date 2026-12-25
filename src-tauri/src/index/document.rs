//! Conversion `IndexedMessage` → tantivy document, and stored document → `MessageSummary`.

use tantivy::TantivyDocument;
use tantivy::schema::{Facet, Value};

use super::schema::Fields;
use super::{IndexedMessage, MessageSummary, compute_thread_id};
use crate::mbox::{Address, Attachment};

/// Maximum size (bytes) of the stored body (used for snippets).
pub const BODY_STORED_MAX_BYTES: usize = 64 * 1024;
/// Maximum size (bytes) of the stored attachment text (used for snippets).
pub const ATTACHMENT_TEXT_STORED_MAX_BYTES: usize = 64 * 1024;
/// Number of characters of the preview.
pub const PREVIEW_CHARS: usize = 160;

/// Truncates `s` to at most `max_bytes` bytes, on a UTF-8 character boundary.
pub fn truncate_utf8(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

/// Collapses every run of whitespace (line breaks included) into a single space.
pub fn normalize_ws(s: &str) -> String {
    let mut out = String::with_capacity(s.len().min(1 << 20));
    for word in s.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    out
}

/// Preview: the first `PREVIEW_CHARS` characters of the normalised text (not escaped).
pub fn make_preview(body: &str) -> String {
    // Only a bounded prefix of the body is normalised: the preview needs no more.
    let head = truncate_utf8(body, PREVIEW_CHARS * 16);
    normalize_ws(head).chars().take(PREVIEW_CHARS).collect()
}

/// Indexed string for an address list: `name <address>, …`.
pub fn format_addresses(addresses: &[Address]) -> String {
    let mut out = String::new();
    for a in addresses {
        let name = a.name.as_deref().map(str::trim).filter(|s| !s.is_empty());
        let addr = a
            .address
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let part = match (name, addr) {
            (Some(n), Some(ad)) => format!("{n} <{ad}>"),
            (Some(n), None) => n.to_string(),
            (None, Some(ad)) => format!("<{ad}>"),
            (None, None) => continue,
        };
        if !out.is_empty() {
            out.push_str(", ");
        }
        out.push_str(&part);
    }
    out
}

/// Domain of an address: lowercase text after the last `@`, trimmed of spaces, brackets and a
/// final dot; `None` if there is none.
pub fn address_domain(address: &str) -> Option<String> {
    let (_, domain) = address.trim().rsplit_once('@')?;
    let domain = domain
        .trim_matches(|c: char| c.is_whitespace() || c == '<' || c == '>')
        .trim_end_matches('.');
    (!domain.is_empty()).then(|| domain.to_lowercase())
}

/// A part is a "real" attachment (listed, counted by `has:attachment`, `attachment_count`,
/// searchable with `filename:`) unless it is displayed in the body: `Attachment::is_inline`
/// (an `image/*` image whose `Content-ID` is referenced by `cid:` in the HTML, see
/// `mbox::message`). A `Content-Disposition: inline` part that is not referenced or is not an
/// image is therefore a real attachment.
pub fn is_real_attachment(a: &Attachment) -> bool {
    !a.is_inline
}

/// Cleans a label: trimmed, without NUL characters (internal facet separator).
pub fn clean_label(label: &str) -> Option<String> {
    let cleaned: String = label.chars().filter(|c| *c != '\0').collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn addresses_json(addresses: &[Address]) -> String {
    serde_json::to_string(addresses).unwrap_or_else(|_| "[]".to_string())
}

/// Builds the tantivy document of a message.
pub fn build_document(f: &Fields, msg: &IndexedMessage) -> TantivyDocument {
    let p = &msg.parsed;
    let mut doc = TantivyDocument::default();
    doc.add_u64(f.id, msg.id);
    doc.add_u64(f.offset, msg.offset);
    doc.add_u64(f.length, msg.length);
    if let Some(mid) = p
        .message_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        doc.add_text(f.message_id, mid);
    }
    doc.add_text(f.message_key, crate::annotations::message_key(p));
    doc.add_text(f.thread_id, compute_thread_id(p, msg.id));
    doc.add_i64(f.date, p.date.unwrap_or(0));

    for (field, json_field, list) in [
        (f.from, f.from_json, &p.from),
        (f.to, f.to_json, &p.to),
        (f.cc, f.cc_json, &p.cc),
        (f.bcc, f.bcc_json, &p.bcc),
    ] {
        let indexed = format_addresses(list);
        if !indexed.is_empty() {
            doc.add_text(field, indexed);
        }
        doc.add_text(json_field, addresses_json(list));
    }
    for a in &p.from {
        if let Some(addr) = a
            .address
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            doc.add_text(f.from_addr, addr.to_lowercase());
        }
    }
    let mut domains: Vec<String> = p
        .from
        .iter()
        .filter_map(|a| a.address.as_deref().and_then(address_domain))
        .collect();
    domains.sort();
    domains.dedup();
    for domain in domains {
        doc.add_text(f.from_domain, domain);
    }

    doc.add_text(f.subject, p.subject.as_deref().unwrap_or(""));

    let body = p.text_body.as_deref().unwrap_or("");
    doc.add_text(f.body, body);
    if let Some(attached) = p.attached_text.as_deref() {
        // Attached messages: searchable like the body, excluded from snippets and preview.
        doc.add_text(f.body, attached);
    }
    doc.add_text(f.body_stored, truncate_utf8(body, BODY_STORED_MAX_BYTES));
    doc.add_text(f.preview, make_preview(body));

    let real: Vec<&Attachment> = p
        .attachments
        .iter()
        .filter(|a| is_real_attachment(a))
        .collect();
    for a in &real {
        if let Some(name) = a
            .filename
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            doc.add_text(f.attachment_names, name);
        }
    }
    if let Some(text) = p
        .attachment_text
        .as_deref()
        .filter(|t| !t.trim().is_empty())
    {
        doc.add_text(f.attachment_text, text);
        doc.add_text(
            f.attachment_text_stored,
            truncate_utf8(text, ATTACHMENT_TEXT_STORED_MAX_BYTES),
        );
    }
    doc.add_u64(f.has_attachment, u64::from(!real.is_empty()));
    doc.add_u64(f.attachment_count, real.len() as u64);
    doc.add_u64(f.size, if p.size > 0 { p.size } else { msg.length });

    let mut seen = std::collections::HashSet::new();
    for label in p.labels.iter().filter_map(|l| clean_label(l)) {
        if seen.insert(label.clone()) {
            doc.add_facet(f.label_facet, Facet::from_path(["label", label.as_str()]));
            doc.add_text(f.labels, label);
        }
    }
    doc
}

fn first_str(doc: &TantivyDocument, field: tantivy::schema::Field) -> Option<String> {
    doc.get_first(field)
        .and_then(|v| v.as_str().map(str::to_string))
}

fn first_u64(doc: &TantivyDocument, field: tantivy::schema::Field) -> Option<u64> {
    doc.get_first(field).and_then(|v| v.as_u64())
}

fn all_str(doc: &TantivyDocument, field: tantivy::schema::Field) -> Vec<String> {
    doc.get_all(field)
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect()
}

fn json_addresses(doc: &TantivyDocument, field: tantivy::schema::Field) -> Vec<Address> {
    first_str(doc, field)
        .and_then(|s| serde_json::from_str::<Vec<Address>>(&s).ok())
        .unwrap_or_default()
}

/// Stored (truncated) attachment text of a document.
pub fn stored_attachment_text(f: &Fields, doc: &TantivyDocument) -> String {
    first_str(doc, f.attachment_text_stored).unwrap_or_default()
}

/// Stored (truncated) body of a document.
pub fn stored_body(f: &Fields, doc: &TantivyDocument) -> String {
    first_str(doc, f.body_stored).unwrap_or_default()
}

/// `(offset, length)` of a stored document.
pub fn location_of(f: &Fields, doc: &TantivyDocument) -> Option<(u64, u64)> {
    Some((first_u64(doc, f.offset)?, first_u64(doc, f.length)?))
}

/// Summary of a stored document (without snippet).
pub fn summary_of(f: &Fields, doc: &TantivyDocument) -> MessageSummary {
    let date = doc
        .get_first(f.date)
        .and_then(|v| v.as_i64())
        .filter(|d| *d != 0);
    let attachment_count = first_u64(doc, f.attachment_count).unwrap_or(0);
    let preview = first_str(doc, f.preview).unwrap_or_default();
    MessageSummary {
        tag_ids: Vec::new(),
        folder_ids: Vec::new(),
        matched_in: Vec::new(),
        attachment_match: false,
        semantic_match: false,
        id: first_u64(doc, f.id).unwrap_or(0),
        message_id: first_str(doc, f.message_id),
        thread_id: first_str(doc, f.thread_id).unwrap_or_default(),
        date,
        from: json_addresses(doc, f.from_json),
        to: json_addresses(doc, f.to_json),
        cc: json_addresses(doc, f.cc_json),
        subject: first_str(doc, f.subject).unwrap_or_default(),
        preview: html_escape::encode_text(&preview).into_owned(),
        snippet: None,
        has_attachment: attachment_count > 0,
        attachment_count: u32::try_from(attachment_count).unwrap_or(u32::MAX),
        attachment_names: all_str(doc, f.attachment_names),
        labels: all_str(doc, f.labels),
        size: first_u64(doc, f.size).unwrap_or(0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncate_utf8_respects_char_boundaries() {
        let s = "aé"; // 'é' = 2 bytes (1..3)
        assert_eq!(truncate_utf8(s, 2), "a");
        assert_eq!(truncate_utf8(s, 3), "aé");
        assert_eq!(truncate_utf8("€€", 4), "€");
        assert_eq!(truncate_utf8("", 0), "");
    }

    #[test]
    fn preview_compacts_whitespace_and_limits_chars() {
        let body = format!("  Hello\n\n  to   all\t!{}", "é".repeat(300));
        let p = make_preview(&body);
        assert!(p.starts_with("Hello to all !"));
        assert_eq!(p.chars().count(), PREVIEW_CHARS);
    }

    #[test]
    fn only_body_inline_images_are_not_real_attachments() {
        let part = |mime: &str, content_id: Option<&str>, is_inline: bool| Attachment {
            index: 0,
            filename: Some("f".into()),
            mime_type: mime.into(),
            size: 10,
            content_id: content_id.map(str::to_string),
            is_inline,
        };
        // Image displayed in the body (cid: referenced).
        assert!(!is_real_attachment(&part("image/png", Some("logo"), true)));
        // `is_inline` is authoritative, Content-ID included.
        assert!(!is_real_attachment(&part("image/png", None, true)));
        // Image with an unreferenced Content-ID, "inline" PDF of a multipart/related.
        assert!(is_real_attachment(&part("image/png", Some("photo"), false)));
        assert!(is_real_attachment(&part(
            "application/pdf",
            Some("invoice"),
            false
        )));
        assert!(is_real_attachment(&part("application/pdf", None, false)));
    }

    #[test]
    fn address_domain_is_lowercase_after_the_last_at() {
        assert_eq!(
            address_domain("Jean@Example.COM").as_deref(),
            Some("example.com")
        );
        assert_eq!(
            address_domain("\"a@b\"@corp.fr.").as_deref(),
            Some("corp.fr")
        );
        assert_eq!(address_domain("<x@y.org>").as_deref(), Some("y.org"));
        assert_eq!(address_domain("nobody"), None);
        assert_eq!(address_domain("x@"), None);
    }

    #[test]
    fn format_addresses_joins_name_and_address() {
        let list = vec![
            Address {
                name: Some("Jean Dupont".into()),
                address: Some("jean@x.fr".into()),
            },
            Address {
                name: None,
                address: Some("b@y.fr".into()),
            },
            Address {
                name: None,
                address: None,
            },
        ];
        assert_eq!(format_addresses(&list), "Jean Dupont <jean@x.fr>, <b@y.fr>");
    }
}
