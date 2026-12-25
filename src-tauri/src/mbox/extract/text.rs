//! Text formats: plain text, CSV, Markdown, HTML, and attached messages (EML).

use std::borrow::Cow;

use mail_parser::decoders::charsets::Charset;

use super::sink::Sink;

/// Decodes text bytes: UTF-8 or UTF-16 announced by a byte order mark, UTF-8 if valid (an
/// incomplete character at the very end is dropped: the input may be a cut prefix), else
/// windows-1252.
pub(crate) fn decode(bytes: &[u8]) -> Cow<'_, str> {
    if let Some(rest) = bytes.strip_prefix(b"\xEF\xBB\xBF") {
        return decode_utf8_or_legacy(rest);
    }
    if let Some(rest) = bytes.strip_prefix(b"\xFF\xFE") {
        return Cow::Owned(decode_utf16(rest, u16::from_le_bytes));
    }
    if let Some(rest) = bytes.strip_prefix(b"\xFE\xFF") {
        return Cow::Owned(decode_utf16(rest, u16::from_be_bytes));
    }
    decode_utf8_or_legacy(bytes)
}

fn decode_utf8_or_legacy(bytes: &[u8]) -> Cow<'_, str> {
    match std::str::from_utf8(bytes) {
        Ok(text) => Cow::Borrowed(text),
        Err(e) if e.error_len().is_none() => {
            // Valid UTF-8 cut in the middle of the last character.
            let valid = bytes.get(..e.valid_up_to()).unwrap_or_default();
            String::from_utf8_lossy(valid)
        }
        Err(_) => match Charset::from_label(b"windows-1252") {
            Some(charset) => Cow::Owned(charset.decode(bytes).into_owned()),
            None => String::from_utf8_lossy(bytes),
        },
    }
}

fn decode_utf16(bytes: &[u8], unit: fn([u8; 2]) -> u16) -> String {
    let units = bytes.as_chunks::<2>().0.iter().map(|pair| unit(*pair));
    char::decode_utf16(units)
        .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect()
}

/// Plain text, CSV and Markdown: the decoded text as is.
pub(crate) fn plain(bytes: &[u8], sink: &mut Sink) {
    sink.push_str(&decode(bytes));
}

/// HTML: visible text (`head`, `script` and `style` removed, entities decoded).
pub(crate) fn html(bytes: &[u8], sink: &mut Sink) {
    let source = decode(bytes);
    sink.push_str(&mail_parser::html_to_text(&source));
}

/// Attached message: subject, sender and recipients, date, body, names of its attachments and
/// the text of the messages it carries itself.
pub(crate) fn eml(bytes: &[u8], sink: &mut Sink) {
    let parsed = crate::mbox::parse_message(bytes);
    let mut line = |label: &str, value: &str| {
        if !value.trim().is_empty() {
            sink.push_str(label);
            sink.push_str(value.trim());
            sink.newline();
        }
    };
    line("Subject: ", parsed.subject.as_deref().unwrap_or(""));
    for (label, list) in [
        ("From: ", &parsed.from),
        ("To: ", &parsed.to),
        ("Cc: ", &parsed.cc),
    ] {
        let joined = list
            .iter()
            .map(|a| match (a.name.as_deref(), a.address.as_deref()) {
                (Some(n), Some(ad)) => format!("{n} <{ad}>"),
                (Some(n), None) => n.to_string(),
                (None, Some(ad)) => ad.to_string(),
                (None, None) => String::new(),
            })
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        line(label, &joined);
    }
    line("Date: ", parsed.date_raw.as_deref().unwrap_or(""));
    sink.newline();
    if let Some(body) = parsed.text_body.as_deref() {
        sink.push_str(body);
        sink.newline();
    }
    for name in parsed
        .attachments
        .iter()
        .filter_map(|a| a.filename.as_deref())
    {
        sink.push_str(name);
        sink.newline();
    }
    if let Some(attached) = parsed.attached_text.as_deref() {
        sink.push_str(attached);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_boms_utf8_and_windows_1252() {
        assert_eq!(decode(b"\xEF\xBB\xBFcaf\xC3\xA9"), "caf\u{e9}");
        assert_eq!(decode(b"\xFF\xFEc\x00a\x00f\x00\xE9\x00"), "caf\u{e9}");
        assert_eq!(decode(b"\xFE\xFF\x00c\x00a\x00f\x00\xE9"), "caf\u{e9}");
        assert_eq!(decode(b"caf\xE9 \x80"), "caf\u{e9} \u{20ac}");
        // UTF-8 cut inside the last character: the partial character is dropped.
        assert_eq!(decode(b"caf\xC3"), "caf");
    }
}
