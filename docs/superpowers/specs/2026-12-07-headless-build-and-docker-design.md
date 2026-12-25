# Mbox Viewer: headless build and Docker image (v0.11.0)

Date: 2026-12-07. Status: design, to be implemented in 0.11.0. No em dash in this document.
Complements the CLI spec (`2026-12-06-cli-complete-design.md`), the MCP spec
(`2026-12-02-mcp-server-design.md`), the website docs spec (`2026-12-02-website-docs-design.md`)
and `docs/contracts.md`, sections "Command line, complete (v0.10)" and "MCP server (v0.4)".

The lead fixed eight decisions before this design (one binary, one crate, a `gui` Cargo feature;
headless start text and exit 2; `(headless)` version suffix; a self-contained multi-stage
Dockerfile; a GHCR job in the release workflow; a headless CI job; two documentation pages; the
0.11.0 bump). This document refines them against the code at commit `d9c9049` and the crate
versions of `src-tauri/Cargo.lock` (tauri 2.13.0, tauri-build 2.8.0, dirs 7.0.0, ureq 3.5.2,
cargo 1.100.1). Every claim marked "verified" was checked on this machine.

## 1. Goal

1. `cargo build --release --no-default-features` (from `src-tauri/`) builds the same executable,
   `mbox-viewer`, with the same 48 commands, the same `--mcp` server and the same
   `--export-mcpb`, but without the window. It links no GTK, WebKitGTK, libsoup or
   JavaScriptCore library, so it runs on a server or in a container.
2. An official multi-architecture image `ghcr.io/baptgb/mbox-viewer` (`linux/amd64`,
   `linux/arm64`) is built from a `Dockerfile` at the repository root and published by the release
   workflow on every `vX.Y.Z` tag with the tags `X.Y.Z`, `X.Y` and `latest`.
3. CI proves on every push that the headless build compiles, passes its tests, stays clippy clean
   without the GTK/WebKit packages, links none of their libraries, and that the image builds and
   passes a smoke test.
4. The website documents the image (page `command-line/docker`) and scheduled use
   (`command-line/automation`), and every place that describes the executable knows about the
   headless build.

## 2. Non-goals

- No second crate, no second binary name, no workspace. No `[[bin]]` change.
- No change to the command table (`cli::spec::COMMANDS`), the grammar, the JSON outputs, the exit
  code table (exit 2 already means "usage error"), `docs/messages.md` or the MCP tools.
