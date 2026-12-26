//! Tauri commands exposed to the frontend. Thin: validation, delegation to
//! `state`/`index`/`mbox`, event emission. Detailed contract: `docs/contracts.md`.
//!
//! Every potentially long operation (disk access, index, MIME parsing) runs inside
//! `spawn_blocking` so as never to block the IPC runtime.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use tauri::{AppHandle, Manager, Runtime, State, WebviewWindow};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use tauri_plugin_opener::OpenerExt;

use crate::annotations::{AnnotationsView, FolderInfo};
use crate::error::{AppError, Result};
use crate::export::{ExportFormat, ExportOutcome};
use crate::index::indexer::IndexingProgress;
use crate::index::{
    GroupBy, MessageSummary, PeopleFilter, PeopleResponse, SearchResponse, SortOrder, Stats,
    Suggestion,
};
use crate::locale::Lang;
use crate::mcp::McpConfigSnippets;
use crate::messages::ErrorCode;
use crate::settings::Settings;
use crate::state::{AppState, Emitter, ExportSelection, MailboxInfo, PeopleProgress, QueryCount};

/// `indexing-progress` event (payload `IndexingProgress`).
pub const EVENT_INDEXING_PROGRESS: &str = "indexing-progress";
/// `mailbox-updated` event (payload `MailboxInfo`).
pub const EVENT_MAILBOX_UPDATED: &str = "mailbox-updated";
/// `open-files` event (payload `string[]`).
pub const EVENT_OPEN_FILES: &str = "open-files";
/// `open-settings` event (no payload): "Preferences…" / "Settings…" of the native menu.
pub const EVENT_OPEN_SETTINGS: &str = "open-settings";
/// `model-status` event (payload `ModelStatus`, local model).
pub const EVENT_MODEL_STATUS: &str = "model-status";
/// `embedding-progress` event (payload `EmbeddingProgress`, local model).
pub const EVENT_EMBEDDING_PROGRESS: &str = "embedding-progress";
/// `people-progress` event (payload `PeopleProgress`, people directory).
pub const EVENT_PEOPLE_PROGRESS: &str = "people-progress";

/// Defined in `state.rs` (the headless build has no `commands` module); re-exported so that
/// the command signatures and the path `commands::MessageDetail` keep working.
pub use crate::state::{InlineImage, MessageDetail};

/// Events go to every window of the application.
impl<R: Runtime> Emitter for AppHandle<R> {
    fn emit_progress(&self, progress: &IndexingProgress) {
        if let Err(e) = tauri::Emitter::emit(self, EVENT_INDEXING_PROGRESS, progress) {
            log::warn!("cannot emit {EVENT_INDEXING_PROGRESS}: {e}");
        }
    }

    fn emit_mailbox(&self, mailbox: &MailboxInfo) {
        if let Err(e) = tauri::Emitter::emit(self, EVENT_MAILBOX_UPDATED, mailbox) {
            log::warn!("cannot emit {EVENT_MAILBOX_UPDATED}: {e}");
        }
    }

    fn emit_people_progress(&self, progress: &PeopleProgress) {
        if let Err(e) = tauri::Emitter::emit(self, EVENT_PEOPLE_PROGRESS, progress) {
            log::warn!("cannot emit {EVENT_PEOPLE_PROGRESS}: {e}");
        }
    }
}

impl<R: Runtime> crate::state::SemanticEmitter for AppHandle<R> {
    fn emit_model_status(&self, status: &crate::model::ModelStatus) {
        if let Err(e) = tauri::Emitter::emit(self, EVENT_MODEL_STATUS, status) {
            log::warn!("cannot emit {EVENT_MODEL_STATUS}: {e}");
        }
    }

    fn emit_embedding(&self, progress: &crate::model::EmbeddingProgress) {
        if let Err(e) = tauri::Emitter::emit(self, EVENT_EMBEDDING_PROGRESS, progress) {
            log::warn!("cannot emit {EVENT_EMBEDDING_PROGRESS}: {e}");
        }
    }
}

/// `chat-progress` event (payload [`ChatProgressEvent`]).
pub const EVENT_CHAT_PROGRESS: &str = "chat-progress";
/// `chat-pull` event (payload `PullProgress`): download of a chat model.
pub const EVENT_CHAT_PULL: &str = "chat-pull";
/// `dictation-install` event (payload `DictationProgress`): download of the dictation model.
pub const EVENT_DICTATION_INSTALL: &str = "dictation-install";
/// `dictation-level` event (payload `DictationLevel`): what the microphone hears.
pub const EVENT_DICTATION_LEVEL: &str = "dictation-level";

/// Files to open received from the system (argv, second instance, `RunEvent::Opened`) before
/// the frontend listens to `open-files`. The frontend sets up its listeners then calls
/// `list_mailboxes`: that call marks the frontend ready and triggers the emission of the
/// pending paths; afterwards, new paths are emitted immediately.
#[derive(Debug, Default)]
pub struct PendingOpenFiles {
    inner: Mutex<PendingInner>,
}

#[derive(Debug, Default)]
struct PendingInner {
    frontend_ready: bool,
    paths: Vec<String>,
}

impl PendingOpenFiles {
    /// Adds paths; returns those to emit right away if the frontend is ready.
    pub fn push(&self, paths: Vec<String>) -> Option<Vec<String>> {
        let mut inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        if inner.frontend_ready {
            return Some(paths);
        }
        for path in paths {
            if !inner.paths.contains(&path) {
                inner.paths.push(path);
            }
        }
        None
    }

    /// Marks the frontend ready and returns (removing them) the pending paths.
    pub fn mark_ready(&self) -> Vec<String> {
        let mut inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        inner.frontend_ready = true;
        std::mem::take(&mut inner.paths)
    }
}

/// Emits `open-files` (pending paths if the frontend is not listening yet).
pub fn queue_open_files<R: Runtime>(
    app: &AppHandle<R>,
    pending: &PendingOpenFiles,
    paths: &[PathBuf],
) {
    let payload: Vec<String> = paths
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    if payload.is_empty() {
        return;
    }
    if let Some(now) = pending.push(payload) {
        emit_open_files(app, now);
    }
}

