// TypeScript mirror of the Rust DTOs (serde, snake_case). Source of truth: src-tauri/src/*.rs.
// Do not rename a field here without changing the corresponding Rust code (and vice versa).

/** Structured error. `code`/`params` are set for user-facing errors (see docs/messages.md); the UI
 *  translates known codes through i18n and falls back to `message` (English). */
export interface AppError {
  /** Stable identifier for translation, or null for errors without a dedicated code. */
  code: string | null;
  /** Named parameters of the message (all values are strings). */
  params: Record<string, string>;
  kind:
    | "io"
    | "mailbox_not_found"
    | "message_not_found"
    | "attachment_not_found"
    | "invalid_query"
    | "index"
    | "parse"
    | "cancelled"
    | "other";
  message: string;
}

export interface Address {
  name: string | null;
  address: string | null;
}

export interface Attachment {
  index: number;
  filename: string | null;
  mime_type: string;
  size: number;
  content_id: string | null;
  is_inline: boolean;
}

export interface Header {
  name: string;
  value: string;
}

export type SortOrder = "date_desc" | "date_asc" | "relevance";

/**
 * Mode of the `search` command (contracts: "Local model (v0.9)"): `keyword` is the
 * default (v0.8 behaviour), `semantic` ranks by meaning only, `hybrid` fuses both lists (the
 * Meaning toggle of the search bar). `semantic` and `hybrid` fail with `model_not_installed`
 * when the local model is not installed.
 */
export type SearchMode = "keyword" | "semantic" | "hybrid";

export interface MessageSummary {
  id: number;
  message_id: string | null;
  thread_id: string;
  /** Unix seconds UTC, null if unknown. */
  date: number | null;
  from: Address[];
  to: Address[];
  cc: Address[];
  subject: string;
  preview: string;
  /** HTML-escaped, matches wrapped in <b>…</b>. */
  snippet: string | null;
  has_attachment: boolean;
  attachment_count: number;
  attachment_names: string[];
  labels: string[];
  size: number;
  /** Applied tags (annotations layer). */
  tag_ids: string[];
  /** Virtual folders containing the message. */
  folder_ids: string[];
  /**
   * Search results only (v0.6): true when the message matches the query only through the text of
   * its attachments. Missing (get_message, older backend) = false.
   */
  attachment_match?: boolean;
  /**
   * Search results only (v0.6): fields in which a positive text term of the query matched, in
   * `MatchField` order, without duplicates (Rust `index::MessageSummary::matched_in`). Empty or
   * missing outside search results and for a query without positive text terms.
   */
  matched_in?: MatchField[];
  /**
   * Search results in `semantic` or `hybrid` mode only (local model): true when the message is in the
   * results only through its meaning (its vector), not through the keyword search. Its `snippet`
   * is then null. Missing = false.
   */
  semantic_match?: boolean;
}

/**
 * Field of `MessageSummary.matched_in`, named after the query operators: `filename` is the
 * attachment names, `attachment` the text extracted from the attachments.
 */
export type MatchField = "subject" | "from" | "to" | "cc" | "bcc" | "body" | "filename" | "label" | "attachment";

/** A query warning: stable `code` + `params` for translation, `message` in English as a fallback. */
export interface Warning {
  code: string;
  params: Record<string, string>;
  message: string;
}

export interface SearchResponse {
  total: number;
  items: MessageSummary[];
  highlight_terms: string[];
  warnings: Warning[];
  took_ms: number;
}

export interface LabelCount {
  label: string;
  count: number;
}

// --- People directory (v0.13), contracts: "People directory (v0.13)" -----------------------------

export type PeopleSort = "messages" | "from" | "to" | "first" | "last" | "threads" | "attachments" | "name" | "address";
export type PeopleOrder = "asc" | "desc";

/** One distinct address seen in From, To or Cc of a mailbox (Rust `index::Person`). */
export interface Person {
  /** Lowercased address, the key. */
  address: string;
  /** Most frequent display name seen with the address; null if none. */
  name: string | null;
  /** Every distinct display name, most frequent first, at most 5. */
  names: string[];
  domain: string | null;
  /** Messages where the address is in From, To or Cc. */
  messages: number;
  /** Messages where the address is in From. */
  from_count: number;
  /** Messages where the address is in To or Cc and not in From. */
  to_count: number;
  /** Unix seconds UTC of the first and last dated message; null without a dated message. */
  first_date: number | null;
  last_date: number | null;
  threads: number;
  attachments: number;
}

