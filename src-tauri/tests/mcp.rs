//! MCP server end to end: the built binary is launched as a child process (`--mcp`, token in
//! `MBOX_VIEWER_MCP_TOKEN`, debug-only `--data-dir`) on a temporary data directory where the
//! Gmail Takeout fixture was indexed by the app engine, and driven over stdio with the rmcp
//! client: handshake, tools, policy changes between calls (no restart), resources, audit log.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use mbox_viewer_lib::index::indexer::IndexingProgress;
use mbox_viewer_lib::settings::{self, Settings};
use mbox_viewer_lib::state::{AppState, Emitter, MailboxInfo, MailboxStatus};
use rmcp::ServiceExt;
use rmcp::model::{
    CallToolRequestParams, CallToolResult, GetPromptRequestParams, ReadResourceRequestParams,
};
use rmcp::service::{RoleClient, RunningService};
use rmcp::transport::{ConfigureCommandExt, TokioChildProcess};
use serde_json::{Value, json};

/// Canonical form of an existing path as the app gives it: without the `\\?\` prefix of Windows.
fn canonical(path: &Path) -> PathBuf {
    let canonical = std::fs::canonicalize(path).expect("canonical");
    match canonical.to_str().and_then(|p| p.strip_prefix(r"\\?\")) {
        Some(simple) => PathBuf::from(simple),
        None => canonical,
    }
}

const TOKEN: &str = "5f1d3c2b4a69788796a5b4c3d2e1f0a1b2c3d4e5f60718293a4b5c6d7e8f9012";

#[derive(Default)]
struct Ready {
    done: Mutex<Vec<MailboxInfo>>,
    changed: Condvar,
}

impl Emitter for Ready {
    fn emit_progress(&self, _progress: &IndexingProgress) {}
    fn emit_mailbox(&self, mailbox: &MailboxInfo) {
        self.done.lock().expect("lock").push(mailbox.clone());
        self.changed.notify_all();
    }
}

/// Temporary data directory with the fixture opened and indexed by the app engine.
struct Env {
    _tmp: tempfile::TempDir,
    data: PathBuf,
    mbox: PathBuf,
    exports: PathBuf,
    id: String,
}

fn env() -> Env {
    env_with(|root| root.join("data"))
}

/// Like [`env`], with the data directory chosen inside the temporary root.
fn env_with(data_dir: impl FnOnce(&Path) -> PathBuf) -> Env {
    let tmp = tempfile::tempdir().expect("tmp");
    let data = data_dir(tmp.path());
    let mbox = tmp.path().join("gmail-takeout-sample.mbox");
    let exports = tmp.path().join("exports");
    std::fs::create_dir_all(&exports).expect("mkdir");
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/gmail-takeout-sample.mbox"),
        &mbox,
    )
    .expect("copy fixture");
    let state = AppState::new(data.clone());
    let ready = Arc::new(Ready::default());
    let info = state.open_mailbox(&mbox, ready.clone()).expect("open");
    if info.status != MailboxStatus::Ready {
        let guard = ready.done.lock().expect("lock");
        let (guard, timeout) = ready
            .changed
            .wait_timeout_while(guard, Duration::from_secs(60), |done| {
                !done
                    .iter()
                    .any(|m| m.id == info.id && m.status != MailboxStatus::Indexing)
            })
            .expect("wait");
        assert!(!timeout.timed_out(), "indexing not finished");
        drop(guard);
    }
    Env {
        _tmp: tmp,
        data,
        mbox,
        exports,
        id: info.id,
    }
}

impl Env {
    fn write_policy(&self, edit: impl FnOnce(&mut Settings)) {
        let mut s = settings::load(&self.data);
        s.mcp.enabled = true;
        s.mcp.token = Some(TOKEN.to_string());
        s.mcp.allowed_mailboxes = vec![self.id.clone()];
        edit(&mut s);
        settings::save(&self.data, &s).expect("save settings");
    }

