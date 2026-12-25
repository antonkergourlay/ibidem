# Mbox Viewer: design specification

Date: 2026-12-01. Status: approved for implementation (autonomous mode, decisions documented
below; the user asked for uninterrupted execution).

## 1. Goal

A desktop application for **macOS and Windows** that:

1. opens `.mbox` files (including very large ones: Gmail Takeout exports of several GB);
2. **indexes every message correctly** (decoded headers, text body, attachments, Gmail labels)
   in a persistent way: reopening an already indexed mbox is instant;
3. provides **Gmail-style search**: fast (< 100 ms), operators `from:` `to:` `subject:`
   `has:attachment` `filename:` `label:` `before:` `after:` `older_than:` `newer_than:`
   `larger:` `smaller:` `is:` `in:`, exact phrases, `-` negation, `OR`, parentheses,
   accent- and case-insensitive, highlighted snippets;
4. ships as **distributable executables**: a macOS `.dmg` (universal) and a Windows `.exe`
   installer (NSIS), plus a GitHub Actions workflow to reproduce the builds.

Out of scope for v1: sending/replying to emails, modifying the mbox, IMAP synchronisation,
incremental indexing (a modified mbox is fully reindexed), Apple signing/notarisation and
Authenticode signing (no certificate available, see §9).

## 2. Stack choices and rationale

| Choice | Rejected alternative | Why |
|---|---|---|
| **Tauri 2** (window, menus, native dialogs; UI in the system webview) | Electron (heavy, not native), SwiftUI + WinUI (two code bases), Flutter/Qt (heavy toolchains) | ~10 MB binary, native menus/dialogs/file associations, built-in `.dmg` + `.exe` build, Windows cross-compilation from macOS possible (`cargo-xwin` + NSIS) |
| **Rust** backend | Node on the backend | Streaming parse of GB of mbox and multithreaded indexing without blocking the UI |
| **tantivy 0.27** (Lucene-like full-text engine, pure Rust) | SQLite FTS5 (C, weaker ranking, no facets), Meilisearch (server) | Persistent on-disk index, BM25, fast fields for date sorting and ranges, facets for labels, highlighted snippets, 100% Rust (no C to cross-compile) |
| **mail-parser 1.0** (pure Rust, `full_encoding` feature: CJK charsets ISO-2022-JP, Shift_JIS, GB2312/GBK, Big5, EUC-KR) | mailparse | RFC 2047/2231 decoding, charsets, nested MIME, built-in HTML→text |
| **React 19 + TS + Vite**, `zustand`, `@tanstack/react-virtual`, `dompurify` | Svelte | Well-known ecosystem, virtualised list essential for 1 M messages |

Interpretation of "native interface": window, menu bar, shortcuts, file dialogs, drag and drop
and the `.mbox` association are native (Tauri); the UI is rendered by the system webview
(WebKit on macOS, WebView2 on Windows) with a system font and a light/dark theme that follows
the OS.

## 3. Architecture

```
src-tauri/src/
  main.rs            entry point
  lib.rs             Tauri builder: plugins, state, menu, events, command registration
  error.rs           AppError (thiserror) serialised to the front as {kind, message}
  mbox/              reading the mbox file
    splitter.rs      streaming split → RawMessage {offset, length, bytes}
    message.rs       RawMessage → ParsedMessage (mail-parser), mboxrd unescaping, attachments
  query/             Gmail-style search language → AST (Query)
  index/             tantivy: schema, writing, search, snippets, label facets
    indexer.rs       mbox → index pipeline, parallelised (rayon), progress, cancellation
  state.rs           AppState: mailbox registry, open indexes, indexing jobs
  commands/          Tauri commands (thin: validation + delegation)
src/
  api/types.ts       TS mirror of the Rust DTOs (see docs/contracts.md)
  api/index.ts       selects tauri.ts (invoke) or mock.ts (browser / E2E)
  store.ts           global zustand state
  i18n.ts            fr/en strings
  components/        Sidebar, SearchBar, MessageList, MessageView, Welcome, …
```

### 3.1 "Open an mbox" flow

1. Front: File › Open menu (Cmd/Ctrl+O), button, drag and drop, or `.mbox` association
   → `open_mailbox(path)`.
2. Rust: `mailbox_id = blake3(canonical path)[..16]`. Index directory:
   `app_data_dir/indexes/<id>/`. If `meta.json` exists with the same file size + mtime
   → immediate `Ready` status. Otherwise → `Indexing` status, background job.
