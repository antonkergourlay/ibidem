//! Writes the sentence of the People view for the people of an invented mailbox, with one model.
//! Development aid: `resumer_personnes MBOX DATA MODEL [MOST [PERSON]]`, DATA being an empty folder, so the
//! real mail is out of reach. Prints one line per person; with PERSON, a part of an address, the
//! full summary of the people whose address contains it.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use mbox_viewer_lib::chat::{Chat, ollama, person::PersonRequest, total_memory};
use mbox_viewer_lib::index::PeopleFilter;
use mbox_viewer_lib::index::indexer::IndexingProgress;
use mbox_viewer_lib::state::{AppState, Emitter, MailboxInfo, MailboxStatus, PeopleProgress};

struct Quiet;
impl Emitter for Quiet {
    fn emit_progress(&self, _: &IndexingProgress) {}
    fn emit_mailbox(&self, _: &MailboxInfo) {}
    fn emit_people_progress(&self, _: &PeopleProgress) {}
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [mbox, data, model, most @ ..] = args.as_slice() else {
        return Err("usage: resumer_personnes MBOX DATA MODEL [MOST [PERSON]]".into());
    };
    let person = most.get(1);
    let most = most.first().map_or(Ok(20), |n| n.parse())?;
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
    let filter = PeopleFilter {
        limit: Some(most),
        ..PeopleFilter::default()
    };
    let chat = Chat::new(ollama::local_transport(), total_memory());
    for p in state.people(&id, &filter, None)?.people {
        if person.is_some_and(|part| !p.address.contains(part.as_str())) {
            continue;
        }
        let begin = Instant::now();
        let request = PersonRequest {
            mailbox: &id,
            address: &p.address,
            messages: p.messages,
            model,
            french: true,
        };
        let r = chat.person_summary(&state, &request);
        let text = match r {
            Ok(Some(s)) => s.text,
            Ok(None) => "(nothing)".into(),
            Err(e) => format!("(error) {e}"),
        };
        println!(
            "{:5.1} s  {} ({}): {text}",
            begin.elapsed().as_secs_f64(),
            p.address,
            p.messages
        );
        while person.is_some() {
            let begin = Instant::now();
            let step = chat.person_full_summary(&state, &request, false)?;
            let Some(full) = step.and_then(|s| s.full) else {
                break;
            };
            let seconds = begin.elapsed().as_secs_f64();
            println!("{seconds:5.1} s  part {} of {}", full.done, full.total);
            if full.done == full.total {
                println!("{} emails read\n{}", full.read, full.text);
                break;
            }
        }
    }
    Ok(())
}
