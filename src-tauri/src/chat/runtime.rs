//! Ollama on this computer: finds it, installs it, starts it and stops it, so that the chat asks
//! for nothing to be installed by hand.
//!
//! - An Ollama that already runs, or that the user installed, is used as it is: Ibidem never
//!   changes, updates or stops it, and downloads no second copy.
//! - Otherwise Ibidem downloads the official build of [`VERSION`] (MIT licence) from the GitHub
//!   releases of `ollama/ollama` into its own data folder. Size and SHA-256 are pinned here. On
//!   Windows only the end of the archive is fetched: the CPU and Vulkan parts (38 MB); the 1.8 GB
//!   before it are the CUDA libraries.
//! - Its server listens on `127.0.0.1` only, on a free port, with the cloud features of Ollama
//!   turned off, and ends with the app, even when the app is killed.

use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use super::ollama::{self, DEFAULT_PORT, PORT_ENV};
use crate::error::{AppError, Result};
use crate::messages::ErrorCode;
use crate::model::install::{FileError, fetch_file, https_fetcher};
use crate::model::manifest::PinnedFile;
use crate::net::{Fetcher, LoopbackClient};

/// Version of Ollama that Ibidem installs.
pub const VERSION: &str = "0.40.26";

/// Folder of the engine and of its models, in the data folder of the app.
const ENGINE_DIR: &str = "engine";
const STAGING: &str = ".staging";
/// Longest wait for the first answer of a server: the first start is slow, the antivirus of
/// Windows and the checks of macOS read every file.
const START_TIMEOUT: Duration = Duration::from_secs(90);
const START_POLL: Duration = Duration::from_millis(200);
/// Time left to the server to end by itself when the app quits.
#[cfg(unix)]
const STOP_TIMEOUT: Duration = Duration::from_secs(3);

/// The official build for one kind of computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Package {
    file: &'static str,
    /// First byte fetched: what comes before is not needed.
    from: u64,
    /// Bytes fetched, from `from` to the end of the file.
    size: u64,
    /// SHA-256 of the bytes fetched.
    sha256: &'static str,
    /// Space taken once unpacked, rounded up.
    unpacked: u64,
}

const WINDOWS_X64: Package = Package {
    file: "ollama-windows-amd64.zip",
    from: 1_774_199_039,
    size: 37_845_634,
    sha256: "05f33bb6c00a69d89e365cc2196cc7cb8c9321fd5053f7a9a76ea99ffd0f94f6",
    unpacked: 120_000_000,
};
const WINDOWS_ARM: Package = Package {
    file: "ollama-windows-arm64.zip",
    from: 444_506_330,
    size: 23_191_684,
    sha256: "7ed9f63cf83735aa1821dd45a171b53ff0760a3170badae89b32ea4d320acfdc",
    unpacked: 80_000_000,
};
/// One archive for Apple Silicon and Intel.
const MAC: Package = Package {
    file: "ollama-darwin.tgz",
    from: 0,
    size: 199_141_603,
    sha256: "9398294c675959cbe0e01aa87682dc01efd36a38d307eaa7ce1ba4bae040ab3c",
    unpacked: 700_000_000,
};

impl Package {
    fn pinned(&self) -> PinnedFile {
        PinnedFile {
            name: self.file.to_string(),
            url: format!(
                "https://github.com/ollama/ollama/releases/download/v{VERSION}/{}",
                self.file
            ),
            size: self.size,
            sha256: self.sha256.to_string(),
        }
    }
}

/// `arm`: the processor itself, whatever the build of the app.
fn package_for(os: &str, arm: bool) -> Option<Package> {
    match os {
        "windows" if arm => Some(WINDOWS_ARM),
        "windows" => Some(WINDOWS_X64),
        "macos" => Some(MAC),
        _ => None,
    }
}

/// The app is built for x64 on Windows and may run emulated on an ARM processor: Windows then
/// hides it from `PROCESSOR_ARCHITECTURE`, not from `PROCESSOR_IDENTIFIER`.
fn arm_processor() -> bool {
    cfg!(target_arch = "aarch64")
        || std::env::var("PROCESSOR_IDENTIFIER").is_ok_and(|id| id.starts_with("ARM"))
}

const fn exe_name() -> &'static str {
    if cfg!(windows) {
        "ollama.exe"
    } else {
        "ollama"
    }
}

