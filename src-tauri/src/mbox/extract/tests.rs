//! Extraction tests on the fixtures of `tests/fixtures/attachments` (see its README).

use std::io::Write;

use super::*;

fn fixture(name: &str) -> Vec<u8> {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/attachments")
        .join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn extract(name: &str, mime: &str) -> ExtractedText {
    attachment_text(&fixture(name), mime, Some(name))
        .unwrap_or_else(|| panic!("{name}: no text extracted"))
}

fn assert_contains(text: &str, words: &[&str]) {
    for word in words {
        assert!(text.contains(word), "{word:?} missing from {text:?}");
    }
}

#[test]
fn pdf_text_of_every_page_in_order() {
    let out = extract("sample.pdf", "application/pdf");
    assert_eq!(out.format, AttachmentFormat::Pdf);
    assert!(!out.truncated);
    assert_contains(
        &out.text,
        &["Quarterly invoice for the zebra project", "kangaroo"],
    );
    let zebra = out.text.find("zebra").expect("zebra");
    let kangaroo = out.text.find("kangaroo").expect("kangaroo");
    assert!(zebra < kangaroo, "{}", out.text);
}

#[test]
fn doc_of_word_97_without_field_codes() {
    for mime in ["application/msword", "application/octet-stream"] {
        let out = extract("sample.doc", mime);
        assert_eq!(out.format, AttachmentFormat::Doc);
        assert_contains(
            &out.text,
            &[
                "L’appui n° 2 s’est affaissé de 14 mm « depuis l’hiver ».",
                "Voir le dossier complet.",
                "Fissure A\t3 mm",
                "coût 18 400 €",
            ],
        );
        assert!(!out.text.contains("HYPERLINK"), "{}", out.text);
    }
}

/// A compound file with a stream `WordDocument`, as Word 6 and 95 made it.
fn word_95(version: u16, flags: u16, text: &[u8]) -> Vec<u8> {
    let mut doc = vec![0u8; 0x300];
    doc[0x02..0x04].copy_from_slice(&version.to_le_bytes());
    doc[0x0A..0x0C].copy_from_slice(&flags.to_le_bytes());
    doc[0x18..0x1C].copy_from_slice(&0x300u32.to_le_bytes());
    let end = 0x300 + u32::try_from(text.len()).expect("small");
    doc[0x1C..0x20].copy_from_slice(&end.to_le_bytes());
    doc.extend_from_slice(text);
    let mut file = cfb::CompoundFile::create(std::io::Cursor::new(Vec::new())).expect("create");
    let mut stream = file.create_stream("/WordDocument").expect("stream");
    stream.write_all(&doc).expect("write");
    drop(stream);
    file.flush().expect("flush");
    file.into_inner().into_inner()
}

#[test]
fn doc_of_word_95_and_files_only_named_doc() {
    let old = word_95(0x0068, 0, b"Pile fissur\xe9e\rFin");
    let out = attachment_text(&old, "", Some("NOTE.DOC")).expect("text");
    assert_eq!(out.text, "Pile fissurée\nFin");
    // protected by a password, or an old Excel file
    let locked = word_95(0x0068, 0x0100, b"xxx");
    assert_eq!(attachment_text(&locked, "", Some("a.doc")), None);
    let sheet = cfb::CompoundFile::create(std::io::Cursor::new(Vec::new())).expect("create");
    let sheet = sheet.into_inner().into_inner();
    assert_eq!(
        attachment_text(&sheet, "application/octet-stream", None),
        None
    );
    for (name, word) in [
        ("sample.rtf", "axolotl"),
        ("sample.docx", "platypus"),
        ("sample.html", "tapir"),
    ] {
        let out = attachment_text(&fixture(name), "application/msword", Some("a.doc"));
        assert_contains(&out.expect("text").text, &[word]);
    }
    assert_eq!(attachment_text(b"\x00\x01", "", Some("a.doc")), None);
}

#[test]
fn doc_made_to_fill_the_memory_is_refused_or_bounded() {
    // a list of 20 000 sectors naming 127 times each the same allocation table: 1.3 GB if loaded
    let mut bomb = fixture("sample.doc");
    let first = u32::try_from(bomb.len() / 512 - 1).expect("small");
    bomb[0x44..0x48].copy_from_slice(&first.to_le_bytes());
    for i in 0..20_000u32 {
        bomb.extend_from_slice(&[0; 508]);
        let next = if i == 19_999 {
            0xFFFF_FFFE
        } else {
            first + i + 1
        };
        bomb.extend_from_slice(&next.to_le_bytes());
    }
    assert_eq!(attachment_text(&bomb, "", Some("a.doc")), None);
    // 5000 pieces that are all the same 64 KiB: the text stops at the limit
    let (length, n) = (0x10000u32, 5000u32);
    let mut table = vec![2u8];
    table.extend_from_slice(&(n * 12 + 4).to_le_bytes());
    (0..=n).for_each(|i| table.extend_from_slice(&(i * length).to_le_bytes()));
    for _ in 0..n {
        table.extend_from_slice(&[0, 0]);
        table.extend_from_slice(&(0x4000_0000u32 | (0x300 * 2)).to_le_bytes());
        table.extend_from_slice(&[0, 0]);
    }
    let mut doc = word_95(0x00C1, 0, &vec![b'a'; length as usize]);
    let mut file = cfb::CompoundFile::open(std::io::Cursor::new(&mut doc)).expect("open");
    let mut stream = file.open_stream("/WordDocument").expect("stream");
    std::io::Seek::seek(&mut stream, std::io::SeekFrom::Start(0x01A6)).expect("seek");
    let size = u32::try_from(table.len()).expect("small");
    stream.write_all(&size.to_le_bytes()).expect("write");
    drop(stream);
    let mut stream = file.create_stream("/0Table").expect("stream");
    stream.write_all(&table).expect("write");
    drop(stream);
    file.flush().expect("flush");
    drop(file);
    let out = attachment_text(&doc, "", Some("a.doc")).expect("text");
    assert!(
        out.truncated && out.text.len() == MAX_TEXT_BYTES,
        "{}",
        out.text.len()
    );
}

#[test]
fn docx_body_then_header_without_field_codes() {
    let out = extract("sample.docx", "application/octet-stream");
    assert_eq!(out.format, AttachmentFormat::Docx);
    assert_contains(
        &out.text,
        &[
            "Docx paragraph about the platypus",
            "Second line\tafter a tab & an entity",
            "quokka",
        ],
    );
    assert!(!out.text.contains("HYPERLINK"), "{}", out.text);
    assert!(out.text.find("platypus") < out.text.find("quokka"));
}

#[test]
fn xlsx_rows_with_shared_and_inline_strings() {
    let out = extract("sample.xlsx", "");
    assert_eq!(out.format, AttachmentFormat::Xlsx);
    assert_eq!(out.text, "Product\tPrice\nWombat\t42.5");
}

#[test]
fn pptx_slides_in_numeric_order() {
    let out = extract("sample.pptx", "");
    assert_eq!(out.format, AttachmentFormat::Pptx);
    assert_eq!(
        out.text,
        "First slide about the koala\nSecond slide about the wallaby\nTenth slide about the dingo"
    );
}

#[test]
fn opendocument_text_spreadsheet_and_presentation() {
    let odt = extract("sample.odt", "");
    assert_eq!(odt.format, AttachmentFormat::Odt);
    assert_eq!(odt.text, "Odt title\nOdt text about the narwhal\tend");
    let ods = extract("sample.ods", "");
    assert_eq!(ods.format, AttachmentFormat::Ods);
    assert_contains(&ods.text, &["Ods cell lemur", "17"]);
    assert!(!ods.text.contains("not text"));
    let odp = extract("sample.odp", "");
    assert_eq!(odp.format, AttachmentFormat::Odp);
    assert_eq!(odp.text, "Odp slide about the ocelot");
}

#[test]
fn text_formats() {
    let csv = extract("sample.csv", "text/csv");
    assert_eq!(
        (csv.format, csv.text.as_str()),
        (AttachmentFormat::Csv, "name,animal\nAlice,capybara")
    );
    let md = extract("sample.md", "");
    assert_eq!(md.format, AttachmentFormat::Markdown);
    assert_contains(&md.text, &["**pangolin**"]);
    let txt = extract("sample.txt", "text/plain");
    assert_eq!(
        (txt.format, txt.text.as_str()),
        (AttachmentFormat::Text, "Caf\u{e9} armadillo")
    );
    let html = extract("sample.html", "text/html");
    assert_eq!(html.format, AttachmentFormat::Html);
    assert_contains(&html.text, &["Html tapir & friends"]);
    assert!(!html.text.contains("color"), "{}", html.text);
}

#[test]
fn rtf_and_eml() {
    let rtf = extract("sample.rtf", "application/rtf");
    assert_eq!(rtf.format, AttachmentFormat::Rtf);
    assert_eq!(
        rtf.text,
        "Rtf text about the axolotl caf\u{e9}\nSecond line \u{20ac} euro"
    );
    let eml = extract("sample.eml", "message/rfc822");
    assert_eq!(eml.format, AttachmentFormat::Eml);
    assert_contains(
        &eml.text,
        &[
            "Subject: Attached iguana",
            "From: Bob <bob@example.com>",
            "The attached message body.",
        ],
    );
}

#[test]
fn generic_attachments_are_sniffed() {
    for (name, format) in [
        ("sample.pdf", AttachmentFormat::Pdf),
        ("sample.doc", AttachmentFormat::Doc),
        ("sample.docx", AttachmentFormat::Docx),
        ("sample.xlsx", AttachmentFormat::Xlsx),
        ("sample.pptx", AttachmentFormat::Pptx),
        ("sample.odt", AttachmentFormat::Odt),
        ("sample.ods", AttachmentFormat::Ods),
        ("sample.odp", AttachmentFormat::Odp),
        ("sample.rtf", AttachmentFormat::Rtf),
    ] {
        let out = attachment_text(&fixture(name), "application/octet-stream", Some("download"))
            .unwrap_or_else(|| panic!("{name} not sniffed"));
        assert_eq!(out.format, format, "{name}");
        assert!(!out.text.is_empty(), "{name}");
    }
    assert_eq!(
        attachment_text(&fixture("sample.csv"), "application/octet-stream", None),
        None
    );
}

#[test]
fn unsupported_formats_give_none() {
    assert_eq!(
        attachment_text(b"\x89PNG\r\n", "image/png", Some("a.png")),
        None
    );
    assert_eq!(
        attachment_text(b"PK\x03\x04", "application/zip", Some("a.zip")),
        None
    );
}

/// Every prefix, every single-byte corruption and every truncation of the fixtures: no panic
/// (the call returns) and the result is deterministic.
#[test]
fn corrupt_inputs_never_panic_and_stay_deterministic() {
    let names = [
        "sample.pdf",
        "sample.doc",
        "sample.docx",
        "sample.xlsx",
        "sample.pptx",
        "sample.odt",
        "sample.ods",
        "sample.odp",
        "sample.rtf",
        "sample.html",
        "sample.eml",
    ];
    for name in names {
        let bytes = fixture(name);
        let step = (bytes.len() / 40).max(1);
        for cut in (0..bytes.len()).step_by(step) {
            let prefix = &bytes[..cut];
            let first = attachment_text(prefix, "", Some(name));
            assert_eq!(
                first,
                attachment_text(prefix, "", Some(name)),
                "{name} cut at {cut}"
            );
            let mut flipped = bytes.clone();
            flipped[cut] ^= 0xA5;
            let _ = attachment_text(&flipped, "", Some(name));
        }
    }
    for garbage in [
        &b""[..],
        b"%PDF-",
        b"%PDF-1.7\n1 0 obj << /Kids [1 0 R] >> endobj",
        b"PK\x03\x04\x00",
    ] {
        let _ = attachment_text(garbage, "application/pdf", Some("x.pdf"));
        let _ = attachment_text(garbage, "", Some("x.docx"));
        let _ = attachment_text(garbage, "", Some("x.rtf"));
    }
}

#[test]
fn self_referencing_pdf_page_tree_does_not_loop() {
    let pdf = b"%PDF-1.4\n1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n\
2 0 obj << /Type /Pages /Kids [2 0 R 3 0 R] /Count 2 >> endobj\n\
3 0 obj << /Type /Page /Parent 3 0 R /Resources 3 0 R /Contents 3 0 R >> endobj\n\
trailer << /Root 1 0 R >>\n%%EOF\n";
    let _ = attachment_text(pdf, "application/pdf", None);
}

pub(crate) fn zip_with(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut cursor = std::io::Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut cursor);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        for (name, data) in entries {
            writer.start_file(*name, options).expect("start");
            writer.write_all(data).expect("write");
        }
        writer.finish().expect("finish");
    }
    cursor.into_inner()
}

