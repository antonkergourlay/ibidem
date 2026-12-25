//! Search over several mailboxes (v0.6): each index answers its own (already resolved) query,
//! the hits are merged by date or relevance, and only the requested page is loaded.

use std::cmp::Ordering;

use serde::{Deserialize, Serialize};
use tantivy::collector::{Count, TopDocs};
use tantivy::{DocAddress, Searcher};

use super::schema::{F_DATE, F_ID};
use super::search::Translator;
use super::{MAX_SEARCH_LIMIT, MailboxIndex, MessageSummary, SearchOptions, SortOrder};
use crate::error::Result;
use crate::query::{Query, Warning, merge_warnings};

/// Maximum `offset + limit` of [`search_many`]: deeper pages are empty.
pub const MAX_MULTI_SEARCH_WINDOW: usize = 10_000;

/// One mailbox of a [`search_many`] call. `query` is the query of this mailbox, with `tag:`
/// and `folder:` already resolved by the state layer (names differ between mailboxes).
pub struct MailboxSource<'a> {
    pub mailbox_id: &'a str,
    pub index: &'a MailboxIndex,
    pub query: &'a Query,
}

/// A result of [`search_many`]: the message summary (flattened) and its mailbox.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailboxSearchItem {
    pub mailbox_id: String,
    #[serde(flatten)]
    pub summary: MessageSummary,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultiSearchResponse {
    /// Sum of the matches of every mailbox.
    pub total: u64,
    pub items: Vec<MailboxSearchItem>,
    /// Union of the highlight terms of the queries, first occurrence order.
    pub highlight_terms: Vec<String>,
    /// Warnings of every query, deduplicated.
    pub warnings: Vec<Warning>,
    pub took_ms: u64,
}

struct Candidate {
    source: usize,
    address: DocAddress,
    date: i64,
    id: u64,
    score: f32,
    /// Relevance tier: 0 matches without attachment text, 1 only through it.
    tier: u8,
}

fn compare(sort: SortOrder, a: &Candidate, b: &Candidate) -> Ordering {
    match sort {
        SortOrder::DateDesc => b
            .date
            .cmp(&a.date)
            .then(a.source.cmp(&b.source))
            .then(b.id.cmp(&a.id)),
        SortOrder::DateAsc => a
            .date
            .cmp(&b.date)
            .then(a.source.cmp(&b.source))
            .then(a.id.cmp(&b.id)),
        SortOrder::Relevance => a
            .tier
            .cmp(&b.tier)
            .then(b.score.total_cmp(&a.score))
            .then(b.date.cmp(&a.date))
            .then(a.source.cmp(&b.source))
            .then(b.id.cmp(&a.id)),
    }
}

/// Date and id of a hit, from the fast fields (0 when unreadable).
pub(super) fn date_and_id(searcher: &Searcher, address: DocAddress) -> (i64, u64) {
    let fast = searcher.segment_reader(address.segment_ord).fast_fields();
    let date = fast
        .i64(F_DATE)
        .ok()
        .and_then(|c| c.first(address.doc_id))
        .unwrap_or(0);
    let id = fast
        .u64(F_ID)
        .ok()
        .and_then(|c| c.first(address.doc_id))
        .unwrap_or(0);
    (date, id)
}

