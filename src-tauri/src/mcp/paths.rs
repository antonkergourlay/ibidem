//! Data and logs directories of the app, computed without Tauri (the MCP mode runs before any
//! Tauri runtime exists), with exactly the rules of tauri 2.13 `src/path/desktop.rs`:
//!
//! - data: `dirs::data_local_dir()/<identifier>` (`app_local_data_dir`);
//! - logs, macOS: `dirs::home_dir()/Library/Logs/<identifier>` (`app_log_dir`);
//! - logs, elsewhere (Windows, Linux): `dirs::data_local_dir()/<identifier>/logs`.
//!
//! `dirs` uses the Known Folder API on Windows (never `%LOCALAPPDATA%` or `$HOME` directly) and
//! the XDG data directory on Linux (`$XDG_DATA_HOME` when it is absolute, else
//! `~/.local/share`), so the Linux data lives in `~/.local/share/com.mboxviewer.viewer` and its
//! logs in the `logs` folder inside it.

use std::path::{Path, PathBuf};

/// Bundle identifier of the app (`tauri.conf.json`, `identifier`): a test checks that both stay
/// equal, so that the app and the MCP server always share the same data directory.
pub const IDENTIFIER: &str = "com.mboxviewer.viewer";

/// Bundle identifier of the versions before the rename: its data folder is migrated once into the
/// current one ([`legacy_data_dirs`], `state::migrate_data_dir`).
pub const LEGACY_IDENTIFIER: &str = "com.mboxviewer.app";

/// File name of the audit log of the MCP server, in the logs directory.
pub const AUDIT_FILE: &str = "mcp-audit.jsonl";
/// File name of the diagnostic log of the MCP server (separate from the app log and rotation).
pub const SERVER_LOG_FILE: &str = "mcp-server.log";

/// Desktop system whose directory rules apply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostOs {
    MacOs,
    Windows,
    Linux,
}

impl HostOs {
    /// The system the crate is compiled for (other Unix systems follow the Linux rules, as Tauri
    /// does).
    pub fn current() -> Self {
        if cfg!(target_os = "macos") {
            HostOs::MacOs
        } else if cfg!(windows) {
            HostOs::Windows
        } else {
            HostOs::Linux
        }
    }
}

/// App local data directory inside the base folder `data_local` (`dirs::data_local_dir()`).
pub fn data_dir_in(data_local: Option<PathBuf>) -> Option<PathBuf> {
    data_local.map(|dir| dir.join(IDENTIFIER))
}

/// App logs directory of `os`, from the home directory and the base folder `data_local`.
pub fn logs_dir_in(
    os: HostOs,
    home: Option<PathBuf>,
    data_local: Option<PathBuf>,
) -> Option<PathBuf> {
    match os {
        HostOs::MacOs => home.map(|home| home.join("Library/Logs").join(IDENTIFIER)),
        HostOs::Windows | HostOs::Linux => data_dir_in(data_local).map(|dir| dir.join("logs")),
    }
}

/// App local data directory (`app_local_data_dir` of Tauri).
pub fn default_data_dir() -> Option<PathBuf> {
    data_dir_in(dirs::data_local_dir())
}

/// App logs directory (`app_log_dir` of Tauri).
pub fn default_logs_dir() -> Option<PathBuf> {
    let os = HostOs::current();
    match os {
        HostOs::MacOs => logs_dir_in(os, dirs::home_dir(), None),
        HostOs::Windows | HostOs::Linux => logs_dir_in(os, None, dirs::data_local_dir()),
    }
}

/// Directories used by one MCP server process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dirs {
    pub data: PathBuf,
    pub logs: PathBuf,
}

impl Dirs {
    /// Directories of the installed app, or of `data_override` (tests: logs in `<data>/logs`).
    pub fn resolve(data_override: Option<&Path>) -> Option<Dirs> {
        match data_override {
            Some(data) => Some(Dirs {
                data: data.to_path_buf(),
                logs: data.join("logs"),
            }),
            None => Some(Dirs {
                data: default_data_dir()?,
                logs: default_logs_dir()?,
            }),
        }
    }

    pub fn audit_file(&self) -> PathBuf {
        self.logs.join(AUDIT_FILE)
    }
}

/// Former data folders, in order of preference, that app setup passes to
/// `state::migrate_data_dir`: the roaming app data folder of the current identifier
/// (`app_data_dir` of Tauri, `dirs::data_dir()/<identifier>`), then the data folder of
/// [`LEGACY_IDENTIFIER`] (`dirs::data_dir()/<legacy identifier>`). Empty when the system has no
/// data folder.
pub fn legacy_data_dirs() -> Vec<PathBuf> {
    legacy_data_dirs_in(dirs::data_dir())
}

/// [`legacy_data_dirs`] inside the base folder `data` (`dirs::data_dir()`).
pub fn legacy_data_dirs_in(data: Option<PathBuf>) -> Vec<PathBuf> {
    data.map(|dir| vec![dir.join(IDENTIFIER), dir.join(LEGACY_IDENTIFIER)])
        .unwrap_or_default()
}

