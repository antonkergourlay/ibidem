//! Streaming reader of PDF page content streams: a lexer that keeps no list of operations, and
//! a text state that places separators from the glyph positions.
//!
//! - Text shown with `Tj`, `TJ`, `'` and `"` is decoded through the font encodings.
//! - Separators come from the positions: a new line when the baseline moves by more than half
//!   the font size, a space when the text jumps forward on the same line, nothing when it
//!   continues where the previous text ended (computed from the font widths). Without widths, a
//!   move on the same line gives a space.
//! - `/ActualText` of marked content (`BDC`) replaces the glyphs it covers, so that ligatures
//!   drawn as separate runs (`ﬁ` by macOS Quartz) read as the letters they stand for.
//! - Text drawn in render mode 3 (invisible) is kept, and flags the text as hidden.
//! - Inline images (`BI` … `ID` … `EI`) are skipped. Nesting, operand counts and array sizes are
//!   bounded.

use lopdf::{Dictionary, Document, Object, StringFormat, decode_text_string};

use super::sink::Sink;

/// Operands kept before an operator (an operator uses at most 6).
const MAX_OPERANDS: usize = 64;
/// Array and dictionary nesting kept as operands (deeper content is skipped).
const MAX_NESTING: usize = 8;
/// Elements kept per array operand.
const MAX_ARRAY_ITEMS: usize = 65_536;
/// Tokens read before the `ID` of an inline image.
const MAX_INLINE_IMAGE_TOKENS: usize = 1_000;
/// Width entries kept per font.
const MAX_WIDTH_RANGES: usize = 65_536;
/// `TJ` adjustment (thousandths of the font size) read as a word space.
const TJ_SPACE_THRESHOLD: f32 = 100.0;

/// Fonts of the page being read.
pub(crate) trait Fonts {
    /// Index of the font named `name` in the page resources (`Tf`), resolved on first use.
    fn select(&mut self, name: &[u8], sink: &mut Sink) -> Option<usize>;
    /// Text of the codes `bytes` drawn with `font`; `None` if the font cannot be decoded.
    fn decode(&self, font: usize, bytes: &[u8]) -> Option<String>;
    fn metrics(&self, font: usize) -> Option<&FontMetrics>;
}

/// Glyph widths of a font (thousandths of the font size), to know where a text ends.
#[derive(Debug, Default)]
pub(crate) struct FontMetrics {
    /// Codes are two bytes (Type0 fonts with an `Identity` encoding), else one.
    two_byte: bool,
    /// Sorted, disjoint `(first code, last code, width)` ranges; empty: widths unknown.
    ranges: Vec<(u32, u32, f32)>,
    /// Width of a code outside the ranges (`/DW` of a Type0 font), if known.
    default: Option<f32>,
}

impl FontMetrics {
    pub(crate) fn of(document: &Document, font: &Dictionary) -> FontMetrics {
        let subtype = font.get(b"Subtype").and_then(Object::as_name).ok();
        if subtype == Some(&b"Type0"[..]) {
            return Self::type0(document, font).unwrap_or_default();
        }
        Self::simple(document, font).unwrap_or_default()
    }

    fn simple(document: &Document, font: &Dictionary) -> Option<FontMetrics> {
        let first = number(document, font.get(b"FirstChar").ok()?)?;
        let first = u32::try_from(first.max(0.0) as i64).ok()?;
        let widths = array(document, font.get(b"Widths").ok()?)?;
        let ranges = widths
            .iter()
            .take(256)
            .enumerate()
            .filter_map(|(i, w)| {
                let code = first.checked_add(u32::try_from(i).ok()?)?;
                Some((code, code, number(document, w)?))
            })
            .collect();
        Some(FontMetrics {
            two_byte: false,
            ranges,
            default: None,
        })
    }

