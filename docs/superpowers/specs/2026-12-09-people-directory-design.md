# People directory: design

Date: 2026-12-09. Status: commissioned by the owner on 2026-12-08 ("l'annuaire des personnes"),
started 2026-12-09 on the owner's request with the details decided by the builder and recorded
here; the owner judges the result on screenshots. Extends the main design
(`2026-12-01-mbox-viewer-design.md`) and the MCP server (`2026-12-02-mcp-server-design.md`).

## 1. Intent

A mailbox is also a list of the people one wrote to and heard from. The directory answers "who is
in this archive, how much did we exchange, when did it start and when did it stop" without
typing a query, and turns any person into the messages exchanged with them in one click. It is
for the person who opens an old export to find a contact again, measure a relationship, or
prepare an extraction (a GDPR request, a hand-over, a dispute) and for the AI agents and scripts
that work on the archive through MCP and the command line.

## 2. Goals

1. For the active mailbox, a list of every distinct e-mail address seen in From, To or Cc,
   with: the display name, the address, the number of messages exchanged, how many came from
   the person and how many were addressed to them, the dates of the first and the last message,
   the number of threads, the number of attachments in those messages.
2. The list is searchable (name, address, domain), sortable on every column, and large lists
   stay fluid (tens of thousands of people).
3. One click on a person shows their card; from the card, one click runs the search of the
   messages from them, to them, all of them, or those with attachments, in the normal message
   list, with the usual query syntax visible in the search bar.
4. The same data is available to agents (`list_people` MCP tool) and scripts (`--people` on
   the command line, JSON or text), like every other feature of the app.
5. Nothing is reindexed: the directory is computed from what the index already stores, once
   per mailbox and per indexing, then cached on disk.

## 3. Non-goals and anti-goals

- No identity merge: two addresses of one person stay two entries (a later feature may group
  them). No "me" detection, so no "sent by me" versus "received by me": the two directions are
  "from this person" and "to this person", which need no owner address.
- No cross-mailbox directory in the app (the app works on one mailbox at a time); the MCP tool
  takes one mailbox like `get_statistics`.
- No editing (no notes, no tags on a person, no address book export). CSV export is a later
  feature.
- Bcc is not counted: it is rarely present and would misstate the recipients.
- Anti-goal: a directory that is slow to open on a 100 000-message mailbox every time. The cache
  exists for this; the first computation shows progress and stays interruptible by closing the
  view.

## 4. Constraints

- Index format stays at version 5: no new field, no reindex (`src-tauri/src/index/schema.rs`).
  The directory reads the stored fields `from_json`, `to_json`, `cc_json`, `date`, `thread_id`
  and `attachment_count`.
- Project rules of `CLAUDE.md`: contracts in `docs/contracts.md` are authoritative and must be
  updated with every usage; every Tauri command has a CLI coverage entry (`cli/spec.rs`,
  `GUI_COVERAGE`); every CLI flag is documented in `docs/contracts.md` and in
  `site-src/docs/{en,fr}/command-line/reference.md`; every MCP tool in
  `site-src/docs/{en,fr}/mcp/tools.md`; UI strings through `src/i18n.ts` in both languages;
  backend user-facing strings with a code in `docs/messages.md`; mock mode keeps working; no
  em dash anywhere; English everywhere except `src/i18n.ts` and the French docs.
- Copy rule of the owner: user-facing text says what the thing does for the reader, never how
  it is built (no "computed from the index", no cache, no field names).
- Style rule of the owner: no lone left accent border on a rounded box.

## 5. Approaches considered

1. **Scan of the stored fields, cached per mailbox (chosen).** A pass over every document of
   the index reads the six stored fields and aggregates in memory; the result is written to
   `indexes/<id>/people.json` with the `indexed_at` of the index and reused until the mailbox
   is reindexed. No schema change, no reindex of existing mailboxes, one aggregation function
   shared by the app, MCP and the CLI (only the app writes the cache: the MCP server and the
   CLI read commands never write in the data folder, `cli/read.rs`, `mcp/mod.rs`). Cost: the
   first opening of the directory on a big mailbox reads every stored document once (the doc
   store is block-compressed and read in document order, so this is a sequential read: a few
   seconds for 100 000 messages, measured in the tests and extrapolated); later openings read
   one JSON file.
2. **New fast fields (`participant_addr`, `thread_id` as FAST) and a columnar collector like
   `get_statistics`.** Fast on every call, consistent with the statistics. Rejected for now: it
   bumps the index format to 6 and rebuilds every existing index on the next opening, minutes on
   a large mailbox, for a feature whose first result is cached anyway. It remains the upgrade
   path if the scan proves too slow; the contract of `get_people` would not change.
