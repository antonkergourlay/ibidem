//! What a small model rewrites in a reference, put back as the text has it: an abbreviation that
//! it spells out (often wrong: `Ann.` is not `Annuaire`), a date that loses its day.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use regex::Regex;

/// `Ann. Ponts`, `Bull. de la Soc`: a word cut short, then the next word with a capital.
static CUT: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r"\b(\p{Lu}\p{L}{1,5}\.)\s+((?:\p{Ll}+\s+){0,2})(\p{Lu}\p{L}+)").ok()
});
/// The same with the word whole: `Annales des Ponts`.
static WHOLE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r"\b(\p{Lu}\p{L}{3,})\s+((?:(?:de|des|du|la|le|les|et|of|the)\s+|[dl]['’]){0,3})(\p{Lu}\p{L}+)")
        .ok()
});
const MONTHS: &str = "janvier|février|mars|avril|mai|juin|juillet|août|septembre|octobre|novembre|\
    décembre|january|february|march|april|may|june|july|august|september|october|november|december";
static DATE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(&format!(
        r"(?i)(?:\b(\d{{1,2}}(?:er)?|de|en|of|in)\s+)?\b({MONTHS})\s+(\d{{4}})\b"
    ))
    .ok()
});

fn whole_words(text: &str) -> HashSet<&str> {
    text.split(|c: char| !c.is_alphanumeric()).collect()
}

/// `text`, with the abbreviations and the dates of `source`.
pub(super) fn as_written(text: &str, source: &str) -> String {
    let (Some(cut), Some(whole), Some(date)) = (&*CUT, &*WHOLE, &*DATE) else {
        return text.to_string();
    };
    // The word after an abbreviation tells which one it was.
    let mut short: HashMap<&str, HashSet<&str>> = HashMap::new();
    for found in cut.captures_iter(source) {
        let (_, [word, _, next]) = found.extract();
        short.entry(next).or_default().insert(word);
    }
    let known = whole_words(source);
    let text = whole.replace_all(text, |found: &regex::Captures| {
        let (all, [word, _, next]) = found.extract();
        match short.get(next) {
            Some(words) if words.len() == 1 && !known.contains(word) => {
                let word = words.iter().next().copied().unwrap_or(word);
                format!("{word} {next}")
            }
            _ => all.to_string(),
        }
    });
    // Days of each month, none for a date that the text also gives without its day.
    let mut days: HashMap<(String, &str), HashSet<Option<&str>>> = HashMap::new();
    let is_day = |word: &str| word.starts_with(|c: char| c.is_ascii_digit());
    for found in date.captures_iter(source) {
        if let (Some(month), Some(year)) = (found.get(2), found.get(3)) {
            let day = found.get(1).map(|d| d.as_str()).filter(|d| is_day(d));
            let month = (month.as_str().to_lowercase(), year.as_str());
            days.entry(month).or_default().insert(day);
        }
    }
    let dated = date.replace_all(&text, |found: &regex::Captures| {
        let part = |n: usize| found.get(n).map_or("", |m| m.as_str());
        let (before, month, year) = (part(1), part(2), part(3));
        let key = (month.to_lowercase(), year);
        let day = days.get(&key).filter(|days| days.len() == 1);
        match day.and_then(|days| days.iter().next().copied().flatten()) {
            Some(day) if !is_day(before) => {
                let before = match before.to_lowercase().as_str() {
                    "de" => "du ",
                    "en" => "le ",
                    "in" => "on ",
                    "of" => "of ",
                    _ => "",
                };
                format!("{before}{day} {month} {year}")
            }
            _ => part(0).to_string(),
        }
    });
    dated.into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_abbreviation_and_a_whole_date_are_put_back() {
        let source = "Ann. Ponts et Ch., 12 novembre 1888, p. 641. Bull. de la Société. Le pont de \
                      Tours ouvre en mai 1890, essais le 3 mai 1890. Revue Ponts neufs.";
        for (said, right) in [
            (
                "L'Annuaire Ponts et Ch. de novembre 1888 (p. 641).",
                "L'Ann. Ponts et Ch. du 12 novembre 1888 (p. 641).",
            ),
            (
                "Les Archives des Ponts et Ch., novembre 1888.",
                "Les Ann. Ponts et Ch., 12 novembre 1888.",
            ),
            (
                "Article paru en novembre 1888.",
                "Article paru le 12 novembre 1888.",
            ),
            // nothing to put back
            (
                "Le 12 novembre 1888, Ann. Ponts et Ch.",
                "Le 12 novembre 1888, Ann. Ponts et Ch.",
            ),
            ("Essais en mai 1890.", "Essais en mai 1890."),
            ("Revue Ponts neufs.", "Revue Ponts neufs."),
            ("Paul Moreau à Tours.", "Paul Moreau à Tours."),
        ] {
            assert_eq!(as_written(said, source), right);
        }
    }
}
