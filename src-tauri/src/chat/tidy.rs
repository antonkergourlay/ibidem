//! Puts the lines of a summary in order: nothing said twice, no thanks or wishes, what was added
//! next to what it goes with, and each question under the name of the person who asked it.

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;

use super::left_out::{asks, author, marks, telling};
use super::person_full::Sections;
use super::sources::{cited, sentences, without, words};

/// Part of the words of a line that another one has when it says the same.
const SAME: f64 = 0.85;
/// The same for a question told again in the conclusion.
const SAME_QUESTION: f64 = 0.5;
/// Longest line of thanks or wishes, in words: a longer one says something else too.
const MOST_POLITE: usize = 16;
const MOST_WEATHER: usize = 20;

/// `Paul remercie Zoe`, `Zoe souhaite une bonne journée`.
static POLITE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^- (?:\S+ ){0,4}?(?:remercie|salue|embrasse|thanks|greets)\b|\b(?:souhaite|wishes)\b.*\b(?:bonne?s?|joyeu\w+|good|happy|merry)\b|\b(?:exprime|expresses) (?:sa|ses|his|her) (?:gratitude|remerciements?|thanks)\b|\b(?:envoie|adresse) (?:ses|son) (?:amitiés|salutations|meilleurs? \w+|bon souvenir)\b",
    )
    .ok()
});
/// After thanks, a line that goes on with a fact.
static AND: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:et|mais|car|que|qui|and|but|because|who|that)\b|[,;:]").ok()
});
static NOT: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:pas|non|ni|jamais|sans|aucune?|not|no|never|without)\b|\bn['’]").ok()
});

fn is(regex: &LazyLock<Option<Regex>>, text: &str) -> bool {
    regex.as_ref().is_some_and(|r| r.is_match(text))
}

fn part_in(some: &HashSet<String>, all: &HashSet<String>) -> f64 {
    some.intersection(all).count() as f64 / some.len().max(1) as f64
}

/// The weather of the day of the email, not the one of the matter: the present tense only.
static WEATHER: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r"(?i)\bil (?:pleut|neige|gèle|fait (?:très |bien |si )?(?:froid|chaud|beau|mauvais|gris))\b|\bit is (?:raining|snowing|(?:very )?(?:cold|hot|sunny))\b").ok()
});

/// Only thanks, wishes or greetings.
fn polite(line: &str) -> bool {
    let line = without(line);
    let figures = line.contains(|c: char| c.is_ascii_digit());
    let count = line.split_whitespace().count();
    if count <= MOST_WEATHER && is(&WEATHER, &line) {
        return true;
    }
    let short = count <= MOST_POLITE;
    short && is(&POLITE, &line) && !figures && !is(&AND, &line)
}

/// `line` says nothing more than `other`.
fn repeats(line: &str, other: &str) -> bool {
    let (line, other) = (without(line), without(other));
    let (has, all) = (telling(&line), telling(&other));
    has.len() >= 2
        && asks(&line) == asks(&other)
        && is(&NOT, &line) == is(&NOT, &other)
        && marks(&line).difference(&words(&other)).next().is_none()
        && part_in(&has, &all) >= SAME
}

/// The lines of a list without the polite ones and those said twice: the fuller one stays.
pub(super) fn tidy(lines: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in lines {
        if line.starts_with("- ") {
            if polite(&line) || out.iter().any(|o| o.starts_with("- ") && repeats(&line, o)) {
                continue;
            }
            out.retain(|o| !(o.starts_with("- ") && repeats(o, &line)));
        }
        out.push(line);
    }
    out
}

/// The same over the sections, but for the last one when it is a conclusion.
pub(super) fn tidy_sections(all: &mut Sections, conclusion: bool) {
    let body = all.len().saturating_sub(usize::from(conclusion));
    let mut before: Vec<String> = Vec::new();
    for (_, lines) in all.iter_mut().take(body) {
        let kept = tidy(std::mem::take(lines));
        *lines = kept
            .into_iter()
            .filter(|l| !l.starts_with("- ") || !before.iter().any(|b| repeats(l, b)))
            .collect();
        before.extend(lines.iter().cloned());
    }
    if let Some((_, lines)) = all.last_mut().filter(|_| conclusion) {
        *lines = tidy(std::mem::take(lines));
    }
    all.retain(|(_, lines)| !lines.is_empty());
}

