//! Single application error, serialised to the frontend as `{ kind, message, code, params }`.
//!
//! `code` / `params` identify the user-facing errors of `docs/messages.md` (translated by the
//! UI); they are `null` / `{}` for the other errors. `message` is the English text.

use serde::Serialize;

use crate::messages::{ErrorCode, Params};

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("I/O: {0}")]
    Io(#[from] std::io::Error),
    #[error("mailbox not found: {0}")]
    MailboxNotFound(String),
    #[error("message not found: {0}")]
    MessageNotFound(u64),
    #[error("attachment not found: {0}")]
    AttachmentNotFound(usize),
    #[error("invalid query: {0}")]
    InvalidQuery(String),
    #[error("index: {0}")]
    Index(String),
    #[error("parse: {0}")]
    Parse(String),
    #[error("indexing cancelled")]
    Cancelled,
    #[error("{0}")]
    Other(String),
    /// User-facing error with a stable code (`docs/messages.md`); its English text is rendered
    /// from the template of the code.
    #[error("{}", .code.render(.params))]
    Coded { code: ErrorCode, params: Params },
}

impl AppError {
    /// Coded error (see [`ErrorCode`]) with its named params.
    pub fn coded<const N: usize>(code: ErrorCode, params: [(&str, String); N]) -> Self {
        AppError::Coded {
            code,
            params: crate::messages::params(params),
        }
    }

    pub fn kind(&self) -> &'static str {
        match self {
            AppError::Io(_) => "io",
            AppError::MailboxNotFound(_) => "mailbox_not_found",
            AppError::MessageNotFound(_) => "message_not_found",
            AppError::AttachmentNotFound(_) => "attachment_not_found",
            AppError::InvalidQuery(_) => "invalid_query",
            AppError::Index(_) => "index",
            AppError::Parse(_) => "parse",
            AppError::Cancelled => "cancelled",
            AppError::Other(_) => "other",
            AppError::Coded { code, .. } => code.kind(),
        }
    }

    /// Stable code of a user-facing error, `None` otherwise.
    pub fn code(&self) -> Option<ErrorCode> {
        match self {
            AppError::Coded { code, .. } => Some(*code),
            _ => None,
        }
    }
}

#[derive(Serialize)]
struct ErrorDto<'a> {
    kind: &'a str,
    message: String,
    code: Option<&'a str>,
    params: &'a Params,
}

static NO_PARAMS: Params = Params::new();

/// Code of the I/O errors that the user can do something about; the UI translates them, while the
/// message keeps the path and the text of the system for the log.
fn io_code(e: &std::io::Error) -> Option<ErrorCode> {
    match e.kind() {
        std::io::ErrorKind::NotFound => Some(ErrorCode::FileNotFound),
        std::io::ErrorKind::PermissionDenied => Some(ErrorCode::FileAccessDenied),
        _ => None,
    }
}

impl Serialize for AppError {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        let (code, params) = match self {
            AppError::Coded { code, params } => (Some(code.as_str()), params),
            AppError::Io(e) => (io_code(e).map(ErrorCode::as_str), &NO_PARAMS),
            _ => (None, &NO_PARAMS),
        };
        ErrorDto {
            kind: self.kind(),
            message: self.to_string(),
            code,
            params,
        }
        .serialize(serializer)
    }
}

impl From<tantivy::TantivyError> for AppError {
    fn from(e: tantivy::TantivyError) -> Self {
        match &e {
            // A full disk stays recognisable (`StorageFull`, v0.8).
            tantivy::TantivyError::IoError(io) if io.kind() == std::io::ErrorKind::StorageFull => {
                AppError::Io(std::io::Error::new(
                    std::io::ErrorKind::StorageFull,
                    e.to_string(),
                ))
            }
            _ => AppError::Index(e.to_string()),
        }
    }
}

impl From<serde_json::Error> for AppError {
    fn from(e: serde_json::Error) -> Self {
        AppError::Other(e.to_string())
    }
}

pub type Result<T> = std::result::Result<T, AppError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_disk_in_the_index_stays_a_storage_full_error() {
        let full = tantivy::TantivyError::IoError(std::sync::Arc::new(std::io::Error::from(
            std::io::ErrorKind::StorageFull,
        )));
        assert!(matches!(
            AppError::from(full),
            AppError::Io(e) if e.kind() == std::io::ErrorKind::StorageFull
        ));
        let other = tantivy::TantivyError::IoError(std::sync::Arc::new(std::io::Error::other("x")));
        assert!(matches!(AppError::from(other), AppError::Index(_)));
    }
    use serde_json::json;

    #[test]
    fn uncoded_error_serialises_with_null_code_and_empty_params() {
        let e = AppError::MailboxNotFound("abc".into());
        assert_eq!(
            serde_json::to_value(&e).expect("json"),
            json!({
                "kind": "mailbox_not_found",
                "message": "mailbox not found: abc",
                "code": null,
                "params": {}
            })
        );
        let e = AppError::Other("free text".into());
        assert_eq!(
            serde_json::to_value(&e).expect("json"),
            json!({ "kind": "other", "message": "free text", "code": null, "params": {} })
        );
    }

    #[test]
    fn a_missing_or_forbidden_file_has_a_code_and_keeps_its_message() {
        use std::io::{Error, ErrorKind};
        let json = |kind| {
            serde_json::to_value(AppError::Io(Error::new(kind, "/a.mbox: text"))).expect("json")
        };
        let missing = json(ErrorKind::NotFound);
        assert_eq!(missing["code"], "file_not_found");
        assert_eq!(missing["message"], "I/O: /a.mbox: text");
        assert_eq!(missing["kind"], "io");
        assert_eq!(
            json(ErrorKind::PermissionDenied)["code"],
            "file_access_denied"
        );
        assert_eq!(json(ErrorKind::BrokenPipe)["code"], json!(null));
    }

    #[test]
    fn coded_error_serialises_code_params_and_english_text() {
        let e = AppError::coded(ErrorCode::TagExists, [("name", "Work".to_string())]);
        assert_eq!(
            serde_json::to_value(&e).expect("json"),
            json!({
                "kind": "other",
                "message": "A tag named \"Work\" already exists",
                "code": "tag_exists",
                "params": { "name": "Work" }
            })
        );
        assert_eq!(e.code(), Some(ErrorCode::TagExists));
    }

    #[test]
    fn mailbox_not_ready_keeps_the_index_kind() {
        let e = AppError::coded(
            ErrorCode::MailboxNotReady,
            [
                ("name", "inbox".to_string()),
                ("status", "indexing".to_string()),
            ],
        );
        assert_eq!(e.kind(), "index");
        assert_eq!(e.to_string(), "mailbox \"inbox\" is not ready (indexing)");
        assert_eq!(
            serde_json::to_value(&e).expect("json"),
            json!({
                "kind": "index",
                "message": "mailbox \"inbox\" is not ready (indexing)",
                "code": "mailbox_not_ready",
                "params": { "name": "inbox", "status": "indexing" }
            })
        );
    }

    #[test]
    fn folder_cap_params_are_plain_digits() {
        let e = AppError::coded(
            ErrorCode::FolderCap,
            [
                ("count", "612345".to_string()),
                ("max", "500000".to_string()),
            ],
        );
        assert_eq!(
            serde_json::to_value(&e).expect("json"),
            json!({
                "kind": "other",
                "message": "Too many results (612 345) for a folder (max 500 000)",
                "code": "folder_cap",
                "params": { "count": "612345", "max": "500000" }
            })
        );
    }
}
