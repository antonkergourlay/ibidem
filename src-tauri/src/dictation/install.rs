//! One-time download of the speech recognition model into `<data dir>/dictation/`.
//!
//! The model is Parakeet TDT 0.6B v3 by NVIDIA (CC BY 4.0), in the int8 ONNX export of the
//! sherpa-onnx project: 25 European languages, French included, with punctuation. The files, their
//! sizes and their SHA-256 are constants of the binary, at a fixed commit of the repository. The
//! download goes through the same code as the AI search model ([`crate::model::install`]): HTTPS,
//! allowed hosts only, resumed where it stopped, verified before it is put in place.
//!
//! The folder is not `models/`: removing the AI search model deletes that one.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError, TryLockError};
use std::time::Duration;

use crate::error::{AppError, Result};
use crate::messages::ErrorCode;
use crate::model::install::{FileError, already_there, fetch_file, https_fetcher};
use crate::model::manifest::PinnedFile;
use crate::net::Fetcher;

const DIR: &str = "dictation";
const MODEL_DIR: &str = "parakeet-tdt-0.6b-v3-int8";
const STAGING_DIR: &str = ".staging";

pub const ENCODER: &str = "encoder.int8.onnx";
pub const DECODER: &str = "decoder.int8.onnx";
pub const JOINER: &str = "joiner.int8.onnx";
pub const TOKENS: &str = "tokens.txt";

const REPOSITORY: &str = "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8/resolve/1b9656b62082e659d631466eedad15e7fa75b2e0";

/// `(name, size, SHA-256)`, the large one last: a failure shows early.
const FILES: [(&str, u64, &str); 4] = [
    (
        TOKENS,
        93_939,
        "d58544679ea4bc6ac563d1f545eb7d474bd6cfa467f0a6e2c1dc1c7d37e3c35d",
    ),
    (
        JOINER,
        6_355_277,
        "cbd02f3696e9944970111fb439d9c3fd365a80374565f13f2b9c7007d253fc98",
    ),
    (
        DECODER,
        11_845_274,
        "0222a86147299d4dee90edf95b6d13827edb42ad8b7c9cf0b2582f030937c0b5",
    ),
    (
        ENCODER,
        653_312_901,
        "75746d7d8c3c386eb12e4a853f97bc821c577f2635aba078777ed3466c5dfd2f",
    ),
];

/// Bytes downloaded by a complete installation.
pub const DOWNLOAD_BYTES: u64 = FILES[0].1 + FILES[1].1 + FILES[2].1 + FILES[3].1;

fn pinned() -> Vec<PinnedFile> {
    FILES
        .iter()
        .map(|(name, size, sha256)| PinnedFile {
            name: (*name).to_string(),
            url: format!("{REPOSITORY}/{name}"),
            size: *size,
            sha256: (*sha256).to_string(),
        })
        .collect()
}

/// Folder of the installed model.
pub fn model_dir(data_dir: &Path) -> PathBuf {
    data_dir.join(DIR).join(MODEL_DIR)
}

/// The four files are in `dir` with the expected sizes (their content was verified when they were
/// downloaded).
fn complete(dir: &Path, files: &[PinnedFile]) -> bool {
    files.iter().all(|f| {
        std::fs::metadata(dir.join(&f.name)).is_ok_and(|m| m.is_file() && m.len() == f.size)
    })
}

pub fn installed(data_dir: &Path) -> bool {
    complete(&model_dir(data_dir), &pinned())
}

/// Makes sure that the model is installed, downloading what is missing. `on_progress` receives
/// `(done, total)` in bytes. `Ok(true)`: the model is ready (at once when it already was);
/// `Ok(false)`: cancelled, and the next call goes on from there. Two calls at the same time do not
/// download twice: the second one waits for the first.
pub fn ensure(
    data_dir: &Path,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(u64, u64),
) -> Result<bool> {
    ensure_with(
        data_dir,
        &pinned(),
        &https_fetcher(),
        &|path| crate::import::disk::available_space(path).ok(),
        cancel,
        on_progress,
    )
}

fn download_failed(reason: impl std::fmt::Display) -> AppError {
    AppError::coded(
        ErrorCode::DictationDownloadFailed,
        [("reason", reason.to_string())],
    )
}

