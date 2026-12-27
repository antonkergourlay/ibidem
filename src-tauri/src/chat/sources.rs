//! The email behind each sentence of a summary.
//!
//! The model gives a reference after what it writes (`[M12]`), but a small one takes the wrong
//! email, or makes a number up. So every sentence is compared with the emails that the model had
//! before it: a reference stays when that email holds what the sentence says, another email takes
//! its place when it clearly fits better, and a sentence that fits none is left without one.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::LazyLock;

use regex::Regex;

/// Shortest word that tells something, and how much of a word counts (its ending changes from the
/// email to the summary).
const MIN_WORD: usize = 4;
const STEM: usize = 6;
/// Part of what the sentence says that its email must hold, compared with the best email.
const KEPT: f64 = 0.6;
/// The same for an email that the model did not name, out of the whole sentence.
const FOUND: f64 = 0.5;
/// Words in common needed for that.
const FOUND_WORDS: usize = 3;
/// How close to the best email the one of the sentence before must be to stay the source.
const SAME: f64 = 0.8;

/// `[M3]`, `[M3, M12]`, `(M3 et M4)`, `([M3])`, `[3]`.
static REFS: LazyLock<Option<Regex>> = LazyLock::new(|| {
    let list = r"M\s?\d+(?:\s*[,;&-]?\s*(?:et\s+|and\s+)?M?\s?\d+)*";
    Regex::new(&format!(
        r"(?i)\s*(?:\[\s*{list}\s*\]|\(\s*\[\s*{list}\s*\]\s*\)|\(\s*{list}\s*\)|\[\s*\d+(?:\s*[,;]\s*\d+)*\s*\])"
    ))
    .ok()
});

/// `M2 - `, `**[M2] : ` at the start of a line.
static LABEL: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"^(\s*(?:[-*•#]+\s+)?(?:\*\*)?)\[?M\d+\]?\s*[-–—:]\s+").ok());

fn numbers(reference: &str) -> Vec<usize> {
    reference
        .split(|c: char| !c.is_ascii_digit())
        .filter_map(|n| n.parse().ok())
        .collect()
}

/// The references of a text, as [`check`] writes them.
pub(super) fn cited(text: &str) -> BTreeSet<usize> {
    let refs = REFS.as_ref().map(|r| r.find_iter(text));
    refs.into_iter()
        .flatten()
        .flat_map(|m| numbers(m.as_str()))
        .collect()
}

/// A line without its references.
pub(super) fn without(text: &str) -> String {
    match REFS.as_ref() {
        Some(refs) => refs.replace_all(text, "").trim().to_string(),
        None => text.to_string(),
    }
}

/// The words of a text that tell something: the figures, and the start of the long words.
pub(super) fn words(text: &str) -> HashSet<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.starts_with(|c: char| c.is_ascii_digit()) || w.chars().count() >= MIN_WORD)
        .map(|w| w.to_lowercase().chars().take(STEM).collect())
        .collect()
}

pub(super) fn is_figure(word: &str) -> bool {
    word.len() >= 2 && word.chars().all(|c| c.is_ascii_digit())
}

/// The emails of one part, ready to be compared.
pub(super) struct Emails {
    /// Number of the email, its words.
    list: Vec<(usize, HashSet<String>)>,
    /// How much a word tells: more when few emails have it.
    weight: HashMap<String, f64>,
}

