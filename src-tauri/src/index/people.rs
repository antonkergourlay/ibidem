//! People directory: every address seen in From, To or Cc, with its counts, date range,
//! threads and attachments, computed by one scan of the stored documents and cached next to the
//! index (`people.json`).

use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::path::Path;

use serde::{Deserialize, Serialize};
use tantivy::DateTime;
use tantivy::schema::document::{
    DeserializeError, DocumentDeserialize, DocumentDeserializer, ValueDeserialize,
    ValueDeserializer, ValueVisitor,
};
use tantivy::schema::{Facet, Field};
use tantivy::tokenizer::{AsciiFoldingFilter, LowerCaser, RawTokenizer, TextAnalyzer, TokenStream};

use super::MailboxIndex;
use super::document::address_domain;
use super::schema::{F_ATTACHMENT_COUNT, F_DATE};
use crate::error::Result;
use crate::mbox::Address;
use crate::state::write_atomic;

/// Default `limit` of [`PeopleDirectory::select`] for the MCP server and the command line.
pub const DEFAULT_PEOPLE_LIMIT: usize = 50;
/// Maximum `limit` accepted by the MCP server and the command line.
pub const MAX_PEOPLE_LIMIT: usize = 1000;
/// Maximum `limit` accepted by [`PeopleDirectory::select`] (the app pages by this).
pub const APP_PEOPLE_PAGE: usize = 5000;
/// Name of the cache file in the index directory.
pub const CACHE_FILE: &str = "people.json";

/// Progress is reported every this many documents.
const PROGRESS_STEP: u64 = 1000;
/// Maximum number of distinct display names kept per person.
const MAX_NAMES: usize = 5;

/// One correspondent: an address seen in From, To or Cc.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Person {
    /// Lowercased, trimmed address (the key).
    pub address: String,
    /// Most frequent non-empty display name (ties: the first seen).
    pub name: Option<String>,
    /// Distinct display names, most frequent first, at most 5.
    pub names: Vec<String>,
    /// `address_domain(address)`.
    pub domain: Option<String>,
    /// Messages where the address is in From, To or Cc.
    pub messages: u64,
    /// Messages where the address is in From.
    pub from_count: u64,
    /// Messages where the address is in To or Cc and not in From.
    pub to_count: u64,
    /// Earliest date of those messages, seconds UTC; unknown dates (0) ignored.
    pub first_date: Option<i64>,
    /// Latest date of those messages, seconds UTC; unknown dates (0) ignored.
    pub last_date: Option<i64>,
    /// Distinct `thread_id` of those messages.
    pub threads: u64,
    /// Sum of `attachment_count` of those messages.
    pub attachments: u64,
}

/// Every correspondent of an index, as computed by [`MailboxIndex::people`] and cached in
/// [`CACHE_FILE`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeopleDirectory {
    /// `indexed_at` of the index the directory was computed from.
    pub indexed_at: i64,
    /// Seconds UTC.
    pub computed_at: i64,
    /// Documents scanned.
    pub messages: u64,
    /// Sorted by `messages` descending, then `address` ascending.
    pub people: Vec<Person>,
}

/// Sort key of [`PeopleDirectory::select`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PeopleSort {
    Messages,
    From,
    To,
    First,
    Last,
    Threads,
    Attachments,
    Name,
    Address,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PeopleOrder {
    Asc,
    Desc,
}

/// Filter, sort and page of [`PeopleDirectory::select`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct PeopleFilter {
    /// Words that must all be found in the name, the address or the domain (see [`matches`]).
    #[serde(default)]
    pub query: Option<String>,
    /// `messages` when `None`.
    #[serde(default)]
    pub sort: Option<PeopleSort>,
    /// When `None`: descending for counts and dates, ascending for the name and the address.
    #[serde(default)]
    pub order: Option<PeopleOrder>,
    #[serde(default)]
    pub offset: usize,
    /// [`DEFAULT_PEOPLE_LIMIT`] when `None`; clamped to `1..=APP_PEOPLE_PAGE`.
    #[serde(default)]
    pub limit: Option<usize>,
}

/// Result of [`PeopleDirectory::select`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeopleResponse {
    /// Entries after the filter, before the page cut.
    pub total: u64,
    pub offset: usize,
    /// The applied (clamped) limit.
    pub limit: usize,
    pub people: Vec<Person>,
    pub indexed_at: i64,
    pub computed_at: i64,
}

