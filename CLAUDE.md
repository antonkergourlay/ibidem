# Mbox Viewer: project notes (read by every agent)

Desktop application (macOS + Windows): opens `.mbox` files, indexes the emails (tantivy) and
offers Gmail-style search. Stack: **Tauri 2 + Rust** (backend, `src-tauri/`) and
**React 19 + TypeScript + Vite** (frontend, `src/`).
The Cargo feature `gui` (default) holds everything Tauri (`src-tauri/src/gui.rs`, `commands`,
`links`, `busy`); `--no-default-features` builds the headless executable (command line and MCP
server only) that the Docker image ships.

Specification: `docs/superpowers/specs/2026-12-01-mbox-viewer-design.md` (annotations layer:
`docs/superpowers/specs/2026-12-01-annotations-design.md`).
Interface contracts (Rust/TS types, Tauri commands, events): `docs/contracts.md`.
User-facing backend strings (English, shared by backend, frontend and mock): `docs/messages.md`.
**The contracts are authoritative.** If a contract must change, update the contract file AND
every usage, and say so explicitly in your final report.

## This fork: Ibidem

Fork of baptgb/mbox-viewer (MIT, keep `LICENSE`). Product name "Ibidem", identifier
`com.mboxchat.app` (own data folder; kept from the former name "Mbox Chat", changing it would lose
the mailboxes already imported). It adds a chat with a local model through Ollama:

- `src-tauri/src/chat/`: `ollama.rs` (client), `runtime.rs` (finds, installs, starts and stops Ollama), `tools.rs` (4 read-only tools), `engine.rs` (one
  turn, tested with a scripted model), `person.rs` (one sentence per person, kept on disk), `mod.rs` (sessions, model for the memory of the computer).
  Contract: `docs/contracts.md`, "Chat".
- `src/chatStore.ts`, `src/summaryStore.ts`, `src/components/ChatPanel.tsx`, `src/lib/chatText.ts`, `src/api/mockChat.ts`.
- `src-tauri/src/notebook.rs`, `src/notebookStore.ts`, `src/components/NotebookView.tsx`,
  `src/components/KeepButton.tsx`: notebook of the texts kept by the user, with their sources.
  Contract: `docs/contracts.md`, "Notebook".
- `src-tauri/src/dictation/`: dictation of a question (microphone, download of the speech model,
  recognition inside the app). `src/dictationStore.ts`, `src/components/Dictation.tsx`,
  `src/api/mockDictation.ts`. Contract: `docs/contracts.md`, "Dictation".
- `src/columns.ts`, `src/components/ColumnHandle.tsx`: widths of the columns.
- `src/readerZoom.ts`, `src/lib/framePointer.ts`: zoom of the open message. WebKit runs no listener
  in the sandboxed frame, so the page around it handles the pointer there; Chromium keeps its own.
- Rules: the voice never leaves the app: no speech service of the system or of the web view.
- Rules: the mail only goes to `127.0.0.1` (`net::LoopbackClient`), never to a `:cloud` model;
  the tools never write; the text of the model is never rendered as HTML, links or images.
- Install on a Mac: `bash installer-mac.sh`.
- Read `CONTEXTE.md` first: goal, decisions, versions, what is untested, known traps, next ideas.
- `.github` and the release checklist below belong to the original project. A version here is a
  commit on `main` and a tag `vN`, with its line in `CONTEXTE.md`.
- `README.md`, `CONTEXTE.md`, `installer-mac.sh` and the commit messages of versions are in French.
- Never put real mail, names or addresses in the repository (tests included): it is public.

## Environment (required in every shell)

Node and Rust may only exist in the `.outils` folder that `installer-mac.sh` made, here or in a
neighbouring `ibidem*` or `mbox-chat*` folder; they are NOT on the default PATH. Start every shell command that
touches cargo/rustc/tauri/npm/playwright with:

```sh
source scripts/dev-env.sh
```

That Rust has the minimal profile: `rustup component add clippy rustfmt` before linting. The list
below comes from the original project; check what is really installed.


- Rust 1.100 stable, installed targets: `aarch64-apple-darwin`, `x86_64-apple-darwin`, `x86_64-pc-windows-msvc`.
- Node 22 / npm 11. Dependencies already installed (`npm install` done).
- `cargo-xwin` installed (Windows cross-compilation). NSIS + LLVM through brew.
- Crate sources: `~/.cargo/registry/src/*/<crate>-<version>/`. **Read the source or the docs of
  the exact version resolved in `Cargo.lock` instead of guessing an API** (tantivy 0.27,
  mail-parser 1.0 and tauri 2.x change often).

## Commands

