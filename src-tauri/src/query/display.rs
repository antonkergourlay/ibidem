//! Readable re-printing of the AST (debugging, snapshot tests).
//!
//! Compact S-expression form:
//! - `ALL` (MatchAll), `(and …)`, `(or …)`, `(not …)`;
//! - `field:value` for text (`any:foo`, `from:"john doe"`, `subject:rapp*`);
//! - `has:attachment`, `thread:<id>`, `tag:<name>`, `folder:<name>`, `ids[1,2]`;
//! - `date>=2024-01-01T00:00:00Z`, `date<…`, `date[A,B)` (UTC instants);
//! - `size>N`, `size<N`, `size(>N,<M)` (bytes).

use std::fmt;

use super::{Node, Term, TextField};

impl TextField {
    /// Field name as used in the readable form (`any`, `from`, …).
    pub fn as_str(self) -> &'static str {
        match self {
            TextField::Any => "any",
            TextField::From => "from",
            TextField::To => "to",
            TextField::Cc => "cc",
            TextField::Bcc => "bcc",
            TextField::Subject => "subject",
            TextField::Body => "body",
            TextField::Filename => "filename",
            TextField::Label => "label",
            TextField::Attachment => "attachment",
        }
    }
}

impl fmt::Display for Term {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Term::Word(w) => f.write_str(w),
            Term::Phrase(p) => write_quoted(f, p),
            Term::Prefix(p) => write!(f, "{p}*"),
        }
    }
}

fn write_quoted(f: &mut fmt::Formatter<'_>, s: &str) -> fmt::Result {
    f.write_str("\"")?;
    for c in s.chars() {
        if c == '"' || c == '\\' {
            f.write_str("\\")?;
        }
        write!(f, "{c}")?;
    }
    f.write_str("\"")
}

/// `op:value`, with the value quoted if it contains a space or a quotation mark.
fn write_raw_value(f: &mut fmt::Formatter<'_>, op: &str, value: &str) -> fmt::Result {
    write!(f, "{op}:")?;
    if value.chars().any(|c| c.is_whitespace() || c == '"') {
        write_quoted(f, value)
    } else {
        f.write_str(value)
    }
}

fn write_ts(f: &mut fmt::Formatter<'_>, ts: i64) -> fmt::Result {
    match chrono::DateTime::from_timestamp(ts, 0) {
        Some(dt) => write!(f, "{}", dt.format("%Y-%m-%dT%H:%M:%SZ")),
        None => write!(f, "@{ts}"),
    }
}

fn write_list(f: &mut fmt::Formatter<'_>, op: &str, children: &[Node]) -> fmt::Result {
    write!(f, "({op}")?;
    for c in children {
        write!(f, " {c}")?;
    }
    f.write_str(")")
}

impl fmt::Display for Node {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Node::MatchAll => f.write_str("ALL"),
            Node::And(children) => write_list(f, "and", children),
            Node::Or(children) => write_list(f, "or", children),
            Node::Not(inner) => write!(f, "(not {inner})"),
            Node::Text { field, term } => write!(f, "{}:{term}", field.as_str()),
            Node::HasAttachment => f.write_str("has:attachment"),
            Node::Thread(id) => write_raw_value(f, "thread", id),
            Node::Tag(name) => write_raw_value(f, "tag", name),
            Node::Folder(name) => write_raw_value(f, "folder", name),
            Node::IdSet(ids) => {
                f.write_str("ids[")?;
                for (i, id) in ids.iter().enumerate() {
                    if i > 0 {
                        f.write_str(",")?;
                    }
                    write!(f, "{id}")?;
                }
                f.write_str("]")
            }
            Node::DateRange { from, to } => match (from, to) {
                (Some(a), Some(b)) => {
                    f.write_str("date[")?;
                    write_ts(f, *a)?;
                    f.write_str(",")?;
                    write_ts(f, *b)?;
                    f.write_str(")")
                }
                (Some(a), None) => {
                    f.write_str("date>=")?;
                    write_ts(f, *a)
                }
                (None, Some(b)) => {
                    f.write_str("date<")?;
                    write_ts(f, *b)
                }
                (None, None) => f.write_str("date(any)"),
            },
            Node::SizeRange {
                larger_than,
                smaller_than,
            } => match (larger_than, smaller_than) {
                (Some(a), Some(b)) => write!(f, "size(>{a},<{b})"),
                (Some(a), None) => write!(f, "size>{a}"),
                (None, Some(b)) => write!(f, "size<{b}"),
                (None, None) => f.write_str("size(any)"),
            },
        }
    }
}
