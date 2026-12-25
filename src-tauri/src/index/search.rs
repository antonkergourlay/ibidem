//! Recursive translation of the query AST (`crate::query::Node`) into a tantivy query.
//!
//! Convention: a `None` translation is "neutral" (no constraint, e.g. an empty query or a word
//! producing no token). `And` ignores it, `Or` becomes neutral, the root becomes `AllQuery`.

use std::collections::BTreeSet;
use std::ops::Bound;

use tantivy::Searcher;
use tantivy::query::{
    AllQuery, BooleanQuery, BoostQuery, ConstScoreQuery, EmptyQuery, InvertedIndexRangeQuery,
    Occur, PhrasePrefixQuery, PhraseQuery, Query as TQuery, RangeQuery, TermQuery, TermSetQuery,
};
use tantivy::schema::{Field, IndexRecordOption};
use tantivy::tokenizer::TextAnalyzer;

use super::MatchField;
use super::schema::Fields;
use super::tokenizers::{fold, label_analyzer, split_chunks, text_analyzer, tokens_of};
use crate::error::{AppError, Result};
use crate::messages::WarningCode;
use crate::query::{Node, Term as QTerm, TextField, Warning, push_warning};

/// Maximum number of terms of a prefix highlighted in snippets. Does NOT affect the results:
/// a prefix match covers every term of every segment.
pub const MAX_PREFIX_EXPANSIONS: usize = 200;
/// Maximum number of completions, per segment, of the last term of a prefix phrase
/// (`PhrasePrefixQuery` allocates that many lists up front: there is no unlimited mode).
pub const MAX_PHRASE_PREFIX_EXPANSIONS: usize = 10_000;
/// Boost of the attachment text in free text searches. Under relevance sort, the messages that
/// match without their attachment text always rank first ([`relevance_tiers`]); the boost
/// orders the matches within a tier.
pub const ATTACHMENT_TEXT_BOOST: f32 = 0.3;

/// Relevance tiers of `query`: its matches that also match `without` (the query translated by
/// [`Translator::without_attachments`]), scored by `query` alone, then its other matches (found
/// only through attachment text). A long message that names a term once in its body thus ranks
/// above every attachment that repeats it.
pub fn relevance_tiers(query: &dyn TQuery, without: BoxQuery) -> Tiers {
    let primary: BoxQuery = Box::new(BooleanQuery::new(vec![
        (Occur::Must, query.box_clone()),
        (
            Occur::Must,
            Box::new(ConstScoreQuery::new(without.box_clone(), 0.0)) as BoxQuery,
        ),
    ]));
    let secondary: BoxQuery = Box::new(BooleanQuery::new(vec![
        (Occur::Must, query.box_clone()),
        (Occur::MustNot, without),
    ]));
    (primary, secondary)
}

/// Longest whole-chunk token kept by the address tokenizer (longer ones are truncated there).
const MAX_EXACT_TOKEN_BYTES: usize = 256;

type BoxQuery = Box<dyn TQuery>;

/// The two relevance tiers of a query ([`relevance_tiers`]): matches without attachment text,
/// then the others.
pub type Tiers = (BoxQuery, BoxQuery);

/// Analysis family of a text field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// Free text (`subject`, `body`): `text` tokenizer.
    Text,
    /// Compound fields (addresses, file names): pieces + sub-parts.
    Compound,
    /// Labels: one label = one token.
    Label,
}

/// Normalises a message / thread identifier: trimmed, content between `<…>`, lowercase.
pub fn normalize_id(raw: &str) -> String {
    let s = raw.trim();
    let inner = match s.find('<') {
        Some(open) => {
            let rest = &s[open + 1..];
            match rest.find('>') {
                Some(close) => &rest[..close],
                None => rest,
            }
        }
        None => s,
    };
    inner
        .trim_matches(|c: char| c == '<' || c == '>' || c.is_whitespace())
        .to_lowercase()
}

