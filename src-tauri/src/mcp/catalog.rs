//! Read-only view of the app data for the MCP server. It never writes `mailboxes.json`,
//! `settings.json`, an index or an annotation file on a read, never takes the instance lock and
//! never runs the startup migration or cleanup of the app (unlike `AppState`).
//!
//! - The registry is reparsed from `mailboxes.json` on every request (mailboxes the user opens
//!   later appear without a client restart); entries whose id is not well formed are dropped.
//! - A mailbox is ready when its mbox file still has the size and mtime recorded in the registry
//!   and in `indexes/<id>/mailbox-meta.json`, with the current index format. Message bodies are
//!   reread only after checking that signature again: a changed or missing file would make the
//!   stored offsets point at the wrong bytes.
//! - Imported sources (v0.5, `kind` other than `mbox`): the messages are read from
//!   `imports/<id>.mbox`, whose signature must be the one recorded in `mailbox-meta.json`
//!   (`import`). The source itself is checked cheaply: a message file must keep its size and
//!   mtime; a folder must still exist (it is not walked on every request: the app detects a
//!   changed folder when it starts or opens it).
//! - The tantivy index is opened inside the request and dropped before the reply; no index is
//!   kept across requests, so the app can always swap a rebuilt index into place (Windows cannot
//!   rename a directory whose files another process keeps open or mapped). "Read-only" is
//!   logical: tantivy's reader still creates and locks `.tantivy-meta.lock` in the index
//!   directory, which therefore needs write access.

use std::path::{Path, PathBuf};

use super::policy::ToolError;
use crate::annotations::AnnotationStore;
use crate::import::MailboxKind;
use crate::index::MailboxIndex;
use crate::index::indexer::read_meta;
use crate::index::schema::INDEX_FORMAT_VERSION;
use crate::mbox::read_message_at;
use crate::state::{
    INDEXES_DIR, MailboxMeta, REGISTRY_FILE, STAGING_SUFFIX, display_name, file_signature,
    is_valid_mailbox_id,
};

/// Mailboxes registered by the app (`mailboxes.json`), read-only.
#[derive(Debug, Clone, Default)]
pub struct Registry {
    entries: Vec<MailboxMeta>,
}

/// Why `mailboxes.json` could not be loaded ([`Registry::try_load`]).
#[derive(Debug, thiserror::Error)]
pub enum RegistryError {
    /// The data directory or the registry file exists but cannot be read.
    #[error("cannot read {path}: {source}")]
    Unreadable {
        path: PathBuf,
        source: std::io::Error,
    },
    /// The registry file is not valid JSON for a list of mailboxes.
    #[error("{path} is corrupt: {source}")]
    Corrupt {
        path: PathBuf,
        source: serde_json::Error,
    },
}

impl Registry {
    /// Parses `mailboxes.json`; missing, unreadable or corrupt → empty (fail closed).
    pub fn load(data_dir: &Path) -> Self {
        Self::try_load(data_dir).unwrap_or_else(|e| {
            log::warn!("{e}");
            Registry::default()
        })
    }

    /// Parses `mailboxes.json`, telling a registry that does not exist yet (no data directory or
    /// no registry file: no mailbox) from one that cannot be read or parsed (command line mode).
    pub fn try_load(data_dir: &Path) -> Result<Self, RegistryError> {
        let path = data_dir.join(REGISTRY_FILE);
        let entries: Vec<MailboxMeta> = match std::fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map_err(|source| RegistryError::Corrupt { path, source })?,
            // Windows reports a data "directory" that is a file as a missing path.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound && !data_dir.is_file() => Vec::new(),
            Err(source) => return Err(RegistryError::Unreadable { path, source }),
        };
        let entries = entries
            .into_iter()
            .filter(|meta| is_valid_mailbox_id(&meta.id))
            .collect();
        Ok(Registry { entries })
    }

    pub fn get(&self, id: &str) -> Option<&MailboxMeta> {
        self.entries.iter().find(|meta| meta.id == id)
    }

    pub fn entries(&self) -> &[MailboxMeta] {
        &self.entries
    }
}

/// Display name of a registered mailbox (file name without extension, folder name; the name
/// recorded for an `archive_zip` source).
pub fn name_of(meta: &MailboxMeta) -> String {
    match &meta.archive {
        Some(archive) => archive.name.clone(),
        None => display_name(Path::new(&meta.path), meta.kind),
    }
}

pub fn index_dir(data_dir: &Path, id: &str) -> PathBuf {
    data_dir.join(INDEXES_DIR).join(id)
}

fn staging_dir(data_dir: &Path, id: &str) -> PathBuf {
    data_dir
        .join(INDEXES_DIR)
        .join(format!("{id}{STAGING_SUFFIX}"))
}

