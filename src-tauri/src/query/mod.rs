//! Gmail-style query language → AST.
//!
//! Full grammar and semantics: `docs/superpowers/specs/2026-12-01-mbox-viewer-design.md` §5.
//! The parser never returns an error: it produces the best possible `Query` plus structured
//! `warnings` (stable code, params, English text) for whatever was ignored or reinterpreted.

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::messages::WarningCode;

mod display;
mod lexer;
mod parser;
mod values;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextField {
    /// Free text: subject, sender, recipients, body, attachment names, and (with a low boost)
    /// the text extracted from the attachments.
    Any,
    From,
    To,
    Cc,
    Bcc,
    Subject,
    Body,
    Filename,
    Label,
    /// `attachment:`: text extracted from the attachments (PDF, Office, OpenDocument, text…).
    Attachment,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Term {
    /// A word (already lowercase, not folded: the index tokenizer takes care of that).
    Word(String),
    /// Exact phrase between quotes (raw text, not tokenized).
    Phrase(String),
    /// Prefix (`rapp*`).
    Prefix(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Node {
    And(Vec<Node>),
    Or(Vec<Node>),
    Not(Box<Node>),
    Text {
        field: TextField,
        term: Term,
    },
    HasAttachment,
    /// Bounds in Unix seconds, UTC: `from` inclusive, `to` exclusive.
    DateRange {
        from: Option<i64>,
        to: Option<i64>,
    },
    /// Size in bytes: `larger_than` strict (>), `smaller_than` strict (<).
    SizeRange {
        larger_than: Option<u64>,
        smaller_than: Option<u64>,
    },
    /// `thread:<id>`: exact thread identifier.
    Thread(String),
    /// `tag:<name>`: tag name (annotation layer), raw value, not folded (trimmed).
    /// Resolved by the state layer into [`Node::IdSet`] before the search.
    Tag(String),
    /// `folder:<name>`: virtual folder name, raw value, not folded (trimmed).
    /// Resolved by the state layer into [`Node::IdSet`] before the search.
    Folder(String),
    /// Explicit set of message identifiers (`MessageSummary.id`); empty = no result. Never
    /// produced by the parser.
    IdSet(Vec<u64>),
    /// Empty query: everything.
    MatchAll,
}

/// Search warning (`Query.warnings`, `SearchResponse.warnings`): stable `code` and `params`
/// (`docs/messages.md`, translated by the UI) and the English `message` (fallback, logs).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Warning {
    pub code: String,
    pub params: BTreeMap<String, String>,
    pub message: String,
}

impl Warning {
    /// Warning with a dedicated code; the message is rendered from the template of the code.
    pub fn new<const N: usize>(code: WarningCode, params: [(&str, String); N]) -> Self {
        let params = crate::messages::params(params);
        Warning {
            code: code.as_str().to_string(),
            message: code.render(&params),
            params,
        }
    }

    /// Warning without a dedicated code (`other`): free English message, no params.
    pub fn other(message: impl Into<String>) -> Self {
        Warning {
            code: WarningCode::Other.as_str().to_string(),
            params: BTreeMap::new(),
            message: message.into(),
        }
    }
}

impl fmt::Display for Warning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

/// Appends `warning` unless an identical one is already there. Identity is `(code, params)`;
/// the message is part of it too, which only matters for `other` (the message of a coded
/// warning is a function of its code and params).
pub fn push_warning(warnings: &mut Vec<Warning>, warning: Warning) {
    if !warnings.contains(&warning) {
        warnings.push(warning);
    }
}

/// `warnings` followed by those of `more` that are not already there.
pub fn merge_warnings(warnings: &[Warning], more: &[Warning]) -> Vec<Warning> {
    let mut out = warnings.to_vec();
    for w in more {
        push_warning(&mut out, w.clone());
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Query {
    pub root: Node,
    /// Positive text terms (words/phrases/prefixes, all fields) for highlighting in the UI.
    pub highlight_terms: Vec<String>,
    pub warnings: Vec<Warning>,
}

/// Time zone in which `before:` / `after:` interpret midnight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateZone {
    /// Fixed offset in seconds (local time − UTC, e.g. +3600 for UTC+1).
    Fixed(i32),
    /// Machine time zone: the offset is the one **in effect on the requested date**
    /// (summer / winter time), not today's.
    Local,
}

/// Context for resolving relative and local dates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParseContext {
    /// Current instant (Unix seconds, UTC) for `older_than:` / `newer_than:`.
    pub now: i64,
    /// Time zone of the `before:` / `after:` bounds.
    pub zone: DateZone,
}

impl ParseContext {
    /// Context based on the machine clock and local time zone.
    pub fn local() -> Self {
        ParseContext {
            now: chrono::Utc::now().timestamp(),
            zone: DateZone::Local,
        }
    }
}

/// Annotation-layer operator designating a name (`tag:` or `folder:`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnnotationOperator {
    Tag,
    Folder,
}

/// Rewrites the `tag:<old>` / `folder:<old>` terms (according to `operator`; case and edge
/// spaces ignored, like name resolution) into `tag:"<new>"` / `folder:"<new>"`, following the
/// lexer rules (phrases, values of other operators, negation and parentheses preserved).
/// `None` if no term designates `old`. Keeps the stored folder queries valid when a tag or a
/// folder is renamed.
pub fn rename_annotation_term(
    query: &str,
    operator: AnnotationOperator,
    old: &str,
    new: &str,
) -> Option<String> {
    lexer::rename_annotation_term(query, operator, old, new)
}

/// Parses `input` with the local context (machine clock + time zone).
pub fn parse(input: &str) -> Query {
    parse_with(input, &ParseContext::local())
}

/// Maximum number of warnings returned (duplicates are merged).
const MAX_WARNINGS: usize = 20;

/// Deduplicated (see [`push_warning`]) and bounded warnings.
#[derive(Debug, Default)]
struct Warnings(Vec<Warning>);

impl Warnings {
    fn push(&mut self, warning: Warning) {
        if self.0.len() < MAX_WARNINGS {
            push_warning(&mut self.0, warning);
        }
    }
}

/// Parses `input` with an explicit context (deterministic tests).
pub fn parse_with(input: &str, ctx: &ParseContext) -> Query {
    let mut warnings = Warnings::default();
    let tokens = lexer::tokenize(input, &mut warnings);
    let root = parser::parse_tokens(tokens, ctx, &mut warnings);
    let highlight_terms = parser::highlight_terms(&root);
    Query {
        root,
        highlight_terms,
        warnings: warnings.0,
    }
}
