//! Client of the local Ollama server: status, installed models, download of a model, and the
//! streamed answers of `/api/chat`. The transport is a trait so that the tests script the answers.
//!
//! Privacy rule of the chat: the mail stays on this computer. The transport only reaches
//! `127.0.0.1` ([`crate::net::LoopbackClient`]), and a model that Ollama itself would run on a
//! remote host (`remote_host` in `/api/tags`, `:cloud` tags) is never listed as usable nor called.

use std::io::{BufRead, BufReader, Read};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use serde::Serialize;
use serde_json::{Value, json};

use crate::net::{FetchError, LoopbackClient};

/// Default port of Ollama.
pub const DEFAULT_PORT: u16 = 11434;
/// Changes the port only (never the host): Ollama started on another port, tests.
pub const PORT_ENV: &str = "MBOX_CHAT_OLLAMA_PORT";

const CONNECT_TIMEOUT: Duration = Duration::from_secs(2);
/// Loading a model from a slow disk and reading a long prompt both happen before the first byte.
const FIRST_BYTE_TIMEOUT: Duration = Duration::from_secs(600);
/// Largest status or error answer read.
const SMALL_BODY: u64 = 4 * 1024 * 1024;
/// How often a waiting call looks at the cancel flag.
const POLL: Duration = Duration::from_millis(100);

/// Failure of a call to Ollama.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OllamaError {
    /// Nothing answers on the port: Ollama is not running or not installed.
    Unreachable(String),
    /// Ollama answered an error (HTTP status, its message).
    Refused(u16, String),
    /// The answer stopped or made no sense.
    Broken(String),
    Cancelled,
}

/// Body of an answer, read as it comes.
pub type Body = Box<dyn Read + Send>;

/// Transport: a GET (`body` = `None`) or a JSON POST; returns the status and the body.
pub trait Transport: Send + Sync {
    fn send(&self, path: &str, body: Option<&[u8]>)
    -> std::result::Result<(u16, Body), FetchError>;
}

impl Transport for LoopbackClient {
    fn send(
        &self,
        path: &str,
        body: Option<&[u8]>,
    ) -> std::result::Result<(u16, Body), FetchError> {
        LoopbackClient::send(self, path, body)
    }
}

/// The transport of the app.
pub fn local_transport() -> Arc<dyn Transport> {
    let port = std::env::var(PORT_ENV)
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(DEFAULT_PORT);
    Arc::new(LoopbackClient::new(
        port,
        CONNECT_TIMEOUT,
        FIRST_BYTE_TIMEOUT,
    ))
}

/// A model installed in Ollama that runs on this computer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InstalledModel {
    pub name: String,
    pub size: u64,
}

/// `true` for a model name that can be downloaded and used: plain characters, and not one of the
/// `cloud` tags, which Ollama runs on its own servers.
pub fn usable_name(name: &str) -> bool {
    let plain = !name.is_empty()
        && name.len() <= 128
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b':' | b'/'));
    let tag = name.rsplit_once(':').map_or("", |(_, tag)| tag);
    let tag = tag.to_ascii_lowercase();
    plain && tag != "cloud" && !tag.ends_with("-cloud")
}

fn small_body(body: Body) -> Vec<u8> {
    let mut bytes = Vec::new();
    if let Err(e) = body.take(SMALL_BODY).read_to_end(&mut bytes) {
        log::warn!("chat: answer cut: {e}");
    }
    bytes
}

/// `{"error": "..."}` of Ollama, or the start of the text.
fn error_text(bytes: &[u8]) -> String {
    serde_json::from_slice::<Value>(bytes)
        .ok()
        .and_then(|v| v.get("error").and_then(Value::as_str).map(str::to_string))
        .unwrap_or_else(|| String::from_utf8_lossy(bytes).chars().take(200).collect())
}

fn call(
    transport: &dyn Transport,
    path: &str,
    body: Option<&Value>,
) -> std::result::Result<Body, OllamaError> {
    let bytes = body.map(|b| b.to_string().into_bytes());
    let (status, body) = transport
        .send(path, bytes.as_deref())
        .map_err(|e| OllamaError::Unreachable(e.to_string()))?;
    if (200..300).contains(&status) {
        return Ok(body);
    }
    Err(OllamaError::Refused(status, error_text(&small_body(body))))
}

fn get_json(transport: &dyn Transport, path: &str) -> std::result::Result<Value, OllamaError> {
    let body = call(transport, path, None)?;
    serde_json::from_slice(&small_body(body)).map_err(|e| OllamaError::Broken(e.to_string()))
}

