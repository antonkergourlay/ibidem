//! Argument parsing of the command line mode, driven by the command table of [`super::spec`].
//! The command flag must be `argv[1]`; its positional arguments and options follow in any order,
//! `--` ends the options. An option taking a value accepts `--name value` and `--name=value`.
//! Everything that can be checked without reading data is checked here (positional counts,
//! numbers, durations, colours, selections), so that a command never starts with bad arguments.

use std::path::PathBuf;
use std::time::Duration;

use super::spec::{self, CommandSpec};
use crate::annotations::FOLDER_ADD_CAP;
use crate::export::{ExportFormat, MAX_EXPORT_MESSAGES};
use crate::import::archive::is_zip_name;
use crate::index::{
    DEFAULT_PEOPLE_LIMIT, DEFAULT_STATS_LIMIT, GroupBy, MAX_PEOPLE_LIMIT, MAX_SIMILAR_LIMIT,
    MAX_STATS_LIMIT, PeopleOrder, PeopleSort, SearchMode, SortOrder,
};
use crate::mcp::export_tool::{export_name, format_of};
use crate::mcp::insight::{
    ATTACHMENT_DEFAULT_CHARS, ATTACHMENT_MAX_CHARS, ATTACHMENT_MIN_CHARS, PEOPLE_MAX_OFFSET,
    PEOPLE_MAX_QUERY_CHARS, PEOPLE_SORTS, SIMILAR_DEFAULT_LIMIT, group_by_of, people_order_of,
    people_sort_of,
};
use crate::mcp::params::COLOR_NAMES;
use crate::mcp::tools::{MAX_QUERY_CHARS, MESSAGE_MAX_CHARS, MESSAGE_MIN_CHARS, SEARCH_MAX_OFFSET};
use crate::settings::{Language, ModelPrompt};

/// Bounds and default of `--search --limit` (pages above the index cap are fetched in chunks).
pub const SEARCH_MIN_LIMIT: usize = 1;
pub const SEARCH_MAX_LIMIT: usize = 1000;
pub const SEARCH_DEFAULT_LIMIT: usize = 50;
/// Most message ids of a bulk command (`--add-tag`, ...): the cap of the app.
pub const MAX_BULK_IDS: usize = FOLDER_ADD_CAP;
/// Bounds of `--wait`.
pub const MIN_WAIT: Duration = Duration::from_secs(1);
pub const MAX_WAIT: Duration = Duration::from_secs(7 * 24 * 3600);

/// Flags handled before this module by `main` (`--mcp`, `--export-mcpb`): never a CLI command.
const RESERVED: [&str; 2] = spec::EARLY_FLAGS;

/// What to run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// `--help`, or `--help <command>` (`topic` is the flag of the command, with its `--`).
    Help {
        topic: Option<String>,
    },
    Version,
    ListMailboxes,
    Search {
        mailbox: String,
        query: String,
        limit: usize,
        offset: usize,
        sort: SortOrder,
        /// `--mode` (local model); `keyword` by default.
        mode: SearchMode,
    },
    Message {
        mailbox: String,
        id: u64,
        max_chars: u64,
    },
    Thread {
        mailbox: String,
        id: u64,
    },
    Labels {
        mailbox: String,
    },
    TagsAndFolders {
        mailbox: String,
    },
    /// `--stats` (v0.6): message counts of a query grouped by `group_by`.
    Stats {
        mailbox: String,
        query: String,
        group_by: GroupBy,
        limit: usize,
    },
    /// `--people` (v0.13): the people directory of a mailbox, filtered, sorted and paged.
    People {
        mailbox: String,
        query: Option<String>,
        sort: Option<PeopleSort>,
        order: Option<PeopleOrder>,
        offset: usize,
        limit: usize,
    },
    /// `--similar` (v0.6).
    Similar {
        mailbox: String,
        id: u64,
        limit: usize,
    },
    /// `--attachment-text` (v0.6).
    AttachmentText {
        mailbox: String,
        id: u64,
        index: usize,
        max_chars: u64,
    },
    /// `--export` (v0.6): one file into `out`. `--ids -` reads the ids from stdin (v0.10).
    Export {
        mailbox: String,
        selection: BulkSelection,
        format: ExportFormat,
        out: PathBuf,
        file_name: Option<String>,
        overwrite: bool,
    },
    /// `--search-all` (v0.6): one query over every registered mailbox.
    SearchAll {
        query: String,
        limit: usize,
        offset: usize,
        sort: SortOrder,
        /// `--mode` (local model); `keyword` by default.
        mode: SearchMode,
    },
    Read(ReadCmd),
    Mailboxes(MailboxesCmd),
    Extract(ExtractCmd),
    Annotate(AnnotateCmd),
    Admin(AdminCmd),
}

impl Command {
    /// The command flag (`--search`), as in [`spec::COMMANDS`].
    pub fn flag(&self) -> &'static str {
        match self {
            Command::Help { .. } => "--help",
            Command::Version => "--version",
            Command::ListMailboxes => "--list-mailboxes",
            Command::Search { .. } => "--search",
            Command::Message { .. } => "--message",
            Command::Thread { .. } => "--thread",
            Command::Labels { .. } => "--labels",
            Command::TagsAndFolders { .. } => "--tags-and-folders",
            Command::Stats { .. } => "--stats",
            Command::People { .. } => "--people",
            Command::Similar { .. } => "--similar",
            Command::AttachmentText { .. } => "--attachment-text",
            Command::Export { .. } => "--export",
            Command::SearchAll { .. } => "--search-all",
            Command::Read(command) => command.flag(),
            Command::Mailboxes(command) => command.flag(),
            Command::Extract(command) => command.flag(),
            Command::Annotate(command) => command.flag(),
            Command::Admin(command) => command.flag(),
        }
    }
}

/// `--progress`: how a job reports its progress on stderr.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Progress {
    #[default]
    Text,
    Json,
    None,
}

/// A parsed command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invocation {
    pub command: Command,
    /// `--json`: print the result as JSON (shapes of the MCP tools).
    pub json: bool,
    /// `--data-dir <path>` (debug builds only: integration tests).
    pub data_dir: Option<PathBuf>,
    /// `--progress` (exclusive and private commands; `text` otherwise).
    pub progress: Progress,
    /// `--wait <duration>` (exclusive commands).
    pub wait: Option<Duration>,
}

/// `--out` of `--save-attachment`: a folder, or standard output (`--out -`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutTarget {
    Dir(PathBuf),
    Stdout,
}

/// The messages of `--export` and of the bulk commands: exactly one of `--query`, `--ids`,
/// `--ids -` and `--folder`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BulkSelection {
    Query(String),
    /// Distinct ids, in the given order.
    Ids(Vec<u64>),
    /// `--ids -`: read with [`super::stdin_ids`].
    IdsFromStdin,
    /// A folder, by id or name.
    Folder(String),
}

/// Read commands of v0.10 (`cli/read.rs`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadCmd {
    Count {
        mailbox: String,
        query: String,
    },
    Raw {
        mailbox: String,
        id: u64,
        out: Option<PathBuf>,
        overwrite: bool,
    },
    SaveAttachment {
        mailbox: String,
        id: u64,
        index: usize,
        out: OutTarget,
        file_name: Option<String>,
        overwrite: bool,
    },
    SuggestSenders {
        mailbox: String,
        prefix: String,
    },
    ListArchive {
        path: PathBuf,
    },
}

impl ReadCmd {
    pub fn flag(&self) -> &'static str {
        match self {
            ReadCmd::Count { .. } => "--count",
            ReadCmd::Raw { .. } => "--raw",
            ReadCmd::SaveAttachment { .. } => "--save-attachment",
            ReadCmd::SuggestSenders { .. } => "--suggest-senders",
            ReadCmd::ListArchive { .. } => "--list-archive",
        }
    }
}

/// Mailbox commands (`cli/mailboxes.rs`), exclusive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MailboxesCmd {
    Index {
        paths: Vec<PathBuf>,
        entry: Option<String>,
        embed: bool,
    },
    /// No mailbox: every registered mailbox.
    Update {
        mailboxes: Vec<String>,
        embed: bool,
    },
    Reindex {
        mailboxes: Vec<String>,
        embed: bool,
    },
    Remove {
        mailboxes: Vec<String>,
        yes: bool,
    },
    /// No mailbox: every ready mailbox.
    Embed {
        mailboxes: Vec<String>,
    },
}

impl MailboxesCmd {
    pub fn flag(&self) -> &'static str {
        match self {
            MailboxesCmd::Index { .. } => "--index",
            MailboxesCmd::Update { .. } => "--update",
            MailboxesCmd::Reindex { .. } => "--reindex",
            MailboxesCmd::Remove { .. } => "--remove",
            MailboxesCmd::Embed { .. } => "--embed",
        }
    }
}

/// `--extract` (`cli/extract.rs`), private.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractCmd {
    pub paths: Vec<PathBuf>,
    pub entry: Option<String>,
    /// Empty: every message.
    pub query: String,
    pub out: PathBuf,
    pub format: ExportFormat,
    pub file_name: Option<String>,
    pub overwrite: bool,
    pub work_dir: Option<PathBuf>,
}

impl ExtractCmd {
    pub fn flag(&self) -> &'static str {
        "--extract"
    }
}

/// Tag and folder commands (`cli/annotate.rs`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnnotateCmd {
    CreateTag {
        mailbox: String,
        name: String,
        color: Option<u8>,
    },
    UpdateTag {
        mailbox: String,
        tag: String,
        name: Option<String>,
        color: Option<u8>,
    },
    DeleteTag {
        mailbox: String,
        tag: String,
        yes: bool,
    },
    AddTag {
        mailbox: String,
        tags: Vec<String>,
        selection: BulkSelection,
        dry_run: bool,
    },
    RemoveTag {
        mailbox: String,
        tags: Vec<String>,
        selection: BulkSelection,
        dry_run: bool,
    },
    CreateFolder {
        mailbox: String,
        name: String,
        query: Option<String>,
    },
    CreateDynamicFolder {
        mailbox: String,
        name: String,
        query: String,
    },
    RenameFolder {
        mailbox: String,
        folder: String,
        name: String,
    },
    DeleteFolder {
        mailbox: String,
        folder: String,
        yes: bool,
    },
    AddToFolder {
        mailbox: String,
        folder: String,
        selection: BulkSelection,
        dry_run: bool,
    },
    RemoveFromFolder {
        mailbox: String,
        folder: String,
        selection: BulkSelection,
        dry_run: bool,
    },
    SetFolderQuery {
        mailbox: String,
        folder: String,
        query: String,
    },
    /// No folder: the out-of-date dynamic folders.
    RefreshFolders {
        mailbox: String,
        folders: Vec<String>,
    },
}

impl AnnotateCmd {
    pub fn flag(&self) -> &'static str {
        match self {
            AnnotateCmd::CreateTag { .. } => "--create-tag",
            AnnotateCmd::UpdateTag { .. } => "--update-tag",
            AnnotateCmd::DeleteTag { .. } => "--delete-tag",
            AnnotateCmd::AddTag { .. } => "--add-tag",
            AnnotateCmd::RemoveTag { .. } => "--remove-tag",
            AnnotateCmd::CreateFolder { .. } => "--create-folder",
            AnnotateCmd::CreateDynamicFolder { .. } => "--create-dynamic-folder",
            AnnotateCmd::RenameFolder { .. } => "--rename-folder",
            AnnotateCmd::DeleteFolder { .. } => "--delete-folder",
            AnnotateCmd::AddToFolder { .. } => "--add-to-folder",
            AnnotateCmd::RemoveFromFolder { .. } => "--remove-from-folder",
            AnnotateCmd::SetFolderQuery { .. } => "--set-folder-query",
            AnnotateCmd::RefreshFolders { .. } => "--refresh-folders",
        }
    }
}

/// Changes of `--set-settings` (at least one is set).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SettingsChange {
    pub language: Option<Language>,
    pub mcp_enabled: Option<bool>,
    pub mcp_writes: Option<bool>,
    /// `Some(None)`: `--mcp-export-dir none` clears the folder.
    pub mcp_export_dir: Option<Option<String>>,
    pub model_prompt: Option<ModelPrompt>,
}

impl SettingsChange {
    fn is_empty(&self) -> bool {
        *self == SettingsChange::default()
    }
}

