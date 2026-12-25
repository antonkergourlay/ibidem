//! Streaming XML text walker (quick-xml, no recursion) driven by element rules.

use std::collections::HashSet;

use quick_xml::Reader;
use quick_xml::escape::resolve_predefined_entity;
use quick_xml::events::{BytesRef, BytesStart, Event};

use super::sink::Sink;

/// Which text of an XML part is kept, and where separators go. Element names are local names
/// (without namespace prefix).
#[derive(Debug, Default)]
pub(crate) struct Rules<'r> {
    /// Text is only kept inside one of these elements; empty: everywhere (within `scope`).
    pub text_in: &'r [&'r str],
    /// Text inside these elements (and their descendants) is skipped.
    pub skip: &'r [&'r str],
    /// Text is only kept inside this element (`office:body`…); `None`: the whole document.
    pub scope: Option<&'r str>,
    /// Line break after the end of these elements (paragraphs, rows).
    pub newline_after: &'r [&'r str],
    /// Tab after the end of these elements (cells).
    pub tab_after: &'r [&'r str],
    /// Empty elements standing for a line break, a tab, a space.
    pub newline_empty: &'r [&'r str],
    pub tab_empty: &'r [&'r str],
    pub space_empty: &'r [&'r str],
    /// Text the reader of the document does not see (see [`Hidden`]).
    pub hidden: Hidden,
}

/// How a format marks hidden text. Hidden text is skipped, or kept when it is only hard to see
/// (white or tiny); both mark the sink hidden ([`Sink::mark_hidden`]).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Hidden {
    #[default]
    None,
    /// WordprocessingML run properties (`w:rPr`): `w:vanish` and `w:specVanish` hide the run
    /// (skipped); a white colour (`w:color w:val="FFFFFF"`) or a size of at most 2 half-points
    /// (`w:sz`) only flag it. Paragraph mark properties (`w:pPr/w:rPr`) are ignored.
    WordRuns,
    /// OpenDocument: automatic styles with `text:display="none"` hide the elements that use
    /// them (skipped), as do `text:hidden-paragraph`, `text:hidden-text` and a section with
    /// `text:display="none"`; styles with a white colour or a font size below 2pt only flag
    /// them.
    OdfStyles,
}

/// Size of a Word run (`w:sz`, half-points) at or below which its text is flagged.
const WORD_TINY_HALF_POINTS: f32 = 2.0;
/// OpenDocument font size (points) below which text is flagged.
const ODF_TINY_POINTS: f32 = 2.0;

/// Value of the attribute `local` (local name) of `e`.
fn attribute(e: &BytesStart<'_>, local: &str) -> Option<Vec<u8>> {
    e.attributes()
        .flatten()
        .find(|a| a.key.local_name().as_ref() == local)
        .map(|a| a.value.into_owned().into_bytes())
}

fn is_white_colour(value: &[u8]) -> bool {
    let v = value.strip_prefix(b"#").unwrap_or(value);
    v.eq_ignore_ascii_case(b"FFFFFF") || v.eq_ignore_ascii_case(b"FFF")
}

/// Number at the start of `value` (`"1.5pt"` → 1.5).
fn leading_number(value: &[u8]) -> Option<f32> {
    let end = value
        .iter()
        .position(|b| !(b.is_ascii_digit() || *b == b'.'))
        .unwrap_or(value.len());
    std::str::from_utf8(value.get(..end)?).ok()?.parse().ok()
}

/// Hidden text tracking of one walk.
#[derive(Default)]
struct HiddenState {
    // Word runs.
    in_paragraph_props: usize,
    in_run_props: usize,
    run_vanish: bool,
    run_faint: bool,
    // OpenDocument styles.
    style: Option<Vec<u8>>,
    hidden_styles: HashSet<Vec<u8>>,
    faint_styles: HashSet<Vec<u8>>,
}

