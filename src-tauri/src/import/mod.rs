//! Import of message files into an mbox file owned by the app (v0.5).
//!
//! Sources ([`MailboxKind`]): a single `.eml` file (RFC 822 message without an mbox envelope),
//! an Apple Mail `.emlx` file (byte count line, message, XML property list), or a folder of
//! them. Such a source is converted into `app_local_data_dir/imports/<mailbox_id>.mbox`
//! ([`import_path`]) by the indexing job, then indexed exactly like any mbox file, so search,
//! tags, folders and the MCP server work unchanged.
//!
//! Contract:
//! - Folder listing ([`list_source`]): every `.eml` / `.emlx` file inside, recursively, sorted by
//!   path; hidden files and folders (name starting with `.`, plus the hidden attribute on
//!   Windows and the `UF_HIDDEN` flag on macOS, as `~/Library`) and other files are skipped;
//!   symbolic links (and Windows junctions) are never followed, so nothing outside the folder is
//!   read; more than [`MAX_IMPORT_FILES`] mail files → `too_many_files`; none →
//!   `no_mail_files_in_folder`. Subfolders and entries that cannot be read (and, on Windows,
//!   mail files named after a DOS device such as `COM1.eml`) are counted in
//!   [`SourceListing::unreadable`], added to the error count of the import.
//! - Opening a folder ([`probe_folder`]) only looks for a first mail file; the full listing runs
//!   in the cancellable indexing job.
//! - Several message files opened at once (`AppState::open_messages`): a `folder` mailbox on
//!   their common parent folder that imports only those files (`members`).
//! - Source signature ([`SourceSignature`]): size and mtime for a file; for a folder, the number
//!   of mail files, their total size and the newest mtime. A different signature makes the
//!   mailbox `stale` (`modified`), and a reindex imports the source again.
//! - Writing ([`writer::write_import`]): files are streamed one at a time (never a whole folder
//!   in memory), each message gets a `From <sender> <asctime>` envelope and mboxrd escaping.
//!
//! v0.8 ("Archives and Maildir" in `docs/contracts.md`): a Maildir folder ([`maildir`], messages
//! labelled with their subfolder through an `X-Mbox-Viewer-Labels` header added by the writer),
//! an mbox entry of a zip archive or the joined parts of a split Takeout export, and a gzip mbox
//! file ([`archive`], extracted by streaming after a free space check, [`disk`]).

pub mod archive;
pub mod disk;
pub mod maildir;
pub mod writer;

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};

use crate::error::{AppError, Result};
use crate::messages::ErrorCode;

pub use writer::{ImportOutcome, ImportProgress, write_import};

/// Header added by the import writer to carry the label of a message (Maildir folder), read
/// like `X-Gmail-Labels` by the parser and never shown as a user header (v0.8).
pub const LABELS_HEADER: &str = "X-Mbox-Viewer-Labels";
/// Directory of the imported mbox files, under the app data directory.
pub const IMPORTS_DIR: &str = "imports";
/// Suffix of the mbox file being imported, renamed to [`import_path`] when the new index is
/// put in place.
pub const STAGING_IMPORT_SUFFIX: &str = ".staging";
/// Maximum number of mail files imported from one folder.
pub const MAX_IMPORT_FILES: usize = 500_000;
/// Bytes read at the start of a message file to tell whether it holds a message.
const SNIFF_BYTES: u64 = 64 * 1024;
/// Bytes read at most to find a first message in an mbox file ([`check_mbox_file`]).
const MBOX_SNIFF_BYTES: u64 = 64 * 1024 * 1024;
/// Folders visited by [`probe_folder`] before it gives up looking for a first mail file and
/// leaves the decision to the indexing job.
pub const PROBE_MAX_DIRS: usize = 10_000;
const UTF8_BOM: &[u8] = b"\xEF\xBB\xBF";

