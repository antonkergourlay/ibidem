// Codes, params and English texts of docs/messages.md, used by the mock to build the same
// `AppError` and `Warning` objects as the backend. Any change here must follow docs/messages.md.

import type { AppError, Warning } from "./types";

type Params = Record<string, string>;

/** Prefix of `AppError`'s `Display` per kind (`src-tauri/src/error.rs`). */
const KIND_PREFIX: Readonly<Record<AppError["kind"], string>> = {
  io: "I/O: ",
  mailbox_not_found: "mailbox not found: ",
  message_not_found: "message not found: ",
  attachment_not_found: "attachment not found: ",
  invalid_query: "invalid query: ",
  index: "index: ",
  parse: "parse: ",
  cancelled: "",
  other: "",
};

/**
 * English templates per error code (docs/messages.md, sections "Annotations", "Opening a source" and
 * "Dynamic folders and export", checked by mockMessages.test.ts).
 */
export const ERRORS = {
  name_empty: "The name cannot be empty",
  name_too_long: "The name cannot exceed {max} characters",
  name_control_chars: "The name cannot contain control characters",
  name_quotes: "The name cannot contain quotation marks",
  name_reserved: '"{name}" looks like an identifier: choose another name',
  tag_exists: 'A tag named "{name}" already exists',
  folder_exists: 'A folder named "{name}" already exists',
  invalid_color: "Invalid color: {color} (expected 0 to {max})",
  tag_not_found: "Tag not found: {id}",
  folder_not_found: "Folder not found: {id}",
  folder_cap: "Too many results ({count}) for a folder (max {max})",
  mailbox_not_ready: 'mailbox "{name}" is not ready ({status})',
  attachment_open_declined: "attachment opening not confirmed",
  indexing_start_failed: "indexing could not start: {error}",
  invalid_export_dir:
    "The export directory must be an absolute path to an existing directory, other than the disk root, the home folder or the app data folders",
  mcp_disabled: "The MCP server is turned off: turn it on before exporting the Claude Desktop extension",
  bundle_temporary_location:
    "Ibidem is running from a quarantined download, a disk image or an external disk: move it to the Applications folder (on Linux, to a folder in your home folder) and open it from there before exporting the Claude Desktop extension",
  no_mail_files_in_folder: "The folder contains no .eml or .emlx file",
  too_many_files: "The folder contains more than {max} mail files",
  unsupported_file:
    "Cannot open this .{extension} file: open an mbox file (.mbox, .mbx, .mbox.gz), an .eml or .emlx message, a .zip archive, or a folder of messages",
  files_in_different_folders: "The files are in different places: open files from a single folder",
  dynamic_folder_query_empty: "The query of a dynamic folder cannot be empty",
  dynamic_folder_query_too_long: "The query of a dynamic folder cannot exceed {max} characters",
  dynamic_folder_self_reference: 'The query of "{name}" cannot refer to the folder itself',
  dynamic_folder_cycle: 'The dynamic folders depend on each other in a loop through "{name}"',
  dynamic_folder_not_editable: '"{name}" is a dynamic folder: edit its query to change its messages',
  folder_not_dynamic: '"{name}" is not a dynamic folder',
  export_empty: "There are no messages to export",
  export_too_many: "Too many messages to export (max {max})",
  export_too_large: "The messages to export exceed 2 GiB",
  export_destination_refused: "The export cannot be written to this location: choose another one",
  export_destination_mailbox: 'The export would replace or write into the mail of "{name}": choose another location',
  archive_unreadable: "The archive cannot be read: it may be damaged, incomplete or encrypted",
  archive_has_no_mailbox: "The archive contains no mbox file",
  archive_entry_not_found: 'The archive contains no mailbox named "{entry}"',
  archive_entry_required: "The archive contains {count} mailboxes: choose the one to open",
  not_enough_disk_space: "Not enough disk space to extract this mailbox: {needed} needed, {available} available",
  too_many_archive_mailboxes: "The archives contain more than {max} mailboxes, the most the app opens at once",
  file_not_found: "The file cannot be found: it may have been moved or deleted",
  file_access_denied: "The system does not let the app access this file",
  source_modified: "{path} has been modified since indexing: reindex the mailbox",
  not_a_mailbox: '"{name}" is not a mailbox: no message was found in it',
  attachment_refused: 'For security reasons, "{name}" cannot be opened directly: save it first.',
  attachment_open_failed: 'The system could not open "{name}": save it, then open it with an application',
  too_many_attachment_versions: 'Too many different versions of "{name}" are open: close them or restart the application',
  attachment_folder_unsafe:
    "{path} is not a private folder of the current user, so attachments cannot be opened safely: delete it and try again",
} as const;

/**
 * English templates of the local model errors (local model, meaning search). Kept apart from `ERRORS`,
 * whose test compares it with fixed sections of docs/messages.md; mockMessages.test.ts checks
 * these against the rows of docs/messages.md that carry the same codes.
 */
export const MODEL_ERRORS = {
  model_not_installed: "The AI search model is not installed: install it in Settings",
  model_install_running: "The AI search model is already being installed",
  model_download_failed: "The download of the AI search model failed: {error}",
  model_checksum_mismatch: "The downloaded file {file} is not the expected one: nothing was installed",
  model_not_enough_disk_space: "Not enough disk space to install the AI search model: {needed} needed, {available} available",
  model_unreadable: "The AI search model cannot be read: download it again in Settings",
} as const;

/** English templates of the update check errors (docs/messages.md, section "Update check", checked by mockMessages.test.ts). */
export const UPDATE_ERRORS = {
  update_check_failed: "The update check failed: {reason}",
} as const;

