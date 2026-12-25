//! Free disk space checks around an extraction (v0.8).
//!
//! Contract:
//! - [`available_space`]: space available to the user on the volume holding a path, through
//!   `fs4` (`statvfs` on Unix, `GetDiskFreeSpaceExW` on Windows; `fs4` is already compiled for
//!   tantivy's memory-mapped directory).
//! - [`check_fits`]: an extraction of `expected` bytes fits when `expected` plus a 5 percent
//!   margin ([`with_margin`]) is at most the available space; otherwise `not_enough_disk_space`
//!   (params `needed` = expected size with the margin, `available`, plain digits). The margin
//!   also covers the index built after the extraction (it stores no message body: well under
//!   5 percent of the mbox size).
//! - [`Reservations`]: the space promised to the extractions in progress of one app. Every check
//!   ([`check_before`], [`DiskGuard`]) counts the space reserved by the other extractions as
//!   used, so two extractions running at the same time never both count on the same free space.
//! - [`DiskGuard`]: started with [`DiskGuard::start`], which reserves the space of the extraction
//!   and checks it against the free space; the reservation shrinks as bytes are written and is
//!   released when the guard is dropped. While writing, the free space is read again every
//!   [`CHECK_EVERY`] bytes; the extraction stops with the same error when what is left does not
//!   cover the rest of the expected size plus 5 percent of the size reached so far. Past the
//!   expected size (a gzip trailer or a compressed size that understates the content), the
//!   extraction may go on only while at least [`OVERRUN_RESERVE`] (or 5 percent of the size
//!   reached, when larger) stays free after the next write. A free space that cannot be read
//!   never blocks.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::error::{AppError, Result};
use crate::messages::ErrorCode;

/// Bytes written between two readings of the free space by [`DiskGuard`].
pub const CHECK_EVERY: u64 = 16 * 1024 * 1024;

/// Free space kept once an extraction writes more than its expected size.
pub const OVERRUN_RESERVE: u64 = 1024 * 1024 * 1024;
/// Bytes past the expected size still checked like the expected size (line breaks added between
/// joined parts).
const OVERRUN_SLACK: u64 = 64 * 1024;

/// Reads the space available on the volume of a path (injected in tests).
pub type FreeSpaceProbe = Arc<dyn Fn(&Path) -> std::io::Result<u64> + Send + Sync>;

/// Space available to the user on the volume holding `path` (an existing path).
pub fn available_space(path: &Path) -> std::io::Result<u64> {
    fs4::available_space(path)
}

/// The real probe ([`available_space`]).
pub fn system_probe() -> FreeSpaceProbe {
    Arc::new(available_space)
}

/// `bytes` plus a 5 percent margin (rounded up, saturating).
pub fn with_margin(bytes: u64) -> u64 {
    bytes.saturating_add(bytes.div_ceil(20))
}

/// `not_enough_disk_space` error.
pub fn not_enough_space(needed: u64, available: u64) -> AppError {
    AppError::coded(
        ErrorCode::NotEnoughDiskSpace,
        [
            ("needed", needed.to_string()),
            ("available", available.to_string()),
        ],
    )
}

/// `Ok` when `expected` bytes (plus the margin) fit in `available`.
pub fn check_fits(expected: u64, available: u64) -> Result<()> {
    let needed = with_margin(expected);
    if needed > available {
        Err(not_enough_space(needed, available))
    } else {
        Ok(())
    }
}

/// Space promised to the extractions in progress, shared by the jobs of one app (see the module
/// contract).
#[derive(Debug, Clone, Default)]
pub struct Reservations(Arc<AtomicU64>);

impl Reservations {
    /// Bytes reserved by every extraction in progress.
    pub fn total(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }

    fn add(&self, n: u64) {
        self.update(|v| v.saturating_add(n));
    }

    fn release(&self, n: u64) {
        self.update(|v| v.saturating_sub(n));
    }

    /// Applies `f` atomically (compare and swap loop).
    fn update(&self, f: impl Fn(u64) -> u64) {
        let mut current = self.0.load(Ordering::SeqCst);
        loop {
            match self.0.compare_exchange_weak(
                current,
                f(current),
                Ordering::SeqCst,
                Ordering::SeqCst,
            ) {
                Ok(_) => return,
                Err(actual) => current = actual,
            }
        }
    }
}

/// Checks before an extraction that `expected` bytes fit on the volume of `dir`, besides the
/// space `reservations` promised to the extractions in progress (a free space that cannot be
/// read does not block).
pub fn check_before(
    probe: &FreeSpaceProbe,
    dir: &Path,
    expected: u64,
    reservations: &Reservations,
) -> Result<()> {
    match probe(dir) {
        Ok(available) => check_fits(expected, available.saturating_sub(reservations.total())),
        Err(e) => {
            log::warn!("free space of {} unknown ({e}): not checked", dir.display());
            Ok(())
        }
    }
}

/// Free space check made while an extraction writes (see the module contract).
pub struct DiskGuard {
    probe: FreeSpaceProbe,
    dir: PathBuf,
    expected: u64,
    written: u64,
    next_check: u64,
    reservations: Reservations,
    /// Part of `reservations` held by this extraction.
    held: u64,
}

