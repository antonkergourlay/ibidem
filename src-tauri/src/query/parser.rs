//! Syntax analysis: tokens → `Node` AST.
//!
//! Effective grammar (tolerant, no error possible):
//!
//! ```text
//! sequence := or_expr*                       -- implicit AND; `AND` already removed by the lexer
//! or_expr  := unary ( ('OR' | '|') unary )*
//! unary    := '-'* atom                      -- parity of the `-`: `--a` = `a`
//! atom     := '(' sequence ')' | '{' or_expr* '}' | field ':' value | phrase | word
//! value    := '(' sequence ')' | '{' or_expr* '}' | phrase | word
//! ```
//!
//! **Precedence: `OR` binds tighter than the implicit AND**, like Gmail:
//! `a b OR c d` = `a AND (b OR c) AND d` (not `(a b) OR (c d)`). This deliberately departs
//! from the indicative grammar of spec §5, matching Gmail's actual behaviour.
//!
//! In a value group (`from:(a b)`, `is:{unread starred}`), bare terms take the operator of the
//! group; explicit inner operators keep their own.
//!
//! Nesting depth is bounded by [`MAX_DEPTH`]: beyond it, groups are flattened (warning), so
//! there is no unbounded recursion on arbitrary input.

use std::collections::HashSet;
use std::iter::Peekable;
use std::vec::IntoIter;

use super::lexer::{Op, Token};
use super::values::{parse_date_start, parse_relative_secs, parse_size};
use super::{Node, ParseContext, Term, TextField, Warning, Warnings};
use crate::messages::WarningCode;

const MAX_DEPTH: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Group {
    Paren,
    Brace,
}

impl Group {
    fn closes(self, tok: &Token) -> bool {
        matches!(
            (self, tok),
            (Group::Paren, Token::RParen) | (Group::Brace, Token::RBrace)
        )
    }
}

/// Raw value of a term or an operator.
enum Value {
    Word(String),
    Phrase(String),
}

impl Value {
    fn raw(&self) -> &str {
        match self {
            Value::Word(s) | Value::Phrase(s) => s,
        }
    }
}

struct Parser<'a> {
    tokens: Peekable<IntoIter<Token>>,
    depth: usize,
    ctx: &'a ParseContext,
    warnings: &'a mut Warnings,
}

/// Builds the final AST (never an error; `MatchAll` for a query without clauses).
pub(super) fn parse_tokens(
    tokens: Vec<Token>,
    ctx: &ParseContext,
    warnings: &mut Warnings,
) -> Node {
    let mut parser = Parser {
        tokens: tokens.into_iter().peekable(),
        depth: 0,
        ctx,
        warnings,
    };
    let root = parser
        .parse_sequence(Op::Text(TextField::Any), None)
        .unwrap_or(Node::MatchAll);
    finalize(root)
}

