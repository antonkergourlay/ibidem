//! Ready-to-copy client configurations (`mcp_config_snippets`). The token travels in the
//! environment variable [`TOKEN_ENV`] (readable only by the same user), never on the command
//! line (visible to other local accounts and to crash or EDR telemetry).
//!
//! - `claude_desktop_json`: a complete `{"mcpServers": {...}}` document built with `serde_json`
//!   (Windows backslashes and quotes escaped); `command` is spawned without a shell, so it is
//!   never quoted. The same JSON works in Cursor (`~/.cursor/mcp.json`).
//! - `claude_code_command`: `claude mcp add --scope user mbox-viewer -e TOKEN=<t> -- <exe> --mcp`
//!   (`--scope user`: available in every project, not only the current directory).
//! - `generic_command`: the command line that runs the server with the token in its environment.
//!
//! Quoting: POSIX single quotes on macOS and Linux (`'` written `'\''`; double quotes would
//! expand `$` and backticks); double quotes on Windows, where a path containing `"`, `%`, `$` or
//! a backtick cannot be quoted safely for both cmd.exe and PowerShell: the command strings are
//! then empty and `executable_warning` is `unquotable_path`.
//!
//! Executable: [`client_executable`], the canonical running executable, except inside an
//! AppImage (Linux), whose executable lives under a mount point that changes on every launch:
//! clients then run the AppImage file itself ([`appimage_file`]).

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use super::{ExecutableWarning, McpConfigSnippets};

/// Environment variable carrying the token (preferred over `--token`).
pub const TOKEN_ENV: &str = "MBOX_VIEWER_MCP_TOKEN";
/// Name of the server in client configurations.
pub const SERVER_NAME: &str = "mbox-viewer";

/// Shell family the command strings are written for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Posix,
    Windows,
}

impl Platform {
    pub fn current() -> Self {
        if cfg!(windows) {
            Platform::Windows
        } else {
            Platform::Posix
        }
    }
}

/// The AppImage file to run instead of `exe`, when `exe` runs from inside a mounted AppImage:
/// the AppImage runtime sets `APPDIR` (the mount point, under the temporary folder) and
/// `APPIMAGE` (the absolute path of the AppImage file). Both must be absolute and `exe` must lie
/// under `APPDIR`, so that stray variables never redirect an installed package.
pub fn appimage_file(
    exe: &Path,
    appdir: Option<&OsStr>,
    appimage: Option<&OsStr>,
) -> Option<PathBuf> {
    let appdir = Path::new(appdir?);
    let appimage = Path::new(appimage?);
    (appdir.is_absolute() && appimage.is_absolute() && exe.starts_with(appdir))
        .then(|| appimage.to_path_buf())
}

/// Path a client runs to start this installation's server: the canonical running executable, or
/// on Linux the AppImage file it was launched from ([`appimage_file`]).
pub fn client_executable() -> std::io::Result<PathBuf> {
    let exe = std::env::current_exe()?;
    #[cfg(target_os = "linux")]
    {
        let appdir = std::env::var_os("APPDIR");
        let appimage = std::env::var_os("APPIMAGE");
        if let Some(image) = appimage_file(&exe, appdir.as_deref(), appimage.as_deref())
            .filter(|image| image.is_file())
        {
            return Ok(crate::state::canonical_path(&image).unwrap_or(image));
        }
    }
    Ok(crate::state::canonical_path(&exe).unwrap_or(exe))
}

/// `'…'` with every `'` written `'\''`.
pub fn posix_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

/// `"…"`, or `None` if the string cannot be quoted safely for cmd.exe and PowerShell.
pub fn windows_quote(s: &str) -> Option<String> {
    if s.chars()
        .any(|c| matches!(c, '"' | '%' | '$' | '`') || c.is_control())
    {
        return None;
    }
    Some(format!("\"{s}\""))
}

/// Why a snippet built from `exe` may stop working later.
pub fn executable_warning(
    exe: &str,
    platform: Platform,
    dev_build: bool,
) -> Option<ExecutableWarning> {
    if platform == Platform::Posix {
        if exe.contains("/AppTranslocation/") {
            return Some(ExecutableWarning::Translocated);
        }
        // macOS mounted volumes; Linux removable media mounted by udisks.
        if ["/Volumes/", "/media/", "/run/media/"]
            .iter()
            .any(|root| exe.starts_with(root))
        {
            return Some(ExecutableWarning::RemovableVolume);
        }
    }
    if platform == Platform::Windows && windows_quote(exe).is_none() {
        return Some(ExecutableWarning::UnquotablePath);
    }
    let normalized = exe.replace('\\', "/");
    if dev_build || normalized.contains("/target/debug/") || normalized.contains("/target/release/")
    {
        return Some(ExecutableWarning::DevBuild);
    }
    None
}

