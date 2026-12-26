// Real implementation: Tauri commands (`invoke`) + events + native dialogs.
// Command and parameter names (snake_case → automatic camelCase on the Tauri side)
// must match src-tauri/src/commands/mod.rs.

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open } from "@tauri-apps/plugin-dialog";
import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { openUrl } from "@tauri-apps/plugin-opener";

import { mailFileFilters } from "../lib/sources";
import type { Api } from "./index";
import {
  EVENTS,
  type AnnotationsView,
  type ArchiveListing,
  type ChatAnswer,
  type ChatProgress,
  type ChatPull,
  type Note,
  type PersonSummary,
  type ChatStatus,
  type DictationLevel,
  type DictationProgress,
  type DictationStatus,
  type ExportResult,
  type FolderInfo,
  type McpConfigSnippets,
  type EmbeddingProgress,
  type ModelStatus,
  type SearchMode,
  type Settings,
  type IndexingProgress,
  type MailboxInfo,
  type MessageDetail,
  type MessageSummary,
  type PeopleProgress,
  type PeopleResponse,
  type SearchResponse,
  type SortOrder,
  type QueryCount,
  type Statistics,
  type Suggestion,
  type UpdateCheck,
} from "./types";

export const tauriApi: Api = {
  openMailbox: (path, entry) => invoke<MailboxInfo>("open_mailbox", { path, entry: entry ?? null }),
  openMessages: (paths) => invoke<MailboxInfo>("open_messages", { paths }),
  listArchive: (path) => invoke<ArchiveListing>("list_archive", { path }),
  openArchives: (paths) => invoke<MailboxInfo[]>("open_archives", { paths }),
  joinArchives: (mailboxIds, name) => invoke<MailboxInfo>("join_archives", { mailboxIds, name }),
  listMailboxes: () => invoke<MailboxInfo[]>("list_mailboxes"),
  removeMailbox: (mailboxId) => invoke<void>("remove_mailbox", { mailboxId }),
  reindexMailbox: (mailboxId) => invoke<MailboxInfo>("reindex_mailbox", { mailboxId }),
  cancelIndexing: (mailboxId) => invoke<void>("cancel_indexing", { mailboxId }),
  search: (mailboxId, query, offset, limit, sort?: SortOrder, mode?: SearchMode) =>
    invoke<SearchResponse>("search", { mailboxId, query, offset, limit, sort: sort ?? null, mode: mode ?? null }),
  getMessage: (mailboxId, id) => invoke<MessageDetail>("get_message", { mailboxId, id }),
  getRawMessage: (mailboxId, id) => invoke<string>("get_raw_message", { mailboxId, id }),
  saveAttachment: (mailboxId, id, attachmentIndex) =>
    invoke<string | null>("save_attachment", { mailboxId, id, attachmentIndex }),
  openAttachment: (mailboxId, id, attachmentIndex) =>
    invoke<void>("open_attachment", { mailboxId, id, attachmentIndex }),
  suggestSenders: (mailboxId, prefix) => invoke<Suggestion[]>("suggest_senders", { mailboxId, prefix }),
  getStatistics: (mailboxId, query, groupBy, limit) =>
    invoke<Statistics>("get_statistics", { mailboxId, query, groupBy, limit }),
  searchSimilar: (mailboxId, id, limit) => invoke<MessageSummary[]>("search_similar", { mailboxId, id, limit }),
  getPeople: (mailboxId, filter) => invoke<PeopleResponse>("get_people", { mailboxId, filter }),

  async pickMailFiles() {
    const result = await open({ multiple: true, directory: false, filters: mailFileFilters() });
    if (!result) return [];
    return Array.isArray(result) ? result : [result];
  },
  async pickFolder() {
    const result = await open({ directory: true, multiple: false });
    return typeof result === "string" ? result : null;
  },
  openExternal: (url) => openUrl(url),
  setWindowTheme: (theme) => getCurrentWindow().setTheme(theme),

  onIndexingProgress: (cb) => listen<IndexingProgress>(EVENTS.indexingProgress, (e) => cb(e.payload)),
  onMailboxUpdated: (cb) => listen<MailboxInfo>(EVENTS.mailboxUpdated, (e) => cb(e.payload)),
  onPeopleProgress: (cb) => listen<PeopleProgress>(EVENTS.peopleProgress, (e) => cb(e.payload)),
  onOpenFiles: (cb) => listen<string[]>(EVENTS.openFiles, (e) => cb(e.payload)),
  onDropFiles: (cb) =>
    getCurrentWebview().onDragDropEvent((event) => {
      if (event.payload.type === "drop") cb(event.payload.paths);
    }),
  // Tauri's native drag-and-drop intercepts files: the page does not receive the HTML5
  // dragenter/dragleave events, only this event allows visual feedback.
  onDragHover: (cb) =>
    getCurrentWebview().onDragDropEvent((event) => {
      const type = event.payload.type;
      if (type === "enter" || type === "over") cb(true);
      else cb(false);
    }),
  onMailtoRequested: (cb) =>
    listen<{ address: string }>(EVENTS.mailtoRequested, (e) => cb(e.payload.address)),

  copyText: (text) => writeText(text),

  getModelStatus: () => invoke<ModelStatus>("get_model_status"),
  installModel: (fallback) => invoke<ModelStatus>("install_model", { fallback: fallback ?? false }),
  cancelModelInstall: () => invoke<ModelStatus>("cancel_model_install"),
  reinstallModel: () => invoke<ModelStatus>("reinstall_model"),
  uninstallModel: () => invoke<ModelStatus>("uninstall_model"),
  setModelPrompt: (prompt, snoozedUntil) => invoke<ModelStatus>("set_model_prompt", { prompt, snoozedUntil: snoozedUntil ?? null }),
  onModelStatus: (cb) => listen<ModelStatus>(EVENTS.modelStatus, (e) => cb(e.payload)),
  onEmbeddingProgress: (cb) => listen<EmbeddingProgress>(EVENTS.embeddingProgress, (e) => cb(e.payload)),

  getAnnotations: (mailboxId) => invoke<AnnotationsView>("get_annotations", { mailboxId }),
  createTag: (mailboxId, name, color) => invoke<AnnotationsView>("create_tag", { mailboxId, name, color }),
  updateTag: (mailboxId, tagId, patch) =>
    invoke<AnnotationsView>("update_tag", { mailboxId, tagId, name: patch.name ?? null, color: patch.color ?? null }),
  deleteTag: (mailboxId, tagId) => invoke<AnnotationsView>("delete_tag", { mailboxId, tagId }),
  createFolder: (mailboxId, name, query) =>
    invoke<AnnotationsView>("create_folder", { mailboxId, name, query: query ?? null }),
  renameFolder: (mailboxId, folderId, name) => invoke<AnnotationsView>("rename_folder", { mailboxId, folderId, name }),
  deleteFolder: (mailboxId, folderId) => invoke<AnnotationsView>("delete_folder", { mailboxId, folderId }),
  setMessageTags: (mailboxId, ids, add, remove) =>
    invoke<AnnotationsView>("set_message_tags", { mailboxId, ids, add, remove }),
  addToFolder: (mailboxId, folderId, ids) => invoke<AnnotationsView>("add_to_folder", { mailboxId, folderId, ids }),
  removeFromFolder: (mailboxId, folderId, ids) =>
    invoke<AnnotationsView>("remove_from_folder", { mailboxId, folderId, ids }),
  addSearchToFolder: (mailboxId, folderId, query) =>
    invoke<AnnotationsView>("add_search_to_folder", { mailboxId, folderId, query }),
  getSettings: () => invoke<Settings>("get_settings"),
  setSettings: (settings) => invoke<Settings>("set_settings", { settings }),
  onOpenSettings: (cb) => listen<void>(EVENTS.openSettings, () => cb()),
  regenerateMcpToken: () => invoke<Settings>("regenerate_mcp_token"),
  mcpConfigSnippets: () => invoke<McpConfigSnippets>("mcp_config_snippets"),
  async pickDirectory() {
    const result = await open({ directory: true, multiple: false });
    return typeof result === "string" ? result : null;
  },
  revealMcpAuditLog: () => invoke<void>("reveal_mcp_audit_log"),
  exportMcpBundle: () => invoke<string | null>("export_mcp_bundle"),

  checkForUpdate: () => invoke<UpdateCheck>("check_for_update"),
  startupUpdateCheck: () => invoke<UpdateCheck | null>("startup_update_check"),
  getUpdateStatus: () => invoke<UpdateCheck | null>("get_update_status"),
  getAppVersion: () => invoke<string>("get_app_version"),

  createDynamicFolder: (mailboxId, name, query) => invoke<FolderInfo>("create_dynamic_folder", { mailboxId, name, query }),
  setFolderQuery: (mailboxId, folderId, query) => invoke<FolderInfo>("set_folder_query", { mailboxId, folderId, query }),
  refreshDynamicFolder: (mailboxId, folderId) => invoke<FolderInfo>("refresh_dynamic_folder", { mailboxId, folderId }),
  syncDynamicFolders: (mailboxId) => invoke<FolderInfo[]>("sync_dynamic_folders", { mailboxId }),
  previewQueryCount: (mailboxId, query) => invoke<QueryCount>("preview_query_count", { mailboxId, query }),
  exportMessagesToFile: (mailboxId, selection, format, path) =>
    invoke<ExportResult>("export_messages_to_file", { mailboxId, selection, format, path }),
  // dialog and reveal run on the Rust side (no `dialog:allow-save` nor opener reveal permission)
  pickExportPath: (defaultName, format) => invoke<string | null>("pick_export_path", { defaultName, format }),
  revealExportedFile: (path) => invoke<void>("reveal_exported_file", { path }),

  chatStatus: () => invoke<ChatStatus>("chat_status"),
  chatAsk: (q) => invoke<ChatAnswer>("chat_ask", { ...q }),
  chatStop: (session) => invoke<void>("chat_stop", { session }),
  chatReset: (session) => invoke<void>("chat_reset", { session }),
  chatPull: (model) => invoke<boolean>("chat_pull", { model }),
  chatCancelPull: () => invoke<void>("chat_cancel_pull"),
  chatOpenOllama: () => invoke<void>("chat_open_ollama"),
  personSummaries: (mailboxId) => invoke<Record<string, PersonSummary>>("person_summaries", { mailboxId }),
  personSummary: (r) => invoke<PersonSummary | null>("person_summary", { ...r }),
  personFullSummary: (r) => invoke<PersonSummary | null>("person_full_summary", { ...r }),
  personSource: (mailboxId, key) => invoke<number | null>("person_source", { mailboxId, key }),
  personSummaryStop: () => invoke<void>("person_summary_stop"),
  onChatProgress: (cb) => listen<ChatProgress>(EVENTS.chatProgress, (e) => cb(e.payload)),
  onChatPull: (cb) => listen<ChatPull>(EVENTS.chatPull, (e) => cb(e.payload)),

  getNotebook: () => invoke<Note[]>("get_notebook"),
  addNote: (note) => invoke<Note>("add_note", { note }),
  removeNote: (id) => invoke<void>("remove_note", { id }),
  restoreNote: (note) => invoke<void>("restore_note", { note }),
  findNoteSource: (mailboxId, key) => invoke<{ mailbox_id: string; id: number } | null>("find_note_source", { mailboxId, key }),

  dictationStatus: () => invoke<DictationStatus>("dictation_status"),
  dictationInstall: () => invoke<boolean>("dictation_install"),
  dictationCancelInstall: () => invoke<void>("dictation_cancel_install"),
  dictationStart: () => invoke<void>("dictation_start"),
  dictationStop: () => invoke<string>("dictation_stop"),
  dictationCancel: () => invoke<void>("dictation_cancel"),
  onDictationInstall: (cb) => listen<DictationProgress>(EVENTS.dictationInstall, (e) => cb(e.payload)),
  onDictationLevel: (cb) => listen<DictationLevel>(EVENTS.dictationLevel, (e) => cb(e.payload)),
};
