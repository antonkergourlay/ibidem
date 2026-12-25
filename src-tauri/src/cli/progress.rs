//! Progress of the exclusive and private command line sessions on stderr (spec
//! `docs/superpowers/specs/2026-12-06-cli-complete-design.md`, section 6.4).
//!
//! [`Reporter`] receives the events the app would send to its window (`indexing-progress`,
//! `mailbox-updated`, `model-status`, `embedding-progress`), keeps the latest [`MailboxInfo`] of
//! each mailbox and the latest [`ModelStatus`], and writes, depending on `--progress`:
//! - `text` with stderr on a terminal: one line rewritten with `\r` and padded with spaces, at
//!   most 10 times a second (a new phase is always drawn);
//! - `text` otherwise: one line `mbox-viewer: <text>` per phase change and per 10 percent step;
//! - `json`: one line per event, `{"event":"<event name>","payload":<the event payload>}`;
//! - `none`: nothing.
//!
//! Throttling happens inside the callbacks with an injectable clock: there is no timer thread.
//! A failed stderr write is ignored.

use std::collections::HashMap;
use std::io::{IsTerminal, Write};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::json;

use super::render::{cell, size, thousands};
use super::{PROGRAM, Progress};
use crate::index::indexer::{IndexingPhase, IndexingProgress};
use crate::model::{EmbeddingPhase, EmbeddingProgress, ModelState, ModelStatus};
use crate::state::{AppState, Emitter, MailboxEntry, MailboxInfo, SemanticEmitter};

/// Shortest time between two drawings of the terminal line (10 a second).
const REDRAW_EVERY: Duration = Duration::from_millis(100);

/// Current time (`Instant::now`; tests inject their own clock).
pub(crate) type Clock = Box<dyn Fn() -> Instant + Send + Sync>;

type Registry = Weak<Mutex<HashMap<String, MailboxEntry>>>;

/// Progress reporter of a session, installed as the status and semantic emitter of its state.
pub struct Reporter {
    mode: Progress,
    terminal: bool,
    clock: Clock,
    inner: Mutex<Inner>,
}

