//! Stable codes and English texts of the user-facing backend messages (errors and search
//! warnings). Single table: `docs/messages.md` is authoritative and a test checks that every code
//! and template below matches it exactly.
//!
//! A message is a template with named `{param}` placeholders; the params travel to the frontend
//! (as strings) together with the code, so that the UI can translate them, and the English text
//! rendered here is kept for logs and as a fallback.

use std::collections::BTreeMap;

/// Named parameters of a message (all values are strings).
pub type Params = BTreeMap<String, String>;

/// Builds [`Params`] from `(name, value)` pairs.
pub fn params<const N: usize>(pairs: [(&str, String); N]) -> Params {
    pairs
        .into_iter()
        .map(|(name, value)| (name.to_string(), value))
        .collect()
}

/// Codes of the user-facing errors (`AppError::Coded`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ErrorCode {
    NameEmpty,
    NameTooLong,
    NameControlChars,
    NameQuotes,
    NameReserved,
    TagExists,
    FolderExists,
    InvalidColor,
    TagNotFound,
    FolderNotFound,
    FolderCap,
    MailboxNotReady,
    AttachmentOpenDeclined,
    IndexingStartFailed,
    InvalidExportDir,
    McpDisabled,
    BundleTemporaryLocation,
    NoMailFilesInFolder,
    TooManyFiles,
    UnsupportedFile,
    FilesInDifferentFolders,
    DynamicFolderQueryEmpty,
    DynamicFolderQueryTooLong,
    DynamicFolderSelfReference,
    DynamicFolderCycle,
    DynamicFolderNotEditable,
    FolderNotDynamic,
    ExportEmpty,
    ExportTooMany,
    ExportTooLarge,
    ExportDestinationRefused,
    ExportDestinationMailbox,
    ArchiveUnreadable,
    ArchiveHasNoMailbox,
    ArchiveEntryNotFound,
    ArchiveEntryRequired,
    NotEnoughDiskSpace,
    TooManyArchiveMailboxes,
    /// `AppError::Io` of a file that is not there (given at serialisation, see `error.rs`).
    FileNotFound,
    /// `AppError::Io` of a file that the system does not let the app read or write.
    FileAccessDenied,
    SourceModified,
    /// A file named like an mbox, without a single message in it.
    NotAMailbox,
    AttachmentRefused,
    /// The system found no application for the attachment, or could not start it.
    AttachmentOpenFailed,
    TooManyAttachmentVersions,
    AttachmentFolderUnsafe,
    /// Local model: meaning search without the model.
    ModelNotInstalled,
    ModelInstallRunning,
    ModelDownloadFailed,
    ModelChecksumMismatch,
    ModelNotEnoughDiskSpace,
    ModelUnreadable,
    /// Update check: `latest.json` could not be read (any cause, in `reason`).
    UpdateCheckFailed,
    /// Chat: nothing answers on the port of Ollama.
    OllamaUnreachable,
    ChatModelMissing,
    ChatModelNoTools,
    ChatBusy,
    ChatFailed,
    /// Chat: the answer stopped, was empty or made no sense (the cause is in the log).
    ChatNoAnswer,
    /// Dictation of a question.
    DictationModelMissing,
    DictationBusy,
    DictationDownloadFailed,
    DictationNotEnoughDiskSpace,
    DictationFailed,
    MicrophoneMissing,
    MicrophoneDenied,
    ChatDownloadFailed,
    ChatEngineFailed,
    ChatNoSpace,
}