fn emit_open_files<R: Runtime>(app: &AppHandle<R>, paths: Vec<String>) {
    if let Err(e) = tauri::Emitter::emit(app, EVENT_OPEN_FILES, paths) {
        log::warn!("cannot emit {EVENT_OPEN_FILES}: {e}");
    }
}

/// Runs `f` on the blocking thread pool of the runtime.
async fn blocking<T, F>(f: F) -> Result<T>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| AppError::Other(format!("task interrupted: {e}")))?
}

fn emitter_for<R: Runtime>(app: &AppHandle<R>) -> Arc<dyn Emitter> {
    Arc::new(app.clone())
}

/// Registers the mailbox and starts indexing if needed. Returns the immediate state. `entry`
/// (v0.8): the entry to open inside a `.zip` archive (`AppState::open_mailbox_entry`), ignored
/// for any other source.
#[tauri::command]
pub async fn open_mailbox(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
    entry: Option<String>,
) -> Result<MailboxInfo> {
    let state = state.inner().clone();
    let emitter = emitter_for(&app);
    blocking(move || state.open_mailbox_entry(Path::new(&path), entry.as_deref(), emitter)).await
}

/// Mailbox entries of a `.zip` archive, read from its central directory (v0.8).
#[tauri::command]
pub async fn list_archive(
    state: State<'_, AppState>,
    path: String,
) -> Result<crate::import::archive::ArchiveListing> {
    let state = state.inner().clone();
    blocking(move || state.list_archive(Path::new(&path))).await
}

/// Opens every mailbox entry of several `.zip` archives, the parts of a split Takeout export
/// joined into one mailbox (`AppState::open_archives`, v0.8). Returns the immediate states.
#[tauri::command]
pub async fn open_archives(
    app: AppHandle,
    state: State<'_, AppState>,
    paths: Vec<String>,
) -> Result<Vec<MailboxInfo>> {
    let state = state.inner().clone();
    let emitter = emitter_for(&app);
    let paths: Vec<std::path::PathBuf> = paths.into_iter().map(std::path::PathBuf::from).collect();
    blocking(move || state.open_archives(&paths, emitter)).await
}

/// Opens one mailbox named `name` with every message of several mailboxes that come from zip
/// archives (`AppState::join_archives`). Returns its immediate state.
#[tauri::command]
pub async fn join_archives(
    app: AppHandle,
    state: State<'_, AppState>,
    mailbox_ids: Vec<String>,
    name: String,
) -> Result<MailboxInfo> {
    let state = state.inner().clone();
    let emitter = emitter_for(&app);
    blocking(move || state.join_archives(&mailbox_ids, &name, emitter)).await
}

/// Opens several `.eml` / `.emlx` files as ONE mailbox named after their common parent folder
/// (`AppState::open_messages`). Returns the immediate state.
#[tauri::command]
pub async fn open_messages(
    app: AppHandle,
    state: State<'_, AppState>,
    paths: Vec<String>,
) -> Result<MailboxInfo> {
    let state = state.inner().clone();
    let emitter = emitter_for(&app);
    let paths: Vec<std::path::PathBuf> = paths.into_iter().map(std::path::PathBuf::from).collect();
    blocking(move || state.open_messages(&paths, emitter)).await
}

/// List of the mailboxes. First call of the frontend (listeners set up): the files received
/// from the system before it loaded are then emitted via `open-files`.
#[tauri::command]
pub async fn list_mailboxes(
    app: AppHandle,
    state: State<'_, AppState>,
    pending: State<'_, PendingOpenFiles>,
) -> Result<Vec<MailboxInfo>> {
    let list = state.list();
    let paths = pending.mark_ready();
    if !paths.is_empty() {
        emit_open_files(&app, paths);
    }
    Ok(list)
}

/// Forgets the mailbox and deletes its index.
#[tauri::command]
pub async fn remove_mailbox(state: State<'_, AppState>, mailbox_id: String) -> Result<()> {
    let state = state.inner().clone();
    blocking(move || state.remove(&mailbox_id)).await
}

#[tauri::command]
pub async fn reindex_mailbox(
    app: AppHandle,
    state: State<'_, AppState>,
    mailbox_id: String,
) -> Result<MailboxInfo> {
    let state = state.inner().clone();
    let emitter = emitter_for(&app);
    blocking(move || state.reindex(&mailbox_id, emitter)).await
}

#[tauri::command]
pub async fn cancel_indexing(state: State<'_, AppState>, mailbox_id: String) -> Result<()> {
    state.cancel(&mailbox_id)
}

#[tauri::command]
pub async fn search(
    state: State<'_, AppState>,
    mailbox_id: String,
    query: String,
    offset: usize,
    limit: usize,
    sort: Option<SortOrder>,
    mode: Option<crate::index::SearchMode>,
) -> Result<SearchResponse> {
    let state = state.inner().clone();
    blocking(move || state.search_mode(&mailbox_id, &query, offset, limit, sort, mode)).await
}

/// Message counts of the results of `query` grouped by `group_by` (v0.6, facets panel).
#[tauri::command]
pub async fn get_statistics(
    state: State<'_, AppState>,
    mailbox_id: String,
    query: String,
    group_by: GroupBy,
    limit: usize,
) -> Result<Stats> {
    let state = state.inner().clone();
    blocking(move || state.statistics(&mailbox_id, &query, group_by, limit)).await
}

/// People directory of a mailbox, filtered, sorted and paged (v0.13, People view). A
/// computation (no valid cache) emits `people-progress`.
#[tauri::command]
pub async fn get_people(
    app: AppHandle,
    state: State<'_, AppState>,
    mailbox_id: String,
    filter: PeopleFilter,
) -> Result<PeopleResponse> {
    let state = state.inner().clone();
    let emitter = emitter_for(&app);
    blocking(move || state.people(&mailbox_id, &filter, Some(emitter))).await
}

