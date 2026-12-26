// Single access point to the backend. Components import ONLY this module.
// Outside Tauri (browser, Playwright), the mock implementation is used.

import type {
  AnnotationsView,
  ArchiveListing,
  ChatAnswer,
  ChatProgress,
  ChatPull,
  NewNote,
  Note,
  PersonSummary,
  PersonSummaryRequest,
  ChatQuestion,
  ChatStatus,
  DictationLevel,
  DictationProgress,
  DictationStatus,
  ExportFormat,
  ExportResult,
  ExportSelection,
  FolderInfo,
  McpConfigSnippets,
  EmbeddingProgress,
  ModelPrompt,
  ModelStatus,
  SearchMode,
  Settings,
  IndexingProgress,
  MailboxInfo,
  MessageDetail,
  MessageSummary,
  PeopleFilter,
  PeopleProgress,
  PeopleResponse,
  SearchResponse,
  SortOrder,
  Statistics,
  StatisticsGroupBy,
  QueryCount,
  Suggestion,
  UpdateCheck,
} from "./types";

export type Unsubscribe = () => void;

export interface Api {
  /**
   * Opens an mbox file, a single `.eml` / `.emlx` message, a folder of them, a Maildir folder, a
   * `.mbox.gz` file or one mbox entry of a zip archive (the backend decides from the path; anything
   * else is refused with code `unsupported_file`). `entry` (v0.8) is the entry name inside a zip
   * archive, as listed by `listArchive`: required when the archive holds several entries, ignored
   * for any other source.
   */
  openMailbox(path: string, entry?: string): Promise<MailboxInfo>;
  /** Imports several `.eml` / `.emlx` files opened at once into ONE mailbox (`open_messages`). */
  openMessages(paths: string[]): Promise<MailboxInfo>;
  /** The `.mbox` and `.mbox.gz` entries of a zip archive, anywhere inside (`list_archive`, v0.8). */
  listArchive(path: string): Promise<ArchiveListing>;
  /**
   * Opens every mbox entry of several zip archives at once (`open_archives`, v0.8): the parts of a
   * split Takeout export (same base name, `-001`, `-002` suffixes) are joined into one mailbox named
   * after the base. Returns the mailboxes opened, in order.
   */
  openArchives(paths: string[]): Promise<MailboxInfo[]>;
  /**
   * Opens one mailbox named `name` with every message of several mailboxes that come from zip
   * archives, without duplicates (`join_archives`). They stay open: remove them once it is ready.
   */
  joinArchives(mailboxIds: string[], name: string): Promise<MailboxInfo>;
  listMailboxes(): Promise<MailboxInfo[]>;
  removeMailbox(mailboxId: string): Promise<void>;
  reindexMailbox(mailboxId: string): Promise<MailboxInfo>;
  cancelIndexing(mailboxId: string): Promise<void>;
  search(
    mailboxId: string,
    query: string,
    offset: number,
    limit: number,
    sort?: SortOrder,
    /** `keyword` when omitted; `semantic` / `hybrid` need the local model. */
    mode?: SearchMode,
  ): Promise<SearchResponse>;
  getMessage(mailboxId: string, id: number): Promise<MessageDetail>;
  getRawMessage(mailboxId: string, id: number): Promise<string>;
  /** Opens the native "Save As" dialog on the Rust side and writes the attachment; null if cancelled. */
  saveAttachment(mailboxId: string, id: number, attachmentIndex: number): Promise<string | null>;
  openAttachment(mailboxId: string, id: number, attachmentIndex: number): Promise<void>;
  suggestSenders(mailboxId: string, prefix: string): Promise<Suggestion[]>;
  /**
   * Message counts of the results of `query` grouped by sender, domain, month, label or weekday
   * (`get_statistics`, v0.6); `limit` 1..100.
   */
  getStatistics(mailboxId: string, query: string, groupBy: StatisticsGroupBy, limit: number): Promise<Statistics>;
  /** Messages most similar to `id`, best first, the message itself excluded (`search_similar`, v0.6); `limit` 1..50. */
  searchSimilar(mailboxId: string, id: number, limit: number): Promise<MessageSummary[]>;
  /**
   * People directory of a mailbox (`get_people`, v0.13), filtered, sorted and paged by the
   * backend; `limit` clamped to 1..5000. The first call on a mailbox computes it, with
   * `people-progress` events.
   */
  getPeople(mailboxId: string, filter: PeopleFilter): Promise<PeopleResponse>;