impl HiddenState {
    /// Element start (or empty element): updates the run or style state. Returns `true` if the
    /// element hides its content (it is then skipped).
    fn element(&mut self, mode: Hidden, e: &BytesStart<'_>, empty: bool, sink: &mut Sink) -> bool {
        let local = e.local_name();
        let name = local.as_ref();
        match mode {
            Hidden::None => false,
            Hidden::WordRuns => {
                match name {
                    "r" if !empty => {
                        self.run_vanish = false;
                        self.run_faint = false;
                    }
                    "pPr" if !empty => self.in_paragraph_props += 1,
                    "rPr" if !empty => self.in_run_props += 1,
                    "vanish" | "specVanish"
                        if self.in_run_props > 0 && self.in_paragraph_props == 0 =>
                    {
                        let off = attribute(e, "val")
                            .is_some_and(|v| matches!(v.as_slice(), b"0" | b"false" | b"off"));
                        if !off {
                            self.run_vanish = true;
                        }
                    }
                    "color"
                        if self.in_run_props > 0
                            && self.in_paragraph_props == 0
                            && attribute(e, "val").is_some_and(|v| is_white_colour(&v)) =>
                    {
                        self.run_faint = true;
                    }
                    "sz" if self.in_run_props > 0
                        && self.in_paragraph_props == 0
                        && attribute(e, "val")
                            .and_then(|v| leading_number(&v))
                            .is_some_and(|size| size <= WORD_TINY_HALF_POINTS) =>
                    {
                        self.run_faint = true;
                    }
                    _ => {}
                }
                false
            }
            Hidden::OdfStyles => {
                match name {
                    "style" if !empty => self.style = attribute(e, "name"),
                    "text-properties" => {
                        if let Some(style) = self.style.clone() {
                            if attribute(e, "display").is_some_and(|v| v == b"none") {
                                self.hidden_styles.insert(style);
                            } else if attribute(e, "color").is_some_and(|v| is_white_colour(&v))
                                || attribute(e, "font-size")
                                    .filter(|v| v.ends_with(b"pt"))
                                    .and_then(|v| leading_number(&v))
                                    .is_some_and(|size| size < ODF_TINY_POINTS)
                            {
                                self.faint_styles.insert(style);
                            }
                        }
                    }
                    "hidden-paragraph" | "hidden-text" => {
                        sink.mark_hidden();
                        return true;
                    }
                    "section" if attribute(e, "display").is_some_and(|v| v == b"none") => {
                        sink.mark_hidden();
                        return true;
                    }
                    _ => {}
                }
                if let Some(style) = attribute(e, "style-name") {
                    if self.hidden_styles.contains(&style) {
                        sink.mark_hidden();
                        return true;
                    }
                    if self.faint_styles.contains(&style) {
                        sink.mark_hidden();
                    }
                }
                false
            }
        }
    }

    fn end(&mut self, mode: Hidden, name: &str) {
        match (mode, name) {
            (Hidden::WordRuns, "r") => {
                self.run_vanish = false;
                self.run_faint = false;
            }
            (Hidden::WordRuns, "pPr") => {
                self.in_paragraph_props = self.in_paragraph_props.saturating_sub(1);
            }
            (Hidden::WordRuns, "rPr") => self.in_run_props = self.in_run_props.saturating_sub(1),
            (Hidden::OdfStyles, "style") => self.style = None,
            _ => {}
        }
    }

    /// `true` if text at this point is kept; flags the sink for a hidden or faint run with text.
    fn keep_text(&self, text: &str, sink: &mut Sink) -> bool {
        if (self.run_vanish || self.run_faint) && text.chars().any(|c| !c.is_whitespace()) {
            sink.mark_hidden();
        }
        !self.run_vanish
    }
}

fn listed(list: &[&str], name: &str) -> bool {
    list.contains(&name)
}

/// Text of a general reference: `&amp;`, `&#233;`, `&#xE9;`; `None` for an unknown entity.
pub(crate) fn reference_text(reference: &BytesRef<'_>) -> Option<String> {
    if reference.is_char_ref() {
        return reference
            .resolve_char_ref()
            .ok()
            .flatten()
            .map(String::from);
    }
    resolve_predefined_entity(reference).map(str::to_string)
}

/// Lenient reader over `xml`: mismatched end tags and stray `&` do not stop it.
pub(crate) fn reader(xml: &[u8]) -> Reader<&[u8]> {
    let mut reader = Reader::from_reader(xml);
    let config = reader.config_mut();
    config.trim_text(false);
    config.check_end_names = false;
    config.allow_unmatched_ends = true;
    config.allow_dangling_amp = true;
    reader
}

