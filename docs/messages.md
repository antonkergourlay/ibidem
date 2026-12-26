# User-facing backend messages and codes (authoritative)

The Rust backend emits these exact English strings together with a stable **code** and named
**params** (see `docs/contracts.md`, "i18n layer (v0.3)"). The frontend translates codes through
`src/i18n.ts` (keys `error.<code>`, `warning.<code>`, `stale.<reason>`) and falls back to the
English text. The mock (`src/api/mock*.ts`) produces the same codes, params and texts.

## `AppError` (`src-tauri/src/error.rs`, `Display`)

| Variant | Message |
|---|---|
| `Io` | `I/O: {0}` |
| `MailboxNotFound` | `mailbox not found: {0}` |
| `MessageNotFound` | `message not found: {0}` |
| `AttachmentNotFound` | `attachment not found: {0}` |
| `InvalidQuery` | `invalid query: {0}` |
| `Index` | `index: {0}` |
| `Parse` | `parse: {0}` |
| `Cancelled` | `indexing cancelled` |
| `Other` | `{0}` |

## Mailbox `status_message` (`src-tauri/src/state.rs`, `MSG_*`)

| Constant | `status_reason` | Message |
|---|---|---|
| `MSG_CANCELLED` | `cancelled` | `Indexing cancelled` |
| `MSG_MISSING` | `missing` | `File not found` |
| `MSG_MODIFIED` | `modified` | `File modified since indexing` |
| `MSG_INCOMPLETE` | `incomplete` | `Indexing incomplete` |
| `MSG_OLD_FORMAT` | `old_format` | `Index format outdated` |
| `MSG_UNREADABLE_INDEX` | `unreadable_index` | `Index unreadable` |
| `MSG_INTERNAL` | `internal` | `Internal error during indexing` |
| `MSG_NO_MAIL_FILES` | `no_mail_files` | `No .eml or .emlx file left in the folder` |
| `MSG_TOO_MANY_FILES` | `too_many_files` | `Too many mail files in the folder` |
| `MSG_NOT_ENOUGH_DISK_SPACE` | `not_enough_disk_space` | `Not enough disk space to extract or index this mailbox` |

Other constants: `UNREADABLE_SUBJECT` = `(unreadable message)`, `TRUNCATION_MARKER` =
`[… content truncated …]`, default attachment name `attachment-{n}{ext}`.

## Annotations (`src-tauri/src/annotations.rs`, `state.rs`), `AppError::Coded` of kind `other` unless noted

The message of a coded error is the bare template below, with no kind prefix (`mailbox_not_ready`
has kind `index` but no `index: ` prefix). The mock builds the same text (`src/api/mockMessages.ts`).

| Situation | code | params | Message |
|---|---|---|---|
| empty name | `name_empty` | | `The name cannot be empty` |
| name too long | `name_too_long` | `max` | `The name cannot exceed {max} characters` |
| control character | `name_control_chars` | | `The name cannot contain control characters` |
| quotation marks | `name_quotes` | | `The name cannot contain quotation marks` |
| name shaped like a generated id (`t_` or `f_` followed by hexadecimal digits, v0.7) | `name_reserved` | `name` | `"{name}" looks like an identifier: choose another name` |
| duplicate tag | `tag_exists` | `name` | `A tag named "{name}" already exists` |
| duplicate folder | `folder_exists` | `name` | `A folder named "{name}" already exists` |
| invalid color | `invalid_color` | `color`, `max` | `Invalid color: {color} (expected 0 to {max})` |
| unknown tag id | `tag_not_found` | `id` | `Tag not found: {id}` |
| unknown folder id | `folder_not_found` | `id` | `Folder not found: {id}` |
| folder cap | `folder_cap` | `count`, `max` (plain digits) | `Too many results ({count}) for a folder (max {max})` |
| mailbox not ready (kind `index`) | `mailbox_not_ready` | `name`, `status` | `mailbox "{name}" is not ready ({status})` |
| attachment opening declined | `attachment_open_declined` | | `attachment opening not confirmed` |
| indexing could not start | `indexing_start_failed` | `error` | `indexing could not start: {error}` |
| `set_settings`: `mcp.export_dir` not an absolute path to an existing directory, or the disk root, the home folder, a folder under a hidden folder of the home folder, an autostart folder (LaunchAgents, LaunchDaemons, StartupItems, Windows Startup), or inside the app data or logs folders | `invalid_export_dir` | | `The export directory must be an absolute path to an existing directory, other than the disk root, the home folder or the app data folders` |
| `export_mcp_bundle`: `Settings.mcp.enabled` is false | `mcp_disabled` | | `The MCP server is turned off: turn it on before exporting the Claude Desktop extension` |
| `export_mcp_bundle`: the app runs translocated (`/AppTranslocation/`) or from a mounted volume (`/Volumes/`: disk image or external disk; `/media/` or `/run/media/` on Linux) | `bundle_temporary_location` | | `Ibidem is running from a quarantined download, a disk image or an external disk: move it to the Applications folder (on Linux, to a folder in your home folder) and open it from there before exporting the Claude Desktop extension` |