/// Version of the running server.
pub fn version(transport: &dyn Transport) -> std::result::Result<String, OllamaError> {
    let v = get_json(transport, "/api/version")?;
    Ok(v.get("version")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string())
}

/// Installed models that run on this computer, in the order given by Ollama.
pub fn models(transport: &dyn Transport) -> std::result::Result<Vec<InstalledModel>, OllamaError> {
    let v = get_json(transport, "/api/tags")?;
    let list = v.get("models").and_then(Value::as_array);
    Ok(list
        .into_iter()
        .flatten()
        .filter(|m| {
            ["remote_host", "remote_model"]
                .iter()
                .all(|k| m.get(k).and_then(Value::as_str).unwrap_or("").is_empty())
        })
        .filter_map(|m| {
            let name = m.get("name").and_then(Value::as_str)?;
            usable_name(name).then(|| InstalledModel {
                name: name.to_string(),
                size: m.get("size").and_then(Value::as_u64).unwrap_or(0),
            })
        })
        // embedding models cannot chat
        .filter(|m| !m.name.contains("embed") && !m.name.starts_with("bge-"))
        .collect())
}

/// POSTs `body` and gives each JSON line of the answer to `on_line`, which returns `false` to stop.
/// The request runs in its own thread, so that a cancellation is answered at once even while the
/// model has not said anything yet; the abandoned connection closes at the next line, which makes
/// Ollama stop.
pub fn stream(
    transport: &Arc<dyn Transport>,
    path: &'static str,
    body: Value,
    cancel: &AtomicBool,
    mut on_line: impl FnMut(Value) -> std::result::Result<bool, OllamaError>,
) -> std::result::Result<(), OllamaError> {
    type Line = std::result::Result<String, OllamaError>;
    let (tx, rx) = mpsc::sync_channel::<Line>(256);
    let transport = Arc::clone(transport);
    std::thread::Builder::new()
        .name("chat-stream".into())
        .spawn(move || {
            let body = match call(transport.as_ref(), path, Some(&body)) {
                Ok(body) => body,
                Err(e) => {
                    let _ = tx.send(Err(e));
                    return;
                }
            };
            for line in BufReader::new(body).lines() {
                let line = line.map_err(|e| OllamaError::Broken(e.to_string()));
                let failed = line.is_err();
                if tx.send(line).is_err() || failed {
                    return;
                }
            }
        })
        .map_err(|e| OllamaError::Broken(e.to_string()))?;
    loop {
        if cancel.load(Ordering::SeqCst) {
            return Err(OllamaError::Cancelled);
        }
        let line = match rx.recv_timeout(POLL) {
            Ok(line) => line?,
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(mpsc::RecvTimeoutError::Disconnected) => return Ok(()),
        };
        if line.trim().is_empty() {
            continue;
        }
        let value: Value =
            serde_json::from_str(&line).map_err(|e| OllamaError::Broken(e.to_string()))?;
        if let Some(e) = value.get("error").and_then(Value::as_str) {
            return Err(OllamaError::Refused(500, e.to_string()));
        }
        if !on_line(value)? {
            return Ok(());
        }
    }
}

/// Downloads `model` (`/api/pull`); `on_progress(done, total)` in bytes, over all its files.
pub fn pull(
    transport: &Arc<dyn Transport>,
    model: &str,
    cancel: &AtomicBool,
    mut on_progress: impl FnMut(u64, u64),
) -> std::result::Result<(), OllamaError> {
    let mut files: std::collections::BTreeMap<String, (u64, u64)> = Default::default();
    let mut success = false;
    stream(
        transport,
        "/api/pull",
        json!({ "model": model, "stream": true }),
        cancel,
        |line| {
            if line.get("status").and_then(Value::as_str) == Some("success") {
                success = true;
            }
            if let (Some(digest), Some(total)) = (
                line.get("digest").and_then(Value::as_str),
                line.get("total").and_then(Value::as_u64),
            ) {
                let done = line.get("completed").and_then(Value::as_u64).unwrap_or(0);
                files.insert(digest.to_string(), (done.min(total), total));
                let (done, total) = files
                    .values()
                    .fold((0, 0), |(d, t), (fd, ft)| (d + fd, t + ft));
                on_progress(done, total);
            }
            Ok(true)
        },
    )?;
    if success {
        Ok(())
    } else {
        Err(OllamaError::Broken("the download stopped early".into()))
    }
}

/// Scripted transport of the tests.
#[cfg(test)]
pub(crate) mod fake {
    use super::*;
    use std::collections::VecDeque;
    use std::sync::Mutex;