/// Messages similar to `id`, best first, decorated like search results (v0.6, reading pane).
#[tauri::command]
pub async fn search_similar(
    state: State<'_, AppState>,
    mailbox_id: String,
    id: u64,
    limit: usize,
) -> Result<Vec<MessageSummary>> {
    let state = state.inner().clone();
    blocking(move || state.similar(&mailbox_id, id, limit)).await
}

#[tauri::command]
pub async fn get_message(
    state: State<'_, AppState>,
    mailbox_id: String,
    id: u64,
) -> Result<MessageDetail> {
    let state = state.inner().clone();
    blocking(move || state.get_message(&mailbox_id, id)).await
}

/// Raw source of the message (UTF-8 lossy), envelope included.
#[tauri::command]
pub async fn get_raw_message(
    state: State<'_, AppState>,
    mailbox_id: String,
    id: u64,
) -> Result<String> {
    let state = state.inner().clone();
    blocking(move || state.raw_message(&mailbox_id, id)).await
}

/// Saves an attachment: native "Save as" dialog opened here (Downloads directory, sanitised
/// name), never a path provided by the webview (SEC-10).
/// Returns the written path, or `None` if the user cancels. The dialog is attached to the
/// calling window (modal sheet on macOS, owner window on Windows).
#[tauri::command]
pub async fn save_attachment(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
    mailbox_id: String,
    id: u64,
    attachment_index: usize,
) -> Result<Option<String>> {
    let state = state.inner().clone();
    blocking(move || {
        let choose = |name: &str| ask_save_path(&app, &window, name);
        let written = state.save_attachment(&mailbox_id, id, attachment_index, choose)?;
        Ok(written.map(|path| path.to_string_lossy().into_owned()))
    })
    .await
}

/// Native "Save as" dialog, modal for `parent` (blocking call: outside the main thread
/// only).
fn ask_save_path<R: Runtime>(
    app: &AppHandle<R>,
    parent: &WebviewWindow<R>,
    file_name: &str,
) -> Option<PathBuf> {
    let title = match crate::locale::current(app) {
        Lang::Fr => "Enregistrer la pièce jointe",
        Lang::En => "Save attachment",
    };
    let mut dialog = app
        .dialog()
        .file()
        .set_parent(parent)
        .set_title(title)
        .set_file_name(file_name)
        .set_can_create_directories(true);
    match app.path().download_dir() {
        Ok(dir) => dialog = dialog.set_directory(dir),
        Err(e) => log::debug!("Downloads directory not found: {e}"),
    }
    let picked = dialog.blocking_save_file()?;
    match picked.into_path() {
        Ok(path) => Some(path),
        Err(e) => {
            log::warn!("unusable save path: {e}");
            None
        }
    }
}

/// Writes the attachment into a temporary file and opens it with the default application.
/// Executable types: refused; risky types (archives, macros, HTML…): confirmation through a
/// native dialog (refusal → nothing is opened, no error).
#[tauri::command]
pub async fn open_attachment(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
    mailbox_id: String,
    id: u64,
    attachment_index: usize,
) -> Result<()> {
    let state = state.inner().clone();
    blocking(move || {
        let confirm = |name: &str| confirm_risky_open(&app, &window, name);
        let Some(path) =
            state.write_attachment_to_temp_confirmed(&mailbox_id, id, attachment_index, confirm)?
        else {
            log::info!("opening of attachment {attachment_index} of message {id} cancelled");
            return Ok(());
        };
        app.opener()
            .open_path(path.to_string_lossy(), None::<&str>)
            .map_err(|e| {
                log::warn!("cannot open {}: {e}", path.display());
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                AppError::coded(
                    ErrorCode::AttachmentOpenFailed,
                    [("name", name.into_owned())],
                )
            })
    })
    .await
}

/// Asks for confirmation before opening a risky file, modal dialog for `parent` (blocking
/// call: outside the main thread only).
fn confirm_risky_open<R: Runtime>(
    app: &AppHandle<R>,
    parent: &WebviewWindow<R>,
    name: &str,
) -> bool {
    let (title, message, open, cancel) = if crate::locale::current(app) == Lang::Fr {
        (
            "Ouvrir la pièce jointe ?",
            format!(
                "« {name} » peut contenir du contenu actif (macros, scripts, fichiers \
                 exécutables). Ne l'ouvrez que si vous faites confiance à l'expéditeur."
            ),
            "Ouvrir",
            "Annuler",
        )
    } else {
        (
            "Open attachment?",
            format!(
                "“{name}” may contain active content (macros, scripts, executable files). \
                 Only open it if you trust the sender."
            ),
            "Open",
            "Cancel",
        )
    };
    app.dialog()
        .message(message)
        .parent(parent)
        .title(title)
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancelCustom(
            open.to_string(),
            cancel.to_string(),
        ))
        .blocking_show()
}