  /** Native dialog to pick mail files (.mbox, .mbx, .eml, .emlx, .zip, .gz); [] if cancelled. */
  pickMailFiles(): Promise<string[]>;
  /** Native folder picker for a folder of .eml / .emlx files or a Maildir folder; null if cancelled. */
  pickFolder(): Promise<string | null>;
  /** Opens an http(s)/mailto URL in the default browser or mail client. */
  openExternal(url: string): Promise<void>;
  /** Theme of the title bar and the native menus; null follows the system. */
  setWindowTheme(theme: "light" | "dark" | null): Promise<void>;

  onIndexingProgress(cb: (p: IndexingProgress) => void): Promise<Unsubscribe>;
  onMailboxUpdated(cb: (m: MailboxInfo) => void): Promise<Unsubscribe>;
  /** Progress of the computation of a people directory (`people-progress`). */
  onPeopleProgress(cb: (p: PeopleProgress) => void): Promise<Unsubscribe>;
  onOpenFiles(cb: (paths: string[]) => void): Promise<Unsubscribe>;
  /** Paths of files dropped onto the window (native drag-and-drop). */
  onDropFiles(cb: (paths: string[]) => void): Promise<Unsubscribe>;
  /** Files dragged over the window: true on enter, false on leave or drop. */
  onDragHover(cb: (active: boolean) => void): Promise<Unsubscribe>;
  /** A mailto: link was clicked in the HTML body (macOS path through the backend): copy the address. */
  onMailtoRequested(cb: (address: string) => void): Promise<Unsubscribe>;


  /** Persisted user settings (interface language). */
  getSettings(): Promise<Settings>;
  /** Stores the settings; the backend rebuilds its native menu in the new language. */
  setSettings(settings: Settings): Promise<Settings>;
  /** The native menu asked to open the settings panel. */
  onOpenSettings(cb: () => void): Promise<Unsubscribe>;
  /** Generates a new MCP token (keeps the other settings) and returns the stored settings. */
  regenerateMcpToken(): Promise<Settings>;
  /** Ready-to-copy MCP client configurations for this installation. */
  mcpConfigSnippets(): Promise<McpConfigSnippets>;
  /** Native directory picker (export directory for attachments); null if cancelled. */
  pickDirectory(): Promise<string | null>;
  /** Writes the Claude Desktop extension (.mcpb) through a native "Save as" dialog; null if cancelled. */
  exportMcpBundle(): Promise<string | null>;
  /** Reveals `<logs dir>/mcp-audit.jsonl` in Finder / Explorer (created empty if missing), from the Rust side. */
  revealMcpAuditLog(): Promise<void>;
  /** Copies text to the system clipboard. */
  copyText(text: string): Promise<void>;

  // --- Update check (contracts: "Update check (v0.12)"); no event ---
  /** "Check now": reads latest.json; rejects with code `update_check_failed`. Writes `updates.last_checked`. */
  checkForUpdate(): Promise<UpdateCheck>;
  /**
   * Called once, about 5 s after the frontend loaded: null without any request when `updates.check`
   * is off or the last check is younger than 24 hours; null on a failure (never an error).
   */
  startupUpdateCheck(): Promise<UpdateCheck | null>;
  /** The last successful result of either check in this session, null before the first one. */
  getUpdateStatus(): Promise<UpdateCheck | null>;
  /** Version of the running app ("0.0.0-mock" in the mock). */
  getAppVersion(): Promise<string>;

