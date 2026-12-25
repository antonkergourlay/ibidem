# Changelog

## 0.13.1 (2026-12-14)

### Changed

- **Dependencies**: newer versions of the libraries that read the messages (`mail-parser`
  1.0.4), the text of PDF attachments (`lopdf` 0.48), clean the HTML of messages (`dompurify`
  3.5.1) and answer AI assistants (`rmcp` 3.12.1), along with `memchr`, `ureq` and
  `@tanstack/react-virtual`.

## 0.13.0 (2026-12-09)

Design: `docs/superpowers/specs/2026-12-09-people-directory-design.md`.

### New

- **People directory**: a **People** item in the sidebar, under the labels, lists everyone who
  wrote to or was written to by the open mailbox, in a sortable table (messages, from, to, first
  and last dates, threads, attachments) with a filter field that ignores case and accents. Click
  a person to see a card with the counts, the dates and the other names seen for the address,
  and buttons that search **All messages**, **From them**, **To them** or **With attachments**;
  hovering the address shows the usual copy icon. The first opening reads the messages once, with
  a progress line, and the result is kept on disk until the mailbox is indexed again. `Esc` or
  **Back to messages** closes the view. The same list is available to AI assistants through the
  new `list_people` tool of the MCP server (19 tools in all), and on the command line with
  `--people` (with `--query`, `--sort`, `--order`, `--offset`, `--limit` and `--json`). The
  documentation has a new **People directory** page.

### Changed

- **Dependencies**: `serde` 1.0.230, because its authors withdrew 1.0.229, and newer versions of
  the GitHub Actions that build and publish the installers.

## 0.12.1 (2026-12-09)

### Changed

- **Dependencies**: TypeScript 7 (the native compiler) for the frontend build; `html-escape` 0.3,
  `base64` 0.23, `getrandom` 0.4 and `fs4` 1.1 on the Rust side. No behaviour change: the app,
  the command line and the MCP server work exactly as in 0.12.0.

## 0.12.0 (2026-12-07)

Design: `docs/superpowers/specs/2026-12-07-update-check-design.md`.

### New

- **Optional update check**: tick **Tell me when a new version is out** in the new **Updates** tab
  of Settings (off by default). About 5 seconds after the app opens, at most once every 24 hours,
  it then reads one small file, `latest.json`, from the latest GitHub release
  (`https://github.com/baptgb/mbox-viewer/releases/latest/download/latest.json`): one HTTPS GET
  with the User-Agent `mbox-viewer-update-check`, no identifier and nothing about you or your
  mail. When a newer version is out, a dialog "Mbox Viewer X is out" offers **Later** and **See
  the release**; both close it for that version, so each version is announced once. **Check now**
  in the same tab checks at any time, even with the option off, and shows "Up to date.", the new
  version with a **See the release** link, or "The check failed. Try again later." The app never
  downloads or installs anything: the release page has the installers, and a new version installs
  over the old one with your data kept. `settings.json` gains
  `"updates": { "check": false, "skipped": null, "last_checked": null }`. The command line and the
  Docker image never check.
- **Release**: the release workflow attaches `latest.json` (`version`, `date`, `url`) to each
  release, next to `SHA256SUMS.txt`; the version written into it is checked against the tag.

### Changed

- **Settings dialog**: wider, with four tabs (**General**, **AI search**, **MCP server** and
  **Updates**) instead of one long page. During a session it opens again on the last tab used.
- **Toolbar**: the **Open** button is as quiet as the icons next to it. The selected Settings tab,
  the current message of a thread, the success toast and the example subjects of the AI search
  dialog no longer carry a coloured left bar.
- **Website**: the download buttons keep their rounded corners on hover and focus, and the button
  of the visitor's system (Windows or Linux) comes first.

### Privacy

- The documentation lists every network connection the app can make, with when it happens, where
  it goes and what it sends: the AI search model download, the update check, remote images, the
  links you click and, on Windows, the WebView2 runtime of the installer. It no longer says that
  the app makes no connection of its own. The privacy sentence of the AI search dialog now says
  that AI search sends nothing over the Internet.

## 0.11.2 (2026-12-07)

### Changed

- The toolbar of the app shows the application icon next to the name, instead of a generic
  envelope on a blue square.

## 0.11.1 (2026-12-07)

### Changed

- **New application icon**: a pale lilac paper square holding a closed plum envelope over older,
  paler envelopes, with the found word as a sunlit yellow pill, in the colours of the website.
  The source is `assets/icon.svg`; the macOS, Windows and Linux icons, the Windows Store logos
  and the icon of the `.mcpb` bundles are generated from it.
- **Website**: the "warm archive" redesign (letter grey paper, plum ink, the yellow of search hits
  kept for what is found, Alegreya and Nunito self-hosted), a light and dark theme button on
  every page, and a command line and automation section on the home page with a terminal that
  replays real output.

### Fixed

- Opening a folder or Maildir mailbox again on purpose, right after a search, could be skipped in
  silence: the search starts a background walk of the folder, and the opening was refused while
  that walk ran. The opening now cancels and supersedes the walk, so a changed folder is always
  imported again. The same race made the Maildir test of the CI fail now and then on a loaded
  runner.

## 0.11.0 (2026-12-07)

Design: `docs/superpowers/specs/2026-12-07-headless-build-and-docker-design.md`.

### New

- **Headless build**: `cargo build --release --no-default-features` (in `src-tauri/`) builds the
  same `mbox-viewer` executable without the window: the 48 commands, the MCP server and
  `--export-mcpb` work as in the app, and it links no GTK, WebKitGTK or libsoup library, so it runs
  on servers. `--version` prints `mbox-viewer 0.11.0 (headless)`; started without a command it
  exits with code 2 and points to `--help`.
- **Docker image**: `ghcr.io/baptgb/mbox-viewer` (`0.11.0`, `0.11`, `latest`) for `linux/amd64`
  and `linux/arm64`, built from the new `Dockerfile`. It runs as uid 1000 and keeps every
  persistent file (mailbox list, indexes, settings, MCP token, logs, AI search model) under the
  volume `/state`. Mail is mounted under `/data`. MCP clients start it with `docker run -i`.
- **Documentation**: two pages in the command line section, "Run Mbox Viewer in Docker" and
  "Automate Mbox Viewer with scheduled jobs" (cron, systemd, launchd, GitHub Actions, GDPR
  extracts, retention counts, jq). The overview, the reference, the Linux install page and the
  build page mention the headless build.

### Changed

- The Tauri code moved from `src-tauri/src/lib.rs` to `src-tauri/src/gui.rs`, behind the default
  Cargo feature `gui`; `MessageDetail` and `InlineImage` moved to `state.rs`. No behaviour of the
  desktop app changes.
- The library is built as an `rlib` only (the unused `staticlib` and `cdylib` types of the Tauri
  mobile template are gone), which shortens release builds.

### CI and release

- CI: a `headless` job builds and tests the crate without GTK or WebKit, checks with `ldd` that
  the binary links none of their libraries, builds the image and runs `scripts/docker-smoke.sh`.
- Release: the `docker` jobs build the image on native amd64 and arm64 runners, smoke-test it and
  publish it to the GitHub Container Registry on every version tag.

## 0.10.0 (2026-12-06)

Design: `docs/superpowers/specs/2026-12-06-cli-complete-design.md`.

