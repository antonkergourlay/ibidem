//! Full scenario without a Tauri runtime: opening a Gmail Takeout export, background
//! indexing, Gmail-style search, reading a message and its attachment, then instant reopening
//! from the persistent registry.

use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use mbox_viewer_lib::index::indexer::{IndexingPhase, IndexingProgress};
use mbox_viewer_lib::index::{MailboxIndex, SortOrder};
use mbox_viewer_lib::model::{
    EmbeddingPhase, EmbeddingProgress, ModelState, ModelStatus, SearchMode,
};
use mbox_viewer_lib::state::{AppState, Emitter, MailboxInfo, MailboxStatus, SemanticEmitter};

#[derive(Default)]
struct Events {
    progress: Vec<IndexingProgress>,
    mailboxes: Vec<MailboxInfo>,
}

#[derive(Default)]
struct Collector {
    events: Mutex<Events>,
    changed: Condvar,
}

impl Emitter for Collector {
    fn emit_progress(&self, progress: &IndexingProgress) {
        self.events
            .lock()
            .expect("lock")
            .progress
            .push(progress.clone());
        self.changed.notify_all();
    }

    fn emit_mailbox(&self, mailbox: &MailboxInfo) {
        self.events
            .lock()
            .expect("lock")
            .mailboxes
            .push(mailbox.clone());
        self.changed.notify_all();
    }
}

impl Collector {
    /// Waits (Condvar, no polling) for the end of the indexing of `id`.
    fn wait_settled(&self, id: &str) -> MailboxInfo {
        let guard = self.events.lock().expect("lock");
        let (guard, timeout) = self
            .changed
            .wait_timeout_while(guard, Duration::from_secs(60), |e| {
                !e.mailboxes.iter().any(|m| m.id == id)
            })
            .expect("wait");
        assert!(!timeout.timed_out(), "indexing not finished");
        guard
            .mailboxes
            .iter()
            .find(|m| m.id == id)
            .cloned()
            .expect("mailbox-updated")
    }
}

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

#[test]
fn open_index_search_read_and_download_attachment() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let data_dir = tmp.path().join("data");
    let state = AppState::new(data_dir.clone()).with_temp_dir(tmp.path().join("tmp"));
    let collector = Arc::new(Collector::default());

    // 1. Opening: immediate return with the "indexing" status.
    let opened = state
        .open_mailbox(&fixture("gmail-takeout-sample.mbox"), collector.clone())
        .expect("open_mailbox");
    assert_eq!(opened.status, MailboxStatus::Indexing);
    assert_eq!(opened.name, "gmail-takeout-sample");

    // 2. End of indexing: "ready" with counters and labels.
    let ready = collector.wait_settled(&opened.id);
    assert_eq!(ready.status, MailboxStatus::Ready, "{ready:?}");
    assert_eq!(ready.message_count, 30);
    assert_eq!(ready.error_count, 0);
    assert!(!ready.labels.is_empty());
    {
        let events = collector.events.lock().expect("lock");
        assert_eq!(
            events.progress.first().map(|p| p.phase),
            Some(IndexingPhase::Scanning)
        );
        assert_eq!(
            events.progress.last().map(|p| p.phase),
            Some(IndexingPhase::Done)
        );
    }

    // 3. Gmail-style search.
    let id = ready.id.as_str();
    let from_alice = state
        .search(id, "from:alice", 0, 50, Some(SortOrder::DateAsc))
        .expect("search");
    assert_eq!(from_alice.total, 2);
    assert!(from_alice.items.iter().all(|m| {
        m.from.iter().any(|a| {
            a.address.as_deref() == Some("alice.martin@example.fr")
                || a.name.as_deref().is_some_and(|n| n.contains("Alice"))
        })
    }));
    let kickoff = state.search(id, "kickoff", 0, 50, None).expect("search");
    assert!(kickoff.total >= 4, "Atlas thread: {}", kickoff.total);
    let garcia = state.search(id, "garcia", 0, 50, None).expect("search");
    assert!(garcia.total >= 3, "accent-insensitive: {}", garcia.total);
    let with_pdf = state
        .search(id, "has:attachment filename:pdf -label:spam", 0, 50, None)
        .expect("search");
    assert_eq!(with_pdf.total, 4);
    let paella = state.search(id, "paella", 0, 50, None).expect("search");
    assert!(
        paella
            .items
            .iter()
            .any(|m| m.snippet.as_deref().is_some_and(|s| s.contains("<b>")))
    );

    // 4. Reading message 2 (Atlas thread, attached PDF) and its attachment.
    let message = state.get_message(id, 2).expect("get_message");
    assert_eq!(message.summary.id, 2);
    assert_eq!(message.thread.len(), 4);
    let attachment = message.attachments.first().expect("attachment");
    assert_eq!(
        attachment.filename.as_deref(),
        Some("budget-atlas-2024.pdf")
    );
    let (_, bytes) = state.attachment(id, 2, 0).expect("attachment");
    assert!(bytes.starts_with(b"%PDF"));
    let dest = tmp.path().join("budget.pdf");
    let written = state
        .save_attachment(id, 2, 0, |name| {
            assert_eq!(name, "budget-atlas-2024.pdf");
            Some(dest.clone())
        })
        .expect("save_attachment");
    assert_eq!(written.as_deref(), Some(dest.as_path()));
    assert_eq!(std::fs::read(&dest).expect("read"), bytes);
    let raw = state.raw_message(id, 2).expect("raw");
    assert!(raw.starts_with("From "));

    // 5. Sender suggestions.
    let suggestions = state.suggest(id, "ali").expect("suggest");
    assert!(suggestions.iter().any(|s| s.value.starts_with("alice")));

    // 6. Restart: the registry restores the ready mailbox, without reindexing.
    drop(state);
    let restarted = AppState::load(data_dir);
    let list = restarted.list();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].status, MailboxStatus::Ready);
    assert_eq!(
        restarted.search(id, "", 0, 10, None).expect("search").total,
        30
    );
}

