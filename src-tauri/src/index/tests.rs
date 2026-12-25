//! Index tests (tempdir): ~15 hand-built messages, then searches.

use std::collections::BTreeSet;

use rayon::prelude::*;
use tempfile::TempDir;

use super::*;
use crate::mbox::{Address, Attachment, ParsedMessage};
use crate::query::{Node, Query, Term, TextField};

const WRITER_HEAP: usize = 15_000_000;

fn ts(y: i32, m: u32, d: u32) -> i64 {
    chrono::NaiveDate::from_ymd_opt(y, m, d)
        .and_then(|d| d.and_hms_opt(12, 0, 0))
        .map(|dt| dt.and_utc().timestamp())
        .expect("valid date")
}

fn addr(name: Option<&str>, address: &str) -> Address {
    Address {
        name: name.map(str::to_string),
        address: Some(address.to_string()),
    }
}

fn attachment(index: usize, name: &str, inline_cid: bool) -> Attachment {
    Attachment {
        index,
        filename: Some(name.to_string()),
        mime_type: "application/octet-stream".to_string(),
        size: 1234,
        content_id: if inline_cid {
            Some("cid-1".to_string())
        } else {
            None
        },
        is_inline: inline_cid,
    }
}

fn big_body() -> String {
    // "résumé" = 8 bytes + space: the "é" (2 bytes) start at an odd offset, so the 65,536-byte
    // limit falls in the middle of a character.
    format!("résumé {} terminus", "é".repeat(40_000))
}

/// The 15 messages of the fixture, `id` = position.
fn fixture_messages() -> Vec<ParsedMessage> {
    vec![
        // 0
        ParsedMessage {
            message_id: Some("<m0@Example.com>".into()),
            from: vec![addr(Some("Jean Dupont"), "Jean.Dupont@Example.com")],
            to: vec![addr(Some("Alice Martin"), "alice@corp.fr")],
            subject: Some("Café meeting: budget 2024".into()),
            date: Some(ts(2024, 3, 1)),
            labels: vec!["Inbox".into(), "Important".into()],
            text_body: Some(
                "Hello,\n\nthe café meeting will take place tomorrow.\nAgenda: budget.".into(),
            ),
            attachments: vec![attachment(0, "Report_Final.pdf", false)],
            size: 5000,
            ..Default::default()
        },
        // 1
        ParsedMessage {
            message_id: Some("<m1@corp.fr>".into()),
            in_reply_to: Some("<m0@example.com>".into()),
            references: vec!["<m0@example.com>".into()],
            from: vec![addr(Some("Alice Martin"), "alice@corp.fr")],
            to: vec![addr(Some("Jean Dupont"), "jean.dupont@example.com")],
            subject: Some("Re: Café meeting: budget 2024".into()),
            date: Some(ts(2024, 3, 2)),
            labels: vec!["Inbox".into()],
            text_body: Some("I will be there. <script>alert(1)</script> thanks".into()),
            size: 2000,
            ..Default::default()
        },
        // 2
        ParsedMessage {
            message_id: Some("<m2@other.org>".into()),
            from: vec![addr(Some("Bob"), "bob@other.org")],
            to: vec![addr(None, "alice@corp.fr")],
            subject: Some("Holiday photos".into()),
            date: Some(ts(2023, 7, 15)),
            // Label of a French Gmail export: accent and case folding.
            labels: vec!["Catégorie: Réseaux sociaux".into()],
            text_body: Some("Here are the photos of the beach.".into()),
            attachments: vec![
                attachment(0, "IMG_001.JPG", false),
                attachment(1, "beach.png", false),
            ],
            size: 3_000_000,
            ..Default::default()
        },
        // 3
        ParsedMessage {
            message_id: Some("<m3@shop.com>".into()),
            from: vec![addr(None, "newsletter@shop.com")],
            subject: Some("Promotions".into()),
            date: Some(ts(2022, 1, 10)),
            labels: vec!["Promotions".into()],
            text_body: Some("Sales reported; see the annual report.".into()),
            size: 10_000,
            ..Default::default()
        },
        // 4: unknown date
        ParsedMessage {
            from: vec![addr(None, "unknown@nowhere.net")],
            subject: Some("No date".into()),
            date: None,
            text_body: Some("message without a date".into()),
            size: 300,
            ..Default::default()
        },
        // 5
        ParsedMessage {
            from: vec![addr(Some("Carol"), "carol@corp.fr")],
            subject: Some("Misc".into()),
            date: Some(ts(2024, 3, 5)),
            text_body: Some("the zephyr project is going well, nothing else".into()),
            size: 400,
            ..Default::default()
        },
        // 6
        ParsedMessage {
            from: vec![addr(Some("Dan"), "dan@corp.fr")],
            subject: Some("Zephyr project".into()),
            date: Some(ts(2020, 1, 1)),
            text_body: Some("all quiet".into()),
            size: 500,
            ..Default::default()
        },
        // 7
        ParsedMessage {
            gmail_thread_id: Some("1234567890".into()),
            message_id: Some("<m7@example.com>".into()),
            from: vec![addr(None, "jean.dupont@example.com")],
            subject: Some("Gmail thread".into()),
            date: Some(ts(2024, 4, 1)),
            text_body: Some("first message of the thread".into()),
            size: 600,
            ..Default::default()
        },
        // 8
        ParsedMessage {
            gmail_thread_id: Some("1234567890".into()),
            message_id: Some("<m8@corp.fr>".into()),
            from: vec![addr(Some("Alice Martin"), "alice@corp.fr")],
            subject: Some("Re: Gmail thread".into()),
            date: Some(ts(2024, 4, 2)),
            text_body: Some("reply in the thread".into()),
            size: 700,
            ..Default::default()
        },
        // 9: body > 64 KiB
        ParsedMessage {
            from: vec![addr(None, "big@corp.fr")],
            subject: Some("Big message".into()),
            date: Some(ts(2021, 5, 5)),
            text_body: Some(big_body()),
            size: 80_000,
            ..Default::default()
        },
        // 10: inline image only
        ParsedMessage {
            from: vec![addr(None, "signature@corp.fr")],
            subject: Some("Signature".into()),
            date: Some(ts(2021, 6, 1)),
            text_body: Some("regards".into()),
            attachments: vec![attachment(0, "logo.png", true)],
            size: 800,
            ..Default::default()
        },
        // 11
        ParsedMessage {
            from: vec![addr(None, "cat@corp.fr")],
            subject: Some("Phrase test".into()),
            date: Some(ts(2021, 7, 1)),
            text_body: Some("the black cat sleeps. the cat black plays.".into()),
            size: 900,
            ..Default::default()
        },
        // 12
        ParsedMessage {
            from: vec![addr(None, "frank@corp.fr")],
            to: vec![addr(Some("Eve"), "eve@corp.fr")],
            cc: vec![addr(Some("Dave"), "dave@corp.fr")],
            bcc: vec![addr(None, "secret@hidden.fr")],
            subject: Some("Copy".into()),
            date: Some(ts(2021, 8, 1)),
            text_body: Some("for information".into()),
            size: 1000,
            ..Default::default()
        },
        // 13
        ParsedMessage {
            from: vec![addr(None, "star@corp.fr")],
            subject: Some("Starred message".into()),
            date: Some(ts(2021, 9, 1)),
            labels: vec!["Starred".into(), "Inbox".into()],
            text_body: Some("Important café meeting".into()),
            size: 1100,
            ..Default::default()
        },
        // 14
        ParsedMessage {
            from: vec![addr(None, "marketing@corp.fr")],
            subject: Some("E-mail marketing".into()),
            date: Some(ts(2021, 10, 1)),
            labels: vec!["My projects".into()],
            text_body: Some("e-mail campaign".into()),
            size: 100,
            ..Default::default()
        },
    ]
}