impl Parser<'_> {
    fn next_is(&mut self, pred: impl FnOnce(&Token) -> bool) -> bool {
        self.tokens.peek().is_some_and(pred)
    }

    /// Sequence of clauses up to the closing token of `group` (or the end). Implicit AND, or OR for `{…}`.
    fn parse_sequence(&mut self, op: Op, group: Option<Group>) -> Option<Node> {
        let mut items = Vec::new();
        loop {
            match self.tokens.peek() {
                None => {
                    match group {
                        Some(Group::Paren) => {
                            self.warnings
                                .push(Warning::new(WarningCode::UnclosedParen, []));
                        }
                        Some(Group::Brace) => {
                            self.warnings
                                .push(Warning::new(WarningCode::UnclosedBrace, []));
                        }
                        None => {}
                    }
                    break;
                }
                Some(tok @ (Token::RParen | Token::RBrace)) => {
                    if group.is_some_and(|g| g.closes(tok)) {
                        self.tokens.next();
                        break;
                    }
                    let code = if matches!(tok, Token::RParen) {
                        WarningCode::StrayCloseParen
                    } else {
                        WarningCode::StrayCloseBrace
                    };
                    self.warnings.push(Warning::new(code, []));
                    self.tokens.next();
                }
                Some(_) => items.extend(self.parse_or(op)),
            }
        }
        match group {
            Some(Group::Brace) => build_or(items),
            _ => build_and(items),
        }
    }

    fn parse_or(&mut self, op: Op) -> Option<Node> {
        if self.next_is(|t| *t == Token::Or) {
            while self.next_is(|t| *t == Token::Or) {
                self.tokens.next();
            }
            self.warnings
                .push(Warning::new(WarningCode::OrMissingLeft, []));
        }
        let mut alternatives = Vec::new();
        alternatives.extend(self.parse_unary(op));
        while self.next_is(|t| *t == Token::Or) {
            while self.next_is(|t| *t == Token::Or) {
                self.tokens.next();
            }
            if self
                .tokens
                .peek()
                .is_none_or(|t| matches!(t, Token::RParen | Token::RBrace))
            {
                self.warnings
                    .push(Warning::new(WarningCode::OrMissingRight, []));
                break;
            }
            alternatives.extend(self.parse_unary(op));
        }
        build_or(alternatives)
    }

    fn parse_unary(&mut self, op: Op) -> Option<Node> {
        let mut negated = false;
        while self.next_is(|t| *t == Token::Not) {
            self.tokens.next();
            negated = !negated;
        }
        let atom = self.parse_atom(op)?;
        Some(if negated { negate(atom) } else { atom })
    }

    fn parse_atom(&mut self, op: Op) -> Option<Node> {
        // Closing tokens and OR are handled by the caller: do not consume them here.
        if self.next_is(|t| matches!(t, Token::RParen | Token::RBrace | Token::Or)) {
            return None;
        }
        match self.tokens.next()? {
            Token::Word(w) => self.value_node(op, Value::Word(w)),
            Token::Phrase(p) => self.value_node(op, Value::Phrase(p)),
            Token::Field(field_op) => self.parse_field_value(field_op),
            Token::LParen => self.parse_group(op, Group::Paren),
            Token::LBrace => self.parse_group(op, Group::Brace),
            Token::Not | Token::Or | Token::RParen | Token::RBrace => None,
        }
    }

    fn parse_field_value(&mut self, op: Op) -> Option<Node> {
        match self.tokens.peek() {
            Some(Token::Word(_) | Token::Phrase(_)) => match self.tokens.next()? {
                Token::Word(w) => self.value_node(op, Value::Word(w)),
                Token::Phrase(p) => self.value_node(op, Value::Phrase(p)),
                _ => None,
            },
            Some(Token::LParen) => {
                self.tokens.next();
                self.parse_group(op, Group::Paren)
            }
            Some(Token::LBrace) => {
                self.tokens.next();
                self.parse_group(op, Group::Brace)
            }
            _ => {
                self.missing_value(op);
                None
            }
        }
    }

    /// The opening token is already consumed.
    fn parse_group(&mut self, op: Op, group: Group) -> Option<Node> {
        if self.depth >= MAX_DEPTH {
            self.warnings.push(Warning::new(
                WarningCode::NestingTooDeep,
                [("max", MAX_DEPTH.to_string())],
            ));
            return None;
        }
        self.depth += 1;
        let node = self.parse_sequence(op, Some(group));
        self.depth -= 1;
        node
    }

    fn value_node(&mut self, op: Op, value: Value) -> Option<Node> {
        match op {
            Op::Text(field) => self.text_node(field, value),
            Op::Has => match value.raw().to_lowercase().as_str() {
                "attachment" => Some(Node::HasAttachment),
                "nouserlabels" => {
                    self.warnings.push(Warning::other(
                        "has:nouserlabels is not supported (ignored)",
                    ));
                    None
                }
                _ => self.unsupported(op, &value),
            },
            Op::Is => match value.raw().to_lowercase().as_str() {
                "unread" => Some(any_label(UNREAD)),
                "read" => Some(negate(any_label(UNREAD))),
                "starred" => Some(any_label(STARRED)),
                "important" => Some(any_label(IMPORTANT)),
                _ => self.unsupported(op, &value),
            },
            Op::In => match value.raw().to_lowercase().as_str() {
                "inbox" => Some(any_label(INBOX)),
                "sent" => Some(any_label(SENT)),
                "drafts" | "draft" => Some(any_label(DRAFTS)),
                "spam" => Some(any_label(SPAM)),
                "trash" => Some(any_label(TRASH)),
                "anywhere" => Some(Node::MatchAll),
                // Gmail accepts `in:<label>`: treated as `label:<label>`.
                _ => self.text_node(TextField::Label, value),
            },
            Op::Before | Op::After => {
                let Some(ts) = parse_date_start(value.raw(), self.ctx.zone) else {
                    self.invalid_value(WarningCode::InvalidDate, op, &value);
                    return None;
                };
                Some(if op == Op::After {
                    Node::DateRange {
                        from: Some(ts),
                        to: None,
                    }
                } else {
                    Node::DateRange {
                        from: None,
                        to: Some(ts),
                    }
                })
            }
            Op::OlderThan | Op::NewerThan => {
                let Some(ts) =
                    parse_relative_secs(value.raw()).and_then(|d| self.ctx.now.checked_sub(d))
                else {
                    self.invalid_value(WarningCode::InvalidDuration, op, &value);
                    return None;
                };
                Some(if op == Op::NewerThan {
                    Node::DateRange {
                        from: Some(ts),
                        to: None,
                    }
                } else {
                    Node::DateRange {
                        from: None,
                        to: Some(ts),
                    }
                })
            }
            Op::Larger | Op::Smaller => {
                let Some(bytes) = parse_size(value.raw()) else {
                    self.invalid_value(WarningCode::InvalidSize, op, &value);
                    return None;
                };
                Some(if op == Op::Larger {
                    Node::SizeRange {
                        larger_than: Some(bytes),
                        smaller_than: None,
                    }
                } else {
                    Node::SizeRange {
                        larger_than: None,
                        smaller_than: Some(bytes),
                    }
                })
            }
            Op::Thread | Op::Tag | Op::Folder => {
                let raw = value.raw().trim();
                if raw.is_empty() {
                    self.missing_value(op);
                    return None;
                }
                let raw = raw.to_string();
                Some(match op {
                    Op::Tag => Node::Tag(raw),
                    Op::Folder => Node::Folder(raw),
                    _ => Node::Thread(raw),
                })
            }
        }
    }

    fn unsupported(&mut self, op: Op, value: &Value) -> Option<Node> {
        self.invalid_value(WarningCode::UnsupportedValue, op, value);
        None
    }

    /// Warning `code` (`{op}` + `{value}` params) about the value of an operator.
    fn invalid_value(&mut self, code: WarningCode, op: Op, value: &Value) {
        self.warnings.push(Warning::new(
            code,
            [
                ("op", op.name().to_string()),
                ("value", value.raw().to_string()),
            ],
        ));
    }

    fn missing_value(&mut self, op: Op) {
        self.warnings.push(Warning::new(
            WarningCode::MissingValue,
            [("op", op.name().to_string())],
        ));
    }

    fn text_node(&mut self, field: TextField, value: Value) -> Option<Node> {
        // Labels keep their case (folding is done by the index).
        let keep_case = field == TextField::Label;
        let normalize = |s: &str| {
            if keep_case {
                s.to_string()
            } else {
                s.to_lowercase()
            }
        };
        let term = match value {
            Value::Word(w) => {
                let base = w.trim_end_matches('*');
                if !base.chars().any(char::is_alphanumeric) {
                    self.ignored_term(&w);
                    return None;
                }
                if base.len() < w.len() {
                    Term::Prefix(normalize(base))
                } else {
                    Term::Word(normalize(base))
                }
            }
            Value::Phrase(p) => {
                if p.is_empty() {
                    return None;
                }
                if !p.chars().any(char::is_alphanumeric) {
                    self.ignored_term(&p);
                    return None;
                }
                Term::Phrase(p)
            }
        };
        Some(Node::Text { field, term })
    }

    fn ignored_term(&mut self, raw: &str) {
        self.warnings.push(Warning::new(
            WarningCode::TermIgnored,
            [("term", raw.to_string())],
        ));
    }
}