    fn audit_lines(&self) -> Vec<Value> {
        std::fs::read_to_string(self.data.join("logs").join("mcp-audit.jsonl"))
            .unwrap_or_default()
            .lines()
            .map(|l| serde_json::from_str(l).expect("audit json"))
            .collect()
    }
}

type Client = RunningService<RoleClient, ()>;

async fn connect(env: &Env, token: &str) -> Client {
    let data = env.data.clone();
    let token = token.to_string();
    let transport = TokioChildProcess::new(
        tokio::process::Command::new(env!("CARGO_BIN_EXE_mbox-viewer")).configure(move |cmd| {
            cmd.arg("--mcp").arg("--data-dir").arg(&data);
            cmd.env("MBOX_VIEWER_MCP_TOKEN", &token);
        }),
    )
    .expect("spawn server");
    ().serve(transport).await.expect("handshake")
}

async fn call(client: &Client, tool: &str, args: Value) -> CallToolResult {
    let args = args.as_object().cloned().unwrap_or_default();
    client
        .call_tool(CallToolRequestParams::new(tool.to_string()).with_arguments(args))
        .await
        .expect("tools/call")
}

fn text(result: &CallToolResult) -> String {
    result
        .content
        .iter()
        .filter_map(|c| c.as_text().map(|t| t.text.clone()))
        .collect()
}

/// Successful call: its JSON.
async fn ok(client: &Client, tool: &str, args: Value) -> Value {
    let result = call(client, tool, args).await;
    assert_ne!(result.is_error, Some(true), "{tool}: {}", text(&result));
    serde_json::from_str(&text(&result)).expect("JSON result")
}

/// Failed call: its error text, which must start with `code`.
async fn err(client: &Client, tool: &str, args: Value, code: &str) -> String {
    let result = call(client, tool, args).await;
    assert_eq!(
        result.is_error,
        Some(true),
        "{tool} should fail: {}",
        text(&result)
    );
    let message = text(&result);
    assert!(
        message.starts_with(&format!("{code}: ")),
        "{tool}: {message}"
    );
    message
}

