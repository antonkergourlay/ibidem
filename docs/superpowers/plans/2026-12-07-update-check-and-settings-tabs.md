# Optional update check and Settings tabs: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** An opt-in check of `latest.json` on the GitHub release, a one-time dialog with a link when a newer version is out, a "Check now" button, and a wider Settings dialog with four tabs.

**Architecture:** The HTTP client of the model installer moves to a shared `net.rs` (the only file that names `ureq`), with GitHub's hosts added to its allowlist. A new `update.rs` (gui feature) fetches and compares versions; four Tauri commands expose it; the frontend drives the startup check itself, about five seconds after it loads, so no event can be lost. The Settings dialog becomes a tabbed container around the existing fieldsets; the Updates tab and the update dialog are new components. The release workflow attaches `latest.json`; the docs list every network connection.

**Tech Stack:** Rust (tauri 2, ureq 3.5.2, serde), React 19 + TypeScript, zustand, vitest + Testing Library, Playwright, GitHub Actions.

**Spec:** `docs/superpowers/specs/2026-12-07-update-check-design.md` (read it first; sections are cited as spec 6.2 etc.).

## Global Constraints

- No new Cargo or npm dependency. Version comparison is hand written (spec 6.2); no `semver`.
- `update.rs`, its commands and its state live behind `#[cfg(feature = "gui")]`; `cargo test --no-default-features` and `cargo clippy --no-default-features --all-targets -- -D warnings` must stay green. The 48 CLI commands and the MCP server never check.
- Only `src-tauri/src/net.rs` may name `ureq` (the test `no_other_module_uses_the_http_client` moves there and allows `net.rs` only).
- Fixed values: `LATEST_URL = "https://github.com/baptgb/mbox-viewer/releases/latest/download/latest.json"`, `USER_AGENT = "mbox-viewer-update-check"` (no version), connect timeout 5 s, total 10 s, body cap 64 KiB, `CHECK_INTERVAL_SECS = 86_400`, startup delay 5 s, release `url` must start with `https://github.com/baptgb/mbox-viewer/`.
- Settings `updates` default `{ check: false, skipped: null, last_checked: null }`; `last_checked` is backend-owned (`merge_incoming` keeps the stored value).
- Every user-facing backend message has a code in `docs/messages.md`, `src-tauri/src/messages.rs`, `src/api/mockMessages.ts` and `src/i18n.ts` (en and fr) together. New UI strings in `src/i18n.ts` only, both languages (the test `fr and en define exactly the same keys` enforces it).
- Everything in the repository in English, French only in `src/i18n.ts` and the French docs. Never the em dash (U+2014). Keep the ellipsis character in UI strings ("Checking…").
- Home page copy never lists the network connections (owner's rule, spec 8); the privacy page does, as a table.
- Commit after each task with the trailers of the session (see CLAUDE.md and the lead's instructions). Work on branch `update-check`; never push, never bump the version: the lead releases 0.12.0 (spec 8.1).

## Review Focus

1. A `settings.json` written by 0.11.x, with no `updates` key: the app must start with the defaults and never write the file over until the user changes something (Task 2 test `settings_without_updates_key_load_with_defaults`).
2. `latest.json` with a version like `0.12.0-rc1` or `0.12`: never announced as newer, never an error shown at startup (Task 3 tests on `parse_version`).
3. A redirect from `github.com` to a host outside the allowlist, or an `http://` `url` field: refused, `update_check_failed` (Task 3 tests `a_redirect_outside_github_is_refused`, `a_release_url_outside_the_repository_is_refused`).
4. The user turns the check on and clicks "Check now" twice quickly: one request at a time, the button disabled while it runs (Task 6 test `check_now_is_disabled_while_it_runs`).
5. The startup announcement arrives while the model prompt or the Settings are open: it waits and shows after they close, once, and "Later" or Escape writes `skipped` (Task 7 tests `the_prompt_waits_for_an_open_modal`, `escape_writes_skipped`).

---

### Task 1: Shared HTTP client `net.rs`

**Files:**
- Create: `src-tauri/src/net.rs`
- Modify: `src-tauri/src/model/install.rs` (lines 1-160 and the tests from line 1082), `src-tauri/src/lib.rs` (module list)
- Test: `src-tauri/src/net.rs` (unit tests)

**Interfaces:**
- Produces: `pub trait Fetcher { fn get(&self, url: &str, from: u64, cancel: &AtomicBool) -> Result<Fetched, FetchError>; }`, `pub struct Fetched { pub partial: bool, pub body: Box<dyn Read + Send> }`, `pub enum FetchError { Gone(u16), Status(u16), Redirect(String), Network(String) }`, `pub const MAX_REDIRECTS: usize = 5`, `pub fn allowed_url(url: &str) -> bool`, `pub struct HttpsFetcher` with `pub fn new(user_agent: &str, connect: Duration, read: Duration) -> Self`, and the in-memory test fetcher `pub(crate) struct FakeFetcher` (moved from the install tests, `#[cfg(test)]`, answers a scripted list of `(status, headers, body)` per URL) so `update.rs` tests reuse it.

- [ ] **Step 1: Write the failing tests in `net.rs`**

```rust
#[test] fn github_release_hosts_are_allowed() {
    for u in ["https://github.com/baptgb/mbox-viewer/releases/latest/download/latest.json",
              "https://objects.githubusercontent.com/x", "https://release-assets.githubusercontent.com/x",
              "https://huggingface.co/x", "https://cdn-lfs.hf.co/x"] { assert!(allowed_url(u), "{u}"); }
}
#[test] fn other_hosts_and_plain_http_are_refused() {
    for u in ["http://github.com/x", "https://gitlab.com/x", "https://github.com.evil.test/x",
              "https://user:pw@github.com/x", "https://evilgithub.com/x"] { assert!(!allowed_url(u), "{u}"); }
}
#[test] fn no_other_module_uses_the_http_client() { /* the moved test: every .rs under src/ except net.rs is free of "ureq::" */ }
```

- [ ] **Step 2: Run them to verify they fail**

Run: `cd src-tauri && cargo test net:: 2>&1 | tail -5`
Expected: compile error, `net` module unknown.

- [ ] **Step 3: Move the client**

Move `Fetched`, `FetchError`, `Fetcher`, `MAX_REDIRECTS`, `allowed_url`, `redirect_target`, `HttpsFetcher` and the fake fetcher of the install tests into `net.rs`; `install.rs` imports them (`use crate::net::{...}`). `allowed_url` keeps its HTTPS-only and no-userinfo rules and accepts host `huggingface.co`, hosts ending in `.hf.co`, and exactly `github.com`, `objects.githubusercontent.com`, `release-assets.githubusercontent.com`. `HttpsFetcher::new(user_agent, connect, read)` builds the agent as today (`https_only`, `max_redirects(0)`, proxy from env) with the given timeouts; `install.rs` calls `HttpsFetcher::new(&format!("Mbox-Viewer/{}", APP_VERSION), Duration::from_secs(30), Duration::from_secs(60))`. The redirect loop stays in `HttpsFetcher::get`. Register `mod net;` in `lib.rs` unconditionally (the headless build keeps the model download? check: if `model::install` is gui-only, gate `net` the same way).

- [ ] **Step 4: Run the whole Rust suite on both builds**

Run: `cd src-tauri && cargo test 2>&1 | grep "test result" && cargo test --no-default-features 2>&1 | grep "test result" && cargo clippy --all-targets -- -D warnings && cargo clippy --no-default-features --all-targets -- -D warnings`
Expected: every `test result: ok`, clippy silent.

- [ ] **Step 5: Commit** `Shared HTTP client in net.rs, with GitHub's release hosts allowed`

### Task 2: `updates` settings, contract, TS type and mock

**Files:**
- Modify: `src-tauri/src/settings.rs` (struct `Settings` line 103, `merge_incoming` line 324, tests), `docs/contracts.md` (section "Settings"), `src/api/types.ts` (`Settings` line 210), `src/store.ts` (`normalizeSettings` line 395, `DEFAULT_SETTINGS`), `src/api/mock.ts` (stored settings)
- Test: `src-tauri/src/settings.rs`, `src/store.test.ts`

**Interfaces:**
- Produces: Rust `pub struct UpdateSettings { pub check: bool, pub skipped: Option<String>, pub last_checked: Option<i64> }` (serde `default`, each field `lenient`), field `Settings.updates`; TS `interface UpdateSettings { check: boolean; skipped: string | null; last_checked: number | null }`, `Settings.updates: UpdateSettings`.

- [ ] **Step 1: Write the failing Rust tests**

```rust
#[test] fn settings_without_updates_key_load_with_defaults() {
    // write {"language":"en"} to a temp data dir; load_checked() gives updates == default and unparsed == false
}
#[test] fn updates_round_trip_and_last_checked_is_kept_by_merge() {
    // current.updates = {check:false, skipped:None, last_checked:Some(1700)}; incoming = {check:true, skipped:Some("0.12.0"), last_checked:Some(5)}
    // merge_incoming(...).updates == {check:true, skipped:Some("0.12.0"), last_checked:Some(1700)}
}
```

- [ ] **Step 2: Run them to verify they fail**

Run: `cd src-tauri && cargo test settings::tests::settings_without_updates_key_load_with_defaults settings::tests::updates_round_trip -- --nocapture 2>&1 | tail -5`
Expected: compile error, no field `updates`.

- [ ] **Step 3: Implement** `UpdateSettings` and the `merge_incoming` rule (incoming `check` and `skipped`, stored `last_checked`); add to `docs/contracts.md` "Settings": `updates: { check: boolean (default false), skipped: string | null, last_checked: number | null (Unix seconds, backend-owned, ignored by set_settings) }`.

- [ ] **Step 4: Write the failing TS test** in `src/store.test.ts`: `normalizeSettings keeps updates and defaults a missing one` (`{language:"en", mcp:{...}}` → `updates: {check:false, skipped:null, last_checked:null}`; a stored `{check:true, skipped:"0.12.0", last_checked:7}` survives).

- [ ] **Step 5: Implement** the TS type, `DEFAULT_SETTINGS.updates`, `normalizeSettings` (booleans, string or null, number or null), and the mock's stored settings (localStorage) so `setSettings` keeps `updates.check` and `updates.skipped` and the mock's own `last_checked`.

- [ ] **Step 6: Run** `cd src-tauri && cargo test settings 2>&1 | grep "test result"; cd .. && npx vitest run src/store.test.ts 2>&1 | grep -E "Tests|Test Files" && npx tsc --noEmit`
Expected: all pass.

- [ ] **Step 7: Commit** `Settings: the updates section (check, skipped, last_checked)`

### Task 3: `update.rs`: fetch, parse, compare, decide

**Files:**
- Create: `src-tauri/src/update.rs` (`#[cfg(feature = "gui")] mod update;` in `lib.rs`)
- Modify: `docs/messages.md` (table of the model section or a new "Update check" table), `src-tauri/src/messages.rs` (`ErrorCode::UpdateCheckFailed`, code `update_check_failed`, params `reason`, message `The update check failed: {reason}`), `src/api/mockMessages.ts`, `src/i18n.ts` (`error.update_check_failed` en: "The update check failed. Try again later." fr: "La vérification des mises à jour a échoué. Réessayez plus tard.")
- Test: `src-tauri/src/update.rs`

**Interfaces:**
- Consumes: `crate::net::{Fetcher, FakeFetcher, FetchError, HttpsFetcher}`, `crate::settings::UpdateSettings`, `crate::state::APP_VERSION`.
- Produces:
  - `pub const LATEST_URL: &str`, `pub const USER_AGENT: &str`, `pub const CHECK_INTERVAL_SECS: i64 = 86_400`, `pub const BODY_CAP: usize = 64 * 1024`
  - `#[derive(Deserialize)] pub struct Latest { pub version: String, pub date: String, pub url: String }` (unknown fields ignored)
  - `#[derive(Serialize, Clone)] pub struct UpdateCheck { pub current: String, pub latest: String, pub url: String, pub newer: bool, pub checked_at: i64 }`
  - `pub fn parse_version(s: &str) -> Option<(u64, u64, u64)>`, `pub fn is_newer(latest: &str, current: &str) -> bool`
  - `pub fn fetch_latest(fetcher: &dyn Fetcher, url: &str) -> Result<Latest, AppError>` (body cap, `url` prefix rule, `update_check_failed` with `reason`)
  - `pub fn should_check(settings: &UpdateSettings, now: i64) -> bool` (`check` and (`last_checked` is None or `now - last_checked >= CHECK_INTERVAL_SECS`))
  - `pub fn should_announce(settings: &UpdateSettings, check: &UpdateCheck) -> bool` (`newer` and `skipped != Some(latest)`)
  - `pub fn run(fetcher: &dyn Fetcher, current: &str, now: i64) -> Result<UpdateCheck, AppError>`
  - `pub fn https_fetcher() -> HttpsFetcher` (`USER_AGENT`, 5 s connect, 10 s read)

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn versions_parse_and_compare() {
    assert_eq!(parse_version("0.11.2"), Some((0, 11, 2)));
    for bad in ["0.12", "0.12.0-rc1", "v0.12.0", "0.12.0.1", "", "a.b.c"] { assert_eq!(parse_version(bad), None, "{bad}"); }
    assert!(is_newer("0.11.10", "0.11.2")); assert!(is_newer("1.0.0", "0.99.99"));
    assert!(!is_newer("0.11.2", "0.11.2")); assert!(!is_newer("0.11.1", "0.11.2")); assert!(!is_newer("0.12.0-rc1", "0.11.2"));
}
#[test] fn a_valid_file_after_a_redirect_is_parsed() { /* FakeFetcher: 302 Location objects.githubusercontent.com then 200 body; Latest {version "0.12.0", url ".../tag/v0.12.0"} */ }
#[test] fn a_redirect_outside_github_is_refused() { /* 302 to https://example.com → Err code update_check_failed, reason contains "redirect" */ }
#[test] fn a_release_url_outside_the_repository_is_refused() { /* 200 with url "https://evil.test/x" → Err update_check_failed */ }
#[test] fn status_404_oversized_and_invalid_bodies_fail() { /* 404; 1 MiB body; "{" → Err update_check_failed each */ }
#[test] fn should_check_follows_the_setting_and_the_interval() {
    // check false → false; check true, None → true; last_checked now-100 → false; now-86_400 → true
}
#[test] fn should_announce_skips_the_dismissed_version() { /* newer false → false; newer true skipped None → true; skipped Some(latest) → false; skipped Some(other) → true */ }
#[test] fn run_reports_newer_and_checked_at() { /* FakeFetcher 200 "0.12.0"; run(&f, "0.11.2", 1_000) → newer true, current "0.11.2", checked_at 1_000 */ }
```

- [ ] **Step 2: Run them to verify they fail**

Run: `cd src-tauri && cargo test update:: 2>&1 | tail -3`
Expected: compile error, module `update` unknown.

- [ ] **Step 3: Implement `update.rs`** with the interfaces above. `fetch_latest` reads at most `BODY_CAP + 1` bytes (more means oversized), maps every `FetchError` and parse failure to `AppError::coded(ErrorCode::UpdateCheckFailed, [("reason", why)])`. Add the code to the four catalogs.

- [ ] **Step 4: Run** `cd src-tauri && cargo test update:: messages:: 2>&1 | grep "test result"; cargo test --no-default-features 2>&1 | grep "test result"; cd .. && npx vitest run src/api/mockMessages.test.ts src/i18n.test.ts 2>&1 | grep -E "Tests|Test Files"`
Expected: all pass (the catalog tests compare the four sources).

- [ ] **Step 5: Commit** `Update check: latest.json fetch, version comparison and the startup rules`

### Task 4: Commands, state and the API on both sides

**Files:**
- Modify: `src-tauri/src/state.rs` (`AppState`: `last_update_check: Mutex<Option<UpdateCheck>>` under `gui`), `src-tauri/src/commands/mod.rs` (new commands after `set_settings`), `src-tauri/src/gui.rs` (`generate_handler!` list, lines 113-162), `docs/contracts.md` (new section "Update check (v0.12)"), `src/api/index.ts` (`Api`), `src/api/types.ts` (`UpdateCheck`), `src/api/tauri.ts`, `src/api/mock.ts` + create `src/api/mockUpdate.ts`
- Test: `src/api/mockUpdate.test.ts`

**Interfaces:**
- Consumes: Task 3 `update::{run, https_fetcher, should_check, UpdateCheck}`, `commands::blocking` (line 133).
- Produces (Rust commands, all `async`, run through `blocking`):
  - `check_for_update(state) -> Result<UpdateCheck>`: `run(&https_fetcher(), APP_VERSION, now)`, then stores `last_checked = now` in the settings (`state.set_update_last_checked(now)`, a new `AppState` method that locks, sets, saves, logs a save failure and returns `()`), keeps the result in `last_update_check`, returns it. Errors pass through.
  - `startup_update_check(state) -> Result<Option<UpdateCheck>>`: `None` without a request when `!should_check(&settings.updates, now)`; otherwise like `check_for_update` but a failure logs at `warn` and answers `Ok(None)`.
  - `get_update_status(state) -> Result<Option<UpdateCheck>>`.
  - `get_app_version() -> Result<String>` (`APP_VERSION`).
- Produces (TS `Api`): `checkForUpdate(): Promise<UpdateCheck>`, `startupUpdateCheck(): Promise<UpdateCheck | null>`, `getUpdateStatus(): Promise<UpdateCheck | null>`, `getAppVersion(): Promise<string>`; `interface UpdateCheck { current: string; latest: string; url: string; newer: boolean; checked_at: number }`.
- Mock (`mockUpdate.ts`): current version `"0.0.0-mock"`; `?update=newer` (default) answers latest `"0.0.1"` url `https://github.com/baptgb/mbox-viewer/releases/tag/v0.0.1`; `?update=none` answers latest `"0.0.0-mock"` newer false; `?update=failed` rejects with code `update_check_failed`; `startupUpdateCheck` applies `should_check` on the mock settings with a 24 h interval and writes `last_checked`; `window.__mboxMock.update = { set(kind) }` switches the kind at runtime.

- [ ] **Step 1: Write the failing mock test** `src/api/mockUpdate.test.ts`: `check answers newer by default, none and failed on request`; `startup answers null when the setting is off, a result when on, null again within 24 h`.

- [ ] **Step 2: Run** `npx vitest run src/api/mockUpdate.test.ts` → FAIL (module missing).

- [ ] **Step 3: Implement** the Rust commands and state, register them in `gui.rs`, write the contract section (commands, types, the mock behaviour, "no event"), add the TS types, `Api` methods, `tauri.ts` invokes (`check_for_update`, `startup_update_check`, `get_update_status`, `get_app_version`) and `mockUpdate.ts`.

- [ ] **Step 4: Run** `cd src-tauri && cargo check && cargo clippy --all-targets -- -D warnings && cargo test commands 2>&1 | grep "test result"; cd .. && npx tsc --noEmit && npx vitest run src/api 2>&1 | grep -E "Tests|Test Files"`
Expected: all pass.

- [ ] **Step 5: Commit** `Update check commands on both sides, with the mock`

### Task 5: Settings dialog with tabs

**Files:**
- Modify: `src/components/SettingsDialog.tsx` (whole file), `src/components/SettingsDialog.css` (`.settings` block lines 10-14 and new tab styles), `src/store.ts` (`SettingsSection` line 138 → `"general" | "ai" | "mcp" | "updates"`, `setSettingsOpen` keeps the last section when none is given), `src/i18n.ts` (keys `settings.tab.general` "General" / "Général", `settings.tab.ai` "AI search" / "Recherche IA", `settings.tab.mcp` "MCP server" / "Serveur MCP", `settings.tab.updates` "Updates" / "Mises à jour"), `src/components/ModelPrompt.tsx` line 211 (unchanged call, section `"mcp"` still valid), `e2e/mbox-viewer.spec.ts` (lines 905-935: click the MCP tab before using `mcp-section`), `scripts/screenshots.cjs` (`settingsMcp`: click the tab `getByRole("tab", { name: "MCP server" })` instead of scrolling)
- Test: `src/components/settings.test.tsx`

**Interfaces:**
- Produces: `SettingsDialog` renders `<div role="tablist" aria-label=t("settings.title")>` with four `<button role="tab" id="settings-tab-<key>" aria-selected aria-controls="settings-panel-<key>" data-testid="settings-tab-<key>">`, one `<div role="tabpanel" id="settings-panel-<key>" aria-labelledby=... data-testid="settings-panel">` showing the selected tab only; the Updates tab renders `<UpdatesSection />` (Task 6; until then a placeholder `null`). Store: `settingsSection: SettingsSection` (never null, default `"general"`), `setSettingsOpen(open, section?)`.

- [ ] **Step 1: Write the failing tests** in `settings.test.tsx`:
  - `opens on the General tab with four tabs, and keeps the fieldsets` (tabs General, AI search, MCP server, Updates; `settings-language` legend visible; `mcp-section` absent until its tab is selected).
  - `the arrow keys move between tabs and the panel follows` (ArrowDown from General selects AI search and shows `model-section`; Home/End).
  - `setSettingsOpen(true, "mcp") opens the MCP tab with the Enable checkbox focused`.
  - `the last tab is remembered for the session` (select Updates, close, reopen without a section → Updates).

- [ ] **Step 2: Run** `npx vitest run src/components/settings.test.tsx` → FAIL on the new tests.

- [ ] **Step 3: Implement** the tabbed container: size `width: min(860px, calc(100vw - 32px)); height: min(600px, calc(100vh - 32px))`, grid `180px 1fr`, the panel `overflow-y: auto; min-height: 0`, `@media (max-width: 640px)` stacks the list as a horizontal bar. Keyboard: ArrowUp/ArrowDown (and Left/Right), Home, End on the tablist (roving tabindex: the selected tab has `tabIndex 0`). Focus on open: the selected tab, except when a section is requested (`"mcp"` focuses the Enable checkbox as today through `initial`). Keep every existing legend, test id and behaviour. Update the E2E MCP tests and `settingsMcp` of the screenshots script.

- [ ] **Step 4: Run** `npx vitest run src/components 2>&1 | grep -E "Tests|Test Files" && npx tsc --noEmit && npm run e2e 2>&1 | tail -3`
Expected: all pass (the E2E suite runs the mock in Playwright; fix any selector that assumed one scrolled column).

- [ ] **Step 5: Commit** `Settings dialog: wider, with General, AI search, MCP server and Updates tabs`

### Task 6: Updates tab

**Files:**
- Create: `src/components/UpdatesSection.tsx`
- Modify: `src/components/SettingsDialog.tsx` (render it in the Updates tab), `src/store.ts` (state `updateCheck: UpdateCheck | "failed" | null`, `updateChecking: boolean`, `appVersion: string | null`; actions `setUpdateCheck(on: boolean)`, `checkForUpdate()`, `loadUpdateStatus()` called when the Settings open), `src/i18n.ts`
- Test: `src/components/settings.test.tsx` (new describe "Settings panel: Updates tab")

**Interfaces:**
- Consumes: Task 4 `Api.checkForUpdate/getUpdateStatus/getAppVersion`, Task 2 `settings.updates`.
- Produces: the strings (en / fr): `settings.updates.legend` "Updates" / "Mises à jour"; `settings.updates.check` "Tell me when a new version is out" / "Me prévenir quand une nouvelle version sort"; `settings.updates.checkHint` "When this is on, Mbox Viewer reads one small file on GitHub at startup, at most once a day. Nothing about you or your mail is sent." / "Quand cette option est active, Mbox Viewer lit un petit fichier sur GitHub au démarrage, au plus une fois par jour. Rien sur vous ni sur votre courrier n'est envoyé."; `settings.updates.current` "You have {version}." / "Vous avez la version {version}."; `settings.updates.checkNow` "Check now" / "Vérifier maintenant"; `settings.updates.checking` "Checking…" / "Vérification…"; `settings.updates.upToDate` "Up to date." / "À jour."; `settings.updates.available` "Version {version} is out:" / "La version {version} est disponible :"; `settings.updates.see` "See the release" / "Voir la release"; `settings.updates.failed` "The check failed. Try again later." / "La vérification a échoué. Réessayez plus tard.". Test ids: `updates-section`, `updates-check`, `updates-check-now`, `updates-status`, `updates-see`.

- [ ] **Step 1: Write the failing tests**: `the checkbox persists updates.check through set_settings`; `Check now shows up to date, then a new version with a link, then a failure` (`__mboxMock.update.set`); `check_now_is_disabled_while_it_runs`; `See the release calls openExternal with the url`; `the tab shows the result of the last check when reopened`.

- [ ] **Step 2: Run** `npx vitest run src/components/settings.test.tsx -t "Updates tab"` → FAIL.

- [ ] **Step 3: Implement** `UpdatesSection` (fieldset + legend like the others, the checkbox with its hint as `dlg-hint`, the version line from `appVersion`, the button and the status line) and the store actions (`persistSettings` with `updates.check` changed; `checkForUpdate` sets `updateChecking`, stores the result or `"failed"`, never calls `reportError`).

- [ ] **Step 4: Run** `npx vitest run src/components src/store.test.ts 2>&1 | grep -E "Tests|Test Files" && npx tsc --noEmit`
Expected: all pass.

- [ ] **Step 5: Commit** `Settings: the Updates tab with the opt-in check and Check now`

### Task 7: Startup check and the update dialog

**Files:**
- Create: `src/components/UpdatePrompt.tsx`
- Modify: `src/App.tsx` (render `<UpdatePrompt />` next to `<ModelPrompt />`), `src/store.ts` (`updatePrompt: { version: string; url: string } | null`, `pendingUpdate` same shape; `scheduleStartupUpdateCheck()` called at the end of `init()` with `setTimeout(5_000)`; `maybeShowUpdatePrompt()` run when a modal closes: `setSettingsOpen(false)`, `answerModelPrompt`, `helpOpen` false, `dialog` null, `tagPicker` null; `answerUpdatePrompt(action: "see" | "later")`), `src/i18n.ts`, `e2e/mbox-viewer.spec.ts`
- Test: `src/store.test.ts` (or a new `src/store.update.test.ts`), `src/components/components.test.tsx`, one E2E

**Interfaces:**
- Consumes: Task 4 `Api.startupUpdateCheck`, Task 2 `settings.updates.skipped`, Task 6 store state.
- Produces: strings (en / fr): `update.prompt.title` "Mbox Viewer {version} is out" / "Mbox Viewer {version} est disponible"; `update.prompt.body` "You have {current}. Download it from the release page, then install it as you did the first time; your mailboxes, tags and folders stay." / "Vous avez la version {current}. Téléchargez-la depuis la page de la release, puis installez-la comme la première fois ; vos boîtes mail, vos tags et vos dossiers restent."; `update.prompt.later` "Later" / "Plus tard"; `update.prompt.see` "See the release" / "Voir la release". Test id `update-prompt`, buttons `update-later`, `update-see`.

- [ ] **Step 1: Write the failing store tests**: `the startup check runs 5 s after init and announces a newer version` (fake timers; mock `?update=newer` with `check` on → `updatePrompt` set; with `check` off → null and no request); `the_prompt_waits_for_an_open_modal` (settings open at the time → `pendingUpdate` set, `updatePrompt` null; `setSettingsOpen(false)` → `updatePrompt` set); `a skipped version is not announced` (`skipped` = latest → null); `escape_writes_skipped` and `See the release opens the url and writes skipped` (component test: `answerUpdatePrompt` persists `updates.skipped = version`, `openExternal` called for "see").

- [ ] **Step 2: Run** `npx vitest run src/store.update.test.ts src/components/components.test.tsx -t "update"` → FAIL.

- [ ] **Step 3: Implement** `UpdatePrompt` with `Modal` (`testId="update-prompt"`, focus on "See the release"), the store flow (a single modal at a time, like `showModelDialog`; opening the Settings over the prompt hides it into `pendingUpdate` without writing `skipped`), and one E2E test `Update check: Check now and the startup dialog` (`?update=newer`: enable the setting in the Updates tab, click Check now, expect the link; reload with the setting kept, expect the dialog within 10 s, click Later, reload, expect no dialog).

- [ ] **Step 4: Run** `npx vitest run 2>&1 | grep -E "Tests|Test Files" && npx tsc --noEmit && npm run e2e 2>&1 | tail -3`
Expected: all pass.

- [ ] **Step 5: Commit** `Update dialog at startup, once per new version`

### Task 8: Release file, docs, website copy and changelog

**Files:**
- Modify: `.github/workflows/release.yml` (`checksums` job: after "Write SHA256SUMS.txt", a step "Write latest.json" that writes `{"version": "<package.json version>", "date": "<date -u +%F>", "url": "https://github.com/baptgb/mbox-viewer/releases/tag/<tag>"}`, fails if the version differs from the tag without its `v`, uploads it as a workflow artifact and, on a tag, attaches it with `gh release upload "$TAG" latest.json --clobber`)
- Modify: `site-src/docs/en/about/privacy.md` and `fr` (intro, FAQ "Does Mbox Viewer send my emails anywhere?", section "Does the app connect to the Internet?" → the table of spec 8, `updated: 2026-12-07`), `site-src/docs/en/about/changelog.md` and `fr` (FAQ "Does Mbox Viewer tell me when an update is available?" → yes when turned on, where; section "How do I know when a new version is out?" rewritten), `site-src/docs/en/settings/reference.md` and `fr` (an intro paragraph on the four tabs, a section "Updates options" with the table Item / Default / Effect for the checkbox, Check now and the status line, and the dialog), `site/index.html` and `site/fr/index.html` (line 510 / 511 sentence and the FAQ answer in the text and the JSON-LD, spec 8), `README.md` (the privacy sentence, if any says "no update check"), `CHANGELOG.md` (`## Unreleased` / `### New`: the opt-in update check; `### Changed`: the Settings tabs; `### Privacy`: the docs list every connection)
- Test: `npm run docs:build`, `npm run check:versions`, `grep`

- [ ] **Step 1: Write the checks first**: `grep -rn "no update check\|does not check for updates\|ni vérification de mise à jour\|ne vérifie pas les mises à jour" site-src README.md site/index.html site/fr/index.html` lists the places to rewrite; after the task the same grep must print nothing.

- [ ] **Step 2: Implement** the workflow step and every text. The privacy table rows and columns are those of spec 8, in both languages. The home page keeps no list of connections.

- [ ] **Step 3: Run** `npm run docs:build && npm run check:versions && grep -rn "no update check\|does not check for updates\|ni vérification de mise à jour\|ne vérifie pas les mises à jour" site-src README.md site/index.html site/fr/index.html; grep -rn $'—' CHANGELOG.md site-src/docs/*/about/privacy.md site-src/docs/*/settings/reference.md`
Expected: build ok, versions ok, both greps print nothing. Then regenerate the two settings screenshots: `npx vite --port 1420 &` then `NODE_PATH=/opt/homebrew/lib/node_modules node scripts/screenshots.cjs docs` (only `settings-language*.png` and `settings-mcp*.png` change), stop vite by PID.

- [ ] **Step 4: Commit** `latest.json on the release, and the docs list every network connection`

### Task 9: Review and release 0.12.0 (lead)

Run by the lead, after the owner has seen the tabs, the Updates tab and the dialog in mock mode and in the app: whole-branch review, then the release checklist of CLAUDE.md on the branch (version bumps, `## 0.12.0 (date)`, `npm run docs:build`, `npm run check:versions`), fast-forward merge to `main`, push, tag `v0.12.0`, publish the release with notes once the workflow is green, verify `latest.json` is attached and that `curl -sL https://github.com/baptgb/mbox-viewer/releases/latest/download/latest.json` answers `"version": "0.12.0"`.