fn indexed(id: u64, parsed: ParsedMessage) -> IndexedMessage {
    IndexedMessage {
        id,
        offset: id * 1000,
        length: 900,
        parsed,
    }
}

fn fixture() -> (TempDir, MailboxIndex) {
    let dir = TempDir::new().expect("tempdir");
    let index = MailboxIndex::create(&dir.path().join("idx")).expect("create");
    let mut writer = index.writer(WRITER_HEAP).expect("writer");
    for (i, parsed) in fixture_messages().into_iter().enumerate() {
        writer.add(&indexed(i as u64, parsed)).expect("add");
    }
    writer.commit().expect("commit");
    writer.finish().expect("finish");
    (dir, index)
}

fn q(root: Node) -> Query {
    Query {
        root,
        highlight_terms: Vec::new(),
        warnings: Vec::new(),
    }
}

fn text(field: TextField, term: Term) -> Node {
    Node::Text { field, term }
}

fn word(field: TextField, w: &str) -> Node {
    text(field, Term::Word(w.to_string()))
}

fn any(w: &str) -> Node {
    word(TextField::Any, w)
}

fn opts(sort: SortOrder) -> SearchOptions {
    SearchOptions {
        offset: 0,
        limit: 200,
        sort,
        with_snippets: true,
    }
}

fn search(index: &MailboxIndex, root: Node, sort: SortOrder) -> SearchResponse {
    index.search(&q(root), &opts(sort)).expect("search")
}

/// Sorted set of the matching ids.
fn ids(index: &MailboxIndex, root: Node) -> Vec<u64> {
    let resp = search(index, root, SortOrder::DateDesc);
    assert_eq!(
        resp.total as usize,
        resp.items.len(),
        "total ≠ items (fixture < 200)"
    );
    let set: BTreeSet<u64> = resp.items.iter().map(|s| s.id).collect();
    set.into_iter().collect()
}

fn ordered_ids(resp: &SearchResponse) -> Vec<u64> {
    resp.items.iter().map(|s| s.id).collect()
}

// ---------------------------------------------------------------------------------------------
// Free text
// ---------------------------------------------------------------------------------------------

#[test]
fn word_with_or_without_accent_matches() {
    let (_d, index) = fixture();
    assert_eq!(ids(&index, any("cafe")), vec![0, 1, 13]);
    assert_eq!(ids(&index, any("café")), vec![0, 1, 13]);
    assert_eq!(ids(&index, any("CAFÉ")), vec![0, 1, 13]);
}

#[test]
fn word_search_covers_subject_body_from_and_attachment_names() {
    let (_d, index) = fixture();
    assert_eq!(ids(&index, any("budget")), vec![0, 1]);
    assert_eq!(ids(&index, any("beach")), vec![2]);
    assert_eq!(ids(&index, any("dupont")), vec![0, 1, 7]);
    assert_eq!(ids(&index, any("img")), vec![2]);
}

#[test]
fn word_with_several_tokens_becomes_phrase() {
    let (_d, index) = fixture();
    assert_eq!(ids(&index, any("e-mail")), vec![14]);
}

#[test]
fn bcc_is_not_part_of_free_text() {
    let (_d, index) = fixture();
    assert!(ids(&index, any("secret")).is_empty());
    assert_eq!(ids(&index, word(TextField::Bcc, "secret")), vec![12]);
}

#[test]
fn phrase_matches_exact_sequence_only() {
    let (_d, index) = fixture();
    let phrase = |p: &str| text(TextField::Body, Term::Phrase(p.to_string()));
    assert_eq!(ids(&index, phrase("black cat")), vec![11]);
    assert_eq!(ids(&index, phrase("Cat Black")), vec![11]);
    assert!(ids(&index, phrase("black sleeps")).is_empty());
    assert_eq!(ids(&index, phrase("café meeting will")), vec![0]);
}

#[test]
fn single_token_phrase_is_a_term() {
    let (_d, index) = fixture();
    assert_eq!(
        ids(&index, text(TextField::Any, Term::Phrase("beach".into()))),
        vec![2]
    );
}

#[test]
fn prefix_expands_terms() {
    let (_d, index) = fixture();
    let prefix = |f: TextField, p: &str| text(f, Term::Prefix(p.to_string()));
    // "report" (body of 3, file name of 0) and "reported" (3).
    assert_eq!(ids(&index, prefix(TextField::Any, "report")), vec![0, 3]);
    assert_eq!(ids(&index, prefix(TextField::Subject, "promo")), vec![3]);
    assert_eq!(ids(&index, prefix(TextField::Any, "zeph")), vec![5, 6]);
    assert!(ids(&index, prefix(TextField::Any, "zzzz")).is_empty());
}

#[test]
fn multi_token_prefix_uses_phrase_prefix() {
    let (_d, index) = fixture();
    assert_eq!(
        ids(
            &index,
            text(TextField::Body, Term::Prefix("black ca".into()))
        ),
        vec![11]
    );
}

// ---------------------------------------------------------------------------------------------
// Addresses
// ---------------------------------------------------------------------------------------------

#[test]
fn from_by_name() {
    let (_d, index) = fixture();
    assert_eq!(ids(&index, word(TextField::From, "dupont")), vec![0, 7]);
    assert_eq!(ids(&index, word(TextField::From, "alice")), vec![1, 8]);
}

#[test]
fn from_by_full_address_case_insensitive() {
    let (_d, index) = fixture();
    assert_eq!(
        ids(&index, word(TextField::From, "jean.dupont@example.com")),
        vec![0, 7]
    );
    assert_eq!(
        ids(&index, word(TextField::From, "JEAN.DUPONT@EXAMPLE.COM")),
        vec![0, 7]
    );
    assert_eq!(
        ids(&index, word(TextField::From, "jean.dupont")),
        vec![0, 7]
    );
}

#[test]
fn from_by_domain() {
    let (_d, index) = fixture();
    assert_eq!(
        ids(&index, word(TextField::From, "example.com")),
        vec![0, 7]
    );
    assert_eq!(ids(&index, word(TextField::From, "other.org")), vec![2]);
    let corp = ids(&index, word(TextField::From, "corp.fr"));
    assert!(corp.contains(&1) && corp.contains(&5) && corp.contains(&8));
    assert!(!corp.contains(&0));
}

#[test]
fn from_phrase_on_name() {
    let (_d, index) = fixture();
    let phrase = text(TextField::From, Term::Phrase("Jean Dupont".into()));
    assert_eq!(ids(&index, phrase), vec![0, 7]);
}

#[test]
fn from_prefix_on_address() {
    let (_d, index) = fixture();
    assert_eq!(
        ids(
            &index,
            text(TextField::From, Term::Prefix("jean.dup".into()))
        ),
        vec![0, 7]
    );
    assert_eq!(
        ids(
            &index,
            text(TextField::From, Term::Prefix("newslet".into()))
        ),
        vec![3]
    );
}

#[test]
fn to_and_cc_fields() {
    let (_d, index) = fixture();
    assert_eq!(ids(&index, word(TextField::To, "eve")), vec![12]);
    assert_eq!(ids(&index, word(TextField::Cc, "dave@corp.fr")), vec![12]);
    assert_eq!(
        ids(&index, word(TextField::To, "alice@corp.fr")),
        vec![0, 2]
    );
}

// ---------------------------------------------------------------------------------------------
// Attachments, labels, filters
// ---------------------------------------------------------------------------------------------

#[test]
fn filename_search() {
    let (_d, index) = fixture();
    assert_eq!(ids(&index, word(TextField::Filename, "pdf")), vec![0]);
    assert_eq!(
        ids(&index, word(TextField::Filename, "report_final.pdf")),
        vec![0]
    );
    assert_eq!(
        ids(&index, word(TextField::Filename, "IMG_001.jpg")),
        vec![2]
    );
    assert_eq!(ids(&index, word(TextField::Filename, "final")), vec![0]);
    // Inline image referenced by Content-ID: not an attachment.
    assert!(ids(&index, word(TextField::Filename, "logo")).is_empty());
}