#[tokio::test]
async fn server_serves_the_fixture_and_follows_the_policy_between_calls() {
    let env = env();
    env.write_policy(|_| {});
    let client = connect(&env, TOKEN).await;
    let id = env.id.clone();

    // Identity and tools.
    let info = client.peer_info().expect("server info");
    assert_eq!(
        info.server_info.as_ref().map(|s| s.name.as_str()),
        Some("mbox-viewer")
    );
    assert!(
        info.instructions
            .as_deref()
            .is_some_and(|i| i.contains("list_mailboxes"))
    );
    let tools = client.list_all_tools().await.expect("tools/list");
    let names: Vec<String> = tools.iter().map(|t| t.name.to_string()).collect();
    assert_eq!(names.len(), 19);
    for tool in &tools {
        let annotations = tool.annotations.as_ref().expect("annotations");
        assert!(
            annotations.read_only_hint.is_some()
                && annotations.destructive_hint.is_some()
                && annotations.idempotent_hint.is_some()
                && annotations.open_world_hint.is_some(),
            "{} must declare all four hints: {annotations:?}",
            tool.name
        );
    }
    for name in [
        "search_messages",
        "get_message",
        "save_attachment",
        "set_message_tags",
    ] {
        assert!(names.contains(&name.to_string()), "{name}");
    }

    // Read tools.
    let mailboxes = ok(&client, "list_mailboxes", json!({})).await;
    assert_eq!(mailboxes["mailboxes"][0]["id"], id.as_str());
    assert_eq!(mailboxes["mailboxes"][0]["status"], "ready");
    let search = ok(
        &client,
        "search_messages",
        json!({ "mailbox": id, "query": "subject:kickoff", "limit": "2" }),
    )
    .await;
    assert!(search["total"].as_u64().is_some_and(|t| t >= 3), "{search}");
    assert_eq!(search["limit"], 2);
    assert_eq!(search["items"].as_array().map(Vec::len), Some(2));
    assert_eq!(search["next_offset"], 2);
    let clamped = ok(
        &client,
        "search_messages",
        json!({ "mailbox": id, "limit": 500 }),
    )
    .await;
    assert_eq!(clamped["limit"], 50);
    assert_eq!(clamped["next_offset"], Value::Null);
    let first = search["items"][0]["id"].as_u64().expect("id");
    let message = ok(
        &client,
        "get_message",
        json!({ "mailbox": id, "id": first }),
    )
    .await;
    assert!(
        message["subject"]
            .as_str()
            .is_some_and(|s| s.contains("kickoff")),
        "{message}"
    );
    assert!(message["text"].as_str().is_some_and(|t| !t.is_empty()));
    assert!(message.get("html_body").is_none() && message.get("headers").is_none());
    let thread = ok(&client, "get_thread", json!({ "mailbox": id, "id": first })).await;
    assert!(
        thread["messages"].as_array().is_some_and(|m| m.len() >= 3),
        "{thread}"
    );
    assert_eq!(thread["omitted"], 0);
    ok(&client, "list_labels", json!({ "mailbox": id })).await;
    ok(
        &client,
        "suggest_senders",
        json!({ "mailbox": id, "prefix": "" }),
    )
    .await;
    err(
        &client,
        "get_message",
        json!({ "mailbox": id, "id": 999_999 }),
        "not_found",
    )
    .await;
    err(
        &client,
        "get_message",
        json!({ "mailbox": id, "id": -1 }),
        "invalid_argument",
    )
    .await;

    // No existence oracle: unknown and malformed ids give the same answer.
    let unknown = err(
        &client,
        "list_labels",
        json!({ "mailbox": "fedcba9876543210" }),
        "mailbox_not_allowed",
    )
    .await;
    assert!(unknown.contains("Call list_mailboxes"));
    err(
        &client,
        "list_labels",
        json!({ "mailbox": "../../etc" }),
        "mailbox_not_allowed",
    )
    .await;

    // Writes refused, then allowed after editing settings.json (same server process).
    err(
        &client,
        "set_message_tags",
        json!({ "mailbox": id, "ids": [first], "add": ["Agent"] }),
        "writes_not_allowed",
    )
    .await;
    env.write_policy(|s| s.mcp.allow_writes = true);
    err(
        &client,
        "set_message_tags",
        json!({ "mailbox": id, "ids": [first], "add": ["Agent"] }),
        "not_found",
    )
    .await;
    let tag = ok(
        &client,
        "create_tag",
        json!({ "mailbox": id, "name": "Agent", "color": "rose" }),
    )
    .await;
    assert_eq!(tag["created"], true);
    assert_eq!(tag["tag"]["color"], 15);
    let again = ok(
        &client,
        "create_tag",
        json!({ "mailbox": id, "name": "agent" }),
    )
    .await;
    assert_eq!(again["created"], false);
    let tagged = ok(
        &client,
        "set_message_tags",
        json!({ "mailbox": id, "ids": [first, 999_999], "add": ["AGENT"] }),
    )
    .await;
    assert_eq!(tagged["updated"], 1);
    assert_eq!(tagged["unknown_ids"], json!([999_999]));
    let folder = ok(
        &client,
        "create_folder",
        json!({ "mailbox": id, "name": "Follow up" }),
    )
    .await;
    ok(
        &client,
        "add_to_folder",
        json!({ "mailbox": id, "folder": folder["folder"]["id"], "ids": [first] }),
    )
    .await;
    let decorated = ok(
        &client,
        "get_message",
        json!({ "mailbox": id, "id": first }),
    )
    .await;
    assert_eq!(decorated["tags"], json!(["Agent"]));
    assert_eq!(decorated["folders"], json!(["Follow up"]));
    // The app sees the agent's changes through the shared annotations file.
    let app = AppState::load(env.data.clone());
    let view = app.get_annotations(&id).expect("annotations");
    assert_eq!(
        view.tags
            .iter()
            .map(|t| t.name.as_str())
            .collect::<Vec<_>>(),
        vec!["Agent"]
    );
    assert_eq!(view.tags[0].count, 1);

    // Attachments: refused without an export folder, traversal refused, then written once.
    let with_attachment = ok(
        &client,
        "search_messages",
        json!({ "mailbox": id, "query": "filename:report-q3.pdf" }),
    )
    .await;
    let att_id = with_attachment["items"][0]["id"]
        .as_u64()
        .expect("message with attachment");
    let detail = ok(
        &client,
        "get_message",
        json!({ "mailbox": id, "id": att_id }),
    )
    .await;
    let index = detail["attachments"][0]["index"]
        .as_u64()
        .expect("attachment index");
    err(
        &client,
        "save_attachment",
        json!({ "mailbox": id, "id": att_id, "attachment_index": index }),
        "export_dir_not_set",
    )
    .await;
    let exports = env.exports.clone();
    env.write_policy(|s| s.mcp.export_dir = Some(exports.to_string_lossy().into_owned()));
    err(
        &client,
        "save_attachment",
        json!({ "mailbox": id, "id": att_id, "attachment_index": index, "file_name": "../escape.pdf" }),
        "invalid_argument",
    )
    .await;
    assert!(
        !env.exports
            .parent()
            .expect("parent")
            .join("escape.pdf")
            .exists()
    );
    let saved = ok(
        &client,
        "save_attachment",
        json!({ "mailbox": id, "id": att_id, "attachment_index": index }),
    )
    .await;
    assert_eq!(saved["file_name"], "report-q3.pdf");
    let written = PathBuf::from(saved["path"].as_str().expect("path"));
    assert_eq!(written.parent(), Some(canonical(&env.exports).as_path()));
    assert!(written.is_file());
    err(
        &client,
        "save_attachment",
        json!({ "mailbox": id, "id": att_id, "attachment_index": index }),
        "invalid_argument",
    )
    .await;
    ok(
        &client,
        "save_attachment",
        json!({ "mailbox": id, "id": att_id, "attachment_index": index, "overwrite": true }),
    )
    .await;

    // Resources.
    let resources = client.list_all_resources().await.expect("resources/list");
    assert_eq!(resources.len(), 3, "the mailbox, its tags and its folders");
    assert_eq!(resources[0].uri, format!("mbox://{id}"));
    let read = client
        .read_resource(ReadResourceRequestParams::new(format!(
            "mbox://{id}/messages/{first}"
        )))
        .await
        .expect("resources/read");
    let body = serde_json::to_value(&read.contents[0]).expect("contents");
    assert!(
        body["text"]
            .as_str()
            .is_some_and(|t| t.starts_with("[Untrusted email content")),
        "{body}"
    );
    assert!(
        client
            .read_resource(ReadResourceRequestParams::new(format!(
                "mbox://{id}/messages/{first}/"
            )))
            .await
            .is_err()
    );

    // Revocation on the next call: unshared mailbox, then disabled.
    env.write_policy(|s| s.mcp.allowed_mailboxes.clear());
    err(
        &client,
        "get_message",
        json!({ "mailbox": id, "id": first }),
        "mailbox_not_allowed",
    )
    .await;
    let empty = ok(&client, "list_mailboxes", json!({})).await;
    assert_eq!(empty["mailboxes"], json!([]));
    assert!(empty["hint"].as_str().is_some());
    env.write_policy(|s| s.mcp.enabled = false);
    let disabled = err(&client, "list_mailboxes", json!({}), "mcp_disabled").await;
    assert!(!disabled.contains(TOKEN));
    assert!(
        client
            .list_all_resources()
            .await
            .expect("resources/list")
            .is_empty()
    );
    // The tool list stays static, so the client configuration stays valid.
    assert_eq!(client.list_all_tools().await.expect("tools/list").len(), 19);
    client.cancel().await.expect("close");

    // Wrong token: handshake fine, every call refused.
    env.write_policy(|_| {});
    let intruder = connect(&env, &"0".repeat(64)).await;
    let refused = err(&intruder, "list_mailboxes", json!({}), "invalid_token").await;
    assert!(!refused.contains(TOKEN));
    intruder.cancel().await.expect("close");

    // Audit: every call and denial logged, never content.
    let audit = env.audit_lines();
    assert!(audit.len() > 30, "{} lines", audit.len());
    assert!(audit.iter().any(|l| l["error"] == "writes_not_allowed"));
    assert!(audit.iter().any(|l| l["error"] == "invalid_token"));
    assert!(audit.iter().any(|l| l["tool"] == "resources/read"));
    assert!(
        audit
            .iter()
            .any(|l| l["tool"] == "save_attachment" && l["result"]["file_name"] == "report-q3.pdf")
    );
    let raw =
        std::fs::read_to_string(env.data.join("logs").join("mcp-audit.jsonl")).expect("audit");
    assert!(
        !raw.contains("project kickoff meeting") && !raw.contains(TOKEN),
        "no subject or token in the audit log"
    );
    let server_log =
        std::fs::read_to_string(env.data.join("logs").join("mcp-server.log")).unwrap_or_default();
    assert!(!server_log.contains(TOKEN));
}