/** Arguments of `get_people`; every field is optional (backend defaults). */
export interface PeopleFilter {
  query?: string;
  sort?: PeopleSort;
  /** Descending for counts and dates, ascending for name and address when omitted. */
  order?: PeopleOrder;
  offset?: number;
  /** 50 when omitted, clamped to 1..5000. */
  limit?: number;
}

export interface PeopleResponse {
  /** Entries after the filter, before the page cut. */
  total: number;
  offset: number;
  /** Applied (clamped) limit. */
  limit: number;
  people: Person[];
  indexed_at: number;
  computed_at: number;
}

/** `people-progress` event: documents scanned while the directory of a mailbox is computed. */
export interface PeopleProgress {
  mailbox_id: string;
  done: number;
  total: number;
}

/**
 * Grouping of `get_statistics` (v0.6). Bucket keys: `sender` the lowercase sender address,
 * `domain` its domain, `month` `YYYY-MM` (UTC), `label` the Gmail label, `weekday` `1` (Monday)
 * to `7` (Sunday), UTC.
 */
export type StatisticsGroupBy = "sender" | "domain" | "month" | "label" | "weekday";

export interface StatisticsBucket {
  key: string;
  count: number;
}

/** Answer of `get_statistics`: message counts of the results of a query, grouped by `group_by`. */
export interface Statistics {
  /** Number of messages matching the query (all of them, not only those in `buckets`). */
  total: number;
  group_by: StatisticsGroupBy;
  /**
   * At most `limit` buckets (1..100), largest count first (ties by key); for `month`, the most
   * recent months with messages, and for `weekday` the days with messages, both in key order.
   * Messages without a date are in no `month` or `weekday` bucket.
   */
  buckets: StatisticsBucket[];
  /** Number of distinct keys before the `limit` cut (Rust `index::Stats`; the mock may omit it). */
  distinct?: number;
  /** Matching messages without a value for the grouping: no sender address, unknown date, no label. */
  missing?: number;
  /** Parser and translation warnings of the query, as in `SearchResponse.warnings`. */
  warnings?: Warning[];
}

export interface Suggestion {
  value: string;
  count: number;
}

/** `extracting` (v0.8): a zip entry or a `.gz` file is decompressed before it is read. */
export type IndexingPhase = "queued" | "extracting" | "scanning" | "indexing" | "committing" | "done" | "cancelled" | "failed";

export interface IndexingProgress {
  mailbox_id: string;
  phase: IndexingPhase;
  bytes_read: number;
  total_bytes: number;
  messages: number;
  errors: number;
  elapsed_ms: number;
  message: string | null;
}

export type MailboxStatus = "indexing" | "ready" | "missing" | "stale" | "error";

export type StatusReason =
  | "cancelled"
  | "missing"
  | "modified"
  | "incomplete"
  | "old_format"
  | "unreadable_index"
  | "internal"
  | "no_mail_files"
  | "too_many_files"
  | "not_enough_disk_space";

/** Interface language preference: "system" follows the OS locale. */
export type Language = "system" | "en" | "fr";

/** Policy of the local MCP server (spec: docs/superpowers/specs/2026-12-02-mcp-server-design.md). */
export interface McpSettings {
  enabled: boolean;
  /**
   * Owned by the backend: 64 lowercase hex characters (32 bytes from the OS RNG), generated when
   * `enabled` turns true with no token, changed only by `regenerate_mcp_token`, kept while
   * disabled; null until first enabled. `set_settings` ignores the value sent by the frontend.
   * A stored value that is not 64 hex characters means disabled.
   */
  token: string | null;
  /** Ids of the mailboxes the agent may see. */
  allowed_mailboxes: string[];
  /** Tags and folders changes allowed. */
  allow_writes: boolean;
  /**
   * Directory where attachments may be written; null = attachments cannot be exported. Picked
   * through `Api.pickDirectory` only; `set_settings` stores its canonical form and rejects anything
   * but an absolute path to an existing directory other than the disk root, the home folder or a
   * folder inside the app data or logs directories (code `invalid_export_dir`).
   */
  export_dir: string | null;
}