#[tauri::command]
pub async fn suggest_senders(
    state: State<'_, AppState>,
    mailbox_id: String,
    prefix: String,
) -> Result<Vec<Suggestion>> {
    let state = state.inner().clone();
    blocking(move || state.suggest(&mailbox_id, &prefix)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_dialog_names_carry_the_extension_and_no_folder() {
        assert_eq!(
            export_file_name("Newsletters", ExportFormat::Mbox),
            "Newsletters.mbox"
        );
        assert_eq!(
            export_file_name("Q3 report", ExportFormat::EmlZip),
            "Q3 report.zip"
        );
        assert_eq!(
            export_file_name("../etc/passwd", ExportFormat::Mbox),
            "Ibidem export.mbox"
        );
        assert_eq!(
            export_file_name("", ExportFormat::EmlZip),
            "Ibidem export.zip"
        );
    }

    #[test]
    fn pending_open_files_are_held_until_frontend_is_ready() {
        let pending = PendingOpenFiles::default();
        assert_eq!(pending.push(vec!["/a.mbox".into()]), None);
        assert_eq!(pending.push(vec!["/b.mbox".into(), "/a.mbox".into()]), None);
        assert_eq!(
            pending.mark_ready(),
            vec!["/a.mbox".to_string(), "/b.mbox".to_string()]
        );
        // Then: immediate emission, nothing pending any more.
        assert_eq!(
            pending.push(vec!["/c.mbox".into()]),
            Some(vec!["/c.mbox".to_string()])
        );
        assert!(pending.mark_ready().is_empty());
    }
}

// ---------------------------------------------------------------------------------------------
// Annotations (virtual folders, tags): spec docs/superpowers/specs/2026-12-01-annotations-design.md
// Every mutation returns the updated view.

#[tauri::command]
pub async fn get_annotations(
    state: State<'_, AppState>,
    mailbox_id: String,
) -> Result<AnnotationsView> {
    let state = state.inner().clone();
    blocking(move || state.get_annotations(&mailbox_id)).await
}

#[tauri::command]
pub async fn create_tag(
    state: State<'_, AppState>,
    mailbox_id: String,
    name: String,
    color: u8,
) -> Result<AnnotationsView> {
    let state = state.inner().clone();
    blocking(move || state.create_tag(&mailbox_id, &name, color)).await
}

#[tauri::command]
pub async fn update_tag(
    state: State<'_, AppState>,
    mailbox_id: String,
    tag_id: String,
    name: Option<String>,
    color: Option<u8>,
) -> Result<AnnotationsView> {
    let state = state.inner().clone();
    blocking(move || state.update_tag(&mailbox_id, &tag_id, name.as_deref(), color)).await
}

#[tauri::command]
pub async fn delete_tag(
    state: State<'_, AppState>,
    mailbox_id: String,
    tag_id: String,
) -> Result<AnnotationsView> {
    let state = state.inner().clone();
    blocking(move || state.delete_tag(&mailbox_id, &tag_id)).await
}

#[tauri::command]
pub async fn create_folder(
    state: State<'_, AppState>,
    mailbox_id: String,
    name: String,
    query: Option<String>,
) -> Result<AnnotationsView> {
    let state = state.inner().clone();
    blocking(move || state.create_folder(&mailbox_id, &name, query.as_deref())).await
}

#[tauri::command]
pub async fn rename_folder(
    state: State<'_, AppState>,
    mailbox_id: String,
    folder_id: String,
    name: String,
) -> Result<AnnotationsView> {
    let state = state.inner().clone();
    blocking(move || state.rename_folder(&mailbox_id, &folder_id, &name)).await
}

#[tauri::command]
pub async fn delete_folder(
    state: State<'_, AppState>,
    mailbox_id: String,
    folder_id: String,
) -> Result<AnnotationsView> {
    let state = state.inner().clone();
    blocking(move || state.delete_folder(&mailbox_id, &folder_id)).await
}

/// Applies (`add`) and removes (`remove`) tags on a batch of messages.
#[tauri::command]
pub async fn set_message_tags(
    state: State<'_, AppState>,
    mailbox_id: String,
    ids: Vec<u64>,
    add: Vec<String>,
    remove: Vec<String>,
) -> Result<AnnotationsView> {
    let state = state.inner().clone();
    blocking(move || state.set_message_tags(&mailbox_id, &ids, &add, &remove)).await
}

#[tauri::command]
pub async fn add_to_folder(
    state: State<'_, AppState>,
    mailbox_id: String,
    folder_id: String,
    ids: Vec<u64>,
) -> Result<AnnotationsView> {
    let state = state.inner().clone();
    blocking(move || state.add_to_folder(&mailbox_id, &folder_id, &ids)).await
}

#[tauri::command]
pub async fn remove_from_folder(
    state: State<'_, AppState>,
    mailbox_id: String,
    folder_id: String,
    ids: Vec<u64>,
) -> Result<AnnotationsView> {
    let state = state.inner().clone();
    blocking(move || state.remove_from_folder(&mailbox_id, &folder_id, &ids)).await
}

/// Runs `query` for ALL its results (cap `annotations::FOLDER_ADD_CAP`) and adds them to the folder.
#[tauri::command]
pub async fn add_search_to_folder(
    state: State<'_, AppState>,
    mailbox_id: String,
    folder_id: String,
    query: String,
) -> Result<AnnotationsView> {
    let state = state.inner().clone();
    blocking(move || state.add_search_to_folder(&mailbox_id, &folder_id, &query)).await
}

// ---------------------------------------------------------------------------------------------
// Dynamic folders and export: contract in docs/contracts.md, "Dynamic folders and export (v0.7)".

/// Creates a dynamic folder (saved search) and refreshes it once.
#[tauri::command]
pub async fn create_dynamic_folder(
    state: State<'_, AppState>,
    mailbox_id: String,
    name: String,
    query: String,
) -> Result<FolderInfo> {
    let state = state.inner().clone();
    blocking(move || state.create_dynamic_folder(&mailbox_id, &name, &query)).await
}

/// Replaces the query of a dynamic folder, then refreshes it.
#[tauri::command]
pub async fn set_folder_query(
    state: State<'_, AppState>,
    mailbox_id: String,
    folder_id: String,
    query: String,
) -> Result<FolderInfo> {
    let state = state.inner().clone();
    blocking(move || state.set_folder_query(&mailbox_id, &folder_id, &query)).await
}

/// Runs the query of a dynamic folder again (manual refresh).
#[tauri::command]
pub async fn refresh_dynamic_folder(
    state: State<'_, AppState>,
    mailbox_id: String,
    folder_id: String,
) -> Result<FolderInfo> {
    let state = state.inner().clone();
    blocking(move || state.refresh_dynamic_folder(&mailbox_id, &folder_id)).await
}

/// Refreshes the stale dynamic folders and returns every folder of the mailbox.
#[tauri::command]
pub async fn sync_dynamic_folders(
    state: State<'_, AppState>,
    mailbox_id: String,
) -> Result<Vec<FolderInfo>> {
    let state = state.inner().clone();
    blocking(move || state.sync_dynamic_folders(&mailbox_id)).await
}

/// Number of messages matching `query` (live count of the query dialog).
#[tauri::command]
pub async fn preview_query_count(
    state: State<'_, AppState>,
    mailbox_id: String,
    query: String,
) -> Result<QueryCount> {
    let state = state.inner().clone();
    blocking(move || state.preview_query_count(&mailbox_id, &query)).await
}

/// Native "Save as" dialog of an export, opened here (Downloads directory, sanitised name with
/// the extension of `format`), modal for the calling window. The chosen path is remembered and
/// accepted once by [`export_messages_to_file`]; `None` when the user cancels. The webview needs
/// no `dialog:allow-save` permission.
#[tauri::command]
pub async fn pick_export_path(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
    default_name: String,
    format: ExportFormat,
) -> Result<Option<String>> {
    let state = state.inner().clone();
    blocking(move || {
        let name = export_file_name(&default_name, format);
        let Some(path) = ask_export_path(&app, &window, &name, format) else {
            return Ok(None);
        };
        state.remember_export_destination(&path);
        Ok(Some(path.to_string_lossy().into_owned()))
    })
    .await
}

/// File name proposed by the export dialog: `default_name` with the extension of `format`,
/// sanitised like the MCP export names; `Ibidem export.<ext>` when it is unusable.
fn export_file_name(default_name: &str, format: ExportFormat) -> String {
    use crate::mcp::export_tool::export_name;
    export_name(Some(default_name), format, "Ibidem")
        .or_else(|_| export_name(None, format, "Ibidem"))
        .unwrap_or_else(|_| format!("export{}", crate::mcp::export_tool::extension(format)))
}

fn ask_export_path<R: Runtime>(
    app: &AppHandle<R>,
    parent: &WebviewWindow<R>,
    file_name: &str,
    format: ExportFormat,
) -> Option<PathBuf> {
    let (title, filter, extension) = match (crate::locale::current(app), format) {
        (Lang::Fr, ExportFormat::Mbox) => ("Exporter les messages", "Fichier mbox", "mbox"),
        (Lang::Fr, ExportFormat::EmlZip) => (
            "Exporter les messages",
            "Archive zip de fichiers .eml",
            "zip",
        ),
        (Lang::En, ExportFormat::Mbox) => ("Export messages", "Mbox file", "mbox"),
        (Lang::En, ExportFormat::EmlZip) => ("Export messages", "Zip of .eml files", "zip"),
    };
    let mut dialog = app
        .dialog()
        .file()
        .set_parent(parent)
        .set_title(title)
        .set_file_name(file_name)
        .add_filter(filter, &[extension])
        .set_can_create_directories(true);
    match app.path().download_dir() {
        Ok(dir) => dialog = dialog.set_directory(dir),
        Err(e) => log::debug!("Downloads directory not found: {e}"),
    }
    let picked = dialog.blocking_save_file()?;
    match picked.into_path() {
        Ok(path) => Some(path),
        Err(e) => {
            log::warn!("unusable save path: {e}");
            None
        }
    }
}

/// Writes the messages of `selection` to `path`, a path returned by [`pick_export_path`] in
/// this session (any other path: `export_destination_refused`).
#[tauri::command]
pub async fn export_messages_to_file(
    state: State<'_, AppState>,
    mailbox_id: String,
    selection: ExportSelection,
    format: ExportFormat,
    path: String,
) -> Result<ExportOutcome> {
    let state = state.inner().clone();
    blocking(move || {
        let dest = PathBuf::from(&path);
        if !state.take_export_destination(&dest) {
            return Err(AppError::coded(
                crate::messages::ErrorCode::ExportDestinationRefused,
                [],
            ));
        }
        let result = state.export_to_file(&mailbox_id, &selection, format, &dest);
        if result.is_err() {
            // The same destination may be retried (for example with a smaller selection).
            state.remember_export_destination(&dest);
        }
        result
    })
    .await
}

/// Reveals in Finder / Explorer a file written by [`export_messages_to_file`] during this
/// session; the webview gets no opener reveal permission.
#[tauri::command]
pub async fn reveal_exported_file(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> Result<()> {
    let state = state.inner().clone();
    blocking(move || {
        let path = PathBuf::from(path);
        if !state.was_exported(&path) {
            return Err(AppError::coded(
                crate::messages::ErrorCode::ExportDestinationRefused,
                [],
            ));
        }
        app.opener()
            .reveal_item_in_dir(&path)
            .map_err(|e| AppError::Other(format!("cannot reveal {}: {e}", path.display())))
    })
    .await
}

// ---------------------------------------------------------------------------------------------
// Local model: contract in docs/contracts.md, "Local model (v0.9)".

/// Status of the AI search model (no network access, no hashing).
#[tauri::command]
pub async fn get_model_status(state: State<'_, AppState>) -> Result<crate::model::ModelStatus> {
    let state = state.inner().clone();
    blocking(move || Ok(state.model_status())).await
}

/// Starts the one-time download of the model in the background (through `crate::net`, like the
/// opt-in update check); `fallback`: the official file, after the user confirmed its size.
#[tauri::command]
pub async fn install_model(
    state: State<'_, AppState>,
    fallback: Option<bool>,
) -> Result<crate::model::ModelStatus> {
    let state = state.inner().clone();
    blocking(move || state.install_model(fallback.unwrap_or(false))).await
}

/// Stops the running download (idempotent); the partial files are kept.
#[tauri::command]
pub async fn cancel_model_install(state: State<'_, AppState>) -> Result<crate::model::ModelStatus> {
    let state = state.inner().clone();
    blocking(move || Ok(state.cancel_model_install())).await
}

/// "Download again": deletes the installed model and installs it again.
#[tauri::command]
pub async fn reinstall_model(state: State<'_, AppState>) -> Result<crate::model::ModelStatus> {
    let state = state.inner().clone();
    blocking(move || state.reinstall_model()).await
}

/// Removes the model and the vectors of every mailbox.
#[tauri::command]
pub async fn uninstall_model(state: State<'_, AppState>) -> Result<crate::model::ModelStatus> {
    let state = state.inner().clone();
    blocking(move || state.uninstall_model()).await
}

/// Stores whether the installation is proposed at startup, and the "Not now" delay.
#[tauri::command]
pub async fn set_model_prompt(
    state: State<'_, AppState>,
    prompt: crate::settings::ModelPrompt,
    snoozed_until: Option<i64>,
) -> Result<crate::model::ModelStatus> {
    let state = state.inner().clone();
    blocking(move || state.set_model_prompt(prompt, snoozed_until)).await
}

/// Stops the embedding job of a mailbox (idempotent).
#[tauri::command]
pub async fn cancel_embedding(state: State<'_, AppState>, mailbox_id: String) -> Result<()> {
    let state = state.inner().clone();
    blocking(move || state.cancel_embedding(&mailbox_id)).await
}

// ---------------------------------------------------------------------------------------------
// Settings (interface language): contract in docs/contracts.md, "i18n layer (v0.3)".

// ------------------------------------------------------------------ chat with a local model

/// Payload of `chat-progress`: the conversation, then the fields of [`crate::chat::engine::Progress`].
#[derive(Debug, Clone, serde::Serialize)]
pub struct ChatProgressEvent {
    pub session: String,
    #[serde(flatten)]
    pub progress: crate::chat::engine::Progress,
}

fn emit_chat<P: serde::Serialize + Clone>(app: &AppHandle, event: &str, payload: P) {
    if let Err(e) = tauri::Emitter::emit(app, event, payload) {
        log::warn!("cannot emit {event}: {e}");
    }
}

/// Ollama, its models, and the model that suits this computer.
#[tauri::command]
pub async fn chat_status(
    chat: State<'_, Arc<crate::chat::Chat>>,
) -> Result<crate::chat::ChatStatus> {
    let chat = Arc::clone(&chat);
    blocking(move || Ok(chat.status())).await
}

/// Asks a question about a mailbox; the answer comes piece by piece through `chat-progress`, then
/// whole as the result.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn chat_ask(
    app: AppHandle,
    state: State<'_, AppState>,
    chat: State<'_, Arc<crate::chat::Chat>>,
    session: String,
    mailbox_id: String,
    model: String,
    text: String,
    open_mail: Option<u64>,
    summary: bool,
    thread: bool,
    french: bool,
) -> Result<crate::chat::engine::Answer> {
    let state = state.inner().clone();
    let chat = Arc::clone(&chat);
    blocking(move || {
        let question = crate::chat::Question {
            session: &session,
            mailbox: &mailbox_id,
            model: &model,
            text: &text,
            open_mail,
            summary,
            thread,
            french,
        };
        chat.ask(&state, &question, &mut |progress| {
            let session = session.clone();
            emit_chat(
                &app,
                EVENT_CHAT_PROGRESS,
                ChatProgressEvent { session, progress },
            );
        })
    })
    .await
}

/// Stops the answer in progress; what was written is kept.
#[tauri::command]
pub async fn chat_stop(chat: State<'_, Arc<crate::chat::Chat>>, session: String) -> Result<()> {
    chat.stop(&session);
    Ok(())
}

/// Forgets a conversation.
#[tauri::command]
pub async fn chat_reset(chat: State<'_, Arc<crate::chat::Chat>>, session: String) -> Result<()> {
    chat.reset(&session);
    Ok(())
}

/// The sentences already written about the people of a mailbox, by address.
#[tauri::command]
pub async fn person_summaries(
    state: State<'_, AppState>,
    chat: State<'_, Arc<crate::chat::Chat>>,
    mailbox_id: String,
) -> Result<crate::chat::person::Summaries> {
    let state = state.inner().clone();
    let chat = Arc::clone(&chat);
    blocking(move || Ok(chat.person_summaries(&state, &mailbox_id))).await
}

/// Writes one sentence on the emails exchanged with a person; `null` when a newer request or
/// `person_summary_stop` replaced this one.
#[tauri::command]
pub async fn person_summary(
    state: State<'_, AppState>,
    chat: State<'_, Arc<crate::chat::Chat>>,
    mailbox_id: String,
    address: String,
    messages: u64,
    model: String,
    french: bool,
) -> Result<Option<crate::chat::person::PersonSummary>> {
    let state = state.inner().clone();
    let chat = Arc::clone(&chat);
    blocking(move || {
        let request = crate::chat::person::PersonRequest {
            mailbox: &mailbox_id,
            address: &address,
            messages,
            model: &model,
            french,
        };
        chat.person_summary(&state, &request)
    })
    .await
}

/// Goes one step further in the full summary of a person (see `Chat::person_full_summary`): called
/// until `full.done` is `full.total`; `null` when a newer request or `person_summary_stop`
/// replaced this one.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn person_full_summary(
    state: State<'_, AppState>,
    chat: State<'_, Arc<crate::chat::Chat>>,
    mailbox_id: String,
    address: String,
    messages: u64,
    model: String,
    french: bool,
    again: bool,
) -> Result<Option<crate::chat::person::PersonSummary>> {
    let state = state.inner().clone();
    let chat = Arc::clone(&chat);
    blocking(move || {
        let request = crate::chat::person::PersonRequest {
            mailbox: &mailbox_id,
            address: &address,
            messages,
            model: &model,
            french,
        };
        chat.person_full_summary(&state, &request, again)
    })
    .await
}

