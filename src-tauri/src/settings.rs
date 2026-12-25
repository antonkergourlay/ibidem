//! User settings persisted in `app_local_data_dir/settings.json` (atomic writes).
//!
//! Contract: `docs/contracts.md`, section "i18n layer (v0.3)". The frontend mirrors `Settings` in
//! `src/api/types.ts`. Changing the language rebuilds the native menu immediately and drives the
//! language of native dialogs; the webview applies it on its side through `src/i18n.ts`.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{AppError, Result};
use crate::messages::ErrorCode;

/// Interface language preference. `System` follows the OS locale (French when it starts with `fr`,
/// English otherwise).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    #[default]
    System,
    En,
    Fr,
}

/// Policy of the local MCP server (spec: docs/superpowers/specs/2026-12-02-mcp-server-design.md).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct McpSettings {
    #[serde(default)]
    pub enabled: bool,
    /// 64 lowercase hex characters (32 bytes from the OS CSPRNG), owned by the backend: generated
    /// when MCP is enabled with no token, replaced only by `regenerate_mcp_token`, kept while
    /// disabled (`enabled` is the gate) so that pasted client configurations survive an off/on.
    /// `None` until MCP is enabled for the first time. A value that is not 64 lowercase hex
    /// characters means disabled. The value sent by the frontend is ignored.
    #[serde(default)]
    pub token: Option<String>,
    /// Ids of the mailboxes the agent may see.
    #[serde(default)]
    pub allowed_mailboxes: Vec<String>,
    /// Tags and folders changes allowed.
    #[serde(default)]
    pub allow_writes: bool,
    /// Directory where attachments may be written; `None` = attachments cannot be exported.
    #[serde(default)]
    pub export_dir: Option<String>,
}

/// Startup proposal of the local model: `ask` shows the dialog at startup.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ModelPrompt {
    #[default]
    Ask,
    Never,
}

/// Recorded install state of the local model. The files on disk are the truth (`manifest.json`);
/// this record tells a model that was installed and is now missing or broken (`failed`) from one
/// that was never installed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ModelInstallStatus {
    #[default]
    NotInstalled,
    Installing,
    Installed,
    Failed,
}

/// Local model settings (`Settings.model`), owned by the backend: `set_settings` keeps the stored
/// value, `set_model_prompt` and the model commands change it. Read leniently: a value this build
/// does not know (a hand edit, an older or newer build) gives the default of that field and
/// never makes the rest of `settings.json` unreadable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ModelSettings {
    #[serde(default, deserialize_with = "lenient")]
    pub status: ModelInstallStatus,
    #[serde(default, deserialize_with = "lenient")]
    pub prompt: ModelPrompt,
    /// Unix seconds.
    #[serde(default, deserialize_with = "lenient")]
    pub installed_at: Option<i64>,
    /// "Not now" of the startup prompt: no prompt before this instant (Unix seconds).
    #[serde(default, deserialize_with = "lenient")]
    pub snoozed_until: Option<i64>,
}

/// Update check settings (`Settings.updates`, spec:
/// docs/superpowers/specs/2026-12-07-update-check-design.md). Read leniently like
/// [`ModelSettings`]. `check` and `skipped` come from the frontend; `last_checked` is
/// backend-owned (`set_settings` keeps the stored value).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct UpdateSettings {
    /// Read latest.json at startup and tell the user about a newer version. Off by default.
    #[serde(default, deserialize_with = "lenient")]
    pub check: bool,
    /// The newest version the user dismissed in the startup dialog ("0.11.3"), or None.
    #[serde(default, deserialize_with = "lenient")]
    pub skipped: Option<String>,
    /// Unix time (seconds) of the last request, successful or not, or None.
    #[serde(default, deserialize_with = "lenient")]
    pub last_checked: Option<i64>,
}