- No headless installers: the release does not attach a headless Linux tarball (open point 11.2).
- No Windows or macOS headless distribution. The headless build compiles and tests on macOS (the
  developers' machines) and Linux; on Windows it is not built by CI.
- No HTTP transport for MCP: the container serves MCP over stdio (`docker run -i`).
- No `tini` in the image (the lead fixed the runtime packages to `ca-certificates` and `tzdata`);
  the docs recommend `docker run --init` instead (section 5.5, open point 11.4).
- No change to `--help`: it stays identical in both builds ("Needs the app to be closed" stays
  true: in a container another exclusive command can hold the data folder).
- No JSON form of `--version`: the contract says "(text only)" (`docs/contracts.md`, v0.10
  command table, row `--version`; `--json` is refused on `--help` and `--version`, grammar rule 7).
  The `headless` boolean the lead mentioned "if --version has one" is therefore not added.

## 3. Build and features

### 3.1 Coupling, measured

`grep -rn tauri src-tauri/src` (verified) gives these files. Everything else (`state.rs` and
`state/`, `cli/`, `mcp/`, `index/`, `mbox/`, `import/`, `model/`, `query/`, `annotations.rs`,
`export.rs`, `settings.rs`, `messages.rs`, `error.rs`) has no `tauri` path.

| File | What uses Tauri | Decision |
|---|---|---|
| `lib.rs` | `run()` (builder, plugins, setup, `generate_handler!`, `generate_context!`), `InstanceLock`, `create_main_window`, `on_second_instance` (`#[cfg(desktop)]`), `on_run_event`, `release_instance_lock`, `open_in_background`, `open_paths_now`, the `menu` module (`tauri::menu`, `tauri_plugin_dialog`), plus pure helpers used only by them (`MAIN_WINDOW`, `MAIL_FILE_EXTENSIONS`, `mbox_args`, `EXIT_JOBS_DEADLINE`, `stop_work_before_exit`) and their tests | Moved as a whole into a new module file `src/gui.rs`, gated at module level |
| `commands/mod.rs` | the 48 Tauri commands, `impl Emitter for AppHandle`, `impl SemanticEmitter for AppHandle`, `PendingOpenFiles`, `queue_open_files`, the `EVENT_*` constants, dialogs | Module gated; two plain structs move out (3.5) |
| `links.rs` | `tauri::Url` (also in its pure `classify_new_window`), `tauri_plugin_opener`, `tauri::Emitter` | Module gated (its tests run in the default build only) |
| `busy.rs` | `show_and_exit` (`tauri_plugin_dialog`); `busy_text` is pure but used only by `show_and_exit` (the command line has its own `cli::session::busy_text`) | Module gated |
| `locale.rs` | `current(&AppHandle)` and its imports (`tauri::{AppHandle, Manager, Runtime}`, `crate::state::AppState`); `Lang`, `resolve`, `is_french_locale` are pure | Only `current` and those two `use` lines gated; the module stays |
| `mcp/paths.rs`, `mcp/bundle.rs` | comments, and `include_str!("../../tauri.conf.json")` inside `#[cfg(test)]` (verified: `paths.rs` tests start line 128, `bundle.rs` tests line 638) | Unchanged |
| `mcp/mod.rs`, `mcp/logger.rs`, `cli/progress.rs`, `mcp/snippets.rs`, `model/mod.rs` | comments, test names and test strings only | Unchanged |
| `cli/spec.rs` | test `tauri_commands()` reads the text of `src/lib.rs` | Path changes to `src/gui.rs` (3.7) |

Hidden coupling found while measuring (not in the lead's list):

- `state.rs` line 31 imports `crate::commands::{InlineImage, MessageDetail}` (`AppState::get_message`
  returns `MessageDetail`, `inline_images` builds `InlineImage`). Gating `commands` alone would
  break the headless build: both structs move to `state.rs` (3.5).
- `commands/mod.rs` line 890 calls `crate::menu::refresh`: after the move it is
  `crate::gui::menu::refresh` (both sides gated).
- `sys-locale` is used only by `locale::current` and `busy::show_and_exit` (verified by a per-crate
  grep of every dependency outside the gated files: it is the only one). cargo 1.100 warns
  `unused dependency` (lint `cargo::unused_dependencies`, verified on a scratch crate), so
  `sys-locale` becomes optional under `gui` too.
- `main.rs` line 2 sets `windows_subsystem = "windows"` in release builds: it becomes conditional
  on the feature (3.6), so a headless Windows build would be a console program.
- One item outside the gated files is used only from them: `AppState::begin_activity`
  (`state.rs` line 845, `#[cfg(test)] pub(crate)`), whose only caller is a test of today's
  `lib.rs` (`let stuck = state.begin_activity();`, line 927) that moves into `gui.rs`. Left as is,
  `cargo clippy --no-default-features --all-targets -- -D warnings` fails with `method
  begin_activity is never used` (found by the spec review on a scratch tree). Its attribute becomes
  `#[cfg(all(test, feature = "gui"))]` (3.4). The other candidates checked by name
  (`percent_decode`, `is_invisible_format_char`) have users outside the gated files. With that one
  change, the headless clippy run is clean and `cargo test --no-default-features` passes (same
  scratch tree: unit tests and every integration test file).

### 3.2 `src-tauri/Cargo.toml`

Diff shape (the `version` line belongs to P3, section 9; nothing else changes):

```toml
[lib]
name = "mbox_viewer_lib"
# rlib only: the staticlib and cdylib types of the Tauri template serve mobile targets, which this
# project does not build; with `lto = true` each of them cost a full extra LTO link.
crate-type = ["rlib"]

# The desktop app (window, menus, native dialogs) is the default feature. Without it
# (`cargo build --no-default-features`), the same `mbox-viewer` executable keeps the command line,
# the MCP server and `--export-mcpb`, and links no GTK, WebKitGTK or libsoup library (servers,
# Docker image). Spec: docs/superpowers/specs/2026-12-07-headless-build-and-docker-design.md.
[features]
default = ["gui"]
gui = [
    "dep:tauri",
    "dep:tauri-build",
    "dep:tauri-plugin-opener",
    "dep:tauri-plugin-dialog",
    "dep:tauri-plugin-window-state",
    "dep:tauri-plugin-log",
    "dep:tauri-plugin-clipboard-manager",
    "dep:tauri-plugin-single-instance",
    "dep:sys-locale",
]

[build-dependencies]
tauri-build = { version = "2", features = [], optional = true }

[dependencies]
tauri = { version = "2", features = [], optional = true }
tauri-plugin-opener = { version = "2", optional = true }
tauri-plugin-dialog = { version = "2", optional = true }
tauri-plugin-window-state = { version = "2", optional = true }
tauri-plugin-log = { version = "2", optional = true }
tauri-plugin-clipboard-manager = { version = "2", optional = true }
serde = { version = "1", features = ["derive"] }
# ... unchanged ...
html-escape = "0.2"
# Language of the native menus and dialogs (desktop app only).
sys-locale = { version = "0.3", optional = true }
# ... unchanged ...

[target.'cfg(not(any(target_os = "android", target_os = "ios")))'.dependencies]
tauri-plugin-single-instance = { version = "2", optional = true }
```

Facts behind this shape (all verified on a scratch crate with cargo 1.100.1):

- An optional build-dependency enabled through `dep:` in a feature works, and `#[cfg(feature =
  "gui")]` is honoured inside `build.rs` (Cargo compiles the build script with the package
  features).
- A target-specific optional dependency (`tauri-plugin-single-instance`) can be enabled from a
  feature with `dep:`.
- `cargo build --locked --no-default-features` accepts the existing lockfile: `Cargo.lock` lists
  optional dependencies whatever the features, so making them optional does not change it.
- The Tauri CLI 2.13.0 (`node_modules/@tauri-apps/cli`) passes `--features tauri/custom-protocol`
  to cargo (the string is in its binary). `dep-name/feature` still enables a `dep:`-gated
  optional dependency, and `gui` stays in the default features, so `npm run tauri dev` and
  `npm run tauri build` keep building the app unchanged.
- tauri-build 2.8.0 `manifest::check` reads the `features` of the `tauri` dependency
  (`Dependency::Detailed`); `optional = true` does not affect it.

- `crate-type` drops `staticlib` and `cdylib` (kept: `rlib`). The library is compiled as every
  listed type, and with `[profile.release] lto = true, codegen-units = 1` each final artifact (the
  static library, the dynamic library and the `mbox-viewer` binary) gets its own fat-LTO pass over
  the whole dependency graph (tantivy, rmcp, ureq, lopdf, ...). Only the binary is used: the
  desktop bundles and the Docker image ship it alone, and the two other types exist in the Tauri
  template for iOS and Android, which this repository does not target (`src-tauri/gen/` holds
  only the capability `schemas/`). Dropping them removes two serial LTO links from every release
  build, desktop and Docker alike, and changes nothing else; step 10.2.7 checks that `npm run
  tauri build` still produces the app.

No other dependency changes. `[dev-dependencies]` stays as is.

### 3.3 `src-tauri/build.rs`

```rust
fn main() {
    // Desktop app (default feature `gui`): Tauri code generation, Windows resources and the
    // `desktop` / `mobile` / `dev` cfg aliases. The headless build (`--no-default-features`)
    // needs none of them: it compiles no Tauri code.
    #[cfg(feature = "gui")]
    tauri_build::build()
}
```

Without the feature, tauri-build does not emit `cargo:rustc-check-cfg=cfg(desktop)` (its
`cfg_alias`, `tauri-build-2.8.0/src/lib.rs` line 304). Every `#[cfg(desktop)]` and
`#[cfg_attr(mobile, ...)]` of the crate is in `lib.rs` today and moves into `src/gui.rs`, a file
that the headless build never parses, so no `unexpected_cfgs` warning can appear. The headless
build also needs neither `tauri.conf.json` nor the built frontend (`dist/`): `generate_context!`
is inside `gui.rs`.

### 3.4 Gated items, by file and symbol

| File | Change | Symbols |
|---|---|---|
| `src/lib.rs` | `#[cfg(feature = "gui")]` on module declarations; `pub use gui::run` under the feature; a headless `run()` otherwise | `pub mod busy`, `pub mod commands`, `mod gui` (new), `pub mod links` |
| `src/gui.rs` (new) | whole file gated through its `mod` line | `InstanceLock`, `run` (keeps `#[cfg_attr(mobile, tauri::mobile_entry_point)]`), `MAIN_WINDOW`, `create_main_window`, `on_second_instance`, `on_run_event`, `EXIT_JOBS_DEADLINE`, `stop_work_before_exit`, `release_instance_lock`, `open_in_background`, `MAIL_FILE_EXTENSIONS`, `mbox_args`, `open_paths_now`, `pub(crate) mod menu`, and the `tests` module (menu labels, GTK items, quitting, `mbox_args`, window configuration, webview permissions) |
| `src/commands/mod.rs` | gated from `lib.rs`; `MessageDetail` and `InlineImage` replaced by `pub use crate::state::{InlineImage, MessageDetail};`; the imports only they used (`serde::{Deserialize, Serialize}`, `crate::mbox::{Address, Attachment, Header}`) removed (3.5); `crate::menu::refresh` becomes `crate::gui::menu::refresh` | all commands, `impl Emitter for AppHandle<R>`, `impl SemanticEmitter for AppHandle<R>`, `PendingOpenFiles`, `queue_open_files`, `EVENT_*` |
| `src/links.rs` | gated from `lib.rs`, file unchanged | `EVENT_MAILTO_REQUESTED`, `MailtoRequested`, `NewWindowAction`, `classify_new_window`, `handle_new_window`, tests |
| `src/busy.rs` | gated from `lib.rs`, file unchanged | `busy_text`, `show_and_exit`, tests |
| `src/locale.rs` | `#[cfg(feature = "gui")]` on `use tauri::{AppHandle, Manager, Runtime};`, on `use crate::state::AppState;` and on `pub fn current`; module doc gains one sentence ("`current` exists only in the desktop app build") | `Lang`, `resolve`, `is_french_locale` and the three tests stay in both builds |
| `src/main.rs` | `#![cfg_attr(all(not(debug_assertions), feature = "gui"), windows_subsystem = "windows")]`; comment on the headless `run()` | (no gating of the dispatch) |
| `src/state.rs` | receives `MessageDetail` and `InlineImage` (3.5); `#[cfg(test)]` on `AppState::begin_activity` becomes `#[cfg(all(test, feature = "gui"))]` (its only caller is a `gui.rs` test) | `begin_activity` (tests of the default build only) |
| `src/cli/mod.rs` | new headless helpers (section 4), always compiled | `HEADLESS`, `HEADLESS_SUFFIX`, `version_text`, `NO_WINDOW`, `no_window`, `no_window_to` |

`src/lib.rs` after the change (doc comment rewritten, the 19 module lines kept in order):

```rust
//! Library of Mbox Viewer: the engine (mbox, index, state, annotations, model), the command line
//! (`cli`) and the MCP server (`mcp`). With the default Cargo feature `gui`, also the Tauri app
//! (`gui`, `commands`, `links`, `busy`); without it (`--no-default-features`) the same executable
//! has no window (spec `docs/superpowers/specs/2026-12-07-headless-build-and-docker-design.md`).

pub mod annotations;
#[cfg(feature = "gui")]
pub mod busy;
pub mod cli;
#[cfg(feature = "gui")]
pub mod commands;
pub mod error;
pub mod export;
#[cfg(feature = "gui")]
mod gui;
pub mod import;
pub mod index;
#[cfg(feature = "gui")]
pub mod links;
pub mod locale;
pub mod mbox;
pub mod mcp;
pub mod messages;
pub mod model;
pub mod query;
pub mod settings;
pub mod state;

/// Starts the desktop app (Tauri). `main` calls it when `argv[1]` is not a command flag.
#[cfg(feature = "gui")]
pub use gui::run;

/// Headless build: there is no window to start, so a start without a command (or with only file
/// paths) is a usage error: the text of [`cli::NO_WINDOW`] on stderr, exit code 2.
#[cfg(not(feature = "gui"))]
pub fn run() {
    std::process::exit(cli::no_window())
}
```

The headless `run()` must not contain the text `generate_handler![` (not even in a comment): the
`spec.rs` test looks for its first occurrence (it reads `gui.rs` after the move, but keep both files
free of stray occurrences).

### 3.5 Moves

1. `src/gui.rs`: lines 21 to 1059 of today's `lib.rs` (1059 lines; from `use std::ffi::OsString;`
   to the end of `mod tests`) move unchanged except for paths. The module doc is today's `lib.rs` first line ("Tauri assembly
   point: plugins, state, native menu, system events, commands."). Path fixes: `state::`,
   `mcp::`, `locale::`, `settings::`, `busy::`, `commands::`, `links::` become `crate::...`; in
   `menu`, `crate::MAIN_WINDOW` and `crate::MAIL_FILE_EXTENSIONS` become `super::MAIN_WINDOW` and
   `super::MAIL_FILE_EXTENSIONS`; in the tests, `state::NoopEmitter` and `state::StatusReason`
   become `crate::state::...`. `include_str!("../tauri.conf.json")` and
   `include_str!("../capabilities/default.json")` keep their paths (`src/gui.rs` sits next to
   `src/lib.rs`). Use `git mv`-friendly editing (create `gui.rs` from the old content, then trim
   `lib.rs`) so that `git log --follow` keeps some history.
2. `MessageDetail` and `InlineImage` (with their derives, serde attributes and doc comments,
   unchanged) move from `commands/mod.rs` to `state.rs`, next to `AppState::get_message`.
   `state.rs` already imports `serde::{Deserialize, Serialize}`, `crate::index::MessageSummary`
   and `crate::mbox::Attachment`; it adds `Address` and `Header` to its existing `use
   crate::mbox::{...}` line and drops its `use crate::commands::{InlineImage, MessageDetail};`
   line. `commands/mod.rs` drops `use serde::{Deserialize, Serialize};` (line 10) and `use
   crate::mbox::{Address, Attachment, Header};` (line 21), which only the two moved structs used;
   otherwise the default build fails `cargo clippy --all-targets -- -D warnings` with `unused
   imports` (found by the spec review on a scratch tree; a grep confirms that these imports
   serve only the two structs). `commands/mod.rs` re-exports the structs with `pub use
   crate::state::{InlineImage, MessageDetail};`, so the Tauri command signatures and the path
   `commands::MessageDetail` keep working, and the serialised JSON does not change (no TypeScript
   change).

### 3.6 `main.rs`

Only two changes; the dispatch order stays `process_args`, `--export-mcpb`, `--mcp`, command line,
then `run()`:

```rust
// Prevents additional console window on Windows in release, DO NOT REMOVE!!
// (desktop app only: the headless build is a console program)
#![cfg_attr(
    all(not(debug_assertions), feature = "gui"),
    windows_subsystem = "windows"
)]
```

and a comment above the first match: "Without the `gui` feature, `mbox_viewer_lib::run()` prints
that this build has no window and exits with code 2." Both `run()` call sites (`ProcessArgs::App`
and `cli::parse_args` returning `None`) therefore behave the same in the headless build.

### 3.7 Tests in each build

