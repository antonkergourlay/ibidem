//! Command line of Mbox Viewer (spec `docs/superpowers/specs/2026-12-06-cli-complete-design.md`;
//! contract `docs/contracts.md`, "Command line (v0.5.1)", "Surfaces (v0.6)" and "Command line,
//! complete (v0.10)"). `main` dispatches here before anything of Tauri, like `--mcp`. The command
//! table of [`spec`] drives the parser ([`args`]) and the help.
//!
//! Every command belongs to one class ([`spec::Class`]), which decides what it may touch and what
//! happens while the app runs:
//! - info (`--help`, `--version`, `--paths`) and read commands (`--search`, `--export`, ...) read
//!   the data folder through the read-only catalog of the MCP server ([`crate::mcp::catalog`]),
//!   never take, probe or create the instance lock and never write app data; the results are the
//!   JSON of the MCP tools ([`crate::mcp::tools`], [`crate::mcp::insight`],
//!   [`crate::mcp::export_tool`]). `--export` writes one file into `--out` (outside the data
//!   directory), never replacing a file without `--overwrite`.
//! - annotation commands (`--add-tag`, ...) write only `annotations/<id>.json`, through the
//!   transaction protocol of the annotations store, without the instance lock.
//! - exclusive commands (`--index`, `--set-settings`, ...) take the instance lock for the whole
//!   process and refuse with [`EXIT_BUSY`] while the app or another such command holds it.
//! - the private command `--extract` works in its own locked work folder.
//!
//! There is no token (the local user runs it) and no audit line. A command returns a [`Reply`]:
//! notes for stderr, then JSON (`--json`), text or bytes for stdout, and its exit code.
//!
//! Exit codes: [`EXIT_OK`], [`EXIT_NOT_FOUND`] (not found, not ready, unreadable, refused),
//! [`EXIT_USAGE`], [`EXIT_DATA_DIR`], [`EXIT_OUTPUT`], [`EXIT_BUSY`], [`EXIT_JOB_FAILED`].

mod admin;
mod annotate;
pub mod args;
mod extract;
mod mailboxes;
pub mod progress;
mod read;
pub mod render;
pub mod session;
pub mod signals;
pub mod spec;

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use unicode_normalization::UnicodeNormalization;

pub use args::{
    AdminCmd, AnnotateCmd, BulkSelection, Command, ExtractCmd, Invocation, MailboxesCmd, OutTarget,
    ProcessArgs, Progress, ReadCmd, SettingsChange, UsageError, parse_args, process_args,
};
pub use progress::Reporter;
pub use session::{Session, Waited};
pub use signals::Signal;

use crate::error::AppError;
use crate::export::ExportFormat;
use crate::mcp::catalog::{ReadyMailbox, Registry, RegistryError, name_of, status_of};
use crate::mcp::export_tool::{self, ExportProblem, Selection};
use crate::mcp::insight;
use crate::mcp::paths::Dirs;
use crate::mcp::policy::{Code, ToolError};
use crate::mcp::sanitize::Hygiene;
use crate::mcp::tools::{self, Ctx, THREAD_MAX_LIMIT};
use crate::messages::ErrorCode;
use crate::state::MailboxMeta;
use crate::state::instance::LockOwner;

pub const EXIT_OK: i32 = 0;
/// A mailbox or a message was not found, or the mailbox is not ready or cannot be read.
pub const EXIT_NOT_FOUND: i32 = 1;
/// Bad arguments, or a mailbox name prefix that matches several mailboxes.
pub const EXIT_USAGE: i32 = 2;
/// The data directory or its registry (`mailboxes.json`) cannot be located or read.
pub const EXIT_DATA_DIR: i32 = 3;
/// The output cannot be written (disk full, for example), apart from a reader that went away.
pub const EXIT_OUTPUT: i32 = 4;
/// The app or another command holds the data folder (exclusive commands). Nothing was changed.
pub const EXIT_BUSY: i32 = 5;
/// A job ran and failed for at least one target; the JSON result is still printed on stdout.
pub const EXIT_JOB_FAILED: i32 = 6;
/// Most bytes `--ids -` reads from standard input.
pub(crate) const MAX_STDIN_BYTES: u64 = 16 * 1024 * 1024;

/// Standard output of a [`Reply`] in text mode.
#[derive(Debug, Clone, PartialEq)]
pub enum Stdout {
    Text(String),
    /// Exact bytes (`--raw`, `--save-attachment --out -`).
    Bytes(Vec<u8>),
}

/// Result of a command: `notes` go to stderr (`mbox-viewer: <line>`) in both modes, then `json`
/// (with `--json`, pretty, with a trailing newline) or `text` to stdout, and `exit` is the exit
/// code ([`EXIT_OK`], or [`EXIT_JOB_FAILED`] with the result still printed).
#[derive(Debug, Clone, PartialEq)]
pub struct Reply {
    pub json: Value,
    pub text: Stdout,
    pub notes: Vec<String>,
    pub exit: i32,
}

impl Reply {
    /// Exit 0, no notes.
    pub fn text(json: Value, text: String) -> Reply {
        Reply {
            json,
            text: Stdout::Text(text),
            notes: Vec::new(),
            exit: EXIT_OK,
        }
    }

    /// Exit 0, no notes; `bytes` are written as they are in text mode.
    pub fn bytes(json: Value, bytes: Vec<u8>) -> Reply {
        Reply {
            json,
            text: Stdout::Bytes(bytes),
            notes: Vec::new(),
            exit: EXIT_OK,
        }
    }

    /// Adds a line for stderr, written in both modes.
    pub fn note(mut self, line: impl Into<String>) -> Reply {
        self.notes.push(line.into());
        self
    }

    /// Exit [`EXIT_JOB_FAILED`]: a job failed, the result is still printed.
    pub fn failed(mut self) -> Reply {
        self.exit = EXIT_JOB_FAILED;
        self
    }
}

/// Program name in the messages.
pub(crate) const PROGRAM: &str = "mbox-viewer";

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

/// Error of a command, written to stderr as `mbox-viewer: <text>`. Two errors are equal when
/// they are the same variant with the same text and exit code.
#[derive(Debug)]
pub enum CliError {
    Usage(String),
    /// Several mailboxes match a name prefix: `(id, name, kind, path)` of each.
    Ambiguous {
        prefix: String,
        candidates: Vec<(String, String, String, String)>,
    },
    MailboxNotFound(String),
    MailboxNotReady {
        name: String,
        status: String,
    },
    MessageNotFound(u64),
    /// The index of a ready mailbox cannot be read (being swapped, corrupt).
    Unreadable(String),
    /// The registry says a mailbox is ready, but the file its messages are read from cannot be
    /// opened (`error`: the system error).
    SourceUnreadable {
        name: String,
        path: String,
        error: String,
    },
    /// The annotations file (tags and folders) of a mailbox cannot be read.
    AnnotationsUnreadable(String),
    /// The message has no attachment with this index.
    AttachmentNotFound(usize),
    /// The command cannot be served for this data (nothing to export, message too large).
    Refused(String),
    /// The export file cannot be written (it exists, or a write failed).
    Output(String),
    DataDir(String),
    /// Meaning search without a usable model (local model).
    Model(ErrorCode),
    /// An error of the engine: `<code>: <message>` with the text of `docs/messages.md` for a
    /// coded error (exit 2 for the validation codes, 1 otherwise).
    App(AppError),
    /// A destructive command without `--yes`: what would be lost and how to confirm (exit 2).
    NeedsYes(String),
    /// The app or another command holds the data folder of an exclusive `command` (exit 5):
    /// the holder's note when one could be read, a hint for `--index`, and the `--wait`
    /// duration that expired.
    Busy {
        command: &'static str,
        data_dir: PathBuf,
        /// Boxed: keeps `CliError` small (clippy `result_large_err`).
        owner: Option<Box<LockOwner>>,
        hint: Option<String>,
        waited: Option<std::time::Duration>,
    },
    /// A signal stopped the session (exit 128 + the signal number): `interrupted: <detail>`.
    Interrupted {
        signal: Signal,
        detail: String,
    },
}

impl PartialEq for CliError {
    fn eq(&self, other: &Self) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
            && self.exit_code() == other.exit_code()
            && self.text() == other.text()
    }
}

impl Eq for CliError {}

impl From<AppError> for CliError {
    fn from(error: AppError) -> Self {
        CliError::App(error)
    }
}

