//! Asks the questions of `tests-nuit/modeles/questions.json` to one model, through the chat engine
//! of Ibidem, on an invented mailbox. Run by `tests-nuit/modeles/comparer.py`, never alone: that
//! script makes the mailbox and an empty data folder, so the real mail is out of reach.
//!
//! Prints one JSON object per question.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use mbox_viewer_lib::chat::{Chat, Question, engine::Progress, ollama, total_memory};
use mbox_viewer_lib::index::indexer::IndexingProgress;
use mbox_viewer_lib::state::{AppState, Emitter, MailboxInfo, MailboxStatus, PeopleProgress};
use serde_json::{Value, json};

struct Quiet;
impl Emitter for Quiet {
    fn emit_progress(&self, _: &IndexingProgress) {}
    fn emit_mailbox(&self, _: &MailboxInfo) {}
    fn emit_people_progress(&self, _: &PeopleProgress) {}
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [mbox, data, questions, model, round] = args.as_slice() else {
        return Err("usage: comparer_modeles MBOX DATA QUESTIONS MODEL ROUND".into());
    };
    let questions: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(questions)?)?;
    let state = AppState::new(PathBuf::from(data));
    let id = state.open_mailbox(Path::new(mbox), Arc::new(Quiet))?.id;
    let start = Instant::now();
    while !state
        .list()
        .iter()
        .any(|m| m.id == id && m.status == MailboxStatus::Ready)
    {
        if start.elapsed() > Duration::from_secs(60) {
            return Err("the mailbox is not indexed after one minute".into());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let chat = Chat::new(ollama::local_transport(), total_memory());
    for q in &questions {
        let field = |key: &str| q.get(key).and_then(Value::as_str).unwrap_or_default();
        // Two questions with the same "session" are one conversation.
        let session = match field("session") {
            "" => field("id"),
            shared => shared,
        };
        let question = Question {
            session,
            mailbox: &id,
            model,
            text: field("question"),
            open_mail: None,
            summary: false,
            thread: false,
            french: true,
        };
        let begin = Instant::now();
        let mut first = None;
        let mut steps = Vec::new();
        let r = chat.ask(&state, &question, &mut |p| match p {
            Progress::Step(s) => steps.push(json!([s.tool, s.detail, s.count])),
            Progress::Delta { .. } => {
                first.get_or_insert_with(|| begin.elapsed().as_secs_f64());
            }
            // What was written was not the answer.
            Progress::Reset => first = None,
        });
        let mut line = json!({
            "model": model,
            "round": round,
            "id": field("id"),
            "seconds": begin.elapsed().as_secs_f64(),
            "first_word": first,
            "steps": steps,
        });
        match r {
            Ok(a) => {
                line["answer"] = json!(a.text);
                line["sources"] = json!(a.sources);
            }
            Err(e) => line["error"] = json!(format!("{e:?}")),
        }
        println!("{line}");
        std::io::stdout().flush()?;
    }
    Ok(())
}
