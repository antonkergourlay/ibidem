//! The command table of the command line (spec `2026-12-06-cli-complete-design.md`, sections 5
//! and 9): every command with its class, help group, usage, summary and options. It drives the
//! parser ([`super::args`]), `--help`, `--help <command>` and the GUI coverage test, so that the
//! help, the parser and the contract cannot drift apart.

use super::PROGRAM;

/// What a command may touch, which decides what happens while the app runs (spec 4.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    /// Reads no mailbox data, never touches the instance lock.
    Info,
    /// Reads the data folder; writes at most one file outside it (`--out`).
    Read,
    /// Writes only `annotations/<id>.json`, through the transaction protocol.
    Annotate,
    /// Writes the registry, indexes, imports, settings or model: takes the instance lock.
    Exclusive,
    /// Works in a private, locked work folder (`--extract`).
    Private,
}

/// One command of the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommandSpec {
    /// `--search`.
    pub flag: &'static str,
    pub class: Class,
    /// Help group, one of [`GROUPS`].
    pub group: &'static str,
    /// Usage line after the program name.
    pub usage: &'static str,
    /// One sentence for `--help`.
    pub summary: &'static str,
    /// Options the command accepts (names of [`OPTIONS`]).
    pub options: &'static [&'static str],
}

/// One option of the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OptionSpec {
    pub name: &'static str,
    /// Placeholder of the value (`N`, `QUERY`), `None` for an option without a value.
    pub value: Option<&'static str>,
    /// Help text.
    pub help: &'static str,
}

/// Help groups, in help order.
pub const GROUPS: [&str; 7] = [
    "Read",
    "Mailboxes",
    "Extract",
    "Tags and folders",
    "Settings and MCP",
    "AI search model",
    "Info",
];

/// Debug-only option of every data command (integration tests): not part of the table.
pub const DATA_DIR: &str = "--data-dir";

/// Every option of the command line, in help order.
pub static OPTIONS: &[OptionSpec] = &[
    OptionSpec {
        name: "--limit",
        value: Some("N"),
        help: "Sets how many results are shown: 1 to 1000 for --search, --search-all and \
               --people (default 50), 1 to 50 for --similar (default 10), 1 to 100 for --stats \
               (default 20).",
    },
    OptionSpec {
        name: "--offset",
        value: Some("N"),
        help: "Skips this many results first (0 to 10000, or 0 to 100000 for --people; default \
               0).",
    },
    OptionSpec {
        name: "--sort",
        value: Some("ORDER"),
        help: "Orders the results by date_desc (the default), date_asc or relevance. With \
               --people: by messages (the default), from, to, first, last, threads, \
               attachments, name or address.",
    },
    OptionSpec {
        name: "--order",
        value: Some("asc|desc"),
        help: "With --people, sorts in ascending or descending order. The default is \
               descending for counts and dates, ascending for names and addresses.",
    },
    OptionSpec {
        name: "--mode",
        value: Some("MODE"),
        help: "Matches the query by keyword (the default), semantic (by meaning, in any \
               language) or hybrid (keywords, then meaning). The semantic and hybrid modes need \
               the AI search model.",
    },
    OptionSpec {
        name: "--max-chars",
        value: Some("N"),
        help: "Limits the text to N characters: 1000 to 20000 for --message (default 20000), \
               1000 to 200000 for --attachment-text (default 20000).",
    },
    OptionSpec {
        name: "--group-by",
        value: Some("GROUP"),
        help: "Counts the messages by sender, domain, month, label or weekday (months and \
               weekdays in local time, weekdays from 1 for Monday to 7 for Sunday).",
    },
    OptionSpec {
        name: "--query",
        value: Some("QUERY"),
        help: "Selects the messages that match this query, in the syntax of the app search box \
               (an empty query selects every message). With --people, keeps the people whose \
               name, address or domain contains every word of the text (at most 200 \
               characters).",
    },
    OptionSpec {
        name: "--ids",
        value: Some("LIST"),
        help: "Selects the messages with these ids, separated by commas. With --ids - the ids \
               are read from standard input, separated by commas, spaces or new lines.",
    },
    OptionSpec {
        name: "--folder",
        value: Some("FOLDER"),
        help: "Selects the messages of this folder, given by id or name.",
    },
    OptionSpec {
        name: "--format",
        value: Some("FORMAT"),
        help: "Exports one mbox file (mbox, the default) or a zip of .eml files (eml_zip).",
    },
    OptionSpec {
        name: "--out",
        value: Some("PATH"),
        help: "Writes into this existing folder (--export, --extract, --save-attachment), or \
               into this file (--raw). With --save-attachment, --out - writes the attachment to \
               standard output.",
    },
    OptionSpec {
        name: "--file-name",
        value: Some("NAME"),
        help: "Names the file written. The default is '<mailbox name> export' for an export \
               and the name of the attachment for --save-attachment.",
    },
    OptionSpec {
        name: "--overwrite",
        value: None,
        help: "Replaces a file of the same name.",
    },
    OptionSpec {
        name: "--entry",
        value: Some("NAME"),
        help: "Opens only this entry of the zip archive (the entries are listed by \
               --list-archive). It needs exactly one .zip path.",
    },
    OptionSpec {
        name: "--work-dir",
        value: Some("FOLDER"),
        help: "Extracts into a private folder created inside this folder instead of the system \
               temporary folder, for example on a larger disk.",
    },
    OptionSpec {
        name: "--color",
        value: Some("COLOR"),
        help: "Sets the tag colour: a number from 0 to 15 or one of red, orange, amber, yellow, \
               lime, green, emerald, teal, cyan, sky, blue, indigo, violet, purple, pink, rose.",
    },
    OptionSpec {
        name: "--name",
        value: Some("NAME"),
        help: "Gives the tag a new name.",
    },
    OptionSpec {
        name: "--dry-run",
        value: None,
        help: "Prints how many messages match and changes nothing.",
    },
    OptionSpec {
        name: "--language",
        value: Some("LANGUAGE"),
        help: "Sets the language of the app: system, en or fr.",
    },
    OptionSpec {
        name: "--mcp",
        value: Some("on|off"),
        help: "Turns the MCP server (access for AI assistants) on or off.",
    },
    OptionSpec {
        name: "--mcp-writes",
        value: Some("on|off"),
        help: "Lets AI assistants tag, file and export messages, or not.",
    },
    OptionSpec {
        name: "--mcp-export-dir",
        value: Some("FOLDER|none"),
        help: "Sets the folder where AI assistants may write exports, or none to clear it.",
    },
    OptionSpec {
        name: "--model-prompt",
        value: Some("ask|never"),
        help: "Shows the proposal to install the AI search model at startup (ask), or never.",
    },
    OptionSpec {
        name: "--allow-fallback",
        value: None,
        help: "Accepts in advance the download from the fallback server if the main server \
               fails.",
    },
    OptionSpec {
        name: "--no-embed",
        value: None,
        help: "Does not prepare the mailboxes for AI search afterwards.",
    },
    OptionSpec {
        name: "--yes",
        value: None,
        help: "Confirms a change that loses data or breaks connected clients (and lets \
               --set-settings replace an unreadable settings file).",
    },
    OptionSpec {
        name: "--wait",
        value: Some("DURATION"),
        help: "When the app or another command uses the data folder, waits for it to be free \
               for at most DURATION (30s, 90m, 8h, 7d; 1s to 7d) instead of exiting with code 5.",
    },
    OptionSpec {
        name: "--progress",
        value: Some("FORMAT"),
        help: "Writes the progress to standard error as text (the default), json (one JSON \
               object per line) or none.",
    },
    OptionSpec {
        name: "--json",
        value: None,
        help: "Prints the result as JSON.",
    },
];

