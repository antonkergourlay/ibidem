//! Meaning search: the `semantic` and `hybrid` modes of a
//! search, similar messages through the vectors, and the stored texts read by the embedding job.
//! Contract: `docs/contracts.md`, section "Local model (v0.9)".
//!
//! - The **text of meaning** of a query is its positive free-text terms (`TextField::Any`, not
//!   under a negation); the **filter** is the query with those terms replaced by "match
//!   everything", so that operators, negations and field words keep filtering.
//! - `semantic`: the messages of the filter that have a non-empty vector, by cosine with the
//!   embedded text of meaning (at least [`SEMANTIC_MIN_COSINE`], at most
//!   [`SEMANTIC_MAX_RESULTS`]).
//! - `hybrid`: reciprocal rank fusion ([`RRF_K`]) of the keyword list (BM25 relevance, first
//!   [`KEYWORD_LIST`]) and the `semantic` list, followed by the other keyword matches (every
//!   exact match stays in the results).

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::time::Instant;

use tantivy::collector::{Collector, SegmentCollector};
use tantivy::columnar::Column;
use tantivy::query::{EnableScoring, Query as TQuery};
use tantivy::{DocAddress, DocId, DocSet, Score, SegmentOrdinal, SegmentReader, TantivyDocument};

use super::document::stored_body;
use super::multi::{MailboxSearchItem, MailboxSource, MultiSearchResponse};
use super::schema::{F_DATE, F_ID};
use super::search::Translator;
use super::{
    MAX_SEARCH_LIMIT, MailboxIndex, MessageSummary, SearchOptions, SearchResponse, SortOrder,
};
use crate::error::Result;
pub use crate::model::SearchMode;
use crate::model::store::scan_current;
use crate::query::{Node, Query, TextField, Warning, merge_warnings, push_warning};

/// Results below this cosine are not meaning matches.
pub const SEMANTIC_MIN_COSINE: f32 = 0.20;
/// Most results of the meaning list.
pub const SEMANTIC_MAX_RESULTS: usize = 1_000;
/// Most results of the keyword list of a hybrid search.
pub const KEYWORD_LIST: usize = 1_000;
/// Constant of the reciprocal rank fusion: `score = sum 1 / (RRF_K + rank)`, ranks from 1.
pub const RRF_K: f64 = 60.0;
/// Length of each list fused by the similar messages.
pub const SIMILAR_LIST: usize = 150;

/// Query vector of a meaning search and the vector store of the mailbox.
#[derive(Debug, Clone, Copy)]
pub struct SemanticQuery<'a> {
    /// Unit vector of the text of meaning.
    pub vector: &'a [f32],
    /// `vectors.bin` of the mailbox.
    pub store: &'a Path,
}

/// Text of meaning of a query (positive free-text terms joined with spaces) and the filter
/// (the query without them).
pub fn split_meaning(root: &Node) -> (String, Node) {
    fn walk(node: &Node, words: &mut Vec<String>) -> Node {
        match node {
            Node::Text {
                field: TextField::Any,
                term,
            } => {
                words.push(match term {
                    crate::query::Term::Word(w)
                    | crate::query::Term::Phrase(w)
                    | crate::query::Term::Prefix(w) => w.clone(),
                });
                Node::MatchAll
            }
            Node::And(children) => Node::And(children.iter().map(|c| walk(c, words)).collect()),
            Node::Or(children) => Node::Or(children.iter().map(|c| walk(c, words)).collect()),
            other => other.clone(),
        }
    }
    let mut words = Vec::new();
    let filter = walk(root, &mut words);
    let text = words
        .iter()
        .map(|w| w.trim())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    (text, filter)
}

/// Text of meaning of a query, empty when it has no positive free text.
pub fn meaning_text(query: &Query) -> String {
    split_meaning(&query.root).0
}

/// `semantic_query_empty` warning.
pub fn query_empty_warning() -> Warning {
    Warning::new(crate::messages::WarningCode::SemanticQueryEmpty, [])
}

/// `semantic_index_incomplete` warning.
pub fn incomplete_warning(done: u64, total: u64) -> Warning {
    Warning::new(
        crate::messages::WarningCode::SemanticIndexIncomplete,
        [("done", done.to_string()), ("total", total.to_string())],
    )
}

/// Id, address and date of a message (fast fields).
#[derive(Debug, Clone, Copy)]
pub(super) struct Candidate {
    pub id: u64,
    pub address: DocAddress,
    pub date: i64,
}

/// Collects id, address and date of every matching document.
struct CandidateCollector;

struct CandidateSegment {
    segment: SegmentOrdinal,
    ids: Column<u64>,
    dates: Column<i64>,
    out: Vec<Candidate>,
}

impl Collector for CandidateCollector {
    type Fruit = Vec<Candidate>;
    type Child = CandidateSegment;

    fn for_segment(
        &self,
        segment_local_id: SegmentOrdinal,
        segment: &SegmentReader,
    ) -> tantivy::Result<CandidateSegment> {
        let fast = segment.fast_fields();
        Ok(CandidateSegment {
            segment: segment_local_id,
            ids: fast.u64(F_ID)?,
            dates: fast.i64(F_DATE)?,
            out: Vec::new(),
        })
    }