export interface Settings {
  language: Language;
  mcp: McpSettings;
  /** Local model state, sent by the backend and ignored by `set_settings`; the UI reads `ModelStatus`. */
  model?: ModelSettings;
  /** Update check: the UI writes `check` and `skipped`; `last_checked` is backend-owned. */
  updates: UpdateSettings;
}

/** `Settings.updates`. `set_settings` keeps the stored `last_checked` and ignores the one it receives. */
export interface UpdateSettings {
  /** Read latest.json at startup and tell the user about a newer version. Off by default. */
  check: boolean;
  /** The newest version the user dismissed in the startup dialog ("0.11.3"), or null. */
  skipped: string | null;
  /** Unix time (seconds) of the last request, successful or not, or null. */
  last_checked: number | null;
}

/** Result of an update check (`check_for_update`, `startup_update_check`, `get_update_status`). */
export interface UpdateCheck {
  /** Version of the running app. */
  current: string;
  /** Version of the latest release. */
  latest: string;
  /** Page of the latest release (always under https://github.com/baptgb/mbox-viewer/). */
  url: string;
  /** `latest` is newer than `current`. */
  newer: boolean;
  /** Unix time (seconds) of the check. */
  checked_at: number;
}

/**
 * Ready-to-copy client configurations for the MCP server. The token travels in the environment
 * variable `MBOX_VIEWER_MCP_TOKEN`, never in argv: `args` is `["--mcp"]`, `claude_desktop_json` has
 * `{ command, args, env: { MBOX_VIEWER_MCP_TOKEN } }`.
 */
export interface McpConfigSnippets {
  /** How the Claude Desktop bundle (.mcpb) is obtained: "export" from the app (always, in the app). */
  bundle_hint: "download" | "export";
  /** Absolute path of the running app binary. */
  executable: string;
  args: string[];
  claude_desktop_json: string;
  /** `claude mcp add --scope user mbox-viewer -e MBOX_VIEWER_MCP_TOKEN=<t> -- <exe> --mcp` (empty when `executable_warning` is `unquotable_path`). */
  claude_code_command: string;
  /** `MBOX_VIEWER_MCP_TOKEN=<t> <exe> --mcp` (cmd.exe `set` form on Windows; empty when `unquotable_path`). */
  generic_command: string;
  /** Why a copied configuration may stop working (the UI shows a warning above the copy buttons); null when the location is durable. */
  executable_warning: McpExecutableWarning | null;
}

/**
 * `translocated`: macOS App Translocation (path changes after a reboot); `removable_volume`: run from
 * a mounted disk image or an external disk (`/Volumes/`, or `/media/` and `/run/media/` on Linux: gone
 * on eject); `dev_build`: development build; `unquotable_path` (Windows):
 * the path contains `"`, `%`, `$` or a backtick, so the command snippets are empty (the JSON stays valid).
 */
export type McpExecutableWarning = "translocated" | "removable_volume" | "dev_build" | "unquotable_path";

/**
 * Source of a mailbox (v0.5): an mbox file, or messages imported into an mbox file owned by the
 * app (a single `.eml`, a single Apple Mail `.emlx`, a folder of them, or several message files
 * opened at once). v0.8: `maildir` (a Maildir folder, its subfolders become labels), `archive_zip`
 * (an mbox entry of a zip archive such as a Gmail Takeout export, or the joined parts of a split
 * export), `gzip` (a gzip-compressed mbox file: `.mbox.gz`, `.mbx.gz`, or `.gz` without an inner extension).
 */
export type MailboxKind = "mbox" | "eml" | "emlx" | "folder" | "maildir" | "archive_zip" | "gzip";

/** Kind of an entry of a zip archive (`list_archive`, v0.8). */
export type ArchiveEntryKind = "mbox" | "gzip_mbox";

/** A mailbox entry of a zip archive: `name` is its full name inside the archive (`/` separators). */
export interface ArchiveEntry {
  name: string;
  /** Uncompressed size in bytes (for a `gzip_mbox`, the size of the `.gz` data). */
  size: number;
  kind: ArchiveEntryKind;
}

/** One entry of an `archive_zip` mailbox (v0.8): the zip file and the entry name inside it. */
export interface ArchivePart {
  path: string;
  entry: string;
}