fn ensure_with(
    data_dir: &Path,
    files: &[PinnedFile],
    fetcher: &dyn Fetcher,
    free_space: &dyn Fn(&Path) -> Option<u64>,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(u64, u64),
) -> Result<bool> {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let target = model_dir(data_dir);
    let _guard = loop {
        match ONE_AT_A_TIME.try_lock() {
            Ok(guard) => break guard,
            Err(TryLockError::Poisoned(e)) => break PoisonError::into_inner(e),
            Err(TryLockError::WouldBlock) => {
                if cancel.load(Ordering::SeqCst) {
                    return Ok(false);
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    };
    if complete(&target, files) {
        return Ok(true);
    }
    let staging = data_dir.join(DIR).join(STAGING_DIR);
    std::fs::create_dir_all(&staging)?;
    let total: u64 = files.iter().map(|f| f.size).sum();
    let mut done: u64 = files.iter().map(|f| already_there(&staging, f)).sum();
    let left = total.saturating_sub(done);
    let needed = left + left / 20;
    if let Some(available) = free_space(&staging)
        && available < needed
    {
        return Err(AppError::coded(
            ErrorCode::DictationNotEnoughDiskSpace,
            [
                ("needed", needed.to_string()),
                ("available", available.to_string()),
            ],
        ));
    }
    on_progress(done, total);
    for file in files {
        let before = already_there(&staging, file);
        let result = fetch_file(fetcher, cancel, &staging, file, 0, &mut |bytes| {
            on_progress((done - before + bytes).min(total), total)
        });
        match result {
            Ok(()) => done = done - before + file.size,
            Err(FileError::App(AppError::Cancelled)) => return Ok(false),
            Err(FileError::App(e)) => return Err(download_failed(e)),
            Err(FileError::Gone(status)) => return Err(download_failed(format!("HTTP {status}"))),
        }
    }
    if target.exists() {
        std::fs::remove_dir_all(&target)?;
    }
    std::fs::rename(&staging, &target)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::{FetchError, Fetched};
    use sha2::{Digest, Sha256};
    use std::sync::Mutex;

    /// Serves `content` for every URL and records the byte each request starts from.
    struct Server {
        content: Vec<u8>,
        asked: Mutex<Vec<u64>>,
    }

    impl Fetcher for Server {
        fn get(
            &self,
            _: &str,
            from: u64,
            _: &AtomicBool,
        ) -> std::result::Result<Fetched, FetchError> {
            self.asked.lock().expect("lock").push(from);
            Ok(Fetched {
                partial: from > 0,
                body: Box::new(std::io::Cursor::new(self.content[from as usize..].to_vec())),
            })
        }
    }

    fn server() -> (Server, Vec<PinnedFile>) {
        let content = vec![7u8; 300_000];
        let sha256 = crate::model::manifest::hex(&Sha256::digest(&content));
        let files = [TOKENS, ENCODER]
            .map(|name| PinnedFile {
                name: name.to_string(),
                url: format!("https://huggingface.co/{name}"),
                size: content.len() as u64,
                sha256: sha256.clone(),
            })
            .to_vec();
        let asked = Mutex::default();
        (Server { content, asked }, files)
    }

    #[test]
    fn the_pinned_files_are_the_announced_ones() {
        assert_eq!(DOWNLOAD_BYTES, 671_607_391);
        for f in pinned() {
            assert!(crate::net::allowed_url(&f.url), "{}", f.url);
            assert_eq!(f.sha256.len(), 64);
        }
    }

    #[test]
    fn a_cancelled_download_goes_on_where_it_stopped() {
        let tmp = tempfile::tempdir().expect("tmp");
        let (server, files) = server();
        let cancel = AtomicBool::new(false);
        let r = ensure_with(
            tmp.path(),
            &files,
            &server,
            &|_| None,
            &cancel,
            &mut |done, _| {
                if done > 350_000 {
                    cancel.store(true, Ordering::SeqCst);
                }
            },
        );
        assert!(!r.expect("cancelled"));
        assert!(!complete(&model_dir(tmp.path()), &files));

        cancel.store(false, Ordering::SeqCst);
        let mut seen = Vec::new();
        let r = ensure_with(
            tmp.path(),
            &files,
            &server,
            &|_| None,
            &cancel,
            &mut |done, total| seen.push((done, total)),
        );
        assert!(r.expect("installed"));
        assert!(complete(&model_dir(tmp.path()), &files));
        assert!(seen[0].0 > 350_000, "{seen:?}");
        assert!(seen.windows(2).all(|w| w[0].0 <= w[1].0), "{seen:?}");
        assert_eq!(seen.last(), Some(&(600_000, 600_000)));
        let asked = server.asked.lock().expect("lock").clone();
        assert_eq!(asked.len(), 3);
        assert!(asked[2] > 0, "{asked:?}");

        // already there: nothing is asked
        assert!(
            ensure_with(
                tmp.path(),
                &files,
                &server,
                &|_| None,
                &cancel,
                &mut |_, _| {}
            )
            .expect("ready")
        );
        assert_eq!(server.asked.lock().expect("lock").len(), 3);
    }

    #[test]
    fn a_wrong_file_or_a_full_disk_installs_nothing() {
        let tmp = tempfile::tempdir().expect("tmp");
        let (server, mut files) = server();
        let cancel = AtomicBool::new(false);
        let e = ensure_with(
            tmp.path(),
            &files,
            &server,
            &|_| Some(10),
            &cancel,
            &mut |_, _| {},
        )
        .expect_err("full");
        assert_eq!(e.code(), Some(ErrorCode::DictationNotEnoughDiskSpace));
        files[1].sha256 = "0".repeat(64);
        let e = ensure_with(
            tmp.path(),
            &files,
            &server,
            &|_| None,
            &cancel,
            &mut |_, _| {},
        )
        .expect_err("wrong");
        assert_eq!(e.code(), Some(ErrorCode::DictationDownloadFailed));
        assert!(!model_dir(tmp.path()).exists());
    }

    /// The real download, on demand (672 MB): `IBIDEM_SPEECH_DATA` is the data folder to fill.
    #[test]
    #[ignore = "downloads the speech model"]
    fn the_real_model_downloads() {
        let data = std::env::var("IBIDEM_SPEECH_DATA").expect("IBIDEM_SPEECH_DATA");
        let cancel = AtomicBool::new(false);
        assert!(ensure(Path::new(&data), &cancel, &mut |_, _| {}).expect("download"));
        assert!(installed(Path::new(&data)));
    }
}