/// Deserialises a value, or gives its default (with a warning in the log) when it has another
/// shape.
fn lenient<'de, D, T>(deserializer: D) -> std::result::Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::de::DeserializeOwned + Default,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).unwrap_or_else(|e| {
        log::warn!("unknown value in the settings ({e}): default kept");
        T::default()
    }))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Settings {
    #[serde(default)]
    pub language: Language,
    #[serde(default)]
    pub mcp: McpSettings,
    /// Local model.
    #[serde(default, deserialize_with = "lenient")]
    pub model: ModelSettings,
    /// Update check.
    #[serde(default, deserialize_with = "lenient")]
    pub updates: UpdateSettings,
}

pub const SETTINGS_FILE: &str = "settings.json";

/// Settings stored in `data_dir`. Missing file: defaults; unreadable or corrupt file (invalid
/// JSON, unknown language): defaults and a warning in the log (the file is rewritten on the next
/// change).
pub fn load(data_dir: &Path) -> Settings {
    load_checked(data_dir).0
}

/// [`load`], and `true` when a `settings.json` exists but could not be read or parsed (the
/// defaults returned then must not be written over it without a user action).
pub fn load_checked(data_dir: &Path) -> (Settings, bool) {
    let path = data_dir.join(SETTINGS_FILE);
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (Settings::default(), false),
        Err(e) => {
            log::warn!("cannot read {}: {e}; default settings", path.display());
            return (Settings::default(), true);
        }
    };
    match serde_json::from_slice(&bytes) {
        Ok(settings) => (settings, false),
        Err(e) => {
            log::warn!("corrupt {}: {e}; default settings", path.display());
            (Settings::default(), true)
        }
    }
}

/// Writes the settings into `data_dir` (created if needed), atomically. On Unix the file is
/// readable by its owner only (mode 0600, set on the temporary file before the rename): it holds
/// the MCP token.
pub fn save(data_dir: &Path, settings: &Settings) -> Result<()> {
    std::fs::create_dir_all(data_dir)?;
    let bytes = serde_json::to_vec_pretty(settings)?;
    crate::state::write_atomic_with(&data_dir.join(SETTINGS_FILE), &bytes, |tmp| {
        restrict_to_owner(tmp)
    })
}

/// Mode 0600 on Unix; no effect elsewhere (the file lives in the user's profile on Windows).
pub(crate) fn restrict_to_owner(path: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    }
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

// ------------------------------------------------------------------ MCP policy (v0.4)

/// Length of an MCP token in hex characters (32 random bytes).
pub const MCP_TOKEN_HEX_LEN: usize = 64;

/// Well-formed MCP token: exactly 64 lowercase hex characters.
pub fn is_valid_mcp_token(token: &str) -> bool {
    token.len() == MCP_TOKEN_HEX_LEN
        && token
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// New MCP token: 32 bytes from the OS CSPRNG (`getrandom`), lowercase hex.
pub fn generate_mcp_token() -> Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes)
        .map_err(|e| AppError::Other(format!("no secure random source: {e}")))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// Directories an export directory may neither be nor be inside.
#[derive(Debug, Clone, Default)]
pub struct ExportDirRules {
    /// App data and logs directories (an agent could otherwise overwrite `settings.json` and
    /// grant itself more rights, or tamper with the audit log).
    pub forbidden_roots: Vec<PathBuf>,
    /// The user's home directory: refused itself, and so is any folder under a hidden folder
    /// directly inside it (`~/.ssh`, `~/.config/autostart`…).
    pub home: Option<PathBuf>,
    /// Folders where one saved file runs code at the next login ([`autostart_dirs`]).
    pub forbidden_subtrees: Vec<PathBuf>,
}