impl Emails {
    pub(super) fn new<'a>(emails: impl Iterator<Item = (usize, &'a str)>) -> Self {
        let mut list: Vec<(usize, HashSet<String>)> = Vec::new();
        for (n, text) in emails {
            // An email and its attached files can share a number: one source.
            match list.iter_mut().find(|(known, _)| *known == n) {
                Some((_, all)) => all.extend(words(text)),
                None => list.push((n, words(text))),
            }
        }
        let mut count: HashMap<String, usize> = HashMap::new();
        for word in list.iter().flat_map(|(_, words)| words) {
            *count.entry(word.clone()).or_default() += 1;
        }
        let all = list.len() as f64;
        let weight = count
            .into_iter()
            .map(|(word, n)| {
                let rare = (1.0 + all / n as f64).ln();
                let weight = if is_figure(&word) { rare * 2.0 } else { rare };
                (word, weight)
            })
            .collect();
        Emails { list, weight }
    }

    /// The emails that a sentence comes from, given those that the model named, and the one of the
    /// sentence before.
    fn behind(&self, sentence: &str, named: &[usize], before: Option<usize>) -> Vec<usize> {
        let said: Vec<(String, f64)> = words(sentence)
            .into_iter()
            .filter_map(|w| self.weight.get(&w).map(|k| (w, *k)))
            .collect();
        let whole: f64 = said.iter().map(|(_, k)| k).sum();
        // number, part of the sentence that the email holds, words in common
        let fits: Vec<(usize, f64, usize)> = self
            .list
            .iter()
            .map(|(n, words)| {
                let common = said.iter().filter(|(w, _)| words.contains(w));
                let (sum, count) = common.fold((0.0, 0), |(s, c), (_, k)| (s + k, c + 1));
                (*n, if whole > 0.0 { sum / whole } else { 0.0 }, count)
            })
            .collect();
        let named: Vec<usize> = named
            .iter()
            .copied()
            .filter(|n| self.list.iter().any(|(known, _)| known == n))
            .collect();
        let Some(best) = fits.iter().copied().max_by(|a, b| a.1.total_cmp(&b.1)) else {
            return Vec::new();
        };
        if best.2 == 0 {
            // Nothing to compare (« Vous êtes d'accord. »): the model is the only one to know.
            return named;
        }
        let mut kept: Vec<usize> = fits
            .iter()
            // Of several emails named, each holds a part of the sentence only.
            .filter(|(n, fit, _)| named.contains(n) && *fit * (named.len() as f64) >= best.1 * KEPT)
            .map(|(n, ..)| *n)
            .collect();
        if kept.is_empty() && best.1 >= FOUND && best.2 >= FOUND_WORDS {
            // As good as the best: the text goes on about the same email.
            let same = fits
                .iter()
                .find(|(n, fit, _)| Some(*n) == before && *fit >= best.1 * SAME);
            kept.push(same.map_or(best.0, |(n, ..)| *n));
        }
        // A figure that only another email has: the sentence comes from it too.
        for (word, _) in said.iter().filter(|(w, _)| is_figure(w)) {
            let mut with = self.list.iter().filter(|(_, words)| words.contains(word));
            if let (Some((n, _)), None) = (with.next(), with.next())
                && !kept.is_empty()
                && !kept.contains(n)
            {
                kept.push(*n);
            }
        }
        kept.sort_unstable();
        kept
    }

    /// The line with the references that hold, one group at the end of each sentence.
    pub(super) fn check(&self, line: &str) -> String {
        let Some(refs) = REFS.as_ref() else {
            return line.to_string();
        };
        let mut out = String::new();
        let mut from = 0;
        let mut before = None;
        // What a reference is about ends where it is written.
        let ends = refs
            .find_iter(line)
            .map(|m| (m.start(), m.end(), numbers(m.as_str())));
        let ends: Vec<(usize, usize, Vec<usize>)> =
            ends.chain([(line.len(), line.len(), Vec::new())]).collect();
        for (start, end, named) in ends {
            let said = line.get(from..start).unwrap_or("");
            from = end;
            let pieces = sentences(said);
            let last = pieces.len().saturating_sub(1);
            for (i, piece) in pieces.iter().enumerate() {
                // The mark after a reference ends the sentence before it.
                if !piece.chars().any(char::is_alphanumeric) {
                    if !out.ends_with(['.', '!', '?', '…']) {
                        out.push_str(piece.trim_end());
                    }
                    if piece.ends_with(' ') {
                        out.push(' ');
                    }
                    continue;
                }
                let named: &[usize] = if i == last { &named } else { &[] };
                let behind = self.behind(piece, named, before);
                before = behind.last().copied().or(before);
                push(&mut out, piece, &behind);
            }
        }
        out.trim().to_string()
    }
}

impl Emails {
    /// Every line of an answer, checked; its titles are left without a reference, its lists as
    /// they are written.
    pub(super) fn check_text(&self, text: &str) -> String {
        let lines = text.lines().map(|line| {
            // « M2 - Paul, le 14 mars » : a number that says nothing on the screen.
            let named = LABEL.as_ref().map(|l| l.replace(line, "$1").into_owned());
            let line = named.as_deref().unwrap_or(line);
            let said = line.trim_start();
            let bare = without(said);
            let words = bare.trim_end_matches(':').trim_end();
            let bold = words
                .strip_prefix("**")
                .and_then(|w| w.strip_suffix("**"))
                .is_some_and(|w| !w.contains("**"));
            // A line that ends with a colon announces the list under it.
            if said.starts_with('#') || bold || bare.ends_with(':') {
                return bare;
            }
            let from = line.len() - said.len() + marker(said);
            let (start, said) = line.split_at(from);
            format!("{start}{}", self.check(said))
        });
        lines.collect::<Vec<_>>().join("\n")
    }
}