struct Inner {
    out: Box<dyn Write + Send>,
    mailboxes: HashMap<String, MailboxInfo>,
    model: Option<ModelStatus>,
    /// Mailboxes of the state, read for the name of a mailbox not seen yet (weak: the session
    /// drops the state before deleting its folder).
    registry: Registry,
    /// Terminal: when the line was drawn, what it shows (target and phase) and its width.
    drawn_at: Option<Instant>,
    drawn: Option<String>,
    width: usize,
    /// Not a terminal: last phase and 10 percent step written, per target.
    steps: HashMap<String, (&'static str, u64)>,
}

/// A progress line: what it is about (`target`), its `phase`, the text and the percentage.
struct Line {
    target: String,
    phase: &'static str,
    text: String,
    percent: Option<u64>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Reporter {
    /// Reporter writing to stderr (a terminal or not, as it is).
    pub fn new(progress: Progress) -> Reporter {
        Reporter::with_output(
            progress,
            std::io::stderr().is_terminal(),
            Box::new(std::io::stderr()),
            Box::new(Instant::now),
        )
    }

    /// Reporter writing to `out`, as to a terminal when `terminal`, with `clock` for the
    /// throttling.
    pub(crate) fn with_output(
        progress: Progress,
        terminal: bool,
        out: Box<dyn Write + Send>,
        clock: Clock,
    ) -> Reporter {
        Reporter {
            mode: progress,
            terminal,
            clock,
            inner: Mutex::new(Inner {
                out,
                mailboxes: HashMap::new(),
                model: None,
                registry: Weak::new(),
                drawn_at: None,
                drawn: None,
                width: 0,
                steps: HashMap::new(),
            }),
        }
    }

    /// Reads the names of the mailboxes of `state` for the lines (without keeping it alive).
    pub(crate) fn watch(&self, state: &AppState) {
        lock(&self.inner).registry = Arc::downgrade(&state.mailboxes);
    }

    /// Latest `mailbox-updated` payload of a mailbox.
    pub fn mailbox(&self, id: &str) -> Option<MailboxInfo> {
        lock(&self.inner).mailboxes.get(id).cloned()
    }

    /// Latest `model-status` payload.
    pub fn model_status(&self) -> Option<ModelStatus> {
        lock(&self.inner).model.clone()
    }

    /// Writes `mbox-viewer: <line>` on its own line, in every mode (the terminal progress line
    /// is erased first).
    pub fn say(&self, line: &str) {
        let mut inner = lock(&self.inner);
        inner.erase();
        let _ = writeln!(inner.out, "{PROGRAM}: {line}");
        let _ = inner.out.flush();
    }

    /// Erases the terminal progress line, if one is shown.
    pub fn clear(&self) {
        let mut inner = lock(&self.inner);
        inner.erase();
        let _ = inner.out.flush();
    }

    fn json(&self, inner: &mut Inner, event: &str, payload: &impl Serialize) {
        let payload = match serde_json::to_value(payload) {
            Ok(payload) => payload,
            Err(e) => {
                log::warn!("cannot serialise the {event} event: {e}");
                return;
            }
        };
        let _ = writeln!(
            inner.out,
            "{}",
            json!({ "event": event, "payload": payload })
        );
        let _ = inner.out.flush();
    }

    fn show(&self, inner: &mut Inner, line: Line) {
        if self.terminal {
            let now = (self.clock)();
            let key = format!("{}/{}", line.target, line.phase);
            let recent = inner
                .drawn_at
                .is_some_and(|at| now.saturating_duration_since(at) < REDRAW_EVERY);
            if recent && inner.drawn.as_deref() == Some(key.as_str()) {
                return;
            }
            let width = line.text.chars().count();
            let pad = " ".repeat(inner.width.saturating_sub(width));
            let _ = write!(inner.out, "\r{}{pad}", line.text);
            let _ = inner.out.flush();
            inner.drawn_at = Some(now);
            inner.drawn = Some(key);
            inner.width = width;
        } else {
            let step = line.percent.map_or(0, |p| p / 10);
            if let Some((phase, last)) = inner.steps.get(&line.target)
                && *phase == line.phase
                && step <= *last
            {
                return;
            }
            let _ = writeln!(inner.out, "{PROGRAM}: {}", lowercase_first(&line.text));
            let _ = inner.out.flush();
            inner.steps.insert(line.target, (line.phase, step));
        }
    }
}

impl Inner {
    /// Erases the terminal line (`\r`, spaces, `\r`).
    fn erase(&mut self) {
        if self.width > 0 {
            let _ = write!(self.out, "\r{}\r", " ".repeat(self.width));
            self.width = 0;
            self.drawn = None;
            self.drawn_at = None;
        }
    }

    /// Display name of a mailbox: seen in an event, else read from the state (never blocking:
    /// an event may be sent while the state holds its registry), else its id.
    fn name(&mut self, id: &str) -> String {
        if let Some(info) = self.mailboxes.get(id) {
            return cell(&info.name);
        }
        if let Some(map) = self.registry.upgrade()
            && let Ok(map) = map.try_lock()
            && let Some(entry) = map.get(id)
        {
            return cell(&entry.info.name);
        }
        cell(id)
    }
}

impl Emitter for Reporter {
    fn emit_progress(&self, progress: &IndexingProgress) {
        let mut inner = lock(&self.inner);
        match self.mode {
            Progress::None => {}
            Progress::Json => self.json(&mut inner, "indexing-progress", progress),
            Progress::Text => {
                let name = inner.name(&progress.mailbox_id);
                self.show(&mut inner, indexing_line(&name, progress));
            }
        }
    }