## Opening a source (`src-tauri/src/import/`, `state.rs`, v0.5), `AppError::Coded` of kind `other`

`open_mailbox` and `open_messages` refuse these sources before anything is imported. Numeric
params are plain digits; the English message groups them like `folder_cap`, except the byte
counts of `not_enough_disk_space`, written as sizes with one decimal in decimal units (`1.5 GB`,
`512.0 MB`, `900 bytes`; 1 KB = 1,000 bytes). A folder is only
probed for a first mail file when it is opened: a folder found empty or too large later (by the
indexing job, a reindex or the background check) gets the `error` status with the reason
`no_mail_files` or `too_many_files` (table "Mailbox `status_message`"). An extraction or an
indexing job stopped by a full disk (`not_enough_disk_space` while writing, or a write that fails
with a full disk) gives the `error` status with the reason `not_enough_disk_space` (v0.8; a reindex
keeps the previous index instead).

| Situation | code | params | Message |
|---|---|---|---|
| folder (or selection) without any `.eml` or `.emlx` file | `no_mail_files_in_folder` | | `The folder contains no .eml or .emlx file` |
| folder with more than 500,000 mail files (`import::MAX_IMPORT_FILES`) | `too_many_files` | `max` (plain digits) | `The folder contains more than {max} mail files` |
| file extension other than `.mbox`, `.mbx`, `.eml`, `.emlx`, `.zip`, `.gz` (or none), a `.gz` file with another inner extension, a `.gz` file that is not gzip data, or a `.eml` / `.emlx` file that does not start with a header block | `unsupported_file` | `extension` (lowercase, without the dot; the compound extension of a refused `.gz` name, such as `tar.gz`) | `Cannot open this .{extension} file: open an mbox file (.mbox, .mbx, .mbox.gz), an .eml or .emlx message, a .zip archive, or a folder of messages` |
| several message files whose only common folder is the root of a disk, or that are on different Windows drives | `files_in_different_folders` | | `The files are in different places: open files from a single folder` |
| zip archive (`list_archive`, `open_mailbox`, `open_archives`) that is not a zip file, is truncated or damaged, or whose chosen entry is encrypted or compressed with a method other than stored or deflate (v0.8) | `archive_unreadable` | | `The archive cannot be read: it may be damaged, incomplete or encrypted` |
| zip archive without any `.mbox`, `.mbx`, `.mbox.gz` or `.mbx.gz` entry (v0.8) | `archive_has_no_mailbox` | | `The archive contains no mbox file` |
| `open_mailbox(path, entry)` with an `entry` that is not a mailbox entry of the archive (v0.8) | `archive_entry_not_found` | `entry` | `The archive contains no mailbox named "{entry}"` |
| `open_mailbox(path)` without `entry` on an archive holding several mailbox entries (v0.8) | `archive_entry_required` | `count` (plain digits) | `The archive contains {count} mailboxes: choose the one to open` |
| extraction of an archive entry or a gzip file that does not fit in the free space of the app data folder with a 5 percent margin, the space reserved by the other extractions in progress counted as used, checked before extracting and while writing (v0.8) | `not_enough_disk_space` | `needed`, `available` (bytes, plain digits) | `Not enough disk space to extract this mailbox: {needed} needed, {available} available` |
| archive with more than 500 mailbox entries, or `open_archives` call giving more than 500 mailboxes (`import::archive::MAX_ARCHIVE_MAILBOXES`, v0.8) | `too_many_archive_mailboxes` | `max` (plain digits) | `The archives contain more than {max} mailboxes, the most the app opens at once` |
| file or folder that is no longer there (kind `io`: the code and this template are for the UI, `message` stays `I/O: {0}` with the path) | `file_not_found` | | `The file cannot be found: it may have been moved or deleted` |
| file that the system does not let the app access (kind `io`, same remark) | `file_access_denied` | | `The system does not let the app access this file` |
| message of a mailbox whose file changed since indexing | `source_modified` | `path` | `{path} has been modified since indexing: reindex the mailbox` |
| mbox file without a single message (an empty file is accepted) | `not_a_mailbox` | `name` | `"{name}" is not a mailbox: no message was found in it` |
| `open_attachment` on a program, a script or a disk image | `attachment_refused` | `name` | `For security reasons, "{name}" cannot be opened directly: save it first.` |
| `open_attachment`: the system has no application for the file, or could not start it (the cause is in the log) | `attachment_open_failed` | `name` | `The system could not open "{name}": save it, then open it with an application` |
| `open_attachment`: every name tried is taken by another version of the file | `too_many_attachment_versions` | `name` | `Too many different versions of "{name}" are open: close them or restart the application` |
| `open_attachment`: the temporary folder belongs to another user (Linux, macOS) | `attachment_folder_unsafe` | `path` | `{path} is not a private folder of the current user, so attachments cannot be opened safely: delete it and try again` |

