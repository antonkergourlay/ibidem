//! Command line, settings, MCP, model and paths commands (spec
//! `docs/superpowers/specs/2026-12-06-cli-complete-design.md`, sections 5.2, 6.8, 7 and 8): the
//! built binary run with the debug-only `--data-dir`. No test downloads anything: the install
//! flow is covered by the unit tests of `cli/admin.rs` with an in-memory server.

mod common;

use std::path::Path;

use common::{command, env, hold_lock, snapshot};
use mbox_viewer_lib::state::instance::{OWNER_FILE, OwnerKind};
use serde_json::Value;

/// Runs the binary on `data` and returns (exit code, stdout, stderr).
fn run(data: &Path, args: &[&str]) -> (i32, String, String) {
    let output = command(data, args).output().expect("run mbox-viewer");
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// Successful `--json` run on `data`: the parsed document.
fn json(data: &Path, args: &[&str]) -> Value {
    let mut with_json = args.to_vec();
    with_json.push("--json");
    let (code, out, err) = run(data, &with_json);
    assert_eq!(code, 0, "{args:?}: {err}");
    serde_json::from_str(&out).expect("JSON stdout")
}

/// The token stored in `settings.json`.
fn stored_token(data: &Path) -> Option<String> {
    let bytes = std::fs::read(data.join("settings.json")).ok()?;
    let value: Value = serde_json::from_slice(&bytes).ok()?;
    value["mcp"]["token"].as_str().map(str::to_string)
}

fn stored_shares(data: &Path) -> Vec<String> {
    let bytes = std::fs::read(data.join("settings.json")).expect("settings.json");
    let value: Value = serde_json::from_slice(&bytes).expect("settings");
    value["mcp"]["allowed_mailboxes"]
        .as_array()
        .expect("allowed")
        .iter()
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect()
}

#[test]
fn paths_name_every_folder_and_file_and_create_nothing() {
    let tmp = tempfile::tempdir().expect("tmp");
    let data = tmp.path().join("data");
    let paths = json(&data, &["--paths"]);
    let keys: Vec<&str> = paths
        .as_object()
        .expect("object")
        .keys()
        .map(String::as_str)
        .collect();
    let mut expected = vec![
        "audit_log",
        "data_dir",
        "executable",
        "logs_dir",
        "model_dir",
        "settings_file",
    ];
    expected.sort_unstable();
    let mut keys = keys;
    keys.sort_unstable();
    assert_eq!(keys, expected);
    let text = |key: &str| paths[key].as_str().expect(key).to_string();
    assert_eq!(text("data_dir"), data.display().to_string());
    assert_eq!(text("logs_dir"), data.join("logs").display().to_string());
    assert_eq!(
        text("audit_log"),
        data.join("logs")
            .join("mcp-audit.jsonl")
            .display()
            .to_string()
    );
    assert_eq!(
        text("settings_file"),
        data.join("settings.json").display().to_string()
    );
    assert!(Path::new(&text("model_dir")).starts_with(data.join("models")));
    assert!(Path::new(&text("executable")).is_absolute());

    let (code, out, _) = run(&data, &["--paths"]);
    assert_eq!(code, 0);
    let line = out
        .lines()
        .find(|l| l.starts_with("settings_file"))
        .expect("settings_file line");
    assert!(line.ends_with(&data.join("settings.json").display().to_string()));
    assert_eq!(out.lines().count(), 6, "{out}");
    assert!(!data.exists(), "--paths created the data folder");
}

#[test]
fn read_commands_create_nothing_and_never_print_the_token() {
    let tmp = tempfile::tempdir().expect("tmp");
    let data = tmp.path().join("data");

    // Nothing exists yet: defaults, nothing created.
    let settings = json(&data, &["--settings"]);
    assert_eq!(settings["language"], "system");
    assert_eq!(settings["mcp"]["token"], Value::Null);
    assert_eq!(settings["mcp"]["token_set"], false);
    let status = json(&data, &["--model-status"]);
    assert_eq!(status["state"], "not_installed");
    let (code, out, err) = run(&data, &["--mcp-config"]);
    assert_eq!((code, out.as_str()), (1, ""));
    assert!(
        err.contains("the MCP server has no token: enable it first with --set-settings --mcp on"),
        "{err}"
    );
    assert!(!data.exists(), "a read command created the data folder");

    // Turning MCP on generates a token, which only --mcp-config prints.
    let changed = json(&data, &["--set-settings", "--mcp", "on"]);
    assert_eq!(changed["mcp"]["enabled"], true);
    assert_eq!(changed["mcp"]["token"], Value::Null);
    assert_eq!(changed["mcp"]["token_set"], true);
    let token = stored_token(&data).expect("token generated");
    assert_eq!(token.len(), 64);
    assert!(!data.join(OWNER_FILE).exists(), "owner note left behind");

    let before = snapshot(&data);
    let (code, text, _) = run(&data, &["--settings"]);
    assert_eq!(code, 0);
    assert!(!text.contains(&token));
    let token_line = text
        .lines()
        .find(|l| l.starts_with("mcp.token "))
        .expect("token line");
    assert!(token_line.ends_with(" set"), "{token_line}");
    assert!(
        text.lines()
            .any(|l| l.starts_with("mcp.enabled ") && l.ends_with(" on")),
        "{text}"
    );
    let shown = json(&data, &["--settings"]);
    assert!(!shown.to_string().contains(&token));
    assert_eq!(shown["mcp"]["token_set"], true);

    let config = json(&data, &["--mcp-config"]);
    assert!(
        config["claude_desktop_json"]
            .as_str()
            .expect("desktop json")
            .contains(&token)
    );
    assert_eq!(config["args"], serde_json::json!(["--mcp"]));
    let (code, text, _) = run(&data, &["--mcp-config"]);
    assert_eq!(code, 0);
    assert!(text.contains(&token), "{text}");
    assert_eq!(snapshot(&data), before, "a read command changed the data");
}

#[test]
fn set_settings_changes_and_validates() {
    let tmp = tempfile::tempdir().expect("tmp");
    let data = tmp.path().join("data");
    let exports = tmp.path().join("exports");
    std::fs::create_dir_all(&exports).expect("mkdir");
    let changed = json(
        &data,
        &[
            "--set-settings",
            "--language",
            "fr",
            "--mcp-writes",
            "on",
            "--mcp-export-dir",
            exports.to_str().expect("utf-8"),
            "--model-prompt",
            "never",
        ],
    );
    assert_eq!(changed["language"], "fr");
    assert_eq!(changed["mcp"]["allow_writes"], true);
    assert_eq!(changed["mcp"]["enabled"], false);
    assert_eq!(changed["mcp"]["token_set"], false);
    let canonical = std::fs::canonicalize(&exports).expect("canonical");
    assert_eq!(
        changed["mcp"]["export_dir"],
        canonical.display().to_string()
    );
    assert_eq!(changed["model"]["prompt"], "never");
    assert_eq!(json(&data, &["--settings"]), changed);

    let cleared = json(&data, &["--set-settings", "--mcp-export-dir", "none"]);
    assert_eq!(cleared["mcp"]["export_dir"], Value::Null);
    assert_eq!(cleared["language"], "fr");

    // Inside the data folder: a validation code, exit 2, nothing changed.
    let before = snapshot(&data);
    let inside = data.to_str().expect("utf-8");
    let (code, out, err) = run(&data, &["--set-settings", "--mcp-export-dir", inside]);
    assert_eq!((code, out.as_str()), (2, ""), "{err}");
    assert!(err.contains("invalid_export_dir"), "{err}");
    assert_eq!(snapshot(&data), before);
}

#[test]
fn an_unreadable_settings_file_is_replaced_only_with_yes() {
    let tmp = tempfile::tempdir().expect("tmp");
    let data = tmp.path().join("data");
    std::fs::create_dir_all(&data).expect("mkdir");
    std::fs::write(data.join("settings.json"), b"{ truncated").expect("write");

    let (code, out, err) = run(&data, &["--settings"]);
    assert_eq!(code, 0);
    assert!(out.contains("language"), "{out}");
    assert!(err.contains("cannot be read"), "{err}");

    // A missing --yes is a usage error (exit 2), as --help --set-settings says.
    let (code, out, err) = run(&data, &["--set-settings", "--language", "en"]);
    assert_eq!((code, out.as_str()), (2, ""), "{err}");
    assert!(err.contains("Run the command again with --yes"), "{err}");
    let (code, _, err) = run(&data, &["--share", "x"]);
    assert_eq!(code, 1, "{err}");
    assert_eq!(
        std::fs::read(data.join("settings.json")).expect("read"),
        b"{ truncated"
    );

    let changed = json(&data, &["--set-settings", "--language", "en", "--yes"]);
    assert_eq!(changed["language"], "en");
    assert_eq!(json(&data, &["--settings"])["language"], "en");
}

#[test]
fn share_unshare_and_token_regeneration() {
    let env = env();
    let data = &env.data;

    let (code, out, err) = run(data, &["--share", &env.id, "no-such-mailbox"]);
    assert_eq!((code, out.as_str()), (1, ""), "{err}");
    assert!(err.contains("no-such-mailbox"), "{err}");
    assert!(!data.join("settings.json").exists(), "nothing may change");

    let shared = json(data, &["--share", &env.id, &env.copy_id]);
    assert_eq!(
        shared["mcp"]["allowed_mailboxes"],
        serde_json::json!([env.id, env.copy_id])
    );
    assert_eq!(
        stored_shares(data),
        vec![env.id.clone(), env.copy_id.clone()]
    );
    // Sharing again changes nothing; a name resolves like everywhere else.
    json(data, &["--share", "gmail-takeout-sample"]);
    assert_eq!(
        stored_shares(data),
        vec![env.id.clone(), env.copy_id.clone()]
    );

    let (code, text, _) = run(data, &["--unshare", "gmail-takeout-sample-copy"]);
    assert_eq!(code, 0);
    assert!(text.contains("mcp.allowed_mailboxes"), "{text}");
    assert_eq!(stored_shares(data), vec![env.id.clone()]);
    let unshared = json(data, &["--unshare", &env.id]);
    assert_eq!(unshared["mcp"]["allowed_mailboxes"], serde_json::json!([]));
    assert!(stored_shares(data).is_empty());

    // Regeneration needs --yes.
    json(data, &["--set-settings", "--mcp", "on"]);
    let token = stored_token(data).expect("token");
    let (code, out, err) = run(data, &["--regenerate-mcp-token"]);
    assert_eq!((code, out.as_str()), (2, ""), "{err}");
    assert!(err.contains("--yes"), "{err}");
    assert_eq!(stored_token(data).as_deref(), Some(token.as_str()));
    let regenerated = json(data, &["--regenerate-mcp-token", "--yes"]);
    assert_eq!(regenerated["mcp"]["token"], Value::Null);
    assert_eq!(regenerated["mcp"]["token_set"], true);
    let new_token = stored_token(data).expect("new token");
    assert_ne!(new_token, token);
    assert!(!regenerated.to_string().contains(&new_token));
}

#[test]
fn model_commands_without_a_model() {
    let tmp = tempfile::tempdir().expect("tmp");
    let data = tmp.path().join("data");
    let (code, out, err) = run(&data, &["--uninstall-model"]);
    assert_eq!((code, out.as_str()), (2, ""), "{err}");
    assert!(err.contains("--yes"), "{err}");
    assert!(!data.exists());

    let removed = json(&data, &["--uninstall-model", "--yes"]);
    assert_eq!(removed["state"], "not_installed");
    assert!(!data.exists(), "nothing to remove, nothing created");
    let (code, text, err) = run(&data, &["--uninstall-model", "--yes"]);
    assert_eq!(code, 0, "{err}");
    assert!(
        text.lines()
            .any(|l| l.starts_with("state ") && l.ends_with("not_installed")),
        "{text}"
    );
    assert!(
        err.contains("the AI search model is not installed; nothing was changed"),
        "{err}"
    );
    assert!(!data.exists());
    let (code, text, _) = run(&data, &["--model-status"]);
    assert_eq!(code, 0);
    assert!(
        text.lines()
            .any(|l| l.starts_with("state ") && l.ends_with("not_installed")),
        "{text}"
    );
}

#[test]
fn uninstalling_no_model_keeps_the_settings_and_needs_no_lock() {
    let tmp = tempfile::tempdir().expect("tmp");
    let data = tmp.path().join("data");
    let set = json(&data, &["--set-settings", "--model-prompt", "ask"]);
    assert_eq!(set["model"]["prompt"], "ask");
    let settings = std::fs::read(data.join("settings.json")).expect("settings");
    // Even while the app holds the data folder: there is nothing to remove.
    let guard = hold_lock(&data, OwnerKind::App);
    let before = snapshot(&data);
    let (code, _, err) = run(&data, &["--uninstall-model", "--yes"]);
    assert_eq!(code, 0, "{err}");
    assert!(err.contains("nothing was changed"), "{err}");
    let removed = json(&data, &["--uninstall-model", "--yes"]);
    assert_eq!(removed["state"], "not_installed");
    assert_eq!(removed["prompt"], "ask");
    assert_eq!(snapshot(&data), before);
    assert_eq!(
        std::fs::read(data.join("settings.json")).expect("settings"),
        settings
    );
    drop(guard);
    assert_eq!(json(&data, &["--settings"])["model"]["prompt"], "ask");
}

#[test]
fn while_the_app_runs_exclusive_commands_exit_5_and_read_ones_work() {
    let env = env();
    let data = &env.data;
    json(data, &["--set-settings", "--mcp", "on"]);
    // A download left in models/: --uninstall-model has something to remove.
    std::fs::create_dir_all(data.join("models").join("staging")).expect("mkdir");
    std::fs::write(data.join("models").join("staging").join("part"), b"x").expect("write");
    let guard = hold_lock(data, OwnerKind::App);
    let before = snapshot(data);
    let exclusive: [&[&str]; 7] = [
        &["--set-settings", "--language", "fr"],
        &["--share", &env.id],
        &["--unshare", &env.id],
        &["--regenerate-mcp-token", "--yes"],
        &["--install-model"],
        &["--reinstall-model"],
        &["--uninstall-model", "--yes"],
    ];
    for args in exclusive {
        let (code, out, err) = run(data, args);
        assert_eq!((code, out.as_str()), (5, ""), "{args:?}: {err}");
        assert!(err.contains("Mbox Viewer"), "{args:?}: {err}");
        assert_eq!(snapshot(data), before, "{args:?} changed the data");
    }
    for args in [
        &["--settings"][..],
        &["--mcp-config"],
        &["--model-status"],
        &["--paths"],
    ] {
        let (code, _, err) = run(data, args);
        assert_eq!(code, 0, "{args:?}: {err}");
    }
    assert_eq!(snapshot(data), before);
    drop(guard);
}