#[test]
fn label_search_folds_case_and_accents() {
    let (_d, index) = fixture();
    assert_eq!(ids(&index, word(TextField::Label, "important")), vec![0]);
    assert_eq!(ids(&index, word(TextField::Label, "IMPORTANT")), vec![0]);
    assert_eq!(ids(&index, word(TextField::Label, "inbox")), vec![0, 1, 13]);
    let phrase = |p: &str| text(TextField::Label, Term::Phrase(p.to_string()));
    assert_eq!(ids(&index, phrase("Catégorie: Réseaux sociaux")), vec![2]);
    assert_eq!(ids(&index, phrase("categorie: reseaux SOCIAUX")), vec![2]);
}

#[test]
fn label_is_a_single_token() {
    let (_d, index) = fixture();
    assert!(ids(&index, word(TextField::Label, "reseaux")).is_empty());
    assert!(ids(&index, word(TextField::Label, "projects")).is_empty());
}

#[test]
fn label_dash_syntax_and_prefix() {
    let (_d, index) = fixture();
    assert_eq!(ids(&index, word(TextField::Label, "my-projects")), vec![14]);
    assert_eq!(
        ids(&index, text(TextField::Label, Term::Prefix("categ".into()))),
        vec![2]
    );
}

#[test]
fn has_attachment_ignores_inline_images() {
    let (_d, index) = fixture();
    assert_eq!(ids(&index, Node::HasAttachment), vec![0, 2]);
}

#[test]
fn date_range_before_after_excludes_unknown_dates() {
    let (_d, index) = fixture();
    let after = Node::DateRange {
        from: Some(ts(2024, 1, 1)),
        to: None,
    };
    assert_eq!(ids(&index, after), vec![0, 1, 5, 7, 8]);
    let before = Node::DateRange {
        from: None,
        to: Some(ts(2021, 6, 1)),
    };
    // 4 (unknown date) does not appear; 10 is dated exactly at the exclusive bound.
    assert_eq!(ids(&index, before), vec![6, 9]);
    let window = Node::DateRange {
        from: Some(ts(2024, 3, 1)),
        to: Some(ts(2024, 3, 2)),
    };
    assert_eq!(ids(&index, window), vec![0]);
    let empty = Node::DateRange {
        from: Some(ts(2024, 3, 2)),
        to: Some(ts(2024, 3, 1)),
    };
    assert!(ids(&index, empty).is_empty());
}

#[test]
fn size_range_larger_smaller_are_strict() {
    let (_d, index) = fixture();
    assert_eq!(
        ids(
            &index,
            Node::SizeRange {
                larger_than: Some(1_000_000),
                smaller_than: None
            }
        ),
        vec![2]
    );
    assert_eq!(
        ids(
            &index,
            Node::SizeRange {
                larger_than: None,
                smaller_than: Some(300)
            }
        ),
        vec![14]
    );
    assert_eq!(
        ids(
            &index,
            Node::SizeRange {
                larger_than: Some(99),
                smaller_than: Some(101)
            }
        ),
        vec![14]
    );
    assert!(
        ids(
            &index,
            Node::SizeRange {
                larger_than: Some(100),
                smaller_than: Some(101)
            }
        )
        .is_empty()
    );
}

// ---------------------------------------------------------------------------------------------
// Booleans
// ---------------------------------------------------------------------------------------------

#[test]
fn or_and_combinations() {
    let (_d, index) = fixture();
    assert_eq!(
        ids(&index, Node::Or(vec![any("beach"), any("zephyr")])),
        vec![2, 5, 6]
    );
    assert_eq!(
        ids(&index, Node::And(vec![any("café"), any("budget")])),
        vec![0, 1]
    );
    assert_eq!(
        ids(
            &index,
            Node::And(vec![
                any("café"),
                Node::Or(vec![any("tomorrow"), any("important")])
            ])
        ),
        vec![0, 13]
    );
}

#[test]
fn not_inside_and_and_standalone() {
    let (_d, index) = fixture();
    let n = Node::And(vec![any("café"), Node::Not(Box::new(any("budget")))]);
    assert_eq!(ids(&index, n), vec![13]);
    let only_not = Node::Not(Box::new(Node::HasAttachment));
    let resp = search(&index, only_not, SortOrder::DateDesc);
    assert_eq!(resp.total, 13);
    let and_of_nots = Node::And(vec![
        Node::Not(Box::new(Node::HasAttachment)),
        Node::Not(Box::new(any("café"))),
    ]);
    assert_eq!(search(&index, and_of_nots, SortOrder::DateDesc).total, 11);
}

#[test]
fn neutral_nodes_do_not_restrict() {
    let (_d, index) = fixture();
    // A word without any token (punctuation) is neutral.
    assert_eq!(search(&index, any("!!!"), SortOrder::DateDesc).total, 15);
    assert_eq!(
        ids(&index, Node::And(vec![any("..."), any("beach")])),
        vec![2]
    );
}

// ---------------------------------------------------------------------------------------------
// Sorting, pagination, relevance
// ---------------------------------------------------------------------------------------------

#[test]
fn match_all_sorted_by_date_desc_with_unknown_last() {
    let (_d, index) = fixture();
    let resp = search(&index, Node::MatchAll, SortOrder::DateDesc);
    assert_eq!(resp.total, 15);
    let order = ordered_ids(&resp);
    assert_eq!(order[0], 8);
    assert_eq!(order[1], 7);
    assert_eq!(*order.last().expect("not empty"), 4);
    let dates: Vec<i64> = resp.items.iter().map(|s| s.date.unwrap_or(0)).collect();
    assert!(dates.windows(2).all(|w| w[0] >= w[1]), "{dates:?}");
    assert!(resp.items.iter().all(|s| s.snippet.is_none()));
}

#[test]
fn date_asc_sort() {
    let (_d, index) = fixture();
    let resp = search(&index, Node::MatchAll, SortOrder::DateAsc);
    let dates: Vec<i64> = resp.items.iter().map(|s| s.date.unwrap_or(0)).collect();
    assert!(dates.windows(2).all(|w| w[0] <= w[1]), "{dates:?}");
    assert_eq!(resp.items.last().map(|s| s.id), Some(8));
}

#[test]
fn equal_dates_are_ordered_by_id() {
    let dir = TempDir::new().expect("tempdir");
    let index = MailboxIndex::create(dir.path()).expect("create");
    let writer = index.writer(WRITER_HEAP).expect("writer");
    for id in [3u64, 1, 2, 0] {
        let parsed = ParsedMessage {
            date: Some(1000),
            ..Default::default()
        };
        writer.add(&indexed(id, parsed)).expect("add");
    }
    writer.finish().expect("finish");
    let desc = search(&index, Node::MatchAll, SortOrder::DateDesc);
    assert_eq!(ordered_ids(&desc), vec![3, 2, 1, 0]);
    let asc = search(&index, Node::MatchAll, SortOrder::DateAsc);
    assert_eq!(ordered_ids(&asc), vec![0, 1, 2, 3]);
}

#[test]
fn pagination_and_total() {
    let (_d, index) = fixture();
    let page = |offset: usize, limit: usize| {
        let o = SearchOptions {
            offset,
            limit,
            sort: SortOrder::DateDesc,
            with_snippets: false,
        };
        index.search(&q(Node::MatchAll), &o).expect("search")
    };
    let full = ordered_ids(&page(0, 200));
    let mut joined = Vec::new();
    for offset in [0, 5, 10] {
        let p = page(offset, 5);
        assert_eq!(p.total, 15);
        joined.extend(ordered_ids(&p));
    }
    assert_eq!(joined, full);
    let beyond = page(1000, 5);
    assert_eq!(beyond.total, 15);
    assert!(beyond.items.is_empty());
    let zero = page(0, 0);
    assert_eq!(zero.total, 15);
    assert!(zero.items.is_empty());
    assert_eq!(page(0, 10_000).items.len(), 15);
    assert_eq!(page(usize::MAX, usize::MAX).total, 15);
}

