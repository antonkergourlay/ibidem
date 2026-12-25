//! v0.6 index tests: attachment text (`attachment:`, free text rank, snippets, `matched_in`),
//! sender domains, and the indexing pipeline with real attachments.

use std::sync::atomic::AtomicBool;

use tempfile::TempDir;

use super::*;
use crate::mbox::{Address, ParsedMessage};
use crate::query::{DateZone, ParseContext, parse_with};

const WRITER_HEAP: usize = 15_000_000;

pub(super) fn ctx() -> ParseContext {
    ParseContext {
        now: 1_800_000_000,
        zone: DateZone::Fixed(0),
    }
}

pub(super) fn sender(address: &str) -> Vec<Address> {
    vec![Address {
        name: None,
        address: Some(address.to_string()),
    }]
}

/// Index of `messages`, `id` = position.
pub(super) fn index_of(messages: Vec<ParsedMessage>) -> (TempDir, MailboxIndex) {
    let dir = TempDir::new().expect("tempdir");
    let index = MailboxIndex::create(&dir.path().join("idx")).expect("create");
    let writer = index.writer(WRITER_HEAP).expect("writer");
    for (i, parsed) in messages.into_iter().enumerate() {
        let message = IndexedMessage {
            id: i as u64,
            offset: i as u64 * 1000,
            length: 900,
            parsed,
        };
        writer.add(&message).expect("add");
    }
    writer.finish().expect("finish");
    (dir, index)
}

pub(super) fn run(index: &MailboxIndex, query: &str, sort: SortOrder) -> SearchResponse {
    let opts = SearchOptions {
        offset: 0,
        limit: 200,
        sort,
        with_snippets: true,
    };
    index
        .search(&parse_with(query, &ctx()), &opts)
        .expect("search")
}

fn ids(resp: &SearchResponse) -> Vec<u64> {
    resp.items.iter().map(|s| s.id).collect()
}

fn sorted_ids(index: &MailboxIndex, query: &str) -> Vec<u64> {
    let mut out = ids(&run(index, query, SortOrder::DateDesc));
    out.sort_unstable();
    out
}

fn messages() -> Vec<ParsedMessage> {
    vec![
        // 0: the word in the body.
        ParsedMessage {
            subject: Some("Weekly notes".into()),
            from: sender("alice@corp.example"),
            text_body: Some("The zebra crossing is closed this week near the office.".into()),
            date: Some(1_700_000_000),
            ..ParsedMessage::default()
        },
        // 1: the word only in the attachment text.
        ParsedMessage {
            subject: Some("Scan".into()),
            from: sender("bob@Vendor.EXAMPLE"),
            text_body: Some("Please find the document attached.".into()),
            attachment_text: Some("Invoice 42 for the zebra enclosure, total due".into()),
            date: Some(1_700_100_000),
            ..ParsedMessage::default()
        },
        // 2: no match.
        ParsedMessage {
            subject: Some("Lunch".into()),
            from: sender("carol@corp.example"),
            text_body: Some("Pizza on Friday.".into()),
            attachment_text: Some("Menu of the week".into()),
            date: Some(1_700_200_000),
            ..ParsedMessage::default()
        },
        // 3: the word in the subject and in the attachment.
        ParsedMessage {
            subject: Some("Zebra budget".into()),
            from: sender("dave@corp.example"),
            text_body: Some("Numbers inside.".into()),
            attachment_text: Some("zebra budget spreadsheet".into()),
            date: Some(1_700_300_000),
            ..ParsedMessage::default()
        },
    ]
}

#[test]
fn attachment_operator_searches_only_the_attachment_text() {
    let (_dir, index) = index_of(messages());
    assert_eq!(sorted_ids(&index, "attachment:zebra"), vec![1, 3]);
    assert_eq!(
        sorted_ids(&index, "attachment:\"zebra enclosure\""),
        vec![1]
    );
    assert_eq!(sorted_ids(&index, "attachment:invo*"), vec![1]);
    assert_eq!(sorted_ids(&index, "attachment:pizza"), Vec::<u64>::new());
    assert_eq!(sorted_ids(&index, "zebra -attachment:zebra"), vec![0]);
}

