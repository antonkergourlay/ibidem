//! One-time download and installation of the model, through the shared HTTP client of
//! [`crate::net`], reached only through [`install`], which only the `install_model` /
//! `reinstall_model` commands and the command line reach.
//!
//! - HTTPS only, at most [`MAX_REDIRECTS`](crate::net::MAX_REDIRECTS) redirects, each to an
//!   allowed host ([`crate::net::allowed_url`]: `https://huggingface.co/...` or a host ending in
//!   `.hf.co` for the model); connect timeout 30 s, 60 s per read; proxy from the standard
//!   environment variables; `User-Agent: Mbox-Viewer/<version>`; no cookie, no authentication.
//! - Each file is streamed to `<name>.part` in `models/.staging/` with a running SHA-256; a byte
//!   beyond the pinned size aborts at once. A `.part` left by an interrupted install is resumed
//!   with `Range: bytes=<len>-` (a server that ignores the range restarts the file).
//! - Size and SHA-256 must equal the pinned values, otherwise the staging folder is deleted
//!   (`model_checksum_mismatch`). The model is loaded and encodes a test sentence, then
//!   `manifest.json` is written last and the staging folder is renamed into place.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use sha2::{Digest, Sha256};

use super::manifest::{
    Catalog, MANIFEST_FILE, Manifest, ManifestFile, PinnedFile, TABLE_FILE, TOKENIZER_FILE, hex,
    model_dir, models_dir, sha256_file, staging_dir,
};
use super::{MODEL_ID, ModelState};
use crate::error::{AppError, Result};
use crate::messages::ErrorCode;
use crate::net::{FetchError, Fetcher, HttpsFetcher};

/// Margin of the free space check (5 percent).
const DISK_MARGIN_PERCENT: u64 = 5;
/// Sentence encoded before the install is declared complete.
const TEST_SENTENCE: &str = "The invoice for March is attached.";

/// The real client of the model download: `User-Agent: Mbox-Viewer/<version>`, connect timeout
/// 30 s, 60 s per read, no total budget (a large download on a slow link may legitimately take long).
pub fn https_fetcher() -> HttpsFetcher {
    HttpsFetcher::new(
        &format!("Mbox-Viewer/{}", crate::state::APP_VERSION),
        Duration::from_secs(30),
        Duration::from_secs(60),
        None,
    )
}

/// Progress of an install: phase and bytes downloaded so far.
pub type ProgressFn<'a> = dyn FnMut(ModelState, u64) + 'a;

/// Everything an install needs (the real one: [`Catalog::potion`], [`HttpsFetcher`], the free
/// space of the data volume).
pub struct InstallRequest<'a> {
    pub data_dir: &'a Path,
    pub catalog: &'a Catalog,
    pub fetcher: &'a dyn Fetcher,
    /// Download the official f32 table instead of the int8 copy (the user confirmed its size).
    pub fallback: bool,
    pub cancel: &'a AtomicBool,
    /// Free space available to the user at a path, `None` when it cannot be read.
    pub free_space: &'a dyn Fn(&Path) -> Option<u64>,
}

/// Failure of an install: the error, and whether the fallback became possible (the int8 copy
/// answered 404 or 410).
#[derive(Debug)]
pub struct InstallError {
    pub error: AppError,
    pub fallback_available: bool,
}

impl From<AppError> for InstallError {
    fn from(error: AppError) -> Self {
        InstallError {
            error,
            fallback_available: false,
        }
    }
}

impl From<std::io::Error> for InstallError {
    fn from(error: std::io::Error) -> Self {
        AppError::from(error).into()
    }
}

fn download_failed(why: impl std::fmt::Display) -> AppError {
    AppError::coded(ErrorCode::ModelDownloadFailed, [("error", why.to_string())])
}

fn checksum_mismatch(file: &str) -> AppError {
    AppError::coded(
        ErrorCode::ModelChecksumMismatch,
        [("file", file.to_string())],
    )
}