fn engine_failed(why: impl std::fmt::Display) -> AppError {
    AppError::coded(ErrorCode::ChatEngineFailed, [("reason", why.to_string())])
}

pub(super) fn download_failed(why: impl std::fmt::Display) -> AppError {
    AppError::coded(ErrorCode::ChatDownloadFailed, [("reason", why.to_string())])
}

/// A server started by the app.
struct Server {
    child: Child,
    /// Windows ends every process of the job when its last handle closes, with the app.
    #[cfg(windows)]
    _job: job::Job,
}

/// Where Ollama is on this computer, and the server started by the app.
pub struct Runtime {
    /// `<data>/engine`; `None` when the app must not manage Ollama (port set by hand, tests).
    dir: Option<PathBuf>,
    client: Arc<LoopbackClient>,
    package: Option<Package>,
    /// Held during a start, so that two starts never overlap.
    server: Mutex<Option<Server>>,
}

impl Runtime {
    /// `data_dir`: data folder of the app.
    pub fn new(client: Arc<LoopbackClient>, data_dir: &Path) -> Self {
        let managed = std::env::var_os(PORT_ENV).is_none();
        let runtime = Runtime {
            dir: managed.then(|| data_dir.join(ENGINE_DIR)),
            client,
            package: package_for(std::env::consts::OS, arm_processor()),
            server: Mutex::default(),
        };
        // The Ollama of the app is preferred once installed: it holds the models.
        if runtime.own_exe().is_some() {
            runtime.client.set_port(0);
        }
        runtime
    }

    /// Programs of the version `version` installed by the app.
    fn exe_of(&self, version: &str) -> Option<PathBuf> {
        let exe = self.dir.as_ref()?.join(version).join(exe_name());
        exe.is_file().then_some(exe)
    }

    /// The Ollama installed by the app: the pinned version, else one left by an older Ibidem.
    fn own_exe(&self) -> Option<PathBuf> {
        self.exe_of(VERSION).or_else(|| {
            std::fs::read_dir(self.dir.as_ref()?)
                .ok()?
                .filter_map(std::result::Result::ok)
                .filter_map(|e| e.file_name().into_string().ok())
                .filter(|name| name != STAGING)
                .find_map(|name| self.exe_of(&name))
        })
    }

    /// Ollama is on the computer: installed by the app or by the user.
    pub fn installed(&self) -> bool {
        self.own_exe().is_some() || user_app().is_some()
    }

    /// Bytes to download before a first model; `None` when the app cannot install Ollama here.
    pub fn download_size(&self) -> Option<u64> {
        self.dir.as_ref()?;
        self.package.map(|p| p.size)
    }

    fn answers(&self) -> bool {
        ollama::version(self.client.as_ref()).is_ok()
    }

    /// Starts the Ollama of this computer unless it already answers, and waits for it.
    pub fn start(&self, cancel: &AtomicBool) -> Result<()> {
        let mut server = self.server.lock().unwrap_or_else(PoisonError::into_inner);
        if self.answers() {
            return Ok(());
        }
        if let Some(exe) = self.own_exe() {
            // One that no longer answers is replaced.
            if let Some(old) = server.take() {
                old.stop();
            }
            let dir = self
                .dir
                .as_ref()
                .ok_or_else(|| engine_failed("no folder"))?;
            repair_downloads(dir);
            let port = free_port()?;
            let started = spawn(&exe, dir, port).map_err(engine_failed)?;
            self.client.set_port(port);
            *server = Some(started);
        } else if let Some(app) = user_app() {
            self.client.set_port(DEFAULT_PORT);
            open_user_app(&app).map_err(engine_failed)?;
        } else {
            return Err(AppError::coded(ErrorCode::OllamaUnreachable, []));
        }
        let start = Instant::now();
        while !self.answers() {
            if cancel.load(Ordering::SeqCst) {
                return Err(AppError::Cancelled);
            }
            if let Some(s) = server.as_mut()
                && let Ok(Some(status)) = s.child.try_wait()
            {
                *server = None;
                return Err(engine_failed(status));
            }
            if start.elapsed() > START_TIMEOUT {
                return Err(engine_failed("no answer"));
            }
            std::thread::sleep(START_POLL);
        }
        log::info!("chat: Ollama answers after {:?}", start.elapsed());
        Ok(())
    }

