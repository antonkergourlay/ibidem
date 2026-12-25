# Mbox Viewer: a complete command line (v0.10.0)

Date: 2026-12-06. Status: design, to be implemented in 0.10.0. No em dash in this document.
Complements the main spec (`2026-12-01-mbox-viewer-design.md`), the annotations spec, the MCP
spec, the local model spec (`2026-12-03-local-model-design.md`) and `docs/contracts.md`, sections
"Command line (v0.5.1)", "Surfaces (v0.6) / Command line", "Dynamic folders and export (v0.7) /
MCP and command line" and "Annotations coexistence".

This design was synthesised from three proposals (scripting first, safety first, user journeys
first) and two reviews. Section 3 lists every point where they disagreed and the decision taken.

## 1. Context

The command line of 0.9 reads only. It has 13 commands (`--list-mailboxes`, `--search`,
`--message`, `--thread`, `--labels`, `--tags-and-folders`, `--stats`, `--similar`,
`--attachment-text`, `--export`, `--search-all`, `--help`, `--version`). It reads the data folder
of the app through the read-only MCP catalog (`mcp::catalog`), never takes the instance lock and
never writes app data. `--export` writes one file outside the data folder.

The owner asked for a command line that can use every functional API of the GUI: open and
extract an archive according to search criteria, index, reindex, search, and so on. The GUI
exposes 48 Tauri commands (`lib.rs`, `generate_handler!`). Their engine is `AppState`
(`state.rs`, `state/semantic.rs`), which is already headless: it reports through the `Emitter`
and `SemanticEmitter` traits and runs its jobs on threads.

Three facts of the code decide the design.

- The app holds an exclusive lock on `<data_dir>/.lock` for its whole life
  (`state::instance::try_acquire`, `File::try_lock`). The registry (`mailboxes.json`) and the
  settings (`settings.json`) live in its memory and are rewritten from there (`persist`,
  `lock_settings`). A second process that wrote them would lose updates or see its entries
  vanish. Indexes, imports and the model folder are written by jobs of that same process.
- Annotations (`annotations/<id>.json`) are already safe across processes: every write is a
  transaction with an advisory lock, a reread and a BLAKE3 compare (`AnnotationStore::transact`).
  The MCP server writes tags and folders this way while the app runs.
- `tauri_plugin_single_instance` forwards the argv of a second app start to the running app
  (`on_second_instance`). It keeps file paths only, carries no reply and no exit code.

## 2. Goals and non-goals

Goals:

- Every functional GUI command has a command line equivalent. Commands that only make sense with
  a window (file pickers, "reveal in Finder", opening an attachment with its default application)
  are replaced by printing a path or writing a file. A test keeps this true for future commands.
- The owner's scenario works in one command, with the app open or closed:
  `mbox-viewer --extract takeout-001.zip takeout-002.zip --query "from:bank" --out ~/Exports`.
- Indexing, reindexing, bringing mailboxes up to date, removing them, tagging and filing by query,
  the settings, the MCP setup and the AI search model all work from a terminal and a script.
- Two processes can never corrupt the registry, the indexes, the imports, the settings or the
  model folder. A command that cannot run safely refuses with a dedicated exit code and changes
  nothing.
- Every result has a stable JSON shape, and a scheduled script can tell "busy", "not found",
  "job failed" and "interrupted" apart by exit code.

Non-goals:

- A control channel to the running app (requests that the app would execute and answer). The
  bare `mbox-viewer <path>` form keeps handing files to the running app.
- Cancelling a job of the app from another process.
- Interactive prompts. Confirmation is the `--yes` flag.
- Translated command line texts. Output stays English, as today.
- Exports above the caps of the contract (10,000 messages, 2 GiB per file). Splitting is an open
  question.
- A watch mode, a daemon, shell completion scripts, a parser crate.
- Meaning search inside the private workspace of `--extract` (it has no model).

## 3. Decisions on the points of disagreement

| Topic | Decision | Reason grounded in the code |
|---|---|---|
| Grammar shape | Flat: one command flag in `argv[1]` (`--add-tag`, never `--tag add`), positionals and options in any order. | Keeps the existing parser rule, its error vocabulary (`--x only applies to --a and --b`) and one lookup table. A sub-verb would collide with mailbox names. |
| Command names | GUI verbs: `--add-tag`, `--remove-tag`, `--add-to-folder`, `--remove-from-folder`, `--create-dynamic-folder`. The indexing command is `--index`. | Judges preferred GUI verbs. `--open` was rejected: it suggests a window, and the bare `mbox-viewer <path>` form already opens files in the window. `--index` says what the command does and waits for. |
| Option table | A table in `cli/spec.rs` drives the parser, `--help`, `--help <command>` and a coverage test. | Both judges grafted it. It stops the help, the parser and the contract from drifting. |
| Busy app | Exclusive commands refuse with exit 5 and change nothing. No forwarding. | The single-instance channel is one-way and keeps paths only: no result, no progress, no exit code. A real request channel would be a new local attack surface. |
| Waiting for the lock | `--wait <duration>` (1 s to 7 days). A helper thread blocks on `File::lock`, the main thread waits on a channel with that deadline. | Bounded, because Windows has no `timeout(1)`. Event-driven, with no polling. One option with a required value fits the grammar (an optional value would not). |
| Lock probes | Read and annotation commands never open, probe or create `.lock`. | A probe (`try_lock` then unlock) can make an app that starts at that instant fail its own `try_lock` in `lib.rs` setup and exit. |
| Owner note | `<data_dir>/.lock-owner.json`, written by every holder, read only after a failed `try_lock`, informational only. | `LockFileEx` makes the locked `.lock` unreadable on Windows. A note left by a killed process can be stale, so no decision depends on it. |
| Migration | Exclusive sessions run `migrate_data_dir` with the legacy folders, exactly like app setup. | `migrate_data_dir` returns as soon as `mailboxes.json` exists (`state.rs`). A first CLI `--index` that skipped it would hide the legacy registry, indexes and annotations from the app for good. |
| Completion | An activity counter in `AppState` (RAII guards on every job thread) with `wait_idle` and `cancel_all`. | Events cannot tell completion: `set_semantic` emits only when the info changes, a reused index emits nothing, and folder checks run on their own thread. |
| Signals | The `signal` feature of the existing `tokio` dependency. First signal cancels cleanly, second exits at once. Exit 130 (SIGINT), 143 (SIGTERM), 129 (SIGHUP). | No new crate (`signal-hook-registry` is already in `Cargo.lock`), less `unsafe` than hand-written `sigwait` and `SetConsoleCtrlHandler`. UNIX codes are what scripts and `timeout(1)` expect. Correctness never depends on the graceful path. |
| Failed jobs | New exit 6, with the JSON result still printed on stdout. | Scripts must tell "not found" (exit 1, nothing done) from "the job ran and failed". |
| Destructive commands | `--yes` is required by `--remove`, `--delete-tag`, `--delete-folder`, `--uninstall-model` and `--regenerate-mcp-token`. Without it the command exits 2 and says what would be lost. | A unique-prefix mailbox name can match the wrong mailbox in a script. `--remove` loses the index and the MCP sharing of the mailbox; the others lose data or break MCP clients. |
| Bulk changes | `--dry-run` on every bulk command; a bulk change is one annotations transaction; a query is capped at 500,000 (`FOLDER_ADD_CAP`). | Same cap as the app. `--dry-run` prints the count and writes nothing. |
| Unknown tags | `--add-tag` refuses a tag that does not exist (exit 1). `--create-tag` is idempotent. | A typo must never create a tag. Same rule as the MCP `set_message_tags` tool. |
| Model fallback | `--install-model --allow-fallback` gives consent up front, and the retry happens in the same process. | `InstallSlot.fallback_available` lives in memory only and `install_model(true)` is refused unless a failure of the same process set it (`semantic.rs`). |
| Model removal | Rename the model folder first, then delete it. | On Windows a model mapped by another process (an MCP server, a read command) would leave a half-deleted folder. A failed rename changes nothing. |
| Opening a zip | Every `.zip` goes through `open_archives` (all mailbox entries, split parts joined) unless `--entry` names one entry. | `open_mailbox_entry(path, None)` returns `archive_entry_required` for a zip with several entries, the common Takeout case. |
| Nightly updates | `--update [<mailbox>...]` reports one action per mailbox; folder sources are checked synchronously. | The background `schedule_source_check` thread would be killed with the process. |
| `--extract` | Private, locked work folder; reuse of an already registered ready index; one export per resulting mailbox; folder deleted at the end; dead work folders swept by taking their lock. | Works with the app open, leaves no trace in the user's library, never guesses with age heuristics. |
| Splitting exports | Not in 0.10.0. | Beyond GUI parity; it would change the export caps of the contract. Open question. |
| `--paths` | No "in use" field. | It would need a lock probe or trust in a stale note. |
| Busy dialog strings | In Rust (`src-tauri/src/busy.rs`), English and French, not in `docs/messages.md`. | The dialog is native and shown before any window exists: no frontend ever renders it. |
| Settings changes | `--set-settings` with named options; `--share` and `--unshare` as their own commands. | Key and value pairs as positionals would break the "any order" rule. |
| Token output | `--settings` prints `mcp.token` as `null` with `mcp.token_set`; only `--mcp-config` prints the token. | The token is a secret; `--mcp-config` exists to copy it. |
| Mailbox by path | After exact id and exact name, an argument that names an existing file or folder resolves to the registered mailbox with that source (or archive part). Prefix matching comes last. | A script can reuse the path it indexed. Names containing `/` still resolve first. |
| Documentation | A new site section `command-line` with seven pages per language; `about/command-line` stays as a short landing page. | Keeps the URL used by the README and the home pages without a redirect feature in `build-docs.cjs`. |