/// Source of a mailbox (`MailboxInfo.kind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MailboxKind {
    /// mbox file, read in place (registries older than v0.5 have no `kind`: `mbox`).
    #[default]
    Mbox,
    /// Single `.eml` file.
    Eml,
    /// Single Apple Mail `.emlx` file.
    Emlx,
    /// Folder of `.eml` / `.emlx` files (or several of them opened at once).
    Folder,
    /// Maildir folder (v0.8): `cur/` and `new/`, subfolders as labels.
    Maildir,
    /// Mbox entry of a zip archive, or the joined parts of a split Takeout export (v0.8).
    ArchiveZip,
    /// Gzip-compressed mbox file (v0.8).
    Gzip,
}

impl MailboxKind {
    /// Imported into an mbox file owned by the app (every kind but `mbox`).
    pub fn is_imported(self) -> bool {
        self != MailboxKind::Mbox
    }

    /// Directory source (`folder`, `maildir`): probed when opened, walked by the indexing job
    /// and the background check, never on the startup path.
    pub fn is_folder(self) -> bool {
        matches!(self, MailboxKind::Folder | MailboxKind::Maildir)
    }

    /// Source extracted into the import (`archive_zip`, `gzip`) instead of converted file by
    /// file.
    pub fn is_compressed(self) -> bool {
        matches!(self, MailboxKind::ArchiveZip | MailboxKind::Gzip)
    }
}

/// Signature of a source, compared to detect a change since indexing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SourceSignature {
    /// Size in bytes (total size of the mail files for a folder).
    pub size: u64,
    /// Modification date, Unix seconds (newest one for a folder).
    pub mtime: i64,
    /// Number of mail files (1 for a file).
    pub files: u64,
    /// Digest of the folder of each message of a Maildir (labels and their message counts), so
    /// that a message moved to another folder changes the signature while a flag change (a
    /// rename inside `cur/`) does not; 0 for every other source (v0.8).
    pub layout: u64,
}

/// Mail files of a source, in import order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SourceListing {
    pub files: Vec<SourceFile>,
    /// Subfolders and entries that could not be read (permissions, path too long, I/O error;
    /// on Windows, a mail file named after a DOS device): counted as import errors.
    pub unreadable: u64,
}

/// One mail file of a source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceFile {
    pub path: PathBuf,
    pub size: u64,
    pub mtime: i64,
    /// Label written into the import (`X-Mbox-Viewer-Labels`): the folder of a Maildir message.
    pub label: Option<Arc<str>>,
}

/// Size and modification date of an imported mbox file (`MailboxMeta.import`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DataSignature {
    pub size_bytes: u64,
    pub modified_at: i64,
}

/// `imports/<mailbox_id>.mbox` under `data_dir`.
pub fn import_path(data_dir: &Path, mailbox_id: &str) -> PathBuf {
    data_dir
        .join(IMPORTS_DIR)
        .join(format!("{mailbox_id}.mbox"))
}

/// `imports/<mailbox_id>.members.json`: the files of a selection (several message files opened
/// at once), as a JSON array of paths. Kept out of the registry, which is rewritten on every
/// status change.
pub fn members_path(data_dir: &Path, mailbox_id: &str) -> PathBuf {
    data_dir
        .join(IMPORTS_DIR)
        .join(format!("{mailbox_id}.members.json"))
}

/// Writes the files of a selection ([`members_path`]).
pub fn write_members(data_dir: &Path, mailbox_id: &str, members: &[PathBuf]) -> Result<()> {
    let path = members_path(data_dir, mailbox_id);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let paths: Vec<std::borrow::Cow<'_, str>> =
        members.iter().map(|m| m.to_string_lossy()).collect();
    crate::state::write_json_atomic(&path, &paths)
}

/// Reads the files of a selection ([`members_path`]).
pub fn read_members(data_dir: &Path, mailbox_id: &str) -> Result<Vec<PathBuf>> {
    let path = members_path(data_dir, mailbox_id);
    let bytes = std::fs::read(&path).map_err(|e| io_error(&path, e))?;
    let paths: Vec<String> = serde_json::from_slice(&bytes)
        .map_err(|e| AppError::Other(format!("{}: {e}", path.display())))?;
    Ok(paths.into_iter().map(PathBuf::from).collect())
}