    /// Makes Ollama answer, whatever it takes: nothing, a start, or a download first.
    /// `model_size`: size of the model that comes next, for the check of the free space.
    pub fn ensure(
        &self,
        model_size: u64,
        cancel: &AtomicBool,
        progress: &mut dyn FnMut(u64),
    ) -> Result<()> {
        // Another Ollama that runs or that is installed is enough.
        let own = self.own_exe().is_some();
        if !own && (self.answers() || user_app().is_some()) {
            return self.start(cancel);
        }
        let Some((dir, package)) = self.dir.as_ref().zip(self.package) else {
            return self.start(cancel);
        };
        std::fs::create_dir_all(dir)?;
        let missing = self.exe_of(VERSION).is_none();
        let engine = if missing {
            package.size + package.unpacked
        } else {
            0
        };
        check_space(dir, engine, model_size.saturating_sub(downloaded(dir)))?;
        if missing {
            install(dir, &package, &https_fetcher(), cancel, progress)?;
            if own {
                // A newer version than the one that runs.
                self.shutdown();
                self.client.set_port(0);
            }
        }
        self.start(cancel)?;
        remove_old_versions(dir);
        Ok(())
    }

    /// Ends the server started by the app; an Ollama of the user is left alone.
    pub fn shutdown(&self) {
        let server = self
            .server
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(server) = server {
            server.stop();
        }
    }
}

fn check_space(dir: &Path, engine: u64, model: u64) -> Result<()> {
    let needed = crate::import::disk::with_margin(engine + model);
    match crate::import::disk::available_space(dir) {
        Ok(available) if available < needed => Err(AppError::coded(
            ErrorCode::ChatNoSpace,
            [
                ("needed", needed.to_string()),
                ("available", available.to_string()),
            ],
        )),
        Ok(_) => Ok(()),
        Err(e) => {
            log::warn!("chat: free space unknown: {e}");
            Ok(())
        }
    }
}

/// State of one part of a download, as Ollama writes it in `<blob>-partial-<n>`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Part {
    n: u64,
    offset: u64,
    size: u64,
    completed: u64,
}

/// Size of the parts of a file of `total` bytes (`server/download.go` of Ollama [`VERSION`]).
fn part_size(total: u64) -> u64 {
    (total / 16).clamp(100_000_000, 1_000_000_000)
}

/// Prepares the interrupted downloads for the server.
///
/// Ollama empties the state of a part, then writes it: when it is stopped in between, it refuses
/// the whole download afterwards ("EOF"). The lost part starts again from its beginning, and the
/// others are kept. Only while no server runs.
fn repair_downloads(dir: &Path) {
    let blobs = dir.join("models").join("blobs");
    let Ok(entries) = std::fs::read_dir(&blobs) else {
        return;
    };
    let names: Vec<String> = entries
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    let mut files: Vec<&str> = names
        .iter()
        .filter_map(|n| n.split_once("-partial").map(|(blob, _)| blob))
        .collect();
    files.sort_unstable();
    files.dedup();
    for blob in files {
        match repair_download(&blobs, blob) {
            Ok(true) => {}
            // Nothing to build on: this file starts again.
            Ok(false) => {
                for name in names
                    .iter()
                    .filter(|n| n.starts_with(&format!("{blob}-partial")))
                {
                    if let Err(e) = std::fs::remove_file(blobs.join(name)) {
                        log::warn!("chat: cannot delete {name}: {e}");
                    }
                }
            }
            Err(e) => log::warn!("chat: download not repaired: {e}"),
        }
    }
}

/// Bytes held by the interrupted downloads.
fn downloaded(dir: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir.join("models").join("blobs")) else {
        return 0;
    };
    entries
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().contains("-partial-"))
        .filter_map(|e| serde_json::from_slice::<Part>(&std::fs::read(e.path()).ok()?).ok())
        .map(|part| part.completed)
        .sum()
}

