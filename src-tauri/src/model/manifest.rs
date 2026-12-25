//! Pinned model files and the installed model folder.
//!
//! The app downloads exactly the files of [`Catalog::potion`]: URLs at a commit hash, sizes and
//! SHA-256 are constants of the binary. The installed folder is
//! `app_local_data_dir/models/potion-multilingual-128M-int8/` holding `model.safetensors`,
//! `tokenizer.json` and `manifest.json` (written last: a folder without a valid manifest is never
//! loaded).

use std::io::Read;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::{MODEL_ID, ModelSpec, unreadable};
use crate::error::Result;

/// Folder of the models inside the app data folder.
pub const MODELS_DIR: &str = "models";
/// Folder of the installed model inside [`MODELS_DIR`].
pub const MODEL_DIR_NAME: &str = "potion-multilingual-128M-int8";
/// Download folder inside [`MODELS_DIR`] (resumed by the next install).
pub const STAGING_DIR: &str = ".staging";
pub const MANIFEST_FILE: &str = "manifest.json";
pub const TABLE_FILE: &str = "model.safetensors";
pub const TOKENIZER_FILE: &str = "tokenizer.json";

/// Bytes downloaded by a normal install (the int8 table and the tokenizer).
pub const DOWNLOAD_BYTES: u64 = 130_091_948 + 18_616_131;
/// Bytes downloaded by a fallback install (the official f32 table and the tokenizer).
pub const FALLBACK_DOWNLOAD_BYTES: u64 = 512_361_560 + 18_616_131;

/// A file fetched by the installer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PinnedFile {
    /// Name of the file in the model folder.
    pub name: String,
    pub url: String,
    pub size: u64,
    /// Lowercase hex.
    pub sha256: String,
}

/// What an install downloads, and the shape of the model.
#[derive(Debug, Clone)]
pub struct Catalog {
    /// int8 table ([`TABLE_FILE`]).
    pub table: PinnedFile,
    /// [`TOKENIZER_FILE`].
    pub tokenizer: PinnedFile,
    /// Official f32 table, used only after a 404 or 410 on `table` and the user's consent.
    pub fallback_table: PinnedFile,
    pub spec: ModelSpec,
}

impl Catalog {
    /// The pinned files of potion-multilingual-128M.
    pub fn potion() -> Catalog {
        Catalog {
            table: PinnedFile {
                name: TABLE_FILE.into(),
                url: "https://huggingface.co/soubruno/potion-multilingual-128M-int8/resolve/\
                      416a7ac28500ceeefc6d84e5d556532fe5ed2d30/model.safetensors"
                    .into(),
                size: 130_091_948,
                sha256: "e72b6c07955e754abc6823e356c55523d0c50832a665df4eff27951840150462".into(),
            },
            tokenizer: PinnedFile {
                name: TOKENIZER_FILE.into(),
                url: "https://huggingface.co/minishlab/potion-multilingual-128M/resolve/\
                      73908c3438cf03b6a01bcb9611d62b23d0726f08/tokenizer.json"
                    .into(),
                size: 18_616_131,
                sha256: "19f1909063da3cfe3bd83a782381f040dccea475f4816de11116444a73e1b6a1".into(),
            },
            fallback_table: PinnedFile {
                name: "model-f32.safetensors".into(),
                url: "https://huggingface.co/minishlab/potion-multilingual-128M/resolve/\
                      73908c3438cf03b6a01bcb9611d62b23d0726f08/model.safetensors"
                    .into(),
                size: 512_361_560,
                sha256: "14b5eb39cb4ce5666da8ad1f3dc6be4346e9b2d601c073302fa0a31bf7943397".into(),
            },
            spec: ModelSpec::POTION,
        }
    }

    /// Bytes downloaded by an install (normal or fallback).
    pub fn download_bytes(&self, fallback: bool) -> u64 {
        let table = if fallback {
            &self.fallback_table
        } else {
            &self.table
        };
        table.size + self.tokenizer.size
    }
}

/// One file of [`Manifest`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManifestFile {
    pub name: String,
    pub size: u64,
    pub sha256: String,
}

/// `manifest.json` of an installed model, written last by the installer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub model_id: String,
    pub files: Vec<ManifestFile>,
    /// Unix seconds.
    pub installed_at: i64,
    pub app_version: String,
    /// `copy` (the int8 copy) or `fallback` (the official table quantised locally).
    pub source: String,
}

impl Manifest {
    fn file(&self, name: &str) -> Option<&ManifestFile> {
        self.files.iter().find(|f| f.name == name)
    }
}

pub fn models_dir(data_dir: &Path) -> PathBuf {
    data_dir.join(MODELS_DIR)
}

/// Folder of the installed model.
pub fn model_dir(data_dir: &Path) -> PathBuf {
    models_dir(data_dir).join(MODEL_DIR_NAME)
}

pub fn staging_dir(data_dir: &Path) -> PathBuf {
    models_dir(data_dir).join(STAGING_DIR)
}