/// Settings, MCP and model commands (`cli/admin.rs`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdminCmd {
    Paths,
    Settings,
    SetSettings { change: SettingsChange, yes: bool },
    Share { mailboxes: Vec<String> },
    Unshare { mailboxes: Vec<String> },
    RegenerateMcpToken { yes: bool },
    McpConfig,
    ModelStatus,
    InstallModel { allow_fallback: bool, embed: bool },
    ReinstallModel { embed: bool },
    UninstallModel { yes: bool },
}

impl AdminCmd {
    pub fn flag(&self) -> &'static str {
        match self {
            AdminCmd::Paths => "--paths",
            AdminCmd::Settings => "--settings",
            AdminCmd::SetSettings { .. } => "--set-settings",
            AdminCmd::Share { .. } => "--share",
            AdminCmd::Unshare { .. } => "--unshare",
            AdminCmd::RegenerateMcpToken { .. } => "--regenerate-mcp-token",
            AdminCmd::McpConfig => "--mcp-config",
            AdminCmd::ModelStatus => "--model-status",
            AdminCmd::InstallModel { .. } => "--install-model",
            AdminCmd::ReinstallModel { .. } => "--reinstall-model",
            AdminCmd::UninstallModel { .. } => "--uninstall-model",
        }
    }
}

/// A usage error: the message for stderr (exit code 2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsageError(pub String);

impl std::fmt::Display for UsageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

fn usage(message: impl Into<String>) -> UsageError {
    UsageError(message.into())
}

/// `--a`, `--a and --b`, `--a, --b and --c`.
fn command_list(names: &[&str]) -> String {
    match names.split_last() {
        None => String::new(),
        Some((last, [])) => (*last).to_string(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
    }
}

/// Process arguments sorted for the early dispatch of `main`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProcessArgs {
    /// `argv[1]` is missing, is not Unicode or does not start with `--`: start the app, which
    /// reads its file paths with `std::env::args_os`.
    App,
    /// `argv[1]` is a `--` flag and every argument is Unicode.
    Command(Vec<String>),
    /// `argv[1]` is the `--` flag `flag`, but a later argument is not Unicode.
    NotUnicode { flag: String },
}

/// Sorts the process arguments from `argv[1]` only. File names are arbitrary bytes on Linux
/// (a file association passes them through `%F`), so a non-Unicode argument never panics: it
/// starts the app, or is an error of the command flag that precedes it.
pub fn process_args(args: Vec<std::ffi::OsString>) -> ProcessArgs {
    let flag = match args.get(1).map(|first| first.to_str()) {
        Some(Some(first)) if first.starts_with("--") => first.to_string(),
        _ => return ProcessArgs::App,
    };
    let converted: Option<Vec<String>> = args.into_iter().map(|a| a.into_string().ok()).collect();
    match converted {
        Some(args) => ProcessArgs::Command(args),
        None => ProcessArgs::NotUnicode { flag },
    }
}

/// Message of [`ProcessArgs::NotUnicode`].
pub const NOT_UNICODE: &str =
    "every argument must be valid Unicode text: rename the file or pass another path";

/// Parses the process arguments: `None` when `argv[1]` does not start with `--` (normal app
/// start, file paths) or is a flag handled elsewhere (`--mcp`, `--export-mcpb`); otherwise the
/// invocation, or a usage error. An unknown flag in `argv[1]` is a usage error, so that a typo
/// never opens a window.
pub fn parse_args(args: &[String]) -> Option<Result<Invocation, UsageError>> {
    let first = args.get(1)?;
    if !first.starts_with("--") || RESERVED.contains(&first.as_str()) {
        return None;
    }
    Some(parse_invocation(first, args.get(2..).unwrap_or_default()))
}

/// Shown in a usage error for an argument (bounded; control characters, bidi overrides and
/// isolates and other invisible format characters replaced, as in the other echoes).
fn shown(arg: &str) -> String {
    let mut out: String = arg
        .chars()
        .take(60)
        .map(|c| {
            if c.is_control() || crate::mcp::sanitize::is_smuggling_char(c) {
                '?'
            } else {
                c
            }
        })
        .collect();
    if arg.chars().count() > 60 {
        out.push('…');
    }
    out
}

/// Is `name` (before any `=`) an option of the command line?
fn is_option(arg: &str) -> bool {
    let name = arg.split('=').next().unwrap_or(arg);
    spec::option(name).is_some() || name == spec::DATA_DIR
}

/// The arguments of a command, sorted by the loop of [`parse_invocation`].
struct Parsed {
    spec: &'static CommandSpec,
    positionals: Vec<String>,
    flags: Vec<&'static str>,
    values: Vec<(&'static str, String)>,
}

fn parse_invocation(first: &str, rest: &[String]) -> Result<Invocation, UsageError> {
    let command_spec = spec::command(first).ok_or_else(|| {
        if is_option(first) {
            usage(format!(
                "the command must come first, before {} (for example: mbox-viewer \
                 --list-mailboxes --json)",
                shown(first)
            ))
        } else {
            usage(format!("unknown command {}", shown(first)))
        }
    })?;
    if command_spec.flag == "--help" {
        return help_invocation(rest);
    }
    let mut parsed = Parsed {
        spec: command_spec,
        positionals: Vec::new(),
        flags: Vec::new(),
        values: Vec::new(),
    };
    let flag = command_spec.flag;
    let mut iter = rest.iter();
    let mut options_ended = false;
    while let Some(arg) = iter.next() {
        if options_ended || !arg.starts_with("--") {
            parsed.positionals.push(arg.clone());
            continue;
        }
        if arg == "--" {
            options_ended = true;
            continue;
        }
        let (name, inline) = match arg.split_once('=') {
            Some((name, value)) => (name, Some(value.to_string())),
            None => (arg.as_str(), None),
        };
        // `--data-dir` (debug builds): every command but `--help` and `--version`.
        let (option, value_name, applies) = if name == spec::DATA_DIR && cfg!(debug_assertions) {
            (spec::DATA_DIR, Some("PATH"), flag != "--version")
        } else if let Some(option) = spec::option(name) {
            (
                option.name,
                option.value,
                command_spec.options.contains(&option.name),
            )
        } else if spec::command(name).is_some() {
            return Err(usage(format!(
                "{flag} and {} cannot be combined: run one command at a time",
                shown(name)
            )));
        } else {
            return Err(usage(format!("unknown option {}", shown(name))));
        };
        let not_applicable = || {
            let users = spec::commands_with(option);
            if users.is_empty() || command_spec.options.is_empty() {
                usage(format!("{flag} takes no argument"))
            } else {
                usage(format!("{option} only applies to {}", command_list(&users)))
            }
        };
        if value_name.is_none() {
            if inline.is_some() {
                return Err(usage(format!("{option} takes no value")));
            }
            if parsed.flags.contains(&option) {
                return Err(usage(format!("{option} is given twice")));
            }
            if !applies {
                return Err(not_applicable());
            }
            parsed.flags.push(option);
            continue;
        }
        let value = match inline {
            Some(value) => value,
            None => iter
                .next()
                .cloned()
                .ok_or_else(|| usage(format!("{option} needs a value")))?,
        };
        if parsed.values.iter().any(|(n, _)| *n == option) {
            return Err(usage(format!("{option} is given twice")));
        }
        if !applies {
            return Err(not_applicable());
        }
        parsed.values.push((option, value));
    }
    if flag == "--version" {
        if !parsed.flags.is_empty() || !parsed.values.is_empty() || !parsed.positionals.is_empty() {
            return Err(usage("--version takes no argument"));
        }
        return Ok(Invocation {
            command: Command::Version,
            json: false,
            data_dir: None,
            progress: Progress::Text,
            wait: None,
        });
    }
    let command = parsed.build()?;
    Ok(Invocation {
        command,
        json: parsed.flag("--json"),
        data_dir: parsed.value(spec::DATA_DIR).map(PathBuf::from),
        progress: parsed.progress()?,
        wait: parsed.value("--wait").map(duration).transpose()?,
    })
}

/// `--help` and `--help <command>` (with or without the leading `--` of the command).
fn help_invocation(rest: &[String]) -> Result<Invocation, UsageError> {
    let help = |topic: Option<String>| Invocation {
        command: Command::Help { topic },
        json: false,
        data_dir: None,
        progress: Progress::Text,
        wait: None,
    };
    if rest.iter().any(|arg| is_option(arg)) {
        return Err(usage(
            "--help takes no option: run \"mbox-viewer --help <command>\" for the help of one \
             command",
        ));
    }
    match rest {
        [] => Ok(help(None)),
        [topic] => {
            let flag = if topic.starts_with("--") {
                topic.clone()
            } else {
                format!("--{topic}")
            };
            match spec::command(&flag) {
                Some(command) => Ok(help(Some(command.flag.to_string()))),
                None => Err(usage(format!(
                    "--help: unknown command {} (run \"mbox-viewer --help\" for the list of \
                     commands)",
                    shown(topic)
                ))),
            }
        }
        [_, extra, ..] => Err(usage(format!(
            "--help takes at most one command, so {} is not expected",
            shown(extra)
        ))),
    }
}

/// `--wait` duration: a whole number followed by `s`, `m`, `h` or `d`, from 1 second to 7 days.
fn duration(value: &str) -> Result<Duration, UsageError> {
    let bad = || {
        usage(format!(
            "--wait takes a duration from 1s to 7d, such as 30s, 90m, 8h or 7d (got {})",
            shown(value)
        ))
    };
    let unit = value.chars().last().ok_or_else(bad)?;
    let digits = &value[..value.len() - unit.len_utf8()];
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(bad());
    }
    let n: u64 = digits.parse().map_err(|_| bad())?;
    let seconds = match unit {
        's' => Some(n),
        'm' => n.checked_mul(60),
        'h' => n.checked_mul(3600),
        'd' => n.checked_mul(24 * 3600),
        _ => None,
    }
    .ok_or_else(bad)?;
    let wait = Duration::from_secs(seconds);
    if !(MIN_WAIT..=MAX_WAIT).contains(&wait) {
        return Err(bad());
    }
    Ok(wait)
}

/// `on` or `off`.
fn on_off(value: &str, option: &str) -> Result<bool, UsageError> {
    match value {
        "on" => Ok(true),
        "off" => Ok(false),
        other => Err(usage(format!(
            "{option} accepts on or off (got {})",
            shown(other)
        ))),
    }
}

/// Tag colour: `0` to `15` or a palette name ([`COLOR_NAMES`], any case).
fn color(value: &str) -> Result<u8, UsageError> {
    let trimmed = value.trim();
    if let Some(index) = COLOR_NAMES
        .iter()
        .position(|c| c.eq_ignore_ascii_case(trimmed))
    {
        return u8::try_from(index).map_err(|_| usage("--color is out of range"));
    }
    match trimmed.parse::<u8>() {
        Ok(n) if n < 16 && trimmed.bytes().all(|b| b.is_ascii_digit()) => Ok(n),
        _ => Err(usage(format!(
            "--color takes a number from 0 to 15 or one of {} (got {})",
            COLOR_NAMES.join(", "),
            shown(value)
        ))),
    }
}

/// `--file-name` of an attachment: one plain file name.
fn attachment_file_name(value: &str) -> Result<String, UsageError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(usage("--file-name needs a file name"));
    }
    if value.contains(['/', '\\']) || value.chars().any(char::is_control) || trimmed == ".." {
        return Err(usage(
            "--file-name: The file name must be a plain file name, without folders.",
        ));
    }
    if trimmed.starts_with('.') {
        return Err(usage(
            "--file-name: The file name cannot start with a dot (hidden file).",
        ));
    }
    Ok(value.to_string())
}

