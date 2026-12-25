//! RTF: a small iterative reader (no recursion) keeping the document text.
//!
//! Groups are tracked on an explicit stack bounded by [`MAX_DEPTH`]; destinations that hold no
//! document text (font and color tables, style sheets, pictures, `\*` destinations…) are
//! skipped. `\'hh` bytes are read as windows-1252, `\uN` as a Unicode code unit (UTF-16
//! surrogate pairs joined) followed by `\ucN` fallback characters that are skipped.

use mail_parser::decoders::charsets::Charset;

use super::sink::Sink;

/// Maximum group depth tracked; deeper groups inherit the state of the deepest tracked one.
const MAX_DEPTH: usize = 512;

/// Destinations whose content is not document text.
const SKIPPED_DESTINATIONS: &[&str] = &[
    "fonttbl",
    "colortbl",
    "stylesheet",
    "info",
    "pict",
    "object",
    "fldinst",
    "themedata",
    "colorschememapping",
    "datastore",
    "latentstyles",
    "listtable",
    "listoverridetable",
    "rsidtbl",
    "generator",
    "xmlnstbl",
    "mmathPr",
    "filetbl",
    "revtbl",
    "pgdsctbl",
    "header",
    "footer",
    "headerl",
    "headerr",
    "headerf",
    "footerl",
    "footerr",
    "footerf",
    "bkmkstart",
    "bkmkend",
];

#[derive(Debug, Clone, Copy)]
struct State {
    skip: bool,
    /// Fallback characters to skip after `\uN`.
    uc: usize,
}

struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
    stack: Vec<State>,
    state: State,
    /// Fallback characters still to skip.
    pending_skip: usize,
    /// High surrogate waiting for its low half.
    high_surrogate: Option<u16>,
    windows_1252: Option<Charset>,
}

pub(crate) fn read(bytes: &[u8], sink: &mut Sink) {
    let mut reader = Reader {
        bytes,
        pos: 0,
        stack: Vec::new(),
        state: State { skip: false, uc: 1 },
        pending_skip: 0,
        high_surrogate: None,
        windows_1252: Charset::from_label(b"windows-1252"),
    };
    reader.run(sink);
}