#[tokio::test]
async fn v06_tools_prompts_and_resources_over_stdio() {
    let env = env();
    let exports = env.exports.clone();
    env.write_policy(|_| {});
    let client = connect(&env, TOKEN).await;
    let id = env.id.clone();

    // Prompts: static list, arguments checked, the policy applied.
    let prompts = client.list_all_prompts().await.expect("prompts/list");
    let names: Vec<&str> = prompts.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "summarize_thread",
            "find_messages_about",
            "who_writes_about"
        ]
    );
    let mut params = GetPromptRequestParams::new("summarize_thread");
    params.arguments = json!({ "mailbox": id, "id": "3" }).as_object().cloned();
    let prompt = client.get_prompt(params).await.expect("prompts/get");
    let message = serde_json::to_value(&prompt.messages[0]).expect("message");
    assert_eq!(message["role"], "user");
    assert!(
        message["content"]["text"]
            .as_str()
            .is_some_and(|t| t.contains("get_thread")),
        "{message}"
    );
    let mut params = GetPromptRequestParams::new("who_writes_about");
    params.arguments = json!({}).as_object().cloned();
    assert!(client.get_prompt(params).await.is_err(), "missing topic");

    // Statistics, similar messages, attachment text, search over every mailbox.
    let stats = ok(
        &client,
        "get_statistics",
        json!({ "mailbox": id, "group_by": "month", "limit": 3 }),
    )
    .await;
    assert_eq!(stats["total"], 30, "{stats}");
    assert_eq!(stats["buckets"].as_array().map(Vec::len), Some(3));
    let last_month = stats["buckets"][2]["key"].as_str().expect("key");
    assert_eq!(last_month, "2024-09");
    err(
        &client,
        "get_statistics",
        json!({ "mailbox": id }),
        "invalid_argument",
    )
    .await;
    let people = ok(&client, "list_people", json!({ "mailbox": id, "limit": 2 })).await;
    assert_eq!(people["total"], 11, "{people}");
    assert_eq!(people["people"][0]["address"], "sam.owner@example.net");
    assert_eq!(people["people"].as_array().map(Vec::len), Some(2));
    err(
        &client,
        "list_people",
        json!({ "mailbox": id, "sort": "date_desc" }),
        "invalid_argument",
    )
    .await;
    let similar = ok(
        &client,
        "search_similar",
        json!({ "mailbox": id, "id": 0, "limit": 5 }),
    )
    .await;
    assert!(
        similar["items"].as_array().is_some_and(|i| i.len() <= 5),
        "{similar}"
    );
    err(
        &client,
        "search_similar",
        json!({ "mailbox": id, "id": 999_999 }),
        "not_found",
    )
    .await;
    let attachment = ok(
        &client,
        "get_attachment_text",
        json!({ "mailbox": id, "id": 2, "attachment_index": 0 }),
    )
    .await;
    assert_eq!(
        attachment["filename"], "budget-atlas-2024.pdf",
        "{attachment}"
    );
    assert!(
        ["no_text", "unsupported"].contains(&attachment["status"].as_str().unwrap_or_default()),
        "{attachment}"
    );
    let everywhere = ok(
        &client,
        "search_all_mailboxes",
        json!({ "query": "subject:kickoff", "limit": 2 }),
    )
    .await;
    assert!(
        everywhere["total"].as_u64().is_some_and(|t| t >= 3),
        "{everywhere}"
    );
    assert_eq!(everywhere["items"][0]["mailbox"], id.as_str());
    assert_eq!(everywhere["mailboxes"][0]["id"], id.as_str());

    // Tags and folders resources.
    let read = client
        .read_resource(ReadResourceRequestParams::new(format!("mbox://{id}/tags")))
        .await
        .expect("resources/read tags");
    let body = serde_json::to_value(&read.contents[0]).expect("contents");
    assert_eq!(body["mimeType"], "application/json");
    assert_eq!(body["text"], "{\"tags\":[]}");
    let templates = client
        .list_all_resource_templates()
        .await
        .expect("templates");
    assert_eq!(templates.len(), 3);

    // Export: gated by the export folder, then written once, never replaced silently.
    err(
        &client,
        "export_messages",
        json!({ "mailbox": id, "query": "subject:kickoff" }),
        "export_dir_not_set",
    )
    .await;
    env.write_policy(|s| s.mcp.export_dir = Some(exports.to_string_lossy().into_owned()));
    let exported = ok(
        &client,
        "export_messages",
        json!({ "mailbox": id, "query": "subject:kickoff", "file_name": "kickoff" }),
    )
    .await;
    assert_eq!(exported["file_name"], "kickoff.mbox");
    let written = PathBuf::from(exported["path"].as_str().expect("path"));
    assert_eq!(written.parent(), Some(canonical(&exports).as_path()));
    let bytes = std::fs::read(&written).expect("export");
    assert_eq!(exported["size"], bytes.len());
    assert_eq!(
        exported["messages"].as_u64(),
        Some(mbox_viewer_lib::mbox::split_mbox_bytes(&bytes).len() as u64)
    );
    err(
        &client,
        "export_messages",
        json!({ "mailbox": id, "ids": [0], "file_name": "kickoff" }),
        "invalid_argument",
    )
    .await;
    let zipped = ok(
        &client,
        "export_messages",
        json!({ "mailbox": id, "ids": [0, 1], "format": "eml_zip", "file_name": "two" }),
    )
    .await;
    assert_eq!(zipped["file_name"], "two.zip");
    assert!(exports.join("two.zip").is_file());
    client.cancel().await.expect("close");

    let audit = env.audit_lines();
    for tool in [
        "get_statistics",
        "list_people",
        "search_similar",
        "get_attachment_text",
        "search_all_mailboxes",
        "export_messages",
        "prompts/get",
    ] {
        assert!(audit.iter().any(|l| l["tool"] == tool), "{tool} audited");
    }
    assert!(
        audit
            .iter()
            .any(|l| l["tool"] == "export_messages" && l["result"] == "started")
    );
    let raw =
        std::fs::read_to_string(env.data.join("logs").join("mcp-audit.jsonl")).expect("audit");
    assert!(
        !raw.contains("project kickoff meeting"),
        "no subject in the audit log"
    );
}