/// Apple Mail "Export Mailbox" bundle: a folder `Name.mbox` holding a file named `mbox` (and a
/// `table_of_contents`). Returns that inner mbox file, opened instead of the folder.
pub fn apple_mail_export(dir: &Path) -> Option<PathBuf> {
    let ext = dir.extension()?;
    if !ext.eq_ignore_ascii_case("mbox") {
        return None;
    }
    let inner = dir.join("mbox");
    std::fs::symlink_metadata(&inner)
        .ok()
        .filter(std::fs::Metadata::is_file)
        .map(|_| inner)
}

/// Mbox file being written by an indexing job, before it replaces [`import_path`].
pub fn staging_import_path(data_dir: &Path, mailbox_id: &str) -> PathBuf {
    data_dir
        .join(IMPORTS_DIR)
        .join(format!("{mailbox_id}.mbox{STAGING_IMPORT_SUFFIX}"))
}

/// Modification date of `meta`, Unix seconds (0 if unknown).
pub fn mtime_secs(meta: &std::fs::Metadata) -> i64 {
    match meta.modified() {
        Ok(t) => match t.duration_since(std::time::UNIX_EPOCH) {
            Ok(d) => i64::try_from(d.as_secs()).unwrap_or(i64::MAX),
            Err(e) => -i64::try_from(e.duration().as_secs()).unwrap_or(i64::MAX),
        },
        Err(_) => 0,
    }
}

/// Kind of a message file from its extension (`.eml` / `.emlx`, any case); `None` otherwise.
pub fn message_kind(path: &Path) -> Option<MailboxKind> {
    let ext = path.extension()?.to_str()?;
    if ext.eq_ignore_ascii_case("eml") {
        Some(MailboxKind::Eml)
    } else if ext.eq_ignore_ascii_case("emlx") {
        Some(MailboxKind::Emlx)
    } else {
        None
    }
}

/// Kind of the source at `path`: a directory is a `maildir` when it holds `cur/` or `new/`, a
/// `folder` otherwise; a file is decided by its extension (`.eml`, `.emlx`; `.mbox`, `.mbx` or
/// no extension, as Thunderbird folders: `mbox`; `.zip`: `archive_zip`; `.mbox.gz`, `.mbx.gz` or
/// `.gz` without an inner extension: `gzip`). Any other extension → `unsupported_file`.
pub fn detect_kind(path: &Path) -> Result<MailboxKind> {
    let meta = std::fs::metadata(path).map_err(|e| io_error(path, e))?;
    if meta.is_dir() {
        return Ok(if maildir::is_maildir(path) {
            MailboxKind::Maildir
        } else {
            MailboxKind::Folder
        });
    }
    if !meta.is_file() {
        return Err(AppError::Other(format!("{} is not a file", path.display())));
    }
    if let Some(kind) = message_kind(path) {
        return Ok(kind);
    }
    if archive::is_zip_name(path) {
        return Ok(MailboxKind::ArchiveZip);
    }
    match archive::gzip_name_kind(path) {
        Some(true) => return Ok(MailboxKind::Gzip),
        Some(false) => {
            // The compound extension names what was refused (`tar.gz`, `eml.gz`).
            let inner = path
                .file_stem()
                .and_then(|stem| Path::new(stem).extension())
                .map(|ext| ext.to_string_lossy().into_owned())
                .unwrap_or_default();
            return Err(unsupported_file(OsStr::new(&format!("{inner}.gz"))));
        }
        None => {}
    }
    match path.extension() {
        None => Ok(MailboxKind::Mbox),
        Some(ext) if ext.eq_ignore_ascii_case("mbox") || ext.eq_ignore_ascii_case("mbx") => {
            Ok(MailboxKind::Mbox)
        }
        Some(ext) => Err(unsupported_file(ext)),
    }
}

