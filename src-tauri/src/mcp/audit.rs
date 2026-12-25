//! Audit log of the MCP server: `<logs dir>/mcp-audit.jsonl`, one JSON object per call
//! (`{ ts, tool, mailbox, args_summary, result, error }`), never message bodies, subjects,
//! snippets, the token or argv.
//!
//! Several server processes (one per client) append to the same file: each line is written with
//! a single `write_all` on a file opened in append mode, under the advisory lock
//! `mcp-audit.lock`, which also serialises the rotation (at 10 MiB to `mcp-audit.1.jsonl`, one
//! generation kept). The log fails closed: a call whose line cannot be appended is refused.
//! A line is at most [`MAX_LINE_BYTES`]: beyond, its `args_summary` and `result` are replaced
//! by `{"truncated": true}`, so that no call can push the history out of the two files.

use std::io::Write;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::Value;

/// Size beyond which the audit file is rotated.
pub const ROTATE_BYTES: u64 = 10 * 1024 * 1024;
/// Maximum size of one audit line (see the module documentation).
pub const MAX_LINE_BYTES: usize = 4096;
const LOCK_FILE: &str = "mcp-audit.lock";
const ROTATED_FILE: &str = "mcp-audit.1.jsonl";

/// One audit line.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct AuditEntry {
    /// RFC 3339 UTC timestamp.
    pub ts: String,
    /// Tool name, or `resources/list`, `resources/read`, `resources/templates/list`.
    pub tool: String,
    pub mailbox: Option<String>,
    /// Bounded summary of the arguments (see `tools::args_summary`).
    pub args_summary: Value,
    /// Result summary (counts, written file name and size), `null` on error.
    pub result: Value,
    /// Stable error code (`mcp_disabled`, `mailbox_not_allowed`…), `null` on success.
    pub error: Option<String>,
}

impl AuditEntry {
    pub fn new(tool: &str, mailbox: Option<&str>, args_summary: Value) -> Self {
        AuditEntry {
            ts: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
            tool: tool.to_string(),
            mailbox: mailbox.map(str::to_string),
            args_summary,
            result: Value::Null,
            error: None,
        }
    }
}

/// Writer of the audit log of one directory.
#[derive(Debug, Clone)]
pub struct AuditLog {
    dir: PathBuf,
}

impl AuditLog {
    pub fn new(dir: &Path) -> Self {
        AuditLog {
            dir: dir.to_path_buf(),
        }
    }

    pub fn path(&self) -> PathBuf {
        self.dir.join(super::paths::AUDIT_FILE)
    }

    /// Checks what an append needs (directory, lock file opened for writing and locked, audit
    /// file opened in append mode) without writing a line: called before running a call, so
    /// that a call that could not be logged is refused before it acts. Mutating calls also
    /// append an intent line before acting (`tools::call_tool`), which covers a full disk.
    pub fn ensure_writable(&self) -> std::io::Result<()> {
        let _lock = self.lock()?;
        open_append(&self.path()).map(drop)
    }

    /// Opens and takes the advisory lock (released when the file is dropped).
    fn lock(&self) -> std::io::Result<std::fs::File> {
        std::fs::create_dir_all(&self.dir)?;
        let lock = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.dir.join(LOCK_FILE))?;
        lock.lock()?;
        Ok(lock)
    }

    /// Appends `entry` (one line, one `write_all`), rotating the file first if it is too big.
    pub fn append(&self, entry: &AuditEntry) -> std::io::Result<()> {
        let mut line = serde_json::to_vec(entry).map_err(std::io::Error::other)?;
        if line.len() > MAX_LINE_BYTES {
            let mut bounded = entry.clone();
            bounded.args_summary = serde_json::json!({ "truncated": true });
            if !bounded.result.is_null() {
                bounded.result = serde_json::json!({ "truncated": true });
            }
            bounded.tool = bounded.tool.chars().take(64).collect();
            bounded.mailbox = bounded.mailbox.map(|m| m.chars().take(64).collect());
            bounded.error = bounded.error.map(|e| e.chars().take(64).collect());
            line = serde_json::to_vec(&bounded).map_err(std::io::Error::other)?;
        }
        line.push(b'\n');
        let _lock = self.lock()?;
        let path = self.path();
        if std::fs::metadata(&path).is_ok_and(|m| m.len() >= ROTATE_BYTES) {
            std::fs::rename(&path, self.dir.join(ROTATED_FILE))?;
        }
        let mut file = open_append(&path)?;
        file.write_all(&line)?;
        file.flush()
    }
}

/// Opens `path` in append mode (created if needed, mode 0600 on Unix).
fn open_append(path: &Path) -> std::io::Result<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