3. **Aggregation during indexing, written by the indexer.** Same result as 1 for new indexes but
   nothing for existing ones without a reindex, and it couples the indexer to a feature it does
   not need. Rejected.

## 6. Design

### 6.1 Data

One entry per distinct address (lowercased, trimmed; an `Address` without an address is skipped;
a name alone is skipped). For each message, every address of From, To and Cc counts once even if
it appears twice in the message. Per entry:

| Field | Meaning |
|---|---|
| `address` | lowercased address, the key |
| `name` | the most frequent non-empty display name seen with that address (ties: the first seen); `null` if none |
| `names` | every distinct display name seen, most frequent first, at most 5 |
| `domain` | part after the last `@`, lowercased (`address_domain`) |
| `messages` | number of messages where the address appears in From, To or Cc |
| `from_count` | messages where the address is in From |
| `to_count` | messages where the address is in To or Cc (and not in From; a message from them to themselves counts once, as `from`) |
| `first_date`, `last_date` | min and max of `date` over those messages, seconds UTC; messages with `date` 0 (unknown) are ignored for the dates; both `null` if no dated message |
| `threads` | number of distinct `thread_id` over those messages |
| `attachments` | sum of `attachment_count` over those messages |

The directory is sorted by `messages` descending, then `address`, before caching. Totals carried
with it: `people` (number of entries), `messages` (messages scanned), `indexed_at` of the index
it was computed from, `computed_at`.

### 6.2 Backend

- `MailboxIndex::people(&self, progress: &dyn Fn(u64, u64)) -> Result<PeopleDirectory, AppError>`
  in a new `src-tauri/src/index/people.rs`: for each segment of one `Searcher`
  (`segment_readers()`), opens the store (`get_store_reader`) and iterates the stored documents
  in document order with the segment's alive bitset (`StoreReader::iter`, tantivy 0.27), skipping
  deleted documents. The iterator decodes every stored field of a document, bodies included, so
  the documents are deserialized into a small custom `DocumentDeserialize` type that keeps only
  `from_json`, `to_json`, `cc_json` and `thread_id` and skips the other values; `date` and
  `attachment_count` are read from their fast-field columns by doc id. Aggregates into a
  `HashMap<String, PersonAccumulator>` (a `HashSet<String>` of thread ids per person; bounded in
  practice by the number of threads, acceptable), reports progress every 1 000 documents, returns
  the sorted `PeopleDirectory`.
- Cache file `indexes/<id>/people.json` holding `PeopleDirectory` with the `indexed_at` it was
  computed from; `index/people.rs` offers `load_cache(index_dir, indexed_at) -> Option<..>` and
  `write_cache(index_dir, &directory)`. Only the app writes: `AppState::people(mailbox_id,
  filter)` loads the cache when its `indexed_at` equals the mailbox's current `indexed_at`, else
  computes, writes the cache (best effort: a write failure logs and returns the result anyway)
  and returns. The MCP server and the CLI (`mcp/insight.rs`, on a `ReadyMailbox`) read a valid
  cache when present and otherwise compute in memory without writing; the MCP server keeps an
  in-memory memo of the last 4 directories keyed by (mailbox id, indexed_at) so that paging
  through `list_people` on an uncached mailbox scans once per process. The cache disappears with
  the index directory when a mailbox is removed (`state.rs`, remove) or rebuilt (the staging
  directory is promoted and the old directory deleted, `promote_staged_index`); a test in
  `state.rs` covers both. No cancellation: "interruptible" in section 3 means the app stays
  usable while the scan runs in a blocking task; closing the view drops the result.
- Filtering and sorting happen in the backend too, so the MCP tool and the CLI get the same
  semantics as the app: `PeopleFilter { query: Option<String>, sort: PeopleSort, order: Asc|Desc,
  offset: u32, limit: u32 }`. `query` matches case- and accent-insensitively (the same folding
  as the `text` tokenizer) as a substring of the name, the address or the domain; several words
  must all match. `PeopleSort` is one of `messages` (default), `from`, `to`, `first`, `last`,
  `threads`, `attachments`, `name`, `address`. `limit` is clamped to 1..1000 for MCP and the CLI
  (default 50); the app asks the full list in pages of 5 000 and filters client-side after the
  first load (see 6.3) to keep typing instant.
- Tauri command `get_people(mailbox_id, filter) -> PeopleResponse { total, people: Vec<Person>,
  indexed_at, computed_at }` where `total` is the number of entries after filtering. A second
  command is not needed: progress of the first computation is sent as the existing busy/progress
  mechanism of the app allows (the builder reuses the indexing progress event pattern or a
  dedicated `people-progress` event with `{mailbox_id, done, total}`; name it in the contract).