impl Parsed {
    fn name(&self) -> &'static str {
        self.spec.flag
    }

    /// Value of an option given on the command line.
    fn value(&self, name: &str) -> Option<&str> {
        self.values
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, v)| v.as_str())
    }

    fn flag(&self, name: &str) -> bool {
        self.flags.contains(&name)
    }

    fn progress(&self) -> Result<Progress, UsageError> {
        match self.value("--progress") {
            None | Some("text") => Ok(Progress::Text),
            Some("json") => Ok(Progress::Json),
            Some("none") => Ok(Progress::None),
            Some(other) => Err(usage(format!(
                "--progress accepts text, json or none (got {})",
                shown(other)
            ))),
        }
    }

    /// The mailbox, first positional argument.
    fn mailbox(&self) -> Result<String, UsageError> {
        let name = self.name();
        match self.positionals.first() {
            Some(m) if !m.trim().is_empty() => Ok(m.clone()),
            Some(_) => Err(usage(format!("{name}: the mailbox argument is empty"))),
            None => Err(usage(format!(
                "{name} needs a mailbox: an id from --list-mailboxes or the start of its name"
            ))),
        }
    }

    /// At least one mailbox (`at_least_one`) or any number of them, every one non-empty.
    fn mailboxes(&self, at_least_one: bool) -> Result<Vec<String>, UsageError> {
        let name = self.name();
        if at_least_one && self.positionals.is_empty() {
            return Err(usage(format!(
                "{name} needs at least one mailbox: an id from --list-mailboxes or the start of \
                 its name"
            )));
        }
        if self.positionals.iter().any(|m| m.trim().is_empty()) {
            return Err(usage(format!("{name}: a mailbox argument is empty")));
        }
        Ok(self.positionals.clone())
    }

    /// At least one path, every one non-empty.
    fn paths(&self) -> Result<Vec<PathBuf>, UsageError> {
        let name = self.name();
        if self.positionals.is_empty() {
            return Err(usage(format!(
                "{name} needs at least one path: a mail file, a folder of messages or a zip \
                 archive"
            )));
        }
        if self.positionals.iter().any(String::is_empty) {
            return Err(usage(format!("{name}: a path argument is empty")));
        }
        Ok(self.positionals.iter().map(PathBuf::from).collect())
    }

    /// Positional argument `index`, required and not blank (`what`: "a tag after the mailbox").
    fn reference(&self, index: usize, what: &str) -> Result<String, UsageError> {
        let name = self.name();
        match self.positionals.get(index) {
            Some(value) if !value.trim().is_empty() => Ok(value.clone()),
            Some(_) => Err(usage(format!(
                "{name}: the argument after the mailbox is empty"
            ))),
            None => Err(usage(format!("{name} needs {what}"))),
        }
    }

    /// Positional argument `index`, required (a new name: the app checks it).
    fn required(&self, index: usize, what: &str) -> Result<String, UsageError> {
        self.positionals
            .get(index)
            .cloned()
            .ok_or_else(|| usage(format!("{} needs {what}", self.name())))
    }

    /// Positional arguments from `first` on, every one not blank.
    fn references_from(&self, first: usize, what: &str) -> Result<Vec<String>, UsageError> {
        let list: Vec<String> = self.positionals.get(first..).unwrap_or_default().to_vec();
        if list.iter().any(|v| v.trim().is_empty()) {
            return Err(usage(format!("{}: {what} argument is empty", self.name())));
        }
        Ok(list)
    }

    fn exactly(&self, n: usize, what: &str) -> Result<(), UsageError> {
        if self.positionals.len() > n {
            let extra = self
                .positionals
                .get(n)
                .map(String::as_str)
                .unwrap_or_default();
            return Err(usage(format!(
                "{} takes {what}, so {} is not expected",
                self.name(),
                shown(extra)
            )));
        }
        Ok(())
    }

    /// The positional query: the arguments from `first` on, joined with spaces.
    fn query_from(&self, first: usize) -> Result<String, UsageError> {
        let query = self.positionals.get(first..).unwrap_or_default().join(" ");
        if query.chars().count() > MAX_QUERY_CHARS {
            return Err(usage(format!(
                "{}: the query must have at most {MAX_QUERY_CHARS} characters",
                self.name()
            )));
        }
        Ok(query)
    }

    /// `--query`, bounded like the query of the MCP tools.
    fn query_option(&self) -> Result<Option<String>, UsageError> {
        match self.value("--query") {
            Some(query) if query.chars().count() > MAX_QUERY_CHARS => Err(usage(format!(
                "--query must have at most {MAX_QUERY_CHARS} characters"
            ))),
            other => Ok(other.map(str::to_string)),
        }
    }

    /// `--query`, required (`what`: what the query is for).
    fn required_query(&self, what: &str) -> Result<String, UsageError> {
        self.query_option()?
            .ok_or_else(|| usage(format!("{} needs --query QUERY, {what}", self.name())))
    }

    /// Optional integer option within `min..=max` (decimal digits only).
    fn number(&self, option: &str, min: u64, max: u64) -> Result<Option<u64>, UsageError> {
        let Some(value) = self.value(option) else {
            return Ok(None);
        };
        let digits = !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit());
        match value.parse::<u64>() {
            Ok(n) if digits && (min..=max).contains(&n) => Ok(Some(n)),
            _ => Err(usage(format!(
                "{option} must be a whole number from {min} to {max} (got {})",
                shown(value)
            ))),
        }
    }

    fn limit(&self, min: usize, max: usize, default: usize) -> Result<usize, UsageError> {
        Ok(self
            .number("--limit", min as u64, max as u64)?
            .map_or(default, |n| usize::try_from(n).unwrap_or(default)))
    }

    fn offset(&self) -> Result<usize, UsageError> {
        let max_offset = u64::try_from(SEARCH_MAX_OFFSET).unwrap_or(10_000);
        Ok(self
            .number("--offset", 0, max_offset)?
            .map_or(0, |n| usize::try_from(n).unwrap_or(0)))
    }

    fn message_id(&self, index: usize) -> Result<u64, UsageError> {
        message_id(self.positionals.get(index), self.name())
    }

    /// The attachment index, positional argument `index`.
    fn attachment_index(&self, index: usize) -> Result<usize, UsageError> {
        match self.positionals.get(index) {
            Some(value) if !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit()) => {
                value.parse::<usize>().map_err(|_| {
                    usage(format!(
                        "the attachment index is too large (got {})",
                        shown(value)
                    ))
                })
            }
            Some(value) => Err(usage(format!(
                "the attachment index must be a whole number listed by --message (got {})",
                shown(value)
            ))),
            None => Err(usage(format!(
                "{} needs an attachment index after the message id (the indexes are listed by \
                 --message)",
                self.name()
            ))),
        }
    }

    /// Exactly one of `--query`, `--ids` (`-`: standard input) and `--folder`.
    fn selection(&self, max_ids: usize) -> Result<BulkSelection, UsageError> {
        let name = self.name();
        let query = self.query_option()?;
        match (query, self.value("--ids"), self.value("--folder")) {
            (Some(query), None, None) => Ok(BulkSelection::Query(query)),
            (None, Some("-"), None) => Ok(BulkSelection::IdsFromStdin),
            (None, Some(ids), None) => Ok(BulkSelection::Ids(id_list(ids, max_ids)?)),
            (None, None, Some(folder)) => {
                if folder.trim().is_empty() {
                    return Err(usage("--folder needs a folder id or name"));
                }
                Ok(BulkSelection::Folder(folder.to_string()))
            }
            (None, None, None) => Err(usage(format!(
                "{name} needs --query \"<query>\" (an empty query selects every message), \
                 --ids <id,id,...> or --folder <folder id or name>"
            ))),
            _ => Err(usage(format!(
                "{name} takes only one of --query, --ids and --folder"
            ))),
        }
    }

    fn format(&self) -> Result<ExportFormat, UsageError> {
        match self.value("--format") {
            None => Ok(ExportFormat::Mbox),
            Some(value) => format_of(value).ok_or_else(|| {
                usage(format!(
                    "--format accepts mbox or eml_zip (got {})",
                    shown(value)
                ))
            }),
        }
    }

    /// `--file-name` of an export, checked with the rules of the export file name.
    fn export_file_name(&self, format: ExportFormat) -> Result<Option<String>, UsageError> {
        let Some(name) = self.value("--file-name") else {
            return Ok(None);
        };
        export_name(Some(name), format, "mailbox")
            .map_err(|sentence| usage(format!("--file-name: {sentence}")))?;
        Ok(Some(name.to_string()))
    }

    /// `--out` folder of `--export` and `--extract` (required; never `-`).
    fn out_folder(&self) -> Result<PathBuf, UsageError> {
        match self.value("--out") {
            Some("-") => Err(out_dash()),
            Some(dir) if !dir.is_empty() => Ok(PathBuf::from(dir)),
            _ => Err(usage(format!(
                "{} needs --out <folder>, the folder to write the file into",
                self.name()
            ))),
        }
    }

    /// `--entry` (`--index`, `--extract`): one entry of exactly one zip.
    fn entry(&self, paths: &[PathBuf]) -> Result<Option<String>, UsageError> {
        let Some(entry) = self.value("--entry") else {
            return Ok(None);
        };
        if entry.is_empty() {
            return Err(usage(
                "--entry needs the name of an entry of the archive (listed by --list-archive)",
            ));
        }
        match paths {
            [path] if is_zip_name(path) => Ok(Some(entry.to_string())),
            _ => Err(usage(format!(
                "--entry names one entry of a zip archive, so {} takes exactly one .zip path \
                 with it",
                self.name()
            ))),
        }
    }

    fn color(&self) -> Result<Option<u8>, UsageError> {
        self.value("--color").map(color).transpose()
    }

    fn settings_change(&self) -> Result<SettingsChange, UsageError> {
        let language = match self.value("--language") {
            None => None,
            Some("system") => Some(Language::System),
            Some("en") => Some(Language::En),
            Some("fr") => Some(Language::Fr),
            Some(other) => {
                return Err(usage(format!(
                    "--language accepts system, en or fr (got {})",
                    shown(other)
                )));
            }
        };
        let model_prompt = match self.value("--model-prompt") {
            None => None,
            Some("ask") => Some(ModelPrompt::Ask),
            Some("never") => Some(ModelPrompt::Never),
            Some(other) => {
                return Err(usage(format!(
                    "--model-prompt accepts ask or never (got {})",
                    shown(other)
                )));
            }
        };
        let mcp_export_dir = match self.value("--mcp-export-dir") {
            None => None,
            Some("none") => Some(None),
            Some(dir) if dir.trim().is_empty() => {
                return Err(usage(
                    "--mcp-export-dir needs a folder, or none to clear it",
                ));
            }
            Some(dir) => Some(Some(dir.to_string())),
        };
        let change = SettingsChange {
            language,
            mcp_enabled: self
                .value("--mcp")
                .map(|v| on_off(v, "--mcp"))
                .transpose()?,
            mcp_writes: self
                .value("--mcp-writes")
                .map(|v| on_off(v, "--mcp-writes"))
                .transpose()?,
            mcp_export_dir,
            model_prompt,
        };
        if change.is_empty() {
            return Err(usage(
                "--set-settings needs at least one change: --language, --mcp, --mcp-writes, \
                 --mcp-export-dir or --model-prompt",
            ));
        }
        Ok(change)
    }

    /// The typed command.
    fn build(&self) -> Result<Command, UsageError> {
        let name = self.name();
        Ok(match name {
            "--list-mailboxes" => {
                self.exactly(0, "no argument")?;
                Command::ListMailboxes
            }
            "--search" => {
                let mailbox = self.mailbox()?;
                let query = self.query_from(1)?;
                let limit = self.limit(SEARCH_MIN_LIMIT, SEARCH_MAX_LIMIT, SEARCH_DEFAULT_LIMIT)?;
                let offset = self.offset()?;
                Command::Search {
                    mailbox,
                    query,
                    limit,
                    offset,
                    sort: sort_option(self.value("--sort"))?,
                    mode: mode_option(self.value("--mode"))?,
                }
            }
            "--search-all" => {
                let query = self.query_from(0)?;
                let limit = self.limit(SEARCH_MIN_LIMIT, SEARCH_MAX_LIMIT, SEARCH_DEFAULT_LIMIT)?;
                let offset = self.offset()?;
                Command::SearchAll {
                    query,
                    limit,
                    offset,
                    sort: sort_option(self.value("--sort"))?,
                    mode: mode_option(self.value("--mode"))?,
                }
            }
            "--message" | "--thread" => {
                let mailbox = self.mailbox()?;
                let id = self.message_id(1)?;
                self.exactly(2, "a mailbox and a message id")?;
                if name == "--thread" {
                    Command::Thread { mailbox, id }
                } else {
                    let max_chars = self
                        .number("--max-chars", MESSAGE_MIN_CHARS, MESSAGE_MAX_CHARS)?
                        .unwrap_or(MESSAGE_MAX_CHARS);
                    Command::Message {
                        mailbox,
                        id,
                        max_chars,
                    }
                }
            }
            "--labels" | "--tags-and-folders" => {
                let mailbox = self.mailbox()?;
                self.exactly(1, "a mailbox only")?;
                if name == "--labels" {
                    Command::Labels { mailbox }
                } else {
                    Command::TagsAndFolders { mailbox }
                }
            }
            "--stats" => {
                let mailbox = self.mailbox()?;
                let query = self.query_from(1)?;
                let group_by = match self.value("--group-by") {
                    Some(value) => group_by_of(value).ok_or_else(|| {
                        usage(format!(
                            "--group-by accepts sender, domain, month, label or weekday (got {})",
                            shown(value)
                        ))
                    })?,
                    None => {
                        return Err(usage(
                            "--stats needs --group-by sender, domain, month, label or weekday",
                        ));
                    }
                };
                let limit = self.limit(1, MAX_STATS_LIMIT, DEFAULT_STATS_LIMIT)?;
                Command::Stats {
                    mailbox,
                    query,
                    group_by,
                    limit,
                }
            }
            "--people" => {
                let mailbox = self.mailbox()?;
                self.exactly(1, "a mailbox only")?;
                let query = match self.value("--query") {
                    Some(text) if text.chars().count() > PEOPLE_MAX_QUERY_CHARS => {
                        return Err(usage(format!(
                            "--query must have at most {PEOPLE_MAX_QUERY_CHARS} characters with \
                             --people"
                        )));
                    }
                    other => other.map(str::to_string),
                };
                let sort = match self.value("--sort") {
                    None => None,
                    Some(value) => Some(people_sort_of(value).ok_or_else(|| {
                        usage(format!(
                            "--sort accepts {} with --people (got {})",
                            PEOPLE_SORTS.join(", "),
                            shown(value)
                        ))
                    })?),
                };
                let order = match self.value("--order") {
                    None => None,
                    Some(value) => Some(people_order_of(value).ok_or_else(|| {
                        usage(format!(
                            "--order accepts asc or desc (got {})",
                            shown(value)
                        ))
                    })?),
                };
                let offset = self
                    .number("--offset", 0, PEOPLE_MAX_OFFSET)?
                    .map_or(0, |n| usize::try_from(n).unwrap_or(0));
                Command::People {
                    mailbox,
                    query,
                    sort,
                    order,
                    offset,
                    limit: self.limit(1, MAX_PEOPLE_LIMIT, DEFAULT_PEOPLE_LIMIT)?,
                }
            }
            "--similar" => {
                let mailbox = self.mailbox()?;
                let id = self.message_id(1)?;
                self.exactly(2, "a mailbox and a message id")?;
                let default = usize::try_from(SIMILAR_DEFAULT_LIMIT).unwrap_or(10);
                Command::Similar {
                    mailbox,
                    id,
                    limit: self.limit(1, MAX_SIMILAR_LIMIT, default)?,
                }
            }
            "--attachment-text" => {
                let mailbox = self.mailbox()?;
                let id = self.message_id(1)?;
                let index = self.attachment_index(2)?;
                self.exactly(3, "a mailbox, a message id and an attachment index")?;
                let max_chars = self
                    .number("--max-chars", ATTACHMENT_MIN_CHARS, ATTACHMENT_MAX_CHARS)?
                    .unwrap_or(ATTACHMENT_DEFAULT_CHARS);
                Command::AttachmentText {
                    mailbox,
                    id,
                    index,
                    max_chars,
                }
            }
            "--export" => {
                let mailbox = self.mailbox()?;
                self.exactly(
                    1,
                    "a mailbox only (pass the messages with --query, --ids or --folder)",
                )?;
                let selection = self.selection(MAX_EXPORT_MESSAGES)?;
                let format = self.format()?;
                let out = self.out_folder()?;
                Command::Export {
                    mailbox,
                    selection,
                    format,
                    out,
                    file_name: self.export_file_name(format)?,
                    overwrite: self.flag("--overwrite"),
                }
            }
            "--count" => {
                let mailbox = self.mailbox()?;
                Command::Read(ReadCmd::Count {
                    mailbox,
                    query: self.query_from(1)?,
                })
            }
            "--raw" => {
                let mailbox = self.mailbox()?;
                let id = self.message_id(1)?;
                self.exactly(2, "a mailbox and a message id")?;
                let out = match self.value("--out") {
                    None => None,
                    Some("-") => return Err(out_dash()),
                    Some("") => return Err(usage("--out needs a file path")),
                    Some(file) => Some(PathBuf::from(file)),
                };
                let overwrite = self.flag("--overwrite");
                if overwrite && out.is_none() {
                    return Err(usage(
                        "--overwrite only applies with --out FILE (without --out the message \
                         goes to standard output)",
                    ));
                }
                Command::Read(ReadCmd::Raw {
                    mailbox,
                    id,
                    out,
                    overwrite,
                })
            }
            "--save-attachment" => {
                let mailbox = self.mailbox()?;
                let id = self.message_id(1)?;
                let index = self.attachment_index(2)?;
                self.exactly(3, "a mailbox, a message id and an attachment index")?;
                let out = match self.value("--out") {
                    Some("-") => OutTarget::Stdout,
                    Some(dir) if !dir.is_empty() => OutTarget::Dir(PathBuf::from(dir)),
                    _ => {
                        return Err(usage(
                            "--save-attachment needs --out <folder>, or --out - to write the \
                             attachment to standard output",
                        ));
                    }
                };
                let file_name = self
                    .value("--file-name")
                    .map(attachment_file_name)
                    .transpose()?;
                let overwrite = self.flag("--overwrite");
                if out == OutTarget::Stdout {
                    if file_name.is_some() || overwrite {
                        return Err(usage(
                            "--file-name and --overwrite only apply with --out <folder>",
                        ));
                    }
                    if self.flag("--json") {
                        return Err(usage(
                            "--json cannot be combined with --out -: the attachment itself is \
                             written to standard output",
                        ));
                    }
                }
                Command::Read(ReadCmd::SaveAttachment {
                    mailbox,
                    id,
                    index,
                    out,
                    file_name,
                    overwrite,
                })
            }
            "--suggest-senders" => {
                let mailbox = self.mailbox()?;
                let prefix = self.required(
                    1,
                    "a prefix after the mailbox: the start of a sender name or address",
                )?;
                self.exactly(2, "a mailbox and a prefix")?;
                Command::Read(ReadCmd::SuggestSenders { mailbox, prefix })
            }
            "--list-archive" => {
                let path = match self.positionals.first() {
                    Some(path) if !path.is_empty() => PathBuf::from(path),
                    _ => return Err(usage("--list-archive needs the path of a zip archive")),
                };
                self.exactly(1, "one zip archive")?;
                Command::Read(ReadCmd::ListArchive { path })
            }
            "--index" => {
                let paths = self.paths()?;
                let entry = self.entry(&paths)?;
                Command::Mailboxes(MailboxesCmd::Index {
                    paths,
                    entry,
                    embed: !self.flag("--no-embed"),
                })
            }
            "--update" => Command::Mailboxes(MailboxesCmd::Update {
                mailboxes: self.mailboxes(false)?,
                embed: !self.flag("--no-embed"),
            }),
            "--reindex" => Command::Mailboxes(MailboxesCmd::Reindex {
                mailboxes: self.mailboxes(true)?,
                embed: !self.flag("--no-embed"),
            }),
            "--remove" => Command::Mailboxes(MailboxesCmd::Remove {
                mailboxes: self.mailboxes(true)?,
                yes: self.flag("--yes"),
            }),
            "--embed" => Command::Mailboxes(MailboxesCmd::Embed {
                mailboxes: self.mailboxes(false)?,
            }),
            "--extract" => {
                let paths = self.paths()?;
                let entry = self.entry(&paths)?;
                let out = self.out_folder()?;
                let format = self.format()?;
                let work_dir = match self.value("--work-dir") {
                    None => None,
                    Some("") => {
                        return Err(usage("--work-dir needs a folder"));
                    }
                    Some(dir) => Some(PathBuf::from(dir)),
                };
                Command::Extract(ExtractCmd {
                    paths,
                    entry,
                    query: self.query_option()?.unwrap_or_default(),
                    out,
                    format,
                    file_name: self.export_file_name(format)?,
                    overwrite: self.flag("--overwrite"),
                    work_dir,
                })
            }
            "--create-tag" => {
                let mailbox = self.mailbox()?;
                let tag = self.required(1, "a tag name after the mailbox")?;
                self.exactly(2, "a mailbox and a tag name")?;
                Command::Annotate(AnnotateCmd::CreateTag {
                    mailbox,
                    name: tag,
                    color: self.color()?,
                })
            }
            "--update-tag" => {
                let mailbox = self.mailbox()?;
                let tag = self.reference(1, "a tag after the mailbox: its id or its name")?;
                self.exactly(2, "a mailbox and a tag")?;
                let new_name = self.value("--name").map(str::to_string);
                let color = self.color()?;
                if new_name.is_none() && color.is_none() {
                    return Err(usage(
                        "--update-tag needs --name NAME, --color COLOR or both",
                    ));
                }
                Command::Annotate(AnnotateCmd::UpdateTag {
                    mailbox,
                    tag,
                    name: new_name,
                    color,
                })
            }
            "--delete-tag" => {
                let mailbox = self.mailbox()?;
                let tag = self.reference(1, "a tag after the mailbox: its id or its name")?;
                self.exactly(2, "a mailbox and a tag")?;
                Command::Annotate(AnnotateCmd::DeleteTag {
                    mailbox,
                    tag,
                    yes: self.flag("--yes"),
                })
            }
            "--add-tag" | "--remove-tag" => {
                let mailbox = self.mailbox()?;
                let tags = self.references_from(1, "a tag")?;
                if tags.is_empty() {
                    return Err(usage(format!(
                        "{name} needs at least one tag after the mailbox: its id or its name"
                    )));
                }
                let selection = self.selection(MAX_BULK_IDS)?;
                let dry_run = self.flag("--dry-run");
                Command::Annotate(if name == "--add-tag" {
                    AnnotateCmd::AddTag {
                        mailbox,
                        tags,
                        selection,
                        dry_run,
                    }
                } else {
                    AnnotateCmd::RemoveTag {
                        mailbox,
                        tags,
                        selection,
                        dry_run,
                    }
                })
            }
            "--create-folder" => {
                let mailbox = self.mailbox()?;
                let folder = self.required(1, "a folder name after the mailbox")?;
                self.exactly(2, "a mailbox and a folder name")?;
                Command::Annotate(AnnotateCmd::CreateFolder {
                    mailbox,
                    name: folder,
                    query: self.query_option()?,
                })
            }
            "--create-dynamic-folder" => {
                let mailbox = self.mailbox()?;
                let folder = self.required(1, "a folder name after the mailbox")?;
                self.exactly(2, "a mailbox and a folder name")?;
                Command::Annotate(AnnotateCmd::CreateDynamicFolder {
                    mailbox,
                    name: folder,
                    query: self.required_query("the search the folder follows")?,
                })
            }
            "--rename-folder" => {
                let mailbox = self.mailbox()?;
                let folder = self.reference(1, "a folder after the mailbox: its id or its name")?;
                let new_name = self.required(2, "the new name after the folder")?;
                self.exactly(3, "a mailbox, a folder and its new name")?;
                Command::Annotate(AnnotateCmd::RenameFolder {
                    mailbox,
                    folder,
                    name: new_name,
                })
            }
            "--delete-folder" => {
                let mailbox = self.mailbox()?;
                let folder = self.reference(1, "a folder after the mailbox: its id or its name")?;
                self.exactly(2, "a mailbox and a folder")?;
                Command::Annotate(AnnotateCmd::DeleteFolder {
                    mailbox,
                    folder,
                    yes: self.flag("--yes"),
                })
            }
            "--add-to-folder" | "--remove-from-folder" => {
                let mailbox = self.mailbox()?;
                let folder = self.reference(1, "a folder after the mailbox: its id or its name")?;
                self.exactly(
                    2,
                    "a mailbox and a folder (pass the messages with --query, --ids or --folder)",
                )?;
                let selection = self.selection(MAX_BULK_IDS)?;
                let dry_run = self.flag("--dry-run");
                Command::Annotate(if name == "--add-to-folder" {
                    AnnotateCmd::AddToFolder {
                        mailbox,
                        folder,
                        selection,
                        dry_run,
                    }
                } else {
                    AnnotateCmd::RemoveFromFolder {
                        mailbox,
                        folder,
                        selection,
                        dry_run,
                    }
                })
            }
            "--set-folder-query" => {
                let mailbox = self.mailbox()?;
                let folder = self.reference(1, "a folder after the mailbox: its id or its name")?;
                self.exactly(2, "a mailbox and a folder")?;
                Command::Annotate(AnnotateCmd::SetFolderQuery {
                    mailbox,
                    folder,
                    query: self.required_query("the new search of the folder")?,
                })
            }
            "--refresh-folders" => {
                let mailbox = self.mailbox()?;
                Command::Annotate(AnnotateCmd::RefreshFolders {
                    mailbox,
                    folders: self.references_from(1, "a folder")?,
                })
            }
            "--paths" | "--settings" | "--mcp-config" | "--model-status" => {
                self.exactly(0, "no argument")?;
                Command::Admin(match name {
                    "--paths" => AdminCmd::Paths,
                    "--settings" => AdminCmd::Settings,
                    "--mcp-config" => AdminCmd::McpConfig,
                    _ => AdminCmd::ModelStatus,
                })
            }
            "--set-settings" => {
                self.exactly(0, "only options")?;
                Command::Admin(AdminCmd::SetSettings {
                    change: self.settings_change()?,
                    yes: self.flag("--yes"),
                })
            }
            "--share" | "--unshare" => {
                let mailboxes = self.mailboxes(true)?;
                Command::Admin(if name == "--share" {
                    AdminCmd::Share { mailboxes }
                } else {
                    AdminCmd::Unshare { mailboxes }
                })
            }
            "--regenerate-mcp-token" => {
                self.exactly(0, "no argument")?;
                Command::Admin(AdminCmd::RegenerateMcpToken {
                    yes: self.flag("--yes"),
                })
            }
            "--install-model" => {
                self.exactly(0, "no argument")?;
                Command::Admin(AdminCmd::InstallModel {
                    allow_fallback: self.flag("--allow-fallback"),
                    embed: !self.flag("--no-embed"),
                })
            }
            "--reinstall-model" => {
                self.exactly(0, "no argument")?;
                Command::Admin(AdminCmd::ReinstallModel {
                    embed: !self.flag("--no-embed"),
                })
            }
            "--uninstall-model" => {
                self.exactly(0, "no argument")?;
                Command::Admin(AdminCmd::UninstallModel {
                    yes: self.flag("--yes"),
                })
            }
            other => return Err(usage(format!("{other} is not available in this version"))),
        })
    }
}