/// v0.7: the index generation that dates the refresh of the dynamic folders is the same for
/// every reader of one index (the app, a restart, the MCP server) and changes with a reindex.
#[test]
fn index_generation_is_stable_until_a_reindex() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let data_dir = tmp.path().join("data");
    let state = AppState::new(data_dir.clone()).with_temp_dir(tmp.path().join("tmp"));
    let collector = Arc::new(Collector::default());
    let opened = state
        .open_mailbox(&fixture("gmail-takeout-sample.mbox"), collector.clone())
        .expect("open_mailbox");
    let ready = collector.wait_settled(&opened.id);
    assert_eq!(ready.status, MailboxStatus::Ready, "{ready:?}");
    let id = ready.id.clone();
    let first = state.get_index(&id).expect("index").generation();
    let index_dir = state.index_dir(&id);
    let other_reader = MailboxIndex::open(&index_dir).expect("open index");
    assert_eq!(other_reader.generation(), first);
    drop(other_reader);
    drop(state);
    let restarted = AppState::load(data_dir);
    assert_eq!(restarted.get_index(&id).expect("index").generation(), first);
    let reindexed = Arc::new(Collector::default());
    restarted.reindex(&id, reindexed.clone()).expect("reindex");
    let ready = reindexed.wait_settled(&id);
    assert_eq!(ready.status, MailboxStatus::Ready, "{ready:?}");
    assert_ne!(restarted.get_index(&id).expect("index").generation(), first);
}

/// Events of the local model, for the opt-in real-model run below.
#[derive(Default)]
struct ModelEvents {
    statuses: Mutex<Vec<(std::time::Instant, ModelStatus)>>,
    status_changed: Condvar,
    embedding: Mutex<Vec<(std::time::Instant, EmbeddingProgress)>>,
    embedding_changed: Condvar,
}

impl SemanticEmitter for ModelEvents {
    fn emit_model_status(&self, status: &ModelStatus) {
        let now = std::time::Instant::now();
        self.statuses
            .lock()
            .expect("lock")
            .push((now, status.clone()));
        self.status_changed.notify_all();
    }

    fn emit_embedding(&self, progress: &EmbeddingProgress) {
        let now = std::time::Instant::now();
        self.embedding
            .lock()
            .expect("lock")
            .push((now, progress.clone()));
        self.embedding_changed.notify_all();
    }
}