/// Shared selection of `--export` and the bulk commands.
const SELECTION: [&str; 3] = ["--query", "--ids", "--folder"];

macro_rules! command {
    ($flag:literal, $class:ident, $group:literal, $usage:literal, $summary:literal, [$($option:literal),* $(,)?]) => {
        CommandSpec {
            flag: $flag,
            class: Class::$class,
            group: $group,
            usage: $usage,
            summary: $summary,
            options: &[$($option),*],
        }
    };
}

/// The 49 commands, in help order.
pub static COMMANDS: &[CommandSpec] = &[
    // Read.
    command!(
        "--list-mailboxes",
        Read,
        "Read",
        "--list-mailboxes [--json]",
        "Lists the mailboxes of the library with their id, name, status and path.",
        ["--json"]
    ),
    command!(
        "--search",
        Read,
        "Read",
        "--search <mailbox> [<query>...] [--limit N] [--offset N] [--sort ORDER] [--mode MODE] \
         [--json]",
        "Searches one mailbox with the syntax of the app search box.",
        ["--limit", "--offset", "--sort", "--mode", "--json"]
    ),
    command!(
        "--search-all",
        Read,
        "Read",
        "--search-all [<query>...] [--limit N] [--offset N] [--sort ORDER] [--mode MODE] [--json]",
        "Searches every ready mailbox at once.",
        ["--limit", "--offset", "--sort", "--mode", "--json"]
    ),
    command!(
        "--count",
        Read,
        "Read",
        "--count <mailbox> [<query>...] [--json]",
        "Prints the number of messages that match a query.",
        ["--json"]
    ),
    command!(
        "--message",
        Read,
        "Read",
        "--message <mailbox> <id> [--max-chars N] [--json]",
        "Shows one message: its headers, attachments and text.",
        ["--max-chars", "--json"]
    ),
    command!(
        "--thread",
        Read,
        "Read",
        "--thread <mailbox> <id> [--json]",
        "Shows the conversation of a message.",
        ["--json"]
    ),
    command!(
        "--raw",
        Read,
        "Read",
        "--raw <mailbox> <id> [--out FILE] [--overwrite] [--json]",
        "Prints the original source of a message, or writes it into a file.",
        ["--out", "--overwrite", "--json"]
    ),
    command!(
        "--attachment-text",
        Read,
        "Read",
        "--attachment-text <mailbox> <id> <index> [--max-chars N] [--json]",
        "Prints the text of an attachment (PDF, Office, OpenDocument and text files).",
        ["--max-chars", "--json"]
    ),
    command!(
        "--save-attachment",
        Read,
        "Read",
        "--save-attachment <mailbox> <id> <index> --out (FOLDER | -) [--file-name NAME] \
         [--overwrite] [--json]",
        "Saves an attachment into a folder, or writes it to standard output with --out -.",
        ["--out", "--file-name", "--overwrite", "--json"]
    ),
    command!(
        "--similar",
        Read,
        "Read",
        "--similar <mailbox> <id> [--limit N] [--json]",
        "Lists the messages most similar to a message.",
        ["--limit", "--json"]
    ),
    command!(
        "--stats",
        Read,
        "Read",
        "--stats <mailbox> [<query>...] --group-by GROUP [--limit N] [--json]",
        "Counts the messages that match a query by sender, domain, month, label or weekday.",
        ["--group-by", "--limit", "--json"]
    ),
    command!(
        "--people",
        Read,
        "Read",
        "--people <mailbox> [--query TEXT] [--sort FIELD] [--order asc|desc] [--offset N] \
         [--limit N] [--json]",
        "Lists the people of a mailbox with how many messages were exchanged, when, in how many \
         threads and with how many attachments.",
        [
            "--query", "--sort", "--order", "--offset", "--limit", "--json"
        ]
    ),
    command!(
        "--labels",
        Read,
        "Read",
        "--labels <mailbox> [--json]",
        "Lists the labels of a mailbox with their message counts.",
        ["--json"]
    ),
    command!(
        "--suggest-senders",
        Read,
        "Read",
        "--suggest-senders <mailbox> <prefix> [--json]",
        "Suggests the senders whose name or address starts with a prefix, like the search box.",
        ["--json"]
    ),
    // Mailboxes.
    command!(
        "--list-archive",
        Read,
        "Mailboxes",
        "--list-archive <zip> [--json]",
        "Lists the mailboxes inside a zip archive, such as a Google Takeout export.",
        ["--json"]
    ),
    command!(
        "--index",
        Exclusive,
        "Mailboxes",
        "--index <path>... [--entry NAME] [--no-embed] [--wait DURATION] [--progress FORMAT] \
         [--json]",
        "Adds mail files, folders or zip archives to the library and indexes them.",
        ["--entry", "--no-embed", "--wait", "--progress", "--json"]
    ),
    command!(
        "--update",
        Exclusive,
        "Mailboxes",
        "--update [<mailbox>...] [--no-embed] [--wait DURATION] [--progress FORMAT] [--json]",
        "Indexes again the mailboxes whose source changed (every mailbox when none is given).",
        ["--no-embed", "--wait", "--progress", "--json"]
    ),
    command!(
        "--reindex",
        Exclusive,
        "Mailboxes",
        "--reindex <mailbox>... [--no-embed] [--wait DURATION] [--progress FORMAT] [--json]",
        "Rebuilds the index of mailboxes.",
        ["--no-embed", "--wait", "--progress", "--json"]
    ),
    command!(
        "--remove",
        Exclusive,
        "Mailboxes",
        "--remove <mailbox>... --yes [--wait DURATION] [--json]",
        "Removes mailboxes from the library with their index (the mail files are kept).",
        ["--yes", "--wait", "--json"]
    ),
    command!(
        "--embed",
        Exclusive,
        "Mailboxes",
        "--embed [<mailbox>...] [--wait DURATION] [--progress FORMAT] [--json]",
        "Prepares mailboxes for AI search (every ready mailbox when none is given).",
        ["--wait", "--progress", "--json"]
    ),
    // Extract.
    command!(
        "--export",
        Read,
        "Extract",
        "--export <mailbox> (--query QUERY | --ids LIST | --ids - | --folder FOLDER) --out FOLDER \
         [--format FORMAT] [--file-name NAME] [--overwrite] [--json]",
        "Exports messages of a mailbox of the library into one mbox file or a zip of .eml files.",
        [
            "--query",
            "--ids",
            "--folder",
            "--out",
            "--format",
            "--file-name",
            "--overwrite",
            "--json"
        ]
    ),
    command!(
        "--extract",
        Private,
        "Extract",
        "--extract <path>... --out FOLDER [--query QUERY] [--entry NAME] [--format FORMAT] \
         [--file-name NAME] [--overwrite] [--work-dir FOLDER] [--progress FORMAT] [--json]",
        "Exports the messages that match a query straight from mail files or zip archives, \
         without adding them to the library.",
        [
            "--out",
            "--query",
            "--entry",
            "--format",
            "--file-name",
            "--overwrite",
            "--work-dir",
            "--progress",
            "--json"
        ]
    ),
    // Tags and folders.
    command!(
        "--tags-and-folders",
        Read,
        "Tags and folders",
        "--tags-and-folders <mailbox> [--json]",
        "Lists the tags and folders of a mailbox with their message counts.",
        ["--json"]
    ),
    command!(
        "--create-tag",
        Annotate,
        "Tags and folders",
        "--create-tag <mailbox> <name> [--color COLOR] [--json]",
        "Creates a tag (nothing changes when it exists).",
        ["--color", "--json"]
    ),
    command!(
        "--update-tag",
        Annotate,
        "Tags and folders",
        "--update-tag <mailbox> <tag> [--name NAME] [--color COLOR] [--json]",
        "Renames a tag or changes its colour.",
        ["--name", "--color", "--json"]
    ),
    command!(
        "--delete-tag",
        Annotate,
        "Tags and folders",
        "--delete-tag <mailbox> <tag> --yes [--json]",
        "Deletes a tag and takes it off its messages.",
        ["--yes", "--json"]
    ),
    command!(
        "--add-tag",
        Annotate,
        "Tags and folders",
        "--add-tag <mailbox> <tag>... (--query QUERY | --ids LIST | --ids - | --folder FOLDER) \
         [--dry-run] [--json]",
        "Tags messages with existing tags.",
        ["--query", "--ids", "--folder", "--dry-run", "--json"]
    ),
    command!(
        "--remove-tag",
        Annotate,
        "Tags and folders",
        "--remove-tag <mailbox> <tag>... (--query QUERY | --ids LIST | --ids - | --folder FOLDER) \
         [--dry-run] [--json]",
        "Takes tags off messages.",
        ["--query", "--ids", "--folder", "--dry-run", "--json"]
    ),
    command!(
        "--create-folder",
        Annotate,
        "Tags and folders",
        "--create-folder <mailbox> <name> [--query QUERY] [--json]",
        "Creates a folder, filed with the messages that match --query when it is given.",
        ["--query", "--json"]
    ),
    command!(
        "--create-dynamic-folder",
        Annotate,
        "Tags and folders",
        "--create-dynamic-folder <mailbox> <name> --query QUERY [--json]",
        "Creates a dynamic folder: a saved search whose messages follow its query.",
        ["--query", "--json"]
    ),
    command!(
        "--rename-folder",
        Annotate,
        "Tags and folders",
        "--rename-folder <mailbox> <folder> <new name> [--json]",
        "Renames a folder.",
        ["--json"]
    ),
    command!(
        "--delete-folder",
        Annotate,
        "Tags and folders",
        "--delete-folder <mailbox> <folder> --yes [--json]",
        "Deletes a folder (its messages stay in the mailbox).",
        ["--yes", "--json"]
    ),
    command!(
        "--add-to-folder",
        Annotate,
        "Tags and folders",
        "--add-to-folder <mailbox> <folder> (--query QUERY | --ids LIST | --ids - | \
         --folder FOLDER) [--dry-run] [--json]",
        "Files messages into a folder.",
        ["--query", "--ids", "--folder", "--dry-run", "--json"]
    ),
    command!(
        "--remove-from-folder",
        Annotate,
        "Tags and folders",
        "--remove-from-folder <mailbox> <folder> (--query QUERY | --ids LIST | --ids - | \
         --folder FOLDER) [--dry-run] [--json]",
        "Takes messages out of a folder.",
        ["--query", "--ids", "--folder", "--dry-run", "--json"]
    ),
    command!(
        "--set-folder-query",
        Annotate,
        "Tags and folders",
        "--set-folder-query <mailbox> <folder> --query QUERY [--json]",
        "Changes the query of a dynamic folder.",
        ["--query", "--json"]
    ),
    command!(
        "--refresh-folders",
        Annotate,
        "Tags and folders",
        "--refresh-folders <mailbox> [<folder>...] [--json]",
        "Brings dynamic folders up to date (the out-of-date ones when none is given).",
        ["--json"]
    ),
    // Settings and MCP.
    command!(
        "--settings",
        Read,
        "Settings and MCP",
        "--settings [--json]",
        "Shows the settings (the MCP token itself is never printed).",
        ["--json"]
    ),
    command!(
        "--set-settings",
        Exclusive,
        "Settings and MCP",
        "--set-settings [--language LANGUAGE] [--mcp on|off] [--mcp-writes on|off] \
         [--mcp-export-dir FOLDER|none] [--model-prompt ask|never] [--yes] [--wait DURATION] \
         [--json]",
        "Changes settings (at least one).",
        [
            "--language",
            "--mcp",
            "--mcp-writes",
            "--mcp-export-dir",
            "--model-prompt",
            "--yes",
            "--wait",
            "--json"
        ]
    ),
    command!(
        "--share",
        Exclusive,
        "Settings and MCP",
        "--share <mailbox>... [--wait DURATION] [--json]",
        "Shares mailboxes with AI assistants through the MCP server.",
        ["--wait", "--json"]
    ),
    command!(
        "--unshare",
        Exclusive,
        "Settings and MCP",
        "--unshare <mailbox>... [--wait DURATION] [--json]",
        "Stops sharing mailboxes with AI assistants.",
        ["--wait", "--json"]
    ),
    command!(
        "--regenerate-mcp-token",
        Exclusive,
        "Settings and MCP",
        "--regenerate-mcp-token --yes [--wait DURATION] [--json]",
        "Replaces the MCP token: every AI assistant must be set up again.",
        ["--yes", "--wait", "--json"]
    ),
    command!(
        "--mcp-config",
        Read,
        "Settings and MCP",
        "--mcp-config [--json]",
        "Prints the MCP configuration of the AI assistants, token included.",
        ["--json"]
    ),
    // AI search model.
    command!(
        "--model-status",
        Read,
        "AI search model",
        "--model-status [--json]",
        "Shows whether the AI search model is installed.",
        ["--json"]
    ),
    command!(
        "--install-model",
        Exclusive,
        "AI search model",
        "--install-model [--allow-fallback] [--no-embed] [--wait DURATION] [--progress FORMAT] \
         [--json]",
        "Downloads and installs the AI search model, then prepares the mailboxes for AI search.",
        [
            "--allow-fallback",
            "--no-embed",
            "--wait",
            "--progress",
            "--json"
        ]
    ),
    command!(
        "--reinstall-model",
        Exclusive,
        "AI search model",
        "--reinstall-model [--no-embed] [--wait DURATION] [--progress FORMAT] [--json]",
        "Downloads and installs the AI search model again.",
        ["--no-embed", "--wait", "--progress", "--json"]
    ),
    command!(
        "--uninstall-model",
        Exclusive,
        "AI search model",
        "--uninstall-model --yes [--wait DURATION] [--json]",
        "Removes the AI search model and the AI search data of the mailboxes. Without a model, \
         it changes nothing.",
        ["--yes", "--wait", "--json"]
    ),
    // Info.
    command!(
        "--paths",
        Info,
        "Info",
        "--paths [--json]",
        "Prints the folders and files that Ibidem uses.",
        ["--json"]
    ),
    command!(
        "--help",
        Info,
        "Info",
        "--help [<command>]",
        "Shows this help, or the help of one command.",
        []
    ),
    command!(
        "--version",
        Info,
        "Info",
        "--version",
        "Prints the version.",
        []
    ),
];