## 4. Command classes and concurrency

### 4.1 Classes

Every command belongs to exactly one class. The class, not the command, decides what happens when
the app runs.

| Class | Writes | Instance lock | App open |
|---|---|---|---|
| **I** info | nothing, reads no data | never touched | works |
| **R** read | nothing in the data folder; at most one file outside it (`--out`) | never touched, not even probed | works; a mailbox being indexed answers `mailbox_not_ready` |
| **A** annotations | only `annotations/<id>.json`, through the transaction protocol | never touched | works; the app shows the change at its next read |
| **X** exclusive | registry, indexes, imports, settings, model folder, vector stores | taken for the whole process | refused, exit 5, nothing changed; `--wait` waits |
| **P** private | a private work folder only, plus the export file | the private folder's own lock | works |

### 4.2 Who writes what

| Path | Writer | Why a second writer corrupts it | Rule |
|---|---|---|---|
| `.lock` | the holder | n/a | X takes it; I, R and A never open it |
| `mailboxes.json` | the holder, from its in-memory map | the holder rewrites its map later: a foreign entry vanishes and its index becomes an orphan that `cleanup_orphan_indexes` deletes | X only |
| `indexes/<id>/`, `<id>.staging`, `imports/` | indexing jobs of the holder | two builders race on staging and promotion | X only |
| `settings.json` | the holder, whole-file writes from memory | lost update: the holder reverts a foreign change at its next write, MCP policy included | X only |
| `models/`, `vectors.bin` | install thread, embedding worker of the holder | install slot and mapped model live in memory | X only |
| `annotations/<id>.json` | app, MCP server, CLI | safe by design (lock, reread, BLAKE3, atomic write) | A and X |
| `.lock-owner.json` | the holder | informational | written after locking, removed at a clean exit |

### 4.3 Lock protocol of an exclusive session

1. Resolve the folders (`mcp::paths::Dirs`, debug `--data-dir`) and attach the parent console.
2. Call `instance::try_acquire(data_dir, &owner)`. On `Busy`, return `CliError::Busy` (exit 5)
   with the note read after the failed `try_lock`. With `--wait <duration>`, print
   `mbox-viewer: waiting for <holder> to release the data folder…` on stderr, then wait as in
   section 3. A signal during that wait exits with its code at once: nothing was started.
3. The guard writes `.lock-owner.json` atomically: `{ "kind": "app" | "command_line", "pid",
   "command": "--reindex", "started_at": <unix seconds>, "version" }`.
4. Unless `--data-dir` is given, run `state::migrate_data_dir(&mcp::paths::legacy_data_dirs(),
   data_dir)`.
5. Build `AppState::load_headless(data_dir)`, install the reporter as status and semantic
   emitter, then run `cleanup_orphan_indexes()` (safe: the lock is held and no job runs). The
   session never runs `cleanup_temp` (shared attachment folder of the app) or
   `check_folder_sources`.
6. Do the work, then `AppState::shutdown()` (cancel nothing that is still wanted, wait until
   idle), drop the state, remove the owner note, close the lock file, and only then write stdout.
   A slow pipe reader can therefore never keep the app from starting. A `Drop` guard runs the same
   cleanup after an early return.

### 4.4 Read and annotation commands

They keep the 0.9 guarantee: no lock, no probe, no registry or settings write, no audit line.
After a killed exclusive command, `status_of` may report `indexing` (a staging folder exists)
until the next exclusive command or app start removes it. That is accepted.

### 4.5 Annotation writes

Class A commands never build an `AppState`. They use the MCP write path:

- `catalog::ReadyMailbox::open` for the index (required whenever message keys or a query are
  involved; tag and folder definitions alone also need it, because the mailbox must be ready to
  be resolved, as in the app).
- `AnnotationStore::load_read_only`: a missing file reads as empty, a corrupt or unknown-version
  file is refused (exit 1) and never set aside, legacy keys are not migrated. Repairing is the
  app's job.
- A `WriteCheck` that rereads `mailboxes.json` under the annotations lock and refuses when the
  mailbox is gone, so a CLI write can never recreate the annotations of a removed mailbox. There
  is no MCP policy check: the local user runs the command.
- Bulk keys are computed from the index outside the lock (`keys_for_ids`, `keys_matching`) and
  written in one transaction. Keys derive from message content, so they stay valid if the app
  swaps a rebuilt index in between.
- Dynamic folders are refreshed by the command line (`refresh_dynamic_folders` with the catalog
  index as `QueryRunner`). The generation recorded is the one of the index it opened, which is
  the app's generation. If the app later swaps a new index in, the folder simply becomes stale
  and is refreshed again. The contract sentence "refreshed only by the app" becomes "never
  refreshed by the MCP server".
- Names follow the app rules (`annotations::validate_name`); there is no MCP list cap.

### 4.6 Private workspace

`--extract` creates `mbox-viewer-extract-<random>` under the system temporary folder or under
`--work-dir`, with mode 0700 on Unix, and takes that folder's own `.lock`. It never opens the
user's data folder for writing. At start it sweeps sibling `mbox-viewer-extract-*` folders whose
lock it can take, which means their owner is dead. At the end the folder is deleted, after the
private state and every index handle are dropped (Windows cannot delete mapped files).

### 4.7 App side

- Setup takes the lock through `instance::try_acquire` with an `app` owner, which writes the note.
- When the lock is held, the app no longer exits silently (today: a log line, invisible after a
  double click). It skips the main window and shows a native message with the non-blocking
  `dialog().message(..).show(callback)`; the callback exits with code 1. The text is in English
  or French (`locale::resolve` on the stored language setting). With a command line owner it
  reads: "Mbox Viewer cannot open its data folder because the command `mbox-viewer --index`
  (process 5151, started at 14:02) is using it. Wait for it to finish or stop it, then open Mbox
  Viewer again." Without a note it says that another Mbox Viewer process is using the folder.

## 5. Grammar

### 5.1 Rules

1. The command flag is `argv[1]`. Positionals and options follow in any order, `--` ends the
   options, `--name value` and `--name=value` are both accepted. An option given twice, an
   option of another command and two commands are usage errors, as today. Numbers outside their
   range are refused, not clamped.
2. Naming: a noun shows (`--settings`, `--model-status`, `--count`); a verb changes, verb first
   (`--index`, `--create-tag`). `delete` destroys an object; `remove` takes something off
   something else (`--remove-tag` takes a tag off messages; `--remove` forgets a mailbox).