/// How well `line` goes after `other`: words in common, and the same source.
fn near(line: &str, other: &str) -> usize {
    let has = telling(&without(line));
    let common = has.intersection(&telling(&without(other))).count();
    let source = cited(line).intersection(&cited(other)).next().is_some();
    common * 2 + usize::from(source)
}

/// Puts each added line after the one that it goes with; those that go with none are left in
/// `added`.
pub(super) fn placed(lines: &mut Vec<String>, added: &mut Vec<String>) {
    // A short summary has sentences only.
    let listed = lines.iter().any(|line| line.starts_with("- "));
    let told = |line: &str| !line.trim().is_empty() && !line.starts_with(['#', '*']);
    added.retain(|new| {
        let best = lines
            .iter()
            .enumerate()
            .filter(|(_, line)| line.starts_with("- ") || (!listed && told(line)))
            .map(|(n, line)| (near(new, line), n))
            .filter(|(fit, _)| *fit > 0)
            .max_by_key(|(fit, _)| *fit);
        match best {
            Some((_, n)) => lines.insert(n + 1, new.clone()),
            None => return true,
        }
        false
    });
}

/// The same over the sections before `end`.
pub(super) fn placed_in(all: &mut Sections, end: usize, added: &mut Vec<String>) {
    added.retain(|new| {
        let fit = |lines: &[String]| lines.iter().map(|l| near(new, l)).max().unwrap_or(0);
        let titled = all
            .iter_mut()
            .take(end)
            .filter(|(title, _)| !title.is_empty());
        let best = titled
            .map(|(_, lines)| (fit(lines), lines))
            .filter(|(fit, _)| *fit > 0)
            // the first one of those that fit as well
            .reduce(|a, b| if b.0 > a.0 { b } else { a });
        let Some((_, lines)) = best else {
            return true;
        };
        let mut one = vec![new.clone()];
        placed(lines, &mut one);
        !one.is_empty()
    });
}

/// `Roy (carnets), Armand (à contacter)`.
static TO_CALL: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:à|to) (?:contacter|recontacter|appeler|rappeler|joindre|relancer|rencontrer|interroger|contact|call|meet)\b").ok()
});
static CALLS: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\b(?:re)?(?:contact|appel|rappel|join(?:dre|t)|relanc|rencontr|interrog|call|meet)",
    )
    .ok()
});
/// Longest such note, in characters.
const NOTE: usize = 200;

/// Words with a capital, those that start the sentence included.
fn names(text: &str) -> HashSet<&str> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.starts_with(char::is_uppercase) && w.chars().count() > 2)
        .filter(|w| !["Pour", "Les", "Voir", "Des", "Une", "The", "For"].contains(w))
        .collect()
}

/// A note with several names and one `à contacter`: small models give it to all of them, so the
/// line is the note itself.
pub(super) fn note_as_written(line: &str, emails: &[(usize, String)]) -> String {
    if !line.starts_with("- ") || !is(&CALLS, line) {
        return line.to_string();
    }
    let has = names(line);
    let refs = cited(line);
    for (number, text) in emails.iter().filter(|(n, _)| refs.contains(n)) {
        for note in text.lines().flat_map(sentences).map(str::trim) {
            let said = names(note);
            let both = said.intersection(&has).count() > 1;
            if both && is(&TO_CALL, note) && note.chars().count() <= NOTE && !note.contains('«') {
                let who = author(text).map_or(String::new(), |name| format!("{name} : "));
                return format!("- {who}« {} » [M{number}].", note.trim_end_matches('.'));
            }
        }
    }
    line.to_string()
}