/// Creates `dir` (and its parents); mode 0700 on Unix for the folders of the model.
fn create_private_dir(dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

fn remove_dir_quietly(dir: &Path) {
    if let Err(e) = std::fs::remove_dir_all(dir)
        && e.kind() != std::io::ErrorKind::NotFound
    {
        log::warn!("cannot delete {}: {e}", dir.display());
    }
}

/// Bytes already in `<staging>/<name>.part` or `<staging>/<name>` (complete file kept by an
/// interrupted install).
pub(crate) fn already_there(staging: &Path, file: &PinnedFile) -> u64 {
    let done = staging.join(&file.name);
    if let Ok(meta) = std::fs::metadata(&done)
        && meta.len() == file.size
    {
        return file.size;
    }
    std::fs::metadata(staging.join(format!("{}.part", file.name)))
        .map_or(0, |m| m.len().min(file.size))
}

/// Installs the model; returns its manifest. `progress` receives the phase and the bytes
/// downloaded so far (callers throttle it). Cancellation (`cancel`) returns
/// `AppError::Cancelled` and keeps the partial files for a later resume.
pub fn install(
    req: &InstallRequest<'_>,
    progress: &mut ProgressFn<'_>,
) -> std::result::Result<Manifest, InstallError> {
    let catalog = req.catalog;
    let models = models_dir(req.data_dir);
    let staging = staging_dir(req.data_dir);
    create_private_dir(&models)?;
    create_private_dir(&staging)?;
    let table = if req.fallback {
        &catalog.fallback_table
    } else {
        &catalog.table
    };
    let files = [table, &catalog.tokenizer];
    // A resumed staging folder may hold the files of the other kind of install (the `.part` of
    // a cancelled fallback, up to 512 MB): only the files of this one are kept.
    let mut keep: Vec<String> = files
        .iter()
        .flat_map(|f| [f.name.clone(), format!("{}.part", f.name)])
        .collect();
    keep.push(TABLE_FILE.to_string());
    prune_staging(&staging, &keep)?;

    // Free space: what is left to download, plus the quantised table of a fallback, plus 5 %.
    let mut done: u64 = files.iter().map(|f| already_there(&staging, f)).sum();
    let remaining = catalog.download_bytes(req.fallback).saturating_sub(done)
        + if req.fallback { catalog.table.size } else { 0 };
    let needed = remaining + remaining * DISK_MARGIN_PERCENT / 100;
    if let Some(available) = (req.free_space)(&models)
        && available < needed
    {
        return Err(AppError::coded(
            ErrorCode::ModelNotEnoughDiskSpace,
            [
                ("needed", needed.to_string()),
                ("available", available.to_string()),
            ],
        )
        .into());
    }

    progress(ModelState::Downloading, done);
    for file in files {
        let before = already_there(&staging, file);
        let result = fetch_file(req.fetcher, req.cancel, &staging, file, 0, &mut |bytes| {
            progress(ModelState::Downloading, done - before + bytes)
        });
        match result {
            Ok(()) => done = done - before + file.size,
            Err(FileError::Gone(status)) if !req.fallback && std::ptr::eq(file, table) => {
                return Err(InstallError {
                    error: download_failed(FetchError::Gone(status)),
                    fallback_available: true,
                });
            }
            Err(FileError::Gone(status)) => {
                return Err(download_failed(FetchError::Gone(status)).into());
            }
            Err(FileError::App(e)) => return Err(e.into()),
        }
    }

    progress(ModelState::Verifying, done);
    let table_path = staging.join(TABLE_FILE);
    let source = if req.fallback {
        let f32_path = staging.join(&catalog.fallback_table.name);
        super::safetensors::quantize_f32_file(&f32_path, &table_path, catalog.spec, req.cancel)
            .inspect_err(|_| {
                let _ = std::fs::remove_file(&table_path);
            })?;
        std::fs::remove_file(&f32_path)?;
        "fallback"
    } else {
        "copy"
    };
    let model =
        super::SemanticModel::load_files(&table_path, &staging.join(TOKENIZER_FILE), catalog.spec)
            .inspect_err(|_| remove_dir_quietly(&staging))?;
    if model.encode(TEST_SENTENCE).is_none() {
        remove_dir_quietly(&staging);
        return Err(super::unreadable().into());
    }
    drop(model);

    let table_sha = if req.fallback {
        sha256_file(&table_path)?
    } else {
        catalog.table.sha256.clone()
    };
    let table_size = std::fs::metadata(&table_path)?.len();
    let manifest = Manifest {
        model_id: MODEL_ID.to_string(),
        files: vec![
            ManifestFile {
                name: TABLE_FILE.to_string(),
                size: table_size,
                sha256: table_sha,
            },
            ManifestFile {
                name: TOKENIZER_FILE.to_string(),
                size: catalog.tokenizer.size,
                sha256: catalog.tokenizer.sha256.clone(),
            },
        ],
        installed_at: super::now_secs(),
        app_version: crate::state::APP_VERSION.to_string(),
        source: source.to_string(),
    };
    // Exactly the two files of the model are moved into place.
    prune_staging(
        &staging,
        &[TABLE_FILE.to_string(), TOKENIZER_FILE.to_string()],
    )?;
    let bytes = serde_json::to_vec_pretty(&manifest).map_err(AppError::from)?;
    crate::state::write_atomic(&staging.join(MANIFEST_FILE), &bytes)?;
    sync_dir(&staging);
    let target = model_dir(req.data_dir);
    if target.exists() {
        std::fs::remove_dir_all(&target)?;
    }
    std::fs::rename(&staging, &target)?;
    sync_dir(&models);
    Ok(manifest)
}

/// Deletes every entry of the staging folder whose name is not in `keep`.
fn prune_staging(staging: &Path, keep: &[String]) -> std::io::Result<()> {
    for entry in std::fs::read_dir(staging)? {
        let entry = entry?;
        if keep.iter().any(|k| entry.file_name() == k.as_str()) {
            continue;
        }
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            std::fs::remove_dir_all(&path)?;
        } else {
            std::fs::remove_file(&path)?;
        }
    }
    Ok(())
}