3. Job: `MboxSplitter` reads the file as a stream (buffered reads + `memchr`, no mmap: a file
   truncated during the read yields an error, not a SIGBUS) and emits `RawMessage`s; messages
   are parsed in parallel batches (rayon) then added to the tantivy `IndexWriter` (256 MB heap,
   commit every ~20,000 messages). `indexing-progress` event at most 10×/s. An unreadable message
   is counted in `errors` and indexed with whatever could be extracted (subject
   "(unreadable message)" at worst): **never a panic**.
4. End: `mailbox-meta.json` written (size, mtime, message count, errors, date, app version),
   `mailbox-updated` event with `MailboxInfo` (status `Ready`), label facets computed.
5. Cancellation: `cancel_indexing(id)` sets an `AtomicBool`; the partial index is deleted.

### 3.2 "Search" flow

1. Front: typing in the bar (triggered on Enter + 250 ms debounce), advanced filters (popover)
   that produce query text (like Gmail).
2. `search(mailbox_id, query, offset, limit, sort)` → `query::parse` → AST → tantivy query
   (BooleanQuery; free text = `subject^3 OR from^2 OR to OR body OR attachment_names`) →
   sort by `date` (fast field) descending by default, or BM25 relevance → stored fields →
   `SearchResponse {total, items, matched_terms, warnings, took_ms}` with highlighted snippets
   (`<b>…</b>`, HTML-escaped on the Rust side).
3. Empty query → all messages sorted by date descending ("mailbox" view).
4. Pagination through `offset/limit` (50 per page), infinite scrolling on the front.

### 3.3 "Read a message" flow

`get_message(mailbox_id, id)` → position `(offset, length)` read from the index → direct read
of the bytes from the mbox file (seek, no reload) → `parse_message` → `MessageDetail`
(headers, text body, raw HTML body, attachments, messages of the same thread).
The front displays the HTML **sanitized by DOMPurify** in an `<iframe sandbox>` (`srcdoc`,
no scripts, remote images blocked by default with a "Show images" button), otherwise the text
with detected links. Attachments: `save_attachment` (native dialog) and `open_attachment`
(temporary file + default application).

## 4. Index schema (tantivy)

| Field | Type | Options | Use |
|---|---|---|---|
| `id` | u64 | INDEXED, STORED, FAST | sequential identifier in the mbox |
| `offset`, `length` | u64 | STORED | position in the file |
| `message_id`, `thread_id` | STRING | STORED (+ INDEXED for `thread_id`) | conversation thread |
| `date` | i64 (s UTC) | INDEXED, STORED, FAST | sorting, `before:`/`after:`; falls back to the `From_` line, otherwise 0 |
| `from`, `to`, `cc`, `bcc` | TEXT | `email` tokenizer, STORED (JSON `[{name,address}]`) | `from:` searches name or address; `john.doe@ex.com` → `john` `doe` `john.doe@ex.com` `ex.com` |
| `from_addr` | STRING | INDEXED, FAST | sender suggestions, exact filter |
| `subject` | TEXT | `text` tokenizer, STORED | |
| `body` | TEXT | `text` tokenizer, STORED (truncated to 64 KB for snippets) | plain text or HTML→text |
| `attachment_names` | TEXT | `filename` tokenizer, STORED | `filename:` |
| `has_attachment` | u64 0/1 | INDEXED, FAST | `has:attachment` |
| `attachment_count`, `size` | u64 | STORED, FAST (`size` INDEXED) | `larger:`/`smaller:` |
| `labels` | TEXT (`label` tokenizer: one label = one token, plus its slug form `a-b`; case/accents folded) | STORED | `label:`, `is:`, `in:` |
| `label_facet` | FACET `/label/<name>` | | sidebar counters |
| `preview` | STORED only | | first 160 characters of the body |

`text` tokenizer: `SimpleTokenizer` → tokens truncated to 64 bytes → `LowerCaser` →
`AsciiFoldingFilter` ("réunion" = "reunion"). No stemming (Gmail-like precision).
`email` tokenizer: splits on `[^a-z0-9@._-]` then also emits the sub-tokens separated by
`.` `@` `_` `-`, plus the domain. `filename` tokenizer: splits on `[^alnum]` + the full
lowercased name.

## 5. Query language

```
query    := or_expr
or_expr  := and_expr ( ('OR' | '|') and_expr )*
and_expr := unary+                             -- implicit AND; 'AND' accepted and ignored
unary    := '-' atom | atom
atom     := '(' or_expr ')' | '{' unary+ '}'   -- {a b} = a OR b (Gmail syntax)
          | field ':' value | '"' phrase '"' | word
value    := '(' or_expr ')' | '"' phrase '"' | word
```

