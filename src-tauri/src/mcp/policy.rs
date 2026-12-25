//! Access policy of the MCP server, evaluated on every request from a fresh read of
//! `settings.json` (a few hundred bytes: no cache, no watcher, no polling). A read or parse error
//! gives the disabled defaults of [`crate::settings::load`] (fail closed).
//!
//! Error texts follow `<code>: <one English sentence>. <next step>` so that the agent can
//! recover; they never echo a token.

use std::path::PathBuf;

use subtle::ConstantTimeEq;

use super::catalog::Registry;
use super::sanitize::Hygiene;
use crate::settings::{Settings, is_valid_mcp_token};
use crate::state::{MailboxMeta, is_valid_mailbox_id};

/// Stable error codes of the MCP tools (prefix of every error text).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Code {
    McpDisabled,
    InvalidToken,
    MailboxNotAllowed,
    MailboxNotReady,
    WritesNotAllowed,
    ExportDirNotSet,
    NotFound,
    InvalidArgument,
    Internal,
    /// Meaning search (`mode` semantic or hybrid) without the local model.
    ModelNotInstalled,
    /// Meaning search with an installed local model whose files fail their checks.
    ModelUnreadable,
}

impl Code {
    pub const ALL: [Code; 11] = [
        Code::McpDisabled,
        Code::InvalidToken,
        Code::MailboxNotAllowed,
        Code::MailboxNotReady,
        Code::WritesNotAllowed,
        Code::ExportDirNotSet,
        Code::NotFound,
        Code::InvalidArgument,
        Code::Internal,
        Code::ModelNotInstalled,
        Code::ModelUnreadable,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Code::McpDisabled => "mcp_disabled",
            Code::InvalidToken => "invalid_token",
            Code::MailboxNotAllowed => "mailbox_not_allowed",
            Code::MailboxNotReady => "mailbox_not_ready",
            Code::WritesNotAllowed => "writes_not_allowed",
            Code::ExportDirNotSet => "export_dir_not_set",
            Code::NotFound => "not_found",
            Code::InvalidArgument => "invalid_argument",
            Code::Internal => "internal",
            Code::ModelNotInstalled => "model_not_installed",
            Code::ModelUnreadable => "model_unreadable",
        }
    }
}

/// Error of a tool call or resource read: returned as an `isError` tool result (or a JSON-RPC
/// error for resources) whose text is [`ToolError::text`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolError {
    pub code: Code,
    pub message: String,
}

impl ToolError {
    pub fn new(code: Code, message: impl Into<String>) -> Self {
        ToolError {
            code,
            message: message.into(),
        }
    }

    /// `<code>: <message>`.
    pub fn text(&self) -> String {
        format!("{}: {}", self.code.as_str(), self.message)
    }

    pub fn disabled() -> Self {
        Self::new(
            Code::McpDisabled,
            "The Mbox Viewer MCP server is turned off. Ask the user to turn it on in Mbox Viewer > \
             Settings > MCP server; no restart of this client is needed.",
        )
    }

    pub fn invalid_token() -> Self {
        Self::new(
            Code::InvalidToken,
            "The token in this client configuration is not the current one. Ask the user to copy \
             the configuration again from Mbox Viewer > Settings > MCP server and restart this \
             client.",
        )
    }

    /// Same text for an unknown, malformed or not shared id (no existence oracle).
    pub fn mailbox_not_allowed(id: &str) -> Self {
        let shown = Hygiene::default().line(id, 40);
        Self::new(
            Code::MailboxNotAllowed,
            format!(
                "Unknown or not shared mailbox id \"{shown}\". Call list_mailboxes for the ids you \
                 may use."
            ),
        )
    }

    pub fn mailbox_not_ready(name: &str, status: &str) -> Self {
        let name = Hygiene::default().line(name, 200);
        Self::new(
            Code::MailboxNotReady,
            format!(
                "Mailbox \"{name}\" is {status} (indexing, modified on disk, or missing). Ask the \
                 user to open Mbox Viewer so it can reindex, then retry."
            ),
        )
    }

    pub fn writes_not_allowed() -> Self {
        Self::new(
            Code::WritesNotAllowed,
            "Changes to tags and folders are not allowed. Ask the user to turn on 'Allow changes' \
             in Mbox Viewer > Settings > MCP server if they want this.",
        )
    }

    pub fn export_dir_not_set() -> Self {
        Self::new(
            Code::ExportDirNotSet,
            "No usable export folder is set, so attachments cannot be saved. Ask the user to \
             choose an export folder in Mbox Viewer > Settings > MCP server.",
        )
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(Code::NotFound, message)
    }

    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new(Code::InvalidArgument, message)
    }

    /// `mode` semantic or hybrid without the local model.
    pub fn model_not_installed() -> Self {
        Self::new(
            Code::ModelNotInstalled,
            "The AI search model is not installed. Ask the user to install it in Mbox \
             Viewer Settings, or search with mode keyword.",
        )
    }

    /// `mode` semantic or hybrid with an installed model whose files fail their checks.
    pub fn model_unreadable() -> Self {
        Self::new(
            Code::ModelUnreadable,
            "The AI search model cannot be read. Ask the user to download it again in Mbox \
             Viewer Settings, or search with mode keyword.",
        )
    }

    pub fn internal() -> Self {
        Self::new(
            Code::Internal,
            "The server could not complete the call. Retry once; if it fails again, tell the user \
             to check the Mbox Viewer MCP logs.",
        )
    }
}

