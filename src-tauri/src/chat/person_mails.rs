//! Which emails tell something about a person, for the summaries of the People view.
//!
//! The search finds every email where the address stands, even in copy of a talk between other
//! people. Kept: what the person wrote, what was written to that person alone or nearly, what the
//! owner of the mailbox sent them even with others, and what speaks of them. The other emails are
//! counted, not summed up.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;
use std::sync::atomic::{AtomicBool, Ordering};

use regex::Regex;

use super::{quoted, tools};
use crate::error::{AppError, Result};
use crate::index::people::{PeopleFilter, Person, fold};
use crate::index::{MAX_SEARCH_LIMIT, MessageSummary, SortOrder};
use crate::mbox::Address;
use crate::mcp::sanitize::Hygiene;
use crate::mcp::tools::body_text;
use crate::state::AppState;

/// An email to more people than this, the owner of the mailbox left out, is for a group.
const FEW: usize = 2;
/// Characters of an email where the name of the person is looked for.
const LOOKED: usize = 20_000;
/// Shortest name looked for alone.
const MIN_NAME: usize = 3;
/// Words of a line that greets someone, at most.
const GREETING: usize = 8;

/// `À : Paul Martin, Zoe Petit`: the name of a recipient is not a word about them.
static RECIPIENTS: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"(?i)^[>\s*]*(?:à|a|to|cc|cci|bcc)\s?:").ok());

/// The same in the headers put on one line by [`quoted`].
static RECIPIENTS_INSIDE: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"(?i),\s*\*?(?:à|to|cc)\s?:").ok());

/// What an email is to the person.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Role {
    /// Written by the person.
    Wrote,
    /// Written to the person.
    Received,
    /// Sent by the owner of the mailbox to several people, the person among them.
    WithOthers,
    /// Another email that speaks of the person.
    Mentioned,
    /// A talk between other people.
    Aside,
}

/// The person, as the emails name them.
#[derive(Debug, Clone, Default)]
pub(super) struct Who {
    pub(super) address: String,
    /// Shown name, or the address.
    pub(super) name: String,
    names: Vec<String>,
    /// The address of the owner of the mailbox, when it is known well enough to be "the user".
    pub(super) own: Option<String>,
    /// The same, or else the one that most of the emails share.
    main: Option<String>,
    wrote: bool,
    /// Another address with the same name, that wrote emails.
    pub(super) other: Option<String>,
}

fn lower(a: &Address) -> String {
    a.address.as_deref().unwrap_or("").trim().to_lowercase()
}