#[test]
fn limit_is_capped_at_200() {
    let dir = TempDir::new().expect("tempdir");
    let index = MailboxIndex::create(dir.path()).expect("create");
    let writer = index.writer(WRITER_HEAP).expect("writer");
    for id in 0..250u64 {
        writer
            .add(&indexed(
                id,
                ParsedMessage {
                    date: Some(id as i64 + 1),
                    ..Default::default()
                },
            ))
            .expect("add");
    }
    writer.finish().expect("finish");
    let o = SearchOptions {
        offset: 0,
        limit: 1000,
        sort: SortOrder::DateDesc,
        with_snippets: false,
    };
    let resp = index.search(&q(Node::MatchAll), &o).expect("search");
    assert_eq!(resp.total, 250);
    assert_eq!(resp.items.len(), MAX_SEARCH_LIMIT);
}

#[test]
fn relevance_puts_subject_match_before_body_match() {
    let (_d, index) = fixture();
    let resp = search(&index, any("zephyr"), SortOrder::Relevance);
    assert_eq!(ordered_ids(&resp), vec![6, 5]);
    // Sorted by date, the most recent one (5) comes first.
    let resp = search(&index, any("zephyr"), SortOrder::DateDesc);
    assert_eq!(ordered_ids(&resp), vec![5, 6]);
}

// ---------------------------------------------------------------------------------------------
// Snippets
// ---------------------------------------------------------------------------------------------

#[test]
fn snippet_highlights_and_escapes_html() {
    let (_d, index) = fixture();
    let resp = search(&index, any("alert"), SortOrder::DateDesc);
    assert_eq!(ordered_ids(&resp), vec![1]);
    let snippet = resp.items[0].snippet.clone().expect("snippet");
    assert!(snippet.contains("<b>alert</b>"), "{snippet}");
    assert!(snippet.contains("&lt;script&gt;"), "{snippet}");
    assert!(!snippet.contains("<script>"), "{snippet}");
    // Only <b> remains as a tag.
    let stripped = snippet.replace("<b>", "").replace("</b>", "");
    assert!(
        !stripped.contains('<') && !stripped.contains('>'),
        "{snippet}"
    );
}

#[test]
fn snippet_highlights_folded_matches_and_prefixes() {
    let (_d, index) = fixture();
    let resp = search(&index, any("cafe"), SortOrder::DateDesc);
    let s13 = resp
        .items
        .iter()
        .find(|s| s.id == 13)
        .and_then(|s| s.snippet.clone())
        .expect("snippet");
    assert!(s13.contains("<b>café</b>"), "{s13}");
    let resp = search(
        &index,
        text(TextField::Body, Term::Prefix("repor".into())),
        SortOrder::DateDesc,
    );
    let s3 = resp.items[0].snippet.clone().expect("snippet");
    assert!(
        s3.contains("<b>reported</b>") && s3.contains("<b>report</b>"),
        "{s3}"
    );
}

#[test]
fn snippet_is_bounded_and_whitespace_compacted() {
    let (_d, index) = fixture();
    let resp = search(&index, any("resume"), SortOrder::DateDesc);
    let s = resp.items[0].snippet.clone().expect("snippet");
    assert!(s.contains("<b>résumé</b>"), "{s}");
    let plain = s.replace("<b>", "").replace("</b>", "");
    assert!(plain.chars().count() <= 160, "{}", plain.chars().count());
    let resp = search(&index, any("tomorrow"), SortOrder::DateDesc);
    let s0 = resp.items[0].snippet.clone().expect("snippet");
    assert!(!s0.contains('\n'), "{s0}");
    assert!(s0.contains("<b>tomorrow</b>"), "{s0}");
    // Word located beyond the 64 stored KiB: found, but no snippet possible.
    let resp = search(&index, any("terminus"), SortOrder::DateDesc);
    assert_eq!(ordered_ids(&resp), vec![9]);
    assert!(resp.items[0].snippet.is_none());
}

#[test]
fn snippet_absent_when_disabled_or_no_body_match() {
    let (_d, index) = fixture();
    let o = SearchOptions {
        with_snippets: false,
        ..opts(SortOrder::DateDesc)
    };
    let resp = index.search(&q(any("beach")), &o).expect("search");
    assert!(resp.items[0].snippet.is_none());
    let resp = search(
        &index,
        word(TextField::Subject, "promotions"),
        SortOrder::DateDesc,
    );
    assert!(resp.items[0].snippet.is_none());
    // Excluded term: never highlighted.
    let n = Node::And(vec![any("beach"), Node::Not(Box::new(any("photos")))]);
    assert!(search(&index, n, SortOrder::DateDesc).items.is_empty());
    let n = Node::And(vec![
        Node::HasAttachment,
        Node::Not(Box::new(any("tomorrow"))),
    ]);
    let resp = search(&index, n, SortOrder::DateDesc);
    assert_eq!(ordered_ids(&resp), vec![2]);
    assert!(resp.items[0].snippet.is_none());
}

#[test]
fn response_carries_query_metadata() {
    let (_d, index) = fixture();
    let query = Query {
        root: any("beach"),
        highlight_terms: vec!["beach".into()],
        warnings: vec![crate::query::Warning::other("unknown operator")],
    };
    let resp = index
        .search(&query, &SearchOptions::default())
        .expect("search");
    assert_eq!(resp.highlight_terms, vec!["beach".to_string()]);
    assert_eq!(
        resp.warnings,
        vec![crate::query::Warning::other("unknown operator")]
    );
    assert!(resp.took_ms < 10_000);
}

// ---------------------------------------------------------------------------------------------
// Threads, labels, stats, suggestions, summary
// ---------------------------------------------------------------------------------------------

#[test]
fn compute_thread_id_priority_and_normalization() {
    let mut p = ParsedMessage {
        gmail_thread_id: Some(" 987 ".into()),
        references: vec!["<Root@X>".into(), "<b@x>".into()],
        in_reply_to: Some("<Parent@X>".into()),
        message_id: Some("<Self@X>".into()),
        ..Default::default()
    };
    assert_eq!(compute_thread_id(&p, 7), "987");
    p.gmail_thread_id = None;
    assert_eq!(compute_thread_id(&p, 7), "root@x");
    p.references.clear();
    assert_eq!(compute_thread_id(&p, 7), "parent@x");
    p.in_reply_to = Some("  <> ".into());
    assert_eq!(compute_thread_id(&p, 7), "self@x");
    p.message_id = None;
    assert_eq!(compute_thread_id(&p, 7), "msg-7");
}

#[test]
fn thread_lists_messages_by_date_asc() {
    let (_d, index) = fixture();
    let t = index.thread("<M0@example.com>", 50).expect("thread");
    assert_eq!(t.iter().map(|s| s.id).collect::<Vec<_>>(), vec![0, 1]);
    assert_eq!(t[0].thread_id, "m0@example.com");
    let g = index.thread("1234567890", 50).expect("thread");
    assert_eq!(g.iter().map(|s| s.id).collect::<Vec<_>>(), vec![7, 8]);
    assert_eq!(index.thread("1234567890", 1).expect("thread").len(), 1);
    assert!(index.thread("1234567890", 0).expect("thread").is_empty());
    assert!(index.thread("nonexistent", 10).expect("thread").is_empty());
    assert_eq!(ids(&index, Node::Thread("<1234567890>".into())), vec![7, 8]);
    // Default thread of a standalone message.
    assert_eq!(
        index.summary(4).expect("summary").map(|s| s.thread_id),
        Some("msg-4".into())
    );
}