impl DiskGuard {
    /// Guard of an extraction of about `expected` bytes into the volume of `dir`, alone (no
    /// other extraction reserves space).
    pub fn new(probe: FreeSpaceProbe, dir: &Path, expected: u64) -> Self {
        Self::reserve(probe, dir, expected, Reservations::default())
    }

    /// Reserves the space of an extraction of about `expected` bytes into the volume of `dir`
    /// and checks that it fits besides the other reservations (`not_enough_disk_space`
    /// otherwise, nothing left reserved).
    pub fn start(
        probe: FreeSpaceProbe,
        dir: &Path,
        expected: u64,
        reservations: &Reservations,
    ) -> Result<Self> {
        let guard = Self::reserve(probe, dir, expected, reservations.clone());
        match (guard.probe)(&guard.dir) {
            Ok(available) => check_fits(expected, available.saturating_sub(guard.others()))?,
            Err(e) => log::warn!("free space of {} unknown ({e}): not checked", dir.display()),
        }
        Ok(guard)
    }

    fn reserve(
        probe: FreeSpaceProbe,
        dir: &Path,
        expected: u64,
        reservations: Reservations,
    ) -> Self {
        let held = with_margin(expected);
        reservations.add(held);
        DiskGuard {
            probe,
            dir: dir.to_path_buf(),
            expected,
            written: 0,
            next_check: 0,
            reservations,
            held,
        }
    }

    /// Space reserved by the other extractions in progress.
    fn others(&self) -> u64 {
        self.reservations.total().saturating_sub(self.held)
    }

    /// Bytes recorded so far.
    pub fn written(&self) -> u64 {
        self.written
    }

    /// Expected total: the announced size, or the size reached when it is larger.
    pub fn expected(&self) -> u64 {
        self.expected.max(self.written)
    }

    /// To call before writing `n` more bytes: reads the free space when a check is due.
    pub fn before_write(&mut self, n: usize) -> Result<()> {
        let after = self.written.saturating_add(n as u64);
        if after >= self.next_check {
            self.next_check = after.saturating_add(CHECK_EVERY);
            match (self.probe)(&self.dir) {
                Ok(available) => {
                    let available = available.saturating_sub(self.others());
                    let total = self.expected.max(after);
                    let needed = if after > self.expected.saturating_add(OVERRUN_SLACK) {
                        // Past the announced size: nothing bounds the rest, keep a reserve.
                        (n as u64).saturating_add(OVERRUN_RESERVE.max(after.div_ceil(20)))
                    } else {
                        let rest = total.saturating_sub(self.written);
                        rest.saturating_add(after.div_ceil(20))
                    };
                    if needed > available {
                        return Err(not_enough_space(
                            with_margin(total).max(self.written.saturating_add(needed)),
                            available,
                        ));
                    }
                }
                Err(e) => log::warn!("free space of {} unknown: {e}", self.dir.display()),
            }
        }
        Ok(())
    }

    /// Records `n` bytes written (now taken from the free space: released from the reservation).
    pub fn after_write(&mut self, n: usize) {
        self.written = self.written.saturating_add(n as u64);
        let release = self.held.min(n as u64);
        self.held -= release;
        self.reservations.release(release);
    }

    /// Error for a write that failed: `not_enough_disk_space` when the disk is full, the I/O
    /// error otherwise.
    pub fn write_error(&self, e: std::io::Error) -> AppError {
        if e.kind() == std::io::ErrorKind::StorageFull {
            let available = (self.probe)(&self.dir).unwrap_or(0);
            not_enough_space(with_margin(self.expected()), available)
        } else {
            AppError::Io(e)
        }
    }
}

impl std::fmt::Debug for DiskGuard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DiskGuard")
            .field("dir", &self.dir)
            .field("expected", &self.expected)
            .field("written", &self.written)
            .field("held", &self.held)
            .finish_non_exhaustive()
    }
}