/// Best-effort sync of a folder entry (Unix); nothing on Windows.
fn sync_dir(dir: &Path) {
    #[cfg(unix)]
    if let Ok(f) = std::fs::File::open(dir)
        && let Err(e) = f.sync_all()
    {
        log::warn!("cannot sync {}: {e}", dir.display());
    }
    #[cfg(not(unix))]
    let _ = dir;
}

/// Failure of [`fetch_file`].
pub(crate) enum FileError {
    Gone(u16),
    App(AppError),
}

impl From<AppError> for FileError {
    fn from(e: AppError) -> Self {
        FileError::App(e)
    }
}

impl From<std::io::Error> for FileError {
    fn from(e: std::io::Error) -> Self {
        FileError::App(e.into())
    }
}

/// Downloads `file` into `<staging>/<name>` (through `<name>.part`), verified. `progress`
/// receives the bytes of this file written so far. `offset`: first byte taken in the remote file,
/// whose end alone is then pinned; 0 for a whole file.
///
/// Shared with the dictation model (`crate::dictation::install`) and with Ollama
/// (`crate::chat::runtime`). On a wrong checksum, `staging` is deleted.
pub(crate) fn fetch_file(
    fetcher: &dyn Fetcher,
    cancel: &AtomicBool,
    staging: &Path,
    file: &PinnedFile,
    offset: u64,
    progress: &mut dyn FnMut(u64),
) -> std::result::Result<(), FileError> {
    let target = staging.join(&file.name);
    if std::fs::metadata(&target).is_ok_and(|m| m.len() == file.size)
        && sha256_file(&target)? == file.sha256
    {
        progress(file.size);
        return Ok(());
    }
    let part = staging.join(format!("{}.part", file.name));
    let mut hasher = Sha256::new();
    let mut have = 0u64;
    if let Ok(meta) = std::fs::metadata(&part) {
        if meta.len() > file.size {
            std::fs::remove_file(&part)?;
        } else {
            let mut existing = std::fs::File::open(&part)?;
            let mut buf = vec![0u8; 1 << 20];
            loop {
                let n = existing.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                hasher.update(&buf[..n]);
                have += n as u64;
            }
        }
    }
    progress(have);
    if have < file.size {
        if cancel.load(Ordering::SeqCst) {
            return Err(AppError::Cancelled.into());
        }
        let fetched = match fetcher.get(&file.url, offset + have, cancel) {
            Ok(_) if cancel.load(Ordering::SeqCst) => return Err(AppError::Cancelled.into()),
            Ok(f) => f,
            Err(_) if cancel.load(Ordering::SeqCst) => return Err(AppError::Cancelled.into()),
            Err(FetchError::Gone(status)) => return Err(FileError::Gone(status)),
            Err(e) => return Err(download_failed(e).into()),
        };
        let mut out = if have > 0 && fetched.partial {
            std::fs::OpenOptions::new().append(true).open(&part)?
        } else if offset > 0 && !fetched.partial {
            return Err(download_failed("the server cannot send a part of the file").into());
        } else {
            // A new file, or a server that ignored the range: start again from zero.
            hasher = Sha256::new();
            have = 0;
            std::fs::File::create(&part)?
        };
        let mut body = fetched.body;
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            if cancel.load(Ordering::SeqCst) {
                out.flush()?;
                return Err(AppError::Cancelled.into());
            }
            let n = match body.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => {
                    out.flush()?;
                    return Err(download_failed(e).into());
                }
            };
            // A read can block for a long time: a cancel that arrived meanwhile wins.
            if cancel.load(Ordering::SeqCst) {
                out.flush()?;
                return Err(AppError::Cancelled.into());
            }
            if have + n as u64 > file.size {
                drop(out);
                remove_dir_quietly(staging);
                return Err(checksum_mismatch(&file.name).into());
            }
            out.write_all(&buf[..n])?;
            hasher.update(&buf[..n]);
            have += n as u64;
            progress(have);
        }
        out.sync_all()?;
    }
    if have != file.size {
        return Err(download_failed(format!(
            "incomplete download of {} ({have} of {} bytes)",
            file.name, file.size
        ))
        .into());
    }
    if hex(&hasher.finalize()) != file.sha256 {
        remove_dir_quietly(staging);
        return Err(checksum_mismatch(&file.name).into());
    }
    std::fs::rename(&part, &target)?;
    Ok(())
}