#[test]
fn label_counts_sorted_by_count_then_name() {
    let (_d, index) = fixture();
    let counts = index.label_counts().expect("labels");
    let pairs: Vec<(String, u64)> = counts.into_iter().map(|c| (c.label, c.count)).collect();
    assert_eq!(
        pairs,
        vec![
            ("Inbox".to_string(), 3),
            ("Catégorie: Réseaux sociaux".to_string(), 1),
            ("Important".to_string(), 1),
            ("My projects".to_string(), 1),
            ("Promotions".to_string(), 1),
            ("Starred".to_string(), 1),
        ]
    );
}

#[test]
fn label_with_slash_stays_a_single_facet() {
    let dir = TempDir::new().expect("tempdir");
    let index = MailboxIndex::create(dir.path()).expect("create");
    let writer = index.writer(WRITER_HEAP).expect("writer");
    let parsed = ParsedMessage {
        labels: vec!["Parent/Child".into(), " ".into()],
        ..Default::default()
    };
    writer.add(&indexed(0, parsed)).expect("add");
    writer.finish().expect("finish");
    let counts = index.label_counts().expect("labels");
    assert_eq!(
        counts,
        vec![LabelCount {
            label: "Parent/Child".into(),
            count: 1
        }]
    );
}

#[test]
fn stats_ignore_unknown_dates() {
    let (_d, index) = fixture();
    let stats = index.stats().expect("stats");
    assert_eq!(stats.num_docs, 15);
    assert_eq!(stats.date_min, Some(ts(2020, 1, 1)));
    assert_eq!(stats.date_max, Some(ts(2024, 4, 2)));
}

#[test]
fn suggest_senders_by_prefix_and_frequency() {
    let (_d, index) = fixture();
    let s = index.suggest_senders("JEAN", 10).expect("suggest");
    assert_eq!(
        s,
        vec![Suggestion {
            value: "jean.dupont@example.com".into(),
            count: 2
        }]
    );
    let top = index.suggest_senders("", 2).expect("suggest");
    assert_eq!(
        top,
        vec![
            Suggestion {
                value: "alice@corp.fr".into(),
                count: 2
            },
            Suggestion {
                value: "jean.dupont@example.com".into(),
                count: 2
            },
        ]
    );
    assert!(
        index
            .suggest_senders("zzz", 10)
            .expect("suggest")
            .is_empty()
    );
    assert!(index.suggest_senders("a", 0).expect("suggest").is_empty());
}

#[test]
fn summary_and_location() {
    let (_d, index) = fixture();
    let s = index.summary(0).expect("summary").expect("present");
    assert_eq!(s.id, 0);
    assert_eq!(s.message_id.as_deref(), Some("<m0@Example.com>"));
    assert_eq!(s.thread_id, "m0@example.com");
    assert_eq!(s.date, Some(ts(2024, 3, 1)));
    assert_eq!(
        s.from,
        vec![addr(Some("Jean Dupont"), "Jean.Dupont@Example.com")]
    );
    assert_eq!(s.to, vec![addr(Some("Alice Martin"), "alice@corp.fr")]);
    assert!(s.cc.is_empty());
    assert_eq!(s.subject, "Café meeting: budget 2024");
    assert_eq!(
        s.preview,
        "Hello, the café meeting will take place tomorrow. Agenda: budget."
    );
    assert!(s.snippet.is_none());
    assert!(s.has_attachment);
    assert_eq!(s.attachment_count, 1);
    assert_eq!(s.attachment_names, vec!["Report_Final.pdf".to_string()]);
    assert_eq!(s.labels, vec!["Inbox".to_string(), "Important".to_string()]);
    assert_eq!(s.size, 5000);
    assert_eq!(index.location(0).expect("location"), Some((0, 900)));
    assert_eq!(index.location(3).expect("location"), Some((3000, 900)));
    assert!(index.summary(999).expect("summary").is_none());
    assert!(index.location(999).expect("location").is_none());
    let unknown = index.summary(4).expect("summary").expect("present");
    assert_eq!(unknown.date, None);
    assert!(
        !index
            .summary(10)
            .expect("summary")
            .expect("present")
            .has_attachment
    );
}

#[test]
fn preview_is_html_escaped() {
    let (_d, index) = fixture();
    let s = index.summary(1).expect("summary").expect("present");
    assert!(s.preview.contains("&lt;script&gt;"), "{}", s.preview);
    assert!(!s.preview.contains("<script>"));
}

// ---------------------------------------------------------------------------------------------
// Lifecycle, robustness
// ---------------------------------------------------------------------------------------------

#[test]
fn large_body_truncated_on_utf8_boundary_but_fully_searchable() {
    let (_d, index) = fixture();
    assert_eq!(ids(&index, any("terminus")), vec![9]);
    let searcher = index.reader.searcher();
    let hits = searcher
        .search(
            &tantivy::query::TermQuery::new(
                tantivy::Term::from_field_u64(index.fields.id, 9),
                IndexRecordOption::Basic,
            ),
            &TopDocs::with_limit(1).order_by_score(),
        )
        .expect("search");
    let doc: TantivyDocument = searcher.doc(hits[0].1).expect("doc");
    let stored = document::stored_body(&index.fields, &doc);
    assert!(stored.len() <= document::BODY_STORED_MAX_BYTES);
    assert!(stored.len() >= document::BODY_STORED_MAX_BYTES - 4);
    assert!(big_body().starts_with(&stored));
    assert!(!stored.contains("terminus"));
}

#[test]
fn reopen_after_finish() {
    let dir = TempDir::new().expect("tempdir");
    let path = dir.path().join("idx");
    {
        let index = MailboxIndex::create(&path).expect("create");
        let writer = index.writer(WRITER_HEAP).expect("writer");
        for (i, parsed) in fixture_messages().into_iter().enumerate() {
            writer.add(&indexed(i as u64, parsed)).expect("add");
        }
        writer.finish().expect("finish");
    }
    let index = MailboxIndex::open(&path).expect("open");
    assert_eq!(index.stats().expect("stats").num_docs, 15);
    // Custom tokenizers registered again on opening.
    assert_eq!(ids(&index, any("café")), vec![0, 1, 13]);
    assert_eq!(
        ids(&index, word(TextField::From, "example.com")),
        vec![0, 7]
    );
    assert_eq!(ids(&index, word(TextField::Label, "important")), vec![0]);
}

#[test]
fn open_missing_dir_fails_cleanly() {
    let dir = TempDir::new().expect("tempdir");
    let err = MailboxIndex::open(&dir.path().join("absent"))
        .err()
        .expect("error");
    assert_eq!(err.kind(), "index");
    // Existing directory without an index.
    assert!(MailboxIndex::open(dir.path()).is_err());
}

#[test]
fn create_wipes_existing_directory() {
    let dir = TempDir::new().expect("tempdir");
    let path = dir.path().join("idx");
    {
        let index = MailboxIndex::create(&path).expect("create");
        let writer = index.writer(WRITER_HEAP).expect("writer");
        writer
            .add(&indexed(0, ParsedMessage::default()))
            .expect("add");
        writer.finish().expect("finish");
    }
    std::fs::write(path.join("intruder.txt"), b"x").expect("write");
    let index = MailboxIndex::create(&path).expect("recreate");
    assert_eq!(index.stats().expect("stats").num_docs, 0);
    assert!(!path.join("intruder.txt").exists());
}

#[test]
fn commit_makes_documents_visible_and_reload_is_ok() {
    let dir = TempDir::new().expect("tempdir");
    let index = MailboxIndex::create(dir.path()).expect("create");
    let mut writer = index
        .writer(1)
        .expect("writer (budget clamped to the minimum)");
    assert_eq!(
        index
            .search(&q(Node::MatchAll), &SearchOptions::default())
            .expect("search")
            .total,
        0
    );
    writer
        .add(&indexed(0, ParsedMessage::default()))
        .expect("add");
    writer.commit().expect("commit");
    assert_eq!(index.stats().expect("stats").num_docs, 1);
    index.reload().expect("reload");
    let stats = index.stats().expect("stats");
    assert_eq!((stats.date_min, stats.date_max), (None, None));
    // A single writer at a time.
    assert!(index.writer(WRITER_HEAP).is_err());
    writer.finish().expect("finish");
}