    fn type0(document: &Document, font: &Dictionary) -> Option<FontMetrics> {
        let encoding = font.get(b"Encoding").and_then(Object::as_name).ok()?;
        if encoding != b"Identity-H" && encoding != b"Identity-V" {
            return None;
        }
        let descendants = array(document, font.get(b"DescendantFonts").ok()?)?;
        let descendant = dictionary(document, descendants.first()?)?;
        let default = descendant
            .get(b"DW")
            .ok()
            .and_then(|o| number(document, o))
            .unwrap_or(1000.0);
        let mut ranges = Vec::new();
        if let Some(w) = descendant.get(b"W").ok().and_then(|o| array(document, o)) {
            let mut i = 0;
            while i < w.len() && ranges.len() < MAX_WIDTH_RANGES {
                let Some(start) = w.get(i).and_then(|o| number(document, o)) else {
                    break;
                };
                let start = start.max(0.0) as u32;
                let next = w.get(i + 1);
                match (next, next.and_then(|o| array(document, o))) {
                    (_, Some(list)) => {
                        for (k, width) in list.iter().enumerate() {
                            if ranges.len() >= MAX_WIDTH_RANGES {
                                break;
                            }
                            let code = start.saturating_add(u32::try_from(k).unwrap_or(u32::MAX));
                            if let Some(width) = number(document, width) {
                                ranges.push((code, code, width));
                            }
                        }
                        i += 2;
                    }
                    (Some(last), None) => {
                        let last = number(document, last).map(|l| l.max(0.0) as u32);
                        let width = w.get(i + 2).and_then(|o| number(document, o));
                        if let (Some(last), Some(width)) = (last, width)
                            && last >= start
                        {
                            ranges.push((start, last, width));
                        }
                        i += 3;
                    }
                    (None, None) => break,
                }
            }
        }
        ranges.sort_by_key(|r| r.0);
        Some(FontMetrics {
            two_byte: true,
            ranges,
            default: Some(default),
        })
    }

    fn known(&self) -> bool {
        !self.ranges.is_empty() || self.default.is_some()
    }

    fn width(&self, code: u32) -> Option<f32> {
        let i = self.ranges.partition_point(|r| r.0 <= code);
        match i.checked_sub(1).and_then(|k| self.ranges.get(k)) {
            Some((_, last, width)) if code <= *last => Some(*width),
            _ => self.default,
        }
    }

    /// Advance of `bytes` in text space units before scaling (sum of widths / 1000, plus
    /// spacing), or `None` if a width is unknown.
    fn advance(
        &self,
        bytes: &[u8],
        size: f32,
        char_spacing: f32,
        word_spacing: f32,
    ) -> Option<f32> {
        if !self.known() {
            return None;
        }
        let mut total = 0.0f32;
        if self.two_byte {
            for pair in bytes.chunks(2) {
                let code = (u32::from(pair[0]) << 8) | u32::from(pair.get(1).copied().unwrap_or(0));
                total += self.width(code)? / 1000.0 * size + char_spacing;
            }
        } else {
            for &b in bytes {
                let space = if b == b' ' { word_spacing } else { 0.0 };
                total += self.width(u32::from(b))? / 1000.0 * size + char_spacing + space;
            }
        }
        Some(total)
    }
}

fn resolve<'a>(document: &'a Document, object: &'a Object) -> &'a Object {
    document.dereference(object).map_or(object, |(_, o)| o)
}

fn number(document: &Document, object: &Object) -> Option<f32> {
    match resolve(document, object) {
        Object::Integer(i) => Some(*i as f32),
        Object::Real(r) => Some(*r as f32),
        _ => None,
    }
}

fn array<'a>(document: &'a Document, object: &'a Object) -> Option<&'a Vec<Object>> {
    resolve(document, object).as_array().ok()
}

fn dictionary<'a>(document: &'a Document, object: &'a Object) -> Option<&'a Dictionary> {
    resolve(document, object).as_dict().ok()
}

// ------------------------------------------------------------------ lexer