    fn requires_scoring(&self) -> bool {
        false
    }

    fn merge_fruits(&self, fruits: Vec<Vec<Candidate>>) -> tantivy::Result<Vec<Candidate>> {
        Ok(fruits.into_iter().flatten().collect())
    }
}

impl SegmentCollector for CandidateSegment {
    type Fruit = Vec<Candidate>;

    fn collect(&mut self, doc: DocId, _score: Score) {
        if let Some(id) = self.ids.first(doc) {
            self.out.push(Candidate {
                id,
                address: DocAddress::new(self.segment, doc),
                date: self.dates.first(doc).unwrap_or(0),
            });
        }
    }

    fn harvest(self) -> Vec<Candidate> {
        self.out
    }
}

/// Candidates sorted by id, for binary searches.
pub(super) struct Candidates(Vec<Candidate>);

impl Candidates {
    fn position(&self, id: u64) -> Option<usize> {
        self.0.binary_search_by_key(&id, |c| c.id).ok()
    }

    fn get(&self, id: u64) -> Option<&Candidate> {
        self.0
            .binary_search_by_key(&id, |c| c.id)
            .ok()
            .and_then(|i| self.0.get(i))
    }
}

/// Meaning list of a store over `candidates`: `(cosine, id)` best first, at least the minimum
/// cosine, at most `max`. Also returns how many alive messages (`all`) have a record. Only the
/// records checked against `generation` (the index being searched) count: a store still marked
/// with another generation gives an empty list and no coverage.
fn meaning_list(
    store: &Path,
    generation: u64,
    vector: &[f32],
    candidates: &Candidates,
    all: Option<&Candidates>,
    max: usize,
) -> Result<(Vec<(f32, u64)>, u64)> {
    // One slot per candidate (the last record of an id wins): no hash table of the mailbox.
    let mut scores: Vec<Option<f32>> = vec![None; candidates.0.len()];
    let coverage_of = all.unwrap_or(candidates);
    let mut covered = vec![false; coverage_of.0.len()];
    scan_current(store, vector.len(), generation, |record| {
        if let Some(slot) = coverage_of
            .position(record.id)
            .and_then(|i| covered.get_mut(i))
        {
            *slot = true;
        }
        if let Some(slot) = candidates
            .position(record.id)
            .and_then(|i| scores.get_mut(i))
        {
            *slot = (!record.is_empty_text()).then(|| record.dot(vector));
        }
    })?;
    let mut list: Vec<(f32, u64)> = scores
        .iter()
        .zip(&candidates.0)
        .filter_map(|(score, c)| score.map(|s| (s, c.id)))
        .filter(|(s, _)| *s >= SEMANTIC_MIN_COSINE)
        .collect();
    list.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    list.truncate(max);
    let covered = covered.iter().filter(|c| **c).count() as u64;
    Ok((list, covered))
}

/// Reciprocal rank fusion of ranked id lists: `(score, id)`, best first, ties by `tie` (an
/// ordering of two ids, applied when the scores are equal).
pub fn rrf(lists: &[&[u64]], tie: impl Fn(u64, u64) -> Ordering) -> Vec<(f64, u64)> {
    let mut scores: HashMap<u64, f64> = HashMap::new();
    for list in lists {
        for (rank, id) in list.iter().enumerate() {
            *scores.entry(*id).or_insert(0.0) += 1.0 / (RRF_K + rank as f64 + 1.0);
        }
    }
    let mut fused: Vec<(f64, u64)> = scores.into_iter().map(|(id, s)| (s, id)).collect();
    fused.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| tie(a.1, b.1)));
    fused
}

/// For each address, whether it matches `query`.
fn matching(
    searcher: &tantivy::Searcher,
    query: &dyn TQuery,
    addresses: &[DocAddress],
) -> Result<Vec<bool>> {
    let mut out = vec![false; addresses.len()];
    let mut by_segment: BTreeMap<u32, Vec<(DocId, usize)>> = BTreeMap::new();
    for (i, a) in addresses.iter().enumerate() {
        by_segment
            .entry(a.segment_ord)
            .or_default()
            .push((a.doc_id, i));
    }
    let weight = query.weight(EnableScoring::disabled_from_searcher(searcher))?;
    for (segment_ord, docs) in &mut by_segment {
        docs.sort_unstable();
        let Some(segment) = searcher.segment_readers().get(*segment_ord as usize) else {
            continue;
        };
        let mut scorer = weight.scorer(segment, 1.0)?;
        for (doc, i) in docs.iter() {
            if scorer.doc() < *doc {
                scorer.seek(*doc);
            }
            if let Some(slot) = out.get_mut(*i) {
                *slot = scorer.doc() == *doc;
            }
        }
    }
    Ok(out)
}