  // --- Local model for meaning search (contracts: "Local model (v0.9)") ---
  /** Current status of the optional local model (no network access). */
  getModelStatus(): Promise<ModelStatus>;
  /**
   * Starts the one-time download of the model in the background (a network access made only
   * after the user asked for it); progress comes through `onModelStatus`. `fallback`:
   * the user confirmed the larger download of the original model.
   */
  installModel(fallback?: boolean): Promise<ModelStatus>;
  /** Stops a running download (idempotent); the partial files are kept for a later resume. */
  cancelModelInstall(): Promise<ModelStatus>;
  /** "Download again": deletes the installed model files (an unreadable model), then installs. */
  reinstallModel(): Promise<ModelStatus>;
  /** Deletes the model and the prepared data of every mailbox. */
  uninstallModel(): Promise<ModelStatus>;
  /**
   * Stores whether the installation is proposed at startup, and until when "Not now" postpones
   * it (`snoozedUntil`, Unix seconds; omitted or null clears it).
   */
  setModelPrompt(prompt: ModelPrompt, snoozedUntil?: number | null): Promise<ModelStatus>;
  onModelStatus(cb: (s: ModelStatus) => void): Promise<Unsubscribe>;
  /** Progress of the preparation of a mailbox for meaning search (`embedding-progress`). */
  onEmbeddingProgress(cb: (p: EmbeddingProgress) => void): Promise<Unsubscribe>;

  // --- Annotations (virtual folders, tags); every mutation returns the updated view ---
  getAnnotations(mailboxId: string): Promise<AnnotationsView>;
  createTag(mailboxId: string, name: string, color: number): Promise<AnnotationsView>;
  updateTag(mailboxId: string, tagId: string, patch: { name?: string; color?: number }): Promise<AnnotationsView>;
  deleteTag(mailboxId: string, tagId: string): Promise<AnnotationsView>;
  createFolder(mailboxId: string, name: string, query?: string | null): Promise<AnnotationsView>;
  renameFolder(mailboxId: string, folderId: string, name: string): Promise<AnnotationsView>;
  deleteFolder(mailboxId: string, folderId: string): Promise<AnnotationsView>;
  setMessageTags(mailboxId: string, ids: number[], add: string[], remove: string[]): Promise<AnnotationsView>;
  addToFolder(mailboxId: string, folderId: string, ids: number[]): Promise<AnnotationsView>;
  removeFromFolder(mailboxId: string, folderId: string, ids: number[]): Promise<AnnotationsView>;
  /** Adds ALL the results of `query` to the folder (cap 500,000, AppError beyond). */
  addSearchToFolder(mailboxId: string, folderId: string, query: string): Promise<AnnotationsView>;

  // --- Dynamic folders and export (v0.7) ---
  /** Creates a dynamic folder (saved search): validates the query, then refreshes it once. */
  createDynamicFolder(mailboxId: string, name: string, query: string): Promise<FolderInfo>;
  /** Replaces the query of a dynamic folder, then refreshes it. */
  setFolderQuery(mailboxId: string, folderId: string, query: string): Promise<FolderInfo>;
  /** Runs the query of a dynamic folder again, stale or not (manual refresh); a failure comes back in `refresh_error`. */
  refreshDynamicFolder(mailboxId: string, folderId: string): Promise<FolderInfo>;
  /** Refreshes the stale dynamic folders (dependencies first) and returns every folder. */
  syncDynamicFolders(mailboxId: string): Promise<FolderInfo[]>;
  /** Number of messages matching `query` (live count of the query dialog). */
  previewQueryCount(mailboxId: string, query: string): Promise<QueryCount>;
  /** Writes the selected messages as an .mbox file or a zip of .eml files at `path` (picked through `pickExportPath`). */
  exportMessagesToFile(mailboxId: string, selection: ExportSelection, format: ExportFormat, path: string): Promise<ExportResult>;
  /**
   * Native "Save as" dialog for an export, opened on the Rust side (`pick_export_path`): proposes
   * `defaultName` with the extension of `format`; null if cancelled. Only a path it returned is
   * accepted by `exportMessagesToFile`, once.
   */
  pickExportPath(defaultName: string, format: ExportFormat): Promise<string | null>;
  /** Shows in Finder / Explorer a file written by `exportMessagesToFile` during this session. */
  revealExportedFile(path: string): Promise<void>;