#[derive(Debug, Clone, PartialEq)]
enum Operand {
    Number(f32),
    Name(Vec<u8>),
    Str(Vec<u8>),
    Array(Vec<Operand>),
    Dict(Vec<(Vec<u8>, Operand)>),
    Other,
}

enum Token<'a> {
    Number(f32),
    Name(Vec<u8>),
    Str(Vec<u8>),
    ArrayStart,
    ArrayEnd,
    DictStart,
    DictEnd,
    Keyword(&'a [u8]),
}

fn is_white(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\r' | b'\n' | b'\x0c' | b'\0')
}

fn is_delimiter(b: u8) -> bool {
    matches!(
        b,
        b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%'
    )
}

fn is_regular(b: u8) -> bool {
    !is_white(b) && !is_delimiter(b)
}

fn hex_value(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

struct Lexer<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Lexer<'a> {
    fn peek(&self) -> Option<u8> {
        self.data.get(self.pos).copied()
    }

    fn skip_space(&mut self) {
        while let Some(b) = self.peek() {
            if is_white(b) {
                self.pos += 1;
            } else if b == b'%' {
                while let Some(c) = self.peek() {
                    if c == b'\n' || c == b'\r' {
                        break;
                    }
                    self.pos += 1;
                }
            } else {
                break;
            }
        }
    }

    fn next(&mut self) -> Option<Token<'a>> {
        loop {
            self.skip_space();
            let b = self.peek()?;
            match b {
                b'(' => {
                    self.pos += 1;
                    return Some(Token::Str(self.literal()));
                }
                b'<' if self.data.get(self.pos + 1) == Some(&b'<') => {
                    self.pos += 2;
                    return Some(Token::DictStart);
                }
                b'<' => {
                    self.pos += 1;
                    return Some(Token::Str(self.hex()));
                }
                b'>' if self.data.get(self.pos + 1) == Some(&b'>') => {
                    self.pos += 2;
                    return Some(Token::DictEnd);
                }
                b'[' => {
                    self.pos += 1;
                    return Some(Token::ArrayStart);
                }
                b']' => {
                    self.pos += 1;
                    return Some(Token::ArrayEnd);
                }
                b'/' => {
                    self.pos += 1;
                    return Some(Token::Name(self.name()));
                }
                b'+' | b'-' | b'.' | b'0'..=b'9' => return Some(self.number_or_keyword()),
                _ if is_regular(b) => {
                    let start = self.pos;
                    while self.peek().is_some_and(is_regular) {
                        self.pos += 1;
                    }
                    return Some(Token::Keyword(self.data.get(start..self.pos)?));
                }
                // Stray `)`, `>`, `{` or `}`.
                _ => self.pos += 1,
            }
        }
    }

    fn number_or_keyword(&mut self) -> Token<'a> {
        let start = self.pos;
        while self.peek().is_some_and(is_regular) {
            self.pos += 1;
        }
        let text = self.data.get(start..self.pos).unwrap_or_default();
        match std::str::from_utf8(text)
            .ok()
            .and_then(|t| t.parse::<f32>().ok())
        {
            Some(n) if n.is_finite() => Token::Number(n),
            _ if text
                .iter()
                .all(|b| b.is_ascii_digit() || b"+-.".contains(b)) =>
            {
                Token::Number(0.0)
            }
            _ => Token::Keyword(text),
        }
    }

    fn name(&mut self) -> Vec<u8> {
        let mut out = Vec::new();
        while let Some(b) = self.peek() {
            if !is_regular(b) {
                break;
            }
            self.pos += 1;
            if b == b'#'
                && let (Some(h), Some(l)) = (
                    self.peek().and_then(hex_value),
                    self.data.get(self.pos + 1).copied().and_then(hex_value),
                )
            {
                out.push(h << 4 | l);
                self.pos += 2;
            } else {
                out.push(b);
            }
        }
        out
    }

    /// Literal string after its `(`: balanced parentheses, escapes, line continuations.
    fn literal(&mut self) -> Vec<u8> {
        let mut out = Vec::new();
        let mut depth = 0usize;
        while let Some(b) = self.peek() {
            self.pos += 1;
            match b {
                b'(' => {
                    depth += 1;
                    out.push(b);
                }
                b')' => {
                    if depth == 0 {
                        break;
                    }
                    depth -= 1;
                    out.push(b);
                }
                b'\\' => {
                    let Some(e) = self.peek() else { break };
                    self.pos += 1;
                    match e {
                        b'n' => out.push(b'\n'),
                        b'r' => out.push(b'\r'),
                        b't' => out.push(b'\t'),
                        b'b' => out.push(8),
                        b'f' => out.push(12),
                        b'\r' => {
                            if self.peek() == Some(b'\n') {
                                self.pos += 1;
                            }
                        }
                        b'\n' => {}
                        b'0'..=b'7' => {
                            let mut value = u32::from(e - b'0');
                            for _ in 0..2 {
                                match self.peek() {
                                    Some(d @ b'0'..=b'7') => {
                                        value = value * 8 + u32::from(d - b'0');
                                        self.pos += 1;
                                    }
                                    _ => break,
                                }
                            }
                            out.push((value & 0xff) as u8);
                        }
                        other => out.push(other),
                    }
                }
                _ => out.push(b),
            }
        }
        out
    }

    /// Hexadecimal string after its `<`.
    fn hex(&mut self) -> Vec<u8> {
        let mut out = Vec::new();
        let mut high: Option<u8> = None;
        while let Some(b) = self.peek() {
            self.pos += 1;
            if b == b'>' {
                break;
            }
            let Some(v) = hex_value(b) else { continue };
            match high.take() {
                Some(h) => out.push(h << 4 | v),
                None => high = Some(v),
            }
        }
        if let Some(h) = high {
            out.push(h << 4);
        }
        out
    }

    /// Skips the data of an inline image, after its `BI`: the dictionary up to `ID`, then the
    /// bytes up to an `EI` surrounded by white space.
    fn skip_inline_image(&mut self, sink: &mut Sink) {
        for _ in 0..MAX_INLINE_IMAGE_TOKENS {
            if sink.tick() {
                return;
            }
            match self.next() {
                None => return,
                Some(Token::Keyword(b"ID")) => break,
                Some(_) => {}
            }
        }
        // One white space byte follows `ID`.
        self.pos += 1;
        let rest = self.data.get(self.pos..).unwrap_or_default();
        let mut from = 0;
        while let Some(found) = memchr::memmem::find(rest.get(from..).unwrap_or_default(), b"EI") {
            let at = from + found;
            let before = at == 0 || rest.get(at - 1).copied().is_some_and(is_white);
            let after = rest
                .get(at + 2)
                .is_none_or(|b| is_white(*b) || is_delimiter(*b));
            if before && after {
                self.pos += at + 2;
                return;
            }
            from = at + 2;
        }
        self.pos = self.data.len();
    }

    /// Operand that starts with `token` (arrays and dictionaries read to their end).
    fn operand(&mut self, token: Token<'a>, depth: usize, sink: &mut Sink) -> Operand {
        match token {
            Token::Number(n) => Operand::Number(n),
            Token::Name(n) => Operand::Name(n),
            Token::Str(s) => Operand::Str(s),
            Token::ArrayStart if depth < MAX_NESTING => {
                let mut items = Vec::new();
                loop {
                    if sink.tick() {
                        break;
                    }
                    match self.next() {
                        None | Some(Token::ArrayEnd) => break,
                        Some(Token::DictEnd) => {}
                        Some(t) => {
                            let item = self.operand(t, depth + 1, sink);
                            if items.len() < MAX_ARRAY_ITEMS {
                                items.push(item);
                            }
                        }
                    }
                }
                Operand::Array(items)
            }
            Token::DictStart if depth < MAX_NESTING => {
                let mut entries = Vec::new();
                let mut key: Option<Vec<u8>> = None;
                loop {
                    if sink.tick() {
                        break;
                    }
                    match self.next() {
                        None | Some(Token::DictEnd) => break,
                        Some(Token::ArrayEnd) => {}
                        Some(t) => match (key.take(), t) {
                            (None, Token::Name(n)) => key = Some(n),
                            (None, t) => {
                                let _ = self.operand(t, depth + 1, sink);
                            }
                            (Some(k), t) => {
                                let value = self.operand(t, depth + 1, sink);
                                if entries.len() < MAX_ARRAY_ITEMS {
                                    entries.push((k, value));
                                }
                            }
                        },
                    }
                }
                Operand::Dict(entries)
            }
            Token::ArrayStart | Token::DictStart => {
                self.skip_nested(sink);
                Operand::Other
            }
            Token::ArrayEnd | Token::DictEnd | Token::Keyword(_) => Operand::Other,
        }
    }

    /// Skips nested arrays and dictionaries without keeping them (beyond [`MAX_NESTING`]).
    fn skip_nested(&mut self, sink: &mut Sink) {
        let mut depth = 1usize;
        while depth > 0 {
            if sink.tick() {
                return;
            }
            match self.next() {
                None => return,
                Some(Token::ArrayStart | Token::DictStart) => depth += 1,
                Some(Token::ArrayEnd | Token::DictEnd) => depth -= 1,
                Some(_) => {}
            }
        }
    }
}

