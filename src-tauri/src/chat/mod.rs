//! Chat about a mailbox with a model that runs on this computer, through Ollama.
//!
//! - [`ollama`]: the client (this computer only, never a cloud model).
//! - [`runtime`]: finds, installs, starts and stops Ollama.
//! - [`tools`]: what the model can do: search, read, count, find a contact. Read-only.
//! - [`engine`]: one question, from the first search to the answer and its sources.
//! - [`open_mail`]: the email open on the screen, and its summary.
//! - [`thread_full`]: the summary of its whole conversation.
//! - [`person`]: one sentence on the emails exchanged with a person.
//! - `person_mails`: which emails concern a person, for both summaries.
//! - `sources`: finds the email behind each sentence of [`person_full`].
//! - [`person_full`]: the full summary under it, from the text of the emails.
//!
//! Conversations live in memory: nothing is written to disk, and they end with the app. Only the
//! sentences and summaries of [`person`] are kept, in the data folder of the app.

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde::Serialize;

use crate::error::{AppError, Result};
use crate::messages::ErrorCode;
use crate::state::AppState;

pub mod engine;
pub mod files;
pub mod ollama;
mod exact;
mod left_out;
mod mail_full;
mod open_mail;
pub mod person;
pub mod person_full;
mod person_mails;
pub mod runtime;
mod quoted;
mod sources;
mod tidy;
mod thread_full;
pub mod tools;

use engine::{Answer, Ask, Limits, Progress, Session, Turn, TurnError};
use ollama::{InstalledModel, OllamaError, Transport};
use runtime::Runtime;

const GIB: u64 = 1024 * 1024 * 1024;

/// A model proposed by the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Proposal {
    pub name: &'static str,
    /// Size of the download, in bytes (ollama.com, December 2026).
    pub size: u64,
    /// Memory of the computer it needs to stay comfortable, in GiB.
    pub min_ram_gib: u64,
}

const fn proposal(name: &'static str, tenths_of_gb: u64, min_ram_gib: u64) -> Proposal {
    Proposal {
        name,
        size: tenths_of_gb * 100_000_000,
        min_ram_gib,
    }
}

/// The most accurate of the models tried with the tools of Ibidem; slow without a graphics chip.
const GEMMA_12B: &str = "gemma4:12b-it-qat";

/// Models proposed, all able to use tools and to speak French.
pub const PROPOSALS: [Proposal; 6] = [
    proposal(GEMMA_12B, 72, 16),
    proposal("qwen3.5:9b", 66, 16),
    proposal("qwen3.5:4b", 34, 8),
    proposal("qwen3.5:2b", 27, 0),
    proposal("ministral-3:8b", 60, 16),
    proposal("ministral-3:3b", 30, 8),
];

/// `ram` in GiB, rounded: a computer sold with 16 GB may report a little less.
fn gib(ram: u64) -> u64 {
    (ram + GIB / 2) / GIB
}

/// Ollama computes on the graphics chip: always on a Mac with an Apple chip. Elsewhere it is not
/// looked for, and the answer is no: a model too small is better than minutes of waiting.
pub const FAST_GRAPHICS: bool = cfg!(all(target_os = "macos", target_arch = "aarch64"));

/// The model for a computer with `ram` bytes of memory. Unknown memory (0): the middle one.
/// Without a fast graphics chip, 16 GB do not call for a bigger model: in our tests Qwen 9B took
/// twice the time of the 4B for no better answers.
pub fn recommended(ram: u64, fast_graphics: bool) -> &'static str {
    match gib(ram) {
        0 => "qwen3.5:4b",
        1..=7 => "qwen3.5:2b",
        16.. if fast_graphics => GEMMA_12B,
        _ => "qwen3.5:4b",
    }
}

pub fn limits(ram: u64) -> Limits {
    if gib(ram) >= 16 {
        Limits {
            num_ctx: 16384,
            body_chars: 6000,
        }
    } else {
        Limits {
            num_ctx: 8192,
            body_chars: 3500,
        }
    }
}