/// v0.7: a dynamic folder created in the app is listed with its kind, never changed by hand
/// through MCP, and exported by `export_messages` with `folder_id`.
#[tokio::test]
async fn dynamic_folders_over_stdio() {
    let env = env();
    let exports = env.exports.clone();
    let state = AppState::load(env.data.clone());
    let folder = state
        .create_dynamic_folder(&env.id, "Newsletters", "from:newsletter@techweekly.example")
        .expect("dynamic folder");
    assert_eq!(folder.count, 5);
    drop(state);
    env.write_policy(|s| {
        s.mcp.allow_writes = true;
        s.mcp.export_dir = Some(exports.to_string_lossy().into_owned());
    });
    let client = connect(&env, TOKEN).await;
    let id = env.id.clone();

    let lists = ok(&client, "list_tags_and_folders", json!({ "mailbox": id })).await;
    let listed = &lists["folders"][0];
    assert_eq!(listed["kind"], "dynamic", "{lists}");
    assert_eq!(listed["query"], "from:newsletter@techweekly.example");
    assert_eq!(listed["count"], 5);
    assert!(listed.get("stale").is_none(), "{lists}");
    let message = err(
        &client,
        "add_to_folder",
        json!({ "mailbox": id, "folder": "Newsletters", "ids": [0] }),
        "invalid_argument",
    )
    .await;
    assert!(message.contains("dynamic folder"), "{message}");
    let exported = ok(
        &client,
        "export_messages",
        json!({ "mailbox": id, "folder_id": folder.id, "file_name": "news" }),
    )
    .await;
    assert_eq!(exported["messages"], 5, "{exported}");
    let bytes = std::fs::read(exports.join("news.mbox")).expect("export");
    assert_eq!(mbox_viewer_lib::mbox::split_mbox_bytes(&bytes).len(), 5);
    let resource = client
        .read_resource(ReadResourceRequestParams::new(format!(
            "mbox://{id}/folders"
        )))
        .await
        .expect("resources/read");
    let body = serde_json::to_value(&resource.contents[0]).expect("contents");
    let folders: Value = serde_json::from_str(body["text"].as_str().expect("text")).expect("json");
    assert_eq!(folders["folders"][0]["kind"], "dynamic");
    client.cancel().await.expect("close");
}

