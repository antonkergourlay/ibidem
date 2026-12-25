//! Office Open XML (DOCX, XLSX, PPTX) and OpenDocument (ODT, ODS, ODP) packages.

use quick_xml::events::Event;

use super::sink::Sink;
use super::xml::{Hidden, Rules, reader, reference_text, walk};
use super::zipped::{Package, numbered_parts};
use super::{ReadError, ReadResult};

/// Maximum number of shared strings of a workbook kept in memory.
const MAX_SHARED_STRINGS: usize = 1_000_000;

const WORD_RULES: Rules<'static> = Rules {
    text_in: &["t"],
    skip: &[],
    scope: None,
    newline_after: &["p"],
    tab_after: &[],
    newline_empty: &["br", "cr"],
    tab_empty: &["tab"],
    space_empty: &[],
    hidden: Hidden::WordRuns,
};

/// Slides (DrawingML runs): the Word run properties do not apply.
const SLIDE_RULES: Rules<'static> = Rules {
    hidden: Hidden::None,
    ..WORD_RULES
};

const ODF_RULES: Rules<'static> = Rules {
    text_in: &[],
    skip: &["annotation", "tracked-changes", "note-citation"],
    scope: Some("body"),
    newline_after: &["p", "h", "table-row"],
    tab_after: &["table-cell"],
    newline_empty: &["line-break"],
    tab_empty: &["tab"],
    space_empty: &["s"],
    hidden: Hidden::OdfStyles,
};

fn finish(package: &Package<'_>, sink: &mut Sink) -> ReadResult {
    if package.was_cut() {
        sink.mark_truncated();
    }
    Ok(())
}

/// Word document: body, then headers, footers, footnotes, endnotes and comments.
pub(crate) fn docx(bytes: &[u8], sink: &mut Sink) -> ReadResult {
    let mut package = Package::open(bytes)?;
    let main = package
        .read("word/document.xml")
        .ok_or_else(|| ReadError("word/document.xml missing".into()))?;
    walk(&main, &WORD_RULES, sink);
    let names = package.names();
    let mut extra: Vec<&String> = names
        .iter()
        .filter(|n| {
            n.strip_prefix("word/").is_some_and(|rest| {
                !rest.contains('/')
                    && rest.ends_with(".xml")
                    && ["header", "footer", "footnotes", "endnotes", "comments"]
                        .iter()
                        .any(|p| rest.starts_with(p))
            })
        })
        .collect();
    extra.sort();
    for name in extra {
        if sink.stopped() {
            break;
        }
        if let Some(xml) = package.read(name) {
            sink.newline();
            walk(&xml, &WORD_RULES, sink);
        }
    }
    finish(&package, sink)
}

/// Presentation: slides in their numeric order, then speaker notes.
pub(crate) fn pptx(bytes: &[u8], sink: &mut Sink) -> ReadResult {
    let mut package = Package::open(bytes)?;
    let names = package.names();
    let mut parts = numbered_parts(&names, "ppt/slides/slide", ".xml");
    if parts.is_empty() && !package.contains("ppt/presentation.xml") {
        return Err(ReadError("not a presentation".into()));
    }
    parts.extend(numbered_parts(&names, "ppt/notesSlides/notesSlide", ".xml"));
    for name in parts {
        if sink.stopped() {
            break;
        }
        if let Some(xml) = package.read(&name) {
            walk(&xml, &SLIDE_RULES, sink);
            sink.newline();
        }
    }
    finish(&package, sink)
}

/// OpenDocument text, spreadsheet or presentation: `content.xml`, inside `office:body`.
pub(crate) fn opendocument(bytes: &[u8], sink: &mut Sink) -> ReadResult {
    let mut package = Package::open(bytes)?;
    let content = package
        .read("content.xml")
        .ok_or_else(|| ReadError("content.xml missing".into()))?;
    walk(&content, &ODF_RULES, sink);
    finish(&package, sink)
}