/// Name prefix of a model folder set aside for removal, in the data folder
/// (`models.removing-<random>`).
pub const REMOVING_PREFIX: &str = "models.removing-";

/// Removes the installed model and any download in progress (`models/`). See
/// [`remove_renamed`]: a failed rename returns the error and changes nothing.
pub fn remove_all(data_dir: &Path) -> Result<()> {
    remove_renamed(data_dir, &models_dir(data_dir))
}

/// Removes the installed model folder only (`reinstall_model`; the staging folder is kept). See
/// [`remove_renamed`].
pub fn remove_installed(data_dir: &Path) -> Result<PathBuf> {
    let dir = model_dir(data_dir);
    remove_renamed(data_dir, &dir)?;
    Ok(dir)
}

/// Rename-first removal of `dir`: it is first renamed to `<data_dir>/models.removing-<random>`,
/// then deleted. Another process may have the model files open or mapped (an MCP server, a
/// command line read): on Windows a direct deletion could stop half-way and leave a damaged
/// model in place, while a failed rename changes nothing and returns the error. A deletion that
/// fails after the rename is logged and retried by the next removal (the model is already out of
/// its place). A missing `dir` is not an error.
fn remove_renamed(data_dir: &Path, dir: &Path) -> Result<()> {
    sweep_removed(data_dir);
    if std::fs::symlink_metadata(dir).is_err() {
        return Ok(());
    }
    let mut random = [0u8; 8];
    getrandom::fill(&mut random)
        .map_err(|e| AppError::Other(format!("no random source for the model removal: {e}")))?;
    let aside = data_dir.join(format!("{REMOVING_PREFIX}{}", hex(&random)));
    match std::fs::rename(dir, &aside) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e.into()),
    }
    remove_dir_quietly(&aside);
    Ok(())
}