// ------------------------------------------------------------------ text state

type Matrix = [f32; 6];
const IDENTITY: Matrix = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// `translate(tx, ty) × m`.
fn translate(m: &Matrix, tx: f32, ty: f32) -> Matrix {
    [
        m[0],
        m[1],
        m[2],
        m[3],
        tx * m[0] + ty * m[2] + m[4],
        tx * m[1] + ty * m[3] + m[5],
    ]
}

/// Marked content level: `Some` for a span with `/ActualText`.
struct Span {
    text: String,
    emitted: bool,
}

/// Text state of one page, kept across its content streams.
pub(crate) struct PageReader {
    tm: Matrix,
    tlm: Matrix,
    font: Option<usize>,
    size: f32,
    char_spacing: f32,
    word_spacing: f32,
    scale: f32,
    leading: f32,
    render_mode: i64,
    /// A positioning operator ran since the last text.
    moved: bool,
    /// Where the last text ended, when its widths are known.
    last_end: Option<(f32, f32)>,
    /// Baseline of the last text; `None` before the first text of the page.
    last_y: Option<f32>,
    /// The transformation matrix changed since the last text: positions are not comparable.
    ctm_changed: bool,
    marked: Vec<Option<Span>>,
}

impl PageReader {
    pub(crate) fn new() -> Self {
        PageReader {
            tm: IDENTITY,
            tlm: IDENTITY,
            font: None,
            size: 0.0,
            char_spacing: 0.0,
            word_spacing: 0.0,
            scale: 1.0,
            leading: 0.0,
            render_mode: 0,
            moved: false,
            last_end: None,
            last_y: None,
            ctm_changed: false,
            marked: Vec::new(),
        }
    }