fn term_query(field: Field, text: &str) -> BoxQuery {
    Box::new(TermQuery::new(
        tantivy::Term::from_field_text(field, text),
        IndexRecordOption::WithFreqs,
    ))
}

/// 0 tokens → neutral; 1 → `TermQuery`; several → `PhraseQuery`.
fn tokens_query(field: Field, tokens: &[String]) -> Option<BoxQuery> {
    match tokens {
        [] => None,
        [one] => Some(term_query(field, one)),
        many => Some(Box::new(PhraseQuery::new(
            many.iter()
                .map(|t| tantivy::Term::from_field_text(field, t))
                .collect(),
        ))),
    }
}

fn should(mut clauses: Vec<BoxQuery>) -> Option<BoxQuery> {
    match clauses.len() {
        0 => None,
        1 => clauses.pop(),
        _ => Some(Box::new(BooleanQuery::new(
            clauses.into_iter().map(|q| (Occur::Should, q)).collect(),
        ))),
    }
}

fn must(mut clauses: Vec<BoxQuery>) -> Option<BoxQuery> {
    match clauses.len() {
        0 => None,
        1 => clauses.pop(),
        _ => Some(Box::new(BooleanQuery::new(
            clauses.into_iter().map(|q| (Occur::Must, q)).collect(),
        ))),
    }
}

/// Union of `queries`; `None` if there is none.
fn union_of(queries: &[BoxQuery]) -> Option<BoxQuery> {
    match queries {
        [] => None,
        [one] => Some(one.box_clone()),
        many => Some(Box::new(BooleanQuery::union(
            many.iter().map(|q| q.box_clone()).collect(),
        ))),
    }
}

/// `AllQuery` minus `excluded`.
fn all_but(excluded: BoxQuery) -> BoxQuery {
    Box::new(BooleanQuery::new(vec![
        (Occur::Must, Box::new(AllQuery) as BoxQuery),
        (Occur::MustNot, excluded),
    ]))
}

pub struct Translator<'a> {
    searcher: &'a Searcher,
    fields: &'a Fields,
    text: TextAnalyzer,
    label: TextAnalyzer,
    /// Positive (non-negated) queries on `body`, for snippets.
    body_queries: Vec<BoxQuery>,
    /// Positive queries on `attachment_text`, for snippets when the body has no match.
    attachment_queries: Vec<BoxQuery>,
    /// Positive text queries, by field, for `MessageSummary::matched_in`.
    matched: Vec<(MatchField, BoxQuery)>,
    /// Translate as if no message had attachment text (`attachment_match`).
    without_attachments: bool,
    /// Warnings produced by the translation (prefix too broad…).
    warnings: Vec<Warning>,
}

impl<'a> Translator<'a> {
    pub fn new(searcher: &'a Searcher, fields: &'a Fields) -> Self {
        Translator {
            searcher,
            fields,
            text: text_analyzer(),
            label: label_analyzer(),
            body_queries: Vec::new(),
            attachment_queries: Vec::new(),
            matched: Vec::new(),
            without_attachments: false,
            warnings: Vec::new(),
        }
    }

    /// Translator of the query as it would match if no message had attachment text: free text
    /// leaves `attachment_text` out and `attachment:` matches nothing (so `-attachment:x`
    /// matches everything). A result of the real query that this one misses matches only
    /// through its attachments (`MessageSummary::attachment_match`).
    pub fn without_attachments(searcher: &'a Searcher, fields: &'a Fields) -> Self {
        let mut translator = Translator::new(searcher, fields);
        translator.without_attachments = true;
        translator
    }

    /// Translation warnings (to be merged with the parser's), deduplicated.
    pub fn warnings(&self) -> &[Warning] {
        &self.warnings
    }

    fn warn(&mut self, warning: Warning) {
        push_warning(&mut self.warnings, warning);
    }