/// Length of the mark of a list at the start of a line: `- `, `12. `.
fn marker(line: &str) -> usize {
    let rest = line.trim_start_matches(|c: char| c.is_ascii_digit());
    let rest = match rest.strip_prefix(['-', '*', '•', '.', ')']) {
        Some(rest) if rest.starts_with(' ') => rest.trim_start(),
        _ => return 0,
    };
    line.len() - rest.len()
}

/// Adds a sentence, its references before its last mark: `Le toit fuit [M3].`
/// Every line of a text that comes from one email alone, with its reference; not the titles.
pub(super) fn mark(text: &str, number: usize) -> String {
    let lines = text.lines().map(|line| {
        let bare = without(line);
        let title = bare.starts_with('#') || bare.ends_with(':') || bare.ends_with(":**");
        let bold = bare.starts_with("**") && bare.ends_with("**");
        if bare.is_empty() || title || bold {
            return bare;
        }
        let mut out = String::new();
        push(&mut out, &bare, &[number]);
        out
    });
    lines.collect::<Vec<_>>().join("\n")
}

fn push(out: &mut String, sentence: &str, refs: &[usize]) {
    let text = sentence.trim_end();
    let space = sentence.get(text.len()..).unwrap_or("");
    if !out.is_empty() && !out.ends_with(' ') && !text.starts_with([' ', ',', ';', '.', ')']) {
        out.push(' ');
    }
    let mut said = text.trim_end_matches(['.', '!', '?', '…', ':', ';', ',']);
    // The point of `et suiv.` stays with its word.
    let word = last_word(said).to_lowercase();
    if text.get(said.len()..) == Some(".")
        && (SHORT.contains(&word.as_str()) || SHORT_AT_END.contains(&word.as_str()))
    {
        said = text;
    }
    out.push_str(said.trim_end());
    if !refs.is_empty() {
        let list: Vec<String> = refs.iter().map(|n| format!("M{n}")).collect();
        out.push_str(&format!(" [{}]", list.join(", ")));
    }
    out.push_str(text.get(said.trim_end().len()..).unwrap_or(""));
    out.push_str(space);
}

/// Words cut short: their point ends no sentence.
const SHORT: [&str; 74] = [
    "acad", "adr", "ann", "app", "approx", "arch", "art", "av", "bat", "bibl", "bld", "boul",
    "bull", "cap", "cf", "chap", "col", "coll", "dept", "dir", "doc", "dép", "ed", "env", "ex",
    "fasc", "fig", "figs", "fol", "gén", "hab", "hist", "imp", "impr", "ind", "ing", "inv", "jr",
    "lib", "max", "min", "mlle", "mm", "mme", "ms", "mém", "nat", "no", "nos", "obs", "op", "p",
    "par", "pl", "pp", "prof", "ref", "rev", "réf", "rép", "sect", "ser", "soc", "st", "ste",
    "sér", "tab", "tel", "tom", "tél", "univ", "vol", "éd", "ép",
];
/// Those that can also be the last word of a sentence.
const SHORT_AT_END: [&str; 7] = ["al", "cit", "etc", "ibid", "id", "seq", "suiv"];

/// The word that a point follows, without what opens or joins it: `(p`, `J.-P`.
fn last_word(text: &str) -> &str {
    text.rsplit(|c: char| !c.is_alphanumeric())
        .next()
        .unwrap_or("")
}

/// The point after `before` belongs to a word cut short, given what follows it.
fn cut_short(before: &str, next: &str) -> bool {
    let word = last_word(before);
    if word.is_empty() || !word.chars().all(char::is_alphabetic) {
        // `12. 3`, but `en 1883. 12 ouvriers`
        return next.starts_with(|c: char| c.is_ascii_digit()) && word.len() < 4;
    }
    let lower = word.to_lowercase();
    let known = |list: &[&str]| list.contains(&lower.as_str());
    if known(&SHORT_AT_END) {
        return !next.starts_with(|c: char| c.is_uppercase() || c == '«');
    }
    // An initial (`M. L. Grüner`), a title (`Dr. Roche`), a word without a vowel (`bd.`).
    let length = lower.chars().count();
    length == 1
        || known(&SHORT)
        || (length == 2 && word.starts_with(char::is_uppercase))
        || !lower.contains(|c: char| "aeiouyàâäéèêëîïôöùûüœæ".contains(c))
        // Any other word before a number: `série. 6` is rare, `spéc. 12` is not.
        || (length < 5 && next.starts_with(|c: char| c.is_ascii_digit()))
}