/// Memory of the computer in bytes (0 when unknown).
pub fn total_memory() -> u64 {
    match sysinfo::System::new() {
        Ok(mut system) => {
            system.refresh_memory();
            system.total_memory()
        }
        Err(e) => {
            log::warn!("chat: memory of the computer unknown: {e}");
            0
        }
    }
}

/// What the panel needs to know before a conversation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChatStatus {
    /// Ollama answers.
    pub running: bool,
    /// Ollama is on the computer (always `true` when it runs): [`Chat::start_ollama`] starts it.
    pub installed: bool,
    /// Bytes of Ollama itself, downloaded with the first model when it is not on the computer;
    /// `None` when Ibidem cannot install it here.
    pub engine_size: Option<u64>,
    pub version: Option<String>,
    pub ram_bytes: u64,
    pub recommended: &'static str,
    /// The computer has less memory than the proposed models like: short or clumsy answers.
    pub low_memory: bool,
    pub models: Vec<InstalledModel>,
    pub proposals: Vec<Proposal>,
}

/// Progress of the download of a model, Ollama included when it comes with it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PullProgress {
    pub model: String,
    pub done: u64,
    pub total: u64,
}

/// State of the chat, managed by Tauri next to [`AppState`].
pub struct Chat {
    transport: Arc<dyn Transport>,
    /// `None` in the tests: Ollama is the scripted transport.
    runtime: Option<Runtime>,
    ram: u64,
    sessions: Mutex<HashMap<String, Session>>,
    /// Flags of the turns and the download in progress.
    running: Mutex<HashMap<String, Arc<AtomicBool>>>,
    /// Flag of the last summary of a person asked for.
    summary: Mutex<Arc<AtomicBool>>,
    /// Emails of the full summary in progress.
    plan: Mutex<Option<person_full::Plan>>,
}

const PULL: &str = "pull";
/// Before a download cut by the network goes on.
const RETRY_WAIT: std::time::Duration = std::time::Duration::from_secs(3);

/// Conversations kept; the panel uses one per mailbox.
const MAX_SESSIONS: usize = 50;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Removes the flag of a job when it ends, however it ends.
struct Running<'a>(&'a Chat, String);

impl Drop for Running<'_> {
    fn drop(&mut self) {
        lock(&self.0.running).remove(&self.1);
    }
}

/// The question and what surrounds it.
pub struct Question<'a> {
    pub session: &'a str,
    pub mailbox: &'a str,
    pub model: &'a str,
    pub text: &'a str,
    /// Email open on the screen.
    pub open_mail: Option<u64>,
    /// The answer is a full summary of `open_mail`.
    pub summary: bool,
    /// That summary covers the whole conversation (thread) of `open_mail`.
    pub thread: bool,
    pub french: bool,
}

impl Chat {
    /// The chat of the app; `data_dir`: its data folder.
    pub fn open(data_dir: &Path) -> Self {
        let client = ollama::local_transport();
        let mut chat = Self::new(client.clone(), total_memory());
        chat.runtime = Some(Runtime::new(client, data_dir));
        chat
    }

    pub fn new(transport: Arc<dyn Transport>, ram: u64) -> Self {
        Chat {
            transport,
            runtime: None,
            ram,
            sessions: Mutex::default(),
            running: Mutex::default(),
            summary: Mutex::default(),
            plan: Mutex::default(),
        }
    }

    pub fn status(&self) -> ChatStatus {
        let version = ollama::version(self.transport.as_ref()).ok();
        let models = match version {
            Some(_) => ollama::models(self.transport.as_ref()).unwrap_or_default(),
            None => Vec::new(),
        };
        ChatStatus {
            running: version.is_some(),
            installed: version.is_some() || self.runtime.as_ref().is_some_and(Runtime::installed),
            engine_size: self.runtime.as_ref().and_then(Runtime::download_size),
            version,
            ram_bytes: self.ram,
            recommended: recommended(self.ram, FAST_GRAPHICS),
            low_memory: (1..8).contains(&gib(self.ram)),
            models,
            proposals: PROPOSALS.to_vec(),
        }
    }

    fn start(&self, key: &str) -> Result<(Running<'_>, Arc<AtomicBool>)> {
        let mut running = lock(&self.running);
        if running.contains_key(key) {
            return Err(AppError::coded(ErrorCode::ChatBusy, []));
        }
        let flag = Arc::new(AtomicBool::new(false));
        running.insert(key.to_string(), Arc::clone(&flag));
        Ok((Running(self, key.to_string()), flag))
    }