3. `<mailbox>` comes first, then the objects (tag, folder, id, index). Free query text is
   positional only for `--search`, `--search-all`, `--stats` and `--count`, where it ends the
   line. Elsewhere the query is `--query`.
4. Shared selection of `--export` and of the bulk commands (`--add-tag`, `--remove-tag`,
   `--add-to-folder`, `--remove-from-folder`): exactly one of `--query <q>`, `--ids <id,id,...>`,
   `--ids -` (ids read from stdin, separated by commas, spaces or newlines, at most 16 MiB) and
   `--folder <id or name>`. `--export` keeps its cap of 10,000 ids; the bulk commands accept up
   to 500,000.
5. Mailbox resolution: exact id, then exact name (NFC, lowercase), then, when the argument names
   an existing file or folder, the registered mailbox whose canonical source path or one of whose
   `archive_parts` matches it, then a unique name prefix. Several matches give exit 2 with the
   candidates listed (a zip that holds several mailboxes is such a case).
6. Tags and folders resolve by id or by name, case-insensitive (`tag_by_ref`, `folder_by_ref`).
   `--color` takes 0 to 15 or a palette name (`mcp::params::COLOR_NAMES`). Without `--color`,
   a new tag gets the colour `tag count modulo 16`.
7. Global options: `--json` everywhere; `--progress text|json|none` (default `text`) on X and P
   commands; `--wait <duration>` (`30s`, `90m`, `8h`, `7d`; 1 s to 7 days) on X commands;
   `--no-embed` on `--index`, `--update`, `--reindex`, `--install-model` and `--reinstall-model`;
   `--dry-run` on the four bulk commands; `--yes` on the five destructive commands and on
   `--set-settings` (to replace an unreadable `settings.json`). `--data-dir` stays debug-only.
8. `--help` lists the commands in groups (Read, Mailboxes, Extract, Tags and folders, Settings
   and MCP, AI search model, Info). `--help <command>` (with or without the leading `--`) prints
   its usage, options, class ("works while the app is open" or "needs the app to be closed"),
   JSON shape and exit codes. All of it comes from `cli/spec.rs`.

### 5.2 Commands

Existing commands keep their behaviour. New commands (35) are marked with their class.

| Command | Positionals | Options | Class |
|---|---|---|---|
| `--list-archive` | `<zip>` | `--json` | R (no data folder) |
| `--count` | `<mailbox> [<query>...]` | `--json` | R |
| `--raw` | `<mailbox> <id>` | `--out <file>`, `--overwrite`, `--json` | R |
| `--save-attachment` | `<mailbox> <id> <index>` | `--out <folder>` or `--out -` (required), `--file-name`, `--overwrite`, `--json` | R |
| `--suggest-senders` | `<mailbox> <prefix>` | `--json` | R |
| `--index` | `<path>...` | `--entry <name>` (one zip only), `--no-embed`, `--wait`, `--progress`, `--json` | X |
| `--update` | `[<mailbox>...]` (none: every mailbox) | `--no-embed`, `--wait`, `--progress`, `--json` | X |
| `--reindex` | `<mailbox>...` | `--no-embed`, `--wait`, `--progress`, `--json` | X |
| `--remove` | `<mailbox>...` | `--yes`, `--wait`, `--json` | X |
| `--embed` | `[<mailbox>...]` (none: every ready mailbox) | `--wait`, `--progress`, `--json` | X |
| `--extract` | `<path>...` | `--out <folder>` (required), `--query <q>` (default: every message), `--entry`, `--format`, `--file-name`, `--overwrite`, `--work-dir <folder>`, `--progress`, `--json` | P |
| `--create-tag` | `<mailbox> <name>` | `--color`, `--json` | A |
| `--update-tag` | `<mailbox> <tag>` | `--name`, `--color` (at least one), `--json` | A |
| `--delete-tag` | `<mailbox> <tag>` | `--yes`, `--json` | A |
| `--add-tag` | `<mailbox> <tag>...` | selection, `--dry-run`, `--json` | A |
| `--remove-tag` | `<mailbox> <tag>...` | selection, `--dry-run`, `--json` | A |
| `--create-folder` | `<mailbox> <name>` | `--query <q>` (records the query and files its current matches), `--json` | A |
| `--create-dynamic-folder` | `<mailbox> <name>` | `--query <q>` (required), `--json` | A |
| `--rename-folder` | `<mailbox> <folder> <new name>` | `--json` | A |
| `--delete-folder` | `<mailbox> <folder>` | `--yes`, `--json` | A |
| `--add-to-folder` | `<mailbox> <folder>` | selection, `--dry-run`, `--json` | A |
| `--remove-from-folder` | `<mailbox> <folder>` | selection, `--dry-run`, `--json` | A |
| `--set-folder-query` | `<mailbox> <folder>` | `--query <q>` (required), `--json` | A |
| `--refresh-folders` | `<mailbox> [<folder>...]` (none: the stale ones) | `--json` | A |
| `--paths` | | `--json` | I |
| `--settings` | | `--json` | R |
| `--set-settings` | | `--language system\|en\|fr`, `--mcp on\|off`, `--mcp-writes on\|off`, `--mcp-export-dir <folder>\|none`, `--model-prompt ask\|never` (at least one), `--yes`, `--wait`, `--json` | X |
| `--share`, `--unshare` | `<mailbox>...` | `--wait`, `--json` | X |
| `--regenerate-mcp-token` | | `--yes`, `--wait`, `--json` | X |
| `--mcp-config` | | `--json` | R |
| `--model-status` | | `--json` | R |
| `--install-model` | | `--allow-fallback`, `--no-embed`, `--wait`, `--progress`, `--json` | X |
| `--reinstall-model` | | `--no-embed`, `--wait`, `--progress`, `--json` | X |
| `--uninstall-model` | | `--yes`, `--wait`, `--json` | X |

`--help` gains the optional `<command>` positional; `--version` is unchanged.

### 5.3 GUI coverage

| GUI command | Command line |
|---|---|
| `open_mailbox`, `open_messages`, `open_archives` | `--index` (`--entry` for one zip entry) |
| `list_archive` | `--list-archive` |
| `list_mailboxes`, `search`, `get_statistics`, `search_similar`, `get_message`, `get_annotations`, `export_messages_to_file` | existing `--list-mailboxes`, `--search`, `--stats`, `--similar`, `--message`, `--tags-and-folders`, `--export` |
| `remove_mailbox`, `reindex_mailbox` | `--remove`, `--reindex` (and `--update` for "only what changed") |
| `cancel_indexing`, `cancel_model_install`, `cancel_embedding` | Ctrl-C or SIGTERM of the command that runs the job, and `--no-embed`; an app job cannot be cancelled from outside |
| `get_raw_message`, `suggest_senders`, `preview_query_count` | `--raw`, `--suggest-senders`, `--count` |
| `save_attachment` | `--save-attachment` |
| `open_attachment` | excluded (default application): `--save-attachment`, then `open`, `xdg-open` or `start` |
| `create_tag`, `update_tag`, `delete_tag`, `set_message_tags` | `--create-tag`, `--update-tag`, `--delete-tag`, `--add-tag` and `--remove-tag` |
| `create_folder`, `rename_folder`, `delete_folder` | `--create-folder`, `--rename-folder`, `--delete-folder` |
| `add_to_folder`, `add_search_to_folder`, `remove_from_folder` | `--add-to-folder` (`--ids` or `--query`), `--remove-from-folder` |
| `create_dynamic_folder`, `set_folder_query` | `--create-dynamic-folder`, `--set-folder-query` |
| `refresh_dynamic_folder`, `sync_dynamic_folders` | `--refresh-folders` with and without folders |
| `pick_export_path`, `reveal_exported_file` | excluded (dialogs): `--out` and `--file-name` choose the file; the path is printed |
| `get_settings`, `set_settings`, `set_model_prompt` | `--settings`, `--set-settings`, `--share`, `--unshare` (the "Not now" snooze of the prompt is window-only) |
| `regenerate_mcp_token`, `mcp_config_snippets` | `--regenerate-mcp-token`, `--mcp-config` |
| `export_mcp_bundle` | existing early flag `--export-mcpb <path>` |
| `reveal_mcp_audit_log` | excluded (Finder): `--paths` prints the audit log path |
| `get_model_status`, `install_model`, `reinstall_model`, `uninstall_model` | `--model-status`, `--install-model`, `--reinstall-model`, `--uninstall-model` |