/// `false` when the parts do not have the expected shape.
fn repair_download(blobs: &Path, blob: &str) -> std::io::Result<bool> {
    let total = match std::fs::metadata(blobs.join(format!("{blob}-partial"))) {
        Ok(meta) => meta.len(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => 0,
        Err(e) => return Err(e),
    };
    let size = part_size(total);
    let count = total.div_ceil(size);
    for n in 0..count {
        let path = blobs.join(format!("{blob}-partial-{n}"));
        let expected = Part {
            n,
            offset: n * size,
            size: size.min(total - n * size),
            completed: 0,
        };
        let read = std::fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Part>(&bytes).ok());
        match read {
            Some(part) => {
                let same = Part {
                    completed: 0,
                    ..part
                };
                if same != expected {
                    return Ok(false);
                }
            }
            None => std::fs::write(&path, serde_json::to_vec(&expected)?)?,
        }
    }
    Ok(count > 0)
}

/// Downloads, verifies and unpacks `package` into `<dir>/<VERSION>`, put in place in one step.
fn install(
    dir: &Path,
    package: &Package,
    fetcher: &dyn Fetcher,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64),
) -> Result<()> {
    let staging = dir.join(STAGING);
    std::fs::create_dir_all(&staging)?;
    let file = package.pinned();
    fetch_file(fetcher, cancel, &staging, &file, package.from, progress).map_err(|e| match e {
        FileError::App(AppError::Cancelled) => AppError::Cancelled,
        FileError::App(e) => download_failed(e),
        FileError::Gone(status) => download_failed(format!("HTTP {status}")),
    })?;
    let archive = staging.join(&file.name);
    let unpacked = staging.join("unpacked");
    if unpacked.exists() {
        std::fs::remove_dir_all(&unpacked)?;
    }
    std::fs::create_dir_all(&unpacked)?;
    if package.file.ends_with(".zip") {
        unzip_end(&archive, package.from, &unpacked).map_err(engine_failed)?;
    } else {
        untar(&archive, &unpacked).map_err(engine_failed)?;
    }
    let target = dir.join(VERSION);
    if target.exists() {
        std::fs::remove_dir_all(&target)?;
    }
    rename_patiently(&unpacked, &target)?;
    if let Err(e) = std::fs::remove_dir_all(&staging) {
        log::warn!("chat: cannot delete {}: {e}", staging.display());
    }
    log::info!("chat: Ollama {VERSION} installed in {}", target.display());
    Ok(())
}

/// An antivirus may hold the new files for a moment on Windows.
fn rename_patiently(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut tries = 0;
    loop {
        match std::fs::rename(from, to) {
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied && tries < 20 => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(500));
            }
            r => return r,
        }
    }
}

/// Versions installed by an older Ibidem; `models` stays.
fn remove_old_versions(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let old = entry.file_name() != VERSION && entry.path().join(exe_name()).is_file();
        if old && let Err(e) = std::fs::remove_dir_all(entry.path()) {
            log::warn!("chat: cannot delete {}: {e}", entry.path().display());
        }
    }
}

/// The end of a file seen as the whole file: `base` bytes are missing before it.
struct End<R> {
    inner: R,
    base: u64,
    at: u64,
}

impl<R: Read + Seek> Read for End<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        // Zeros for what is missing: the search of the list of files may look at it, and no file
        // can be read from it.
        let missing = usize::try_from(self.base.saturating_sub(self.at)).unwrap_or(usize::MAX);
        let n = if missing > 0 {
            let n = missing.min(buf.len());
            buf[..n].fill(0);
            if n == missing {
                self.inner.seek(SeekFrom::Start(0))?;
            }
            n
        } else {
            self.inner.read(buf)?
        };
        self.at += n as u64;
        Ok(n)
    }
}

impl<R: Read + Seek> Seek for End<R> {
    fn seek(&mut self, pos: SeekFrom) -> std::io::Result<u64> {
        let outside = || std::io::Error::from(std::io::ErrorKind::InvalidInput);
        self.at = match pos {
            SeekFrom::Start(n) => n,
            SeekFrom::Current(n) => self.at.checked_add_signed(n).ok_or_else(outside)?,
            SeekFrom::End(n) => {
                let end = self.inner.seek(SeekFrom::End(0))? + self.base;
                end.checked_add_signed(n).ok_or_else(outside)?
            }
        };
        if self.at >= self.base {
            self.inner.seek(SeekFrom::Start(self.at - self.base))?;
        }
        Ok(self.at)
    }
}