## Dynamic folders and export (v0.7), `AppError::Coded` of kind `other`

Dynamic folders (`create_dynamic_folder`, `set_folder_query`, `refresh_dynamic_folder`,
`sync_dynamic_folders`) also use `folder_cap` (more than 500,000 results), `folder_not_found`,
`mailbox_not_ready` and the name codes of `create_folder`. A refresh that fails during
`sync_dynamic_folders` or `refresh_dynamic_folder` is not an error of the command: it is stored in
`FolderInfo.refresh_error` with the same code, params and message (`other` with an English message
for a failure without a dedicated code). `export_messages_to_file` uses
the `export_*` codes. Numeric params are plain digits; the English message groups them like
`folder_cap`.

| Situation | code | params | Message |
|---|---|---|---|
| dynamic folder with an empty query | `dynamic_folder_query_empty` | | `The query of a dynamic folder cannot be empty` |
| query longer than 2,000 characters (`annotations::MAX_QUERY_CHARS`) | `dynamic_folder_query_too_long` | `max` (plain digits) | `The query of a dynamic folder cannot exceed {max} characters` |
| query naming its own folder (by name or id) | `dynamic_folder_self_reference` | `name` | `The query of "{name}" cannot refer to the folder itself` |
| dynamic folders depending on each other | `dynamic_folder_cycle` | `name` | `The dynamic folders depend on each other in a loop through "{name}"` |
| `add_to_folder`, `remove_from_folder` or `add_search_to_folder` on a dynamic folder | `dynamic_folder_not_editable` | `name` | `"{name}" is a dynamic folder: edit its query to change its messages` |
| `set_folder_query` or `refresh_dynamic_folder` on a static folder | `folder_not_dynamic` | `name` | `"{name}" is not a dynamic folder` |
| selection without any message | `export_empty` | | `There are no messages to export` |
| more than 10,000 messages (`export::MAX_EXPORT_MESSAGES`) | `export_too_many` | `max` (plain digits) | `Too many messages to export (max {max})` |
| raw messages above 2 GiB (`export::MAX_EXPORT_BYTES`) | `export_too_large` | | `The messages to export exceed 2 GiB` |
| destination refused (a path not chosen in the export dialog of this session, a place inside the app data folder, a folder, a relative path or a missing folder) | `export_destination_refused` | | `The export cannot be written to this location: choose another one` |
| destination that is the source file of a mailbox or a member of a selection, or a place inside the source folder of a folder mailbox (a selection protects only its files) | `export_destination_mailbox` | `name` (mailbox name) | `The export would replace or write into the mail of "{name}": choose another location` |

## Mailbox warnings (`MailboxInfo.warnings`, v0.8)

Warnings about the source of a mailbox, derived from it on every update (`warning.<code>` in the
UI, same `{ code, params, message }` shape as the search warnings).