#[tokio::test]
async fn modified_mbox_is_refused_without_touching_the_app_files() {
    let env = env();
    env.write_policy(|_| {});
    let registry = env.data.join("mailboxes.json");
    let before = std::fs::read(&registry).expect("registry");
    let settings_before = std::fs::read(env.data.join("settings.json")).expect("settings");
    let client = connect(&env, TOKEN).await;
    let search = ok(&client, "search_messages", json!({ "mailbox": env.id })).await;
    let first = search["items"][0]["id"].as_u64().expect("id");
    // The mbox changes on disk: offsets are no longer trustworthy.
    let mut bytes = std::fs::read(&env.mbox).expect("mbox");
    bytes.extend_from_slice(
        b"\nFrom new@example.com Mon Jan  1 00:00:00 2024\nSubject: new\n\nbody\n",
    );
    std::fs::write(&env.mbox, bytes).expect("modify mbox");
    let refused = err(
        &client,
        "get_message",
        json!({ "mailbox": env.id, "id": first }),
        "mailbox_not_ready",
    )
    .await;
    assert!(refused.contains("reindex"), "{refused}");
    let listed = ok(&client, "list_mailboxes", json!({})).await;
    assert_eq!(listed["mailboxes"][0]["status"], "stale");
    client.cancel().await.expect("close");
    assert_eq!(
        std::fs::read(&registry).expect("registry"),
        before,
        "mailboxes.json untouched"
    );
    assert_eq!(
        std::fs::read(env.data.join("settings.json")).expect("settings"),
        settings_before
    );
    assert!(
        !env.data.join(".lock").exists(),
        "instance lock never taken"
    );
    assert!(
        !env.data.join("annotations").exists(),
        "no annotations file created by reads"
    );
}