/** Answer of `list_archive(path)` (v0.8): the `.mbox` / `.mbx` and `.mbox.gz` / `.mbx.gz` entries, anywhere inside, sorted by name. */
export interface ArchiveListing {
  entries: ArchiveEntry[];
}

export interface MailboxInfo {
  id: string;
  /** Source path as opened by the user (mbox file, message file or folder), never the import. */
  path: string;
  name: string;
  kind: MailboxKind;
  size_bytes: number;
  modified_at: number;
  status: MailboxStatus;
  /** English text for logs and fallback display. */
  status_message: string | null;
  /** Stable reason for the `stale` / `error` / `missing` status, translated by the UI. */
  status_reason: StatusReason | null;
  message_count: number;
  error_count: number;
  indexed_at: number | null;
  date_min: number | null;
  date_max: number | null;
  labels: LabelCount[];
  progress: IndexingProgress | null;
  /**
   * Number of files of a selection (several message files opened at once, `folder` kind), null
   * otherwise: tells a selection from the whole folder, which has the same name.
   */
  selected_files: number | null;
  /**
   * Warnings about the source (v0.8), such as `takeout_split_part` for one part of a split Takeout
   * export opened alone; translated through `warning.<code>`. Always sent, empty for most mailboxes.
   */
  warnings: Warning[];
  /**
   * Entries of an `archive_zip` mailbox in join order (v0.8): one, or the parts of a split export.
   * Always sent, empty for the other kinds.
   */
  archive_parts: ArchivePart[];
  /** Preparation for meaning search (local model); null or missing when the model is not installed. */
  semantic?: SemanticInfo | null;
}

// --- Local model and meaning search -----------------------------------------------------------
// Contracts: docs/contracts.md, "Local model (v0.9)"; spec:
// docs/superpowers/specs/2026-12-03-local-model-design.md

/** State of the optional local model (`ModelStatus.state`). */
export type ModelState = "not_installed" | "downloading" | "verifying" | "installed" | "failed";

/** Startup proposal of the model: `ask` shows the dialog at startup, `never` does not (`set_model_prompt`). */
export type ModelPrompt = "ask" | "never";

/** Size of the usual download (int8 table and tokenizer, "149 MB"), `DOWNLOAD_BYTES` in Rust. */
export const DOWNLOAD_BYTES = 148_708_079;

/** Size of the fallback download (official f32 table and tokenizer), `FALLBACK_DOWNLOAD_BYTES` in Rust. */
export const FALLBACK_DOWNLOAD_BYTES = 530_977_691;

/** Answer of `get_model_status` and the model commands, payload of the `model-status` event. */
export interface ModelStatus {
  state: ModelState;
  /** "potion-multilingual-128M@73908c34/int8-row". */
  model_id: string;
  /**
   * Exact size of the download in bytes: `DOWNLOAD_BYTES`, or `FALLBACK_DOWNLOAD_BYTES` during a
   * fallback download and in the `failed` state that offers it (`fallback_available`).
   */
  download_bytes: number;
  /** Bytes downloaded so far (`downloading`), equal to `download_bytes` once complete. */
  bytes_done: number;
  /** Unix seconds, null unless installed. */
  installed_at: number | null;
  /** Last failure, translated by code (`model_*` codes of docs/messages.md); null otherwise. */
  error: AppError | null;
  /** True after a 404 or 410 on the usual copy of the model (fallback to the original file). */
  fallback_available: boolean;
  /** Startup proposal preference (`Settings.model.prompt`, changed by `set_model_prompt`). */
  prompt: ModelPrompt;
  /** "Not now" of the startup proposal: Unix seconds until which it is not shown; null = not snoozed. */
  snoozed_until: number | null;
  /** Absolute path of the installed model folder, null when it is not installed. */
  model_dir: string | null;
}

/** `Settings.model`, owned by the backend: `set_settings` keeps the stored value. */
export interface ModelSettings {
  status: "not_installed" | "installing" | "installed" | "failed";
  prompt: ModelPrompt;
  installed_at: number | null;
  snoozed_until: number | null;
}

/** Payload of the `embedding-progress` event (preparation of a mailbox for meaning search). */
export interface EmbeddingProgress {
  mailbox_id: string;
  phase: "queued" | "embedding" | "done" | "cancelled" | "failed";
  done: number;
  total: number;
}