impl ExportDirRules {
    /// Rules for the app data directory `data_dir`: itself, its `logs` subdirectory and the
    /// platform logs directory of the app, the home directory and the autostart folders.
    pub fn for_data_dir(data_dir: &Path) -> Self {
        let mut forbidden_roots = vec![data_dir.to_path_buf(), data_dir.join("logs")];
        forbidden_roots.extend(crate::mcp::paths::default_data_dir());
        forbidden_roots.extend(crate::mcp::paths::default_logs_dir());
        let home = dirs::home_dir();
        let mut forbidden_subtrees = home.as_deref().map(autostart_dirs).unwrap_or_default();
        if cfg!(target_os = "macos") {
            forbidden_subtrees.extend(
                [
                    "/Library/LaunchAgents",
                    "/Library/LaunchDaemons",
                    "/Library/StartupItems",
                ]
                .map(PathBuf::from),
            );
        }
        if cfg!(windows) {
            // FOLDERID_CommonStartup.
            let program_data = std::env::var_os("ProgramData")
                .map_or_else(|| PathBuf::from("C:\\ProgramData"), PathBuf::from);
            forbidden_subtrees
                .push(program_data.join("Microsoft/Windows/Start Menu/Programs/StartUp"));
            // FOLDERID_Startup (also covered below through the home directory).
            if let Some(roaming) = dirs::config_dir() {
                forbidden_subtrees
                    .push(roaming.join("Microsoft/Windows/Start Menu/Programs/Startup"));
            }
        }
        ExportDirRules {
            forbidden_roots,
            home,
            forbidden_subtrees,
        }
    }
}

/// Per-user folders under `home` where one saved file runs code at the next login: launchd jobs
/// and login items (macOS), the Startup folder (Windows). Hidden folders of the home directory
/// (`~/.ssh`, `~/.config/autostart`) are refused by [`ExportDirRules::home`].
pub fn autostart_dirs(home: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if cfg!(target_os = "macos") {
        for dir in [
            "Library/LaunchAgents",
            "Library/LaunchDaemons",
            "Library/StartupItems",
        ] {
            out.push(home.join(dir));
        }
    }
    if cfg!(windows) {
        out.push(home.join("AppData/Roaming/Microsoft/Windows/Start Menu/Programs/Startup"));
    }
    out
}

/// Canonical form of `path` if it exists, otherwise `path` itself.
fn canonical_or_self(path: &Path) -> PathBuf {
    crate::state::canonical_path(path).unwrap_or_else(|_| path.to_path_buf())
}

/// Components of `path`, lowercased: the file systems of macOS and Windows ignore case by default.
fn folded(path: &Path) -> Vec<String> {
    path.components()
        .map(|c| c.as_os_str().to_string_lossy().to_lowercase())
        .collect()
}

/// `path` is `root` or inside it (case-insensitive, both canonicalised when they exist).
fn is_within(path: &[String], root: &Path) -> bool {
    let root = folded(&canonical_or_self(root));
    path.len() >= root.len() && path.get(..root.len()) == Some(root.as_slice())
}

/// Validates an export directory and returns its canonical form: absolute, existing directory,
/// not the file system root, not the user's home directory itself nor a folder under one of its
/// hidden folders (a dotfile can run code, `~/.ssh` holds credentials), not inside an autostart
/// folder (a saved file runs at the next login), not equal to or inside the app data or logs
/// directories (otherwise an agent could overwrite `settings.json` and grant itself more
/// rights, or tamper with the audit log). Comparisons ignore case. Error: `invalid_export_dir`.
pub fn validate_export_dir(raw: &str, rules: &ExportDirRules) -> Result<PathBuf> {
    let invalid = || AppError::coded(ErrorCode::InvalidExportDir, []);
    let path = Path::new(raw);
    if raw.chars().any(char::is_control) || !path.is_absolute() {
        return Err(invalid());
    }
    let canonical = crate::state::canonical_path(path).map_err(|_| invalid())?;
    if !canonical.is_dir() || canonical.parent().is_none() {
        return Err(invalid());
    }
    let parts = folded(&canonical);
    if let Some(home) = &rules.home {
        let home = folded(&canonical_or_self(home));
        if parts == home {
            return Err(invalid());
        }
        if parts.len() > home.len()
            && parts.get(..home.len()) == Some(home.as_slice())
            && parts
                .get(home.len())
                .is_some_and(|first| first.starts_with('.'))
        {
            return Err(invalid());
        }
    }
    if rules
        .forbidden_roots
        .iter()
        .chain(&rules.forbidden_subtrees)
        .any(|root| is_within(&parts, root))
    {
        return Err(invalid());
    }
    Ok(canonical)
}