#[test]
fn text_beyond_the_limit_is_cut_and_flagged() {
    let big = "word ".repeat(MAX_TEXT_BYTES / 5 + 1000);
    let out = attachment_text(big.as_bytes(), "text/plain", None).expect("text");
    assert!(out.truncated);
    assert!(out.text.len() <= MAX_TEXT_BYTES);
    // A large text file is read on its prefix; a large container is skipped.
    let huge = vec![b'a'; MAX_INPUT_BYTES + 10];
    let out = attachment_text(&huge, "text/plain", None).expect("prefix");
    assert!(out.truncated);
    let mut huge_pdf = b"%PDF-1.4\n".to_vec();
    huge_pdf.resize(MAX_INPUT_BYTES + 10, b' ');
    assert_eq!(attachment_text(&huge_pdf, "application/pdf", None), None);
}

#[test]
fn zip_bomb_entry_is_bounded() {
    // 80 MiB (above the 64 MiB entry bound) of a repeated paragraph compress to a few hundred KiB.
    let paragraph = b"<w:p><w:r><w:t>bomb</w:t></w:r></w:p>";
    let mut document = b"<w:document xmlns:w='x'><w:body>".to_vec();
    while document.len() < 80 * 1024 * 1024 {
        document.extend_from_slice(paragraph);
    }
    let bytes = zip_with(&[("word/document.xml", &document)]);
    assert!(bytes.len() < MAX_INPUT_BYTES);
    let out = attachment_text(&bytes, "", Some("bomb.docx")).expect("partial text");
    assert!(out.truncated);
    assert!(out.text.len() <= MAX_TEXT_BYTES);
    assert!(out.text.starts_with("bomb\nbomb"));
}