/// The command of `flag` (with its leading `--`).
pub fn command(flag: &str) -> Option<&'static CommandSpec> {
    COMMANDS.iter().find(|c| c.flag == flag)
}

/// The option named `name` (with its leading `--`).
pub fn option(name: &str) -> Option<&'static OptionSpec> {
    OPTIONS.iter().find(|o| o.name == name)
}

/// The commands that accept the option `name`, in help order.
pub fn commands_with(name: &str) -> Vec<&'static str> {
    COMMANDS
        .iter()
        .filter(|c| c.options.contains(&name))
        .map(|c| c.flag)
        .collect()
}

/// Does `command` take the shared selection (`--query`, `--ids`, `--folder`)?
pub fn selects(command: &CommandSpec) -> bool {
    SELECTION.iter().all(|s| command.options.contains(s))
}

/// How a command of the GUI is served by the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Coverage {
    /// The command line flag that does the same (or the closest equivalent).
    Cli(&'static str),
    /// No equivalent, with the reason (a window, a native dialog).
    Excluded(&'static str),
}

/// One entry per Tauri command of `generate_handler!` (`gui.rs`), spec 5.3. A unit test fails
/// when a Tauri command has no entry or an entry names an unknown flag.
pub static GUI_COVERAGE: &[(&str, Coverage)] = &[
    ("open_mailbox", Coverage::Cli("--index")),
    ("open_messages", Coverage::Cli("--index")),
    ("list_archive", Coverage::Cli("--list-archive")),
    ("open_archives", Coverage::Cli("--index")),
    (
        "join_archives",
        Coverage::Excluded("joining opened mailboxes, only in the window"),
    ),
    ("list_mailboxes", Coverage::Cli("--list-mailboxes")),
    ("remove_mailbox", Coverage::Cli("--remove")),
    ("reindex_mailbox", Coverage::Cli("--reindex")),
    (
        "cancel_indexing",
        Coverage::Excluded(
            "Ctrl-C or SIGTERM of the command that runs the job; a job of the app cannot be \
             cancelled from outside",
        ),
    ),
    ("search", Coverage::Cli("--search")),
    ("get_statistics", Coverage::Cli("--stats")),
    ("get_people", Coverage::Cli("--people")),
    ("search_similar", Coverage::Cli("--similar")),
    ("get_message", Coverage::Cli("--message")),
    ("get_raw_message", Coverage::Cli("--raw")),
    ("save_attachment", Coverage::Cli("--save-attachment")),
    (
        "open_attachment",
        Coverage::Excluded(
            "window only: opens the default application; use --save-attachment, then open, \
             xdg-open or start",
        ),
    ),
    ("suggest_senders", Coverage::Cli("--suggest-senders")),
    ("get_annotations", Coverage::Cli("--tags-and-folders")),
    ("create_tag", Coverage::Cli("--create-tag")),
    ("update_tag", Coverage::Cli("--update-tag")),
    ("delete_tag", Coverage::Cli("--delete-tag")),
    ("create_folder", Coverage::Cli("--create-folder")),
    ("rename_folder", Coverage::Cli("--rename-folder")),
    ("delete_folder", Coverage::Cli("--delete-folder")),
    ("set_message_tags", Coverage::Cli("--add-tag")),
    ("add_to_folder", Coverage::Cli("--add-to-folder")),
    ("remove_from_folder", Coverage::Cli("--remove-from-folder")),
    ("add_search_to_folder", Coverage::Cli("--add-to-folder")),
    (
        "create_dynamic_folder",
        Coverage::Cli("--create-dynamic-folder"),
    ),
    ("set_folder_query", Coverage::Cli("--set-folder-query")),
    ("refresh_dynamic_folder", Coverage::Cli("--refresh-folders")),
    ("sync_dynamic_folders", Coverage::Cli("--refresh-folders")),
    ("preview_query_count", Coverage::Cli("--count")),
    (
        "pick_export_path",
        Coverage::Excluded("window only: native dialog; --out and --file-name choose the file"),
    ),
    ("export_messages_to_file", Coverage::Cli("--export")),
    (
        "reveal_exported_file",
        Coverage::Excluded("window only: Finder or Explorer; the path of the export is printed"),
    ),
    ("get_settings", Coverage::Cli("--settings")),
    ("set_settings", Coverage::Cli("--set-settings")),
    (
        "check_for_update",
        Coverage::Excluded(
            "window only: the command line and the Docker image never check for updates; \
             compare --version with the releases page",
        ),
    ),
    (
        "startup_update_check",
        Coverage::Excluded("window only: the startup update check of the app"),
    ),
    (
        "get_update_status",
        Coverage::Excluded("window only: the result of an update check of the app"),
    ),
    ("get_app_version", Coverage::Cli("--version")),
    (
        "regenerate_mcp_token",
        Coverage::Cli("--regenerate-mcp-token"),
    ),
    ("mcp_config_snippets", Coverage::Cli("--mcp-config")),
    ("export_mcp_bundle", Coverage::Cli("--export-mcpb")),
    (
        "reveal_mcp_audit_log",
        Coverage::Excluded("window only: Finder or Explorer; --paths prints the audit log path"),
    ),
    ("get_model_status", Coverage::Cli("--model-status")),
    ("install_model", Coverage::Cli("--install-model")),
    (
        "cancel_model_install",
        Coverage::Excluded(
            "Ctrl-C or SIGTERM of --install-model; an install of the app cannot be cancelled \
             from outside",
        ),
    ),
    ("reinstall_model", Coverage::Cli("--reinstall-model")),
    ("uninstall_model", Coverage::Cli("--uninstall-model")),
    ("set_model_prompt", Coverage::Cli("--set-settings")),
    (
        "cancel_embedding",
        Coverage::Excluded(
            "Ctrl-C or SIGTERM of the command that prepares the mailboxes, and --no-embed; a \
             job of the app cannot be cancelled from outside",
        ),
    ),
    (
        "chat_status",
        Coverage::Excluded("chat panel: a conversation with a model of Ollama, only in the window"),
    ),
    (
        "chat_ask",
        Coverage::Excluded("chat panel: a conversation with a model of Ollama, only in the window"),
    ),
    (
        "chat_stop",
        Coverage::Excluded("chat panel: a conversation with a model of Ollama, only in the window"),
    ),
    (
        "chat_reset",
        Coverage::Excluded("chat panel: a conversation with a model of Ollama, only in the window"),
    ),
    (
        "chat_pull",
        Coverage::Excluded("chat panel: a conversation with a model of Ollama, only in the window"),
    ),
    (
        "chat_cancel_pull",
        Coverage::Excluded("chat panel: a conversation with a model of Ollama, only in the window"),
    ),
    (
        "chat_open_ollama",
        Coverage::Excluded("chat panel: a conversation with a model of Ollama, only in the window"),
    ),
    (
        "person_summaries",
        Coverage::Excluded("People view: a sentence of a model of Ollama, only in the window"),
    ),
    (
        "person_summary",
        Coverage::Excluded("People view: a sentence of a model of Ollama, only in the window"),
    ),
    (
        "person_full_summary",
        Coverage::Excluded("People view: a summary of a model of Ollama, only in the window"),
    ),
    (
        "person_source",
        Coverage::Excluded("People view: an email cited by a summary, only in the window"),
    ),
    (
        "person_summary_stop",
        Coverage::Excluded("People view: a sentence of a model of Ollama, only in the window"),
    ),
    (
        "get_notebook",
        Coverage::Excluded("notebook of the user: read and filled in the window"),
    ),
    (
        "add_note",
        Coverage::Excluded("notebook of the user: read and filled in the window"),
    ),
    (
        "remove_note",
        Coverage::Excluded("notebook of the user: read and filled in the window"),
    ),
    (
        "restore_note",
        Coverage::Excluded("notebook of the user: read and filled in the window"),
    ),
    (
        "find_note_source",
        Coverage::Excluded("notebook of the user: read and filled in the window"),
    ),
    (
        "dictation_status",
        Coverage::Excluded("dictation of a question in the chat panel, only in the window"),
    ),
    (
        "dictation_install",
        Coverage::Excluded("dictation of a question in the chat panel, only in the window"),
    ),
    (
        "dictation_cancel_install",
        Coverage::Excluded("dictation of a question in the chat panel, only in the window"),
    ),
    (
        "dictation_start",
        Coverage::Excluded("dictation of a question in the chat panel, only in the window"),
    ),
    (
        "dictation_stop",
        Coverage::Excluded("dictation of a question in the chat panel, only in the window"),
    ),
    (
        "dictation_cancel",
        Coverage::Excluded("dictation of a question in the chat panel, only in the window"),
    ),
];

/// Flags that `main` handles before the command line (`--mcp`, `--export-mcpb`).
pub const EARLY_FLAGS: [&str; 2] = ["--mcp", crate::mcp::bundle::EXPORT_FLAG];

/// JSON printed by `--json` (spec 7.1), `None` for `--help` and `--version`.
fn json_shape(flag: &str) -> Option<&'static str> {
    const RESULTS: &str = "{ \"results\": [ { \"input\", \"action\", \"mailbox\": <--list-mailboxes \
                           item> | null, \"messages\"?, \"errors\"?, \"status_reason\"?, \
                           \"error\"?: { \"code\", \"message\", \"params\" } } ] }, where action \
                           is indexed, reindexed, unchanged, prepared, removed, failed, missing \
                           or cancelled; --index, --update and --reindex add \"ai_search\"? \
                           when the model is installed and --no-embed is not given";
    const BULK: &str = "{ \"updated\", \"unknown_ids\", \"matched\" }; with --dry-run \
                        { \"matched\", \"unknown_ids\", \"dry_run\": true }";
    const SETTINGS: &str = "the settings, with mcp.token always null and mcp.token_set";
    const MODEL: &str = "the model status { \"state\", \"model_id\", \"download_bytes\", \
                         \"bytes_done\", \"installed_at\", \"error\", \"fallback_available\", \
                         \"prompt\", \"snoozed_until\", \"model_dir\" }, where state is \
                         not_installed, downloading, verifying, installed or failed";
    Some(match flag {
        "--list-mailboxes" => {
            "{ \"mailboxes\": [ { \"id\", \"name\", \"path\", \"kind\", \"status\", \
                               \"message_count\", ... } ] }"
        }
        "--search" => {
            "{ \"total\", \"offset\", \"limit\", \"items\": [...], \"next_offset\"?, \
                       \"warnings\"? }, the result of the MCP tool search_messages"
        }
        "--search-all" => "the result of the MCP tool search_all_mailboxes",
        "--count" => "{ \"total\", \"warnings\"? }",
        "--message" => "the result of the MCP tool get_message",
        "--thread" => "the result of the MCP tool get_thread",
        "--raw" => {
            "{ \"id\", \"size\", \"raw\" } (the source as UTF-8 text, invalid bytes replaced); \
             with --out FILE, { \"id\", \"size\", \"path\" }"
        }
        "--attachment-text" => "the result of the MCP tool get_attachment_text",
        "--save-attachment" => {
            "the result of the MCP tool save_attachment (--json cannot be \
                                combined with --out -)"
        }
        "--similar" => "the result of the MCP tool search_similar",
        "--stats" => "the result of the MCP tool get_statistics",
        "--people" => {
            "{ \"total\", \"offset\", \"limit\", \"people\": [ { \"address\", \"name\"?, \
                       \"names\"?, \"domain\"?, \"messages\", \"from\", \"to\", \"first_date\"?, \
                       \"last_date\"?, \"threads\", \"attachments\" } ], \"next_offset\"?, \
                       \"flags\"? }, the result of the MCP tool list_people"
        }
        "--labels" => "the result of the MCP tool list_labels",
        "--suggest-senders" => "{ \"suggestions\": [...] }",
        "--list-archive" => "{ \"entries\": [...] }",
        "--index" | "--update" | "--reindex" | "--remove" | "--embed" => RESULTS,
        "--export" => {
            "the result of the MCP tool export_messages { \"path\", \"messages\", \
                       \"size\", ... }"
        }
        "--extract" => {
            "{ \"indexed\", \"sources\": [<--list-mailboxes item>], \"exports\": \
                        [<--export result>] }"
        }
        "--tags-and-folders" => "the result of the MCP tool list_tags_and_folders",
        "--create-tag" => "{ \"tag\", \"created\" }",
        "--create-folder" => "{ \"folder\", \"created\", \"added\"? }",
        "--update-tag" => "{ \"tag\" }",
        "--delete-tag" => "{ \"tag\", \"deleted\": true }",
        "--rename-folder" | "--create-dynamic-folder" | "--set-folder-query" => "{ \"folder\" }",
        "--delete-folder" => "{ \"folder\", \"deleted\": true }",
        "--add-tag" | "--remove-tag" | "--add-to-folder" | "--remove-from-folder" => BULK,
        "--refresh-folders" => "{ \"folders\": [...] }",
        "--settings" | "--set-settings" | "--share" | "--unshare" | "--regenerate-mcp-token" => {
            SETTINGS
        }
        "--mcp-config" => "the MCP configuration snippets, token included",
        "--model-status" | "--install-model" | "--reinstall-model" | "--uninstall-model" => MODEL,
        "--paths" => {
            "{ \"data_dir\", \"logs_dir\", \"audit_log\", \"settings_file\", \
                      \"model_dir\", \"executable\" }"
        }
        _ => return None,
    })
}