// Gmail system labels as they appear in `X-Gmail-Labels` depending on the language of the
// exported account (English, French). Mirror of `SYSTEM` in `src/lib/labels.ts`: keep both
// tables aligned. The index compares whole labels, with case and accents folded.
const UNREAD: &[&str] = &["Unread", "Non lus"];
const STARRED: &[&str] = &["Starred", "Suivis"];
const IMPORTANT: &[&str] = &["Important"];
const INBOX: &[&str] = &["Inbox", "Boîte de réception"];
const SENT: &[&str] = &["Sent", "Envoyés", "Messages envoyés"];
const DRAFTS: &[&str] = &["Drafts", "Draft", "Brouillons"];
const SPAM: &[&str] = &["Spam"];
const TRASH: &[&str] = &["Trash", "Corbeille"];

/// One of the `names` labels (a single one → the label itself).
fn any_label(names: &[&str]) -> Node {
    match names {
        [one] => label(one),
        many => Node::Or(many.iter().map(|n| label(n)).collect()),
    }
}

fn label(name: &str) -> Node {
    Node::Text {
        field: TextField::Label,
        term: Term::Word(name.to_string()),
    }
}

/// Negation with double-negation elimination.
fn negate(node: Node) -> Node {
    match node {
        Node::Not(inner) => *inner,
        other => Node::Not(Box::new(other)),
    }
}

