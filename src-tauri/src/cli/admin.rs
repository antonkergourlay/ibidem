//! `--paths`, settings, MCP and model commands (spec
//! `docs/superpowers/specs/2026-12-06-cli-complete-design.md`, sections 5.2, 6.8, 7 and 8).
//!
//! - Info and read commands (`--paths`, `--settings`, `--mcp-config`, `--model-status`) take no
//!   lock and write nothing: `--settings` on a data folder that does not exist creates nothing.
//! - Exclusive commands (`--set-settings`, `--share`, `--unshare`, `--regenerate-mcp-token`, the
//!   three model commands) run in a [`Session`]: exit 5 while the app or another command holds
//!   the data folder, nothing changed.
//!
//! The settings are printed with `mcp.token` always `null` and an added `mcp.token_set`; only
//! `--mcp-config` prints the token, which is its purpose.

use std::io::IsTerminal;
use std::path::Path;

use serde_json::Value;

use super::args::AdminCmd;
use super::render::{self, enum_name};
use super::{CliError, Invocation, PROGRAM, Reply, Session, SettingsChange, Waited, clean};
use crate::mcp::catalog::{Registry, RegistryError, name_of};
use crate::mcp::paths::Dirs;
use crate::mcp::snippets::{self, Platform};
use crate::mcp::{ExecutableWarning, McpConfigSnippets};
use crate::model::{ModelState, ModelStatus, SemanticState};
use crate::settings::{self, Settings, is_valid_mcp_token};

/// Refusal of `--mcp-config` before MCP was ever turned on.
const NO_TOKEN: &str = "the MCP server has no token: enable it first with --set-settings --mcp on";

pub fn run(invocation: &Invocation, command: &AdminCmd) -> Result<Reply, CliError> {
    match command {
        AdminCmd::Paths => paths(invocation),
        AdminCmd::Settings => show_settings(invocation),
        AdminCmd::McpConfig => mcp_config(invocation),
        AdminCmd::ModelStatus => {
            let dirs = dirs(invocation)?;
            model_reply(&crate::state::semantic::model_status_readonly(&dirs.data))
        }
        AdminCmd::SetSettings { change, yes } => exclusive(invocation, command, |session| {
            set_settings(session, change, *yes)
        }),
        AdminCmd::Share { mailboxes } => exclusive(invocation, command, |session| {
            share(session, mailboxes, true)
        }),
        AdminCmd::Unshare { mailboxes } => exclusive(invocation, command, |session| {
            share(session, mailboxes, false)
        }),
        AdminCmd::RegenerateMcpToken { yes } => {
            if !yes {
                return Err(CliError::NeedsYes(
                    "--regenerate-mcp-token would replace the MCP token: every AI assistant set \
                     up with the current token stops working until it is set up again with the \
                     output of --mcp-config. Run the command again with --yes to confirm."
                        .to_string(),
                ));
            }
            exclusive(invocation, command, regenerate_token)
        }
        AdminCmd::InstallModel {
            allow_fallback,
            embed,
        } => exclusive(invocation, command, |session| {
            install_and_wait(session, *allow_fallback, *embed)
        }),
        AdminCmd::ReinstallModel { embed } => exclusive(invocation, command, |session| {
            reinstall_and_wait(session, *embed)
        }),
        AdminCmd::UninstallModel { yes } => {
            if !yes {
                return Err(CliError::NeedsYes(
                    "--uninstall-model would delete the AI search model and the AI search data \
                     of every mailbox. Run the command again with --yes to confirm."
                        .to_string(),
                ));
            }
            if let Some(reply) = nothing_to_uninstall(invocation)? {
                return Ok(reply);
            }
            exclusive(invocation, command, uninstall)
        }
    }
}

/// Runs `work` in an exclusive session, then ends the session (also after an error), so that
/// stdout is written only once the data folder is released.
fn exclusive(
    invocation: &Invocation,
    command: &AdminCmd,
    work: impl FnOnce(&Session) -> Result<Reply, CliError>,
) -> Result<Reply, CliError> {
    let session = Session::exclusive(invocation, command.flag())?;
    let result = work(&session);
    session.finish()?;
    result
}

fn dirs(invocation: &Invocation) -> Result<Dirs, CliError> {
    Dirs::resolve(invocation.data_dir.as_deref())
        .ok_or_else(|| CliError::DataDir("cannot locate the user data directory".to_string()))
}