impl MailboxIndex {
    /// Directory of every address seen in From, To or Cc. Scans every stored document once
    /// (only the address lists and the thread id are decoded; the date and the attachment count
    /// come from the fast fields). `progress(done, total)` is called every 1 000 documents and
    /// at the end. `indexed_at` is carried into the result (cache validity).
    pub fn people(
        &self,
        indexed_at: i64,
        progress: &mut dyn FnMut(u64, u64),
    ) -> Result<PeopleDirectory> {
        let searcher = self.reader.searcher();
        let total = searcher.num_docs();
        let wanted = WantedFields {
            from: self.fields.from_json,
            to: self.fields.to_json,
            cc: self.fields.cc_json,
            thread: self.fields.thread_id,
        };
        let mut tally = Tally::default();
        let mut done = 0u64;
        for segment in searcher.segment_readers() {
            let fast = segment.fast_fields();
            let dates = fast.i64(F_DATE)?;
            let attachments = fast.u64(F_ATTACHMENT_COUNT)?;
            let store = segment.get_store_reader(1)?;
            // Both iterators walk the alive documents in doc id order.
            let docs = store.iter::<StoredTexts>(segment.alive_bitset());
            for (doc_id, stored) in segment.doc_ids_alive().zip(docs) {
                let stored = stored?;
                let date = dates.first(doc_id).filter(|d| *d != 0);
                let attachment_count = attachments.first(doc_id).unwrap_or(0);
                tally.add(&stored, &wanted, date, attachment_count);
                done += 1;
                if done.is_multiple_of(PROGRESS_STEP) {
                    progress(done, total);
                }
            }
        }
        if done == 0 || !done.is_multiple_of(PROGRESS_STEP) {
            progress(done, total);
        }
        let mut people: Vec<Person> = tally
            .people
            .into_iter()
            .map(|(address, acc)| acc.into_person(address))
            .collect();
        people.sort_by(by_messages_then_address);
        Ok(PeopleDirectory {
            indexed_at,
            computed_at: chrono::Utc::now().timestamp(),
            messages: done,
            people,
        })
    }
}

impl PeopleDirectory {
    /// Entries matching `filter.query`, sorted and paged as `filter` says. `name` and
    /// `address` compare folded strings; a missing name or date comes after every value in
    /// both orders; ties fall back to `messages` descending, then `address` ascending.
    pub fn select(&self, filter: &PeopleFilter) -> PeopleResponse {
        let words = filter.query.as_deref().map(query_words).unwrap_or_default();
        let mut selected: Vec<&Person> =
            self.people.iter().filter(|p| matches(p, &words)).collect();
        let sort = filter.sort.unwrap_or(PeopleSort::Messages);
        let order = filter.order.unwrap_or(match sort {
            PeopleSort::Name | PeopleSort::Address => PeopleOrder::Asc,
            _ => PeopleOrder::Desc,
        });
        sort_people(&mut selected, sort, order);
        let limit = filter
            .limit
            .unwrap_or(DEFAULT_PEOPLE_LIMIT)
            .clamp(1, APP_PEOPLE_PAGE);
        PeopleResponse {
            total: selected.len() as u64,
            offset: filter.offset,
            limit,
            people: selected
                .into_iter()
                .skip(filter.offset)
                .take(limit)
                .cloned()
                .collect(),
            indexed_at: self.indexed_at,
            computed_at: self.computed_at,
        }
    }
}

/// `true` when every word (already folded, see [`query_words`]) is a substring of the folded
/// name, address or domain of `person`. No word matches everyone.
pub fn matches(person: &Person, words: &[String]) -> bool {
    if words.is_empty() {
        return true;
    }
    // Words contain no whitespace: joining with a newline cannot create a false match.
    let haystack = fold(&format!(
        "{}\n{}\n{}",
        person.name.as_deref().unwrap_or(""),
        person.address,
        person.domain.as_deref().unwrap_or("")
    ));
    words.iter().all(|word| haystack.contains(word.as_str()))
}

thread_local! {
    /// Lowercasing and accent folding of the `text` tokenizer, on the whole text (no split).
    static FOLDER: RefCell<TextAnalyzer> = RefCell::new(
        TextAnalyzer::builder(RawTokenizer::default())
            .filter(LowerCaser)
            .filter(AsciiFoldingFilter)
            .build(),
    );
}

