//! Lazy holder of the installed model: loaded on the first need (an embedding job or a meaning
//! query), one load at a time (concurrent callers wait for it), with a full checksum check of
//! the bytes parsed at every load, and dropped after [`IDLE_DROP`] without use while nobody
//! holds it (a timer thread armed on each use, no polling). The app, the MCP server and the
//! command line each have their own host.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use super::manifest::{Catalog, load_installed, model_dir, read_installed};
use super::{SemanticModel, not_installed};
use crate::error::{AppError, Result};

/// Idle time after which a loaded model is dropped.
pub const IDLE_DROP: Duration = Duration::from_secs(5 * 60);

#[derive(Default)]
struct Slot {
    model: Option<Arc<SemanticModel>>,
    /// A caller is loading the model (the others wait for it on `used`).
    loading: bool,
    /// Number of loads that ended, and the error of the last one when it failed: a caller that
    /// waited for a load that failed returns the same error instead of loading again.
    loads: u64,
    last_failure: Option<AppError>,
    last_use: Option<Instant>,
    reaper: bool,
    /// Bumped by [`ModelHost::forget`] so that a load racing with an uninstall is discarded.
    epoch: u64,
}

/// See the module documentation.
pub struct ModelHost {
    data_dir: PathBuf,
    catalog: Catalog,
    idle: Duration,
    slot: Mutex<Slot>,
    used: Condvar,
    /// Loads started (tests).
    #[cfg(test)]
    load_count: std::sync::atomic::AtomicUsize,
}

impl std::fmt::Debug for ModelHost {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ModelHost")
            .field("data_dir", &self.data_dir)
            .finish()
    }
}

impl ModelHost {
    /// Host of the model installed under `data_dir` (`models/`).
    pub fn new(data_dir: &Path) -> Arc<ModelHost> {
        Self::with(data_dir, Catalog::potion(), IDLE_DROP)
    }

    /// Host with another catalog (tests: the fake model) and idle delay.
    pub fn with(data_dir: &Path, catalog: Catalog, idle: Duration) -> Arc<ModelHost> {
        Arc::new(ModelHost {
            data_dir: data_dir.to_path_buf(),
            catalog,
            idle,
            slot: Mutex::new(Slot::default()),
            used: Condvar::new(),
            #[cfg(test)]
            load_count: std::sync::atomic::AtomicUsize::new(0),
        })
    }