| Test | Default build | Headless build |
|---|---|---|
| Unit tests of `gui.rs`, `commands`, `links`, `busy` | run | not compiled |
| `locale` tests (`resolve`, `is_french_locale`) | run | run |
| `cli::spec` test `every_tauri_command_has_a_command_line_equivalent_or_a_reason` | run | run: `tauri_commands()` only reads the text of `src/gui.rs` (path changed from `src/lib.rs`, with the doc comment on `GUI_COVERAGE` line 722 and the two messages "generate_handler! in lib.rs" and "is not a Tauri command of lib.rs" updated to `gui.rs`); `GUI_COVERAGE` is a plain static, compiled in both builds |
| `tests/cli_docs.rs` (uses `COMMANDS`, `GUI_COVERAGE`) | run | run |
| `tests/cli.rs` `--version` assertion (line 618) | expects `mbox-viewer <v>\n` | expects `mbox-viewer <v> (headless)\n` (`if cfg!(feature = "gui")`) |
| New unit test `cli::tests::version_names_the_headless_build` | run | run |
| New unit test `cli::tests::a_start_without_a_command_is_a_usage_error_in_the_headless_build` (`no_window_to`) | run | run |
| New integration test `tests/cli.rs` `headless_build_without_a_command_is_a_usage_error`, `#[cfg(not(feature = "gui"))]` | not compiled | run: the binary with no argument and with `Inbox.mbox` exits 2, stdout empty, stderr starts with `mbox-viewer: this build of Mbox Viewer has no window` and contains `--help` |
| `cli::tests::help_and_version_need_no_data_directory` (`src/cli/mod.rs` line 1423) | expects the plain text | uses `version_text()`'s expected form (same `cfg!` switch) |
| Every other unit and integration test (`tests/mcp.rs`, `tests/mcp_bundle.rs`, `tests/cli_*.rs`, ...) | run | run unchanged (they spawn `CARGO_BIN_EXE_mbox-viewer` with a command flag) |

Integration tests are compiled with the package features, so `cfg!(feature = "gui")` works in
`tests/*.rs`. TDD order for P1: write the three new tests and the `cfg!` expectations first, see
them fail under `--no-default-features` (the feature does not exist yet, so start with the
Cargo.toml change), then implement.

## 4. Headless runtime behaviour

New items in `src/cli/mod.rs` (always compiled, so their tests run in both builds):

```rust
/// Built without the desktop app (Cargo feature `gui` off, `--no-default-features`).
pub const HEADLESS: bool = cfg!(not(feature = "gui"));
/// Suffix of `--version` in the headless build.
pub const HEADLESS_SUFFIX: &str = " (headless)";

/// `--version`: `mbox-viewer <version>`, plus ` (headless)` in the headless build.
pub fn version_text() -> String {
    let suffix = if HEADLESS { HEADLESS_SUFFIX } else { "" };
    format!("{PROGRAM} {}{suffix}\n", env!("CARGO_PKG_VERSION"))
}

/// Usage error of a headless build started without a command ([`ProcessArgs::App`]).
pub const NO_WINDOW: &str = "this build of Mbox Viewer has no window (headless): give it a \
     command, for example --index <path> or --search <mailbox> <query>";

/// Writes [`NO_WINDOW`] as a usage error to stderr and returns [`EXIT_USAGE`].
pub fn no_window() -> i32 { report(&CliError::Usage(NO_WINDOW.to_string())) }

/// [`no_window`] into `err` (tests).
pub fn no_window_to(err: &mut dyn Write) -> i32 {
    report_to(&CliError::Usage(NO_WINDOW.to_string()), err)
}
```

`execute` uses `version_text()` for `Command::Version` (today: `format!("{PROGRAM} {}\n", ...)`,
line 508).

Texts, exactly:

| Situation | Build | stdout | stderr | Exit |
|---|---|---|---|---|
| `mbox-viewer` (no argument), `mbox-viewer Inbox.mbox`, a non-Unicode first argument | default | (window) | (window) | unchanged |
| same | headless | empty | `mbox-viewer: this build of Mbox Viewer has no window (headless): give it a command, for example --index <path> or --search <mailbox> <query>` then `Run "mbox-viewer --help" for the usage.` | 2 |
| `mbox-viewer --version` | default | `mbox-viewer 0.11.0` | empty | 0 |
| `mbox-viewer --version` | headless | `mbox-viewer 0.11.0 (headless)` | empty | 0 |
| `mbox-viewer --version --json` | both | empty | unchanged usage error (`--json` is not accepted) | 2 |
| every other command, `--mcp`, `--export-mcpb` | headless | identical to the default build | identical | identical |