#[test]
fn missing_main_part_is_unreadable() {
    let bytes = zip_with(&[("other.xml", b"<a>x</a>")]);
    assert_eq!(attachment_text(&bytes, "", Some("a.docx")), None);
    assert_eq!(attachment_text(&bytes, "", Some("a.odt")), None);
    assert_eq!(attachment_text(&bytes, "", Some("a.xlsx")), None);
    assert_eq!(attachment_text(&bytes, "", Some("a.pptx")), None);
}

/// Raw message with the given attachments `(file name, MIME type, bytes)`, base64 encoded.
pub(crate) fn message_with_attachments(
    subject: &str,
    body: &str,
    parts: &[(&str, &str, &[u8])],
) -> Vec<u8> {
    use base64::Engine;
    let mut raw = format!(
        "From sender@example.com Mon Jan  1 10:00:00 2024\nFrom: Sender <sender@example.com>\n\
         To: alice@example.com\nSubject: {subject}\nDate: Mon, 1 Jan 2024 10:00:00 +0000\n\
         Message-ID: <{subject}@example.com>\nMIME-Version: 1.0\n\
         Content-Type: multipart/mixed; boundary=\"b0\"\n\n--b0\n\
         Content-Type: text/plain; charset=utf-8\n\n{body}\n"
    );
    for (name, mime, bytes) in parts {
        let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
        raw.push_str(&format!(
            "--b0\nContent-Type: {mime}; name=\"{name}\"\nContent-Disposition: attachment; filename=\"{name}\"\n\
             Content-Transfer-Encoding: base64\n\n{encoded}\n"
        ));
    }
    raw.push_str("--b0--\n");
    raw.into_bytes()
}