#[test]
fn parallel_add_from_rayon_threads() {
    let dir = TempDir::new().expect("tempdir");
    let index = MailboxIndex::create(dir.path()).expect("create");
    let mut writer = index.writer(60_000_000).expect("writer");
    (0..600u64)
        .into_par_iter()
        .try_for_each(|id| {
            let parsed = ParsedMessage {
                from: vec![addr(None, &format!("user{}@corp.fr", id % 7))],
                subject: Some(format!("subject {id}")),
                date: Some(1_600_000_000 + id as i64),
                text_body: Some(format!("body number {id} résumé")),
                ..Default::default()
            };
            writer.add(&indexed(id, parsed))
        })
        .expect("parallel add");
    writer.commit().expect("commit");
    assert_eq!(index.stats().expect("stats").num_docs, 600);
    let resp = search(&index, any("resume"), SortOrder::DateDesc);
    assert_eq!(resp.total, 600);
    assert_eq!(resp.items.len(), MAX_SEARCH_LIMIT);
    assert_eq!(resp.items[0].id, 599);
    writer.finish().expect("finish");
    assert_eq!(
        index.summary(123).expect("summary").map(|s| s.subject),
        Some("subject 123".into())
    );
}

#[test]
fn degraded_message_is_indexed_without_panic() {
    let dir = TempDir::new().expect("tempdir");
    let index = MailboxIndex::create(dir.path()).expect("create");
    let writer = index.writer(WRITER_HEAP).expect("writer");
    let weird = ParsedMessage {
        message_id: Some("<>".into()),
        from: vec![
            Address {
                name: Some("<<@@>>".into()),
                address: None,
            },
            Address::default(),
        ],
        subject: Some("\u{0}\u{fffd}".into()),
        labels: vec!["\u{0}".into(), "a,b".into()],
        text_body: Some("x".repeat(200_000)),
        attachments: vec![Attachment {
            index: 0,
            filename: None,
            mime_type: String::new(),
            size: 0,
            content_id: None,
            is_inline: false,
        }],
        ..Default::default()
    };
    writer.add(&indexed(0, weird)).expect("add");
    writer.finish().expect("finish");
    let s = index.summary(0).expect("summary").expect("present");
    assert_eq!(s.thread_id, "msg-0");
    assert!(s.has_attachment);
    assert!(s.attachment_names.is_empty());
    assert_eq!(search(&index, any("<<@@>>"), SortOrder::Relevance).total, 1);
    assert_eq!(
        search(
            &index,
            text(TextField::From, Term::Prefix("".into())),
            SortOrder::DateDesc
        )
        .total,
        1
    );
}

#[test]
fn index_types_are_send_and_sync() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<MailboxIndex>();
    assert_send_sync::<IndexWriterHandle>();
}

// ---------------------------------------------------------------------------------------------
// Real mbox fixtures (splitting + parsing + indexing), Gmail-style text queries
// ---------------------------------------------------------------------------------------------

/// Indexes a list of raw messages (envelope included), `id` = position.
fn index_raw_messages(messages: &[Vec<u8>]) -> (TempDir, MailboxIndex) {
    let dir = TempDir::new().expect("tempdir");
    let index = MailboxIndex::create(&dir.path().join("idx")).expect("create");
    let writer = index.writer(WRITER_HEAP).expect("writer");
    let mut offset = 0u64;
    for (i, raw) in messages.iter().enumerate() {
        let message = IndexedMessage {
            id: i as u64,
            offset,
            length: raw.len() as u64,
            parsed: crate::mbox::parse_message(raw),
        };
        writer.add(&message).expect("add");
        offset += raw.len() as u64;
    }
    writer.finish().expect("finish");
    (dir, index)
}

/// Indexes a fixture of `tests/fixtures`.
fn index_fixture_file(name: &str) -> (TempDir, MailboxIndex) {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    let data = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let messages: Vec<Vec<u8>> = crate::mbox::split_mbox_bytes(&data)
        .into_iter()
        .map(|(o, l)| data[o as usize..(o + l) as usize].to_vec())
        .collect();
    index_raw_messages(&messages)
}

/// Deterministic context (UTC, 2025-01-01).
const QCTX: crate::query::ParseContext = crate::query::ParseContext {
    now: 1_735_689_600,
    zone: crate::query::DateZone::Fixed(0),
};

/// Search with a text query (real parser).
fn gmail(index: &MailboxIndex, input: &str) -> SearchResponse {
    let query = crate::query::parse_with(input, &QCTX);
    index
        .search(&query, &opts(SortOrder::DateDesc))
        .expect("search")
}

fn subjects(resp: &SearchResponse) -> Vec<String> {
    let mut out: Vec<String> = resp.items.iter().map(|s| s.subject.clone()).collect();
    out.sort();
    out
}

#[test]
fn cjk_fixture_is_searchable() {
    let (_d, index) = index_fixture_file("cjk-charsets.mbox");
    for (query, expected) in [
        ("件名", 1),
        ("你好世界", 1),
        ("subject:主题", 1),
        ("from:山田", 1),
        ("안녕하세요", 1),
        ("ありがとうございます", 1),
    ] {
        assert_eq!(gmail(&index, query).total, expected, "{query}");
    }
}

#[test]
fn unreferenced_inline_parts_are_real_attachments() {
    let (_d, index) = index_fixture_file("attachments.mbox");
    // "Resume and cover letter" (3 attachments) + "Invoice and inline logo" (invoice.pdf,
    // inline with a Content-ID but not referenced by cid:).
    assert_eq!(gmail(&index, "has:attachment").total, 2);
    assert_eq!(
        subjects(&gmail(&index, "filename:invoice")),
        vec!["Invoice and inline logo".to_string()]
    );
    assert_eq!(gmail(&index, "filename:pdf").total, 2);
    // The logo is referenced by cid: in the HTML: inline image, not an attachment.
    assert_eq!(gmail(&index, "filename:logo").total, 0);
}

/// Indexes hand-built messages, with a commit (hence a segment) every `per_segment`
/// messages.
fn index_parsed(messages: Vec<ParsedMessage>, per_segment: usize) -> (TempDir, MailboxIndex) {
    let dir = TempDir::new().expect("tempdir");
    let index = MailboxIndex::create(&dir.path().join("idx")).expect("create");
    let mut writer = index.writer(WRITER_HEAP).expect("writer");
    for (i, parsed) in messages.into_iter().enumerate() {
        writer.add(&indexed(i as u64, parsed)).expect("add");
        if (i + 1) % per_segment == 0 {
            writer.commit().expect("commit");
        }
    }
    writer.finish().expect("finish");
    (dir, index)
}

/// 100 messages "Hello repa0000 repa0001 repa0002 …" (300 `repa…` terms, all before
/// `report` in lexicographic order), then 100 messages "Here is the report for 2024".
fn prefix_flood_messages() -> Vec<ParsedMessage> {
    (0..200)
        .map(|i| {
            let body = if i < 100 {
                format!(
                    "Hello repa{:04} repa{:04} repa{:04}",
                    3 * i,
                    3 * i + 1,
                    3 * i + 2
                )
            } else {
                "Here is the report for 2024".to_string()
            };
            ParsedMessage {
                subject: Some(format!("message {i}")),
                date: Some(ts(2024, 1, 1) + i as i64),
                text_body: Some(body),
                ..Default::default()
            }
        })
        .collect()
}