impl Reader<'_> {
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn run(&mut self, sink: &mut Sink) {
        while let Some(byte) = self.peek() {
            if sink.tick() {
                return;
            }
            self.pos += 1;
            match byte {
                b'{' => {
                    if self.stack.len() < MAX_DEPTH {
                        self.stack.push(self.state);
                    }
                }
                b'}' => {
                    if let Some(previous) = self.stack.pop() {
                        self.state = previous;
                    }
                    self.pending_skip = 0;
                }
                b'\\' => self.control(sink),
                b'\r' | b'\n' => {}
                other => self.text_byte(other, sink),
            }
        }
    }

    /// Text byte of the document (plain or `\'hh`).
    fn text_byte(&mut self, byte: u8, sink: &mut Sink) {
        if self.pending_skip > 0 {
            self.pending_skip -= 1;
            return;
        }
        if self.state.skip {
            return;
        }
        if byte.is_ascii() {
            sink.push_char(char::from(byte));
        } else if let Some(charset) = self.windows_1252 {
            sink.push_str(&charset.decode(&[byte]));
        }
    }

    fn emit(&mut self, c: char, sink: &mut Sink) {
        if !self.state.skip {
            sink.push_char(c);
        }
    }

    fn control(&mut self, sink: &mut Sink) {
        let Some(next) = self.peek() else {
            return;
        };
        if !next.is_ascii_alphabetic() {
            self.pos += 1;
            match next {
                b'\'' => {
                    let hex = self.bytes.get(self.pos..self.pos + 2);
                    let value = hex
                        .and_then(|h| std::str::from_utf8(h).ok())
                        .and_then(|h| u8::from_str_radix(h, 16).ok());
                    if let Some(value) = value {
                        self.pos += 2;
                        self.text_byte(value, sink);
                    }
                }
                b'*' => self.state.skip = true,
                b'~' => self.emit(' ', sink),
                b'_' => self.emit('-', sink),
                b'\n' | b'\r' => self.emit('\n', sink),
                b'\\' | b'{' | b'}' => self.text_byte(next, sink),
                _ => {}
            }
            return;
        }
        let start = self.pos;
        while self.peek().is_some_and(|b| b.is_ascii_alphabetic()) && self.pos - start < 32 {
            self.pos += 1;
        }
        let word = std::str::from_utf8(self.bytes.get(start..self.pos).unwrap_or_default())
            .unwrap_or_default()
            .to_string();
        let mut param: Option<i32> = None;
        let negative = self.peek() == Some(b'-');
        if negative {
            self.pos += 1;
        }
        let digits_start = self.pos;
        while self.peek().is_some_and(|b| b.is_ascii_digit()) && self.pos - digits_start < 10 {
            self.pos += 1;
        }
        if self.pos > digits_start {
            param = std::str::from_utf8(self.bytes.get(digits_start..self.pos).unwrap_or_default())
                .ok()
                .and_then(|d| d.parse::<i64>().ok())
                .map(|v| if negative { -v } else { v })
                .and_then(|v| i32::try_from(v).ok());
        }
        if self.peek() == Some(b' ') {
            self.pos += 1;
        }
        self.word(&word, param, sink);
    }

    fn word(&mut self, word: &str, param: Option<i32>, sink: &mut Sink) {
        if SKIPPED_DESTINATIONS.contains(&word) {
            self.state.skip = true;
            return;
        }
        match word {
            "par" | "line" | "sect" | "page" | "row" => {
                if !self.state.skip {
                    sink.newline();
                }
            }
            "tab" | "cell" => {
                if !self.state.skip {
                    sink.tab();
                }
            }
            "uc" => self.state.uc = param.and_then(|p| usize::try_from(p).ok()).unwrap_or(1),
            "u" => {
                if let Some(p) = param {
                    // Signed 16-bit value: negative numbers stand for code units above 32767.
                    let unit = u16::try_from(if p < 0 { p + 65_536 } else { p }).unwrap_or(0xFFFD);
                    self.unicode_unit(unit, sink);
                    self.pending_skip = self.state.uc;
                }
            }
            "emdash" | "endash" => self.emit('-', sink),
            "lquote" | "rquote" => self.emit('\'', sink),
            "ldblquote" | "rdblquote" => self.emit('"', sink),
            "bullet" => self.emit('*', sink),
            _ => {}
        }
    }

    fn unicode_unit(&mut self, unit: u16, sink: &mut Sink) {
        if (0xD800..0xDC00).contains(&unit) {
            self.high_surrogate = Some(unit);
            return;
        }
        let units: Vec<u16> = match self.high_surrogate.take() {
            Some(high) if (0xDC00..0xE000).contains(&unit) => vec![high, unit],
            _ => vec![unit],
        };
        for c in char::decode_utf16(units) {
            self.emit(c.unwrap_or(char::REPLACEMENT_CHARACTER), sink);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    fn text(rtf: &[u8]) -> String {
        let mut sink = Sink::new(10_000, Instant::now() + Duration::from_secs(60));
        read(rtf, &mut sink);
        sink.finish().0
    }

    #[test]
    fn skips_tables_and_ignorable_destinations() {
        let rtf =
            b"{\\rtf1{\\fonttbl{\\f0 Arial;}}{\\*\\unknown hidden}Hello \\b world\\b0.\\par Next}";
        assert_eq!(text(rtf), "Hello world.\nNext");
    }

    #[test]
    fn hex_unicode_and_surrogate_pairs() {
        assert_eq!(
            text(b"{\\rtf1 caf\\'e9 \\u8364? \\u-10179?\\u-8704?}"),
            "caf\u{e9} \u{20ac} \u{1f600}"
        );
        assert_eq!(text(b"{\\rtf1 \\uc2\\u233XYz}"), "\u{e9}z");
    }

    #[test]
    fn unbalanced_and_deep_groups_do_not_fail() {
        let deep = format!("{}x{}", "{".repeat(10_000), "}".repeat(20_000));
        assert_eq!(text(deep.as_bytes()), "x");
        assert_eq!(text(b"\\"), "");
        assert_eq!(text(b"{\\rtf1 \\'z"), "z");
    }
}