/// The sentence of `--help <command>` about the app being open.
fn class_sentence(class: Class) -> &'static str {
    match class {
        Class::Info => "It works while the app is open and reads no mailbox data.",
        Class::Read => "It works while the app is open and never changes the data of the app.",
        Class::Annotate => {
            "It works while the app is open: it changes only the tags and folders of the \
             mailbox, and the app shows the change at its next read."
        }
        Class::Exclusive => {
            "It needs the app to be closed: while Ibidem or another such command uses the \
             data folder, it exits with code 5 and changes nothing (add --wait DURATION to wait \
             instead)."
        }
        Class::Private => {
            "It works on a private copy: it works while the app is open and leaves nothing in \
             the library."
        }
    }
}

/// Exit codes of a command of `class`.
fn exit_codes(command: &CommandSpec) -> Vec<(&'static str, &'static str)> {
    let mut codes = vec![("0", "The command succeeded.")];
    if command.class != Class::Info {
        codes.push((
            "1",
            "Not found or not ready (mailbox, message, tag, folder, model), an unreadable index \
             or tags and folders, or a refusal of the app. Nothing was changed.",
        ));
    }
    codes.push((
        "2",
        if command.options.contains(&"--yes") {
            "The arguments are wrong, a name matches several mailboxes, a name or colour is \
             not valid, or --yes is missing."
        } else {
            "The arguments are wrong, a name matches several mailboxes, or a name or colour is \
             not valid."
        },
    ));
    if command.class != Class::Info {
        codes.push(("3", "The data folder of the app cannot be read."));
    }
    codes.push(("4", "The output or the file cannot be written."));
    if command.class == Class::Exclusive {
        codes.push((
            "5",
            "The app or another command uses the data folder (after --wait, if given). Nothing \
             was changed.",
        ));
    }
    if matches!(command.class, Class::Exclusive | Class::Private) {
        codes.push((
            "6",
            "A job ran and failed for at least one target. The result is still printed.",
        ));
        codes.push((
            "130, 143, 129",
            "Interrupted by Ctrl-C, SIGTERM or SIGHUP: the jobs were cancelled cleanly.",
        ));
    }
    codes
}