/// `Paul demande si`, `Zoe répond que`: the name before it, the one who wrote the email cited.
pub(super) fn asker(line: &str, emails: &[(usize, String)]) -> String {
    let refs: Vec<usize> = cited(line).into_iter().collect();
    let [number] = refs.as_slice() else {
        return line.to_string();
    };
    let mut writers: Vec<&str> = emails
        .iter()
        .filter(|(n, _)| n == number)
        .filter_map(|(_, text)| author(text))
        .collect();
    writers.dedup();
    let [writer] = writers.as_slice() else {
        return line.to_string();
    };
    // Read alone, `Il demande` says nothing.
    for start in ["- Il ", "- Elle ", "- He ", "- She "] {
        if let Some(rest) = line.strip_prefix(start)
            && [
                "demande",
                "pose",
                "se demande",
                "suppose",
                "asks",
                "wonders",
            ]
            .iter()
            .any(|verb| rest.starts_with(verb))
        {
            return format!("- {writer} {rest}");
        }
    }
    // `Luc, oui pour les photos` is a word to Luc, who confirms nothing there.
    let text = emails
        .iter()
        .find(|(n, _)| n == number)
        .map_or("", |(_, text)| text);
    let text = text.to_lowercase();
    let spoken_to = |name: &str| {
        let first = name
            .split_whitespace()
            .next()
            .unwrap_or(name)
            .to_lowercase();
        ["oui", "d'accord", "ok", "yes", "bien sûr"]
            .iter()
            .any(|yes| text.contains(&format!("{first}, {yes}")))
    };
    let others: HashSet<&str> = emails.iter().filter_map(|(_, text)| author(text)).collect();
    for other in others.iter().filter(|o| *o != writer) {
        let start = format!("- {other} ");
        if let Some(rest) = line.strip_prefix(&start)
            && [
                "confirme ",
                "accepte ",
                "est d'accord",
                "donne son accord",
                "confirms ",
                "agrees ",
            ]
            .iter()
            .any(|verb| rest.starts_with(verb))
            && spoken_to(other)
            && !line.contains(writer)
        {
            return format!("- {writer} {rest}");
        }
        for verb in [
            "demande",
            "se demande",
            "s'interroge",
            "répond",
            "asks",
            "wonders",
            "answers",
        ] {
            let said = format!("{other} {verb} ");
            if line.contains(&said) {
                // `Paul demande à Zoe` would become `Zoe demande à Zoe`
                if line.matches(writer).count() > 0 {
                    return line.to_string();
                }
                return line.replacen(&said, &format!("{writer} {verb} "), 1);
            }
        }
    }
    line.to_string()
}

