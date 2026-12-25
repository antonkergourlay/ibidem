# Mbox Viewer: optional update check and the Settings tabs (v0.12.0)

Date: 2026-12-07. Status: design, to be implemented in 0.12.0. No em dash in this document.
Complements `docs/contracts.md` (sections "Settings", "Structured errors") and the local model
spec (`2026-12-03-local-model-design.md`, whose startup proposal and network wording this feature
follows). Written against commit `614d91f` (0.11.2).

## 1. Intent

Someone who installed 0.11.1 never learns that 0.11.2 exists: the app checks nothing, by
promise. The owner wants the app to be able to tell them, without breaking that promise: the
check is **off by default**, the user turns it on in the Settings, and when a newer version is
out the app shows one dialog with a link to the release page. The user downloads and installs by
hand, as today. Nothing is downloaded by the app, nothing is installed by the app.

## 2. Goals

1. A setting, off by default, that lets the app read one small file at startup and compare the
   version it finds with its own.
2. When a newer version exists, one dialog: the new version number, the current one, a button
   that opens the release page in the browser, and a button to dismiss it. The dialog for a given
   version is shown once; a newer version shows it again.
3. A "Check now" button in the Settings that runs the same check on demand and reports its
   result in place (up to date, a new version with a link, or a failure).
4. The request carries nothing about the user: no identifier, no version, no mailbox, a generic
   User-Agent. It goes to GitHub, where the releases already live, through the proxy of the
   environment like the model download.
5. The website, the FAQ and the privacy page say exactly what the app does: no check unless you
   turn it on, and what the check sends.
6. The Settings dialog becomes wider, with one tab per subject (General, AI search, MCP
   server, Updates), instead of one narrow scrolled column (section 7.0). The owner asked for
   this at the same time: the current dialog is hard to read and to use.

## 3. Non-goals and anti-goals

- No automatic download, no in-place install, no Tauri updater plugin, no signing key. If the
  owner wants that later, it is a new design.
- No check in the headless build and in the command line: the window is the only place that
  can ask the user. `--mcp`, every command and the Docker image never make this request.
- No check more often than once per start and once per 24 hours across starts.
- Anti-goal: a dialog that nags. One dialog per new version, never at startup when the user has
  already dismissed that version; the Settings section still shows what the last check found.
- Anti-goal: a request that leaks the installed version or anything else. The URL is constant.

## 4. Approaches considered

1. **A button in the Settings that opens the releases page in the browser.** No network from the
   app, promise untouched, but nobody is told. Rejected by the owner: the user should be told.
2. **Opt-in check of a static file, a dialog with a link, manual install.** Chosen. The promise
   becomes "no network connection of its own unless you turn it on", one honest sentence.
3. **Full Tauri updater** (signed archives, download and install in place). Needs a minisign key
   in CI, Apple signing to be clean on macOS, and the `.deb` is not covered. Not now.

For the source file, two options were weighed:

- `latest.json` published by `scripts/build-docs.cjs` into `site/` and served by GitHub Pages.
  Rejected: the site deploys on the push of the release commit, about thirty minutes before the
  installers exist and the release is published; the app would announce a version nobody can
  download.
- `latest.json` attached to the GitHub release by the release workflow and read at the stable URL
  `https://github.com/baptgb/mbox-viewer/releases/latest/download/latest.json`. Chosen: GitHub
  serves it only once the release is published (drafts and pre-releases are skipped by
  `releases/latest`), and the file is written by the job that already lists every asset.

## 5. The file: `latest.json`

Written by the `checksums` job of `.github/workflows/release.yml` (the job that writes
`SHA256SUMS.txt`) and uploaded to the release next to it:

```json
{
  "version": "0.11.3",
  "date": "2026-12-09",
  "url": "https://github.com/baptgb/mbox-viewer/releases/tag/v0.11.3"
}
```

- `version`: the version of `package.json` (the workflow already refuses a tag that differs).
- `date`: the UTC date of the job, `YYYY-MM-DD`.
- `url`: the page of that release. The app opens this URL; it never builds a URL itself.
- The file is under 200 bytes. Unknown fields are ignored by the app, so fields can be added
  later (a `notes` summary, per-platform file names) without breaking older apps.

Workflow check: the `checksums` job fails if `version` differs from the tag.

## 6. Backend (`src-tauri/`, `gui` feature only)

### 6.1 Settings

`settings::Settings` gains `updates: UpdateSettings` (serde `default`, lenient like `model`):

```rust
pub struct UpdateSettings {
    /// Read latest.json at startup and tell the user about a newer version. Off by default.
    pub check: bool,
    /// The newest version the user dismissed in the startup dialog ("0.11.3"), or None.
    pub skipped: Option<String>,
    /// Unix time (seconds) of the last request, successful or not, or None.
    pub last_checked: Option<i64>,
}
```