/// Text of a path for the output.
fn shown(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn on_off(on: bool) -> String {
    if on { "on" } else { "off" }.to_string()
}

/// Unix seconds as a UTC date, or `none`.
fn date(seconds: Option<i64>) -> String {
    seconds
        .and_then(|s| chrono::DateTime::from_timestamp(s, 0))
        .map_or_else(
            || "none".to_string(),
            |d| d.format("%Y-%m-%d %H:%M:%S UTC").to_string(),
        )
}

fn output_error(e: serde_json::Error) -> CliError {
    CliError::Output(format!("cannot write the output: {e}"))
}

// ------------------------------------------------------------------ --paths

fn paths(invocation: &Invocation) -> Result<Reply, CliError> {
    let dirs = dirs(invocation)?;
    let executable = snippets::client_executable().ok();
    let rows = [
        ("data_dir", shown(&dirs.data)),
        ("logs_dir", shown(&dirs.logs)),
        ("audit_log", shown(&dirs.audit_file())),
        (
            "settings_file",
            shown(&dirs.data.join(settings::SETTINGS_FILE)),
        ),
        (
            "model_dir",
            shown(&crate::model::manifest::model_dir(&dirs.data)),
        ),
        (
            "executable",
            executable
                .as_deref()
                .map_or_else(|| "unknown".to_string(), shown),
        ),
    ];
    let mut value = serde_json::Map::new();
    for (key, text) in &rows {
        value.insert((*key).to_string(), Value::String(text.clone()));
    }
    if executable.is_none() {
        value.insert("executable".to_string(), Value::Null);
    }
    Ok(Reply::text(Value::Object(value), render::key_values(&rows)))
}

// ------------------------------------------------------------------ settings

/// `Settings` with `mcp.token` always `null` and `mcp.token_set`.
fn settings_json(settings: &Settings) -> Result<Value, CliError> {
    let token_set = token_of(settings).is_some();
    let mut value = serde_json::to_value(settings).map_err(output_error)?;
    if let Some(mcp) = value.get_mut("mcp").and_then(Value::as_object_mut) {
        mcp.insert("token".to_string(), Value::Null);
        mcp.insert("token_set".to_string(), Value::Bool(token_set));
    }
    Ok(value)
}

/// The well-formed MCP token of the settings, if any.
fn token_of(settings: &Settings) -> Option<&str> {
    settings
        .mcp
        .token
        .as_deref()
        .filter(|t| is_valid_mcp_token(t))
}

/// `key  value` lines of the settings; shared mailboxes are named through `names` (id, name).
fn settings_text(settings: &Settings, names: &[(String, String)]) -> String {
    let shared = if settings.mcp.allowed_mailboxes.is_empty() {
        "none".to_string()
    } else {
        settings
            .mcp
            .allowed_mailboxes
            .iter()
            .map(|id| {
                names
                    .iter()
                    .find(|(known, _)| known == id)
                    .map_or_else(|| id.clone(), |(_, name)| clean(name))
            })
            .collect::<Vec<_>>()
            .join(", ")
    };
    let token = if token_of(settings).is_some() {
        "set"
    } else {
        "not set"
    };
    render::key_values(&[
        ("language", enum_name(&settings.language)),
        ("mcp.enabled", on_off(settings.mcp.enabled)),
        ("mcp.token", token.to_string()),
        ("mcp.allowed_mailboxes", shared),
        ("mcp.allow_writes", on_off(settings.mcp.allow_writes)),
        (
            "mcp.export_dir",
            settings
                .mcp
                .export_dir
                .as_deref()
                .map_or_else(|| "none".to_string(), clean),
        ),
        ("model.status", enum_name(&settings.model.status)),
        ("model.prompt", enum_name(&settings.model.prompt)),
        ("model.installed_at", date(settings.model.installed_at)),
        ("model.snoozed_until", date(settings.model.snoozed_until)),
    ])
}

fn settings_reply(settings: &Settings, names: &[(String, String)]) -> Result<Reply, CliError> {
    Ok(Reply::text(
        settings_json(settings)?,
        settings_text(settings, names),
    ))
}

/// Note of a settings file that exists but cannot be read.
fn unreadable_note(data: &Path) -> String {
    format!(
        "the settings file {} cannot be read: the default settings are shown. The next change \
         replaces it (--set-settings asks for --yes).",
        data.join(settings::SETTINGS_FILE).display()
    )
}

fn show_settings(invocation: &Invocation) -> Result<Reply, CliError> {
    let dirs = dirs(invocation)?;
    let (settings, unreadable) = settings::load_checked(&dirs.data);
    let registry = Registry::load(&dirs.data);
    let names: Vec<(String, String)> = registry
        .entries()
        .iter()
        .map(|meta| (meta.id.clone(), name_of(meta)))
        .collect();
    let reply = settings_reply(&settings, &names)?;
    Ok(if unreadable {
        reply.note(unreadable_note(&dirs.data))
    } else {
        reply
    })
}

/// Ids and names of the mailboxes of the session.
fn session_names(session: &Session) -> Vec<(String, String)> {
    session
        .state()
        .list()
        .into_iter()
        .map(|m| (m.id, m.name))
        .collect()
}

/// `true` when `settings.json` exists but cannot be read (the session holds the lock: the file
/// is the one the state loaded).
fn settings_unreadable(session: &Session) -> bool {
    settings::load_checked(session.data_dir()).1
}

/// Refusal of a settings change that would replace an unreadable file without `--yes`.
fn refuse_unreadable(session: &Session) -> CliError {
    CliError::Refused(format!(
        "the settings file {} cannot be read. Replace it first with the default settings and \
         a change, for example: mbox-viewer --set-settings --language system --yes",
        session.data_dir().join(settings::SETTINGS_FILE).display()
    ))
}

fn set_settings(session: &Session, change: &SettingsChange, yes: bool) -> Result<Reply, CliError> {
    let state = session.state();
    if !yes && settings_unreadable(session) {
        return Err(CliError::NeedsYes(format!(
            "the settings file {} cannot be read: --yes replaces it with the default settings \
             plus this change (MCP token and shared mailboxes included). Run the command again \
             with --yes to replace it.",
            session.data_dir().join(settings::SETTINGS_FILE).display()
        )));
    }
    let policy = change.language.is_some()
        || change.mcp_enabled.is_some()
        || change.mcp_writes.is_some()
        || change.mcp_export_dir.is_some();
    if policy {
        let mut next = state.settings();
        if let Some(language) = change.language {
            next.language = language;
        }
        if let Some(enabled) = change.mcp_enabled {
            next.mcp.enabled = enabled;
        }
        if let Some(writes) = change.mcp_writes {
            next.mcp.allow_writes = writes;
        }
        if let Some(dir) = &change.mcp_export_dir {
            next.mcp.export_dir = dir.as_deref().map(absolute);
        }
        state.set_settings(next)?;
    }
    if let Some(prompt) = change.model_prompt {
        state.set_model_prompt(prompt, None)?;
    }
    let settings = state.settings();
    let reply = settings_reply(&settings, &session_names(session))?;
    Ok(mcp_off_note(reply, &settings, change.mcp_writes.is_some()))
}

/// A relative `--mcp-export-dir` is taken from the current folder (the engine accepts absolute
/// paths only); anything that cannot be made absolute is passed on and refused there.
fn absolute(dir: &str) -> String {
    let path = Path::new(dir);
    if path.is_absolute() || dir.trim().is_empty() {
        return dir.to_string();
    }
    std::path::absolute(path).map_or_else(|_| dir.to_string(), |p| shown(&p))
}

/// Adds a note when an MCP change was made while the MCP server is off.
fn mcp_off_note(reply: Reply, settings: &Settings, mcp_change: bool) -> Reply {
    if mcp_change && !settings.mcp.enabled {
        reply.note(
            "the MCP server is off: AI assistants see this change once it is on \
             (--set-settings --mcp on)",
        )
    } else {
        reply
    }
}

fn share(session: &Session, mailboxes: &[String], on: bool) -> Result<Reply, CliError> {
    let registry = Registry::try_load(session.data_dir()).map_err(|e| match e {
        RegistryError::Unreadable { .. } => {
            CliError::DataDir(format!("the data directory cannot be read: {e}"))
        }
        RegistryError::Corrupt { .. } => CliError::DataDir(format!(
            "the list of mailboxes cannot be read: {e}. Open Mbox Viewer to rebuild it."
        )),
    })?;
    let mut ids: Vec<String> = Vec::new();
    for arg in mailboxes {
        let id = super::resolve_mailbox(&registry, arg)?.id.clone();
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    if settings_unreadable(session) {
        return Err(refuse_unreadable(session));
    }
    let state = session.state();
    let mut next = state.settings();
    if on {
        for id in ids {
            if !next.mcp.allowed_mailboxes.contains(&id) {
                next.mcp.allowed_mailboxes.push(id);
            }
        }
    } else {
        next.mcp.allowed_mailboxes.retain(|id| !ids.contains(id));
    }
    let settings = state.set_settings(next)?;
    let reply = settings_reply(&settings, &session_names(session))?;
    Ok(mcp_off_note(reply, &settings, on))
}

fn regenerate_token(session: &Session) -> Result<Reply, CliError> {
    if settings_unreadable(session) {
        return Err(refuse_unreadable(session));
    }
    let settings = session.state().regenerate_mcp_token()?;
    Ok(settings_reply(&settings, &session_names(session))?.note(
        "the MCP token was replaced: set up every AI assistant again with the output of \
         --mcp-config",
    ))
}

// ------------------------------------------------------------------ --mcp-config

fn mcp_config(invocation: &Invocation) -> Result<Reply, CliError> {
    let dirs = dirs(invocation)?;
    let (settings, _) = settings::load_checked(&dirs.data);
    let token = token_of(&settings).ok_or_else(|| CliError::Refused(NO_TOKEN.to_string()))?;
    let exe = snippets::client_executable()
        .map_err(|e| CliError::Refused(format!("the path of this program is unknown: {e}")))?;
    let config = snippets::build(&exe, token, Platform::current(), cfg!(debug_assertions));
    let value = serde_json::to_value(&config).map_err(output_error)?;
    let mut reply = Reply::text(value, snippets_text(&config));
    if let Some(warning) = config.executable_warning {
        reply = reply.note(warning_text(warning));
    }
    if !settings.mcp.enabled {
        reply = reply.note(
            "the MCP server is off: AI assistants are refused until it is on \
             (--set-settings --mcp on)",
        );
    }
    if std::io::stdout().is_terminal() {
        reply = reply.note(
            "the configuration holds the MCP token, a secret: keep it out of shared documents \
             and screenshots",
        );
    }
    Ok(reply)
}

fn snippets_text(config: &McpConfigSnippets) -> String {
    let mut text = format!(
        "Claude Desktop and Cursor (mcpServers JSON):\n{}\n",
        config.claude_desktop_json
    );
    if !config.claude_code_command.is_empty() {
        text.push_str(&format!("\nClaude Code:\n{}\n", config.claude_code_command));
    }
    if !config.generic_command.is_empty() {
        text.push_str(&format!("\nOther clients:\n{}\n", config.generic_command));
    }
    text
}

fn warning_text(warning: ExecutableWarning) -> &'static str {
    match warning {
        ExecutableWarning::Translocated => {
            "this copy of Mbox Viewer runs from a temporary location (macOS App Translocation): \
             move it to the Applications folder, then print the configuration again"
        }
        ExecutableWarning::RemovableVolume => {
            "this copy of Mbox Viewer runs from a removable volume: the configuration stops \
             working when the volume is ejected"
        }
        ExecutableWarning::DevBuild => {
            "this program is a development build: the configuration stops working when it is \
             rebuilt or deleted"
        }
        ExecutableWarning::UnquotablePath => {
            "the path of this program cannot be quoted safely for a command line: only the JSON \
             configuration is printed"
        }
    }
}

// ------------------------------------------------------------------ model

fn model_text(status: &ModelStatus) -> String {
    let mut rows = vec![
        ("state", enum_name(&status.state)),
        ("model_id", status.model_id.to_string()),
        ("download_bytes", status.download_bytes.to_string()),
        ("installed_at", date(status.installed_at)),
        (
            "model_dir",
            status
                .model_dir
                .clone()
                .unwrap_or_else(|| "none".to_string()),
        ),
        ("prompt", enum_name(&status.prompt)),
    ];
    if status.fallback_available {
        rows.push(("fallback_available", "yes".to_string()));
    }
    if let Some(error) = &status.error {
        rows.push(("error", clean(&error.message)));
    }
    render::key_values(&rows)
}

fn model_reply(status: &ModelStatus) -> Result<Reply, CliError> {
    Ok(Reply::text(
        serde_json::to_value(status).map_err(output_error)?,
        model_text(status),
    ))
}

/// Waits for the jobs of the session; a signal gives [`CliError::Interrupted`] with a detail
/// that depends on how far the install went.
fn wait_install(session: &Session) -> Result<(), CliError> {
    match session.wait() {
        Waited::Idle => Ok(()),
        Waited::Interrupted(signal) => {
            let detail = if session.state().model_status().state == ModelState::Installed {
                "the AI search model is installed, but preparing the mailboxes for AI search was \
                 cancelled. Run --embed to finish it."
            } else {
                "the installation of the AI search model was cancelled. The part already \
                 downloaded is kept: run --install-model again to resume."
            };
            Err(CliError::Interrupted {
                signal,
                detail: detail.to_string(),
            })
        }
    }
}

/// The final status as a reply: exit 6 with a note when the model is not installed, or when a
/// mailbox could not be prepared for AI search (`embed`).
fn install_reply(session: &Session, embed: bool) -> Result<Reply, CliError> {
    let status = session.state().model_status();
    let mut reply = model_reply(&status)?;
    if status.state != ModelState::Installed {
        let why = status
            .error
            .as_ref()
            .map_or_else(String::new, |e| format!(": {}", clean(&e.message)));
        reply = reply
            .note(format!("the AI search model could not be installed{why}"))
            .failed();
        if status.fallback_available {
            reply = reply.note(format!(
                "the usual copy of the AI search model is no longer available. Run \
                 \"{PROGRAM} --install-model --allow-fallback\" to download the original model \
                 instead ({}, converted on this computer).",
                render::size(status.download_bytes)
            ));
        }
        return Ok(reply);
    }
    if embed {
        for mailbox in session.state().list() {
            if mailbox
                .semantic
                .as_ref()
                .is_some_and(|s| s.state == SemanticState::Failed)
            {
                reply = reply
                    .note(format!(
                        "preparing \"{}\" for AI search failed",
                        clean(&mailbox.name)
                    ))
                    .failed();
            }
        }
    }
    Ok(reply)
}

/// `--install-model`: installs the model and waits (the ready mailboxes are prepared for AI
/// search afterwards unless `embed` is off). When the usual copy is gone, `allow_fallback`
/// downloads the original model instead in the same process. An installed model is not
/// downloaded again: the mailboxes still missing AI search data are prepared.
fn install_and_wait(
    session: &Session,
    allow_fallback: bool,
    embed: bool,
) -> Result<Reply, CliError> {
    let state = session.state();
    session.set_auto_embedding(embed);
    if state.model_status().state == ModelState::Installed {
        if embed {
            state.queue_missing_embeddings()?;
            wait_install(session)?;
        }
        return Ok(install_reply(session, embed)?.note("the AI search model is already installed"));
    }
    state.install_model(false)?;
    wait_install(session)?;
    let status = state.model_status();
    if allow_fallback && status.state == ModelState::Failed && status.fallback_available {
        session.reporter().say(
            "the usual copy of the AI search model is no longer available: downloading the \
             original model instead",
        );
        state.install_model(true)?;
        wait_install(session)?;
    }
    install_reply(session, embed)
}

/// `--reinstall-model`: deletes the installed model folder, installs it again and waits.
fn reinstall_and_wait(session: &Session, embed: bool) -> Result<Reply, CliError> {
    session.set_auto_embedding(embed);
    session.state().reinstall_model()?;
    wait_install(session)?;
    install_reply(session, embed)
}

/// `--uninstall-model --yes` with no model installed and no download left in `models/`: the
/// status, read without the lock, and nothing changed (the settings keep their prompt). `None`
/// when there is something to remove, a model recorded as installed included.
fn nothing_to_uninstall(invocation: &Invocation) -> Result<Option<Reply>, CliError> {
    let dirs = dirs(invocation)?;
    let status = crate::state::semantic::model_status_readonly(&dirs.data);
    let models = crate::model::manifest::models_dir(&dirs.data);
    if status.state != ModelState::NotInstalled || std::fs::symlink_metadata(models).is_ok() {
        return Ok(None);
    }
    Ok(Some(model_reply(&status)?.note(
        "the AI search model is not installed; nothing was changed",
    )))
}

/// `--uninstall-model --yes`: removes the model, a download left in `models/` and the AI search
/// data of every mailbox.
fn uninstall(session: &Session) -> Result<Reply, CliError> {
    let status = session.state().uninstall_model()?;
    model_reply(&status)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex, mpsc};
    use std::time::Duration;

    use serde_json::json;
    use sha2::Digest;

    use super::*;
    use crate::cli::{EXIT_JOB_FAILED, Progress, Signal};
    use crate::model::ModelHost;
    use crate::model::SemanticState;
    use crate::model::manifest::{Catalog, PinnedFile, TABLE_FILE, TOKENIZER_FILE, hex};
    use crate::model::test_support::{fake_spec, fixtures};
    use crate::net::{FetchError, Fetched, Fetcher};
    use crate::settings::{Language, ModelPrompt, Settings};
    use crate::state::{AppState, MailboxStatus};

    const COPY_URL: &str = "https://huggingface.co/fake/model";
    const TOKENIZER_URL: &str = "https://huggingface.co/fake/tokenizer";
    const FALLBACK_URL: &str = "https://huggingface.co/fake/model-f32";

    /// URL held, where to say that its request arrived, and the gate it waits for.
    type Hold = (String, Mutex<mpsc::Sender<()>>, Mutex<mpsc::Receiver<()>>);
    /// What the test keeps of a held request: "arrived", and the gate to open.
    type Control = (mpsc::Receiver<()>, mpsc::Sender<()>);

    /// In-memory server of the fake model files, with a log of the requests. `hold`: the
    /// request of this URL says it arrived, then waits for the gate; a cancelled one fails.
    struct Served {
        files: HashMap<String, Vec<u8>>,
        requests: Mutex<Vec<String>>,
        hold: Option<Hold>,
    }

    impl Served {
        fn requested(&self, url: &str) -> bool {
            self.requests.lock().expect("lock").iter().any(|u| u == url)
        }

        fn count(&self) -> usize {
            self.requests.lock().expect("lock").len()
        }
    }

    impl Fetcher for Served {
        fn get(
            &self,
            url: &str,
            from: u64,
            cancel: &AtomicBool,
        ) -> std::result::Result<Fetched, FetchError> {
            self.requests.lock().expect("lock").push(url.to_string());
            if let Some((held, reached, gate)) = &self.hold
                && held == url
            {
                let _ = reached.lock().expect("lock").send(());
                let _ = gate.lock().expect("lock").recv();
                if cancel.load(Ordering::SeqCst) {
                    return Err(FetchError::Network("cancelled".into()));
                }
            }
            let data = self.files.get(url).ok_or(FetchError::Gone(404))?;
            let start = usize::try_from(from).unwrap_or(0).min(data.len());
            Ok(Fetched {
                partial: from > 0,
                body: Box::new(std::io::Cursor::new(data[start..].to_vec())),
            })
        }
    }

    fn pinned(name: &str, url: &str, bytes: &[u8]) -> PinnedFile {
        PinnedFile {
            name: name.into(),
            url: url.into(),
            size: bytes.len() as u64,
            sha256: hex(&sha2::Sha256::digest(bytes)),
        }
    }

    /// The fake model as an f32 table (the original model of a fallback install).
    fn f32_table(table: &[u8]) -> Vec<u8> {
        let spec = fake_spec();
        let model = crate::model::safetensors::Table::parse(table.to_vec(), spec).expect("t");
        let mut data = Vec::new();
        for row in 0..spec.rows {
            let mut acc = vec![0f32; spec.dim];
            model.add_row(row, &mut acc);
            for v in acc {
                data.extend_from_slice(&v.to_le_bytes());
            }
        }
        let header = format!(
            "{{\"embeddings\":{{\"dtype\":\"F32\",\"shape\":[{},{}],\"data_offsets\":[0,{}]}}}}",
            spec.rows,
            spec.dim,
            data.len()
        );
        let mut file = (header.len() as u64).to_le_bytes().to_vec();
        file.extend_from_slice(header.as_bytes());
        file.extend_from_slice(&data);
        file
    }

    struct Env {
        _tmp: tempfile::TempDir,
        work: PathBuf,
        data: PathBuf,
        served: Arc<Served>,
        session: Session,
    }

    /// A session over a state with the fake model served in memory. `gone_copy`: the int8 copy
    /// answers 404 (the fallback becomes possible). `hold`: the request of the table waits for
    /// the gate (returned).
    fn env_with(gone_copy: bool, hold: bool) -> (Env, Option<Control>) {
        let tmp = tempfile::tempdir().expect("tmp");
        let data = tmp.path().join("data");
        let work = tmp.path().join("work");
        std::fs::create_dir_all(&work).expect("mkdir");
        let table = std::fs::read(fixtures().join("fake/model.safetensors")).expect("table");
        let tokenizer = std::fs::read(fixtures().join("fake/tokenizer.json")).expect("tok");
        let fallback = f32_table(&table);
        let mut catalog = Catalog::potion();
        catalog.spec = fake_spec();
        catalog.table = pinned(TABLE_FILE, COPY_URL, &table);
        catalog.tokenizer = pinned(TOKENIZER_FILE, TOKENIZER_URL, &tokenizer);
        catalog.fallback_table = pinned("model-f32.safetensors", FALLBACK_URL, &fallback);
        let mut files = HashMap::from([
            (TOKENIZER_URL.to_string(), tokenizer),
            (FALLBACK_URL.to_string(), fallback),
        ]);
        if !gone_copy {
            files.insert(COPY_URL.to_string(), table);
        }
        let (control, hold) = if hold {
            let (reached_tx, reached_rx) = mpsc::channel();
            let (gate_tx, gate_rx) = mpsc::channel();
            (
                Some((reached_rx, gate_tx)),
                Some((
                    COPY_URL.to_string(),
                    Mutex::new(reached_tx),
                    Mutex::new(gate_rx),
                )),
            )
        } else {
            (None, None)
        };
        let served = Arc::new(Served {
            files,
            requests: Mutex::new(Vec::new()),
            hold,
        });
        let host = ModelHost::with(&data, catalog, Duration::from_secs(300));
        let fetcher: Arc<dyn Fetcher> = served.clone();
        let state = AppState::new(data.clone())
            .with_temp_dir(tmp.path().join("tmp"))
            .with_semantic(host, fetcher);
        let session = Session::with_state(state, Progress::None);
        (
            Env {
                _tmp: tmp,
                work,
                data,
                served,
                session,
            },
            control,
        )
    }

    fn env() -> Env {
        env_with(false, false).0
    }

    /// Opens a copy of the Gmail Takeout fixture and waits for its indexing; its id.
    fn open(env: &Env) -> String {
        let path = env.work.join("gmail-takeout-sample.mbox");
        std::fs::copy(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/gmail-takeout-sample.mbox"),
            &path,
        )
        .expect("copy");
        let info = env
            .session
            .state()
            .open_mailbox(&path, env.session.emitter())
            .expect("open");
        assert_eq!(env.session.wait(), crate::cli::Waited::Idle);
        let listed = env.session.state().list();
        let mailbox = listed.iter().find(|m| m.id == info.id).expect("listed");
        assert_eq!(mailbox.status, MailboxStatus::Ready);
        info.id
    }

    fn semantic_state(env: &Env, id: &str) -> Option<SemanticState> {
        env.session
            .state()
            .list()
            .into_iter()
            .find(|m| m.id == id)
            .and_then(|m| m.semantic.map(|s| s.state))
    }

    #[test]
    fn install_then_prepare_the_mailboxes() {
        let env = env();
        let id = open(&env);
        let reply = install_and_wait(&env.session, false, true).expect("install");
        assert_eq!(reply.exit, 0, "{reply:?}");
        assert_eq!(reply.json["state"], "installed");
        assert!(crate::model::manifest::model_dir(&env.data).is_dir());
        assert_eq!(semantic_state(&env, &id), Some(SemanticState::Ready));
        assert!(!env.served.requested(FALLBACK_URL));
        let crate::cli::Stdout::Text(text) = &reply.text else {
            panic!("text expected");
        };
        assert!(
            text.lines()
                .any(|l| l.starts_with("state ") && l.ends_with("installed")),
            "{text}"
        );

        // Installed already: nothing downloaded again.
        let before = env.served.count();
        let again = install_and_wait(&env.session, false, true).expect("again");
        assert_eq!(again.exit, 0);
        assert_eq!(again.json["state"], "installed");
        assert!(again.notes.iter().any(|n| n.contains("already installed")));
        assert_eq!(env.served.count(), before);
    }

    #[test]
    fn no_embed_installs_the_model_only() {
        let env = env();
        let id = open(&env);
        let reply = install_and_wait(&env.session, false, false).expect("install");
        assert_eq!(reply.exit, 0);
        assert_eq!(reply.json["state"], "installed");
        assert_ne!(semantic_state(&env, &id), Some(SemanticState::Ready));
    }

    #[test]
    fn a_gone_copy_needs_allow_fallback() {
        let (env, _) = env_with(true, false);
        let reply = install_and_wait(&env.session, false, true).expect("reply");
        assert_eq!(reply.exit, EXIT_JOB_FAILED);
        assert_eq!(reply.json["state"], "failed");
        assert_eq!(reply.json["fallback_available"], true);
        assert!(
            reply.notes.iter().any(|n| n.contains("--allow-fallback")),
            "{:?}",
            reply.notes
        );
        assert!(!env.served.requested(FALLBACK_URL));
    }

    #[test]
    fn allow_fallback_retries_with_the_original_model() {
        let (env, _) = env_with(true, false);
        let reply = install_and_wait(&env.session, true, true).expect("reply");
        assert_eq!(reply.exit, 0, "{reply:?}");
        assert_eq!(reply.json["state"], "installed");
        assert!(env.served.requested(COPY_URL));
        assert!(env.served.requested(FALLBACK_URL));
    }

    #[test]
    fn a_signal_cancels_the_install() {
        let (env, control) = env_with(false, true);
        let (reached, gate) = control.expect("control");
        let result = std::thread::scope(|scope| {
            let install = scope.spawn(|| install_and_wait(&env.session, false, true));
            reached
                .recv_timeout(Duration::from_secs(60))
                .expect("download started");
            assert!(env.session.simulate_signal(Signal::Interrupt));
            // The cancellation runs on its own thread: open the gate once the flags are set,
            // otherwise the tiny fake download can complete before the cancel is seen.
            env.session.wait_cancellation();
            gate.send(()).expect("gate");
            install.join().expect("join")
        });
        let error = result.expect_err("interrupted");
        assert_eq!(error.exit_code(), 130);
        assert!(
            error.text().starts_with("interrupted: "),
            "{}",
            error.text()
        );
        assert_ne!(
            env.session.state().model_status().state,
            crate::model::ModelState::Installed
        );
    }

    #[test]
    fn set_settings_refuses_an_unreadable_file_without_yes() {
        let env = env();
        std::fs::create_dir_all(&env.data).expect("mkdir");
        let path = env.data.join(crate::settings::SETTINGS_FILE);
        std::fs::write(&path, b"{ truncated").expect("write");
        let change = SettingsChange {
            language: Some(Language::Fr),
            ..SettingsChange::default()
        };
        let error = set_settings(&env.session, &change, false).expect_err("refused");
        assert_eq!(error.exit_code(), crate::cli::EXIT_USAGE);
        assert!(matches!(error, CliError::NeedsYes(_)), "{error:?}");
        assert!(
            error.text().contains(
                "--yes replaces it with the default settings plus this change (MCP token and \
                 shared mailboxes included)"
            ),
            "{}",
            error.text()
        );
        assert_eq!(std::fs::read(&path).expect("read"), b"{ truncated");

        let reply = set_settings(&env.session, &change, true).expect("replaced");
        assert_eq!(reply.json["language"], "fr");
        assert_eq!(crate::settings::load(&env.data).language, Language::Fr);

        let prompt = SettingsChange {
            model_prompt: Some(ModelPrompt::Never),
            mcp_enabled: Some(true),
            ..SettingsChange::default()
        };
        let reply = set_settings(&env.session, &prompt, false).expect("prompt");
        assert_eq!(reply.json["model"]["prompt"], "never");
        assert_eq!(reply.json["mcp"]["token_set"], true);
        assert_eq!(reply.json["mcp"]["token"], serde_json::Value::Null);
        let stored = crate::settings::load(&env.data);
        assert_eq!(stored.model.prompt, ModelPrompt::Never);
        assert!(stored.mcp.enabled && stored.mcp.token.is_some());
    }

    #[test]
    fn the_token_is_never_shown() {
        let mut settings = Settings::default();
        assert_eq!(
            settings_json(&settings).expect("json")["mcp"]["token_set"],
            false
        );
        settings.mcp.token = Some("a".repeat(64));
        let value = settings_json(&settings).expect("json");
        assert_eq!(value["mcp"]["token"], serde_json::Value::Null);
        assert_eq!(value["mcp"]["token_set"], true);
        assert_eq!(value["language"], json!("system"));
        let _ = Path::new("");
    }
}
