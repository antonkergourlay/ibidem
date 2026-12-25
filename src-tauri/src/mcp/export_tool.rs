//! `export_messages` (v0.6): writes a set of messages (ids, a query or, since v0.7, the members
//! of a virtual folder) as one `.mbox` file or a
//! zip of `.eml` files into the export folder the user chose, with the gates of
//! `save_attachment`: `export_dir` required and rechecked right before writing, a sanitised
//! single-component file name, an existing file kept unless `overwrite` is true, an intent line
//! in the audit log before acting. The planning and writing helpers also serve the command
//! line `--export`, which writes into the folder given by `--out` instead.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Value, json};

use super::catalog::{ReadyMailbox, Registry};
use super::params::Args;
use super::policy::ToolError;
use super::sanitize::Hygiene;
use super::tools::{
    Ctx, MAX_QUERY_CHARS, SPECIAL_NAMES, internal, mcp_blocked, open_allowed, recheck,
    refuse_mailbox_source, usable_export_dir,
};
use crate::export::{
    ExportError, ExportFormat, ExportItem, ExportOutcome, MAX_EXPORT_BYTES, MAX_EXPORT_MESSAGES,
    write_export_bounded,
};
use crate::index::MatchingKeys;
use crate::settings::Settings;

/// Messages to export: explicit ids, every message matching a query, or the members of a
/// virtual folder (v0.7, static or dynamic, designated by id or case-insensitive name).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Selection {
    Ids(Vec<u64>),
    Query(String),
    Folder(String),
}

/// Messages found for a [`Selection`]: the ids to export (given order, or ascending id for a
/// query), the unknown ids and the query warnings.
#[derive(Debug, Clone, Default)]
pub struct Plan {
    pub ids: Vec<u64>,
    pub unknown_ids: Vec<u64>,
    pub warnings: Vec<crate::query::Warning>,
}

/// Why an export did not happen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExportProblem {
    /// More messages than [`MAX_EXPORT_MESSAGES`] (`count` when known).
    TooMany(Option<u64>),
    /// More bytes of messages than the export may write (`max`: [`MAX_EXPORT_BYTES`], or less
    /// under the MCP write quota).
    TooLarge(u64),
    /// The destination file exists and `overwrite` is false.
    Exists(String),
    /// None of the given ids exists.
    UnknownIds,
    /// The query matches no message.
    NoMatch,
    /// No folder has this id or name (the reference, as given).
    UnknownFolder(String),
    /// The folder holds no message.
    EmptyFolder,
    Tool(ToolError),
}

impl From<ToolError> for ExportProblem {
    fn from(e: ToolError) -> Self {
        ExportProblem::Tool(e)
    }
}

/// Bytes that the file tools (`save_attachment`, `export_messages`) of one MCP server process
/// may write in total: 4 GiB.
pub const SESSION_WRITE_QUOTA: u64 = 4 * 1024 * 1024 * 1024;

/// Bytes written by the file tools of one MCP server process (see [`SESSION_WRITE_QUOTA`]),
/// shared by the clones of the context.
#[derive(Debug, Clone)]
pub struct WriteQuota {
    written: Arc<AtomicU64>,
    limit: u64,
}

impl Default for WriteQuota {
    fn default() -> Self {
        WriteQuota::with_limit(SESSION_WRITE_QUOTA)
    }
}

impl WriteQuota {
    pub fn with_limit(limit: u64) -> Self {
        WriteQuota {
            written: Arc::new(AtomicU64::new(0)),
            limit,
        }
    }

    pub fn add(&self, bytes: u64) {
        self.written.fetch_add(bytes, Ordering::Relaxed);
    }

    fn remaining(&self) -> u64 {
        self.limit
            .saturating_sub(self.written.load(Ordering::Relaxed))
    }
}

/// Free space of the volume of `dir` for the current user, if the system tells it.
#[cfg(unix)]
fn free_space(dir: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let path = std::ffi::CString::new(dir.as_os_str().as_bytes()).ok()?;
    let mut stats = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: `path` is a NUL-terminated string and `stats` points to writable memory of the
    // right type; the structure is read only when the call succeeds.
    let rc = unsafe { libc::statvfs(path.as_ptr(), stats.as_mut_ptr()) };
    if rc != 0 {
        return None;
    }
    // SAFETY: statvfs returned 0, so it filled `stats`.
    let stats = unsafe { stats.assume_init() };
    #[allow(clippy::unnecessary_cast, clippy::useless_conversion)]
    let free = u64::from(stats.f_bavail as u64).saturating_mul(stats.f_frsize as u64);
    Some(free)
}