impl ErrorCode {
    pub const ALL: [ErrorCode; 69] = [
        ErrorCode::NameEmpty,
        ErrorCode::NameTooLong,
        ErrorCode::NameControlChars,
        ErrorCode::NameQuotes,
        ErrorCode::NameReserved,
        ErrorCode::TagExists,
        ErrorCode::FolderExists,
        ErrorCode::InvalidColor,
        ErrorCode::TagNotFound,
        ErrorCode::FolderNotFound,
        ErrorCode::FolderCap,
        ErrorCode::MailboxNotReady,
        ErrorCode::AttachmentOpenDeclined,
        ErrorCode::IndexingStartFailed,
        ErrorCode::InvalidExportDir,
        ErrorCode::McpDisabled,
        ErrorCode::BundleTemporaryLocation,
        ErrorCode::NoMailFilesInFolder,
        ErrorCode::TooManyFiles,
        ErrorCode::UnsupportedFile,
        ErrorCode::FilesInDifferentFolders,
        ErrorCode::DynamicFolderQueryEmpty,
        ErrorCode::DynamicFolderQueryTooLong,
        ErrorCode::DynamicFolderSelfReference,
        ErrorCode::DynamicFolderCycle,
        ErrorCode::DynamicFolderNotEditable,
        ErrorCode::FolderNotDynamic,
        ErrorCode::ExportEmpty,
        ErrorCode::ExportTooMany,
        ErrorCode::ExportTooLarge,
        ErrorCode::ExportDestinationRefused,
        ErrorCode::ExportDestinationMailbox,
        ErrorCode::ArchiveUnreadable,
        ErrorCode::ArchiveHasNoMailbox,
        ErrorCode::ArchiveEntryNotFound,
        ErrorCode::ArchiveEntryRequired,
        ErrorCode::NotEnoughDiskSpace,
        ErrorCode::TooManyArchiveMailboxes,
        ErrorCode::FileNotFound,
        ErrorCode::FileAccessDenied,
        ErrorCode::SourceModified,
        ErrorCode::NotAMailbox,
        ErrorCode::AttachmentRefused,
        ErrorCode::AttachmentOpenFailed,
        ErrorCode::TooManyAttachmentVersions,
        ErrorCode::AttachmentFolderUnsafe,
        ErrorCode::ModelNotInstalled,
        ErrorCode::ModelInstallRunning,
        ErrorCode::ModelDownloadFailed,
        ErrorCode::ModelChecksumMismatch,
        ErrorCode::ModelNotEnoughDiskSpace,
        ErrorCode::ModelUnreadable,
        ErrorCode::UpdateCheckFailed,
        ErrorCode::OllamaUnreachable,
        ErrorCode::ChatModelMissing,
        ErrorCode::ChatModelNoTools,
        ErrorCode::ChatBusy,
        ErrorCode::ChatFailed,
        ErrorCode::ChatNoAnswer,
        ErrorCode::DictationModelMissing,
        ErrorCode::DictationBusy,
        ErrorCode::DictationDownloadFailed,
        ErrorCode::DictationNotEnoughDiskSpace,
        ErrorCode::DictationFailed,
        ErrorCode::MicrophoneMissing,
        ErrorCode::MicrophoneDenied,
        ErrorCode::ChatDownloadFailed,
        ErrorCode::ChatEngineFailed,
        ErrorCode::ChatNoSpace,
    ];

