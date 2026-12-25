//! Tantivy full-text index of a mailbox: schema, writing, search, facets.
//!
//! Schema and tokenizers: spec §4. AST → tantivy query translation: spec §3.2.
//! The public methods below form the contract used by `indexer`, `state` and `commands`. The
//! internal structure of `MailboxIndex` / `IndexWriterHandle` is free.

mod document;
pub mod indexer;
mod keys;
mod matched;
mod multi;
pub mod people;
pub mod schema;
mod search;
pub mod semantic;
mod similar;
mod stats;
mod tokenizers;

#[cfg(test)]
mod attachment_tests;

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::path::Path;
use std::time::Instant;

use serde::{Deserialize, Serialize};
use tantivy::collector::sort_key::{SortBySimilarityScore, SortByStaticFastValue};
use tantivy::collector::{Count, FacetCollector, TopDocs};
use tantivy::query::{AllQuery, BooleanQuery, Occur, Query as TQuery, TermQuery, TermSetQuery};
use tantivy::schema::{Facet, IndexRecordOption};
use tantivy::snippet::SnippetGenerator;
use tantivy::{
    DocAddress, Index, IndexReader, IndexWriter, Order, ReloadPolicy, Searcher, TantivyDocument,
};

use crate::error::{AppError, Result};
use crate::mbox::{Address, ParsedMessage};
use crate::query::{Query, Warning, merge_warnings};

use self::document::{
    build_document, location_of, normalize_ws, stored_attachment_text, stored_body, summary_of,
};
use self::keys::KeyCollector;
pub use self::multi::{
    MAX_MULTI_SEARCH_WINDOW, MailboxSearchItem, MailboxSource, MultiSearchResponse, search_many,
};
use self::schema::{F_DATE, F_ID, F_LABEL_FACET, Fields, build_schema};
use self::search::{Translator, normalize_id};
pub use self::people::{
    APP_PEOPLE_PAGE, DEFAULT_PEOPLE_LIMIT, MAX_PEOPLE_LIMIT, PeopleDirectory, PeopleFilter,
    PeopleOrder, PeopleResponse, PeopleSort, Person,
};
pub use self::semantic::{SearchMode, SemanticQuery, search_many_meaning};
pub use self::similar::MAX_SIMILAR_LIMIT;
pub use self::stats::{DEFAULT_STATS_LIMIT, GroupBy, MAX_STATS_LIMIT, Stats, StatsBucket};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SortOrder {
    #[default]
    DateDesc,
    DateAsc,
    Relevance,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchOptions {
    pub offset: usize,
    pub limit: usize,
    pub sort: SortOrder,
    /// Generate a highlighted snippet (`snippet`) for every result.
    pub with_snippets: bool,
}

impl Default for SearchOptions {
    fn default() -> Self {
        SearchOptions {
            offset: 0,
            limit: 50,
            sort: SortOrder::DateDesc,
            with_snippets: true,
        }
    }
}

/// Field in which a positive text term of the query matched a result
/// ([`MessageSummary::matched_in`]). Names follow the query operators: `filename` is the
/// attachment names, `attachment` the text extracted from the attachments.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MatchField {
    Subject,
    From,
    To,
    Cc,
    Bcc,
    Body,
    Filename,
    Label,
    Attachment,
}