/// Codes of `docs/messages.md` that reject an argument (exit 2 rather than 1).
fn is_validation_code(code: ErrorCode) -> bool {
    matches!(
        code,
        ErrorCode::NameEmpty
            | ErrorCode::NameTooLong
            | ErrorCode::NameControlChars
            | ErrorCode::NameQuotes
            | ErrorCode::NameReserved
            | ErrorCode::InvalidColor
            | ErrorCode::DynamicFolderQueryEmpty
            | ErrorCode::DynamicFolderQueryTooLong
            | ErrorCode::DynamicFolderSelfReference
            | ErrorCode::DynamicFolderCycle
            | ErrorCode::InvalidExportDir
    )
}

impl CliError {
    pub fn exit_code(&self) -> i32 {
        match self {
            CliError::Usage(_) | CliError::Ambiguous { .. } | CliError::NeedsYes(_) => EXIT_USAGE,
            CliError::App(error) => match error.code() {
                Some(code) if is_validation_code(code) => EXIT_USAGE,
                _ => EXIT_NOT_FOUND,
            },
            CliError::MailboxNotFound(_)
            | CliError::MailboxNotReady { .. }
            | CliError::MessageNotFound(_)
            | CliError::Unreadable(_)
            | CliError::SourceUnreadable { .. }
            | CliError::AnnotationsUnreadable(_)
            | CliError::AttachmentNotFound(_)
            | CliError::Model(_)
            | CliError::Refused(_) => EXIT_NOT_FOUND,
            CliError::Output(_) => EXIT_OUTPUT,
            CliError::DataDir(_) => EXIT_DATA_DIR,
            CliError::Busy { .. } => EXIT_BUSY,
            CliError::Interrupted { signal, .. } => signal.exit_code(),
        }
    }

    /// Text after `mbox-viewer: ` (coded errors of `docs/messages.md` as `<code>: <message>`).
    pub fn text(&self) -> String {
        match self {
            CliError::Usage(message) => {
                format!("{message}\nRun \"{PROGRAM} --help\" for the usage.")
            }
            CliError::Ambiguous { prefix, candidates } => {
                let mut text = format!("\"{prefix}\" matches several mailboxes:\n");
                for (id, name, kind, path) in candidates {
                    text.push_str(&format!("  {id}  {name}  ({kind}, {path})\n"));
                }
                text.push_str("Pass the id of one of them or a longer start of its name.");
                text
            }
            CliError::MailboxNotFound(arg) => format!(
                "{}\nRun \"{PROGRAM} --list-mailboxes\" for the ids and names.",
                AppError::MailboxNotFound(arg.clone())
            ),
            CliError::MailboxNotReady { name, status } => {
                let params =
                    crate::messages::params([("name", name.clone()), ("status", status.clone())]);
                format!(
                    "{}: {}\nOpen Mbox Viewer so that it can index the mailbox again.",
                    ErrorCode::MailboxNotReady.as_str(),
                    ErrorCode::MailboxNotReady.render(&params)
                )
            }
            CliError::Model(code) => format!(
                "{}: {}",
                code.as_str(),
                code.render(&crate::messages::Params::new())
            ),
            CliError::MessageNotFound(id) => format!(
                "{}\nRun \"{PROGRAM} --search\" for the message ids of the mailbox.",
                AppError::MessageNotFound(*id)
            ),
            CliError::Unreadable(name) => format!(
                "the index of mailbox \"{name}\" cannot be read right now. Retry in a moment, or \
                 open Mbox Viewer so that it can index the mailbox again."
            ),
            CliError::SourceUnreadable { name, path, error } => format!(
                "mailbox \"{name}\" is ready, but its mail file {path} cannot be read: {error}. \
                 Check that the file can be read, then retry."
            ),
            CliError::AnnotationsUnreadable(name) => format!(
                "the tags and folders of mailbox \"{name}\" cannot be read. Open the mailbox in \
                 Mbox Viewer to repair them."
            ),
            CliError::AttachmentNotFound(index) => format!(
                "{}\nRun \"{PROGRAM} --message\" for the attachments of the message and their \
                 indexes.",
                AppError::AttachmentNotFound(*index)
            ),
            CliError::Refused(message)
            | CliError::Output(message)
            | CliError::DataDir(message)
            | CliError::NeedsYes(message) => message.clone(),
            CliError::App(error) => match error.code() {
                Some(code) => format!("{}: {error}", code.as_str()),
                None => error.to_string(),
            },
            CliError::Busy {
                command,
                data_dir,
                owner,
                hint,
                waited,
            } => session::busy_text(
                command,
                data_dir,
                owner.as_deref(),
                hint.as_deref(),
                *waited,
            ),
            CliError::Interrupted { detail, .. } => format!("interrupted: {detail}"),
        }
    }
}

/// Bounded single-line form of a user or mail string in a message.
pub(crate) fn clean(text: &str) -> String {
    Hygiene::default().line(text, 200)
}

/// Writes `mbox-viewer: <text>` to `err`. A failure is ignored (`eprintln!` would panic when
/// stderr is a closed pipe).
fn say(err: &mut dyn Write, text: &str) {
    let _ = writeln!(err, "{PROGRAM}: {text}");
}

/// Writes a usage error to stderr and returns [`EXIT_USAGE`].
pub fn usage_error(error: &UsageError) -> i32 {
    report(&CliError::Usage(error.0.clone()))
}

/// A command flag followed by a non-Unicode argument ([`ProcessArgs::NotUnicode`]): the error
/// of that command (`--mcp` and `--export-mcpb` keep their own prefix and exit code).
pub fn not_unicode(flag: &str) -> i32 {
    if flag == "--mcp" {
        crate::mcp::startup_error(args::NOT_UNICODE)
    } else if flag == crate::mcp::bundle::EXPORT_FLAG {
        crate::mcp::bundle::export_error(args::NOT_UNICODE)
    } else {
        usage_error(&UsageError(args::NOT_UNICODE.to_string()))
    }
}

/// Writes [`NO_WINDOW`] as a usage error to stderr and returns [`EXIT_USAGE`].
pub fn no_window() -> i32 {
    report(&CliError::Usage(NO_WINDOW.to_string()))
}

/// [`no_window`] into `err` (tests).
pub fn no_window_to(err: &mut dyn Write) -> i32 {
    report_to(&CliError::Usage(NO_WINDOW.to_string()), err)
}

fn report(error: &CliError) -> i32 {
    crate::mcp::attach_parent_console();
    report_to(error, &mut std::io::stderr().lock())
}

/// Writes an error to `err` (stdout stays empty) and returns its exit code.
fn report_to(error: &CliError, err: &mut dyn Write) -> i32 {
    say(err, &error.text());
    error.exit_code()
}

/// Runs a parsed command line and returns the process exit code.
pub fn run(invocation: &Invocation) -> i32 {
    crate::mcp::attach_parent_console();
    let reply = match execute(invocation) {
        Ok(reply) => reply,
        Err(error) => return report(&error),
    };
    finish(
        &reply,
        invocation.json,
        &mut std::io::stdout().lock(),
        &mut std::io::stderr().lock(),
    )
}

/// Writes a reply (stderr notes first, then the JSON with `--json`, else the text or the bytes)
/// and returns its exit code, or [`EXIT_OUTPUT`] when stdout cannot be written.
fn finish(reply: &Reply, json: bool, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    for line in &reply.notes {
        say(err, line);
    }
    let pretty;
    let bytes: &[u8] = if json {
        pretty = match serde_json::to_string_pretty(&reply.json) {
            Ok(mut text) => {
                text.push('\n');
                text
            }
            Err(e) => {
                say(err, &format!("cannot write the output: {e}"));
                return EXIT_OUTPUT;
            }
        };
        pretty.as_bytes()
    } else {
        match &reply.text {
            Stdout::Text(text) => text.as_bytes(),
            Stdout::Bytes(bytes) => bytes,
        }
    };
    match out.write_all(bytes).and_then(|()| out.flush()) {
        Ok(()) => reply.exit,
        // `mbox-viewer --search … | head`: the reader went away, which is not an error.
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => reply.exit,
        Err(e) => {
            say(err, &format!("cannot write the output: {e}"));
            EXIT_OUTPUT
        }
    }
}

/// `--ids -`: message ids read from standard input ([`read_ids`]).
pub(crate) fn stdin_ids(max: usize) -> Result<Vec<u64>, CliError> {
    read_ids(&mut std::io::stdin().lock(), max)
}