    fn cancel(&self, key: &str) {
        if let Some(flag) = lock(&self.running).get(key) {
            flag.store(true, Ordering::SeqCst);
        }
    }

    pub fn stop(&self, session: &str) {
        self.cancel(session);
    }

    /// Forgets a conversation.
    pub fn reset(&self, session: &str) {
        self.cancel(session);
        lock(&self.sessions).remove(session);
    }

    /// Checked at each request: a model name may come to mean a remote model.
    fn check_model(&self, model: &str) -> Result<()> {
        let known = ollama::models(self.transport.as_ref()).map_err(|e| failure(e, model))?;
        if known.iter().any(|m| m.name == model) {
            Ok(())
        } else {
            Err(missing(model))
        }
    }

    /// Answers a question. One question at a time per conversation.
    pub fn ask(
        &self,
        state: &AppState,
        q: &Question<'_>,
        on: &mut dyn FnMut(Progress),
    ) -> Result<Answer> {
        let (_running, cancel) = self.start(q.session)?;
        self.check_model(q.model)?;
        // A mailbox being indexed gives its usual error.
        state.get_index(q.mailbox)?;
        let info = state
            .list()
            .into_iter()
            .find(|m| m.id == q.mailbox)
            .ok_or_else(|| AppError::MailboxNotFound(q.mailbox.to_string()))?;
        let mut session = lock(&self.sessions)
            .get(q.session)
            .filter(|s| s.mailbox == q.mailbox)
            .cloned()
            .unwrap_or_else(|| Session::new(q.mailbox));
        let turn = Turn {
            state,
            transport: Arc::clone(&self.transport),
            info,
            model: q.model.to_string(),
            limits: limits(self.ram),
            french: q.french,
            cancel: &cancel,
        };
        let text: String = q
            .text
            .trim()
            .chars()
            .take(engine::MAX_QUESTION_CHARS)
            .collect();
        let ask = match (q.summary, q.thread) {
            (false, _) => Ask::Question,
            (true, false) => Ask::MailSummary,
            (true, true) => Ask::ThreadSummary,
        };
        let answer = turn
            .run(&mut session, &text, q.open_mail, ask, on)
            .map_err(|e| match e {
                TurnError::Unreachable => AppError::coded(ErrorCode::OllamaUnreachable, []),
                TurnError::NoTools => AppError::coded(
                    ErrorCode::ChatModelNoTools,
                    [("model", q.model.to_string())],
                ),
                TurnError::Failed(reason) => failed(reason),
                TurnError::NoAnswer => AppError::coded(ErrorCode::ChatNoAnswer, []),
            })?;
        let mut sessions = lock(&self.sessions);
        if sessions.len() >= MAX_SESSIONS && !sessions.contains_key(q.session) {
            sessions.clear();
        }
        sessions.insert(q.session.to_string(), session);
        Ok(answer)
    }

    /// Starts the Ollama of this computer and waits until it answers.
    pub fn start_ollama(&self) -> Result<()> {
        match &self.runtime {
            Some(runtime) => runtime.start(&AtomicBool::new(false)),
            None => Ok(()),
        }
    }

    /// The app quits: the server that it started ends with it.
    pub fn shutdown(&self) {
        self.cancel_pull();
        if let Some(runtime) = &self.runtime {
            runtime.shutdown();
        }
    }