    /// Translates the root; `AllQuery` if the query is neutral.
    pub fn translate(&mut self, root: &Node) -> Result<BoxQuery> {
        Ok(self
            .node(root, false)?
            .unwrap_or_else(|| Box::new(AllQuery)))
    }

    /// `true` if a positive term of the query searches the attachment text (free text or
    /// `attachment:`): only then can a result match through its attachments alone.
    pub fn searches_attachment_text(&self) -> bool {
        !self.attachment_queries.is_empty()
    }

    /// Query used for snippets (union of the positive queries on `body`), if there is at least one.
    pub fn snippet_query(&self) -> Option<BoxQuery> {
        union_of(&self.body_queries)
    }

    /// Query used for snippets taken from the attachment text (union of the positive queries on
    /// `attachment_text`), if there is at least one.
    pub fn attachment_snippet_query(&self) -> Option<BoxQuery> {
        union_of(&self.attachment_queries)
    }

    /// One query per field holding a positive text term (union of its queries), in
    /// [`MatchField`] order: a result matches the field when it matches the query.
    pub fn match_queries(&self) -> Vec<(MatchField, BoxQuery)> {
        let mut fields: Vec<MatchField> = self.matched.iter().map(|(f, _)| *f).collect();
        fields.sort();
        fields.dedup();
        fields
            .into_iter()
            .filter_map(|field| {
                let queries: Vec<BoxQuery> = self
                    .matched
                    .iter()
                    .filter(|(f, _)| *f == field)
                    .map(|(_, q)| q.box_clone())
                    .collect();
                union_of(&queries).map(|q| (field, q))
            })
            .collect()
    }

    fn node(&mut self, node: &Node, negated: bool) -> Result<Option<BoxQuery>> {
        Ok(match node {
            Node::MatchAll => None,
            Node::And(children) => self.and(children, negated)?,
            Node::Or(children) => {
                let mut clauses = Vec::with_capacity(children.len());
                let mut neutral = false;
                for child in children {
                    match self.node(child, negated)? {
                        Some(q) => clauses.push(q),
                        None => neutral = true,
                    }
                }
                if neutral { None } else { should(clauses) }
            }
            Node::Not(inner) => self.node(inner, !negated)?.map(all_but),
            Node::Text { field, term } => self.text(*field, term, negated)?,
            Node::HasAttachment => Some(Box::new(TermQuery::new(
                tantivy::Term::from_field_u64(self.fields.has_attachment, 1),
                IndexRecordOption::Basic,
            ))),
            Node::DateRange { from, to } => self.date_range(*from, *to),
            Node::SizeRange {
                larger_than,
                smaller_than,
            } => self.size_range(*larger_than, *smaller_than),
            Node::Thread(id) => Some(Box::new(TermQuery::new(
                tantivy::Term::from_field_text(self.fields.thread_id, &normalize_id(id)),
                IndexRecordOption::Basic,
            ))),
            Node::IdSet(ids) => Some(self.id_set(ids)),
            Node::Tag(name) => {
                return Err(AppError::Index(format!(
                    "tag:\"{name}\" not resolved: the annotation layer must translate it into a set of identifiers"
                )));
            }
            Node::Folder(name) => {
                return Err(AppError::Index(format!(
                    "folder:\"{name}\" not resolved: the annotation layer must translate it into a set of identifiers"
                )));
            }
        })
    }

    fn and(&mut self, children: &[Node], negated: bool) -> Result<Option<BoxQuery>> {
        let mut clauses: Vec<(Occur, BoxQuery)> = Vec::with_capacity(children.len() + 1);
        let mut positive = 0usize;
        for child in children {
            match child {
                Node::Not(inner) => {
                    if let Some(q) = self.node(inner, !negated)? {
                        clauses.push((Occur::MustNot, q));
                    }
                }
                other => {
                    if let Some(q) = self.node(other, negated)? {
                        clauses.push((Occur::Must, q));
                        positive += 1;
                    }
                }
            }
        }
        if clauses.is_empty() {
            return Ok(None);
        }
        if positive == 0 {
            clauses.push((Occur::Must, Box::new(AllQuery)));
        } else if clauses.len() == 1 {
            return Ok(clauses.pop().map(|(_, q)| q));
        }
        Ok(Some(Box::new(BooleanQuery::new(clauses))))
    }