/// `text` lowercased with its accents removed, with the same filters as the `text` tokenizer
/// (`LowerCaser` and `AsciiFoldingFilter`); punctuation and spaces are kept.
pub fn fold(text: &str) -> String {
    FOLDER.with_borrow_mut(|analyzer| {
        let mut stream = analyzer.token_stream(text);
        if stream.advance() {
            stream.token().text.clone()
        } else {
            String::new()
        }
    })
}

/// Folded words of a query, split on whitespace.
pub fn query_words(query: &str) -> Vec<String> {
    fold(query).split_whitespace().map(str::to_string).collect()
}

/// Cached directory of `index_dir`; `None` if the file is missing or unreadable, or was
/// computed from another `indexed_at`.
pub fn load_cache(index_dir: &Path, indexed_at: i64) -> Option<PeopleDirectory> {
    let path = index_dir.join(CACHE_FILE);
    let bytes = std::fs::read(&path).ok()?;
    match serde_json::from_slice::<PeopleDirectory>(&bytes) {
        Ok(directory) => (directory.indexed_at == indexed_at).then_some(directory),
        Err(e) => {
            log::warn!("people cache {} unreadable: {e}", path.display());
            None
        }
    }
}

/// Writes the directory into `index_dir/people.json` through a temporary file of its own (one
/// name per writer: process id and counter, see [`write_atomic`]), then a rename: a reader never
/// sees a partial file, even with two writers at once. The temporary file is removed on failure.
pub fn write_cache(index_dir: &Path, directory: &PeopleDirectory) -> Result<()> {
    let bytes = serde_json::to_vec(directory)?;
    write_atomic(&index_dir.join(CACHE_FILE), &bytes)
}

fn by_messages_then_address(a: &Person, b: &Person) -> Ordering {
    b.messages
        .cmp(&a.messages)
        .then_with(|| a.address.cmp(&b.address))
}

fn directed(ordering: Ordering, order: PeopleOrder) -> Ordering {
    match order {
        PeopleOrder::Asc => ordering,
        PeopleOrder::Desc => ordering.reverse(),
    }
}

