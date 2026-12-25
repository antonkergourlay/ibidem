//! Optional local model for meaning search.
//!
//! Contract: `docs/contracts.md`, section "Local model (v0.9)"; design:
//! `docs/superpowers/specs/2026-12-03-local-model-design.md`. The model is
//! potion-multilingual-128M (static embeddings, 256 dimensions), downloaded once on request
//! ([`install`], through `crate::net`), verified against pinned checksums
//! ([`manifest`]), loaded lazily ([`host`]) and used to embed messages into one vector file per
//! mailbox ([`store`], filled by [`job`]).
//!
//! Without the model nothing here runs: the app behaves exactly as v0.8.

pub mod embedder;
pub mod host;
pub mod install;
pub mod job;
pub mod manifest;
pub mod safetensors;
pub mod store;
pub mod tokenizer;

use serde::{Deserialize, Serialize};

use crate::error::AppError;
use crate::messages::ErrorCode;

pub use self::embedder::{Embedding, SemanticModel, recipe_text};
pub use self::host::ModelHost;
pub use self::manifest::{DOWNLOAD_BYTES, FALLBACK_DOWNLOAD_BYTES, MODEL_DIR_NAME, MODELS_DIR};

/// Identifier of the model and of the int8 layout, stored with the vectors.
pub const MODEL_ID: &str = "potion-multilingual-128M@73908c34/int8-row";
/// Version of the text recipe of a message ([`recipe_text`]); stored with the vectors.
pub const RECIPE_VERSION: u32 = 1;

/// Shape of a model: number of rows of the table and dimension of a vector. The real model is
/// [`ModelSpec::POTION`]; tests use a tiny fixture with other values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelSpec {
    pub rows: usize,
    pub dim: usize,
    /// Most characters of a text kept before tokenising (512 tokens times the median piece
    /// length 7, as model2vec).
    pub max_chars: usize,
    /// Most tokens pooled into one vector.
    pub max_tokens: usize,
}

impl ModelSpec {
    /// potion-multilingual-128M: 500,353 pieces of 256 dimensions.
    pub const POTION: ModelSpec = ModelSpec {
        rows: 500_353,
        dim: 256,
        max_chars: 3_584,
        max_tokens: 512,
    };
}

/// `model_unreadable`: installed files missing, of the wrong size or checksum, or unparsable.
pub fn unreadable() -> AppError {
    AppError::coded(ErrorCode::ModelUnreadable, [])
}

/// `model_not_installed`: meaning search requested without the model.
pub fn not_installed() -> AppError {
    AppError::coded(ErrorCode::ModelNotInstalled, [])
}

/// Mode of a search (`search` command, MCP `search_messages`, command line `--mode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SearchMode {
    /// v0.8 behaviour (BM25 over the index).
    #[default]
    Keyword,
    /// Ranking by meaning only (cosine with the embedded text of meaning).
    Semantic,
    /// Reciprocal rank fusion of the keyword and the meaning lists.
    Hybrid,
}

impl SearchMode {
    /// Parses `keyword`, `semantic` or `hybrid`.
    pub fn parse(value: &str) -> Option<SearchMode> {
        match value {
            "keyword" => Some(SearchMode::Keyword),
            "semantic" => Some(SearchMode::Semantic),
            "hybrid" => Some(SearchMode::Hybrid),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            SearchMode::Keyword => "keyword",
            SearchMode::Semantic => "semantic",
            SearchMode::Hybrid => "hybrid",
        }
    }
}

/// State of the model (`ModelStatus.state`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelState {
    NotInstalled,
    Downloading,
    Verifying,
    Installed,
    Failed,
}

/// Status of the model sent to the frontend (`get_model_status`, event `model-status`).
#[derive(Debug, Clone, Serialize)]
pub struct ModelStatus {
    pub state: ModelState,
    pub model_id: &'static str,
    /// Size of the download (pinned): [`DOWNLOAD_BYTES`], or [`FALLBACK_DOWNLOAD_BYTES`] during a
    /// fallback install.
    pub download_bytes: u64,
    /// Bytes downloaded so far (0 outside a download).
    pub bytes_done: u64,
    /// Unix seconds.
    pub installed_at: Option<i64>,
    /// Last failure (state `failed`), serialised like an `AppError`.
    pub error: Option<ErrorInfo>,
    /// The int8 copy answered 404 or 410: the official f32 file can be used instead.
    pub fallback_available: bool,
    pub prompt: crate::settings::ModelPrompt,
    pub snoozed_until: Option<i64>,
    /// Absolute path of the installed model folder, `None` when not installed.
    pub model_dir: Option<String>,
}