`cli::spec::GUI_COVERAGE` holds one entry per Tauri command, `Cli("--index")` or
`Excluded("window only: native dialog")`. A unit test parses `generate_handler!` in `lib.rs` and
fails when a command has no entry or an entry names a flag that does not exist.

### 5.4 Scenarios

```sh
# Extract the matching messages of a Takeout export, app open or closed, no trace left:
mbox-viewer --extract takeout-001.zip takeout-002.zip --query 'from:bank after:2024/01/01' \
  --out ~/Exports --format eml_zip
# Keep the archive in the library, then search and export by path:
mbox-viewer --index ~/Downloads/takeout-001.zip ~/Downloads/takeout-002.zip
mbox-viewer --count ~/Downloads/takeout-001.zip 'from:bank'
mbox-viewer --export ~/Downloads/takeout-001.zip --query 'from:bank' --out ~/Exports
# Tag and file by query, with a dry run first:
mbox-viewer --create-tag "All mail" urgent --color red
mbox-viewer --add-tag "All mail" urgent --query 'from:boss has:attachment' --dry-run
mbox-viewer --add-tag "All mail" urgent --query 'from:boss has:attachment'
mbox-viewer --create-dynamic-folder "All mail" Invoices --query 'subject:invoice has:attachment'
# Compose:
mbox-viewer --similar "All mail" 1834217 --json | jq -r '.items[].id' \
  | mbox-viewer --add-to-folder "All mail" Related --ids -
# Nightly job (cron), waiting up to 6 hours for the app to close:
mbox-viewer --update --progress none --wait 6h --json > update.json
# Headless machine:
mbox-viewer --install-model --allow-fallback
mbox-viewer --set-settings --mcp on --mcp-writes on && mbox-viewer --share "All mail" Work
mbox-viewer --mcp-config
```

## 6. Process model

### 6.1 Headless state

- `AppState::load_headless(data_dir)` restores the settings and the registry like `load`, then
  reconciles the recorded model state with the disk (`semantic_reconcile`, the first half of
  `semantic_startup`), and queues no embedding job. `AppState::load` keeps calling both halves.
- `AppState::set_auto_embedding(bool)` (default true) gates `semantic_after_ready` and the
  `queue_all_ready` that ends a model install. `--no-embed` sets it to false.
- `AppState::queue_embedding(id)` and `queue_missing_embeddings()` serve `--embed`
  (`model_not_installed` when there is no model).
- `AppState::check_source_now(id, emitter)` compares the source with the signature of its index
  synchronously (a folder is walked on the calling thread, cancellable by `cancel_all`). Changed,
  or status `stale`, `error` or `cancelled` with the source present: a reindex starts. Gone:
  `missing`. It returns `SourceCheck::{Unchanged, Reindexing, Missing}`.

### 6.2 Activity counter

`AppState` gains `Activity` (a `Mutex<usize>` and a `Condvar`) and an `ActivityGuard` that
increments on creation and decrements on drop. A guard is moved into every thread the state
spawns: indexing jobs (`start_job`), source checks (`schedule_source_check`), the model install
(`install_model`), and the embedding worker while its queue is not empty or a job runs. The
handover is ordered so that the counter never touches zero between two linked jobs: the
embedding guard is taken in `enqueue` before the indexing thread drops its guard, and the install
thread queues the mailboxes before it ends.

- `wait_idle(deadline: Option<Instant>) -> bool` blocks until the counter is zero (`false` when
  the deadline passed; the command line passes `None`, tests pass a deadline).
- `cancel_all()` signals every cancel token: indexing jobs, source checks,
  `cancel_all_embedding`, `cancel_model_install`. It is sticky and non-blocking: it returns
  without waiting (the signal thread can call it), and work registered after it starts already
  cancelled (a model install is refused).
- `shutdown()` is `cancel_all` then `wait_idle(None)` for an interrupted session, and
  `wait_idle(None)` alone for a finished one (nothing left to cancel).

### 6.3 Session

`cli::session::Session` wraps the lock guard, the state, the reporter and the interrupt handler.
`Session::exclusive` follows section 4.3. `Session::private` follows section 4.6 with
`AppState::new(work_dir)` (never `load`: the folder is empty). `wait()` returns
`Waited::Idle` or `Waited::Interrupted(signal)`. After `Idle`, the caller reads `state.list()` for
its targets and decides the result; it never infers completion from events.

### 6.4 Progress

`cli::progress::Reporter` implements `Emitter` and `SemanticEmitter`. It keeps the latest
`MailboxInfo` per mailbox and the latest `ModelStatus`, and writes progress to stderr:

- `text` with stderr on a terminal (`std::io::IsTerminal`): one line rewritten with `\r` and
  padding, at most 10 times a second, for example `Indexing "Takeout" (extracting): 1.1 GB of
  4.7 GB, 24%`, `Downloading the AI search model: 49.6 MB of 142.1 MB (34%)` (binary units), `Preparing "Takeout"
  for AI search: 120,000 of 480,000 messages`.
- `text` otherwise: one line per phase change and per 10 percent step, prefixed `mbox-viewer: `.
- `json`: one line per event, `{"event":"indexing-progress"|"mailbox-updated"|"model-status"|
  "embedding-progress","payload":<the Tauri event payload>}`.
- `none`: nothing.

Throttling happens inside the callbacks with an injectable clock. There is no timer thread.

### 6.5 Signals

Installed by X and P sessions only (R and A commands keep the default behaviour: their writes
are atomic). A thread named `cli-signals` runs a current-thread tokio runtime on
`tokio::signal::ctrl_c()`, plus SIGTERM and SIGHUP on Unix and Ctrl-Break and Ctrl-Close on
Windows. This needs only the `signal` feature on the existing `tokio` dependency.

- During `--wait`, a signal exits at once with its code: nothing has started.
- After the lock is taken, the first signal records the signal, calls `state.cancel_all()` and
  prints `mbox-viewer: cancelling, press Ctrl-C again to stop at once`. The session waits for
  idle, finishes cleanly and exits with 130, 143 or 129. Stdout stays empty; stderr says what was
  cancelled.
- The second signal calls `std::process::exit` with the same code. Staging folders are removed by
  the next exclusive session or app start, a partial model download is resumed later, and the
  vector store is append-only.

Correctness never depends on this path: a SIGKILL, a power loss or a Task Scheduler stop leaves a
state that the next lock holder repairs.

### 6.6 `--index`

- Paths are grouped like `AppState::open_paths`, with one change. All `.zip` paths go to
  `open_archives` together (every mailbox entry, split parts joined), unless `--entry` is given,
  which requires exactly one zip and calls `open_mailbox_entry`. Two or more `.eml` or `.emlx`
  files become one mailbox (`open_messages`). Every other path goes to `open_mailbox`.
- A path already registered and unchanged is reported `unchanged`. A changed file is reindexed by
  `open_source`. A folder source is checked by `check_source_now` instead of the background check.
- A path that cannot be opened does not stop the others. The command always waits for idle.
- The action of each target is computed from `state.list()` before and after: new id →
  `indexed`; `indexed_at` changed → `reindexed`; unchanged → `unchanged`; final status `error` →
  `failed`, `missing` → `missing`, `cancelled` → `cancelled`.

### 6.7 `--update` and `--reindex`

`--update` calls `check_source_now` on every target (none given: every registered mailbox),
waits, and reports `unchanged`, `reindexed`, `missing` or `failed`. `--reindex` calls `reindex`
on every target. When a rebuilt index could not replace the previous one (Windows, files in use
by another process), `indexed_at` does not change: the action is `unchanged` and stderr says
`the rebuilt index of "<name>" could not replace the previous one because another program uses
its files; run --reindex again later`.