/** Preparation of a mailbox for meaning search (`MailboxInfo.semantic`, null without the model). */
export interface SemanticInfo {
  state: "queued" | "running" | "ready" | "partial" | "cancelled" | "failed";
  /** Messages with a valid vector record (empty texts included). */
  done: number;
  /** `message_count`. */
  total: number;
  failed: number;
  reason: StatusReason | null;
}

export interface InlineImage {
  content_id: string;
  mime_type: string;
  data_url: string;
}

export interface MessageDetail {
  summary: MessageSummary;
  bcc: Address[];
  reply_to: Address[];
  in_reply_to: string | null;
  references: string[];
  date_raw: string | null;
  headers: Header[];
  text_body: string | null;
  /** Raw HTML, to be sanitized (DOMPurify) before being displayed in a sandboxed iframe. */
  html_body: string | null;
  attachments: Attachment[];
  inline_images: InlineImage[];
  thread: MessageSummary[];
  /**
    * Message larger than 64 MiB: headers, body and inline images come from its beginning only
    * (to be reported in the reading pane). `attachments` is read from the whole message up to 256 MiB.
    * Always sent by the backend; missing = `false` (mock).
   */
  truncated?: boolean;
}

/** Names of the events emitted by the backend (tauri `emit`). */
export const EVENTS = {
  indexingProgress: "indexing-progress", // payload: IndexingProgress
  mailboxUpdated: "mailbox-updated", // payload: MailboxInfo
  openFiles: "open-files", // payload: string[] (mailbox paths to open: menu, file association, argv)
  /** Click on a mailto: link in the HTML body (intercepted on the Rust side on macOS): the UI copies the address. */
  mailtoRequested: "mailto-requested", // payload: { address: string }
  /** The native menu asked to show the settings panel (Preferences… / Settings…). */
  openSettings: "open-settings", // payload: none
  /** Local model status: during a download (at most 10 per second), then at each state change. */
  modelStatus: "model-status", // payload: ModelStatus
  /** Preparation of a mailbox for meaning search (at most 4 per second per job). */
  embeddingProgress: "embedding-progress", // payload: EmbeddingProgress
  /** Computation of the people directory of a mailbox (v0.13), every 1 000 documents and at the end. */
  peopleProgress: "people-progress", // payload: PeopleProgress
  /** Chat: a piece of the answer or a search of the model. */
  chatProgress: "chat-progress", // payload: ChatProgress
  /** Chat: download of a model into Ollama (a few per second). */
  chatPull: "chat-pull", // payload: ChatPull
  /** Dictation: download of its model (a few per second). */
  dictationInstall: "dictation-install", // payload: DictationProgress
  /** Dictation: what the microphone hears (about 12 per second). */
  dictationLevel: "dictation-level", // payload: DictationLevel
} as const;

// --- Annotations layer (virtual folders, tags) -------------------------------------------------
// Spec: docs/superpowers/specs/2026-12-01-annotations-design.md

export interface TagInfo {
  id: string;
  name: string;
  /** Index in TAG_COLORS (0..15). */
  color: number;
  count: number;
}

/**
 * Kind of a virtual folder (v0.7): `static` = membership edited by hand; `dynamic` = saved search,
 * its membership is the result of `query` at its last refresh (contracts: "Dynamic folders and
 * export (v0.7)"). Folders of older annotations files load as `static`.
 */
export type FolderKind = "static" | "dynamic";

/** Last refresh failure of a dynamic folder: coded like an `AppError` (docs/messages.md). */
export interface FolderRefreshError {
  code: string;
  params: Record<string, string>;
  message: string;
}

export interface FolderInfo {
  id: string;
  name: string;
  /**
   * Static folder: original query if it was created from a search. Dynamic folder: its query
   * (never null).
   */
  query: string | null;
  count: number;
  created_at: number;
  /** v0.7, always sent. */
  kind: FolderKind;
  /** Dynamic folders: time of the last refresh, successful or not (Unix milliseconds); omitted before the first one. */
  refreshed_at?: number;
  /**
   * Dynamic folders: never refreshed, or the pair (index generation, annotations revision) recorded
   * at the last refresh differs from the current one; omitted when false.
   */
  stale?: boolean;
  /** Dynamic folders: last refresh failure (the folder keeps its previous messages); omitted after a success. */
  refresh_error?: FolderRefreshError;
}