/// 1 to `max` distinct message ids separated by commas, spaces or new lines, from at most
/// [`MAX_STDIN_BYTES`] of `reader`, in the order given.
fn read_ids(reader: &mut dyn Read, max: usize) -> Result<Vec<u64>, CliError> {
    let mut bytes = Vec::new();
    reader
        .take(MAX_STDIN_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| CliError::Usage(format!("--ids -: standard input cannot be read: {e}")))?;
    if bytes.len() as u64 > MAX_STDIN_BYTES {
        return Err(CliError::Usage(format!(
            "--ids - reads at most {} MiB of message ids from standard input",
            MAX_STDIN_BYTES / (1024 * 1024)
        )));
    }
    let text = String::from_utf8_lossy(&bytes);
    let mut ids: Vec<u64> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for token in text
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|t| !t.is_empty())
    {
        let id = match token.parse::<u64>() {
            Ok(id) if token.bytes().all(|b| b.is_ascii_digit()) => id,
            _ => {
                return Err(CliError::Usage(format!(
                    "--ids - reads message ids separated by commas, spaces or new lines (got {})",
                    clean(&token.chars().take(60).collect::<String>())
                )));
            }
        };
        if seen.insert(id) {
            ids.push(id);
        }
        if ids.len() > max {
            return Err(CliError::Usage(format!(
                "--ids takes at most {max} message ids"
            )));
        }
    }
    if ids.is_empty() {
        return Err(CliError::Usage(
            "--ids - read no message id from standard input".to_string(),
        ));
    }
    Ok(ids)
}

/// Data directory and registry of a data command.
pub(crate) fn load(invocation: &Invocation) -> Result<(Ctx, Registry), CliError> {
    let dirs = Dirs::resolve(invocation.data_dir.as_deref())
        .ok_or_else(|| CliError::DataDir("cannot locate the user data directory".to_string()))?;
    let registry = Registry::try_load(&dirs.data).map_err(|e| match e {
        RegistryError::Unreadable { .. } => {
            CliError::DataDir(format!("the data directory cannot be read: {e}"))
        }
        RegistryError::Corrupt { .. } => CliError::DataDir(format!(
            "the list of mailboxes cannot be read: {e}. Open Mbox Viewer to rebuild it."
        )),
    })?;
    Ok((
        Ctx {
            dirs,
            token: String::new(),
            written: Default::default(),
        },
        registry,
    ))
}

/// Runs a command and returns its reply. Help and version read nothing.
pub fn execute(invocation: &Invocation) -> Result<Reply, CliError> {
    let command = &invocation.command;
    let (value, renderer): (Value, fn(&Value) -> render::Rendered) = match command {
        Command::Help { topic } => {
            let text = topic
                .as_deref()
                .and_then(spec::command_help)
                .unwrap_or_else(help_text);
            return Ok(Reply::text(Value::Null, text));
        }
        Command::Version => {
            return Ok(Reply::text(Value::Null, version_text()));
        }
        Command::Read(command) => return read::run(invocation, command),
        Command::Mailboxes(command) => return mailboxes::run(invocation, command),
        Command::Extract(command) => return extract::run(invocation, command),
        Command::Annotate(command) => return annotate::run(invocation, command),
        Command::Admin(command) => return admin::run(invocation, command),
        Command::ListMailboxes => {
            let (ctx, registry) = load(invocation)?;
            let items: Vec<Value> = registry
                .entries()
                .iter()
                .map(|meta| tools::mailbox_item(&ctx, meta))
                .collect();
            (json!({ "mailboxes": items }), render::mailboxes)
        }
        Command::Search {
            mailbox,
            query,
            limit,
            offset,
            sort,
            mode,
        } => {
            let (ctx, registry) = load(invocation)?;
            let mailbox = open(&ctx, &registry, mailbox)?;
            let value = tools::search_view(&mailbox, query, *offset, *limit, *sort, *mode, false)
                .map_err(|e| from_tool(&ctx, &mailbox, e, None))?;
            (value, render::search)
        }
        Command::Message {
            mailbox,
            id,
            max_chars,
        } => {
            let (ctx, registry) = load(invocation)?;
            let mailbox = open(&ctx, &registry, mailbox)?;
            let value = tools::message_json(&mailbox, *id, *max_chars)
                .map_err(|e| from_tool(&ctx, &mailbox, e, Some(*id)))?;
            (tools::fit_response(value), render::message)
        }
        Command::Thread { mailbox, id } => {
            let (ctx, registry) = load(invocation)?;
            let mailbox = open(&ctx, &registry, mailbox)?;
            let value = tools::thread_view(&mailbox, *id, THREAD_MAX_LIMIT)
                .map_err(|e| from_tool(&ctx, &mailbox, e, Some(*id)))?;
            (value, render::thread)
        }
        Command::Labels { mailbox } => {
            let (ctx, registry) = load(invocation)?;
            let mailbox = open(&ctx, &registry, mailbox)?;
            // Every label: the 100-label cap of the MCP tool is a token budget.
            let value = tools::labels_view(&mailbox, usize::MAX)
                .map_err(|e| from_tool(&ctx, &mailbox, e, None))?;
            (value, render::labels)
        }
        Command::TagsAndFolders { mailbox } => {
            let (ctx, registry) = load(invocation)?;
            let mailbox = open(&ctx, &registry, mailbox)?;
            let value = tools::tags_and_folders_view(&mailbox);
            if value.get("unavailable").and_then(Value::as_bool) == Some(true) {
                return Err(CliError::AnnotationsUnreadable(clean(&mailbox.name)));
            }
            (tools::fit_response(value), render::tags_and_folders)
        }
        Command::Stats {
            mailbox,
            query,
            group_by,
            limit,
        } => {
            let (ctx, registry) = load(invocation)?;
            let mailbox = open(&ctx, &registry, mailbox)?;
            let value = insight::statistics_view(&mailbox, query, *group_by, *limit)
                .map_err(|e| from_tool(&ctx, &mailbox, e, None))?;
            (value, render::stats)
        }
        Command::People {
            mailbox,
            query,
            sort,
            order,
            offset,
            limit,
        } => {
            let (ctx, registry) = load(invocation)?;
            let mailbox = open(&ctx, &registry, mailbox)?;
            let filter = crate::index::PeopleFilter {
                query: query.clone(),
                sort: *sort,
                order: *order,
                offset: *offset,
                limit: Some(*limit),
            };
            let value = insight::people_view(&mailbox, &filter, false)
                .map_err(|e| from_tool(&ctx, &mailbox, e, None))?;
            // A query without a word (blank) filters nothing, as in `PeopleDirectory::select`.
            let filtered = query
                .as_deref()
                .is_some_and(|q| !crate::index::people::query_words(q).is_empty());
            let renderer: fn(&Value) -> render::Rendered = if filtered {
                |v| render::people(v, true)
            } else {
                |v| render::people(v, false)
            };
            (value, renderer)
        }
        Command::Similar { mailbox, id, limit } => {
            let (ctx, registry) = load(invocation)?;
            let mailbox = open(&ctx, &registry, mailbox)?;
            let value = insight::similar_view(&mailbox, *id, *limit, false)
                .map_err(|e| from_tool(&ctx, &mailbox, e, Some(*id)))?;
            (value, render::similar)
        }
        Command::AttachmentText {
            mailbox,
            id,
            index,
            max_chars,
        } => {
            let (ctx, registry) = load(invocation)?;
            let mailbox = open(&ctx, &registry, mailbox)?;
            let value = insight::attachment_text_view(&mailbox, *id, *index, *max_chars)
                .map_err(|e| attachment_error(&ctx, &mailbox, e, *id, *index))?;
            (value, render::attachment_text)
        }
        Command::SearchAll {
            query,
            limit,
            offset,
            sort,
            mode,
        } => {
            let (ctx, registry) = load(invocation)?;
            let metas: Vec<&MailboxMeta> = registry.entries().iter().collect();
            let (ready, skipped) = insight::open_all(&ctx.dirs.data, &metas);
            let value = insight::search_all_view(
                &ready,
                skipped,
                query,
                *offset,
                *limit,
                (*sort, *mode),
                false,
            )
            .map_err(|e| {
                model_error(&e).unwrap_or_else(|| {
                    CliError::Refused(
                        "the indexes of the mailboxes cannot be read right now. Retry in a moment."
                            .to_string(),
                    )
                })
            })?;
            (value, render::search_all)
        }
        Command::Export {
            mailbox,
            selection,
            format,
            out,
            file_name,
            overwrite,
        } => {
            let (ctx, registry) = load(invocation)?;
            out_folder(&ctx, out, "--out")?;
            let mailbox = open(&ctx, &registry, mailbox)?;
            let selection = match selection {
                BulkSelection::Query(query) => Selection::Query(query.clone()),
                BulkSelection::Ids(ids) => Selection::Ids(ids.clone()),
                BulkSelection::IdsFromStdin => {
                    Selection::Ids(stdin_ids(crate::export::MAX_EXPORT_MESSAGES)?)
                }
                BulkSelection::Folder(folder) => Selection::Folder(folder.clone()),
            };
            let request = ExportRequest {
                selection,
                format: *format,
                out: out.clone(),
                file_name: file_name.clone(),
                overwrite: *overwrite,
            };
            (
                export_mailbox(&ctx, &[&registry], &mailbox, &request)?,
                render::export,
            )
        }
    };
    let rendered = renderer(&value);
    // Search warnings (and skipped mailboxes, unknown ids) reach stderr in both modes; the
    // document also lists them.
    let notes = if invocation.json {
        render::notes(&value)
    } else {
        rendered.stderr
    };
    Ok(Reply {
        json: value,
        text: Stdout::Text(rendered.stdout),
        notes,
        exit: EXIT_OK,
    })
}