/// Deletes the folders left by an earlier removal whose deletion failed (best effort).
fn sweep_removed(data_dir: &Path) {
    let Ok(entries) = std::fs::read_dir(data_dir) else {
        return;
    };
    for entry in entries.flatten() {
        if entry
            .file_name()
            .to_string_lossy()
            .starts_with(REMOVING_PREFIX)
        {
            remove_dir_quietly(&entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::test_support::{fake_spec, fixtures};
    use crate::net::FakeFetcher;

    fn sha(bytes: &[u8]) -> String {
        hex(&Sha256::digest(bytes))
    }

    /// Catalog of the fake model served by a [`FakeFetcher`].
    fn setup() -> (Catalog, FakeFetcher) {
        let table = std::fs::read(fixtures().join("fake/model.safetensors")).expect("table");
        let tokenizer = std::fs::read(fixtures().join("fake/tokenizer.json")).expect("tok");
        let spec = fake_spec();
        // f32 version of the fake table, for the fallback.
        let model = super::super::safetensors::Table::parse(table.clone(), spec).expect("t");
        let mut f32_data = Vec::new();
        for row in 0..spec.rows {
            let mut acc = vec![0f32; spec.dim];
            model.add_row(row, &mut acc);
            for v in acc {
                f32_data.extend_from_slice(&v.to_le_bytes());
            }
        }
        let header = format!(
            "{{\"embeddings\":{{\"dtype\":\"F32\",\"shape\":[{},{}],\"data_offsets\":[0,{}]}}}}",
            spec.rows,
            spec.dim,
            f32_data.len()
        );
        let mut f32_file = (header.len() as u64).to_le_bytes().to_vec();
        f32_file.extend_from_slice(header.as_bytes());
        f32_file.extend_from_slice(&f32_data);
        let pinned = |name: &str, url: &str, bytes: &[u8]| PinnedFile {
            name: name.into(),
            url: url.into(),
            size: bytes.len() as u64,
            sha256: sha(bytes),
        };
        let catalog = Catalog {
            table: pinned(TABLE_FILE, "https://huggingface.co/copy/model", &table),
            tokenizer: pinned(TOKENIZER_FILE, "https://huggingface.co/x/tok", &tokenizer),
            fallback_table: pinned(
                "model-f32.safetensors",
                "https://huggingface.co/x/f32",
                &f32_file,
            ),
            spec,
        };
        let mut fetcher = FakeFetcher::default();
        fetcher.files.insert(catalog.table.url.clone(), table);
        fetcher
            .files
            .insert(catalog.tokenizer.url.clone(), tokenizer);
        fetcher
            .files
            .insert(catalog.fallback_table.url.clone(), f32_file);
        (catalog, fetcher)
    }

    fn run(
        data_dir: &Path,
        catalog: &Catalog,
        fetcher: &FakeFetcher,
        fallback: bool,
        free: Option<u64>,
        cancel: &AtomicBool,
    ) -> (
        std::result::Result<Manifest, InstallError>,
        Vec<(ModelState, u64)>,
    ) {
        let free_space = move |_: &Path| free;
        let req = InstallRequest {
            data_dir,
            catalog,
            fetcher,
            fallback,
            cancel,
            free_space: &free_space,
        };
        let mut seen = Vec::new();
        let result = install(&req, &mut |state, bytes| seen.push((state, bytes)));
        (result, seen)
    }

    fn code(e: &InstallError) -> Option<ErrorCode> {
        e.error.code()
    }

    #[test]
    fn a_complete_install_writes_the_manifest_last_and_renames_the_folder() {
        let dir = tempfile::tempdir().expect("tempdir");
        let (catalog, fetcher) = setup();
        let cancel = AtomicBool::new(false);
        let (result, seen) = run(dir.path(), &catalog, &fetcher, false, None, &cancel);
        let manifest = result.expect("installed");
        assert_eq!(manifest.model_id, MODEL_ID);
        assert_eq!(manifest.source, "copy");
        let installed = model_dir(dir.path());
        assert!(installed.join(MANIFEST_FILE).is_file());
        assert!(!staging_dir(dir.path()).exists());
        assert_eq!(
            super::super::manifest::read_installed(&installed, &catalog),
            Some(manifest.clone())
        );
        super::super::manifest::verify_installed(&installed, &manifest, &catalog).expect("ok");
        let total = catalog.download_bytes(false);
        assert_eq!(seen.first(), Some(&(ModelState::Downloading, 0)));
        assert_eq!(seen.last(), Some(&(ModelState::Verifying, total)));
        assert!(seen.windows(2).all(|w| w[0].1 <= w[1].1), "{seen:?}");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(models_dir(dir.path()))
                .expect("meta")
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o700);
        }
    }

    #[test]
    fn a_wrong_checksum_or_an_oversized_body_installs_nothing() {
        let dir = tempfile::tempdir().expect("tempdir");
        let (mut catalog, fetcher) = setup();
        let cancel = AtomicBool::new(false);
        catalog.tokenizer.sha256 = "0".repeat(64);
        let (result, _) = run(dir.path(), &catalog, &fetcher, false, None, &cancel);
        let err = result.expect_err("mismatch");
        assert_eq!(code(&err), Some(ErrorCode::ModelChecksumMismatch));
        assert_eq!(
            err.error.to_string(),
            format!(
                "The downloaded file {TOKENIZER_FILE} is not the expected one: nothing was installed"
            )
        );
        assert!(!staging_dir(dir.path()).exists());
        assert!(!model_dir(dir.path()).exists());

        let (mut catalog, fetcher) = setup();
        catalog.table.size -= 10;
        let (result, _) = run(dir.path(), &catalog, &fetcher, false, None, &cancel);
        assert_eq!(
            code(&result.expect_err("oversized")),
            Some(ErrorCode::ModelChecksumMismatch)
        );
        assert!(!staging_dir(dir.path()).exists());
    }

    #[test]
    fn an_interrupted_download_resumes_with_a_range_request() {
        let dir = tempfile::tempdir().expect("tempdir");
        let (catalog, fetcher) = setup();
        fetcher
            .cut_after
            .lock()
            .expect("lock")
            .insert(catalog.tokenizer.url.clone(), 1000);
        let cancel = AtomicBool::new(false);
        let (result, _) = run(dir.path(), &catalog, &fetcher, false, None, &cancel);
        let err = result.expect_err("cut");
        assert_eq!(code(&err), Some(ErrorCode::ModelDownloadFailed));
        let part = staging_dir(dir.path()).join(format!("{TOKENIZER_FILE}.part"));
        assert_eq!(std::fs::metadata(&part).expect("part").len(), 1000);
        // The table was complete: kept as is.
        assert!(staging_dir(dir.path()).join(TABLE_FILE).is_file());

        run(dir.path(), &catalog, &fetcher, false, None, &cancel)
            .0
            .expect("resumed");
        let requests = fetcher.requests.lock().expect("lock").clone();
        assert_eq!(
            requests.last(),
            Some(&(catalog.tokenizer.url.clone(), 1000)),
            "{requests:?}"
        );
        // The complete table was not fetched again.
        assert_eq!(
            requests
                .iter()
                .filter(|(u, _)| *u == catalog.table.url)
                .count(),
            1
        );
    }

    #[test]
    fn a_server_ignoring_the_range_restarts_the_file() {
        let dir = tempfile::tempdir().expect("tempdir");
        let (catalog, mut fetcher) = setup();
        fetcher.ignore_range = true;
        let staging = staging_dir(dir.path());
        std::fs::create_dir_all(&staging).expect("mkdir");
        let tokenizer = fetcher.files[&catalog.tokenizer.url].clone();
        std::fs::write(
            staging.join(format!("{TOKENIZER_FILE}.part")),
            &tokenizer[..500],
        )
        .expect("part");
        let cancel = AtomicBool::new(false);
        run(dir.path(), &catalog, &fetcher, false, None, &cancel)
            .0
            .expect("installed");
    }

    #[test]
    fn cancelling_keeps_the_partial_files() {
        let dir = tempfile::tempdir().expect("tempdir");
        let (catalog, fetcher) = setup();
        let cancel = AtomicBool::new(true);
        let (result, _) = run(dir.path(), &catalog, &fetcher, false, None, &cancel);
        assert!(matches!(
            result.expect_err("cancelled").error,
            AppError::Cancelled
        ));
        assert!(staging_dir(dir.path()).is_dir());
        assert!(!model_dir(dir.path()).exists());
    }

    #[test]
    fn not_enough_disk_space_is_refused_before_downloading() {
        let dir = tempfile::tempdir().expect("tempdir");
        let (catalog, fetcher) = setup();
        let cancel = AtomicBool::new(false);
        let (result, _) = run(dir.path(), &catalog, &fetcher, false, Some(10), &cancel);
        let err = result.expect_err("disk");
        assert_eq!(code(&err), Some(ErrorCode::ModelNotEnoughDiskSpace));
        let total = catalog.download_bytes(false);
        assert_eq!(
            err.error.code().map(|_| match &err.error {
                AppError::Coded { params, .. } => params["needed"].clone(),
                _ => String::new(),
            }),
            Some((total + total * 5 / 100).to_string())
        );
        assert!(fetcher.requests.lock().expect("lock").is_empty());
    }

    #[test]
    fn a_gone_copy_offers_the_fallback_which_quantises_locally() {
        let dir = tempfile::tempdir().expect("tempdir");
        let (catalog, mut fetcher) = setup();
        fetcher
            .errors
            .insert(catalog.table.url.clone(), FetchError::Gone(404));
        let cancel = AtomicBool::new(false);
        let (result, _) = run(dir.path(), &catalog, &fetcher, false, None, &cancel);
        let err = result.expect_err("gone");
        assert!(err.fallback_available);
        assert_eq!(code(&err), Some(ErrorCode::ModelDownloadFailed));
        assert_eq!(
            err.error.to_string(),
            "The download of the AI search model failed: HTTP 404"
        );

        let (result, _) = run(dir.path(), &catalog, &fetcher, true, None, &cancel);
        let manifest = result.expect("fallback installed");
        assert_eq!(manifest.source, "fallback");
        let installed = model_dir(dir.path());
        assert!(!installed.join("model-f32.safetensors").exists());
        super::super::manifest::verify_installed(&installed, &manifest, &catalog).expect("ok");
        let model = super::super::SemanticModel::load_files(
            &installed.join(TABLE_FILE),
            &installed.join(TOKENIZER_FILE),
            catalog.spec,
        )
        .expect("load");
        let original = crate::model::test_support::fake_model();
        let a = model.encode("the invoice").expect("a");
        let b = original.encode("the invoice").expect("b");
        let cos: f32 = a.iter().zip(&b).map(|(x, y)| x * y).sum();
        assert!(cos > 0.999, "{cos}");
    }

    fn entries(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .expect("read_dir")
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn partial_files_of_the_other_kind_of_install_never_reach_the_model_folder() {
        let three = vec![
            MANIFEST_FILE.to_string(),
            TABLE_FILE.to_string(),
            TOKENIZER_FILE.to_string(),
        ];
        let cancel = AtomicBool::new(false);
        // An interrupted fallback download, then a normal install.
        let dir = tempfile::tempdir().expect("tempdir");
        let (catalog, fetcher) = setup();
        fetcher
            .cut_after
            .lock()
            .expect("lock")
            .insert(catalog.fallback_table.url.clone(), 1000);
        run(dir.path(), &catalog, &fetcher, true, None, &cancel)
            .0
            .expect_err("cut");
        assert!(
            staging_dir(dir.path())
                .join("model-f32.safetensors.part")
                .is_file()
        );
        run(dir.path(), &catalog, &fetcher, false, None, &cancel)
            .0
            .expect("installed");
        assert_eq!(entries(&model_dir(dir.path())), three);

        // An interrupted normal download, then a fallback install.
        let dir = tempfile::tempdir().expect("tempdir");
        let (catalog, fetcher) = setup();
        fetcher
            .cut_after
            .lock()
            .expect("lock")
            .insert(catalog.table.url.clone(), 1000);
        run(dir.path(), &catalog, &fetcher, false, None, &cancel)
            .0
            .expect_err("cut");
        assert!(
            staging_dir(dir.path())
                .join(format!("{TABLE_FILE}.part"))
                .is_file()
        );
        run(dir.path(), &catalog, &fetcher, true, None, &cancel)
            .0
            .expect("fallback installed");
        assert_eq!(entries(&model_dir(dir.path())), three);
    }

    #[test]
    fn other_http_failures_are_download_errors() {
        let dir = tempfile::tempdir().expect("tempdir");
        let (catalog, mut fetcher) = setup();
        fetcher
            .errors
            .insert(catalog.table.url.clone(), FetchError::Status(503));
        let cancel = AtomicBool::new(false);
        let err = run(dir.path(), &catalog, &fetcher, false, None, &cancel)
            .0
            .expect_err("503");
        assert!(!err.fallback_available);
        assert_eq!(
            err.error.to_string(),
            "The download of the AI search model failed: HTTP 503"
        );
    }

    /// Fake model files: an installed model folder and a download in progress.
    fn fake_models(data: &Path) {
        std::fs::create_dir_all(model_dir(data)).expect("mkdir");
        std::fs::write(model_dir(data).join(TABLE_FILE), b"table").expect("table");
        std::fs::create_dir_all(staging_dir(data)).expect("mkdir");
        std::fs::write(staging_dir(data).join("model.part"), b"part").expect("part");
    }

    /// Entries of `data` named like a folder set aside for removal.
    fn removing(data: &Path) -> Vec<String> {
        entries(data)
            .into_iter()
            .filter(|name| name.starts_with(REMOVING_PREFIX))
            .collect()
    }

    #[test]
    fn remove_all_renames_the_models_folder_then_deletes_it() {
        let dir = tempfile::tempdir().expect("tempdir");
        let data = dir.path();
        fake_models(data);
        remove_all(data).expect("remove");
        assert!(!models_dir(data).exists());
        assert!(removing(data).is_empty(), "{:?}", entries(data));
        // Nothing to remove: no error.
        remove_all(data).expect("again");
    }

    #[test]
    fn remove_installed_keeps_the_download_folder() {
        let dir = tempfile::tempdir().expect("tempdir");
        let data = dir.path();
        fake_models(data);
        let removed = remove_installed(data).expect("remove");
        assert_eq!(removed, model_dir(data));
        assert!(!model_dir(data).exists());
        assert!(staging_dir(data).join("model.part").is_file());
        assert!(removing(data).is_empty(), "{:?}", entries(data));
        remove_installed(data).expect("again");
    }

    #[test]
    fn a_folder_left_by_an_earlier_removal_is_deleted_by_the_next_one() {
        let dir = tempfile::tempdir().expect("tempdir");
        let data = dir.path();
        let leftover = data.join(format!("{REMOVING_PREFIX}0123456789abcdef"));
        std::fs::create_dir_all(leftover.join("inner")).expect("mkdir");
        fake_models(data);
        remove_installed(data).expect("remove");
        assert!(removing(data).is_empty(), "{:?}", entries(data));
    }

    /// The rename comes first: when it fails (here the data folder cannot be written), the
    /// removal returns the error and the model is left whole.
    #[cfg(unix)]
    #[test]
    fn a_failed_rename_leaves_the_model_intact() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().expect("tempdir");
        let data = dir.path().join("data");
        fake_models(&data);
        let probe = data.join("probe");
        std::fs::create_dir(&probe).expect("mkdir");
        let mode = |m: u32| std::fs::Permissions::from_mode(m);
        std::fs::set_permissions(&data, mode(0o500)).expect("chmod");
        // Root (a container) renames inside a read-only folder: no failure to inject.
        if std::fs::rename(&probe, data.join("probe-moved")).is_ok() {
            std::fs::set_permissions(&data, mode(0o700)).expect("chmod");
            eprintln!("skipped: a read-only folder does not stop renames for this user (root?)");
            return;
        }
        let all = remove_all(&data);
        let installed = remove_installed(&data);
        std::fs::set_permissions(&data, mode(0o700)).expect("chmod");
        assert!(all.is_err() && installed.is_err(), "{all:?} {installed:?}");
        assert_eq!(
            std::fs::read(model_dir(&data).join(TABLE_FILE)).expect("table"),
            b"table"
        );
        assert!(staging_dir(&data).join("model.part").is_file());
        assert!(removing(&data).is_empty());
    }

    /// Real download of the pinned model (149 MB). Run on request only:
    /// `cargo test real_model_download -- --ignored --nocapture`.
    #[test]
    #[ignore = "downloads 149 MB from Hugging Face"]
    fn real_model_download() {
        let dir = tempfile::tempdir().expect("tempdir");
        let catalog = Catalog::potion();
        let fetcher = https_fetcher();
        let cancel = AtomicBool::new(false);
        let free = |_: &Path| None;
        let req = InstallRequest {
            data_dir: dir.path(),
            catalog: &catalog,
            fetcher: &fetcher,
            fallback: false,
            cancel: &cancel,
            free_space: &free,
        };
        let manifest = install(&req, &mut |_, _| {}).expect("installed");
        assert_eq!(manifest.source, "copy");
        let installed = model_dir(dir.path());
        super::super::manifest::verify_installed(&installed, &manifest, &catalog).expect("ok");
        let model = super::super::SemanticModel::load_files(
            &installed.join(TABLE_FILE),
            &installed.join(TOKENIZER_FILE),
            catalog.spec,
        )
        .expect("load");
        let a = model
            .encode("The invoice for March is attached")
            .expect("a");
        let b = model.encode("La facture de mars est jointe").expect("b");
        let c = model
            .encode("The flight to New York is cancelled")
            .expect("c");
        let dot = |x: &[f32], y: &[f32]| x.iter().zip(y).map(|(p, q)| p * q).sum::<f32>();
        assert!(dot(&a, &b) > dot(&a, &c), "{} {}", dot(&a, &b), dot(&a, &c));
    }
}