export interface AnnotationsView {
  mailbox_id: string;
  tags: TagInfo[];
  folders: FolderInfo[];
}

/** Answer of `preview_query_count` (v0.7): live count of a dynamic folder query. */
export interface QueryCount {
  total: number;
  warnings: Warning[];
}

/** Format of `export_messages_to_file` (v0.7), Rust `export::ExportFormat`. */
export type ExportFormat = "mbox" | "eml_zip";

/** Messages exported by `export_messages_to_file`: exactly one selector. */
export type ExportSelection = { ids: number[] } | { folder_id: string } | { query: string };

/** Answer of `export_messages_to_file` (Rust `export::ExportOutcome`): `bytes` = size of the written file. */
export interface ExportResult {
  path: string;
  messages: number;
  bytes: number;
}

/** Fixed palette of 16 colors (index = `TagInfo.color`). `fg` is the text color readable on `bg`. */
export const TAG_COLORS: ReadonlyArray<{ key: string; bg: string; fg: string }> = [
  { key: "red", bg: "#ef4444", fg: "#ffffff" },
  { key: "orange", bg: "#f97316", fg: "#ffffff" },
  { key: "amber", bg: "#f59e0b", fg: "#1f1300" },
  { key: "yellow", bg: "#eab308", fg: "#1f1a00" },
  { key: "lime", bg: "#84cc16", fg: "#111a00" },
  { key: "green", bg: "#22c55e", fg: "#ffffff" },
  { key: "emerald", bg: "#10b981", fg: "#ffffff" },
  { key: "teal", bg: "#14b8a6", fg: "#ffffff" },
  { key: "cyan", bg: "#06b6d4", fg: "#ffffff" },
  { key: "sky", bg: "#0ea5e9", fg: "#ffffff" },
  { key: "blue", bg: "#3b82f6", fg: "#ffffff" },
  { key: "indigo", bg: "#6366f1", fg: "#ffffff" },
  { key: "violet", bg: "#8b5cf6", fg: "#ffffff" },
  { key: "purple", bg: "#a855f7", fg: "#ffffff" },
  { key: "pink", bg: "#ec4899", fg: "#ffffff" },
  { key: "rose", bg: "#f43f5e", fg: "#ffffff" },
];

// --- Chat with a local model (Ollama), mirrors src-tauri/src/chat/ ------------------------------

export interface ChatModel {
  name: string;
  /** Bytes on the disk. */
  size: number;
}

/** A model proposed for download. */
export interface ChatProposal {
  name: string;
  size: number;
  /** Memory the computer should have, in GiB. */
  min_ram_gib: number;
}

export interface ChatStatus {
  /** Ollama answers on this computer. */
  running: boolean;
  /** Ollama is on the computer but may be closed: `chatOpenOllama` starts it. */
  installed: boolean;
  /** Bytes of Ollama itself, downloaded with the first model; null when Ibidem cannot install it here. */
  engine_size: number | null;
  version: string | null;
  ram_bytes: number;
  /** Name of the model that suits the memory of this computer. */
  recommended: string;
  low_memory: boolean;
  models: ChatModel[];
  proposals: ChatProposal[];
}

export interface ChatStep {
  /** `search_mail`, `read_mail`, `count_mail` or `find_contact`. */
  tool: string;
  detail: string;
  count: number | null;
}

export type ChatProgress = { session: string } & (
  | { kind: "delta"; text: string }
  /** The text so far was not the answer: drop it. */
  | { kind: "reset" }
  | ({ kind: "step" } & ChatStep)
);

export interface ChatSource {
  /** `M3`, as written in the answer. */
  reference: string;
  id: number;
  subject: string;
  from: string;
  date: number | null;
  /** The file attached to the email, when the reference is the one of the file. */
  file?: { index: number; name: string };
  /** Cited in the answer; otherwise read for it. */
  cited: boolean;
}

export interface ChatAnswer {
  text: string;
  sources: ChatSource[];
  stopped: boolean;
  cut: boolean;
  /** Summary of an email, or of a conversation, too long to be read whole, attached files included. */
  partial: boolean;
  /** Summary of an email that quotes older messages: they are in the summary of the conversation. */
  older?: boolean;
  /** Attached files of that email that could not be read. */
  unread: UnreadFile[];
}