/// Enabled and presented token equal (constant time) to the stored one. A stored token that is
/// not 64 lowercase hex characters means disabled.
pub fn check_access(settings: &Settings, presented: &str) -> Result<(), ToolError> {
    if !settings.mcp.enabled {
        return Err(ToolError::disabled());
    }
    let Some(stored) = settings
        .mcp
        .token
        .as_deref()
        .filter(|t| is_valid_mcp_token(t))
    else {
        return Err(ToolError::disabled());
    };
    if !is_valid_mcp_token(presented) || !bool::from(stored.as_bytes().ct_eq(presented.as_bytes()))
    {
        return Err(ToolError::invalid_token());
    }
    Ok(())
}

/// Registry entry of `id` if it is well formed, shared (`allowed_mailboxes`) and registered;
/// otherwise the same `mailbox_not_allowed` error for every case.
pub fn check_mailbox<'r>(
    settings: &Settings,
    registry: &'r Registry,
    id: &str,
) -> Result<&'r MailboxMeta, ToolError> {
    if !is_valid_mailbox_id(id) || !settings.mcp.allowed_mailboxes.iter().any(|a| a == id) {
        return Err(ToolError::mailbox_not_allowed(id));
    }
    registry
        .get(id)
        .ok_or_else(|| ToolError::mailbox_not_allowed(id))
}

/// `allow_writes`.
pub fn check_writes(settings: &Settings) -> Result<(), ToolError> {
    if settings.mcp.allow_writes {
        Ok(())
    } else {
        Err(ToolError::writes_not_allowed())
    }
}

/// Export directory as configured (not yet canonicalised).
pub fn export_dir(settings: &Settings) -> Result<PathBuf, ToolError> {
    settings
        .mcp
        .export_dir
        .as_deref()
        .filter(|d| !d.trim().is_empty())
        .map(PathBuf::from)
        .ok_or_else(ToolError::export_dir_not_set)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn token() -> String {
        "ab".repeat(32)
    }

    fn settings(enabled: bool, token: Option<String>) -> Settings {
        let mut s = Settings::default();
        s.mcp.enabled = enabled;
        s.mcp.token = token;
        s
    }

    #[test]
    fn access_needs_enabled_and_the_exact_token() {
        assert_eq!(
            check_access(&settings(true, Some(token())), &token()),
            Ok(())
        );
        assert_eq!(
            check_access(&settings(false, Some(token())), &token()).map_err(|e| e.code),
            Err(Code::McpDisabled)
        );
        assert_eq!(
            check_access(&settings(true, None), &token()).map_err(|e| e.code),
            Err(Code::McpDisabled)
        );
        // A weak stored token means disabled, even if presented exactly.
        assert_eq!(
            check_access(&settings(true, Some("1234".into())), "1234").map_err(|e| e.code),
            Err(Code::McpDisabled)
        );
        for wrong in [
            "cd".repeat(32),
            token().to_uppercase(),
            String::new(),
            format!("{}0", token()),
        ] {
            let err =
                check_access(&settings(true, Some(token())), &wrong).expect_err("wrong token");
            assert_eq!(err.code, Code::InvalidToken);
            assert!(
                !err.text().contains(&token())
                    && (wrong.is_empty() || !err.text().contains(&wrong))
            );
        }
    }

    #[test]
    fn error_texts_carry_their_code_and_a_next_step() {
        let e = ToolError::mailbox_not_allowed("../../etc\n");
        assert_eq!(
            e.text(),
            "mailbox_not_allowed: Unknown or not shared mailbox id \"../../etc\". Call list_mailboxes for the ids you may use."
        );
        assert!(ToolError::disabled().text().starts_with("mcp_disabled: "));
        assert!(
            ToolError::invalid_token()
                .text()
                .starts_with("invalid_token: ")
        );
        assert!(
            ToolError::writes_not_allowed()
                .text()
                .starts_with("writes_not_allowed: ")
        );
        assert!(
            ToolError::export_dir_not_set()
                .text()
                .starts_with("export_dir_not_set: ")
        );
        assert!(ToolError::internal().text().starts_with("internal: "));
        assert!(
            ToolError::model_unreadable()
                .text()
                .starts_with("model_unreadable: The AI search model cannot be read.")
        );
        assert_eq!(
            ToolError::mailbox_not_ready("inbox", "stale").text(),
            "mailbox_not_ready: Mailbox \"inbox\" is stale (indexing, modified on disk, or missing). Ask the user to open Mbox Viewer so it can reindex, then retry."
        );
        let codes: std::collections::HashSet<&str> = Code::ALL.iter().map(|c| c.as_str()).collect();
        assert_eq!(codes.len(), Code::ALL.len());
    }

    #[test]
    fn writes_and_export_dir_are_gated() {
        let mut s = settings(true, Some(token()));
        assert_eq!(
            check_writes(&s).map_err(|e| e.code),
            Err(Code::WritesNotAllowed)
        );
        assert_eq!(
            export_dir(&s).map_err(|e| e.code),
            Err(Code::ExportDirNotSet)
        );
        s.mcp.allow_writes = true;
        s.mcp.export_dir = Some("/tmp/x".into());
        assert_eq!(check_writes(&s), Ok(()));
        assert_eq!(export_dir(&s), Ok(PathBuf::from("/tmp/x")));
    }
}