/// Manifest of the installed model when it names this model id, lists exactly [`TABLE_FILE`]
/// and [`TOKENIZER_FILE`] (no other name, no path), and both files exist with the recorded sizes
/// (no hashing: see [`load_installed`]). `None` when nothing is installed or the folder is
/// incomplete.
pub fn read_installed(dir: &Path, catalog: &Catalog) -> Option<Manifest> {
    let bytes = std::fs::read(dir.join(MANIFEST_FILE)).ok()?;
    let manifest: Manifest = serde_json::from_slice(&bytes).ok()?;
    if manifest.model_id != MODEL_ID
        || manifest.files.len() != 2
        || manifest
            .files
            .iter()
            .any(|f| f.name != TABLE_FILE && f.name != TOKENIZER_FILE)
    {
        return None;
    }
    for name in [TABLE_FILE, TOKENIZER_FILE] {
        let file = manifest.file(name)?;
        let len = std::fs::metadata(dir.join(name)).ok()?.len();
        if len != file.size {
            return None;
        }
    }
    let tokenizer = manifest.file(TOKENIZER_FILE)?;
    if tokenizer.sha256 != catalog.tokenizer.sha256 {
        return None;
    }
    Some(manifest)
}

/// `true` when a manifest exists in `dir`, valid or not (a model that was installed and broke).
pub fn manifest_exists(dir: &Path) -> bool {
    dir.join(MANIFEST_FILE).is_file()
}

/// Size and SHA-256 the installed table must have: the pinned values for the copy; for a
/// fallback install, the exact size of the int8 layout of the model and the checksum recorded
/// by the install (the table was quantised on this computer).
fn expected_table(manifest: &Manifest, catalog: &Catalog) -> Result<(u64, String)> {
    match manifest.source.as_str() {
        "copy" => Ok((catalog.table.size, catalog.table.sha256.clone())),
        "fallback" => {
            let entry = manifest.file(TABLE_FILE).ok_or_else(unreadable)?;
            let size = super::safetensors::int8_table_size(catalog.spec);
            if entry.size != size {
                return Err(unreadable());
            }
            Ok((size, entry.sha256.clone()))
        }
        _ => Err(unreadable()),
    }
}

/// Bytes of a regular file of exactly `size` bytes whose SHA-256 is `sha256`
/// (`model_unreadable` otherwise). The length is checked before anything is read, and the
/// bytes returned are the bytes that were hashed.
pub fn read_pinned(path: &Path, size: u64, sha256: &str) -> Result<Vec<u8>> {
    let meta = std::fs::metadata(path).map_err(|_| unreadable())?;
    if !meta.is_file() || meta.len() != size {
        return Err(unreadable());
    }
    let capacity = usize::try_from(size).map_err(|_| unreadable())?;
    let file = std::fs::File::open(path).map_err(|_| unreadable())?;
    let mut bytes = Vec::with_capacity(capacity);
    file.take(size.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|_| unreadable())?;
    if bytes.len() != capacity || hex(&Sha256::digest(&bytes)) != sha256 {
        return Err(unreadable());
    }
    Ok(bytes)
}

/// Loads the installed model of `dir` (described by `manifest`), checking at every load the
/// bytes that are parsed: the tokenizer and the table of the copy against the pinned sizes and
/// checksums of `catalog`, a fallback table against its exact size and its recorded checksum
/// (about 0.2 s of hashing for the real model).
pub fn load_installed(
    dir: &Path,
    manifest: &Manifest,
    catalog: &Catalog,
) -> Result<super::SemanticModel> {
    let (size, sha256) = expected_table(manifest, catalog)?;
    let table = read_pinned(&dir.join(TABLE_FILE), size, &sha256)?;
    let tokenizer = read_pinned(
        &dir.join(TOKENIZER_FILE),
        catalog.tokenizer.size,
        &catalog.tokenizer.sha256,
    )?;
    super::SemanticModel::from_bytes(table, &tokenizer, catalog.spec)
}

/// Full check of the installed files ([`load_installed`] without keeping the model).
pub fn verify_installed(dir: &Path, manifest: &Manifest, catalog: &Catalog) -> Result<()> {
    load_installed(dir, manifest, catalog).map(drop)
}

