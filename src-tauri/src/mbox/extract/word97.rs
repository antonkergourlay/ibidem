//! Word files before 2007 (`.doc`): the text through the piece table of Word 97 and later, or the
//! single run of text of Word 6 and 95. Format: [MS-DOC], sections 2.4.1 and 2.5.1.
//!
//! Many files named `.doc` are RTF, HTML or a renamed `.docx`: read as what they are. Text marked
//! hidden and deleted revisions are not told apart from the rest.

use std::io::{Cursor, Read};

use mail_parser::decoders::charsets::Charset;

use super::sink::Sink;
use super::{ReadError, ReadResult, office, rtf, text};

/// Longest stream read: no more than the file itself.
const MAX_STREAM: u64 = super::MAX_INPUT_BYTES as u64;
/// First version of the format with a piece table (Word 97).
const WORD_97: u16 = 0x00C1;

/// Compound file signature.
pub(crate) const SIGNATURE: &[u8] = b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1";

type Compound<'a> = cfb::CompoundFile<Cursor<&'a [u8]>>;

pub(crate) fn read(bytes: &[u8], sink: &mut Sink) -> ReadResult {
    if !bytes.starts_with(SIGNATURE) {
        let head = bytes.trim_ascii_start();
        if head.starts_with(b"{\\rtf") {
            rtf::read(bytes, sink);
        } else if head.starts_with(b"PK\x03\x04") {
            return office::docx(bytes, sink);
        } else if head.starts_with(b"<") {
            text::html(bytes, sink);
        } else {
            return Err(ReadError("not a Word document".into()));
        }
        return Ok(());
    }
    check_tables(bytes)?;
    let mut file = cfb::CompoundFile::open(Cursor::new(bytes))?;
    let doc = stream(&mut file, "/WordDocument")?;
    let flags = u16_at(&doc, 0x0A)?;
    if flags & 0x0100 != 0 {
        return Err(ReadError("encrypted Word document".into()));
    }
    let mut out = Output {
        sink,
        fields: Vec::new(),
    };
    if u16_at(&doc, 0x02)? < WORD_97 {
        let (from, to) = (offset(&doc, 0x18)?, offset(&doc, 0x1C)?);
        out.legacy(doc.get(from..to).ok_or_else(broken)?);
        return Ok(());
    }
    let table = if flags & 0x0200 != 0 {
        "/1Table"
    } else {
        "/0Table"
    };
    let table = stream(&mut file, table)?;
    let (start, length) = (offset(&doc, 0x01A2)?, offset(&doc, 0x01A6)?);
    let clx = start
        .checked_add(length)
        .and_then(|end| table.get(start..end))
        .ok_or_else(broken)?;
    let pieces = piece_table(clx)?;
    // `n + 1` positions of 4 bytes, then `n` descriptors of 8 bytes.
    let n = pieces.len().saturating_sub(4) / 12;
    for i in 0..n {
        if out.sink.check_clock() {
            break;
        }
        let (from, to) = (offset(pieces, i * 4)?, offset(pieces, i * 4 + 4)?);
        let count = to.checked_sub(from).ok_or_else(broken)?;
        let place = offset(pieces, (n + 1) * 4 + i * 8 + 2)?;
        // Bit 30: one byte per character, at half the position.
        let one_byte = place & 0x4000_0000 != 0;
        let place = place & 0x3FFF_FFFF;
        let (start, length) = if one_byte {
            (place / 2, count)
        } else {
            (place, count * 2)
        };
        let Some(text) = start
            .checked_add(length)
            .and_then(|end| doc.get(start..end))
        else {
            out.sink.mark_truncated();
            continue;
        };
        if one_byte {
            out.legacy(text);
        } else {
            let units = text
                .as_chunks::<2>()
                .0
                .iter()
                .map(|u| u16::from_le_bytes(*u));
            for c in char::decode_utf16(units) {
                out.push(c.unwrap_or(char::REPLACEMENT_CHARACTER));
            }
        }
    }
    Ok(())
}

fn broken() -> ReadError {
    ReadError("damaged Word document".into())
}

/// Refuses a list of allocation tables much longer than the file needs: `cfb` loads every table
/// that the list names, even a hundred times the same one, so a small file could fill the memory.
fn check_tables(bytes: &[u8]) -> ReadResult {
    let shift = u16_at(bytes, 0x1E)?;
    if !matches!(shift, 9 | 12) {
        return Err(broken());
    }
    let size = 1usize << shift;
    let entries = size / 4;
    let tables = bytes.len() / size / entries + 1;
    let most = tables / (entries - 1) + 2;
    let mut next = offset(bytes, 0x44)?;
    for _ in 0..=most {
        // Above: the end of the list.
        if next >= 0xFFFF_FFFA {
            return Ok(());
        }
        let end = next.checked_add(2).and_then(|n| n.checked_mul(size));
        next = offset(bytes, end.ok_or_else(broken)? - 4)?;
    }
    Err(broken())
}

fn stream(file: &mut Compound<'_>, name: &str) -> Result<Vec<u8>, ReadError> {
    let mut out = Vec::new();
    file.open_stream(name)?
        .take(MAX_STREAM)
        .read_to_end(&mut out)?;
    Ok(out)
}

fn u16_at(bytes: &[u8], at: usize) -> Result<u16, ReadError> {
    let two = bytes.get(at..).and_then(|b| b.first_chunk::<2>());
    two.map(|b| u16::from_le_bytes(*b)).ok_or_else(broken)
}

fn offset(bytes: &[u8], at: usize) -> Result<usize, ReadError> {
    let four = bytes.get(at..).and_then(|b| b.first_chunk::<4>());
    four.and_then(|b| usize::try_from(u32::from_le_bytes(*b)).ok())
        .ok_or_else(broken)
}

/// The piece table inside a `Clx`, after the property modifiers.
fn piece_table(mut clx: &[u8]) -> Result<&[u8], ReadError> {
    loop {
        match clx.first() {
            Some(1) => {
                let skip = 3 + usize::from(u16_at(clx, 1)?);
                clx = clx.get(skip..).ok_or_else(broken)?;
            }
            Some(2) => {
                let length = offset(clx, 1)?;
                return clx
                    .get(5..)
                    .and_then(|b| b.get(..length))
                    .ok_or_else(broken);
            }
            _ => return Err(broken()),
        }
    }
}

struct Output<'a> {
    sink: &'a mut Sink,
    /// Fields being read, true while in their code (`HYPERLINK …`), which the reader does not see.
    fields: Vec<bool>,
}

impl Output<'_> {
    /// Text of one byte per character.
    fn legacy(&mut self, bytes: &[u8]) {
        match Charset::from_label(b"windows-1252") {
            Some(charset) => charset.decode(bytes).chars().for_each(|c| self.push(c)),
            None => bytes.iter().for_each(|b| self.push(char::from(*b))),
        }
    }

    fn push(&mut self, c: char) {
        if self.sink.tick() {
            return;
        }
        match c {
            '\u{13}' => self.fields.push(true),
            '\u{14}' => {
                if let Some(code) = self.fields.last_mut() {
                    *code = false;
                }
            }
            '\u{15}' => {
                self.fields.pop();
            }
            _ if self.fields.contains(&true) => {}
            // End of a table cell, line break, page break, column break, hard hyphen.
            '\u{07}' => self.sink.push_char('\t'),
            '\u{0B}' | '\u{0C}' | '\u{0E}' => self.sink.push_char('\n'),
            '\u{1E}' => self.sink.push_char('-'),
            c => self.sink.push_char(c),
        }
    }
}