    fn targets(&self, field: TextField) -> Vec<(Field, Kind, f32, MatchField)> {
        let f = self.fields;
        match field {
            TextField::Any => vec![
                (f.subject, Kind::Text, 3.0, MatchField::Subject),
                (f.from, Kind::Compound, 2.0, MatchField::From),
                (f.to, Kind::Compound, 1.0, MatchField::To),
                (f.cc, Kind::Compound, 1.0, MatchField::Cc),
                (f.body, Kind::Text, 1.0, MatchField::Body),
                (
                    f.attachment_names,
                    Kind::Compound,
                    1.0,
                    MatchField::Filename,
                ),
                (
                    f.attachment_text,
                    Kind::Text,
                    ATTACHMENT_TEXT_BOOST,
                    MatchField::Attachment,
                ),
            ],
            TextField::From => vec![(f.from, Kind::Compound, 1.0, MatchField::From)],
            TextField::To => vec![(f.to, Kind::Compound, 1.0, MatchField::To)],
            TextField::Cc => vec![(f.cc, Kind::Compound, 1.0, MatchField::Cc)],
            TextField::Bcc => vec![(f.bcc, Kind::Compound, 1.0, MatchField::Bcc)],
            TextField::Subject => vec![(f.subject, Kind::Text, 1.0, MatchField::Subject)],
            TextField::Body => vec![(f.body, Kind::Text, 1.0, MatchField::Body)],
            TextField::Filename => {
                vec![(
                    f.attachment_names,
                    Kind::Compound,
                    1.0,
                    MatchField::Filename,
                )]
            }
            TextField::Label => vec![(f.labels, Kind::Label, 1.0, MatchField::Label)],
            TextField::Attachment => {
                vec![(f.attachment_text, Kind::Text, 1.0, MatchField::Attachment)]
            }
        }
    }

    fn text(&mut self, field: TextField, term: &QTerm, negated: bool) -> Result<Option<BoxQuery>> {
        if self.without_attachments && field == TextField::Attachment {
            return Ok(Some(Box::new(EmptyQuery)));
        }
        let mut clauses = Vec::new();
        for (target, kind, boost, matched) in self.targets(field) {
            if self.without_attachments && target == self.fields.attachment_text {
                continue;
            }
            let Some(q) = self.field_query(target, kind, term)? else {
                continue;
            };
            if !negated {
                self.matched.push((matched, q.box_clone()));
                if target == self.fields.body {
                    let highlight = self.highlight_query(target, term, &q)?;
                    self.body_queries.push(highlight);
                } else if target == self.fields.attachment_text {
                    let highlight = self.highlight_query(target, term, &q)?;
                    self.attachment_queries.push(highlight);
                }
            }
            let q: BoxQuery = if (boost - 1.0).abs() > f32::EPSILON {
                Box::new(BoostQuery::new(q, boost))
            } else {
                q
            };
            clauses.push(q);
        }
        Ok(should(clauses))
    }

    /// Query used to highlight a term on `body`: identical to `matching`, except for a
    /// single-word prefix, replaced by the (bounded) union of its terms, the only form the
    /// snippet generator can highlight.
    fn highlight_query(
        &mut self,
        field: Field,
        term: &QTerm,
        matching: &BoxQuery,
    ) -> Result<BoxQuery> {
        if let QTerm::Prefix(p) = term
            && let [one] = tokens_of(&mut self.text, p).as_slice()
        {
            let (terms, truncated) =
                self.collect_prefix_terms(field, one, MAX_PREFIX_EXPANSIONS)?;
            if truncated {
                self.warn(Warning::new(
                    WarningCode::PrefixHighlightLimited,
                    [("term", p.clone())],
                ));
            }
            let clauses = terms.iter().map(|t| term_query(field, t)).collect();
            return Ok(should(clauses).unwrap_or_else(|| Box::new(EmptyQuery)));
        }
        Ok(matching.box_clone())
    }