/// Status of a registered mailbox seen from the server: `ready`, `indexing`, `missing` (file
/// not found), `stale` (file modified since indexing, or outdated index) or `error`.
pub fn status_of(data_dir: &Path, meta: &MailboxMeta) -> &'static str {
    let source = Path::new(&meta.path);
    if meta.kind.is_folder() {
        if !source.is_dir() {
            return "missing";
        }
    } else if let Some(archive) = meta
        .archive
        .as_ref()
        .filter(|_| meta.kind == MailboxKind::ArchiveZip)
    {
        let Ok(signature) = crate::import::archive::parts_signature(&archive.parts) else {
            return "missing";
        };
        if signature != meta.source_signature() {
            return "stale";
        }
    } else {
        let Ok(signature) = file_signature(source) else {
            return "missing";
        };
        if signature != (meta.size_bytes, meta.modified_at) {
            return "stale";
        }
    }
    match read_meta(&index_dir(data_dir, &meta.id)) {
        Some(index_meta)
            if index_meta.id == meta.id
                && index_meta.kind == meta.kind
                && index_meta.source_signature() == meta.source_signature()
                && index_meta.index_format == INDEX_FORMAT_VERSION
                && data_signature(data_dir, &index_meta).is_some() =>
        {
            "ready"
        }
        _ if staging_dir(data_dir, &meta.id).exists() => "indexing",
        Some(index_meta) if index_meta.id == meta.id => "stale",
        _ => "error",
    }
}

/// Signature `(size, mtime)` that the file holding the messages must have for the index
/// `index_meta` (the mbox file, or the import of a message source); `None` if the file is
/// missing or does not match.
fn data_signature(data_dir: &Path, index_meta: &MailboxMeta) -> Option<(u64, i64)> {
    let expected = if index_meta.kind.is_imported() {
        let import = index_meta.import?;
        (import.size_bytes, import.modified_at)
    } else {
        (index_meta.size_bytes, index_meta.modified_at)
    };
    let actual = file_signature(&index_meta.data_path(data_dir)).ok()?;
    (actual == expected).then_some(expected)
}

/// A ready mailbox with its index opened for the duration of one request.
pub struct ReadyMailbox {
    pub meta: MailboxMeta,
    pub name: String,
    /// File the messages are read from (the mbox file, or the import of a message source).
    pub path: PathBuf,
    pub index: MailboxIndex,
    /// `(size, mtime)` that `path` must still have when a message is reread.
    expected: (u64, i64),
    data_dir: PathBuf,
}

impl ReadyMailbox {
    /// Opens the index of a ready mailbox; `mailbox_not_ready` otherwise. A failed opening is
    /// retried once at once (directory missing or half-swapped during a reindex).
    pub fn open(data_dir: &Path, meta: &MailboxMeta) -> Result<Self, ToolError> {
        let name = name_of(meta);
        let status = status_of(data_dir, meta);
        if status != "ready" {
            return Err(ToolError::mailbox_not_ready(&name, status));
        }
        let dir = index_dir(data_dir, &meta.id);
        let expected = read_meta(&dir)
            .and_then(|index_meta| data_signature(data_dir, &index_meta))
            .ok_or_else(|| ToolError::mailbox_not_ready(&name, "stale"))?;
        let index = MailboxIndex::open(&dir)
            .or_else(|_| MailboxIndex::open(&dir))
            .map_err(|e| {
                log::warn!("index of {} unavailable: {e}", meta.id);
                ToolError::mailbox_not_ready(&name, "being reindexed, retry in a moment")
            })?;
        Ok(ReadyMailbox {
            meta: meta.clone(),
            name,
            path: meta.data_path(data_dir),
            index,
            expected,
            data_dir: data_dir.to_path_buf(),
        })
    }

    /// Index directory of the mailbox (its `vectors.bin` lives there).
    pub fn index_dir(&self) -> PathBuf {
        index_dir(&self.data_dir, &self.meta.id)
    }

    /// App data folder the mailbox was opened from.
    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    /// `(offset, length)` of a message; `not_found` if the id is unknown.
    pub fn location(&self, id: u64) -> Result<(u64, u64), ToolError> {
        self.index
            .location(id)
            .map_err(|e| {
                log::warn!("location of {id} in {}: {e}", self.meta.id);
                ToolError::internal()
            })?
            .ok_or_else(|| {
                ToolError::not_found(format!(
                    "No message with id {id} in this mailbox. Use search_messages to find ids."
                ))
            })
    }

    /// First `cap` bytes of the message `id`, reread from the mbox file after checking that the
    /// file is still the indexed one. Returns the bytes and the full length of the message.
    pub fn read(&self, id: u64, cap: u64) -> Result<(Vec<u8>, u64), ToolError> {
        let (offset, length) = self.location(id)?;
        match file_signature(&self.path) {
            Ok(signature) if signature == self.expected => {}
            Ok(_) => return Err(ToolError::mailbox_not_ready(&self.name, "stale")),
            Err(_) => return Err(ToolError::mailbox_not_ready(&self.name, "missing")),
        }
        let bytes = read_message_at(&self.path, offset, length.min(cap)).map_err(|e| {
            log::warn!("cannot reread message {id} of {}: {e}", self.meta.id);
            ToolError::mailbox_not_ready(&self.name, "stale")
        })?;
        Ok((bytes, length))
    }