    /// Downloads a model into Ollama, after Ollama itself when it is missing; `Ok(false)` when it
    /// was cancelled. What was downloaded is kept: the next call goes on from there.
    pub fn pull(&self, model: &str, mut on: impl FnMut(PullProgress)) -> Result<bool> {
        if !ollama::usable_name(model) {
            return Err(missing(model));
        }
        let (_running, cancel) = self.start(PULL)?;
        let expected = PROPOSALS
            .iter()
            .find(|p| p.name == model)
            .map_or(0, |p| p.size);
        let mut engine = 0;
        let mut report = |done, total| {
            on(PullProgress {
                model: model.to_string(),
                done,
                total,
            })
        };
        if let Some(runtime) = &self.runtime {
            let size = runtime.download_size().unwrap_or(0);
            let r = runtime.ensure(expected, &cancel, &mut |done| {
                engine = size;
                report(done, size + expected);
            });
            match r {
                Ok(()) => {}
                Err(AppError::Cancelled) => return Ok(false),
                Err(e) => return Err(e),
            }
        }
        // The files of a model are announced one after the other: the bar counts the size known
        // in advance from the start.
        let mut reached = 0;
        loop {
            let before = reached;
            let r = ollama::pull(&self.transport, model, &cancel, |done, total| {
                reached = reached.max(done);
                report(engine + done, engine + total.max(expected));
            });
            match r {
                Ok(()) => return Ok(true),
                Err(OllamaError::Cancelled) => return Ok(false),
                Err(OllamaError::Refused(404, _)) => return Err(missing(model)),
                Err(OllamaError::Unreachable(_)) => {
                    return Err(AppError::coded(ErrorCode::OllamaUnreachable, []));
                }
                // The network dropped: as long as each try gets further, go on.
                Err(OllamaError::Refused(500.., why) | OllamaError::Broken(why))
                    if reached > before =>
                {
                    log::warn!("chat: download interrupted, trying again: {why}");
                    for _ in 0..RETRY_WAIT.as_millis() / 100 {
                        if cancel.load(Ordering::SeqCst) {
                            return Ok(false);
                        }
                        std::thread::sleep(std::time::Duration::from_millis(100));
                    }
                }
                Err(OllamaError::Refused(_, why) | OllamaError::Broken(why)) => {
                    return Err(runtime::download_failed(why));
                }
            }
        }
    }

    pub fn cancel_pull(&self) {
        self.cancel(PULL);
    }
}

fn missing(model: &str) -> AppError {
    AppError::coded(ErrorCode::ChatModelMissing, [("model", model.to_string())])
}

fn failed(reason: String) -> AppError {
    AppError::coded(ErrorCode::ChatFailed, [("reason", reason)])
}

fn failure(e: OllamaError, model: &str) -> AppError {
    match e {
        OllamaError::Unreachable(_) => AppError::coded(ErrorCode::OllamaUnreachable, []),
        OllamaError::Refused(404, _) => missing(model),
        OllamaError::Refused(_, why) => failed(why),
        OllamaError::Broken(why) => {
            log::warn!("chat: no usable answer: {why}");
            AppError::coded(ErrorCode::ChatNoAnswer, [])
        }
        OllamaError::Cancelled => failed("cancelled".into()),
    }
}

/// A small indexed mailbox for the tests of the chat.
#[cfg(test)]
pub(crate) mod testing {
    use super::*;
    use crate::index::indexer::IndexingProgress;
    use crate::state::{Emitter, MailboxInfo, MailboxStatus, PeopleProgress};

    pub(crate) const MBOX: &str = "From a@b Mon Oct  5 00:00:00 2026\n\
From: Free <facture@free.example>\n\
To: marc@example.com\n\
Date: Mon, 5 Oct 2026 09:00:00 +0000\n\
Subject: Votre facture Free d'octobre\n\
Message-ID: <1@x>\n\
\n\
Bonjour, votre facture de 19,99 euros est disponible.\n\
\n\
From a@b Thu Nov  5 00:00:00 2026\n\
From: Free <facture@free.example>\n\
To: marc@example.com\n\
Date: Thu, 5 Nov 2026 09:00:00 +0000\n\
Subject: Votre facture Free de novembre\n\
Message-ID: <2@x>\n\
\n\
Bonjour, votre facture de 29,99 euros est disponible.\n\
\n\
From a@b Fri Nov  6 00:00:00 2026\n\
From: Lucie Martin <lucie@mem.example>\n\
To: marc@example.com\n\
Date: Fri, 6 Nov 2026 10:00:00 +0000\n\
Subject: Votre candidature de stage\n\
Message-ID: <3@x>\n\
\n\
Bonjour Marc, pouvez-vous venir pour un entretien jeudi ?\n\
\n\
From a@b Sat Nov  7 00:00:00 2026\n\
From: Marc <marc@example.com>\n\
To: Lucie Martin <lucie@mem.example>\n\
Date: Sat, 7 Nov 2026 10:00:00 +0000\n\
Subject: Re: Votre candidature de stage\n\
Message-ID: <4@x>\n\
\n\
Bonjour, oui, jeudi me convient.\n\
\n";