/// Summary of a message for the list (everything comes from the stored fields of the index).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessageSummary {
    pub id: u64,
    pub message_id: Option<String>,
    pub thread_id: String,
    /// Unix seconds, UTC; `None` if unknown.
    pub date: Option<i64>,
    pub from: Vec<Address>,
    pub to: Vec<Address>,
    pub cc: Vec<Address>,
    pub subject: String,
    /// First 160 characters of the text body (without highlighting).
    pub preview: String,
    /// Highlighted snippet: HTML-escaped text, matches in `<b>…</b>`, taken from the body, or
    /// from the attachment text when the body has no match (v0.6). `None` if not requested or
    /// if no term matches in the stored body or attachment text.
    pub snippet: Option<String>,
    pub has_attachment: bool,
    pub attachment_count: u32,
    pub attachment_names: Vec<String>,
    pub labels: Vec<String>,
    pub size: u64,
    /// Applied tags (annotation layer); filled by the state layer, empty on the index side.
    #[serde(default)]
    pub tag_ids: Vec<String>,
    /// Virtual folders containing the message; filled by the state layer, empty on the index side.
    #[serde(default)]
    pub folder_ids: Vec<String>,
    /// Search results only (v0.6): fields in which a positive text term of the query matched
    /// this message, in [`MatchField`] order, without duplicates. Empty outside search results
    /// and for a query without positive text terms. A match found only in the attachments is
    /// `["attachment"]` (or contains `attachment` and neither `subject` nor `body`).
    #[serde(default)]
    pub matched_in: Vec<MatchField>,
    /// Search results only (v0.6): the message matches the query only through the text of its
    /// attachments (it would not match if its attachments had no text). `false` elsewhere.
    #[serde(default)]
    pub attachment_match: bool,
    /// Meaning search results only (local model): the message is in the results
    /// of a `semantic` or `hybrid` search only through its vector (it does not match the keyword
    /// query); its `snippet` is then `None` and `matched_in` empty. `false` elsewhere.
    #[serde(default)]
    pub semantic_match: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchResponse {
    /// Total number of matches (not only the page).
    pub total: u64,
    pub items: Vec<MessageSummary>,
    /// Terms to highlight in the UI (from `Query::highlight_terms`).
    pub highlight_terms: Vec<String>,
    /// Parser, translation and annotation warnings, deduplicated (`query::push_warning`).
    pub warnings: Vec<Warning>,
    pub took_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LabelCount {
    pub label: String,
    pub count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Suggestion {
    pub value: String,
    pub count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct IndexStats {
    pub num_docs: u64,
    pub date_min: Option<i64>,
    pub date_max: Option<i64>,
}

/// Result of [`MailboxIndex::keys_matching`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MatchingKeys {
    /// `(id, annotation key)` of every matching message, sorted by `id`.
    Found(Vec<(u64, String)>),
    /// Number of matches, above the requested cap: nothing is collected.
    TooMany(u64),
}

/// Message ready to be indexed.
#[derive(Debug, Clone)]
pub struct IndexedMessage {
    pub id: u64,
    pub offset: u64,
    pub length: u64,
    pub parsed: ParsedMessage,
}

/// Maximum `limit` of a search page.
pub const MAX_SEARCH_LIMIT: usize = 200;
/// Maximum number of messages returned by `thread`.
const MAX_THREAD_LIMIT: usize = 10_000;
/// Maximum length (characters) of a snippet.
const SNIPPET_MAX_CHARS: usize = 160;
/// Bounds of the writer memory budget (tantivy requires ≥ 15 MB per thread).
const MIN_WRITER_HEAP: usize = 15_000_000;
const MAX_WRITER_HEAP: usize = 2_000_000_000;

/// Thread identifier: `X-GM-THRID`, else the first entry of `References`, else `In-Reply-To`,
/// else `Message-ID`, else `"msg-<fallback_id>"`. Normalised (without `<>`, trimmed).
pub fn compute_thread_id(parsed: &ParsedMessage, fallback_id: u64) -> String {
    let candidates = parsed
        .gmail_thread_id
        .iter()
        .chain(parsed.references.first())
        .chain(parsed.in_reply_to.iter())
        .chain(parsed.message_id.iter());
    for candidate in candidates {
        let normalized = normalize_id(candidate);
        if !normalized.is_empty() {
            return normalized;
        }
    }
    format!("msg-{fallback_id}")
}

/// Tantivy index of a mailbox (opened for reading; `writer()` to write).
pub struct MailboxIndex {
    index: Index,
    reader: IndexReader,
    fields: Fields,
}

impl MailboxIndex {
    /// Creates an empty index in `dir` (emptying it if it exists).
    pub fn create(dir: &Path) -> Result<Self> {
        if dir.exists() {
            std::fs::remove_dir_all(dir)?;
        }
        std::fs::create_dir_all(dir)?;
        let index = Index::create_in_dir(dir, build_schema())?;
        Self::from_index(index)
    }

    /// Opens an existing index.
    pub fn open(dir: &Path) -> Result<Self> {
        if !dir.is_dir() {
            return Err(AppError::Index(format!(
                "index not found: {}",
                dir.display()
            )));
        }
        let index = Index::open_in_dir(dir)?;
        Self::from_index(index)
    }

    fn from_index(index: Index) -> Result<Self> {
        // Custom tokenizers are not persisted: register them on every opening.
        tokenizers::register_all(index.tokenizers());
        let fields = Fields::from_schema(&index.schema())?;
        let reader = index
            .reader_builder()
            .reload_policy(ReloadPolicy::Manual)
            .try_into()?;
        Ok(MailboxIndex {
            index,
            reader,
            fields,
        })
    }

    /// Gets a writer (only one at a time per index).
    pub fn writer(&self, heap_bytes: usize) -> Result<IndexWriterHandle> {
        let heap = heap_bytes.clamp(MIN_WRITER_HEAP, MAX_WRITER_HEAP);
        let writer: IndexWriter<TantivyDocument> = self.index.writer(heap)?;
        Ok(IndexWriterHandle {
            writer,
            fields: self.fields,
            reader: self.reader.clone(),
        })
    }

    /// Generation of the indexed content (v0.7, staleness of dynamic folders): a hash of the
    /// ids of the segments seen by the reader and of their delete opstamps. It changes when the
    /// index is rebuilt or committed again and stays the same across restarts.
    pub fn generation(&self) -> u64 {
        generation_of(&self.reader.searcher())
    }

    /// Reloads the reader after an external commit.
    pub fn reload(&self) -> Result<()> {
        self.reader.reload()?;
        Ok(())
    }

    pub fn search(&self, query: &Query, opts: &SearchOptions) -> Result<SearchResponse> {
        let started = Instant::now();
        let searcher = self.reader.searcher();
        let mut translator = Translator::new(&searcher, &self.fields);
        let tquery = translator.translate(&query.root)?;

        let limit = opts.limit.min(MAX_SEARCH_LIMIT);
        let num_docs = usize::try_from(searcher.num_docs()).unwrap_or(usize::MAX);
        let offset = opts.offset.min(num_docs);
        let tiers = self.tiers(&searcher, &translator, &*tquery, &query.root, opts.sort)?;
        let (total, addresses) = if limit == 0 {
            (searcher.search(&*tquery, &Count)?, Vec::new())
        } else {
            let range = offset..offset.saturating_add(limit);
            self.top_docs(&searcher, &*tquery, range, opts.sort, tiers.as_ref())?
        };

        let items = self.summaries(
            &searcher,
            &translator,
            &query.root,
            &addresses,
            opts.with_snippets,
        )?;

        Ok(SearchResponse {
            total: total as u64,
            items,
            highlight_terms: query.highlight_terms.clone(),
            warnings: merge_warnings(&query.warnings, translator.warnings()),
            took_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        })
    }

    /// Summaries of the documents at `addresses` (in that order) with their snippet (body,
    /// else attachment text), `matched_in` and `attachment_match`, for the query `root`
    /// translated by `translator`.
    fn summaries(
        &self,
        searcher: &Searcher,
        translator: &Translator<'_>,
        root: &crate::query::Node,
        addresses: &[DocAddress],
        with_snippets: bool,
    ) -> Result<Vec<MessageSummary>> {
        let snippet_generator = |query: Option<Box<dyn TQuery>>, field| -> Result<_> {
            match query {
                Some(q) if with_snippets => {
                    let mut generator = SnippetGenerator::create(searcher, &*q, field)?;
                    generator.set_max_num_chars(SNIPPET_MAX_CHARS);
                    Ok(Some(generator))
                }
                _ => Ok(None),
            }
        };
        let generator = snippet_generator(translator.snippet_query(), self.fields.body)?;
        let attachment_generator = snippet_generator(
            translator.attachment_snippet_query(),
            self.fields.attachment_text,
        )?;

        let mut items = Vec::with_capacity(addresses.len());
        for address in addresses {
            let doc: TantivyDocument = searcher.doc(*address)?;
            let mut summary = summary_of(&self.fields, &doc);
            if let Some(generator) = &generator {
                let body = normalize_ws(&stored_body(&self.fields, &doc));
                let snippet = generator.snippet(&body);
                if !snippet.is_empty() {
                    summary.snippet = Some(snippet.to_html());
                }
            }
            if summary.snippet.is_none()
                && let Some(generator) = &attachment_generator
            {
                let text = normalize_ws(&stored_attachment_text(&self.fields, &doc));
                let snippet = generator.snippet(&text);
                if !snippet.is_empty() {
                    summary.snippet = Some(snippet.to_html());
                }
            }
            items.push(summary);
        }
        matched::fill_matched_in(searcher, &translator.match_queries(), addresses, &mut items)?;
        if items
            .iter()
            .any(|i| i.matched_in == [MatchField::Attachment])
        {
            let mut without = Translator::without_attachments(searcher, &self.fields);
            let query = without.translate(root)?;
            matched::fill_attachment_match(searcher, &*query, addresses, &mut items)?;
        }
        Ok(items)
    }

    /// Relevance tiers ([`search::relevance_tiers`]) of a query sorted by relevance whose free
    /// text reaches the attachment text; `None` otherwise (one tier).
    pub(crate) fn tiers(
        &self,
        searcher: &Searcher,
        translator: &Translator<'_>,
        query: &dyn TQuery,
        root: &crate::query::Node,
        sort: SortOrder,
    ) -> Result<Option<search::Tiers>> {
        if sort != SortOrder::Relevance || !translator.searches_attachment_text() {
            return Ok(None);
        }
        let without = Translator::without_attachments(searcher, &self.fields).translate(root)?;
        Ok(Some(search::relevance_tiers(query, without)))
    }

    /// Total count + addresses of the requested page, according to the sort order. Under
    /// relevance sort with `tiers`, the first tier is listed before the second.
    ///
    /// Deep pagination (SRCH-8): `TopDocs::for_doc_range` collects the best `offset + limit`
    /// documents then skips the first `offset`; for that, tantivy 0.27 keeps a buffer of at most
    /// 2 × (`offset + limit`) entries per segment, pruned by threshold. Time stays linear in the
    /// number of matches and memory in O(`offset`) (a few dozen bytes per entry and per
    /// segment), `offset` being bounded by [`MailboxIndex::search`] to the number of documents:
    /// the worst case is only reached by scrolling the list to the very end. No cursor-based
    /// pagination (`search_after`): useless for the infinite scrolling of the UI.
    fn top_docs(
        &self,
        searcher: &Searcher,
        query: &dyn TQuery,
        range: std::ops::Range<usize>,
        sort: SortOrder,
        tiers: Option<&search::Tiers>,
    ) -> Result<(usize, Vec<DocAddress>)> {
        fn strip<K>(docs: Vec<(K, DocAddress)>) -> Vec<DocAddress> {
            docs.into_iter().map(|(_, a)| a).collect()
        }
        let by_date = |order: Order| {
            (
                (SortByStaticFastValue::<i64>::for_field(F_DATE), order),
                (SortByStaticFastValue::<u64>::for_field(F_ID), order),
            )
        };
        Ok(match sort {
            SortOrder::DateDesc => {
                let collector = TopDocs::for_doc_range(range).order_by(by_date(Order::Desc));
                let (n, docs) = searcher.search(query, &(Count, collector))?;
                (n, strip(docs))
            }
            SortOrder::DateAsc => {
                let collector = TopDocs::for_doc_range(range).order_by(by_date(Order::Asc));
                let (n, docs) = searcher.search(query, &(Count, collector))?;
                (n, strip(docs))
            }
            SortOrder::Relevance => {
                let by_score = |range: std::ops::Range<usize>| {
                    TopDocs::for_doc_range(range).order_by((
                        (SortBySimilarityScore, Order::Desc),
                        (SortByStaticFastValue::<i64>::for_field(F_DATE), Order::Desc),
                    ))
                };
                match tiers {
                    None => {
                        let (n, docs) = searcher.search(query, &(Count, by_score(range)))?;
                        (n, strip(docs))
                    }
                    Some((primary, secondary)) => {
                        let (first, mut docs) =
                            searcher.search(&**primary, &(Count, by_score(range.clone())))?;
                        let rest =
                            range.start.saturating_sub(first)..range.end.saturating_sub(first);
                        let second = if rest.is_empty() {
                            searcher.search(&**secondary, &Count)?
                        } else {
                            let (n, more) =
                                searcher.search(&**secondary, &(Count, by_score(rest)))?;
                            docs.extend(more);
                            n
                        };
                        (first + second, strip(docs))
                    }
                }
            }
        })
    }

    /// `(id, annotation key)` of the documents matching `query`, sorted by `id`.
    fn collect_keys(&self, searcher: &Searcher, query: &dyn TQuery) -> Result<Vec<(u64, String)>> {
        let mut pairs = searcher.search(query, &KeyCollector)?;
        pairs.sort_unstable();
        pairs.dedup();
        Ok(pairs)
    }

    /// Annotation keys (`annotations::message_key`) of the existing messages `ids`, sorted by
    /// `id`; unknown ids are ignored.
    pub fn keys_for_ids(&self, ids: &[u64]) -> Result<Vec<(u64, String)>> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let searcher = self.reader.searcher();
        let field = self.fields.id;
        let query = TermSetQuery::new(
            ids.iter()
                .map(|id| tantivy::Term::from_field_u64(field, *id)),
        );
        self.collect_keys(&searcher, &query)
    }

    /// Messages carrying one of the annotation keys `keys`: `(id, key)` sorted by `id`. A key may
    /// designate several messages (duplicated Message-ID); a key not found is absent.
    pub fn ids_for_keys(&self, keys: &[String]) -> Result<Vec<(u64, String)>> {
        if keys.is_empty() {
            return Ok(Vec::new());
        }
        let searcher = self.reader.searcher();
        let field = self.fields.message_key;
        let query = TermSetQuery::new(
            keys.iter()
                .map(|key| tantivy::Term::from_field_text(field, key)),
        );
        self.collect_keys(&searcher, &query)
    }

    /// Every message matching `query` (no pagination), with its annotation key, or
    /// [`MatchingKeys::TooMany`] if there are more than `cap`.
    pub fn keys_matching(&self, query: &Query, cap: usize) -> Result<MatchingKeys> {
        let searcher = self.reader.searcher();
        let mut translator = Translator::new(&searcher, &self.fields);
        let tquery = translator.translate(&query.root)?;
        let total = searcher.search(&*tquery, &Count)?;
        if total > cap {
            return Ok(MatchingKeys::TooMany(total as u64));
        }
        Ok(MatchingKeys::Found(self.collect_keys(&searcher, &*tquery)?))
    }

    /// Stored document of the message `id`, if it exists.
    fn doc_by_id(&self, id: u64) -> Result<Option<TantivyDocument>> {
        let searcher = self.reader.searcher();
        let query = TermQuery::new(
            tantivy::Term::from_field_u64(self.fields.id, id),
            IndexRecordOption::Basic,
        );
        let hits = searcher.search(&query, &TopDocs::with_limit(1).order_by_score())?;
        match hits.first() {
            Some((_, address)) => Ok(Some(searcher.doc(*address)?)),
            None => Ok(None),
        }
    }

    pub fn summary(&self, id: u64) -> Result<Option<MessageSummary>> {
        Ok(self
            .doc_by_id(id)?
            .map(|doc| summary_of(&self.fields, &doc)))
    }

    /// `(offset, length)` of the message in the mbox file.
    pub fn location(&self, id: u64) -> Result<Option<(u64, u64)>> {
        Ok(self
            .doc_by_id(id)?
            .and_then(|doc| location_of(&self.fields, &doc)))
    }

    /// Messages of a thread, sorted by ascending date.
    pub fn thread(&self, thread_id: &str, limit: usize) -> Result<Vec<MessageSummary>> {
        let limit = limit.min(MAX_THREAD_LIMIT);
        if limit == 0 {
            return Ok(Vec::new());
        }
        let searcher = self.reader.searcher();
        let query = TermQuery::new(
            tantivy::Term::from_field_text(self.fields.thread_id, &normalize_id(thread_id)),
            IndexRecordOption::Basic,
        );
        let collector = TopDocs::with_limit(limit).order_by((
            (SortByStaticFastValue::<i64>::for_field(F_DATE), Order::Asc),
            (SortByStaticFastValue::<u64>::for_field(F_ID), Order::Asc),
        ));
        let hits = searcher.search(&query, &collector)?;
        let mut out = Vec::with_capacity(hits.len());
        for (_, address) in hits {
            let doc: TantivyDocument = searcher.doc(address)?;
            out.push(summary_of(&self.fields, &doc));
        }
        Ok(out)
    }

    /// Label counters (facets), sorted by descending count then name.
    pub fn label_counts(&self) -> Result<Vec<LabelCount>> {
        let searcher = self.reader.searcher();
        let mut collector = FacetCollector::for_field(F_LABEL_FACET);
        collector.add_facet(Facet::from_path(["label"]));
        let counts = searcher.search(&AllQuery, &collector)?;
        let mut out: Vec<LabelCount> = counts
            .get(Facet::from_path(["label"]))
            .filter_map(|(facet, count)| {
                facet.to_path().last().map(|label| LabelCount {
                    label: (*label).to_string(),
                    count,
                })
            })
            .collect();
        out.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.label.cmp(&b.label)));
        Ok(out)
    }

    pub fn stats(&self) -> Result<IndexStats> {
        let searcher = self.reader.searcher();
        let known_dates = BooleanQuery::new(vec![
            (Occur::Must, Box::new(AllQuery) as Box<dyn TQuery>),
            (
                Occur::MustNot,
                Box::new(TermQuery::new(
                    tantivy::Term::from_field_i64(self.fields.date, 0),
                    IndexRecordOption::Basic,
                )),
            ),
        ]);
        let extreme = |order: Order| -> Result<Option<i64>> {
            let collector = TopDocs::with_limit(1).order_by_fast_field::<i64>(F_DATE, order);
            let hits = searcher.search(&known_dates, &collector)?;
            Ok(hits.first().and_then(|(value, _)| *value))
        };
        Ok(IndexStats {
            num_docs: searcher.num_docs(),
            date_min: extreme(Order::Asc)?,
            date_max: extreme(Order::Desc)?,
        })
    }

    /// Sender addresses starting with `prefix` (lowercase), most frequent first.
    pub fn suggest_senders(&self, prefix: &str, limit: usize) -> Result<Vec<Suggestion>> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let prefix = prefix.trim().to_lowercase();
        let prefix_bytes = prefix.as_bytes();
        let searcher = self.reader.searcher();
        let mut counts: HashMap<String, u64> = HashMap::new();
        for segment in searcher.segment_readers() {
            let inverted = segment.inverted_index(self.fields.from_addr)?;
            let mut stream = inverted.terms().range().ge(prefix_bytes).into_stream()?;
            while stream.advance() {
                let key = stream.key();
                if !key.starts_with(prefix_bytes) {
                    break;
                }
                if let Ok(value) = std::str::from_utf8(key) {
                    *counts.entry(value.to_string()).or_insert(0) +=
                        u64::from(stream.value().doc_freq);
                }
            }
        }
        let mut out: Vec<Suggestion> = counts
            .into_iter()
            .map(|(value, count)| Suggestion { value, count })
            .collect();
        out.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.value.cmp(&b.value)));
        out.truncate(limit);
        Ok(out)
    }
}