### 6.8 Model commands

- `--install-model` calls `install_model(false)` and waits. If it ends `failed` with
  `fallback_available` and `--allow-fallback` was given, it calls `install_model(true)` in the
  same process and waits again. Without `--allow-fallback`, the error text names the option.
  After the install, ready mailboxes are prepared for AI search unless `--no-embed`.
- `--reinstall-model` and `--uninstall-model --yes` call the state methods. Removal renames the
  model folder to `models.removing-<random>` and then deletes it (`model::install::remove_all`,
  `remove_installed`). A failed rename returns the error and changes nothing.
- `--model-status` (R) uses `state::semantic::model_status_readonly(data_dir)`: `installed` when
  the model files are present, `failed` when the settings say installed but the files are gone,
  `not_installed` otherwise. It never reports a download of another process.

### 6.9 `--extract`

1. Resolve each path. When every path resolves (rule 5 of section 5.1) to registered mailboxes
   that are `ready` in the user's data folder, export from those indexes through the read-only
   catalog and index nothing (`indexed: false`).
2. Otherwise open a private session, sweep dead work folders, open the paths with the rules of
   `--index`, wait, and export every resulting mailbox through the `--export` code path
   (`cli::export_mailbox`): one file per mailbox, named `<mailbox name> export` unless
   `--file-name` is given, which is a usage error when there are several mailboxes. The export
   destination is also checked against the user's registry, so `--out` can never overwrite a
   registered mailbox file.
3. The caps stay at 10,000 messages and 2 GiB per file: `export_too_many` tells the user to
   narrow the query. `not_enough_disk_space` adds `use --work-dir to extract on another disk`.
4. Finish: drop every index handle and the state, release the private lock, delete the folder,
   then print. On a failure or an interruption the folder is deleted too.

## 7. Output

### 7.1 JSON rule

A command with an MCP twin prints the MCP tool's JSON, as today. Otherwise it prints the Tauri
return type of `docs/contracts.md` and `src/api/types.ts`, wrapped in an object when it is a
list. Mailbox objects are always the `list_mailboxes` item (`tools::mailbox_item`), rebuilt from
the registry after the work, so one `jq` filter works on `--list-mailboxes`, `--index` and
`--update`. CLI-only shapes are defined in the contract.

| Command | `--json` |
|---|---|
| `--index`, `--update`, `--reindex`, `--embed`, `--remove` | `{ results: [ { input, action, mailbox: <list_mailboxes item> \| null, messages?, errors?, status_reason?, error?: { code, message, params } } ] }`; `action` is `indexed`, `reindexed`, `unchanged`, `prepared`, `removed`, `failed`, `missing` or `cancelled` |
| `--extract` | `{ indexed: bool, sources: [<list_mailboxes item>], exports: [<export_messages result>] }` |
| `--list-archive` | `ArchiveListing` |
| `--count` | `QueryCount { total, warnings? }` |
| `--raw` | `{ id, size, raw }` (lossy UTF-8, like `get_raw_message`) |
| `--save-attachment` | the MCP `save_attachment` result; with `--out -` the bytes go to stdout and `--json` is refused |
| `--suggest-senders` | `{ suggestions: [Suggestion] }` |
| `--create-tag`, `--create-folder` | the MCP results `{ tag, created }` and `{ folder, created }`; `--create-folder --query` adds `added` |
| `--update-tag`, `--delete-tag`, `--rename-folder`, `--delete-folder` | `{ tag }` or `{ folder }` (the `list_tags_and_folders` item), with `deleted: true` for deletions |
| `--add-tag`, `--remove-tag`, `--add-to-folder`, `--remove-from-folder` | the MCP `{ updated, unknown_ids }` plus `matched`; with `--dry-run`, `{ matched, unknown_ids, dry_run: true }` |
| `--create-dynamic-folder`, `--set-folder-query` | `{ folder }` (the `list_tags_and_folders` folder item) |
| `--refresh-folders` | `{ folders: [folder item] }` |
| `--settings`, `--set-settings`, `--share`, `--unshare`, `--regenerate-mcp-token` | `Settings` with `mcp.token` always `null` and `mcp.token_set: bool` |
| `--mcp-config` | `McpConfigSnippets` (holds the token: that is its purpose) |
| `--model-status`, `--install-model`, `--reinstall-model`, `--uninstall-model` | `ModelStatus` |
| `--paths` | `{ data_dir, logs_dir, audit_log, settings_file, model_dir, executable }` |

### 7.2 Text

- Tables keep the house rules (header, two spaces, fixed columns, no colours). `--index`,
  `--update`, `--reindex` and `--embed` print `ACTION NAME STATUS MESSAGES ERRORS PATH`, then a
  sentence such as `Indexed 2 mailboxes (482,113 messages, 12 errors).`
- `--count` prints only the number, so `n=$(mbox-viewer --count ...)` works.
- `--raw` without `--out` writes the exact bytes to stdout. When stdout is a terminal, control
  characters other than tab and newline become `?` and stderr says so.
- A write prints one sentence, for example `Tagged 42 messages with "urgent".` or
  `42 messages match; nothing was changed (--dry-run).`
- Settings print `key  value` lines; the token line reads `mcp.token  set` or `not set`.

### 7.3 Idempotency

- Creating a tag or folder that exists returns `created: false` and exit 0. A dynamic folder with
  the same name and another query is a conflict (`folder_exists`, exit 1).
- Membership changes are idempotent. A query that matches nothing is a no-op with exit 0. When
  every given id is unknown, the command exits 1, as `--export` does.
- Deleting a missing tag or folder exits 1. `--uninstall-model` without a model exits 0.
- `--index` of an unchanged registered path is `unchanged`, exit 0.

## 8. Exit codes and error texts

| Code | Meaning |
|---|---|
| 0 | Success (also when the reader closes stdout early). |
| 1 | Not found or not ready (mailbox, message, tag, folder, model), an unreadable index, annotations file or mail file of a ready mailbox, or a coded refusal of the engine (`folder_cap`, `dynamic_folder_not_editable`, `export_too_many`, `model_not_installed`). Nothing was changed. |
| 2 | Usage error, ambiguous name, a validation code (`name_*`, `invalid_color`, `dynamic_folder_query_*`, `dynamic_folder_self_reference`, `dynamic_folder_cycle`, `invalid_export_dir`), or a missing `--yes`. |
| 3 | The data folder or `mailboxes.json` cannot be read. |
| 4 | The output cannot be written. |
| 5 (new) | Busy: the app or another command holds the data folder (after `--wait`, if given). Nothing was changed. |
| 6 (new) | A job ran and failed for at least one target (indexing `error`, `missing`, extraction, disk full, download, embedding). The JSON result is still printed on stdout and stderr has one line per failed target. |
| 129, 130, 143 (new) | Interrupted by SIGHUP, SIGINT (Ctrl-C, also on Windows) or SIGTERM. Jobs were cancelled cleanly; stdout is empty. |

Exit 6 is the only exception to "stdout stays empty on error". Coded engine errors print
`<code>: <message>` with the text of `docs/messages.md` (`CliError::App`). No new code enters
`docs/messages.md`: the busy, confirmation and interruption texts are plain CLI texts, like the
existing `CliError` texts.

Texts:

- App busy: `the data folder <path> is in use by Mbox Viewer (process 4242). --reindex changes the
  mailbox list and the indexes, so it runs only while the app is closed. Quit Mbox Viewer and run
  the command again, or add --wait <duration> to start as soon as it quits.` For `--index` it adds
  `To open the file in the running app instead, run: mbox-viewer "<path>"`.
- Command busy: `the data folder <path> is in use by the command "mbox-viewer --index" (process
  5151, started at 14:02). Wait for it to end, or add --wait <duration>.`
- Unknown holder: `the data folder <path> is in use by another Mbox Viewer process, probably the
  app. Quit it and run the command again, or add --wait <duration>.`
- Wait expired: `the data folder is still in use after waiting 6h, so nothing was changed.`
- Missing `--yes`: `--delete-tag would remove the tag "urgent" from 1,204 messages. Run the
  command again with --yes to confirm.`