#[test]
fn indexing_parse_extracts_the_attachments_text() {
    let pdf = fixture("sample.pdf");
    let docx = fixture("sample.docx");
    let raw = message_with_attachments(
        "report",
        "See attached.",
        &[
            ("q.pdf", "application/pdf", &pdf),
            ("photo.png", "image/png", b"\x89PNG\r\n\x1a\n"),
            ("notes.docx", "application/octet-stream", &docx),
        ],
    );
    let plain = crate::mbox::parse_message(&raw);
    assert_eq!(plain.attachment_text, None);
    assert_eq!(plain.attachments.len(), 3);
    let parsed = crate::mbox::parse_message_for_index(&raw);
    let text = parsed.attachment_text.expect("attachment text");
    assert_contains(&text, &["zebra", "kangaroo", "platypus"]);
    assert!(text.find("zebra") < text.find("platypus"));
    // The rest of the parse is unchanged.
    assert_eq!(parsed.attachments, plain.attachments);
    assert_eq!(parsed.text_body, plain.text_body);
}

#[test]
fn indexing_parse_without_extractable_attachment_has_no_text() {
    let raw = message_with_attachments("img", "Body.", &[("a.png", "image/png", b"\x89PNG")]);
    assert_eq!(
        crate::mbox::parse_message_for_index(&raw).attachment_text,
        None
    );
    let corrupt = message_with_attachments(
        "bad",
        "Body.",
        &[("a.pdf", "application/pdf", b"%PDF-1.4 garbage")],
    );
    assert_eq!(
        crate::mbox::parse_message_for_index(&corrupt).attachment_text,
        None
    );
}