Operators: `from: to: cc: bcc: subject: body: filename: label: has:attachment
before: after: older_than: newer_than: larger: smaller: is:(unread|read|starred|important)
in:(inbox|sent|drafts|spam|trash|anywhere) thread:`. `is:`/`in:` are aliases of Gmail labels,
English and French names (`Unread`/`Non lus`, `Starred`/`Suivis`, `Inbox`/`Boîte de
réception`, `Sent`/`Envoyés`/`Messages envoyés`…). Word with a trailing `*` → prefix (all
matching terms, no limit; only snippet highlighting is bounded). Accepted dates:
`YYYY/MM/DD`, `YYYY-MM-DD`, `DD/MM/YYYY` (French convention, documented in the help),
`YYYY/MM`, `YYYY`; `older_than:`/`newer_than:` with `d`, `w`, `m`, `y`. Sizes: `10M`,
`500K`, `1G`, bare bytes. Date bounds in the local time zone, `after:` inclusive, `before:`
exclusive. Unknown operator (`foo:bar`) → free text + warning. The parser **never raises an
error**: it returns a best-effort `Query` + `warnings`.

## 6. User interface (Gmail-like)

- **Top bar**: wide central search bar (magnifier, clear, chevron → "Advanced search" popover:
  From, To, Subject, Has the words, Doesn't have, Size, Date, Attachment → generates the query
  text), Open button.
- **Sidebar**: open mailboxes (name, message count, indexing progress bar, context menu:
  reindex / remove), labels of the active mailbox with counters (facets), operator help.
- Virtualised **list**: sender, subject + highlighted snippet, relative date, paperclip,
  label chips; result counter, date/relevance sort, infinite scrolling.
- **Reading pane** (right; can be hidden): headers, labels, attachments (open / save), body,
  "Show images", "Show source", messages of the same thread, previous/next navigation.
- **Home**: empty state with an Open button + drop zone + recent files.
- Shortcuts: `/` focus search, `↑/↓` or `j/k`, `Enter`, `Esc`, `Cmd/Ctrl+O`.
- Automatic light/dark theme, system font, compact density. fr/en texts according to the
  system language (`src/i18n.ts`).
- Mock mode (outside Tauri) with ~40 realistic fake messages → browser development + Playwright.

## 7. Error handling

`AppError {kind, message}` serialised to the front, shown as a toast. File missing on reopening
→ `Missing` status in the sidebar (action: remove). Modified file → `Stale` → automatic
reindexing offered. Individual unreadable message → indexed in degraded form, counted,
viewable ("Show source" shows the raw bytes as lossy UTF-8).

## 8. Performance (targets measured in §10)

- Indexing ≥ 50 MB/s on Apple Silicon (1 GB ≈ 100 k messages in < 30 s), memory < 600 MB.
- Search < 100 ms on 1 M messages (p95), first page displayed in < 200 ms.
- Smooth UI during indexing (work off the main thread, throttled events).

## 9. Packaging and distribution

- macOS: `tauri build --target universal-apple-darwin` → `Mbox Viewer.app` + `.dmg`.
  Ad hoc signature (no developer account): on first launch, right-click › Open
  or `xattr -cr "/Applications/Mbox Viewer.app"`. Documented in `README.md`.
- Windows: from macOS, `tauri build --runner cargo-xwin --target x86_64-pc-windows-msvc
  --bundles nsis` → `Mbox Viewer_x.y.z_x64-setup.exe` (WebView2 downloaded by the installer
  if missing). Unsigned: SmartScreen warning "More info › Run anyway", documented.
- `.github/workflows/release.yml`: `tauri-apps/tauri-action` on `macos-latest` and
  `windows-latest`, triggered by a `v*` tag or manually → downloadable artifacts.
- `scripts/package.sh`: chains the builds and copies the artifacts to `release/`.
- `.mbox` file association declared in `tauri.conf.json`.

## 10. Tests

- Rust: unit tests per module; fixtures `src-tauri/tests/fixtures/*.mbox` covering
  mboxrd (`>From`), "From" at the start of a line in a body without a preceding empty line, CRLF,
  nested multipart, RFC 2047 (UTF-8/ISO-8859-1, base64/QP), ISO-8859-1/Windows-1252 bodies, CJK
  charsets (ISO-2022-JP, GB2312, Shift_JIS, EUC-KR, Big5), attachments (RFC 2231 name), missing/invalid
  Date, duplicated Message-ID, Gmail labels, empty message, non-UTF-8 bytes, giant line. Synthetic
  mbox generator (100 k messages) for an `#[ignore]` performance test.
- Front: vitest (store, i18n, highlighting); Playwright E2E on the mock mode.
- Adversarial review (correctness, HTML rendering security, mbox robustness, performance, Windows
  portability) before packaging.