/// `unsupported_file` error for the extension `ext` (without the dot).
pub fn unsupported_file(ext: &OsStr) -> AppError {
    AppError::coded(
        ErrorCode::UnsupportedFile,
        [("extension", ext.to_string_lossy().to_lowercase())],
    )
}

/// Checks that the mbox file at `path` holds a message: a file of another kind may well be named
/// `.mbox`, or have no extension at all. `not_a_mailbox` otherwise. An empty file passes (Takeout
/// writes one for an empty mailbox), and so does a file whose first [`MBOX_SNIFF_BYTES`] settle
/// nothing (the middle of a cut mbox may start with a long attachment).
pub fn check_mbox_file(path: &Path) -> Result<()> {
    use std::io::Read;
    let mut file = std::fs::File::open(path).map_err(|e| io_error(path, e))?;
    let mut head = Vec::new();
    // Most files answer with their first line: the rest is read only when it does not.
    for limit in [SNIFF_BYTES, MBOX_SNIFF_BYTES] {
        let wanted = limit.saturating_sub(head.len() as u64);
        file.by_ref()
            .take(wanted)
            .read_to_end(&mut head)
            .map_err(|e| io_error(path, e))?;
        if !crate::mbox::splitter::split_mbox_bytes(&head).is_empty() {
            return Ok(());
        }
    }
    if head.trim_ascii().is_empty() || head.len() as u64 >= MBOX_SNIFF_BYTES {
        return Ok(());
    }
    Err(AppError::coded(
        ErrorCode::NotAMailbox,
        [(
            "name",
            path.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
        )],
    ))
}

/// Checks that the `.eml` / `.emlx` file at `path` starts with a message (header block);
/// `unsupported_file` otherwise.
pub fn check_message_file(path: &Path, kind: MailboxKind) -> Result<()> {
    use std::io::Read;
    let file = std::fs::File::open(path).map_err(|e| io_error(path, e))?;
    let mut head = Vec::new();
    file.take(SNIFF_BYTES)
        .read_to_end(&mut head)
        .map_err(|e| io_error(path, e))?;
    let message = if kind == MailboxKind::Emlx {
        emlx_message_start(&head).unwrap_or_default()
    } else {
        &head[..]
    };
    if looks_like_message(message) {
        Ok(())
    } else {
        Err(unsupported_file(path.extension().unwrap_or_default()))
    }
}

/// Message part of the start of an `.emlx` file: after the byte count line and within the
/// count; `None` if the first line is not a byte count or the count is zero.
fn emlx_message_start(head: &[u8]) -> Option<&[u8]> {
    let eol = memchr::memchr(b'\n', head)?;
    let count = parse_byte_count(head.get(..eol)?)?;
    if count == 0 {
        return None;
    }
    let message = head.get(eol + 1..)?;
    let within = usize::try_from(count)
        .unwrap_or(usize::MAX)
        .min(message.len());
    message.get(..within)
}

/// Byte count of the first line of an `.emlx` file (digits, surrounding spaces tolerated).
pub(crate) fn parse_byte_count(line: &[u8]) -> Option<u64> {
    let digits = line.trim_ascii();
    if digits.is_empty() || digits.len() > 19 || !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    std::str::from_utf8(digits).ok()?.parse().ok()
}

/// Does `head` (start of a file) hold an RFC 822 message? After an optional UTF-8 BOM and an
/// optional mbox `From ` envelope line, the first line must be a header field (`Name: value`,
/// name of printable ASCII characters). LF or CRLF line endings.
pub fn looks_like_message(head: &[u8]) -> bool {
    let head = head.strip_prefix(UTF8_BOM).unwrap_or(head);
    let mut lines = head.split(|b| *b == b'\n');
    let mut first = lines.next().unwrap_or_default();
    if first.starts_with(b"From ") && !is_header_field(first) {
        first = lines.next().unwrap_or_default();
    }
    is_header_field(first)
}