/// Workbook: every worksheet in numeric order, one line per row, cells separated by tabs,
/// shared strings resolved.
pub(crate) fn xlsx(bytes: &[u8], sink: &mut Sink) -> ReadResult {
    let mut package = Package::open(bytes)?;
    let names = package.names();
    let sheets = numbered_parts(&names, "xl/worksheets/sheet", ".xml");
    if sheets.is_empty() && !package.contains("xl/workbook.xml") {
        return Err(ReadError("not a workbook".into()));
    }
    let shared = match package.read("xl/sharedStrings.xml") {
        Some(xml) => shared_strings(&xml, sink),
        None => Vec::new(),
    };
    for name in sheets {
        if sink.stopped() {
            break;
        }
        if let Some(xml) = package.read(&name) {
            sheet(&xml, &shared, sink);
            sink.newline();
        }
    }
    finish(&package, sink)
}

/// Shared string table: the text of each `<si>` (rich text runs joined, phonetic hints
/// `<rPh>` skipped).
fn shared_strings(xml: &[u8], sink: &mut Sink) -> Vec<String> {
    let mut reader = reader(xml);
    let mut buf = Vec::new();
    let mut out = Vec::new();
    let mut current: Option<String> = None;
    let mut in_t = false;
    let mut in_phonetic = 0usize;
    let mut bytes = 0usize;
    loop {
        if sink.tick() {
            break;
        }
        buf.clear();
        let Ok(event) = reader.read_event_into(&mut buf) else {
            break;
        };
        match event {
            Event::Start(e) => match e.local_name().as_ref() {
                "si" => current = Some(String::new()),
                "t" => in_t = true,
                "rPh" => in_phonetic += 1,
                _ => {}
            },
            Event::Empty(e) if e.local_name().as_ref() == "si" => out.push(String::new()),
            Event::End(e) => match e.local_name().as_ref() {
                "si" => {
                    if let Some(s) = current.take() {
                        bytes += s.len();
                        out.push(s);
                    }
                }
                "t" => in_t = false,
                "rPh" => in_phonetic = in_phonetic.saturating_sub(1),
                _ => {}
            },
            Event::Text(t) if in_t && in_phonetic == 0 => {
                if let Some(s) = current.as_mut() {
                    s.push_str(&t);
                }
            }
            Event::GeneralRef(r) if in_t && in_phonetic == 0 => {
                if let (Some(s), Some(text)) = (current.as_mut(), reference_text(&r)) {
                    s.push_str(&text);
                }
            }
            Event::Eof => break,
            _ => {}
        }
        // The table only holds text that the sheets may print: beyond the text limit, the
        // rest could never reach the output anyway.
        if out.len() >= MAX_SHARED_STRINGS || bytes > super::MAX_TEXT_BYTES {
            sink.mark_truncated();
            break;
        }
    }
    out
}

/// Cells of a worksheet.
fn sheet(xml: &[u8], shared: &[String], sink: &mut Sink) {
    let mut reader = reader(xml);
    let mut buf = Vec::new();
    let mut cell_type: Option<String> = None;
    let mut value = String::new();
    let mut in_value = false;
    let mut in_inline = false;
    loop {
        if sink.tick() {
            return;
        }
        buf.clear();
        let Ok(event) = reader.read_event_into(&mut buf) else {
            return;
        };
        match event {
            Event::Start(e) => match e.local_name().as_ref() {
                "c" => {
                    cell_type = e
                        .try_get_attribute("t")
                        .ok()
                        .flatten()
                        .map(|a| a.value.into_owned());
                    value.clear();
                }
                "v" => in_value = true,
                "is" => in_inline = true,
                _ => {}
            },
            Event::End(e) => match e.local_name().as_ref() {
                "c" => {
                    let text = match cell_type.as_deref() {
                        Some("s") => value
                            .trim()
                            .parse::<usize>()
                            .ok()
                            .and_then(|i| shared.get(i))
                            .map_or("", String::as_str),
                        _ => value.as_str(),
                    };
                    if !text.is_empty() {
                        sink.push_str(text);
                        sink.tab();
                    }
                    value.clear();
                    cell_type = None;
                }
                "v" => in_value = false,
                "is" => in_inline = false,
                "row" => sink.newline(),
                _ => {}
            },
            Event::Text(t) if in_value || in_inline => {
                value.push_str(&t);
            }
            Event::GeneralRef(r) if in_value || in_inline => {
                if let Some(text) = reference_text(&r) {
                    value.push_str(&text);
                }
            }
            Event::Eof => return,
            _ => {}
        }
        if sink.stopped() {
            return;
        }
    }
}