#[test]
fn hidden_document_text_is_left_out_or_flagged() {
    let docx = zip_with(&[(
        "word/document.xml",
        b"<w:document xmlns:w='x'><w:body><w:p><w:r><w:t>Visible.</w:t></w:r></w:p>\
          <w:p><w:r><w:rPr><w:specVanish/></w:rPr><w:t>Hidden order.</w:t></w:r></w:p>\
          </w:body></w:document>",
    )]);
    let out = attachment_text(&docx, "", Some("a.docx")).expect("docx");
    assert_eq!(out.text, "Visible.");
    assert!(out.hidden_text_suspected);
    let odt = zip_with(&[(
        "content.xml",
        b"<office:document-content xmlns:office='o' xmlns:text='t' xmlns:style='s' xmlns:fo='f'>\
          <office:automatic-styles><style:style style:name='T1'>\
          <style:text-properties text:display='none'/></style:style></office:automatic-styles>\
          <office:body><text:p>Shown<text:span text:style-name='T1'> secret</text:span></text:p>\
          </office:body></office:document-content>",
    )]);
    let out = attachment_text(&odt, "", Some("a.odt")).expect("odt");
    assert_eq!(out.text, "Shown");
    assert!(out.hidden_text_suspected);
    let plain = extract("sample.docx", "");
    assert!(!plain.hidden_text_suspected);
}

#[test]
fn ligatures_drawn_as_separate_runs_read_as_words() {
    // The macOS Quartz pattern: each ligature glyph is its own text object inside a marked
    // content span whose /ActualText gives the letters.
    let out = extract("ligatures.pdf", "application/pdf");
    assert_eq!(out.text, "An efficient office workflow.");
}
