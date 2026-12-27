//! The older messages quoted under an email, one by one, each under who wrote it and when.
//!
//! Answers pile up: four messages down, a small model takes the words of one person for those of
//! another, or leaves everything out. So the pile is taken apart before the model gets it. An
//! email that answers between the lines of the other keeps its text as it is.

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;

use super::sources::words;
use super::thread_full;
use crate::index::MessageSummary;
use crate::mcp::sanitize::Hygiene;
use crate::mcp::tools::body_text;
use crate::state::AppState;

/// Words that must be the same at the start of an email and of its quote, and the fewest.
const START: usize = 15;
const MIN_START: usize = 4;
/// Emails of the conversation compared, the last ones first, and bytes read of each.
const MOST_MAILS: usize = 40;
const MAIL_BYTES: u64 = 512 * 1024;
/// Characters of an email where a quote is looked for.
const MAIL_CHARS: usize = 50_000;

/// Lines that the sentence before a quote takes at most.
const MOST_LINES: usize = 4;
/// Longest one, in characters.
const MOST_CHARS: usize = 300;

/// `Le 12 mars 2019 à 10:02, Paul Martin <paul@x.example> a écrit :`, and what Gmail wrote before,
/// `2012-03-12 10:02 GMT+01:00 Paul Martin <paul@x.example>:`.
static WROTE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    let now = r"(?:le|on)\b.*\d.*\b(?:a\s+écrit|wrote)";
    let before = r"\d{4}[-/]\d\d?[-/]\d\d?\b.*<[^<>]*@[^<>]*>";
    Regex::new(&format!(r"(?i)^(?:{now}|{before})\s*:$")).ok()
});

/// The first line of the headers that Outlook copies.
static FROM: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"(?i)^\*?(?:de|from)\s?:\*?\s*\S").ok());

static HEADER: LazyLock<Option<Regex>> = LazyLock::new(|| {
    let names = "de|from|envoyé|sent|date|à|to|cc|objet|subject";
    Regex::new(&format!(r"(?i)^\*?(?:{names})\s?:")).ok()
});

/// `-----Message d'origine-----`, `________`.
static RULE: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"^(?:[-_]{5,}|-{2,}.*(?i:message|forward).*-{2,})$").ok());

/// `<paul@x.example>`.
static ADDRESS: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"\s*[<(\[][^<>()\[\]]*@[^<>()\[\]]*[>)\]]").ok());
/// Who and when are enough: the end of the sentence, the other headers, their names.
static REST: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r"(?i)[\s,]*\b(?:a\s+écrit|wrote)$|, \*?(?:à|to|cc|objet|subject)\s?:.*$").ok()
});
static NAMES: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"(?i)(^|, )\*?(?:de|from|envoyé|sent|date)\s?:\*?\s*").ok());

/// The title starts with the date.
static DATED: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"^(?:Le|On)\s.*\d").ok());

fn is(regex: &LazyLock<Option<Regex>>, line: &str) -> bool {
    regex.as_ref().is_some_and(|r| r.is_match(line))
}

/// How many times a line is quoted, and the line without its marks.
fn unquoted(line: &str) -> (usize, &str) {
    let (mut depth, mut rest) = (0, line.trim());
    while let Some(after) = rest.strip_prefix('>') {
        depth += 1;
        rest = after.trim_start();
    }
    (depth, rest)
}

/// What announces an older message at the start of `lines`: its text, and the lines it takes.
fn heading(lines: &[(usize, &str)]) -> Option<(String, usize)> {
    let (depth, first) = *lines.first()?;
    if is(&FROM, first) {
        let found = lines
            .iter()
            .take(8)
            .take_while(|(d, l)| *d == depth && is(&HEADER, l))
            .map(|(_, l)| *l)
            .collect::<Vec<_>>();
        return (found.len() >= 3).then(|| (found.join(", "), found.len()));
    }
    let mut text = String::new();
    for (n, (_, line)) in lines.iter().take(MOST_LINES).enumerate() {
        if line.is_empty() {
            return None;
        }
        text.push_str(if n == 0 { "" } else { " " });
        text.push_str(line);
        if text.chars().count() > MOST_CHARS {
            return None;
        }
        if is(&WROTE, &text) {
            return Some((text, n + 1));
        }
    }
    None
}

/// A message quoted under an email.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Older {
    /// Who wrote it and when, as the email says it.
    pub(super) head: String,
    pub(super) text: String,
}

impl Older {
    /// `Le 14 mars 2019 à 10:17, Zoe`: the app writes it over the summary of the message.
    pub(super) fn title(&self) -> String {
        let mut title = self.head.trim().trim_end_matches(':').trim().to_string();
        for (find, by) in [(&ADDRESS, ""), (&REST, ""), (&NAMES, "$1")] {
            if let Some(find) = find.as_ref() {
                title = find.replace_all(&title, by).trim().to_string();
            }
        }
        title
    }

