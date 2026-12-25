# People Directory Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A searchable, sortable directory of every correspondent of a mailbox (messages exchanged, from and to counts, first and last dates, threads, attachments) in the app, as an MCP tool and as a CLI flag, computed from the stored fields of the index and cached per mailbox.

**Architecture:** One aggregation function in `src-tauri/src/index/people.rs` scans the stored documents of a `MailboxIndex` (partial deserialization, fast fields for date and attachment count) and returns a `PeopleDirectory`; the same module filters, sorts and pages it, and reads or writes the cache file `people.json` in the index directory. `AppState::people` (app, writes the cache) and `mcp::insight::people_view` (MCP and CLI, read-only, in-memory memo) wrap it. The frontend gets a `peopleOpen` view with a virtualized table and a person card whose buttons run quoted searches in the normal message list.

**Tech Stack:** Rust (tantivy 0.27 `StoreReader::iter`, serde), Tauri 2 commands and events, React 19 + zustand + `@tanstack/react-virtual`, vitest, Playwright.

**Spec:** `docs/superpowers/specs/2026-12-09-people-directory-design.md`

## Global Constraints

- Index format stays 5: no new index field, no reindex (`src-tauri/src/index/schema.rs`).
- Only the app writes `indexes/<id>/people.json`; MCP and CLI read a valid cache or compute in memory (spec 6.2).
- Every Tauri command has a `GUI_COVERAGE` entry (`src-tauri/src/cli/spec.rs`); every CLI flag is in `docs/contracts.md` and `site-src/docs/{en,fr}/command-line/reference.md`; every MCP tool in `site-src/docs/{en,fr}/mcp/tools.md` (tests enforce all three).
- `docs/contracts.md` is authoritative: update it with every new command, type, event, tool, flag.
- UI strings only through `src/i18n.ts`, both languages; backend user-facing strings with a code in `docs/messages.md`, `messages.rs`, `mockMessages.ts`, `i18n.ts` together.
- Card queries always quote the address: `from:"addr"`, `{from:"addr" to:"addr" cc:"addr"}`, `{to:"addr" cc:"addr"} -from:"addr"`, `{from:"addr" to:"addr" cc:"addr"} has:attachment`.
- Dates in MCP and CLI JSON: RFC 3339 with the local offset through `mcp::tools::date_str`.
- No em dash (U+2014) anywhere; everything in English except `src/i18n.ts` French values and the French docs; user-facing copy says what the feature does, never how it is built; no lone left accent border on a rounded box.
- Every shell command that touches cargo or npm starts with `export PATH="/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:/opt/homebrew/opt/llvm/bin:$PATH"`. Never `cargo clean`.
- Commits end with the two trailer lines given by the controller.

## Review Focus

1. The same address in From and Cc of one message counts once, as `from` (Task 1 test `same_address_in_from_and_cc_counts_once`).
2. `Bob@Example.com ` and `bob@example.com` are one entry (Task 1 test `addresses_are_lowercased_and_trimmed`).
3. A message with an unknown date (0) counts in `messages` but not in `first_date`/`last_date` (Task 1 test `unknown_dates_are_ignored_for_the_range`).
4. A stale `people.json` (other `indexed_at`) is ignored and recomputed (Task 1 test `cache_with_another_indexed_at_is_ignored`, Task 2 test `people_cache_is_rewritten_after_a_rebuild`).
5. A person without a display name renders the address on the first line and the domain under it, and the filter "garcia" finds "Emma García" (Task 4 tests `person_without_name_shows_address_then_domain`, `filter_folds_accents`).

---

### Task 1: Aggregation, filtering and cache in `index/people.rs`

**Files:**
- Create: `src-tauri/src/index/people.rs`
- Modify: `src-tauri/src/index/mod.rs` (declare `pub mod people;` and re-export `people::{Person, PeopleDirectory, PeopleFilter, PeopleSort, PeopleOrder, PeopleResponse, DEFAULT_PEOPLE_LIMIT, MAX_PEOPLE_LIMIT, APP_PEOPLE_PAGE}` next to the stats re-exports)
- Test: inline `#[cfg(test)]` in `people.rs`, using the fixture helpers of `src-tauri/src/index/tests.rs` (open an index on `tests/fixtures/gmail-takeout-sample.mbox` the way `index/tests.rs:929` does for statistics)

