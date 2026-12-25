//! Tolerant lexer: splits the query into tokens without ever failing.
//!
//! Rules:
//! - separators: whitespace (Unicode, non-breaking included), `(` `)` `{` `}` `|` and quotes;
//! - phrases between straight or typographic quotes (`"…"`, `“…”`, `« … »`, `„…“`);
//!   unclosed quotes → the phrase runs to the end (warning);
//! - `field:` recognised (case-insensitive) → `Field` token; the value immediately following
//!   it (no space) is read as is: `from:-x`, `subject:OR`, `from:a:b`;
//! - `-` at the start of a token followed by a term → negation; lone `-` → ignored;
//! - `OR` (uppercase only, like Gmail) and `|` → disjunction; `AND` → ignored;
//! - a colon without a known operator stays in the word (`http://x`, `12:30`); if the prefix
//!   looks like an operator (letters only), a warning is emitted.

use super::{AnnotationOperator, TextField, Warning, Warnings};
use crate::messages::WarningCode;

/// Recognised operator (`field:`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Op {
    Text(TextField),
    Has,
    Is,
    In,
    Before,
    After,
    OlderThan,
    NewerThan,
    Larger,
    Smaller,
    Thread,
    Tag,
    Folder,
}

impl Op {
    /// `name` must already be lowercase.
    fn from_name(name: &str) -> Option<Op> {
        Some(match name {
            "from" => Op::Text(TextField::From),
            "to" => Op::Text(TextField::To),
            "cc" => Op::Text(TextField::Cc),
            "bcc" => Op::Text(TextField::Bcc),
            "subject" => Op::Text(TextField::Subject),
            "body" => Op::Text(TextField::Body),
            "filename" => Op::Text(TextField::Filename),
            "label" => Op::Text(TextField::Label),
            "attachment" => Op::Text(TextField::Attachment),
            "has" => Op::Has,
            "is" => Op::Is,
            "in" => Op::In,
            "before" => Op::Before,
            "after" => Op::After,
            "older_than" => Op::OlderThan,
            "newer_than" => Op::NewerThan,
            "larger" => Op::Larger,
            "smaller" => Op::Smaller,
            "thread" => Op::Thread,
            "tag" => Op::Tag,
            "folder" => Op::Folder,
            _ => return None,
        })
    }