    pub fn catalog(&self) -> &Catalog {
        &self.catalog
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    fn lock(&self) -> MutexGuard<'_, Slot> {
        self.slot.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Folder of the installed model and its install date, when a valid manifest and files of
    /// the recorded sizes are there (no hashing).
    pub fn installed(&self) -> Option<(PathBuf, i64)> {
        let dir = model_dir(&self.data_dir);
        read_installed(&dir, &self.catalog).map(|m| (dir, m.installed_at))
    }

    pub fn is_installed(&self) -> bool {
        self.installed().is_some()
    }

    /// `true` when the model is in memory now (tests, diagnostics).
    pub fn is_loaded(&self) -> bool {
        self.lock().model.is_some()
    }

    /// The model, loaded if needed: `model_not_installed` without an installed model,
    /// `model_unreadable` when its files fail the checks. Single flight: while one caller loads,
    /// the others wait for its result.
    pub fn get(self: &Arc<Self>) -> Result<Arc<SemanticModel>> {
        let epoch = {
            let mut slot = self.lock();
            let mut waited_for: Option<u64> = None;
            loop {
                if let Some(model) = slot.model.clone() {
                    slot.last_use = Some(Instant::now());
                    self.used.notify_all();
                    return Ok(model);
                }
                if let Some(loads) = waited_for
                    && slot.loads != loads
                    && let Some(e) = &slot.last_failure
                {
                    return Err(same_failure(e));
                }
                if !slot.loading {
                    break;
                }
                waited_for = Some(slot.loads);
                slot = self.used.wait(slot).unwrap_or_else(PoisonError::into_inner);
            }
            slot.loading = true;
            slot.epoch
        };
        // Loading (0.35 s plus 0.2 s of hashing for the real model) happens outside the lock.
        let loaded = self.load();
        let mut slot = self.lock();
        slot.loading = false;
        slot.loads += 1;
        self.used.notify_all();
        let model = match loaded {
            Ok(model) => model,
            Err(e) => {
                slot.last_failure = Some(same_failure(&e));
                return Err(e);
            }
        };
        slot.last_failure = None;
        if slot.epoch != epoch {
            return Err(not_installed());
        }
        let model = slot.model.get_or_insert(model).clone();
        slot.last_use = Some(Instant::now());
        if !slot.reaper {
            slot.reaper = true;
            let host = Arc::downgrade(self);
            if let Err(e) = std::thread::Builder::new()
                .name("model-idle".into())
                .spawn(move || reap(&host))
            {
                slot.reaper = false;
                log::warn!("cannot start the model idle timer: {e}");
            }
        }
        Ok(model)
    }

    /// Reads, checks and parses the installed files.
    fn load(&self) -> Result<Arc<SemanticModel>> {
        #[cfg(test)]
        self.load_count
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let dir = model_dir(&self.data_dir);
        let manifest = read_installed(&dir, &self.catalog).ok_or_else(not_installed)?;
        Ok(Arc::new(load_installed(&dir, &manifest, &self.catalog)?))
    }

    /// Records a use of the loaded model (the end of a job): the idle delay starts again.
    pub fn touch(&self) {
        let mut slot = self.lock();
        if slot.model.is_some() {
            slot.last_use = Some(Instant::now());
            self.used.notify_all();
        }
    }

    /// Drops the model (uninstall, reinstall); a load running now is discarded.
    pub fn forget(&self) {
        let mut slot = self.lock();
        slot.model = None;
        slot.epoch += 1;
        self.used.notify_all();
    }
}

/// The error of a failed load, for the callers that waited for it (the coded model errors keep
/// their code; anything else is `model_unreadable`).
fn same_failure(e: &AppError) -> AppError {
    match e.code() {
        Some(code) => AppError::coded(code, []),
        None => super::unreadable(),
    }
}

/// Timer thread: drops the model once it has been idle for the delay and nobody else holds it.
/// Waits on the condition variable (woken by each use), never polls.
fn reap(host: &std::sync::Weak<ModelHost>) {
    loop {
        let Some(host) = host.upgrade() else { return };
        let mut slot = host.lock();
        let wait = match (&slot.model, slot.last_use) {
            (Some(model), Some(last)) => {
                let deadline = last + host.idle;
                let now = Instant::now();
                if now >= deadline {
                    if Arc::strong_count(model) == 1 {
                        slot.model = None;
                        host.used.notify_all();
                        log::info!("meaning search model unloaded after {:?} idle", host.idle);
                        None
                    } else {
                        // A job still holds it: check again one delay later.
                        slot.last_use = Some(now);
                        Some(host.idle)
                    }
                } else {
                    Some(deadline - now)
                }
            }
            _ => None,
        };
        let used = &host.used;
        match wait {
            Some(duration) => {
                let _ = used
                    .wait_timeout(slot, duration)
                    .unwrap_or_else(PoisonError::into_inner);
            }
            None => {
                // Nothing loaded: sleep until the next load.
                drop(used.wait(slot).unwrap_or_else(PoisonError::into_inner));
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::model::manifest::{
        MANIFEST_FILE, Manifest, ManifestFile, TABLE_FILE, TOKENIZER_FILE, sha256_file,
    };
    use crate::model::test_support::{fake_spec, fixtures};

    /// Installs the fake model under `data_dir` (as the installer would) and returns its
    /// catalog.
    pub fn install_fake(data_dir: &Path) -> Catalog {
        let dir = model_dir(data_dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        for name in [TABLE_FILE, TOKENIZER_FILE] {
            std::fs::copy(fixtures().join("fake").join(name), dir.join(name)).expect("copy");
        }
        let mut catalog = Catalog::potion();
        catalog.spec = fake_spec();
        let entry = |name: &str| ManifestFile {
            name: name.into(),
            size: std::fs::metadata(dir.join(name)).expect("meta").len(),
            sha256: sha256_file(&dir.join(name)).expect("sha"),
        };
        let table = entry(TABLE_FILE);
        let tokenizer = entry(TOKENIZER_FILE);
        catalog.table.sha256 = table.sha256.clone();
        catalog.table.size = table.size;
        catalog.tokenizer.sha256 = tokenizer.sha256.clone();
        catalog.tokenizer.size = tokenizer.size;
        let manifest = Manifest {
            model_id: crate::model::MODEL_ID.into(),
            files: vec![table, tokenizer],
            installed_at: 1_764_720_000,
            app_version: "test".into(),
            source: "copy".into(),
        };
        std::fs::write(
            dir.join(MANIFEST_FILE),
            serde_json::to_vec(&manifest).expect("json"),
        )
        .expect("manifest");
        catalog
    }

    #[test]
    fn nothing_installed_means_not_installed() {
        let dir = tempfile::tempdir().expect("tempdir");
        let host = ModelHost::new(dir.path());
        assert!(!host.is_installed());
        let err = host.get().expect_err("missing");
        assert_eq!(
            err.code(),
            Some(crate::messages::ErrorCode::ModelNotInstalled)
        );
    }

    #[test]
    fn the_model_loads_once_and_is_dropped_when_idle() {
        let dir = tempfile::tempdir().expect("tempdir");
        let catalog = install_fake(dir.path());
        let host = ModelHost::with(dir.path(), catalog, Duration::from_millis(50));
        assert_eq!(host.installed().map(|(_, at)| at), Some(1_764_720_000));
        let a = host.get().expect("load");
        let b = host.get().expect("again");
        assert!(Arc::ptr_eq(&a, &b));
        drop((a, b));
        // Wait for the timer (event: the slot becomes empty), bounded.
        let started = Instant::now();
        let mut slot = host.lock();
        while slot.model.is_some() && started.elapsed() < Duration::from_secs(10) {
            slot = host
                .used
                .wait_timeout(slot, Duration::from_millis(20))
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        assert!(slot.model.is_none());
        drop(slot);
        // Loads again on demand.
        host.get().expect("reload");
    }

    #[test]
    fn concurrent_callers_share_one_load() {
        let dir = tempfile::tempdir().expect("tempdir");
        let catalog = install_fake(dir.path());
        let host = ModelHost::with(dir.path(), catalog, IDLE_DROP);
        let start = Arc::new(std::sync::Barrier::new(4));
        let threads: Vec<_> = (0..4)
            .map(|_| {
                let host = Arc::clone(&host);
                let start = Arc::clone(&start);
                std::thread::spawn(move || {
                    start.wait();
                    host.get().expect("load")
                })
            })
            .collect();
        let models: Vec<Arc<SemanticModel>> = threads
            .into_iter()
            .map(|t| t.join().expect("join"))
            .collect();
        assert!(models.windows(2).all(|w| Arc::ptr_eq(&w[0], &w[1])));
        assert_eq!(host.load_count.load(std::sync::atomic::Ordering::SeqCst), 1);
    }

    #[test]
    fn every_load_checks_the_files_again() {
        let dir = tempfile::tempdir().expect("tempdir");
        let catalog = install_fake(dir.path());
        let host = ModelHost::with(dir.path(), catalog, IDLE_DROP);
        drop(host.get().expect("load"));
        // Dropped as after the idle delay (not an uninstall), then swapped on disk.
        host.lock().model = None;
        let table = model_dir(dir.path()).join(TABLE_FILE);
        let mut bytes = std::fs::read(&table).expect("read");
        let last = bytes.len() - 1;
        bytes[last] ^= 1;
        std::fs::write(&table, bytes).expect("write");
        let err = host.get().expect_err("tampered");
        assert_eq!(
            err.code(),
            Some(crate::messages::ErrorCode::ModelUnreadable)
        );
    }

    #[test]
    fn a_tampered_file_is_unreadable_and_forget_drops_the_model() {
        let dir = tempfile::tempdir().expect("tempdir");
        let catalog = install_fake(dir.path());
        let host = ModelHost::with(dir.path(), catalog.clone(), IDLE_DROP);
        let _model = host.get().expect("load");
        host.forget();
        assert!(!host.is_loaded());
        let table = model_dir(dir.path()).join(TABLE_FILE);
        let mut bytes = std::fs::read(&table).expect("read");
        let last = bytes.len() - 1;
        bytes[last] ^= 1;
        std::fs::write(&table, bytes).expect("write");
        let err = host.get().expect_err("tampered");
        assert_eq!(
            err.code(),
            Some(crate::messages::ErrorCode::ModelUnreadable)
        );
    }
}
