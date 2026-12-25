//! Statistics of the messages matching a query (v0.6): counts by sender, sender domain, month,
//! label or weekday, read from the fast fields (no stored document is loaded).

use std::collections::HashMap;

use chrono::{DateTime, Datelike, NaiveDateTime, TimeZone};
use serde::{Deserialize, Serialize};
use tantivy::collector::{Collector, SegmentCollector};
use tantivy::columnar::{Column, StrColumn};
use tantivy::fastfield::FacetReader;
use tantivy::schema::Facet;
use tantivy::{DocId, Score, SegmentOrdinal, SegmentReader};

use super::MailboxIndex;
use super::schema::{F_DATE, F_FROM_ADDR, F_FROM_DOMAIN, F_LABEL_FACET};
use super::search::Translator;
use crate::error::Result;
use crate::query::{DateZone, Query, Warning, merge_warnings};

/// Default number of buckets of [`MailboxIndex::statistics`].
pub const DEFAULT_STATS_LIMIT: usize = 20;
/// Maximum number of buckets of [`MailboxIndex::statistics`].
pub const MAX_STATS_LIMIT: usize = 100;

/// Grouping of [`MailboxIndex::statistics`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GroupBy {
    /// Sender address (lowercase). A message with several `From` addresses counts for each.
    Sender,
    /// Sender domain (lowercase, after the last `@`).
    Domain,
    /// Month of the date, `YYYY-MM`, in the time zone given to [`MailboxIndex::statistics`]
    /// (the zone of the `after:` / `before:` bounds, so that a month bucket and the filter of
    /// that month count the same messages).
    Month,
    /// Gmail label (case preserved). A message counts once for each of its labels.
    Label,
    /// Day of the week of the date, in the same time zone: `1` (Monday) to `7` (Sunday).
    Weekday,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatsBucket {
    pub key: String,
    pub count: u64,
}

/// Result of [`MailboxIndex::statistics`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stats {
    pub group_by: GroupBy,
    /// Number of messages matching the query.
    pub total: u64,
    /// At most `limit` buckets. `sender`, `domain`, `label`: by descending count, then key.
    /// `month`: chronological, the most recent `limit` months. `weekday`: `1` (Monday) to `7`
    /// (Sunday), days without messages left out.
    pub buckets: Vec<StatsBucket>,
    /// Number of distinct keys before the `limit` cut.
    pub distinct: u64,
    /// Matching messages without a value for the grouping (no sender address, unknown date,
    /// no label).
    pub missing: u64,
    /// Parser and translation warnings (`SearchResponse.warnings`).
    pub warnings: Vec<Warning>,
}

impl MailboxIndex {
    /// Counts of the messages matching `query` grouped by `group_by`; `limit` is clamped to
    /// `1..=MAX_STATS_LIMIT`. Months and weekdays are those of `zone`: pass the zone `query`
    /// was parsed with. `tag:` and `folder:` must be resolved first (as for
    /// [`MailboxIndex::search`]).
    pub fn statistics(
        &self,
        query: &Query,
        group_by: GroupBy,
        limit: usize,
        zone: DateZone,
    ) -> Result<Stats> {
        let limit = limit.clamp(1, MAX_STATS_LIMIT);
        let searcher = self.reader.searcher();
        let mut translator = Translator::new(&searcher, &self.fields);
        let tquery = translator.translate(&query.root)?;
        let tally = searcher.search(&*tquery, &StatsCollector { group_by, zone })?;
        let mut buckets: Vec<StatsBucket> = tally
            .counts
            .into_iter()
            .map(|(key, count)| StatsBucket { key, count })
            .collect();
        let distinct = buckets.len() as u64;
        match group_by {
            GroupBy::Sender | GroupBy::Domain | GroupBy::Label => {
                buckets.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.key.cmp(&b.key)));
                buckets.truncate(limit);
            }
            GroupBy::Month => {
                buckets.sort_by(|a, b| a.key.cmp(&b.key));
                let excess = buckets.len().saturating_sub(limit);
                buckets.drain(..excess);
            }
            GroupBy::Weekday => {
                buckets.sort_by(|a, b| a.key.cmp(&b.key));
                buckets.truncate(limit);
            }
        }
        Ok(Stats {
            group_by,
            total: tally.total,
            buckets,
            distinct,
            missing: tally.missing,
            warnings: merge_warnings(&query.warnings, translator.warnings()),
        })
    }
}