/// Searches every source and merges the hits: `date_desc` / `date_asc` by date (then mailbox
/// order, then id), `relevance` by tier (the matches found without attachment text first, see
/// `search::relevance_tiers`), then score (BM25 scores of different mailboxes are compared as
/// is), then date. `opts.limit` is capped at `MAX_SEARCH_LIMIT`; pages beyond
/// [`MAX_MULTI_SEARCH_WINDOW`] are empty. Snippets and `matched_in` as in
/// [`MailboxIndex::search`].
pub fn search_many(
    sources: &[MailboxSource<'_>],
    opts: &SearchOptions,
) -> Result<MultiSearchResponse> {
    let started = std::time::Instant::now();
    let limit = opts.limit.min(MAX_SEARCH_LIMIT);
    let window = opts
        .offset
        .saturating_add(limit)
        .min(MAX_MULTI_SEARCH_WINDOW);
    let offset = opts.offset.min(window);

    let mut total = 0u64;
    let mut warnings: Vec<Warning> = Vec::new();
    let mut highlight_terms: Vec<String> = Vec::new();
    let mut searchers = Vec::with_capacity(sources.len());
    let mut candidates: Vec<Candidate> = Vec::new();
    for (position, source) in sources.iter().enumerate() {
        let searcher = source.index.reader.searcher();
        let mut translator = Translator::new(&searcher, &source.index.fields);
        let tquery = translator.translate(&source.query.root)?;
        warnings = merge_warnings(
            &warnings,
            &merge_warnings(&source.query.warnings, translator.warnings()),
        );
        for term in &source.query.highlight_terms {
            if !highlight_terms.contains(term) {
                highlight_terms.push(term.clone());
            }
        }
        if window == 0 {
            total += searcher.search(&*tquery, &Count)? as u64;
        } else if opts.sort == SortOrder::Relevance {
            let tiers = source.index.tiers(
                &searcher,
                &translator,
                &*tquery,
                &source.query.root,
                opts.sort,
            )?;
            let queries: Vec<(&dyn tantivy::query::Query, u8)> = match &tiers {
                None => vec![(&*tquery, 0)],
                Some((primary, secondary)) => vec![(&**primary, 0), (&**secondary, 1)],
            };
            for (query, tier) in queries {
                let (count, hits) = searcher.search(
                    query,
                    &(Count, TopDocs::with_limit(window).order_by_score()),
                )?;
                total += count as u64;
                for (score, address) in hits {
                    let (date, id) = date_and_id(&searcher, address);
                    candidates.push(Candidate {
                        source: position,
                        address,
                        date,
                        id,
                        score,
                        tier,
                    });
                }
            }
        } else {
            let (count, addresses) =
                source
                    .index
                    .top_docs(&searcher, &*tquery, 0..window, opts.sort, None)?;
            total += count as u64;
            for address in addresses {
                let (date, id) = date_and_id(&searcher, address);
                candidates.push(Candidate {
                    source: position,
                    address,
                    date,
                    id,
                    score: 0.0,
                    tier: 0,
                });
            }
        }
        searchers.push(searcher);
    }

    candidates.sort_by(|a, b| compare(opts.sort, a, b));
    let page: Vec<&Candidate> = candidates
        .iter()
        .skip(offset)
        .take(window - offset)
        .collect();
    let mut slots: Vec<Option<MailboxSearchItem>> = vec![None; page.len()];
    for (position, source) in sources.iter().enumerate() {
        let (slot_indices, addresses): (Vec<usize>, Vec<DocAddress>) = page
            .iter()
            .enumerate()
            .filter(|(_, c)| c.source == position)
            .map(|(i, c)| (i, c.address))
            .unzip();
        if addresses.is_empty() {
            continue;
        }
        let Some(searcher) = searchers.get(position) else {
            continue;
        };
        let mut translator = Translator::new(searcher, &source.index.fields);
        translator.translate(&source.query.root)?;
        let summaries = source.index.summaries(
            searcher,
            &translator,
            &source.query.root,
            &addresses,
            opts.with_snippets,
        )?;
        for (slot, summary) in slot_indices.into_iter().zip(summaries) {
            if let Some(entry) = slots.get_mut(slot) {
                *entry = Some(MailboxSearchItem {
                    mailbox_id: source.mailbox_id.to_string(),
                    summary,
                });
            }
        }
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
mod tests {
    use super::*;
    use crate::index::attachment_tests::{ctx, index_of, sender};
    use crate::mbox::ParsedMessage;
    use crate::query::parse_with;

    fn message(subject: &str, body: &str, date: i64) -> ParsedMessage {
        ParsedMessage {
            subject: Some(subject.to_string()),
            text_body: Some(body.to_string()),
            from: sender("x@example.com"),
            date: Some(date),
            ..ParsedMessage::default()
        }
    }

    fn opts(sort: SortOrder, offset: usize, limit: usize) -> SearchOptions {
        SearchOptions {
            offset,
            limit,
            sort,
            with_snippets: true,
        }
    }

    fn keys(resp: &MultiSearchResponse) -> Vec<(String, u64)> {
        resp.items
            .iter()
            .map(|i| (i.mailbox_id.clone(), i.summary.id))
            .collect()
    }

    #[test]
    fn merges_by_date_with_mailbox_ids_and_pages() {
        let (_a, first) = index_of(vec![
            message("alpha report", "budget", 100),
            message("other", "nothing", 300),
            message("gamma report", "budget", 500),
        ]);
        let (_b, second) = index_of(vec![
            message("beta report", "budget", 200),
            message("delta report", "budget", 400),
        ]);
        let query = parse_with("report", &ctx());
        let sources = [
            MailboxSource {
                mailbox_id: "a",
                index: &first,
                query: &query,
            },
            MailboxSource {
                mailbox_id: "b",
                index: &second,
                query: &query,
            },
        ];
        let resp = search_many(&sources, &opts(SortOrder::DateDesc, 0, 10)).expect("search");
        assert_eq!(resp.total, 4);
        let s = |m: &str, id: u64| (m.to_string(), id);
        assert_eq!(
            keys(&resp),
            vec![s("a", 2), s("b", 1), s("b", 0), s("a", 0)]
        );
        assert_eq!(resp.highlight_terms, vec!["report".to_string()]);
        assert_eq!(
            resp.items[0].summary.matched_in,
            vec![crate::index::MatchField::Subject]
        );

        let page = search_many(&sources, &opts(SortOrder::DateDesc, 1, 2)).expect("page");
        assert_eq!(keys(&page), vec![s("b", 1), s("b", 0)]);
        let asc = search_many(&sources, &opts(SortOrder::DateAsc, 0, 2)).expect("asc");
        assert_eq!(keys(&asc), vec![s("a", 0), s("b", 0)]);
        let count_only = search_many(&sources, &opts(SortOrder::DateDesc, 0, 0)).expect("count");
        assert_eq!((count_only.total, count_only.items.len()), (4, 0));
        let beyond = search_many(&sources, &opts(SortOrder::DateDesc, 50, 10)).expect("beyond");
        assert_eq!((beyond.total, beyond.items.len()), (4, 0));
    }

    #[test]
    fn relevance_merge_and_json_shape() {
        let (_a, first) = index_of(vec![message("telescope", "mirror", 100)]);
        let (_b, second) = index_of(vec![
            message("telescope telescope", "telescope mirror telescope", 50),
            message("unrelated", "garden", 60),
        ]);
        let query = parse_with("telescope", &ctx());
        let sources = [
            MailboxSource {
                mailbox_id: "a",
                index: &first,
                query: &query,
            },
            MailboxSource {
                mailbox_id: "b",
                index: &second,
                query: &query,
            },
        ];
        let resp = search_many(&sources, &opts(SortOrder::Relevance, 0, 10)).expect("search");
        assert_eq!(resp.total, 2);
        assert_eq!(resp.items.len(), 2);
        let json = serde_json::to_value(&resp.items[0]).expect("json");
        assert!(
            json.get("mailbox_id").is_some() && json.get("id").is_some(),
            "{json}"
        );
        assert!(json.get("summary").is_none(), "{json}");
    }
}