/// Inside `(…)` or `« … »`, closed further on.
fn inside(before: &str, rest: &str) -> bool {
    [('(', ')'), ('[', ']'), ('«', '»')]
        .iter()
        .any(|(open, close)| {
            let count = |c: char| before.chars().filter(|x| *x == c).count();
            count(*open) > count(*close) && rest.contains(*close)
        })
}

/// A paragraph cut after each sentence; `M. Dupont`, `vol. 12` and `(p. 207 et suiv.)` hold none.
pub(super) fn sentences(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut from = 0;
    for (i, c) in text.char_indices() {
        if !matches!(c, '.' | '!' | '?' | '…') {
            continue;
        }
        let after = i + c.len_utf8();
        let rest = text.get(after..).unwrap_or("");
        let next = rest.trim_start_matches([' ', '\u{a0}', '\u{202f}', '»', '"', '”', ')']);
        let before = text.get(from..i).unwrap_or("");
        let starts = next
            .starts_with(|c: char| c.is_uppercase() || c.is_ascii_digit() || "«\"“(".contains(c));
        let gap = rest.get(..rest.len() - next.len()).unwrap_or("");
        let end = text.len() - next.len();
        // What closes right here does not hold the next sentence.
        let closed = text.get(from..end).unwrap_or("");
        if gap.contains(char::is_whitespace)
            && starts
            && !(c == '.' && gap.trim().is_empty() && cut_short(before, next))
            && !inside(closed, next)
        {
            out.push(closed);
            from = end;
        }
    }
    if let Some(rest) = text.get(from..).filter(|r| !r.is_empty()) {
        out.push(rest);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn emails() -> Emails {
        Emails::new(
            [
                (3, "2009-03-02 Odile Le marché du pont de Valserre date du 14 mai 1883, pour 318 000 francs."),
                (4, "2009-07-01 Odile La poutre a été coupée le 19 août 1944 par quatre charges, au pont."),
                (7, "2012-01-15 Samir Le viaduc des Orgues a quatorze arches de granit. L'eau traverse les voûtes."),
            ]
            .into_iter(),
        )
    }

    #[test]
    fn an_email_and_its_files_are_one_source() {
        let texts = [
            (4, "Le devis Dumas est arrivé."),
            (
                4,
                "Devis Dumas : enrochement 38500 francs, arrivé en mairie.",
            ),
        ];
        let e = Emails::new(texts.into_iter());
        assert_eq!(
            e.check("Le devis Dumas est arrivé, 38500 francs [M4]."),
            "Le devis Dumas est arrivé, 38500 francs [M4]."
        );
    }

    #[test]
    fn a_right_reference_stays() {
        let e = emails();
        assert_eq!(
            e.check("Le marché du pont date de 1883 [M3]. La poutre a été coupée en 1944. [M4]"),
            "Le marché du pont date de 1883 [M3]. La poutre a été coupée en 1944 [M4]."
        );
        assert_eq!(
            e.check("Le marché date de 1883 [M3], et la poutre a été coupée en 1944 (M4)."),
            "Le marché date de 1883 [M3], et la poutre a été coupée en 1944 [M4]."
        );
        assert_eq!(
            e.check("Le marché de 1883 et les charges de 1944 [M3, M4]."),
            "Le marché de 1883 et les charges de 1944 [M3, M4]."
        );
        assert_eq!(e.check("- Vous dites oui [M7]."), "- Vous dites oui [M7].");
    }

    #[test]
    fn a_word_cut_short_does_not_cut_the_sentence() {
        let whole = |text: &str| assert_eq!(sentences(text), [text]);
        whole("Annales, série 6, vol. 12, article de M. L. Grüner (p. 207 et suiv.) sur le fer");
        whole("Voir pp. 12 à 30, chap. IV, art. 7, fig. 3 et pl. XII du t. 2");
        whole("Selon MM. J.-P. Dumas et Dr. Roche, cf. Annales, bd. 4, spéc. 12");
        whole("Il écrit (Vol. 3. Lyon. Dumas éd.) à ce sujet");
        whole("Elle dit : « Le toit fuit. Il faut agir. »");
        assert_eq!(
            sentences(
                "Voir p. 207 et suiv. Le pont date de 1883. 12 ouvriers y sont morts (fig. 2). Fin."
            ),
            [
                "Voir p. 207 et suiv. ",
                "Le pont date de 1883. ",
                "12 ouvriers y sont morts (fig. 2). ",
                "Fin."
            ]
        );
        let e = Emails::new(
            [
                (1, "2012-05-03 Odile Annales des mines, série 6, vol. 12, article de M. L. Grüner sur l'acier (p. 207 et suiv.)."),
                (2, "2012-05-03 Odile Les rivets du pont tiennent par serrage."),
            ]
            .into_iter(),
        );
        for refs in ["", " [M1]", " [M2]"] {
            assert_eq!(
                e.check(&format!(
                    "- Annales des mines, série 6, vol. 12, article de M. L. Grüner sur l'acier (p. 207 et suiv.){refs}."
                )),
                "- Annales des mines, série 6, vol. 12, article de M. L. Grüner sur l'acier (p. 207 et suiv.) [M1]."
            );
        }
        assert_eq!(
            e.check("Annales des mines, article de M. L. Grüner, p. 207 et suiv."),
            "Annales des mines, article de M. L. Grüner, p. 207 et suiv. [M1]"
        );
        assert_eq!(
            sentences("Ann. Ponts et Ch., 1888. Voir Bull. Soc. Ind., t. 7.").len(),
            2
        );
    }

    #[test]
    fn a_wrong_or_missing_one_is_put_right() {
        let e = emails();
        // another email, one that does not exist, none at all
        for refs in [" [M7]", " [M52]", ""] {
            assert_eq!(
                e.check(&format!(
                    "Le marché du pont de Valserre date de 1883{refs}."
                )),
                "Le marché du pont de Valserre date de 1883 [M3].",
                "{refs}"
            );
        }
        // a figure of a second email
        assert_eq!(
            e.check("Le marché du pont de Valserre a coûté 318 000 francs, la poutre fut coupée en 1944 [M3]."),
            "Le marché du pont de Valserre a coûté 318 000 francs, la poutre fut coupée en 1944 [M3, M4]."
        );
        // two emails say it: the one that the text is about
        let deaths = Emails::new(
            [
                (10, "Clairlieu est tombée en 1851. Vingt-trois morts."),
                (11, "Le registre donne vingt-six morts et non vingt-trois."),
            ]
            .into_iter(),
        );
        assert_eq!(
            deaths.check("Clairlieu est tombée en 1851 [M10]. Vingt-trois morts."),
            "Clairlieu est tombée en 1851 [M10]. Vingt-trois morts [M10]."
        );
        // nothing says it
        assert_eq!(
            e.check("Il pleut souvent là-bas [M52]."),
            "Il pleut souvent là-bas."
        );
    }

    #[test]
    fn an_answer_keeps_its_titles_and_lists() {
        assert_eq!(
            emails().check_text(
                "**Le marché** [M3]\n\n1. Le marché du pont date de 1883 [M7].\n   * La poutre a \
                 été coupée en 1944\n## Fin [M4]\n**Viaduc :** quatorze arches de granit.\nDans le fichier [M7] :\n- **M7 - Paul, 1883**"
            ),
            "**Le marché**\n\n1. Le marché du pont date de 1883 [M3].\n   * La poutre a été coupée \
             en 1944 [M4]\n## Fin\n**Viaduc :** quatorze arches de granit [M7].\nDans le fichier :\n- **Paul, 1883**"
        );
    }

    #[test]
    fn sentences_and_references_are_read() {
        assert_eq!(
            sentences("Avec M. Le Goff, à 3,5 t. de là. Puis « non ». Fin"),
            ["Avec M. Le Goff, à 3,5 t. de là. ", "Puis « non ». ", "Fin"]
        );
        assert_eq!(cited("a [M3, M12]. b [M3]"), BTreeSet::from([3, 12]));
        assert_eq!(without("Le pont [M3] (M4 et M5)"), "Le pont");
        assert_eq!(emails().check(""), "");
    }
}