/// Date and time of a timestamp in `zone`; `None` for an unknown (0) or out-of-range date.
fn zoned(timestamp: i64, zone: DateZone) -> Option<NaiveDateTime> {
    if timestamp == 0 {
        return None;
    }
    match zone {
        DateZone::Fixed(offset) => {
            DateTime::from_timestamp(timestamp.checked_add(i64::from(offset))?, 0)
                .map(|d| d.naive_utc())
        }
        DateZone::Local => chrono::Local
            .timestamp_opt(timestamp, 0)
            .single()
            .map(|d| d.naive_local()),
    }
}

/// `YYYY-MM` of a timestamp in `zone`.
fn month_key(timestamp: i64, zone: DateZone) -> Option<String> {
    let date = zoned(timestamp, zone)?;
    Some(format!("{:04}-{:02}", date.year(), date.month()))
}

fn weekday_key(timestamp: i64, zone: DateZone) -> Option<String> {
    let date = zoned(timestamp, zone)?;
    Some(date.weekday().number_from_monday().to_string())
}

#[derive(Debug, Default)]
struct Tally {
    counts: HashMap<String, u64>,
    total: u64,
    missing: u64,
}

impl Tally {
    fn merge(&mut self, other: Tally) {
        self.total += other.total;
        self.missing += other.missing;
        for (key, count) in other.counts {
            *self.counts.entry(key).or_insert(0) += count;
        }
    }
}

struct StatsCollector {
    group_by: GroupBy,
    zone: DateZone,
}

enum Source {
    Str(StrColumn),
    Facet(FacetReader),
    Date(Column<i64>),
}

struct StatsSegmentCollector {
    group_by: GroupBy,
    zone: DateZone,
    /// `None`: no document of the segment has a value (no column), every hit is "missing".
    source: Option<Source>,
    /// Ordinal (string and facet columns) → count.
    ord_counts: HashMap<u64, u64>,
    /// Month or weekday key → count.
    date_counts: HashMap<String, u64>,
    total: u64,
    missing: u64,
    scratch: Vec<u64>,
}

impl Collector for StatsCollector {
    type Fruit = Tally;
    type Child = StatsSegmentCollector;

    fn for_segment(
        &self,
        _segment_local_id: SegmentOrdinal,
        segment: &SegmentReader,
    ) -> tantivy::Result<StatsSegmentCollector> {
        let fast = segment.fast_fields();
        let source = match self.group_by {
            GroupBy::Sender => fast.str(F_FROM_ADDR)?.map(Source::Str),
            GroupBy::Domain => fast.str(F_FROM_DOMAIN)?.map(Source::Str),
            GroupBy::Label => fast
                .str(F_LABEL_FACET)?
                .map(|column| Source::Facet(FacetReader::new(column))),
            GroupBy::Month | GroupBy::Weekday => Some(Source::Date(fast.i64(F_DATE)?)),
        };
        Ok(StatsSegmentCollector {
            group_by: self.group_by,
            zone: self.zone,
            source,
            ord_counts: HashMap::new(),
            date_counts: HashMap::new(),
            total: 0,
            missing: 0,
            scratch: Vec::new(),
        })
    }

    fn requires_scoring(&self) -> bool {
        false
    }

    fn merge_fruits(&self, fruits: Vec<Tally>) -> tantivy::Result<Tally> {
        let mut out = Tally::default();
        for fruit in fruits {
            out.merge(fruit);
        }
        Ok(out)
    }
}

impl SegmentCollector for StatsSegmentCollector {
    type Fruit = Tally;