  // --- Chat with a local model (Ollama) ---
  /** Ollama, its models, and the model that suits this computer. */
  chatStatus(): Promise<ChatStatus>;
  /** Asks a question; the answer also comes piece by piece through `onChatProgress`. */
  chatAsk(question: ChatQuestion): Promise<ChatAnswer>;
  /** Stops the answer in progress; `chatAsk` then resolves with what was written. */
  chatStop(session: string): Promise<void>;
  /** Forgets a conversation. */
  chatReset(session: string): Promise<void>;
  /** Downloads a model, and Ollama first when it is missing; false when cancelled. */
  chatPull(model: string): Promise<boolean>;
  chatCancelPull(): Promise<void>;
  /** Starts the Ollama of this computer; resolves once it answers. */
  chatOpenOllama(): Promise<void>;
  /** The sentences already written about the people of a mailbox, by address (lowercase). */
  personSummaries(mailboxId: string): Promise<Record<string, PersonSummary>>;
  /**
   * Writes the sentence of a person and keeps it in place of the one before; null when it was
   * stopped or replaced by a newer request.
   */
  personSummary(request: PersonSummaryRequest): Promise<PersonSummary | null>;
  /**
   * One step of the full summary of a person who has a sentence: the first one counts the parts,
   * each next one writes a part, until `full.done` is `full.total`. `again` starts from the first
   * part. Null when it was stopped or replaced by a newer request.
   */
  personFullSummary(request: PersonSummaryRequest & { again: boolean }): Promise<PersonSummary | null>;
  /** Id of the email that the key of a source designates; null when it is not in the mailbox any more. */
  personSource(mailboxId: string, key: string): Promise<number | null>;
  /** Stops the sentence or the part being written. */
  personSummaryStop(): Promise<void>;
  // --- Notebook ---
  /** Every note, the last one kept first. */
  getNotebook(): Promise<Note[]>;
  /** Keeps a text with its sources; the note already there when the same one was kept before. */
  addNote(note: NewNote): Promise<Note>;
  removeNote(id: string): Promise<void>;
  /** Puts back a note just removed. */
  restoreNote(note: Note): Promise<void>;
  /** Where the email of a source is now; null when no open mailbox has it. */
  findNoteSource(mailboxId: string, key: string): Promise<{ mailbox_id: string; id: number } | null>;
  onChatProgress(cb: (p: ChatProgress) => void): Promise<Unsubscribe>;
  onChatPull(cb: (p: ChatPull) => void): Promise<Unsubscribe>;

  // --- Dictation of a question (microphone and speech model of this computer) ---
  dictationStatus(): Promise<DictationStatus>;
  /** Downloads the speech model, once; false when cancelled. */
  dictationInstall(): Promise<boolean>;
  dictationCancelInstall(): Promise<void>;
  /** Resolves once the microphone is open (the system may first ask for the permission). */
  dictationStart(): Promise<void>;
  /** Closes the microphone; the text of what was said, empty when nothing was heard. */
  dictationStop(): Promise<string>;
  dictationCancel(): Promise<void>;
  onDictationInstall(cb: (p: DictationProgress) => void): Promise<Unsubscribe>;
  onDictationLevel(cb: (p: DictationLevel) => void): Promise<Unsubscribe>;
}

export function isTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

let impl: Api | null = null;

export async function getApi(): Promise<Api> {
  if (impl) return impl;
  if (isTauri()) {
    impl = (await import("./tauri")).tauriApi;
  } else {
    impl = (await import("./mock")).mockApi;
  }
  return impl;
}

export * from "./types";