/// An export of `--export` and `--extract`: the messages, the format and the destination.
pub(crate) struct ExportRequest {
    pub selection: Selection,
    pub format: ExportFormat,
    /// Existing folder outside the data directory of the app.
    pub out: PathBuf,
    /// `None`: `<mailbox name> export`.
    pub file_name: Option<String>,
    pub overwrite: bool,
}

/// Exports the messages of `request` from `mailbox` into one file of `request.out` and returns
/// the result of the MCP tool `export_messages`. The file never replaces the mail of a mailbox
/// registered in one of the `protect` registries, whatever `overwrite` says.
pub(crate) fn export_mailbox(
    ctx: &Ctx,
    protect: &[&Registry],
    mailbox: &ReadyMailbox,
    request: &ExportRequest,
) -> Result<Value, CliError> {
    let dir = out_folder(ctx, &request.out, "--out")?;
    let name =
        export_tool::export_name(request.file_name.as_deref(), request.format, &mailbox.name)
            .map_err(|sentence| CliError::Usage(format!("--file-name: {sentence}")))?;
    let dest = dir.join(&name);
    if dest.is_dir() {
        return Err(CliError::Output(format!(
            "{} is a folder: choose another --file-name",
            dest.display()
        )));
    }
    let plan = export_tool::plan(mailbox, &request.selection)
        .map_err(|p| export_error(ctx, mailbox, p, &dest))?;
    for registry in protect {
        refuse_mailbox_source(ctx, registry, &dest, "an export", "--file-name or --out")?;
    }
    let outcome = export_tool::write(
        mailbox,
        &plan.ids,
        request.format,
        &dest,
        request.overwrite,
        crate::export::MAX_EXPORT_BYTES,
    )
    .map_err(|p| export_error(ctx, mailbox, p, &dest))?;
    Ok(export_tool::result_json(
        &outcome,
        &name,
        request.format,
        &plan,
    ))
}

/// Comparable form of a mailbox name: NFC (file names are often decomposed, terminals send
/// composed text), then lowercase.
fn comparable(name: &str) -> String {
    name.nfc().collect::<String>().to_lowercase()
}

/// Mailbox of `arg` (spec 5.1, rule 5): an exact id; else the mailboxes whose name equals `arg`
/// (case-insensitive, Unicode normalized); else, when `arg` names an existing file or folder, the
/// mailboxes whose source path or one of whose archive parts is that path; else the mailboxes
/// whose name starts with `arg`. Several matches at one step are ambiguous (exit 2, the
/// candidates listed), such as a zip that holds several mailboxes.
pub fn resolve_mailbox<'r>(registry: &'r Registry, arg: &str) -> Result<&'r MailboxMeta, CliError> {
    if let Some(meta) = registry.get(arg) {
        return Ok(meta);
    }
    let wanted = comparable(arg);
    let named: Vec<(&MailboxMeta, String)> = registry
        .entries()
        .iter()
        .map(|meta| (meta, comparable(&name_of(meta))))
        .collect();
    let exact: Vec<&MailboxMeta> = named
        .iter()
        .filter(|(_, n)| *n == wanted)
        .map(|(m, _)| *m)
        .collect();
    let matches = if !exact.is_empty() {
        exact
    } else {
        let sourced = by_source_path(registry, arg);
        if !sourced.is_empty() {
            sourced
        } else {
            named
                .iter()
                .filter(|(_, n)| n.starts_with(&wanted))
                .map(|(m, _)| *m)
                .collect()
        }
    };
    match matches.as_slice() {
        [] => Err(CliError::MailboxNotFound(clean(arg))),
        [one] => Ok(one),
        several => Err(CliError::Ambiguous {
            prefix: clean(arg),
            candidates: several
                .iter()
                .map(|m| {
                    let kind = render::enum_name(&m.kind);
                    (m.id.clone(), clean(&name_of(m)), kind, clean(&m.path))
                })
                .collect(),
        }),
    }
}

/// Mailboxes whose canonical source path, or the path of one of whose archive parts, is the
/// existing file or folder `arg` (none when `arg` names nothing on disk).
fn by_source_path<'r>(registry: &'r Registry, arg: &str) -> Vec<&'r MailboxMeta> {
    let Ok(wanted) = std::fs::canonicalize(arg) else {
        return Vec::new();
    };
    let same = |path: &str| match std::fs::canonicalize(path) {
        Ok(canonical) => canonical == wanted,
        Err(_) => Path::new(path) == wanted,
    };
    registry
        .entries()
        .iter()
        .filter(|meta| {
            same(&meta.path)
                || meta
                    .archive
                    .as_ref()
                    .is_some_and(|archive| archive.parts.iter().any(|part| same(&part.path)))
        })
        .collect()
}

/// Opens a ready mailbox for one command.
pub(crate) fn open(ctx: &Ctx, registry: &Registry, arg: &str) -> Result<ReadyMailbox, CliError> {
    let meta = resolve_mailbox(registry, arg)?;
    let not_ready = |status: &str| CliError::MailboxNotReady {
        name: clean(&name_of(meta)),
        status: status.to_string(),
    };
    let status = status_of(&ctx.dirs.data, meta);
    if status != "ready" {
        return Err(not_ready(status));
    }
    ReadyMailbox::open(&ctx.dirs.data, meta).map_err(|e| match e.code {
        Code::MailboxNotReady => not_ready(current_status(ctx, meta)),
        _ => CliError::Unreadable(clean(&name_of(meta))),
    })
}

/// Status after a failed read: `indexing` when the catalog still says `ready` (an index being
/// swapped into place).
fn current_status(ctx: &Ctx, meta: &MailboxMeta) -> &'static str {
    match status_of(&ctx.dirs.data, meta) {
        "ready" => "indexing",
        status => status,
    }
}

/// Error of a meaning search without a usable model (`model_not_installed` or
/// `model_unreadable`, exit code 1); `None` for any other error.
fn model_error(error: &ToolError) -> Option<CliError> {
    match error.code {
        Code::ModelNotInstalled => Some(CliError::Model(ErrorCode::ModelNotInstalled)),
        Code::ModelUnreadable => Some(CliError::Model(ErrorCode::ModelUnreadable)),
        _ => None,
    }
}

/// Error of a read of the catalog (`id`: the message read, if any).
pub(crate) fn from_tool(
    ctx: &Ctx,
    mailbox: &ReadyMailbox,
    error: ToolError,
    id: Option<u64>,
) -> CliError {
    if let Some(e) = model_error(&error) {
        return e;
    }
    match (error.code, id) {
        (Code::NotFound, Some(id)) => CliError::MessageNotFound(id),
        (Code::MailboxNotReady, _) => not_ready_now(ctx, mailbox),
        _ => CliError::Unreadable(clean(&mailbox.name)),
    }
}

/// Error of an open mailbox found not ready while reading it. When the catalog still says
/// `ready`, the file of its messages is opened to tell an unreadable file (its system error)
/// from an index being swapped into place (`indexing`).
fn not_ready_now(ctx: &Ctx, mailbox: &ReadyMailbox) -> CliError {
    if status_of(&ctx.dirs.data, &mailbox.meta) == "ready"
        && let Err(error) = std::fs::File::open(&mailbox.path)
    {
        return CliError::SourceUnreadable {
            name: clean(&mailbox.name),
            path: clean(&mailbox.path.to_string_lossy()),
            error: clean(&error.to_string()),
        };
    }
    CliError::MailboxNotReady {
        name: clean(&mailbox.name),
        status: current_status(ctx, &mailbox.meta).to_string(),
    }
}

/// Error of `--attachment-text`: an unknown attachment of an existing message is not an unknown
/// message.
fn attachment_error(
    ctx: &Ctx,
    mailbox: &ReadyMailbox,
    error: ToolError,
    id: u64,
    index: usize,
) -> CliError {
    match error.code {
        Code::NotFound => match mailbox.index.summary(id) {
            Ok(Some(_)) => CliError::AttachmentNotFound(index),
            _ => CliError::MessageNotFound(id),
        },
        Code::InvalidArgument => CliError::Refused(format!(
            "message {id} is larger than {} MiB, too large to read its attachments here. Open it \
             in Mbox Viewer.",
            crate::state::MAX_ATTACHMENT_SCAN_BYTES / (1024 * 1024)
        )),
        _ => from_tool(ctx, mailbox, error, Some(id)),
    }
}

