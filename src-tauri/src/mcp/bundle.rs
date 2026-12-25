//! Claude Desktop extension bundle (`.mcpb`, MCP Bundles, formerly DXT): a zip holding
//! `manifest.json`, a byte copy of the running executable under `server/` and `icon.png`.
//!
//! Contract: `docs/contracts.md`, "MCP bundles (v0.4.1)"; format:
//! <https://github.com/modelcontextprotocol/mcpb> (`MANIFEST.md`, manifest_version 0.3, the
//! current spec version and the default of the `mcpb` CLI).
//!
//! - The token is never embedded: it is a sensitive `user_config` field that Claude Desktop asks
//!   for at install time and passes in [`TOKEN_ENV`]. Nothing of the settings is read here.
//! - The tool list of the manifest comes from [`server::tool_definitions`], so it never drifts
//!   from what the server exposes.
//! - The bundle is written to a temporary file next to the destination (`.mbox-viewer-<pid>-<n>.mcpb.tmp`),
//!   then renamed over it ([`write_bundle_replacing`]) or linked to it without ever replacing a
//!   file ([`write_bundle`]). Temporary files left by a killed export are removed after 15 minutes.
//! - Used by the `export_mcp_bundle` command (native "Save as" dialog, which already confirmed an
//!   overwrite: [`write_bundle_replacing`]) and by `mbox-viewer --export-mcpb <path>` (CI and
//!   `scripts/package.sh`: [`write_bundle`], which never replaces an existing file).

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use serde::Serialize;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, System, ZipWriter};

use super::ExecutableWarning;
use super::server;
use super::snippets::{self, SERVER_NAME, TOKEN_ENV};
use crate::error::{AppError, Result};
use crate::messages::ErrorCode;

/// MCPB manifest specification version written into every bundle.
pub const MANIFEST_VERSION: &str = "0.3";
/// Name shown by Claude Desktop.
pub const DISPLAY_NAME: &str = "Mbox Viewer";
/// Default file name proposed by the "Save as" dialog.
pub const DEFAULT_FILE_NAME: &str = "Mbox Viewer.mcpb";
/// Extension of a bundle file (dialog filter).
pub const FILE_EXTENSION: &str = "mcpb";
/// First argument of the CLI mode.
pub const EXPORT_FLAG: &str = "--export-mcpb";
pub const HOMEPAGE: &str = "https://github.com/baptgb/mbox-viewer";
pub const DOCUMENTATION: &str = "https://github.com/baptgb/mbox-viewer#use-it-from-an-ai-agent-mcp";

/// Zip entry of the manifest.
pub const MANIFEST_ENTRY: &str = "manifest.json";
/// Zip entry of the icon (and `icon` field of the manifest).
pub const ICON_ENTRY: &str = "icon.png";
/// Unix mode of the server entry (executable).
pub const SERVER_MODE: u32 = 0o755;
/// Unix mode of the other entries.
const FILE_MODE: u32 = 0o644;
/// The app icon, 256x256 PNG.
pub const ICON: &[u8] = include_bytes!("../../icons/128x128@2x.png");

/// Command of the server in `mcp_config` (`${__dirname}` = the extracted bundle directory).
const COMMAND: &str = "${__dirname}/server/mbox-viewer";
const COMMAND_WIN32: &str = "${__dirname}/server/mbox-viewer.exe";
const TOKEN_PLACEHOLDER: &str = "${user_config.token}";

/// Platform a bundle is built for (the app ships for macOS, Windows and Linux).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BundlePlatform {
    Darwin,
    Win32,
    Linux,
}

impl BundlePlatform {
    /// The platform of the running executable.
    pub fn current() -> Self {
        if cfg!(windows) {
            BundlePlatform::Win32
        } else if cfg!(target_os = "linux") {
            BundlePlatform::Linux
        } else {
            BundlePlatform::Darwin
        }
    }

    /// Node.js `process.platform` value used by `compatibility.platforms`.
    pub fn name(self) -> &'static str {
        match self {
            BundlePlatform::Darwin => "darwin",
            BundlePlatform::Win32 => "win32",
            BundlePlatform::Linux => "linux",
        }
    }

    /// Zip entry of the server executable (`server.entry_point`).
    pub fn server_entry(self) -> &'static str {
        match self {
            BundlePlatform::Darwin | BundlePlatform::Linux => "server/mbox-viewer",
            BundlePlatform::Win32 => "server/mbox-viewer.exe",
        }
    }
}

/// What was written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BundleReport {
    /// Absolute path of the bundle.
    pub path: PathBuf,
    /// Size of the bundle in bytes.
    pub size: u64,
    pub manifest_version: String,
}

/// Writes the bundle to `dest`; refuses an existing destination (CLI mode: never replaces a
/// file silently).
pub fn write_bundle(
    dest: &Path,
    exe: &Path,
    version: &str,
    platform: BundlePlatform,
) -> Result<BundleReport> {
    write(dest, exe, version, platform, Existing::Refuse)
}

/// Writes the bundle to `dest`, replacing an existing file (the "Save as" dialog confirmed it).
pub fn write_bundle_replacing(
    dest: &Path,
    exe: &Path,
    version: &str,
    platform: BundlePlatform,
) -> Result<BundleReport> {
    write(dest, exe, version, platform, Existing::Replace)
}

/// What to do with an existing destination file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Existing {
    Refuse,
    Replace,
}

#[derive(Serialize)]
struct Manifest<'a> {
    manifest_version: &'static str,
    name: &'static str,
    display_name: &'static str,
    version: &'a str,
    description: &'static str,
    long_description: &'static str,
    author: Author,
    homepage: &'static str,
    documentation: &'static str,
    icon: &'static str,
    server: Server,
    tools: Vec<ManifestTool>,
    user_config: UserConfig,
    compatibility: Compatibility,
    keywords: &'static [&'static str],
    license: &'static str,
}