impl MailboxIndex {
    /// Calls `f` with `(id, recipe text)` for every stored message (segment order), or `None`
    /// for a document that cannot be read. Stops at the first error of `f`.
    pub fn for_each_recipe_text(
        &self,
        f: &mut dyn FnMut(Option<(u64, String)>) -> Result<()>,
    ) -> Result<()> {
        let searcher = self.reader.searcher();
        for segment in searcher.segment_readers() {
            let store = segment.get_store_reader(16)?;
            for doc in store.iter::<TantivyDocument>(segment.alive_bitset()) {
                let item = doc.ok().and_then(|doc| {
                    let id = tantivy::schema::Value::as_u64(&doc.get_first(self.fields.id)?)?;
                    let subject = doc
                        .get_first(self.fields.subject)
                        .and_then(|v| tantivy::schema::Value::as_str(&v).map(str::to_string))
                        .unwrap_or_default();
                    let body = stored_body(&self.fields, &doc);
                    Some((id, crate::model::recipe_text(&subject, &body)))
                });
                f(item)?;
            }
        }
        Ok(())
    }

    /// Candidates of a query (every message when `root` matches everything), sorted by id.
    pub(super) fn candidates(
        &self,
        searcher: &tantivy::Searcher,
        root: &Node,
    ) -> Result<(Candidates, Vec<Warning>)> {
        let mut translator = Translator::new(searcher, &self.fields);
        let query = translator.translate(root)?;
        let mut list = searcher.search(&*query, &CandidateCollector)?;
        list.sort_unstable_by_key(|c| c.id);
        list.dedup_by_key(|c| c.id);
        Ok((Candidates(list), translator.warnings().to_vec()))
    }

    /// `semantic` or `hybrid` search ([`SearchMode::Keyword`] is [`MailboxIndex::search`]).
    /// Adds `semantic_index_incomplete` when part of the mailbox has no vector yet.
    pub fn search_meaning(
        &self,
        query: &Query,
        opts: &SearchOptions,
        mode: SearchMode,
        semantic: &SemanticQuery<'_>,
    ) -> Result<SearchResponse> {
        if mode == SearchMode::Keyword {
            return self.search(query, opts);
        }
        let started = Instant::now();
        let searcher = self.reader.searcher();
        let (_, filter) = split_meaning(&query.root);
        let (candidates, filter_warnings) = self.candidates(&searcher, &filter)?;
        let all = if matches!(filter, Node::MatchAll) {
            None
        } else {
            Some(self.candidates(&searcher, &Node::MatchAll)?.0)
        };
        let total_docs = searcher.num_docs();
        let (meaning, covered) = meaning_list(
            semantic.store,
            super::generation_of(&searcher),
            semantic.vector,
            &candidates,
            all.as_ref(),
            SEMANTIC_MAX_RESULTS,
        )?;
        let meaning_ids: Vec<u64> = meaning.iter().map(|(_, id)| *id).collect();

        let mut translator = Translator::new(&searcher, &self.fields);
        let tquery = translator.translate(&query.root)?;
        let ranked: Vec<u64> = match mode {
            SearchMode::Hybrid => {
                let tiers = self.tiers(
                    &searcher,
                    &translator,
                    &*tquery,
                    &query.root,
                    SortOrder::Relevance,
                )?;
                let (keyword_total, addresses) = self.top_docs(
                    &searcher,
                    &*tquery,
                    0..KEYWORD_LIST,
                    SortOrder::Relevance,
                    tiers.as_ref(),
                )?;
                let id_of = |a: &DocAddress| super::multi::date_and_id(&searcher, *a).1;
                let keyword_ids: Vec<u64> = addresses.iter().map(id_of).collect();
                let date = |id: u64| candidates.get(id).map_or(0, |c| c.date);
                let mut fused: Vec<u64> = rrf(&[&keyword_ids, &meaning_ids], |a, b| {
                    date(b).cmp(&date(a)).then(a.cmp(&b))
                })
                .into_iter()
                .map(|(_, id)| id)
                .collect();
                // Every exact keyword match stays in the results: the matches beyond the fused
                // list follow it by relevance (and take their place in a date sort).
                if keyword_total > KEYWORD_LIST {
                    let (_, rest) = self.top_docs(
                        &searcher,
                        &*tquery,
                        KEYWORD_LIST..keyword_total,
                        SortOrder::Relevance,
                        tiers.as_ref(),
                    )?;
                    let listed: HashSet<u64> = fused.iter().copied().collect();
                    fused.extend(rest.iter().map(id_of).filter(|id| !listed.contains(id)));
                }
                fused
            }
            _ => meaning_ids,
        };
        let mut ordered: Vec<&Candidate> =
            ranked.iter().filter_map(|id| candidates.get(*id)).collect();
        match opts.sort {
            SortOrder::Relevance => {}
            SortOrder::DateDesc => {
                ordered.sort_by(|a, b| b.date.cmp(&a.date).then(b.id.cmp(&a.id)))
            }
            SortOrder::DateAsc => ordered.sort_by(|a, b| a.date.cmp(&b.date).then(a.id.cmp(&b.id))),
        }
        let total = ordered.len() as u64;
        let limit = opts.limit.min(MAX_SEARCH_LIMIT);
        let addresses: Vec<DocAddress> = ordered
            .iter()
            .skip(opts.offset)
            .take(limit)
            .map(|c| c.address)
            .collect();
        let mut items = self.summaries(
            &searcher,
            &translator,
            &query.root,
            &addresses,
            opts.with_snippets,
        )?;
        mark_meaning_only(&searcher, &*tquery, &addresses, &mut items)?;

        let mut warnings = merge_warnings(&query.warnings, translator.warnings());
        for w in filter_warnings {
            push_warning(&mut warnings, w);
        }
        if covered < total_docs {
            push_warning(&mut warnings, incomplete_warning(covered, total_docs));
        }
        Ok(SearchResponse {
            total,
            items,
            highlight_terms: query.highlight_terms.clone(),
            warnings,
            took_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        })
    }