    /// Reads one content stream of the page.
    pub(crate) fn read(&mut self, data: &[u8], fonts: &mut dyn Fonts, sink: &mut Sink) {
        let mut lexer = Lexer { data, pos: 0 };
        let mut operands: Vec<Operand> = Vec::new();
        loop {
            if sink.tick() {
                return;
            }
            let Some(token) = lexer.next() else {
                return;
            };
            match token {
                Token::Keyword(b"true" | b"false" | b"null") => operands.push(Operand::Other),
                Token::Keyword(b"BI") => {
                    lexer.skip_inline_image(sink);
                    operands.clear();
                }
                Token::Keyword(op) => {
                    self.operator(op, &operands, fonts, sink);
                    operands.clear();
                }
                Token::ArrayEnd | Token::DictEnd => {}
                token => {
                    let operand = lexer.operand(token, 0, sink);
                    if operands.len() >= MAX_OPERANDS {
                        operands.drain(..MAX_OPERANDS / 2);
                    }
                    operands.push(operand);
                }
            }
            if sink.stopped() {
                return;
            }
        }
    }

    /// End of the page: the `/ActualText` of spans left open is written.
    pub(crate) fn finish(&mut self, sink: &mut Sink) {
        while let Some(level) = self.marked.pop() {
            if let Some(span) = level
                && !span.emitted
            {
                sink.push_str(&span.text);
            }
        }
    }

