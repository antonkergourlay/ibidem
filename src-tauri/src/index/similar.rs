//! Messages similar to a given one (v0.6): tantivy `MoreLikeThisQuery` on the subject, the body,
//! the attachment names and the attachment text, built from the stored fields of the message.

use std::collections::HashSet;

use tantivy::collector::TopDocs;
use tantivy::query::{
    AllQuery, BooleanQuery, MoreLikeThisQuery, Occur, Query as TQuery, TermQuery,
};
use tantivy::schema::{IndexRecordOption, OwnedValue, Value};
use tantivy::{TantivyDocument, Term};

use super::document::summary_of;
use super::search::normalize_id;
use super::{MailboxIndex, MessageSummary};
use crate::error::{AppError, Result};

/// Maximum `limit` of [`MailboxIndex::similar`].
pub const MAX_SIMILAR_LIMIT: usize = 50;
/// Maximum number of terms of the "more like this" query.
const MAX_QUERY_TERMS: usize = 30;
/// Below this number of messages, frequent words are not discarded (the ratio is meaningless).
const MIN_DOCS_FOR_FREQUENCY_CUT: u64 = 20;
/// Words present in more than this share of the messages are ignored (`MIN_DOCS_…` and more).
const MAX_DOC_FREQUENCY_RATIO: f64 = 0.5;
/// Common English and French words ignored by the similarity.
const STOP_WORDS: &[&str] = &[
    "the", "and", "for", "you", "your", "with", "that", "this", "are", "was", "have", "has",
    "from", "not", "but", "all", "can", "will", "our", "out", "about", "there", "their", "they",
    "what", "when", "which", "who", "would", "could", "should", "been", "were", "also", "into",
    "more", "than", "then", "them", "these", "those", "here", "just", "like", "some", "any", "les",
    "des", "une", "est", "pour", "que", "qui", "dans", "par", "sur", "pas", "plus", "avec", "vous",
    "nous", "mais", "ont", "aux", "sont", "ses", "son", "leur", "cette", "ces", "elle", "tout",
    "tous", "bien", "comme", "fait", "etre", "avoir", "merci", "bonjour",
];

fn stored_strings(doc: &TantivyDocument, field: tantivy::schema::Field) -> Vec<OwnedValue> {
    doc.get_all(field)
        .filter_map(|v| v.as_str().map(|s| OwnedValue::Str(s.to_string())))
        .collect()
}

/// Queries of the similar messages of one message: the "more like this" query and the query of
/// every other candidate, both with the exclusions (the message, its thread, its copies).
pub(super) struct SimilarParts {
    pub more_like_this: Box<dyn TQuery>,
    pub others: Box<dyn TQuery>,
}