- Interrupted: `interrupted: indexing of "Takeout" was cancelled. Its previous index is kept.`
  or `... It is marked cancelled: run --reindex to index it again.`

## 9. Code structure and shared signatures

### 9.1 Files

| File | Role | Owner package |
|---|---|---|
| `src-tauri/src/cli/args.rs` | complete grammar, typed `Command`, unit tests | foundation |
| `src-tauri/src/cli/spec.rs` (new) | command and option table, groups, help, `GUI_COVERAGE` | foundation |
| `src-tauri/src/cli/mod.rs` | dispatch, `CliError`, `Reply`, exit codes, shared helpers, module doc | foundation |
| `src-tauri/src/cli/render.rs` | generic table helpers | foundation |
| `src-tauri/src/cli/session.rs`, `progress.rs`, `signals.rs` (new) | headless session | foundation |
| `src-tauri/src/state.rs`, `state/semantic.rs`, `state/instance.rs` (new) | engine hooks, lock and owner note | foundation |
| `src-tauri/src/annotations.rs` | shared helpers moved from `state.rs` | foundation |
| `src-tauri/src/mcp/paths.rs` | `LEGACY_IDENTIFIER`, `legacy_data_dirs` | foundation |
| `src-tauri/src/model/install.rs` | rename-first removal | foundation |
| `src-tauri/Cargo.toml` | `signal` feature of `tokio` | foundation |
| `src-tauri/tests/common/mod.rs` (new), `tests/cli.rs` | shared harness | foundation |
| `src-tauri/src/cli/read.rs` (new) | `--count`, `--raw`, `--save-attachment`, `--suggest-senders`, `--list-archive` | read |
| `src-tauri/src/cli/mailboxes.rs` (new) | `--index`, `--update`, `--reindex`, `--remove`, `--embed` | mailboxes |
| `src-tauri/src/cli/extract.rs` (new) | `--extract` | extract |
| `src-tauri/src/cli/annotate.rs` (new) | the 13 tag and folder commands | annotate |
| `src-tauri/src/cli/admin.rs` (new) | `--paths`, settings, MCP and model commands | admin |
| `src-tauri/src/busy.rs` (new), `src-tauri/src/lib.rs` | app owner note and busy dialog | app-busy |

`main.rs` keeps its dispatch; only its comment changes (foundation).

### 9.2 Signatures fixed by the foundation

```rust
// cli/args.rs
pub enum Command {
    Help { topic: Option<String> }, Version,
    ListMailboxes, Search { .. }, Message { .. }, Thread { .. }, Labels { .. },
    TagsAndFolders { .. }, Stats { .. }, Similar { .. }, AttachmentText { .. },
    Export { .. }, SearchAll { .. },              // unchanged fields
    Read(ReadCmd), Mailboxes(MailboxesCmd), Extract(ExtractCmd),
    Annotate(AnnotateCmd), Admin(AdminCmd),
}
pub enum Progress { Text, Json, None }
pub struct Invocation {
    pub command: Command, pub json: bool, pub data_dir: Option<PathBuf>,
    pub progress: Progress, pub wait: Option<std::time::Duration>,
}
pub enum OutTarget { Dir(PathBuf), Stdout }
pub enum BulkSelection { Query(String), Ids(Vec<u64>), IdsFromStdin, Folder(String) }
pub enum ReadCmd {
    Count { mailbox: String, query: String },
    Raw { mailbox: String, id: u64, out: Option<PathBuf>, overwrite: bool },
    SaveAttachment { mailbox: String, id: u64, index: usize, out: OutTarget,
                     file_name: Option<String>, overwrite: bool },
    SuggestSenders { mailbox: String, prefix: String },
    ListArchive { path: PathBuf },
}
pub enum MailboxesCmd {
    Index { paths: Vec<PathBuf>, entry: Option<String>, embed: bool },
    Update { mailboxes: Vec<String>, embed: bool },
    Reindex { mailboxes: Vec<String>, embed: bool },
    Remove { mailboxes: Vec<String>, yes: bool },
    Embed { mailboxes: Vec<String> },
}
pub struct ExtractCmd {
    pub paths: Vec<PathBuf>, pub entry: Option<String>, pub query: String, pub out: PathBuf,
    pub format: ExportFormat, pub file_name: Option<String>, pub overwrite: bool,
    pub work_dir: Option<PathBuf>,
}
pub enum AnnotateCmd {
    CreateTag { mailbox: String, name: String, color: Option<u8> },
    UpdateTag { mailbox: String, tag: String, name: Option<String>, color: Option<u8> },
    DeleteTag { mailbox: String, tag: String, yes: bool },
    AddTag { mailbox: String, tags: Vec<String>, selection: BulkSelection, dry_run: bool },
    RemoveTag { mailbox: String, tags: Vec<String>, selection: BulkSelection, dry_run: bool },
    CreateFolder { mailbox: String, name: String, query: Option<String> },
    CreateDynamicFolder { mailbox: String, name: String, query: String },
    RenameFolder { mailbox: String, folder: String, name: String },
    DeleteFolder { mailbox: String, folder: String, yes: bool },
    AddToFolder { mailbox: String, folder: String, selection: BulkSelection, dry_run: bool },
    RemoveFromFolder { mailbox: String, folder: String, selection: BulkSelection, dry_run: bool },
    SetFolderQuery { mailbox: String, folder: String, query: String },
    RefreshFolders { mailbox: String, folders: Vec<String> },
}
pub struct SettingsChange {
    pub language: Option<Language>, pub mcp_enabled: Option<bool>, pub mcp_writes: Option<bool>,
    pub mcp_export_dir: Option<Option<String>>, pub model_prompt: Option<ModelPrompt>,
}
pub enum AdminCmd {
    Paths, Settings, SetSettings { change: SettingsChange, yes: bool },
    Share { mailboxes: Vec<String> }, Unshare { mailboxes: Vec<String> },
    RegenerateMcpToken { yes: bool }, McpConfig, ModelStatus,
    InstallModel { allow_fallback: bool, embed: bool }, ReinstallModel { embed: bool },
    UninstallModel { yes: bool },
}

// cli/mod.rs
pub const EXIT_BUSY: i32 = 5;
pub const EXIT_JOB_FAILED: i32 = 6;
pub enum Stdout { Text(String), Bytes(Vec<u8>) }
pub struct Reply { pub json: Value, pub text: Stdout, pub notes: Vec<String>, pub exit: i32 }
impl Reply {
    pub fn text(json: Value, text: String) -> Reply;      // exit 0, no notes
    pub fn bytes(json: Value, bytes: Vec<u8>) -> Reply;   // exit 0, no notes
    pub fn note(self, line: impl Into<String>) -> Reply;  // stderr line, both modes
    pub fn failed(self) -> Reply;                         // exit EXIT_JOB_FAILED
}
pub enum CliError {
    /* existing variants unchanged */
    Busy { command: &'static str, data_dir: PathBuf, owner: Option<LockOwner>,
           hint: Option<String>, waited: Option<std::time::Duration> },   // exit 5
    Interrupted { signal: Signal, detail: String },                     // exit 128 + n
    App(AppError),                                  // `<code>: <message>`, exit 2 or 1
    NeedsYes(String),                               // exit 2
}
pub(crate) fn load(invocation: &Invocation) -> Result<(Ctx, Registry), CliError>;
pub(crate) fn open(ctx: &Ctx, registry: &Registry, arg: &str) -> Result<ReadyMailbox, CliError>;
pub fn resolve_mailbox<'r>(registry: &'r Registry, arg: &str) -> Result<&'r MailboxMeta, CliError>;
pub(crate) fn from_tool(ctx: &Ctx, mailbox: &ReadyMailbox, error: ToolError, id: Option<u64>) -> CliError;
pub(crate) fn clean(text: &str) -> String;
pub(crate) fn stdin_ids(max: usize) -> Result<Vec<u64>, CliError>;
pub(crate) struct ExportRequest { pub selection: Selection, pub format: ExportFormat,
    pub out: PathBuf, pub file_name: Option<String>, pub overwrite: bool }
pub(crate) fn export_mailbox(ctx: &Ctx, protect: &[&Registry], mailbox: &ReadyMailbox,
    request: &ExportRequest) -> Result<Value, CliError>;   // the export_messages result

// cli/spec.rs
pub enum Class { Info, Read, Annotate, Exclusive, Private }
pub struct CommandSpec { pub flag: &'static str, pub class: Class, pub group: &'static str,
    pub usage: &'static str, pub summary: &'static str, pub options: &'static [&'static str] }
pub static COMMANDS: &[CommandSpec];        // the 48 commands, help order
pub enum Coverage { Cli(&'static str), Excluded(&'static str) }
pub static GUI_COVERAGE: &[(&str, Coverage)];   // one entry per Tauri command

// cli/render.rs
pub fn table(header: &[&str], rows: &[Vec<String>]) -> String;
pub fn key_values(rows: &[(&str, String)]) -> String;
pub fn cell(text: &str) -> String;   // bounded to MAX_CELL_CHARS with an ellipsis

// cli/signals.rs
pub enum Signal { Interrupt, Terminate, Hangup }
impl Signal { pub fn exit_code(self) -> i32; }   // 130, 143, 129

// cli/session.rs
pub enum Waited { Idle, Interrupted(Signal) }
impl Session {
    pub fn exclusive(invocation: &Invocation, command: &'static str) -> Result<Session, CliError>;
    pub fn private(invocation: &Invocation, command: &'static str, work_root: Option<&Path>)
        -> Result<Session, CliError>;
    pub fn state(&self) -> &AppState;
    pub fn data_dir(&self) -> &Path;
    pub fn ctx(&self) -> Ctx;                    // token empty, for catalog and mailbox_item
    pub fn emitter(&self) -> Arc<dyn Emitter>;   // the reporter
    pub fn set_auto_embedding(&self, on: bool);
    pub fn wait(&self) -> Waited;
    pub fn last_model_status(&self) -> Option<ModelStatus>;
    pub fn finish(self) -> Result<(), CliError>; // shutdown, drop state, note, unlock, delete private dir
}

// cli/{read,mailboxes,extract,annotate,admin}.rs (stubs, then implementations)
pub fn run(invocation: &Invocation, command: &ReadCmd) -> Result<Reply, CliError>;
pub fn run(invocation: &Invocation, command: &MailboxesCmd) -> Result<Reply, CliError>;
pub fn run(invocation: &Invocation, command: &ExtractCmd) -> Result<Reply, CliError>;
pub fn run(invocation: &Invocation, command: &AnnotateCmd) -> Result<Reply, CliError>;
pub fn run(invocation: &Invocation, command: &AdminCmd) -> Result<Reply, CliError>;

// state/instance.rs (re-exported as state::instance)
pub const OWNER_FILE: &str = ".lock-owner.json";
pub enum OwnerKind { App, CommandLine }        // serde: "app", "command_line"
pub struct LockOwner { pub kind: OwnerKind, pub pid: u32, pub command: Option<String>,
                       pub started_at: i64, pub version: String }
impl LockOwner { pub fn app() -> LockOwner; pub fn command_line(command: &str) -> LockOwner; }
pub struct InstanceGuard { /* lock file, note path */ }     // Drop: remove note, then unlock
pub enum LockError { Busy(Option<LockOwner>), Io(AppError) }
pub fn try_acquire(data_dir: &Path, owner: &LockOwner) -> Result<InstanceGuard, LockError>;
pub struct HeldLock { /* lock file, no note yet */ }  // Drop: unlock, nothing written
impl HeldLock { pub fn into_guard(self, owner: &LockOwner) -> InstanceGuard; }  // writes the note
pub fn lock_blocking(data_dir: &Path) -> Result<HeldLock, AppError>;
pub fn read_owner(data_dir: &Path) -> Option<LockOwner>;

// state.rs
impl AppState {
    pub fn load_headless(data_dir: PathBuf) -> Self;
    pub fn set_auto_embedding(&self, on: bool);
    pub fn wait_idle(&self, deadline: Option<std::time::Instant>) -> bool;
    pub fn cancel_all(&self);
    pub fn shutdown(&self);
    pub fn check_source_now(&self, mailbox_id: &str, emitter: Arc<dyn Emitter>) -> Result<SourceCheck>;
    pub fn queue_embedding(&self, mailbox_id: &str) -> Result<()>;
    pub fn queue_missing_embeddings(&self) -> Result<()>;
}
pub enum SourceCheck { Unchanged, Reindexing, Missing }
// state/semantic.rs
pub fn model_status_readonly(data_dir: &Path) -> ModelStatus;
// annotations.rs (moved from state.rs, state.rs calls them)
pub fn check_folder_cap(store: &AnnotationStore, index: &MailboxIndex, query: &str, cap: usize) -> Result<()>;
pub fn folder_info(store: &AnnotationStore, mailbox_id: &str, folder_id: &str) -> Result<FolderInfo>;
pub fn unique_keys(pairs: Vec<(u64, String)>) -> Vec<String>;
// mcp/paths.rs
pub const LEGACY_IDENTIFIER: &str = "com.mboxviewer.app";
pub fn legacy_data_dirs() -> Vec<PathBuf>;   // what lib.rs setup passes to migrate_data_dir
```