/// The email that a source of a full summary designates; `null` when it is not in the mailbox any
/// more.
#[tauri::command]
pub async fn person_source(
    state: State<'_, AppState>,
    mailbox_id: String,
    key: String,
) -> Result<Option<u64>> {
    let state = state.inner().clone();
    blocking(move || state.message_for_key(&mailbox_id, &key)).await
}

/// Stops the summary being written (idempotent).
#[tauri::command]
pub async fn person_summary_stop(chat: State<'_, Arc<crate::chat::Chat>>) -> Result<()> {
    chat.stop_person_summary();
    Ok(())
}

/// The notes of the user, the last one kept first.
#[tauri::command]
pub async fn get_notebook(state: State<'_, AppState>) -> Result<Vec<crate::notebook::Note>> {
    let state = state.inner().clone();
    blocking(move || state.notebook()).await
}

/// Keeps a passage or a text of the model with its sources; the note already there when the same
/// one was kept before.
#[tauri::command]
pub async fn add_note(
    state: State<'_, AppState>,
    note: crate::notebook::NewNote,
) -> Result<crate::notebook::Note> {
    let state = state.inner().clone();
    blocking(move || state.add_note(note)).await
}

#[tauri::command]
pub async fn remove_note(state: State<'_, AppState>, id: String) -> Result<()> {
    let state = state.inner().clone();
    blocking(move || state.remove_note(&id)).await
}

