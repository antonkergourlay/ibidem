# Mbox Viewer: annotations layer (virtual folders, tags, reading comfort)

Date: 2026-12-01. Complements the main spec (`2026-12-01-mbox-viewer-design.md`). Status:
approved for implementation (user request, detailed decisions taken autonomously).

## 1. Need

The archive is read-only; the user wants to **enrich their reading** without modifying the
file:

1. copy any displayed email address in one click (hover → copy button);
2. click the links in emails (HTML and text) → system browser;
3. **virtual folders**: created from search results, completed manually through drag and drop
   or a context menu; a message can be in several folders;
4. **tags**: a tag = a name + one of 16 colors; several tags per message; find the tagged
   messages;
5. the sidebar lists folders and tags (with counters); rename/delete through right-click;
   right-click on a message → apply tags / add to a folder.

Out of scope: sharing/exporting annotations, dynamic folders (saved queries continuously
re-evaluated: a folder remembers its original query, but its content is static), global tags
across mailboxes.

## 2. Decisions

| Topic | Decision | Reason |
|---|---|---|
| Scope | Folders and tags **per mailbox** | A folder = a set of messages of one file; simple and predictable |
| Persistence | `app_data_dir/annotations/<mailbox_id>.json`, atomic write, versioned | Independent of the index (which can be rebuilt) |
| Message key | `mid:<normalised Message-ID>` if present, otherwise `h:<content hash>` (the v0.2.0 `seq:<id>` position followed the place in the file, not the message: migrated) | Survives reindexing if the file has changed (addition, deletion, compaction); Message-ID or content duplicates share their annotations (accepted) |
| Key → id resolution | On opening (mailbox `ready`), `message_id` becomes an **indexed** tantivy field; one term search per key; in-memory cache updated incrementally | O(N annotated) on opening, instant afterwards |
| Search | New operators `tag:"Name"` and `folder:"Name"` (combinable, negation OK); the AST carries `Tag(String)` / `Folder(String)`, resolved by the state layer into `IdSet(Vec<u64>)` that the index turns into a `TermSetQuery` on `id` | Zero reindexing when tagging; folders of 100 k messages stay fast |
| Folder from a search | Server command that runs the query for **all** ids (cap 500,000) and adds them | Not limited to the loaded page |
| Context menus | Custom HTML component (no native menu) | Colored checkboxes, identical on macOS/Windows |
| Internal drag and drop | Custom **pointer events** (not the HTML5 DnD API) | Tauri's native interception of file drops breaks HTML5 DnD on WebView2 |
| Links | Iframe `sandbox="allow-same-origin"` (still without scripts); the parent intercepts clicks and opens `http(s)` through the opener plugin; `mailto:` → **copies the address** (read-only archive) | Security preserved, consistent UX |
| Clipboard | `clipboard-manager` plugin on the Tauri side, `navigator.clipboard` in the mock, through `Api.copyText` | Reliability in the webview |

## 3. Data model (`annotations/<mailbox_id>.json` file)

```json
{
  "version": 1,
  "tags":    [{ "id": "t_8f3a", "name": "Atlas client", "color": 11, "created_at": 1764600000 }],
  "folders": [{ "id": "f_1c2d", "name": "Invoices 2026", "query": "label:Invoices after:2026", "created_at": 1764600000 }],
  "messages": { "mid:abc@example.com": { "tags": ["t_8f3a"], "folders": ["f_1c2d"] } }
}
```

Colors: index `0..15` → fixed palette (identical in Rust/TS): red, orange, amber, yellow, lime,
green, emerald, teal, cyan, sky, blue, indigo, violet, purple, pink, rose. Tag and folder names:
non-empty, ≤ 60 characters, unique (case-insensitive) within their mailbox.

## 4. Contracts (additions)

Rust: `src-tauri/src/annotations.rs` (store + runtime), `query::Node::{Tag, Folder, IdSet}`,
`MessageSummary.tag_ids: Vec<String>` and `MessageSummary.folder_ids: Vec<String>` filled by
the state layer after each search / `get_message`. tantivy field `message_id` indexed
(STRING) → `APP_VERSION`/schema version incremented (existing indexes are rebuilt).

Tauri commands (all return `AnnotationsView` after a mutation):

| Command | Parameters |
|---|---|
| `get_annotations` | `mailboxId` |
| `create_tag` / `update_tag` / `delete_tag` | `mailboxId, name, color` / `mailboxId, tagId, name?, color?` / `mailboxId, tagId` |
| `create_folder` / `rename_folder` / `delete_folder` | `mailboxId, name, query?` / `mailboxId, folderId, name` / `mailboxId, folderId` |
| `set_message_tags` | `mailboxId, ids: number[], add: string[], remove: string[]` |
| `add_to_folder` / `remove_from_folder` | `mailboxId, folderId, ids: number[]` |
| `add_search_to_folder` | `mailboxId, folderId, query` (cap of 500,000 ids, clear error beyond) |

```ts
interface TagInfo { id: string; name: string; color: number; count: number }
interface FolderInfo { id: string; name: string; query: string | null; count: number; created_at: number }
interface AnnotationsView { mailbox_id: string; tags: TagInfo[]; folders: FolderInfo[] }
```

`Api` (front): `copyText(text)`, `openUrl(url)` (`http`, `https` schemes only; anything else is
refused with a toast), and the methods mirroring the commands above. Mock: in-memory persistence
(+ optional `localStorage`).

## 5. Interface

- **Sidebar**: "Folders" and "Tags" sections under "Labels", each with a "+" button
  (inline creation: name; for a tag, grid of the 16 colors). Rows: folder icon /
  color dot, name, counter. Click → query `folder:"…"` / `tag:"…"`. Right-click →
  Rename, Change color (tag), Run the original search again (folder with a query),
  Delete (confirmation; deleting a tag/folder removes its references). Drop target
  highlighted during a drag.
- **List**: multi-select (Cmd/Ctrl+click, Shift+click, Cmd/Ctrl+A), tag dots on each
  row (3 max + "+n"). Right-click on a row (acts on the selection if the row belongs to it)
  → "Tags" (colored checkboxes + "New tag…"), "Add to folder" (list + "New folder…"),
  "Remove from folder" (when the current query is a `folder:`), "Copy sender address".
  Drag one or several rows (ghost with the count) onto a folder or a tag in the sidebar.
- **List header**: when a query is active, a "Save to folder ▾" button (existing folder or
  "New folder…", suggested name = query) → `add_search_to_folder`.
- **Reading pane**: under the subject, chips for the tags (with a "+" that opens the picker) and
  the folders; every address (From/To/Cc/Bcc/Reply-To, thread, linkified text body, HTML
  `mailto:`) shows a "Copy" button on hover → "Address copied" toast. `http(s)` links → system
  browser; other schemes ignored with a toast.
- **Help**: the two new operators added to the table. Everything is translated fr/en.

## 6. Tests

Rust: store (CRUD, uniqueness, atomicity, corrupt file → `.bak` backup + empty restart),
key → id resolution (with and without Message-ID, duplicates), `tag:`/`folder:` in the parser and
the index (TermSetQuery, negation, combination), `add_search_to_folder` with cap, remapping
after reindexing a modified file. Front: store (multi-select), context menu, tag picker, pointer
DnD (event simulation), address copy, link interception, command mock. Playwright E2E: create a
tag, apply it through right-click, find it through the sidebar, create a folder from a search,
drag a message into it.