#[test]
fn free_text_also_searches_the_attachment_text_with_a_lower_rank() {
    let (_dir, index) = index_of(messages());
    assert_eq!(sorted_ids(&index, "zebra"), vec![0, 1, 3]);
    assert_eq!(sorted_ids(&index, "invoice"), vec![1]);
    let ranked = ids(&run(&index, "zebra", SortOrder::Relevance));
    let body = ranked.iter().position(|id| *id == 0).expect("body hit");
    let attachment = ranked
        .iter()
        .position(|id| *id == 1)
        .expect("attachment hit");
    assert!(body < attachment, "{ranked:?}");
    // Negated free text excludes attachment matches too.
    assert_eq!(sorted_ids(&index, "-zebra"), vec![2]);
}

#[test]
fn matched_in_lists_the_fields_holding_a_positive_term() {
    let (_dir, index) = index_of(messages());
    let resp = run(&index, "zebra", SortOrder::DateAsc);
    let matched: Vec<(u64, Vec<MatchField>)> = resp
        .items
        .iter()
        .map(|s| (s.id, s.matched_in.clone()))
        .collect();
    assert_eq!(
        matched,
        vec![
            (0, vec![MatchField::Body]),
            (1, vec![MatchField::Attachment]),
            (3, vec![MatchField::Subject, MatchField::Attachment]),
        ]
    );
    let resp = run(&index, "from:bob zebra -pizza", SortOrder::DateAsc);
    assert_eq!(resp.items.len(), 1);
    assert_eq!(
        resp.items[0].matched_in,
        vec![MatchField::From, MatchField::Attachment]
    );
    // No positive text term: empty.
    let resp = run(&index, "-zebra", SortOrder::DateAsc);
    assert!(resp.items.iter().all(|s| s.matched_in.is_empty()));
    // Outside search results: empty.
    let summary = index.summary(1).expect("summary").expect("found");
    assert!(summary.matched_in.is_empty());
}

#[test]
fn matched_in_serializes_with_operator_names() {
    let json =
        serde_json::to_string(&vec![MatchField::Filename, MatchField::Attachment]).expect("json");
    assert_eq!(json, r#"["filename","attachment"]"#);
}

#[test]
fn snippet_comes_from_the_attachment_text_when_the_body_has_no_match() {
    let (_dir, index) = index_of(messages());
    let resp = run(&index, "zebra", SortOrder::DateAsc);
    let snippet = |id: u64| {
        resp.items
            .iter()
            .find(|s| s.id == id)
            .and_then(|s| s.snippet.clone())
            .unwrap_or_default()
    };
    assert!(
        snippet(0).contains("<b>zebra</b> crossing"),
        "{}",
        snippet(0)
    );
    assert!(
        snippet(1).contains("<b>zebra</b> enclosure"),
        "{}",
        snippet(1)
    );
    let resp = run(&index, "attachment:invoice", SortOrder::DateAsc);
    assert!(
        resp.items[0]
            .snippet
            .as_deref()
            .unwrap_or("")
            .contains("<b>Invoice</b>"),
        "{:?}",
        resp.items[0].snippet
    );
}

#[test]
fn attachment_terms_are_highlight_terms() {
    let query = parse_with("attachment:zebra -attachment:lion", &ctx());
    assert_eq!(query.highlight_terms, vec!["zebra".to_string()]);
}

#[test]
fn indexing_pipeline_extracts_attachment_text() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let pdf = std::fs::read(
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/attachments/sample.pdf"),
    )
    .expect("pdf");
    let mut mbox = crate::mbox::extract::tests::message_with_attachments(
        "with-pdf",
        "Body without the animal.",
        &[("report.pdf", "application/pdf", &pdf)],
    );
    mbox.push(b'\n');
    mbox.extend(crate::mbox::extract::tests::message_with_attachments(
        "plain",
        "Nothing attached.",
        &[],
    ));
    let mbox_path = tmp.path().join("a.mbox");
    std::fs::write(&mbox_path, &mbox).expect("write");
    let index_dir = tmp.path().join("idx");
    let summary = indexer::index_mailbox(
        "m",
        &mbox_path,
        &index_dir,
        &AtomicBool::new(false),
        &mut |_| {},
    )
    .expect("indexing");
    assert_eq!(summary.messages, 2);
    let index = MailboxIndex::open(&index_dir).expect("open");
    let resp = run(&index, "attachment:kangaroo", SortOrder::DateDesc);
    assert_eq!(resp.total, 1);
    assert_eq!(resp.items[0].subject, "with-pdf");
    assert_eq!(resp.items[0].matched_in, vec![MatchField::Attachment]);
}