- MCP tool `list_people` (read tool, after `get_statistics` in `READ_TOOLS`): arguments
  `mailbox` (required, like every tool), `query`, `sort`, `order`, `offset`, `limit`; returns
  `{total, people: [...]}` with the fields of 6.1 (dates as RFC 3339 strings with the local
  offset, through the existing `date_str` helper of `mcp/tools.rs`, like the other tools).
  Audited like the other read tools. Names and addresses are untrusted content: the tool
  description carries the same warning as the others.
- CLI flag `--people` with `--query`, `--sort`, `--order`, `--offset`, `--limit` reused or added
  following `--stats` (`cli/spec.rs`, `cli/args.rs`, `cli/mod.rs`, `cli/render.rs`): text
  rendering is a table (name, address, messages, from, to, first, last, threads, attachments);
  `--json` prints `PeopleResponse`. Exit codes follow the existing convention.
- Errors: `AppError` codes already cover "mailbox not found" and "mailbox not ready"; a new code
  is needed only if the scan fails on an index (`people_scan_failed` with `{mailbox}`), listed in
  `docs/messages.md`, `messages.rs`, `mockMessages.ts`, `i18n.ts`.

### 6.3 App

- Entry point: a "People" item in the sidebar, under the labels of the active mailbox, with the
  number of people once the directory has been loaded in this session (the store keeps the count
  per mailbox; nothing is read at startup) (`data-testid="sidebar-people"`). Keyboard: `g p` is not in use;
  the builder adds it to the shortcuts help if the help lists letter shortcuts, else no shortcut.
- The view replaces the message list and the reading pane in `MainPane` (a new store flag
  `peopleOpen`, exclusive with the message list; `Esc` or the "Back to messages" button closes
  it; selecting a mailbox keeps it open and reloads; a search typed in the top bar closes it and
  runs the search as usual).
- Layout (desktop widths; the app is desktop only):

```
+--------------------------------------------------------------------------------+
| People in "All mail"      [ Filter people...            ]   1 248 people       |
| Back to messages                                                               |
+------------------------------------------------------+-------------------------+
| Person               Messages  From  To   First   Last   Threads  Attach.   | Olivia Bennett         |
| Olivia Bennett          312    140  172  2019-03  2024-11   87      24     | olivia@atlas.design    |
|   olivia@atlas.design                                                       | atlas.design           |
| GitHub                  201    201    0  2020-01  2024-12   201      0     |                        |
|   noreply@github.com                                                        | 312 messages           |
| Liam Carter              98     40   58  2021-06  2024-09   31       9     | 140 from, 172 to       |
| ...                                                                         | 2019-03-04 to          |
|                                                                             | 2024-11-28             |
|                                                                             | 87 threads, 24 attach. |
|                                                                             |                        |
|                                                                             | Also seen as:          |
|                                                                             | O. Bennett, Olivia     |
|                                                                             |                        |
|                                                                             | [All messages]         |
|                                                                             | [From them] [To them]  |
|                                                                             | [With attachments]     |
+-----------------------------------------------------------------------------+------------------------+
```

- Table: virtualized with `@tanstack/react-virtual` (already a dependency), row height fixed,
  two lines per row (name, address under it in the muted colour; a person without a name shows
  the address on the first line and the domain under it). Column headers are buttons that sort
  (click again to flip the order; the active column shows a small arrow). Dates show the month
  and year in the table (a new `formatMonth(date, lang)` in `src/lib/format.ts`, localized like
  `monthLabel` of `src/lib/facets.ts`, for example "Mar 2019" / "mars 2019") and the full date
  in the card (`formatFullDate`). Numbers use the locale's grouping.
- Filter field: client-side over the loaded list, same matching as the backend (a helper in
  `src/lib/people.ts` shared with the mock); the count updates ("37 of 1 248 people"). The
  first load asks the backend for the full list in pages of 5 000 until `total` is reached; above
  50 000 people the view keeps paging on scroll instead (the builder keeps this simple: load all
  pages sequentially, show the rows as they arrive).
- Card (right pane, same width as the reading pane): name, address, domain, the counts, the
  first and last dates, "Also seen as" with the other names, and the action buttons. Each button
  builds a query with the address always in double quotes (an unquoted address also matches its
  parts and longer addresses; only `from:"addr"` is exact, which is why `src/lib/facets.ts`
  writes the quotes itself): all messages `{from:"addr" to:"addr" cc:"addr"}`; from them
  `from:"addr"`; to them `{to:"addr" cc:"addr"} -from:"addr"` (so the result count equals
  `to_count`); with attachments `{from:"addr" to:"addr" cc:"addr"} has:attachment`. Running it
  calls `addHistory(q); runSearch(q)` and closes the view. The address in the card copies on hover,
  like every address in the app (copy icon, usual toast).