/// Puts back a note just removed.
#[tauri::command]
pub async fn restore_note(state: State<'_, AppState>, note: crate::notebook::Note) -> Result<()> {
    let state = state.inner().clone();
    blocking(move || state.restore_note(note)).await
}

/// Where the email of a source is now; `null` when no open mailbox has it.
#[tauri::command]
pub async fn find_note_source(
    state: State<'_, AppState>,
    mailbox_id: String,
    key: String,
) -> Result<Option<crate::notebook::FoundSource>> {
    let state = state.inner().clone();
    blocking(move || Ok(state.find_note_source(&mailbox_id, &key))).await
}

/// Downloads a model, and Ollama first when it is missing (`chat-pull` events); `false` when cancelled.
#[tauri::command]
pub async fn chat_pull(
    app: AppHandle,
    chat: State<'_, Arc<crate::chat::Chat>>,
    model: String,
) -> Result<bool> {
    let chat = Arc::clone(&chat);
    blocking(move || {
        let mut last = std::time::Instant::now();
        let mut first = true;
        chat.pull(&model, |progress| {
            let now = std::time::Instant::now();
            // a few events per second are enough for a progress bar
            if first || progress.done == progress.total || (now - last).as_millis() >= 200 {
                first = false;
                last = now;
                emit_chat(&app, EVENT_CHAT_PULL, progress);
            }
        })
    })
    .await
}