/// A conclusion tells a question again from memory: small models change who asked it, or make it
/// more precise than it was. The line of the summary above, compared with its email, is taken.
pub(super) fn questions_as_above(all: &mut Sections) {
    let Some(((_, last), before)) = all.split_last_mut() else {
        return;
    };
    let above: Vec<&String> = before
        .iter()
        .flat_map(|(_, lines)| lines)
        .filter(|l| l.starts_with("- ") && asks(l))
        .collect();
    for line in last.iter_mut().filter(|l| l.starts_with("- ") && asks(l)) {
        let has = telling(&without(line));
        let refs = cited(line);
        let best = above
            .iter()
            .filter(|a| refs.is_empty() || cited(a).intersection(&refs).next().is_some())
            .map(|a| (part_in(&telling(&without(a)), &has), a))
            .filter(|(part, _)| *part >= SAME_QUESTION)
            .max_by(|(a, _), (b, _)| a.total_cmp(b));
        if let Some((_, same)) = best {
            line.clone_from(same);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(lines: &[&str]) -> Vec<String> {
        lines.iter().map(|l| l.to_string()).collect()
    }

    #[test]
    fn thanks_and_repeated_lines_go_facts_stay() {
        let lines = list(&[
            "- Zoe remercie Marc pour son message [M1].",
            "- Zoe remercie Marc et précise que le pont date de 1868 [M1].",
            "- Marc souhaite une bonne année à Zoe [M1].",
            "- Marc indique qu'il pleut depuis 3 jours chez lui [M1].",
            "- Zoe Petit remercie Marc Roy pour son message et dit qu'il pleut depuis trois jours [M1].",
            "- Marc souhaite savoir qui a dessiné le tablier [M1].",
            "- Sur la plaque, un homme en chapeau devant la pile [M1].",
            "- On voit un homme en chapeau devant la pile sur la plaque de 1888 [M1].",
            "- Le cintre en bois vient de Tours [M1].",
            "- Le cintre en bois ne vient pas de Tours [M1].",
            "- Marc demande si le cintre en bois vient de Tours [M1].",
        ]);
        let kept: Vec<usize> = tidy(lines.clone())
            .iter()
            .filter_map(|k| lines.iter().position(|l| l == k))
            .collect();
        assert_eq!(kept, [1, 5, 7, 8, 9, 10]);
    }

    #[test]
    fn an_added_line_goes_next_to_its_subject() {
        let mut all: Sections = vec![
            (String::new(), list(&["Zoe écrit à Marc."])),
            (
                "Fonte".into(),
                list(&[
                    "- La fonte vient de Brévent [M1].",
                    "- Elle pèse 310 tonnes [M2].",
                ]),
            ),
            (
                "Photos".into(),
                list(&["- Luc a deux plaques de verre [M3]."]),
            ),
            (
                "Où en est l'affaire".into(),
                list(&["- La fonte est connue [M1]."]),
            ),
        ];
        let mut added = list(&[
            "- Garnier avait des parts dans l'usine de Brévent [M1].",
            "- Les plaques de verre seront prêtes lundi [M3].",
            "- Rien de commun ici [M9].",
        ]);
        placed_in(&mut all, 3, &mut added);
        assert_eq!(added, ["- Rien de commun ici [M9]."]);
        assert_eq!(
            all[1].1[1],
            "- Garnier avait des parts dans l'usine de Brévent [M1]."
        );
        assert_eq!(all[2].1.len(), 2);
        let mut lines = list(&[
            "**Note**",
            "La fonte vient de Brévent [M1].",
            "",
            "Le pont est ouvert [M2].",
        ]);
        placed(&mut lines, &mut list(&["- Garnier a fondé Brévent [M1]."]));
        assert_eq!(lines[2], "- Garnier a fondé Brévent [M1].");
    }

    #[test]
    fn a_question_has_the_name_of_who_asked_it() {
        let emails = [
            (
                1,
                "=== [M1] 2019-03-14 | from Zoe Petit (\"I\") | to Marc\nQui ?".to_string(),
            ),
            (
                2,
                "=== [M2] 2019-03-14 | from Marc Roy (\"I\") | to Zoe\nMoi.".to_string(),
            ),
        ];
        assert_eq!(
            asker("- Marc Roy demande qui a dessiné le pont [M1].", &emails),
            "- Zoe Petit demande qui a dessiné le pont [M1]."
        );
        for line in [
            "- Zoe Petit demande qui a dessiné le pont [M1].",
            "- Marc Roy demande à Zoe Petit qui a dessiné le pont [M1].",
            "- Marc Roy demande qui a dessiné le pont [M1, M2].",
        ] {
            assert_eq!(asker(line, &emails), line);
        }
        let emails = [
            (1, "=== [M1] 2019-03-14 | from Zoe Petit (\"I\") | to Marc\nMarc, oui pour les photos.\n\
                 Pour les archives : Roche (carnets), Maury (à contacter)."
                .to_string()),
            (2, "=== [M2] 2019-03-14 | from Marc Roy (\"I\") | to Zoe\nMoi.".to_string()),
        ];
        for (said, right) in [
            (
                "- Marc Roy confirme la numérisation des photos [M1].",
                "- Zoe Petit confirme la numérisation des photos [M1].",
            ),
            (
                "- Marc Roy confirme sa venue [M2].",
                "- Marc Roy confirme sa venue [M2].",
            ),
            (
                "- Il demande la date [M2].",
                "- Marc Roy demande la date [M2].",
            ),
        ] {
            assert_eq!(asker(said, &emails), right);
        }
        let note =
            "- Zoe Petit : « Pour les archives : Roche (carnets), Maury (à contacter) » [M1].";
        assert_eq!(
            note_as_written("- Zoe suggère de contacter Roche et Maury [M1].", &emails),
            note
        );
        let one = "- Zoe veut contacter Maury [M1].";
        assert_eq!(note_as_written(one, &emails), one);
        let above = "- Zoe Petit demande qui a refait le tablier du pont [M1].";
        let mut all: Sections = vec![
            ("Pont".into(), list(&[above])),
            (
                "Où en est l'affaire".into(),
                list(&[
                    "- Marc demande qui a refait le tablier du pont de Tours [M1].",
                    "- Le pont est ouvert [M2].",
                ]),
            ),
        ];
        questions_as_above(&mut all);
        assert_eq!(all[1].1, [above, "- Le pont est ouvert [M2]."]);
    }
}