| What | Command (from the repository root) |
|---|---|
| Rust tests | `cd src-tauri && cargo test` |
| A single test | `cd src-tauri && cargo test <name> -- --nocapture` |
| Quick check | `cd src-tauri && cargo check` |
| Rust lint | `cd src-tauri && cargo clippy --all-targets -- -D warnings` |
| Headless build (no window, no GTK): tests and lint | `cd src-tauri && cargo test --no-default-features` and `cargo clippy --no-default-features --all-targets -- -D warnings` |
| Docker image (headless) and its smoke test | `docker build --build-arg VERSION=<v> -t mbox-viewer:local . && scripts/docker-smoke.sh mbox-viewer:local <v>` |
| TS typecheck | `npx tsc --noEmit` |
| Frontend tests | `npx vitest run` |
| Frontend build | `npm run build` |
| E2E tests (Playwright, mock mode) | `npm run e2e` |
| Version coherence (manifests, CHANGELOG, docs, home pages) | `npm run check:versions` |
| Send the site pages to Google (Indexing API, Search Console sitemaps) | `npm run index:google -- <urls\|publish\|status\|sitemaps>` |
| App in dev mode | `npm run tauri dev` |
| macOS build | `npm run tauri build -- --target universal-apple-darwin` |
| Windows build (from macOS) | `npm run tauri build -- --runner cargo-xwin --target x86_64-pc-windows-msvc --bundles nsis` |
| Both installers into `release/` | `scripts/package.sh [mac\|win\|all]` |

Website documentation: pages are Markdown with front matter under
`site-src/docs/<en|fr>/<section>/<slug>.md` (sections in `site-src/docs/sections.json`, strings and
template in `site-src/`). `npm run docs:build` checks them against the writing rules of
`docs/superpowers/specs/2026-12-02-website-docs-design.md` (section 5) and writes `site/docs/`,
`site/fr/docs/`, `site/sitemap.xml`, `site/robots.txt` and `site/llms*.txt`; `npm run docs:check`
runs the checks only. Edit the sources, never the generated HTML, and commit both. The front matter
schema is documented at the top of `scripts/build-docs.cjs`. Screenshots for the pages:
`NODE_PATH=/opt/homebrew/lib/node_modules node scripts/screenshots.cjs docs` with the UI running
(`npx vite --port 1420`), written to `site/docs/img/`.

Release checklist: bump the version in `package.json` and `package-lock.json`
(`npm version X.Y.Z --no-git-tag-version`), in `src-tauri/Cargo.toml` (then `cargo check` updates
`Cargo.lock`) and in `src-tauri/tauri.conf.json`; add the `## X.Y.Z (date)` section to
`CHANGELOG.md`; run `npm run docs:build` (it replaces `{{version}}` in the documentation sources
and writes the version into the home pages) and `npm run check:versions`; commit, tag `vX.Y.Z`,
push. The release workflow refuses a tag whose version differs from `package.json` and checks the
names of the built files; the CI runs both checks on every push. Documentation pages name the
current version only through `{{version}}`; an older version is written as a minimum ("0.4.0 or
later") or in the changelog page.

The cargo `target/` directory is shared: several `cargo` runs in parallel queue up on its lock,
which is expected. Do not run `cargo clean`.

## Conventions

- Rust: `thiserror` for errors (`crate::error::AppError`), no `unwrap()` outside tests, no
  `panic!` on data coming from an mbox file (a corrupt mbox must never crash the app: degrade,
  count the error, carry on).
- All business logic is tested (`#[cfg(test)]` or `src-tauri/tests/`), fixtures in
  `src-tauri/tests/fixtures/`. TDD: write the failing test before the implementation.
- Frontend: functional components, global state through `zustand` (`src/store.ts`), backend
  access only through `src/api/` (never `invoke` directly in a component). The mock mode
  (`src/api/mock.ts`) must keep working: it serves browser development and the E2E tests.
- UI: texts through `src/i18n.ts` (fr + en), never a hard-coded UI string in a component. The
  language is a user setting (`settings.json`, `get_settings` / `set_settings`); "system" follows
  the OS locale. Components re-render on a language change through `useLang()` (`src/store.ts`).
- Backend strings are English only and listed in `docs/messages.md`, each user-facing one with a
  stable code and named params (`AppError.code/params`, `Warning.code/params`,
  `MailboxInfo.status_reason`). The frontend translates by code only (`error.<code>`,
  `warning.<code>`, `stale.<reason>` in `src/i18n.ts`) and falls back to the English text; never
  match or parse English (or French) message text with regexes. A new code goes into
  `docs/messages.md`, `src-tauri/src/messages.rs`, `src/api/mockMessages.ts` and `src/i18n.ts`
  (both languages) together: tests on both sides read `docs/messages.md` and fail otherwise.
- No new dependency without mentioning it in the final report (`Cargo.toml` / `package.json`
  are shared between agents: edit them minimally and additively).
- Only touch the files in your scope. If you must change a file outside it (e.g. `lib.rs`,
  `Cargo.toml`), say so in your report.
- Everything is written in English: code comments, doc comments, log messages, test data,
  documentation, commit messages and reports. Code identifiers are English too.
- Typography: never use the em dash character (U+2014) in code, comments, strings or docs. Use
  commas, colons or parentheses instead. Keep the ellipsis character where it already exists in
  UI strings.