    /// `(code, English template)`: the tables of `docs/messages.md`, sections "Annotations",
    /// "Opening a source" and "Dynamic folders and export".
    fn spec(self) -> (&'static str, &'static str) {
        match self {
            ErrorCode::NameEmpty => ("name_empty", "The name cannot be empty"),
            ErrorCode::NameTooLong => ("name_too_long", "The name cannot exceed {max} characters"),
            ErrorCode::NameControlChars => (
                "name_control_chars",
                "The name cannot contain control characters",
            ),
            ErrorCode::NameQuotes => ("name_quotes", "The name cannot contain quotation marks"),
            ErrorCode::NameReserved => (
                "name_reserved",
                "\"{name}\" looks like an identifier: choose another name",
            ),
            ErrorCode::TagExists => ("tag_exists", "A tag named \"{name}\" already exists"),
            ErrorCode::FolderExists => {
                ("folder_exists", "A folder named \"{name}\" already exists")
            }
            ErrorCode::InvalidColor => (
                "invalid_color",
                "Invalid color: {color} (expected 0 to {max})",
            ),
            ErrorCode::TagNotFound => ("tag_not_found", "Tag not found: {id}"),
            ErrorCode::FolderNotFound => ("folder_not_found", "Folder not found: {id}"),
            ErrorCode::FolderCap => (
                "folder_cap",
                "Too many results ({count}) for a folder (max {max})",
            ),
            ErrorCode::MailboxNotReady => (
                "mailbox_not_ready",
                "mailbox \"{name}\" is not ready ({status})",
            ),
            ErrorCode::AttachmentOpenDeclined => (
                "attachment_open_declined",
                "attachment opening not confirmed",
            ),
            ErrorCode::IndexingStartFailed => {
                ("indexing_start_failed", "indexing could not start: {error}")
            }
            ErrorCode::InvalidExportDir => (
                "invalid_export_dir",
                "The export directory must be an absolute path to an existing directory, other \
                 than the disk root, the home folder or the app data folders",
            ),
            ErrorCode::McpDisabled => (
                "mcp_disabled",
                "The MCP server is turned off: turn it on before exporting the Claude Desktop \
                 extension",
            ),
            ErrorCode::BundleTemporaryLocation => (
                "bundle_temporary_location",
                "Ibidem is running from a quarantined download, a disk image or an external \
                 disk: move it to the Applications folder (on Linux, to a folder in your home \
                 folder) and open it from there before exporting the Claude Desktop extension",
            ),
            ErrorCode::NoMailFilesInFolder => (
                "no_mail_files_in_folder",
                "The folder contains no .eml or .emlx file",
            ),
            ErrorCode::TooManyFiles => (
                "too_many_files",
                "The folder contains more than {max} mail files",
            ),
            ErrorCode::UnsupportedFile => (
                "unsupported_file",
                "Cannot open this .{extension} file: open an mbox file (.mbox, .mbx, \
                 .mbox.gz), an .eml or .emlx message, a .zip archive, or a folder of messages",
            ),
            ErrorCode::FilesInDifferentFolders => (
                "files_in_different_folders",
                "The files are in different places: open files from a single folder",
            ),
            ErrorCode::DynamicFolderQueryEmpty => (
                "dynamic_folder_query_empty",
                "The query of a dynamic folder cannot be empty",
            ),
            ErrorCode::DynamicFolderQueryTooLong => (
                "dynamic_folder_query_too_long",
                "The query of a dynamic folder cannot exceed {max} characters",
            ),
            ErrorCode::DynamicFolderSelfReference => (
                "dynamic_folder_self_reference",
                "The query of \"{name}\" cannot refer to the folder itself",
            ),
            ErrorCode::DynamicFolderCycle => (
                "dynamic_folder_cycle",
                "The dynamic folders depend on each other in a loop through \"{name}\"",
            ),
            ErrorCode::DynamicFolderNotEditable => (
                "dynamic_folder_not_editable",
                "\"{name}\" is a dynamic folder: edit its query to change its messages",
            ),
            ErrorCode::FolderNotDynamic => {
                ("folder_not_dynamic", "\"{name}\" is not a dynamic folder")
            }
            ErrorCode::ExportEmpty => ("export_empty", "There are no messages to export"),
            ErrorCode::ExportTooMany => {
                ("export_too_many", "Too many messages to export (max {max})")
            }
            ErrorCode::ExportTooLarge => {
                ("export_too_large", "The messages to export exceed 2 GiB")
            }
            ErrorCode::ExportDestinationRefused => (
                "export_destination_refused",
                "The export cannot be written to this location: choose another one",
            ),
            ErrorCode::ExportDestinationMailbox => (
                "export_destination_mailbox",
                "The export would replace or write into the mail of \"{name}\": choose another \
                 location",
            ),
            ErrorCode::ArchiveUnreadable => (
                "archive_unreadable",
                "The archive cannot be read: it may be damaged, incomplete or encrypted",
            ),
            ErrorCode::ArchiveHasNoMailbox => (
                "archive_has_no_mailbox",
                "The archive contains no mbox file",
            ),
            ErrorCode::ArchiveEntryNotFound => (
                "archive_entry_not_found",
                "The archive contains no mailbox named \"{entry}\"",
            ),
            ErrorCode::ArchiveEntryRequired => (
                "archive_entry_required",
                "The archive contains {count} mailboxes: choose the one to open",
            ),
            ErrorCode::NotEnoughDiskSpace => (
                "not_enough_disk_space",
                "Not enough disk space to extract this mailbox: {needed} needed, {available} \
                 available",
            ),
            ErrorCode::TooManyArchiveMailboxes => (
                "too_many_archive_mailboxes",
                "The archives contain more than {max} mailboxes, the most the app opens at once",
            ),
            ErrorCode::FileNotFound => (
                "file_not_found",
                "The file cannot be found: it may have been moved or deleted",
            ),
            ErrorCode::FileAccessDenied => (
                "file_access_denied",
                "The system does not let the app access this file",
            ),
            ErrorCode::SourceModified => (
                "source_modified",
                "{path} has been modified since indexing: reindex the mailbox",
            ),
            ErrorCode::NotAMailbox => (
                "not_a_mailbox",
                "\"{name}\" is not a mailbox: no message was found in it",
            ),
            ErrorCode::AttachmentRefused => (
                "attachment_refused",
                "For security reasons, \"{name}\" cannot be opened directly: save it first.",
            ),
            ErrorCode::AttachmentOpenFailed => (
                "attachment_open_failed",
                "The system could not open \"{name}\": save it, then open it with an application",
            ),
            ErrorCode::TooManyAttachmentVersions => (
                "too_many_attachment_versions",
                "Too many different versions of \"{name}\" are open: close them or restart the application",
            ),
            ErrorCode::AttachmentFolderUnsafe => (
                "attachment_folder_unsafe",
                "{path} is not a private folder of the current user, so attachments cannot be opened \
                 safely: delete it and try again",
            ),
            ErrorCode::ModelNotInstalled => (
                "model_not_installed",
                "The AI search model is not installed: install it in Settings",
            ),
            ErrorCode::ModelInstallRunning => (
                "model_install_running",
                "The AI search model is already being installed",
            ),
            ErrorCode::ModelDownloadFailed => (
                "model_download_failed",
                "The download of the AI search model failed: {error}",
            ),
            ErrorCode::ModelChecksumMismatch => (
                "model_checksum_mismatch",
                "The downloaded file {file} is not the expected one: nothing was installed",
            ),
            ErrorCode::ModelNotEnoughDiskSpace => (
                "model_not_enough_disk_space",
                "Not enough disk space to install the AI search model: {needed} needed, \
                 {available} available",
            ),
            ErrorCode::ModelUnreadable => (
                "model_unreadable",
                "The AI search model cannot be read: download it again in Settings",
            ),
            ErrorCode::UpdateCheckFailed => {
                ("update_check_failed", "The update check failed: {reason}")
            }
            ErrorCode::OllamaUnreachable => (
                "ollama_unreachable",
                "Ollama does not answer: start it and try again",
            ),
            ErrorCode::ChatModelMissing => (
                "chat_model_missing",
                "The model {model} is not installed on this computer",
            ),
            ErrorCode::ChatModelNoTools => (
                "chat_model_no_tools",
                "The model {model} cannot search the mail: choose another one",
            ),
            ErrorCode::ChatBusy => (
                "chat_busy",
                "An answer or a download is already in progress",
            ),
            ErrorCode::ChatFailed => ("chat_failed", "The model could not answer: {reason}"),
            ErrorCode::ChatNoAnswer => ("chat_no_answer", "The model gave no usable answer"),
            ErrorCode::DictationModelMissing => (
                "dictation_model_missing",
                "The dictation model is not installed on this computer",
            ),
            ErrorCode::DictationBusy => (
                "dictation_busy",
                "A dictation or its download is already in progress",
            ),
            ErrorCode::DictationDownloadFailed => (
                "dictation_download_failed",
                "The download of the dictation model failed: {reason}",
            ),
            ErrorCode::DictationNotEnoughDiskSpace => (
                "dictation_not_enough_disk_space",
                "Not enough disk space to install the dictation model: {needed} needed, {available} available",
            ),
            ErrorCode::DictationFailed => ("dictation_failed", "The dictation failed: {reason}"),
            ErrorCode::MicrophoneMissing => ("microphone_missing", "No microphone was found"),
            ErrorCode::MicrophoneDenied => (
                "microphone_denied",
                "The app is not allowed to use the microphone",
            ),
            ErrorCode::ChatDownloadFailed => (
                "chat_download_failed",
                "The download of the chat model stopped: {reason}",
            ),
            ErrorCode::ChatEngineFailed => {
                ("chat_engine_failed", "Ollama could not start: {reason}")
            }
            ErrorCode::ChatNoSpace => (
                "chat_no_space",
                "Not enough disk space for the chat model: {needed} needed, {available} available",
            ),
        }
    }

