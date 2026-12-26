//! Library of Ibidem: the engine (mbox, index, state, annotations, model), the command line
//! (`cli`) and the MCP server (`mcp`). With the default Cargo feature `gui`, also the Tauri app
//! (`gui`, `commands`, `links`, `busy`); without it (`--no-default-features`) the same executable
//! has no window (spec `docs/superpowers/specs/2026-12-07-headless-build-and-docker-design.md`).

pub mod annotations;
#[cfg(feature = "gui")]
pub mod busy;
#[cfg(feature = "gui")]
pub mod chat;
pub mod cli;
#[cfg(feature = "gui")]
pub mod commands;
#[cfg(feature = "gui")]
pub mod dictation;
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
mod net;
#[cfg(feature = "gui")]
pub mod notebook;
pub mod query;
pub mod settings;
pub mod state;
#[cfg(feature = "gui")]
pub mod update;

/// Starts the desktop app (Tauri). `main` calls it when `argv[1]` is not a command flag.
#[cfg(feature = "gui")]
pub use gui::run;

/// Headless build: there is no window to start, so a start without a command (or with only file
/// paths) is a usage error: the text of [`cli::NO_WINDOW`] on stderr, exit code 2.
#[cfg(not(feature = "gui"))]
pub fn run() {
    std::process::exit(cli::no_window())
}