/// Real model, run on request only: it downloads the pinned model (149 MB) through
/// `install_model` (a real network access), unless the data folder already holds it.
/// `MBOX_VIEWER_REAL_DATA_DIR=<empty or reused folder> [MBOX_VIEWER_REAL_MBOXES=a.mbox:b.mbox]
/// cargo test --test end_to_end real_model -- --ignored --nocapture`. The folder keeps the
/// model, the indexes and the registry, so the command line and the MCP server of a debug build
/// can use it afterwards with `--data-dir`.
#[test]
#[ignore = "downloads the real model (149 MB): see the doc comment"]
fn real_model_install_embed_and_search() {
    use std::time::Instant;
    let data_dir = PathBuf::from(
        std::env::var_os("MBOX_VIEWER_REAL_DATA_DIR").expect("MBOX_VIEWER_REAL_DATA_DIR"),
    );
    let mboxes: Vec<PathBuf> = match std::env::var("MBOX_VIEWER_REAL_MBOXES") {
        Ok(list) => list.split(':').map(PathBuf::from).collect(),
        Err(_) => vec![fixture("gmail-takeout-sample.mbox")],
    };
    let state = AppState::load(data_dir);
    let events = Arc::new(ModelEvents::default());
    state.set_semantic_emitter(events.clone());

    if state.model_status().state != ModelState::Installed {
        let started = Instant::now();
        state.install_model(false).expect("install_model");
        let guard = events.statuses.lock().expect("lock");
        let (guard, timeout) = events
            .status_changed
            .wait_timeout_while(guard, Duration::from_secs(1800), |s| {
                !s.iter()
                    .any(|(_, st)| matches!(st.state, ModelState::Installed | ModelState::Failed))
            })
            .expect("wait");
        assert!(!timeout.timed_out(), "install not finished");
        let last = guard.last().map(|(_, s)| s.clone()).expect("status");
        assert_eq!(last.state, ModelState::Installed, "{last:?}");
        eprintln!(
            "install: {:.1} s, {} bytes",
            started.elapsed().as_secs_f64(),
            last.download_bytes
        );
    }

    for path in mboxes {
        let collector = Arc::new(Collector::default());
        let started = Instant::now();
        let opened = state.open_mailbox(&path, collector.clone()).expect("open");
        let ready = collector.wait_settled(&opened.id);
        assert_eq!(ready.status, MailboxStatus::Ready, "{ready:?}");
        eprintln!(
            "{}: indexed {} messages in {:.1} s",
            ready.name,
            ready.message_count,
            started.elapsed().as_secs_f64()
        );
        let id = ready.id.clone();
        let guard = events.embedding.lock().expect("lock");
        let (guard, timeout) = events
            .embedding_changed
            .wait_timeout_while(guard, Duration::from_secs(1800), |e| {
                !e.iter().any(|(_, p)| {
                    p.mailbox_id == id
                        && matches!(
                            p.phase,
                            EmbeddingPhase::Done
                                | EmbeddingPhase::Failed
                                | EmbeddingPhase::Cancelled
                        )
                })
            })
            .expect("wait");
        assert!(!timeout.timed_out(), "embedding not finished");
        let mine: Vec<_> = guard.iter().filter(|(_, p)| p.mailbox_id == id).collect();
        let first = mine
            .iter()
            .find(|(_, p)| p.phase == EmbeddingPhase::Embedding)
            .map(|(t, _)| *t)
            .expect("embedding phase");
        let (end, last) = mine.last().map(|(t, p)| (*t, p.clone())).expect("last");
        assert_eq!(last.phase, EmbeddingPhase::Done, "{last:?}");
        let seconds = end.duration_since(first).as_secs_f64();
        eprintln!(
            "{}: embedded {} messages in {:.2} s ({:.0} messages/s)",
            ready.name,
            last.total,
            seconds,
            last.total as f64 / seconds.max(1e-9)
        );
        drop(guard);

        let queries = [
            "facture impayée",
            "vol annulé",
            "réunion de lancement du projet",
            "recette de cuisine",
            "panne du serveur de production",
            "parcel delivery delayed",
            "contract renewal",
            "le programme plante quand le fichier est vide",
            "from:alice réunion",
        ];
        for mode in [SearchMode::Semantic, SearchMode::Hybrid] {
            for query in queries {
                let started = Instant::now();
                let found = state
                    .search_mode(&id, query, 0, 50, Some(SortOrder::Relevance), Some(mode))
                    .expect("search");
                let ms = started.elapsed().as_secs_f64() * 1000.0;
                let top: Vec<String> = found
                    .items
                    .iter()
                    .take(3)
                    .map(|m| {
                        format!(
                            "{}{}",
                            m.subject.chars().take(48).collect::<String>(),
                            if m.semantic_match { " [meaning]" } else { "" }
                        )
                    })
                    .collect();
                eprintln!(
                    "{mode:?} {query:?}: {} results in {ms:.1} ms; top: {top:?}",
                    found.total
                );
            }
        }
    }
}