#[derive(Serialize)]
struct Author {
    name: &'static str,
    url: &'static str,
}

#[derive(Serialize)]
struct Server {
    #[serde(rename = "type")]
    kind: &'static str,
    entry_point: &'static str,
    mcp_config: McpConfig,
}

#[derive(Serialize)]
struct McpConfig {
    command: &'static str,
    args: [&'static str; 1],
    env: BTreeMap<&'static str, &'static str>,
    platform_overrides: BTreeMap<&'static str, PlatformOverride>,
}

#[derive(Serialize)]
struct PlatformOverride {
    command: &'static str,
}

#[derive(Serialize)]
struct ManifestTool {
    name: String,
    description: String,
}

#[derive(Serialize)]
struct UserConfig {
    token: UserConfigField,
}

#[derive(Serialize)]
struct UserConfigField {
    #[serde(rename = "type")]
    kind: &'static str,
    title: &'static str,
    description: &'static str,
    sensitive: bool,
    required: bool,
}

#[derive(Serialize)]
struct Compatibility {
    claude_desktop: &'static str,
    platforms: [&'static str; 1],
}

const DESCRIPTION: &str =
    "Search and read the mailboxes you share in Mbox Viewer, on your computer.";
const LONG_DESCRIPTION: &str = "Gives Claude access to the mailboxes you choose in Mbox Viewer: \
search them with Gmail-style queries, read messages, threads and the text of attached documents, \
count messages by sender, domain, month or label, find similar messages, list labels, tags and \
folders and, only if you allow it, tag and file messages or save attachments and export messages \
(chosen by id, by search or by virtual folder) into one folder.\n\n\
The server runs on your computer, opens no network port and reads the indexes of the app. \
Mbox Viewer must be installed and opened at least once, with the MCP server turned on and at \
least one mailbox shared in Settings, section MCP server (AI agents). Every request is \
recorded in an audit log, never the message contents.";
const AUTHOR: &str = "Mbox Viewer contributors";
const TOKEN_TITLE: &str = "Access token";
const TOKEN_DESCRIPTION: &str = "The access token of Mbox Viewer: open Mbox Viewer, go to \
Settings, section MCP server (AI agents), turn on the server and click Copy token, then paste it \
here.";
const KEYWORDS: &[&str] = &[
    "email",
    "mbox",
    "mail",
    "search",
    "gmail",
    "takeout",
    "thunderbird",
    "archive",
];

fn manifest(version: &str, platform: BundlePlatform) -> Manifest<'_> {
    let tools = server::tool_definitions()
        .into_iter()
        .map(|tool| ManifestTool {
            name: tool.name.into_owned(),
            description: tool.description.map(|d| d.into_owned()).unwrap_or_default(),
        })
        .collect();
    Manifest {
        manifest_version: MANIFEST_VERSION,
        name: SERVER_NAME,
        display_name: DISPLAY_NAME,
        version,
        description: DESCRIPTION,
        long_description: LONG_DESCRIPTION,
        author: Author {
            name: AUTHOR,
            url: HOMEPAGE,
        },
        homepage: HOMEPAGE,
        documentation: DOCUMENTATION,
        icon: ICON_ENTRY,
        server: Server {
            kind: "binary",
            entry_point: platform.server_entry(),
            mcp_config: McpConfig {
                command: COMMAND,
                args: ["--mcp"],
                env: BTreeMap::from([(TOKEN_ENV, TOKEN_PLACEHOLDER)]),
                platform_overrides: BTreeMap::from([(
                    "win32",
                    PlatformOverride {
                        command: COMMAND_WIN32,
                    },
                )]),
            },
        },
        tools,
        user_config: UserConfig {
            token: UserConfigField {
                kind: "string",
                title: TOKEN_TITLE,
                description: TOKEN_DESCRIPTION,
                sensitive: true,
                required: true,
            },
        },
        compatibility: Compatibility {
            claude_desktop: ">=0.10.0",
            platforms: [platform.name()],
        },
        keywords: KEYWORDS,
        license: "MIT",
    }
}

/// Pretty-printed `manifest.json` of a bundle.
pub fn manifest_json(version: &str, platform: BundlePlatform) -> String {
    // Plain structs of strings, booleans, arrays and string-keyed maps: serialisation cannot fail.
    serde_json::to_string_pretty(&manifest(version, platform)).unwrap_or_default()
}

/// `Some(bundle_temporary_location)` when `exe` runs from a location the export refuses:
/// translocated by Gatekeeper or on a mounted volume (a disk image or an external disk: the path
/// cannot tell them apart; the message names both), or on Linux removable media (`/media/`,
/// `/run/media/`). Development builds and
/// Windows paths that cannot be quoted in a command line are fine inside a bundle.
pub fn location_error(exe: &Path, platform: snippets::Platform) -> Option<AppError> {
    let exe = exe.to_string_lossy();
    match snippets::executable_warning(&exe, platform, false) {
        Some(ExecutableWarning::Translocated | ExecutableWarning::RemovableVolume) => {
            Some(AppError::coded(ErrorCode::BundleTemporaryLocation, []))
        }
        _ => None,
    }
}

/// Parses the process arguments: `None` when `argv[1]` is not [`EXPORT_FLAG`]; otherwise the
/// destination, or a usage error for stderr (exit code 2). Exactly one non-empty path must
/// follow; a path starting with `-` must be written `./-name`.
pub fn parse_export_args(args: &[String]) -> Option<std::result::Result<PathBuf, String>> {
    if args.get(1).map(String::as_str) != Some(EXPORT_FLAG) {
        return None;
    }
    Some(match args.get(2..).unwrap_or_default() {
        [path] if path.is_empty() => Err(format!("{EXPORT_FLAG} needs a destination path")),
        [path] if path.starts_with('-') => Err(format!(
            "{EXPORT_FLAG} takes a destination path, not an option (write ./{path} for a file \
             whose name starts with '-')"
        )),
        [path] => Ok(PathBuf::from(path)),
        [] => Err(format!(
            "{EXPORT_FLAG} needs a destination path, for example \"{DEFAULT_FILE_NAME}\""
        )),
        _ => Err(format!(
            "{EXPORT_FLAG} takes exactly one argument: the destination path"
        )),
    })
}

/// CLI mode: writes the bundle of the running executable to `dest` (the AppImage file when it
/// runs from one, see [`snippets::client_executable`]), prints its absolute path on stdout.
/// Returns the exit code (0, or 2 with a message on stderr).
pub fn run_export(dest: &Path) -> i32 {
    super::attach_parent_console();
    let exe = match snippets::client_executable() {
        Ok(exe) => exe,
        Err(e) => return export_error(&format!("cannot locate the running executable: {e}")),
    };
    match write_bundle(
        dest,
        &exe,
        env!("CARGO_PKG_VERSION"),
        BundlePlatform::current(),
    ) {
        Ok(report) => {
            let mut out = std::io::stdout().lock();
            // The bundle is written: a closed stdout does not make the export fail.
            let _ = writeln!(out, "{}", report.path.display()).and_then(|()| out.flush());
            0
        }
        Err(e) => export_error(&e.to_string()),
    }
}

/// Directory of `dest` (`.` for a bare file name).
fn parent_dir(dest: &Path) -> &Path {
    match dest.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    }
}

