//! `MessageSummary::matched_in`: which fields of each result hold a positive text term.

use std::collections::BTreeMap;

use tantivy::query::{EnableScoring, Query as TQuery};
use tantivy::{DocAddress, DocId, DocSet, Searcher};

use super::{MatchField, MessageSummary};
use crate::error::Result;

/// Fills `items[i].matched_in` (results at `addresses[i]`) from the per-field queries of
/// `Translator::match_queries`. One scorer per field and per segment, advanced in document
/// order: the cost is linear in the page size, not in the number of matches.
pub(super) fn fill_matched_in(
    searcher: &Searcher,
    queries: &[(MatchField, Box<dyn TQuery>)],
    addresses: &[DocAddress],
    items: &mut [MessageSummary],
) -> Result<()> {
    if queries.is_empty() || addresses.is_empty() {
        return Ok(());
    }
    let mut by_segment: BTreeMap<u32, Vec<(DocId, usize)>> = BTreeMap::new();
    for (index, address) in addresses.iter().enumerate() {
        by_segment
            .entry(address.segment_ord)
            .or_default()
            .push((address.doc_id, index));
    }
    for docs in by_segment.values_mut() {
        docs.sort_unstable();
    }
    for (field, query) in queries {
        let weight = query.weight(EnableScoring::disabled_from_searcher(searcher))?;
        for (segment_ord, docs) in &by_segment {
            let Some(segment) = searcher.segment_readers().get(*segment_ord as usize) else {
                continue;
            };
            let mut scorer = weight.scorer(segment, 1.0)?;
            for (doc, index) in docs {
                if scorer.doc() < *doc {
                    scorer.seek(*doc);
                }
                if scorer.doc() == *doc
                    && let Some(item) = items.get_mut(*index)
                {
                    item.matched_in.push(*field);
                }
            }
        }
    }
    // `queries` come in `MatchField` order, one per field: the lists are sorted and unique.
    Ok(())
}

/// Sets `attachment_match` on the items whose terms match only the attachment text
/// (`matched_in` is exactly `[Attachment]`) and that `without_attachments` (the query translated
/// by `Translator::without_attachments`) misses.
pub(super) fn fill_attachment_match(
    searcher: &Searcher,
    without_attachments: &dyn TQuery,
    addresses: &[DocAddress],
    items: &mut [MessageSummary],
) -> Result<()> {
    let candidates: Vec<usize> = items
        .iter()
        .enumerate()
        .filter(|(_, item)| item.matched_in == [MatchField::Attachment])
        .map(|(i, _)| i)
        .collect();
    if candidates.is_empty() {
        return Ok(());
    }
    let mut by_segment: BTreeMap<u32, Vec<(DocId, usize)>> = BTreeMap::new();
    for index in candidates {
        if let Some(address) = addresses.get(index) {
            by_segment
                .entry(address.segment_ord)
                .or_default()
                .push((address.doc_id, index));
        }
    }
    let weight = without_attachments.weight(EnableScoring::disabled_from_searcher(searcher))?;
    for (segment_ord, docs) in &mut by_segment {
        docs.sort_unstable();
        let Some(segment) = searcher.segment_readers().get(*segment_ord as usize) else {
            continue;
        };
        let mut scorer = weight.scorer(segment, 1.0)?;
        for (doc, index) in docs.iter() {
            if scorer.doc() < *doc {
                scorer.seek(*doc);
            }
            let matches_without = scorer.doc() == *doc;
            if let Some(item) = items.get_mut(*index) {
                item.attachment_match = !matches_without;
            }
        }
    }
    Ok(())
}