/// Settings to store when the frontend sends `incoming` while `stored` is in force, following
/// the backend-owned MCP rules: the incoming token is ignored; enabling with no valid stored
/// token generates one; disabling keeps it; `allowed_mailboxes` keeps well-formed distinct ids;
/// a changed `export_dir` is validated and stored in canonical form (an unchanged one is kept).
/// The local model settings are backend-owned: the stored ones are kept. The update check takes
/// the incoming `check` and `skipped` and keeps the stored `last_checked`.
pub fn merge_incoming(
    stored: &Settings,
    incoming: Settings,
    rules: &ExportDirRules,
) -> Result<Settings> {
    let mut token = stored.mcp.token.clone().filter(|t| is_valid_mcp_token(t));
    if incoming.mcp.enabled && token.is_none() {
        token = Some(generate_mcp_token()?);
    }
    let mut allowed: Vec<String> = Vec::new();
    for id in incoming.mcp.allowed_mailboxes {
        if crate::state::is_valid_mailbox_id(&id) && !allowed.contains(&id) {
            allowed.push(id);
        }
    }
    let export_dir = match incoming.mcp.export_dir.filter(|d| !d.trim().is_empty()) {
        None => None,
        Some(dir) if Some(&dir) == stored.mcp.export_dir.as_ref() => Some(dir),
        Some(dir) => Some(
            validate_export_dir(&dir, rules)?
                .to_string_lossy()
                .into_owned(),
        ),
    };
    Ok(Settings {
        language: incoming.language,
        mcp: McpSettings {
            enabled: incoming.mcp.enabled,
            token,
            allowed_mailboxes: allowed,
            allow_writes: incoming.mcp.allow_writes,
            export_dir,
        },
        model: stored.model.clone(),
        updates: UpdateSettings {
            check: incoming.updates.check,
            skipped: incoming.updates.skipped,
            last_checked: stored.updates.last_checked,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serialises_as_documented() {
        let fr = Settings {
            language: Language::Fr,
            ..Settings::default()
        };
        assert_eq!(
            serde_json::to_value(&fr).expect("json"),
            serde_json::json!({
                "language": "fr",
                "mcp": {
                    "enabled": false,
                    "token": null,
                    "allowed_mailboxes": [],
                    "allow_writes": false,
                    "export_dir": null
                },
                "model": {
                    "status": "not_installed",
                    "prompt": "ask",
                    "installed_at": null,
                    "snoozed_until": null
                },
                "updates": {
                    "check": false,
                    "skipped": null,
                    "last_checked": null
                }
            })
        );
        let parsed: Settings = serde_json::from_str(r#"{"language":"system"}"#).expect("parse");
        assert_eq!(parsed.language, Language::System);
        let parsed: Settings = serde_json::from_str("{}").expect("parse");
        assert_eq!(parsed, Settings::default());
    }

    #[test]
    fn model_settings_are_backend_owned() {
        let mut stored = Settings::default();
        stored.model.prompt = ModelPrompt::Never;
        stored.model.status = ModelInstallStatus::Installed;
        stored.model.installed_at = Some(5);
        let mut incoming = Settings::default();
        incoming.model.status = ModelInstallStatus::Failed;
        let merged = merge_incoming(&stored, incoming, &ExportDirRules::default()).expect("merge");
        assert_eq!(merged.model, stored.model);
        let parsed: Settings =
            serde_json::from_str(r#"{"model":{"prompt":"never"}}"#).expect("parse");
        assert_eq!(parsed.model.prompt, ModelPrompt::Never);
        assert_eq!(parsed.model.status, ModelInstallStatus::NotInstalled);
    }

    #[test]
    fn an_unknown_model_value_keeps_the_other_settings() {
        let dir = tempfile::tempdir().expect("tmp");
        let token = "a".repeat(64);
        std::fs::write(
            dir.path().join(SETTINGS_FILE),
            format!(
                r#"{{"language":"fr","mcp":{{"enabled":true,"token":"{token}","allowed_mailboxes":["0123456789abcdef"]}},"model":{{"status":"verifying","prompt":"never","installed_at":"soon"}}}}"#
            ),
        )
        .expect("write");
        let (settings, unparsed) = load_checked(dir.path());
        assert!(!unparsed);
        assert_eq!(settings.language, Language::Fr);
        assert!(settings.mcp.enabled);
        assert_eq!(settings.mcp.token.as_deref(), Some(token.as_str()));
        assert_eq!(settings.mcp.allowed_mailboxes, vec!["0123456789abcdef"]);
        assert_eq!(settings.model.status, ModelInstallStatus::NotInstalled);
        assert_eq!(settings.model.prompt, ModelPrompt::Never);
        assert_eq!(settings.model.installed_at, None);
        // A model section of another shape: defaults for the model only.
        std::fs::write(
            dir.path().join(SETTINGS_FILE),
            r#"{"language":"fr","model":"installed"}"#,
        )
        .expect("write");
        let (settings, unparsed) = load_checked(dir.path());
        assert!(!unparsed);
        assert_eq!(settings.language, Language::Fr);
        assert_eq!(settings.model, ModelSettings::default());
        // A file that is not JSON is reported as unparsed.
        std::fs::write(dir.path().join(SETTINGS_FILE), b"{ not json").expect("write");
        assert_eq!(load_checked(dir.path()), (Settings::default(), true));
    }

    #[test]
    fn missing_file_gives_defaults() {
        let dir = tempfile::tempdir().expect("tmp");
        assert_eq!(load(dir.path()), Settings::default());
        assert_eq!(load(&dir.path().join("absent")), Settings::default());
    }

    #[test]
    fn save_then_load_round_trips() {
        let dir = tempfile::tempdir().expect("tmp");
        let data = dir.path().join("data");
        let en = Settings {
            language: Language::En,
            ..Settings::default()
        };
        save(&data, &en).expect("save");
        assert_eq!(load(&data), en);
        let fr = Settings {
            language: Language::Fr,
            ..Settings::default()
        };
        save(&data, &fr).expect("save again");
        assert_eq!(load(&data), fr);
        // Atomic write: no temporary file left behind.
        let names: Vec<String> = std::fs::read_dir(&data)
            .expect("dir")
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, vec![SETTINGS_FILE.to_string()]);
    }

    #[test]
    fn corrupt_file_gives_defaults() {
        let dir = tempfile::tempdir().expect("tmp");
        for content in [&b"{not json"[..], br#"{"language":"de"}"#, b"[]"] {
            std::fs::write(dir.path().join(SETTINGS_FILE), content).expect("write");
            assert_eq!(load(dir.path()), Settings::default());
        }
    }

    fn enabled(on: bool) -> Settings {
        let mut s = Settings::default();
        s.mcp.enabled = on;
        s
    }

    #[test]
    fn missing_mcp_object_gives_disabled_defaults() {
        let parsed: Settings = serde_json::from_str(r#"{"language":"en"}"#).expect("parse");
        assert_eq!(parsed.mcp, McpSettings::default());
        assert!(!parsed.mcp.enabled);
    }

    #[cfg(unix)]
    #[test]
    fn settings_file_is_private_to_its_owner() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().expect("tmp");
        save(dir.path(), &Settings::default()).expect("save");
        let mode = std::fs::metadata(dir.path().join(SETTINGS_FILE))
            .expect("meta")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn tokens_are_csprng_hex_and_validated() {
        let a = generate_mcp_token().expect("token");
        let b = generate_mcp_token().expect("token");
        assert!(is_valid_mcp_token(&a) && is_valid_mcp_token(&b));
        assert_ne!(a, b);
        for bad in [
            "",
            "abc",
            &"A".repeat(64),
            &"g".repeat(64),
            &"a".repeat(63),
            &"a".repeat(65),
        ] {
            assert!(!is_valid_mcp_token(bad), "{bad}");
        }
    }

    #[test]
    fn token_is_backend_owned_and_survives_disabling() {
        let rules = ExportDirRules::default();
        // Enabling with no token generates one; a token sent by the webview is ignored.
        let mut incoming = enabled(true);
        incoming.mcp.token = Some("0".repeat(64));
        let on = merge_incoming(&Settings::default(), incoming, &rules).expect("merge");
        let token = on.mcp.token.clone().expect("token");
        assert!(is_valid_mcp_token(&token));
        assert_ne!(token, "0".repeat(64));
        // Disabling keeps it, re-enabling reuses it.
        let off = merge_incoming(&on, enabled(false), &rules).expect("merge");
        assert_eq!(off.mcp.token.as_deref(), Some(token.as_str()));
        assert!(!off.mcp.enabled);
        let again = merge_incoming(&off, enabled(true), &rules).expect("merge");
        assert_eq!(again.mcp.token.as_deref(), Some(token.as_str()));
        // A malformed stored token is replaced when enabling.
        let mut weak = again.clone();
        weak.mcp.token = Some("1234".into());
        let fixed = merge_incoming(&weak, enabled(true), &rules).expect("merge");
        assert_ne!(fixed.mcp.token.as_deref(), Some("1234"));
        assert!(fixed.mcp.token.as_deref().is_some_and(is_valid_mcp_token));
        // Disabled with no token: none is generated.
        let never = merge_incoming(&Settings::default(), enabled(false), &rules).expect("merge");
        assert_eq!(never.mcp.token, None);
    }

    #[test]
    fn allowed_mailboxes_keep_distinct_well_formed_ids() {
        let mut incoming = enabled(true);
        incoming.mcp.allowed_mailboxes = vec![
            "0123456789abcdef".into(),
            "../../etc".into(),
            "0123456789ABCDEF".into(),
            "0123456789abcdef".into(),
            "fedcba9876543210".into(),
        ];
        let merged = merge_incoming(&Settings::default(), incoming, &ExportDirRules::default())
            .expect("merge");
        assert_eq!(
            merged.mcp.allowed_mailboxes,
            vec![
                "0123456789abcdef".to_string(),
                "fedcba9876543210".to_string()
            ]
        );
    }

    #[test]
    fn export_dir_must_be_a_safe_existing_directory() {
        let tmp = tempfile::tempdir().expect("tmp");
        let data = tmp.path().join("data");
        let exports = tmp.path().join("exports");
        std::fs::create_dir_all(data.join("logs")).expect("mkdir");
        std::fs::create_dir_all(&exports).expect("mkdir");
        std::fs::write(tmp.path().join("file.txt"), b"x").expect("write");
        let rules = ExportDirRules::for_data_dir(&data);
        let ok = validate_export_dir(&exports.to_string_lossy(), &rules).expect("valid");
        assert_eq!(
            ok,
            crate::state::canonical_path(&exports).expect("canonical")
        );
        let refused = [
            "relative/dir".to_string(),
            tmp.path().join("absent").to_string_lossy().into_owned(),
            tmp.path().join("file.txt").to_string_lossy().into_owned(),
            data.to_string_lossy().into_owned(),
            data.join("logs").to_string_lossy().into_owned(),
            if cfg!(windows) {
                "C:\\".to_string()
            } else {
                "/".to_string()
            },
            dirs::home_dir()
                .expect("home")
                .to_string_lossy()
                .into_owned(),
            format!("{}\u{7}", exports.to_string_lossy()),
        ];
        for dir in refused {
            let err = validate_export_dir(&dir, &rules).expect_err(&dir);
            assert_eq!(err.code(), Some(ErrorCode::InvalidExportDir), "{dir}");
        }
        // Through merge_incoming: canonical form stored; unchanged value kept as is.
        let mut incoming = enabled(true);
        incoming.mcp.export_dir = Some(exports.join(".").to_string_lossy().into_owned());
        let merged = merge_incoming(&Settings::default(), incoming, &rules).expect("merge");
        assert_eq!(
            merged.mcp.export_dir,
            Some(ok.to_string_lossy().into_owned())
        );
        std::fs::remove_dir(&exports).expect("rmdir");
        let kept = merge_incoming(&merged, merged.clone(), &rules).expect("unchanged is kept");
        assert_eq!(kept.mcp.export_dir, merged.mcp.export_dir);
        let mut bad = merged.clone();
        bad.mcp.export_dir = Some(data.to_string_lossy().into_owned());
        assert!(merge_incoming(&merged, bad, &rules).is_err());
    }

    #[test]
    fn export_dir_refuses_autostart_and_hidden_folders() {
        let tmp = tempfile::tempdir().expect("tmp");
        let home = tmp.path().join("home");
        let rules = ExportDirRules {
            forbidden_roots: Vec::new(),
            home: Some(home.clone()),
            forbidden_subtrees: autostart_dirs(&home),
        };
        for ok in ["Documents/exports", "Library/Mobile Documents/x"] {
            let dir = home.join(ok);
            std::fs::create_dir_all(&dir).expect("mkdir");
            assert!(
                validate_export_dir(&dir.to_string_lossy(), &rules).is_ok(),
                "{ok}"
            );
        }
        let mut refused = vec![".ssh", ".config/autostart", ".local/bin", ".hidden/deeper"];
        if cfg!(target_os = "macos") {
            refused.extend([
                "Library/LaunchAgents",
                "Library/LaunchDaemons",
                "Library/StartupItems",
                "Library/LaunchAgents/sub",
            ]);
        }
        if cfg!(windows) {
            refused.push("AppData/Roaming/Microsoft/Windows/Start Menu/Programs/Startup");
        }
        for bad in refused {
            let dir = home.join(bad);
            std::fs::create_dir_all(&dir).expect("mkdir");
            let err = validate_export_dir(&dir.to_string_lossy(), &rules).expect_err(bad);
            assert_eq!(err.code(), Some(ErrorCode::InvalidExportDir), "{bad}");
        }
        // The real rules cover the system-wide autostart folders too.
        let real = ExportDirRules::for_data_dir(tmp.path());
        if cfg!(target_os = "macos") {
            assert!(
                real.forbidden_subtrees
                    .iter()
                    .any(|p| p == Path::new("/Library/LaunchDaemons"))
            );
        }
    }

    #[test]
    fn corrupt_settings_fail_closed() {
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::write(
            dir.path().join(SETTINGS_FILE),
            br#"{"language":"en","mcp":{"enabled":true,"token":42}}"#,
        )
        .expect("write");
        assert!(!load(dir.path()).mcp.enabled);
    }

    #[test]
    fn settings_without_updates_key_load_with_defaults() {
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::write(dir.path().join(SETTINGS_FILE), br#"{"language":"en"}"#).expect("write");
        let (settings, unparsed) = load_checked(dir.path());
        assert!(!unparsed);
        assert_eq!(settings.language, Language::En);
        assert_eq!(settings.updates, UpdateSettings::default());
        assert!(!settings.updates.check);
        // A field of another shape gives its default and keeps the others.
        std::fs::write(
            dir.path().join(SETTINGS_FILE),
            br#"{"updates":{"check":"yes","skipped":"0.12.0","last_checked":"soon"}}"#,
        )
        .expect("write");
        let (settings, unparsed) = load_checked(dir.path());
        assert!(!unparsed);
        assert_eq!(
            settings.updates,
            UpdateSettings {
                check: false,
                skipped: Some("0.12.0".into()),
                last_checked: None,
            }
        );
    }

    #[test]
    fn updates_round_trip_and_last_checked_is_kept_by_merge() {
        let stored = Settings {
            updates: UpdateSettings {
                check: false,
                skipped: None,
                last_checked: Some(1700),
            },
            ..Settings::default()
        };
        let incoming = Settings {
            updates: UpdateSettings {
                check: true,
                skipped: Some("0.12.0".into()),
                last_checked: Some(5),
            },
            ..Settings::default()
        };
        let merged = merge_incoming(&stored, incoming, &ExportDirRules::default()).expect("merge");
        assert_eq!(
            merged.updates,
            UpdateSettings {
                check: true,
                skipped: Some("0.12.0".into()),
                last_checked: Some(1700),
            }
        );
        let dir = tempfile::tempdir().expect("tmp");
        save(dir.path(), &merged).expect("save");
        assert_eq!(load(dir.path()), merged);
    }
}