/// `Name: value` line (a name of printable ASCII characters other than `:`, spaces tolerated
/// before the colon as in the obsolete syntax).
pub(crate) fn is_header_field(line: &[u8]) -> bool {
    let name_len = line
        .iter()
        .position(|b| !(b'!'..=b'~').contains(b) || *b == b':')
        .unwrap_or(line.len());
    name_len > 0
        && line
            .get(name_len..)
            .map(|rest| rest.trim_ascii_start())
            .is_some_and(|rest| rest.starts_with(b":"))
}

/// Mail files of a source, in import order. `mbox`, `eml`, `emlx`, `gzip`, `archive_zip`: the
/// file itself (the parts of a split archive: [`archive::parts_signature`]). `folder`: `members`
/// if not empty (several files opened at once, each still a regular mail file inside `path`),
/// otherwise every mail file of the folder (see the module contract). `maildir`: its messages
/// ([`maildir::walk`]).
pub fn list_source(
    path: &Path,
    kind: MailboxKind,
    members: &[PathBuf],
    cancel: &AtomicBool,
) -> Result<SourceListing> {
    match kind {
        MailboxKind::Mbox
        | MailboxKind::Eml
        | MailboxKind::Emlx
        | MailboxKind::Gzip
        | MailboxKind::ArchiveZip => {
            let meta = std::fs::metadata(path).map_err(|e| io_error(path, e))?;
            if !meta.is_file() {
                return Err(AppError::Io(std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    format!("{} is not a file", path.display()),
                )));
            }
            Ok(SourceListing {
                files: vec![SourceFile {
                    path: path.to_path_buf(),
                    size: meta.len(),
                    mtime: mtime_secs(&meta),
                    label: None,
                }],
                unreadable: 0,
            })
        }
        MailboxKind::Folder if members.is_empty() => walk_folder(path, MAX_IMPORT_FILES, cancel),
        MailboxKind::Folder => list_members(path, members, MAX_IMPORT_FILES),
        MailboxKind::Maildir => maildir::walk(path, MAX_IMPORT_FILES, cancel),
    }
}

/// Signature of a listing (see [`SourceSignature`]).
pub fn signature_of(files: &[SourceFile]) -> SourceSignature {
    SourceSignature {
        size: files.iter().fold(0u64, |sum, f| sum.saturating_add(f.size)),
        mtime: files.iter().map(|f| f.mtime).max().unwrap_or(0),
        files: files.len() as u64,
        layout: layout_of(files),
    }
}

/// [`SourceSignature::layout`]: blake3 of the sorted `(label, message count)` pairs, 0 when no
/// file has a label.
fn layout_of(files: &[SourceFile]) -> u64 {
    let mut counts: std::collections::BTreeMap<&str, u64> = std::collections::BTreeMap::new();
    for label in files.iter().filter_map(|f| f.label.as_deref()) {
        *counts.entry(label).or_default() += 1;
    }
    if counts.is_empty() {
        return 0;
    }
    let mut hasher = blake3::Hasher::new();
    for (label, count) in counts {
        hasher.update(label.as_bytes());
        hasher.update(&[0]);
        hasher.update(&count.to_le_bytes());
    }
    let mut first = [0u8; 8];
    first.copy_from_slice(hasher.finalize().as_bytes().get(..8).unwrap_or(&[0; 8]));
    // Never 0, which stands for "no layout".
    u64::from_le_bytes(first).max(1)
}

/// Current signature of a source (walks a folder; `cancel` stops the walk).
pub fn source_signature(
    path: &Path,
    kind: MailboxKind,
    members: &[PathBuf],
    cancel: &AtomicBool,
) -> Result<SourceSignature> {
    list_source(path, kind, members, cancel).map(|listing| signature_of(&listing.files))
}