    /// Annotations of the mailbox, loaded without side effects and resolved in full for this
    /// index (counts of `list_tags_and_folders`): O(annotated messages), see
    /// [`ReadyMailbox::annotations_for_query`] and [`ReadyMailbox::resolve_page`] for the
    /// per-request paths.
    pub fn annotations(&self) -> AnnotationStore {
        let mut store = self.annotations_unresolved();
        // Staleness of the dynamic folders (read only: the server never refreshes them).
        store.set_index_generation(Some(self.index.generation()));
        if !store.is_unavailable() {
            match self.index.ids_for_keys(&store.annotated_keys()) {
                Ok(pairs) => store.set_resolution(pairs),
                Err(e) => log::warn!("annotations of {} not resolved: {e}", self.meta.id),
            }
        }
        store
    }

    /// Annotations of the mailbox, loaded without side effects and not resolved yet.
    fn annotations_unresolved(&self) -> AnnotationStore {
        AnnotationStore::load_read_only(AnnotationStore::path_for(&self.data_dir, &self.meta.id))
    }

    /// Annotations with only the keys carrying a tag or folder named by `query` resolved (none
    /// for a query without `tag:` / `folder:` terms), ready for `resolve_query`.
    pub fn annotations_for_query(&self, query: &crate::query::Node) -> AnnotationStore {
        let mut store = self.annotations_unresolved();
        let keys = store.keys_for_query(query);
        let pairs = if keys.is_empty() {
            Vec::new()
        } else {
            self.index.ids_for_keys(&keys).unwrap_or_else(|e| {
                log::warn!("annotations of {} not resolved: {e}", self.meta.id);
                Vec::new()
            })
        };
        store.set_resolution(pairs);
        store
    }

    /// Annotations with the keys of the messages `ids` resolved (decoration of a page):
    /// O(page) whatever the number of annotated messages.
    pub fn annotations_for_page(&self, ids: &[u64]) -> AnnotationStore {
        let mut store = self.annotations_unresolved();
        store.set_resolution(Vec::new());
        self.resolve_page(&mut store, ids);
        store
    }

    /// Adds the keys of the messages `ids` to the resolution of `store`.
    pub fn resolve_page(&self, store: &mut AnnotationStore, ids: &[u64]) {
        if store.data().messages.is_empty() || ids.is_empty() {
            return;
        }
        match self.index.keys_for_ids(ids) {
            Ok(pairs) => store.extend_resolution(pairs),
            Err(e) => log::warn!("annotations of {} not resolved: {e}", self.meta.id),
        }
    }

    pub fn annotations_path(&self) -> PathBuf {
        AnnotationStore::path_for(&self.data_dir, &self.meta.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn try_load_tells_a_missing_registry_from_an_unreadable_one() {
        let tmp = tempfile::tempdir().expect("tmp");
        // No data directory yet (app never started): no mailbox.
        let missing = tmp.path().join("never-created");
        assert!(
            Registry::try_load(&missing)
                .expect("missing dir")
                .entries()
                .is_empty()
        );
        // Data directory without a registry: no mailbox.
        assert!(
            Registry::try_load(tmp.path())
                .expect("empty dir")
                .entries()
                .is_empty()
        );
        // Corrupt registry: an error (`load` keeps failing closed to an empty list).
        std::fs::write(tmp.path().join(REGISTRY_FILE), b"{ not json").expect("write");
        assert!(matches!(
            Registry::try_load(tmp.path()),
            Err(RegistryError::Corrupt { .. })
        ));
        assert!(Registry::load(tmp.path()).entries().is_empty());
        // A data "directory" that is a file.
        let file = tmp.path().join("file");
        std::fs::write(&file, b"x").expect("write");
        assert!(matches!(
            Registry::try_load(&file),
            Err(RegistryError::Unreadable { .. })
        ));
    }

    #[test]
    fn try_load_keeps_well_formed_ids_only() {
        let tmp = tempfile::tempdir().expect("tmp");
        let registry = serde_json::json!([
            { "id": "0123456789abcdef", "path": "/tmp/a.mbox", "size_bytes": 1, "modified_at": 1,
              "message_count": 1, "error_count": 0, "indexed_at": 1, "app_version": "0.5.0" },
            { "id": "../escape", "path": "/tmp/b.mbox", "size_bytes": 1, "modified_at": 1,
              "message_count": 1, "error_count": 0, "indexed_at": 1, "app_version": "0.5.0" }
        ]);
        std::fs::write(tmp.path().join(REGISTRY_FILE), registry.to_string()).expect("write");
        let loaded = Registry::try_load(tmp.path()).expect("registry");
        let ids: Vec<&str> = loaded.entries().iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["0123456789abcdef"]);
    }
}