#[test]
fn missing_token_exits_2_without_writing_to_stdout() {
    let tmp = tempfile::tempdir().expect("tmp");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_mbox-viewer"))
        .arg("--mcp")
        .arg("--data-dir")
        .arg(tmp.path())
        .env_remove("MBOX_VIEWER_MCP_TOKEN")
        .stdin(std::process::Stdio::null())
        .output()
        .expect("run");
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("MBOX_VIEWER_MCP_TOKEN"));
    let bad = std::process::Command::new(env!("CARGO_BIN_EXE_mbox-viewer"))
        .args(["--mcp", "--verbose"])
        .stdin(std::process::Stdio::null())
        .output()
        .expect("run");
    assert_eq!(bad.status.code(), Some(2));
    assert!(bad.stdout.is_empty());
}

/// The snippets of `mcp_config_snippets` start a working server exactly as a client runs them:
/// the Claude Desktop JSON spawned without a shell (command, args, env), the generic command
/// through `sh -c`, and the Claude Code command splits into the expected argv. The executable
/// path holds a space and a single quote to exercise the quoting. No `--data-dir`: the server
/// finds the data through HOME, like an installed copy (Linux: `~/.local/share`, the XDG default
/// once the environment is cleared).
#[cfg(any(target_os = "macos", target_os = "linux"))]
#[tokio::test]
async fn copied_snippets_start_a_working_server() {
    use mbox_viewer_lib::mcp::paths::IDENTIFIER;
    use mbox_viewer_lib::mcp::snippets::{self, Platform};

    let base = if cfg!(target_os = "macos") {
        "home/Library/Application Support"
    } else {
        "home/.local/share"
    };
    let env = env_with(|root| root.join(base).join(IDENTIFIER));
    env.write_policy(|_| {});
    let home = env._tmp.path().join("home");
    let dir = env._tmp.path().join("Ibidem's copy");
    std::fs::create_dir_all(&dir).expect("mkdir");
    let exe = dir.join("mbox-viewer");
    std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_mbox-viewer"), &exe).expect("symlink");
    let s = snippets::build(&exe, TOKEN, Platform::Posix, false);
    assert_eq!(s.executable_warning, None);
    assert_eq!(s.args, vec!["--mcp".to_string()]);
    assert!(!s.generic_command.contains("--token") && !s.claude_code_command.contains("--token"));

    async fn shares_the_mailbox(cmd: tokio::process::Command, id: &str) {
        let client =
            ().serve(TokioChildProcess::new(cmd).expect("spawn"))
                .await
                .expect("handshake");
        let listed = ok(&client, "list_mailboxes", json!({})).await;
        assert_eq!(listed["mailboxes"][0]["id"], id, "{listed}");
        client.cancel().await.expect("close");
    }

    // Claude Desktop / Cursor: the JSON entry, spawned without a shell, minimal environment.
    let desktop: Value = serde_json::from_str(&s.claude_desktop_json).expect("JSON");
    let entry = &desktop["mcpServers"]["mbox-viewer"];
    let mut cmd = tokio::process::Command::new(entry["command"].as_str().expect("command"));
    cmd.env_clear().env("HOME", &home);
    for arg in entry["args"].as_array().expect("args") {
        cmd.arg(arg.as_str().expect("arg"));
    }
    for (key, value) in entry["env"].as_object().expect("env") {
        cmd.env(key, value.as_str().expect("value"));
    }
    shares_the_mailbox(cmd, &env.id).await;

    // Generic command, run by a POSIX shell.
    let mut cmd = tokio::process::Command::new("/bin/sh");
    cmd.arg("-c")
        .arg(&s.generic_command)
        .env_clear()
        .env("HOME", &home)
        .env("PATH", "/usr/bin:/bin");
    shares_the_mailbox(cmd, &env.id).await;

    // Claude Code: the shell splits the command into the argv `claude` receives.
    let rest = s
        .claude_code_command
        .strip_prefix("claude ")
        .expect("claude prefix");
    let out = std::process::Command::new("/bin/sh")
        .arg("-c")
        .arg(format!("printf '%s\\n' {rest}"))
        .output()
        .expect("sh");
    let argv: Vec<String> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::to_string)
        .collect();
    let token_env = format!("MBOX_VIEWER_MCP_TOKEN={TOKEN}");
    let exe_str = exe.to_string_lossy().into_owned();
    let expected = [
        "mcp",
        "add",
        "--scope",
        "user",
        "mbox-viewer",
        "-e",
        &token_env,
        "--",
        &exe_str,
        "--mcp",
    ];
    assert_eq!(argv, expected);
}