/// Common parent folder of several files (deepest folder containing all of them). `None` when
/// the only common folder is the root of a disk (or there is none, as for two Windows drives).
pub fn common_parent(paths: &[PathBuf]) -> Option<PathBuf> {
    let mut parents = paths.iter().map(|p| p.parent());
    let mut common: PathBuf = parents.next()??.to_path_buf();
    for parent in parents {
        let parent = parent?;
        while !parent.starts_with(&common) {
            common = common.parent()?.to_path_buf();
        }
    }
    common.file_name().is_some().then_some(common)
}

/// Quick check made when a folder is opened: it exists and holds a mail file. Stops at the
/// first mail file found; after [`PROBE_MAX_DIRS`] folders without one, gives up and leaves
/// the decision to the indexing job (cancellable). No mail file at all →
/// `no_mail_files_in_folder`.
pub fn probe_folder(root: &Path) -> Result<()> {
    let never = AtomicBool::new(false);
    let mut found = false;
    let end = walk(root, &never, PROBE_MAX_DIRS, &mut |_| {
        found = true;
        Ok(Visit::Stop)
    })?;
    if found || !end.complete {
        Ok(())
    } else {
        Err(AppError::coded(ErrorCode::NoMailFilesInFolder, []))
    }
}

fn walk_folder(root: &Path, cap: usize, cancel: &AtomicBool) -> Result<SourceListing> {
    let mut files = Vec::new();
    let end = walk(root, cancel, usize::MAX, &mut |file| {
        files.push(file);
        if files.len() > cap {
            return Err(too_many_files(cap));
        }
        Ok(Visit::Continue)
    })?;
    files.sort_by(|a, b| a.path.cmp(&b.path));
    if files.is_empty() {
        return Err(AppError::coded(ErrorCode::NoMailFilesInFolder, []));
    }
    Ok(SourceListing {
        files,
        unreadable: end.unreadable,
    })
}

enum Visit {
    Continue,
    Stop,
}

struct WalkEnd {
    /// Subfolders and entries that could not be read.
    unreadable: u64,
    /// Every folder was visited (no stop, no folder budget reached).
    complete: bool,
}

/// Visits the mail files of the folder `root` (see the module contract), depth first, at most
/// `max_dirs` folders.
fn walk(
    root: &Path,
    cancel: &AtomicBool,
    max_dirs: usize,
    on_file: &mut dyn FnMut(SourceFile) -> Result<Visit>,
) -> Result<WalkEnd> {
    let meta = std::fs::metadata(root).map_err(|e| io_error(root, e))?;
    if !meta.is_dir() {
        return Err(AppError::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("{} is not a folder", root.display()),
        )));
    }
    let mut unreadable = 0u64;
    let mut visited = 0usize;
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        if cancel.load(Ordering::SeqCst) {
            return Err(AppError::Cancelled);
        }
        if visited >= max_dirs {
            return Ok(WalkEnd {
                unreadable,
                complete: false,
            });
        }
        visited += 1;
        let entries = match std::fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(e) if dir == root => return Err(io_error(root, e)),
            Err(e) => {
                log::warn!("{} skipped: {e}", dir.display());
                unreadable += 1;
                continue;
            }
        };
        for entry in entries {
            let Ok(entry) = entry else {
                unreadable += 1;
                continue;
            };
            let name = entry.file_name();
            if name.as_encoded_bytes().starts_with(b".") {
                continue;
            }
            // Never follows a link (nor a Windows junction): `file_type` does not traverse it.
            let Ok(file_type) = entry.file_type() else {
                unreadable += 1;
                continue;
            };
            if file_type.is_symlink() {
                continue;
            }
            let path = entry.path();
            if !file_type.is_dir() && !(file_type.is_file() && message_kind(&path).is_some()) {
                continue;
            }
            let Ok(meta) = entry.metadata() else {
                unreadable += 1;
                continue;
            };
            if is_hidden(&meta) {
                continue;
            }
            if file_type.is_dir() {
                stack.push(path);
                continue;
            }
            // Opening `COM1.eml` on Windows opens the serial port, not the file.
            if cfg!(windows) && is_reserved_device_name(&name) {
                log::warn!("{} skipped: reserved device name", path.display());
                unreadable += 1;
                continue;
            }
            let file = SourceFile {
                path,
                size: meta.len(),
                mtime: mtime_secs(&meta),
                label: None,
            };
            if let Visit::Stop = on_file(file)? {
                return Ok(WalkEnd {
                    unreadable,
                    complete: false,
                });
            }
        }
    }
    Ok(WalkEnd {
        unreadable,
        complete: true,
    })
}