#[test]
fn attachment_match_flags_results_found_only_through_attachments() {
    let (_dir, index) = index_of(messages());
    let flags = |query: &str| -> Vec<(u64, bool)> {
        run(&index, query, SortOrder::DateAsc)
            .items
            .iter()
            .map(|s| (s.id, s.attachment_match))
            .collect()
    };
    // 0: body; 1: attachment only; 3: subject and attachment.
    assert_eq!(flags("zebra"), vec![(0, false), (1, true), (3, false)]);
    assert_eq!(flags("attachment:zebra"), vec![(1, true), (3, true)]);
    // A term matches the sender: the result does not match through its attachment alone.
    assert_eq!(flags("from:bob zebra"), vec![(1, false)]);
    // One word in the body, the other only in the attachment: no flag either.
    assert_eq!(flags("document invoice"), vec![(1, false)]);
    assert_eq!(
        flags("from:bob OR zebra"),
        vec![(0, false), (1, false), (3, false)]
    );
    assert_eq!(flags("-attachment:pizza scan"), vec![(1, false)]);
    let summary = index.summary(1).expect("summary").expect("found");
    assert!(!summary.attachment_match);
}

#[test]
fn relevance_ranks_every_match_without_attachments_first() {
    let long_body = format!(
        "{} The kumquat harvest is mentioned once here. {}",
        "Newsletter filler sentence about many unrelated topics. ".repeat(400),
        "More filler about other subjects entirely. ".repeat(400)
    );
    let short = |n: u64| ParsedMessage {
        subject: Some(format!("Note {n}")),
        from: sender("x@corp.example"),
        text_body: Some("Short note.".into()),
        attachment_text: Some("Unrelated attachment text about apples and pears.".into()),
        date: Some(1_600_000_000 + n as i64),
        ..ParsedMessage::default()
    };
    let mut messages = vec![
        ParsedMessage {
            subject: Some("Weekly update".into()),
            from: sender("news@corp.example"),
            text_body: Some(long_body),
            date: Some(1_700_000_000),
            ..ParsedMessage::default()
        },
        ParsedMessage {
            subject: Some("Price list".into()),
            from: sender("shop@corp.example"),
            text_body: Some("See the file.".into()),
            attachment_text: Some("kumquat ".repeat(30)),
            date: Some(1_700_100_000),
            ..ParsedMessage::default()
        },
        ParsedMessage {
            subject: Some("Order".into()),
            from: sender("shop@corp.example"),
            text_body: Some("Attached.".into()),
            attachment_text: Some("kumquat".into()),
            date: Some(1_700_200_000),
            ..ParsedMessage::default()
        },
    ];
    messages.extend((3..12).map(short));
    let (_dir, index) = index_of(messages);
    let resp = run(&index, "kumquat", SortOrder::Relevance);
    assert_eq!(resp.total, 3);
    assert_eq!(ids(&resp)[0], 0, "{:?}", ids(&resp));
    // Pages cross the tier boundary without losing or repeating a result.
    let page = |offset: usize| -> Vec<u64> {
        let opts = SearchOptions {
            offset,
            limit: 1,
            sort: SortOrder::Relevance,
            with_snippets: false,
        };
        let resp = index
            .search(&parse_with("kumquat", &ctx()), &opts)
            .expect("search");
        assert_eq!(resp.total, 3);
        ids(&resp)
    };
    let paged: Vec<u64> = (0..4).flat_map(page).collect();
    assert_eq!(paged, ids(&resp));
}

#[test]
fn a_quoted_full_address_matches_that_address_only() {
    let (_dir, index) = index_of(vec![
        ParsedMessage {
            subject: Some("one".into()),
            from: sender("hal@edge.example"),
            ..ParsedMessage::default()
        },
        ParsedMessage {
            subject: Some("two".into()),
            from: sender("john.hal@edge.example"),
            ..ParsedMessage::default()
        },
        ParsedMessage {
            subject: Some("three".into()),
            from: vec![Address {
                name: Some("Hal Edge".into()),
                address: Some("HAL@Edge.Example".into()),
            }],
            ..ParsedMessage::default()
        },
    ]);
    assert_eq!(sorted_ids(&index, "from:\"hal@edge.example\""), vec![0, 2]);
    // Unquoted, the address parts still match longer addresses.
    assert_eq!(sorted_ids(&index, "from:hal@edge.example"), vec![0, 1, 2]);
    // The sender statistics count the same messages as the quoted filter.
    let stats = index
        .statistics(&parse_with("", &ctx()), GroupBy::Sender, 20, ctx().zone)
        .expect("statistics");
    let hal = stats
        .buckets
        .iter()
        .find(|b| b.key == "hal@edge.example")
        .expect("bucket");
    assert_eq!(hal.count, 2);
}