    /// `Zoe Le Goff, 14 mars 2019 à 10:17`, for the list of the sources.
    pub(super) fn label(&self) -> String {
        let (title, author) = (self.title(), self.author());
        let rest: Vec<&str> = title
            .split(',')
            .map(str::trim)
            .filter(|p| *p != author)
            .collect();
        let rest = rest.join(", ");
        let when = rest
            .strip_prefix("Le ")
            .or_else(|| rest.strip_prefix("On "))
            .unwrap_or(&rest);
        let label = if when.is_empty() {
            author
        } else {
            format!("{author}, {when}")
        };
        Hygiene::default().line(&label, 150)
    }

    /// The name alone, without the date.
    pub(super) fn author(&self) -> String {
        let title = self.title();
        let parts: Vec<&str> = title.split(',').map(str::trim).collect();
        // `Le 14 mars 2019 à 10:17, Zoe Le Goff`, `Zoe, jeudi 14 mars 2019`
        let named = |part: &&&str| !part.is_empty() && !part.contains(|c: char| c.is_ascii_digit());
        let name = if title.starts_with(|c: char| c.is_ascii_digit()) || is(&DATED, &title) {
            parts.iter().rev().find(named)
        } else {
            parts.iter().find(named)
        };
        name.map_or(title.clone(), |name| name.to_string())
    }
}

/// The text of the email alone, then the messages quoted under it, oldest first. `None` when
/// nothing is quoted, or when the email answers between the lines.
pub(super) fn apart(text: &str) -> Option<(String, Vec<Older>)> {
    let lines: Vec<(usize, &str)> = text.lines().map(unquoted).collect();
    // The email itself, then each message with its heading and its number of marks.
    let mut own: Vec<&str> = Vec::new();
    let mut older: Vec<(String, usize, Vec<&str>)> = Vec::new();
    let mut at = 0;
    // Words came back above a quote: under it all, or between its lines if it goes on.
    let mut back = false;
    while let Some((depth, line)) = lines.get(at).copied() {
        let rest = lines.get(at..).unwrap_or_default();
        if let Some((head, taken)) = heading(rest) {
            // The message comes one mark deeper, or without any mark at all.
            let next = rest.iter().skip(taken).find(|(_, l)| !l.is_empty());
            let deeper = next.is_some_and(|(d, _)| *d > depth);
            older.push((head, depth + usize::from(deeper), Vec::new()));
            at += taken;
            continue;
        }
        at += 1;
        match older.last_mut() {
            Some((_, from, _)) if depth < *from && !line.is_empty() => {
                back = true;
                let above = older.iter_mut().rev().find(|(_, from, _)| *from <= depth);
                above.map_or(&mut own, |(_, _, text)| text).push(line);
            }
            Some(_) if back && !line.is_empty() => return None,
            Some((_, _, text)) => text.push(line),
            // A quote that nothing announces.
            None if depth > 0 && !line.is_empty() => return None,
            None => own.push(line),
        }
    }
    if older.is_empty() {
        return None;
    }
    let clean = |lines: &[&str]| {
        let kept: Vec<&str> = lines.iter().filter(|l| !is(&RULE, l)).copied().collect();
        kept.join("\n").trim().to_string()
    };
    let older = older.iter().rev().map(|(head, _, text)| Older {
        head: head.clone(),
        text: clean(text),
    });
    Some((clean(&own), older.collect()))
}

/// The email quotes older messages under its text.
pub(super) fn under(state: &AppState, mailbox: &str, id: u64) -> bool {
    let Ok(raw) = state.raw_bytes_capped(mailbox, id, MAIL_BYTES) else {
        return false;
    };
    let parsed = std::panic::catch_unwind(|| crate::mbox::parse_message(&raw)).unwrap_or_default();
    apart(&body_text(&mut Hygiene::default(), &parsed, MAIL_CHARS).text).is_some()
}

/// Part of the words of a quote that its email has, whatever its first ones, and the fewest.
const SAME: f64 = 0.9;
const MIN_SAME: usize = 8;

/// The first words of a text, enough to know it again.
fn start(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .take(START)
        .map(str::to_lowercase)
        .collect()
}