/** English templates of the chat errors (docs/messages.md, section "Chat"). */
export const CHAT_ERRORS = {
  ollama_unreachable: "Ollama does not answer: start it and try again",
  chat_model_missing: "The model {model} is not installed on this computer",
  chat_model_no_tools: "The model {model} cannot search the mail: choose another one",
  chat_busy: "An answer or a download is already in progress",
  chat_failed: "The model could not answer: {reason}",
  chat_no_answer: "The model gave no usable answer",
  chat_download_failed: "The download of the chat model stopped: {reason}",
  chat_engine_failed: "Ollama could not start: {reason}",
  chat_no_space: "Not enough disk space for the chat model: {needed} needed, {available} available",
} as const;

/** English templates of the dictation errors (docs/messages.md, section "Dictation"). */
export const DICTATION_ERRORS = {
  dictation_model_missing: "The dictation model is not installed on this computer",
  dictation_busy: "A dictation or its download is already in progress",
  dictation_download_failed: "The download of the dictation model failed: {reason}",
  dictation_not_enough_disk_space: "Not enough disk space to install the dictation model: {needed} needed, {available} available",
  dictation_failed: "The dictation failed: {reason}",
  microphone_missing: "No microphone was found",
  microphone_denied: "The app is not allowed to use the microphone",
} as const;

export type ErrorCode =
  | keyof typeof ERRORS
  | keyof typeof MODEL_ERRORS
  | keyof typeof UPDATE_ERRORS
  | keyof typeof CHAT_ERRORS
  | keyof typeof DICTATION_ERRORS;

const ALL_ERRORS: Readonly<Record<ErrorCode, string>> = { ...ERRORS, ...MODEL_ERRORS, ...UPDATE_ERRORS, ...CHAT_ERRORS, ...DICTATION_ERRORS };

/** English templates per warning code (docs/messages.md, checked by mockMessages.test.ts). */
export const WARNINGS = {
  unknown_tag: 'Unknown tag: "{name}"',
  unknown_folder: 'Unknown folder: "{name}"',
  unclosed_paren: "Unclosed parenthesis",
  unclosed_brace: "Unclosed brace",
  unclosed_quotes: "Unclosed quotation marks (phrase runs to the end of the query)",
  stray_close_paren: "Closing parenthesis without an opening one (ignored)",
  stray_close_brace: "Closing brace without an opening one (ignored)",
  nesting_too_deep: "Nesting too deep: groups flattened beyond {max} levels",
  or_missing_left: "OR without a left operand (ignored)",
  or_missing_right: "OR without a right operand (ignored)",
  invalid_date: 'Invalid date for {op}: "{value}"',
  invalid_duration: 'Invalid duration for {op}: "{value}"',
  invalid_size: 'Invalid size for {op}: "{value}"',
  unknown_operator: 'Unknown operator "{op}:" (searched as text)',
  missing_value: "Missing value for {op}: (ignored)",
  unsupported_value: 'Unsupported value for {op}: "{value}" (ignored)',
  prefix_highlight_limited: 'Highlighting of "{term}*" is limited to the most frequent matches',
  term_ignored: 'Term ignored (no letter or digit): "{term}"',
  prefix_too_broad: 'Prefix "{term}*" too broad in a phrase: results may be incomplete',
} as const;

/** English templates of the meaning search warnings (local model), checked like `MODEL_ERRORS`. */
export const SEMANTIC_WARNINGS = {
  semantic_index_incomplete: "AI search covers {done} of {total} messages for now",
  semantic_query_empty: "AI search needs words to compare: the query was searched by keywords only",
} as const;

export type WarningCode = keyof typeof WARNINGS | keyof typeof SEMANTIC_WARNINGS;

const ALL_WARNINGS: Readonly<Record<WarningCode, string>> = { ...WARNINGS, ...SEMANTIC_WARNINGS };

/** English templates of the warnings about a mailbox source (`MailboxInfo.warnings`, v0.8). */
export const SOURCE_WARNINGS = {
  takeout_split_part:
    "This is part {part} of a Google Takeout export split into several files: open all the parts together to see every message",
} as const;

export type SourceWarningCode = keyof typeof SOURCE_WARNINGS;

function fill(template: string, params: Params): string {
  return template.replace(/\{(\w+)\}/g, (whole, name: string) => params[name] ?? whole);
}

/** Error without a dedicated code: `detail` is the text after the kind prefix. */
export function plainError(kind: AppError["kind"], detail: string): AppError {
  return { kind, message: `${KIND_PREFIX[kind]}${detail}`, code: null, params: {} };
}

/**
 * User-facing error with a stable code. `textParams` overrides the values written into the English
 * message (e.g. digit grouping for `folder_cap`, whose params stay plain digits). The message is the
 * bare template, with no kind prefix, like `AppError::Coded` (`mailbox_not_ready` keeps kind `index`).
 */
export function codedError(kind: AppError["kind"], code: ErrorCode, params: Params = {}, textParams: Params = params): AppError {
  return { kind, message: fill(ALL_ERRORS[code], textParams), code, params: { ...params } };
}

export function warning(code: WarningCode, params: Params = {}): Warning {
  return { code, params: { ...params }, message: fill(ALL_WARNINGS[code], params) };
}

export function sourceWarning(code: SourceWarningCode, params: Params = {}): Warning {
  return { code, params: { ...params }, message: fill(SOURCE_WARNINGS[code], params) };
}

/**
 * Adds `w` unless an equal warning is already listed (backend dedup rule): same (code, params), and
 * for `other` the same message too, so distinct free texts are all kept.
 */
export function pushUnique(list: Warning[], w: Warning): void {
  const key = (x: Warning) =>
    [x.code, JSON.stringify(Object.entries(x.params).sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))), x.code === "other" ? x.message : ""].join("\u0000");
  const k = key(w);
  if (!list.some((x) => key(x) === k)) list.push(w);
}