| Situation | code | params | Message |
|---|---|---|---|
| `archive_zip` mailbox made of a single part of a split Google Takeout export (entry of an archive named `takeout-...` or under a `Takeout/` folder, whose name ends in `-001`, `-002`... exactly three digits) | `takeout_split_part` | `part` (plain digits, no leading zeros) | `This is part {part} of a Google Takeout export split into several files: open all the parts together to see every message` |

## Search warnings (`SearchResponse.warnings`, shown as chips)

| Situation | code | params | Message |
|---|---|---|---|
| unknown tag name | `unknown_tag` | `name` | `Unknown tag: "{name}"` |
| unknown folder name | `unknown_folder` | `name` | `Unknown folder: "{name}"` |
| unclosed parenthesis | `unclosed_paren` | | `Unclosed parenthesis` |
| unclosed brace | `unclosed_brace` | | `Unclosed brace` |
| unclosed quotation marks | `unclosed_quotes` | | `Unclosed quotation marks (phrase runs to the end of the query)` |
| stray closing parenthesis | `stray_close_paren` | | `Closing parenthesis without an opening one (ignored)` |
| stray closing brace | `stray_close_brace` | | `Closing brace without an opening one (ignored)` |
| nesting too deep | `nesting_too_deep` | `max` | `Nesting too deep: groups flattened beyond {max} levels` |
| OR without left operand | `or_missing_left` | | `OR without a left operand (ignored)` |
| OR without right operand | `or_missing_right` | | `OR without a right operand (ignored)` |
| invalid date | `invalid_date` | `op`, `value` | `Invalid date for {op}: "{value}"` |
| invalid duration | `invalid_duration` | `op`, `value` | `Invalid duration for {op}: "{value}"` |
| invalid size | `invalid_size` | `op`, `value` | `Invalid size for {op}: "{value}"` |
| unknown operator | `unknown_operator` | `op` | `Unknown operator "{op}:" (searched as text)` |
| missing value | `missing_value` | `op` | `Missing value for {op}: (ignored)` |
| unsupported operator value | `unsupported_value` | `op`, `value` | `Unsupported value for {op}: "{value}" (ignored)` |
| prefix highlight limited | `prefix_highlight_limited` | `term` | `Highlighting of "{term}*" is limited to the most frequent matches` |
| term without letter or digit | `term_ignored` | `term` | `Term ignored (no letter or digit): "{term}"` |
| prefix too broad in a phrase | `prefix_too_broad` | `term` | `Prefix "{term}*" too broad in a phrase: results may be incomplete` |
| any other warning | `other` | | free wording, English, short, no trailing period |

Every warning site of `src-tauri/src/query/` and `src-tauri/src/index/` (and the unknown tag /
folder resolution of the annotations layer) carries one of the codes above; the `other` rows list
the sites without a dedicated code (no params, English text only). Codes and templates live in
`src-tauri/src/messages.rs` (a test checks them against this file). Deduplication is by
`(code, params)`; for `other`, the message is part of the key, so distinct texts are all kept.

## Local model (v0.9), `AppError::Coded` of kind `other`

Meaning search (`docs/contracts.md`, section "Local model (v0.9)"). Byte counts are
plain digits; the English message of `model_not_enough_disk_space` writes them like
`not_enough_disk_space` (`1.5 GB`).

| Situation | code | params | Message |
|---|---|---|---|
| `semantic` or `hybrid` search (app, MCP, command line) without the model | `model_not_installed` | | `The AI search model is not installed: install it in Settings` |
| `install_model` while an install runs | `model_install_running` | | `The AI search model is already being installed` |
| network or HTTP failure during the download | `model_download_failed` | `error` | `The download of the AI search model failed: {error}` |
| a downloaded file whose size or SHA-256 differs from the pinned value | `model_checksum_mismatch` | `file` | `The downloaded file {file} is not the expected one: nothing was installed` |
| not enough free space for the download, with a 5 percent margin | `model_not_enough_disk_space` | `needed`, `available` (bytes, plain digits) | `Not enough disk space to install the AI search model: {needed} needed, {available} available` |
| installed files missing, of the wrong size or checksum, or unparsable | `model_unreadable` | | `The AI search model cannot be read: download it again in Settings` |

Search warnings of the meaning search (`SearchResponse.warnings`):