/// Words of a name or of a text, without accents nor capitals.
fn words(text: &str) -> Vec<String> {
    fold(text)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

/// The same words in any order: `MARTIN Paul`, `Paul Martin`.
fn same_name(a: &str, b: &str) -> bool {
    let (mut a, mut b) = (words(a), words(b));
    a.sort();
    b.sort();
    a.len() >= 2 && a == b
}

impl Who {
    pub(super) fn of(state: &AppState, mailbox: &str, address: &str) -> Result<Who> {
        let find = |query: &str| -> Result<Vec<Person>> {
            let filter = PeopleFilter {
                query: Some(query.to_string()),
                ..PeopleFilter::default()
            };
            Ok(state.people(mailbox, &filter, None)?.people)
        };
        let person = find(address)?.into_iter().find(|p| p.address == address);
        let own = tools::owner(state, mailbox);
        let main = match &own {
            Some(own) => Some(own.clone()),
            None => {
                let first = PeopleFilter {
                    limit: Some(1),
                    ..PeopleFilter::default()
                };
                let top = state
                    .people(mailbox, &first, None)?
                    .people
                    .into_iter()
                    .next();
                let total = state.search(mailbox, "", 0, 1, None)?.total;
                top.filter(|p| p.from_count > 0 && p.messages * 2 > total)
                    .map(|p| p.address.to_lowercase())
            }
        };
        let Some(person) = person else {
            return Ok(Who {
                address: address.to_string(),
                name: address.to_string(),
                own,
                main,
                ..Who::default()
            });
        };
        let wrote = person.from_count > 0;
        let name = person.name.clone().unwrap_or_default();
        let other = if wrote || words(&name).len() < 2 {
            None
        } else {
            find(&name)?
                .into_iter()
                .find(|p| {
                    p.address != address
                        && p.from_count > 0
                        && p.names.iter().any(|n| same_name(n, &name))
                })
                .map(|p| p.address)
        };
        let mut names = person.names;
        names.extend(person.name);
        names.retain(|n| !n.contains('@'));
        let shown = Hygiene::default().line(if name.is_empty() { address } else { &name }, 80);
        Ok(Who {
            address: address.to_string(),
            name: super::sources::without(&shown),
            names,
            own,
            main,
            wrote,
            other,
        })
    }

    pub(super) fn is_owner(&self) -> bool {
        self.own.as_deref() == Some(self.address.as_str())
    }

    /// What the app knows for sure, before what the model writes: the person wrote nothing.
    pub(super) fn silent(&self, french: bool) -> Option<String> {
        if self.wrote {
            return None;
        }
        let name = &self.name;
        Some(match (&self.other, french) {
            (None, true) => format!("{name} n'a écrit aucun mail de cette boîte."),
            (None, false) => format!("{name} wrote none of the emails of this mailbox."),
            (Some(other), true) => format!(
                "Aucun mail de cette boîte ne vient de l'adresse {} ; le même nom écrit depuis {other}.",
                self.address
            ),
            (Some(other), false) => format!(
                "No email of this mailbox comes from {}; the same name writes from {other}.",
                self.address
            ),
        })
    }

    /// What the first lines of the email tell; `Aside` still has to be read.
    pub(super) fn role(&self, m: &MessageSummary) -> Role {
        let author = m.from.first().map(lower).unwrap_or_default();
        if m.from.iter().any(|a| lower(a) == self.address) {
            return Role::Wrote;
        }
        if self.is_few(m) {
            return Role::Received;
        }
        if self.main.as_deref() == Some(author.as_str()) {
            return Role::WithOthers;
        }
        Role::Aside
    }

    /// Written to the person, alone or nearly.
    fn is_few(&self, m: &MessageSummary) -> bool {
        let to_them = m.to.iter().any(|a| lower(a) == self.address);
        let others: HashSet<String> =
            m.to.iter()
                .chain(&m.cc)
                .map(lower)
                .filter(|a| Some(a.as_str()) != self.main.as_deref())
                .collect();
        to_them && others.len() <= FEW
    }

    /// True when the text of an email speaks of the person, or answers them.
    fn is_named(&self, m: &MessageSummary, text: &str) -> bool {
        // A family name shared with someone of the email needs the first name with it.
        let shared: HashSet<String> = m
            .from
            .iter()
            .chain(&m.to)
            .chain(&m.cc)
            .filter(|a| lower(a) != self.address)
            .filter_map(|a| a.name.as_deref())
            .filter(|n| !self.names.iter().any(|own| same_name(own, n)))
            .flat_map(words)
            .collect();
        // The email itself, not the pile under it: each answer quotes everything before.
        match quoted::apart(text) {
            Some((own, older)) => {
                self.in_text(&own, &shared)
                    || older
                        .last()
                        .is_some_and(|o| self.wrote_head(&o.head, &shared))
            }
            None => {
                let own: Vec<&str> = text
                    .lines()
                    .filter(|l| !l.trim_start().starts_with('>'))
                    .collect();
                self.in_text(&own.join("\n"), &shared)
            }
        }
    }

    /// The line before a quote says that the person wrote it.
    fn wrote_head(&self, head: &str, shared: &HashSet<String>) -> bool {
        let author = RECIPIENTS_INSIDE
            .as_ref()
            .and_then(|r| r.split(head).next())
            .unwrap_or(head);
        author.to_lowercase().contains(&self.address) || self.in_text(author, shared)
    }

    fn in_text(&self, text: &str, shared: &HashSet<String>) -> bool {
        let lines: Vec<&str> = text
            .lines()
            .filter(|l| !RECIPIENTS.as_ref().is_some_and(|r| r.is_match(l)))
            .collect();
        // Words as they are written, to tell a name from a common word.
        let written: Vec<&str> = lines
            .iter()
            .flat_map(|l| l.split(|c: char| !c.is_alphanumeric()))
            .filter(|w| !w.is_empty())
            .collect();
        let folded: Vec<String> = written.iter().map(|w| fold(w)).collect();
        self.names.iter().any(|name| {
            let parts = words(name);
            let [first, .., last] = parts.as_slice() else {
                return false;
            };
            let whole = folded.windows(parts.len()).any(|w| {
                let mut w = w.to_vec();
                w.sort();
                let mut p = parts.clone();
                p.sort();
                w == p
            });
            // `MARTIN Paul`: the family name is the one in capitals.
            let caps = name
                .split_whitespace()
                .next()
                .is_some_and(|w| w.len() > 1 && !w.chars().any(char::is_lowercase))
                && name.chars().any(char::is_lowercase);
            let (given, family) = if caps { (last, first) } else { (first, last) };
            let alone = |w: &String| w.chars().count() >= MIN_NAME && !shared.contains(w);
            let by_family = alone(family)
                && written
                    .iter()
                    .zip(&folded)
                    .any(|(w, f)| f == family && w.chars().next().is_some_and(char::is_uppercase));
            let greeted = alone(given)
                && lines.iter().any(|l| {
                    let l = words(l);
                    l.len() <= GREETING
                        && l.contains(given)
                        && l.first().is_some_and(|w| {
                            w == given
                                || ["bonjour", "bonsoir", "cher", "chere", "chers", "salut"]
                                    .contains(&w.as_str())
                                || ["hello", "hi", "dear", "merci", "thanks"].contains(&w.as_str())
                        })
                });
            whole || by_family || greeted
        })
    }
}

/// The emails to sum up, oldest first, with what each one is to the person.
#[derive(Debug, Default)]
pub(super) struct Chosen {
    pub(super) mails: Vec<MessageSummary>,
    pub(super) roles: HashMap<u64, Role>,
    /// Emails between other people, left out.
    pub(super) aside: usize,
    /// Nothing else was found: `mails` are the first ones of these talks.
    pub(super) only_aside: bool,
}

/// Every email found by a query, oldest first.
pub(super) fn all(state: &AppState, mailbox: &str, query: &str) -> Result<Vec<MessageSummary>> {
    let mut found: Vec<MessageSummary> = Vec::new();
    loop {
        let order = Some(SortOrder::DateAsc);
        let page = state.search(mailbox, query, found.len(), MAX_SEARCH_LIMIT, order)?;
        let more = !page.items.is_empty();
        found.extend(page.items);
        if !more || found.len() as u64 >= page.total {
            return Ok(found);
        }
    }
}

/// Chooses among the emails found, opening those that the first lines do not settle when `read` is
/// true. `None` when `cancel` was raised.
pub(super) fn choose(
    state: &AppState,
    mailbox: &str,
    who: &Who,
    found: Vec<MessageSummary>,
    read: bool,
    cancel: &AtomicBool,
) -> Result<Option<Chosen>> {
    let mut out = Chosen::default();
    let mut aside = Vec::new();
    for m in found {
        if cancel.load(Ordering::SeqCst) {
            return Ok(None);
        }
        let mut role = if who.is_owner() {
            Role::Wrote
        } else {
            who.role(&m)
        };
        if role == Role::Aside && read && who.is_named(&m, &text(state, mailbox, &m)?) {
            role = Role::Mentioned;
        }
        if role == Role::Aside {
            aside.push(m);
            continue;
        }
        out.roles.insert(m.id, role);
        out.mails.push(m);
    }
    out.aside = aside.len();
    if out.mails.is_empty() {
        // What was sent to them, without what the others answered.
        let mut threads = HashSet::new();
        aside.retain(|m| m.thread_id.is_empty() || threads.insert(m.thread_id.clone()));
        out.aside -= aside.len();
        out.only_aside = true;
        out.roles = aside.iter().map(|m| (m.id, Role::Aside)).collect();
        out.mails = aside;
    }
    Ok(Some(out))
}

fn text(state: &AppState, mailbox: &str, m: &MessageSummary) -> Result<String> {
    let raw = match state.raw_bytes_capped(mailbox, m.id, tools::READ_BYTES) {
        Ok(raw) => raw,
        Err(AppError::MessageNotFound(_)) => return Ok(String::new()),
        Err(e) => return Err(e),
    };
    let parsed = std::panic::catch_unwind(|| crate::mbox::parse_message(&raw)).unwrap_or_default();
    Ok(body_text(&mut Hygiene::default(), &parsed, LOOKED).text)
}

/// An email to a group without the pile of what the others wrote before: its own text, and the
/// message it answers, to be understood.
pub(super) fn without_pile(text: &str) -> Option<String> {
    let (own, older) = quoted::apart(text)?;
    let last = older.last()?;
    let quote: Vec<String> = last.text.lines().map(|l| format!("> {l}")).collect();
    Some(format!("{own}\n\n{}\n{}", last.head, quote.join("\n")))
}

#[cfg(test)]
mod tests {
    use super::super::testing;
    use super::*;

    const LEA: &str = "Lea Morvan <lea@x.example>";
    const OWNER: &str = "Marc Aubert <marc@x.example>";
    const JEAN: &str = "Jean Roche <jean@x.example>";
    const ANNE: &str = "Anne Morin <anne@x.example>";
    const PAUL: &str = "Paul Vidal <paul@x.example>";

    fn mbox(mails: &[(&str, String, &str)]) -> String {
        let mut out = String::new();
        for (i, (from, to, text)) in mails.iter().enumerate() {
            out.push_str(&format!(
                "From a@b Mon Oct  5 00:00:00 2026\nFrom: {from}\nTo: {to}\n\
                 Date: {} Jan 2001 09:00:00 +0000\nSubject: Sujet {i}\nMessage-ID: <{i}@z>\n\
                 Content-Type: text/plain; charset=utf-8\n\n{text}\n\n",
                1 + i % 28,
            ));
        }
        out
    }

    fn group(to: &[&str]) -> String {
        to.join(", ")
    }

    fn roles(mails: &[(&str, String, &str)], address: &str) -> (Vec<(u64, Role)>, Chosen, Who) {
        let (state, id, _tmp) = testing::open(&mbox(mails));
        let who = Who::of(&state, &id, address).expect("who");
        let query = super::super::person::query(address);
        let found = all(&state, &id, &query).expect("found");
        let go_on = AtomicBool::new(false);
        let chosen = choose(&state, &id, &who, found, true, &go_on)
            .expect("ok")
            .expect("kept");
        let mut list: Vec<(u64, Role)> = chosen.roles.iter().map(|(i, r)| (*i, *r)).collect();
        list.sort_by_key(|(i, _)| *i);
        (list, chosen, who)
    }

    #[test]
    fn a_talk_between_other_people_is_left_out() {
        let everyone = [LEA, OWNER, ANNE, PAUL];
        let (list, chosen, who) = roles(
            &[
                (OWNER, group(&[LEA, JEAN, ANNE, PAUL]), "La culée a bougé."),
                (
                    JEAN,
                    group(&everyone),
                    "Il faut des sondages.\n\nLe 1 janvier 2001, Marc Aubert a écrit :\n> La culée a bougé.",
                ),
                (LEA, group(&[OWNER, JEAN, ANNE, PAUL]), "J'ai les plans."),
                (
                    JEAN,
                    group(&everyone),
                    "Merci.\n\nLe 3 janvier 2001, Lea Morvan a écrit :\n> J'ai les plans.",
                ),
                // her message is two answers down: the talk went on
                (
                    ANNE,
                    group(&everyone),
                    "De rien.\n\nLe 4 janvier 2001, Jean Roche a écrit :\n> Merci.\n>\n> Le 3 janvier 2001, Lea Morvan a écrit :\n>> J'ai les plans.",
                ),
                (
                    PAUL,
                    group(&everyone),
                    "Les calculs de Mme Morvan sont justes.",
                ),
                (
                    PAUL,
                    group(&everyone),
                    "Bonjour Lea,\nBonjour Jean,\nÀ lundi.",
                ),
                (
                    ANNE,
                    group(&everyone),
                    "À : Lea Morvan, Jean Roche\nLe béton est coulé.",
                ),
                (JEAN, LEA.to_string(), "Tu passes au bureau ?"),
                (OWNER, JEAN.to_string(), "Sans rapport."),
                (OWNER, JEAN.to_string(), "Encore."),
            ],
            "lea@x.example",
        );
        use Role::*;
        assert_eq!(
            list,
            [
                (0, WithOthers),
                (2, Wrote),
                (3, Mentioned),
                (5, Mentioned),
                (6, Mentioned),
                (8, Received)
            ]
        );
        assert_eq!((chosen.aside, chosen.only_aside), (3, false));
        assert_eq!(who.silent(true), None);
    }

    #[test]
    fn someone_who_wrote_nothing_is_said_so() {
        let mails = [
            (JEAN, group(&[LEA, ANNE, PAUL]), "La culée a bougé."),
            (ANNE, group(&[LEA, JEAN, PAUL]), "D'accord."),
            (OWNER, "autre@x.example".to_string(), "Sans rapport."),
            (OWNER, "autre@x.example".to_string(), "Encore."),
        ];
        let (list, chosen, who) = roles(&mails, "lea@x.example");
        assert!(chosen.only_aside);
        assert_eq!(list.len(), 2);
        let first = who.silent(true).expect("silent");
        assert_eq!(first, "Lea Morvan n'a écrit aucun mail de cette boîte.");
        // the same person writes from another address
        let elsewhere = [
            (JEAN, LEA.to_string(), "Tu viens ?"),
            ("MORVAN Léa <lea@home.example>", JEAN.to_string(), "Oui."),
        ];
        let (_, _, who) = roles(&elsewhere, "lea@x.example");
        assert_eq!(who.other.as_deref(), Some("lea@home.example"));
        assert!(!who.silent(true).expect("silent").contains("n'a écrit"));
    }

    #[test]
    fn a_name_is_not_a_common_word() {
        let who = Who {
            names: vec!["Jean Roche".into()],
            ..Who::default()
        };
        let none = HashSet::new();
        assert!(!who.in_text("La roche est dure. Voir Jean Martin.", &none));
        assert!(who.in_text("Vu avec M. Roche hier.", &none));
        assert!(who.in_text("ROCHE Jean viendra.", &none));
        // another Roche is in the email
        let shared = HashSet::from(["roche".to_string()]);
        assert!(!who.in_text("Vu avec M. Roche hier.", &shared));
        assert!(who.in_text("Vu avec Jean Roche hier.", &shared));
        assert!(!who.in_text("Cc : Jean Roche, Paul Vidal", &none));
        assert!(who.in_text("Merci Jean !", &none));
    }

    #[test]
    fn only_the_message_answered_stays_under_an_email() {
        let text = "Oui.\n\nLe 4 janvier 2001, Jean a écrit :\n> On coule ?\n>\n> Le 3 janvier 2001, Anne a écrit :\n>> Le coffrage est prêt.";
        assert_eq!(
            without_pile(text).as_deref(),
            Some("Oui.\n\nLe 4 janvier 2001, Jean a écrit :\n> On coule ?")
        );
        assert_eq!(without_pile("Oui."), None);
    }
}