### New

- **A complete command line**: the app executable now reaches every functional feature of the
  window from a terminal, 48 commands in all. `--help` lists them by group and `--help <command>`
  prints the usage, the options, the JSON shape and the exit codes of one command. Each command
  belongs to a class that says what it touches: read commands and tag and folder commands work
  while the app is open; the commands that change the mailbox list, the indexes, the settings or the
  AI search model take the lock of the data folder and refuse with exit code 5 while the app runs
  (`--wait <duration>` makes them wait until it quits).
- **Index from the terminal**: `--index <path>...` opens and indexes mbox files, `.mbox.gz` files,
  Google Takeout `.zip` archives (every mailbox entry, split parts joined; `--entry` picks one),
  Maildir and `.eml` folders and groups of `.eml` files, with progress on standard error (`--progress
  text|json|none`). `--update` reindexes only the mailboxes whose source changed, `--reindex` rebuilds
  them, `--remove --yes` forgets them, `--embed` prepares them for AI search and `--no-embed` skips
  that preparation. `--list-archive <zip>` lists the entries of an archive.
- **Extract from an archive by search**: `--extract <path>... --query <q> --out <folder>` indexes
  the given files in a private, locked work folder, exports the matching messages to one `.mbox`
  file or one zip of `.eml` files per mailbox, then deletes the work folder. It leaves no trace in
  the mailbox list and works while the app is open. An already indexed, ready mailbox is reused.
- **Tags and folders from scripts**: `--create-tag`, `--update-tag`, `--delete-tag`, `--add-tag`,
  `--remove-tag`, `--create-folder`, `--create-dynamic-folder`, `--rename-folder`,
  `--delete-folder`, `--add-to-folder`, `--remove-from-folder`, `--set-folder-query` and
  `--refresh-folders`. Bulk commands select messages with `--query`, `--ids`, `--ids -` (standard
  input) or `--folder`, and `--dry-run` prints the count without changing anything. They use the
  same transaction protocol as the MCP server, so they work while the app is open and the app shows
  the change at its next read. The command line now refreshes dynamic folders.
- **More to read**: `--count` prints the number of matching messages, `--raw` the original bytes of
  a message, `--save-attachment` writes an attachment to a folder or to standard output, and
  `--suggest-senders` completes a sender.
- **Settings, MCP and the AI search model**: `--settings`, `--set-settings` (`--language`, `--mcp`,
  `--mcp-writes`, `--mcp-export-dir`, `--model-prompt`), `--share` and `--unshare` for the mailboxes
  visible to agents, `--regenerate-mcp-token --yes`, `--mcp-config` (the configuration snippets with
  the token), `--paths`, `--model-status`, `--install-model` (`--allow-fallback`),
  `--reinstall-model` and `--uninstall-model --yes`.
- **The app says when the data folder is busy**: when a command line session holds the data
  folder, the app shows a native message naming the command, its process and its start time instead
  of exiting silently. Both sides write an informational `.lock-owner.json` next to `.lock`.

### Changed

- New exit codes: 5 (the data folder is in use), 6 (a job ran and failed for at least one target;
  the JSON result is still printed), and 129, 130 and 143 when a command is interrupted by a signal
  (the first Ctrl-C cancels cleanly, the second stops at once).
- `--export` accepts `--ids -` and resolves a mailbox by the path of its file or archive part. The
  export caps (10,000 messages, 2 GiB) exit 1 for `--export` and `--extract` alike.
- Removing the AI search model renames its folder before deleting it, so a model in use by another
  process never leaves a half-deleted folder. `--uninstall-model` without a model changes nothing.
- Sizes printed by the command line use binary units with one decimal ("4.7 GB") and counts are
  grouped by thousands ("1,204").
- On quit, the app cancels its running jobs and waits up to five seconds for them before it
  releases the data folder, so a waiting command never sees a half-written registry.