    /// Stable code sent to the frontend.
    pub fn as_str(self) -> &'static str {
        self.spec().0
    }

    /// English template, with `{param}` placeholders.
    pub fn template(self) -> &'static str {
        self.spec().1
    }

    /// `AppError` kind of the error (`kind` field): `index` for a mailbox that is not ready,
    /// `other` for the rest.
    pub fn kind(self) -> &'static str {
        match self {
            ErrorCode::MailboxNotReady => "index",
            _ => "other",
        }
    }

    /// English text. The numbers of the folder cap and of the import cap are shown with digit
    /// grouping, the byte counts of the disk space error as sizes (params stay plain digits).
    pub fn render(self, params: &Params) -> String {
        render(self.template(), params, |name, value| match (self, name) {
            (ErrorCode::FolderCap, "count" | "max")
            | (ErrorCode::ArchiveEntryRequired, "count")
            | (
                ErrorCode::TooManyFiles
                | ErrorCode::TooManyArchiveMailboxes
                | ErrorCode::ExportTooMany
                | ErrorCode::DynamicFolderQueryTooLong,
                "max",
            ) => match value.parse::<u64>() {
                Ok(n) => group_thousands(n),
                Err(_) => value.to_string(),
            },
            (
                ErrorCode::NotEnoughDiskSpace
                | ErrorCode::ModelNotEnoughDiskSpace
                | ErrorCode::ChatNoSpace,
                "needed" | "available",
            ) => match value.parse::<u64>() {
                Ok(n) => format_bytes(n),
                Err(_) => value.to_string(),
            },
            _ => value.to_string(),
        })
    }
}