#[test]
fn prefix_matches_every_term_even_beyond_the_highlight_cap() {
    for per_segment in [1_000, 30] {
        let (_d, index) = index_parsed(prefix_flood_messages(), per_segment);
        assert_eq!(gmail(&index, "report").total, 100, "{per_segment}");
        assert_eq!(gmail(&index, "rep*").total, 200, "{per_segment}");
        assert_eq!(gmail(&index, "body:rep*").total, 200, "{per_segment}");
        assert_eq!(gmail(&index, "-rep*").total, 0, "{per_segment}");
        assert_eq!(gmail(&index, "report -rep*").total, 0, "{per_segment}");
        assert_eq!(gmail(&index, "hello-rep*").total, 100, "{per_segment}");
        assert_eq!(gmail(&index, "the-rep*").total, 100, "{per_segment}");
        assert_eq!(gmail(&index, "repo*").total, 100, "{per_segment}");
    }
}

#[test]
fn prefix_found_in_a_later_segment_only() {
    // First segment: 300 `repa…` terms; the target term only exists in the last one.
    let mut messages: Vec<ParsedMessage> = prefix_flood_messages().into_iter().take(100).collect();
    messages.push(ParsedMessage {
        subject: Some("target".into()),
        date: Some(ts(2024, 6, 1)),
        text_body: Some("the annual report".into()),
        ..Default::default()
    });
    let (_d, index) = index_parsed(messages, 100);
    assert_eq!(
        subjects(&gmail(&index, "repo*")),
        vec!["target".to_string()]
    );
    assert_eq!(gmail(&index, "rep*").total, 101);
}

#[test]
fn too_general_prefix_warns_about_partial_highlighting_only() {
    let (_d, index) = index_parsed(prefix_flood_messages(), 1_000);
    let resp = gmail(&index, "rep*");
    assert_eq!(resp.total, 200);
    assert_eq!(
        serde_json::to_value(&resp.warnings).expect("json"),
        serde_json::json!([{
            "code": "prefix_highlight_limited",
            "params": { "term": "rep" },
            "message": "Highlighting of \"rep*\" is limited to the most frequent matches"
        }])
    );
    // Reasonable prefix: no warning, highlighted snippets.
    let resp = gmail(&index, "repo*");
    assert!(resp.warnings.is_empty(), "{:?}", resp.warnings);
    assert!(
        resp.items.iter().all(|s| s
            .snippet
            .as_deref()
            .is_some_and(|x| x.contains("<b>report</b>"))),
        "{:?}",
        resp.items.first()
    );
}

#[test]
fn system_label_aliases_match_french_gmail_exports() {
    let (_d, index) = index_fixture_file("gmail-takeout-sample.mbox");
    assert_eq!(gmail(&index, "label:sent").total, 4);
    assert_eq!(gmail(&index, "in:sent").total, 4);
    assert_eq!(gmail(&index, "in:drafts").total, 1);
    assert_eq!(gmail(&index, "in:inbox").total, 13);
    assert_eq!(gmail(&index, "in:spam").total, 1);

    let labelled = |labels: &[&str], subject: &str| ParsedMessage {
        subject: Some(subject.into()),
        date: Some(ts(2024, 1, 1)),
        labels: labels.iter().map(|l| l.to_string()).collect(),
        text_body: Some("x".into()),
        ..Default::default()
    };
    let (_d2, fr) = index_parsed(
        vec![
            labelled(&["Envoyés"], "envoye"),
            labelled(&["Non lus", "Boîte de réception"], "non lu"),
            labelled(&["Messages envoyés", "Suivis"], "suivi"),
            labelled(&["Corbeille"], "corbeille"),
            labelled(&["Unread"], "unread"),
        ],
        100,
    );
    assert_eq!(subjects(&gmail(&fr, "in:sent")), vec!["envoye", "suivi"]);
    assert_eq!(subjects(&gmail(&fr, "is:unread")), vec!["non lu", "unread"]);
    assert_eq!(
        subjects(&gmail(&fr, "is:read")),
        vec!["corbeille", "envoye", "suivi"]
    );
    assert_eq!(subjects(&gmail(&fr, "is:starred")), vec!["suivi"]);
    assert_eq!(subjects(&gmail(&fr, "in:inbox")), vec!["non lu"]);
    assert_eq!(subjects(&gmail(&fr, "in:trash")), vec!["corbeille"]);
}

#[test]
fn mbox_truncated_during_indexing_fails_cleanly() {
    use std::io::Write;
    use std::sync::atomic::AtomicBool;

    use super::indexer::{IndexingPhase, IndexingProgress, index_mailbox};

    let dir = TempDir::new().expect("tempdir");
    let mbox = dir.path().join("a.mbox");
    let mut file = std::fs::File::create(&mbox).expect("create");
    for i in 0..5_000 {
        write!(
            file,
            "From a@x Mon Jan  1 10:00:00 2024\nSubject: m{i}\n\n{}\n\n",
            "text ".repeat(100)
        )
        .expect("write");
    }
    file.flush().expect("flush");
    let index_dir = dir.path().join("idx");
    let mut phases: Vec<IndexingProgress> = Vec::new();
    let mut truncated = false;
    let result = index_mailbox("m", &mbox, &index_dir, &AtomicBool::new(false), &mut |p| {
        if !truncated {
            truncated = true;
            file.set_len(1000).expect("truncation");
        }
        phases.push(p);
    });
    let error = result.expect_err("the file shrank");
    assert_eq!(error.kind(), "io");
    let last = phases.last().expect("progress");
    assert_eq!(last.phase, IndexingPhase::Failed);
    assert!(
        last.message
            .as_deref()
            .is_some_and(|m| m.contains("modified")),
        "{last:?}"
    );
    assert!(!index_dir.exists(), "partial index deleted");
}

#[test]
fn labels_are_whole_values_with_gmail_slug_syntax() {
    let (_d, index) = index_fixture_file("gmail-labels.mbox");
    // "Projets, perso" is ONE label: neither "perso" nor "projets" exists.
    assert_eq!(gmail(&index, "label:perso").total, 0);
    assert_eq!(gmail(&index, "label:projets").total, 0);
    assert_eq!(gmail(&index, "label:\"Projets, perso\"").total, 1);
    assert_eq!(gmail(&index, "label:projets-perso").total, 1);
    assert_eq!(gmail(&index, "label:categorie-reseaux-sociaux").total, 1);

    let (_d2, nested) = index_fixture_file("gmail-takeout-sample.mbox");
    assert_eq!(gmail(&nested, "label:projects/atlas").total, 4);
    assert_eq!(gmail(&nested, "label:projects-atlas").total, 4);
    assert_eq!(gmail(&nested, "label:proj*").total, 4);
}

#[test]
fn very_long_terms_are_searchable_and_never_match_everything() {
    let sha = "0123456789abcdef".repeat(4);
    let long_subject = "b".repeat(70);
    let messages = vec![
        ParsedMessage {
            subject: Some(long_subject.clone()),
            date: Some(ts(2024, 1, 1)),
            text_body: Some(format!("fingerprint {sha} end")),
            ..Default::default()
        },
        ParsedMessage {
            subject: Some("zebra".into()),
            date: Some(ts(2024, 1, 2)),
            text_body: Some("other".into()),
            ..Default::default()
        },
        ParsedMessage {
            subject: Some("third".into()),
            date: Some(ts(2024, 1, 3)),
            text_body: Some("nothing".into()),
            ..Default::default()
        },
    ];
    let (_d, index) = index_parsed(messages, 100);
    assert_eq!(gmail(&index, &sha).total, 1);
    assert_eq!(gmail(&index, &format!("body:{sha}")).total, 1);
    assert_eq!(gmail(&index, &format!("-body:{sha}")).total, 2);
    assert_eq!(gmail(&index, &format!("subject:{long_subject}")).total, 1);
    assert_eq!(
        gmail(&index, &format!("body:{} OR zebra", "a".repeat(70))).total,
        1
    );
    assert_eq!(gmail(&index, &"c".repeat(80)).total, 0);
}

