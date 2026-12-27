//! What a summary leaves out: the sentences of a text whose words, names or figures it does not
//! have. The model is then asked about those alone, which costs little: it has the text already.

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;

use super::sources::{is_figure, sentences, words};

/// Sentences given back to the model, the fullest ones.
const MOST: usize = 12;
/// Fewest words that tell something in such a sentence.
const MIN_WORDS: usize = 3;
/// Part of its words that a summary has when it tells the sentence.
const TOLD: f64 = 0.5;
/// The same for a line that adds nothing to the summary.
const REPEATED: f64 = 0.85;

/// The same for a line and the question it takes for a fact, `confirmed` being a word more.
const SAME: f64 = 0.75;

/// Sentences quoted as they are at most, their longest length, and the names and figures that
/// each one must bring.
const MOST_QUOTES: usize = 4;
const LONGEST_QUOTE: usize = 320;
const NEW_MARKS: usize = 2;

/// Lines written by the app over the texts.
const HEADERS: [&str; 9] = [
    "===",
    "---",
    "[",
    "Email M",
    "Subject: ",
    "Date: ",
    "From: ",
    "To: ",
    "Cc: ",
];

/// `p. 641`, `t. 7`, `vol. 2`, `n° 1204`, `pages 88 à 91`.
static REFERENCE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:pp?\.|pages?|t\.|tomes?|vol\.?|volumes?|n[°o]\.?|fol\.|carton|cote)\s*\d")
        .ok()
});

/// The sentences of a document that name a book, a paper or a box of archives: a summary may
/// leave out the rest.
pub(super) fn references(text: &str) -> String {
    let named = |s: &&str| REFERENCE.as_ref().is_some_and(|r| r.is_match(s));
    text.lines()
        .flat_map(sentences)
        .filter(named)
        .map(|s| format!("{}\n", s.trim()))
        .collect()
}

/// Words that tell nothing by themselves.
const SMALL: &str = "bonjour bonsoir cher chère merci mille cordialement amitiés bien vous nous \
    elle elles leur leurs votre notre dans pour avec sans sous chez plus aussi mais donc comme \
    cette sont était avait être avoir fait faire pouvez pouvons tout tous toute voici voilà \
    hello dear thanks thank regards with from this that these your have would could will about";

/// Names, and figures long enough to be one: not the `09` of a date written otherwise.
pub(super) fn marks(sentence: &str) -> HashSet<String> {
    let mut names = HashSet::new();
    let list = sentence.split(|c: char| !c.is_alphanumeric());
    for (n, word) in list.filter(|w| !w.is_empty()).enumerate() {
        let capital = word.starts_with(char::is_uppercase) && word.chars().count() > 3;
        if (n > 0 && capital) || (is_figure(word) && !word.starts_with('0')) {
            names.extend(words(word));
        }
    }
    names
}

/// How a summary reports what someone says.
const REPORTED: &str = "demande interroge question savoir indique précise mentionne suppose écrit \
    explique confirmée établie explained asks wonders whether says writes tells supposes";

/// The words of a sentence that tell something.
pub(super) fn telling(sentence: &str) -> HashSet<String> {
    let (small, reported) = (words(SMALL), words(REPORTED));
    let mut has = words(sentence);
    has.retain(|word| !small.contains(word) && !reported.contains(word));
    has
}

/// The line tells a question or a doubt.
pub(super) fn asks(line: &str) -> bool {
    const SAID: [&str; 9] = [
        "demande",
        "question",
        "savoir si",
        "suppos",
        "probabl",
        "asks",
        "whether",
        "wonder",
        "doute",
    ];
    let line = line.to_lowercase();
    line.contains('?') || SAID.iter().any(|word| line.contains(word))
}

/// The words of the lines that tell a question: one told as a fact is not told.
fn asked(summary: &str) -> HashSet<String> {
    summary
        .lines()
        .filter(|l| asks(l))
        .flat_map(words)
        .collect()
}