    /// Answers `/api/chat` with the scripted answers, one per call, and `/api/tags` with `tags`.
    pub(crate) struct Fake {
        pub(crate) chat: Mutex<VecDeque<(u16, String)>>,
        pub(crate) tags: String,
        /// Bodies of the `/api/chat` calls.
        pub(crate) sent: Mutex<Vec<Value>>,
        pub(crate) down: bool,
    }

    impl Fake {
        pub(crate) fn new(answers: Vec<(u16, String)>) -> Arc<Self> {
            Arc::new(Fake {
                chat: Mutex::new(answers.into()),
                tags: json!({ "models": [
                    { "name": "qwen3.5:9b", "size": 6_600_000_000u64 },
                    { "name": "gemma4:cloud", "size": 300 },
                    { "name": "sneaky:latest", "size": 300, "remote_host": "https://ollama.com" },
                    { "name": "bge-m3:latest", "size": 1_200_000_000u64 },
                ]})
                .to_string(),
                sent: Mutex::default(),
                down: false,
            })
        }
    }

    impl Transport for Fake {
        fn send(
            &self,
            path: &str,
            body: Option<&[u8]>,
        ) -> std::result::Result<(u16, Body), FetchError> {
            if self.down {
                return Err(FetchError::Network("connection refused".into()));
            }
            let (status, text) = match path {
                "/api/version" => (200, json!({ "version": "0.30.0" }).to_string()),
                "/api/tags" => (200, self.tags.clone()),
                "/api/chat" => {
                    let body = serde_json::from_slice(body.expect("body")).expect("json");
                    self.sent.lock().expect("lock").push(body);
                    self.chat
                        .lock()
                        .expect("lock")
                        .pop_front()
                        .expect("a scripted answer")
                }
                "/api/pull" => (
                    200,
                    [
                        json!({ "status": "pulling manifest" }),
                        json!({ "status": "pulling a", "digest": "a", "total": 100, "completed": 40 }),
                        json!({ "status": "pulling b", "digest": "b", "total": 10 }),
                        json!({ "status": "pulling a", "digest": "a", "total": 100, "completed": 100 }),
                        json!({ "status": "success" }),
                    ]
                    .map(|v| v.to_string())
                    .join("\n"),
                ),
                other => panic!("unexpected path {other}"),
            };
            Ok((status, Box::new(std::io::Cursor::new(text.into_bytes()))))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fake::Fake;
    use super::*;

    #[test]
    fn models_run_elsewhere_or_unable_to_chat_are_never_listed() {
        let fake = Fake::new(Vec::new());
        let names: Vec<String> = models(fake.as_ref())
            .expect("models")
            .into_iter()
            .map(|m| m.name)
            .collect();
        assert_eq!(names, ["qwen3.5:9b"]);
    }

    #[test]
    fn cloud_tags_and_odd_names_are_refused() {
        for name in ["qwen3.5:9b", "ministral-3:8b", "library/qwen3.5:4b-mlx"] {
            assert!(usable_name(name), "{name}");
        }
        for name in [
            "",
            "gemma4:cloud",
            "gemma4:31b-cloud",
            "gemma4:Cloud",
            "a b",
            "x\"y",
        ] {
            assert!(!usable_name(name), "{name}");
        }
    }

    #[test]
    fn the_download_progress_adds_up_the_files() {
        let fake: Arc<dyn Transport> = Fake::new(Vec::new());
        let mut seen = Vec::new();
        pull(&fake, "qwen3.5:4b", &AtomicBool::new(false), |d, t| {
            seen.push((d, t))
        })
        .expect("pull");
        assert_eq!(seen, [(40, 100), (40, 110), (100, 110)]);
    }

    #[test]
    fn a_silent_server_does_not_block_a_cancellation() {
        struct Silent;
        impl Transport for Silent {
            fn send(
                &self,
                _: &str,
                _: Option<&[u8]>,
            ) -> std::result::Result<(u16, Body), FetchError> {
                std::thread::sleep(Duration::from_secs(30));
                Err(FetchError::Network("too late".into()))
            }
        }
        let transport: Arc<dyn Transport> = Arc::new(Silent);
        let start = std::time::Instant::now();
        let r = stream(
            &transport,
            "/api/chat",
            json!({}),
            &AtomicBool::new(true),
            |_| Ok(true),
        );
        assert_eq!(r, Err(OllamaError::Cancelled));
        assert!(start.elapsed() < Duration::from_secs(5));
    }
}