    fn emit_mailbox(&self, mailbox: &MailboxInfo) {
        let mut inner = lock(&self.inner);
        inner.mailboxes.insert(mailbox.id.clone(), mailbox.clone());
        if self.mode == Progress::Json {
            self.json(&mut inner, "mailbox-updated", mailbox);
        }
    }
}

impl SemanticEmitter for Reporter {
    fn emit_model_status(&self, status: &ModelStatus) {
        let mut inner = lock(&self.inner);
        inner.model = Some(status.clone());
        match self.mode {
            Progress::None => {}
            Progress::Json => self.json(&mut inner, "model-status", status),
            Progress::Text => self.show(&mut inner, model_line(status)),
        }
    }

    fn emit_embedding(&self, progress: &EmbeddingProgress) {
        let mut inner = lock(&self.inner);
        match self.mode {
            Progress::None => {}
            Progress::Json => self.json(&mut inner, "embedding-progress", progress),
            Progress::Text => {
                let name = inner.name(&progress.mailbox_id);
                self.show(&mut inner, embedding_line(&name, progress));
            }
        }
    }
}

fn indexing_line(name: &str, progress: &IndexingProgress) -> Line {
    let (phase, text, percent) = match progress.phase {
        IndexingPhase::Queued => ("queued", format!("Indexing \"{name}\" (queued)"), None),
        IndexingPhase::Extracting
        | IndexingPhase::Scanning
        | IndexingPhase::Indexing
        | IndexingPhase::Committing => {
            let phase = match progress.phase {
                IndexingPhase::Extracting => "extracting",
                IndexingPhase::Scanning => "scanning",
                IndexingPhase::Indexing => "indexing",
                _ => "committing",
            };
            let mut text = format!("Indexing \"{name}\" ({phase})");
            let mut percent = None;
            if progress.total_bytes > 0 {
                let done = percent_of(progress.bytes_read, progress.total_bytes);
                text.push_str(&format!(
                    ": {} of {}, {done}%",
                    size(progress.bytes_read),
                    size(progress.total_bytes)
                ));
                percent = Some(done);
            }
            if progress.messages > 0 {
                text.push_str(&format!(
                    ", {}",
                    counted(progress.messages, "message", "messages")
                ));
            }
            (phase, text, percent)
        }
        IndexingPhase::Done => {
            let mut text = format!(
                "Indexed \"{name}\": {}",
                counted(progress.messages, "message", "messages")
            );
            if progress.errors > 0 {
                text.push_str(&format!(
                    ", {}",
                    counted(progress.errors, "error", "errors")
                ));
            }
            ("done", text, None)
        }
        IndexingPhase::Cancelled => (
            "cancelled",
            format!("Indexing \"{name}\" was cancelled"),
            None,
        ),
        IndexingPhase::Failed => ("failed", format!("Indexing \"{name}\" failed"), None),
    };
    Line {
        target: format!("index/{}", progress.mailbox_id),
        phase,
        text,
        percent,
    }
}

fn model_line(status: &ModelStatus) -> Line {
    let (phase, text, percent) = match status.state {
        ModelState::NotInstalled => (
            "not_installed",
            "The AI search model is not installed".to_string(),
            None,
        ),
        ModelState::Downloading if status.download_bytes > 0 => {
            let done = percent_of(status.bytes_done, status.download_bytes);
            (
                "downloading",
                format!(
                    "Downloading the AI search model: {} of {} ({done}%)",
                    size(status.bytes_done),
                    size(status.download_bytes)
                ),
                Some(done),
            )
        }
        ModelState::Downloading => (
            "downloading",
            "Downloading the AI search model".to_string(),
            None,
        ),
        ModelState::Verifying => (
            "verifying",
            "Verifying the AI search model".to_string(),
            None,
        ),
        ModelState::Installed => (
            "installed",
            "The AI search model is installed".to_string(),
            None,
        ),
        ModelState::Failed => (
            "failed",
            "The AI search model could not be installed".to_string(),
            None,
        ),
    };
    Line {
        target: "model".to_string(),
        phase,
        text,
        percent,
    }
}

fn embedding_line(name: &str, progress: &EmbeddingProgress) -> Line {
    let (phase, text, percent) = match progress.phase {
        EmbeddingPhase::Queued => (
            "queued",
            format!("Preparing \"{name}\" for AI search (queued)"),
            None,
        ),
        EmbeddingPhase::Embedding => (
            "embedding",
            format!(
                "Preparing \"{name}\" for AI search: {} of {}",
                thousands(progress.done),
                counted(progress.total, "message", "messages")
            ),
            (progress.total > 0).then(|| percent_of(progress.done, progress.total)),
        ),
        EmbeddingPhase::Done => (
            "done",
            format!(
                "Prepared \"{name}\" for AI search: {}",
                counted(progress.done, "message", "messages")
            ),
            None,
        ),
        EmbeddingPhase::Cancelled => (
            "cancelled",
            format!("Preparing \"{name}\" for AI search was cancelled"),
            None,
        ),
        EmbeddingPhase::Failed => (
            "failed",
            format!("Preparing \"{name}\" for AI search failed"),
            None,
        ),
    };
    Line {
        target: format!("embed/{}", progress.mailbox_id),
        phase,
        text,
        percent,
    }
}

/// `done` out of `total` in whole percent, at most 100.
fn percent_of(done: u64, total: u64) -> u64 {
    if total == 0 {
        return 0;
    }
    (u128::from(done) * 100 / u128::from(total)).min(100) as u64
}

/// `n` followed by `one` or `many`, `n` with thousands separators: `1 message`, `480,000 messages`.
fn counted(n: u64, one: &str, many: &str) -> String {
    format!("{} {}", thousands(n), if n == 1 { one } else { many })
}

fn lowercase_first(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_lowercase().chain(chars).collect(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::ModelPrompt;
    use std::sync::atomic::{AtomicU64, Ordering};

    /// Shared buffer standing for stderr.
    #[derive(Clone, Default)]
    struct Buffer(Arc<Mutex<Vec<u8>>>);

    impl Write for Buffer {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            lock(&self.0).extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    impl Buffer {
        fn text(&self) -> String {
            String::from_utf8_lossy(&lock(&self.0)).into_owned()
        }
        fn take(&self) -> String {
            let text = self.text();
            lock(&self.0).clear();
            text
        }
    }

    /// Clock that advances only when the test says so (milliseconds after a fixed start).
    #[derive(Clone)]
    struct Manual {
        start: Instant,
        ms: Arc<AtomicU64>,
    }

    impl Manual {
        fn new() -> Manual {
            Manual {
                start: Instant::now(),
                ms: Arc::new(AtomicU64::new(0)),
            }
        }
        fn advance(&self, ms: u64) {
            self.ms.fetch_add(ms, Ordering::SeqCst);
        }
        fn clock(&self) -> Clock {
            let me = self.clone();
            Box::new(move || me.start + Duration::from_millis(me.ms.load(Ordering::SeqCst)))
        }
    }

    fn reporter(mode: Progress, terminal: bool) -> (Reporter, Buffer, Manual) {
        let buffer = Buffer::default();
        let clock = Manual::new();
        let reporter =
            Reporter::with_output(mode, terminal, Box::new(buffer.clone()), clock.clock());
        (reporter, buffer, clock)
    }

    fn mailbox(id: &str, name: &str) -> MailboxInfo {
        let mut info: MailboxInfo = serde_json::from_value(json!({
            "id": id, "path": format!("/m/{name}.mbox"), "name": name, "kind": "mbox",
            "size_bytes": 5_000_000_000u64, "modified_at": 0, "status": "indexing",
            "status_message": null, "message_count": 0, "error_count": 0, "indexed_at": null,
            "date_min": null, "date_max": null, "labels": [], "progress": null,
        }))
        .expect("mailbox info");
        info.name = name.to_string();
        info
    }

    fn indexing(id: &str, phase: IndexingPhase, read: u64, total: u64) -> IndexingProgress {
        IndexingProgress {
            mailbox_id: id.to_string(),
            phase,
            bytes_read: read,
            total_bytes: total,
            messages: 0,
            errors: 0,
            elapsed_ms: 0,
            message: None,
        }
    }

    fn model(state: ModelState, done: u64, total: u64) -> ModelStatus {
        ModelStatus {
            state,
            model_id: "test-model",
            download_bytes: total,
            bytes_done: done,
            installed_at: None,
            error: None,
            fallback_available: false,
            prompt: ModelPrompt::default(),
            snoozed_until: None,
            model_dir: None,
        }
    }

    fn embedding(id: &str, phase: EmbeddingPhase, done: u64, total: u64) -> EmbeddingProgress {
        EmbeddingProgress {
            mailbox_id: id.to_string(),
            phase,
            done,
            total,
        }
    }

    #[test]
    fn a_terminal_gets_one_line_rewritten_at_most_ten_times_a_second() {
        let (reporter, out, clock) = reporter(Progress::Text, true);
        reporter.emit_mailbox(&mailbox("a1", "Takeout"));
        assert_eq!(out.take(), "", "mailbox-updated draws nothing");

        let total = 5_000_000_000;
        reporter.emit_progress(&indexing(
            "a1",
            IndexingPhase::Extracting,
            1_200_000_000,
            total,
        ));
        assert_eq!(
            out.take(),
            "\rIndexing \"Takeout\" (extracting): 1.1 GB of 4.7 GB, 24%"
        );

        clock.advance(50);
        reporter.emit_progress(&indexing(
            "a1",
            IndexingPhase::Extracting,
            1_300_000_000,
            total,
        ));
        assert_eq!(out.take(), "", "throttled within 100 ms");

        clock.advance(50);
        reporter.emit_progress(&indexing(
            "a1",
            IndexingPhase::Extracting,
            1_400_000_000,
            total,
        ));
        assert_eq!(
            out.take(),
            "\rIndexing \"Takeout\" (extracting): 1.3 GB of 4.7 GB, 28%"
        );

        // A new phase is drawn at once; a shorter line is padded over the previous one.
        clock.advance(10);
        let mut done = indexing("a1", IndexingPhase::Done, total, total);
        done.messages = 480_000;
        reporter.emit_progress(&done);
        let previous = "Indexing \"Takeout\" (extracting): 1.3 GB of 4.7 GB, 28%".len();
        let text = "Indexed \"Takeout\": 480,000 messages";
        assert_eq!(
            out.take(),
            format!("\r{text}{}", " ".repeat(previous - text.len()))
        );

        // A note erases the line first; clear erases it too.
        reporter.say("cancelling, press Ctrl-C again to stop at once");
        assert_eq!(
            out.take(),
            format!(
                "\r{}\rmbox-viewer: cancelling, press Ctrl-C again to stop at once\n",
                " ".repeat(text.len())
            )
        );
        reporter.clear();
        assert_eq!(out.take(), "", "nothing left to erase");
        reporter.emit_model_status(&model(ModelState::Downloading, 52_000_000, 149_000_000));
        let download = "Downloading the AI search model: 49.6 MB of 142.1 MB (34%)";
        assert_eq!(out.take(), format!("\r{download}"));
        reporter.clear();
        assert_eq!(out.take(), format!("\r{}\r", " ".repeat(download.len())));
    }

    #[test]
    fn without_a_terminal_one_line_per_phase_and_ten_percent_step() {
        let (reporter, out, _clock) = reporter(Progress::Text, false);
        reporter.emit_mailbox(&mailbox("a1", "Takeout"));
        for done in [0, 30_000, 99_999, 120_000, 130_000, 480_000] {
            reporter.emit_embedding(&embedding("a1", EmbeddingPhase::Embedding, done, 480_000));
        }
        reporter.emit_embedding(&embedding("a1", EmbeddingPhase::Done, 480_000, 480_000));
        reporter.emit_embedding(&embedding("a1", EmbeddingPhase::Done, 480_000, 480_000));
        assert_eq!(
            out.take(),
            "mbox-viewer: preparing \"Takeout\" for AI search: 0 of 480,000 messages\n\
             mbox-viewer: preparing \"Takeout\" for AI search: 99,999 of 480,000 messages\n\
             mbox-viewer: preparing \"Takeout\" for AI search: 480,000 of 480,000 messages\n\
             mbox-viewer: prepared \"Takeout\" for AI search: 480,000 messages\n"
        );

        // Phase changes of the model, each once; percent steps of the download.
        reporter.emit_model_status(&model(ModelState::Downloading, 0, 149_000_000));
        reporter.emit_model_status(&model(ModelState::Downloading, 10_000_000, 149_000_000));
        reporter.emit_model_status(&model(ModelState::Downloading, 20_000_000, 149_000_000));
        reporter.emit_model_status(&model(ModelState::Verifying, 0, 149_000_000));
        reporter.emit_model_status(&model(ModelState::Installed, 0, 149_000_000));
        reporter.emit_model_status(&model(ModelState::Installed, 0, 149_000_000));
        assert_eq!(
            out.take(),
            "mbox-viewer: downloading the AI search model: 0 B of 142.1 MB (0%)\n\
             mbox-viewer: downloading the AI search model: 19.1 MB of 142.1 MB (13%)\n\
             mbox-viewer: verifying the AI search model\n\
             mbox-viewer: the AI search model is installed\n"
        );
        assert_eq!(
            reporter.model_status().map(|s| s.state),
            Some(ModelState::Installed)
        );

        // An unknown mailbox is named by its id; queued, then cancelled.
        reporter.emit_progress(&indexing("b2", IndexingPhase::Queued, 0, 0));
        reporter.emit_progress(&indexing("b2", IndexingPhase::Cancelled, 0, 0));
        assert_eq!(
            out.take(),
            "mbox-viewer: indexing \"b2\" (queued)\nmbox-viewer: indexing \"b2\" was cancelled\n"
        );
    }

    #[test]
    fn mailbox_names_come_from_the_watched_state() {
        let (reporter, out, _clock) = reporter(Progress::Text, false);
        let state = AppState::new(std::path::PathBuf::from("/nowhere"));
        state.mailboxes.lock().expect("map").insert(
            "c3".to_string(),
            MailboxEntry {
                info: mailbox("c3", "Archive 2019"),
                index: None,
                cancel: None,
            },
        );
        reporter.watch(&state);
        reporter.emit_progress(&indexing("c3", IndexingPhase::Scanning, 0, 0));
        assert_eq!(
            out.take(),
            "mbox-viewer: indexing \"Archive 2019\" (scanning)\n"
        );
        drop(state);
        reporter.emit_progress(&indexing("c3", IndexingPhase::Failed, 0, 0));
        assert_eq!(out.take(), "mbox-viewer: indexing \"c3\" failed\n");
    }

    #[test]
    fn json_writes_one_line_per_event_with_the_tauri_payload() {
        let (reporter, out, _clock) = reporter(Progress::Json, true);
        let info = mailbox("a1", "Takeout");
        let progress = indexing("a1", IndexingPhase::Indexing, 10, 20);
        let status = model(ModelState::Verifying, 0, 149_000_000);
        let embed = embedding("a1", EmbeddingPhase::Queued, 0, 5);
        reporter.emit_mailbox(&info);
        reporter.emit_progress(&progress);
        reporter.emit_progress(&progress);
        reporter.emit_model_status(&status);
        reporter.emit_embedding(&embed);
        let lines: Vec<serde_json::Value> = out
            .text()
            .lines()
            .map(|line| serde_json::from_str(line).expect("one JSON object per line"))
            .collect();
        assert_eq!(
            lines,
            vec![
                json!({ "event": "mailbox-updated", "payload": serde_json::to_value(&info).expect("json") }),
                json!({ "event": "indexing-progress", "payload": serde_json::to_value(&progress).expect("json") }),
                json!({ "event": "indexing-progress", "payload": serde_json::to_value(&progress).expect("json") }),
                json!({ "event": "model-status", "payload": serde_json::to_value(&status).expect("json") }),
                json!({ "event": "embedding-progress", "payload": serde_json::to_value(&embed).expect("json") }),
            ]
        );
        assert_eq!(reporter.mailbox("a1"), Some(info));
    }

    #[test]
    fn none_writes_nothing_but_keeps_the_latest_state() {
        let (reporter, out, _clock) = reporter(Progress::None, true);
        let info = mailbox("a1", "Takeout");
        reporter.emit_mailbox(&info);
        reporter.emit_progress(&indexing("a1", IndexingPhase::Indexing, 10, 20));
        reporter.emit_model_status(&model(ModelState::Installed, 0, 1));
        reporter.emit_embedding(&embedding("a1", EmbeddingPhase::Done, 5, 5));
        reporter.clear();
        assert_eq!(out.text(), "");
        assert_eq!(reporter.mailbox("a1"), Some(info));
        assert!(reporter.mailbox("zz").is_none());
        assert_eq!(
            reporter.model_status().map(|s| s.state),
            Some(ModelState::Installed)
        );
        reporter.say("waiting");
        assert_eq!(
            out.text(),
            "mbox-viewer: waiting\n",
            "notes are written in every mode"
        );
    }

    #[test]
    fn counts_of_one_are_singular() {
        let (reporter, out, _clock) = reporter(Progress::Text, false);
        reporter.emit_mailbox(&mailbox("a1", "note"));
        let mut scanning = indexing("a1", IndexingPhase::Scanning, 10, 20);
        scanning.messages = 1;
        reporter.emit_progress(&scanning);
        let mut done = indexing("a1", IndexingPhase::Done, 20, 20);
        done.messages = 1;
        done.errors = 1;
        reporter.emit_progress(&done);
        reporter.emit_embedding(&embedding("a1", EmbeddingPhase::Embedding, 0, 1));
        reporter.emit_embedding(&embedding("a1", EmbeddingPhase::Done, 1, 1));
        assert_eq!(
            out.take(),
            "mbox-viewer: indexing \"note\" (scanning): 10 B of 20 B, 50%, 1 message\n\
             mbox-viewer: indexed \"note\": 1 message, 1 error\n\
             mbox-viewer: preparing \"note\" for AI search: 0 of 1 message\n\
             mbox-viewer: prepared \"note\" for AI search: 1 message\n"
        );
        let mut many = indexing("a1", IndexingPhase::Done, 20, 20);
        many.messages = 2;
        many.errors = 3;
        reporter.emit_progress(&indexing("a1", IndexingPhase::Queued, 0, 0));
        reporter.emit_progress(&many);
        assert!(
            out.take()
                .ends_with("mbox-viewer: indexed \"note\": 2 messages, 3 errors\n")
        );
        assert_eq!(counted(0, "message", "messages"), "0 messages");
        assert_eq!(counted(1, "error", "errors"), "1 error");
        assert_eq!(counted(1_000, "message", "messages"), "1,000 messages");
    }

    #[test]
    fn sizes_counts_and_percentages() {
        assert_eq!(size(512), "512 B");
        assert_eq!(size(148_708_079), "141.8 MB", "the model download");
        assert_eq!(size(5_000_000_000), "4.7 GB");
        assert_eq!(counted(482_113, "message", "messages"), "482,113 messages");
        assert_eq!(percent_of(5, 0), 0);
        assert_eq!(percent_of(30, 20), 100);
        assert_eq!(percent_of(u64::MAX, u64::MAX), 100);
    }
}