/// Compares two optional keys in `order`, `None` after every value in both orders.
fn none_last<T: Ord>(a: Option<T>, b: Option<T>, order: PeopleOrder) -> Ordering {
    match (a, b) {
        (Some(a), Some(b)) => directed(a.cmp(&b), order),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

fn sort_people(people: &mut Vec<&Person>, sort: PeopleSort, order: PeopleOrder) {
    let count = |p: &Person| match sort {
        PeopleSort::From => p.from_count,
        PeopleSort::To => p.to_count,
        PeopleSort::Threads => p.threads,
        PeopleSort::Attachments => p.attachments,
        _ => p.messages,
    };
    match sort {
        PeopleSort::Name | PeopleSort::Address => {
            let mut keyed: Vec<(Option<String>, &Person)> = people
                .iter()
                .map(|p| {
                    let key = match sort {
                        PeopleSort::Name => p.name.as_deref().map(fold),
                        _ => Some(fold(&p.address)),
                    };
                    (key, *p)
                })
                .collect();
            keyed.sort_by(|(ka, a), (kb, b)| {
                none_last(ka.as_ref(), kb.as_ref(), order)
                    .then_with(|| by_messages_then_address(a, b))
            });
            *people = keyed.into_iter().map(|(_, p)| p).collect();
        }
        PeopleSort::First => people.sort_by(|a, b| {
            none_last(a.first_date, b.first_date, order)
                .then_with(|| by_messages_then_address(a, b))
        }),
        PeopleSort::Last => people.sort_by(|a, b| {
            none_last(a.last_date, b.last_date, order).then_with(|| by_messages_then_address(a, b))
        }),
        _ => people.sort_by(|a, b| {
            directed(count(a).cmp(&count(b)), order).then_with(|| by_messages_then_address(a, b))
        }),
    }
}

/// Handles of the stored fields the scan reads.
struct WantedFields {
    from: Field,
    to: Field,
    cc: Field,
    thread: Field,
}

/// Text values of a stored document. Every other value (numbers) is decoded and dropped
/// without being kept; [`DocumentDeserialize`] gets no schema, so the text fields are told
/// apart afterwards by [`Tally::add`].
struct StoredTexts(Vec<(Field, String)>);

impl StoredTexts {
    fn get(&self, field: Field) -> Option<&str> {
        self.0
            .iter()
            .find(|(f, _)| *f == field)
            .map(|(_, text)| text.as_str())
    }
}

impl DocumentDeserialize for StoredTexts {
    fn deserialize<'de, D>(mut deserializer: D) -> std::result::Result<Self, DeserializeError>
    where
        D: DocumentDeserializer<'de>,
    {
        let mut texts = Vec::new();
        while let Some((field, value)) = deserializer.next_field::<TextOrSkip>()? {
            if let TextOrSkip::Text(text) = value {
                texts.push((field, text));
            }
        }
        Ok(StoredTexts(texts))
    }
}

/// A stored value: its text if it is one, else nothing.
enum TextOrSkip {
    Text(String),
    Skip,
}

impl ValueDeserialize for TextOrSkip {
    fn deserialize<'de, D>(deserializer: D) -> std::result::Result<Self, DeserializeError>
    where
        D: ValueDeserializer<'de>,
    {
        deserializer.deserialize_any(TextOrSkipVisitor)
    }
}

struct TextOrSkipVisitor;

impl ValueVisitor for TextOrSkipVisitor {
    type Value = TextOrSkip;

    fn visit_null(&self) -> std::result::Result<TextOrSkip, DeserializeError> {
        Ok(TextOrSkip::Skip)
    }
    fn visit_string(&self, val: String) -> std::result::Result<TextOrSkip, DeserializeError> {
        Ok(TextOrSkip::Text(val))
    }
    fn visit_u64(&self, _val: u64) -> std::result::Result<TextOrSkip, DeserializeError> {
        Ok(TextOrSkip::Skip)
    }
    fn visit_i64(&self, _val: i64) -> std::result::Result<TextOrSkip, DeserializeError> {
        Ok(TextOrSkip::Skip)
    }
    fn visit_f64(&self, _val: f64) -> std::result::Result<TextOrSkip, DeserializeError> {
        Ok(TextOrSkip::Skip)
    }
    fn visit_bool(&self, _val: bool) -> std::result::Result<TextOrSkip, DeserializeError> {
        Ok(TextOrSkip::Skip)
    }
    fn visit_datetime(&self, _val: DateTime) -> std::result::Result<TextOrSkip, DeserializeError> {
        Ok(TextOrSkip::Skip)
    }
    fn visit_facet(&self, _val: Facet) -> std::result::Result<TextOrSkip, DeserializeError> {
        Ok(TextOrSkip::Skip)
    }
    fn visit_bytes(&self, _val: Vec<u8>) -> std::result::Result<TextOrSkip, DeserializeError> {
        Ok(TextOrSkip::Skip)
    }
}

/// Addresses of one message: whether each is in From, and its display names in this message.
#[derive(Default)]
struct InMessage {
    from: bool,
    names: Vec<String>,
}

/// Running counts of one address.
#[derive(Default)]
struct Accumulator {
    /// Display names with their number of messages, in first-seen order.
    names: Vec<(String, u64)>,
    messages: u64,
    from_count: u64,
    to_count: u64,
    first_date: Option<i64>,
    last_date: Option<i64>,
    /// Interned thread ids (see [`Tally::threads`]).
    threads: HashSet<u32>,
    attachments: u64,
}

impl Accumulator {
    fn into_person(mut self, address: String) -> Person {
        // Stable: equal counts keep the first-seen order.
        self.names
            .sort_by_key(|(_, count)| std::cmp::Reverse(*count));
        let names: Vec<String> = self
            .names
            .into_iter()
            .take(MAX_NAMES)
            .map(|(name, _)| name)
            .collect();
        Person {
            domain: address_domain(&address),
            name: names.first().cloned(),
            names,
            address,
            messages: self.messages,
            from_count: self.from_count,
            to_count: self.to_count,
            first_date: self.first_date,
            last_date: self.last_date,
            threads: self.threads.len() as u64,
            attachments: self.attachments,
        }
    }
}

#[derive(Default)]
struct Tally {
    people: HashMap<String, Accumulator>,
    /// Thread id → small integer, so that each person keeps integers instead of strings.
    threads: HashMap<String, u32>,
    /// Addresses of the current message (reused).
    message: HashMap<String, InMessage>,
}

impl Tally {
    fn add(
        &mut self,
        stored: &StoredTexts,
        wanted: &WantedFields,
        date: Option<i64>,
        attachment_count: u64,
    ) {
        self.message.clear();
        for (field, in_from) in [(wanted.from, true), (wanted.to, false), (wanted.cc, false)] {
            for address in addresses(stored.get(field)) {
                let Some(key) = address
                    .address
                    .as_deref()
                    .map(|a| a.trim().to_lowercase())
                    .filter(|a| !a.is_empty())
                else {
                    continue;
                };
                let entry = self.message.entry(key).or_default();
                entry.from |= in_from;
                if let Some(name) = address
                    .name
                    .as_deref()
                    .map(str::trim)
                    .filter(|n| !n.is_empty())
                    && !entry.names.iter().any(|n| n == name)
                {
                    entry.names.push(name.to_string());
                }
            }
        }
        let thread = stored
            .get(wanted.thread)
            .filter(|t| !t.is_empty())
            .map(|t| {
                let next = self.threads.len() as u32;
                *self.threads.entry(t.to_string()).or_insert(next)
            });
        for (address, seen) in self.message.drain() {
            let acc = self.people.entry(address).or_default();
            acc.messages += 1;
            if seen.from {
                acc.from_count += 1;
            } else {
                acc.to_count += 1;
            }
            if let Some(date) = date {
                acc.first_date = Some(acc.first_date.map_or(date, |d| d.min(date)));
                acc.last_date = Some(acc.last_date.map_or(date, |d| d.max(date)));
            }
            if let Some(thread) = thread {
                acc.threads.insert(thread);
            }
            acc.attachments += attachment_count;
            for name in seen.names {
                match acc.names.iter_mut().find(|(n, _)| *n == name) {
                    Some((_, count)) => *count += 1,
                    None => acc.names.push((name, 1)),
                }
            }
        }
    }
}

/// Addresses of a stored JSON list; an unreadable list counts as empty.
fn addresses(json: Option<&str>) -> Vec<Address> {
    json.and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicBool;

    use super::*;
    use crate::index::attachment_tests::index_of;
    use crate::index::indexer;
    use crate::mbox::{Address, ParsedMessage};

    const TAKEOUT: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/gmail-takeout-sample.mbox"
    );

    /// Index of the mbox at `mbox_path`, built with the real indexing pipeline.
    fn index_mbox(mbox_path: &Path) -> (tempfile::TempDir, MailboxIndex) {
        let dir = tempfile::TempDir::new().expect("tempdir");
        let index_dir = dir.path().join("idx");
        indexer::index_mailbox(
            "m",
            mbox_path,
            &index_dir,
            &AtomicBool::new(false),
            &mut |_| {},
        )
        .expect("indexing");
        let index = MailboxIndex::open(&index_dir).expect("open");
        (dir, index)
    }

    fn takeout() -> (tempfile::TempDir, MailboxIndex) {
        index_mbox(Path::new(TAKEOUT))
    }

    fn date(timestamp: Option<i64>) -> String {
        timestamp
            .and_then(|t| chrono::DateTime::from_timestamp(t, 0))
            .map(|d| d.format("%Y-%m-%d").to_string())
            .unwrap_or_default()
    }

    fn find<'a>(dir: &'a PeopleDirectory, address: &str) -> &'a Person {
        dir.people
            .iter()
            .find(|p| p.address == address)
            .unwrap_or_else(|| panic!("{address} missing"))
    }

    fn addr(name: Option<&str>, address: &str) -> Address {
        Address {
            name: name.map(str::to_string),
            address: Some(address.to_string()),
        }
    }

    fn message(from: Vec<Address>, to: Vec<Address>, cc: Vec<Address>) -> ParsedMessage {
        ParsedMessage {
            from,
            to,
            cc,
            date: Some(1_705_320_000),
            ..ParsedMessage::default()
        }
    }

    fn scan(index: &MailboxIndex) -> PeopleDirectory {
        index.people(1, &mut |_, _| {}).expect("people")
    }

    #[test]
    fn takeout_fixture_directory_matches_the_hand_count() {
        let (_tmp, index) = takeout();
        let dir = scan(&index);
        assert_eq!(dir.messages, 30);
        assert_eq!(dir.people.len(), 11);
        let sam = &dir.people[0];
        assert_eq!(
            (sam.address.as_str(), sam.name.as_deref()),
            ("sam.owner@example.net", Some("Sam Owner"))
        );
        assert_eq!(
            (
                sam.messages,
                sam.from_count,
                sam.to_count,
                sam.threads,
                sam.attachments
            ),
            (30, 5, 25, 19, 6)
        );
        assert_eq!(
            (date(sam.first_date), date(sam.last_date)),
            ("2024-01-08".to_string(), "2024-09-15".to_string())
        );
        let bob = find(&dir, "bob.dupont@example.com");
        assert_eq!(
            (
                bob.messages,
                bob.from_count,
                bob.to_count,
                bob.threads,
                bob.attachments
            ),
            (5, 2, 3, 2, 2)
        );
        let emma = find(&dir, "emma.garcia@example.es");
        // RFC 2047 decoded by the parser.
        assert_eq!(emma.name.as_deref(), Some("Emma García"));
        assert_eq!(
            (emma.messages, emma.from_count, emma.to_count, emma.threads),
            (3, 2, 1, 1)
        );
        let github = find(&dir, "notifications@github.example");
        assert_eq!(
            (
                github.messages,
                github.from_count,
                github.to_count,
                github.threads
            ),
            (4, 4, 0, 1)
        );
        assert_eq!(github.domain.as_deref(), Some("github.example"));
        // 5 messages, before the 5 of newsletter@techweekly.example.
        assert_eq!(dir.people[1].address, "bob.dupont@example.com");
        assert_eq!(dir.people[2].address, "newsletter@techweekly.example");
    }

    #[test]
    fn progress_is_reported_at_the_end() {
        let (_tmp, index) = takeout();
        let mut calls = Vec::new();
        index
            .people(1, &mut |done, total| calls.push((done, total)))
            .expect("people");
        assert_eq!(calls.last(), Some(&(30, 30)));
    }

    #[test]
    fn same_address_in_from_and_cc_counts_once() {
        let (_tmp, index) = index_of(vec![message(
            vec![addr(None, "a@x.example")],
            vec![addr(None, "b@x.example")],
            vec![addr(None, "a@x.example")],
        )]);
        let dir = scan(&index);
        let a = find(&dir, "a@x.example");
        assert_eq!((a.messages, a.from_count, a.to_count), (1, 1, 0));
        let b = find(&dir, "b@x.example");
        assert_eq!((b.messages, b.from_count, b.to_count), (1, 0, 1));
    }

    #[test]
    fn addresses_are_lowercased_and_trimmed() {
        let (_tmp, index) = index_of(vec![
            message(vec![addr(None, "Bob@Example.com ")], vec![], vec![]),
            message(vec![addr(None, "bob@example.com")], vec![], vec![]),
            // Neither an address alone without text nor a name alone makes an entry.
            message(
                vec![
                    addr(Some("Nobody"), "  "),
                    Address {
                        name: Some("Name only".into()),
                        address: None,
                    },
                ],
                vec![],
                vec![],
            ),
        ]);
        let dir = scan(&index);
        assert_eq!(dir.messages, 3);
        assert_eq!(dir.people.len(), 1);
        assert_eq!(dir.people[0].address, "bob@example.com");
        assert_eq!(dir.people[0].messages, 2);
        assert_eq!(dir.people[0].domain.as_deref(), Some("example.com"));
    }

    #[test]
    fn unknown_dates_are_ignored_for_the_range() {
        let dated = message(
            vec![addr(None, "a@x.example")],
            vec![addr(None, "b@x.example")],
            vec![],
        );
        let undated = ParsedMessage {
            date: None,
            ..message(
                vec![addr(None, "a@x.example")],
                vec![addr(None, "c@x.example")],
                vec![],
            )
        };
        let (_tmp, index) = index_of(vec![dated, undated]);
        let dir = scan(&index);
        let a = find(&dir, "a@x.example");
        assert_eq!(a.messages, 2);
        assert_eq!(a.first_date, Some(1_705_320_000));
        assert_eq!(a.last_date, Some(1_705_320_000));
        let c = find(&dir, "c@x.example");
        assert_eq!((c.first_date, c.last_date), (None, None));
    }

    #[test]
    fn name_is_the_most_frequent_and_names_keeps_five() {
        let (_tmp, index) = index_of(vec![
            message(vec![addr(Some("Alice B"), "a@x.example")], vec![], vec![]),
            message(vec![addr(Some("A. B"), "a@x.example")], vec![], vec![]),
            message(vec![addr(Some("A. B"), "a@x.example")], vec![], vec![]),
            message(vec![addr(Some(" "), "a@x.example")], vec![], vec![]),
        ]);
        let dir = scan(&index);
        let a = find(&dir, "a@x.example");
        assert_eq!(a.name.as_deref(), Some("A. B"));
        assert_eq!(a.names, vec!["A. B".to_string(), "Alice B".to_string()]);

        let seven = (1..=7)
            .map(|i| {
                message(
                    vec![addr(Some(&format!("Name {i}")), "n@x.example")],
                    vec![],
                    vec![],
                )
            })
            .collect();
        let (_tmp, index) = index_of(seven);
        let dir = scan(&index);
        let n = find(&dir, "n@x.example");
        assert_eq!(n.names.len(), 5);
        // Ties: the first seen wins.
        assert_eq!(n.name.as_deref(), Some("Name 1"));
        assert_eq!(n.names[0], "Name 1");
    }

    fn filter(query: Option<&str>, sort: Option<PeopleSort>) -> PeopleFilter {
        PeopleFilter {
            query: query.map(str::to_string),
            sort,
            ..PeopleFilter::default()
        }
    }

    #[test]
    fn select_filters_sorts_and_pages() {
        let (_tmp, index) = takeout();
        let dir = scan(&index);

        let all = dir.select(&PeopleFilter::default());
        assert_eq!(
            (all.total, all.offset, all.limit),
            (11, 0, DEFAULT_PEOPLE_LIMIT)
        );
        assert_eq!(all.people, dir.people);
        assert_eq!((all.indexed_at, all.computed_at), (1, dir.computed_at));

        let garcia = dir.select(&filter(Some("garcia"), None));
        assert_eq!(garcia.total, 1);
        assert_eq!(garcia.people[0].address, "emma.garcia@example.es");

        let fr = dir.select(&filter(Some("example.fr"), None));
        assert_eq!(fr.total, 1);
        assert_eq!(fr.people[0].address, "alice.martin@example.fr");

        let by_name = dir.select(&filter(None, Some(PeopleSort::Name)));
        assert_eq!(by_name.people[0].name.as_deref(), Some("Alice Martin"));
        let first_unnamed = by_name
            .people
            .iter()
            .position(|p| p.name.is_none())
            .unwrap_or(by_name.people.len());
        assert!(
            by_name.people[first_unnamed..]
                .iter()
                .all(|p| p.name.is_none())
        );

        let by_first = dir.select(&PeopleFilter {
            sort: Some(PeopleSort::First),
            order: Some(PeopleOrder::Asc),
            ..PeopleFilter::default()
        });
        let firsts: Vec<i64> = by_first
            .people
            .iter()
            .filter_map(|p| p.first_date)
            .collect();
        assert!(!firsts.is_empty());
        assert!(firsts.windows(2).all(|w| w[0] <= w[1]));
        assert_eq!(
            Some(firsts[0]),
            dir.people.iter().filter_map(|p| p.first_date).min()
        );

        let page = dir.select(&PeopleFilter {
            offset: 10,
            limit: Some(5),
            ..PeopleFilter::default()
        });
        assert_eq!((page.total, page.people.len()), (11, 1));
        assert_eq!(page.people[0], dir.people[10]);

        let one = dir.select(&PeopleFilter {
            limit: Some(0),
            ..PeopleFilter::default()
        });
        assert_eq!((one.limit, one.people.len()), (1, 1));
        let most = dir.select(&PeopleFilter {
            limit: Some(9999),
            ..PeopleFilter::default()
        });
        assert_eq!((most.limit, most.people.len()), (APP_PEOPLE_PAGE, 11));
    }

    #[test]
    fn sorts_break_ties_on_messages_then_address() {
        let (_tmp, index) = takeout();
        let dir = scan(&index);
        // Every person of the fixture has 0 or more attachments; ascending order keeps the
        // messages desc / address asc fallback inside equal attachment counts.
        let by_attachments = dir.select(&PeopleFilter {
            sort: Some(PeopleSort::Attachments),
            order: Some(PeopleOrder::Asc),
            ..PeopleFilter::default()
        });
        for w in by_attachments.people.windows(2) {
            let (a, b) = (&w[0], &w[1]);
            assert!(a.attachments <= b.attachments);
            if a.attachments == b.attachments {
                assert!(
                    a.messages > b.messages || (a.messages == b.messages && a.address < b.address)
                );
            }
        }
        // Default order of a count is descending.
        let by_from = dir.select(&filter(None, Some(PeopleSort::From)));
        assert!(
            by_from
                .people
                .windows(2)
                .all(|w| w[0].from_count >= w[1].from_count)
        );
        // Default order of the address is ascending.
        let by_address = dir.select(&filter(None, Some(PeopleSort::Address)));
        assert!(
            by_address
                .people
                .windows(2)
                .all(|w| w[0].address < w[1].address)
        );
    }

    #[test]
    fn matches_needs_every_word() {
        let (_tmp, index) = takeout();
        let dir = scan(&index);
        let sam = find(&dir, "sam.owner@example.net");
        assert!(matches(sam, &query_words("Sam example.net")));
        assert!(!matches(sam, &query_words("sam github")));
        assert!(matches(sam, &[]));
        let claire = find(&dir, "claire.lefevre@example.org");
        assert!(matches(claire, &query_words("LEFÈVRE")));
        assert!(matches(claire, &query_words("lefevre")));
    }

    #[test]
    fn fold_lowercases_and_removes_accents() {
        assert_eq!(fold("Émile ÇA Ünïcode"), "emile ca unicode");
        assert_eq!(fold("Bob@Example.COM"), "bob@example.com");
        assert_eq!(query_words("  Ève   garcía "), vec!["eve", "garcia"]);
        assert!(query_words("   ").is_empty());
    }

    #[test]
    fn cache_round_trip_and_stale_cache_is_ignored() {
        let (tmp, index) = takeout();
        let dir = scan(&index);
        let cache_dir = tmp.path().join("cache");
        std::fs::create_dir_all(&cache_dir).expect("mkdir");
        assert_eq!(load_cache(&cache_dir, 1), None);
        write_cache(&cache_dir, &dir).expect("write");
        assert_eq!(entries(&cache_dir), vec![CACHE_FILE.to_string()]);
        assert_eq!(load_cache(&cache_dir, 1), Some(dir.clone()));
        assert_eq!(load_cache(&cache_dir, 2), None);
        std::fs::write(cache_dir.join(CACHE_FILE), b"{ not json").expect("corrupt");
        assert_eq!(load_cache(&cache_dir, 1), None);
    }

    /// Names of the entries of `dir`, sorted.
    fn entries(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .expect("read dir")
            .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn concurrent_cache_writes_leave_one_whole_file() {
        let (tmp, index) = takeout();
        let dir = scan(&index);
        let cache_dir = tmp.path().join("cache");
        std::fs::create_dir_all(&cache_dir).expect("mkdir");
        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| {
                    for _ in 0..5 {
                        write_cache(&cache_dir, &dir).expect("write");
                    }
                });
            }
        });
        assert_eq!(entries(&cache_dir), vec![CACHE_FILE.to_string()]);
        assert_eq!(load_cache(&cache_dir, 1), Some(dir.clone()));
    }

    #[test]
    fn sort_and_order_serialize_in_snake_case() {
        assert_eq!(
            serde_json::to_string(&PeopleSort::Attachments).expect("json"),
            "\"attachments\""
        );
        assert_eq!(
            serde_json::from_str::<PeopleOrder>("\"asc\"").expect("json"),
            PeopleOrder::Asc
        );
        let empty: PeopleFilter = serde_json::from_str("{}").expect("json");
        assert_eq!(empty, PeopleFilter::default());
    }

    /// Generated mbox of `count` messages: 200 senders, 3 recipients each.
    fn generated_mbox(count: usize) -> Vec<u8> {
        let mut out = String::new();
        for i in 0..count {
            let sender = i % 200;
            let day = 1 + i % 28;
            out.push_str(&format!(
                "From sender{sender}@gen.example Mon Jan  1 00:00:00 2024\n\
                 From: Sender {sender} <sender{sender}@gen.example>\n\
                 To: r{a}@gen.example, r{b}@gen.example, r{c}@gen.example\n\
                 Subject: Generated message {i}\n\
                 Date: Mon, {day} Jan 2024 10:00:00 +0000\n\
                 Message-ID: <m{i}@gen.example>\n\
                 \n\
                 Body of the generated message number {i}, with a few words to index.\n\
                 \n",
                a = i % 37,
                b = (i + 11) % 37,
                c = (i + 23) % 37,
            ));
        }
        out.into_bytes()
    }

    #[test]
    #[ignore = "performance measure, run with --ignored"]
    fn scan_of_20_000_messages_is_fast() {
        let tmp = tempfile::TempDir::new().expect("tempdir");
        let mbox = tmp.path().join("generated.mbox");
        std::fs::write(&mbox, generated_mbox(20_000)).expect("write");
        let (_idx, index) = index_mbox(&mbox);
        let started = std::time::Instant::now();
        let dir = scan(&index);
        let elapsed = started.elapsed();
        println!(
            "people scan of {} messages ({} people): {elapsed:?}",
            dir.messages,
            dir.people.len()
        );
        assert_eq!(dir.messages, 20_000);
        assert_eq!(dir.people.len(), 237);
        if !cfg!(debug_assertions) {
            assert!(elapsed < std::time::Duration::from_secs(2), "{elapsed:?}");
        }
    }
}