#[tauri::command]
pub async fn chat_cancel_pull(chat: State<'_, Arc<crate::chat::Chat>>) -> Result<()> {
    chat.cancel_pull();
    Ok(())
}

/// Starts the Ollama of this computer, and waits until it answers.
#[tauri::command]
pub async fn chat_open_ollama(chat: State<'_, Arc<crate::chat::Chat>>) -> Result<()> {
    let chat = Arc::clone(&chat);
    blocking(move || chat.start_ollama()).await
}

// ------------------------------------------------------------------ dictation of a question

type DictationState<'a> = State<'a, Arc<crate::dictation::Dictation>>;

/// The dictation model: installed or not, and the size of its download.
#[tauri::command]
pub async fn dictation_status(
    dictation: DictationState<'_>,
) -> Result<crate::dictation::DictationStatus> {
    Ok(dictation.status())
}

/// Downloads the dictation model (`dictation-install` events); `false` when cancelled.
#[tauri::command]
pub async fn dictation_install(app: AppHandle, dictation: DictationState<'_>) -> Result<bool> {
    let dictation = Arc::clone(&dictation);
    blocking(move || {
        let mut last: Option<std::time::Instant> = None;
        dictation.install(|progress| {
            // a few events per second are enough for a progress bar
            if progress.done == progress.total
                || last.is_none_or(|at| at.elapsed().as_millis() >= 200)
            {
                last = Some(std::time::Instant::now());
                emit_chat(&app, EVENT_DICTATION_INSTALL, progress);
            }
        })
    })
    .await
}

#[tauri::command]
pub async fn dictation_cancel_install(dictation: DictationState<'_>) -> Result<()> {
    dictation.cancel_install();
    Ok(())
}

/// Opens the microphone (`dictation-level` events). On macOS, the first call waits for the answer
/// to the permission dialog.
#[tauri::command]
pub async fn dictation_start(app: AppHandle, dictation: DictationState<'_>) -> Result<()> {
    let dictation = Arc::clone(&dictation);
    blocking(move || dictation.start(move |level| emit_chat(&app, EVENT_DICTATION_LEVEL, level)))
        .await
}

/// Closes the microphone and gives the text of what was said, empty when nothing was heard.
#[tauri::command]
pub async fn dictation_stop(dictation: DictationState<'_>) -> Result<String> {
    let dictation = Arc::clone(&dictation);
    blocking(move || dictation.finish()).await
}