fn part_in(some: &HashSet<String>, all: &HashSet<String>) -> f64 {
    some.intersection(all).count() as f64 / some.len().max(1) as f64
}

/// The sentences of `texts` that `summary` does not tell, with the place of their text in the list.
pub(super) fn left_out<'a>(
    texts: impl Iterator<Item = (usize, &'a str)>,
    summary: &str,
) -> Vec<(usize, String)> {
    let (told, asked) = (words(summary), asked(summary));
    let mut all = Vec::new();
    let (mut other, mut count) = (0, 0);
    for (number, text) in texts {
        let lines = text.lines().map(str::trim);
        for line in lines.filter(|l| !HEADERS.iter().any(|h| l.starts_with(h)) && !l.contains('@'))
        {
            for sentence in sentences(line) {
                let has = telling(sentence);
                let question = sentence.contains('?');
                let elsewhere = part_in(&has, &told) >= TOLD;
                let told = if question { &asked } else { &told };
                let missing = marks(sentence).difference(told).count();
                let short = !question && missing == 0;
                let least = if question {
                    MIN_WORDS - 1
                } else {
                    MIN_WORDS + usize::from(short)
                };
                if has.len() >= least {
                    count += 1;
                    other += usize::from(!elsewhere);
                    let score = has.difference(told).count() + missing;
                    let unsaid = part_in(&has, told) < TOLD;
                    all.push((number, sentence.trim(), missing, unsaid, score));
                }
            }
        }
    }
    // Most sentences: the summary is in another language, or much shorter than a long text. Only
    // the names and the figures can be compared then.
    let same_words = other * 2 <= count;
    all.retain(|(_, _, missing, unsaid, _)| *missing > 0 || (*unsaid && same_words));
    let mut scores: Vec<usize> = all.iter().map(|(.., score)| *score).collect();
    scores.sort_unstable_by(|a, b| b.cmp(a));
    let least = scores.get(MOST - 1).copied().unwrap_or(0);
    all.into_iter()
        .filter(|(.., score)| *score >= least)
        .take(MOST)
        .map(|(number, sentence, ..)| (number, sentence.to_string()))
        .collect()
}

/// Who writes an email, from the line that the app puts over it.
pub(super) fn author(text: &str) -> Option<&str> {
    let line = text.lines().take(8).find_map(|line| {
        let from = line.strip_prefix("From: ");
        from.or_else(|| {
            line.strip_prefix("===")?
                .split_once("| from ")
                .map(|(_, name)| name)
        })
    })?;
    let name = line.split(['<', '(', '|']).next()?.trim();
    (!name.is_empty()).then_some(name)
}

/// What the model is asked then. `references`: its lines say where they come from.
pub(super) fn request(
    left: &[(usize, String)],
    texts: &[(usize, String)],
    references: bool,
) -> String {
    let mut list = String::new();
    for (place, sentence) in left {
        let reference = match texts.get(*place).filter(|_| references) {
            Some((number, text)) => match author(text) {
                Some(name) => format!("[M{number}], written by {name}: "),
                None => format!("[M{number}] "),
            },
            None => String::new(),
        };
        list.push_str(&format!("{reference}«{sentence}»\n"));
    }
    let end = if references {
        ", with its reference in brackets at the end"
    } else {
        ""
    };
    format!(
        "(Instructions of the app: here are passages of the text, to go on with the notes:\n{list}\
         For each one that tells something the notes above do not say, write one line that starts \
         with \"- \"{end}, in the language of the notes and with the same rules. Read the passage \
         again in the text first, then give what it says as the other lines do: who says it, and \
         whether it is a fact, a question or a guess, with its names, dates and pages. Never write \
         that something is missing or omitted. Nothing about greetings, about the emails themselves \
         or the fact that a file is attached, nor about what the notes already say. No title, no \
         comment. If there is nothing to add, write only: OK)"
    )
}