/// `--out -` outside `--save-attachment`.
fn out_dash() -> UsageError {
    usage("--out - (standard output) only applies to --save-attachment")
}

/// `--sort` value.
fn sort_option(value: Option<&str>) -> Result<SortOrder, UsageError> {
    match value {
        None | Some("date_desc") => Ok(SortOrder::DateDesc),
        Some("date_asc") => Ok(SortOrder::DateAsc),
        Some("relevance") => Ok(SortOrder::Relevance),
        Some(other) => Err(usage(format!(
            "--sort accepts date_desc, date_asc or relevance (got {})",
            shown(other)
        ))),
    }
}

/// `--mode` value.
fn mode_option(value: Option<&str>) -> Result<SearchMode, UsageError> {
    match value {
        None => Ok(SearchMode::Keyword),
        Some(v) => SearchMode::parse(v).ok_or_else(|| {
            usage(format!(
                "--mode accepts keyword, semantic or hybrid (got {})",
                shown(v)
            ))
        }),
    }
}

/// `--ids 3,7,12`: 1 to `max` distinct message ids separated by commas.
fn id_list(value: &str, max: usize) -> Result<Vec<u64>, UsageError> {
    let mut ids: Vec<u64> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for part in value.split(',').map(str::trim) {
        let id = match part.parse::<u64>() {
            Ok(id) if !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()) => id,
            _ => {
                return Err(usage(format!(
                    "--ids takes message ids separated by commas, such as 3,7,12 (got {})",
                    shown(part)
                )));
            }
        };
        if seen.insert(id) {
            ids.push(id);
        }
        if ids.len() > max {
            return Err(usage(format!("--ids takes at most {max} message ids")));
        }
    }
    Ok(ids)
}