| Situation | code | params | Message |
|---|---|---|---|
| vectors missing for part of the mailbox | `semantic_index_incomplete` | `done`, `total` (plain digits) | `AI search covers {done} of {total} messages for now` |
| no free text to compare (the query is only operators, or empty) | `semantic_query_empty` | | `AI search needs words to compare: the query was searched by keywords only` |

## Update check (v0.12), `AppError::Coded` of kind `other`

Optional update check (`src-tauri/src/update.rs`, spec
`docs/superpowers/specs/2026-12-07-update-check-design.md`). `reason` is a short English text for
the log; the UI shows its own sentence and never the reason.

| Situation | code | params | Message |
|---|---|---|---|
| network failure, HTTP status other than 200, redirect outside the allowlist, body over 64 KiB, invalid `latest.json`, or a release `url` outside the repository | `update_check_failed` | `reason` | `The update check failed: {reason}` |

## Chat, `AppError::Coded` of kind `other`

Chat with a local model (`src-tauri/src/chat/`). `reason` is the English text of Ollama.

| Situation | code | params | Message |
|---|---|---|---|
| nothing answers on the local port of Ollama | `ollama_unreachable` |  | `Ollama does not answer: start it and try again` |
| question to a model that is not installed, or that Ollama would run on its servers | `chat_model_missing` | `model` | `The model {model} is not installed on this computer` |
| the model does not support tools | `chat_model_no_tools` | `model` | `The model {model} cannot search the mail: choose another one` |
| second question, or second download, before the end of the first | `chat_busy` |  | `An answer or a download is already in progress` |
| any other error answered by Ollama | `chat_failed` | `reason` | `The model could not answer: {reason}` |
| the answer of the model stopped, was empty or made no sense (the cause is in the log) | `chat_no_answer` | | `The model gave no usable answer` |
| the download of a model, or of Ollama, stopped (what was downloaded is kept) | `chat_download_failed` | `reason` | `The download of the chat model stopped: {reason}` |
| the Ollama that Ibidem installed cannot be unpacked or does not start | `chat_engine_failed` | `reason` | `Ollama could not start: {reason}` |
| not enough free space for the model, and for Ollama when it is missing | `chat_no_space` | `needed`, `available` | `Not enough disk space for the chat model: {needed} needed, {available} available` |

## Dictation, `AppError::Coded` of kind `other`

Dictation of a question (`src-tauri/src/dictation/`). `reason` is an English text; `needed` and
`available` are sizes in bytes.

| Situation | code | params | Message |
|---|---|---|---|
| dictation started before the download of its model | `dictation_model_missing` |  | `The dictation model is not installed on this computer` |
| second dictation, or second download, before the end of the first | `dictation_busy` |  | `A dictation or its download is already in progress` |
| the download failed, or a file is not the expected one | `dictation_download_failed` | `reason` | `The download of the dictation model failed: {reason}` |
| not enough room for the model | `dictation_not_enough_disk_space` | `needed`, `available` | `Not enough disk space to install the dictation model: {needed} needed, {available} available` |
| any other failure of the microphone or of the recognition | `dictation_failed` | `reason` | `The dictation failed: {reason}` |
| no input device | `microphone_missing` |  | `No microphone was found` |
| the system refuses the microphone to the app | `microphone_denied` |  | `The app is not allowed to use the microphone` |

## Native menus

Localised at runtime through `locale::current` (`src-tauri/src/locale.rs`, single resolution
point): the `language` setting wins; `system` follows the system locale (`sys-locale`): French when
it starts with `fr`, English otherwise. `set_settings` rebuilds the menu immediately. Both tables
live in `src-tauri/src/lib.rs`. The native dialogs (File > Open, "Save attachment", risky
attachment confirmation in `src-tauri/src/commands/mod.rs`) follow the same language.
File menu items "Open…" / "Ouvrir…" (Cmd/Ctrl+O, filter "Mail files" / "Fichiers de messagerie" on
`mbox`, `mbx`, `eml`, `emlx`, and since v0.8 `zip`, `gz`) and "Open Folder…" / "Ouvrir un dossier…" (Cmd/Ctrl+Shift+O, folder
picker titled "Open a folder of messages" / "Ouvrir un dossier de messages").
Settings item: "Preferences…" / "Préférences…" (macOS application menu, Cmd+,), "Settings…" /
"Paramètres…" (File menu on Windows and Linux, Ctrl+,).