Defaults: `check: false`, `skipped: None`, `last_checked: None`. `set_settings` persists them as
today. The UI writes `check` (the checkbox) and `skipped` (the dismiss button); the backend
writes `last_checked` itself after each request. Contract section "Settings" is updated.

### 6.2 Module `update.rs` (behind `gui`)

- `const LATEST_URL: &str = "https://github.com/baptgb/mbox-viewer/releases/latest/download/latest.json";`
- `const USER_AGENT: &str = "mbox-viewer-update-check";` (no version).
- **One network module.** Today `model::install` is the only network code of the app, and the
  test `no_other_module_uses_the_http_client` enforces it. The HTTP client (HTTPS only, proxy
  from the environment, redirects followed only to an allowlist of hosts) moves to
  `src-tauri/src/net.rs`; `model::install` and `update` use it, and the test allows exactly
  those three files. The allowlist gains GitHub's hosts: `github.com`,
  `objects.githubusercontent.com`, `release-assets.githubusercontent.com` (the hosts the
  `releases/latest/download/` redirect goes to today; verified by the builder with `curl -I`).
  Plain `http://` is refused as today, so "one small file read from GitHub" stays true.
- `fn fetch_latest(client: &dyn HttpClient, url: &str) -> Result<Latest, AppError>`: one GET,
  follows the 302 of GitHub to the asset (allowlist above), 5 second connect and 10 second total
  timeout, body capped at 64 KiB, JSON parsed into `Latest { version, date, url }`. Any transport
  error, status other than 200, oversized or unparsable body, or a `url` that is not
  `https://github.com/baptgb/mbox-viewer/...` answers `AppError::Coded(update_check_failed)`
  with `params.reason` (a short English text for the log; the UI shows its own sentence).
- `fn parse_version(s: &str) -> Option<(u64, u64, u64)>`: digits and dots only, three numbers;
  anything else (a suffix, a fourth number) is `None` and the comparison reports "not newer". No
  new dependency: no `semver` crate.
- `fn is_newer(latest: &str, current: &str) -> bool`.
- `pub fn check(state: &AppState) -> Result<UpdateCheck, AppError>`: fetches through `net.rs`,
  compares with `env!("CARGO_PKG_VERSION")`, stores `last_checked` in the settings (persisted,
  failure to persist is logged and ignored), keeps the result in `AppState` (`last_update_check:
  Option<UpdateCheck>`) and returns `UpdateCheck { current, latest, url, newer, checked_at }`.

### 6.3 Commands and events (contract section "Update check (v0.12)")

- `check_for_update()` → `UpdateCheck`. Called by the "Check now" button. Errors:
  `update_check_failed`.
- `startup_update_check()` → `UpdateCheck | null`. Called by the frontend once, about 5 seconds
  after it has loaded (so no event can be lost while the webview starts). It returns `null`
  without any request when `updates.check` is false or `last_checked` is younger than 24 hours
  (a `last_checked` in the future counts as due: the clock was set back); otherwise it runs `check` and returns its result, or `null` on failure (logged at `warn`, never
  an error to the user). The frontend announces only when `newer` is true and `skipped` is not
  that version.
- `get_update_status()` → `UpdateCheck | null`: the last successful result kept in `AppState` (from either
  command), so the Settings tab shows what the last check found, startup included.
- No event. The current version is `UpdateCheck.current` (`env!("CARGO_PKG_VERSION")`); the
  Settings tab shows it from `get_update_status()` when there is a result and from a
  `get_app_version()` command otherwise (the mock answers `"0.0.0-mock"`).

### 6.4 Startup check

Driven by the frontend (6.3): nothing is spawned in `gui::run`. The command runs the request on
a blocking thread, never on the main thread, never panics, and logs at `info` what it did
("update check: 0.11.2 is current", "update check skipped: off"). A failure is silent for the
user at startup; only "Check now" reports failures.

### 6.5 Tests (Rust)

- `parse_version` and `is_newer` on `0.11.2 / 0.11.10 / 1.0.0 / 0.11.2-rc1 / garbage`.
- `fetch_latest` against the in-memory fake client of the `model::install` tests (moved next
  to `net.rs`): 200 with a valid body, 302 then 200, a redirect to a host outside the allowlist,
  404, a body of 1 MiB, invalid JSON, a `url` outside the repository.
- Settings round trip with and without the `updates` key (older `settings.json`).
- The startup decision as a pure function `should_check(settings, now) -> bool` and
  `should_announce(settings, check) -> bool`, tested on every condition of 6.3.
- No test makes a real network request.