**Interfaces:**
- Consumes: `MailboxIndex` (`index/mod.rs`), schema field names `F_FROM_JSON`, `F_TO_JSON`, `F_CC_JSON`, `F_THREAD_ID`, `F_DATE`, `F_ATTACHMENT_COUNT` (names as in `schema.rs`; `F_*` constants exist for the fast fields, add the missing ones if a stored field has none), `crate::mbox::message::Address` (JSON `[{name,address}]`), `document::address_domain`, the folding of the `text` tokenizer (`LowerCaser` + `AsciiFoldingFilter`: reuse the tokenizer helper of `index/tokenizers.rs` or `unicode_normalization` already in `Cargo.toml`).
- Produces:

```rust
pub const DEFAULT_PEOPLE_LIMIT: usize = 50;   // MCP and CLI default
pub const MAX_PEOPLE_LIMIT: usize = 1000;     // MCP and CLI maximum
pub const APP_PEOPLE_PAGE: usize = 5000;      // maximum accepted by the index (the app pages by this)

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Person {
    pub address: String,            // lowercased, trimmed
    pub name: Option<String>,       // most frequent non-empty display name, first seen on ties
    pub names: Vec<String>,         // distinct display names, most frequent first, at most 5
    pub domain: Option<String>,     // address_domain(address)
    pub messages: u64,
    pub from_count: u64,
    pub to_count: u64,              // in To or Cc and not in From
    pub first_date: Option<i64>,    // seconds UTC, dates of 0 ignored
    pub last_date: Option<i64>,
    pub threads: u64,               // distinct thread_id
    pub attachments: u64,           // sum of attachment_count
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeopleDirectory {
    pub indexed_at: i64,
    pub computed_at: i64,           // seconds UTC
    pub messages: u64,              // documents scanned
    pub people: Vec<Person>,        // sorted by messages desc, then address asc
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PeopleSort { Messages, From, To, First, Last, Threads, Attachments, Name, Address }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PeopleOrder { Asc, Desc }

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct PeopleFilter {
    #[serde(default)] pub query: Option<String>,
    #[serde(default)] pub sort: Option<PeopleSort>,   // Messages when None
    #[serde(default)] pub order: Option<PeopleOrder>, // Desc for counts and dates, Asc for name and address, when None
    #[serde(default)] pub offset: usize,
    #[serde(default)] pub limit: Option<usize>,       // DEFAULT_PEOPLE_LIMIT when None; clamped to 1..=APP_PEOPLE_PAGE
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeopleResponse {
    pub total: u64,                 // entries after the filter
    pub offset: usize,
    pub limit: usize,
    pub people: Vec<Person>,
    pub indexed_at: i64,
    pub computed_at: i64,
}

impl MailboxIndex {
    /// Scans every stored document once. `progress(done, total)` every 1 000 documents and at the end.
    pub fn people(&self, indexed_at: i64, progress: &mut dyn FnMut(u64, u64)) -> Result<PeopleDirectory>;
}
impl PeopleDirectory {
    pub fn select(&self, filter: &PeopleFilter) -> PeopleResponse;
}
/// Words of `query` folded (lowercase, accents removed); every word must be a substring of the folded name, address or domain.
pub fn matches(person: &Person, words: &[String]) -> bool;
pub fn fold(text: &str) -> String;
pub fn query_words(query: &str) -> Vec<String>;
pub fn load_cache(index_dir: &Path, indexed_at: i64) -> Option<PeopleDirectory>;   // None if missing, unreadable, or other indexed_at
pub fn write_cache(index_dir: &Path, directory: &PeopleDirectory) -> Result<()>;   // writes people.json.tmp then renames
pub const CACHE_FILE: &str = "people.json";
```