- A mailbox whose file disappeared or became unreadable is reported as such ("is ready, but its
  mail file ... cannot be read") instead of "not ready (indexing)".
- Engine: a cancellation is sticky (work registered after it starts cancelled), a panic in the AI
  search worker marks the mailbox failed instead of hanging the caller, the embedding of a mailbox
  that just became ready can no longer be lost, and removing a mailbox waits for a tag write in
  progress before setting its annotations aside.
- Documentation: a new "Command line" section with seven pages in English and French; the
  `about/command-line` page becomes a landing page.

## 0.9.1 (2026-12-06)

### Fixes

- **MCP tool annotations**: every MCP tool now declares all four hints (`readOnlyHint`,
  `destructiveHint`, `idempotentHint`, `openWorldHint`) as explicit booleans. The 11 read-only
  tools no longer leave `destructiveHint` and `idempotentHint` out, which MCP directories reject.

## 0.9.0 (2026-12-03)

Design: `docs/superpowers/specs/2026-12-03-local-model-design.md`.

### New

- **AI search with an optional local model**: Mbox Viewer can install, once and only when
  you ask, a small multilingual embedding model (potion-multilingual-128M by The Minish Lab, MIT
  licence, vocabulary from BAAI/bge-m3). With it, search finds messages about a topic even when
  they do not contain the words of the query, in French and in English, and the similar messages
  of the reading pane get better. Without the model, the app behaves exactly as before.
- **One download, started by you**: at startup, when at least one mailbox is open and the model
  is not installed, a dialog offers the installation with its size (149 MB) and three buttons:
  **Install**, **Not now** (asks again in 7 days) and **Never**. Settings has a new section,
  **Local model**, with the status, the download progress, **Install** (or **Download again**
  when the model files cannot be read), **Remove the model…**, the preparation progress of each
  mailbox, the checkbox **Suggest the installation at startup** and the credits of the model. The
  dialog also says that the app then prepares the mailboxes in the background (about 28 MB of disk
  per 100,000 messages) and that the model can be removed at any time. Removing the model stops
  the startup proposal until the checkbox is ticked again. New commands: `get_model_status`,
  `install_model`, `cancel_model_install`, `reinstall_model`, `uninstall_model`,
  `set_model_prompt` and `cancel_embedding`, and `Settings.model` keeps the state of the model and
  of the startup dialog. New events: `model-status` and `embedding-progress`.
- **Examples in the dialog**: the installation dialog shows three examples of queries with the
  subjects of messages they find without the typed words, sometimes in the other language, under
  a small illustration. A sentence below them says that exact words still come first, so an order
  number or an address is found as before. The examples stay visible during the download.
- **The other AI option in the dialog**: a paragraph after the privacy note explains that the MCP
  server lets an external AI agent (Claude Desktop, Claude Code or another MCP client) read your
  mail, and that what this agent reads is sent to its model provider, unlike AI search. Its
  **Settings** button closes the dialog and opens the Settings on the MCP section
  (`setSettingsOpen(true, "mcp")`, new store field `settingsSection`). The AI search page gains a
  section, "Two ways to use AI".
- **What is downloaded**: two files pinned by commit hash, size and SHA-256 in the app,
  `model.safetensors` (130,091,948 bytes, the int8 copy `soubruno/potion-multilingual-128M-int8`)
  and `tokenizer.json` (18,616,131 bytes, from `minishlab/potion-multilingual-128M`), over HTTPS
  from huggingface.co and its `*.hf.co` download servers only. The download resumes after an
  interruption, nothing is installed unless both checksums match, and the model is stored in
  `models/potion-multilingual-128M-int8/` in the app data folder. When the int8 copy is no longer
  available, the app offers the original model instead (531 MB, converted on your computer to the
  same 149 MB model) and downloads it only after you confirm that size.
- **Background preparation**: after the installation, the app computes one vector per message
  (subject and the first 2,000 characters of the body, quoted lines and signature left out) and
  stores it in `vectors.bin` inside the index folder of each mailbox, about 28 MB per 100,000
  messages. A mailbox indexed while the model is installed gets its vectors with its index. The
  work resumes where it stopped after a restart, and a reindex recomputes only the messages that
  changed. The vectors moved by a reindex are used again only once every message was checked
  against its new text, so a message removed from the middle of a mailbox never lends its vector
  to its neighbour. A document that cannot be read is counted once and does not restart the work
  at every launch. `MailboxInfo.semantic` reports the progress.
- **AI search toggle**: once the model is installed, the **AI search** button of the search bar
  searches in hybrid mode. Without the model, the button opens the installation dialog. Keyword
  matches and messages found by meaning are merged by reciprocal rank fusion, so exact keyword
  matches stay near the top, every keyword match stays in the results, and the results found only
  by meaning carry a **By meaning** badge. Turning the button off brings back the sort that was in
  use before. Operators such as `from:`, `label:`, `after:` and `-word` keep filtering. The `search` command gains an optional `mode` (`keyword` by default, `semantic`
  or `hybrid`), and `MessageSummary` gains `semantic_match`.
- **Similar messages**: when a message has a vector, the reading pane, `search_similar` and
  `--similar` merge the word-based neighbours with the closest vectors.
- **MCP server and command line**: `search_messages` and `search_all_mailboxes` take `mode`, and
  `--search` and `--search-all` take `--mode keyword|semantic|hybrid`. They load the installed
  model read-only, embed only the query and never download anything. Without the model, a mode
  other than `keyword` answers `model_not_installed`, and a damaged model answers
  `model_unreadable` (exit code 1 on the command line).
- **New codes**: errors `model_not_installed`, `model_install_running`, `model_download_failed`,
  `model_checksum_mismatch`, `model_not_enough_disk_space` and `model_unreadable`, and search
  warnings `semantic_index_incomplete` and `semantic_query_empty`.
- **Documentation**: a new page, AI search, in English and French. The privacy, settings,
  MCP tools, command line and limits pages describe the model and its download.

### Good to know

- **Network access**: apart from the images you choose to show, the model download is the only
  connection the app opens on its own, and only after you click **Install** or **Download
  again**. Hugging Face sees the IP address of the computer and the names of the files, and
  nothing about your mail is sent.
- **Checks**: the model files are checked against their checksums each time the model is loaded,
  and one load at a time serves every caller. A damaged model found by a search turns the state to
  failed, so Settings offers **Download again** and the search falls back to keywords.
- **Memory and disk**: the model takes about 200 MB of memory while it is in use and is unloaded
  after 5 idle minutes. **Remove the model…** deletes it and every `vectors.bin`.
- **Limits**: the model compares the topic of short texts. It ignores word order and negation, can
  miss a paraphrase that shares no concept word, and does not read the text of attachments.
- **New dependencies**: `spm_precompiled` (Apache-2.0) for the tokenizer, and `ureq` with `rustls`
  and `ring` for the download only. `ring` brings C and assembly code, the only non-Rust code this version adds.

## 0.8.0 (2026-12-03)

### New

- **Maildir folders**: a folder with `cur/` or `new/` at its root opens as a mailbox. Every file in
  `cur/` and `new/` is one RFC 822 message (`tmp/` is ignored), imported into the app-owned
  `imports/<mailbox id>.mbox` through the same pipeline as a folder of `.eml` files, with the same
  limit of 500,000 mail files. Maildir++ subfolders (dot-prefixed folders such as `.Sent` or
  `.Archive.2020`) and plain nested folders holding `cur/` or `new/` (the Dovecot FS layout) are
  included. Each message gets a label named after its subfolder, with the leading dot removed and
  the dots turned into `/` (`Sent`, `Archive/2020`); the top-level `cur/` and `new/` give `Inbox`.
  The import writes the label into an `X-Mbox-Viewer-Labels` header (comma-separated, like
  `X-Gmail-Labels`), which the index reads like Gmail labels, so `label:` and the **Labels**
  section of the sidebar work on a Maildir. Only a first header of that name counts, read as
  written, so a folder name or a header of the message itself cannot add labels. Moving a message
  to another Maildir folder marks the mailbox as changed, so its labels are rebuilt at the next
  reindex; a flag change does not. Thunderbird accounts set to "File per message (maildir)" store
  each folder this way.
- **Google Takeout zip opened directly**: a `.zip` opens without extraction. The new command
  `list_archive(path)` lists the `.mbox`, `.mbx`, `.mbox.gz` and `.mbx.gz` entries anywhere inside
  (Takeout puts them under `Takeout/Mail/`), and `open_mailbox(path, entry)` opens one of them
  (`entry` is required when the archive holds more than one). The app opens every entry of an
  archive, one after the other. Each entry is extracted as a stream, zip64 included, into
  `imports/<mailbox id>.mbox`, then indexed like any imported mailbox. The mailbox is named after
  the entry, or `<zip name>: <entry name>` when the archive holds several entries, and its tooltip
  names the entry inside the archive. Damaged data in the middle of an entry counts one error and
  keeps what was extracted, and so does an entry whose data goes past the size the archive
  declares (extraction of that entry stops there). The extraction is the first phase of the
  indexing panel, "Extracting the compressed file". One call opens at most 500 mailboxes (new
  error `too_many_archive_mailboxes`).
- **Split Takeout exports**: Google splits an export larger than the archive size you choose into
  several zip files. In the exports seen so far, the zip files are numbered
  (`takeout-<date>-001.zip`, `-002.zip`) and the mailbox inside them is split into parts that share
  a base name with a `-001`, `-002` suffix (`All mail Including Spam and Trash-001.mbox`); Google's
  help page does not describe these names. The app treats an entry as a part only in a Takeout
  archive (a zip named `takeout-...` or an entry under `Takeout/`) and only with exactly three
  digits, so a dated name such as `Archive-2019.mbox` stays a mailbox of its own.
  Opening several zips at once (new command `open_archives(paths)`, used by the open dialog and by
  drag and drop) concatenates the parts of each base name in suffix order into one mailbox named
  after the base, and so does opening one zip that holds several parts. The tooltip of the joined
  mailbox gives the number of parts and the first one. A part opened alone imports alone and its mailbox carries the warning
  `takeout_split_part`, with the part number, asking you to open every part together.
- **`.mbox.gz` and `.mbx.gz` files**, and `.gz` files with no inner extension (a compressed
  Thunderbird folder file), open directly: they are gunzipped as a stream into
  `imports/<mailbox id>.mbox`. Like an `.eml` import, the size and the modification date of the
  source tell the app when it changed.
- **Disk space check**: before extracting a `.zip` entry or a `.gz` file, the app compares the
  uncompressed size with the free space of its data folder and refuses with the new error
  `not_enough_disk_space` (space needed and available) when it does not fit with a 5 percent
  margin. Extractions running at the same time each reserve their space, so they never count on
  the same free space twice. A gzip file stores its size modulo 4 GiB, so the size is only a hint
  there and the free space is also checked while writing: past the announced size, the extraction
  stops before less than 1 GiB stays free on the disk. The same check runs before a reindex. An
  extraction that fails midway removes the partial file, and a mailbox whose extraction or
  indexing stops on a full disk says so in the interface language. Sizes in these messages use
  decimal units with one decimal (52.5 GB), in the app and in the English text alike.
- **Open dialog and drag and drop**: the open dialog lists `.zip` and `.gz` files, and dropping a
  `.zip`, a `.gz` file or a folder opens it. The open buttons and menus read "Open mbox, eml, zip
  or gz files", and the message for a file the app cannot open lists `.mbox.gz` and `.zip` and
  names the full extension of a refused compressed file (`.tar.gz`). The sidebar icon and its tooltip tell the kind of each
  mailbox (mbox file, Maildir folder, zip archive, gzip file), and `MailboxInfo.kind` carries the
  new kinds `maildir`, `archive_zip` and `gzip`. `MailboxInfo.warnings` carries the warnings of a
  mailbox, shown as chips above the list and as a sign after its name in the sidebar.
- **Export guides**: the documentation gains one export guide per mail client (Outlook for Windows
  and Mac, Outlook.com, iCloud Mail, Proton Mail, Fastmail, Yahoo Mail, Microsoft 365, Exchange and
  Zimbra) and a hub page, Choose your export path, with one table of every route. Each vendor step
  links the help page of the vendor. The Gmail, Thunderbird, Apple Mail, `.eml` and first-mbox
  pages describe the new formats.

### Good to know

- **Maildir flags are ignored**: the flags at the end of Maildir file names (`:2,S`, `:2,RS` and so
  on) are not read, so `is:unread` and `is:starred` find nothing in a Maildir, and a message
  flagged as trashed is imported like the others.
- **A folder with both Maildir subfolders and loose `.eml` files** is a Maildir only when `cur/` or
  `new/` exists at its root; otherwise it is imported as a folder of `.eml` files, as before.
- **Not read**: Outlook `.pst`, `.ost`, `.olm` and `.msg` files, and `.tgz` or `.tar.gz` archives
  (extract them first). The export guides go through `.eml` files or Thunderbird instead.
- **New codes**: the errors `not_enough_disk_space`, `archive_unreadable`,
  `archive_has_no_mailbox`, `archive_entry_not_found`, `archive_entry_required` and
  `too_many_archive_mailboxes`, the warning `takeout_split_part`, the status reason
  `not_enough_disk_space` and the indexing phase `extracting`, translated in English and French.
  `MailboxInfo.archive_parts` lists the entries of an archive mailbox.
- **Maildir details**: hidden files, names starting with a dot and loose files next to `cur/` and
  `new/` are skipped, symbolic links are never followed, and folder names in IMAP modified UTF-7
  (`&AOk-`) are decoded.
- **Known limitation**: the MCP server and the command line do not walk folders, so they report a
  Maildir or a folder of `.eml` files as missing when it is gone, never as changed. The app itself
  checks them.

## 0.7.0 (2026-12-03)

### New

- **Dynamic folders**: a folder now has a kind, static (the folders of earlier versions, filled by
  hand) or dynamic (a saved search). A dynamic folder stores its query, and its messages are the
  results of that query at its last refresh, saved in the annotations file like the messages of a
  static folder, so `folder:` searches, the sidebar counts, the MCP server and the command line
  work on it unchanged. Create one with the **+** button of the **Folders** section of the sidebar,
  which opens the **New folder** dialog with a **Static** or **Dynamic** kind switch, or with
  **Save search as dynamic folder…** in the **Save to folder** menu of a search. **Edit query…**
  in the context menu of the folder opens the query with a live count of the matching messages.
  The sidebar shows dynamic folders with their own icon, their count and a refresh button, and a
  warning icon whose tooltip gives the reason when the last refresh failed or the folder is stale.
- **Refresh without a timer**: the app records with each dynamic folder the generation of the
  index, the tags and folders that its query names and the time of its last refresh. When you
  select a mailbox, after a reindex and after a change of tags or folders, it refreshes only the
  dynamic folders that are stale: a reindex, a change of the messages of a tag or folder that the
  query names, or a `tag:` or `folder:` term that now names another tag or folder. Other changes,
  such as a message tagged with a tag that the query does not name, leave the folder alone, and a
  folder's own refresh does not make it stale again. One refresh writes the annotations file once,
  whatever the number of folders it refreshes. The refresh button and **Refresh** in the context
  menu always run the query again. Dynamic folders that name other dynamic folders refresh after
  them.
- **Export from the app**: a right-click on a folder, static or dynamic, offers **Export as
  .mbox…** and **Export as a zip of .eml…**, and the context menu of the message list offers
  **Export selected messages** with the same two formats. The system save dialog (opened in the
  Downloads folder) picks the file, the app shows a busy state while it writes, and a confirmation
  gives the number of messages and the path, with a **Show in folder** button that reveals the file
  in the Finder or the Explorer. The export uses the engine of `export_messages`: 10,000 messages and 2 GiB at
  most, in file order, and an atomic write. It never writes over the file of a mailbox that the
  app opened, inside a folder of messages opened as a mailbox or inside the app data folder, and
  the refusal names the mailbox concerned. A mailbox opened from several `.eml` files picked at
  once protects only those files, not every folder below their common parent. The mailbox, its
  tags and its folders are not changed.
- **MCP server**: `export_messages` accepts a `folder_id` (a folder id or name) as a third
  selector (exactly one of `ids`, `query` and `folder_id`); an unknown or empty folder is
  `not_found`. `list_tags_and_folders` and the `mbox://<id>/folders` resource give the `kind`
  (`static` or `dynamic`) and the `query` of each folder, and for a dynamic folder its
  `refreshed_at`, `stale` and `refresh_error`.
- **Command line**: `--export` accepts `--folder <name or id>` in addition to `--query` and
  `--ids` (an unknown or empty folder exits with code 1), and `--tags-and-folders` prints
  `dynamic` in the `KIND` column for a dynamic folder.

### Changes

- **Dynamic folders refuse manual changes**: dropping messages on a dynamic folder and the MCP
  tools `add_to_folder` and `remove_from_folder` (`invalid_argument`) are refused for a dynamic
  folder with a hint to edit the query. **Add to folder** and **Save to folder** show dynamic
  folders greyed out with the same hint, and **Remove from “Name”** is not offered inside a dynamic
  folder. The query dialog shows a query that names its own folder as refused before you save it. The MCP
  tool `create_folder` still creates static folders. Renaming and deleting work as for a
  static folder.
- **New error codes**: `dynamic_folder_query_empty`, `dynamic_folder_query_too_long`,
  `dynamic_folder_self_reference`, `dynamic_folder_cycle`, `dynamic_folder_not_editable`,
  `folder_not_dynamic`, `name_reserved`, `export_empty`, `export_too_many`, `export_too_large`,
  `export_destination_refused` and `export_destination_mailbox`, translated in English and French.
- **Names shaped like ids are refused**: a tag or folder name such as `f_3a9c01` (`t_` or `f_`
  followed by hexadecimal digits) is refused with `name_reserved`, so `--folder` and `folder_id`
  never mistake a name for an id. Names are compared in Unicode NFC, so a name typed with a
  decomposed accent finds its folder.

### Fixes

- **`--export` never replaces the mail of a mailbox**: since 0.6.0, `--export` with
  `--overwrite` could replace the file of a registered mailbox, and it could write into a folder of
  messages opened as a mailbox. It now refuses both, whatever `--overwrite` says, with exit code 1,
  like the app and `export_messages`.
- **Exports below a selection of `.eml` files**: a mailbox opened from several `.eml` files is
  rooted at their common folder, which could be your home folder. Since 0.6.0, `export_messages`
  refused every export folder below it. The app, the MCP server and the command line now protect
  only the files of the selection.

### Good to know

- **Rules of a dynamic query**: the query cannot be empty, longer than 2,000 characters or name
  its own folder (by name or id),
  two dynamic folders cannot depend on each other (a query or a rename that would close a loop is
  refused), and a dynamic folder holds 500,000 messages at most, like **Save to folder**. A failed
  refresh keeps the messages of the last successful one and shows the error on the folder.
- **What makes a dynamic folder stale**: a reindex of the mailbox, a change of the messages of a
  tag or folder that its query names, or a tag or folder created, renamed or deleted so that a
  term of the query names another one. A query without `tag:` and `folder:` depends only on the
  index. Creating, editing and refreshing a dynamic folder need a ready mailbox.
- **Dates move only at a refresh**: a query with `newer_than:` or `older_than:` is evaluated at
  each refresh, and the clock alone does not start one. Use the refresh button.
- **Older annotation files load unchanged**: a folder without a kind is a static folder. A file
  without dynamic folders keeps format version 1. A kind written by a later version, or a damaged
  refresh record, no longer sets the whole file aside: the folder is shown as static, or as stale.
- **Format version 2 with dynamic folders**: while a mailbox has a dynamic folder, its annotations
  file is written with format version 2, which 0.6.x does not read, so that 0.6.x can never turn
  dynamic folders into frozen static folders. A 0.6.x MCP server, such as a Claude Desktop
  extension exported by 0.6.x, reports the tags and folders of that mailbox as unavailable and
  changes nothing: export the Claude Desktop extension again after updating. The 0.6.x app sets
  such a file aside as `<mailbox id>.json.bak-<date>`. After going back to 0.6.x and updating
  again, quit the app and rename that file back to `<mailbox id>.json`.
- **The MCP server and the command line read dynamic folders as stored**: they use the messages of
  the last refresh made by the app and never run the query of a folder themselves. An export of a
  dynamic folder that is stale or whose last refresh failed carries a warning with the date of its
  last refresh (on stderr for the command line).

## 0.6.0 (2026-12-02)

### New

- **Search inside attachments**: when it indexes a mailbox, the app extracts the text of PDF,
  Word (`.docx`), PowerPoint (`.pptx`), Excel (`.xlsx`), OpenDocument (`.odt`, `.ods`, `.odp`),
  RTF, plain text, CSV, Markdown, HTML and `.eml` attachments, on your computer, with no model and
  no network connection. A plain search word also matches that text. Under relevance sort, every
  message that matches through its subject, addresses or body comes before the messages found
  only through an attachment. The new operator `attachment:<word>` or `attachment:"<phrase>"` searches
  only the text of attachments. A message whose searched words are found only in the text of an
  attachment shows an **In attachment** badge in the list, its snippet comes from the attachment
  text, and the reading pane says that the search matches the text of an attachment. The app reads attachments of up to
  20 MiB and indexes up to 2 MiB of text per attachment. A corrupt, encrypted or unsupported file
  is skipped without stopping the indexing. Scanned pages and images carry no text (no OCR).
  Word text marked hidden and OpenDocument text set to `display: none` are left out, and
  invisible characters (bidirectional controls, zero-width and tag characters) are removed from
  the extracted text. Ligatures that macOS draws apart in PDF files (`ﬁ`, `ﬂ`) read as their
  letters, so "efficient" and "workflow" are found in a PDF saved from Preview or Pages.
- **Filters panel**: the **Filters** button in the header of the message list opens a panel with
  the top senders, the months as a strip of small bars and the labels of the current search, each
  with its message count. A click on a filter adds `from:"…"`, `label:"…"` or an `after:` and
  `before:` range for a month to the query (AND), and a chip above the message list removes it.
  The months are counted in the time zone of the computer, like `after:` and `before:`, and
  `from:"<address>"` matches that exact address, so the count of a filter and the results of a
  click agree. Removing a chip with the keyboard moves the focus to the next chip.
- **Similar messages**: the reading pane lists the messages closest to the one you read, found
  from the distinctive words of its subject, body, attachment names and attachment text. The
  message itself, the other messages of its conversation and its copies with the same Message-ID
  are left out, and each other conversation appears once. The section is hidden when no message
  is close enough.
- **MCP server**: five new tools. `get_attachment_text` returns the text extracted from one
  attachment (`max_chars` 1,000 to 200,000, default 20,000). `get_statistics` counts the messages
  of a query by `sender`, `domain`, `month` (`YYYY-MM`, in the time zone of the computer), `label`
  or `weekday` (`limit` 1 to 100, default 20). `search_similar` returns up to 50 similar messages. `search_all_mailboxes`
  searches every shared mailbox with one query and merges the results by date or relevance, each
  item with its mailbox id. `export_messages` writes messages, chosen by `ids` or by `query`, into
  the export directory as one `.mbox` file (mboxrd) or as a zip of `.eml` files named
  `<id>-<subject>.eml`, each dated with its message. One export holds 10,000 messages and 2 GiB
  at most, the file appears only once complete, and an existing file is replaced only with
  `overwrite: true`. The server also
  offers three prompts, `summarize_thread`, `find_messages_about` and `who_writes_about`, and two
  resources per mailbox, `mbox://<id>/tags` and `mbox://<id>/folders`. `search_messages` items
  carry `attachment_match: true` when the searched words matched only the text of an attachment.
  `get_attachment_text` adds the flag `hidden_text_suspected` when the document holds text that
  its reader does not see (hidden or white Word text, OpenDocument `display: none`, invisible PDF
  text).
- **Command line**: `--stats <mailbox> [<query>] --group-by sender|domain|month|label|weekday`
  counts messages, `--similar <mailbox> <id>` lists similar messages,
  `--attachment-text <mailbox> <id> <index>` prints the text of an attachment, and
  `--search-all [<query>]` searches every ready mailbox of the app. `--export <mailbox>` with
  `--query` or `--ids`, `--format mbox|eml_zip` and `--out <dir>` writes one `.mbox` or `.zip`
  file into that folder and prints its path. `--json` prints the same JSON as the matching MCP
  tool.

### Changes

- **Indexes are rebuilt once**: the index format changed to hold the text of attachments and the
  sender domain. After the update, each mailbox shows **Index needs rebuilding** and is indexed
  again from its file the first time you open it. The `.mbox` file is only read, and tags and
  virtual folders stay in place. Reading attachments makes indexing slower and the index larger.
  On a test mailbox of 10,000 messages with 8,000 PDF and Word attachments, indexing took about
  twice as long as in 0.5.1 (2.6 seconds instead of 1.3) and the index grew from 7 MB to 34 MB.
- **The command line can write one file**: `--export` writes a new file into the folder given by
  `--out`. Every other command still only reads.

### Good to know

- **`export_messages` uses the export directory**: it answers `export_dir_not_set` when
  **Export directory for attachments** is empty, like `save_attachment`, and needs no other
  permission. Choose a folder that does not open, run or sync files automatically.
- **Statistics follow the local time zone**: `get_statistics`, `--stats` and the Filters panel
  count months and weekdays in the time zone of the computer, the zone of `after:` and `before:`.
- **A quoted address is exact**: `from:"hal@example.com"` (and `to:`, `cc:`, `bcc:`) now finds
  that address only, not `john.hal@example.com`. Without quotes, the address parts still match
  longer addresses.

### Fixes

- **Bounded PDF reading**: a small crafted PDF could make indexing use seconds of CPU and
  gigabytes of memory per thread. The app now reads PDF files with its own content reader and a
  budget for the whole file (64 MiB of decompressed content, 32 MiB of it for object streams,
  4 MiB per page, each shared content read once), stops a file at its time budget inside a page,
  reads at most two PDF, Office or OpenDocument files at once whatever the number of indexing
  threads, and cuts the attachment being read when a message spends its 30 seconds.
- **Exports never replace mail**: `export_messages` and `save_attachment` refuse to write over the
  file of any mailbox that the app opened, shared with MCP or not, even with `overwrite: true`,
  and refuse every write when the export directory lies inside a folder of messages that the app
  opened.
- **Disk quota for MCP files**: one MCP session writes at most 4 GiB of files in total, and never
  more than half of the free space of the export disk.
- **Audit log kept**: the arguments of `prompts/get` are summarised like those of the tools (a
  message id or `(invalid)`), invisible characters are removed from the logged queries, and one
  audit line holds at most 4 KiB, so a client cannot push earlier lines out of the log.
- **Hidden text flagged**: `get_attachment_text` reports `hidden_text_suspected` for documents
  with hidden text, and the snippets of the app no longer show bidirectional or zero-width
  characters taken from attachments.

## 0.5.1 (2026-12-02)

### New

- **Linux**: each release now offers `Mbox Viewer_<version>_amd64.AppImage` and
  `Mbox Viewer_<version>_amd64.deb` for x86_64 Linux. They are built on Ubuntu 22.04, so they need
  glibc 2.35 or later: Ubuntu 22.04, Debian 12, Linux Mint 21, Fedora 36, openSUSE Tumbleweed and
  later releases. RHEL 9, Debian 11 and Ubuntu 20.04 are too old (`version 'GLIBC_2.35' not
  found`). The `.deb`
  package depends on `libwebkit2gtk-4.1-0`, `libgtk-3-0` and `xdg-utils`, which
  `sudo apt install ./<file>.deb` installs. It puts the app in `/usr/bin/mbox-viewer` with a menu
  entry and associates `.mbox` files with it. The AppImage runs from any folder once it is made
  executable (`chmod +x`). The app keeps its data in `~/.local/share/com.mboxviewer.viewer/`
  (`$XDG_DATA_HOME/com.mboxviewer.viewer/` when that variable is set) and its logs in the `logs`
  subfolder, and the size and position of its window in `~/.config/com.mboxviewer.viewer/`.
  Attachments you open go to `$XDG_RUNTIME_DIR/com.mboxviewer.viewer/attachments/` (or
  `~/.cache/com.mboxviewer.viewer/attachments/`), a folder that only your account can read, never
  to the shared `/tmp`. Menus and shortcuts are the same as on Windows (**File › Settings…**,
  `Ctrl+,`), and the File menu has its own **Close Window** (`Ctrl+W`) and **Quit** (`Ctrl+Q`)
  items, which GTK does not provide. A double-click on a `.mbox` file whose name is not valid
  UTF-8, such as an old Latin-1 name, opens it instead of stopping the app.
- **MCP server on Linux**: the server, the copied client configurations and the Claude Desktop
  extension work on Linux. Inside an AppImage, the app runs from a temporary mount point that
  changes at each launch, so the copied configurations and the exported extension use the
  `.AppImage` file itself. Each release also attaches `Mbox Viewer_<version>_linux.mcpb`, whose
  server is the plain executable and needs the WebKitGTK 4.1 libraries on the computer. An
  extension exported from the AppImage holds the AppImage file (about 100 MB) and needs FUSE 2.
  An AppImage on removable media (`/media/`, `/run/media/`) gets the same warning as a Mac app
  run from a disk image, and the export refuses it.
- **Command line**: the app executable lists, searches and reads the mailboxes indexed by the app
  from a terminal, without opening a window, even while the app is open.
  `--list-mailboxes` prints each mailbox with its id, kind, status, message count, date range and
  path. `--search <mailbox> [<query>]` searches one mailbox with the query language of the app,
  with `--limit` (1 to 1000, default 50), `--offset` and `--sort`. `--message <mailbox> <id>`
  prints the headers, the attachment list and the text of a message (`--max-chars` cuts it), and
  `--thread <mailbox> <id>` prints its thread. `--labels <mailbox>` and
  `--tags-and-folders <mailbox>` list the labels, tags and folders with their counts (every label,
  without the 100-label limit of the MCP tool). `<mailbox>` is the id, the name or the start of
  the name, without regard to case or to how accents are encoded in the file name. `--json` prints
  the same JSON as the matching MCP tool, and `--help` and `--version` print the usage and the
  version. Exit code 0 means success (a search that finds nothing included), 1 a mailbox or
  message not found, a mailbox not ready or unreadable tags and folders, 2 a wrong command line,
  3 an unreadable data folder and 4 an output that cannot be written. Errors go to standard error
  and leave standard output empty, and search warnings go to standard error with or without
  `--json`.

### Changes

- **Unknown flags no longer open the app**: when the first argument starts with `--` and is not a
  command of the app, the executable prints a usage error and exits with code 2 instead of opening
  a window. A file path as the first argument still opens the app as before.

### Fixes

- **Opened attachments are private on every system**: the temporary copy of an attachment you
  open is now readable by your account only (mode 0600 in a 0700 folder on macOS and Linux), and
  the app refuses a temporary folder that is a symbolic link or belongs to another account
  instead of writing through it. Atomic writes never follow an entry planted at their temporary
  name.
- **The "temporary location" messages** of the MCP settings now also tell Linux users where to
  move the app.

### Good to know

- **The Linux files are not signed**: check them against the `SHA256SUMS.txt` file of the release.
  The release workflow now writes that file over the files of every platform, Linux included.
  The AppImage needs FUSE 2 (`libfuse2`, or `libfuse2t64` on Ubuntu 24.04); without it, start the
  AppImage with `--appimage-extract-and-run`. If the window stays blank with some graphics
  drivers, start the app with `WEBKIT_DISABLE_DMABUF_RENDERER=1`.
- **The command line only reads**: it never indexes a file and never changes the mailbox list, the
  settings, the tags, the folders or the logs, and it writes nothing to the MCP audit log. Open and
  index each mailbox in the app first. It reads the data folder of the app directly under your
  account, so it needs no MCP token and sees every mailbox of the sidebar, shared with agents or
  not. On Windows the executable is a windowed program: an interactive `cmd.exe` does not wait for
  it, so run it with `start "" /wait "<path>" ...` and read `%ERRORLEVEL%`, and in PowerShell use
  `Start-Process -Wait -PassThru -NoNewWindow -RedirectStandardOutput`. The command line reference
  gives both forms.

## 0.5.0 (2026-12-02)

### New

- **Open .eml files**: a single `.eml` file (one message in the standard email format, without an
  mbox envelope) opens as a mailbox named after the file. Several `.eml` files picked or dropped
  together become one mailbox named after their common parent folder. The sidebar shows the number
  of files next to that name, for example "archive (3 files)", so it is not confused with the whole
  folder. Files whose only common folder is the root of a disk, or that sit on different Windows
  drives, are refused with an error that asks for files from a single folder. A folder dropped
  together with the files opens as its own mailbox, even when its name ends in `.eml`.
- **Open Apple Mail .emlx files**: a single `.emlx` file opens the same way. The app reads the byte
  count on the first line and the message that follows, and ignores the property list at the end
  (flags and colors set in Mail are not read). When the byte count is wrong, the message ends where
  the property list starts and the file is counted as an error. A count of zero is refused.
- **Open a folder**: click **Open a folder of .eml files** (welcome screen, or the arrow next to
  **Open**), choose **File › Open Folder…** (`⌘⇧O` / `Ctrl+Shift+O`) or drop a folder onto the
  window. Every `.eml` and `.emlx` file inside it, subfolders included, opens in the order of
  their paths as one mailbox named after the folder. Hidden
  files and folders are skipped, including folders hidden by macOS such as `~/Library`, so opening
  the home folder does not import the Apple Mail store. Files with other extensions are skipped
  too. A symbolic link that leads out of the folder is not followed. A subfolder that cannot be
  read counts as an error instead of disappearing silently. A folder with no mail file is refused
  with an error. A folder with more than 500,000 mail files ends in an error and nothing is
  imported. Files are read one at a time, so a large folder is never held in memory. The folder is
  listed inside the indexing job, so the progress bar and **Cancel** work from the start, and the
  app starts without walking the folders it already knows.
- **Open an Apple Mail export directly**: dropping the `Name.mbox` folder written by **Mailbox ›
  Export Mailbox…** opens the `mbox` file inside it, and the mailbox is named after the folder.
- **Same features as an mbox file**: search, tags, virtual folders and the MCP server work on these
  mailboxes unchanged.

### Good to know

- **The source is imported**: the app writes the messages into an mbox file of its own,
  `imports/<mailbox id>.mbox` in its data folder, then indexes that copy. Each message gets a
  standard `From ` envelope line with the sender (or `MAILER-DAEMON` when there is none) and the
  `Date` header (or the modification date of the file when the header is missing). Body lines
  that start with `From ` are escaped with `>` following the mboxrd convention. The copy takes
  about as much disk space as the mail files, and twice that while a reindex writes the new copy.
  The `.eml` and `.emlx` files are only read. **Cancel**, **Remove from list** and **Reindex** stop
  the import within a fraction of a second, even in the middle of a very large file, whose progress
  is shown as it is copied.
- **Changes to the source**: the mailbox shows **File changed** when an `.eml` or `.emlx` file
  changes size or modification date, checked like an mbox file at startup, on opening and each
  time a message is read. A folder is checked in the background after startup and after opening,
  and again by a search at most once a minute: it shows **File changed** when its number of mail
  files, their total size or the newest modification date changes, and an error when no mail file
  is left or when it grows past 500,000 files. Opening a changed folder again imports it again.
  **Reindex** imports the source again. Tags and virtual folders stay on their messages because
  they are tied to the Message-ID.
- **Remove from list** deletes the imported copy along with the index. The source files stay where
  they are.

## 0.4.1 (2026-12-02)

### New

- **Claude Desktop extension**: **Settings › MCP server (AI agents) › Export the Claude Desktop
  extension** saves a `.mcpb` bundle ([MCP Bundles](https://github.com/modelcontextprotocol/mcpb))
  holding a copy of the app executable, a manifest and an icon. Double-click it to install Mbox
  Viewer in Claude Desktop, then paste the access token into the form Claude Desktop shows (a new
  **Copy token** button copies it alone). The token is never written into the bundle: Claude
  Desktop asks for it as a sensitive setting. No configuration file to edit. The section now
  shows these steps under **Connect a client**; the configuration copy buttons moved under
  **Other ways to connect**. On Windows, an app folder whose path cannot be written in a command
  line still allows the export. On macOS, the export asks you to move the app to the Applications
  folder first when it runs from a quarantined download, a disk image or an external disk. Any
  valid file name works, and a temporary file left by an export that was force quit is cleaned up
  by the next export to the same folder.
- **Bundles on every release**: the release workflow runs the freshly built executable with the
  new `--export-mcpb <path>` option and attaches `Mbox Viewer_<version>_macos.mcpb` and
  `Mbox Viewer_<version>_windows.mcpb` to the GitHub release, next to the installers (and
  uploads them as workflow artifacts on manual runs). `scripts/package.sh` exports the macOS
  bundle into `release/` and lists `.mcpb` files in `SHA256SUMS.txt`. The option never replaces
  an existing file, even one created while the bundle is being written, refuses a path ending in
  a separator before writing anything, and prints the bundle path with `..` and symbolic links
  resolved.

### Fixes

- **Claude Desktop instructions**: the README and the website now give the current menu path
  for the manual method (**Settings › Desktop App › Extensions › Manage › Local MCP Server ›
  Edit Config**) and explain that `mcpServers` is a top-level key to add next to the existing
  keys of `claude_desktop_config.json`, with a before and after example. The extension is now
  the recommended method, and the troubleshooting table covers a bundle refused by macOS and a
  token asked again after an update.

## 0.4.0 (2026-12-02)

### New

- **Local MCP server**: an AI agent on your computer (Claude Desktop, Claude Code, Cursor or any
  MCP client) can search the mailboxes you share with the same query language, read messages
  and threads, and list labels, tags and folders. The client starts the app executable in
  `--mcp` mode and talks to it over stdio: no window, no network port, and it only reads what
  the app has already indexed. Thirteen tools (`list_mailboxes`, `search_messages`, `get_message`, `get_thread`,
  `list_labels`, `list_tags_and_folders`, `suggest_senders`, `create_tag`, `set_message_tags`,
  `create_folder`, `add_to_folder`, `remove_from_folder`, `save_attachment`), one resource per
  shared mailbox (`mbox://<mailbox id>`) and a resource template for its messages
  (`mbox://<mailbox id>/messages/<id>`).
- **Settings › MCP server (AI agents)**: off by default. Turn it on, tick the mailboxes the agent may see,
  optionally allow changes (tags and folders) and choose the only directory where attachments may
  be saved, then copy a ready-made configuration for Claude Desktop, Claude Code or any other
  client. A button regenerates the access token (which revokes every client) and another one
  shows the audit log.
- **Security by default**: the token comes from the operating system's random generator, is
  owned by the app (the interface cannot choose it), is compared in constant time and is passed
  in the `MBOX_VIEWER_MCP_TOKEN` environment variable rather than on the command line. Turning
  the server off or unticking a mailbox applies to the agent's next call. Answers are bounded
  (at most 50 search results per page, 20 by default, 20,000 characters of text per message,
  50 messages per thread),
  contain no raw HTML and no attachment content. Every call is appended to `mcp-audit.jsonl` in
  the logs folder, never with message content. An unreadable settings file means the server is
  off, and `settings.json` is now readable by your account only on macOS.
- **App and agent side by side**: the app and the agent can tag and file messages at the same
  time; each one reloads the annotations file when the other has changed it, under a file lock.
- README and website: a new "Use it from an AI agent (MCP)" section with the client
  configurations, the tool list, the limits, the security model and troubleshooting.

## 0.3.1 (2026-12-02)

### Fixes

- **Sidebar selection**: clicking a label, a tag or a folder no longer accumulates terms in the
  search query (which filtered with an AND). A plain click now shows only that item (the query
  becomes `label:"Inbox"`, `tag:"Client Atlas"` or `folder:"Trips"`), and clicking the item that
  is already the whole query clears it. `⌘`/`Ctrl`+click or `Shift`+click (or `Enter`/`Space`
  with the modifier held) toggles the item in the current query and keeps the rest, to combine
  several items (AND). Labels, tags and folders behave identically, and every item present in
  the query is shown as pressed. The help dialog and the README describe the new behaviour.

## 0.3.0 (2026-12-02)

### New

- **Language setting**: the interface is available in English and French. A new Settings panel
  (gear button in the top bar, **Preferences…** `⌘,` on macOS, **File › Settings…** `Ctrl+,` on
  Windows) lets you pick English, Français or the system language (the default). The change
  applies at once, including dates, numbers, the native menus and the native dialogs, and is
  stored in `settings.json`. The panel also gathers the reading pane and remote images options.
- **Structured backend messages**: errors, search warnings and mailbox status reasons now carry
  a stable code and named parameters (`docs/messages.md`). The interface translates them by code
  instead of matching English text, and falls back to the English text for messages without a
  code.

### Changes

- Message list: the separator between the subject and the preview is now a middle dot (` · `)
  instead of a dash.
- Errors shown in the message list, the reading pane and the raw source view are translated like
  the other errors.

## 0.2.0 (2026-12-01)

### New

- **Tags**: a name and one of 16 colors, several per message. Dots in the list, chips in the
  reading pane, a "Tags" section in the sidebar with counters.
- **Virtual folders**: a message can be in several folders. "Save to folder ▾" adds every result
  of a search (up to 500,000), then you complete the folder through right-click or drag and drop.
  The folder remembers its original query, which can be run again.
- Search operators `tag:"Name"` and `folder:"Name"`, combinable and negatable (`-tag:`).
- Multi-select (`⌘`/`Ctrl`+click, `Shift`+click, `⌘A`/`Ctrl+A`), context menus on messages,
  tags and folders (keyboard accessible), `t` shortcut for tags.
- Annotations stored separately (`annotations/<mailbox>.json`, atomic write) and tied to the
  Message-ID: they survive reindexing. A corrupt file is set aside (`.bak-<date>`) instead of
  being overwritten.
- One-click copy of any displayed address; a `mailto:` link copies the address; `http(s)` links
  open in the browser, including from the HTML body on macOS.

### Fixes (follow-ups from the adversarial review)

- HTML body links (SEC-6): the webview can no longer open a window. `http(s)` goes to the system
  browser, `mailto:` is passed to the interface, everything else is refused.
- "Save attachment" (SEC-10): the native dialog is opened by the backend, which no longer
  accepts a path coming from the webview.
- Concurrent indexing limited to 2 (CONC-5): the next ones are shown as "Queued" and stay
  cancellable.
- Messages deleted by Thunderbird but still present in a non-compacted folder
  (`X-Mozilla-Status`): they are no longer indexed (MBX-5).
- Messages larger than 64 MiB (MBX-8): only their beginning is indexed and displayed, with a body
  cut at 8 MiB and marked `[… content truncated …]`. The raw source and the attachments always
  read the whole message.
- Cancelled or failed indexing on Windows (WIN-3): the partial index is released before being
  deleted.
- Attachments: a part marked `inline` but not displayed in the body is now listed.
- Interface: the initial focus of menus is fixed (Esc no longer closes the message together with
  the menu), and the inline creation form scrolls back into view.
- `tag:`, `-tag:`, `folder:`, `-folder:` views (FE2-1): after removing or adding a tag, or adding
  a message to a folder, the list is refreshed in place (selection and scroll position kept). No
  more skipped messages while scrolling, and rows that no longer match disappear.
- HTML body `mailto:` link on Windows (SEC2-1): the copied address no longer contains a line
  break or an invisible character, and its length is bounded (2,048 bytes). This rule applies to
  every copied address.
- "Save to folder › New folder…" (FE2-2): the suggested name is accepted as is. No more quotation
  marks; for a single-term query, it is the name of the tag or label.
- Message context menu from the keyboard (FE2-3): `Shift+F10` or the Menu key. Focus returns to
  the list when the menus and the tag picker close.
- Tag or folder name errors (duplicate, quotation marks, length…) translated into English
  (FE2-4).
- Dialogs (FE2-5): `Tab` stays inside the dialog, and `Esc` closes it even if focus has left it.
- New tag or folder created but impossible to apply (FE2-6): the dialog says so, and "Retry" only
  retries the application (no more "already exists").
- Tag and folder counters reloaded after reindexing a modified file (FE2-7).
- Context menus and the tag picker close when the page behind them is scrolled (FE2-8).
- Index from a previous format or interrupted indexing (LC-1): the real reason is shown
  ("Index to rebuild") instead of "File modified". The rebuild starts as soon as the mailbox is
  opened.
- Messages without a Message-ID (drafts, notifications…) (ANN-R1): their tags and folders stay on
  the right message when the file changes (message added at the top, deletion, compaction by
  Thunderbird). They were tied to the position of the message in the file and could silently move
  to another message. Annotations of this kind already set are taken over if the file has not
  changed since, otherwise set aside (never reassigned).
- Moved or renamed archive (ANN-R2): reopening the file at its new location restores its tags and
  folders. Removing a mailbox no longer deletes its annotations: they are set aside and come back
  if the same file is reopened.
- Renaming a tag or a folder updates the folders' stored queries (ANN-R3): "Run the original
  search again" stays correct.
- Tagging or filing a message stays fast with many annotations (ANN-R4): annotations file twice
  as compact, and an action with no effect no longer writes anything.
- End of a reindexing (ANN-R5): tagging, filing or searching while the index is being swapped
  waits a few milliseconds instead of failing ("is not ready").
- Messages whose Message-ID is shared by thousands of others (SEC2-3): the first search and each
  tag no longer block the mailbox for seconds.
- HTML body `mailto:` link on macOS (SEC2-2): invisible or bidirectional override characters are
  removed from the address before the toast and the copy.
- Interface permissions reduced to the strict minimum (SEC2-4): opening `http(s)` links only,
  file open dialog, text copy.
- Messages larger than 64 MiB (LC-2): every attachment is listed and can be saved, even those
  located after the first 64 MiB (up to 256 MiB), with its real size; the display truncation is
  reported to the interface.
- Mailboxes waiting for indexing (LC-3): they start in the order they were opened.
- "Save As", open confirmation and "Open…" dialogs (LC-4): attached to the window (sheet on
  macOS), they can no longer be stacked.

### Good to know

- The index format changes (version 4): every already indexed mailbox is rebuilt automatically
  the first time it is opened (the file is not reread elsewhere).
- Message identifiers are no longer necessarily contiguous (deleted Thunderbird messages).