/** An attached file without a text that the app can read. */
export interface UnreadFile {
  name: string;
  /** Scanned pages; a photo or a drawing; a format that is not read, a damaged or protected file. */
  reason: "scan" | "picture" | "format";
}

export interface ChatQuestion {
  session: string;
  mailboxId: string;
  model: string;
  text: string;
  /** Email open on the screen. */
  openMail: number | null;
  /** The answer is a full summary of `openMail`. */
  summary: boolean;
  /** That summary covers the whole conversation (thread) of `openMail`. */
  thread: boolean;
  /** Language of the interface, for the answers when the question does not tell. */
  french: boolean;
}

/** One sentence of the local model on the emails exchanged with a person. */
export interface PersonSummary {
  text: string;
  /** The model that wrote it. */
  model: string;
  /** `Person.messages` at that time: another number makes the sentence outdated. */
  messages: number;
  /** The full summary under the sentence, complete or in progress. */
  full?: PersonFullSummary;
}

/** What the emails exchanged with a person say, from their text, written part by part. */
export interface PersonFullSummary {
  /** Lines: `## ` starts a title, `- ` an item of a list. */
  text: string;
  /** The model that wrote the last part. */
  model: string;
  /** `Person.messages` at that time: another number makes it outdated. */
  messages: number;
  /** Emails read for it. */
  read: number;
  /** Attached files read for it; absent from the summaries of before. */
  files?: number;
  /** Those of them that were too long to be read whole. */
  files_cut?: number;
  /** Attached files that could not be read. */
  unread?: UnreadFile[];
  /** Emails between other people, the person only in copy, left out. */
  aside?: number;
  /** Parts written, out of `total`; complete when they are equal. */
  done: number;
  total: number;
  /** The emails that `[M12]` designates in the text; absent from the summaries of before. */
  sources?: SummarySource[];
}

/** An email, or a file attached to it, cited by a summary. */
export interface SummarySource {
  /** `12` for `[M12]`. */
  number: number;
  /** Stable key of the email, see `personSource`. */
  key: string;
  /** Unix seconds. */
  date: number | null;
  from: string;
  subject: string;
  file?: { index: number; name: string };
}

export interface PersonSummaryRequest {
  mailboxId: string;
  address: string;
  messages: number;
  model: string;
  french: boolean;
}

/** Download of a model, Ollama included when it comes with it. */
/** Notebook: text that the user kept (`src-tauri/src/notebook.rs`). */
export type NoteKind = "passage" | "summary" | "answer";

/** Attached file that a source is about. */
export interface SourceFile {
  index: number;
  name: string;
}

export interface NoteSource {
  /** `M3`, as written in the text; null for a passage. */
  reference: string | null;
  mailbox_id: string;
  /** Stable key of the email: finds it again after a new index, or in another mailbox. */
  key: string;
  from: string;
  /** Unix seconds. */
  date: number | null;
  subject: string;
  file?: SourceFile;
}

export interface Note {
  id: string;
  kind: NoteKind;
  text: string;
  /** What the text is about: the question asked, the person summed up. */
  title: string | null;
  /** The model that wrote the text; null for a passage. */
  model: string | null;
  sources: NoteSource[];
  /** Unix milliseconds. */
  created_at: number;
}

/** Text to keep; the backend reads the sender, date and subject of the sources. */
export interface NewNote {
  mailbox_id: string;
  kind: NoteKind;
  text: string;
  title: string | null;
  model: string | null;
  /** By `id`, or by stable `key` when the id is not known. */
  sources: ({ reference: string | null; file?: SourceFile } & ({ id: number } | { key: string }))[];
}

export interface ChatPull {
  model: string;
  done: number;
  total: number;
}

// --- Dictation of a question, mirrors src-tauri/src/dictation/ ---------------------------------

export interface DictationStatus {
  /** The speech model is on the computer. */
  installed: boolean;
  /** Size of its download, in bytes. */
  download_bytes: number;
}

export interface DictationProgress {
  done: number;
  total: number;
}

export interface DictationLevel {
  /** From 0 (silence) to 1. */
  level: number;
  seconds: number;
}