/// Creates the audit file if it is missing (the app reveals it in Finder / Explorer).
pub fn touch(path: &Path) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    open_append(path).map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(path: &Path) -> Vec<Value> {
        std::fs::read_to_string(path)
            .expect("read")
            .lines()
            .map(|l| serde_json::from_str(l).expect("json line"))
            .collect()
    }

    #[test]
    fn appends_one_json_line_per_call() {
        let dir = tempfile::tempdir().expect("tmp");
        let log = AuditLog::new(&dir.path().join("logs"));
        log.ensure_writable().expect("writable");
        let mut ok = AuditEntry::new(
            "search_messages",
            Some("0123456789abcdef"),
            serde_json::json!({"query": "from:a"}),
        );
        ok.result = serde_json::json!({"total": 3});
        log.append(&ok).expect("append");
        let mut denied = AuditEntry::new("get_message", None, Value::Null);
        denied.error = Some("mcp_disabled".into());
        log.append(&denied).expect("append");
        let lines = lines(&log.path());
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0]["tool"], "search_messages");
        assert_eq!(lines[0]["mailbox"], "0123456789abcdef");
        assert_eq!(lines[0]["result"]["total"], 3);
        assert_eq!(lines[0]["error"], Value::Null);
        assert_eq!(lines[1]["error"], "mcp_disabled");
        assert!(lines[1]["ts"].as_str().is_some_and(|ts| ts.ends_with('Z')));
        for key in ["ts", "tool", "mailbox", "args_summary", "result", "error"] {
            assert!(lines[0].get(key).is_some(), "{key}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn audit_file_is_private() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().expect("tmp");
        let log = AuditLog::new(dir.path());
        log.append(&AuditEntry::new("list_mailboxes", None, Value::Null))
            .expect("append");
        let mode = std::fs::metadata(log.path())
            .expect("meta")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn oversized_lines_are_bounded() {
        let dir = tempfile::tempdir().expect("tmp");
        let log = AuditLog::new(&dir.path().join("logs"));
        let mut entry = AuditEntry::new(
            "prompts/get",
            None,
            serde_json::json!({ "id": "A".repeat(6 * 1024 * 1024) }),
        );
        entry.error = Some("invalid_argument".into());
        log.append(&entry).expect("append");
        let size = std::fs::metadata(log.path()).expect("file").len();
        assert!(size <= MAX_LINE_BYTES as u64 + 1, "{size}");
        let line = &lines(&log.path())[0];
        assert_eq!(
            line["args_summary"],
            serde_json::json!({ "truncated": true })
        );
        assert_eq!(line["error"], "invalid_argument");
        assert_eq!(line["tool"], "prompts/get");
    }

    #[test]
    fn rotates_at_the_size_limit_keeping_one_generation() {
        let dir = tempfile::tempdir().expect("tmp");
        let log = AuditLog::new(dir.path());
        let file = std::fs::File::create(log.path()).expect("create");
        file.set_len(ROTATE_BYTES).expect("grow");
        drop(file);
        log.append(&AuditEntry::new("list_labels", None, Value::Null))
            .expect("append");
        assert_eq!(
            std::fs::metadata(dir.path().join(ROTATED_FILE))
                .expect("rotated")
                .len(),
            ROTATE_BYTES
        );
        assert_eq!(lines(&log.path()).len(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn unwritable_lock_file_fails_the_preflight() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().expect("tmp");
        let log = AuditLog::new(dir.path());
        log.ensure_writable().expect("writable");
        let lock = dir.path().join(LOCK_FILE);
        assert!(lock.exists(), "the preflight takes the lock like an append");
        std::fs::set_permissions(&lock, std::fs::Permissions::from_mode(0o444)).expect("chmod");
        // Root ignores file modes: nothing to check then.
        if std::fs::OpenOptions::new().write(true).open(&lock).is_ok() {
            return;
        }
        assert!(
            log.ensure_writable().is_err(),
            "an append would fail: the call must be refused first"
        );
        assert!(
            log.append(&AuditEntry::new("list_labels", None, Value::Null))
                .is_err()
        );
    }

    #[test]
    fn unwritable_log_is_reported() {
        let dir = tempfile::tempdir().expect("tmp");
        // The logs "directory" is a file.
        let blocked = dir.path().join("logs");
        std::fs::write(&blocked, b"x").expect("write");
        let log = AuditLog::new(&blocked);
        assert!(log.ensure_writable().is_err());
        assert!(
            log.append(&AuditEntry::new("list_labels", None, Value::Null))
                .is_err()
        );
    }
}