    fn collect(&mut self, doc: DocId, _score: Score) {
        self.total += 1;
        self.scratch.clear();
        match &self.source {
            None => {}
            Some(Source::Str(column)) => self.scratch.extend(column.ords().values_for_doc(doc)),
            Some(Source::Facet(reader)) => self.scratch.extend(reader.facet_ords(doc)),
            Some(Source::Date(column)) => {
                let key = column.first(doc).and_then(|ts| match self.group_by {
                    GroupBy::Weekday => weekday_key(ts, self.zone),
                    _ => month_key(ts, self.zone),
                });
                match key {
                    Some(key) => *self.date_counts.entry(key).or_insert(0) += 1,
                    None => self.missing += 1,
                }
                return;
            }
        }
        self.scratch.sort_unstable();
        self.scratch.dedup();
        if self.scratch.is_empty() {
            self.missing += 1;
        }
        for ord in &self.scratch {
            *self.ord_counts.entry(*ord).or_insert(0) += 1;
        }
    }

    fn harvest(self) -> Tally {
        let mut counts = self.date_counts;
        match &self.source {
            Some(Source::Str(column)) => {
                let mut buffer = String::new();
                for (ord, count) in &self.ord_counts {
                    match column.ord_to_str(*ord, &mut buffer) {
                        Ok(true) => *counts.entry(buffer.clone()).or_insert(0) += count,
                        Ok(false) => log::warn!("statistics: ordinal {ord} not found"),
                        Err(e) => log::warn!("statistics: cannot read ordinal {ord}: {e}"),
                    }
                }
            }
            Some(Source::Facet(reader)) => {
                let mut facet = Facet::root();
                for (ord, count) in &self.ord_counts {
                    match reader.facet_from_ord(*ord, &mut facet) {
                        Ok(()) => {
                            if let Some(label) = facet.to_path().last() {
                                *counts.entry((*label).to_string()).or_insert(0) += count;
                            }
                        }
                        Err(e) => log::warn!("statistics: cannot read label {ord}: {e}"),
                    }
                }
            }
            _ => {}
        }
        Tally {
            counts,
            total: self.total,
            missing: self.missing,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::attachment_tests::{ctx, index_of, sender};
    use crate::mbox::ParsedMessage;
    use crate::query::parse_with;

    fn message(from: &str, date: Option<i64>, labels: &[&str], subject: &str) -> ParsedMessage {
        ParsedMessage {
            from: sender(from),
            date,
            labels: labels.iter().map(|l| l.to_string()).collect(),
            subject: Some(subject.to_string()),
            ..ParsedMessage::default()
        }
    }

    // 2024-01-15 (Monday), 2024-01-20 (Saturday), 2024-02-01 (Thursday), 2024-03-04 (Monday).
    const JAN_15: i64 = 1_705_320_000;
    const JAN_20: i64 = 1_705_752_000;
    const FEB_01: i64 = 1_706_788_800;
    const MAR_04: i64 = 1_709_553_600;

    fn fixture() -> (tempfile::TempDir, MailboxIndex) {
        index_of(vec![
            message(
                "alice@corp.example",
                Some(JAN_15),
                &["Inbox", "Work"],
                "report one",
            ),
            message("Alice@Corp.Example", Some(JAN_20), &["Inbox"], "report two"),
            message("bob@other.example", Some(FEB_01), &["Work"], "report three"),
            message("carol@corp.example", Some(MAR_04), &[], "lunch"),
            ParsedMessage {
                subject: Some("report without sender or date".into()),
                ..ParsedMessage::default()
            },
        ])
    }

    fn stats(index: &MailboxIndex, query: &str, group_by: GroupBy, limit: usize) -> Stats {
        index
            .statistics(&parse_with(query, &ctx()), group_by, limit, ctx().zone)
            .expect("statistics")
    }

    fn pairs(stats: &Stats) -> Vec<(&str, u64)> {
        stats
            .buckets
            .iter()
            .map(|b| (b.key.as_str(), b.count))
            .collect()
    }

    #[test]
    fn by_sender_and_domain() {
        let (_dir, index) = fixture();
        let s = stats(&index, "", GroupBy::Sender, 20);
        assert_eq!(s.total, 5);
        assert_eq!(s.missing, 1);
        assert_eq!(s.distinct, 3);
        assert_eq!(
            pairs(&s),
            vec![
                ("alice@corp.example", 2),
                ("bob@other.example", 1),
                ("carol@corp.example", 1)
            ]
        );
        let s = stats(&index, "report", GroupBy::Domain, 20);
        assert_eq!(s.total, 4);
        assert_eq!(pairs(&s), vec![("corp.example", 2), ("other.example", 1)]);
        assert_eq!(s.missing, 1);
    }

    #[test]
    fn by_month_is_chronological_and_keeps_the_most_recent() {
        let (_dir, index) = fixture();
        let s = stats(&index, "", GroupBy::Month, 20);
        assert_eq!(
            pairs(&s),
            vec![("2024-01", 2), ("2024-02", 1), ("2024-03", 1)]
        );
        assert_eq!(s.missing, 1);
        let s = stats(&index, "", GroupBy::Month, 2);
        assert_eq!(pairs(&s), vec![("2024-02", 1), ("2024-03", 1)]);
        assert_eq!(s.distinct, 3);
    }

    #[test]
    fn months_follow_the_zone_of_the_date_filters() {
        // 2024-03-31 23:30 UTC is in April at UTC+1.
        let late_march = 1_711_927_800;
        let (_dir, index) = index_of(vec![message(
            "a@x.example",
            Some(late_march),
            &[],
            "kumquat",
        )]);
        let month = |zone: DateZone| {
            let s = index
                .statistics(&parse_with("kumquat", &ctx()), GroupBy::Month, 20, zone)
                .expect("statistics");
            pairs(&s)
                .iter()
                .map(|(k, c)| (k.to_string(), *c))
                .collect::<Vec<_>>()
        };
        assert_eq!(month(DateZone::Fixed(0)), vec![("2024-03".to_string(), 1)]);
        assert_eq!(
            month(DateZone::Fixed(3600)),
            vec![("2024-04".to_string(), 1)]
        );
        // The month filter of the same zone finds the same message.
        let plus_one = crate::query::ParseContext {
            now: 1_800_000_000,
            zone: DateZone::Fixed(3600),
        };
        let april = parse_with("kumquat after:2024/04/01 before:2024/05/01", &plus_one);
        let found = index
            .statistics(&april, GroupBy::Month, 20, plus_one.zone)
            .expect("statistics");
        assert_eq!(found.total, 1);
        let s = index
            .statistics(
                &parse_with("kumquat", &ctx()),
                GroupBy::Weekday,
                20,
                DateZone::Fixed(3600),
            )
            .expect("statistics");
        // Sunday 31 March in UTC, Monday 1 April at UTC+1.
        assert_eq!(pairs(&s), vec![("1", 1)]);
    }

    #[test]
    fn by_label_and_weekday() {
        let (_dir, index) = fixture();
        let s = stats(&index, "", GroupBy::Label, 20);
        assert_eq!(pairs(&s), vec![("Inbox", 2), ("Work", 2)]);
        assert_eq!(s.missing, 2);
        let s = stats(&index, "", GroupBy::Weekday, 20);
        assert_eq!(pairs(&s), vec![("1", 2), ("4", 1), ("6", 1)]);
    }

    #[test]
    fn limit_is_clamped_and_warnings_are_returned() {
        let (_dir, index) = fixture();
        assert_eq!(stats(&index, "", GroupBy::Sender, 0).buckets.len(), 1);
        assert_eq!(stats(&index, "", GroupBy::Sender, 1_000).buckets.len(), 3);
        let s = stats(&index, "report (", GroupBy::Sender, 20);
        assert!(!s.warnings.is_empty());
        let s = stats(&index, "nomatch", GroupBy::Label, 20);
        assert_eq!((s.total, s.buckets.len(), s.missing), (0, 0, 0));
    }

    #[test]
    fn group_by_serializes_in_snake_case() {
        assert_eq!(
            serde_json::to_string(&GroupBy::Weekday).expect("json"),
            "\"weekday\""
        );
        assert_eq!(
            serde_json::from_str::<GroupBy>("\"domain\"").expect("json"),
            GroupBy::Domain
        );
    }
}