/// Codes of the search warnings (`query::Warning`). [`WarningCode::Other`] carries a free
/// English message instead of a template.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WarningCode {
    UnknownTag,
    UnknownFolder,
    UnclosedParen,
    UnclosedBrace,
    UnclosedQuotes,
    StrayCloseParen,
    StrayCloseBrace,
    NestingTooDeep,
    OrMissingLeft,
    OrMissingRight,
    InvalidDate,
    InvalidDuration,
    InvalidSize,
    UnknownOperator,
    MissingValue,
    UnsupportedValue,
    PrefixHighlightLimited,
    TermIgnored,
    PrefixTooBroad,
    /// Mailbox warning (`MailboxInfo.warnings`, v0.8): one part of a split Takeout export.
    TakeoutSplitPart,
    /// Local model: vectors missing for part of the mailbox.
    SemanticIndexIncomplete,
    /// Local model: no free text to compare, searched by keywords only.
    SemanticQueryEmpty,
    Other,
}

impl WarningCode {
    pub const ALL: [WarningCode; 23] = [
        WarningCode::UnknownTag,
        WarningCode::UnknownFolder,
        WarningCode::UnclosedParen,
        WarningCode::UnclosedBrace,
        WarningCode::UnclosedQuotes,
        WarningCode::StrayCloseParen,
        WarningCode::StrayCloseBrace,
        WarningCode::NestingTooDeep,
        WarningCode::OrMissingLeft,
        WarningCode::OrMissingRight,
        WarningCode::InvalidDate,
        WarningCode::InvalidDuration,
        WarningCode::InvalidSize,
        WarningCode::UnknownOperator,
        WarningCode::MissingValue,
        WarningCode::UnsupportedValue,
        WarningCode::PrefixHighlightLimited,
        WarningCode::TermIgnored,
        WarningCode::PrefixTooBroad,
        WarningCode::TakeoutSplitPart,
        WarningCode::SemanticIndexIncomplete,
        WarningCode::SemanticQueryEmpty,
        WarningCode::Other,
    ];

    /// `(code, English template)`: the tables of `docs/messages.md`, sections "Search warnings"
    /// and "Mailbox warnings".
    /// The template of `other` is the message itself.
    fn spec(self) -> (&'static str, &'static str) {
        match self {
            WarningCode::UnknownTag => ("unknown_tag", "Unknown tag: \"{name}\""),
            WarningCode::UnknownFolder => ("unknown_folder", "Unknown folder: \"{name}\""),
            WarningCode::UnclosedParen => ("unclosed_paren", "Unclosed parenthesis"),
            WarningCode::UnclosedBrace => ("unclosed_brace", "Unclosed brace"),
            WarningCode::UnclosedQuotes => (
                "unclosed_quotes",
                "Unclosed quotation marks (phrase runs to the end of the query)",
            ),
            WarningCode::StrayCloseParen => (
                "stray_close_paren",
                "Closing parenthesis without an opening one (ignored)",
            ),
            WarningCode::StrayCloseBrace => (
                "stray_close_brace",
                "Closing brace without an opening one (ignored)",
            ),
            WarningCode::NestingTooDeep => (
                "nesting_too_deep",
                "Nesting too deep: groups flattened beyond {max} levels",
            ),
            WarningCode::OrMissingLeft => {
                ("or_missing_left", "OR without a left operand (ignored)")
            }
            WarningCode::OrMissingRight => {
                ("or_missing_right", "OR without a right operand (ignored)")
            }
            WarningCode::InvalidDate => ("invalid_date", "Invalid date for {op}: \"{value}\""),
            WarningCode::InvalidDuration => {
                ("invalid_duration", "Invalid duration for {op}: \"{value}\"")
            }
            WarningCode::InvalidSize => ("invalid_size", "Invalid size for {op}: \"{value}\""),
            WarningCode::UnknownOperator => (
                "unknown_operator",
                "Unknown operator \"{op}:\" (searched as text)",
            ),
            WarningCode::MissingValue => ("missing_value", "Missing value for {op}: (ignored)"),
            WarningCode::UnsupportedValue => (
                "unsupported_value",
                "Unsupported value for {op}: \"{value}\" (ignored)",
            ),
            WarningCode::PrefixHighlightLimited => (
                "prefix_highlight_limited",
                "Highlighting of \"{term}*\" is limited to the most frequent matches",
            ),
            WarningCode::TermIgnored => (
                "term_ignored",
                "Term ignored (no letter or digit): \"{term}\"",
            ),
            WarningCode::PrefixTooBroad => (
                "prefix_too_broad",
                "Prefix \"{term}*\" too broad in a phrase: results may be incomplete",
            ),
            WarningCode::TakeoutSplitPart => (
                "takeout_split_part",
                "This is part {part} of a Google Takeout export split into several files: open \
                 all the parts together to see every message",
            ),
            WarningCode::SemanticIndexIncomplete => (
                "semantic_index_incomplete",
                "AI search covers {done} of {total} messages for now",
            ),
            WarningCode::SemanticQueryEmpty => (
                "semantic_query_empty",
                "AI search needs words to compare: the query was searched by keywords only",
            ),
            WarningCode::Other => ("other", ""),
        }
    }

