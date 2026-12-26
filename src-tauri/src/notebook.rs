//! Notebook: passages of emails and texts of the local model that the user chose to keep, each one
//! with the emails it comes from (`<data dir>/notebook.json`). One notebook for every mailbox; the
//! mail itself is never modified.
//!
//! The sender, date and subject of a source are copied into the note, so that it still says where
//! it comes from once its mailbox is gone: removing a mailbox leaves the notebook as it is. A
//! source is found again by its annotation key ([`crate::annotations::message_key`]), which does
//! not depend on the index nor on the mailbox.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::annotations::lock_file;
use crate::error::{AppError, Result};
use crate::index::MessageSummary;
use crate::state::{AppState, write_atomic};

const NOTEBOOK_FILE: &str = "notebook.json";
const FORMAT_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoteKind {
    /// Text selected in an email.
    Passage,
    /// Summary written by the model.
    Summary,
    /// Answer of the chat.
    Answer,
}

/// Attached file that a source is about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceFile {
    pub index: u32,
    pub name: String,
}

/// Email that a note comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoteSource {
    /// `M3`, as written in the text; `None` for a passage.
    pub reference: Option<String>,
    pub mailbox_id: String,
    /// Annotation key of the email.
    pub key: String,
    pub from: String,
    /// Unix seconds.
    pub date: Option<i64>,
    pub subject: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<SourceFile>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    pub id: String,
    pub kind: NoteKind,
    pub text: String,
    /// What the text is about: the question asked, the person summed up.
    pub title: Option<String>,
    /// The model that wrote the text; `None` for a passage.
    pub model: Option<String>,
    pub sources: Vec<NoteSource>,
    /// Unix milliseconds.
    pub created_at: i64,
}

/// Source of a note to keep, as the screen knows it: by its id, else by its stable key.
#[derive(Debug, Clone, Deserialize)]
pub struct NewSource {
    pub reference: Option<String>,
    #[serde(default)]
    pub id: Option<u64>,
    #[serde(default)]
    pub key: Option<String>,
    #[serde(default)]
    pub file: Option<SourceFile>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NewNote {
    pub mailbox_id: String,
    pub kind: NoteKind,
    pub text: String,
    pub title: Option<String>,
    pub model: Option<String>,
    pub sources: Vec<NewSource>,
}

/// Where the email of a source is now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FoundSource {
    pub mailbox_id: String,
    pub id: u64,
}

#[derive(Debug, Serialize, Deserialize)]
struct NotebookFile {
    version: u32,
    /// Oldest first.
    notes: Vec<Note>,
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_millis()).ok())
        .unwrap_or_default()
}

fn sender(m: &MessageSummary) -> String {
    m.from
        .first()
        .and_then(|a| {
            [&a.name, &a.address]
                .into_iter()
                .flatten()
                .map(|s| s.trim())
                .find(|s| !s.is_empty())
        })
        .unwrap_or_default()
        .to_string()
}

impl AppState {
    fn notebook_path(&self) -> PathBuf {
        self.data_dir.join(NOTEBOOK_FILE)
    }