## 7. Frontend (`src/`)

### 7.0 Settings dialog: wider, with tabs

The owner finds the current Settings hard to use: one narrow modal (520 px) where every
section is stacked and scrolled. The same release reshapes it; the update check lands in it
as a tab.

```
+--------------------------------------------------------------------------+
| Settings                                                             [x] |
+-----------------+--------------------------------------------------------+
| General         |  Language                                              |
| AI search       |  ( ) System default (English)                          |
| MCP server      |  (o) English                                           |
| Updates         |  ( ) Français                                          |
|                 |  The native menus and dialogs follow this choice.      |
|                 |                                                        |
|                 |  Reading                                               |
|                 |  [x] Show the reading pane at startup                  |
|                 |  [ ] ...                                               |
+-----------------+--------------------------------------------------------+
```

- Size: `width: min(860px, calc(100vw - 32px))`, `height: min(600px, calc(100vh - 32px))`,
  the tab list on the left (180 px), the panel on the right scrolls on its own when a tab is
  taller than the dialog (the MCP tab is). The dialog keeps its height when the tab changes:
  no jumping.
- Under 640 px of window width the tab list becomes a horizontal bar above the panel.
- Tabs (left list, `role="tablist"`, arrow keys move between tabs, the panel has
  `role="tabpanel"` and `aria-labelledby`):
  1. **General**: Language, Reading (the two fieldsets of today).
  2. **AI search**: the content of `SemanticSection` (the local model).
  3. **MCP server**: the content of `McpSection` (sharing, token, export directory, Connect a
     client buttons).
  4. **Updates**: the new section of 7.1, plus the version line.
- `SettingsSection` becomes `"general" | "ai" | "mcp" | "updates"`; `setSettingsOpen(true,
  section)` opens that tab, and the dialog remembers the last tab for the session (store
  `settingsSection`), opening on General the first time.
- The existing fieldsets, legends, test ids (`settings-dialog`, `model-section`,
  `mcp-section`) and behaviours stay; only the container changes. The E2E tests that open
  the Settings and click into the MCP section select the tab first.
- Focus: opening puts the focus on the selected tab; the focus trap and Escape behave as
  today. The dialog title stays "Settings" / "Paramètres".
- Documentation: the Settings reference page describes the four tabs in that order and its
  screenshots are regenerated (`scripts/screenshots.cjs docs`, whose `settingsMcp` helper
  selects the MCP tab first; the files `settings-language*.png` and `settings-mcp*.png` keep
  their names).
- Labels: the tab says "AI search" (the words of the website) and the legend inside keeps
  "Local model"; the builder may align the two if the result reads better, in both languages.

### 7.1 Updates tab

```
Updates
[ ] Tell me when a new version is out
    When this is on, Mbox Viewer reads one small file on GitHub at startup,
    at most once a day. Nothing about you or your mail is sent.
You have 0.11.2.  [Check now]   Up to date.
                                 Version 0.11.3 is out: See the release
                                 The check failed. Try again later.
```

- The checkbox writes `settings.updates.check` through `set_settings`.
- "Check now" calls `check_for_update`, shows a spinner text ("Checking…" with the existing
  ellipsis character) while it runs, then one of the three results. "See the release" is a link
  that calls `openExternal(url)`.
- The status line is kept in the store for the session (`updateCheck: UpdateCheck | "failed" |
  null`), so reopening the Settings shows the last result.

### 7.2 Dialog `UpdatePrompt`

Opened by the store when `startup_update_check` answers a version to announce (store
`updatePrompt: { version, url, current } | null`), using the `Modal` component like `ModelPrompt`, never
on top of another modal: if one is open (settings, help, model prompt, a dialog), the store keeps
the payload and opens the prompt as soon as the other closes (this differs from the model prompt,
which waits for a mailbox). Opening the Settings over the prompt hides it without writing
`skipped`; it comes back when the Settings close.

```
Mbox Viewer 0.11.3 is out
You have 0.11.2. Download it from the release page, then install it as
you did the first time; your mailboxes, tags and folders stay.
                                   [ Later ]  [ See the release ]
```

- "See the release" opens the URL in the browser and closes the dialog.
- Both buttons, Escape and the close button write `settings.updates.skipped = version`: a
  version is announced at startup once, whatever the user did with the dialog. The Updates
  tab keeps showing it.

### 7.3 i18n, mock, tests