    fn field_query(&mut self, field: Field, kind: Kind, term: &QTerm) -> Result<Option<BoxQuery>> {
        match kind {
            Kind::Text => self.text_field_query(field, term),
            Kind::Compound => self.compound_field_query(field, term),
            Kind::Label => self.label_field_query(field, term),
        }
    }

    fn text_field_query(&mut self, field: Field, term: &QTerm) -> Result<Option<BoxQuery>> {
        match term {
            QTerm::Word(w) | QTerm::Phrase(w) => {
                Ok(tokens_query(field, &tokens_of(&mut self.text, w)))
            }
            QTerm::Prefix(p) => {
                let tokens = tokens_of(&mut self.text, p);
                match tokens.as_slice() {
                    [] => Ok(None),
                    [one] => Ok(Some(prefix_query(field, one))),
                    many => self.phrase_prefix(field, many).map(Some),
                }
            }
        }
    }

    fn compound_field_query(&mut self, field: Field, term: &QTerm) -> Result<Option<BoxQuery>> {
        let (text, is_prefix, is_phrase) = match term {
            QTerm::Word(w) => (w.as_str(), false, false),
            QTerm::Phrase(p) => (p.as_str(), false, true),
            QTerm::Prefix(p) => (p.as_str(), true, false),
        };
        let chunks: Vec<(String, Vec<String>)> = split_chunks(text)
            .into_iter()
            .map(|c| {
                let full = fold(&text[c.range.clone()]);
                let parts = c.parts.iter().map(|r| fold(&text[r.clone()])).collect();
                (full, parts)
            })
            .collect();
        if is_phrase {
            // A quoted full address (`from:"hal@edge.example"`) matches that address only: the
            // whole-chunk token, not a longer address with the same parts
            // (`john.hal@edge.example`). The facets of the app rely on it.
            if let [(full, parts)] = chunks.as_slice()
                && full.contains('@')
                && parts.len() > 1
                && full.len() <= MAX_EXACT_TOKEN_BYTES
            {
                return Ok(Some(term_query(field, full)));
            }
            let flat: Vec<String> = chunks.into_iter().flat_map(|(_, parts)| parts).collect();
            return Ok(tokens_query(field, &flat));
        }
        let last = chunks.len().saturating_sub(1);
        let mut clauses = Vec::with_capacity(chunks.len());
        for (i, (full, parts)) in chunks.iter().enumerate() {
            if is_prefix && i == last {
                let mut alternatives = vec![prefix_query(field, full)];
                if parts.len() > 1 {
                    alternatives.push(self.phrase_prefix(field, parts)?);
                }
                clauses.extend(should(alternatives));
            } else if parts.len() == 1 {
                clauses.push(term_query(field, &parts[0]));
            } else {
                let mut alternatives = vec![term_query(field, full)];
                alternatives.extend(tokens_query(field, parts));
                clauses.extend(should(alternatives));
            }
        }
        Ok(must(clauses))
    }

    fn label_field_query(&mut self, field: Field, term: &QTerm) -> Result<Option<BoxQuery>> {
        match term {
            QTerm::Word(w) | QTerm::Phrase(w) => {
                // The whole label, or its slug form: Gmail syntax `label:social-networks` for
                // "Social networks", `label:projects-atlas` for "Projects/Atlas".
                // (The `label` analyser emits both forms.)
                let mut alternatives: Vec<BoxQuery> = Vec::new();
                let mut seen = BTreeSet::new();
                for token in tokens_of(&mut self.label, w) {
                    if seen.insert(token.clone()) {
                        alternatives.push(term_query(field, &token));
                    }
                }
                Ok(should(alternatives))
            }
            QTerm::Prefix(p) => {
                let folded = fold(p.trim());
                if folded.is_empty() {
                    return Ok(None);
                }
                Ok(Some(prefix_query(field, &folded)))
            }
        }
    }