/// An [`AppError`] kept in a status (`{ kind, message, code, params }`, the shape of an
/// `AppError` sent to the frontend).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ErrorInfo {
    pub kind: &'static str,
    pub message: String,
    pub code: Option<&'static str>,
    pub params: crate::messages::Params,
}

impl From<&AppError> for ErrorInfo {
    fn from(e: &AppError) -> Self {
        let (code, params) = match e {
            AppError::Coded { code, params } => (Some(code.as_str()), params.clone()),
            _ => (None, crate::messages::Params::new()),
        };
        ErrorInfo {
            kind: e.kind(),
            message: e.to_string(),
            code,
            params,
        }
    }
}

/// Phase of an embedding job (event `embedding-progress`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EmbeddingPhase {
    Queued,
    Embedding,
    Done,
    Cancelled,
    Failed,
}

/// Payload of the `embedding-progress` event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmbeddingProgress {
    pub mailbox_id: String,
    pub phase: EmbeddingPhase,
    pub done: u64,
    pub total: u64,
}

/// Preparation of a mailbox for meaning search (`MailboxInfo.semantic`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SemanticState {
    Queued,
    Running,
    Ready,
    Partial,
    Cancelled,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SemanticInfo {
    pub state: SemanticState,
    /// Messages with a valid vector record (empty texts included).
    pub done: u64,
    /// `message_count` of the mailbox.
    pub total: u64,
    /// Stored documents that could not be read or embedded.
    pub failed: u64,
    /// `not_enough_disk_space` or `internal`, with `failed`.
    pub reason: Option<crate::state::StatusReason>,
}

/// Meaning of a query for a `semantic` or `hybrid` search.
#[derive(Debug, Clone, PartialEq)]
pub enum Meaning {
    /// Unit vector of the text of meaning.
    Vector(Vec<f32>),
    /// No free text to compare (or no known token): search by keywords with the warning
    /// `semantic_query_empty`.
    Empty,
}

/// Embeds the text of meaning of `query` with the installed model: `model_not_installed`
/// without one, `model_unreadable` when its files fail the checks.
pub fn query_meaning(
    host: &std::sync::Arc<ModelHost>,
    query: &crate::query::Query,
) -> crate::error::Result<Meaning> {
    if !host.is_installed() {
        return Err(not_installed());
    }
    let text = crate::index::semantic::meaning_text(query);
    if text.is_empty() {
        return Ok(Meaning::Empty);
    }
    Ok(host
        .get()?
        .encode(&text)
        .map_or(Meaning::Empty, Meaning::Vector))
}

/// Hosts of this process, one per data folder.
fn shared_hosts() -> &'static std::sync::Mutex<Vec<std::sync::Arc<ModelHost>>> {
    static HOSTS: std::sync::Mutex<Vec<std::sync::Arc<ModelHost>>> =
        std::sync::Mutex::new(Vec::new());
    &HOSTS
}

/// Model host of this process for a data folder (the MCP server and the command line: loaded on
/// the first meaning query, read-only, dropped after the idle delay).
pub fn shared_host(data_dir: &std::path::Path) -> std::sync::Arc<ModelHost> {
    let mut hosts = shared_hosts()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(host) = hosts.iter().find(|h| h.data_dir() == data_dir) {
        return std::sync::Arc::clone(host);
    }
    let host = ModelHost::new(data_dir);
    hosts.push(std::sync::Arc::clone(&host));
    host
}

/// Makes `host` the shared host of its data folder (tests: the fake model).
#[cfg(test)]
pub(crate) fn register_shared_host(host: std::sync::Arc<ModelHost>) {
    let mut hosts = shared_hosts()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    hosts.retain(|h| h.data_dir() != host.data_dir());
    hosts.push(host);
}

/// Unix seconds now.
pub(crate) fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

#[cfg(test)]
pub(crate) mod test_support {
    use std::path::PathBuf;

    use super::ModelSpec;

    /// Folder of the model fixtures (`src-tauri/tests/fixtures/model`).
    pub fn fixtures() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/model")
    }

    /// Shape of the fake model of the fixtures (`fake/`).
    pub fn fake_spec() -> ModelSpec {
        let bytes = std::fs::read(fixtures().join("fake/model.safetensors")).expect("fake model");
        let rows = super::safetensors::peek_rows(&bytes).expect("rows");
        ModelSpec {
            rows,
            dim: 8,
            max_chars: 3_584,
            max_tokens: 512,
        }
    }

    /// The fake model, loaded.
    pub fn fake_model() -> super::SemanticModel {
        let dir = fixtures().join("fake");
        super::SemanticModel::load_files(
            &dir.join("model.safetensors"),
            &dir.join("tokenizer.json"),
            fake_spec(),
        )
        .expect("fake model")
    }
}