    /// Similar messages through the vectors: the v0.8 "more like this" list and the cosine
    /// neighbours of the message (same exclusions), fused by RRF. Falls back to
    /// [`MailboxIndex::similar`] when the message has no vector.
    pub fn similar_meaning(
        &self,
        id: u64,
        limit: usize,
        store: &Path,
        dim: usize,
    ) -> Result<Vec<MessageSummary>> {
        let limit = limit.clamp(1, super::MAX_SIMILAR_LIMIT);
        let generation = self.generation();
        let mut own: Option<Vec<f32>> = None;
        scan_current(store, dim, generation, |r| {
            if r.id == id {
                own = (!r.is_empty_text()).then(|| {
                    r.vector
                        .iter()
                        .map(|b| f32::from(*b as i8) * r.scale)
                        .collect()
                });
            }
        })?;
        let Some(mut vector) = own else {
            return self.similar(id, limit);
        };
        let norm = vector.iter().map(|v| v * v).sum::<f32>().sqrt();
        if norm <= f32::EPSILON {
            return self.similar(id, limit);
        }
        for v in &mut vector {
            *v /= norm;
        }
        let Some(parts) = self.similar_parts(id)? else {
            return self.similar(id, limit);
        };
        let searcher = self.reader.searcher();
        let more_like_this: Vec<u64> = searcher
            .search(
                &*parts.more_like_this,
                &tantivy::collector::TopDocs::with_limit(SIMILAR_LIST).order_by_score(),
            )?
            .into_iter()
            .map(|(_, a)| super::multi::date_and_id(&searcher, a).1)
            .collect();
        let mut candidates = searcher.search(&*parts.others, &CandidateCollector)?;
        candidates.sort_unstable_by_key(|c| c.id);
        candidates.dedup_by_key(|c| c.id);
        let candidates = Candidates(candidates);
        let (neighbours, _) =
            meaning_list(store, generation, &vector, &candidates, None, SIMILAR_LIST)?;
        let neighbour_ids: Vec<u64> = neighbours.iter().map(|(_, i)| *i).collect();
        let date = |i: u64| candidates.get(i).map_or(0, |c| c.date);
        let fused = rrf(&[&more_like_this, &neighbour_ids], |a, b| {
            date(b).cmp(&date(a)).then(a.cmp(&b))
        });
        let mut seen = HashSet::new();
        let mut out = Vec::with_capacity(limit);
        for (_, other) in fused {
            let Some(c) = candidates.get(other) else {
                continue;
            };
            let doc: TantivyDocument = searcher.doc(c.address)?;
            let item = super::document::summary_of(&self.fields, &doc);
            if let Some(mid) = item.message_id.as_deref()
                && !seen.insert(mid.to_string())
            {
                continue;
            }
            out.push(item);
            if out.len() == limit {
                break;
            }
        }
        Ok(out)
    }
}

/// Sets `semantic_match` on the items that do not match the keyword query, and clears their
/// keyword decorations (snippet, matched fields).
fn mark_meaning_only(
    searcher: &tantivy::Searcher,
    keyword: &dyn TQuery,
    addresses: &[DocAddress],
    items: &mut [MessageSummary],
) -> Result<()> {
    let matches = matching(searcher, keyword, addresses)?;
    for (item, matched) in items.iter_mut().zip(matches) {
        if !matched {
            item.semantic_match = true;
            item.snippet = None;
            item.matched_in.clear();
            item.attachment_match = false;
        }
    }
    Ok(())
}