/// Path of the audit log the app reveals in Finder / Explorer (`reveal_mcp_audit_log`).
pub fn default_audit_file() -> Option<PathBuf> {
    default_logs_dir().map(|dir| dir.join(AUDIT_FILE))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifier_matches_tauri_conf() {
        let conf: serde_json::Value =
            serde_json::from_str(include_str!("../../tauri.conf.json")).expect("tauri.conf.json");
        assert_eq!(conf["identifier"], IDENTIFIER);
    }

    #[test]
    fn directories_follow_the_tauri_rules() {
        let data = default_data_dir().expect("data dir");
        assert!(data.ends_with(IDENTIFIER));
        assert_eq!(data.parent(), dirs::data_local_dir().as_deref());
        let logs = default_logs_dir().expect("logs dir");
        #[cfg(target_os = "macos")]
        assert_eq!(
            logs,
            dirs::home_dir()
                .expect("home")
                .join("Library/Logs")
                .join(IDENTIFIER)
        );
        #[cfg(not(target_os = "macos"))]
        assert_eq!(logs, data.join("logs"));
        let overridden = Dirs::resolve(Some(Path::new("/tmp/x"))).expect("dirs");
        assert_eq!(overridden.logs, Path::new("/tmp/x").join("logs"));
        assert_eq!(
            overridden.audit_file(),
            Path::new("/tmp/x").join("logs").join(AUDIT_FILE)
        );
    }

    /// The folders app setup gives to `migrate_data_dir`: `app_data_dir()` of the current
    /// identifier, then `data_dir()/com.mboxviewer.app`.
    #[test]
    fn legacy_data_dirs_follow_the_app_setup() {
        let base = PathBuf::from("/Users/ana/Library/Application Support");
        assert_eq!(
            legacy_data_dirs_in(Some(base.clone())),
            vec![base.join(IDENTIFIER), base.join("com.mboxviewer.app")]
        );
        assert!(legacy_data_dirs_in(None).is_empty());
        let system = dirs::data_dir().expect("data dir");
        assert_eq!(
            legacy_data_dirs(),
            vec![system.join(IDENTIFIER), system.join(LEGACY_IDENTIFIER)]
        );
    }

    #[test]
    fn host_os_is_the_compiled_target() {
        #[cfg(target_os = "macos")]
        assert_eq!(HostOs::current(), HostOs::MacOs);
        #[cfg(windows)]
        assert_eq!(HostOs::current(), HostOs::Windows);
        #[cfg(target_os = "linux")]
        assert_eq!(HostOs::current(), HostOs::Linux);
    }

    /// Tauri's `app_local_data_dir` and `app_log_dir` on every desktop system, with the base
    /// folders `dirs` would return there (Linux: `$XDG_DATA_HOME`, else `~/.local/share`).
    #[test]
    fn directories_per_system() {
        let home = PathBuf::from("/home/ana");
        let xdg = home.join(".local/share");
        let data = data_dir_in(Some(xdg.clone())).expect("data");
        assert_eq!(
            data,
            PathBuf::from("/home/ana/.local/share/com.mboxviewer.viewer")
        );
        assert_eq!(
            logs_dir_in(HostOs::Linux, Some(home.clone()), Some(xdg.clone())),
            Some(PathBuf::from(
                "/home/ana/.local/share/com.mboxviewer.viewer/logs"
            ))
        );
        // A custom XDG_DATA_HOME moves both, the home directory plays no part.
        let custom = PathBuf::from("/data/xdg");
        assert_eq!(
            logs_dir_in(HostOs::Linux, None, Some(custom.clone())),
            Some(custom.join(IDENTIFIER).join("logs"))
        );
        assert_eq!(
            logs_dir_in(
                HostOs::MacOs,
                Some(PathBuf::from("/Users/ana")),
                Some(xdg.clone())
            ),
            Some(PathBuf::from(
                "/Users/ana/Library/Logs/com.mboxviewer.viewer"
            ))
        );
        let local = PathBuf::from(r"C:\Users\ana\AppData\Local");
        assert_eq!(
            logs_dir_in(HostOs::Windows, Some(home.clone()), Some(local.clone())),
            Some(local.join(IDENTIFIER).join("logs"))
        );
        assert_eq!(logs_dir_in(HostOs::Linux, Some(home), None), None);
        assert_eq!(logs_dir_in(HostOs::MacOs, None, Some(xdg)), None);
        assert_eq!(data_dir_in(None), None);
    }

    /// On Linux, the base folder is the XDG data directory, as Tauri resolves it: the defaults
    /// are checked against the environment without changing it.
    #[cfg(target_os = "linux")]
    #[test]
    fn linux_directories_follow_xdg() {
        let base = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|dir| dir.is_absolute())
            .or_else(|| dirs::home_dir().map(|home| home.join(".local/share")))
            .expect("base");
        assert_eq!(default_data_dir(), Some(base.join(IDENTIFIER)));
        assert_eq!(default_logs_dir(), Some(base.join(IDENTIFIER).join("logs")));
    }
}