#[cfg(windows)]
fn free_space(dir: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetDiskFreeSpaceExW(
            directory: *const u16,
            free_to_caller: *mut u64,
            total: *mut u64,
            total_free: *mut u64,
        ) -> i32;
    }
    let wide: Vec<u16> = dir.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut free = 0u64;
    // SAFETY: `wide` is NUL-terminated; the output pointers are either valid or null, as the
    // function allows.
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            wide.as_ptr(),
            &mut free,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    (ok != 0).then_some(free)
}

#[cfg(not(any(unix, windows)))]
fn free_space(_dir: &Path) -> Option<u64> {
    None
}

/// Bytes the next MCP write into `dir` may use: what is left of the session quota, at most
/// half of the free space of the volume. `invalid_argument` when nothing is left.
pub(crate) fn write_allowance(ctx: &Ctx, dir: &Path) -> Result<u64, ToolError> {
    let allowance = ctx
        .written
        .remaining()
        .min(free_space(dir).map_or(u64::MAX, |free| free / 2));
    if allowance == 0 {
        return Err(over_allowance(ctx, dir));
    }
    Ok(allowance)
}

/// Error of a write beyond [`write_allowance`].
pub(crate) fn over_allowance(ctx: &Ctx, dir: &Path) -> ToolError {
    const GIB: u64 = 1024 * 1024 * 1024;
    if ctx.written.remaining() <= free_space(dir).map_or(u64::MAX, |free| free / 2) {
        ToolError::invalid(format!(
            "This MCP session already wrote close to {} GiB of files, the most one session may \
             write. Tell the user, who can export more from Mbox Viewer or start a new session.",
            ctx.written.limit / GIB
        ))
    } else {
        ToolError::invalid(
            "The export folder's disk is nearly full: an MCP export may use at most half of the \
             free space. Tell the user to free some space or choose another export folder.",
        )
    }
}

/// File extension of a format, with its dot.
pub fn extension(format: ExportFormat) -> &'static str {
    match format {
        ExportFormat::Mbox => ".mbox",
        ExportFormat::EmlZip => ".zip",
    }
}

/// `format` argument: `mbox` or `eml_zip`.
pub fn format_of(value: &str) -> Option<ExportFormat> {
    match value {
        "mbox" => Some(ExportFormat::Mbox),
        "eml_zip" => Some(ExportFormat::EmlZip),
        _ => None,
    }
}

/// Final, single-component file name of an export: `requested` (else `<mailbox name> export`)
/// with the extension of `format` appended unless it is there, sanitised (no separator,
/// control or invisible character, Windows reserved names prefixed). A requested name with a
/// folder, a hidden name or a special system name is an error (`Err` holds the sentence).
pub fn export_name(
    requested: Option<&str>,
    format: ExportFormat,
    mailbox_name: &str,
) -> Result<String, String> {
    if let Some(name) = requested
        && (name.contains(['/', '\\']) || name.chars().any(char::is_control) || name.trim() == "..")
    {
        return Err("The file name must be a plain file name, without folders.".to_string());
    }
    if requested.is_some_and(|n| n.trim_start().starts_with('.')) {
        return Err("The file name cannot start with a dot (hidden file).".to_string());
    }
    let ext = extension(format);
    let base = match requested.map(str::trim).filter(|n| !n.is_empty()) {
        Some(name) => name.to_string(),
        None => format!("{} export", Hygiene::default().line(mailbox_name, 100)),
    };
    let with_ext = if base.to_ascii_lowercase().ends_with(ext) {
        base
    } else {
        format!("{base}{ext}")
    };
    let mut name = crate::state::sanitize_filename(Some(&with_ext), "application/octet-stream", 0);
    if !name.to_ascii_lowercase().ends_with(ext) {
        name.push_str(ext);
    }
    if name.starts_with('.') || name.eq_ignore_ascii_case(ext) {
        name.insert_str(0, "export");
    }
    if SPECIAL_NAMES.iter().any(|s| name.eq_ignore_ascii_case(s)) || mcp_blocked(&name) {
        return Err("This file name is not allowed. Choose another one.".to_string());
    }
    Ok(name)
}