    /// The first `limit` terms (lexicographic order, all segments together) of `field` starting
    /// with `prefix`, and `true` if there are more.
    fn collect_prefix_terms(
        &self,
        field: Field,
        prefix: &str,
        limit: usize,
    ) -> Result<(BTreeSet<String>, bool)> {
        let mut found: BTreeSet<String> = BTreeSet::new();
        let prefix_bytes = prefix.as_bytes();
        for segment in self.searcher.segment_readers() {
            let inverted = segment.inverted_index(field)?;
            let mut stream = inverted.terms().range().ge(prefix_bytes).into_stream()?;
            let mut taken = 0usize;
            // At most `limit + 1` terms per segment are enough to know the first `limit` of the
            // union and whether it contains more.
            while taken <= limit && stream.advance() {
                let key = stream.key();
                if !key.starts_with(prefix_bytes) {
                    break;
                }
                if let Ok(s) = std::str::from_utf8(key) {
                    found.insert(s.to_string());
                    taken += 1;
                }
            }
        }
        let truncated = found.len() > limit;
        while found.len() > limit {
            found.pop_last();
        }
        Ok((found, truncated))
    }

    /// Maximum number, over all segments, of terms of `field` starting with `prefix` (counted up
    /// to `cap + 1`).
    fn max_prefix_terms_per_segment(
        &self,
        field: Field,
        prefix: &[u8],
        cap: usize,
    ) -> Result<usize> {
        let mut max = 0usize;
        for segment in self.searcher.segment_readers() {
            let inverted = segment.inverted_index(field)?;
            let mut stream = inverted.terms().range().ge(prefix).into_stream()?;
            let mut count = 0usize;
            while count <= cap && stream.advance() {
                if !stream.key().starts_with(prefix) {
                    break;
                }
                count += 1;
            }
            max = max.max(count);
        }
        Ok(max)
    }

    /// `PhrasePrefixQuery` (≥ 1 term) whose last term is a prefix. The number of completions
    /// is adjusted to the dictionary; beyond `MAX_PHRASE_PREFIX_EXPANSIONS`, the results may be
    /// incomplete and a warning is emitted.
    fn phrase_prefix(&mut self, field: Field, tokens: &[String]) -> Result<BoxQuery> {
        let last = tokens.last().map(String::as_bytes).unwrap_or_default();
        let needed =
            self.max_prefix_terms_per_segment(field, last, MAX_PHRASE_PREFIX_EXPANSIONS)?;
        if needed > MAX_PHRASE_PREFIX_EXPANSIONS {
            self.warn(Warning::other(format!(
                "Prefix \"{}*\" too broad in a phrase: results may be incomplete",
                tokens.join(" ")
            )));
        }
        let mut q = PhrasePrefixQuery::new(
            tokens
                .iter()
                .map(|t| tantivy::Term::from_field_text(field, t))
                .collect(),
        );
        let expansions = needed.clamp(1, MAX_PHRASE_PREFIX_EXPANSIONS);
        q.set_max_expansions(u32::try_from(expansions).unwrap_or(u32::MAX));
        Ok(Box::new(q))
    }

    /// Messages whose `id` belongs to `ids` (`TermSetQuery` on the `id` field); empty set → no
    /// result.
    fn id_set(&self, ids: &[u64]) -> BoxQuery {
        if ids.is_empty() {
            return Box::new(EmptyQuery);
        }
        let field = self.fields.id;
        Box::new(TermSetQuery::new(
            ids.iter()
                .map(|id| tantivy::Term::from_field_u64(field, *id)),
        ))
    }