/// `… est omise`: the model speaks of the summary instead of the text.
static OMITTED: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(
        r"(?i),?\s+(?:(?:est|sont|a été|ont été|n'est pas|ne sont pas) (?:omis|mentionné|absent|manquant)|(?:is|are|was|were) (?:omitted|missing|not mentioned))\p{L}*",
    )
    .ok()
});

/// The lines of the model that add something to the summary.
pub(super) fn added(reply: &str, summary: &str) -> Vec<String> {
    let (mut told, mut asked) = (words(summary), asked(summary));
    let mut out = Vec::new();
    for line in reply.lines().map(str::trim) {
        let Some(line) = line.strip_prefix(['-', '•', '*']).map(str::trim) else {
            continue;
        };
        let line = OMITTED
            .as_ref()
            .map_or(line.into(), |omitted| omitted.replace(line, ""));
        let line = line.as_ref();
        let has = telling(&super::sources::without(line));
        let told = if asks(line) { &mut asked } else { &mut told };
        let new = marks(line).difference(told).next().is_some();
        if has.len() >= MIN_WORDS && (new || part_in(&has, told) < REPEATED) {
            told.extend(has);
            out.push(format!("- {line}"));
        }
    }
    out
}

/// What the model did not add either, though it holds names or figures that are nowhere in the
/// summary: the sentences themselves, in quotes.
pub(super) fn quoted_as_they_are(
    left: &[(usize, String)],
    texts: &[(usize, String)],
    summary: &str,
    references: bool,
) -> Vec<String> {
    let told = words(summary);
    let strong = left.iter().filter(|(_, sentence)| {
        let new = marks(sentence).difference(&told).count();
        new >= NEW_MARKS && sentence.chars().count() <= LONGEST_QUOTE && !sentence.contains('«')
    });
    strong
        .take(MOST_QUOTES)
        .filter_map(|(place, sentence)| {
            let (number, text) = texts.get(*place)?;
            let who = author(text).map_or(String::new(), |name| format!("{name} : "));
            let end = if references {
                format!(" [M{number}]")
            } else {
                String::new()
            };
            Some(format!(
                "- {who}« {} »{end}.",
                sentence.trim_end_matches('.')
            ))
        })
        .collect()
}

/// `text` without the lines of a list that tell as a fact what `source` only asks, when another
/// line tells the question: a conclusion often says that all is confirmed.
pub(super) fn without_false_facts(text: &str, source: &str, summary: &str) -> String {
    let known = asked(summary);
    let mut questions = Vec::new();
    let mut facts = Vec::new();
    for sentence in source.lines().flat_map(sentences) {
        let list = if sentence.contains('?') {
            &mut questions
        } else {
            &mut facts
        };
        list.push(words(sentence));
    }
    let lines = text.lines().filter(|line| {
        let has = telling(&super::sources::without(line));
        if !line.starts_with("- ")
            || asks(line)
            || has.len() < MIN_WORDS
            || part_in(&has, &known) < SAME
        {
            return true;
        }
        let told = |list: &[HashSet<String>]| list.iter().any(|all| part_in(&has, all) >= SAME);
        !told(&questions) || told(&facts)
    });
    lines.collect::<Vec<_>>().join("\n")
}