The second stderr line comes from the existing `CliError::Usage` rendering, so the headless text
reuses the usage error path and its exit code (`EXIT_USAGE` = 2, contract table "Exit codes and
texts": "2: Usage error"). The text is a plain command line text like the other `CliError` texts,
not a coded message: `docs/messages.md` does not change.

Unchanged on purpose: `--help` (header `Mbox Viewer <version> command line`), the MCP
`serverInfo.version`, the owner note `version` (`.lock-owner.json`), `--paths`. A script detects
the headless build with `mbox-viewer --version | grep -q '(headless)'`.

## 5. Docker image

### 5.1 `Dockerfile` (repository root, complete)

Verified: the tags `rust:1.100-bookworm` (amd64 and arm64/v8 among its images, pushed
2026-12-05), `rust:1.100.0-bookworm`, `rust:1.100-slim-bookworm` and `debian:bookworm-slim` exist
on Docker Hub. The crate needs `rust-version = "1.94"`; the image has 1.100. The builder and the
runtime share Debian 12 (glibc 2.36). The build needs a C compiler for `ring` (ureq/rustls) and
`zstd-sys` (tantivy, statically bundled), which the full `rust` image has. The only non-test
file the crate includes at compile time is `src-tauri/icons/128x128@2x.png`
(`mcp::bundle::ICON`); `tauri.conf.json` and `docs/messages.md` are included by tests only.

```dockerfile
# syntax=docker/dockerfile:1
#
# Headless Mbox Viewer: the command line and the MCP server, no window (Cargo feature "gui" off).
# Spec: docs/superpowers/specs/2026-12-07-headless-build-and-docker-design.md
#
#   docker build -t mbox-viewer .
#   docker run --rm -v mbox-viewer-state:/state -v "$PWD:/data:ro" mbox-viewer --index /data/Inbox.mbox
#
# Every persistent file (mailbox list, indexes, imports, tags and folders, settings, MCP token,
# logs, audit log, AI search model) lives under /state/com.mboxviewer.viewer: keep /state in a
# volume. Mail files are mounted under /data, always at the same path.

FROM rust:1.100-bookworm AS builder
WORKDIR /src/src-tauri
COPY src-tauri/Cargo.toml src-tauri/Cargo.lock src-tauri/build.rs ./
COPY src-tauri/src ./src
COPY src-tauri/icons/128x128@2x.png ./icons/128x128@2x.png
RUN --mount=type=cache,id=mbox-viewer-cargo-registry,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,id=mbox-viewer-target,target=/src/src-tauri/target,sharing=locked \
    cargo build --release --locked --no-default-features \
 && install -D -m 0755 target/release/mbox-viewer /out/mbox-viewer

FROM debian:bookworm-slim
ARG VERSION=dev
LABEL org.opencontainers.image.title="Mbox Viewer (headless)" \
      org.opencontainers.image.description="Index, search, read, tag and export mbox files, Google Takeout archives and Maildir folders from the command line, and serve them to AI assistants over MCP (stdio). No window." \
      org.opencontainers.image.source="https://github.com/baptgb/mbox-viewer" \
      org.opencontainers.image.url="https://baptgb.github.io/mbox-viewer/" \
      org.opencontainers.image.documentation="https://baptgb.github.io/mbox-viewer/docs/command-line/docker.html" \
      org.opencontainers.image.licenses="MIT" \
      org.opencontainers.image.version="${VERSION}"
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates tzdata \
 && rm -rf /var/lib/apt/lists/* \
 && groupadd --gid 1000 mbox \
 && useradd --uid 1000 --gid 1000 --home-dir /state --no-create-home --shell /usr/sbin/nologin mbox \
 && mkdir -p /state /data \
 && chown 1000:1000 /state /data \
 && chmod 0700 /state
COPY --from=builder /out/mbox-viewer /usr/local/bin/mbox-viewer
COPY LICENSE /usr/share/doc/mbox-viewer/LICENSE
ENV HOME=/state \
    XDG_DATA_HOME=/state \
    XDG_CONFIG_HOME=/state/config \
    XDG_CACHE_HOME=/state/cache
VOLUME /state
WORKDIR /data
USER 1000:1000
ENTRYPOINT ["mbox-viewer"]
CMD ["--help"]
```

Notes:

- The cache mounts speed up local rebuilds; the binary is copied out of the cached `target`
  within the same `RUN`. They are not part of the GitHub Actions layer cache (that is expected:
  the release job caches layers through `type=gha`, section 6).
- `USER 1000:1000` is numeric so that Kubernetes `runAsNonRoot` can check it. `/state` is created
  with mode 0700: a new named volume copies the owner and mode of the image folder.
- `tzdata` lets `-e TZ=Europe/Paris` change the local times of the text output (dates of
  `--message`, busy texts); without `TZ` the container is in UTC. `ca-certificates` is kept for
  the general case; the model download itself uses the Mozilla roots built into ureq 3.5.2
  (`rustls-webpki-roots`, verified), and honours `HTTPS_PROXY` / `NO_PROXY`
  (`ureq::Proxy::try_from_env`, `model/install.rs` line 124).
- `ARG VERSION=dev`: the version is passed by the workflows (`--build-arg VERSION=...`); a local
  build without it labels the image `dev`. The Dockerfile names no version, so
  `scripts/check-versions.cjs` has nothing to learn about it.

### 5.2 `.dockerignore` (complete)

```text
# Docker build context: only what `cargo build --release --no-default-features` reads (Dockerfile)
# and the license copied into the image. Everything else (node_modules, target, site, dist, docs,
# tests, fixtures, .git) stays out.
*
!LICENSE
!src-tauri/Cargo.toml
!src-tauri/Cargo.lock
!src-tauri/build.rs
!src-tauri/src
!src-tauri/icons/128x128@2x.png
```

Verified with `docker build -o type=local` on a scratch tree: the context then holds exactly
`LICENSE`, `src-tauri/{Cargo.toml,Cargo.lock,build.rs}`, `src-tauri/src/**` and the icon, and
leaves out `target/`, `node_modules/`, `site/` and the other icons. Cargo needs no `tests/` folder
to build the library and the binary.

### 5.3 Folder mapping on Linux

The app resolves its folders through `mcp::paths` (rules of tauri 2.13 `path/desktop.rs`) and
`dirs` 7.0.0 (`lin.rs`, verified): `data_local_dir()` = `data_dir()` = `$XDG_DATA_HOME` when it is
absolute, else `$HOME/.local/share`; `cache_dir()` = `$XDG_CACHE_HOME` or `$HOME/.cache`;
`config_dir()` = `$XDG_CONFIG_HOME` or `$HOME/.config`; `home_dir()` = `$HOME`.

| What | Code | Path in the image |
|---|---|---|
| Data folder | `mcp::paths::default_data_dir` | `/state/com.mboxviewer.viewer` |
| Mailbox list, lock, owner note | `mailboxes.json`, `.lock`, `.lock-owner.json` in the data folder | `/state/com.mboxviewer.viewer/...` |
| Indexes, staging, imports (extracted zip and gzip sources, `.eml` imports), annotations, vectors | `indexes/`, `imports/`, `annotations/` in the data folder | `/state/com.mboxviewer.viewer/...` |
| Settings and MCP token | `settings::SETTINGS_FILE` in the data folder | `/state/com.mboxviewer.viewer/settings.json` |
| Logs, MCP server log, audit log | `default_logs_dir` (Linux: `<data>/logs`) | `/state/com.mboxviewer.viewer/logs/` (`mcp-server.log`, `mcp-audit.jsonl`) |
| AI search model | `model::manifest::model_dir` (`<data>/models/...`) | `/state/com.mboxviewer.viewer/models/...` |
| Legacy folders to migrate | `mcp::paths::legacy_data_dirs` (`data_dir()/<id>`, `data_dir()/com.mboxviewer.app`) | `/state/com.mboxviewer.viewer` (the same folder: no-op) and `/state/com.mboxviewer.app` (absent) |
| Attachments opened with the default app | `state::default_attachments_root` (`$XDG_RUNTIME_DIR` unset, so `cache_dir()`) | `/state/cache/com.mboxviewer.viewer/attachments`, never created: only the window's `open_attachment` uses it, and the command line never calls `cleanup_temp` |
| Window state (tauri-plugin-window-state) | `config_dir()` | none in the headless build; `XDG_CONFIG_HOME=/state/config` is set for completeness and stays unused |
| Home folder for the export folder rules | `dirs::home_dir()` in `settings::ExportDirRules` | `/state`: the MCP `export_dir` cannot be `/state` itself, a hidden folder under it, or inside the data folder |

Paths that do not land under `/state`, by design:

1. `--extract` work folder: `std::env::temp_dir()` (`cli/session.rs` line 197), so
   `/tmp/mbox-viewer-extract-<random>` in the container's writable layer, deleted at the end. It
   needs free space for the indexed copy of the archive. The docs recommend `--work-dir` on a
   mounted folder (or `--tmpfs /tmp`) for large archives.
2. `--out`, `--raw --out`, `--save-attachment --out`, `--export --out` and the MCP `export_dir`:
   wherever the user points. They must be on a mounted folder, otherwise `--rm` loses them.
3. The mail sources themselves: read in place under `/data`; the registry records their
   container path (for example `/data/Inbox.mbox`), and reading a message reads the source again,
   so the same mount must be present at the same path for every later run, including the MCP
   server.

The smoke test (5.6) asserts the `--paths --json` values.

### 5.4 Usage examples (the docs page uses these)

```sh
docker pull ghcr.io/baptgb/mbox-viewer:0.11.0
docker volume create mbox-viewer-state

# Index (read-only mail mount; the index goes to the volume).
docker run --rm -v mbox-viewer-state:/state -v "$HOME/Mail:/data:ro" \
  ghcr.io/baptgb/mbox-viewer:0.11.0 --index /data/Takeout/takeout-001.zip

# Search and read (the source path names the mailbox; see the note below).
docker run --rm -v mbox-viewer-state:/state -v "$HOME/Mail:/data:ro" \
  ghcr.io/baptgb/mbox-viewer:0.11.0 \
  --search /data/Takeout/takeout-001.zip 'from:alice has:attachment' --json

# Extract the messages of one person to a writable folder (it must exist and be writable by
# uid 1000, see 5.5).
mkdir -p out
docker run --rm --init -v mbox-viewer-state:/state -v "$HOME/Mail:/data:ro" -v "$PWD/out:/out" \
  ghcr.io/baptgb/mbox-viewer:0.11.0 --extract /data/Takeout/takeout-001.zip \
  --query 'from:alice@example.com OR to:alice@example.com' --out /out

# AI search model (downloaded once into the volume).
docker run --rm --init -v mbox-viewer-state:/state ghcr.io/baptgb/mbox-viewer:0.11.0 --install-model

# MCP: turn it on, share a mailbox, read the token.
docker run --rm -v mbox-viewer-state:/state ghcr.io/baptgb/mbox-viewer:0.11.0 --set-settings --mcp on
docker run --rm -v mbox-viewer-state:/state -v "$HOME/Mail:/data:ro" \
  ghcr.io/baptgb/mbox-viewer:0.11.0 --share /data/Takeout/takeout-001.zip
docker run --rm -v mbox-viewer-state:/state ghcr.io/baptgb/mbox-viewer:0.11.0 --mcp-config --json \
  | jq -r '.claude_desktop_json | fromjson | .mcpServers["mbox-viewer"].env.MBOX_VIEWER_MCP_TOKEN'
```

Mailbox names: a mailbox indexed from a zip is named after its entry, not after the archive
(contract "Name of a single entry"): a Google Takeout zip gives `All mail Including Spam and
Trash`, never `Takeout`. `cli::resolve_mailbox` tries an id, an exact name, then the mailboxes
whose source or archive part is the given existing path (canonical comparison), then a name
prefix. The examples therefore pass the source path itself (`/data/Takeout/takeout-001.zip`),
which works when the zip holds one mailbox and the same `/data` mount is present (the path must
exist in the container, so `--share` mounts `/data` too). The docs page also says that the
`mailbox.name` printed by `--index --json`, or a line of `--list-mailboxes`, can be used instead.

MCP client configuration (Claude Desktop form; Claude Code: `claude mcp add --scope user
mbox-viewer -e MBOX_VIEWER_MCP_TOKEN=<token> -- docker run -i --rm --init ...`):

```json
{
  "mcpServers": {
    "mbox-viewer": {
      "command": "docker",
      "args": ["run", "-i", "--rm", "--init",
               "-v", "mbox-viewer-state:/state",
               "-v", "/home/alex/Mail:/data:ro",
               "-e", "MBOX_VIEWER_MCP_TOKEN",
               "ghcr.io/baptgb/mbox-viewer:0.11.0", "--mcp"],
      "env": { "MBOX_VIEWER_MCP_TOKEN": "<token>" }
    }
  }
}
```

`-i` keeps stdin open (JSON-RPC), no `-t` (a TTY would mangle the protocol), `-e NAME` without a
value passes the variable from the client's environment so the token never appears in `args`.
`--mcp-config` inside the container prints snippets that name `/usr/local/bin/mbox-viewer`, which
a host client cannot run: the docs show the `docker run` form instead (open point 11.5).

Backup and restore of `/state` (while no exclusive command runs):

```sh
docker run --rm -v mbox-viewer-state:/state:ro -v "$PWD:/backup" debian:bookworm-slim \
  tar -C /state -czf /backup/mbox-viewer-state.tgz .
docker run --rm -v mbox-viewer-state:/state -v "$PWD:/backup:ro" debian:bookworm-slim \
  tar -C /state -xzf /backup/mbox-viewer-state.tgz
```

### 5.5 Signals, users and limits

- PID 1: the CLI installs signal handlers only for exclusive and private sessions
  (`cli/signals.rs`: "Read and annotation commands never install anything"), and the MCP server
  installs none. As PID 1 of a container, a process without a handler ignores SIGTERM and SIGINT,
  so `docker stop` would wait 10 s and kill a long `--search` or the MCP server. The docs
  therefore use `docker run --init` (Docker's built-in tini) in the MCP configuration and for
  long commands. Exclusive commands handle SIGTERM themselves (exit 143, jobs cancelled cleanly).
- User: uid and gid 1000. A named volume works as is. A bind mount for `/state` must be writable by
  uid 1000 (`chown 1000:1000`), or the container runs with `--user "$(id -u):$(id -g)"` on a folder
  that this user owns. Mail mounts only need to be readable. Every folder the container writes to
  (`--out` of `--extract`, `--export`, `--raw` and `--save-attachment`, `--work-dir`, the MCP
  `export_dir`) must exist before the run and be writable by uid 1000: when the host folder of a
  bind mount does not exist, the Docker daemon creates it owned by root (mode 0755), and the
  command fails with a write error. On a Linux host whose user is not uid 1000 (a GitHub-hosted
  runner is uid 1001), either `chown 1000:1000` the output folder or run with `--user "$(id
  -u):$(id -g)"`. `--user` with another uid cannot open a named `/state` volume (mode 0700, owner
  1000), so that form also bind-mounts `/state` to a folder owned by the same user.
- One library per volume: release builds accept no `--data-dir` (debug only), so the data folder is
  chosen by `XDG_DATA_HOME`, fixed to `/state`. Two libraries mean two volumes.
- Never mount the data folder of the desktop app into a container: the registry would hold host
  paths the container cannot read, the container would record `/data/...` paths the app cannot
  read, and the OS file lock that keeps the app and the commands apart is not guaranteed across
  the Docker Desktop VM boundary (macOS, Windows) or on network file systems.
- Two containers on the same volume on one host exclude each other through `.lock` (a `flock` on
  a local volume), exactly like two processes; the owner note names the process id inside its
  container.

### 5.6 `scripts/docker-smoke.sh` (complete; shared by CI and release)

```bash
#!/usr/bin/env bash
# Smoke test of a Mbox Viewer Docker image. Usage, from the repository root:
#   scripts/docker-smoke.sh <image> <version>
# Run by the headless job of .github/workflows/ci.yml and the docker job of release.yml. Needs
# docker and jq. Spec: docs/superpowers/specs/2026-12-07-headless-build-and-docker-design.md.
set -euo pipefail

IMAGE="${1:?usage: scripts/docker-smoke.sh <image> <version>}"
VERSION="${2:?usage: scripts/docker-smoke.sh <image> <version>}"
DATA="/state/com.mboxviewer.viewer"
FIXTURES="$(pwd)/src-tauri/tests/fixtures"
VOLUME="mbox-viewer-smoke-$$"

fail() { echo "docker-smoke: $*" >&2; exit 1; }
run() { docker run --rm -v "$VOLUME:/state" -v "$FIXTURES:/data:ro" "$IMAGE" "$@"; }

docker volume create "$VOLUME" >/dev/null
trap 'docker volume rm -f "$VOLUME" >/dev/null' EXIT

# --version names the version and the headless build.
got="$(docker run --rm "$IMAGE" --version)" || fail "--version exited $?"
[[ "$got" == "mbox-viewer $VERSION (headless)" ]] || fail "--version printed \"$got\""

# --help and the default command (CMD ["--help"]) exit 0 and print the usage. The output is
# captured first: `grep -q` in a pipeline could close it early and, under pipefail, turn a
# SIGPIPE of the docker client into a false failure.
out="$(docker run --rm "$IMAGE" --help)" || fail "--help exited $?"
grep -q '^Usage:' <<<"$out" || fail "--help printed no usage"
out="$(docker run --rm "$IMAGE")" || fail "the default command exited $?"
grep -q '^Usage:' <<<"$out" || fail "the default command printed no usage"

# Without a command, the headless build exits 2 and points to --help.
set +e
err="$(docker run --rm --entrypoint mbox-viewer "$IMAGE" 2>&1 >/dev/null)"
code=$?
set -e
[[ "$code" == 2 && "$err" == *"--help"* ]] || fail "no command: exit $code, \"$err\""

# The container runs as uid 1000.
[[ "$(docker run --rm --entrypoint id "$IMAGE" -u)" == 1000 ]] || fail "not uid 1000"

# Every folder of the app is under /state.
paths="$(run --paths --json)" || fail "--paths exited $?"
jq -e --arg d "$DATA" '
  .data_dir == $d and .logs_dir == ($d + "/logs") and .settings_file == ($d + "/settings.json")
  and (.audit_log | startswith($d + "/logs/")) and (.model_dir | startswith($d + "/"))
  and .executable == "/usr/local/bin/mbox-viewer"' <<<"$paths" >/dev/null \
  || fail "--paths: $paths"

# Index a fixture into the volume as uid 1000, then read it back.
run --index /data/gmail-takeout-sample.mbox --json --progress none \
  | jq -e '.results[0].action == "indexed"' >/dev/null || fail "--index"
count="$(run --count /data/gmail-takeout-sample.mbox)" || fail "--count exited $?"
[[ "$count" =~ ^[0-9]+$ && "$count" -gt 0 ]] || fail "--count printed \"$count\""
run --list-mailboxes --json \
  | jq -e '(.mailboxes | length) == 1 and .mailboxes[0].status == "ready"' >/dev/null \
  || fail "--list-mailboxes"

echo "docker-smoke: $IMAGE passed"
```

`src-tauri/tests/fixtures/gmail-takeout-sample.mbox` exists (30 `From ` lines, verified). The
script is executable (`chmod +x`, committed with mode 100755).

## 6. Release workflow (`.github/workflows/release.yml`)

Two jobs are added after `build`; `prepare`, `build` and `checksums` do not change. The header
comment gains: "The docker and docker-manifest jobs build the headless image
ghcr.io/baptgb/mbox-viewer on native amd64 and arm64 runners, smoke-test it, and on tag runs push
it as X.Y.Z, X.Y and latest (docs/superpowers/specs/2026-12-07-headless-build-and-docker-design.md)."

Action majors: `docker/setup-buildx-action@v4`, `docker/build-push-action@v7`,
`docker/login-action@v4`, `docker/metadata-action@v6` are the current majors (verified with
`gh api repos/<action>/releases/latest`: v4.4.1, v7.4.0, v4.8.0, v6.2.0; their last major bumps
only moved to Node 24 and ESM, no input changed). `actions/checkout`, `upload-artifact` and
`download-artifact` stay at `@v4` like the rest of the repository.

```yaml
  # Headless Docker image (ghcr.io/baptgb/mbox-viewer, docs/command-line/docker), one native
  # runner per architecture. Each job builds the image, runs scripts/docker-smoke.sh on it and, on
  # a tag run only, pushes it by digest; docker-manifest then joins the two digests under the tags
  # X.Y.Z, X.Y and latest. Started by hand, the images are built and tested, never pushed.
  docker:
    needs: prepare
    # Manual runs skip prepare; the build still runs (same rule as the build job).
    if: ${{ !cancelled() && (needs.prepare.result == 'success' || needs.prepare.result == 'skipped') }}
    permissions:
      contents: read
      packages: write
    strategy:
      fail-fast: false
      matrix:
        include:
          - runner: ubuntu-24.04
            platform: linux/amd64
            arch: amd64
          - runner: ubuntu-24.04-arm
            platform: linux/arm64
            arch: arm64
    runs-on: ${{ matrix.runner }}
    env:
      IMAGE: ghcr.io/baptgb/mbox-viewer
    steps:
      - uses: actions/checkout@v4

      - name: Read the version
        id: version
        run: echo "version=$(jq -r .version package.json)" >> "$GITHUB_OUTPUT"

      - uses: docker/setup-buildx-action@v4

      - name: Build the image
        uses: docker/build-push-action@v7
        with:
          context: .
          platforms: ${{ matrix.platform }}
          build-args: VERSION=${{ steps.version.outputs.version }}
          load: true
          tags: mbox-viewer:smoke
          cache-from: type=gha,scope=docker-${{ matrix.arch }}
          cache-to: type=gha,mode=max,scope=docker-${{ matrix.arch }}

      - name: Smoke test
        run: scripts/docker-smoke.sh mbox-viewer:smoke "${{ steps.version.outputs.version }}"

      - name: Log in to the GitHub Container Registry
        if: github.ref_type == 'tag'
        uses: docker/login-action@v4
        with:
          registry: ghcr.io
          username: ${{ github.actor }}
          password: ${{ secrets.GITHUB_TOKEN }}

      # Same inputs as the tested build: every layer comes from the builder cache.
      - name: Push the image by digest
        if: github.ref_type == 'tag'
        id: push
        uses: docker/build-push-action@v7
        with:
          context: .
          platforms: ${{ matrix.platform }}
          build-args: VERSION=${{ steps.version.outputs.version }}
          outputs: type=image,name=${{ env.IMAGE }},push-by-digest=true,name-canonical=true,push=true
          cache-from: type=gha,scope=docker-${{ matrix.arch }}

      - name: Export the digest
        if: github.ref_type == 'tag'
        env:
          DIGEST: ${{ steps.push.outputs.digest }}
        run: |
          mkdir -p "$RUNNER_TEMP/digests"
          touch "$RUNNER_TEMP/digests/${DIGEST#sha256:}"

      - name: Upload the digest
        if: github.ref_type == 'tag'
        uses: actions/upload-artifact@v4
        with:
          name: docker-digest-${{ matrix.arch }}
          path: ${{ runner.temp }}/digests/*
          if-no-files-found: error
          retention-days: 1

  docker-manifest:
    needs: docker
    if: github.ref_type == 'tag'
    runs-on: ubuntu-24.04
    permissions:
      contents: read
      packages: write
    env:
      IMAGE: ghcr.io/baptgb/mbox-viewer
    steps:
      - name: Download the digests
        uses: actions/download-artifact@v4
        with:
          path: ${{ runner.temp }}/digests
          pattern: docker-digest-*
          merge-multiple: true

      - uses: docker/login-action@v4
        with:
          registry: ghcr.io
          username: ${{ github.actor }}
          password: ${{ secrets.GITHUB_TOKEN }}

      - uses: docker/setup-buildx-action@v4

      # vX.Y.Z gives X.Y.Z and X.Y; latest follows every release tag.
      - name: Compute the tags
        id: meta
        uses: docker/metadata-action@v6
        with:
          images: ${{ env.IMAGE }}
          tags: |
            type=semver,pattern={{version}}
            type=semver,pattern={{major}}.{{minor}}
            type=raw,value=latest

      - name: Create the multi-architecture image
        working-directory: ${{ runner.temp }}/digests
        env:
          VERSION: ${{ steps.meta.outputs.version }}
        run: |
          docker buildx imagetools create \
            $(jq -cr '.tags | map("-t " + .) | join(" ")' <<< "$DOCKER_METADATA_OUTPUT_JSON") \
            --annotation "index:org.opencontainers.image.source=https://github.com/baptgb/mbox-viewer" \
            --annotation "index:org.opencontainers.image.description=Headless Mbox Viewer: command line and MCP server for mbox files, no window." \
            --annotation "index:org.opencontainers.image.licenses=MIT" \
            --annotation "index:org.opencontainers.image.version=$VERSION" \
            $(printf "$IMAGE@sha256:%s " *)

      - name: Check the published image
        env:
          VERSION: ${{ steps.meta.outputs.version }}
        run: |
          docker buildx imagetools inspect "$IMAGE:$VERSION"
          docker buildx imagetools inspect --raw "$IMAGE:$VERSION" \
            | jq -e '[.manifests[].platform.architecture] | (index("amd64") != null and index("arm64") != null)'
```

Notes:

- `packages: write` is granted per job; the workflow has no top-level `permissions` today and
  keeps none.
- The tag check of `prepare` (tag equals `package.json`, `check-versions.cjs`) gates the push: a
  bad tag fails `prepare`, so `docker` is skipped.
- The `checksums` job downloads every artifact on manual runs; the `docker-digest-*` artifacts
  only exist on tag runs, and their files (bare hex names) match none of its extensions, so it is
  unaffected.
- The index annotations give GHCR its description for the multi-architecture image; the
  per-architecture images carry the Dockerfile labels, and `org.opencontainers.image.source` links
  the package to the repository.
- The first push creates the package `baptgb/mbox-viewer`, which can start private. Check and fix
  after the first tag run (section 10.3).

## 7. CI job (`.github/workflows/ci.yml`)

One job is appended; `test` (macOS) and `linux` keep testing the default (gui) build unchanged.

```yaml
  # Headless build (Cargo feature "gui" off): proves on every push that the command line and the
  # MCP server compile, pass their tests and stay clippy clean without any GTK or WebKit package,
  # that the binary links none of their libraries, and that the Docker image builds and passes its
  # smoke test (scripts/docker-smoke.sh). No frontend build: the headless crate has no
  # tauri::generate_context!.
  headless:
    runs-on: ubuntu-22.04
    steps:
      - uses: actions/checkout@v4

      - uses: dtolnay/rust-toolchain@stable
        with:
          components: clippy

      - uses: swatinem/rust-cache@v2
        with:
          workspaces: "./src-tauri -> target"
          key: headless

      - name: Rust tests (headless)
        working-directory: src-tauri
        run: cargo test --no-default-features

      - name: Clippy (headless)
        working-directory: src-tauri
        run: cargo clippy --no-default-features --all-targets -- -D warnings

      # ldd also lists a needed library that is missing on the runner ("not found"), so the
      # check holds whatever the runner image has installed.
      - name: The headless binary links no GUI library
        working-directory: src-tauri
        run: |
          cargo build --no-default-features
          ldd target/debug/mbox-viewer
          if ldd target/debug/mbox-viewer | grep -E 'libgtk-3|libwebkit2gtk|libsoup|libjavascriptcore'; then
            echo "the headless binary links a GTK or WebKit library" >&2
            exit 1
          fi

      - name: Build the Docker image
        run: docker build --build-arg VERSION="$(jq -r .version package.json)" -t mbox-viewer:ci .

      - name: Smoke test the Docker image
        run: scripts/docker-smoke.sh mbox-viewer:ci "$(jq -r .version package.json)"
```

`jq` and Docker are preinstalled on the GitHub Ubuntu runners. The interface between P1 and P2 is
exactly: the image builds from the repository root with `docker build -t mbox-viewer:ci .`, and
`scripts/docker-smoke.sh <image> <version>` exits 0. P1 writes these two steps without the files
existing in its worktree; they pass once P2 is merged.

## 8. Documentation plan (P3)

Writing rules: section 5 of `2026-12-02-website-docs-design.md`, enforced by `npm run
docs:check` (no em dash, no comma fragment, no "simply", "just", stock openers, at least 8 FAQ
entries, title under 60 characters, description at most 160, working internal links). Versions
only through `{{version}}` (an image tag is written `ghcr.io/baptgb/mbox-viewer:{{version}}`); a
minor tag is described as "`X.Y`, the minor version" and never written with digits. Every changed
page gets `updated: 2026-12-07`; new pages also get `published: 2026-12-07`.
`src-tauri/tests/cli_docs.rs` only requires that the `command-line/reference` pages and the v0.10
contract section name every command flag and option; the new pages have no extra test, but must
contain no em dash (that test scans every file under `site-src/docs`).

### 8.1 New page `command-line/docker`

- Files: `site-src/docs/en/command-line/docker.md`, `site-src/docs/fr/command-line/docker.md`.
- Titles: EN "Run Mbox Viewer in Docker"; FR "Utiliser Mbox Viewer dans Docker".
- Description (EN draft, 152 characters): "Run the Mbox Viewer command line and MCP server in Docker.
  This page covers the image tags, the /state volume, indexing, search, the AI model and backups."
- `order: 6.5`; related: `command-line/overview`, `command-line/automation`,
  `command-line/index-mailboxes`, `command-line/extract-from-an-archive`, `mcp/other-clients`,
  `getting-started/where-your-data-lives`, `command-line/reference`.
- Outline (h2 are questions, like the other pages):
  1. Intro: the image runs the headless build of Mbox Viewer {{version}} (same commands, same MCP
     server, no window), for `linux/amd64` and `linux/arm64`; it suits servers, NAS boxes and
     scheduled jobs.
  2. Which image do I pull? Table of tags: `{{version}}` (one release), `X.Y` (the latest patch of
     a minor version), `latest`. `docker run --rm ghcr.io/baptgb/mbox-viewer:{{version}} --version`
     prints `mbox-viewer {{version}} (headless)`.
  3. Where does the container keep its data? `/state` volume; table of 5.3 (data folder, settings
     and token, logs and audit log, model); what is not kept (extract work folder, `--out` files).
  4. How do I index my first mailbox? `docker volume create`, the `--index` example, read-only
     `/data` mount, "always mount the mail at the same path", Takeout zips are extracted into
     `/state` (disk space), the mailbox name comes from the zip entry (`mailbox.name` of
     `--index --json`, or `--list-mailboxes`), and the source path also names the mailbox (5.4
     note).
  5. How do I search, read and export? `--search` and `--message` with the source path or the
     mailbox name (never `Takeout`), `--export --out /out` with `mkdir -p out` first and a folder
     writable by uid 1000 (5.5); `-t` shows the progress line in place.
  6. How do I extract the messages of an archive? `--extract`, `--out`, `--work-dir` on a mount for
     large archives.
  7. How do I connect an AI assistant to the container? `--set-settings --mcp on`, `--share` with
     the source path and the `/data` mount (5.4), the
     token through `--mcp-config --json | jq`, the Claude Desktop JSON and the Claude Code command
     of 5.4, why `-i` and no `-t`, why `--init`, `export_dir` on a mounted folder.
  8. How do I install the AI search model? `--install-model` once, stored in the volume, proxy
     variables.
  9. How do I back up and restore the data? The two `tar` commands of 5.4, run while no exclusive
     command runs.
  10. Which user does the container run as? uid 1000, named volume versus bind mount, output
     folders that must exist and be writable by uid 1000, `--user "$(id -u):$(id -g)"` together
     with a `/state` bind mount owned by that user (5.5).
  11. What are the limits? No window (`mbox-viewer` alone exits with code 2); one library per
     volume; never share the desktop app's data folder; same mount paths; `--mcp-config` prints
     container paths; `TZ` for local times; `--init` for Ctrl-C and `docker stop`.
- FAQ (EN, at least 8): Is the image the same program as the desktop app? Which architectures are
  there? Why does `docker run` without a command print the help? Can the container and the desktop
  app share one library? Where is the MCP token? Why add `--init`? How do I update to a new
  version (pull, the volume stays; the index format is upgraded like in the app)? Can I build the
  image myself (`docker build -t mbox-viewer .` from a clone)? Does the container need network
  access (only for `--install-model`)?

### 8.2 New page `command-line/automation`

- Files: `site-src/docs/en/command-line/automation.md`, `site-src/docs/fr/command-line/automation.md`.
- Titles: EN "Automate Mbox Viewer with scheduled jobs"; FR "Automatiser Mbox Viewer avec des
  tâches planifiées".
- Description (EN draft, 148 characters): "Run Mbox Viewer on a schedule with cron, systemd,
  launchd or GitHub Actions, with examples for archive checks, GDPR extracts and jq pipelines."
- `order: 6.7`; related: `command-line/overview`, `command-line/docker`,
  `command-line/index-mailboxes`, `command-line/extract-from-an-archive`,
  `command-line/search-and-read`, `command-line/reference`.
- Outline:
  1. Intro: every command prints JSON with `--json`, writes progress to stderr, and returns an exit
     code a scheduler can test.
  2. What should a scheduled command look like? `--json --progress none`, stdout to a file, test
     `$?`; `--wait <duration>` for exclusive commands while the app may be open; the exit code
     table in short (0, 1 to 4, 5, 6, 129/130/143) with a link to the overview.
  3. How do I run it with cron? A crontab line `--update --wait 6h --json --progress none`, native
     and Docker variants, `PATH` and the full executable path.
  4. How do I use a systemd timer? A `mbox-viewer-update.service` (`Type=oneshot`) and
     `mbox-viewer-update.timer` (`OnCalendar=daily`, `Persistent=true`), user units, `journalctl
     --user -u mbox-viewer-update`.
  5. How do I schedule it on macOS? A launchd agent plist in `~/Library/LaunchAgents` with the app
     executable `/Applications/Mbox Viewer.app/Contents/MacOS/mbox-viewer`,
     `StartCalendarInterval`, `launchctl bootstrap gui/$(id -u)`.
  6. How do I check an exported archive in GitHub Actions? A job that runs the image on an mbox
     artifact: `--index ... --json` then `jq -e` on `results[0].action`,
     `results[0].mailbox.status == "ready"` and the error count, and `--count` against an expected
     number. The runner user is uid 1001, so every `docker run` of the job passes `--user "$(id
     -u):$(id -g)"` and bind-mounts `/state` to a folder the job creates (for example
     `"$RUNNER_TEMP/state:/state"`) and any output folder from the workspace, both created with
     `mkdir -p` before the first run (a named volume would be owned by uid 1000, 5.5).
  7. How do I extract the mail of one person? A GDPR access request:
     `--extract <archive> --query 'from:alice@example.com OR to:alice@example.com OR
     cc:alice@example.com' --out requests/alice --format eml_zip` (`--format` takes `mbox`, the
     default, or `eml_zip`), or `--export` on an indexed mailbox; a loop over a list of
     addresses. The Docker variant creates `requests/` first and follows the output folder rule
     of 5.5.
  8. How do I count messages past a retention period? `--count <mailbox> 'before:2019-01-01'`
     (an example date, not a version) and `--stats --group-by month`; Mbox Viewer never deletes
     mail from a source file, so the count is a report for the person who deletes.
  9. How do I process the results with jq? Three pipelines on documented JSON: ids of
     `--search --json` into `--add-tag --ids -`, senders of `--stats --group-by sender --json`
     into CSV, ready mailboxes of `--list-mailboxes --json`.
  10. What are the limits? `--update` reads a changed source file again from the start and rebuilds
     its index (no incremental append); exclusive commands need the app closed (exit 5, or
     `--wait`); a scheduled job on Windows must use `start "" /wait` or PowerShell
     `Start-Process -Wait` (windowed executable); no notification of its own (use the
     scheduler's mail or the exit code).
- FAQ (EN, at least 8): Can a job run while the app is open? What happens if the job runs while
  the app indexes? How do I know a job failed? Does `--update` reindex everything every night?
  Can I keep two libraries apart in jobs (Docker volumes; on Linux `XDG_DATA_HOME` per job)? Does
  a scheduled extraction leave anything behind? How do I keep the logs of a job? Can I run jobs in
  parallel (read commands yes, exclusive commands wait or exit 5)?

### 8.3 Existing pages

| Page (EN and FR) | Change |
|---|---|
| `command-line/overview` | Executable table: one row "Docker image, headless build" with `docker run --rm -v mbox-viewer-state:/state ghcr.io/baptgb/mbox-viewer:{{version}}` and a link to the docker page. A short section "Is there a build without a window?": the same executable built without the desktop app (`--no-default-features`), the official image, `--version` ends with `(headless)`, a start without a command exits with code 2. The bullet "A first argument that does not start with `--` opens the app as usual" gains "In the headless build, it exits with code 2 instead." Related list gains `command-line/docker` and `command-line/automation`. |
| `command-line/reference` | Info table, row `--version`: "(text only: `mbox-viewer {{version}}`, followed by ` (headless)` in the build without a window)". After the Info table, one paragraph on the headless build and a link to the docker page. Every existing flag mention stays (the `cli_docs` test). |
| `getting-started/install-linux` | New section before "What do I do next?": "Can I run it on a server or in a container?" (two or three sentences: the headless build runs on servers without a desktop, the official image `ghcr.io/baptgb/mbox-viewer`, link to `/docs/command-line/docker`). |
| `getting-started/where-your-data-lives` | One row or paragraph: in the Docker image, everything is under `/state/com.mboxviewer.viewer`. |
| `about/command-line` | One sentence and two links (docker, automation). |
| `about/build-from-source` | Section "How do I build the version without a window?": `cd src-tauri && cargo build --release --no-default-features`, no GTK or WebKit package needed, no frontend build, and `docker build -t mbox-viewer .` from the repository root. "How are the official releases built?" gains the Docker image. |
| `about/changelog` | The version table lacks 0.10.0 (stale since yesterday): add the 0.10.0 row (complete command line) and the 0.11.0 row (headless build, Docker image, two pages). |
| `about/limits` | One sentence: the Docker image has no window; the window needs the desktop app. |
| `sections.json`, key `command-line` | Description EN: "These pages explain how to search, read, index and annotate your mailboxes from a terminal or a script. They also cover private extraction, the settings, the AI model, the Docker image, scheduled jobs and the reference of every command." FR equivalent in natural French. Check the length and the rules with `docs:check`. |

Then `npm run docs:build` regenerates `site/docs/**`, `site/fr/docs/**`, `site/sitemap.xml`,
`site/robots.txt`, `site/llms.txt`, `site/llms-full.txt` and the version spots of the home pages.
Commit sources and generated files together.

### 8.4 Home pages (`site/index.html`, `site/fr/index.html`)

Minimal: the FAQ "Is there a command line?" (both the JSON-LD `acceptedAnswer.text` and the HTML
`<details>`), appended sentence:

- EN: "A build without a window also runs on servers, and an official Docker image is published as
  ghcr.io/baptgb/mbox-viewer." (HTML: link "Docker image" to `docs/command-line/docker.html`.)
- FR: "Une version sans fenêtre tourne aussi sur les serveurs, et une image Docker officielle est
  publiée sous ghcr.io/baptgb/mbox-viewer." (HTML: lien vers `docs/command-line/docker.html`.)

### 8.5 README.md

- `## Install`: new `### Docker (servers, no window)` after `### Linux`: "The headless build (the
  command line and the MCP server, no window) is published as a multi-architecture image for
  `linux/amd64` and `linux/arm64`:" then the `docker pull ghcr.io/baptgb/mbox-viewer:0.11.0` and
  the `--index` example of 5.4, and a link to the docker page. The README writes `0.11.0` (it is
  checked by `check-versions.cjs`, not templated).
- `## Command line`: one paragraph: "The same executable can be built without the window:
  `cargo build --release --no-default-features` in `src-tauri/`. That build prints
  `mbox-viewer 0.11.0 (headless)` for `--version`, exits with code 2 when started without a
  command, and runs everything else the same way. It is what the Docker image ships."
- `## Data locations`: one row "Docker image: `/state/com.mboxviewer.viewer` (volume `/state`)".
- `## Build from source` / `### GitHub Actions`: the CI headless job and the release Docker jobs.

### 8.6 `docs/contracts.md`

New section after "Command line, complete (v0.10)" (a `## ` heading, so the `cli_docs` test still
cuts the v0.10 section at it): `## Headless build and Docker image (v0.11)`, with:

1. `### Build`: feature `gui` (default), what it enables (the list of 3.2), the `rlib`-only
   `crate-type`, `build.rs`, what the
   headless build compiles out (table of 3.4), `MessageDetail` and `InlineImage` now in
   `state.rs` (re-exported by `commands`), the Tauri assembly in `src-tauri/src/gui.rs`.
2. `### Runtime without a window`: `cli::HEADLESS`, `HEADLESS_SUFFIX`, `version_text`,
   `NO_WINDOW`, `no_window`; the table of section 4 (texts and exit codes).
3. `### Docker image`: name, platforms, tags, entrypoint and default command, user, environment,
   volume, workdir, labels, the folder table of 5.3, and the paths that are not under `/state`.
4. `### CI and release checks`: the headless job (tests, clippy, ldd, image build, smoke), the
   `docker` and `docker-manifest` jobs, `scripts/docker-smoke.sh` and what it asserts.

Edits elsewhere in the contract:

- File table (line 14): Commands row becomes "`src-tauri/src/commands/mod.rs` | Tauri commands
  (desktop build only); `MessageDetail` is defined in `state.rs`"; add a row "App (desktop
  build) | `src-tauri/src/gui.rs` | `run`, setup, menu, window, system events".
- Line 166 (`lib.rs::create_main_window`), line 612 (`started by lib.rs`), line 1395 (`lib.rs`
  `MAIL_FILE_EXTENSIONS`), line 1656 (`a unit test of spec.rs checks GUI_COVERAGE against
  generate_handler! in lib.rs`): `lib.rs` becomes `gui.rs`.
- v0.10 command table, row `--version`: "(text only: `mbox-viewer <version>`; the headless build
  adds ` (headless)`)".
- "Exit codes and texts", row 2: append "a start without a command in the headless build".

### 8.7 CHANGELOG.md

```markdown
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
```

The CHANGELOG may name `0.11` and `0.11.0` literally: `check-versions.cjs` checks it only for the
`## 0.11.0` heading, and the changelog pages are exempt from the stale-version rule.

## 9. Versions (P3)

The release checklist of `CLAUDE.md`, applied to 0.11.0:

| File | Change |
|---|---|
| `package.json`, `package-lock.json` | `npm version 0.11.0 --no-git-tag-version` |
| `src-tauri/Cargo.toml` | the `version = "0.10.0"` line only (P1 owns the rest of the file) |
| `src-tauri/Cargo.lock` | the `version` of the `mbox-viewer` package, through `cargo check` in `src-tauri/` (no other line may change; never `cargo update`) |
| `src-tauri/tauri.conf.json` | `"version": "0.11.0"` |
| `CHANGELOG.md` | the section of 8.7 |
| home pages, docs | `npm run docs:build` writes the version spots; then `npm run check:versions` |

`scripts/check-versions.cjs` needs no change for the Dockerfile (it names no version) or the
workflows (they read `package.json` and the tag). One addition is recommended (P3): a fifth
pattern `{ kind: "image tag", re: "ghcr\\.io/baptgb/mbox-viewer:(SEMVER)" }` so that a stale
`ghcr.io/baptgb/mbox-viewer:0.10.0` in the README or a docs page fails the check like a stale
download link, with two self-test lines (one stale tag detected, the current one accepted). The
tags `X.Y` and `latest` are not three-part versions and are not matched.

## 10. Verification plan

### 10.1 Local, per package

- P1 (macOS works for all but `ldd`):
  `cd src-tauri && cargo test && cargo clippy --all-targets -- -D warnings`;
  `cargo test --no-default-features && cargo clippy --no-default-features --all-targets -- -D warnings`;
  `cargo build --release --no-default-features` then `./target/release/mbox-viewer --version`
  (`... (headless)`), `./target/release/mbox-viewer; echo $?` (2, the text of section 4),
  `otool -L target/release/mbox-viewer` (no `WebKit.framework`, unlike the default build);
  `npm run tauri dev` starts the window as before; `git diff --exit-code src-tauri/Cargo.lock`.
- P2: `docker build -t mbox-viewer:local .` (BuildKit, arm64 natively on the Mac) and
  `scripts/docker-smoke.sh mbox-viewer:local <version>` (on P2's branch the binary still prints the
  0.10.0 version and has no `(headless)` suffix until P1 lands, so P2 validates its script against
  a P1 build or against the merged tree; `bash -n scripts/docker-smoke.sh` and `actionlint` on
  `release.yml` if available).
- P3: `npm run docs:check`, `npm run docs:build`, `npm run check:versions`,
  `node scripts/check-versions.cjs --self-test`, `cd src-tauri && cargo test --test cli_docs`,
  and a reread of each new page in both languages.

### 10.2 The lead, after merging P1, P2 and P3

1. `cd src-tauri && cargo test && cargo clippy --all-targets -- -D warnings`.
2. `cargo test --no-default-features && cargo clippy --no-default-features --all-targets -- -D warnings`.
3. `npx tsc --noEmit && npx vitest run && npm run e2e` (unchanged frontend, sanity).
4. `npm run check:versions && npm run docs:check`.
5. `docker build -t mbox-viewer:local . && scripts/docker-smoke.sh mbox-viewer:local 0.11.0`.
6. Optional: `docker buildx build --platform linux/amd64 -t mbox-viewer:amd64 --load .` (emulated,
   slow) and the smoke test with `--platform linux/amd64`.
7. `npm run tauri build -- --target universal-apple-darwin` (or `scripts/package.sh mac`) still
   produces the app, and `git status` shows no rewrite of `src-tauri/Cargo.toml` by the Tauri CLI.
8. Push the branch and open a pull request (`ci.yml` runs on pushes to `main` and on pull
   requests only, so a plain branch push starts nothing): the CI jobs `test`, `linux` and
   `headless` pass. Start `release.yml` by hand
   from that branch: the `docker` matrix builds and smoke-tests both architectures and pushes
   nothing; `docker-manifest` is skipped.
9. Commit, tag `v0.11.0`, push. Watch `prepare`, `build`, `docker`, `docker-manifest`,
   `checksums`.

### 10.3 After the first tag run (GHCR visibility)

```sh
# Needs the read:packages scope once: gh auth refresh -h github.com -s read:packages
gh api /users/baptgb/packages/container/mbox-viewer --jq '.visibility'      # "public" expected
gh api /users/baptgb/packages/container/mbox-viewer/versions --jq '.[0].metadata.container.tags'

# Anonymous pull, without any login:
docker logout ghcr.io
docker pull ghcr.io/baptgb/mbox-viewer:0.11.0
docker run --rm ghcr.io/baptgb/mbox-viewer:0.11.0 --version          # mbox-viewer 0.11.0 (headless)
docker buildx imagetools inspect ghcr.io/baptgb/mbox-viewer:0.11.0   # linux/amd64 and linux/arm64

# Or with curl only (anonymous token, then the index manifest: HTTP 200 expected):
T="$(curl -s 'https://ghcr.io/token?scope=repository:baptgb/mbox-viewer:pull' | jq -r .token)"
curl -s -o /dev/null -w '%{http_code}\n' -H "Authorization: Bearer $T" \
  -H 'Accept: application/vnd.oci.image.index.v1+json' \
  https://ghcr.io/v2/baptgb/mbox-viewer/manifests/0.11.0
```

If the package is private: GitHub, profile > Packages > `mbox-viewer` > Package settings >
"Change visibility" > Public (URL
`https://github.com/users/baptgb/packages/container/mbox-viewer/settings`), then repeat the
anonymous pull. Check on the same page that the repository `baptgb/mbox-viewer` is linked (it
comes from the `org.opencontainers.image.source` label) and has write access through Actions.

## 11. Risks and open points

### 11.1 Risks

1. Build time: the release profile (`lto = true`, `codegen-units = 1`) makes a cold Docker build
   long (estimate 10 to 20 minutes per architecture, not timed; it assumes the `rlib`-only
   `crate-type` of 3.2, since each kept `staticlib` or `cdylib` type would add one more fat-LTO
   link). The release job caches layers in
   `type=gha`; the CI job uses plain `docker build` without a cache, which adds that time to every
   push in a parallel job. Mitigation if it hurts: switch the CI step to
   `docker/build-push-action` with `load: true` and `cache-from/to: type=gha,scope=ci`, keeping the
   tag `mbox-viewer:ci`.
2. `ubuntu-24.04-arm` runners are free for public repositories only. If the repository were
   private, the arm64 leg would need QEMU (`docker/setup-qemu-action@v4`) on `ubuntu-24.04`.
3. `latest` moves on every `v*` tag, so a later patch of an older line would take it back. The
   project releases linearly today; revisit if maintenance branches appear.
4. The Tauri CLI may rewrite the `tauri` dependency line of `Cargo.toml` (feature sync); it keeps
   unknown keys such as `optional`, but step 10.2.7 checks it.
5. PID 1 signal behaviour (5.5): without `--init`, `docker stop` on a read command or the MCP
   server waits for the kill timeout. Documented; no data risk (read commands write nothing,
   annotation writes are atomic).
6. File locks on network or shared file systems (NFS, SMB, Docker Desktop bind mounts across the
   VM): `flock` semantics vary. Documented as "one library per local volume, never shared with the
   desktop app".
7. Disk use in `/state`: Takeout zips and gzip files are extracted into `imports/` in the data
   folder, so the volume needs room for the uncompressed mail plus the indexes.
8. Moving 1000 lines from `lib.rs` to `gui.rs` makes the P1 diff large; it is a pure move plus path
   fixes, reviewed with `git diff -M --color-moved`.

### 11.2 Open points for the lead

1. `tini` in the image (`apt-get install tini`, `ENTRYPOINT ["tini", "--", "mbox-viewer"]`) would
   make `--init` unnecessary. Rejected here because the lead fixed the runtime packages.
2. A headless Linux tarball (`mbox-viewer_<version>_linux-x64-headless.tar.gz`) attached to the
   release for servers without Docker: not in scope; the checksums job would need to learn its
   extension.
3. Pinning `rust:1.100-bookworm` and `debian:bookworm-slim` by digest (with Dependabot for
   `docker`) for reproducible builds; Debian 13 (trixie) variants also exist for both images.
4. `--mcp-config` in a container prints snippets for `/usr/local/bin/mbox-viewer`. A later version
   could detect the container (for example `/.dockerenv`) and print the `docker run -i` form.
5. The `CLAUDE.md` command table could gain two rows (headless tests, Docker image build); it is a
   project instruction file, so the lead edits it, not an implementer.
6. `--help` says "Needs the app to be closed" in the headless build too. It stays true (another
   exclusive command holds the same lock) and keeps the help identical, as decided.

## 12. Package split (three parallel implementers, separate worktrees)

All three branch from `main` at `d9c9049`. Merge order: P1, then P2, then P3 (any order merges
cleanly because the files are disjoint; this order lets the lead run the final checks once).

### P1, headless (Rust, Cargo, build script, CI)

Owns:

- `src-tauri/Cargo.toml`, except the `version` line of `[package]`.
- `src-tauri/build.rs`.
- `src-tauri/src/lib.rs`, `src-tauri/src/gui.rs` (new), `src-tauri/src/main.rs`,
  `src-tauri/src/locale.rs`, `src-tauri/src/commands/mod.rs`, `src-tauri/src/state.rs`,
  `src-tauri/src/cli/mod.rs`, `src-tauri/src/cli/spec.rs` (test path, doc comment, messages).
- `src-tauri/tests/cli.rs` (version expectation, new headless test).
- `.github/workflows/ci.yml` (the `headless` job of section 7, including the two Docker steps that
  follow P2's interface).

Must not touch: `CHANGELOG.md`, `docs/contracts.md`, `docs/messages.md`, any docs or site file,
`package.json`, `package-lock.json`, `src-tauri/tauri.conf.json`, `src-tauri/Cargo.lock` (no
`cargo update`; a build must leave it unchanged), `release.yml`, `Dockerfile`, `.dockerignore`,
`scripts/`. `busy.rs` and `links.rs` need no edit (gated from `lib.rs`).

Deliverables: sections 3 and 4 and the CI job of section 7; the tests of 3.7 written first; the
commands of 10.1 (P1) passing. Report: the gated symbols as implemented, any deviation from this
spec (for P3's contract text), no new dependency (only `optional = true` on existing ones).

### P2, Docker (image, release workflow, smoke script)

Owns:

- `Dockerfile` (new, section 5.1), `.dockerignore` (new, 5.2).
- `scripts/docker-smoke.sh` (new, 5.6, mode 100755).
- `.github/workflows/release.yml` (header comment and the `docker` and `docker-manifest` jobs of
  section 6; the other jobs unchanged).

Must not touch: `.github/workflows/ci.yml` (P1), any Rust file, `Cargo.toml`, `Cargo.lock`, docs,
site, `CHANGELOG.md`, `docs/contracts.md`, version files, `scripts/check-versions.cjs` (P3).

Interface promised to P1 and P3: the image builds from the repository root with
`docker build [--build-arg VERSION=<v>] -t <tag> .`; `scripts/docker-smoke.sh <image> <version>`
exits 0 on a good image and 1 with a `docker-smoke:` line otherwise; the paths, user, entrypoint
and tags are those of sections 5 and 6 (P3 documents them).

### P3, docs and versions

Owns:

- `site-src/docs/en/command-line/{docker,automation}.md` and the French pages (new), every
  existing page of 8.3 in both languages, `site-src/docs/sections.json`.
- Generated output of `npm run docs:build`: `site/docs/**`, `site/fr/docs/**`, `site/sitemap.xml`,
  `site/robots.txt`, `site/llms.txt`, `site/llms-full.txt`.
- `site/index.html`, `site/fr/index.html` (8.4; the build also writes their version spots).
- `README.md` (8.5), `docs/contracts.md` (8.6), `CHANGELOG.md` (8.7).
- Version files (section 9): `package.json`, `package-lock.json`, the `version` line of
  `src-tauri/Cargo.toml`, the `mbox-viewer` version in `src-tauri/Cargo.lock`,
  `src-tauri/tauri.conf.json`.
- `scripts/check-versions.cjs` (the optional image tag pattern of section 9).

Must not touch: Rust sources, `build.rs`, the rest of `Cargo.toml`, workflows, `Dockerfile`,
`.dockerignore`, `scripts/docker-smoke.sh`, `docs/messages.md`.

P3 writes from this spec, not from P1's code: the symbol names (`gui.rs`, `cli::HEADLESS`,
`HEADLESS_SUFFIX`, `version_text`, `NO_WINDOW`, `no_window`), the texts of section 4 and the image
facts of section 5 are fixed here. If P1 reports a deviation, the lead patches the contract text at
merge time.

### Shared files and owners

| File | Owner | Others |
|---|---|---|
| `src-tauri/Cargo.toml` | P1 (features, optional dependencies) | P3: the `[package] version` line only |
| `src-tauri/Cargo.lock` | P3 (the `mbox-viewer` version line) | P1 must leave it unchanged |
| `.github/workflows/ci.yml` | P1 | P2 provides `scripts/docker-smoke.sh` and the build interface |
| `.github/workflows/release.yml` | P2 | none |
| `scripts/docker-smoke.sh` | P2 | called by P1's CI job |
| `scripts/check-versions.cjs` | P3 | none |
| `docs/contracts.md`, `CHANGELOG.md` | P3 | P1 and P2 report deviations to the lead |
| `CLAUDE.md` | the lead (open point 11.2.5) | none |