/// Warning of an export of a dynamic folder whose stored membership may no longer match its
/// query (stale, or its last refresh failed): only the app refreshes it.
fn out_of_date(folder: &crate::annotations::StoredFolder) -> crate::query::Warning {
    let name = Hygiene::default().line(&folder.name, 60);
    let when = folder
        .refresh
        .as_ref()
        .and_then(|r| super::tools::date_str(Some(r.refreshed_at.div_euclid(1000))))
        .map_or_else(
            || "it was never refreshed".to_string(),
            |date| format!("it was last refreshed on {date}"),
        );
    crate::query::Warning::other(format!(
        "the dynamic folder \"{name}\" may be out of date ({when}), so the export holds its \
         messages as of that refresh. Open Mbox Viewer to refresh it."
    ))
}

/// Messages of `selection` in `mailbox`. `tag:` and `folder:` are resolved like
/// `search_messages`.
pub fn plan(mailbox: &ReadyMailbox, selection: &Selection) -> Result<Plan, ExportProblem> {
    match selection {
        Selection::Ids(ids) => {
            if ids.len() > MAX_EXPORT_MESSAGES {
                return Err(ExportProblem::TooMany(Some(ids.len() as u64)));
            }
            let pairs = mailbox
                .index
                .keys_for_ids(ids)
                .map_err(|e| internal("export ids", e))?;
            let known: std::collections::HashSet<u64> = pairs.iter().map(|(id, _)| *id).collect();
            let (found, unknown): (Vec<u64>, Vec<u64>) =
                ids.iter().partition(|id| known.contains(id));
            if found.is_empty() {
                return Err(ExportProblem::UnknownIds);
            }
            Ok(Plan {
                ids: found,
                unknown_ids: unknown,
                warnings: Vec::new(),
            })
        }
        Selection::Folder(reference) => {
            let store = mailbox.annotations();
            let folder = store
                .folder_by_ref(reference.trim())
                .ok_or_else(|| ExportProblem::UnknownFolder(reference.clone()))?;
            let ids = store.ids_in_folder(&folder.id);
            if ids.is_empty() {
                return Err(ExportProblem::EmptyFolder);
            }
            if ids.len() > MAX_EXPORT_MESSAGES {
                return Err(ExportProblem::TooMany(Some(ids.len() as u64)));
            }
            let mut warnings = Vec::new();
            if store.is_stale(folder) || (folder.is_dynamic() && folder.refresh_error.is_some()) {
                warnings.push(out_of_date(folder));
            }
            Ok(Plan {
                ids,
                unknown_ids: Vec::new(),
                warnings,
            })
        }
        Selection::Query(query) => {
            let mut parsed = crate::query::parse(query);
            let store = mailbox.annotations_for_query(&parsed.root);
            let mut warnings = store.resolve_query(&mut parsed.root);
            for warning in &parsed.warnings {
                if !warnings.contains(warning) {
                    warnings.push(warning.clone());
                }
            }
            match mailbox
                .index
                .keys_matching(&parsed, MAX_EXPORT_MESSAGES)
                .map_err(|e| internal("export query", e))?
            {
                MatchingKeys::TooMany(count) => Err(ExportProblem::TooMany(Some(count))),
                MatchingKeys::Found(pairs) => {
                    let mut ids: Vec<u64> = pairs.into_iter().map(|(id, _)| id).collect();
                    ids.dedup();
                    if ids.is_empty() {
                        return Err(ExportProblem::NoMatch);
                    }
                    Ok(Plan {
                        ids,
                        unknown_ids: Vec::new(),
                        warnings,
                    })
                }
            }
        }
    }
}

/// Writes the messages `ids` of `mailbox` to `dest` (atomic, [`crate::export`]), each reread
/// from the mailbox file after checking that it is still the indexed one.
/// `max_bytes` bounds the bytes of messages written (at most [`MAX_EXPORT_BYTES`]).
pub fn write(
    mailbox: &ReadyMailbox,
    ids: &[u64],
    format: ExportFormat,
    dest: &Path,
    overwrite: bool,
    max_bytes: u64,
) -> Result<ExportOutcome, ExportProblem> {
    let failure: RefCell<Option<ToolError>> = RefCell::new(None);
    let remember = |e: ToolError| {
        let text = e.text();
        failure.borrow_mut().get_or_insert(e);
        crate::error::AppError::Other(text)
    };
    let items = ids.iter().map(|&id| -> crate::error::Result<ExportItem> {
        let (_, length) = mailbox.location(id).map_err(remember)?;
        let (raw, _) = mailbox.read(id, length).map_err(remember)?;
        // The subject and the date only name and date the `.eml` entries.
        let (subject, date) = match format {
            ExportFormat::EmlZip => mailbox
                .index
                .summary(id)
                .ok()
                .flatten()
                .map(|s| (s.subject, s.date))
                .unwrap_or_default(),
            ExportFormat::Mbox => (String::new(), None),
        };
        Ok(ExportItem {
            id,
            subject,
            date,
            raw,
        })
    });
    match write_export_bounded(format, items, dest, overwrite, max_bytes) {
        Ok(outcome) => Ok(outcome),
        Err(ExportError::TooManyMessages { .. }) => Err(ExportProblem::TooMany(None)),
        Err(ExportError::TooLarge { max }) => Err(ExportProblem::TooLarge(max)),
        Err(ExportError::Exists(_)) => Err(ExportProblem::Exists(file_name_of(dest))),
        Err(ExportError::App(e)) => match failure.into_inner() {
            Some(tool) => Err(ExportProblem::Tool(tool)),
            None => Err(ExportProblem::Tool(internal("export", e))),
        },
    }
}