impl MailboxIndex {
    /// Messages most similar to the message `id` (best first, at most `limit`, clamped to
    /// `1..=MAX_SIMILAR_LIMIT`). The message itself, the messages of its thread and the
    /// copies sharing its Message-ID are excluded; a Message-ID appears at most once in the
    /// results. `matched_in` and `snippet` are empty. Unknown `id`: `MessageNotFound`.
    pub fn similar(&self, id: u64, limit: usize) -> Result<Vec<MessageSummary>> {
        let limit = limit.clamp(1, MAX_SIMILAR_LIMIT);
        let parts = self
            .similar_parts(id)?
            .ok_or(AppError::MessageNotFound(id))?;
        let f = &self.fields;
        let searcher = self.reader.searcher();
        // Extra hits make room for the duplicates (same Message-ID) dropped below.
        let hits = searcher.search(
            &*parts.more_like_this,
            &TopDocs::with_limit(limit * 3).order_by_score(),
        )?;
        let mut seen = HashSet::new();
        let mut out = Vec::with_capacity(limit);
        for (_, address) in hits {
            let doc: TantivyDocument = searcher.doc(address)?;
            let item = summary_of(f, &doc);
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

    /// [`SimilarParts`] of the message `id`; `None` when it does not exist.
    pub(super) fn similar_parts(&self, id: u64) -> Result<Option<SimilarParts>> {
        let Some(doc) = self.doc_by_id(id)? else {
            return Ok(None);
        };
        let f = &self.fields;
        let searcher = self.reader.searcher();

        let mut doc_fields = Vec::new();
        let body: Vec<OwnedValue> = stored_strings(&doc, f.body_stored);
        for (field, values) in [
            (f.subject, stored_strings(&doc, f.subject)),
            (f.body, body),
            (f.attachment_names, stored_strings(&doc, f.attachment_names)),
            (
                f.attachment_text,
                stored_strings(&doc, f.attachment_text_stored),
            ),
        ] {
            if !values.is_empty() {
                doc_fields.push((field, values));
            }
        }
        let num_docs = searcher.num_docs();
        let mut builder = MoreLikeThisQuery::builder()
            .with_min_doc_frequency(1)
            .with_min_term_frequency(1)
            .with_max_query_terms(MAX_QUERY_TERMS)
            .with_min_word_length(3)
            .with_max_word_length(40)
            .with_stop_words(STOP_WORDS.iter().map(|w| (*w).to_string()).collect());
        if num_docs >= MIN_DOCS_FOR_FREQUENCY_CUT {
            let cut = (num_docs as f64 * MAX_DOC_FREQUENCY_RATIO).ceil() as u64;
            builder = builder.with_max_doc_frequency(cut.max(2));
        }
        let more_like_this = builder.with_document_fields(doc_fields);

        let mut exclusions: Vec<(Occur, Box<dyn TQuery>)> = vec![(
            Occur::MustNot,
            Box::new(TermQuery::new(
                Term::from_field_u64(f.id, id),
                IndexRecordOption::Basic,
            )),
        )];
        let summary = summary_of(f, &doc);
        if !summary.thread_id.is_empty() {
            exclusions.push((
                Occur::MustNot,
                Box::new(TermQuery::new(
                    Term::from_field_text(f.thread_id, &normalize_id(&summary.thread_id)),
                    IndexRecordOption::Basic,
                )),
            ));
        }
        if let Some(message_id) = summary.message_id.as_deref() {
            exclusions.push((
                Occur::MustNot,
                Box::new(TermQuery::new(
                    Term::from_field_text(f.message_id, message_id),
                    IndexRecordOption::Basic,
                )),
            ));
        }
        let with = |first: Box<dyn TQuery>| -> Box<dyn TQuery> {
            let mut clauses = vec![(Occur::Must, first)];
            clauses.extend(exclusions.iter().map(|(o, q)| (*o, q.box_clone())));
            Box::new(BooleanQuery::new(clauses))
        };
        Ok(Some(SimilarParts {
            more_like_this: with(Box::new(more_like_this)),
            others: with(Box::new(AllQuery)),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::attachment_tests::{index_of, sender};
    use crate::mbox::ParsedMessage;

    fn message(mid: &str, subject: &str, body: &str, refs: &[&str]) -> ParsedMessage {
        ParsedMessage {
            message_id: Some(mid.to_string()),
            references: refs.iter().map(|r| r.to_string()).collect(),
            subject: Some(subject.to_string()),
            text_body: Some(body.to_string()),
            from: sender("x@example.com"),
            ..ParsedMessage::default()
        }
    }

    fn fixture() -> (tempfile::TempDir, MailboxIndex) {
        index_of(vec![
            // 0: target.
            message(
                "a@x",
                "Telescope mirror grinding",
                "Grinding the telescope mirror with carborundum grit.",
                &[],
            ),
            // 1: reply in the same thread (excluded).
            message(
                "b@x",
                "Re: Telescope mirror grinding",
                "More telescope mirror grinding tips.",
                &["a@x"],
            ),
            // 2: similar, other thread.
            message(
                "c@x",
                "Mirror polishing",
                "Polishing a telescope mirror after grinding with pitch.",
                &[],
            ),
            // 3: duplicate of 2 (same Message-ID): appears once.
            message(
                "c@x",
                "Mirror polishing",
                "Polishing a telescope mirror after grinding with pitch.",
                &[],
            ),
            // 4: unrelated.
            message(
                "d@x",
                "Garden party",
                "Bring salads and drinks on Sunday.",
                &[],
            ),
            // 5: copy of the target (same Message-ID, excluded).
            message(
                "a@x",
                "Telescope mirror grinding",
                "Grinding the telescope mirror with carborundum grit.",
                &[],
            ),
            // 6: vaguely similar.
            message(
                "e@x",
                "Telescope eyepiece",
                "Choosing an eyepiece for the telescope.",
                &[],
            ),
        ])
    }

    #[test]
    fn similar_messages_exclude_self_thread_and_duplicates() {
        let (_dir, index) = fixture();
        let similar = index.similar(0, 10).expect("similar");
        let ids: Vec<u64> = similar.iter().map(|s| s.id).collect();
        assert_eq!(ids.first(), Some(&2), "{ids:?}");
        assert!(
            !ids.contains(&0) && !ids.contains(&1) && !ids.contains(&5),
            "{ids:?}"
        );
        assert!(!(ids.contains(&2) && ids.contains(&3)), "{ids:?}");
        assert!(!ids.contains(&4), "{ids:?}");
        assert!(ids.contains(&6), "{ids:?}");
    }

    #[test]
    fn limit_and_unknown_id() {
        let (_dir, index) = fixture();
        assert_eq!(index.similar(0, 1).expect("similar").len(), 1);
        assert!(matches!(
            index.similar(99, 5),
            Err(AppError::MessageNotFound(99))
        ));
        // A message without any useful word has no similar message.
        let (_dir, empty) = index_of(vec![ParsedMessage::default(), ParsedMessage::default()]);
        assert!(empty.similar(0, 5).expect("similar").is_empty());
    }
}