fn message_id(value: Option<&String>, name: &str) -> Result<u64, UsageError> {
    let Some(value) = value else {
        return Err(usage(format!(
            "{name} needs a message id after the mailbox (the ids are listed by --search)"
        )));
    };
    match value.parse::<u64>() {
        Ok(id) if value.bytes().all(|b| b.is_ascii_digit()) => Ok(id),
        _ => Err(usage(format!(
            "the message id must be a whole number listed by --search (got {})",
            shown(value)
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(rest: &[&str]) -> Option<Result<Invocation, UsageError>> {
        let argv: Vec<String> = std::iter::once("mbox-viewer")
            .chain(rest.iter().copied())
            .map(str::to_string)
            .collect();
        parse_args(&argv)
    }

    fn ok(rest: &[&str]) -> Invocation {
        match parse(rest) {
            Some(Ok(invocation)) => invocation,
            other => panic!("{rest:?}: {other:?}"),
        }
    }

    fn err(rest: &[&str]) -> String {
        match parse(rest) {
            Some(Err(UsageError(message))) => message,
            other => panic!("{rest:?}: usage error expected, got {other:?}"),
        }
    }

    fn command(rest: &[&str]) -> Command {
        ok(rest).command
    }

    #[test]
    fn app_starts_without_a_leading_double_dash_flag() {
        assert_eq!(parse(&[]), None);
        assert_eq!(parse(&["/tmp/a.mbox"]), None);
        assert_eq!(parse(&["/tmp/a.mbox", "--search", "x"]), None);
        assert_eq!(parse(&["-psn_0_12345"]), None);
        assert_eq!(parse(&["--mcp"]), None);
        assert_eq!(parse(&["--export-mcpb", "x.mcpb"]), None);
    }

    #[test]
    fn help_version_and_list() {
        assert_eq!(command(&["--help"]), Command::Help { topic: None });
        assert_eq!(command(&["--version"]), Command::Version);
        assert_eq!(command(&["--list-mailboxes"]), Command::ListMailboxes);
        assert!(!ok(&["--list-mailboxes"]).json);
        assert!(ok(&["--list-mailboxes", "--json"]).json);
        assert!(err(&["--help", "--json"]).contains("takes no option"));
        assert!(err(&["--version", "x"]).contains("takes no argument"));
        assert!(err(&["--list-mailboxes", "extra"]).contains("extra is not expected"));
    }

    #[test]
    fn search_defaults_and_options() {
        assert_eq!(
            command(&["--search", "inbox", "from:alice"]),
            Command::Search {
                mailbox: "inbox".into(),
                query: "from:alice".into(),
                limit: SEARCH_DEFAULT_LIMIT,
                offset: 0,
                sort: SortOrder::DateDesc,
                mode: SearchMode::Keyword,
            }
        );
        assert_eq!(
            command(&[
                "--search",
                "inbox",
                "--limit",
                "1000",
                "--offset=20",
                "--sort",
                "relevance",
                "a",
                "b"
            ]),
            Command::Search {
                mailbox: "inbox".into(),
                query: "a b".into(),
                limit: 1000,
                offset: 20,
                sort: SortOrder::Relevance,
                mode: SearchMode::Keyword,
            }
        );
        // No query: every message. A query starting with a single dash is a negation.
        let Command::Search { query, .. } = command(&["--search", "inbox"]) else {
            panic!()
        };
        assert_eq!(query, "");
        let Command::Search { query, .. } = command(&["--search", "inbox", "-is:read"]) else {
            panic!()
        };
        assert_eq!(query, "-is:read");
        // `--` ends the options.
        let Command::Search { query, .. } = command(&["--search", "inbox", "--", "--json"]) else {
            panic!()
        };
        assert_eq!(query, "--json");
        let Command::Search { sort, .. } = command(&["--search", "inbox", "--sort=date_asc"])
        else {
            panic!()
        };
        assert_eq!(sort, SortOrder::DateAsc);
        for (value, mode) in [
            ("keyword", SearchMode::Keyword),
            ("semantic", SearchMode::Semantic),
            ("hybrid", SearchMode::Hybrid),
        ] {
            let Command::Search { mode: got, .. } =
                command(&["--search", "inbox", "--mode", value, "facture"])
            else {
                panic!()
            };
            assert_eq!(got, mode);
        }
        let Command::SearchAll { mode, .. } = command(&["--search-all", "--mode=hybrid", "x"])
        else {
            panic!()
        };
        assert_eq!(mode, SearchMode::Hybrid);
        assert!(err(&["--search", "inbox", "--mode", "fuzzy"]).contains("--mode accepts"));
        assert!(!err(&["--message", "inbox", "1", "--mode", "hybrid"]).is_empty());
    }

    #[test]
    fn numeric_options_are_bounded() {
        for bad in ["0", "1001", "-1", "1.5", "ten", "", "+5"] {
            assert!(
                err(&["--search", "inbox", "--limit", bad]).contains("--limit must be"),
                "{bad}"
            );
        }
        assert!(err(&["--search", "inbox", "--offset", "10001"]).contains("from 0 to 10000"));
        assert!(
            err(&["--message", "inbox", "1", "--max-chars", "999"]).contains("from 1000 to 20000")
        );
        assert!(
            err(&["--message", "inbox", "1", "--max-chars", "20001"])
                .contains("from 1000 to 20000")
        );
        let Command::Message { max_chars, .. } = command(&["--message", "inbox", "1"]) else {
            panic!()
        };
        assert_eq!(max_chars, MESSAGE_MAX_CHARS);
        let Command::Message { max_chars, .. } =
            command(&["--message", "inbox", "1", "--max-chars=1000"])
        else {
            panic!()
        };
        assert_eq!(max_chars, 1000);
        assert!(err(&["--search", "inbox", "--sort", "size"]).contains("--sort accepts"));
    }

    #[test]
    fn message_and_thread_need_a_mailbox_and_an_id() {
        assert_eq!(
            command(&["--message", "inbox", "42", "--json"]),
            Command::Message {
                mailbox: "inbox".into(),
                id: 42,
                max_chars: MESSAGE_MAX_CHARS
            }
        );
        assert_eq!(
            command(&["--thread", "inbox", "7"]),
            Command::Thread {
                mailbox: "inbox".into(),
                id: 7
            }
        );
        assert!(err(&["--message"]).contains("needs a mailbox"));
        assert!(err(&["--message", "inbox"]).contains("needs a message id"));
        assert!(err(&["--thread", "inbox", "x"]).contains("whole number"));
        assert!(err(&["--thread", "inbox", "-1"]).contains("whole number"));
        assert!(err(&["--message", "inbox", "1", "2"]).contains("2 is not expected"));
        assert!(err(&["--message", "", "1"]).contains("empty"));
    }

    #[test]
    fn labels_and_tags_take_a_mailbox_only() {
        assert_eq!(
            command(&["--labels", "inbox"]),
            Command::Labels {
                mailbox: "inbox".into()
            }
        );
        assert_eq!(
            command(&["--tags-and-folders", "inbox", "--json"]),
            Command::TagsAndFolders {
                mailbox: "inbox".into()
            }
        );
        assert!(err(&["--labels"]).contains("needs a mailbox"));
        assert!(err(&["--labels", "a", "b"]).contains("b is not expected"));
    }

    #[test]
    fn unknown_misplaced_duplicate_and_combined_flags_are_usage_errors() {
        assert!(err(&["--bogus"]).contains("unknown command --bogus"));
        assert!(err(&["--json", "--list-mailboxes"]).contains("must come first"));
        assert!(err(&["--limit=5", "--search", "x"]).contains("must come first"));
        assert!(err(&["--list-mailboxes", "--verbose"]).contains("unknown option --verbose"));
        assert!(err(&["--list-mailboxes", "--json", "--json"]).contains("twice"));
        assert!(err(&["--search", "x", "--limit", "5", "--limit", "6"]).contains("twice"));
        assert!(err(&["--search", "x", "--limit"]).contains("needs a value"));
        assert!(err(&["--list-mailboxes", "--search", "x"]).contains("cannot be combined"));
        assert!(err(&["--labels", "x", "--limit", "5"]).contains("only applies to --search"));
        assert!(
            err(&["--search", "x", "--max-chars", "1000"]).contains("only applies to --message")
        );
        assert!(err(&["--search", "x", "--overwrite"]).contains(
            "--overwrite only applies to --raw, --save-attachment, --export and --extract"
        ));
        // Arguments are shown bounded and without control characters.
        let message = err(&[&format!("--{}\u{1b}[31m", "x".repeat(100))]);
        assert!(!message.contains('\u{1b}'));
        assert!(message.chars().count() < 100);
        // Bidi overrides, isolates and zero-width characters are replaced too.
        let message = err(&["--bogus\u{202E}gpj.exe\u{2066}\u{200B}x"]);
        for c in ['\u{202E}', '\u{2066}', '\u{200B}'] {
            assert!(!message.contains(c), "{c:?} in {message}");
        }
        assert!(message.contains("--bogus?gpj.exe??x"), "{message}");
    }

    #[test]
    fn people_options_are_parsed_and_checked() {
        assert_eq!(
            command(&["--people", "inbox"]),
            Command::People {
                mailbox: "inbox".into(),
                query: None,
                sort: None,
                order: None,
                offset: 0,
                limit: DEFAULT_PEOPLE_LIMIT,
            }
        );
        assert_eq!(
            command(&[
                "--people",
                "inbox",
                "--query",
                "alice",
                "--sort=last",
                "--order",
                "asc",
                "--offset",
                "100000",
                "--limit",
                "1000",
            ]),
            Command::People {
                mailbox: "inbox".into(),
                query: Some("alice".into()),
                sort: Some(PeopleSort::Last),
                order: Some(PeopleOrder::Asc),
                offset: 100_000,
                limit: 1000,
            }
        );
        for value in PEOPLE_SORTS {
            assert!(people_sort_of(value).is_some(), "{value}");
        }
        assert!(err(&["--people", "inbox", "--sort", "relevance"]).contains("--sort accepts"));
        assert!(err(&["--people", "inbox", "--order", "up"]).contains("--order accepts asc"));
        assert!(err(&["--people", "inbox", "--limit", "1001"]).contains("from 1 to 1000"));
        assert!(err(&["--people", "inbox", "--offset", "100001"]).contains("from 0 to 100000"));
        assert!(err(&["--people", "inbox", "--query", &"q".repeat(201)]).contains("at most 200"));
        assert!(err(&["--people", "inbox", "x"]).contains("not expected"));
        assert!(err(&["--people"]).contains("needs a mailbox"));
        assert!(err(&["--search", "inbox", "--order", "asc"]).contains("only applies to --people"));
        // --sort keeps the values of the search commands there.
        assert!(err(&["--search", "inbox", "--sort", "name"]).contains("--sort accepts date_desc"));
    }

    #[test]
    fn stats_similar_and_attachment_text() {
        assert_eq!(
            command(&[
                "--stats",
                "inbox",
                "from:alice",
                "after:2024/01/01",
                "--group-by",
                "month"
            ]),
            Command::Stats {
                mailbox: "inbox".into(),
                query: "from:alice after:2024/01/01".into(),
                group_by: GroupBy::Month,
                limit: DEFAULT_STATS_LIMIT,
            }
        );
        let Command::Stats { limit, query, .. } =
            command(&["--stats", "inbox", "--group-by=sender", "--limit", "100"])
        else {
            panic!()
        };
        assert_eq!((limit, query.as_str()), (100, ""));
        assert!(err(&["--stats", "inbox"]).contains("needs --group-by"));
        assert!(err(&["--stats", "inbox", "--group-by", "subject"]).contains("--group-by accepts"));
        assert!(
            err(&["--stats", "inbox", "--group-by", "label", "--limit", "101"])
                .contains("from 1 to 100")
        );
        assert_eq!(
            command(&["--similar", "inbox", "4"]),
            Command::Similar {
                mailbox: "inbox".into(),
                id: 4,
                limit: 10
            }
        );
        assert!(err(&["--similar", "inbox", "4", "--limit", "51"]).contains("from 1 to 50"));
        assert!(err(&["--similar", "inbox"]).contains("needs a message id"));
        assert_eq!(
            command(&[
                "--attachment-text",
                "inbox",
                "4",
                "1",
                "--max-chars",
                "200000"
            ]),
            Command::AttachmentText {
                mailbox: "inbox".into(),
                id: 4,
                index: 1,
                max_chars: 200_000
            }
        );
        let Command::AttachmentText { max_chars, .. } =
            command(&["--attachment-text", "inbox", "4", "0"])
        else {
            panic!()
        };
        assert_eq!(max_chars, ATTACHMENT_DEFAULT_CHARS);
        assert!(err(&["--attachment-text", "inbox", "4"]).contains("needs an attachment index"));
        assert!(
            err(&["--attachment-text", "inbox", "4", "x"]).contains("attachment index must be")
        );
        assert!(err(&["--attachment-text", "inbox", "4", "0", "9"]).contains("9 is not expected"));
        assert!(
            err(&[
                "--attachment-text",
                "inbox",
                "4",
                "0",
                "--max-chars",
                "200001"
            ])
            .contains("from 1000 to 200000")
        );
    }

    #[test]
    fn export_and_search_all() {
        assert_eq!(
            command(&[
                "--export",
                "inbox",
                "--ids",
                "3, 7,3",
                "--out",
                "/tmp/x",
                "--format",
                "eml_zip",
                "--overwrite"
            ]),
            Command::Export {
                mailbox: "inbox".into(),
                selection: BulkSelection::Ids(vec![3, 7]),
                format: ExportFormat::EmlZip,
                out: PathBuf::from("/tmp/x"),
                file_name: None,
                overwrite: true,
            }
        );
        assert_eq!(
            command(&[
                "--export",
                "inbox",
                "--query=",
                "--out=/tmp/x",
                "--file-name",
                "all"
            ]),
            Command::Export {
                mailbox: "inbox".into(),
                selection: BulkSelection::Query(String::new()),
                format: ExportFormat::Mbox,
                out: PathBuf::from("/tmp/x"),
                file_name: Some("all".into()),
                overwrite: false,
            }
        );
        assert!(err(&["--export", "inbox", "--out", "/tmp/x"]).contains("needs --query"));
        assert!(
            err(&[
                "--export", "inbox", "--query", "a", "--ids", "1", "--out", "/tmp/x"
            ])
            .contains("only one of --query, --ids and --folder")
        );
        assert!(
            err(&[
                "--export", "inbox", "--folder", "Later", "--ids", "1", "--out", "/tmp/x"
            ])
            .contains("only one of")
        );
        assert!(err(&["--export", "inbox", "--folder=", "--out", "/tmp/x"]).contains("--folder"));
        assert_eq!(
            command(&["--export", "inbox", "--folder", "Kept news", "--out=/tmp/x"]),
            Command::Export {
                mailbox: "inbox".into(),
                selection: BulkSelection::Folder("Kept news".into()),
                format: ExportFormat::Mbox,
                out: PathBuf::from("/tmp/x"),
                file_name: None,
                overwrite: false,
            }
        );
        assert!(
            err(&["--search", "inbox", "--folder", "x"])
                .contains("--folder only applies to --export, --add-tag")
        );
        assert!(err(&["--export", "inbox", "--ids", "1"]).contains("needs --out"));
        assert!(
            err(&["--export", "inbox", "--ids", "1,,2", "--out", "/tmp/x"])
                .contains("separated by commas")
        );
        assert!(
            err(&[
                "--export", "inbox", "--ids", "1", "--out", "/tmp/x", "--format", "pdf"
            ])
            .contains("mbox or eml_zip")
        );
        assert!(
            err(&[
                "--export", "inbox", "extra", "--ids", "1", "--out", "/tmp/x"
            ])
            .contains("extra is not expected")
        );
        assert!(
            err(&[
                "--export",
                "inbox",
                "--ids",
                "1",
                "--out",
                "/tmp/x",
                "--overwrite",
                "--overwrite"
            ])
            .contains("twice")
        );
        assert_eq!(
            command(&[
                "--search-all",
                "kayak",
                "trip",
                "--sort",
                "relevance",
                "--limit",
                "5"
            ]),
            Command::SearchAll {
                query: "kayak trip".into(),
                limit: 5,
                offset: 0,
                sort: SortOrder::Relevance,
                mode: SearchMode::Keyword,
            }
        );
        let Command::SearchAll { query, limit, .. } = command(&["--search-all"]) else {
            panic!()
        };
        assert_eq!((query.as_str(), limit), ("", SEARCH_DEFAULT_LIMIT));
        assert!(
            err(&["--search-all", "x", "--group-by", "sender"]).contains("only applies to --stats")
        );
    }

    #[test]
    fn the_query_shares_the_bound_of_the_mcp_tool() {
        let long = "a".repeat(MAX_QUERY_CHARS + 1);
        assert!(err(&["--search", "inbox", &long]).contains("at most 2000 characters"));
        let words = ["x"; 1001];
        let mut argv = vec!["--search", "inbox"];
        argv.extend(words);
        assert!(
            err(&argv).contains("at most 2000 characters"),
            "joined with spaces: 2001"
        );
        let fits = "é".repeat(MAX_QUERY_CHARS);
        let Command::Search { query, .. } = command(&["--search", "inbox", &fits]) else {
            panic!()
        };
        assert_eq!(query.chars().count(), MAX_QUERY_CHARS);
    }

    fn os(args: &[&str]) -> Vec<std::ffi::OsString> {
        std::iter::once("mbox-viewer")
            .chain(args.iter().copied())
            .map(Into::into)
            .collect()
    }

    #[test]
    fn process_arguments_dispatch_from_the_first_argument_only() {
        assert_eq!(process_args(os(&[])), ProcessArgs::App);
        assert_eq!(
            process_args(os(&["/tmp/a.mbox", "--search"])),
            ProcessArgs::App
        );
        assert_eq!(process_args(os(&["-psn_0_1"])), ProcessArgs::App);
        assert_eq!(
            process_args(os(&["--search", "inbox", "x"])),
            ProcessArgs::Command(
                ["mbox-viewer", "--search", "inbox", "x"]
                    .map(String::from)
                    .to_vec()
            )
        );
    }

    #[cfg(unix)]
    #[test]
    fn non_unicode_arguments_never_panic() {
        use std::os::unix::ffi::OsStringExt;
        let latin1 = || std::ffi::OsString::from_vec(b"caf\xe9.mbox".to_vec());
        // A file name in a legacy encoding (Linux file association, %F) starts the app.
        let mut argv = os(&[]);
        argv.push(latin1());
        assert_eq!(process_args(argv), ProcessArgs::App);
        let mut argv = os(&["/tmp/a.mbox"]);
        argv.push(latin1());
        assert_eq!(process_args(argv), ProcessArgs::App);
        // After a command flag, it is an error of that command, not a panic.
        let mut argv = os(&["--search", "inbox"]);
        argv.push(latin1());
        assert_eq!(
            process_args(argv),
            ProcessArgs::NotUnicode {
                flag: "--search".into()
            }
        );
        let mut argv = os(&["--export-mcpb"]);
        argv.push(latin1());
        assert_eq!(
            process_args(argv),
            ProcessArgs::NotUnicode {
                flag: "--export-mcpb".into()
            }
        );
    }

    #[test]
    fn data_dir_override_exists_in_debug_builds_only() {
        let parsed = parse(&["--list-mailboxes", "--data-dir", "/tmp/d"]);
        if cfg!(debug_assertions) {
            assert_eq!(
                parsed,
                Some(Ok(Invocation {
                    command: Command::ListMailboxes,
                    json: false,
                    data_dir: Some("/tmp/d".into()),
                    progress: Progress::Text,
                    wait: None,
                }))
            );
        } else {
            assert!(matches!(parsed, Some(Err(_))));
        }
    }

    fn strings(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    /// A valid command line of every command of the table.
    fn sample(flag: &str) -> Vec<&'static str> {
        match flag {
            "--help" => vec!["--help"],
            "--version" => vec!["--version"],
            "--list-mailboxes" => vec!["--list-mailboxes"],
            "--search" => vec!["--search", "inbox", "x"],
            "--search-all" => vec!["--search-all", "x"],
            "--count" => vec!["--count", "inbox", "from:bank"],
            "--message" => vec!["--message", "inbox", "1"],
            "--thread" => vec!["--thread", "inbox", "1"],
            "--raw" => vec!["--raw", "inbox", "1"],
            "--attachment-text" => vec!["--attachment-text", "inbox", "1", "0"],
            "--save-attachment" => vec!["--save-attachment", "inbox", "1", "0", "--out", "-"],
            "--similar" => vec!["--similar", "inbox", "1"],
            "--stats" => vec!["--stats", "inbox", "--group-by", "month"],
            "--people" => vec!["--people", "inbox"],
            "--labels" => vec!["--labels", "inbox"],
            "--suggest-senders" => vec!["--suggest-senders", "inbox", "al"],
            "--list-archive" => vec!["--list-archive", "takeout.zip"],
            "--index" => vec!["--index", "a.mbox"],
            "--update" => vec!["--update"],
            "--reindex" => vec!["--reindex", "inbox"],
            "--remove" => vec!["--remove", "inbox", "--yes"],
            "--embed" => vec!["--embed"],
            "--export" => vec!["--export", "inbox", "--query", "", "--out", "/tmp"],
            "--extract" => vec!["--extract", "a.zip", "--out", "/tmp"],
            "--tags-and-folders" => vec!["--tags-and-folders", "inbox"],
            "--create-tag" => vec!["--create-tag", "inbox", "urgent"],
            "--update-tag" => vec!["--update-tag", "inbox", "urgent", "--color", "red"],
            "--delete-tag" => vec!["--delete-tag", "inbox", "urgent", "--yes"],
            "--add-tag" => vec!["--add-tag", "inbox", "urgent", "--ids", "1"],
            "--remove-tag" => vec!["--remove-tag", "inbox", "urgent", "--ids", "1"],
            "--create-folder" => vec!["--create-folder", "inbox", "Later"],
            "--create-dynamic-folder" => {
                vec![
                    "--create-dynamic-folder",
                    "inbox",
                    "Bank",
                    "--query",
                    "from:bank",
                ]
            }
            "--rename-folder" => vec!["--rename-folder", "inbox", "Later", "Soon"],
            "--delete-folder" => vec!["--delete-folder", "inbox", "Later", "--yes"],
            "--add-to-folder" => vec!["--add-to-folder", "inbox", "Later", "--ids", "1"],
            "--remove-from-folder" => {
                vec!["--remove-from-folder", "inbox", "Later", "--ids", "1"]
            }
            "--set-folder-query" => vec!["--set-folder-query", "inbox", "Bank", "--query", "x"],
            "--refresh-folders" => vec!["--refresh-folders", "inbox"],
            "--paths" => vec!["--paths"],
            "--settings" => vec!["--settings"],
            "--set-settings" => vec!["--set-settings", "--mcp", "on"],
            "--share" => vec!["--share", "inbox"],
            "--unshare" => vec!["--unshare", "inbox"],
            "--regenerate-mcp-token" => vec!["--regenerate-mcp-token", "--yes"],
            "--mcp-config" => vec!["--mcp-config"],
            "--model-status" => vec!["--model-status"],
            "--install-model" => vec!["--install-model"],
            "--reinstall-model" => vec!["--reinstall-model"],
            "--uninstall-model" => vec!["--uninstall-model", "--yes"],
            other => panic!("no sample for {other}"),
        }
    }

    #[test]
    fn every_command_of_the_table_parses_to_its_own_flag() {
        for command_spec in spec::COMMANDS {
            let invocation = ok(&sample(command_spec.flag));
            assert_eq!(invocation.command.flag(), command_spec.flag);
            assert_eq!(invocation.progress, Progress::Text);
            assert_eq!(invocation.wait, None);
            // Every accepted option is refused by a command that does not list it.
            for option in spec::OPTIONS {
                if command_spec.options.contains(&option.name) {
                    continue;
                }
                let mut argv = sample(command_spec.flag);
                argv.push(option.name);
                if option.value.is_some() {
                    argv.push("x");
                }
                let message = err(&argv);
                assert!(
                    message.contains("only applies to") || message.contains("takes no"),
                    "{argv:?}: {message}"
                );
            }
        }
    }

    #[test]
    fn help_takes_an_optional_command_with_or_without_its_dashes() {
        assert_eq!(
            command(&["--help", "--index"]),
            Command::Help {
                topic: Some("--index".into())
            }
        );
        assert_eq!(
            command(&["--help", "add-tag"]),
            Command::Help {
                topic: Some("--add-tag".into())
            }
        );
        assert_eq!(
            command(&["--help", "help"]),
            Command::Help {
                topic: Some("--help".into())
            }
        );
        assert!(err(&["--help", "bogus"]).contains("unknown command bogus"));
        assert!(err(&["--help", "--bogus"]).contains("unknown command --bogus"));
        assert!(err(&["--help", "index", "update"]).contains("update is not expected"));
        assert!(err(&["--help", "--data-dir", "/tmp"]).contains("takes no option"));
        assert!(err(&["--help", "index", "--json"]).contains("takes no option"));
        assert!(!ok(&["--help", "index"]).json);
        assert!(err(&["--version", "--json"]).contains("--version takes no argument"));
    }

    #[test]
    fn read_commands() {
        assert_eq!(
            command(&["--count", "inbox", "from:bank", "has:attachment", "--json"]),
            Command::Read(ReadCmd::Count {
                mailbox: "inbox".into(),
                query: "from:bank has:attachment".into()
            })
        );
        assert!(err(&["--count"]).contains("needs a mailbox"));
        assert_eq!(
            command(&["--raw", "inbox", "7", "--out", "/tmp/m.eml", "--overwrite"]),
            Command::Read(ReadCmd::Raw {
                mailbox: "inbox".into(),
                id: 7,
                out: Some("/tmp/m.eml".into()),
                overwrite: true
            })
        );
        assert!(err(&["--raw", "inbox"]).contains("needs a message id"));
        assert!(err(&["--raw", "inbox", "7", "8"]).contains("8 is not expected"));
        assert!(
            err(&["--raw", "inbox", "7", "--out", "-"])
                .contains("only applies to --save-attachment")
        );
        assert!(err(&["--raw", "inbox", "7", "--overwrite"]).contains("only applies with --out"));
        assert_eq!(
            command(&[
                "--save-attachment",
                "inbox",
                "7",
                "1",
                "--out",
                "/tmp",
                "--file-name",
                "plan.pdf",
                "--overwrite"
            ]),
            Command::Read(ReadCmd::SaveAttachment {
                mailbox: "inbox".into(),
                id: 7,
                index: 1,
                out: OutTarget::Dir("/tmp".into()),
                file_name: Some("plan.pdf".into()),
                overwrite: true
            })
        );
        let Command::Read(ReadCmd::SaveAttachment { out, .. }) =
            command(&["--save-attachment", "inbox", "7", "1", "--out=-"])
        else {
            panic!()
        };
        assert_eq!(out, OutTarget::Stdout);
        assert!(err(&["--save-attachment", "inbox", "7", "1"]).contains("needs --out"));
        assert!(err(&["--save-attachment", "inbox", "7"]).contains("attachment index"));
        assert!(
            err(&[
                "--save-attachment",
                "inbox",
                "7",
                "1",
                "--out",
                "-",
                "--json"
            ])
            .contains("--json cannot be combined with --out -")
        );
        assert!(
            err(&[
                "--save-attachment",
                "inbox",
                "7",
                "1",
                "--out",
                "-",
                "--overwrite"
            ])
            .contains("only apply with --out <folder>")
        );
        for bad in ["../x", "a/b", ".hidden", "a\\b"] {
            assert!(
                err(&[
                    "--save-attachment",
                    "inbox",
                    "7",
                    "1",
                    "--out",
                    "/tmp",
                    "--file-name",
                    bad
                ])
                .contains("--file-name"),
                "{bad}"
            );
        }
        assert_eq!(
            command(&["--suggest-senders", "inbox", "ali"]),
            Command::Read(ReadCmd::SuggestSenders {
                mailbox: "inbox".into(),
                prefix: "ali".into()
            })
        );
        assert!(err(&["--suggest-senders", "inbox"]).contains("needs a prefix"));
        assert!(err(&["--suggest-senders", "inbox", "a", "b"]).contains("b is not expected"));
        assert_eq!(
            command(&["--list-archive", "takeout.zip", "--json"]),
            Command::Read(ReadCmd::ListArchive {
                path: "takeout.zip".into()
            })
        );
        assert!(err(&["--list-archive"]).contains("needs the path of a zip"));
        assert!(err(&["--list-archive", "a.zip", "b.zip"]).contains("b.zip is not expected"));
    }

    #[test]
    fn mailbox_commands_and_global_job_options() {
        let invocation = ok(&[
            "--index",
            "takeout-001.zip",
            "--entry",
            "Takeout/Mail/All mail.mbox",
            "--no-embed",
            "--wait",
            "6h",
            "--progress=json",
        ]);
        assert_eq!(
            invocation.command,
            Command::Mailboxes(MailboxesCmd::Index {
                paths: vec!["takeout-001.zip".into()],
                entry: Some("Takeout/Mail/All mail.mbox".into()),
                embed: false
            })
        );
        assert_eq!(invocation.wait, Some(Duration::from_secs(6 * 3600)));
        assert_eq!(invocation.progress, Progress::Json);
        assert!(err(&["--index"]).contains("needs at least one path"));
        assert!(
            err(&["--index", "a.zip", "b.zip", "--entry", "x"])
                .contains("takes exactly one .zip path")
        );
        assert!(err(&["--index", "a.mbox", "--entry", "x"]).contains("exactly one .zip path"));
        assert_eq!(
            command(&["--update"]),
            Command::Mailboxes(MailboxesCmd::Update {
                mailboxes: vec![],
                embed: true
            })
        );
        assert_eq!(
            command(&["--reindex", "a", "b", "--no-embed"]),
            Command::Mailboxes(MailboxesCmd::Reindex {
                mailboxes: strings(&["a", "b"]),
                embed: false
            })
        );
        assert!(err(&["--reindex"]).contains("needs at least one mailbox"));
        assert!(err(&["--reindex", "a", ""]).contains("a mailbox argument is empty"));
        assert_eq!(
            command(&["--remove", "a"]),
            Command::Mailboxes(MailboxesCmd::Remove {
                mailboxes: strings(&["a"]),
                yes: false
            })
        );
        assert_eq!(
            command(&["--embed", "a"]),
            Command::Mailboxes(MailboxesCmd::Embed {
                mailboxes: strings(&["a"])
            })
        );
        assert!(err(&["--embed", "--no-embed"]).contains("--no-embed only applies to"));
        assert!(err(&["--remove", "a", "--yes", "--yes"]).contains("--yes is given twice"));
        assert!(err(&["--remove", "a", "--yes=1"]).contains("--yes takes no value"));
        // Progress and wait belong to the job commands only.
        assert!(err(&["--search", "inbox", "--wait", "1m"]).contains("--wait only applies to"));
        assert!(
            err(&["--extract", "a.zip", "--out", "/tmp", "--wait", "1m"])
                .contains("--wait only applies to")
        );
        assert!(
            err(&["--count", "inbox", "--progress", "none"]).contains("--progress only applies to")
        );
        assert!(
            err(&["--update", "--progress", "verbose"])
                .contains("--progress accepts text, json or none")
        );
        assert_eq!(
            ok(&["--update", "--progress", "none"]).progress,
            Progress::None
        );
        assert_eq!(
            ok(&["--update", "--progress", "text"]).progress,
            Progress::Text
        );
    }

    #[test]
    fn wait_durations_are_bounded() {
        for (value, seconds) in [
            ("1s", 1),
            ("30s", 30),
            ("90m", 5400),
            ("8h", 28_800),
            ("7d", 604_800),
            ("604800s", 604_800),
        ] {
            assert_eq!(
                ok(&["--update", "--wait", value]).wait,
                Some(Duration::from_secs(seconds)),
                "{value}"
            );
        }
        for bad in [
            "0s",
            "8d",
            "604801s",
            "10",
            "1.5h",
            "-1s",
            "s",
            "",
            "1w",
            "99999999999999999999d",
            "1 h",
            "1é",
        ] {
            assert!(
                err(&["--update", "--wait", bad]).contains("--wait takes a duration"),
                "{bad}"
            );
        }
    }

    #[test]
    fn extract() {
        assert_eq!(
            command(&[
                "--extract",
                "takeout-001.zip",
                "takeout-002.zip",
                "--query",
                "from:bank after:2024/01/01",
                "--out",
                "/tmp/out",
                "--format",
                "eml_zip",
                "--file-name",
                "bank",
                "--overwrite",
                "--work-dir",
                "/big",
            ]),
            Command::Extract(ExtractCmd {
                paths: vec!["takeout-001.zip".into(), "takeout-002.zip".into()],
                entry: None,
                query: "from:bank after:2024/01/01".into(),
                out: "/tmp/out".into(),
                format: ExportFormat::EmlZip,
                file_name: Some("bank".into()),
                overwrite: true,
                work_dir: Some("/big".into()),
            })
        );
        let Command::Extract(cmd) = command(&["--extract", "a.ZIP", "--out", "/o", "--entry", "e"])
        else {
            panic!()
        };
        assert_eq!((cmd.query.as_str(), cmd.entry.as_deref()), ("", Some("e")));
        assert!(err(&["--extract", "a.zip"]).contains("needs --out"));
        assert!(err(&["--extract", "--out", "/o"]).contains("needs at least one path"));
        assert!(
            err(&["--extract", "a.zip", "--out", "-"])
                .contains("only applies to --save-attachment")
        );
        assert!(
            err(&["--extract", "a.zip", "b.zip", "--out", "/o", "--entry", "e"])
                .contains("exactly one .zip")
        );
        assert!(
            err(&["--extract", "a.zip", "--out", "/o", "--file-name", "a/b"])
                .contains("--file-name: ")
        );
        assert!(
            err(&["--extract", "a.zip", "--out", "/o", "--work-dir="]).contains("--work-dir needs")
        );
        let long = "a".repeat(MAX_QUERY_CHARS + 1);
        assert!(
            err(&["--extract", "a.zip", "--out", "/o", "--query", &long]).contains("at most 2000")
        );
        assert!(
            err(&["--extract", "a.zip", "--out", "/o", "--ids", "1"])
                .contains("--ids only applies to")
        );
    }

    #[test]
    fn tag_commands() {
        assert_eq!(
            command(&["--create-tag", "All mail", "urgent", "--color", "Red"]),
            Command::Annotate(AnnotateCmd::CreateTag {
                mailbox: "All mail".into(),
                name: "urgent".into(),
                color: Some(0)
            })
        );
        for (value, index) in [
            ("rose", 15),
            ("0", 0),
            ("15", 15),
            ("sky", 9),
            (" teal ", 7),
        ] {
            let Command::Annotate(AnnotateCmd::CreateTag { color, .. }) =
                command(&["--create-tag", "m", "t", "--color", value])
            else {
                panic!()
            };
            assert_eq!(color, Some(index), "{value}");
        }
        for bad in ["16", "-1", "crimson", "", "1.0", "+3"] {
            assert!(
                err(&["--create-tag", "m", "t", "--color", bad])
                    .contains("--color takes a number from 0 to 15"),
                "{bad}"
            );
        }
        assert!(err(&["--create-tag", "m"]).contains("needs a tag name"));
        assert!(err(&["--create-tag", "m", "a", "b"]).contains("b is not expected"));
        assert_eq!(
            command(&["--update-tag", "m", "urgent", "--name", "later"]),
            Command::Annotate(AnnotateCmd::UpdateTag {
                mailbox: "m".into(),
                tag: "urgent".into(),
                name: Some("later".into()),
                color: None
            })
        );
        assert!(
            err(&["--update-tag", "m", "urgent"])
                .contains("needs --name NAME, --color COLOR or both")
        );
        assert!(err(&["--update-tag", "m", " ", "--name", "x"]).contains("empty"));
        assert_eq!(
            command(&["--delete-tag", "m", "urgent"]),
            Command::Annotate(AnnotateCmd::DeleteTag {
                mailbox: "m".into(),
                tag: "urgent".into(),
                yes: false
            })
        );
        assert_eq!(
            command(&[
                "--add-tag",
                "m",
                "urgent",
                "work",
                "--query",
                "from:boss",
                "--dry-run"
            ]),
            Command::Annotate(AnnotateCmd::AddTag {
                mailbox: "m".into(),
                tags: strings(&["urgent", "work"]),
                selection: BulkSelection::Query("from:boss".into()),
                dry_run: true
            })
        );
        assert_eq!(
            command(&["--remove-tag", "m", "urgent", "--ids", "-"]),
            Command::Annotate(AnnotateCmd::RemoveTag {
                mailbox: "m".into(),
                tags: strings(&["urgent"]),
                selection: BulkSelection::IdsFromStdin,
                dry_run: false
            })
        );
        assert!(err(&["--add-tag", "m", "--ids", "1"]).contains("needs at least one tag"));
        assert!(err(&["--add-tag", "m", "t"]).contains("--add-tag needs --query"));
        assert!(
            err(&["--add-tag", "m", "t", "--ids", "1", "--folder", "f"])
                .contains("only one of --query, --ids and --folder")
        );
        assert!(
            err(&["--add-tag", "m", "t", "--query", "a", "--ids", "-"]).contains("only one of")
        );
        assert!(
            err(&["--create-tag", "m", "t", "--dry-run"])
                .contains("--dry-run only applies to --add-tag")
        );
    }

    #[test]
    fn bulk_and_export_id_caps() {
        let ids = |n: usize| (1..=n).map(|i| i.to_string()).collect::<Vec<_>>().join(",");
        let export_max = ids(MAX_EXPORT_MESSAGES);
        assert!(matches!(
            command(&["--export", "m", "--ids", &export_max, "--out", "/o"]),
            Command::Export { .. }
        ));
        let export_over = ids(MAX_EXPORT_MESSAGES + 1);
        assert!(
            err(&["--export", "m", "--ids", &export_over, "--out", "/o"]).contains("at most 10000")
        );
        let Command::Annotate(AnnotateCmd::AddToFolder { selection, .. }) =
            command(&["--add-to-folder", "m", "f", "--ids", &export_over])
        else {
            panic!()
        };
        assert_eq!(selection, BulkSelection::Ids((1..=10_001).collect()));
        let bulk_over = ids(MAX_BULK_IDS + 1);
        assert!(
            err(&["--add-to-folder", "m", "f", "--ids", &bulk_over]).contains("at most 500000")
        );
        let Command::Export { selection, .. } =
            command(&["--export", "m", "--ids", "-", "--out", "/o"])
        else {
            panic!()
        };
        assert_eq!(selection, BulkSelection::IdsFromStdin);
        assert!(
            err(&["--export", "m", "--ids", "1", "--out", "-"])
                .contains("only applies to --save-attachment")
        );
        assert!(
            err(&[
                "--export",
                "m",
                "--ids",
                "1",
                "--out",
                "/o",
                "--file-name",
                ".x"
            ])
            .contains("--file-name: ")
        );
    }

    #[test]
    fn folder_commands() {
        assert_eq!(
            command(&["--create-folder", "m", "Taxes", "--query", "subject:tax"]),
            Command::Annotate(AnnotateCmd::CreateFolder {
                mailbox: "m".into(),
                name: "Taxes".into(),
                query: Some("subject:tax".into())
            })
        );
        assert_eq!(
            command(&[
                "--create-dynamic-folder",
                "m",
                "Invoices",
                "--query=subject:invoice"
            ]),
            Command::Annotate(AnnotateCmd::CreateDynamicFolder {
                mailbox: "m".into(),
                name: "Invoices".into(),
                query: "subject:invoice".into()
            })
        );
        assert!(err(&["--create-dynamic-folder", "m", "Invoices"]).contains("needs --query QUERY"));
        assert_eq!(
            command(&["--rename-folder", "m", "Taxes", "Taxes 2024"]),
            Command::Annotate(AnnotateCmd::RenameFolder {
                mailbox: "m".into(),
                folder: "Taxes".into(),
                name: "Taxes 2024".into()
            })
        );
        assert!(err(&["--rename-folder", "m", "Taxes"]).contains("needs the new name"));
        assert!(err(&["--rename-folder", "m", "a", "b", "c"]).contains("c is not expected"));
        assert_eq!(
            command(&["--delete-folder", "m", "Taxes", "--yes"]),
            Command::Annotate(AnnotateCmd::DeleteFolder {
                mailbox: "m".into(),
                folder: "Taxes".into(),
                yes: true
            })
        );
        assert_eq!(
            command(&["--remove-from-folder", "m", "Taxes", "--folder", "Other"]),
            Command::Annotate(AnnotateCmd::RemoveFromFolder {
                mailbox: "m".into(),
                folder: "Taxes".into(),
                selection: BulkSelection::Folder("Other".into()),
                dry_run: false
            })
        );
        assert!(
            err(&["--add-to-folder", "m", "Taxes", "x", "--ids", "1"])
                .contains("x is not expected")
        );
        assert!(err(&["--add-to-folder", "m", "--ids", "1"]).contains("needs a folder"));
        assert_eq!(
            command(&[
                "--set-folder-query",
                "m",
                "Invoices",
                "--query",
                "subject:bill"
            ]),
            Command::Annotate(AnnotateCmd::SetFolderQuery {
                mailbox: "m".into(),
                folder: "Invoices".into(),
                query: "subject:bill".into()
            })
        );
        assert!(err(&["--set-folder-query", "m", "Invoices"]).contains("needs --query"));
        assert_eq!(
            command(&["--refresh-folders", "m", "Invoices", "Unread"]),
            Command::Annotate(AnnotateCmd::RefreshFolders {
                mailbox: "m".into(),
                folders: strings(&["Invoices", "Unread"])
            })
        );
        assert!(err(&["--refresh-folders"]).contains("needs a mailbox"));
    }

    #[test]
    fn settings_mcp_and_model_commands() {
        assert_eq!(
            command(&[
                "--set-settings",
                "--language",
                "fr",
                "--mcp",
                "on",
                "--mcp-writes=off",
                "--mcp-export-dir",
                "none",
                "--model-prompt",
                "never",
                "--yes",
            ]),
            Command::Admin(AdminCmd::SetSettings {
                change: SettingsChange {
                    language: Some(Language::Fr),
                    mcp_enabled: Some(true),
                    mcp_writes: Some(false),
                    mcp_export_dir: Some(None),
                    model_prompt: Some(ModelPrompt::Never),
                },
                yes: true
            })
        );
        let Command::Admin(AdminCmd::SetSettings { change, yes }) =
            command(&["--set-settings", "--mcp-export-dir", "/tmp/exports"])
        else {
            panic!()
        };
        assert_eq!(change.mcp_export_dir, Some(Some("/tmp/exports".into())));
        assert!(!yes);
        assert!(err(&["--set-settings"]).contains("needs at least one change"));
        assert!(err(&["--set-settings", "--yes"]).contains("needs at least one change"));
        assert!(err(&["--set-settings", "--mcp", "yes"]).contains("--mcp accepts on or off"));
        assert!(
            err(&["--set-settings", "--mcp-writes", "ON"])
                .contains("--mcp-writes accepts on or off")
        );
        assert!(err(&["--set-settings", "--language", "de"]).contains("--language accepts"));
        assert!(
            err(&["--set-settings", "--model-prompt", "later"]).contains("--model-prompt accepts")
        );
        assert!(err(&["--set-settings", "--mcp-export-dir", " "]).contains("or none"));
        assert!(err(&["--set-settings", "x", "--mcp", "on"]).contains("x is not expected"));
        assert_eq!(
            command(&["--share", "a", "b"]),
            Command::Admin(AdminCmd::Share {
                mailboxes: strings(&["a", "b"])
            })
        );
        assert!(err(&["--unshare"]).contains("needs at least one mailbox"));
        assert_eq!(
            command(&["--regenerate-mcp-token"]),
            Command::Admin(AdminCmd::RegenerateMcpToken { yes: false })
        );
        assert_eq!(
            command(&["--paths", "--json"]),
            Command::Admin(AdminCmd::Paths)
        );
        assert_eq!(command(&["--settings"]), Command::Admin(AdminCmd::Settings));
        assert_eq!(
            command(&["--mcp-config"]),
            Command::Admin(AdminCmd::McpConfig)
        );
        assert_eq!(
            command(&["--model-status"]),
            Command::Admin(AdminCmd::ModelStatus)
        );
        assert!(err(&["--paths", "x"]).contains("x is not expected"));
        assert_eq!(
            command(&["--install-model", "--allow-fallback", "--no-embed"]),
            Command::Admin(AdminCmd::InstallModel {
                allow_fallback: true,
                embed: false
            })
        );
        assert_eq!(
            command(&["--reinstall-model"]),
            Command::Admin(AdminCmd::ReinstallModel { embed: true })
        );
        assert_eq!(
            command(&["--uninstall-model"]),
            Command::Admin(AdminCmd::UninstallModel { yes: false })
        );
        assert!(
            err(&["--uninstall-model", "--allow-fallback"])
                .contains("--allow-fallback only applies to --install-model")
        );
        // `--mcp` and `--export-mcpb` are early flags only in argv[1].
        assert_eq!(parse(&["--mcp"]), None);
        assert!(matches!(
            parse(&["--set-settings", "--mcp", "off"]),
            Some(Ok(_))
        ));
    }
}
