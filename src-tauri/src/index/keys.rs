//! Mapping between `id` and annotation key (`message_key`), read from the fast fields:
//! no stored document is loaded, even for hundreds of thousands of messages.

use std::collections::HashMap;

use tantivy::collector::{Collector, SegmentCollector};
use tantivy::columnar::{Column, StrColumn};
use tantivy::{DocId, Score, SegmentOrdinal, SegmentReader, TantivyError};

use super::schema::{F_ID, F_MESSAGE_KEY};

/// Collects `(id, key)` for every matching document (unspecified order).
pub struct KeyCollector;

pub struct KeySegmentCollector {
    ids: Column<u64>,
    keys: StrColumn,
    /// `(id, ordinal of the key in the segment dictionary)`.
    hits: Vec<(u64, u64)>,
}

impl Collector for KeyCollector {
    type Fruit = Vec<(u64, String)>;
    type Child = KeySegmentCollector;

    fn for_segment(
        &self,
        _segment_local_id: SegmentOrdinal,
        segment: &SegmentReader,
    ) -> tantivy::Result<KeySegmentCollector> {
        let fast = segment.fast_fields();
        let ids = fast.u64(F_ID)?;
        let keys = fast.str(F_MESSAGE_KEY)?.ok_or_else(|| {
            TantivyError::SchemaError(format!("fast field `{F_MESSAGE_KEY}` missing"))
        })?;
        Ok(KeySegmentCollector {
            ids,
            keys,
            hits: Vec::new(),
        })
    }

    fn requires_scoring(&self) -> bool {
        false
    }

    fn merge_fruits(&self, fruits: Vec<Vec<(u64, String)>>) -> tantivy::Result<Self::Fruit> {
        let total = fruits.iter().map(Vec::len).sum();
        let mut out = Vec::with_capacity(total);
        for fruit in fruits {
            out.extend(fruit);
        }
        Ok(out)
    }
}

impl SegmentCollector for KeySegmentCollector {
    type Fruit = Vec<(u64, String)>;

    fn collect(&mut self, doc: DocId, _score: Score) {
        if let (Some(id), Some(ord)) = (self.ids.first(doc), self.keys.ords().first(doc)) {
            self.hits.push((id, ord));
        }
    }

    fn harvest(self) -> Vec<(u64, String)> {
        let names = ord_names(&self.keys, &self.hits);
        self.hits
            .into_iter()
            .filter_map(|(id, ord)| names.get(&ord).map(|key| (id, key.clone())))
            .collect()
    }
}

/// Text of the ordinals referenced by `hits` (one sorted pass over the dictionary; falls back
/// to one ordinal at a time if the dictionary is inconsistent).
fn ord_names(keys: &StrColumn, hits: &[(u64, u64)]) -> HashMap<u64, String> {
    let mut ords: Vec<u64> = hits.iter().map(|(_, ord)| *ord).collect();
    ords.sort_unstable();
    ords.dedup();
    let mut names = HashMap::with_capacity(ords.len());
    let mut found = Vec::with_capacity(ords.len());
    let complete = keys
        .dictionary()
        .sorted_ords_to_term_cb(&ords, |bytes| {
            found.push(String::from_utf8_lossy(bytes).into_owned());
        })
        .unwrap_or(false);
    if complete && found.len() == ords.len() {
        names.extend(ords.into_iter().zip(found));
        return names;
    }
    let mut buffer = String::new();
    for ord in ords {
        match keys.ord_to_str(ord, &mut buffer) {
            Ok(true) => {
                names.insert(ord, buffer.clone());
            }
            Ok(false) => log::warn!("annotation key not found (ordinal {ord})"),
            Err(e) => log::warn!("cannot read annotation key {ord}: {e}"),
        }
    }
    names
}