    fn date_range(&self, from: Option<i64>, to: Option<i64>) -> Option<BoxQuery> {
        let f = self.fields.date;
        if from.is_none() && to.is_none() {
            return None;
        }
        if let (Some(a), Some(b)) = (from, to)
            && a >= b
        {
            return Some(Box::new(EmptyQuery));
        }
        let lower = from.map_or(Bound::Unbounded, |v| {
            Bound::Included(tantivy::Term::from_field_i64(f, v))
        });
        let upper = to.map_or(Bound::Unbounded, |v| {
            Bound::Excluded(tantivy::Term::from_field_i64(f, v))
        });
        let range: BoxQuery = Box::new(RangeQuery::new(lower, upper));
        // Unknown dates are indexed as 0: they must not match before:/after:.
        let includes_zero = from.is_none_or(|a| a <= 0) && to.is_none_or(|b| b > 0);
        if includes_zero {
            let zero: BoxQuery = Box::new(TermQuery::new(
                tantivy::Term::from_field_i64(f, 0),
                IndexRecordOption::Basic,
            ));
            Some(Box::new(BooleanQuery::new(vec![
                (Occur::Must, range),
                (Occur::MustNot, zero),
            ])))
        } else {
            Some(range)
        }
    }

    fn size_range(&self, larger: Option<u64>, smaller: Option<u64>) -> Option<BoxQuery> {
        let f = self.fields.size;
        if larger.is_none() && smaller.is_none() {
            return None;
        }
        if let (Some(l), Some(s)) = (larger, smaller)
            && l.saturating_add(1) >= s
        {
            return Some(Box::new(EmptyQuery));
        }
        let lower = larger.map_or(Bound::Unbounded, |v| {
            Bound::Excluded(tantivy::Term::from_field_u64(f, v))
        });
        let upper = smaller.map_or(Bound::Unbounded, |v| {
            Bound::Excluded(tantivy::Term::from_field_u64(f, v))
        });
        Some(Box::new(RangeQuery::new(lower, upper)))
    }
}

/// Every document having, in `field`, a term starting with `prefix`: the range
/// `[prefix, successor(prefix))` of each segment's dictionary, without any truncation.
fn prefix_query(field: Field, prefix: &str) -> BoxQuery {
    let lower = Bound::Included(tantivy::Term::from_field_text(field, prefix));
    let upper = prefix_successor(prefix.as_bytes()).map_or(Bound::Unbounded, |next| {
        Bound::Excluded(tantivy::Term::from_field_bytes(field, &next))
    });
    Box::new(InvertedIndexRangeQuery::new(lower, upper))
}

/// Smallest byte sequence strictly greater than every sequence starting with `prefix`; `None`
/// if it does not exist (empty prefix or made only of `0xFF`).
fn prefix_successor(prefix: &[u8]) -> Option<Vec<u8>> {
    let mut next = prefix.to_vec();
    while let Some(last) = next.pop() {
        if last < u8::MAX {
            next.push(last + 1);
            return Some(next);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{normalize_id, prefix_successor};

    #[test]
    fn prefix_successor_increments_last_byte() {
        assert_eq!(prefix_successor(b"rapp"), Some(b"rapq".to_vec()));
        assert_eq!(prefix_successor(b"a\xff\xff"), Some(b"b".to_vec()));
        assert_eq!(prefix_successor(b"\xff"), None);
        assert_eq!(prefix_successor(b""), None);
    }

    #[test]
    fn normalize_id_strips_brackets_and_lowercases() {
        assert_eq!(normalize_id("  <ABC@Example.COM> "), "abc@example.com");
        assert_eq!(normalize_id("abc@x"), "abc@x");
        assert_eq!(normalize_id("<a@b> (comment)"), "a@b");
        assert_eq!(normalize_id("<>"), "");
        assert_eq!(normalize_id("<abc"), "abc");
    }
}