/// Makes temporary names unique within the process (the process id covers the others).
static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);
/// Temporary files are `.mbox-viewer-<pid>-<n>.mcpb.tmp` next to the destination: same volume
/// (the final rename or link stays atomic), and a bounded name whatever the destination name.
const TMP_PREFIX: &str = ".mbox-viewer-";
const TMP_SUFFIX: &str = ".mcpb.tmp";
/// Age after which a temporary file of ours is left over by a killed export.
const STALE_AFTER: Duration = Duration::from_secs(15 * 60);

/// A new temporary file name, unique on the machine.
fn temporary_name() -> String {
    format!(
        "{TMP_PREFIX}{}-{}{TMP_SUFFIX}",
        std::process::id(),
        TMP_COUNTER.fetch_add(1, Ordering::Relaxed)
    )
}

/// Whether `name` has the exact shape of [`temporary_name`].
fn is_temporary_name(name: &str) -> bool {
    let Some(ids) = name
        .strip_prefix(TMP_PREFIX)
        .and_then(|rest| rest.strip_suffix(TMP_SUFFIX))
    else {
        return false;
    };
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    ids.split_once('-')
        .is_some_and(|(pid, n)| digits(pid) && digits(n))
}

/// Best effort: removes the temporary files of ours in `dir` that no export has written to for
/// [`STALE_AFTER`] (an export killed while it was writing). Never follows a symbolic link and
/// never removes anything but a regular file.
fn remove_stale_temporaries(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let now = SystemTime::now();
    for entry in entries.flatten() {
        if !entry.file_name().to_str().is_some_and(is_temporary_name) {
            continue;
        }
        // `DirEntry::metadata` does not follow symbolic links.
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let stale = meta
            .modified()
            .ok()
            .and_then(|modified| now.duration_since(modified).ok())
            .is_some_and(|age| age >= STALE_AFTER);
        if meta.file_type().is_file() && stale {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// Whether `dest` ends in a path separator or in `<separator>.`: it names a folder, whatever
/// `Path::file_name` says (it ignores both).
fn is_folder_path(dest: &Path) -> bool {
    let text = dest.as_os_str().to_string_lossy();
    let text = text
        .strip_suffix('.')
        .filter(|rest| !rest.is_empty())
        .unwrap_or(&text);
    text.ends_with(std::path::is_separator)
}

fn already_exists(dest: &Path) -> AppError {
    AppError::Other(format!(
        "{} already exists: delete it or choose another name",
        dest.display()
    ))
}

fn write(
    dest: &Path,
    exe: &Path,
    version: &str,
    platform: BundlePlatform,
    existing: Existing,
) -> Result<BundleReport> {
    write_with(dest, exe, version, platform, existing, &mut || {})
}

/// [`write`], with `before_publish` called once the temporary file is complete (tests: another
/// program creating the destination meanwhile).
fn write_with(
    dest: &Path,
    exe: &Path,
    version: &str,
    platform: BundlePlatform,
    existing: Existing,
    before_publish: &mut dyn FnMut(),
) -> Result<BundleReport> {
    if is_folder_path(dest) {
        return Err(AppError::Other(format!(
            "{} is a folder path: give a file name",
            dest.display()
        )));
    }
    let file_name = dest
        .file_name()
        .ok_or_else(|| AppError::Other(format!("{}: not a file path", dest.display())))?;
    let parent = parent_dir(dest);
    if !parent.is_dir() {
        return Err(AppError::Other(format!(
            "the folder {} does not exist",
            parent.display()
        )));
    }
    match std::fs::symlink_metadata(dest) {
        Ok(meta) if meta.is_dir() => {
            return Err(AppError::Other(format!("{} is a folder", dest.display())));
        }
        // Early answer: the publication below refuses it again, atomically.
        Ok(_) if existing == Existing::Refuse => return Err(already_exists(dest)),
        Ok(_) if same_file(dest, exe) => {
            return Err(AppError::Other(format!(
                "{} is the running executable: choose another name",
                dest.display()
            )));
        }
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    let mut source = std::fs::File::open(exe).map_err(|e| {
        AppError::Other(format!("cannot read the executable {}: {e}", exe.display()))
    })?;
    let exe_len = source.metadata()?.len();

    remove_stale_temporaries(parent);
    let tmp = parent.join(temporary_name());
    // `create_new`: never follows or reuses a file planted under the temporary name.
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)?;
    let written = (|| -> Result<()> {
        let mut zip = ZipWriter::new(file);
        let options = SimpleFileOptions::default()
            .system(System::Unix)
            .compression_method(CompressionMethod::Deflated)
            .unix_permissions(FILE_MODE);
        zip.start_file(MANIFEST_ENTRY, options).map_err(zip_error)?;
        zip.write_all(manifest_json(version, platform).as_bytes())?;
        let server_options = options
            .unix_permissions(SERVER_MODE)
            .large_file(exe_len >= u64::from(u32::MAX));
        zip.start_file(platform.server_entry(), server_options)
            .map_err(zip_error)?;
        let copied = std::io::copy(&mut source, &mut zip)?;
        if copied != exe_len {
            return Err(AppError::Other(format!(
                "the executable {} changed while it was copied",
                exe.display()
            )));
        }
        // PNG data is already compressed.
        zip.start_file(
            ICON_ENTRY,
            options.compression_method(CompressionMethod::Stored),
        )
        .map_err(zip_error)?;
        zip.write_all(ICON)?;
        let file = zip.finish().map_err(zip_error)?;
        file.sync_all()?;
        drop(file);
        before_publish();
        publish(&tmp, dest, existing)
    })();
    if let Err(e) = written {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    let size = std::fs::metadata(dest)?.len();
    // Symbolic links and `..` resolved in the folder, so that the path names the written file.
    let path = match crate::state::canonical_path(parent) {
        Ok(parent) => parent.join(file_name),
        Err(_) => std::path::absolute(dest)?,
    };
    Ok(BundleReport {
        path,
        size,
        manifest_version: MANIFEST_VERSION.to_string(),
    })
}

/// Gives the complete temporary file `tmp` its final name `dest`.
///
/// - [`Existing::Replace`]: an atomic rename, which replaces `dest`.
/// - [`Existing::Refuse`]: never replaces a file, even one created after the early check: a hard
///   link fails atomically when `dest` exists (then `tmp` is removed). Where the file system has
///   no hard links (FAT, exFAT, some network shares), the bytes are copied into a file created
///   with `create_new`.
///
/// On an error, the caller removes `tmp`.
fn publish(tmp: &Path, dest: &Path, existing: Existing) -> Result<()> {
    match existing {
        Existing::Replace => std::fs::rename(tmp, dest)?,
        Existing::Refuse => {
            match std::fs::hard_link(tmp, dest) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    return Err(already_exists(dest));
                }
                Err(_) => copy_new(tmp, dest)?,
            }
            // `dest` is complete; a temporary file that cannot be removed now is removed as
            // stale by a later export.
            let _ = std::fs::remove_file(tmp);
        }
    }
    Ok(())
}

/// Copies `source` into `dest`, created with `create_new` (refused when it exists, symbolic links
/// included). A failed copy removes `dest`.
fn copy_new(source: &Path, dest: &Path) -> Result<()> {
    let mut input = std::fs::File::open(source)?;
    let mut output = match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(dest)
    {
        Ok(output) => output,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            return Err(already_exists(dest));
        }
        Err(e) => return Err(e.into()),
    };
    let copied = std::io::copy(&mut input, &mut output).and_then(|_| output.sync_all());
    if let Err(e) = copied {
        drop(output);
        let _ = std::fs::remove_file(dest);
        return Err(e.into());
    }
    Ok(())
}

/// Whether `a` and `b` resolve to the same file.
fn same_file(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

fn zip_error(e: zip::result::ZipError) -> AppError {
    match e {
        zip::result::ZipError::Io(e) => AppError::Io(e),
        other => AppError::Other(format!("cannot write the bundle: {other}")),
    }
}

/// Writes a usage or export error to stderr and returns [`super::EXIT_CONFIG`].
pub fn export_error(message: &str) -> i32 {
    super::attach_parent_console();
    eprintln!("mbox-viewer {EXPORT_FLAG}: {message}");
    super::EXIT_CONFIG
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    use std::io::Read;

    const VERSION: &str = "9.8.7";

    fn manifest(platform: BundlePlatform) -> Value {
        serde_json::from_str(&manifest_json(VERSION, platform)).expect("valid JSON")
    }

    fn keys(value: &Value) -> Vec<String> {
        let mut keys: Vec<String> = value.as_object().expect("object").keys().cloned().collect();
        keys.sort();
        keys
    }

    fn sorted(names: &[&str]) -> Vec<String> {
        let mut names: Vec<String> = names.iter().map(|n| n.to_string()).collect();
        names.sort();
        names
    }

    #[test]
    fn manifest_follows_the_contract() {
        for platform in [
            BundlePlatform::Darwin,
            BundlePlatform::Win32,
            BundlePlatform::Linux,
        ] {
            let m = manifest(platform);
            assert_eq!(
                keys(&m),
                sorted(&[
                    "manifest_version",
                    "name",
                    "display_name",
                    "version",
                    "description",
                    "long_description",
                    "author",
                    "homepage",
                    "documentation",
                    "icon",
                    "server",
                    "tools",
                    "user_config",
                    "compatibility",
                    "keywords",
                    "license",
                ])
            );
            assert_eq!(m["manifest_version"], "0.3");
            assert_eq!(m["name"], "mbox-viewer");
            assert_eq!(m["display_name"], "Mbox Viewer");
            assert_eq!(m["version"], VERSION);
            assert!(
                m["description"]
                    .as_str()
                    .is_some_and(|d| !d.is_empty() && d.len() < 200)
            );
            assert!(
                m["long_description"]
                    .as_str()
                    .is_some_and(|d| d.contains("Mbox Viewer"))
            );
            assert_eq!(keys(&m["author"]), sorted(&["name", "url"]));
            assert_eq!(m["author"]["url"], HOMEPAGE);
            assert!(m["author"]["name"].as_str().is_some_and(|n| !n.is_empty()));
            assert_eq!(m["homepage"], HOMEPAGE);
            assert_eq!(m["documentation"], DOCUMENTATION);
            assert_eq!(m["icon"], "icon.png");
            assert_eq!(m["license"], "MIT");
            assert!(
                m["keywords"]
                    .as_array()
                    .is_some_and(|k| k.iter().all(Value::is_string) && !k.is_empty())
            );

            assert_eq!(
                keys(&m["server"]),
                sorted(&["type", "entry_point", "mcp_config"])
            );
            assert_eq!(m["server"]["type"], "binary");
            assert_eq!(m["server"]["entry_point"], platform.server_entry());
            assert_eq!(
                m["server"]["mcp_config"],
                json!({
                    "command": "${__dirname}/server/mbox-viewer",
                    "args": ["--mcp"],
                    "env": { "MBOX_VIEWER_MCP_TOKEN": "${user_config.token}" },
                    "platform_overrides": {
                        "win32": { "command": "${__dirname}/server/mbox-viewer.exe" }
                    }
                })
            );

            assert_eq!(keys(&m["user_config"]), vec!["token".to_string()]);
            let token = &m["user_config"]["token"];
            assert_eq!(
                keys(token),
                sorted(&["type", "title", "description", "sensitive", "required"])
            );
            assert_eq!(token["type"], "string");
            assert_eq!(token["sensitive"], true);
            assert_eq!(token["required"], true);
            assert!(token["title"].as_str().is_some_and(|t| !t.is_empty()));
            let description = token["description"].as_str().expect("description");
            assert!(
                description.contains("Mbox Viewer") && description.contains("Copy token"),
                "{description}"
            );

            assert_eq!(
                m["compatibility"],
                json!({ "claude_desktop": ">=0.10.0", "platforms": [platform.name()] })
            );
        }
        assert_eq!(BundlePlatform::Darwin.name(), "darwin");
        assert_eq!(BundlePlatform::Win32.name(), "win32");
        assert_eq!(
            BundlePlatform::Win32.server_entry(),
            "server/mbox-viewer.exe"
        );
        assert_eq!(BundlePlatform::Linux.name(), "linux");
        assert_eq!(BundlePlatform::Linux.server_entry(), "server/mbox-viewer");
    }

    #[test]
    fn the_linux_manifest_runs_the_bare_executable() {
        // Linux takes the default command (no override), like macOS, and declares only itself.
        let m = manifest(BundlePlatform::Linux);
        assert_eq!(m["server"]["entry_point"], "server/mbox-viewer");
        assert_eq!(
            m["server"]["mcp_config"]["command"],
            "${__dirname}/server/mbox-viewer"
        );
        assert_eq!(m["compatibility"]["platforms"], json!(["linux"]));
        let current = BundlePlatform::current();
        #[cfg(target_os = "linux")]
        assert_eq!(current, BundlePlatform::Linux);
        #[cfg(target_os = "macos")]
        assert_eq!(current, BundlePlatform::Darwin);
        #[cfg(windows)]
        assert_eq!(current, BundlePlatform::Win32);
        let _ = current;
    }

    /// Linux packages (v0.5.1): the AppImage and the .deb are built next to the macOS and
    /// Windows bundles, the `.mbox` association is shared, and the .deb does not repeat the
    /// WebKitGTK and GTK dependencies that the Tauri CLI always adds (`libwebkit2gtk-4.1-0`,
    /// `libgtk-3-0`).
    #[test]
    fn linux_packages_are_configured() {
        let conf: Value =
            serde_json::from_str(include_str!("../../tauri.conf.json")).expect("tauri.conf.json");
        let bundle = &conf["bundle"];
        let targets: Vec<&str> = bundle["targets"]
            .as_array()
            .expect("targets")
            .iter()
            .filter_map(Value::as_str)
            .collect();
        for target in ["app", "dmg", "nsis", "appimage", "deb"] {
            assert!(
                targets.contains(&target),
                "{target} missing from {targets:?}"
            );
        }
        assert!(bundle["category"].as_str().is_some_and(|c| !c.is_empty()));
        assert!(
            bundle["shortDescription"]
                .as_str()
                .is_some_and(|d| !d.is_empty())
        );
        assert!(
            bundle["longDescription"]
                .as_str()
                .is_some_and(|d| !d.is_empty())
        );
        let association = &bundle["fileAssociations"][0];
        assert_eq!(association["ext"], json!(["mbox"]));
        assert_eq!(association["mimeType"], "application/mbox");
        let deb = &bundle["linux"]["deb"];
        assert_eq!(deb["section"], "mail");
        let depends: Vec<&str> = deb["depends"]
            .as_array()
            .expect("deb depends")
            .iter()
            .filter_map(Value::as_str)
            .collect();
        assert!(depends.contains(&"xdg-utils"), "{depends:?}");
        for added_by_tauri in ["libwebkit2gtk-4.1-0", "libgtk-3-0"] {
            assert!(
                !depends.contains(&added_by_tauri),
                "{added_by_tauri} would be listed twice"
            );
        }
        // The PNG icons the Linux bundlers install exist.
        for icon in bundle["icon"]
            .as_array()
            .expect("icons")
            .iter()
            .filter_map(Value::as_str)
        {
            let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(icon);
            assert!(path.is_file(), "{}", path.display());
        }
    }

    #[test]
    fn manifest_tools_are_the_server_tools() {
        let m = manifest(BundlePlatform::Darwin);
        let tools = m["tools"].as_array().expect("tools");
        let expected = server::tool_definitions();
        assert_eq!(tools.len(), expected.len());
        assert!(tools.len() >= 13);
        for (entry, tool) in tools.iter().zip(&expected) {
            assert_eq!(keys(entry), sorted(&["name", "description"]));
            assert_eq!(entry["name"], tool.name.as_ref());
            assert_eq!(entry["description"].as_str(), tool.description.as_deref());
        }
        // v0.7: an export can select the messages of a virtual folder.
        let export = tools
            .iter()
            .find(|t| t["name"] == "export_messages")
            .expect("export_messages");
        assert!(
            export["description"]
                .as_str()
                .is_some_and(|d| d.contains("virtual folder"))
        );
        assert!(m["long_description"].as_str().is_some_and(|d| {
            d.contains("export messages (chosen by id, by search or by virtual folder)")
        }));
    }

    #[test]
    fn manifest_holds_no_token_and_no_em_dash() {
        let text = manifest_json(VERSION, BundlePlatform::Darwin);
        assert!(text.contains(TOKEN_PLACEHOLDER));
        let hex_run = text
            .split(|c: char| !c.is_ascii_hexdigit())
            .map(str::len)
            .max()
            .unwrap_or(0);
        assert!(hex_run < 32, "a token-like hex run is in the manifest");
        assert!(!text.contains('\u{2014}'));
    }

    fn fake_exe(dir: &Path) -> (PathBuf, Vec<u8>) {
        let exe = dir.join("mbox-viewer-bin");
        let bytes: Vec<u8> = (0..200_000u32)
            .map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8)
            .collect();
        std::fs::write(&exe, &bytes).expect("exe");
        (exe, bytes)
    }

    fn entries(path: &Path) -> BTreeMap<String, (Vec<u8>, Option<u32>)> {
        let file = std::fs::File::open(path).expect("open bundle");
        let mut archive = zip::ZipArchive::new(file).expect("zip");
        let mut out = BTreeMap::new();
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i).expect("entry");
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).expect("read entry");
            out.insert(entry.name().expect("entry name").into_owned(), (bytes, entry.unix_mode()));
        }
        out
    }

    fn dir_names(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .expect("dir")
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn bundle_layout_contents_and_modes() {
        let tmp = tempfile::tempdir().expect("tmp");
        let (exe, bytes) = fake_exe(tmp.path());
        let out = tmp.path().join("out");
        std::fs::create_dir(&out).expect("out");
        for platform in [
            BundlePlatform::Darwin,
            BundlePlatform::Win32,
            BundlePlatform::Linux,
        ] {
            let dest = out.join(format!("{}.mcpb", platform.name()));
            let report = write_bundle(&dest, &exe, VERSION, platform).expect("written");
            assert_eq!(
                report.path,
                crate::state::canonical_path(&dest).expect("canonical")
            );
            assert_eq!(report.manifest_version, "0.3");
            assert_eq!(report.size, std::fs::metadata(&dest).expect("meta").len());
            let entries = entries(&dest);
            assert_eq!(
                entries.keys().cloned().collect::<Vec<_>>(),
                sorted(&["manifest.json", "icon.png", platform.server_entry()])
            );
            let (server, server_mode) = &entries[platform.server_entry()];
            assert_eq!(server, &bytes);
            assert_eq!(server_mode.map(|m| m & 0o777), Some(0o755));
            let (icon, icon_mode) = &entries["icon.png"];
            assert_eq!(icon.as_slice(), ICON);
            assert!(icon.starts_with(b"\x89PNG"));
            assert_eq!(icon_mode.map(|m| m & 0o777), Some(0o644));
            let (manifest, _) = &entries["manifest.json"];
            assert_eq!(
                String::from_utf8_lossy(manifest),
                manifest_json(VERSION, platform)
            );
        }
        // No temporary file left behind.
        assert_eq!(
            dir_names(&out),
            sorted(&["darwin.mcpb", "linux.mcpb", "win32.mcpb"])
        );
    }

    #[test]
    fn write_refusals() {
        let tmp = tempfile::tempdir().expect("tmp");
        let (exe, _) = fake_exe(tmp.path());
        let p = BundlePlatform::Darwin;

        // Missing parent directory.
        let missing = tmp.path().join("nope").join("x.mcpb");
        assert!(write_bundle(&missing, &exe, VERSION, p).is_err());
        assert!(write_bundle_replacing(&missing, &exe, VERSION, p).is_err());
        assert!(!tmp.path().join("nope").exists());

        // A directory as destination.
        let folder = tmp.path().join("folder.mcpb");
        std::fs::create_dir(&folder).expect("dir");
        assert!(write_bundle(&folder, &exe, VERSION, p).is_err());
        assert!(write_bundle_replacing(&folder, &exe, VERSION, p).is_err());
        assert!(folder.is_dir());

        // A path ending in a separator (or in `/.`) names a folder, even a missing one or an
        // existing file: refused before anything is written.
        let sep = std::path::MAIN_SEPARATOR;
        std::fs::write(tmp.path().join("file.mcpb"), b"keep me").expect("write");
        for raw in [
            format!("newdir{sep}"),
            format!("x.mcpb{sep}"),
            format!("x.mcpb{sep}."),
            format!("file.mcpb{sep}"),
            format!("folder.mcpb{sep}"),
        ] {
            let dest = tmp.path().join(&raw);
            for result in [
                write_bundle(&dest, &exe, VERSION, p),
                write_bundle_replacing(&dest, &exe, VERSION, p),
            ] {
                let err = result.expect_err(&raw);
                assert!(
                    err.to_string()
                        .contains("is a folder path: give a file name"),
                    "{raw}: {err}"
                );
            }
        }
        assert_eq!(
            std::fs::read(tmp.path().join("file.mcpb")).expect("read"),
            b"keep me"
        );
        std::fs::remove_file(tmp.path().join("file.mcpb")).expect("remove");

        // Existing file: refused by the CLI variant (untouched), replaced by the dialog variant.
        let existing = tmp.path().join("existing.mcpb");
        std::fs::write(&existing, b"keep me").expect("write");
        let err = write_bundle(&existing, &exe, VERSION, p).expect_err("refused");
        assert!(err.to_string().contains("already exists"), "{err}");
        assert_eq!(std::fs::read(&existing).expect("read"), b"keep me");
        write_bundle_replacing(&existing, &exe, VERSION, p).expect("replaced");
        assert!(entries(&existing).contains_key("manifest.json"));

        // Never overwrite the executable itself.
        assert!(write_bundle_replacing(&exe, &exe, VERSION, p).is_err());
        assert_eq!(std::fs::metadata(&exe).expect("exe").len(), 200_000);

        // Missing executable.
        let ghost = tmp.path().join("ghost");
        assert!(write_bundle(&tmp.path().join("g.mcpb"), &ghost, VERSION, p).is_err());

        // Only the files created above remain (no temporary file).
        assert_eq!(
            dir_names(tmp.path()),
            sorted(&["existing.mcpb", "folder.mcpb", "mbox-viewer-bin"])
        );
    }

    #[test]
    fn the_cli_variant_never_replaces_a_file_created_during_the_write() {
        let tmp = tempfile::tempdir().expect("tmp");
        let (exe, _) = fake_exe(tmp.path());
        let out = tmp.path().join("out");
        std::fs::create_dir(&out).expect("out");
        let dest = out.join("Mbox Viewer.mcpb");
        // Another program creates the destination after the existence check, while the bundle
        // is being compressed.
        let err = write_with(
            &dest,
            &exe,
            VERSION,
            BundlePlatform::Darwin,
            Existing::Refuse,
            &mut || {
                std::fs::write(&dest, b"keep me").expect("racing write");
            },
        )
        .expect_err("refused");
        assert!(
            err.to_string()
                .contains("already exists: delete it or choose another name"),
            "{err}"
        );
        assert_eq!(std::fs::read(&dest).expect("read"), b"keep me");
        assert_eq!(dir_names(&out), vec!["Mbox Viewer.mcpb".to_string()]);

        // The dialog variant (the user confirmed a replacement) replaces it.
        std::fs::remove_file(&dest).expect("remove");
        write_with(
            &dest,
            &exe,
            VERSION,
            BundlePlatform::Darwin,
            Existing::Replace,
            &mut || {
                std::fs::write(&dest, b"replace me").expect("racing write");
            },
        )
        .expect("replaced");
        assert!(entries(&dest).contains_key("manifest.json"));
        assert_eq!(dir_names(&out), vec!["Mbox Viewer.mcpb".to_string()]);
    }

    #[test]
    fn the_copy_fallback_never_replaces_a_file() {
        // Used when the file system has no hard links (FAT, exFAT, some network shares).
        let tmp = tempfile::tempdir().expect("tmp");
        let source = tmp.path().join("source.tmp");
        std::fs::write(&source, b"bundle bytes").expect("write");
        let existing = tmp.path().join("existing.mcpb");
        std::fs::write(&existing, b"keep me").expect("write");
        let err = copy_new(&source, &existing).expect_err("refused");
        assert!(err.to_string().contains("already exists"), "{err}");
        assert_eq!(std::fs::read(&existing).expect("read"), b"keep me");

        let fresh = tmp.path().join("fresh.mcpb");
        copy_new(&source, &fresh).expect("copied");
        assert_eq!(std::fs::read(&fresh).expect("read"), b"bundle bytes");

        // A failed copy removes the file it created.
        let ghost = tmp.path().join("ghost.tmp");
        let other = tmp.path().join("other.mcpb");
        assert!(copy_new(&ghost, &other).is_err());
        assert!(!other.exists());
    }

    #[test]
    fn a_long_file_name_fits_with_its_temporary_name() {
        let tmp = tempfile::tempdir().expect("tmp");
        let (exe, _) = fake_exe(tmp.path());
        let out = tmp.path().join("out");
        std::fs::create_dir(&out).expect("out");
        // 250 bytes: a valid name (the limit is 255 on APFS, NTFS and ext4).
        let name = format!("{}.mcpb", "a".repeat(245));
        let dest = out.join(&name);
        write_bundle(&dest, &exe, VERSION, BundlePlatform::Darwin).expect("written");
        assert_eq!(dir_names(&out), vec![name]);
    }

    #[test]
    fn temporary_names_are_short_and_recognised() {
        let name = temporary_name();
        assert!(name.len() < 64, "{name}");
        assert!(is_temporary_name(&name), "{name}");
        for other in [
            ".mbox-viewer-notes.mcpb.tmp",
            ".mbox-viewer-1-.mcpb.tmp",
            ".mbox-viewer--1.mcpb.tmp",
            ".mbox-viewer-12-3.mcpb",
            "mbox-viewer-12-3.mcpb.tmp",
            ".Mbox Viewer.mcpb.12.3.tmp",
        ] {
            assert!(!is_temporary_name(other), "{other}");
        }
        assert!(is_temporary_name(".mbox-viewer-12-3.mcpb.tmp"));
    }

    #[test]
    fn stale_temporary_files_are_removed_before_writing() {
        let tmp = tempfile::tempdir().expect("tmp");
        let (exe, _) = fake_exe(tmp.path());
        let out = tmp.path().join("out");
        std::fs::create_dir(&out).expect("out");
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
        let make = |name: &str, age: Option<std::time::SystemTime>| {
            let file = std::fs::File::create(out.join(name)).expect("create");
            if let Some(age) = age {
                file.set_modified(age).expect("set mtime");
            }
        };
        // Left by an export that was killed an hour ago: removed.
        make(".mbox-viewer-4242-0.mcpb.tmp", Some(old));
        // An export in progress in another process: kept.
        make(".mbox-viewer-4243-0.mcpb.tmp", None);
        // Not ours: kept, however old.
        make(".mbox-viewer-notes.mcpb.tmp", Some(old));
        make("report.mcpb.tmp", Some(old));
        // A folder with a temporary name is never removed.
        std::fs::create_dir(out.join(".mbox-viewer-4244-0.mcpb.tmp")).expect("dir");

        write_bundle(&out.join("x.mcpb"), &exe, VERSION, BundlePlatform::Darwin).expect("written");
        assert_eq!(
            dir_names(&out),
            sorted(&[
                ".mbox-viewer-4243-0.mcpb.tmp",
                ".mbox-viewer-4244-0.mcpb.tmp",
                ".mbox-viewer-notes.mcpb.tmp",
                "report.mcpb.tmp",
                "x.mcpb",
            ])
        );
    }

    #[cfg(unix)]
    #[test]
    fn the_reported_path_is_canonical() {
        let tmp = tempfile::tempdir().expect("tmp");
        let (exe, _) = fake_exe(tmp.path());
        let real = tmp.path().join("real");
        std::fs::create_dir_all(real.join("a")).expect("dirs");
        let link = tmp.path().join("link");
        std::os::unix::fs::symlink(real.join("a"), &link).expect("symlink");
        // `link/../x.mcpb` is `real/x.mcpb` for the file system, not `<tmp>/x.mcpb`.
        let dest = link.join("..").join("x.mcpb");
        let report = write_bundle(&dest, &exe, VERSION, BundlePlatform::Darwin).expect("written");
        let expected = std::fs::canonicalize(&real)
            .expect("canonical")
            .join("x.mcpb");
        assert_eq!(report.path, expected);
        assert!(report.path.is_file());
        assert!(!tmp.path().join("x.mcpb").exists());
    }

    #[test]
    fn a_bare_file_name_lives_in_the_current_directory() {
        // `Path::parent` of a bare file name is empty: it means the current directory.
        assert_eq!(parent_dir(Path::new("Mbox Viewer.mcpb")), Path::new("."));
        assert_eq!(parent_dir(Path::new("out/x.mcpb")), Path::new("out"));
        assert_eq!(parent_dir(Path::new("/tmp/x.mcpb")), Path::new("/tmp"));
    }

    #[test]
    fn temporary_locations_are_refused() {
        let posix = snippets::Platform::Posix;
        for exe in [
            "/private/var/folders/x/AppTranslocation/ABC/d/Mbox Viewer.app/Contents/MacOS/mbox-viewer",
            "/Volumes/Mbox Viewer/Mbox Viewer.app/Contents/MacOS/mbox-viewer",
        ] {
            let err = location_error(Path::new(exe), posix).expect("refused");
            assert_eq!(
                err.code(),
                Some(ErrorCode::BundleTemporaryLocation),
                "{exe}"
            );
        }
        // An app kept on an external disk is refused too (the path cannot tell it from a disk
        // image), and the message names that case.
        let external = "/Volumes/SSD/Applications/Mbox Viewer.app/Contents/MacOS/mbox-viewer";
        let err = location_error(Path::new(external), posix).expect("refused");
        let message = err.to_string();
        for cause in ["quarantined download", "disk image", "external disk"] {
            assert!(message.contains(cause), "{message}");
        }
        for exe in [
            "/Applications/Mbox Viewer.app/Contents/MacOS/mbox-viewer",
            "/Users/me/src/mbox-viewer/src-tauri/target/debug/mbox-viewer",
        ] {
            assert!(location_error(Path::new(exe), posix).is_none(), "{exe}");
        }
        // A Windows path that cannot be quoted in a command line is fine inside a bundle.
        let windows = snippets::Platform::Windows;
        assert!(location_error(Path::new(r"C:\100%\mbox-viewer.exe"), windows).is_none());
        assert!(
            location_error(
                Path::new(r"C:\Program Files\Mbox Viewer\mbox-viewer.exe"),
                windows
            )
            .is_none()
        );
    }

    fn argv(rest: &[&str]) -> Vec<String> {
        std::iter::once("mbox-viewer")
            .chain(rest.iter().copied())
            .map(str::to_string)
            .collect()
    }

    #[test]
    fn export_arguments() {
        assert_eq!(parse_export_args(&argv(&[])), None);
        assert_eq!(parse_export_args(&argv(&["--mcp"])), None);
        assert_eq!(
            parse_export_args(&argv(&["/tmp/a.mbox", "--export-mcpb"])),
            None
        );
        assert_eq!(
            parse_export_args(&argv(&["--export-mcpb", "/tmp/x.mcpb"])),
            Some(Ok(PathBuf::from("/tmp/x.mcpb")))
        );
        assert_eq!(
            parse_export_args(&argv(&["--export-mcpb", "Mbox Viewer.mcpb"])),
            Some(Ok(PathBuf::from("Mbox Viewer.mcpb")))
        );
        for rest in [
            vec!["--export-mcpb"],
            vec!["--export-mcpb", ""],
            vec!["--export-mcpb", "a.mcpb", "b.mcpb"],
            vec!["--export-mcpb", "--mcp"],
            vec!["--export-mcpb", "-o"],
        ] {
            assert!(
                matches!(parse_export_args(&argv(&rest)), Some(Err(_))),
                "{rest:?}"
            );
        }
    }
}