/// Flattened AND: nested ANDs merged, `MatchAll` absorbed, a single clause → the clause.
fn build_and(items: Vec<Node>) -> Option<Node> {
    let mut out = Vec::with_capacity(items.len());
    let mut saw_all = false;
    for item in items {
        match item {
            Node::And(children) => out.extend(children),
            Node::MatchAll => saw_all = true,
            other => out.push(other),
        }
    }
    match out.len() {
        0 => saw_all.then_some(Node::MatchAll),
        1 => out.pop(),
        _ => Some(Node::And(out)),
    }
}

/// Flattened OR: nested ORs merged, `MatchAll` absorbing, a single alternative → itself.
fn build_or(items: Vec<Node>) -> Option<Node> {
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        match item {
            Node::Or(children) => out.extend(children),
            Node::MatchAll => return Some(Node::MatchAll),
            other => out.push(other),
        }
    }
    match out.len() {
        0 => None,
        1 => out.pop(),
        _ => Some(Node::Or(out)),
    }
}

/// Makes every negation evaluable by the index: a `Not` only appears in an `And` containing
/// at least one positive clause (`MatchAll` added if needed).
fn finalize(root: Node) -> Node {
    match root {
        not @ Node::Not(_) => Node::And(vec![Node::MatchAll, anchor_negations(not)]),
        other => anchor_negations(other),
    }
}

fn anchor_negations(node: Node) -> Node {
    match node {
        Node::And(children) => {
            let mut children: Vec<Node> = children.into_iter().map(anchor_negations).collect();
            if children.iter().all(|c| matches!(c, Node::Not(_))) {
                children.insert(0, Node::MatchAll);
            }
            Node::And(children)
        }
        Node::Or(children) => Node::Or(
            children
                .into_iter()
                .map(|c| match c {
                    not @ Node::Not(_) => Node::And(vec![Node::MatchAll, anchor_negations(not)]),
                    other => anchor_negations(other),
                })
                .collect(),
        ),
        Node::Not(inner) => Node::Not(Box::new(anchor_negations(*inner))),
        other => other,
    }
}

/// Positive text terms (labels excluded), raw form, deduplicated, in order of appearance.
pub(super) fn highlight_terms(root: &Node) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    collect_highlights(root, true, &mut out, &mut seen);
    out
}

fn collect_highlights(
    node: &Node,
    positive: bool,
    out: &mut Vec<String>,
    seen: &mut HashSet<String>,
) {
    match node {
        Node::And(children) | Node::Or(children) => {
            for child in children {
                collect_highlights(child, positive, out, seen);
            }
        }
        Node::Not(inner) => collect_highlights(inner, !positive, out, seen),
        Node::Text { field, term } if positive && *field != TextField::Label => {
            let (Term::Word(s) | Term::Phrase(s) | Term::Prefix(s)) = term;
            if seen.insert(s.clone()) {
                out.push(s.clone());
            }
        }
        _ => {}
    }
}