/// `text` where each line that tells a question as a fact gives way to the line of `added` that
/// tells the question; that line is then taken out of `added`.
pub(super) fn corrected(text: &str, added: &mut Vec<String>) -> String {
    let lines = text.lines().map(|line| {
        let has = words(&super::sources::without(line));
        if asks(line) || has.len() < MIN_WORDS || !line.starts_with("- ") {
            return line.to_string();
        }
        let same = |new: &String| asks(new) && part_in(&has, &words(new)) >= REPEATED;
        match added.iter().position(same) {
            Some(n) => added.remove(n),
            None => line.to_string(),
        }
    });
    lines.collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "Email M1\nFrom: Zoe\n--- text ---\nBonjour Marc,\n\
        Le pont de Valserre a été dessiné par Delorme. La revue du 14 mai 1871 en parle, page 88.\n\
        L'entreprise Garnier avait aussi des parts dans la fonderie de Brévent.";

    #[test]
    fn what_a_summary_does_not_say_is_found() {
        let left = |summary: &str| -> Vec<String> {
            let texts = std::iter::once((1, TEXT));
            left_out(texts, summary)
                .into_iter()
                .map(|(_, s)| s)
                .collect()
        };
        assert_eq!(
            left("Delorme a dessiné le pont de Valserre. La revue de mai 1871 en parle, page 88."),
            [
                "La revue du 14 mai 1871 en parle, page 88.",
                "L'entreprise Garnier avait aussi des parts dans la fonderie de Brévent."
            ]
        );
        assert!(left(TEXT).is_empty());
        // a question told as a fact
        let question = "Qui avait fourni la fonte du pont ?";
        let left = |summary| left_out(std::iter::once((1, question)), summary).len();
        assert_eq!(left("La fonte du pont a été fournie par Garnier."), 1);
        assert_eq!(left("Zoe demande qui a fourni la fonte du pont."), 0);
        let summary = "- Zoe demande si Marc possède un dossier sur ce pont.";
        assert!(
            added(
                "- Marc est interrogé pour savoir s'il possède un dossier.",
                summary
            )
            .is_empty()
        );
    }

    #[test]
    fn a_summary_in_another_language_is_compared_by_its_names() {
        let left = |summary: &str| left_out(std::iter::once((1, TEXT)), summary);
        // the figures and the names only
        assert_eq!(
            left("Delorme designed the Valserre bridge (review of 14 May 1871, page 88).").len(),
            1
        );
    }

    #[test]
    fn the_references_of_a_document_are_known() {
        assert_eq!(
            references(
                "Ann. Ponts et Ch., 1888, p. 641.\nTrois travées de 38 mètres. Voir Bull. Soc. Ind., t. 7."
            ),
            "Ann. Ponts et Ch., 1888, p. 641.\nVoir Bull. Soc. Ind., t. 7.\n"
        );
    }

    #[test]
    fn what_the_model_leaves_out_twice_is_quoted() {
        let texts = [(3, TEXT.to_string())];
        let quote = "L'entreprise Garnier avait aussi des parts dans la fonderie de Brévent.";
        let left = [
            (0, quote.to_string()),
            (0, "Le pont est ouvert.".to_string()),
        ];
        let lines = |summary| quoted_as_they_are(&left, &texts, summary, true);
        assert_eq!(
            lines("Le pont."),
            [
                "- Zoe : « L'entreprise Garnier avait aussi des parts dans la fonderie de Brévent » [M3]."
            ]
        );
        assert!(lines("Garnier et Brévent.").is_empty());
    }

    #[test]
    fn only_new_lines_are_added() {
        let summary = "- Le pont de Valserre a été dessiné par Delorme.";
        let reply = "OK\n- Delorme a dessiné le pont de Valserre [M1].\n\
                     - Garnier avait des parts dans la fonderie de Brévent est omis [M1].";
        assert_eq!(
            added(reply, summary),
            ["- Garnier avait des parts dans la fonderie de Brévent [M1]."]
        );
        let mut new = vec!["- Zoe demande si Delorme a dessiné le pont de Valserre.".to_string()];
        assert_eq!(
            corrected(
                "Zoe écrit.\n- Delorme a dessiné le pont de Valserre [M1].",
                &mut new
            ),
            "Zoe écrit.\n- Zoe demande si Delorme a dessiné le pont de Valserre."
        );
        assert!(new.is_empty());
        let source = "Le pont a été refait en 1921, non ? Le cintre est en bois de chêne.";
        let text = "- Zoe demande si le pont a été refait en 1921 [M1].\n\
                    - Le pont refait en 1921 est confirmée [M1].\n\
                    - Le cintre est en bois de chêne [M1].";
        assert_eq!(without_false_facts(text, source, text).lines().count(), 2);
    }
}