/// The folder of the app that holds the canonical folder `dir`: `"logs"` or `"data"`. The logs
/// folder is checked first: it lies inside the data folder when `--data-dir` is given.
fn app_folder_of(ctx: &Ctx, dir: &Path) -> Option<&'static str> {
    [(&ctx.dirs.logs, "logs"), (&ctx.dirs.data, "data")]
        .into_iter()
        .find(|(app_dir, _)| {
            std::fs::canonicalize(app_dir).is_ok_and(|app_dir| dir.starts_with(app_dir))
        })
        .map(|(_, name)| name)
}

/// Refuses the canonical folder `dir` of `option` (given as `given`) when it lies inside the
/// data or the logs folder of the app: a usage error that names the folder.
pub(crate) fn outside_app_folders(
    ctx: &Ctx,
    dir: &Path,
    option: &str,
    given: &Path,
) -> Result<(), CliError> {
    match app_folder_of(ctx, dir) {
        None => Ok(()),
        Some(folder) => Err(CliError::Usage(format!(
            "{option} cannot be inside the {folder} folder of Mbox Viewer (got {})",
            clean(&given.to_string_lossy())
        ))),
    }
}

/// Canonical folder of `option` (`--out`): an existing folder outside the data and logs
/// folders of the app (usage error otherwise).
pub(crate) fn out_folder(ctx: &Ctx, out: &Path, option: &str) -> Result<PathBuf, CliError> {
    let dir = std::fs::canonicalize(out)
        .ok()
        .filter(|d| d.is_dir())
        .ok_or_else(|| {
            CliError::Usage(format!(
                "{option} must be an existing folder (got {})",
                clean(&out.to_string_lossy())
            ))
        })?;
    outside_app_folders(ctx, &dir, option, out)?;
    Ok(dir)
}

/// Refuses a file of the command line that would replace the mail of a registered mailbox, or
/// that lies inside the source folder of a folder mailbox, whatever `--overwrite` says
/// ([`crate::export::destination_conflict`]). `writer` names what writes (`an export`) and
/// `choose` what to change (`--file-name or --out`).
pub(crate) fn refuse_mailbox_source(
    ctx: &Ctx,
    registry: &Registry,
    dest: &Path,
    writer: &str,
    choose: &str,
) -> Result<(), CliError> {
    let sources = tools::protected_sources(&ctx.dirs.data, registry);
    match crate::export::destination_conflict(dest, &sources) {
        None => Ok(()),
        Some((crate::export::DestinationConflict::SourceFile, source)) => {
            Err(CliError::Refused(format!(
                "{} is the mail of a mailbox that Mbox Viewer opened (\"{}\"), and {writer} \
                 never replaces mail, even with --overwrite: choose another {choose}",
                clean(&dest.to_string_lossy()),
                clean(&source.name)
            )))
        }
        Some((crate::export::DestinationConflict::InsideSourceFolder, source)) => {
            Err(CliError::Refused(format!(
                "--out is inside a folder of messages that Mbox Viewer opened (\"{}\"), and \
                 {writer} never writes into the mail: choose another folder for --out",
                clean(&source.name)
            )))
        }
    }
}

/// How to get under the caps of one export file.
const NARROW: &str = "Narrow the selection (for example the query, with after: and before:) and \
                      export in several files; nothing was exported.";

/// `export_too_many` (exit 1): the selection of `mailbox` holds more messages than one export
/// file (`count`: how many match, when known).
pub(crate) fn export_too_many(mailbox: &str, count: Option<u64>) -> CliError {
    let code = ErrorCode::ExportTooMany;
    let max = crate::export::MAX_EXPORT_MESSAGES;
    let params = crate::messages::params([("max", max.to_string())]);
    let matched = count.map_or_else(String::new, |n| {
        format!(" ({} messages match)", render::thousands(n))
    });
    CliError::Refused(format!(
        "{}: {} in \"{}\"{matched}. {NARROW}",
        code.as_str(),
        code.render(&params),
        clean(mailbox)
    ))
}

/// `export_too_large` (exit 1): the selected messages of `mailbox` exceed the bytes of one
/// export file.
pub(crate) fn export_too_large(mailbox: &str) -> CliError {
    let code = ErrorCode::ExportTooLarge;
    CliError::Refused(format!(
        "{}: {} in \"{}\". {NARROW}",
        code.as_str(),
        code.render(&crate::messages::params([])),
        clean(mailbox)
    ))
}

fn export_error(
    ctx: &Ctx,
    mailbox: &ReadyMailbox,
    problem: ExportProblem,
    dest: &Path,
) -> CliError {
    match problem {
        ExportProblem::TooMany(count) => export_too_many(&mailbox.name, count),
        ExportProblem::TooLarge(_) => export_too_large(&mailbox.name),
        ExportProblem::Exists(_) => CliError::Output(format!(
            "{} already exists: pass --overwrite to replace it, or choose another --file-name",
            dest.display()
        )),
        ExportProblem::UnknownIds => CliError::Refused(format!(
            "none of the given ids exists in mailbox \"{}\", so nothing was exported. Run \
             \"{PROGRAM} --search\" for the message ids.",
            clean(&mailbox.name)
        )),
        ExportProblem::NoMatch => {
            CliError::Refused("no message matches the query, so nothing was exported".to_string())
        }
        ExportProblem::UnknownFolder(reference) => CliError::Refused(format!(
            "mailbox \"{}\" has no folder named \"{}\", so nothing was exported. Run \
             \"{PROGRAM} --tags-and-folders\" for the folder names.",
            clean(&mailbox.name),
            clean(&reference)
        )),
        ExportProblem::EmptyFolder => {
            CliError::Refused("the folder has no messages, so nothing was exported".to_string())
        }
        ExportProblem::Tool(e) if e.code == Code::Internal => CliError::Output(format!(
            "the export to {} failed. Check the folder and retry.",
            dest.display()
        )),
        ExportProblem::Tool(e) => from_tool(ctx, mailbox, e, None),
    }
}