impl Drop for DiskGuard {
    fn drop(&mut self) {
        self.reservations.release(self.held);
        self.held = 0;
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    fn fixed(available: u64) -> FreeSpaceProbe {
        Arc::new(move |_| Ok(available))
    }

    fn code_and_params(e: &AppError) -> (String, Vec<(String, String)>) {
        match e {
            AppError::Coded { code, params, .. } => (
                code.as_str().to_string(),
                params.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
            ),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn margin_is_five_percent_rounded_up() {
        assert_eq!(with_margin(0), 0);
        assert_eq!(with_margin(1), 2);
        assert_eq!(with_margin(100), 105);
        assert_eq!(with_margin(u64::MAX), u64::MAX);
    }

    #[test]
    fn check_fits_refuses_without_the_margin() {
        assert!(check_fits(100, 105).is_ok());
        let e = check_fits(100, 104).expect_err("too small");
        assert_eq!(
            code_and_params(&e),
            (
                "not_enough_disk_space".to_string(),
                vec![
                    ("available".to_string(), "104".to_string()),
                    ("needed".to_string(), "105".to_string())
                ]
            )
        );
    }

    #[test]
    fn check_before_ignores_an_unreadable_free_space() {
        let failing: FreeSpaceProbe = Arc::new(|_| Err(std::io::Error::other("no statvfs")));
        let none = Reservations::default();
        assert!(check_before(&failing, Path::new("/"), u64::MAX, &none).is_ok());
        assert!(check_before(&fixed(10), Path::new("/"), 100, &none).is_err());
    }

    #[test]
    fn real_probe_reads_the_temporary_folder() {
        let dir = tempfile::tempdir().expect("tempdir");
        assert!(available_space(dir.path()).expect("free space") > 0);
    }

    #[test]
    fn guard_checks_every_interval_and_stops_when_the_disk_fills() {
        let calls = Arc::new(Mutex::new(0u32));
        let free = Arc::new(Mutex::new(OVERRUN_RESERVE + 10 * CHECK_EVERY));
        let probe: FreeSpaceProbe = {
            let (calls, free) = (Arc::clone(&calls), Arc::clone(&free));
            Arc::new(move |_| {
                *calls.lock().expect("lock") += 1;
                Ok(*free.lock().expect("lock"))
            })
        };
        // Announced size understated: 1 KiB.
        let mut guard = DiskGuard::new(probe, Path::new("/x"), 1024);
        let chunk = 1024 * 1024;
        for _ in 0..17 {
            guard.before_write(chunk).expect("room left");
            guard.after_write(chunk);
            *free.lock().expect("lock") -= chunk as u64;
        }
        // First write, then once per CHECK_EVERY.
        assert_eq!(*calls.lock().expect("lock"), 2);
        assert_eq!(guard.expected(), 17 * chunk as u64);
        *free.lock().expect("lock") = chunk as u64;
        let mut stopped = None;
        for _ in 0..32 {
            if let Err(e) = guard.before_write(chunk) {
                stopped = Some(e);
                break;
            }
            guard.after_write(chunk);
        }
        let (code, params) = code_and_params(&stopped.expect("stopped"));
        assert_eq!(code, "not_enough_disk_space");
        assert!(params.contains(&("available".to_string(), chunk.to_string())));
    }

    #[test]
    fn past_the_expected_size_a_reserve_stays_free() {
        // A 1,000-byte announced size on a volume with 10 MiB + the reserve free: the
        // extraction stops near the reserve instead of filling the volume.
        let free = Arc::new(Mutex::new(OVERRUN_RESERVE + 10 * 1024 * 1024));
        let probe: FreeSpaceProbe = {
            let free = Arc::clone(&free);
            Arc::new(move |_| Ok(*free.lock().expect("lock")))
        };
        let mut guard = DiskGuard::new(probe, Path::new("/x"), 1000);
        let chunk = 256 * 1024;
        let mut written = 0u64;
        let error = loop {
            match guard.before_write(chunk) {
                Ok(()) => {
                    guard.after_write(chunk);
                    written += chunk as u64;
                    *free.lock().expect("lock") -= chunk as u64;
                }
                Err(e) => break e,
            }
            assert!(written < 64 * 1024 * 1024, "never stopped");
        };
        assert_eq!(code_and_params(&error).0, "not_enough_disk_space");
        // Read every CHECK_EVERY bytes: the reserve is kept within one interval.
        assert!(*free.lock().expect("lock") + CHECK_EVERY >= OVERRUN_RESERVE);
        assert!(written <= 10 * 1024 * 1024 + CHECK_EVERY);
    }

    #[test]
    fn reservations_of_other_extractions_count_as_used() {
        let reservations = Reservations::default();
        let first =
            DiskGuard::start(fixed(1000), Path::new("/x"), 600, &reservations).expect("first fits");
        assert_eq!(reservations.total(), with_margin(600));
        // 1000 free, 630 promised to the first one: 370 left.
        let e = DiskGuard::start(fixed(1000), Path::new("/x"), 600, &reservations)
            .expect_err("second does not fit");
        assert!(
            code_and_params(&e)
                .1
                .contains(&("available".to_string(), "370".to_string()))
        );
        assert_eq!(reservations.total(), with_margin(600));
        assert!(check_before(&fixed(1000), Path::new("/x"), 600, &reservations).is_err());
        let mut first = first;
        first.before_write(100).expect("room");
        first.after_write(100);
        assert_eq!(reservations.total(), with_margin(600) - 100);
        drop(first);
        assert_eq!(reservations.total(), 0);
        assert!(check_before(&fixed(1000), Path::new("/x"), 600, &reservations).is_ok());
    }

    #[test]
    fn storage_full_becomes_not_enough_disk_space() {
        let guard = DiskGuard::new(fixed(7), Path::new("/x"), 100);
        let e = guard.write_error(std::io::Error::from(std::io::ErrorKind::StorageFull));
        assert_eq!(code_and_params(&e).0, "not_enough_disk_space");
        let e = guard.write_error(std::io::Error::other("broken pipe"));
        assert!(matches!(e, AppError::Io(_)));
    }
}