/// Write handle. `add` takes `&self` to allow adding from several threads (rayon).
pub struct IndexWriterHandle {
    writer: IndexWriter<TantivyDocument>,
    fields: Fields,
    /// Reader of the originating `MailboxIndex`, reloaded after every commit.
    reader: IndexReader,
}

impl IndexWriterHandle {
    pub fn add(&self, msg: &IndexedMessage) -> Result<()> {
        self.writer
            .add_document(build_document(&self.fields, msg))?;
        Ok(())
    }

    pub fn commit(&mut self) -> Result<()> {
        self.writer.commit()?;
        self.reader.reload()?;
        Ok(())
    }

    /// Final commit + wait for the segment merges. If the commit fails, writing is abandoned as
    /// by [`IndexWriterHandle::abort`] (files released).
    pub fn finish(mut self) -> Result<()> {
        if let Err(e) = self.writer.commit() {
            if let Err(abort) = self.abort() {
                log::warn!("abandoning the write after a failed commit: {abort}");
            }
            return Err(e.into());
        }
        self.writer.wait_merging_threads()?;
        self.reader.reload()?;
        Ok(())
    }

    /// Abort (cancellation, error): rolls back the uncommitted documents then **waits for the
    /// segment merges to finish**, which otherwise continue after the writer is dropped while
    /// keeping files open/mapped. Call it before deleting the index directory (on Windows, a
    /// mapped file cannot be deleted).
    pub fn abort(mut self) -> Result<()> {
        let rolled_back = self.writer.rollback();
        let merged = self.writer.wait_merging_threads();
        rolled_back?;
        merged?;
        Ok(())
    }
}

/// [`MailboxIndex::generation`] of the segments seen by `searcher`.
pub(crate) fn generation_of(searcher: &Searcher) -> u64 {
    let mut hasher = blake3::Hasher::new();
    for (segment, deletes) in searcher.generation().segments() {
        hasher.update(segment.uuid_string().as_bytes());
        hasher.update(&deletes.unwrap_or(u64::MAX).to_le_bytes());
    }
    let hash = hasher.finalize();
    let mut bytes = [0u8; 8];
    bytes.copy_from_slice(&hash.as_bytes()[..8]);
    u64::from_le_bytes(bytes)
}