The app takes its lock through `instance::try_acquire`; `--wait` waits in
`instance::lock_blocking` (no note written) and writes the note with `HeldLock::into_guard` only
if it still wants the lock. `state::acquire_instance_lock` and `acquire_blocking` are removed.

## 10. Contract additions (`docs/contracts.md`)

- New section "Command line, complete (v0.10)": the classes and their lock rules (4.1, 4.2), the
  lock protocol and owner note format (4.3), the private workspace (4.6), the grammar rules (5.1),
  the command table (5.2), the GUI coverage table (5.3), the progress format (6.4), the signal
  behaviour (6.5), the opening rules (6.6), the JSON shapes (7.1), the text rules (7.2),
  idempotency (7.3) and the exit codes and texts (8).
- "Command line (v0.5.1)": its sentence "never indexes, never writes the registry, the settings,
  the annotations or the logs, never takes the instance lock" now holds for the R class only; add
  a pointer to the v0.10 section. The exit code table gains 5, 6, 129, 130 and 143.
- "Annotations coexistence": the command line is a third writer, with a registry recheck under
  the annotations lock and no policy check.
- "Dynamic folders and export (v0.7) / MCP and command line": dynamic folders are "never
  refreshed by the MCP server"; the command line refreshes them.
- "Process mode" and "Index lifecycle": the app writes `.lock-owner.json` and shows a native
  message when the data folder is busy; the command line exclusive session runs the migration
  and the orphan cleanup like app setup.
- "Local model (v0.9)": rename-first removal, `load_headless`, `set_auto_embedding`,
  `model_status_readonly`.
- The header table row for `src-tauri/src/cli/` lists the new modules.
- `docs/messages.md` is unchanged.

## 11. Test plan

TDD: every package writes its failing tests first. Integration tests run the built binary with
the debug `--data-dir` and the harness of `tests/common/mod.rs`.

Foundation:

- Parser unit tests for every new command: happy path, missing and extra positionals, an option
  of another command, an option given twice, numbers and durations out of range, `--ids -`,
  selection exclusivity, colour names, `on`/`off`, `--mcp-export-dir none`, `--entry` with two
  zips, `--out -` outside `--save-attachment`, `--set-settings` without a change, `--help
  <command>` with and without `--`, unknown help topic.
- Spec invariants: each kind once, each option used by a command, each command in the help, no
  duplicate flag. `GUI_COVERAGE` against `generate_handler!` in `lib.rs`.
- `instance`: note written, second `try_acquire` busy with the owner, busy without a note, a
  garbage note reads as no owner, drop removes the note and frees the lock, `lock_blocking`
  returns after another thread drops the guard (channel, no sleep).
- `AppState`: `load_headless` queues no embedding with the fake model; `wait_idle` returns after
  indexing and after the embedding that follows it; `cancel_all` during an extraction leaves no
  staging folder; `check_source_now` for unchanged, changed and missing file and folder sources;
  `queue_embedding` without a model gives `model_not_installed`.