Sorting in `select`: `name` and `address` compare folded strings, `None` names after every name; ties on every sort fall back to `messages` desc then `address` asc. Reading the documents: per segment of one searcher, `segment_reader.get_store_reader(1)`, `store.iter::<PeopleDoc>(segment_reader.alive_bitset())` where `PeopleDoc` implements `tantivy::schema::document::DocumentDeserialize` and keeps only the four needed fields (see `~/.cargo/registry/src/*/tantivy-0.27.0/src/schema/document/` for the trait and `TantivyDocument`'s implementation to copy the skipping); `date` and `attachment_count` from `segment_reader.fast_fields().i64(..)` / `.u64(..)` by `DocId`.

- [ ] **Step 1: Write the failing tests** (in `people.rs`, `mod tests`)

```rust
#[test] fn takeout_fixture_directory_matches_the_hand_count() {
    // index tests/fixtures/gmail-takeout-sample.mbox; indexed_at = 1
    let dir = index.people(1, &mut |_, _| {}).unwrap();
    assert_eq!(dir.messages, 30);
    assert_eq!(dir.people.len(), 11);
    let sam = &dir.people[0];
    assert_eq!((sam.address.as_str(), sam.name.as_deref()), ("sam.owner@example.net", Some("Sam Owner")));
    assert_eq!((sam.messages, sam.from_count, sam.to_count, sam.threads, sam.attachments), (30, 5, 25, 19, 6));
    assert_eq!((date(sam.first_date), date(sam.last_date)), ("2024-01-08", "2024-09-15")); // date() = YYYY-MM-DD UTC
    let bob = find(&dir, "bob.dupont@example.com");
    assert_eq!((bob.messages, bob.from_count, bob.to_count, bob.threads, bob.attachments), (5, 2, 3, 2, 2));
    let emma = find(&dir, "emma.garcia@example.es");
    assert_eq!(emma.name.as_deref(), Some("Emma García"));           // RFC 2047 decoded by the parser
    assert_eq!((emma.messages, emma.from_count, emma.to_count, emma.threads), (3, 2, 1, 1));
    let github = find(&dir, "notifications@github.example");
    assert_eq!((github.messages, github.from_count, github.to_count, github.threads), (4, 4, 0, 1));
    assert_eq!(github.domain.as_deref(), Some("github.example"));
    assert_eq!(dir.people[1].address, "bob.dupont@example.com");    // 5 messages, before the 5 of newsletter@techweekly.example
    assert_eq!(dir.people[2].address, "newsletter@techweekly.example");
}
#[test] fn same_address_in_from_and_cc_counts_once()            // one synthetic message From a, Cc a, To b: a.messages 1, a.from_count 1, a.to_count 0
#[test] fn addresses_are_lowercased_and_trimmed()               // From "Bob@Example.com " and From "bob@example.com": one entry, messages 2
#[test] fn unknown_dates_are_ignored_for_the_range()            // two messages, one with no Date header: messages 2, first == last == the dated one; a person seen only in undated messages has None dates
#[test] fn name_is_the_most_frequent_and_names_keeps_five()     // "A. B" twice, "Alice B" once: name "A. B", names ["A. B","Alice B"]; seven distinct names: names.len() == 5
#[test] fn select_filters_sorts_and_pages()                     // fixture: query "garcia" -> total 1 (emma); query "example.fr" -> alice; sort name asc -> "Alice Martin" first, None names last; sort first asc -> earliest first; offset 10 limit 5 -> 1 person; limit 0 -> clamped to 1; limit 9999 -> 5000
#[test] fn matches_needs_every_word()                           // ["sam","example.net"] matches sam; ["sam","github"] does not
#[test] fn cache_round_trip_and_stale_cache_is_ignored()        // write_cache then load_cache(dir, 1) == Some(same); load_cache(dir, 2) == None; corrupt file -> None
#[test] #[ignore] fn scan_of_20_000_messages_is_fast()          // build an mbox of 20 000 generated messages (200 senders, 3 recipients each) in a temp dir, index it, time index.people(); print the duration; assert < 2 s only when cfg!(debug_assertions) is false
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cd src-tauri && cargo test people:: -- --nocapture`
Expected: compilation error (`people` module missing)

- [ ] **Step 3: Implement `people.rs` as specified in Interfaces**

- [ ] **Step 4: Run the tests to verify they pass**

Run: `cd src-tauri && cargo test people:: -- --nocapture && cargo test people:: -- --ignored --nocapture`
Expected: all PASS; the ignored test prints the scan time (report it)

- [ ] **Step 5: Lint**

Run: `cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo clippy --no-default-features --all-targets -- -D warnings`
Expected: no warning

- [ ] **Step 6: Commit**

```bash
git add src-tauri/src/index/people.rs src-tauri/src/index/mod.rs
git commit -m "People directory: aggregation, filtering and cache of the correspondents of an index"
```

---

### Task 2: `AppState::people`, the `get_people` command and the progress event

**Files:**
- Modify: `src-tauri/src/state.rs` (new method near `statistics`, state.rs:2258; cache deletion covered by the existing removal at state.rs:1648 and `promote_staged_index` state.rs:4379)
- Modify: `src-tauri/src/commands/mod.rs` (new command after `get_statistics`, commands/mod.rs:253)
- Modify: `src-tauri/src/gui.rs:113-166` (register `get_people`)
- Modify: `src-tauri/src/cli/spec.rs:724+` (`("get_people", Coverage::Cli("--people"))`; the flag itself comes in Task 3, so this entry is added in Task 3 together with the flag: in this task add it with `Coverage::Cli("--people")` only if the coverage test accepts an unknown flag, else leave the entry to Task 3 and note it in the report)
- Modify: `docs/contracts.md` (commands table line 44: `get_people`; events section line 55: `people-progress`; a new "People directory (v0.13)" section after "Surfaces (v0.6)" describing the types of Task 1, the cache file and who writes it)
- Test: `src-tauri/src/state.rs` tests (near state.rs:7641), `src-tauri/tests/end_to_end.rs` if a command-level harness exists there

**Interfaces:**
- Consumes: Task 1 types and functions; `AppState::get_index`, `index_dir(mailbox_id)` (state.rs:1085), the mailbox's `indexed_at` (`MailboxMeta.indexed_at`, state.rs:283), the `Emitter` pattern of `commands/mod.rs:144` (`emitter_for`) and the existing progress events (see `EVENT_*` constants in `commands/mod.rs` and `docs/contracts.md:55`).
- Produces:

```rust
// state.rs
pub const EVENT_PEOPLE_PROGRESS: &str = "people-progress";
#[derive(Clone, Serialize)] pub struct PeopleProgress { pub mailbox_id: String, pub done: u64, pub total: u64 }
impl AppState {
    /// Cache hit when people.json has the mailbox's indexed_at; else computes, emits progress, writes the cache (best effort, logged on failure).
    pub fn people(&self, mailbox_id: &str, filter: &PeopleFilter, emitter: Option<Arc<dyn Emitter>>) -> Result<PeopleResponse>;
}
// commands/mod.rs
#[tauri::command] pub async fn get_people(app: AppHandle<R>, state: State<'_, AppState>, mailbox_id: String, filter: PeopleFilter) -> Result<PeopleResponse>;
```

- [ ] **Step 1: Write the failing tests** (state.rs test module)

```rust
#[test] fn people_computes_then_reads_the_cache()        // open the takeout fixture through the AppState test harness; first call: PeopleResponse.total 11 and people.json exists with indexed_at == mailbox indexed_at; truncate people.json to "{}"; second call still returns 11 (cache unreadable -> recomputed and rewritten, file valid again)
#[test] fn people_cache_is_rewritten_after_a_rebuild()    // call people (cache written); reindex the mailbox through the harness; the cache file is gone or has the new indexed_at after the next call; the response is the same 11 people
#[test] fn people_of_an_unknown_mailbox_is_mailbox_not_found()
#[test] fn people_passes_the_filter_through()             // filter query "github" -> total 1
```

- [ ] **Step 2: Run them to verify they fail**

Run: `cd src-tauri && cargo test people_ -- --nocapture`
Expected: compilation error (`AppState::people` missing)

- [ ] **Step 3: Implement `AppState::people`, `get_people`, the registration, the event**

- [ ] **Step 4: Run the tests and the coverage test**

Run: `cd src-tauri && cargo test people_ && cargo test gui_coverage`
Expected: PASS (if the coverage test fails on the missing `--people` flag, add the `GUI_COVERAGE` entry now and let Task 3 add the flag; the test only checks names and kinds)

- [ ] **Step 5: Update `docs/contracts.md`** (command row, event row, new section)

- [ ] **Step 6: Lint and commit**

Run: `cd src-tauri && cargo clippy --all-targets -- -D warnings`

```bash
git add src-tauri/src/state.rs src-tauri/src/commands/mod.rs src-tauri/src/gui.rs src-tauri/src/cli/spec.rs docs/contracts.md
git commit -m "People directory: get_people command with a per-mailbox cache and a progress event"
```

---

### Task 3: `list_people` MCP tool and `--people` CLI flag

**Files:**
- Modify: `src-tauri/src/mcp/tools.rs:70-82` (`READ_TOOLS` becomes 12 entries, `LIST_PEOPLE` after `GET_STATISTICS`), `run_tool` dispatch (tools.rs:172), audit summary (tools.rs:300)
- Modify: `src-tauri/src/mcp/insight.rs` (`list_people`, `people_view`, the memo)
- Modify: `src-tauri/src/mcp/server.rs:354+` (tool definition after `get_statistics`; the listing-order test server.rs:700-730 and the untrusted check server.rs:795)
- Modify: `src-tauri/src/cli/spec.rs` (`command!("--people", Read, "Read", "--people <mailbox> [--query TEXT] [--sort FIELD] [--order asc|desc] [--offset N] [--limit N] [--json]", "Lists the people of a mailbox with how many messages were exchanged, when, in how many threads and with how many attachments.", [...])`, the JSON description at spec.rs:871, `GUI_COVERAGE` entry if Task 2 left it)
- Modify: `src-tauri/src/cli/args.rs` (`Command::People { mailbox, query, sort, order, offset, limit }`, parsing like `Stats` at args.rs:1160; `--sort` and `--order` values validated: unknown value is the usual argument error), `src-tauri/src/cli/mod.rs:599` (execution through `insight::people_view`), `src-tauri/src/cli/render.rs:357` (text table)
- Modify: `docs/contracts.md` (MCP tools table line 388; CLI tables lines 670 and 1874; the "People directory" section of Task 2 gains the MCP and CLI paragraphs), `site-src/docs/en/command-line/reference.md` and `site-src/docs/fr/command-line/reference.md` (the `--people` row in the Read table, `--sort` and `--order` and `--query` rows in the options table extended), `site-src/docs/en/mcp/tools.md` and `site-src/docs/fr/mcp/tools.md` (one row in each of the two tables, version 0.13.0)
- Test: `src-tauri/src/mcp/tools.rs` tests (after `statistics_group_the_results_and_resolve_tags`, tools.rs:2784), `src-tauri/tests/cli_read.rs`, `src-tauri/tests/cli_docs.rs` (must pass), `src-tauri/tests/mcp.rs` if it lists tools

**Interfaces:**
- Consumes: Task 1 (`PeopleFilter`, `PeopleDirectory::select`, `load_cache`), `ReadyMailbox` (`mcp/catalog.rs:172`, fields `meta` with `indexed_at`, `index`, and the index directory through `index_dir(data_dir, &meta.id)`), `open_allowed`, `Args::{opt_str, clamped}`, `date_str`, `Hygiene::line` for names and addresses (`MAX_HEADER_CHARS`).
- Produces:

```rust
// insight.rs
pub(crate) fn list_people(ctx: &Ctx, settings: &Settings, registry: &Registry, args: &Args<'_>) -> Result<Value, ToolError>;
/// Shared by the tool and `--people`: cache if valid, else memo (last 4, keyed by (mailbox id, indexed_at), a process-wide Mutex<VecDeque>), else compute without writing.
pub(crate) fn people_view(mailbox: &ReadyMailbox, filter: &PeopleFilter) -> Result<Value, ToolError>;
```

JSON of `people_view`: `{ "total", "offset", "limit", "people": [ { "address", "name", "names", "domain", "messages", "from", "to", "first_date", "last_date", "threads", "attachments" } ] }` (`from`/`to` are the JSON names of `from_count`/`to_count`; dates through `date_str`, omitted when null; `name` omitted when null; `names` omitted when empty). Tool arguments: `mailbox` (required), `query` (string, max 200), `sort` (enum of the nine values), `order` (`asc`|`desc`), `offset` (0..100000), `limit` (1..1000, default 50, clamped). Text rendering (`render::people`): a table with columns Name, Address, Messages, From, To, First, Last, Threads, Attachments (dates as `YYYY-MM-DD` local), then a line `"<n> people (showing <k>)"`; `"No person in this mailbox."` when total is 0.

- [ ] **Step 1: Write the failing tests**

```rust
// mcp/tools.rs
#[test] fn list_people_returns_the_directory_sorted_and_paged()   // harness mailbox of three messages (a@example.com -> b@example.com, with Cc c@example.com once): total 3; people[0] is a with messages 3, from 3, to 0; query "c@" -> total 1; limit 5000 -> limit 1000; sort "nope" -> invalid argument error; missing mailbox -> the usual error
#[test] fn list_people_is_in_the_read_tools_after_get_statistics()
// tests/cli_read.rs
#[test] fn people_json_and_text()                                   // --people <mailbox> --json on the takeout fixture: total 11, people[0].address sam.owner@example.net, people[0].from 5; text output contains "Sam Owner" and "11 people"
#[test] fn people_rejects_an_unknown_sort()                         // exit code of an argument error, stderr names --sort
```

- [ ] **Step 2: Run them to verify they fail**

Run: `cd src-tauri && cargo test list_people && cargo test --test cli_read people`
Expected: compilation errors

- [ ] **Step 3: Implement the tool, the memo, the flag, the parsing, the execution and the rendering**

- [ ] **Step 4: Update the docs** (contracts, both reference pages, both tools pages); run `npm run docs:check`

- [ ] **Step 5: Run the tests**

Run: `cd src-tauri && cargo test list_people && cargo test --test cli_read && cargo test --test cli_docs && cargo test --test mcp && cargo test gui_coverage`
Expected: PASS

- [ ] **Step 6: Lint both feature sets and commit**

Run: `cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo clippy --no-default-features --all-targets -- -D warnings`

```bash
git add src-tauri/src/mcp src-tauri/src/cli src-tauri/tests docs/contracts.md site-src/docs
git commit -m "People directory: list_people MCP tool and --people command line flag"
```

---

### Task 4: The People view in the app

**Files:**
- Modify: `src/api/types.ts` (types), `src/api/index.ts` (`getPeople`, `onPeopleProgress`), `src/api/tauri.ts`, `src/api/mock.ts` (`getPeople` on the mock data)
- Create: `src/lib/people.ts`, `src/lib/people.test.ts`
- Modify: `src/lib/format.ts` (`formatMonth`)
- Modify: `src/store.ts` (state and actions), `src/i18n.ts` (keys below, both languages), `src/components/Sidebar.tsx` (item under the labels), `src/App.tsx` (`MainPane` branch, Escape)
- Create: `src/components/PeopleView.tsx`, `src/components/PeopleCard.tsx`, `src/components/PeopleView.css`, `src/components/people.test.tsx`
- Modify: `docs/contracts.md` ("People directory" section: the frontend paragraph: store fields, paging, queries)

**Interfaces:**
- Consumes: Task 2 command and event; `useVirtualizer` as in `MessageList.tsx:398`; `runSearch`, `addHistory`, `selectMailbox` of the store; `formatFullDate`, `formatNumber` (`src/lib/format.ts`); `monthLabel` pattern (`src/lib/facets.ts:174`); toast helper of the store for "Copy address".
- Produces:

```ts
// types.ts
export type PeopleSort = "messages" | "from" | "to" | "first" | "last" | "threads" | "attachments" | "name" | "address";
export type PeopleOrder = "asc" | "desc";
export interface Person { address: string; name: string | null; names: string[]; domain: string | null; messages: number; from_count: number; to_count: number; first_date: number | null; last_date: number | null; threads: number; attachments: number }
export interface PeopleFilter { query?: string; sort?: PeopleSort; order?: PeopleOrder; offset?: number; limit?: number }
export interface PeopleResponse { total: number; offset: number; limit: number; people: Person[]; indexed_at: number; computed_at: number }
export interface PeopleProgress { mailbox_id: string; done: number; total: number }
// api/index.ts
getPeople(mailboxId: string, filter: PeopleFilter): Promise<PeopleResponse>;
onPeopleProgress(cb: (p: PeopleProgress) => void): Promise<() => void>;   // same shape as the existing event subscriptions of the Api
// lib/people.ts
export function fold(text: string): string;                                   // lowercase + NFD strip of combining marks
export function filterPeople(items: readonly Person[], query: string): Person[];
export function sortPeople(items: readonly Person[], sort: PeopleSort, order: PeopleOrder): Person[]; // same tie rules as Rust
export function defaultOrder(sort: PeopleSort): PeopleOrder;                   // asc for name and address, desc otherwise
export function personQueries(address: string): { all: string; from: string; to: string; attachments: string };
export function aggregatePeople(messages: readonly { from: Address[]; to: Address[]; cc: Address[]; date: number | null; thread_id: string; attachment_count: number }[]): Person[]; // the mock's backend
// format.ts
export function formatMonth(ts: number | null, locale: string): string;       // "Mar 2019" / "mars 2019", "" for null
// store.ts
peopleOpen: boolean; peopleSelected: string | null; peopleFilter: string; peopleSort: PeopleSort; peopleOrder: PeopleOrder;
people: { mailboxId: string; status: "loading" | "ready" | "error"; items: Person[]; total: number; progress: PeopleProgress | null; error: string | null } | null;
peopleCounts: Record<string, number>;   // mailbox id -> total, for the sidebar
openPeople(): void; closePeople(): void; loadPeople(mailboxId: string): Promise<void>; selectPerson(address: string | null): void;
setPeopleFilter(q: string): void; setPeopleSort(sort: PeopleSort): void;   // same sort again flips the order
runPersonQuery(kind: "all" | "from" | "to" | "attachments"): void;         // builds the query, addHistory, runSearch, closePeople
```

`loadPeople` requests `{ sort: "messages", order: "desc", offset, limit: 5000 }` repeatedly until `items.length >= total`, appending rows as they arrive; `runSearch(query)` with a query typed in the search bar sets `peopleOpen: false`; `selectMailbox` keeps `peopleOpen` and calls `loadPeople` for the new mailbox. i18n keys (English values; French given in the spec 6.3): `people.title` "People", `people.back` "Back to messages", `people.filter` "Filter people", `people.count_one`/`people.count_other` "{count} person"/"{count} people", `people.filtered` "{shown} of {count} people", `people.loading` "Reading {done} of {total} messages", `people.empty` "No one yet: this mailbox has no sender or recipient.", `people.noMatch` "No one matches the filter.", `people.col.person` "Person", `people.col.messages` "Messages", `people.col.from` "From", `people.col.to` "To", `people.col.first` "First", `people.col.last` "Last", `people.col.threads` "Threads", `people.col.attachments` "Attachments", `people.sortBy` "Sort by {column}", `people.card.messages_one`/`_other`, `people.card.fromTo` "{from} from, {to} to", `people.card.range` "{first} to {last}", `people.card.threads_one`/`_other`, `people.card.attachments_one`/`_other`, `people.card.alsoSeenAs` "Also seen as", `people.action.all` "All messages", `people.action.from` "From them", `people.action.to` "To them", `people.action.attachments` "With attachments", `people.action.copy` "Copy address", `people.copied` "Address copied", `people.selectHint` "Select a person to see the details.", `sidebar.people` "People". Test ids: `sidebar-people`, `people-view`, `people-filter`, `people-count`, `people-row`, `people-header-<sort>`, `people-card`, `people-action-all|from|to|attachments|copy`, `people-back`, `people-empty`, `people-loading`.

Layout: `MainPane` returns `<section className="main split people"><PeopleView /></section>` when `peopleOpen` (and the mailbox is ready; otherwise the existing `MailboxState`); `PeopleView` renders the header row (title with the mailbox name, back button, filter input, count), the table (sticky header buttons, virtualized two-line rows, selected row highlighted with `aria-selected`), and `<PeopleCard />` on the right (the `people.selectHint` text when nothing is selected). Row height 52 px; numeric columns right-aligned; the card uses the tokens of `App.css` and the look of the reading pane header. Escape in `App.tsx` closes the view when no modal is open.

- [ ] **Step 1: Write the failing unit tests**

```ts
// lib/people.test.ts
test("filter_folds_accents", ...)                 // filterPeople([{name:"Emma García", address:"emma.garcia@example.es", ...}], "garcia").length === 1; "garcia example.es" matches; "garcia github" does not
test("sortPeople orders and breaks ties", ...)    // name asc puts null names last; messages desc ties by address asc
test("personQueries quotes the address", ...)     // from === 'from:"a@b.c"'; to === '{to:"a@b.c" cc:"a@b.c"} -from:"a@b.c"'; all === '{from:"a@b.c" to:"a@b.c" cc:"a@b.c"}'; attachments === all + ' has:attachment'
test("aggregatePeople counts like the backend", ...) // three messages as in Task 3's MCP test: a messages 3 from 3 to 0, c messages 1 to 1; same address in From and Cc once
test("formatMonth", ...)                           // 1552000000 (2019-03) with "en" -> "Mar 2019", "fr" -> "mars 2019", null -> ""
// components/people.test.tsx (render with the mock api, like components/facets.test.tsx)
test("person_without_name_shows_address_then_domain", ...)
test("opens from the sidebar, lists the mock people and sorts on a header click", ...)   // rows > 0; click people-header-name twice -> order flips (aria-sort attribute)
test("card actions run the quoted query and close the view", ...)                         // click row Olivia; click people-action-from; store.query === 'from:"olivia.bennett@brightline.example"' and peopleOpen false
test("loadPeople pages until total is reached", ...)                                      // api stub answering total 7000 in pages of 5000 -> items.length 7000
```

- [ ] **Step 2: Run them to verify they fail**

Run: `npx vitest run src/lib/people.test.ts src/components/people.test.tsx`
Expected: FAIL (modules missing)

- [ ] **Step 3: Implement the api layer, the lib, the store, the strings, the sidebar item, the components, the CSS and the `MainPane` branch**

- [ ] **Step 4: Run the frontend checks**

Run: `npx tsc --noEmit && npx vitest run && npm run build`
Expected: PASS, no type error, build ok

- [ ] **Step 5: Look at it**

Run: `npx vite --port 1420` and open `http://localhost:1420/` (mock mode), click People in the sidebar, filter, sort, select, run an action. Take screenshots of the view (desktop width 1280) into the scratchpad path given by the controller and name them in the report; fix anything that looks off against the spec sketch (6.3).

- [ ] **Step 6: Update `docs/contracts.md` (frontend paragraph), commit**

```bash
git add src docs/contracts.md
git commit -m "People directory: People view with a sortable table, a person card and one-click searches"
```

---

### Task 5: End-to-end tests, changelog and final checks

**Files:**
- Modify: `e2e/mbox-viewer.spec.ts` (new `describe("people directory")`)
- Modify: `CHANGELOG.md` (a `## Unreleased` section at the top, "### New" with one entry: the People directory in the app, `list_people`, `--people`)
- Modify: `docs/superpowers/specs/2026-12-09-people-directory-design.md` only if the implementation deviated (record the deviation)

**Interfaces:**
- Consumes: Task 4 test ids; the E2E conventions (`getByTestId`, project `chromium-fr` for `@fr`).

- [ ] **Step 1: Write the E2E tests**

```ts
test("the people directory lists correspondents and runs a search from the card", async ({ page }) => {
  await page.getByTestId("sidebar-people").click();
  await expect(page.getByTestId("people-view")).toBeVisible();
  await expect(page.getByTestId("people-row").first()).toBeVisible();
  await page.getByTestId("people-filter").fill("olivia");
  await expect(page.getByTestId("people-row")).toHaveCount(1);
  await page.getByTestId("people-row").first().click();
  await expect(page.getByTestId("people-card")).toContainText("olivia.bennett@brightline.example");
  await page.getByTestId("people-action-from").click();
  await expect(page.getByTestId("search-input")).toHaveValue('from:"olivia.bennett@brightline.example"');
  await expect(page.getByTestId("people-view")).toBeHidden();
  await expect(page.getByTestId("message-row").first()).toBeVisible();
});
test("sorting by name flips on the second click", ...);   // people-header-name aria-sort ascending then descending
test("escape closes the directory", ...);
test("@fr the directory is in French", ...);               // sidebar item "Personnes", header "Personnes", button "De cette personne"
```

- [ ] **Step 2: Run the E2E suite**

Run: `npm run e2e`
Expected: PASS (every test, not only the new ones)

- [ ] **Step 3: Run everything**

Run: `cd src-tauri && cargo test && cargo test --no-default-features && cargo clippy --all-targets -- -D warnings && cd .. && npx tsc --noEmit && npx vitest run && npm run docs:check && npm run check:versions`
Expected: all PASS

- [ ] **Step 4: Changelog, commit**

```bash
git add e2e/mbox-viewer.spec.ts CHANGELOG.md
git commit -m "People directory: end-to-end tests and changelog entry"
```