    /// Operator name as written by the user (without `:`).
    pub(super) fn name(self) -> &'static str {
        match self {
            Op::Text(field) => field.as_str(),
            Op::Has => "has",
            Op::Is => "is",
            Op::In => "in",
            Op::Before => "before",
            Op::After => "after",
            Op::OlderThan => "older_than",
            Op::NewerThan => "newer_than",
            Op::Larger => "larger",
            Op::Smaller => "smaller",
            Op::Thread => "thread",
            Op::Tag => "tag",
            Op::Folder => "folder",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Token {
    /// Raw word (original case).
    Word(String),
    /// Content of a phrase, without quotes, edge spaces removed.
    Phrase(String),
    Field(Op),
    Or,
    Not,
    LParen,
    RParen,
    LBrace,
    RBrace,
}

const OPEN_QUOTES: [char; 4] = ['"', '“', '«', '„'];
const CLOSE_QUOTES: [char; 4] = ['"', '”', '»', '“'];

fn is_quote(c: char) -> bool {
    OPEN_QUOTES.contains(&c) || CLOSE_QUOTES.contains(&c)
}

fn is_delimiter(c: char) -> bool {
    c.is_whitespace() || matches!(c, '(' | ')' | '{' | '}' | '|') || is_quote(c)
}

/// Does the prefix before `:` look like an operator (but an unknown one)?
fn looks_like_unknown_operator(name: &str, rest: &str) -> bool {
    !name.is_empty()
        && name.chars().all(|c| c.is_ascii_alphabetic() || c == '_')
        && !rest.is_empty()
        && !rest.starts_with("//")
}

pub(super) fn tokenize(input: &str, warnings: &mut Warnings) -> Vec<Token> {
    let chars: Vec<char> = input.chars().collect();
    let len = chars.len();
    let mut tokens = Vec::new();
    let mut i = 0;
    // True when the current token immediately follows a `field:` (it is its value).
    let mut value_mode = false;

    'outer: while i < len {
        let c = chars[i];
        if c.is_whitespace() {
            value_mode = false;
            i += 1;
            continue;
        }
        let in_value = std::mem::take(&mut value_mode);
        match c {
            '(' => tokens.push(Token::LParen),
            ')' => tokens.push(Token::RParen),
            '{' => tokens.push(Token::LBrace),
            '}' => tokens.push(Token::RBrace),
            '|' => tokens.push(Token::Or),
            c if OPEN_QUOTES.contains(&c) => {
                let start = i + 1;
                let end = chars[start..]
                    .iter()
                    .position(|ch| CLOSE_QUOTES.contains(ch))
                    .map(|p| start + p);
                let content_end = end.unwrap_or(len);
                if end.is_none() {
                    warnings.push(Warning::new(WarningCode::UnclosedQuotes, []));
                }
                let content: String = chars[start..content_end].iter().collect();
                tokens.push(Token::Phrase(content.trim().to_string()));
                i = end.map_or(len, |e| e + 1);
                continue;
            }
            // Orphan closing quote: ignored.
            c if CLOSE_QUOTES.contains(&c) => {}
            '-' if !in_value => {
                let negates = chars.get(i + 1).is_some_and(|&n| {
                    !n.is_whitespace() && !matches!(n, ')' | '}' | '|' | '”' | '»')
                });
                if negates {
                    tokens.push(Token::Not);
                }
            }
            _ => {
                let start = i;
                let mut colon: Option<usize> = None;
                while i < len && !is_delimiter(chars[i]) {
                    if chars[i] == ':' && !in_value && colon.is_none() {
                        colon = Some(i);
                        let name: String = chars[start..i].iter().collect();
                        if let Some(op) = Op::from_name(&name.to_lowercase()) {
                            tokens.push(Token::Field(op));
                            value_mode = true;
                            i += 1;
                            continue 'outer;
                        }
                    }
                    i += 1;
                }
                let word: String = chars[start..i].iter().collect();
                if in_value {
                    tokens.push(Token::Word(word));
                    continue;
                }
                match word.as_str() {
                    "OR" => tokens.push(Token::Or),
                    "AND" => {}
                    _ => {
                        if let Some(colon) = colon {
                            let name: String = chars[start..colon].iter().collect();
                            let rest: String = chars[colon + 1..i].iter().collect();
                            if looks_like_unknown_operator(&name, &rest) {
                                warnings.push(Warning::new(
                                    WarningCode::UnknownOperator,
                                    [("op", name)],
                                ));
                            }
                        }
                        tokens.push(Token::Word(word));
                    }
                }
                continue;
            }
        }
        i += 1;
    }
    tokens
}

/// See [`super::rename_annotation_term`]. Same walk as [`tokenize`] (same delimiters, phrases
/// and operator values), but keeps the position of the values to replace.
pub(super) fn rename_annotation_term(
    input: &str,
    operator: AnnotationOperator,
    old: &str,
    new: &str,
) -> Option<String> {
    let wanted_op = match operator {
        AnnotationOperator::Tag => Op::Tag,
        AnnotationOperator::Folder => Op::Folder,
    };
    let wanted = old.trim().to_lowercase();
    let chars: Vec<char> = input.chars().collect();
    let len = chars.len();
    // `[start, end)` ranges (in characters) of the values to replace.
    let mut spans: Vec<(usize, usize)> = Vec::new();
    let mut i = 0;
    while i < len {
        let c = chars[i];
        if c.is_whitespace() || is_delimiter(c) && !OPEN_QUOTES.contains(&c) {
            i += 1;
            continue;
        }
        if OPEN_QUOTES.contains(&c) {
            i = phrase_end(&chars, i);
            continue;
        }
        // Word (possibly a `field:` immediately followed by its value).
        let start = i;
        let mut field: Option<Op> = None;
        while i < len && !is_delimiter(chars[i]) {
            if chars[i] == ':' {
                let name: String = chars[start..i].iter().collect();
                let name = name.trim_start_matches('-').to_lowercase();
                field = Op::from_name(&name);
                i += 1;
                break;
            }
            i += 1;
        }
        let Some(op) = field else {
            // Word without a recognised operator: any colon stays in the word.
            while i < len && !is_delimiter(chars[i]) {
                i += 1;
            }
            continue;
        };
        // Value: a phrase, or a word read as is (colons included) up to the delimiter.
        let value_start = i;
        let (value, value_end) = match chars.get(i) {
            Some(q) if OPEN_QUOTES.contains(q) => {
                let end = phrase_end(&chars, i);
                let close = if end > i + 1 && end <= len && CLOSE_QUOTES.contains(&chars[end - 1]) {
                    end - 1
                } else {
                    end
                };
                (
                    chars[i + 1..close.max(i + 1)].iter().collect::<String>(),
                    end,
                )
            }
            _ => {
                while i < len && !is_delimiter(chars[i]) {
                    i += 1;
                }
                (chars[value_start..i].iter().collect::<String>(), i)
            }
        };
        i = value_end;
        if op == wanted_op && !value.trim().is_empty() && value.trim().to_lowercase() == wanted {
            spans.push((value_start, value_end));
        }
    }
    if spans.is_empty() {
        return None;
    }
    let mut out = String::with_capacity(input.len() + new.len() + 2);
    let mut last = 0;
    for (start, end) in spans {
        out.extend(&chars[last..start]);
        out.push('"');
        out.push_str(new.trim());
        out.push('"');
        last = end;
    }
    out.extend(&chars[last..]);
    Some(out)
}

/// Position following the phrase opened at `open` (closing quote included; end of the query
/// if it is not closed).
fn phrase_end(chars: &[char], open: usize) -> usize {
    chars[open + 1..]
        .iter()
        .position(|ch| CLOSE_QUOTES.contains(ch))
        .map_or(chars.len(), |p| open + 1 + p + 1)
}