    fn operator(
        &mut self,
        op: &[u8],
        operands: &[Operand],
        fonts: &mut dyn Fonts,
        sink: &mut Sink,
    ) {
        let num = |i: usize| -> f32 {
            let k = operands.len().wrapping_sub(i);
            match operands.get(k) {
                Some(Operand::Number(n)) => *n,
                _ => 0.0,
            }
        };
        match op {
            b"BT" => {
                self.tm = IDENTITY;
                self.tlm = IDENTITY;
                self.moved = true;
            }
            b"Tf" => {
                let name = match operands.len().checked_sub(2).and_then(|k| operands.get(k)) {
                    Some(Operand::Name(n)) => Some(n.as_slice()),
                    _ => None,
                };
                self.font = name.and_then(|n| fonts.select(n, sink));
                self.size = num(1);
            }
            b"Tc" => self.char_spacing = num(1),
            b"Tw" => self.word_spacing = num(1),
            b"Tz" => self.scale = num(1) / 100.0,
            b"TL" => self.leading = num(1),
            b"Tr" => self.render_mode = num(1) as i64,
            b"Td" => self.move_line(num(2), num(1)),
            b"TD" => {
                self.leading = -num(1);
                self.move_line(num(2), num(1));
            }
            b"Tm" => {
                self.tlm = [num(6), num(5), num(4), num(3), num(2), num(1)];
                self.tm = self.tlm;
                self.moved = true;
            }
            b"T*" => self.move_line(0.0, -self.leading),
            b"cm" => self.ctm_changed = true,
            b"Tj" => {
                if let Some(Operand::Str(s)) = operands.last() {
                    self.show(s, fonts, sink);
                }
            }
            b"'" => {
                self.move_line(0.0, -self.leading);
                if let Some(Operand::Str(s)) = operands.last() {
                    self.show(s, fonts, sink);
                }
            }
            b"\"" => {
                self.word_spacing = num(3);
                self.char_spacing = num(2);
                self.move_line(0.0, -self.leading);
                if let Some(Operand::Str(s)) = operands.last() {
                    self.show(s, fonts, sink);
                }
            }
            b"TJ" => {
                if let Some(Operand::Array(items)) = operands.last() {
                    for item in items {
                        match item {
                            Operand::Str(s) => self.show(s, fonts, sink),
                            Operand::Number(n) => {
                                let shift = -n / 1000.0 * self.size * self.scale;
                                self.tm = translate(&self.tm, shift, 0.0);
                                // Inside one `TJ` the text is contiguous: the adjustment moves
                                // the expected end with the text.
                                self.last_end = self.last_end.map(|_| (self.tm[4], self.tm[5]));
                                if -n > TJ_SPACE_THRESHOLD && !self.in_actual_text() {
                                    sink.space();
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
            b"BMC" => self.marked.push(None),
            b"BDC" => {
                let actual = match operands.last() {
                    Some(Operand::Dict(entries)) => entries.iter().find_map(|(k, v)| match v {
                        Operand::Str(s) if k == b"ActualText" => {
                            decode_text_string(&Object::String(s.clone(), StringFormat::Literal))
                                .ok()
                        }
                        _ => None,
                    }),
                    _ => None,
                };
                self.marked.push(actual.map(|text| Span {
                    text,
                    emitted: false,
                }));
            }
            b"EMC" => {
                if let Some(Some(span)) = self.marked.pop()
                    && !span.emitted
                {
                    sink.push_str(&span.text);
                }
            }
            _ => {}
        }
    }

    fn move_line(&mut self, tx: f32, ty: f32) {
        self.tlm = translate(&self.tlm, tx, ty);
        self.tm = self.tlm;
        self.moved = true;
    }

    fn in_actual_text(&self) -> bool {
        self.marked.iter().any(Option::is_some)
    }

    /// Font size in user space units (vertical scale of the text matrix).
    fn user_size(&self) -> f32 {
        let scale = self.tm[2].hypot(self.tm[3]);
        let size = (self.size * scale).abs();
        if size > 0.0 { size } else { 1.0 }
    }

    /// Separator before a text drawn at the current position.
    fn separate(&mut self, sink: &mut Sink) {
        if !self.moved && !self.ctm_changed {
            return;
        }
        let ctm_changed = std::mem::take(&mut self.ctm_changed);
        self.moved = false;
        let Some(last_y) = self.last_y else {
            return;
        };
        if ctm_changed {
            sink.newline();
            return;
        }
        let (x, y) = (self.tm[4], self.tm[5]);
        let size = self.user_size();
        if (y - last_y).abs() > size * 0.5 {
            sink.newline();
            return;
        }
        match self.last_end {
            Some((end, _)) => {
                let gap = x - end;
                if gap > size * 0.15 || gap < -size {
                    sink.space();
                }
            }
            None => sink.space(),
        }
    }

    fn show(&mut self, bytes: &[u8], fonts: &mut dyn Fonts, sink: &mut Sink) {
        self.separate(sink);
        let text = self.font.and_then(|f| fonts.decode(f, bytes));
        if let Some(text) = text.as_deref() {
            if self.render_mode == 3 && text.chars().any(|c| !c.is_whitespace()) {
                sink.mark_hidden();
            }
            match self.marked.iter_mut().rev().find_map(Option::as_mut) {
                Some(span) => {
                    if !span.emitted {
                        span.emitted = true;
                        let actual = std::mem::take(&mut span.text);
                        sink.push_str(&actual);
                    }
                }
                None => sink.push_str(text),
            }
        }
        let advance = self
            .font
            .and_then(|f| fonts.metrics(f))
            .and_then(|m| m.advance(bytes, self.size, self.char_spacing, self.word_spacing));
        self.last_y = Some(self.tm[5]);
        match advance {
            Some(advance) => {
                self.tm = translate(&self.tm, advance * self.scale, 0.0);
                self.last_end = Some((self.tm[4], self.tm[5]));
            }
            None => self.last_end = None,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    /// Fonts for tests: one font, bytes read as Latin-1, every glyph 500 units wide (or no
    /// widths).
    struct TestFonts {
        metrics: FontMetrics,
    }

    impl TestFonts {
        fn new(widths: bool) -> Self {
            let metrics = if widths {
                FontMetrics {
                    two_byte: false,
                    ranges: vec![(0, 255, 500.0)],
                    default: None,
                }
            } else {
                FontMetrics::default()
            };
            TestFonts { metrics }
        }
    }

    impl Fonts for TestFonts {
        fn select(&mut self, _name: &[u8], _sink: &mut Sink) -> Option<usize> {
            Some(0)
        }
        fn decode(&self, _font: usize, bytes: &[u8]) -> Option<String> {
            Some(bytes.iter().map(|b| char::from(*b)).collect())
        }
        fn metrics(&self, _font: usize) -> Option<&FontMetrics> {
            Some(&self.metrics)
        }
    }

    fn run_with(content: &str, widths: bool) -> (String, bool) {
        let mut sink = Sink::new(10_000, Instant::now() + Duration::from_secs(60));
        let mut reader = PageReader::new();
        reader.read(content.as_bytes(), &mut TestFonts::new(widths), &mut sink);
        reader.finish(&mut sink);
        let hidden = sink.hidden();
        (sink.finish().0, hidden)
    }

    fn run(content: &str) -> String {
        run_with(content, true).0
    }

    #[test]
    fn runs_that_touch_are_joined_and_gaps_give_spaces() {
        // 12 pt, 500 units per glyph: "ef" ends at 50 + 12 = 62.
        let content = "BT /F1 12 Tf 1 0 0 1 50 700 Tm (ef) Tj ET \
                       BT /F1 12 Tf 1 0 0 1 62 700 Tm (fi) Tj ET \
                       BT /F1 12 Tf 1 0 0 1 80 700 Tm (next) Tj ET \
                       BT /F1 12 Tf 1 0 0 1 50 680 Tm (line) Tj ET";
        assert_eq!(run(content), "effi next\nline");
    }

    #[test]
    fn without_widths_a_move_on_the_same_line_is_a_space() {
        let content = "BT /F1 12 Tf 50 700 Td (a) Tj 10 0 Td (b) Tj 0 -14 Td (c) Tj (d) Tj ET";
        assert_eq!(run_with(content, false).0, "a b\ncd");
    }

    #[test]
    fn actual_text_replaces_the_glyphs_of_a_ligature() {
        // The Quartz pattern: the ligature glyph is a run of its own inside an ActualText span.
        let content = "BT 12 0 0 12 50 735 Tm /TT1 1 Tf [ (e) -0.2 (f) ] TJ ET \
                       /Span << /ActualText (fi) >> BDC BT 12 0 0 12 62 735 Tm /TT1 1 Tf (\\336) Tj ET EMC \
                       BT 12 0 0 12 68 735 Tm /TT1 1 Tf [ (cient) ] TJ ET";
        assert_eq!(run(content), "efficient");
        let utf16 = "/Span << /ActualText <FEFF0066006C> >> BDC BT /F 1 Tf (x) Tj ET EMC";
        assert_eq!(run(utf16), "fl");
    }

    #[test]
    fn tj_adjustments_and_operators_quote() {
        let content = "BT /F1 10 Tf 12 TL [(Hello) -300 (World)] TJ (next) ' 1 2 (third) \" ET";
        assert_eq!(run(content), "Hello World\nnext\nthird");
    }

    #[test]
    fn invisible_text_is_kept_and_flagged() {
        assert_eq!(
            run_with("BT /F1 10 Tf (seen) Tj ET", true),
            ("seen".to_string(), false)
        );
        assert_eq!(
            run_with("BT /F1 10 Tf 3 Tr (secret) Tj ET", true),
            ("secret".to_string(), true)
        );
    }

    #[test]
    fn strings_escapes_hex_and_inline_images() {
        let content = "BT /F1 10 Tf (a\\(b\\) \\101\\\nc) Tj ET \
                       BI /W 4 /H 4 /CS /G ID \x01EI\x02(junk) Tj\nEI \
                       BT /F1 10 Tf 0 -20 Td <48 69 7> Tj ET % comment (no)\n";
        assert_eq!(run(content), "a(b) Ac\nHip");
    }

    #[test]
    fn hostile_nesting_and_operand_floods_are_bounded() {
        let mut content = "[".repeat(100_000);
        content.push_str(&"1 ".repeat(100_000));
        content.push_str("BT /F1 10 Tf (ok) Tj ET");
        assert_eq!(run(&content), "");
        let flood = format!("{} BT /F1 10 Tf (ok) Tj ET", "1 ".repeat(100_000));
        assert_eq!(run(&flood), "ok");
    }
}