- Loading: while the directory is computed the view shows a progress line ("Reading 12 400 of
  98 000 messages") and the rest of the app stays usable; a mailbox still indexing shows the
  same "not ready" state as the message list.
- Empty states: no people (a mailbox with no address at all), no match for the filter.
- Mock mode: `src/api/mock.ts` computes the directory from `mockData.ts` with the shared helper,
  so the E2E tests and the screenshots run without Tauri.
- Strings (English, French): view title "People", filter placeholder "Filter people", counts
  with plurals, column headers, card labels, buttons, empty states, progress line. French:
  "Personnes", "Filtrer les personnes", "De cette personne", "À cette personne", "Tous les
  messages", "Avec pièces jointes", "Aussi vue sous le nom de".

### 6.4 Documentation

- `docs/contracts.md`: command `get_people`, types `Person`, `PeopleFilter`, `PeopleResponse`,
  the progress event, the MCP tool, the CLI flag, a "People directory" section.
- `site-src/docs/{en,fr}/command-line/reference.md` (the flag, required by the tests),
  `site-src/docs/{en,fr}/mcp/tools.md` (the tool). One user page for the app view is deferred to
  the website mention the owner asked to postpone; the owner's note says it happens when the
  feature ships, so this change adds the two reference entries only and leaves the home page and
  the FAQ untouched.
- `CHANGELOG.md`: an "Unreleased" entry (the version bump is the owner's release step).

## 7. Tests

- Rust: `index/people.rs` unit tests on `gmail-takeout-sample.mbox` (30 messages: Sam Owner
  appears in From 5 times and in To of most others; Bob Dupont is in Cc; 6 attachments) with
  exact expected counts computed by hand from the fixture; `rfc2047-subjects.mbox` for the name
  decoding and the lowercase address; a message with the same address in From and Cc counts once;
  unknown dates ignored; thread counting; the cache hit and miss on `indexed_at`; filter and sort
  semantics (accent folding: "garcia" finds "Emma García"); MCP tool tests in `mcp/tools.rs`
  (listing order, argument validation, output shape); CLI tests in `tests/cli_read.rs` (`--people
  --json`, text table, unknown sort rejected); `tests/cli_docs.rs` passes.
- Frontend: vitest on `lib/people.ts` (filter, sort) and on the view (renders rows, sorts on
  header click, card actions produce the expected queries); E2E in `e2e/mbox-viewer.spec.ts`:
  open the directory from the sidebar, filter, click a person, run "From them", the message list
  shows the results and the search bar the query; a `@fr` test on the labels.
- Performance: a Rust test indexes a generated 20 000-message mbox (built in the test) and
  prints the scan time; it asserts under 2 seconds only in release profile (`#[ignore]` in
  debug, with the number printed), so the 100 000-message target of 10 seconds has a measured
  basis. If the target is missed, the builder optimises within index format 5 (partial
  deserialization, fast fields) and reports the measured number; the index format does not
  change in this feature.

## 8. Left to the builder

- The exact tantivy calls to iterate stored documents by segment and the progress granularity.
- Row height, column widths, the arrow glyph, and the exact CSS, within the tokens of `App.css`.
- The `g p` shortcut (only if the help already lists such chords).

## 9. Deviations recorded during implementation

Recorded on 2026-12-09, when the feature was built:

- The person card is a fixed column of 320 px (290 px below a window width of 1 100 px), as in
  the sketch of 6.3, rather than "the same width as the reading pane".
- Any `runSearch(query)` closes the view, not only a search typed in the top bar: a click on a
  label, a folder or a tag closes it too, since the user then navigates to a list of messages.
- Clicking the active mailbox in the sidebar closes the view (selecting another mailbox keeps it
  open and reloads, as written in 6.3).
- The Tauri `Person` JSON keeps `from_count` and `to_count`; the MCP tool `list_people` and the
  CLI `--people` output name them `from` and `to`.
- The MCP tool and the CLI return `next_offset` when more people remain after the page, and the
  MCP page is bounded so that the response stays under the response size cap of the MCP server.
- The card actions "From them", "To them" and "With attachments" are disabled when their count
  is 0.
- After a reindex the directory of that mailbox is dropped from the store, or reloaded when the
  People view is open on that mailbox.