/// Lowercase hex SHA-256 of a file.
pub fn sha256_file(path: &Path) -> Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex(&hasher.finalize()))
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_sizes_add_up() {
        let catalog = Catalog::potion();
        assert_eq!(catalog.download_bytes(false), DOWNLOAD_BYTES);
        assert_eq!(DOWNLOAD_BYTES, 148_708_079);
        assert_eq!(catalog.download_bytes(true), FALLBACK_DOWNLOAD_BYTES);
        assert_eq!(FALLBACK_DOWNLOAD_BYTES, 530_977_691);
        for file in [&catalog.table, &catalog.tokenizer, &catalog.fallback_table] {
            assert!(
                file.url.starts_with("https://huggingface.co/"),
                "{}",
                file.url
            );
            assert!(!file.url.contains(' '), "{}", file.url);
            assert_eq!(file.sha256.len(), 64);
        }
    }

    #[test]
    fn an_installed_folder_needs_a_manifest_and_the_recorded_sizes() {
        let dir = tempfile::tempdir().expect("tempdir");
        let mut catalog = Catalog::potion();
        assert!(read_installed(dir.path(), &catalog).is_none());
        std::fs::write(dir.path().join(TABLE_FILE), b"table").expect("write");
        std::fs::write(dir.path().join(TOKENIZER_FILE), b"tok").expect("write");
        catalog.tokenizer.sha256 = sha256_file(&dir.path().join(TOKENIZER_FILE)).expect("sha");
        catalog.table.sha256 = sha256_file(&dir.path().join(TABLE_FILE)).expect("sha");
        let manifest = Manifest {
            model_id: MODEL_ID.into(),
            files: vec![
                ManifestFile {
                    name: TABLE_FILE.into(),
                    size: 5,
                    sha256: catalog.table.sha256.clone(),
                },
                ManifestFile {
                    name: TOKENIZER_FILE.into(),
                    size: 3,
                    sha256: catalog.tokenizer.sha256.clone(),
                },
            ],
            installed_at: 1,
            app_version: "0".into(),
            source: "copy".into(),
        };
        std::fs::write(
            dir.path().join(MANIFEST_FILE),
            serde_json::to_vec(&manifest).expect("json"),
        )
        .expect("write");
        assert_eq!(read_installed(dir.path(), &catalog), Some(manifest.clone()));
        let table = dir.path().join(TABLE_FILE);
        assert_eq!(
            read_pinned(&table, 5, &catalog.table.sha256).expect("valid"),
            b"table"
        );
        // Same size, other bytes: only the full check sees it.
        std::fs::write(&table, b"TABLE").expect("write");
        assert!(read_installed(dir.path(), &catalog).is_some());
        let err = read_pinned(&table, 5, &catalog.table.sha256).expect_err("tampered");
        assert_eq!(
            err.code(),
            Some(crate::messages::ErrorCode::ModelUnreadable)
        );
        catalog.table.size = 5;
        catalog.tokenizer.size = 3;
        let err = verify_installed(dir.path(), &manifest, &catalog).expect_err("tampered");
        assert_eq!(
            err.code(),
            Some(crate::messages::ErrorCode::ModelUnreadable)
        );
        // Other size: not installed.
        std::fs::write(&table, b"longer table").expect("write");
        assert!(read_installed(dir.path(), &catalog).is_none());
        assert!(manifest_exists(dir.path()));
    }

    fn write_manifest(dir: &Path, manifest: &Manifest) {
        std::fs::write(
            dir.join(MANIFEST_FILE),
            serde_json::to_vec(manifest).expect("json"),
        )
        .expect("write");
    }

    #[test]
    fn a_manifest_names_exactly_the_two_model_files() {
        let dir = tempfile::tempdir().expect("tempdir");
        let catalog = crate::model::host::tests::install_fake(dir.path());
        let installed = model_dir(dir.path());
        let manifest = read_installed(&installed, &catalog).expect("installed");
        // Another name, an absolute path or a parent folder: not an installed model, and nothing
        // outside the folder is ever opened.
        for name in ["/dev/zero", "../settings.json", "extra.bin"] {
            let mut other = manifest.clone();
            other.files.push(ManifestFile {
                name: name.into(),
                size: 0,
                sha256: "0".repeat(64),
            });
            write_manifest(&installed, &other);
            assert!(read_installed(&installed, &catalog).is_none(), "{name}");
            let mut swapped = manifest.clone();
            swapped.files[0].name = name.into();
            write_manifest(&installed, &swapped);
            assert!(read_installed(&installed, &catalog).is_none(), "{name}");
        }
        write_manifest(&installed, &manifest);
        load_installed(&installed, &manifest, &catalog).expect("load");
    }

    #[test]
    fn a_fallback_table_must_have_the_exact_int8_size_before_it_is_read() {
        let dir = tempfile::tempdir().expect("tempdir");
        let catalog = crate::model::host::tests::install_fake(dir.path());
        let installed = model_dir(dir.path());
        let mut manifest = read_installed(&installed, &catalog).expect("installed");
        // A manifest that vouches for its own (huge) table is refused on the size alone.
        manifest.source = "fallback".into();
        manifest.files[0].size = 1 << 40;
        let err = load_installed(&installed, &manifest, &catalog).expect_err("size");
        assert_eq!(
            err.code(),
            Some(crate::messages::ErrorCode::ModelUnreadable)
        );
        manifest.source = "other".into();
        assert!(load_installed(&installed, &manifest, &catalog).is_err());
        // Not a regular file: refused without reading.
        #[cfg(unix)]
        {
            let link = installed.join(TABLE_FILE);
            std::fs::remove_file(&link).expect("rm");
            std::os::unix::fs::symlink("/dev/zero", &link).expect("symlink");
            assert!(read_pinned(&link, 0, &catalog.table.sha256).is_err());
        }
    }
}