/// `--help`: the commands in groups, generated from [`spec::COMMANDS`].
pub fn help_text() -> String {
    spec::help_text()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn registry(entries: &[(&str, &str)]) -> (tempfile::TempDir, Registry) {
        let tmp = tempfile::tempdir().expect("tmp");
        let list: Vec<Value> = entries
            .iter()
            .map(|(id, path)| {
                json!({ "id": id, "path": path, "size_bytes": 1, "modified_at": 1, "message_count": 1,
                        "error_count": 0, "indexed_at": 1, "app_version": "0.5.1" })
            })
            .collect();
        std::fs::write(
            tmp.path().join(crate::state::REGISTRY_FILE),
            Value::Array(list).to_string(),
        )
        .expect("write");
        let loaded = Registry::try_load(tmp.path()).expect("registry");
        (tmp, loaded)
    }

    #[test]
    fn mailboxes_resolve_by_id_exact_name_or_unique_prefix() {
        let (_tmp, reg) = registry(&[
            ("0000000000000001", "/m/Archive.mbox"),
            ("0000000000000002", "/m/archive-2019.mbox"),
            ("0000000000000003", "/m/Work.mbox"),
        ]);
        let id = |arg: &str| resolve_mailbox(&reg, arg).map(|m| m.id.clone());
        assert_eq!(id("0000000000000003"), Ok("0000000000000003".into()));
        assert_eq!(id("wo"), Ok("0000000000000003".into()));
        assert_eq!(id("WORK"), Ok("0000000000000003".into()));
        // An exact name wins over the longer names it is a prefix of.
        assert_eq!(id("archive"), Ok("0000000000000001".into()));
        assert_eq!(id("archive-"), Ok("0000000000000002".into()));
        let Err(CliError::Ambiguous { candidates, .. }) = resolve_mailbox(&reg, "arch") else {
            panic!("ambiguous expected");
        };
        let ids: Vec<&str> = candidates.iter().map(|c| c.0.as_str()).collect();
        assert_eq!(ids, ["0000000000000001", "0000000000000002"]);
        assert_eq!(
            id("nothing"),
            Err(CliError::MailboxNotFound("nothing".into()))
        );
    }

    #[test]
    fn mailbox_names_match_across_unicode_normalization() {
        // A decomposed (NFD) file name, as written by macOS HFS+ or some unzip tools.
        let (_tmp, reg) = registry(&[
            ("0000000000000001", "/m/Boi\u{302}te.mbox"),
            ("0000000000000002", "/m/Work.mbox"),
        ]);
        let id = |arg: &str| resolve_mailbox(&reg, arg).map(|m| m.id.clone());
        // The terminal sends the composed (NFC) form.
        assert_eq!(id("Bo\u{ee}te"), Ok("0000000000000001".into()));
        assert_eq!(id("BO\u{ce}"), Ok("0000000000000001".into()));
        assert_eq!(id("boi\u{302}te"), Ok("0000000000000001".into()));
    }

    /// Writer failing with `kind`.
    struct Failing(std::io::ErrorKind);

    impl Write for Failing {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::Error::from(self.0))
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Err(std::io::Error::from(self.0))
        }
    }

    #[test]
    fn output_failures_have_their_own_exit_code_and_never_panic() {
        let rendered = || Reply::text(json!({}), "x\n".into()).note("warning: w: m");
        let mut out = Vec::new();
        let mut err = Vec::new();
        assert_eq!(finish(&rendered(), false, &mut out, &mut err), EXIT_OK);
        assert_eq!(out, b"x\n");
        assert_eq!(err, b"mbox-viewer: warning: w: m\n");
        // A reader that went away: success. A closed stderr: no panic.
        let broken = std::io::ErrorKind::BrokenPipe;
        assert_eq!(
            finish(
                &rendered(),
                false,
                &mut Failing(broken),
                &mut Failing(broken)
            ),
            EXIT_OK
        );
        // Another write failure (disk full): its own code, not the data directory one.
        let mut err = Vec::new();
        assert_eq!(
            finish(
                &rendered(),
                false,
                &mut Failing(std::io::ErrorKind::Other),
                &mut err
            ),
            EXIT_OUTPUT
        );
        assert!(String::from_utf8_lossy(&err).contains("cannot write the output"));
        assert_eq!(
            finish(
                &rendered(),
                false,
                &mut Failing(std::io::ErrorKind::Other),
                &mut Failing(broken)
            ),
            EXIT_OUTPUT
        );
        assert_ne!(EXIT_OUTPUT, EXIT_DATA_DIR);
    }

    #[test]
    fn errors_carry_their_exit_codes_and_coded_texts() {
        let not_ready = CliError::MailboxNotReady {
            name: "Work".into(),
            status: "stale".into(),
        };
        assert_eq!(not_ready.exit_code(), EXIT_NOT_FOUND);
        assert!(
            not_ready
                .text()
                .starts_with("mailbox_not_ready: mailbox \"Work\" is not ready (stale)\n")
        );
        assert!(
            CliError::MailboxNotFound("x".into())
                .text()
                .starts_with("mailbox not found: x\n")
        );
        assert!(
            CliError::MessageNotFound(9)
                .text()
                .starts_with("message not found: 9\n")
        );
        assert_eq!(CliError::MessageNotFound(9).exit_code(), EXIT_NOT_FOUND);
        assert_eq!(CliError::Usage("bad".into()).exit_code(), EXIT_USAGE);
        assert_eq!(
            CliError::Ambiguous {
                prefix: "a".into(),
                candidates: vec![]
            }
            .exit_code(),
            EXIT_USAGE
        );
        assert_eq!(CliError::DataDir("x".into()).exit_code(), EXIT_DATA_DIR);
        let unreadable = CliError::SourceUnreadable {
            name: "Work".into(),
            path: "/m/work.mbox".into(),
            error: "Permission denied (os error 13)".into(),
        };
        assert_eq!(unreadable.exit_code(), EXIT_NOT_FOUND);
        assert_eq!(
            unreadable.text(),
            "mailbox \"Work\" is ready, but its mail file /m/work.mbox cannot be read: \
             Permission denied (os error 13). Check that the file can be read, then retry."
        );
    }

    /// A data folder with the Gmail Takeout fixture indexed: (tmp, data folder, mailbox id).
    fn indexed() -> (tempfile::TempDir, PathBuf, String) {
        let tmp = tempfile::tempdir().expect("tmp");
        let data = tmp.path().join("data");
        let mbox = tmp.path().join("gmail-takeout-sample.mbox");
        std::fs::copy(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/gmail-takeout-sample.mbox"),
            &mbox,
        )
        .expect("copy");
        let state = crate::state::AppState::new(data.clone()).with_temp_dir(tmp.path().join("tmp"));
        let session = Session::with_state(state, Progress::None);
        let id = session
            .state()
            .open_mailbox(&mbox, session.emitter())
            .expect("open")
            .id;
        assert_eq!(session.wait(), Waited::Idle);
        drop(session);
        (tmp, data, id)
    }

    #[test]
    fn both_export_caps_are_coded_refusals_with_exit_code_1() {
        let (_tmp, data, id) = indexed();
        let (ctx, registry) =
            load(&invocation(Command::Version, false, Some(data.clone()))).expect("load");
        let mailbox = open(&ctx, &registry, &id).expect("ready");
        let dest = data.join("x.mbox");
        let too_many = export_error(&ctx, &mailbox, ExportProblem::TooMany(Some(12_000)), &dest);
        assert_eq!(too_many.exit_code(), EXIT_NOT_FOUND);
        assert_eq!(
            too_many.text(),
            format!(
                "export_too_many: Too many messages to export (max 10 000) in \"{}\" (12,000 \
                 messages match). Narrow the selection (for example the query, with after: and \
                 before:) and export in several files; nothing was exported.",
                mailbox.name
            )
        );
        let unknown = export_error(&ctx, &mailbox, ExportProblem::TooMany(None), &dest);
        assert_eq!(unknown.exit_code(), EXIT_NOT_FOUND);
        assert!(
            unknown.text().starts_with(&format!(
                "export_too_many: Too many messages to export (max 10 000) in \"{}\". Narrow",
                mailbox.name
            )),
            "{}",
            unknown.text()
        );
        let too_large = export_error(&ctx, &mailbox, ExportProblem::TooLarge(1), &dest);
        assert_eq!(too_large.exit_code(), EXIT_NOT_FOUND);
        assert!(
            too_large
                .text()
                .starts_with("export_too_large: The messages to export exceed 2 GiB in \""),
            "{}",
            too_large.text()
        );
        assert!(too_large.text().ends_with("nothing was exported."));
    }

    #[test]
    fn an_out_folder_inside_the_app_folders_is_refused_with_the_right_folder_name() {
        let tmp = tempfile::tempdir().expect("tmp");
        let data = tmp.path().join("data");
        let logs = tmp.path().join("logs");
        let outside = tmp.path().join("out");
        for dir in [&data, &logs, &outside] {
            std::fs::create_dir_all(dir.join("sub")).expect("mkdir");
        }
        let ctx = Ctx {
            dirs: Dirs {
                data: data.clone(),
                logs: logs.clone(),
            },
            token: String::new(),
            written: Default::default(),
        };
        let refused = |dir: &Path| {
            out_folder(&ctx, dir, "--out")
                .expect_err("refused")
                .text()
                .lines()
                .next()
                .unwrap_or_default()
                .to_string()
        };
        assert_eq!(
            refused(&logs.join("sub")),
            format!(
                "--out cannot be inside the logs folder of Mbox Viewer (got {})",
                logs.join("sub").display()
            )
        );
        assert_eq!(
            refused(&data),
            format!(
                "--out cannot be inside the data folder of Mbox Viewer (got {})",
                data.display()
            )
        );
        assert_eq!(
            out_folder(&ctx, &data, "--out").map_err(|e| e.exit_code()),
            Err(EXIT_USAGE)
        );
        assert!(
            refused(&tmp.path().join("missing")).starts_with("--out must be an existing folder")
        );
        assert_eq!(
            out_folder(&ctx, &outside, "--out").expect("allowed"),
            std::fs::canonicalize(&outside).expect("canonical")
        );
        // Logs inside the data folder (the layout of --data-dir): the logs folder is named.
        let nested = Ctx {
            dirs: Dirs::resolve(Some(&data)).expect("dirs"),
            token: String::new(),
            written: Default::default(),
        };
        std::fs::create_dir_all(nested.dirs.logs.join("sub")).expect("mkdir");
        let error = outside_app_folders(
            &nested,
            &std::fs::canonicalize(nested.dirs.logs.join("sub")).expect("canonical"),
            "--work-dir",
            Path::new("given"),
        )
        .expect_err("refused");
        assert!(
            error.text().starts_with(
                "--work-dir cannot be inside the logs folder of Mbox Viewer (got given)"
            ),
            "{}",
            error.text()
        );
    }

    #[test]
    fn a_meaning_search_without_the_model_is_a_coded_error_with_exit_code_1() {
        let missing = model_error(&ToolError::model_not_installed()).expect("model error");
        assert_eq!(missing.exit_code(), EXIT_NOT_FOUND);
        assert_eq!(
            missing.text(),
            "model_not_installed: The AI search model is not installed: install it in \
             Settings"
        );
        let broken = model_error(&ToolError::model_unreadable()).expect("model error");
        assert!(
            broken.text().starts_with("model_unreadable: "),
            "{}",
            broken.text()
        );
        assert!(model_error(&ToolError::internal()).is_none());
        assert!(help_text().contains("--mode MODE"));
    }

    fn invocation(command: Command, json: bool, data_dir: Option<PathBuf>) -> Invocation {
        Invocation {
            command,
            json,
            data_dir,
            progress: Progress::Text,
            wait: None,
        }
    }

    fn stdout_text(reply: &Reply) -> String {
        match &reply.text {
            Stdout::Text(text) => text.clone(),
            Stdout::Bytes(bytes) => String::from_utf8_lossy(bytes).into_owned(),
        }
    }

    #[test]
    fn help_and_version_need_no_data_directory() {
        let run = |command| execute(&invocation(command, false, None));
        let help = stdout_text(&run(Command::Help { topic: None }).expect("help"));
        for flag in [
            "--list-mailboxes",
            "--search",
            "--message",
            "--thread",
            "--labels",
            "--tags-and-folders",
            "--json",
            "--stats",
            "--similar",
            "--attachment-text",
            "--export",
            "--search-all",
            "--group-by",
            "--overwrite",
        ] {
            assert!(help.contains(flag), "{flag}");
        }
        assert!(!help.contains('\u{2014}'));
        let suffix = if cfg!(feature = "gui") {
            ""
        } else {
            " (headless)"
        };
        assert_eq!(
            stdout_text(&run(Command::Version).expect("version")),
            format!("mbox-viewer {}{suffix}\n", env!("CARGO_PKG_VERSION"))
        );
        let index = stdout_text(
            &run(Command::Help {
                topic: Some("--index".into()),
            })
            .expect("help"),
        );
        assert!(
            index.starts_with("Usage:\n  mbox-viewer --index <path>..."),
            "{index}"
        );
        let flat = index.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(flat.contains("needs the app to be closed"), "{index}");
    }

    #[test]
    fn version_names_the_headless_build() {
        assert_eq!(HEADLESS, !cfg!(feature = "gui"));
        assert_eq!(HEADLESS_SUFFIX, " (headless)");
        let version = version_text();
        let plain = format!("mbox-viewer {}\n", env!("CARGO_PKG_VERSION"));
        if HEADLESS {
            assert_eq!(
                version,
                format!("mbox-viewer {} (headless)\n", env!("CARGO_PKG_VERSION"))
            );
        } else {
            assert_eq!(version, plain);
        }
    }

    #[test]
    fn a_start_without_a_command_is_a_usage_error_in_the_headless_build() {
        let mut err = Vec::new();
        assert_eq!(no_window_to(&mut err), EXIT_USAGE);
        let text = String::from_utf8(err).expect("utf-8");
        assert_eq!(
            text,
            "mbox-viewer: this build of Mbox Viewer has no window (headless): give it a command, \
             for example --index <path> or --search <mailbox> <query>\n\
             Run \"mbox-viewer --help\" for the usage.\n"
        );
        assert!(!NO_WINDOW.contains('\u{2014}'));
    }

    #[test]
    fn a_corrupt_registry_is_a_data_directory_error() {
        let tmp = tempfile::tempdir().expect("tmp");
        std::fs::write(tmp.path().join(crate::state::REGISTRY_FILE), "[{").expect("write");
        let result = execute(&invocation(
            Command::ListMailboxes,
            true,
            Some(tmp.path().to_path_buf()),
        ));
        assert_eq!(result.map_err(|e| e.exit_code()), Err(EXIT_DATA_DIR));
        // No data directory at all (app never started): no mailbox, no error, nothing created.
        let missing = tmp.path().join("missing");
        let listed = execute(&invocation(
            Command::ListMailboxes,
            true,
            Some(missing.clone()),
        ))
        .expect("list");
        assert_eq!(listed.json, json!({ "mailboxes": [] }));
        let mut out = Vec::new();
        assert_eq!(finish(&listed, true, &mut out, &mut Vec::new()), EXIT_OK);
        assert_eq!(out, b"{\n  \"mailboxes\": []\n}\n");
        assert!(!missing.exists());
    }

    /// A registry of `entries` (JSON objects with at least `id` and `path`) in a new data folder.
    fn registry_of(dir: &Path, entries: Vec<Value>) -> Registry {
        let list: Vec<Value> = entries
            .into_iter()
            .map(|mut entry| {
                let defaults = json!({ "size_bytes": 1, "modified_at": 1, "message_count": 1,
                    "error_count": 0, "indexed_at": 1, "app_version": "0.10.0" });
                if let (Some(object), Some(defaults)) =
                    (entry.as_object_mut(), defaults.as_object())
                {
                    for (key, value) in defaults {
                        object.entry(key.clone()).or_insert(value.clone());
                    }
                }
                entry
            })
            .collect();
        std::fs::write(
            dir.join(crate::state::REGISTRY_FILE),
            Value::Array(list).to_string(),
        )
        .expect("write");
        Registry::try_load(dir).expect("registry")
    }

    #[test]
    fn mailboxes_resolve_by_source_path_and_archive_part() {
        let tmp = tempfile::tempdir().expect("tmp");
        let files = tmp.path().join("mail");
        std::fs::create_dir_all(files.join("Maildir")).expect("dir");
        for name in [
            "Work.mbox",
            "takeout-001.zip",
            "takeout-002.zip",
            "single.zip",
            "loose.mbox",
        ] {
            std::fs::write(files.join(name), b"x").expect("file");
        }
        let at = |name: &str| files.join(name).to_string_lossy().into_owned();
        let part = |zip: &str, entry: &str| json!({ "path": at(zip), "entry": entry });
        let data = tmp.path().join("data");
        std::fs::create_dir_all(&data).expect("data");
        let reg = registry_of(
            &data,
            vec![
                json!({ "id": "0000000000000001", "path": at("Work.mbox") }),
                json!({ "id": "0000000000000002", "path": at("Maildir"), "kind": "maildir" }),
                // A split Takeout export: two parts of one mailbox.
                json!({ "id": "0000000000000003", "path": at("takeout-001.zip"), "kind": "archive_zip",
                        "archive": { "name": "All mail", "parts": [
                            part("takeout-001.zip", "Takeout/Mail/All mail-001.mbox"),
                            part("takeout-002.zip", "Takeout/Mail/All mail-002.mbox") ] } }),
                // A zip that holds two mailboxes.
                json!({ "id": "0000000000000004", "path": at("single.zip"), "kind": "archive_zip",
                        "archive": { "name": "Inbox", "parts": [ part("single.zip", "Inbox.mbox") ] } }),
                json!({ "id": "0000000000000005", "path": at("single.zip"), "kind": "archive_zip",
                        "archive": { "name": "Sent", "parts": [ part("single.zip", "Sent.mbox") ] } }),
                // A mailbox whose name contains a slash, like a relative path.
                json!({ "id": "0000000000000006", "path": "/elsewhere/x.zip", "kind": "archive_zip",
                        "archive": { "name": "mail/Work.mbox", "parts": [] } }),
            ],
        );
        let id = |arg: &str| resolve_mailbox(&reg, arg).map(|m| m.id.clone());
        assert_eq!(id(&at("Work.mbox")), Ok("0000000000000001".into()));
        assert_eq!(id(&at("Maildir")), Ok("0000000000000002".into()));
        // A path that is not canonical resolves too.
        let dotted = files.join("Maildir").join("..").join("Work.mbox");
        assert_eq!(id(&dotted.to_string_lossy()), Ok("0000000000000001".into()));
        // Either part of a split export names its mailbox.
        assert_eq!(id(&at("takeout-001.zip")), Ok("0000000000000003".into()));
        assert_eq!(id(&at("takeout-002.zip")), Ok("0000000000000003".into()));
        // A zip with several mailboxes is ambiguous: the candidates are listed.
        let Err(CliError::Ambiguous { candidates, .. }) = resolve_mailbox(&reg, &at("single.zip"))
        else {
            panic!("ambiguous expected");
        };
        let ids: Vec<&str> = candidates.iter().map(|c| c.0.as_str()).collect();
        assert_eq!(ids, ["0000000000000004", "0000000000000005"]);
        assert_eq!(
            CliError::Ambiguous {
                prefix: "x".into(),
                candidates
            }
            .exit_code(),
            EXIT_USAGE
        );
        // An existing file that no mailbox uses falls back to the name prefix, then not found.
        assert_eq!(
            id(&at("loose.mbox")),
            Err(CliError::MailboxNotFound(clean(&at("loose.mbox"))))
        );
        // A name containing a slash resolves by name first, even when that path exists.
        let cwd_relative = "mail/Work.mbox";
        assert_eq!(id(cwd_relative), Ok("0000000000000006".into()));
        // Ids and names still come first.
        assert_eq!(id("0000000000000002"), Ok("0000000000000002".into()));
        assert_eq!(id("all mail"), Ok("0000000000000003".into()));
    }

    #[test]
    fn replies_print_notes_then_json_text_or_bytes_and_keep_their_exit_code() {
        let reply = Reply::text(json!({ "a": 1 }), "one\n".into())
            .note("first")
            .note(String::from("second"));
        assert_eq!(reply.exit, EXIT_OK);
        let (mut out, mut err) = (Vec::new(), Vec::new());
        assert_eq!(finish(&reply, false, &mut out, &mut err), EXIT_OK);
        assert_eq!(out, b"one\n");
        assert_eq!(err, b"mbox-viewer: first\nmbox-viewer: second\n");
        let (mut out, mut err) = (Vec::new(), Vec::new());
        assert_eq!(finish(&reply, true, &mut out, &mut err), EXIT_OK);
        assert_eq!(out, b"{\n  \"a\": 1\n}\n");
        assert_eq!(err, b"mbox-viewer: first\nmbox-viewer: second\n");
        // Bytes are written as they are in text mode, the JSON in JSON mode.
        let raw = Reply::bytes(json!({ "size": 3 }), vec![0, 0xff, b'\n']);
        let mut out = Vec::new();
        assert_eq!(finish(&raw, false, &mut out, &mut Vec::new()), EXIT_OK);
        assert_eq!(out, [0, 0xff, b'\n']);
        let mut out = Vec::new();
        finish(&raw, true, &mut out, &mut Vec::new());
        assert_eq!(out, b"{\n  \"size\": 3\n}\n");
        // A failed job: exit 6 with the result still printed, also to a reader that went away.
        let failed = Reply::text(json!({ "results": [] }), "Indexed 0 mailboxes.\n".into())
            .failed()
            .note("indexing of \"x\" failed");
        let (mut out, mut err) = (Vec::new(), Vec::new());
        assert_eq!(finish(&failed, true, &mut out, &mut err), EXIT_JOB_FAILED);
        assert_eq!(out, b"{\n  \"results\": []\n}\n");
        assert!(String::from_utf8_lossy(&err).contains("failed"));
        let broken = std::io::ErrorKind::BrokenPipe;
        assert_eq!(
            finish(&failed, false, &mut Failing(broken), &mut Vec::new()),
            EXIT_JOB_FAILED
        );
        assert_eq!(
            finish(
                &failed,
                false,
                &mut Failing(std::io::ErrorKind::Other),
                &mut Vec::new()
            ),
            EXIT_OUTPUT
        );
    }

    #[test]
    fn busy_and_interrupted_errors_write_stderr_only_with_their_exit_codes() {
        let tmp = tempfile::tempdir().expect("tmp");
        let data = tmp.path().join("data");
        let _app = crate::state::instance::try_acquire(&data, &LockOwner::app()).expect("lock");
        let invocation = Invocation {
            command: Command::Mailboxes(MailboxesCmd::Embed {
                mailboxes: Vec::new(),
            }),
            json: true,
            data_dir: Some(data.clone()),
            progress: Progress::None,
            wait: None,
        };
        let Err(busy) = Session::exclusive(&invocation, "--embed") else {
            panic!("busy expected");
        };
        let mut err = Vec::new();
        assert_eq!(report_to(&busy, &mut err), EXIT_BUSY);
        let text = String::from_utf8(err).expect("utf-8");
        assert!(text.starts_with(&format!(
            "mbox-viewer: the data folder {} is in use by Mbox Viewer (process {}). --embed \
             changes the AI search data of the mailboxes",
            data.display(),
            std::process::id()
        )));
        assert!(text.ends_with("to start as soon as it quits.\n"));

        for (signal, code) in [
            (Signal::Interrupt, 130),
            (Signal::Terminate, 143),
            (Signal::Hangup, 129),
        ] {
            let error = CliError::Interrupted {
                signal,
                detail: "indexing of \"Takeout\" was cancelled. Its previous index is kept."
                    .to_string(),
            };
            let mut err = Vec::new();
            assert_eq!(report_to(&error, &mut err), code);
            assert_eq!(
                String::from_utf8(err).expect("utf-8"),
                "mbox-viewer: interrupted: indexing of \"Takeout\" was cancelled. Its previous \
                 index is kept.\n"
            );
        }
        let expired = CliError::Busy {
            command: "--embed",
            data_dir: data,
            owner: None,
            hint: None,
            waited: Some(std::time::Duration::from_secs(6 * 3600)),
        };
        assert_eq!(expired.exit_code(), EXIT_BUSY);
        assert_eq!(
            expired.text(),
            "the data folder is still in use after waiting 6h, so nothing was changed."
        );
    }

    #[test]
    fn engine_errors_print_their_code_and_map_validation_codes_to_exit_2() {
        use crate::messages::params;
        let invalid = CliError::App(AppError::coded(ErrorCode::NameEmpty, []));
        assert_eq!(invalid.exit_code(), EXIT_USAGE);
        assert!(
            invalid.text().starts_with("name_empty: "),
            "{}",
            invalid.text()
        );
        for code in [
            ErrorCode::NameTooLong,
            ErrorCode::NameControlChars,
            ErrorCode::NameQuotes,
            ErrorCode::NameReserved,
            ErrorCode::InvalidColor,
            ErrorCode::DynamicFolderQueryEmpty,
            ErrorCode::DynamicFolderQueryTooLong,
            ErrorCode::DynamicFolderSelfReference,
            ErrorCode::DynamicFolderCycle,
            ErrorCode::InvalidExportDir,
        ] {
            assert_eq!(
                CliError::App(AppError::Coded {
                    code,
                    params: params([])
                })
                .exit_code(),
                EXIT_USAGE,
                "{code:?}"
            );
        }
        for code in [
            ErrorCode::TagNotFound,
            ErrorCode::FolderCap,
            ErrorCode::DynamicFolderNotEditable,
            ErrorCode::ExportTooMany,
            ErrorCode::ExportTooLarge,
            ErrorCode::ModelNotInstalled,
            ErrorCode::FolderExists,
        ] {
            assert_eq!(
                CliError::App(AppError::Coded {
                    code,
                    params: params([])
                })
                .exit_code(),
                EXIT_NOT_FOUND,
                "{code:?}"
            );
        }
        let missing = CliError::from(AppError::coded(
            ErrorCode::TagNotFound,
            [("name", "urgent".to_string())],
        ));
        assert_eq!(
            missing.text(),
            format!(
                "tag_not_found: {}",
                ErrorCode::TagNotFound.render(&params([("name", "urgent".to_string())]))
            )
        );
        let other = CliError::App(AppError::Other("disk gone".into()));
        assert_eq!(
            (other.exit_code(), other.text()),
            (EXIT_NOT_FOUND, "disk gone".into())
        );
        let yes = CliError::NeedsYes(
            "--delete-tag would remove the tag \"urgent\" from 3 messages. Run the command again \
             with --yes to confirm."
                .into(),
        );
        assert_eq!(yes.exit_code(), EXIT_USAGE);
        assert!(yes.text().ends_with("with --yes to confirm."));
        assert_eq!(
            CliError::NeedsYes("a".into()),
            CliError::NeedsYes("a".into())
        );
        assert_ne!(
            CliError::NeedsYes("a".into()),
            CliError::Refused("a".into())
        );
        assert_ne!(EXIT_BUSY, EXIT_JOB_FAILED);
        assert_eq!((EXIT_BUSY, EXIT_JOB_FAILED), (5, 6));
    }

    #[test]
    fn ids_from_standard_input() {
        let read = |text: &str, max: usize| read_ids(&mut text.as_bytes(), max);
        assert_eq!(
            read("3,7 12\n7\r\n\t1834217,", 10),
            Ok(vec![3, 7, 12, 1_834_217])
        );
        assert!(matches!(read("", 10), Err(CliError::Usage(m)) if m.contains("no message id")));
        assert!(matches!(read(" \n,", 10), Err(CliError::Usage(_))));
        assert!(matches!(read("1,x", 10), Err(CliError::Usage(m)) if m.contains("(got x)")));
        assert!(matches!(read("1 -2", 10), Err(CliError::Usage(_))));
        assert!(matches!(read("1 2 3", 2), Err(CliError::Usage(m)) if m.contains("at most 2")));
        assert_eq!(read("1 1 1 2", 2), Ok(vec![1, 2]));
        let mut big = std::io::repeat(b' ').take(MAX_STDIN_BYTES + 10);
        assert!(matches!(
            read_ids(&mut big, 10),
            Err(CliError::Usage(m)) if m.contains("16 MiB")
        ));
    }
}