/// Snippets for the executable `exe` and the token `token` (64 hex characters).
pub fn build(exe: &Path, token: &str, platform: Platform, dev_build: bool) -> McpConfigSnippets {
    let executable = exe.to_string_lossy().into_owned();
    let desktop = serde_json::json!({
        "mcpServers": {
            SERVER_NAME: {
                "command": executable,
                "args": ["--mcp"],
                "env": { TOKEN_ENV: token }
            }
        }
    });
    let claude_desktop_json = serde_json::to_string_pretty(&desktop).unwrap_or_default();
    let quoted = match platform {
        Platform::Posix => Some(posix_quote(&executable)),
        Platform::Windows => windows_quote(&executable),
    };
    let (claude_code_command, generic_command) = match quoted {
        Some(exe_q) => (
            format!(
                "claude mcp add --scope user {SERVER_NAME} -e {TOKEN_ENV}={token} -- {exe_q} --mcp"
            ),
            match platform {
                Platform::Posix => format!("{TOKEN_ENV}={token} {exe_q} --mcp"),
                Platform::Windows => format!("set \"{TOKEN_ENV}={token}\" && {exe_q} --mcp"),
            },
        ),
        None => (String::new(), String::new()),
    };
    McpConfigSnippets {
        bundle_hint: "export".to_string(),
        executable_warning: executable_warning(&executable, platform, dev_build),
        executable,
        args: vec!["--mcp".to_string()],
        claude_desktop_json,
        claude_code_command,
        generic_command,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    #[test]
    fn posix_paths_are_single_quoted() {
        let exe = Path::new("/Applications/Ibidem.app/Contents/MacOS/mbox-viewer");
        let s = build(exe, TOKEN, Platform::Posix, false);
        assert_eq!(
            s.claude_code_command,
            format!(
                "claude mcp add --scope user mbox-viewer -e MBOX_VIEWER_MCP_TOKEN={TOKEN} -- '/Applications/Ibidem.app/Contents/MacOS/mbox-viewer' --mcp"
            )
        );
        assert_eq!(
            s.generic_command,
            format!(
                "MBOX_VIEWER_MCP_TOKEN={TOKEN} '/Applications/Ibidem.app/Contents/MacOS/mbox-viewer' --mcp"
            )
        );
        assert_eq!(s.args, vec!["--mcp".to_string()]);
        assert_eq!(s.executable_warning, None);
        assert!(!s.claude_code_command.contains("--token"));
        // Spaces, quotes, `$`, backticks and non-ASCII characters stay literal.
        let odd = "/Users/o'neil/My $HOME `id` Été/mbox-viewer";
        assert_eq!(
            posix_quote(odd),
            r"'/Users/o'\''neil/My $HOME `id` Été/mbox-viewer'"
        );
        let s = build(Path::new(odd), TOKEN, Platform::Posix, false);
        assert!(
            s.generic_command
                .contains(r"'/Users/o'\''neil/My $HOME `id` Été/mbox-viewer'")
        );
    }

    #[test]
    fn desktop_json_is_a_complete_escaped_document() {
        let exe = Path::new(r#"C:\Program Files\Mbox "Viewer"\mbox-viewer.exe"#);
        let s = build(exe, TOKEN, Platform::Windows, false);
        let parsed: serde_json::Value =
            serde_json::from_str(&s.claude_desktop_json).expect("valid JSON");
        let entry = &parsed["mcpServers"]["mbox-viewer"];
        assert_eq!(
            entry["command"],
            r#"C:\Program Files\Mbox "Viewer"\mbox-viewer.exe"#
        );
        assert_eq!(entry["args"], serde_json::json!(["--mcp"]));
        assert_eq!(entry["env"]["MBOX_VIEWER_MCP_TOKEN"], TOKEN);
        assert!(s.claude_desktop_json.contains(r"C:\\Program Files"));
        // A double quote cannot be quoted for cmd.exe: no command string, a warning instead.
        assert_eq!(s.claude_code_command, "");
        assert_eq!(s.generic_command, "");
        assert_eq!(
            s.executable_warning,
            Some(ExecutableWarning::UnquotablePath)
        );
    }

    #[test]
    fn windows_paths_are_double_quoted() {
        let exe = Path::new(r"C:\Program Files\Ibidem\mbox-viewer.exe");
        let s = build(exe, TOKEN, Platform::Windows, false);
        assert_eq!(
            s.claude_code_command,
            format!(
                r#"claude mcp add --scope user mbox-viewer -e MBOX_VIEWER_MCP_TOKEN={TOKEN} -- "C:\Program Files\Ibidem\mbox-viewer.exe" --mcp"#
            )
        );
        assert_eq!(
            s.generic_command,
            format!(
                r#"set "MBOX_VIEWER_MCP_TOKEN={TOKEN}" && "C:\Program Files\Ibidem\mbox-viewer.exe" --mcp"#
            )
        );
        assert_eq!(s.executable_warning, None);
        for bad in [r"C:\100%\x.exe", r"C:\$x\x.exe", "C:\\`x\\x.exe"] {
            assert_eq!(windows_quote(bad), None, "{bad}");
        }
    }

    /// Inside an AppImage the executable runs from a mount point that changes on every launch:
    /// clients must run the AppImage file itself, which passes `--mcp` to the executable.
    /// Not on Windows: AppImage files are for Linux, and these paths are not absolute there.
    #[cfg(unix)]
    #[test]
    fn an_appimage_is_run_through_its_file() {
        let mount = "/tmp/.mount_MboxViXy12Ab";
        let exe = Path::new("/tmp/.mount_MboxViXy12Ab/usr/bin/mbox-viewer");
        let image = "/home/ana/Applications/Ibidem_0.5.1_amd64.AppImage";
        let os = |s: &'static str| Some(std::ffi::OsStr::new(s));
        assert_eq!(
            appimage_file(exe, os(mount), os(image)),
            Some(PathBuf::from(image))
        );
        // A trailing separator on APPDIR changes nothing.
        assert_eq!(
            appimage_file(exe, os("/tmp/.mount_MboxViXy12Ab/"), os(image)),
            Some(PathBuf::from(image))
        );
        // Not an AppImage launch: an installed package, stray variables, relative or empty paths.
        let installed = Path::new("/usr/bin/mbox-viewer");
        assert_eq!(appimage_file(installed, os(mount), os(image)), None);
        assert_eq!(appimage_file(installed, None, os(image)), None);
        assert_eq!(appimage_file(exe, None, os(image)), None);
        assert_eq!(appimage_file(exe, os(mount), None), None);
        assert_eq!(appimage_file(exe, os(mount), os("Mbox.AppImage")), None);
        assert_eq!(appimage_file(exe, os(""), os(image)), None);
        assert_eq!(
            appimage_file(exe, os("tmp/.mount_MboxViXy12Ab"), os(image)),
            None
        );
        assert_eq!(
            appimage_file(
                Path::new("/tmp/.mount_MboxViXy12Abc/usr/bin/mbox-viewer"),
                os(mount),
                os(image)
            ),
            None
        );

        // The snippets of the AppImage file quote it like any POSIX path, without a warning.
        let s = build(Path::new(image), TOKEN, Platform::Posix, false);
        assert_eq!(s.executable, image);
        assert_eq!(s.executable_warning, None);
        assert_eq!(
            s.generic_command,
            format!(
                "MBOX_VIEWER_MCP_TOKEN={TOKEN} '/home/ana/Applications/Ibidem_0.5.1_amd64.AppImage' --mcp"
            )
        );
        // An installed package keeps the path of its executable.
        let s = build(installed, TOKEN, Platform::Posix, false);
        assert_eq!(s.executable, "/usr/bin/mbox-viewer");
        assert_eq!(s.executable_warning, None);
    }

    #[test]
    fn short_lived_locations_are_flagged() {
        let w = |exe: &str| executable_warning(exe, Platform::Posix, false);
        assert_eq!(
            w(
                "/private/var/folders/x/AppTranslocation/ABC/d/Ibidem.app/Contents/MacOS/mbox-viewer"
            ),
            Some(ExecutableWarning::Translocated)
        );
        assert_eq!(
            w("/Volumes/Ibidem/Ibidem.app/Contents/MacOS/mbox-viewer"),
            Some(ExecutableWarning::RemovableVolume)
        );
        // Linux removable media (udisks mount points): an AppImage on a USB stick.
        assert_eq!(
            w("/media/ann/USB/Ibidem_0.5.1_amd64.AppImage"),
            Some(ExecutableWarning::RemovableVolume)
        );
        assert_eq!(
            w("/run/media/ann/USB/Ibidem_0.5.1_amd64.AppImage"),
            Some(ExecutableWarning::RemovableVolume)
        );
        assert_eq!(
            w("/home/ann/Applications/Ibidem_0.5.1_amd64.AppImage"),
            None
        );
        assert_eq!(w("/home/ann/media/Ibidem.AppImage"), None);
        assert_eq!(w("/usr/bin/mbox-viewer"), None);
        assert_eq!(
            w("/Users/me/src/mbox-viewer/src-tauri/target/debug/mbox-viewer"),
            Some(ExecutableWarning::DevBuild)
        );
        assert_eq!(
            executable_warning("/Applications/x", Platform::Posix, true),
            Some(ExecutableWarning::DevBuild)
        );
        assert_eq!(
            w("/Applications/Ibidem.app/Contents/MacOS/mbox-viewer"),
            None
        );
        assert_eq!(
            serde_json::to_value(ExecutableWarning::RemovableVolume).expect("json"),
            serde_json::json!("removable_volume")
        );
    }
}
