//! Bounded reading of zip packages (Office Open XML, OpenDocument).

use std::io::{Cursor, Read};

use zip::ZipArchive;

use super::ReadError;

/// Maximum number of entries of a package (beyond: not read).
const MAX_ENTRIES: usize = 20_000;
/// Maximum decompressed size of one entry.
const MAX_ENTRY_BYTES: u64 = 64 * 1024 * 1024;
/// Maximum decompressed size of all the entries read from one package (zip bomb guard).
const MAX_TOTAL_BYTES: u64 = 128 * 1024 * 1024;

/// Zip package opened in memory, with a decompression budget.
pub(crate) struct Package<'a> {
    archive: ZipArchive<Cursor<&'a [u8]>>,
    budget: u64,
    /// An entry was cut by a size bound.
    cut: bool,
}

impl<'a> Package<'a> {
    pub(crate) fn open(bytes: &'a [u8]) -> Result<Self, ReadError> {
        let archive = ZipArchive::new(Cursor::new(bytes))?;
        if archive.len() > MAX_ENTRIES {
            return Err(ReadError(format!("{} zip entries", archive.len())));
        }
        Ok(Package {
            archive,
            budget: MAX_TOTAL_BYTES,
            cut: false,
        })
    }

    pub(crate) fn contains(&self, name: &str) -> bool {
        self.archive.index_for_name(name).is_some()
    }

    /// Entry names, in archive order.
    pub(crate) fn names(&self) -> Vec<String> {
        // A name zip 9 cannot decode is left out: it could not be opened by name anyway.
        self.archive.file_names().filter_map(Result::ok).map(|n| n.into_owned()).collect()
    }

    /// Decompressed content of `name` (at most [`MAX_ENTRY_BYTES`] and the remaining budget);
    /// `None` if it is missing, encrypted or unreadable.
    pub(crate) fn read(&mut self, name: &str) -> Option<Vec<u8>> {
        if self.budget == 0 {
            self.cut = true;
            return None;
        }
        let limit = MAX_ENTRY_BYTES.min(self.budget);
        let entry = match self.archive.by_name(name) {
            Ok(entry) => entry,
            Err(e) => {
                log::debug!("zip entry {name} unreadable: {e}");
                return None;
            }
        };
        let mut out = Vec::new();
        // One byte past the limit tells a cut entry from one of exactly `limit` bytes.
        let mut reader = entry.take(limit.saturating_add(1));
        if let Err(e) = reader.read_to_end(&mut out) {
            log::debug!("zip entry {name} unreadable: {e}");
            if out.is_empty() {
                return None;
            }
        }
        let len = out.len() as u64;
        if len > limit {
            self.cut = true;
            out.truncate(usize::try_from(limit).unwrap_or(usize::MAX));
        }
        self.budget = self.budget.saturating_sub(len.min(limit));
        Some(out)
    }

    /// `true` if a size bound cut an entry or stopped reading.
    pub(crate) fn was_cut(&self) -> bool {
        self.cut
    }
}

/// Number in the name of a numbered part (`ppt/slides/slide12.xml` → 12), to read parts in
/// their natural order.
pub(crate) fn part_number(name: &str, prefix: &str, suffix: &str) -> Option<u32> {
    name.strip_prefix(prefix)?
        .strip_suffix(suffix)?
        .parse()
        .ok()
}

/// Names of `names` matching `prefix<number>suffix`, sorted by number.
pub(crate) fn numbered_parts(names: &[String], prefix: &str, suffix: &str) -> Vec<String> {
    let mut parts: Vec<(u32, &String)> = names
        .iter()
        .filter_map(|n| part_number(n, prefix, suffix).map(|k| (k, n)))
        .collect();
    parts.sort();
    parts.into_iter().map(|(_, n)| n.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbered_parts_are_sorted_numerically() {
        let names: Vec<String> = [
            "ppt/slides/slide10.xml",
            "ppt/slides/slide2.xml",
            "ppt/slides/_rels/slide1.xml.rels",
            "ppt/slides/slide1.xml",
            "ppt/slides/slideX.xml",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        assert_eq!(
            numbered_parts(&names, "ppt/slides/slide", ".xml"),
            vec![
                "ppt/slides/slide1.xml",
                "ppt/slides/slide2.xml",
                "ppt/slides/slide10.xml"
            ]
        );
    }

    #[test]
    fn garbage_is_not_a_package() {
        assert!(Package::open(b"PK\x03\x04not a zip").is_err());
        assert!(Package::open(b"").is_err());
    }
}