/// Unpacks the files of a zip that start at byte `base` or later, from a file that holds only
/// that part.
fn unzip_end(archive: &Path, base: u64, to: &Path) -> std::io::Result<()> {
    let reader = End {
        inner: std::io::BufReader::new(std::fs::File::open(archive)?),
        base,
        at: base,
    };
    let config = zip::read::Config {
        archive_offset: zip::read::ArchiveOffset::Known(0),
    };
    let mut zip = zip::ZipArchive::with_config(config, reader)?;
    for i in 0..zip.len() {
        // From the list at the end of the archive: a skipped file is not there to be read.
        if zip.by_index_data(i)?.header_start() < base {
            continue;
        }
        let mut entry = zip.by_index(i)?;
        let name = entry
            .enclosed_name()
            .ok_or_else(|| std::io::Error::other("unexpected path in the archive"))?;
        let path = to.join(name);
        if entry.is_dir() {
            std::fs::create_dir_all(&path)?;
            continue;
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::io::copy(&mut entry, &mut std::fs::File::create(&path)?)?;
    }
    Ok(())
}

/// The `tar` of macOS restores the links, the modes and the signatures of the archive.
fn untar(archive: &Path, to: &Path) -> std::io::Result<()> {
    let status = Command::new("/usr/bin/tar")
        .arg("-xzf")
        .arg(archive)
        .arg("-C")
        .arg(to)
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(std::io::Error::other(format!("tar: {status}")))
    }
}

fn free_port() -> std::io::Result<u16> {
    Ok(std::net::TcpListener::bind(("127.0.0.1", 0))?
        .local_addr()?
        .port())
}

/// Settings of the server of the app. The `OLLAMA_*` variables of the user are for their own
/// Ollama (one of them writes the questions to a log): none is passed on.
fn configure(command: &mut Command, dir: &Path, port: u16) {
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("OLLAMA_") {
            command.env_remove(name);
        }
    }
    command
        .env("OLLAMA_HOST", format!("127.0.0.1:{port}"))
        .env("OLLAMA_MODELS", dir.join("models"))
        // No model of the servers of Ollama, no web search.
        .env("OLLAMA_NO_CLOUD", "1")
        // An interrupted download goes on after a restart: the clean-up at the start deletes it.
        .env("OLLAMA_NOPRUNE", "1")
        // One reader: the memory goes to one model and one conversation.
        .env("OLLAMA_NUM_PARALLEL", "1")
        .env("OLLAMA_MAX_LOADED_MODELS", "1")
        .current_dir(dir);
}

/// Log of the last server started, for a report.
fn log_file(dir: &Path) -> std::io::Result<(Stdio, Stdio)> {
    let log = std::fs::File::create(dir.join("ollama.log"))?;
    Ok((log.try_clone()?.into(), log.into()))
}

/// A shell holds the server and ends it when its own input closes: that happens when the app
/// quits, however it does.
#[cfg(unix)]
fn spawn(exe: &Path, dir: &Path, port: u16) -> std::io::Result<Server> {
    const HOLD: &str = r#"exec 3<&0
"$0" serve </dev/null 3<&- & p=$!
(cat <&3 >/dev/null; kill $p) & exec 3<&-
wait $p"#;
    let (out, err) = log_file(dir)?;
    let mut command = Command::new("/bin/sh");
    command.arg("-c").arg(HOLD).arg(exe);
    configure(&mut command, dir, port);
    let child = command
        .stdin(Stdio::piped())
        .stdout(out)
        .stderr(err)
        .spawn()?;
    Ok(Server { child })
}

#[cfg(windows)]
fn spawn(exe: &Path, dir: &Path, port: u16) -> std::io::Result<Server> {
    use std::os::windows::process::CommandExt;
    let (out, err) = log_file(dir)?;
    let mut command = Command::new(exe);
    command.arg("serve");
    configure(&mut command, dir, port);
    let job = job::Job::new()?;
    let mut child = command
        .stdin(Stdio::null())
        .stdout(out)
        .stderr(err)
        .creation_flags(NO_WINDOW)
        .spawn()?;
    if let Err(e) = job.add(&child) {
        let _ = child.kill();
        return Err(e);
    }
    Ok(Server { child, _job: job })
}

/// `CREATE_NO_WINDOW`: no black console.
#[cfg(windows)]
const NO_WINDOW: u32 = 0x0800_0000;