    /// The notes on disk. A file that cannot be read is an error, never an empty notebook: the
    /// next note would replace what the user kept.
    fn read_notebook(&self) -> Result<Vec<Note>> {
        let bytes = match std::fs::read(self.notebook_path()) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e.into()),
        };
        let file: NotebookFile = serde_json::from_slice(&bytes)?;
        if file.version > FORMAT_VERSION {
            return Err(AppError::Other(format!(
                "{NOTEBOOK_FILE} was written by a later version"
            )));
        }
        Ok(file.notes)
    }

    fn change_notebook<T>(&self, change: impl FnOnce(&mut Vec<Note>) -> T) -> Result<T> {
        let path = self.notebook_path();
        let _lock = lock_file(&path)?;
        let mut notes = self.read_notebook()?;
        let before = notes.clone();
        let out = change(&mut notes);
        if notes != before {
            let file = NotebookFile {
                version: FORMAT_VERSION,
                notes,
            };
            write_atomic(&path, &serde_json::to_vec_pretty(&file)?)?;
        }
        Ok(out)
    }

    /// Every note, the last one kept first.
    pub fn notebook(&self) -> Result<Vec<Note>> {
        let mut notes = self.read_notebook()?;
        notes.reverse();
        Ok(notes)
    }

    /// Keeps a text with its sources, read from the index. The same text of the same emails is
    /// kept once: the note already there is returned.
    pub fn add_note(&self, new: NewNote) -> Result<Note> {
        let text = new.text.trim();
        if text.is_empty() {
            return Err(AppError::Other("empty note".into()));
        }
        let index = self.get_index(&new.mailbox_id)?;
        let ids: Vec<u64> = new.sources.iter().filter_map(|s| s.id).collect();
        let keys: Vec<String> = new.sources.iter().filter_map(|s| s.key.clone()).collect();
        let mut key_of: HashMap<u64, String> = index.keys_for_ids(&ids)?.into_iter().collect();
        let mut id_of = HashMap::new();
        for (id, key) in index.ids_for_keys(&keys)? {
            // several emails may share a key: the first one
            id_of.entry(key.clone()).or_insert(id);
            key_of.insert(id, key);
        }
        let mut sources = Vec::with_capacity(new.sources.len());
        for source in new.sources {
            let by_key = || id_of.get(source.key.as_ref()?).copied();
            let Some(id) = source.id.or_else(by_key) else {
                continue;
            };
            let (Some(key), Some(mail)) = (key_of.get(&id), index.summary(id)?) else {
                continue;
            };
            sources.push(NoteSource {
                reference: source.reference,
                mailbox_id: new.mailbox_id.clone(),
                key: key.clone(),
                from: sender(&mail),
                date: mail.date,
                subject: mail.subject,
                file: source.file,
            });
        }
        if new.kind == NoteKind::Passage && sources.is_empty() {
            let id = ids.first().copied().unwrap_or_default();
            return Err(AppError::MessageNotFound(id));
        }
        self.change_notebook(|notes| {
            if let Some(known) = notes
                .iter()
                .find(|n| n.text == text && n.sources == sources)
            {
                return known.clone();
            }
            // Two notes of the same millisecond still have an id each.
            let mut created_at = now_ms();
            while notes.iter().any(|n| n.id == format!("{created_at:x}")) {
                created_at += 1;
            }
            let note = Note {
                id: format!("{created_at:x}"),
                kind: new.kind,
                text: text.to_string(),
                title: new.title.filter(|t| !t.trim().is_empty()),
                model: new.model,
                sources,
                created_at,
            };
            notes.push(note.clone());
            note
        })
    }

    pub fn remove_note(&self, id: &str) -> Result<()> {
        self.change_notebook(|notes| notes.retain(|n| n.id != id))
    }

    /// Puts back a note just removed, where it was.
    pub fn restore_note(&self, note: Note) -> Result<()> {
        self.change_notebook(|notes| {
            if notes.iter().any(|n| n.id == note.id) {
                return;
            }
            let at = notes
                .iter()
                .position(|n| n.created_at > note.created_at)
                .unwrap_or(notes.len());
            notes.insert(at, note);
        })
    }

    /// The email of a source: in its mailbox, else in any other one that can be read now.
    pub fn find_note_source(&self, mailbox_id: &str, key: &str) -> Option<FoundSource> {
        let mut ids: Vec<String> = self.list().into_iter().map(|m| m.id).collect();
        ids.sort_by_key(|id| id != mailbox_id);
        let keys = [key.to_string()];
        ids.into_iter().find_map(|mailbox_id| {
            let found = self.get_index(&mailbox_id).ok()?.ids_for_keys(&keys).ok()?;
            let (id, _) = found.first()?;
            Some(FoundSource {
                mailbox_id,
                id: *id,
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::testing;

    fn new_note(mailbox: &str, text: &str, sources: &[(Option<&str>, u64)]) -> NewNote {
        NewNote {
            mailbox_id: mailbox.to_string(),
            kind: if sources.iter().any(|(r, _)| r.is_some()) {
                NoteKind::Answer
            } else {
                NoteKind::Passage
            },
            text: text.to_string(),
            title: None,
            model: None,
            sources: sources
                .iter()
                .map(|(reference, id)| NewSource {
                    reference: reference.map(str::to_string),
                    id: Some(*id),
                    key: None,
                    file: None,
                })
                .collect(),
        }
    }

    fn texts(state: &AppState) -> Vec<String> {
        let notes = state.notebook().expect("notebook");
        notes.into_iter().map(|n| n.text).collect()
    }

    #[test]
    fn a_note_keeps_its_sources_and_is_kept_once() {
        let (state, id, _tmp) = testing::open(testing::MBOX);
        assert!(state.notebook().expect("empty").is_empty());
        let passage = new_note(&id, "  un entretien jeudi \n", &[(None, 2)]);
        let first = state.add_note(passage.clone()).expect("note");
        assert_eq!(first.text, "un entretien jeudi");
        let [source] = first.sources.as_slice() else {
            panic!("{:?}", first.sources);
        };
        assert_eq!(source.from, "Lucie Martin");
        assert_eq!(source.subject, "Votre candidature de stage");
        assert_eq!(source.key, "mid:3@x");
        assert!(source.date.is_some());
        assert_eq!(state.add_note(passage).expect("same").id, first.id);
        let answer = new_note(&id, "Deux [M1] [M2]", &[(Some("M1"), 0), (Some("M2"), 1)]);
        let answer = state.add_note(answer).expect("answer");
        assert_ne!(answer.id, first.id);
        // a source known by its key only
        let mut by_key = new_note(&id, "Un entretien [M7]", &[(Some("M7"), 0)]);
        by_key.sources[0].id = None;
        by_key.sources[0].key = Some("mid:3@x".into());
        by_key.sources[0].file = Some(SourceFile {
            index: 0,
            name: "cv.pdf".into(),
        });
        let by_key = state.add_note(by_key).expect("by key");
        assert_eq!(by_key.sources[0].from, "Lucie Martin");
        assert!(by_key.sources[0].file.is_some());
        state.remove_note(&by_key.id).expect("remove");
        assert_eq!(answer.sources[1].reference.as_deref(), Some("M2"));
        assert_eq!(answer.sources[1].from, "Free");
        // the last one kept comes first
        assert_eq!(state.notebook().expect("notes"), [answer, first]);
    }

    #[test]
    fn a_note_without_text_or_without_its_email_is_refused() {
        let (state, id, _tmp) = testing::open(testing::MBOX);
        assert!(state.add_note(new_note(&id, " ", &[(None, 2)])).is_err());
        assert!(state.add_note(new_note(&id, "a", &[(None, 99)])).is_err());
        assert!(state.add_note(new_note("nope", "a", &[(None, 1)])).is_err());
        assert!(state.notebook().expect("notes").is_empty());
    }

    #[test]
    fn a_note_removed_can_be_put_back_in_its_place() {
        let (state, id, _tmp) = testing::open(testing::MBOX);
        for text in ["a", "b", "c"] {
            state
                .add_note(new_note(&id, text, &[(None, 1)]))
                .expect("note");
        }
        let b = state.notebook().expect("notes")[1].clone();
        state.remove_note(&b.id).expect("remove");
        assert_eq!(texts(&state), ["c", "a"]);
        state.restore_note(b.clone()).expect("restore");
        state.restore_note(b).expect("twice");
        assert_eq!(texts(&state), ["c", "b", "a"]);
    }

    #[test]
    fn the_notebook_outlives_its_mailbox() {
        let (state, id, _tmp) = testing::open(testing::MBOX);
        let note = state
            .add_note(new_note(&id, "jeudi", &[(None, 2)]))
            .expect("note");
        let key = note.sources[0].key.clone();
        let found = state.find_note_source(&id, &key).expect("found");
        assert_eq!((found.mailbox_id.as_str(), found.id), (id.as_str(), 2));
        // kept from a mailbox opened from another file: found in this one
        assert_eq!(state.find_note_source("old", &key), Some(found));
        assert_eq!(state.find_note_source(&id, "mid:other"), None);
        state.remove(&id).expect("remove");
        assert_eq!(state.notebook().expect("notes"), [note]);
        assert_eq!(state.find_note_source(&id, &key), None);
    }

    #[test]
    fn an_unreadable_notebook_is_never_replaced() {
        let (state, id, _tmp) = testing::open(testing::MBOX);
        for content in ["{", r#"{"version":2,"notes":[]}"#] {
            std::fs::write(state.notebook_path(), content).expect("write");
            assert!(state.notebook().is_err());
            assert!(state.add_note(new_note(&id, "a", &[(None, 1)])).is_err());
            let kept = std::fs::read_to_string(state.notebook_path()).expect("read");
            assert_eq!(kept, content);
        }
    }
}