/// Is `name` a DOS device name (`CON`, `PRN`, `AUX`, `NUL`, `COM1`-`COM9`, `LPT1`-`LPT9`, also
/// with superscript digits), whatever its extension? Windows opens the device instead of a file
/// with such a name.
pub fn is_reserved_device_name(name: &OsStr) -> bool {
    let name = name.to_string_lossy();
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end_matches([' ', '.']);
    let upper = stem.to_uppercase();
    match upper.as_str() {
        "CON" | "PRN" | "AUX" | "NUL" => true,
        _ => {
            let Some(rest) = upper
                .strip_prefix("COM")
                .or_else(|| upper.strip_prefix("LPT"))
            else {
                return false;
            };
            let mut chars = rest.chars();
            matches!(
                (chars.next(), chars.next()),
                (Some('1'..='9' | '\u{b9}' | '\u{b2}' | '\u{b3}'), None)
            )
        }
    }
}

/// Files of a selection that are still regular mail files inside `root` (links, missing and
/// moved files are left out), sorted by path.
fn list_members(root: &Path, members: &[PathBuf], cap: usize) -> Result<SourceListing> {
    if !std::fs::metadata(root)
        .map_err(|e| io_error(root, e))?
        .is_dir()
    {
        return Err(AppError::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("{} is not a folder", root.display()),
        )));
    }
    if members.len() > cap {
        return Err(too_many_files(cap));
    }
    let mut files: Vec<SourceFile> = members
        .iter()
        .filter(|path| path.starts_with(root) && message_kind(path).is_some())
        .filter(|path| !(cfg!(windows) && path.file_name().is_some_and(is_reserved_device_name)))
        .filter_map(|path| {
            let meta = std::fs::symlink_metadata(path).ok()?;
            meta.is_file().then(|| SourceFile {
                path: path.clone(),
                size: meta.len(),
                mtime: mtime_secs(&meta),
                label: None,
            })
        })
        .collect();
    files.sort_by(|a, b| a.path.cmp(&b.path));
    files.dedup_by(|a, b| a.path == b.path);
    if files.is_empty() {
        return Err(AppError::coded(ErrorCode::NoMailFilesInFolder, []));
    }
    Ok(SourceListing {
        files,
        unreadable: 0,
    })
}

fn too_many_files(cap: usize) -> AppError {
    AppError::coded(ErrorCode::TooManyFiles, [("max", cap.to_string())])
}

/// Hidden through the file system: the hidden attribute on Windows, the `UF_HIDDEN` flag on
/// macOS (`chflags hidden`, set on `~/Library`).
#[cfg(windows)]
fn is_hidden(meta: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
    meta.file_attributes() & FILE_ATTRIBUTE_HIDDEN != 0
}

#[cfg(target_os = "macos")]
fn is_hidden(meta: &std::fs::Metadata) -> bool {
    use std::os::macos::fs::MetadataExt;
    const UF_HIDDEN: u32 = 0x8000;
    meta.st_flags() & UF_HIDDEN != 0
}

#[cfg(not(any(windows, target_os = "macos")))]
fn is_hidden(_meta: &std::fs::Metadata) -> bool {
    false
}

fn io_error(path: &Path, e: std::io::Error) -> AppError {
    AppError::Io(std::io::Error::new(
        e.kind(),
        format!("{}: {e}", path.display()),
    ))
}

#[cfg(test)]
mod tests;