    /// Stable code sent to the frontend.
    pub fn as_str(self) -> &'static str {
        self.spec().0
    }

    /// English template, with `{param}` placeholders (empty for `other`).
    pub fn template(self) -> &'static str {
        self.spec().1
    }

    /// English text. The counts of `semantic_index_incomplete` are shown with digit grouping
    /// (params stay plain digits).
    pub fn render(self, params: &Params) -> String {
        render(self.template(), params, |name, value| match (self, name) {
            (WarningCode::SemanticIndexIncomplete, "done" | "total") => {
                match value.parse::<u64>() {
                    Ok(n) => group_thousands(n),
                    Err(_) => value.to_string(),
                }
            }
            _ => value.to_string(),
        })
    }
}

/// Replaces every `{name}` of `template` with `format(name, params[name])`; a placeholder
/// without a param is kept as is (never panics).
fn render(template: &str, params: &Params, format: impl Fn(&str, &str) -> String) -> String {
    let mut out = String::with_capacity(template.len() + 16);
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        match after.find('}') {
            Some(close) => {
                let name = &after[..close];
                match params.get(name) {
                    Some(value) => out.push_str(&format(name, value)),
                    None => {
                        out.push('{');
                        out.push_str(name);
                        out.push('}');
                    }
                }
                rest = &after[close + 1..];
            }
            None => {
                out.push_str(&rest[open..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

/// Placeholders (`{name}`) of a template, in order.
#[cfg(test)]
fn placeholders(template: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        let after = &rest[open + 1..];
        let Some(close) = after.find('}') else { break };
        out.push(after[..close].to_string());
        rest = &after[close + 1..];
    }
    out
}

/// Size in decimal units with one decimal (`1.5 GB`), `n bytes` below 1,000.
pub fn format_bytes(n: u64) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    if n < 1000 {
        return format!("{n} bytes");
    }
    let mut value = n as f64 / 1000.0;
    let mut unit = 0;
    while value >= 1000.0 && unit + 1 < UNITS.len() {
        value /= 1000.0;
        unit += 1;
    }
    // Rounding up to the next unit (999.95 MB) is shown in the next unit.
    if format!("{value:.1}") == "1000.0" && unit + 1 < UNITS.len() {
        value /= 1000.0;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS.get(unit).copied().unwrap_or("TB"))
}

/// `1234567` → `1 234 567` (grouping by thousands, space separator).
pub fn group_thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const MESSAGES_MD: &str = include_str!("../../docs/messages.md");

    /// `(code, message)` rows of the tables of `docs/messages.md` whose code and message are
    /// both written between backquotes.
    fn documented_rows() -> Vec<(String, String)> {
        MESSAGES_MD
            .lines()
            .filter(|l| l.starts_with('|'))
            .filter_map(|line| {
                let cells: Vec<&str> = line.split('|').map(str::trim).collect();
                // ["", situation, code, params, message, ""]
                if cells.len() != 6 {
                    return None;
                }
                let unquote = |s: &str| {
                    s.strip_prefix('`')
                        .and_then(|s| s.strip_suffix('`'))
                        .map(str::to_string)
                };
                Some((unquote(cells[2])?, unquote(cells[4])?))
            })
            .collect()
    }

    #[test]
    fn error_codes_and_templates_match_docs() {
        let rows = documented_rows();
        for code in ErrorCode::ALL {
            assert!(
                rows.iter()
                    .any(|(c, m)| c == code.as_str() && m == code.template()),
                "{code:?} ({}: {:?}) not documented as is in docs/messages.md",
                code.as_str(),
                code.template()
            );
        }
    }

    #[test]
    fn warning_codes_and_templates_match_docs() {
        let rows = documented_rows();
        for code in WarningCode::ALL {
            if code == WarningCode::Other {
                continue;
            }
            assert!(
                rows.iter()
                    .any(|(c, m)| c == code.as_str() && m == code.template()),
                "{code:?} ({}: {:?}) not documented as is in docs/messages.md",
                code.as_str(),
                code.template()
            );
        }
    }

    #[test]
    fn every_documented_code_is_known() {
        let known: Vec<&str> = ErrorCode::ALL
            .iter()
            .map(|c| c.as_str())
            .chain(WarningCode::ALL.iter().map(|c| c.as_str()))
            .collect();
        for (code, message) in documented_rows() {
            assert!(known.contains(&code.as_str()), "{code}: {message}");
        }
    }

    #[test]
    fn codes_are_unique() {
        let mut codes: Vec<&str> = ErrorCode::ALL.iter().map(|c| c.as_str()).collect();
        codes.extend(WarningCode::ALL.iter().map(|c| c.as_str()));
        let count = codes.len();
        codes.sort_unstable();
        codes.dedup();
        assert_eq!(codes.len(), count);
    }

    #[test]
    fn render_substitutes_named_params() {
        assert_eq!(
            ErrorCode::InvalidColor.render(&params([
                ("color", "16".to_string()),
                ("max", "15".to_string())
            ])),
            "Invalid color: 16 (expected 0 to 15)"
        );
        assert_eq!(
            WarningCode::InvalidDate.render(&params([
                ("op", "before".to_string()),
                ("value", "yesterday".to_string())
            ])),
            "Invalid date for before: \"yesterday\""
        );
        assert_eq!(
            ErrorCode::NameEmpty.render(&Params::new()),
            "The name cannot be empty"
        );
    }

    #[test]
    fn render_keeps_unknown_placeholders_and_braces_in_values() {
        assert_eq!(
            ErrorCode::TagNotFound.render(&Params::new()),
            "Tag not found: {id}"
        );
        // A value containing braces is not rendered again.
        assert_eq!(
            ErrorCode::TagExists.render(&params([("name", "{name}".to_string())])),
            "A tag named \"{name}\" already exists"
        );
        assert_eq!(render("a {b", &Params::new(), |_, v| v.to_string()), "a {b");
    }

    #[test]
    fn folder_cap_groups_digits_in_text_only() {
        let p = params([
            ("count", "612345".to_string()),
            ("max", "500000".to_string()),
        ]);
        assert_eq!(
            ErrorCode::FolderCap.render(&p),
            "Too many results (612 345) for a folder (max 500 000)"
        );
        assert_eq!(p["count"], "612345");
    }

    #[test]
    fn templates_only_use_documented_param_names() {
        let names = [
            "max",
            "name",
            "color",
            "id",
            "count",
            "status",
            "error",
            "op",
            "value",
            "term",
            "extension",
            "entry",
            "needed",
            "available",
            "part",
            "file",
            "done",
            "total",
            "reason",
            "model",
            "path",
        ];
        for template in ErrorCode::ALL
            .iter()
            .map(|c| c.template())
            .chain(WarningCode::ALL.iter().map(|c| c.template()))
        {
            for p in placeholders(template) {
                assert!(names.contains(&p.as_str()), "{template}: {p}");
            }
        }
    }

    #[test]
    fn mailbox_not_ready_is_an_index_error() {
        assert_eq!(ErrorCode::MailboxNotReady.kind(), "index");
        for code in ErrorCode::ALL {
            if code != ErrorCode::MailboxNotReady {
                assert_eq!(code.kind(), "other", "{code:?}");
            }
        }
    }

    #[test]
    fn import_errors_render_their_params() {
        assert_eq!(
            ErrorCode::TooManyFiles.render(&params([("max", "500000".to_string())])),
            "The folder contains more than 500 000 mail files"
        );
        assert_eq!(
            ErrorCode::UnsupportedFile.render(&params([("extension", "pdf".to_string())])),
            "Cannot open this .pdf file: open an mbox file (.mbox, .mbx, .mbox.gz), an .eml or \
             .emlx message, a .zip archive, or a folder of messages"
        );
        assert_eq!(ErrorCode::NoMailFilesInFolder.kind(), "other");
    }

    #[test]
    fn dynamic_folder_and_export_errors_render_their_params() {
        let name = params([("name", "Unread".to_string())]);
        assert_eq!(
            ErrorCode::DynamicFolderNotEditable.render(&name),
            "\"Unread\" is a dynamic folder: edit its query to change its messages"
        );
        assert_eq!(
            ErrorCode::ExportTooMany.render(&params([("max", "10000".to_string())])),
            "Too many messages to export (max 10 000)"
        );
        for code in [
            ErrorCode::DynamicFolderCycle,
            ErrorCode::ExportDestinationRefused,
            ErrorCode::ExportTooLarge,
        ] {
            assert_eq!(code.kind(), "other");
        }
    }

    #[test]
    fn archive_errors_render_their_params() {
        assert_eq!(
            ErrorCode::NotEnoughDiskSpace.render(&params([
                ("needed", "1572864000".to_string()),
                ("available", "900".to_string())
            ])),
            "Not enough disk space to extract this mailbox: 1.6 GB needed, 900 bytes available"
        );
        assert_eq!(
            ErrorCode::ArchiveEntryRequired.render(&params([("count", "1200".to_string())])),
            "The archive contains 1 200 mailboxes: choose the one to open"
        );
        assert_eq!(
            ErrorCode::TooManyArchiveMailboxes.render(&params([("max", "500".to_string())])),
            "The archives contain more than 500 mailboxes, the most the app opens at once"
        );
        assert_eq!(
            ErrorCode::ArchiveEntryNotFound.render(&params([("entry", "a/b.mbox".to_string())])),
            "The archive contains no mailbox named \"a/b.mbox\""
        );
        for code in [
            ErrorCode::ArchiveUnreadable,
            ErrorCode::ArchiveHasNoMailbox,
            ErrorCode::NotEnoughDiskSpace,
        ] {
            assert_eq!(code.kind(), "other");
        }
        assert_eq!(
            WarningCode::TakeoutSplitPart.render(&params([("part", "2".to_string())])),
            "This is part 2 of a Google Takeout export split into several files: open all the \
             parts together to see every message"
        );
    }

    #[test]
    fn local_model_messages_render_their_params() {
        assert_eq!(
            ErrorCode::ModelNotEnoughDiskSpace.render(&params([
                ("needed", "156143483".to_string()),
                ("available", "900".to_string())
            ])),
            "Not enough disk space to install the AI search model: 156.1 MB needed, 900 \
             bytes available"
        );
        assert_eq!(
            ErrorCode::ModelChecksumMismatch
                .render(&params([("file", "model.safetensors".to_string())])),
            "The downloaded file model.safetensors is not the expected one: nothing was installed"
        );
        assert_eq!(
            WarningCode::SemanticIndexIncomplete.render(&params([
                ("done", "12000".to_string()),
                ("total", "50000".to_string())
            ])),
            "AI search covers 12 000 of 50 000 messages for now"
        );
        for code in [
            ErrorCode::ModelNotInstalled,
            ErrorCode::ModelInstallRunning,
            ErrorCode::ModelDownloadFailed,
            ErrorCode::ModelUnreadable,
        ] {
            assert_eq!(code.kind(), "other");
        }
    }

    #[test]
    fn byte_sizes_in_decimal_units() {
        assert_eq!(format_bytes(0), "0 bytes");
        assert_eq!(format_bytes(999), "999 bytes");
        assert_eq!(format_bytes(1000), "1.0 KB");
        assert_eq!(format_bytes(512_000_000), "512.0 MB");
        assert_eq!(format_bytes(1_549_999_999), "1.5 GB");
        assert_eq!(format_bytes(2_000_000_000_000), "2.0 TB");
        assert_eq!(format_bytes(u64::MAX), "18446744.1 TB");
    }

    #[test]
    fn thousands_grouping() {
        assert_eq!(group_thousands(0), "0");
        assert_eq!(group_thousands(999), "999");
        assert_eq!(group_thousands(500_000), "500 000");
        assert_eq!(group_thousands(1_234_567), "1 234 567");
    }
}