/// Closes the microphone and forgets what was said.
#[tauri::command]
pub async fn dictation_cancel(dictation: DictationState<'_>) -> Result<()> {
    let dictation = Arc::clone(&dictation);
    blocking(move || {
        dictation.cancel();
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> Result<Settings> {
    Ok(state.settings())
}

/// Persists the settings, rebuilds the native menu in the new language and returns the stored value.
/// The native dialogs follow the new language from the next one opened ([`crate::locale::current`]).
#[tauri::command]
pub async fn set_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: Settings,
) -> Result<Settings> {
    let state = state.inner().clone();
    let stored = blocking(move || state.set_settings(settings)).await?;
    // The settings are stored: a menu that cannot be rebuilt is not a failure of the command.
    if let Err(e) = crate::gui::menu::refresh(&app) {
        log::warn!("cannot rebuild the native menu: {e}");
    }
    Ok(stored)
}

// ---------------------------------------------------------------------------------------------
// Update check: contract in docs/contracts.md, "Update check (v0.12)". No event: the frontend
// calls `startup_update_check` once, about 5 seconds after it has loaded.

/// "Check now": reads `latest.json`, stores `updates.last_checked` (even on a failure) and
/// keeps a success for `get_update_status`. Error: `update_check_failed`.
#[tauri::command]
pub async fn check_for_update(state: State<'_, AppState>) -> Result<crate::update::UpdateCheck> {
    let state = state.inner().clone();
    blocking(move || {
        state.run_update_check(&crate::update::https_fetcher(), crate::model::now_secs())
    })
    .await
}

/// Startup check: `null` without any request when the check is off or the last one is younger
/// than 24 hours; otherwise like `check_for_update`, but a failure is logged and answers `null`.
#[tauri::command]
pub async fn startup_update_check(
    state: State<'_, AppState>,
) -> Result<Option<crate::update::UpdateCheck>> {
    let state = state.inner().clone();
    blocking(move || {
        Ok(state.startup_update_check(&crate::update::https_fetcher(), crate::model::now_secs()))
    })
    .await
}

/// The last successful result of either check command in this session, `null` before the
/// first one.
#[tauri::command]
pub async fn get_update_status(
    state: State<'_, AppState>,
) -> Result<Option<crate::update::UpdateCheck>> {
    let state = state.inner().clone();
    blocking(move || Ok(state.last_update_check())).await
}

/// Version of the running app (`CARGO_PKG_VERSION`).
#[tauri::command]
pub async fn get_app_version() -> Result<String> {
    blocking(|| Ok(crate::state::APP_VERSION.to_string())).await
}

// ---------------------------------------------------------------------------------------------
// MCP server configuration: contract in docs/contracts.md, "MCP server (v0.4)".

/// Generates a new token (keeps the other settings), persists and returns the settings.
#[tauri::command]
pub async fn regenerate_mcp_token(state: State<'_, AppState>) -> Result<Settings> {
    let state = state.inner().clone();
    blocking(move || state.regenerate_mcp_token()).await
}

/// Ready-to-copy client configurations for this installation (canonical executable path, token
/// in the `MBOX_VIEWER_MCP_TOKEN` environment variable). Error if no token exists yet (MCP never
/// enabled).
#[tauri::command]
pub async fn mcp_config_snippets(state: State<'_, AppState>) -> Result<McpConfigSnippets> {
    let token = state
        .settings()
        .mcp
        .token
        .filter(|t| crate::settings::is_valid_mcp_token(t))
        .ok_or_else(|| AppError::Other("the MCP server has no token: enable it first".into()))?;
    blocking(move || {
        let exe = crate::mcp::snippets::client_executable()?;
        Ok(crate::mcp::snippets::build(
            &exe,
            &token,
            crate::mcp::snippets::Platform::current(),
            cfg!(debug_assertions),
        ))
    })
    .await
}

/// Reveals the MCP audit log (`<logs dir>/mcp-audit.jsonl`, created empty if missing) in Finder
/// / Explorer. The path is fixed on the Rust side: the webview passes none and needs no opener
/// permission; the file is never opened with its default application.
#[tauri::command]
pub async fn reveal_mcp_audit_log(app: AppHandle) -> Result<()> {
    blocking(move || {
        let path = crate::mcp::paths::default_audit_file()
            .ok_or_else(|| AppError::Other("logs directory not found".into()))?;
        crate::mcp::audit::touch(&path)?;
        app.opener()
            .reveal_item_in_dir(&path)
            .map_err(|e| AppError::Other(format!("cannot reveal {}: {e}", path.display())))
    })
    .await
}

/// Writes the Claude Desktop extension bundle (.mcpb) through a native "Save as" dialog opened
/// here (Downloads directory, "Ibidem.mcpb"), never a path provided by the webview.
/// Returns the written path, or `None` when the user cancels. Requires `Settings.mcp.enabled`
/// (`mcp_disabled` otherwise); refused with `bundle_temporary_location` when the app runs
/// translocated or from a mounted volume (disk image or external disk). The bundle never holds
/// the token, and it is not an MCP
/// call: nothing is audited.
#[tauri::command]
pub async fn export_mcp_bundle(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<Option<String>> {
    use crate::mcp::bundle;
    use crate::messages::ErrorCode;

    if !state.settings().mcp.enabled {
        return Err(AppError::coded(ErrorCode::McpDisabled, []));
    }
    blocking(move || {
        let exe = crate::mcp::snippets::client_executable()?;
        if let Some(refused) =
            bundle::location_error(&exe, crate::mcp::snippets::Platform::current())
        {
            return Err(refused);
        }
        let Some(dest) = ask_bundle_path(&app, &window) else {
            return Ok(None);
        };
        let report = bundle::write_bundle_replacing(
            &dest,
            &exe,
            env!("CARGO_PKG_VERSION"),
            bundle::BundlePlatform::current(),
        )?;
        log::info!(
            "Claude Desktop extension written ({} bytes, manifest {})",
            report.size,
            report.manifest_version
        );
        Ok(Some(report.path.to_string_lossy().into_owned()))
    })
    .await
}

/// Native "Save as" dialog for the extension bundle, modal for `parent` (blocking call: outside
/// the main thread only). The dialog itself confirms the replacement of an existing file.
fn ask_bundle_path<R: Runtime>(app: &AppHandle<R>, parent: &WebviewWindow<R>) -> Option<PathBuf> {
    use crate::mcp::bundle::{DEFAULT_FILE_NAME, FILE_EXTENSION};

    let (title, filter) = match crate::locale::current(app) {
        Lang::Fr => (
            "Exporter l'extension Claude Desktop",
            "Extension Claude Desktop",
        ),
        Lang::En => (
            "Export the Claude Desktop extension",
            "Claude Desktop extension",
        ),
    };
    let mut dialog = app
        .dialog()
        .file()
        .set_parent(parent)
        .set_title(title)
        .set_file_name(DEFAULT_FILE_NAME)
        .add_filter(filter, &[FILE_EXTENSION])
        .set_can_create_directories(true);
    match app.path().download_dir() {
        Ok(dir) => dialog = dialog.set_directory(dir),
        Err(e) => log::debug!("Downloads directory not found: {e}"),
    }
    let picked = dialog.blocking_save_file()?;
    match picked.into_path() {
        Ok(path) => Some(path),
        Err(e) => {
            log::warn!("unusable save path: {e}");
            None
        }
    }
}