fn file_name_of(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// English sentence of a problem for an agent (`invalid_argument` / `not_found` texts).
fn tool_error(problem: ExportProblem) -> ToolError {
    match problem {
        ExportProblem::TooMany(count) => ToolError::invalid(format!(
            "{} more than the {MAX_EXPORT_MESSAGES} messages one export can hold. Narrow the query \
             (for example with after: and before:) and export in several files.",
            match count {
                Some(n) => format!("The selection has {n} messages,"),
                None => "The selection has".to_string(),
            }
        )),
        ExportProblem::TooLarge(max) if max >= MAX_EXPORT_BYTES => ToolError::invalid(format!(
            "The selected messages exceed {} GiB, the most one export can hold. Narrow the \
             selection and export in several files.",
            MAX_EXPORT_BYTES / (1024 * 1024 * 1024)
        )),
        ExportProblem::TooLarge(max) => ToolError::invalid(format!(
            "The selected messages exceed {} MiB, the most this session may still write into \
             the export folder (a session quota, and at most half of the free disk space). \
             Narrow the selection, or tell the user to export from Mbox Viewer.",
            max / (1024 * 1024)
        )),
        ExportProblem::Exists(name) => ToolError::invalid(format!(
            "A file named \"{name}\" already exists in the export folder. Pass overwrite=true to \
             replace it, or choose another file_name."
        )),
        ExportProblem::UnknownIds => ToolError::not_found(
            "None of the given ids exists in this mailbox, so nothing was exported. Use \
             search_messages to find ids.",
        ),
        ExportProblem::NoMatch => ToolError::not_found(
            "No message matches the query, so nothing was exported. Check the query with \
             search_messages.",
        ),
        ExportProblem::UnknownFolder(reference) => ToolError::not_found(format!(
            "Folder \"{}\" does not exist, so nothing was exported. Call \
             list_tags_and_folders to find folder ids.",
            Hygiene::default().line(&reference, 60)
        )),
        ExportProblem::EmptyFolder => ToolError::not_found(
            "The folder has no messages, so nothing was exported. Check the counts with \
             list_tags_and_folders.",
        ),
        ExportProblem::Tool(e) => e,
    }
}

pub(crate) fn export_messages(
    ctx: &Ctx,
    settings: &Settings,
    registry: &Registry,
    args: &Args<'_>,
) -> Result<Value, ToolError> {
    let ids = if args.has("ids") {
        Some(args.ids("ids", MAX_EXPORT_MESSAGES)?)
    } else {
        None
    };
    let query = args.opt_str("query", MAX_QUERY_CHARS)?;
    let folder = args.opt_str("folder_id", 200)?;
    let selection = match (ids, query, folder) {
        (Some(ids), None, None) => Selection::Ids(ids),
        (None, Some(query), None) => Selection::Query(query.to_string()),
        (None, None, Some(folder)) => Selection::Folder(folder.to_string()),
        (None, None, None) => {
            return Err(ToolError::invalid(
                "Pass 'ids' (message ids), 'query' (a search query; an empty query selects \
                 every message) or 'folder_id' (a virtual folder). Fix the arguments and retry.",
            ));
        }
        _ => {
            return Err(ToolError::invalid(
                "Pass only one of 'ids', 'query' and 'folder_id'. Fix the arguments and retry.",
            ));
        }
    };
    let format = match args.opt_str("format", 20)? {
        None => ExportFormat::Mbox,
        Some(value) => format_of(value).ok_or_else(|| {
            ToolError::invalid(
                "Parameter 'format' must be mbox or eml_zip. Fix the argument and retry.",
            )
        })?,
    };
    let requested = args.opt_str("file_name", 255)?;
    let overwrite = args.opt_bool("overwrite")?.unwrap_or(false);
    let dir = usable_export_dir(ctx, settings)?;
    let mailbox = open_allowed(ctx, settings, registry, args)?;
    let name = export_name(requested, format, &mailbox.name)
        .map_err(|sentence| ToolError::invalid(format!("{sentence} Fix file_name and retry.")))?;
    let dest: PathBuf = dir.join(&name);
    if dest.parent() != Some(dir.as_path()) {
        return Err(ToolError::invalid(
            "Parameter 'file_name' must be a plain file name. Fix it and retry.",
        ));
    }
    let plan = plan(&mailbox, &selection).map_err(tool_error)?;
    // Revocation during the call (disabled, token, mailbox unshared, export folder changed).
    let now = ctx.settings();
    recheck(ctx, &mailbox.meta.id, false)?;
    if usable_export_dir(ctx, &now)? != dir {
        return Err(ToolError::export_dir_not_set());
    }
    if dest.is_dir() {
        return Err(ToolError::invalid(format!(
            "A folder named \"{name}\" exists in the export folder. Choose another file_name."
        )));
    }
    refuse_mailbox_source(ctx, &dir, &dest)?;
    let allowance = write_allowance(ctx, &dir)?;
    let outcome =
        write(&mailbox, &plan.ids, format, &dest, overwrite, allowance).map_err(tool_error)?;
    ctx.written.add(outcome.bytes);
    let _ = crate::state::mark_downloaded_best_effort(&outcome.path);
    Ok(result_json(&outcome, &name, format, &plan))
}

/// Result of an export (MCP and command line).
pub fn result_json(
    outcome: &ExportOutcome,
    name: &str,
    format: ExportFormat,
    plan: &Plan,
) -> Value {
    let mut value = json!({
        "path": outcome.path.to_string_lossy(),
        "file_name": name,
        "format": format,
        "messages": outcome.messages,
        "size": outcome.bytes,
    });
    if !plan.unknown_ids.is_empty() {
        value["unknown_ids"] = json!(plan.unknown_ids);
    }
    if !plan.warnings.is_empty() {
        value["warnings"] = Value::Array(
            plan.warnings
                .iter()
                .map(|w| json!({ "code": w.code, "message": Hygiene::default().line(&w.message, 300) }))
                .collect(),
        );
    }
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_names_get_their_extension_and_stay_single_components() {
        let mbox = ExportFormat::Mbox;
        let zip = ExportFormat::EmlZip;
        assert_eq!(
            export_name(None, mbox, "Inbox"),
            Ok("Inbox export.mbox".to_string())
        );
        assert_eq!(
            export_name(None, zip, "Inbox"),
            Ok("Inbox export.zip".to_string())
        );
        assert_eq!(
            export_name(Some("q3"), mbox, "x"),
            Ok("q3.mbox".to_string())
        );
        assert_eq!(
            export_name(Some("q3.MBOX"), mbox, "x"),
            Ok("q3.MBOX".to_string())
        );
        assert_eq!(
            export_name(Some("report.pdf"), zip, "x"),
            Ok("report.pdf.zip".to_string())
        );
        assert_eq!(
            export_name(Some("CON"), mbox, "x"),
            Ok("_CON.mbox".to_string())
        );
        assert_eq!(
            export_name(Some("a:b?"), mbox, "x"),
            Ok("a_b_.mbox".to_string())
        );
        for bad in [
            "../evil", "a/b", "a\\b", "..", "x\u{0}y", ".hidden", " .zshrc",
        ] {
            assert!(export_name(Some(bad), mbox, "x").is_err(), "{bad:?}");
        }
        // A mailbox name with invisible characters gives a clean default name.
        assert_eq!(
            export_name(None, mbox, "Work\u{202E}gpj"),
            Ok("Workgpj export.mbox".to_string())
        );
    }

    #[test]
    fn formats_parse_from_their_contract_names() {
        assert_eq!(format_of("mbox"), Some(ExportFormat::Mbox));
        assert_eq!(format_of("eml_zip"), Some(ExportFormat::EmlZip));
        assert_eq!(format_of("zip"), None);
        assert_eq!(extension(ExportFormat::EmlZip), ".zip");
    }
}