- All strings in `src/i18n.ts` (en and fr). French: "Mises à jour", "Me prévenir quand une
  nouvelle version sort", "Vérifier maintenant", "Vous avez la version 0.11.2.", "À jour.",
  "La version 0.11.3 est disponible : voir la release" (the builder may prefer "voir la
  publication"; keep one word everywhere), "La vérification a échoué. Réessayez plus tard.",
  dialog "Mbox Viewer 0.11.3 est disponible", "Plus tard", "Voir la release".
- `src/api/mock.ts`: `check_for_update` answers from `window.__mboxMock.latest` (default: a
  newer version, so the UI can be exercised); `?update=none` or the reset option makes it answer
  "up to date"; a `failed` option makes it fail. The mock can emit `update-available` through the
  existing event mechanism for the E2E tests.
- `src/api/mockMessages.ts`, `docs/messages.md` and `src-tauri/src/messages.rs` gain
  `update_check_failed` together (the tests on both sides read `docs/messages.md`).
- Vitest: the checkbox persists, "Check now" shows the three results, the prompt opens on the
  event, "Later" writes `skipped`, "See the release" calls `openExternal`, the prompt waits for
  an open modal. One Playwright E2E: enable the setting, check now, see the link.

## 8. Website and documentation

The owner's rule: the texts never say something false, and instead of a blanket "no network"
claim they list every network connection the app can make and when. Nothing is hidden behind
a general sentence.

- `site-src/docs/en/about/privacy.md` and `fr`: the section "Does the app connect to the
  Internet?" becomes a table, one row per connection, in this order, each with **when** it
  happens, **where** it goes and **what is sent**:

  | Connection | When | Where | What is sent |
  |---|---|---|---|
  | AI search model download | When you click Install | `huggingface.co`, redirects to `*.hf.co` only | The file names; your IP address, as for any download. No cookie, no account, nothing about your mail. |
  | Update check | At startup, at most once a day, only when **Tell me when a new version is out** is on; and when you click **Check now** | `github.com`, redirects to GitHub's download hosts only | Nothing: one fixed address, no version, no identifier. GitHub sees your IP address. |
  | Remote images of an email | When you click **Show images**, or always if **Always show images** is on | The servers of the sender | The usual image request; a sender can learn that you opened the message, which is why they are blocked by default. |
  | A link you click | When you click an `http` or `https` link | Your default browser opens it | Handled by the browser, not the app. |
  | WebView2 runtime | Windows installer only, when the runtime is missing | Microsoft | By the installer, not the app. |

  Followed by the two sentences that stay true: the MCP server opens no network port and sends
  nothing itself; what an agent reads goes to its model provider. The intro of the page and the
  FAQ entries that say "no update check" are rewritten to point to the table.
- Home pages (`site/index.html`, `site/fr/index.html`): no list of connections in the marketing
  copy (owner's rule). The sentence "needs no account, sends no telemetry, does not check for
  updates and makes no network connection of its own" loses its two last claims and reads:
  needs no account, sends no telemetry, and keeps your mail on your computer. The FAQ "Does it
  send anything over the Internet?" (text and JSON-LD) answers in two sentences: nothing about
  you or your mail is ever sent; the privacy page lists every connection the app can make and
  when, with the link. Same in French.
- `site-src/docs/en/about/changelog.md` FAQ "Does Mbox Viewer tell me when an update is out?"
  (and the French one): yes, if you turn it on; where the setting is.
- Settings documentation page (the one that describes the Settings dialog): the new section.
- `CHANGELOG.md`: `## Unreleased / ### New` entry.
- `README.md`: the privacy sentence, if it has one.

## 8.1 Shipping

The website changes promise a setting that only 0.12.0 has, and the site deploys on every push
of `main`. So the work is done on a branch, shown to the owner in mock mode and in the app, and
lands on `main` in one push together with the 0.12.0 release commit (versions, CHANGELOG
`## 0.12.0`, docs rebuilt), followed by the tag and the release as usual. CHANGELOG stays under
"Unreleased" on the branch until that commit.

## 9. Constraints and conventions

- `thiserror`, no `unwrap()` outside tests, no `panic!`; the check can never crash or delay the
  app.
- `ureq` only, already a dependency; no `semver`, no new crate. No new npm package.
- Everything in English in the repository; French only in `src/i18n.ts` and the French docs.
  Never the em dash.
- The MCP server, the CLI and the headless build are untouched: `update.rs` is compiled under
  `#[cfg(feature = "gui")]` only, and the contracts of the 48 commands do not change.
- CI must stay green: `cargo test`, clippy on both builds, `npx tsc --noEmit`, vitest, E2E,
  `npm run docs:build`, `npm run check:versions`.

## 10. Left to the builder

- File and module names, the exact split between `update.rs` and a shared `net.rs`.
- Whether the version shown in the Settings comes from a new command or from the Tauri API.
- The exact timing of the startup check (5 seconds is a suggestion), the thread or task used.
- The look of the status line and the dialog within the existing styles.
- Where the settings documentation page puts the new section.