    struct Quiet;
    impl Emitter for Quiet {
        fn emit_progress(&self, _: &IndexingProgress) {}
        fn emit_mailbox(&self, _: &MailboxInfo) {}
        fn emit_people_progress(&self, _: &PeopleProgress) {}
    }

    /// `mbox` opened and indexed: the state, the id of the mailbox, its folder.
    pub(crate) fn open(mbox: &str) -> (AppState, String, tempfile::TempDir) {
        let tmp = tempfile::tempdir().expect("tmp");
        let path = tmp.path().join("Mails.mbox");
        std::fs::write(&path, mbox).expect("write");
        let state = AppState::new(tmp.path().join("data"));
        let id = state.open_mailbox(&path, Arc::new(Quiet)).expect("open").id;
        for _ in 0..600 {
            let ready = state
                .list()
                .iter()
                .any(|m| m.id == id && m.status == MailboxStatus::Ready);
            if ready {
                return (state, id, tmp);
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        panic!("not indexed");
    }
}

#[cfg(test)]
mod tests {
    use super::ollama::fake::Fake;
    use super::*;

    #[test]
    fn the_model_follows_the_computer() {
        for (ram, with, without) in [
            (0, "qwen3.5:4b", "qwen3.5:4b"),
            (4 * GIB, "qwen3.5:2b", "qwen3.5:2b"),
            (8 * GIB, "qwen3.5:4b", "qwen3.5:4b"),
            (12 * GIB, "qwen3.5:4b", "qwen3.5:4b"),
            (16 * GIB - GIB / 3, GEMMA_12B, "qwen3.5:4b"),
            (16 * GIB, GEMMA_12B, "qwen3.5:4b"),
            (64 * GIB, GEMMA_12B, "qwen3.5:4b"),
        ] {
            assert_eq!(recommended(ram, true), with);
            assert_eq!(recommended(ram, false), without);
            for name in [with, without] {
                assert!(PROPOSALS.iter().any(|p| p.name == name));
            }
        }
        assert!(total_memory() > GIB / 2);
    }

    fn question<'a>(mailbox: &'a str, model: &'a str) -> Question<'a> {
        Question {
            session: "s",
            mailbox,
            model,
            text: "Bonjour",
            open_mail: None,
            summary: false,
            thread: false,
            french: true,
        }
    }

    #[test]
    fn only_a_model_of_this_computer_receives_the_mail() {
        let (state, id, _tmp) = testing::open(testing::MBOX);
        let fake = Fake::new(Vec::new());
        let chat = Chat::new(fake.clone(), 16 * GIB);
        for model in ["gemma4:cloud", "sneaky:latest", "qwen3.5:4b"] {
            let e = chat
                .ask(&state, &question(&id, model), &mut |_| {})
                .expect_err("refused");
            assert_eq!(e.code(), Some(ErrorCode::ChatModelMissing), "{model}");
        }
        assert!(fake.sent.lock().expect("lock").is_empty());
        assert!(chat.pull("gemma4:cloud", |_| {}).is_err());
        assert!(chat.pull("qwen3.5:4b", |_| {}).expect("pull"));
    }

    #[test]
    fn without_ollama_the_panel_knows_it() {
        let (state, id, _tmp) = testing::open(testing::MBOX);
        let mut fake = Arc::into_inner(Fake::new(Vec::new())).expect("alone");
        fake.down = true;
        let chat = Chat::new(Arc::new(fake), 8 * GIB);
        let status = chat.status();
        assert!(!status.running);
        assert_eq!(status.recommended, "qwen3.5:4b");
        let e = chat
            .ask(&state, &question(&id, "qwen3.5:9b"), &mut |_| {})
            .expect_err("down");
        assert_eq!(e.code(), Some(ErrorCode::OllamaUnreachable));
        // the failed question does not block the next one
        assert!(lock(&chat.running).is_empty());
    }
}