/// For each quoted message, the same one as an email of the conversation of `mail`.
pub(super) fn in_mailbox(
    state: &AppState,
    mailbox: &str,
    mail: &MessageSummary,
    older: &[Older],
) -> Vec<Option<u64>> {
    let mut found = vec![None; older.len()];
    if older.is_empty() {
        return found;
    }
    let mails = thread_full::mails(state, mailbox, mail.id).unwrap_or_default();
    let wanted: Vec<(Vec<String>, HashSet<String>)> = older
        .iter()
        .map(|o| (start(&o.text), words(&o.text)))
        .collect();
    let before = mails
        .iter()
        .filter(|m| m.id != mail.id && m.date <= mail.date);
    for m in before.rev().take(MOST_MAILS) {
        let Ok(raw) = state.raw_bytes_capped(mailbox, m.id, MAIL_BYTES) else {
            continue;
        };
        let parsed =
            std::panic::catch_unwind(|| crate::mbox::parse_message(&raw)).unwrap_or_default();
        let text = Hygiene::default().text(parsed.text_body.as_deref().unwrap_or_default());
        let begins = start(&text);
        // Not the messages that it quotes itself.
        let own = words(&apart(&text).map_or(text, |(own, _)| own));
        for (id, (first, all)) in found.iter_mut().zip(&wanted) {
            let begins = first.len() >= MIN_START && begins.starts_with(first);
            let common = all.intersection(&own).count() as f64;
            let same = all.len() >= MIN_SAME && common >= SAME * all.len() as f64;
            if id.is_none() && (begins || same) {
                *id = Some(m.id);
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn laid(text: &str) -> (String, Vec<(String, String)>) {
        let (own, older) = apart(text).expect("messages");
        (own, older.into_iter().map(|o| (o.head, o.text)).collect())
    }

    fn pair(head: &str, text: &str) -> (String, String) {
        (head.to_string(), text.to_string())
    }

    #[test]
    fn each_quoted_message_gets_its_author_oldest_first() {
        let text = "Merci.\n\nLe 14 mars 2019 à 16:40, Zoe <zoe@x.example> a\nécrit :\n\
                    > Demain aux archives.\n>\n>> Le 14 mars 2019 à 14:03, Marc a écrit :\n>>\n\
                    >> La date est bonne.\n>>> On 14 March 2019 at 10:17, Zoe wrote:\n>>> Page 212.";
        let (own, older) = laid(text);
        assert_eq!(own, "Merci.");
        assert_eq!(
            older,
            [
                pair("On 14 March 2019 at 10:17, Zoe wrote:", "Page 212."),
                pair(
                    "Le 14 mars 2019 à 14:03, Marc a écrit :",
                    "La date est bonne."
                ),
                pair(
                    "Le 14 mars 2019 à 16:40, Zoe <zoe@x.example> a écrit :",
                    "Demain aux archives."
                ),
            ]
        );
    }

    #[test]
    fn the_headers_of_outlook_and_quotes_without_marks_are_known() {
        let text = "Oui.\n\n-----Message d'origine-----\nDe : Zoe\nEnvoyé : jeudi 14 mars 2019\n\
                    À : Marc\nObjet : Pont\n\nLa plaque dit 1868.\n\n\
                    Le 13 mars 2019 à 09:00, Marc a écrit :\n\nQui l'a dessiné ?";
        let (own, older) = laid(text);
        assert_eq!(own, "Oui.");
        assert_eq!(
            older,
            [
                pair(
                    "Le 13 mars 2019 à 09:00, Marc a écrit :",
                    "Qui l'a dessiné ?"
                ),
                pair(
                    "De : Zoe, Envoyé : jeudi 14 mars 2019, À : Marc, Objet : Pont",
                    "La plaque dit 1868."
                ),
            ]
        );
    }

    #[test]
    fn a_message_is_named_by_its_author_and_its_date() {
        for (head, title) in [
            (
                "Le jeu. 14 mars 2019 à 10:17, Zoe Le Goff <zoe@x.example> a écrit :",
                "Le jeu. 14 mars 2019 à 10:17, Zoe Le Goff",
            ),
            (
                "On 14 March 2019 at 10:17, Zoe wrote:",
                "On 14 March 2019 at 10:17, Zoe",
            ),
            (
                "De : Zoe [mailto:zoe@x.example], Envoyé : jeudi 14 mars 2019, À : Marc, Objet : Pont",
                "Zoe, jeudi 14 mars 2019",
            ),
        ] {
            let (head, text) = (head.to_string(), String::new());
            let older = Older { head, text };
            assert_eq!(older.title(), title);
            assert!(["Zoe", "Zoe Le Goff"].contains(&older.author().as_str()));
            assert!(older.label().starts_with("Zoe") && older.label().ends_with(['7', '9']));
        }
    }

    #[test]
    fn an_answer_or_a_note_under_the_quote_is_kept() {
        let text = "Le 14 mars 2019, Zoe a écrit :\n> Quelle date ?\n> 2012-03-12 10:02 GMT+01:00 Marc <m@x.example>:\n\
                    >> Le pont.\n>\n> Zoe\n\n1868.\n--\nListe des ponts";
        let (own, older) = laid(text);
        assert_eq!(own, "1868.\n--\nListe des ponts");
        assert_eq!(older[0].1, "Le pont.");
        assert_eq!(older[1].1, "Quelle date ?\nZoe");
    }

    #[test]
    fn answers_between_the_lines_and_plain_emails_stay_as_they_are() {
        for text in [
            "Bonjour,\nLe 14 mars, Zoe a dit oui.\nDe : la colle.",
            "Le 14 mars 2019, Zoe a écrit :\n> Quelle date ?\n1868.\n> Qui ?\nDelorme.",
            "> une citation\nD'accord.",
            "Le 14 mars 2019, Zoe a écrit :\n> Le 13 mars 2019, Marc a écrit :\n>> Qui ?\n> Moi.\n>> Et où ?",
        ] {
            assert_eq!(apart(text), None, "{text}");
        }
    }
}