impl Server {
    #[cfg(unix)]
    fn stop(mut self) {
        drop(self.child.stdin.take());
        let start = Instant::now();
        while start.elapsed() < STOP_TIMEOUT {
            if !matches!(self.child.try_wait(), Ok(None)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        log::warn!("chat: Ollama is slow to end");
    }

    /// The processes that run the models end with the job.
    #[cfg(windows)]
    fn stop(mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(windows)]
mod job {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
        SetInformationJobObject,
    };

    /// Group of processes that ends with its handle.
    pub(super) struct Job(OwnedHandle);

    impl Job {
        pub(super) fn new() -> std::io::Result<Self> {
            // SAFETY: no name and default attributes; a non-null handle is owned by nobody else.
            let job = unsafe {
                let handle = CreateJobObjectW(std::ptr::null(), std::ptr::null());
                if handle.is_null() {
                    return Err(std::io::Error::last_os_error());
                }
                Job(OwnedHandle::from_raw_handle(handle))
            };
            let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            // SAFETY: the pointer and the size describe `info`, which lives until the call ends.
            let ok = unsafe {
                SetInformationJobObject(
                    job.0.as_raw_handle(),
                    JobObjectExtendedLimitInformation,
                    std::ptr::from_ref(&info).cast(),
                    size_of_val(&info) as u32,
                )
            };
            if ok == 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(job)
        }

        pub(super) fn add(&self, child: &std::process::Child) -> std::io::Result<()> {
            // SAFETY: both handles are open and owned by `self` and `child`.
            let ok =
                unsafe { AssignProcessToJobObject(self.0.as_raw_handle(), child.as_raw_handle()) };
            if ok == 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        }
    }
}

/// The Ollama application installed by the user, in its usual folders.
fn user_app() -> Option<PathBuf> {
    let candidates = if cfg!(target_os = "macos") {
        vec![
            Some(PathBuf::from("/Applications/Ollama.app")),
            dirs::home_dir().map(|h| h.join("Applications/Ollama.app")),
        ]
    } else if cfg!(windows) {
        vec![dirs::data_local_dir().map(|d| d.join(r"Programs\Ollama\ollama app.exe"))]
    } else {
        Vec::new()
    };
    candidates.into_iter().flatten().find(|p| p.exists())
}

/// Opens the application of the user in the background: the window of Ibidem keeps the focus.
fn open_user_app(app: &Path) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // The options that `ollama.exe` itself uses.
        Command::new(app)
            .args(["--hide", "--fast-startup"])
            .creation_flags(NO_WINDOW)
            .spawn()?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let status = Command::new("/usr/bin/open")
            .args(["-g", "-a"])
            .arg(app)
            .status()?;
        if status.success() {
            Ok(())
        } else {
            Err(std::io::Error::other(format!("open: {status}")))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::FakeFetcher;
    use sha2::{Digest, Sha256};
    use std::io::Write;

    fn client() -> Arc<LoopbackClient> {
        let second = Duration::from_secs(1);
        Arc::new(LoopbackClient::new(0, second, second))
    }

    fn runtime(dir: &Path) -> Runtime {
        Runtime {
            dir: Some(dir.to_path_buf()),
            client: client(),
            package: Some(WINDOWS_X64),
            server: Mutex::default(),
        }
    }

    /// A zip with a large useless file first; the part to fetch starts at the second file.
    fn archive() -> (Vec<u8>, u64) {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        for (name, text) in [
            ("lib/ollama/cuda/big.dll", "never fetched"),
            ("lib/ollama/ggml.dll", "library"),
            (exe_name(), "program"),
        ] {
            zip.start_file(name, options).expect("start");
            zip.write_all(text.as_bytes()).expect("write");
        }
        let bytes = zip.finish().expect("zip").into_inner();
        let base = zip::ZipArchive::new(std::io::Cursor::new(&bytes))
            .expect("open")
            .by_index(1)
            .expect("entry")
            .header_start();
        (bytes, base)
    }

    fn package(bytes: &[u8], from: u64) -> Package {
        let end = &bytes[from as usize..];
        let sha = crate::model::manifest::hex(&Sha256::digest(end));
        Package {
            file: WINDOWS_X64.file,
            from,
            size: end.len() as u64,
            sha256: Box::leak(sha.into_boxed_str()),
            unpacked: 1000,
        }
    }

    #[test]
    fn each_computer_has_its_package() {
        assert_eq!(package_for("windows", false), Some(WINDOWS_X64));
        assert_eq!(package_for("windows", true), Some(WINDOWS_ARM));
        assert_eq!(package_for("macos", true), Some(MAC));
        assert_eq!(package_for("macos", false), Some(MAC));
        assert_eq!(package_for("linux", false), None);
        for p in [WINDOWS_X64, WINDOWS_ARM, MAC] {
            assert!(crate::net::allowed_url(&p.pinned().url));
        }
    }

    #[test]
    fn only_the_end_of_the_archive_is_fetched_and_a_cut_is_resumed() {
        let tmp = tempfile::tempdir().expect("tmp");
        let (bytes, base) = archive();
        let p = package(&bytes, base);
        let url = p.pinned().url;
        let mut server = FakeFetcher::default();
        server.files.insert(url.clone(), bytes);
        server.cut_after.lock().expect("lock").insert(url, 10);
        let cancel = AtomicBool::new(false);

        let e = install(tmp.path(), &p, &server, &cancel, &mut |_| {}).expect_err("cut");
        assert_eq!(e.code(), Some(ErrorCode::ChatDownloadFailed));
        assert!(runtime(tmp.path()).own_exe().is_none());

        let mut seen = Vec::new();
        install(tmp.path(), &p, &server, &cancel, &mut |n| seen.push(n)).expect("install");
        assert_eq!(seen.first(), Some(&10));
        assert_eq!(seen.last(), Some(&p.size));
        let asked: Vec<u64> = server
            .requests
            .lock()
            .expect("lock")
            .iter()
            .map(|r| r.1)
            .collect();
        assert_eq!(asked, [base, base + 10]);

        let version = tmp.path().join(VERSION);
        let library = std::fs::read(version.join("lib/ollama/ggml.dll")).expect("library");
        assert_eq!(library, b"library");
        assert!(!version.join("lib/ollama/cuda").exists());
        assert!(!tmp.path().join(STAGING).exists());
        assert_eq!(
            runtime(tmp.path()).own_exe(),
            Some(version.join(exe_name()))
        );
    }

    #[test]
    fn another_file_or_a_server_without_ranges_installs_nothing() {
        let tmp = tempfile::tempdir().expect("tmp");
        let (bytes, base) = archive();
        let mut p = package(&bytes, base);
        let mut server = FakeFetcher::default();
        server.files.insert(p.pinned().url, bytes);
        let cancel = AtomicBool::new(false);
        server.ignore_range = true;
        assert!(install(tmp.path(), &p, &server, &cancel, &mut |_| {}).is_err());
        server.ignore_range = false;
        p.sha256 = WINDOWS_X64.sha256;
        assert!(install(tmp.path(), &p, &server, &cancel, &mut |_| {}).is_err());
        assert!(runtime(tmp.path()).own_exe().is_none());
    }

    #[test]
    fn a_full_disk_is_said_before_the_download() {
        let tmp = tempfile::tempdir().expect("tmp");
        let e = check_space(tmp.path(), 0, u64::MAX / 4).expect_err("full");
        assert_eq!(e.code(), Some(ErrorCode::ChatNoSpace));
    }

    #[test]
    fn a_download_cut_while_it_is_noted_goes_on() {
        let tmp = tempfile::tempdir().expect("tmp");
        let blobs = tmp.path().join("models/blobs");
        std::fs::create_dir_all(&blobs).expect("blobs");
        let write = |name: &str, text: &str| std::fs::write(blobs.join(name), text).expect(name);
        let read = |name: &str| std::fs::read_to_string(blobs.join(name)).unwrap_or_default();
        // 250 MB: three parts, the second one emptied and the last one never written
        let whole = std::fs::File::create(blobs.join("sha256-a-partial")).expect("file");
        whole.set_len(250_000_000).expect("sparse");
        let first = r#"{"N":0,"Offset":0,"Size":100000000,"Completed":70000000}"#;
        write("sha256-a-partial-0", first);
        write("sha256-a-partial-1", "");
        // stopped before its first byte, and a finished file
        write("sha256-b-partial-0", "");
        write("sha256-c", "model");

        repair_downloads(tmp.path());
        assert_eq!(read("sha256-a-partial-0"), first);
        assert_eq!(
            read("sha256-a-partial-1"),
            r#"{"N":1,"Offset":100000000,"Size":100000000,"Completed":0}"#
        );
        assert_eq!(
            read("sha256-a-partial-2"),
            r#"{"N":2,"Offset":200000000,"Size":50000000,"Completed":0}"#
        );
        assert!(!blobs.join("sha256-b-partial-0").exists());
        assert_eq!(read("sha256-c"), "model");
        assert_eq!(downloaded(tmp.path()), 70_000_000);

        // parts of another shape: this file starts again
        write(
            "sha256-a-partial-1",
            r#"{"N":1,"Offset":5,"Size":5,"Completed":5}"#,
        );
        repair_downloads(tmp.path());
        assert!(!blobs.join("sha256-a-partial").exists());
        assert!(!blobs.join("sha256-a-partial-0").exists());
    }

    #[test]
    fn an_older_version_serves_until_the_new_one_replaces_it() {
        let tmp = tempfile::tempdir().expect("tmp");
        let add = |version: &str| {
            let dir = tmp.path().join(version);
            std::fs::create_dir_all(&dir).expect("dir");
            std::fs::write(dir.join(exe_name()), "").expect("exe");
        };
        add("0.1.0");
        std::fs::create_dir_all(tmp.path().join("models")).expect("models");
        let r = runtime(tmp.path());
        assert_eq!(r.own_exe(), Some(tmp.path().join("0.1.0").join(exe_name())));
        add(VERSION);
        assert_eq!(r.own_exe(), Some(tmp.path().join(VERSION).join(exe_name())));
        remove_old_versions(tmp.path());
        assert!(!tmp.path().join("0.1.0").exists());
        assert!(tmp.path().join("models").exists());
    }

    /// The real archives, when they are at hand: `IBIDEM_ENGINE_ARCHIVES=<folder>` holding the
    /// ends of the two Windows archives, under their names.
    #[test]
    fn the_real_archives_unpack() {
        let Some(dir) = std::env::var_os("IBIDEM_ENGINE_ARCHIVES").map(PathBuf::from) else {
            return;
        };
        for p in [WINDOWS_X64, WINDOWS_ARM] {
            let tmp = tempfile::tempdir().expect("tmp");
            let file = dir.join(p.file);
            let sha = crate::model::manifest::sha256_file(&file).expect("sha");
            assert_eq!(sha, p.sha256);
            unzip_end(&file, p.from, tmp.path()).expect("unzip");
            for name in ["ollama.exe", "lib/ollama/llama-server.exe"] {
                assert!(tmp.path().join(name).is_file(), "{} {name}", p.file);
            }
        }
    }

    /// The whole installation with the real download, on Windows and macOS, when asked:
    /// `IBIDEM_ENGINE_LIVE=1` (the workflow `Tests`).
    #[test]
    fn the_real_ollama_installs_answers_and_ends() {
        if std::env::var_os("IBIDEM_ENGINE_LIVE").is_none() {
            return;
        }
        let tmp = tempfile::tempdir().expect("tmp");
        let mut r = runtime(tmp.path());
        r.package = package_for(std::env::consts::OS, arm_processor());
        let cancel = AtomicBool::new(false);
        let mut done = 0;
        r.ensure(0, &cancel, &mut |n| done = n).expect("ensure");
        assert_eq!(Some(done), r.download_size());
        let version = ollama::version(r.client.as_ref()).expect("version");
        assert_eq!(version, VERSION);
        r.shutdown();
        assert!(!r.answers());
    }

    #[cfg(unix)]
    #[test]
    fn a_server_that_ends_at_once_is_reported() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().expect("tmp");
        let exe = tmp.path().join(VERSION).join(exe_name());
        std::fs::create_dir_all(exe.parent().expect("parent")).expect("dir");
        std::fs::write(&exe, "#!/bin/sh\nexit 3\n").expect("exe");
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).expect("mode");
        let r = runtime(tmp.path());
        let start = Instant::now();
        // cancelled, or seen as ended: never waits for the whole delay
        let cancel = AtomicBool::new(true);
        assert!(r.start(&cancel).is_err());
        assert!(start.elapsed() < Duration::from_secs(10));
        r.shutdown();
    }
}