- Rename-first removal leaves the model intact when the rename fails.
- Reporter: TTY and non-TTY lines with an injected clock, NDJSON shapes, `none`.
- Session: exclusive lock and note, `Busy` with the owner, `--wait` released by another thread,
  private folder 0700 and deleted at `finish`.
- `Reply` rendering (JSON, text, bytes, exit 6 with stdout), busy texts, path resolution
  (registered path, archive part, ambiguous zip, name containing `/`).
- `tests/cli.rs` passes unchanged after the harness moves to `tests/common/mod.rs`.

Packages (each in its own test file, section 13): every command in text and JSON, exit codes,
the "app running" case (the test holds `instance::try_acquire` with an `app` owner: X commands
exit 5 with stdout empty and a byte-identical `snapshot()`, R commands succeed, A commands change
only `annotations/<id>.json` and its lock file), and no `.lock` or `.lock-owner.json` created by
R and A commands.

Documentation: `tests/cli_docs.rs` checks that every flag of `cli::spec::COMMANDS` appears in
the v0.10 section of `docs/contracts.md` and in the EN and FR `command-line/reference` pages, so
the reference cannot drift from the parser.

Manual checklist for the release (Windows): Ctrl-C from cmd.exe with `start "" /wait`, the busy
dialog after a double click while `--index` runs, a scheduled task with `--wait`.

## 12. Documentation plan

Site (`site-src/docs/`, EN and FR, `{{version}}` only, at least eight FAQ entries per page,
section 5 writing rules):

- New section `command-line` at order 6 ("Command line" / « Ligne de commande »); `settings`
  moves to 7, `troubleshooting` to 8, `about` to 9.
- `command-line/overview`: "Use Mbox Viewer from a terminal" / « Utiliser Mbox Viewer depuis un
  terminal ». Executable path per OS, grammar, the classes, app open or closed, `--wait`, exit
  codes, Windows forms (`start "" /wait`, `Start-Process -Wait`), progress output.
- `command-line/search-and-read`: "Search and read mail from a terminal" / « Chercher et lire vos
  messages en ligne de commande ». Existing reading commands plus `--count`, `--raw`,
  `--save-attachment`, `--suggest-senders`.
- `command-line/index-mailboxes`: "Index and update mailboxes from a terminal" / « Indexer des
  boîtes mail en ligne de commande ». `--index`, `--list-archive`, `--update`, `--reindex`,
  `--remove`, `--embed`, Ctrl-C, nightly scheduling with cron, launchd and Task Scheduler.
- `command-line/extract-from-an-archive`: "Extract the messages that match a search" /
  « Extraire les messages qui correspondent à une recherche ». `--extract`, `--export`, caps,
  `--work-dir`.
- `command-line/tags-and-folders`: "Tag and file messages from a script" / « Étiqueter et classer
  des messages par script ». The 13 annotation commands, selection, `--ids -`, `--dry-run`.
- `command-line/settings-and-ai-model`: "Change settings and the AI model from a terminal" /
  « Gérer les réglages et le modèle IA depuis un terminal ». Settings, MCP, model, `--paths`.
- `command-line/reference`: "Command line reference" / « Référence de la ligne de commande ».
  Every command, option, JSON shape and exit code.
- `about/command-line` keeps its URL and becomes a short landing page linking the seven pages,
  with its FAQ rewritten (the "never writes" answer changes).
- `related` lists and one FAQ entry each are updated in `search/ai-search`,
  `sort-and-classify/export-messages`, `sort-and-classify/tags`,
  `sort-and-classify/dynamic-folders`, `mcp/overview`, `settings/reference`,
  `getting-started/where-your-data-lives`, `troubleshooting/app-does-not-open` (the busy message)
  and `troubleshooting/indexing`.

Other files:

- `docs/contracts.md`: section 10.
- `README.md`: the "Command line" section is rewritten with grouped examples, the open-app rule
  and the new exit codes.
- `site/index.html`, `site/fr/index.html` (text and JSON-LD): the answer to "Is there a command
  line?" becomes "Yes. The app executable also works from a terminal. It indexes and reindexes
  mailboxes, extracts the messages that match a search from an archive, searches, tags and files
  messages, installs the AI search model and changes the settings. Add --json for scripts.
  Commands that change the mailbox list wait until the app is closed." (French equivalent.)
- `site-src/site.json`: `summary` adds "The same executable is a command line that indexes,
  searches, tags, exports and extracts mail from scripts, with JSON output."; `details` names
  "the command line (search, indexing, tags and folders, export and extraction, settings and the
  AI model)".
- `CHANGELOG.md` (written by the orchestrator at release): `## 0.10.0 (2026-12-06)`, Added (new
  commands per group, `--extract`, `--help <command>`, progress output, the app's busy message),
  Changed (exit codes 5, 6, 129, 130, 143; dynamic folders refreshed by the command line;
  rename-first model removal).

## 13. Rollout as 0.10.0

1. Foundation, alone, on `main` in a worktree: grammar, spec table, dispatch with compiling stubs
   that return `CliError::Refused("<flag> is not implemented yet")`, session, engine hooks,
   harness. Merged first, with clippy and the full suite green.
2. Seven packages in parallel worktrees, each on disjoint files: read, mailboxes, extract,
   annotate, admin, app-busy, docs. None edits `args.rs`, `spec.rs`, `mod.rs`, `render.rs`,
   `session.rs`, `progress.rs`, `signals.rs`, `state.rs` or `tests/common/mod.rs`. A missing
   helper is written privately in the package's module and reported.
3. Integration by the orchestrator: merge, `cargo clippy --all-targets -- -D warnings`,
   `cargo test`, `npx tsc --noEmit`, `npx vitest run`, `npm run docs:build`, then the release
   checklist of `CLAUDE.md` for 0.10.0 (`npm version 0.10.0 --no-git-tag-version`,
   `Cargo.toml`, `tauri.conf.json`, CHANGELOG, `npm run check:versions`), the manual Windows
   checklist, commit and tag `v0.10.0`.

The only dependency change is the `signal` feature of `tokio` (no new crate).

## 14. Risks

| Risk | Mitigation |
|---|---|
| Lost registry or settings updates, deleted indexes | Only X commands write them, only with the lock; tests compare snapshots with the lock held. |
| The app fails to start silently while a command holds the lock | Owner note and native busy message; exit 5 and its text on the command side. |
| A wait that never ends | Completion by activity counter, not events; Ctrl-C and SIGTERM always cancel; `--wait` is bounded. |
| A killed command leaves staging folders or a work folder | Next X start runs `cleanup_orphan_indexes`; `--extract` sweeps dead work folders by lock. |
| A stale owner note names the wrong holder | Read only after a failed `try_lock`; informational only. |
| Legacy data hidden by a first CLI `--index` | X sessions run `migrate_data_dir` with the legacy folders. |
| Ctrl-C not delivered to a GUI-subsystem process on Windows | Correctness does not depend on it; documented `start /wait`; manual check; a console shim is an open question. |
| A model mapped by another process during removal | Rename-first removal. |
| Bulk change much larger than intended | `--dry-run`, printed count, 500,000 cap, one transaction, symmetric remove commands. |
| Token leak | `--settings` never prints it; only `--mcp-config` does, documented. |
| Merge conflicts between agents | One owner per file; signatures fixed by the foundation before the parallel wave. |
| Foundation is a bottleneck | It contains only shared code; every command body is in a package. |

## 15. Open questions

1. Should the app, when a command holds the lock, offer "Wait" and open once the lock is free
   instead of exiting?
2. A console-subsystem shim (`mbox-viewer.com` next to the Windows `.exe`) would make cmd.exe
   wait, forward Ctrl-C and return the exit code. It touches the NSIS bundle: 0.10.1?
3. `--split` to export more than 10,000 messages or 2 GiB as several atomic parts.
4. An authenticated local control channel so that X commands can run inside the open app.
5. JSON errors on stderr when `--json` is given.
6. Shell completions generated from `cli/spec.rs`.