#[test]
fn attached_message_content_is_searchable() {
    let raw = b"From a@x Mon Jan  1 10:00:00 2024\nSubject: forwarded\nContent-Type: multipart/mixed; boundary=b\n\n\
                --b\nContent-Type: text/plain\n\nsee fwd\n--b\nContent-Type: message/rfc822\n\n\
                Subject: Inner subject\nFrom: in@x.org\n\ninner body unique-inner-word\n--b--\n";
    let (_d, index) = index_raw_messages(&[raw.to_vec()]);
    assert_eq!(gmail(&index, "unique-inner-word").total, 1);
    assert_eq!(gmail(&index, "body:inner").total, 1);
    assert_eq!(gmail(&index, "filename:inner").total, 1);
    let item = &gmail(&index, "unique-inner-word").items[0];
    assert!(item.preview.starts_with("see fwd"), "{}", item.preview);
}

#[test]
fn abort_discards_uncommitted_documents_and_releases_the_directory() {
    let dir = TempDir::new().expect("tempdir");
    let path = dir.path().join("idx");
    let index = MailboxIndex::create(&path).expect("create");
    let mut writer = index.writer(WRITER_HEAP).expect("writer");
    for (i, parsed) in fixture_messages().into_iter().enumerate() {
        writer.add(&indexed(i as u64, parsed)).expect("add");
        if i % 3 == 2 {
            writer.commit().expect("commit");
        }
    }
    let committed = index.reader.searcher().num_docs();
    writer
        .add(&indexed(99, ParsedMessage::default()))
        .expect("add");
    writer.abort().expect("abort");
    index.reload().expect("reload");
    assert_eq!(index.reader.searcher().num_docs(), committed);
    drop(index);
    std::fs::remove_dir_all(&path).expect("directory can be deleted");
}

// ---------------------------------------------------------------------------------------------
// Annotation layer: IdSet, message keys, collection of every result
// ---------------------------------------------------------------------------------------------

#[test]
fn id_set_restricts_to_listed_ids_and_empty_set_matches_nothing() {
    let (_d, index) = fixture();
    assert_eq!(ids(&index, Node::IdSet(vec![7, 2, 0, 999])), vec![0, 2, 7]);
    assert!(ids(&index, Node::IdSet(Vec::new())).is_empty());
    // Negation: everything but the set; negated empty set = everything.
    let all: Vec<u64> = (0..15).collect();
    let not_some = Node::And(vec![
        Node::MatchAll,
        Node::Not(Box::new(Node::IdSet(vec![0, 1]))),
    ]);
    assert_eq!(ids(&index, not_some), (2..15).collect::<Vec<u64>>());
    let not_empty = Node::And(vec![
        Node::MatchAll,
        Node::Not(Box::new(Node::IdSet(vec![]))),
    ]);
    assert_eq!(ids(&index, not_empty), all);
}

#[test]
fn id_set_combines_with_text_and_has_attachment() {
    let (_d, index) = fixture();
    // 0 (Report_Final.pdf) and 2 (photos) have attachments, 1 does not.
    let with_attachment = Node::And(vec![Node::IdSet(vec![0, 1, 2]), Node::HasAttachment]);
    assert_eq!(ids(&index, with_attachment), vec![0, 2]);
    let from_alice = Node::And(vec![
        Node::IdSet(vec![0, 1, 2]),
        word(TextField::From, "alice"),
    ]);
    assert_eq!(ids(&index, from_alice), vec![1]);
    let either = Node::Or(vec![Node::IdSet(vec![3]), word(TextField::From, "bob")]);
    assert_eq!(ids(&index, either), vec![2, 3]);
}

#[test]
fn unresolved_tag_or_folder_is_a_clear_error() {
    let (_d, index) = fixture();
    for node in [Node::Tag("Urgent".into()), Node::Folder("Invoices".into())] {
        let err = index
            .search(&q(node), &opts(SortOrder::DateDesc))
            .expect_err("not resolved");
        assert_eq!(err.kind(), "index");
        assert!(err.to_string().contains("not resolved"), "{err}");
    }
}

#[test]
fn message_keys_use_message_id_or_content() {
    let (_d, index) = fixture();
    let pairs = index.keys_for_ids(&[4, 0, 999, 7, 0]).expect("keys");
    assert_eq!(pairs.len(), 3);
    assert_eq!(pairs[0], (0, "mid:<m0@example.com>".to_string()));
    assert_eq!(pairs[2], (7, "mid:<m7@example.com>".to_string()));
    // Message 4 without a Message-ID: content key, independent of its position.
    let (id, content) = pairs[1].clone();
    assert_eq!(id, 4);
    assert!(content.starts_with("h:"), "{content}");
    assert!(index.keys_for_ids(&[]).expect("empty").is_empty());
    // Reverse resolution: known keys (case already folded), unknown key ignored; the v0.2.0
    // position keys are no longer indexed.
    let back = index
        .ids_for_keys(&[
            "mid:<m7@example.com>".to_string(),
            content.clone(),
            "mid:<absent@x>".to_string(),
            "seq:4".to_string(),
        ])
        .expect("ids");
    assert_eq!(
        back,
        vec![(4, content), (7, "mid:<m7@example.com>".to_string())]
    );
    assert!(index.ids_for_keys(&[]).expect("empty").is_empty());
}

#[test]
fn duplicate_message_ids_share_one_key() {
    let (_d, index) = index_fixture_file("duplicate-message-id.mbox");
    let pairs = index.keys_for_ids(&[0, 1]).expect("keys");
    assert_eq!(pairs.len(), 2);
    assert_eq!(pairs[0].1, pairs[1].1);
    let key = pairs[0].1.clone();
    assert!(key.starts_with("mid:"), "{key}");
    let ids: Vec<u64> = index
        .ids_for_keys(&[key])
        .expect("ids")
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    assert_eq!(ids, vec![0, 1]);
}

#[test]
fn keys_matching_collects_every_result_or_reports_overflow() {
    let (_d, index) = index_parsed(prefix_flood_messages(), 30);
    let query = crate::query::parse_with("hello", &QCTX);
    let MatchingKeys::Found(all) = index.keys_matching(&query, 1_000).expect("found") else {
        panic!("cap not reached expected");
    };
    assert_eq!(all.len(), 100);
    assert_eq!(all.first().map(|p| p.0), Some(0));
    assert!(all.windows(2).all(|w| w[0].0 < w[1].0));
    assert_eq!(
        index.keys_matching(&query, 99).expect("overflow"),
        MatchingKeys::TooMany(100)
    );
    let at_cap = index.keys_matching(&query, 100).expect("at cap");
    assert!(matches!(at_cap, MatchingKeys::Found(v) if v.len() == 100));
    let none = crate::query::parse_with("zzznonexistent", &QCTX);
    assert_eq!(
        index.keys_matching(&none, 0).expect("none"),
        MatchingKeys::Found(Vec::new())
    );
}

#[test]
fn keys_matching_beyond_page_limit() {
    let messages: Vec<ParsedMessage> = (0..450)
        .map(|i| ParsedMessage {
            message_id: (i % 2 == 0).then(|| format!("<M{i}@Bulk.example>")),
            subject: Some(format!("Lot {i}")),
            text_body: Some("monthly résumé".into()),
            ..Default::default()
        })
        .collect();
    let (_d, index) = index_parsed(messages, 100);
    let query = crate::query::parse_with("resume", &QCTX);
    let MatchingKeys::Found(all) = index.keys_matching(&query, 500_000).expect("found") else {
        panic!("found expected");
    };
    assert_eq!(all.len(), 450);
    assert_eq!(all[2], (2, "mid:<m2@bulk.example>".to_string()));
    assert_eq!(all[3].0, 3);
    assert!(all[3].1.starts_with("h:"), "{:?}", all[3]);
    // Distinct subjects: distinct content keys.
    assert_ne!(all[3].1, all[5].1);
}