/// `semantic` or `hybrid` search over several mailboxes: each mailbox gives its meaning list
/// (cosines are comparable: same model) and its keyword list; the global lists are fused by
/// RRF. `stores[i]` is the vector store of `sources[i]`. Same window and paging as
/// [`super::search_many`].
pub fn search_many_meaning(
    sources: &[MailboxSource<'_>],
    stores: &[&Path],
    vector: &[f32],
    opts: &SearchOptions,
    mode: SearchMode,
) -> Result<MultiSearchResponse> {
    if mode == SearchMode::Keyword {
        return super::search_many(sources, opts);
    }
    let started = Instant::now();
    let limit = opts.limit.min(MAX_SEARCH_LIMIT);
    let window = opts
        .offset
        .saturating_add(limit)
        .min(super::MAX_MULTI_SEARCH_WINDOW);
    let offset = opts.offset.min(window);
    let mut warnings: Vec<Warning> = Vec::new();
    let mut highlight_terms: Vec<String> = Vec::new();
    let mut searchers = Vec::with_capacity(sources.len());
    let mut all_candidates = Vec::with_capacity(sources.len());
    let mut meaning: Vec<(f32, usize, u64)> = Vec::new();
    let mut keyword: Vec<(u8, f32, i64, usize, u64)> = Vec::new();
    let mut covered_total = (0u64, 0u64);
    for (position, source) in sources.iter().enumerate() {
        let index = source.index;
        let searcher = index.reader.searcher();
        let (_, filter) = split_meaning(&source.query.root);
        let (candidates, filter_warnings) = index.candidates(&searcher, &filter)?;
        let all = if matches!(filter, Node::MatchAll) {
            None
        } else {
            Some(index.candidates(&searcher, &Node::MatchAll)?.0)
        };
        let store = stores.get(position).copied().unwrap_or(Path::new(""));
        let (list, covered) = meaning_list(
            store,
            super::generation_of(&searcher),
            vector,
            &candidates,
            all.as_ref(),
            SEMANTIC_MAX_RESULTS,
        )?;
        covered_total.0 += covered;
        covered_total.1 += searcher.num_docs();
        meaning.extend(list.into_iter().map(|(s, id)| (s, position, id)));
        let mut translator = Translator::new(&searcher, &index.fields);
        let tquery = translator.translate(&source.query.root)?;
        warnings = merge_warnings(
            &warnings,
            &merge_warnings(&source.query.warnings, translator.warnings()),
        );
        for w in filter_warnings {
            push_warning(&mut warnings, w);
        }
        for term in &source.query.highlight_terms {
            if !highlight_terms.contains(term) {
                highlight_terms.push(term.clone());
            }
        }
        if mode == SearchMode::Hybrid {
            let tiers = index.tiers(
                &searcher,
                &translator,
                &*tquery,
                &source.query.root,
                SortOrder::Relevance,
            )?;
            let queries: Vec<(&dyn TQuery, u8)> = match &tiers {
                None => vec![(&*tquery, 0)],
                Some((primary, secondary)) => vec![(&**primary, 0), (&**secondary, 1)],
            };
            for (q, tier) in queries {
                let hits = searcher.search(
                    q,
                    &tantivy::collector::TopDocs::with_limit(KEYWORD_LIST).order_by_score(),
                )?;
                for (score, address) in hits {
                    let (date, id) = super::multi::date_and_id(&searcher, address);
                    keyword.push((tier, score, date, position, id));
                }
            }
        }
        searchers.push(searcher);
        all_candidates.push(candidates);
    }
    meaning.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    meaning.truncate(SEMANTIC_MAX_RESULTS);
    keyword.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then(b.1.total_cmp(&a.1))
            .then(b.2.cmp(&a.2))
            .then(a.3.cmp(&b.3))
            .then(b.4.cmp(&a.4))
    });
    keyword.truncate(KEYWORD_LIST);
    // Global keys: (mailbox position, id) packed into one list per ranking.
    let key = |position: usize, id: u64| (position, id);
    let mut keys: Vec<(usize, u64)> = Vec::new();
    let mut index_of: HashMap<(usize, u64), u64> = HashMap::new();
    let mut intern = |k: (usize, u64)| -> u64 {
        *index_of.entry(k).or_insert_with(|| {
            keys.push(k);
            (keys.len() - 1) as u64
        })
    };
    let meaning_list: Vec<u64> = meaning
        .iter()
        .map(|(_, p, id)| intern(key(*p, *id)))
        .collect();
    let keyword_list: Vec<u64> = keyword
        .iter()
        .map(|(_, _, _, p, id)| intern(key(*p, *id)))
        .collect();
    let date_of = |k: u64| -> i64 {
        keys.get(k as usize)
            .and_then(|(p, id)| all_candidates.get(*p).and_then(|c| c.get(*id)))
            .map_or(0, |c| c.date)
    };
    let fused = rrf(&[&keyword_list, &meaning_list], |a, b| {
        date_of(b).cmp(&date_of(a)).then(a.cmp(&b))
    });
    let mut ordered: Vec<(usize, Candidate)> = fused
        .iter()
        .filter_map(|(_, k)| {
            let (p, id) = keys.get(*k as usize)?;
            all_candidates.get(*p)?.get(*id).map(|c| (*p, *c))
        })
        .collect();
    match opts.sort {
        SortOrder::Relevance => {}
        SortOrder::DateDesc => ordered.sort_by(|a, b| {
            b.1.date
                .cmp(&a.1.date)
                .then(a.0.cmp(&b.0))
                .then(b.1.id.cmp(&a.1.id))
        }),
        SortOrder::DateAsc => ordered.sort_by(|a, b| {
            a.1.date
                .cmp(&b.1.date)
                .then(a.0.cmp(&b.0))
                .then(a.1.id.cmp(&b.1.id))
        }),
    }
    let total = ordered.len() as u64;
    let page: Vec<(usize, Candidate)> = ordered
        .into_iter()
        .skip(offset)
        .take(window - offset)
        .collect();
    let mut slots: Vec<Option<MailboxSearchItem>> = vec![None; page.len()];
    for (position, source) in sources.iter().enumerate() {
        let (slot_indices, addresses): (Vec<usize>, Vec<DocAddress>) = page
            .iter()
            .enumerate()
            .filter(|(_, (p, _))| *p == position)
            .map(|(i, (_, c))| (i, c.address))
            .unzip();
        let Some(searcher) = searchers.get(position).filter(|_| !addresses.is_empty()) else {
            continue;
        };
        let mut translator = Translator::new(searcher, &source.index.fields);
        let tquery = translator.translate(&source.query.root)?;
        let mut summaries = source.index.summaries(
            searcher,
            &translator,
            &source.query.root,
            &addresses,
            opts.with_snippets,
        )?;
        mark_meaning_only(searcher, &*tquery, &addresses, &mut summaries)?;
        for (slot, summary) in slot_indices.into_iter().zip(summaries) {
            if let Some(entry) = slots.get_mut(slot) {
                *entry = Some(MailboxSearchItem {
                    mailbox_id: source.mailbox_id.to_string(),
                    summary,
                });
            }
        }
    }
    if covered_total.0 < covered_total.1 {
        push_warning(
            &mut warnings,
            incomplete_warning(covered_total.0, covered_total.1),
        );
    }
    Ok(MultiSearchResponse {
        total,
        items: slots.into_iter().flatten().collect(),
        highlight_terms,
        warnings,
        took_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::atomic::AtomicBool;

    use super::*;
    use crate::index::IndexedMessage;
    use crate::mbox::ParsedMessage;
    use crate::model::store::store_path;
    use crate::model::test_support::fake_model;
    use crate::query::{ParseContext, parse_with};

    /// Index of `(subject, body)` messages in `dir` (ids = positions, dates = 1000 + id).
    pub(crate) fn index_of(dir: &Path, messages: &[(&str, &str)]) -> MailboxIndex {
        let index = MailboxIndex::create(dir).expect("create");
        let writer = index.writer(50_000_000).expect("writer");
        for (i, (subject, body)) in messages.iter().enumerate() {
            let parsed = ParsedMessage {
                message_id: Some(format!("<m{i}@example.com>")),
                subject: Some((*subject).to_string()),
                text_body: Some((*body).to_string()),
                from: vec![crate::mbox::Address {
                    name: None,
                    address: Some(
                        if i % 2 == 0 {
                            "ann@example.com"
                        } else {
                            "bob@example.com"
                        }
                        .to_string(),
                    ),
                }],
                date: Some(1_000 + i as i64),
                ..ParsedMessage::default()
            };
            writer
                .add(&IndexedMessage {
                    id: i as u64,
                    offset: i as u64 * 1000,
                    length: 900,
                    parsed,
                })
                .expect("add");
        }
        writer.finish().expect("finish");
        index
    }

    fn ctx() -> ParseContext {
        ParseContext {
            now: 1_800_000_000,
            zone: crate::query::DateZone::Fixed(0),
        }
    }

    const MAIL: &[(&str, &str)] = &[
        (
            "Invoice March",
            "Please find the invoice attached, payment due.",
        ),
        ("Réunion", "La réunion de lancement est mardi."),
        ("Rust 1.80", "The new release of the compiler is out."),
        ("Vol annulé", "Votre vol est annulé, voyage reporté."),
        (
            "Facture",
            "Voici la facture du mois, merci pour le paiement.",
        ),
        ("Hello", "Just saying hello."),
    ];

    struct Fixture {
        _dir: tempfile::TempDir,
        index: MailboxIndex,
        store: std::path::PathBuf,
        model: crate::model::SemanticModel,
    }

    fn fixture(embed: bool) -> Fixture {
        let dir = tempfile::tempdir().expect("tempdir");
        let index = index_of(&dir.path().join("idx"), MAIL);
        let model = fake_model();
        let store = store_path(&dir.path().join("idx"));
        if embed {
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(1)
                .build()
                .expect("pool");
            crate::model::job::embed_mailbox(
                &index,
                &store,
                &model,
                &pool,
                &AtomicBool::new(false),
                &mut |_, _| {},
            )
            .expect("embed");
        }
        Fixture {
            _dir: dir,
            index,
            store,
            model,
        }
    }

    fn opts(sort: SortOrder) -> SearchOptions {
        SearchOptions {
            offset: 0,
            limit: 50,
            sort,
            with_snippets: true,
        }
    }

    fn run(f: &Fixture, query: &str, mode: SearchMode, sort: SortOrder) -> SearchResponse {
        let parsed = parse_with(query, &ctx());
        let vector = f.model.encode(&meaning_text(&parsed)).expect("vector");
        f.index
            .search_meaning(
                &parsed,
                &opts(sort),
                mode,
                &SemanticQuery {
                    vector: &vector,
                    store: &f.store,
                },
            )
            .expect("search")
    }

    fn ids(resp: &SearchResponse) -> Vec<u64> {
        resp.items.iter().map(|i| i.id).collect()
    }

    #[test]
    fn the_text_of_meaning_leaves_operators_and_negations_in_the_filter() {
        let q = parse_with(
            "facture from:bob -flight subject:urgent \"mars prochain\"",
            &ctx(),
        );
        let (text, filter) = split_meaning(&q.root);
        assert_eq!(text, "facture mars prochain");
        let rendered = format!("{filter:?}");
        assert!(rendered.contains("From"), "{rendered}");
        assert!(rendered.contains("Not"), "{rendered}");
        assert!(rendered.contains("Subject"), "{rendered}");
        assert!(!rendered.contains("facture"), "{rendered}");
        assert_eq!(
            meaning_text(&parse_with("from:bob after:2020/01/01", &ctx())),
            ""
        );
        assert_eq!(meaning_text(&parse_with("", &ctx())), "");
    }

    #[test]
    fn semantic_search_finds_a_topic_across_languages() {
        let f = fixture(true);
        let resp = run(&f, "invoice", SearchMode::Semantic, SortOrder::Relevance);
        let found = ids(&resp);
        assert!(found.len() >= 2, "{found:?}");
        let top: HashSet<u64> = found.iter().take(2).copied().collect();
        assert_eq!(top, HashSet::from([0, 4]), "{found:?}");
        // The French invoice has no keyword match: found by meaning only.
        let french = resp.items.iter().find(|i| i.id == 4).expect("facture");
        assert!(french.semantic_match);
        assert!(french.snippet.is_none());
        let english = resp.items.iter().find(|i| i.id == 0).expect("invoice");
        assert!(!english.semantic_match);
        assert!(resp.warnings.is_empty(), "{:?}", resp.warnings);
        assert_eq!(resp.total, found.len() as u64);
    }

    #[test]
    fn hybrid_keeps_keyword_matches_first_then_meaning() {
        let f = fixture(true);
        let resp = run(&f, "facture", SearchMode::Hybrid, SortOrder::Relevance);
        let found = ids(&resp);
        assert_eq!(found.first(), Some(&4), "{found:?}");
        assert!(found.contains(&0), "{found:?}");
        assert!(resp.items[0].snippet.is_some());
        assert!(resp.items.iter().any(|i| i.id == 0 && i.semantic_match));
        // Date sorts keep the same results.
        let by_date = run(&f, "facture", SearchMode::Hybrid, SortOrder::DateDesc);
        let mut sorted = found.clone();
        sorted.sort_unstable_by(|a, b| b.cmp(a));
        assert_eq!(ids(&by_date), sorted);
    }

    #[test]
    fn operators_keep_filtering_in_meaning_modes() {
        let f = fixture(true);
        // Messages of bob are the odd ids: the French invoice (4) is ann's.
        let resp = run(
            &f,
            "invoice from:bob",
            SearchMode::Semantic,
            SortOrder::Relevance,
        );
        assert!(ids(&resp).iter().all(|id| id % 2 == 1), "{:?}", ids(&resp));
        let resp = run(
            &f,
            "invoice -facture",
            SearchMode::Hybrid,
            SortOrder::Relevance,
        );
        assert!(!ids(&resp).contains(&4), "{:?}", ids(&resp));
    }

    #[test]
    fn missing_vectors_add_the_incomplete_warning() {
        let f = fixture(false);
        let resp = run(&f, "invoice", SearchMode::Hybrid, SortOrder::Relevance);
        assert_eq!(ids(&resp), vec![0]);
        assert_eq!(resp.warnings, vec![incomplete_warning(0, 6)]);
        assert_eq!(
            resp.warnings[0].message,
            "AI search covers 0 of 6 messages for now"
        );
    }

    #[test]
    fn vectors_of_another_generation_are_not_trusted_before_the_job_checked_them() {
        let dir = tempfile::tempdir().expect("tempdir");
        let model = fake_model();
        let before = index_of(
            &dir.path().join("a"),
            &[
                ("Invoice March", "Please find the invoice attached."),
                ("Flight cancelled", "Your flight is cancelled."),
                ("Meeting", "The meeting is on Tuesday."),
            ],
        );
        let store = store_path(&dir.path().join("a"));
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(1)
            .build()
            .expect("pool");
        let cancel = AtomicBool::new(false);
        crate::model::job::embed_mailbox(&before, &store, &model, &pool, &cancel, &mut |_, _| {})
            .expect("embed");
        // The first message was deleted from the mailbox: the reindex shifts every later id, and
        // the vectors move with the index (the swap of a reindex).
        let after = index_of(
            &dir.path().join("b"),
            &[
                ("Flight cancelled", "Your flight is cancelled."),
                ("Meeting", "The meeting is on Tuesday."),
            ],
        );
        crate::model::store::carry_over(&dir.path().join("a"), &dir.path().join("b"));
        let store = store_path(&dir.path().join("b"));
        let f = Fixture {
            _dir: dir,
            index: after,
            store,
            model,
        };
        let resp = run(&f, "facture", SearchMode::Semantic, SortOrder::Relevance);
        assert!(resp.items.is_empty(), "{:?}", ids(&resp));
        assert_eq!(resp.warnings, vec![incomplete_warning(0, 2)]);
        let hybrid = run(&f, "facture", SearchMode::Hybrid, SortOrder::Relevance);
        assert!(hybrid.items.iter().all(|i| !i.semantic_match));
        assert_eq!(hybrid.warnings, vec![incomplete_warning(0, 2)]);
        // Similar messages start from the v0.8 list, not from the vector of the invoice.
        let v08: Vec<u64> = f
            .index
            .similar(0, 5)
            .expect("v0.8")
            .iter()
            .map(|s| s.id)
            .collect();
        let similar: Vec<u64> = f
            .index
            .similar_meaning(0, 5, &f.store, 8)
            .expect("similar")
            .iter()
            .map(|s| s.id)
            .collect();
        assert_eq!(similar, v08);
        // Once the job has checked every record, the vectors are trusted again.
        crate::model::job::embed_mailbox(
            &f.index,
            &f.store,
            &f.model,
            &pool,
            &cancel,
            &mut |_, _| {},
        )
        .expect("job");
        let resp = run(&f, "flight", SearchMode::Semantic, SortOrder::Relevance);
        assert_eq!(ids(&resp).first(), Some(&0));
        assert!(resp.warnings.is_empty(), "{:?}", resp.warnings);
    }

    #[test]
    fn hybrid_keeps_every_keyword_match_beyond_the_fused_list() {
        let dir = tempfile::tempdir().expect("tempdir");
        let count = KEYWORD_LIST + 5;
        let subjects: Vec<String> = (0..count).map(|i| format!("Invoice {i}")).collect();
        let messages: Vec<(&str, &str)> = subjects
            .iter()
            .map(|s| (s.as_str(), "payment due"))
            .collect();
        let index = index_of(&dir.path().join("idx"), &messages);
        let f = Fixture {
            store: store_path(&dir.path().join("idx")),
            _dir: dir,
            index,
            model: fake_model(),
        };
        for sort in [SortOrder::DateDesc, SortOrder::Relevance] {
            let parsed = parse_with("invoice", &ctx());
            let vector = f.model.encode("invoice").expect("vector");
            let resp = f
                .index
                .search_meaning(
                    &parsed,
                    &SearchOptions {
                        offset: 0,
                        limit: 10,
                        sort,
                        with_snippets: false,
                    },
                    SearchMode::Hybrid,
                    &SemanticQuery {
                        vector: &vector,
                        store: &f.store,
                    },
                )
                .expect("search");
            assert_eq!(resp.total, count as u64, "{sort:?}");
            if sort == SortOrder::DateDesc {
                // The newest message comes first.
                assert_eq!(resp.items.first().map(|i| i.id), Some(count as u64 - 1));
            }
        }
    }

    #[test]
    fn rrf_orders_by_fused_rank_then_tie() {
        let fused = rrf(&[&[1, 2, 3], &[3, 1, 4]], |a, b| a.cmp(&b));
        let order: Vec<u64> = fused.iter().map(|(_, id)| *id).collect();
        assert_eq!(order, vec![1, 3, 2, 4]);
        let ties = rrf(&[&[7], &[5]], |a, b| a.cmp(&b));
        assert_eq!(
            ties.iter().map(|(_, id)| *id).collect::<Vec<_>>(),
            vec![5, 7]
        );
        assert!((fused[0].0 - (1.0 / 61.0 + 1.0 / 62.0)).abs() < 1e-12);
    }

    #[test]
    fn similar_messages_use_the_vectors_when_present() {
        let f = fixture(true);
        let similar = f.index.similar_meaning(0, 5, &f.store, 8).expect("similar");
        let found: Vec<u64> = similar.iter().map(|s| s.id).collect();
        assert_eq!(found.first(), Some(&4), "{found:?}");
        assert!(!found.contains(&0));
        // Without vectors: the v0.8 list.
        let bare = fixture(false);
        let v08 = bare.index.similar(0, 5).expect("v0.8");
        let same = bare
            .index
            .similar_meaning(0, 5, &bare.store, 8)
            .expect("fallback");
        assert_eq!(
            v08.iter().map(|s| s.id).collect::<Vec<_>>(),
            same.iter().map(|s| s.id).collect::<Vec<_>>()
        );
    }

    #[test]
    fn several_mailboxes_fuse_their_meaning_lists() {
        let a = fixture(true);
        let b = fixture(true);
        let query = parse_with("facture", &ctx());
        let vector = a.model.encode("facture").expect("vector");
        let sources = [
            MailboxSource {
                mailbox_id: "a",
                index: &a.index,
                query: &query,
            },
            MailboxSource {
                mailbox_id: "b",
                index: &b.index,
                query: &query,
            },
        ];
        let stores = [a.store.as_path(), b.store.as_path()];
        let resp = search_many_meaning(
            &sources,
            &stores,
            &vector,
            &opts(SortOrder::Relevance),
            SearchMode::Hybrid,
        )
        .expect("search");
        let keys: Vec<(String, u64)> = resp
            .items
            .iter()
            .map(|i| (i.mailbox_id.clone(), i.summary.id))
            .collect();
        assert!(keys.len() >= 4, "{keys:?}");
        let firsts: HashSet<(String, u64)> = keys.iter().take(2).cloned().collect();
        assert_eq!(
            firsts,
            HashSet::from([("a".to_string(), 4), ("b".to_string(), 4)])
        );
        assert!(resp.items.iter().any(|i| i.summary.semantic_match));
        assert!(resp.warnings.is_empty(), "{:?}", resp.warnings);
    }
}
