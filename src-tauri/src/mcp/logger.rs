//! File-only logger of the MCP mode: `<logs dir>/mcp-server.log`, level info, separate from the
//! app log and its rotation. stdout carries JSON-RPC only, so `tauri_plugin_log` (whose default
//! targets include stdout) is never initialised in this mode. Log lines never contain message
//! bodies, snippets, argv or the token.

use std::io::Write;
use std::path::Path;
use std::sync::Mutex;

use log::{LevelFilter, Log, Metadata, Record};

/// Size beyond which the server log is rotated at startup (one generation kept).
const ROTATE_BYTES: u64 = 5 * 1024 * 1024;

struct FileLogger {
    file: Mutex<std::fs::File>,
}

impl Log for FileLogger {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        let max = if metadata.target().starts_with("tantivy") {
            log::Level::Warn
        } else {
            log::Level::Info
        };
        metadata.level() <= max
    }

    fn log(&self, record: &Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let line = format!(
            "{} {} {}: {}\n",
            chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
            record.level(),
            record.target(),
            record.args()
        );
        if let Ok(mut file) = self.file.lock() {
            let _ = file.write_all(line.as_bytes());
        }
    }

    fn flush(&self) {
        if let Ok(mut file) = self.file.lock() {
            let _ = file.flush();
        }
    }
}

/// Installs the logger (once per process). A failure leaves logging off (never on stdout).
pub fn init(logs_dir: &Path) {
    let path = logs_dir.join(super::paths::SERVER_LOG_FILE);
    let opened = std::fs::create_dir_all(logs_dir).and_then(|()| {
        if std::fs::metadata(&path).is_ok_and(|m| m.len() > ROTATE_BYTES) {
            std::fs::rename(&path, logs_dir.join("mcp-server.1.log"))?;
        }
        let mut options = std::fs::OpenOptions::new();
        options.create(true).append(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        options.open(&path)
    });
    let Ok(file) = opened else {
        return;
    };
    let logger: &'static FileLogger = Box::leak(Box::new(FileLogger {
        file: Mutex::new(file),
    }));
    if log::set_logger(logger).is_ok() {
        log::set_max_level(LevelFilter::Info);
    }
}