/// `text` wrapped at `width` columns, every line indented by `indent` spaces.
fn wrapped(text: &str, indent: usize, width: usize) -> String {
    fill(
        text.split_whitespace().map(str::to_string).collect(),
        indent,
        indent,
        width,
    )
}

/// A usage line wrapped at `width` columns, never inside `[...]`, `(...)` or `--option VALUE`, the continuation
/// lines indented 4 more spaces.
fn wrapped_usage(usage: &str, indent: usize, width: usize) -> String {
    let mut words: Vec<String> = Vec::new();
    let mut depth = 0usize;
    for word in usage.split_whitespace() {
        // The value of an option stays with it (`--out FOLDER`, `--out (FOLDER | -)`).
        let value_of_option = !word.starts_with(['-', '[', '<'])
            && words
                .last()
                .is_some_and(|last| last.starts_with("--") && !last.contains(' '));
        match words.last_mut() {
            Some(last) if depth > 0 || value_of_option => {
                last.push(' ');
                last.push_str(word);
            }
            _ => words.push(word.to_string()),
        }
        for c in word.chars() {
            match c {
                '[' | '(' => depth += 1,
                ']' | ')' => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
    }
    fill(words, indent, indent + 4, width)
}

/// `words` filled into lines of at most `width` columns (a longer word stays whole).
fn fill(words: Vec<String>, first: usize, rest: usize, width: usize) -> String {
    let mut out = String::new();
    let mut line = String::new();
    let mut indent = first;
    for word in words {
        if !line.is_empty() && indent + line.chars().count() + 1 + word.chars().count() > width {
            out.push_str(&" ".repeat(indent));
            out.push_str(&line);
            out.push('\n');
            line.clear();
            indent = rest;
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(&word);
    }
    if !line.is_empty() {
        out.push_str(&" ".repeat(indent));
        out.push_str(&line);
        out.push('\n');
    }
    out
}

const WIDTH: usize = 96;

/// `--help`: the commands in groups, then the shared rules and the exit codes.
pub fn help_text() -> String {
    let mut out = format!(
        "Ibidem {} command line\n\nUsage:\n  {PROGRAM} <command> [<arguments>] [<options>]\n  \
         {PROGRAM} --help <command>\n",
        env!("CARGO_PKG_VERSION")
    );
    for group in GROUPS {
        out.push_str(&format!("\n{group}:\n"));
        for command in COMMANDS.iter().filter(|c| c.group == group) {
            out.push_str(&wrapped_usage(
                &format!("{PROGRAM} {}", command.usage),
                2,
                WIDTH,
            ));
            let mut summary = command.summary.to_string();
            match command.class {
                Class::Exclusive => summary.push_str(" Needs the app to be closed."),
                Class::Private => summary.push_str(" Works on a private copy."),
                _ => {}
            }
            out.push_str(&wrapped(&summary, 6, WIDTH));
        }
    }
    out.push_str(
        "\nArguments:\n  <mailbox>    The id shown by --list-mailboxes, the name of the mailbox, the \
         path\n               of its mail file or archive, or the start of its name. Case does \
         not\n               matter.\n  <query>      The syntax of the app search box, such as \
         'from:alice has:attachment\n               after:2024/01/01'. An empty query matches \
         every message. Several\n               words are joined with spaces.\n  <id>         A \
         message id shown by --search.\n  <index>      An attachment index shown by --message.\n\
         \nOptions:\n",
    );
    for option in OPTIONS {
        let name = match option.value {
            Some(value) => format!("{} {value}", option.name),
            None => option.name.to_string(),
        };
        out.push_str(&format!("  {name}\n"));
        out.push_str(&wrapped(option.help, 6, WIDTH));
    }
    out.push_str("  --\n      Ends the options, so that a query word can start with --.\n");
    if cfg!(debug_assertions) {
        out.push_str(
            "\nThis debug build also accepts --data-dir <path> to use another data directory.\n",
        );
    }
    out.push_str(&format!(
        "\nThe commands that read, and the commands that change tags and folders, work while the \
         app is open. The commands marked \"Needs the app to be closed\" change the list of \
         mailboxes, the indexes, the settings or the AI search model: while the app runs they \
         exit with code 5 and change nothing, unless --wait is given. An export holds at most \
         {} messages. Run \"{PROGRAM} --help <command>\" for the options, the JSON and the exit \
         codes of one command.\n",
        crate::export::MAX_EXPORT_MESSAGES
    ));
    out.push_str(
        "\nExit codes:\n  0  The command succeeded.\n  1  Not found or not ready (mailbox, \
         message, attachment, tag, folder, model),\n     an unreadable index or tags and \
         folders, or a refusal of the app.\n  2  The arguments are wrong, a name matches several \
         mailboxes, a name is not\n     valid, or --yes is missing.\n  3  The data directory of \
         the app cannot be read.\n  4  The output or the file cannot be written, for example \
         because the disk is\n     full or the file exists.\n  5  The app or another command \
         uses the data folder. Nothing was changed.\n  6  A job ran and failed for at least one \
         target. The result is still printed.\n  130, 143, 129  Interrupted by Ctrl-C, SIGTERM \
         or SIGHUP.\n",
    );
    out
}

/// `--help <command>`: the usage, the class, the options, the JSON and the exit codes of one
/// command. `None` for an unknown flag.
pub fn command_help(flag: &str) -> Option<String> {
    let command = command(flag)?;
    let mut out = format!(
        "Usage:\n{}",
        wrapped_usage(&format!("{PROGRAM} {}", command.usage), 2, WIDTH)
    );
    out.push('\n');
    out.push_str(&wrapped(
        &format!("{} {}", command.summary, class_sentence(command.class)),
        0,
        WIDTH,
    ));
    if !command.options.is_empty() {
        out.push_str("\nOptions:\n");
        for name in command.options {
            if let Some(option) = option(name) {
                let shown = match option.value {
                    Some(value) => format!("{} {value}", option.name),
                    None => option.name.to_string(),
                };
                out.push_str(&format!("  {shown}\n"));
                out.push_str(&wrapped(option.help, 6, WIDTH));
            }
        }
    }
    if let Some(shape) = json_shape(command.flag) {
        out.push_str("\nJSON (--json):\n");
        out.push_str(&wrapped(shape, 2, WIDTH));
    }
    out.push_str("\nExit codes:\n");
    for (code, meaning) in exit_codes(command) {
        let prefix = format!("  {code}  ");
        let lines = wrapped(meaning, prefix.chars().count(), WIDTH);
        out.push_str(&prefix);
        out.push_str(lines.trim_start());
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    /// The quoted keys of a JSON shape (`{ "a", "b" }` gives `a` and `b`).
    fn quoted_keys(shape: &str) -> std::collections::BTreeSet<String> {
        shape
            .split('"')
            .skip(1)
            .step_by(2)
            .map(str::to_string)
            .collect()
    }

    #[test]
    fn the_model_json_shape_names_every_serialised_key() {
        let tmp = tempfile::tempdir().expect("tmp");
        let status = crate::state::semantic::model_status_readonly(tmp.path());
        let value = serde_json::to_value(&status).expect("json");
        let keys: std::collections::BTreeSet<String> =
            value.as_object().expect("object").keys().cloned().collect();
        let shape = json_shape("--model-status").expect("shape");
        assert_eq!(quoted_keys(shape), keys, "{shape}");
        for state in [
            "not_installed",
            "downloading",
            "verifying",
            "installed",
            "failed",
        ] {
            assert!(shape.contains(state), "{state}: {shape}");
        }
        // The other model commands print the same status.
        for flag in ["--install-model", "--reinstall-model", "--uninstall-model"] {
            assert_eq!(json_shape(flag), Some(shape), "{flag}");
        }
    }

    #[test]
    fn the_raw_json_shape_names_both_forms() {
        let shape = json_shape("--raw").expect("shape");
        assert!(
            shape.starts_with("{ \"id\", \"size\", \"raw\" }"),
            "{shape}"
        );
        assert!(
            shape.ends_with("with --out FILE, { \"id\", \"size\", \"path\" }"),
            "{shape}"
        );
    }

    #[test]
    fn every_command_is_listed_once_in_a_known_group_in_help_order() {
        assert_eq!(COMMANDS.len(), 49);
        let mut seen = HashSet::new();
        for command in COMMANDS {
            assert!(seen.insert(command.flag), "{} twice", command.flag);
            assert!(command.flag.starts_with("--"), "{}", command.flag);
            assert!(GROUPS.contains(&command.group), "{}", command.flag);
            assert!(
                command.usage.starts_with(command.flag),
                "the usage of {} starts with its flag",
                command.flag
            );
            assert!(!command.summary.is_empty());
            assert!(!EARLY_FLAGS.contains(&command.flag));
        }
        // Groups are contiguous and in the order of GROUPS.
        let order: Vec<usize> = COMMANDS
            .iter()
            .map(|c| {
                GROUPS
                    .iter()
                    .position(|g| *g == c.group)
                    .unwrap_or(usize::MAX)
            })
            .collect();
        assert!(order.windows(2).all(|w| w[0] <= w[1]), "{order:?}");
        assert_eq!(
            COMMANDS
                .iter()
                .filter(|c| c.class == Class::Private)
                .count(),
            1
        );
    }

    #[test]
    fn every_option_is_known_used_and_listed_once_per_command() {
        let mut names = HashSet::new();
        for option in OPTIONS {
            assert!(names.insert(option.name), "{} twice", option.name);
            assert!(
                command(option.name).is_none(),
                "{} is a command",
                option.name
            );
            assert!(
                !commands_with(option.name).is_empty(),
                "{} is used by no command",
                option.name
            );
        }
        assert!(option(DATA_DIR).is_none(), "--data-dir is debug-only");
        for command in COMMANDS {
            let mut own = HashSet::new();
            for name in command.options {
                assert!(
                    option(name).is_some(),
                    "{}: unknown option {name}",
                    command.flag
                );
                assert!(own.insert(*name), "{}: {name} twice", command.flag);
                assert!(
                    command.usage.contains(name),
                    "{}: the usage shows {name}",
                    command.flag
                );
            }
            let json = command.options.contains(&"--json");
            assert_eq!(
                json,
                !matches!(command.flag, "--help" | "--version"),
                "{}",
                command.flag
            );
            // --wait only on exclusive commands, --progress only on job commands.
            if command.options.contains(&"--wait") {
                assert_eq!(command.class, Class::Exclusive, "{}", command.flag);
            }
            if command.options.contains(&"--progress") {
                assert!(
                    matches!(command.class, Class::Exclusive | Class::Private),
                    "{}",
                    command.flag
                );
            }
            if command.class == Class::Exclusive {
                assert!(command.options.contains(&"--wait"), "{}", command.flag);
            }
        }
        for destructive in [
            "--remove",
            "--delete-tag",
            "--delete-folder",
            "--uninstall-model",
            "--regenerate-mcp-token",
            "--set-settings",
        ] {
            assert!(
                command(destructive).is_some_and(|c| c.options.contains(&"--yes")),
                "{destructive}"
            );
        }
        assert_eq!(commands_with("--yes").len(), 6);
        for bulk in [
            "--add-tag",
            "--remove-tag",
            "--add-to-folder",
            "--remove-from-folder",
        ] {
            let spec = command(bulk).expect("bulk");
            assert!(
                selects(spec) && spec.options.contains(&"--dry-run"),
                "{bulk}"
            );
        }
        assert_eq!(commands_with("--dry-run").len(), 4);
        assert!(selects(command("--export").expect("export")));
    }

    #[test]
    fn the_help_lists_every_command_and_option_and_each_command_has_its_own_help() {
        let help = help_text();
        assert!(help.contains("Usage:"));
        for command in COMMANDS {
            assert!(
                help.contains(&format!("{PROGRAM} {}", command.flag)),
                "{}",
                command.flag
            );
            let own = command_help(command.flag).expect("help");
            assert!(own.starts_with("Usage:\n"), "{}", command.flag);
            assert!(own.contains("Exit codes:"), "{}", command.flag);
            for name in command.options {
                assert!(own.contains(name), "{}: {name}", command.flag);
            }
            let sentence = match command.class {
                Class::Exclusive => "needs the app to be closed",
                Class::Private => "works on a private copy",
                _ => "works while the app is open",
            };
            let flat = own.split_whitespace().collect::<Vec<_>>().join(" ");
            assert!(flat.contains(sentence), "{}: {own}", command.flag);
            assert_eq!(
                json_shape(command.flag).is_some(),
                command.options.contains(&"--json"),
                "{}",
                command.flag
            );
            if command.class == Class::Exclusive {
                assert!(own.contains("\n  5  ") && own.contains("\n  6  "), "{own}");
            }
        }
        for option in OPTIONS {
            assert!(help.contains(option.name), "{}", option.name);
        }
        for group in GROUPS {
            assert!(help.contains(&format!("\n{group}:\n")), "{group}");
        }
        assert!(command_help("--bogus").is_none());
        for text in
            std::iter::once(help).chain(COMMANDS.iter().filter_map(|c| command_help(c.flag)))
        {
            assert!(!text.contains('\u{2014}'));
            assert!(text.lines().all(|l| !l.ends_with(' ')), "{text}");
        }
    }

    /// Names of the Tauri commands of `generate_handler!` in `gui.rs`. The file is read as text,
    /// so the test also runs in the headless build, which does not compile `gui.rs`.
    fn tauri_commands() -> Vec<String> {
        let gui = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/gui.rs");
        let source = std::fs::read_to_string(gui).expect("gui.rs");
        let start = source
            .find("generate_handler![")
            .expect("generate_handler! in gui.rs");
        let block = &source[start + "generate_handler![".len()..];
        let end = block.find(']').expect("end of generate_handler!");
        block[..end]
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.rsplit("::").next().unwrap_or(s).to_string())
            .collect()
    }

    #[test]
    fn every_tauri_command_has_a_command_line_equivalent_or_a_reason() {
        let handlers = tauri_commands();
        assert!(handlers.len() >= 48, "{handlers:?}");
        let covered: Vec<&str> = GUI_COVERAGE.iter().map(|(name, _)| *name).collect();
        for handler in &handlers {
            assert!(
                covered.contains(&handler.as_str()),
                "the Tauri command {handler} has no entry in cli::spec::GUI_COVERAGE"
            );
        }
        let mut seen = HashSet::new();
        for (name, coverage) in GUI_COVERAGE {
            assert!(seen.insert(*name), "{name} twice");
            assert!(
                handlers.iter().any(|h| h == name),
                "{name} is not a Tauri command of gui.rs"
            );
            match coverage {
                Coverage::Cli(flag) => assert!(
                    command(flag).is_some() || EARLY_FLAGS.contains(flag),
                    "{name}: unknown flag {flag}"
                ),
                Coverage::Excluded(reason) => assert!(!reason.is_empty(), "{name}"),
            }
        }
    }
}