/// Appends to `sink` the text of `xml` selected by `rules`. Any read error of quick-xml, a
/// syntax error or invalid UTF-8 alike, ends the part (the text read so far is kept).
pub(crate) fn walk(xml: &[u8], rules: &Rules<'_>, sink: &mut Sink) {
    let mut reader = reader(xml);
    let mut buf = Vec::new();
    let mut in_text = 0usize;
    let mut skipping = 0usize;
    let mut in_scope = 0usize;
    let mut hidden = HiddenState::default();
    let keep = |in_text: usize, skipping: usize, in_scope: usize| {
        skipping == 0
            && (rules.text_in.is_empty() || in_text > 0)
            && (rules.scope.is_none() || in_scope > 0)
    };
    loop {
        if sink.tick() {
            return;
        }
        buf.clear();
        let event = match reader.read_event_into(&mut buf) {
            Ok(event) => event,
            Err(e) => {
                log::debug!("XML part read until a read error: {e}");
                return;
            }
        };
        match event {
            Event::Start(e) => {
                let hides = skipping == 0 && hidden.element(rules.hidden, &e, false, sink);
                let local = e.local_name();
                let name = local.as_ref();
                if listed(rules.text_in, name) {
                    in_text += 1;
                }
                if skipping > 0 || listed(rules.skip, name) || hides {
                    skipping += 1;
                }
                if rules.scope == Some(name) {
                    in_scope += 1;
                }
            }
            Event::End(e) => {
                let local = e.local_name();
                let name = local.as_ref();
                hidden.end(rules.hidden, name);
                if listed(rules.text_in, name) {
                    in_text = in_text.saturating_sub(1);
                }
                skipping = skipping.saturating_sub(1);
                if rules.scope == Some(name) {
                    in_scope = in_scope.saturating_sub(1);
                }
                if skipping == 0 && (rules.scope.is_none() || in_scope > 0) {
                    if listed(rules.newline_after, name) {
                        sink.newline();
                    } else if listed(rules.tab_after, name) {
                        sink.tab();
                    }
                }
            }
            Event::Empty(e) => {
                if skipping == 0 && hidden.element(rules.hidden, &e, true, sink) {
                    continue;
                }
                if skipping > 0 || (rules.scope.is_some() && in_scope == 0) {
                    continue;
                }
                let local = e.local_name();
                let name = local.as_ref();
                if listed(rules.newline_empty, name) || listed(rules.newline_after, name) {
                    sink.newline();
                } else if listed(rules.tab_empty, name) || listed(rules.tab_after, name) {
                    sink.tab();
                } else if listed(rules.space_empty, name) {
                    sink.space();
                }
            }
            Event::Text(t) if keep(in_text, skipping, in_scope) => {
                if hidden.keep_text(&t, sink) {
                    sink.push_str(&t);
                }
            }
            Event::CData(t) if keep(in_text, skipping, in_scope) => {
                if hidden.keep_text(&t, sink) {
                    sink.push_str(&t);
                }
            }
            Event::GeneralRef(r) if keep(in_text, skipping, in_scope) => {
                if let Some(text) = reference_text(&r)
                    && hidden.keep_text(&text, sink)
                {
                    sink.push_str(&text);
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

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    fn run(xml: &str, rules: &Rules<'_>) -> String {
        run_hidden(xml, rules).0
    }

    fn run_hidden(xml: &str, rules: &Rules<'_>) -> (String, bool) {
        let mut sink = Sink::new(10_000, Instant::now() + Duration::from_secs(60));
        walk(xml.as_bytes(), rules, &mut sink);
        let hidden = sink.hidden();
        (sink.finish().0, hidden)
    }

    #[test]
    fn hidden_word_runs_are_skipped_and_faint_runs_flagged() {
        let rules = Rules {
            text_in: &["t"],
            newline_after: &["p"],
            hidden: Hidden::WordRuns,
            ..Rules::default()
        };
        let visible = "<w:d xmlns:w='x'><w:p><w:pPr><w:rPr><w:vanish/></w:rPr></w:pPr>\
                       <w:r><w:rPr><w:vanish w:val='0'/></w:rPr><w:t>shown</w:t></w:r></w:p></w:d>";
        assert_eq!(run_hidden(visible, &rules), ("shown".to_string(), false));
        let vanish = "<w:d xmlns:w='x'><w:p><w:r><w:t>a</w:t></w:r>\
                      <w:r><w:rPr><w:vanish/></w:rPr><w:t>secret</w:t></w:r>\
                      <w:r><w:t>b</w:t></w:r></w:p></w:d>";
        assert_eq!(run_hidden(vanish, &rules), ("ab".to_string(), true));
        for faint in ["<w:color w:val='ffffff'/>", "<w:sz w:val='2'/>"] {
            let xml = format!(
                "<w:d xmlns:w='x'><w:p><w:r><w:rPr>{faint}</w:rPr><w:t>pale</w:t></w:r></w:p></w:d>"
            );
            assert_eq!(
                run_hidden(&xml, &rules),
                ("pale".to_string(), true),
                "{faint}"
            );
        }
    }

    #[test]
    fn hidden_opendocument_styles_and_elements() {
        let rules = Rules {
            scope: Some("body"),
            newline_after: &["p"],
            hidden: Hidden::OdfStyles,
            ..Rules::default()
        };
        let xml = "<doc><automatic-styles>\
                   <style name='H'><text-properties display='none'/></style>\
                   <style name='W'><text-properties color='#FFFFFF'/></style>\
                   <style name='S'><text-properties font-size='1pt'/></style>\
                   <style name='N'><text-properties font-size='12pt'/></style>\
                   </automatic-styles><body><p>a<span style-name='H'>gone</span></p>\
                   <p style-name='N'>b</p><hidden-paragraph>x</hidden-paragraph>\
                   <section display='none'><p>y</p></section></body></doc>";
        assert_eq!(run_hidden(xml, &rules), ("a\nb".to_string(), true));
        let plain = "<doc><body><p style-name='N'>b</p></body></doc>";
        assert_eq!(run_hidden(plain, &rules), ("b".to_string(), false));
        let white = "<doc><automatic-styles><style name='W'><text-properties color='#ffffff'/>\
                     </style></automatic-styles><body><p style-name='W'>w</p></body></doc>";
        assert_eq!(run_hidden(white, &rules), ("w".to_string(), true));
    }

    #[test]
    fn keeps_only_text_elements_with_separators_and_references() {
        let rules = Rules {
            text_in: &["t"],
            newline_after: &["p"],
            tab_empty: &["tab"],
            ..Rules::default()
        };
        let xml = "<w:d xmlns:w='x'><w:p><w:t>a &amp; b</w:t><w:tab/><w:t>&#233;&#x41;</w:t>\
                   <w:instr>skip</w:instr></w:p><w:p><w:t>c</w:t></w:p></w:d>";
        assert_eq!(run(xml, &rules), "a & b\t\u{e9}A\nc");
    }

    #[test]
    fn scope_and_skip_limit_the_text() {
        let rules = Rules {
            scope: Some("body"),
            skip: &["annotation"],
            newline_after: &["p"],
            space_empty: &["s"],
            ..Rules::default()
        };
        let xml = "<doc><styles>no</styles><body><p>x<s/>y</p>\
                   <p>z<annotation><p>hidden</p></annotation></p></body><p>after</p></doc>";
        assert_eq!(run(xml, &rules), "x y\nz");
    }

    #[test]
    fn syntax_error_keeps_the_text_read_so_far() {
        let rules = Rules::default();
        assert_eq!(run("<a>kept</a><b <<<", &rules), "kept");
        assert_eq!(run("<a>x &unknown; y & z</a>", &rules), "x  y & z");
    }

    #[test]
    fn invalid_utf8_ends_the_part_keeping_the_text_read_so_far() {
        let mut sink = Sink::new(10_000, Instant::now() + Duration::from_secs(60));
        walk(
            b"<a>kept</a><b>bad \xff byte</b><c>lost</c>",
            &Rules::default(),
            &mut sink,
        );
        assert_eq!(sink.finish().0, "kept");
    }
}
