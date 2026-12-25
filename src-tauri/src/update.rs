//! Optional update check (spec `docs/superpowers/specs/2026-12-07-update-check-design.md`,
//! sections 5 and 6.2): reads the small `latest.json` file of the latest GitHub release through
//! [`crate::net`], compares its version with the running one, and decides (pure functions) when
//! to check at startup and when to tell the user. Built with the `gui` feature only.

use std::io::Read;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::error::AppError;
use crate::messages::ErrorCode;
use crate::net::{Fetcher, HttpsFetcher};
use crate::settings::UpdateSettings;

/// The file the release workflow uploads to every release; GitHub redirects this URL to the
/// asset of the latest release.
pub const LATEST_URL: &str =
    "https://github.com/baptgb/mbox-viewer/releases/latest/download/latest.json";

/// `User-Agent` of the request (no version, nothing that identifies the user).
pub const USER_AGENT: &str = "mbox-viewer-update-check";

/// Least time between two startup checks, in seconds (24 hours).
pub const CHECK_INTERVAL_SECS: i64 = 86_400;

/// Largest `latest.json` read, in bytes (the real file is under 200 bytes).
pub const BODY_CAP: usize = 64 * 1024;

/// Only release pages of this repository are opened by the app.
const RELEASE_URL_PREFIX: &str = "https://github.com/baptgb/mbox-viewer/";

/// Content of `latest.json` (spec section 5). Unknown fields are ignored, so the file can gain
/// fields without breaking older apps.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Latest {
    /// Version of the release (`"0.12.0"`).
    pub version: String,
    /// UTC date of the release, `YYYY-MM-DD`.
    pub date: String,
    /// Page of the release, always under [`RELEASE_URL_PREFIX`].
    pub url: String,
}

/// Result of a check, sent to the frontend.
#[derive(Debug, Clone, Serialize)]
pub struct UpdateCheck {
    /// Version of the running app.
    pub current: String,
    /// Version of the latest release.
    pub latest: String,
    /// Page of the latest release.
    pub url: String,
    /// `true` when `latest` is newer than `current`.
    pub newer: bool,
    /// Unix time (seconds) of the check.
    pub checked_at: i64,
}

/// `update_check_failed` with its `reason` (English, for the log).
fn failed(reason: impl Into<String>) -> AppError {
    AppError::coded(ErrorCode::UpdateCheckFailed, [("reason", reason.into())])
}

/// `MAJOR.MINOR.PATCH` made of digits only; anything else (a prefix, a suffix such as `-rc1`,
/// two or four numbers, a number over `u64`) is `None`.
pub fn parse_version(s: &str) -> Option<(u64, u64, u64)> {
    let mut numbers = s.split('.').map(|part| {
        if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        part.parse::<u64>().ok()
    });
    let version = (numbers.next()??, numbers.next()??, numbers.next()??);
    match numbers.next() {
        None => Some(version),
        Some(_) => None,
    }
}

/// `true` when both versions parse and `latest` is the greater one; a version that does not
/// parse is never newer.
pub fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_version(latest), parse_version(current)) {
        (Some(latest), Some(current)) => latest > current,
        _ => false,
    }
}

/// Reads `latest.json` at `url` through `fetcher` (redirects only to the allowlist of
/// [`crate::net`]), reads at most [`BODY_CAP`] bytes and parses it. Any failure (transport,
/// status other than 200, oversized or invalid body, release `url` outside the repository) is
/// `update_check_failed` with a `reason`.
pub fn fetch_latest(fetcher: &dyn Fetcher, url: &str) -> Result<Latest, AppError> {
    let cancel = AtomicBool::new(false);
    let fetched = fetcher
        .get(url, 0, &cancel)
        .map_err(|e| failed(e.to_string()))?;
    let mut body = Vec::new();
    fetched
        .body
        .take(BODY_CAP as u64 + 1)
        .read_to_end(&mut body)
        .map_err(|e| failed(format!("read failed: {e}")))?;
    if body.len() > BODY_CAP {
        return Err(failed(format!("body larger than {} KiB", BODY_CAP / 1024)));
    }
    let latest: Latest =
        serde_json::from_slice(&body).map_err(|e| failed(format!("invalid latest.json: {e}")))?;
    if !latest.url.starts_with(RELEASE_URL_PREFIX) {
        return Err(failed("release url outside the repository"));
    }
    Ok(latest)
}

/// Startup rule: the check is on and the last request is at least [`CHECK_INTERVAL_SECS`] old
/// (or never happened, or is dated in the future because the clock went back).
pub fn should_check(settings: &UpdateSettings, now: i64) -> bool {
    settings.check
        && settings
            .last_checked
            .is_none_or(|last| last > now || now.saturating_sub(last) >= CHECK_INTERVAL_SECS)
}

/// Announce rule: the latest version is newer and is not the one the user dismissed.
pub fn should_announce(settings: &UpdateSettings, check: &UpdateCheck) -> bool {
    check.newer && settings.skipped.as_deref() != Some(check.latest.as_str())
}

/// One check: reads [`LATEST_URL`] and compares its version with `current`. Touches no
/// setting: the caller stores `last_checked`.
pub fn run(fetcher: &dyn Fetcher, current: &str, now: i64) -> Result<UpdateCheck, AppError> {
    let latest = fetch_latest(fetcher, LATEST_URL)?;
    Ok(UpdateCheck {
        current: current.to_string(),
        newer: is_newer(&latest.version, current),
        latest: latest.version,
        url: latest.url,
        checked_at: now,
    })
}

/// Total time allowed for one check: DNS, every redirect and the body read.
pub const TOTAL_TIMEOUT: Duration = Duration::from_secs(10);

/// The real client of the check: [`USER_AGENT`], 5 second connect (and DNS) timeout, 10 second
/// read timeout, and [`TOTAL_TIMEOUT`] for the whole request.
pub fn https_fetcher() -> HttpsFetcher {
    HttpsFetcher::new(
        USER_AGENT,
        Duration::from_secs(5),
        Duration::from_secs(10),
        Some(TOTAL_TIMEOUT),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::FakeFetcher;

    const ASSET: &str = "https://objects.githubusercontent.com/latest.json";
    const VALID: &[u8] = br#"{"version":"0.12.0","date":"2026-12-09","url":"https://github.com/baptgb/mbox-viewer/releases/tag/v0.12.0","notes":"ignored"}"#;

    fn reason(err: &AppError) -> String {
        match err {
            AppError::Coded { code, params } => {
                assert_eq!(*code, ErrorCode::UpdateCheckFailed);
                params.get("reason").cloned().expect("reason")
            }
            other => panic!("not coded: {other:?}"),
        }
    }

    #[test]
    fn the_real_client_has_a_total_budget() {
        assert_eq!(
            https_fetcher().limits(),
            (Some(TOTAL_TIMEOUT), Some(Duration::from_secs(5)))
        );
    }

    #[test]
    fn versions_parse_and_compare() {
        assert_eq!(parse_version("0.11.2"), Some((0, 11, 2)));
        for bad in [
            "0.12",
            "0.12.0-rc1",
            "v0.12.0",
            "0.12.0.1",
            "",
            "a.b.c",
            "1..2",
            "+1.2.3",
            "99999999999999999999.0.0",
        ] {
            assert_eq!(parse_version(bad), None, "{bad}");
        }
        assert!(is_newer("0.11.10", "0.11.2"));
        assert!(is_newer("1.0.0", "0.99.99"));
        assert!(!is_newer("0.11.2", "0.11.2"));
        assert!(!is_newer("0.11.1", "0.11.2"));
        assert!(!is_newer("0.12.0-rc1", "0.11.2"));
        assert!(!is_newer("garbage", "0.11.2"));
        assert!(!is_newer("0.12.0", "0.0.0-mock"));
    }

    #[test]
    fn a_valid_file_after_a_redirect_is_parsed() {
        let fetcher = FakeFetcher::default()
            .with_answer(LATEST_URL, 302, &[("Location", ASSET)], b"")
            .with_answer(ASSET, 200, &[], VALID);
        let latest = fetch_latest(&fetcher, LATEST_URL).expect("latest");
        assert_eq!(latest.version, "0.12.0");
        assert_eq!(latest.date, "2026-12-09");
        assert_eq!(
            latest.url,
            "https://github.com/baptgb/mbox-viewer/releases/tag/v0.12.0"
        );
        assert_eq!(fetcher.requests.lock().expect("lock").len(), 2);
    }

    #[test]
    fn a_redirect_outside_github_is_refused() {
        let fetcher = FakeFetcher::default().with_answer(
            LATEST_URL,
            302,
            &[("Location", "https://example.com/latest.json")],
            b"",
        );
        let err = fetch_latest(&fetcher, LATEST_URL).expect_err("refused");
        assert!(reason(&err).contains("redirect"), "{err}");
        assert_eq!(fetcher.requests.lock().expect("lock").len(), 1);
    }

    #[test]
    fn a_release_url_outside_the_repository_is_refused() {
        for url in [
            "https://evil.test/x",
            "https://github.com/baptgb/mbox-viewer-evil/releases",
            "http://github.com/baptgb/mbox-viewer/releases",
        ] {
            let body = format!(r#"{{"version":"0.12.0","date":"2026-12-09","url":"{url}"}}"#);
            let fetcher = FakeFetcher::default().with_answer(LATEST_URL, 200, &[], body.as_bytes());
            let err = fetch_latest(&fetcher, LATEST_URL).expect_err(url);
            assert_eq!(reason(&err), "release url outside the repository");
            assert_eq!(err.kind(), "other");
            assert_eq!(
                err.to_string(),
                "The update check failed: release url outside the repository"
            );
        }
    }

    #[test]
    fn status_404_oversized_and_invalid_bodies_fail() {
        let gone = FakeFetcher::default().with_answer(LATEST_URL, 404, &[], b"");
        assert!(reason(&fetch_latest(&gone, LATEST_URL).expect_err("404")).contains("404"));

        let mut big = VALID.to_vec();
        big.resize(1024 * 1024, b' ');
        let oversized = FakeFetcher::default().with_answer(LATEST_URL, 200, &[], &big);
        assert!(reason(&fetch_latest(&oversized, LATEST_URL).expect_err("1 MiB")).contains("64"));

        // Exactly the cap is still read (the padding is JSON whitespace).
        let mut at_cap = VALID.to_vec();
        at_cap.resize(BODY_CAP, b' ');
        let fits = FakeFetcher::default().with_answer(LATEST_URL, 200, &[], &at_cap);
        assert!(fetch_latest(&fits, LATEST_URL).is_ok());

        for body in [&b"{"[..], b"", b"[]", br#"{"version":"0.12.0"}"#] {
            let invalid = FakeFetcher::default().with_answer(LATEST_URL, 200, &[], body);
            let err = fetch_latest(&invalid, LATEST_URL).expect_err("invalid");
            assert!(reason(&err).contains("invalid"), "{err}");
        }

        let broken = FakeFetcher::default().with_answer(LATEST_URL, 503, &[], b"");
        assert!(reason(&fetch_latest(&broken, LATEST_URL).expect_err("503")).contains("503"));
    }

    #[test]
    fn should_check_follows_the_setting_and_the_interval() {
        let now = 1_000_000;
        let off = UpdateSettings {
            check: false,
            skipped: None,
            last_checked: None,
        };
        assert!(!should_check(&off, now));
        let on = |last_checked| UpdateSettings {
            check: true,
            skipped: None,
            last_checked,
        };
        assert!(should_check(&on(None), now));
        assert!(!should_check(&on(Some(now - 100)), now));
        assert!(!should_check(&on(Some(now - CHECK_INTERVAL_SECS + 1)), now));
        assert!(should_check(&on(Some(now - CHECK_INTERVAL_SECS)), now));
        assert!(should_check(&on(Some(i64::MIN)), now));
        // A date in the future (the clock went back) does not stop the checks.
        assert!(should_check(&on(Some(now + 10)), now));
    }

    #[test]
    fn should_announce_skips_the_dismissed_version() {
        let check = |newer| UpdateCheck {
            current: "0.11.2".into(),
            latest: "0.12.0".into(),
            url: "https://github.com/baptgb/mbox-viewer/releases/tag/v0.12.0".into(),
            newer,
            checked_at: 1_000,
        };
        let skipped = |skipped: Option<&str>| UpdateSettings {
            check: true,
            skipped: skipped.map(str::to_string),
            last_checked: None,
        };
        assert!(!should_announce(&skipped(None), &check(false)));
        assert!(should_announce(&skipped(None), &check(true)));
        assert!(!should_announce(&skipped(Some("0.12.0")), &check(true)));
        assert!(should_announce(&skipped(Some("0.11.3")), &check(true)));
    }

    #[test]
    fn run_reports_newer_and_checked_at() {
        let fetcher = FakeFetcher::default().with_answer(LATEST_URL, 200, &[], VALID);
        let check = run(&fetcher, "0.11.2", 1_000).expect("check");
        assert!(check.newer);
        assert_eq!(check.current, "0.11.2");
        assert_eq!(check.latest, "0.12.0");
        assert_eq!(
            check.url,
            "https://github.com/baptgb/mbox-viewer/releases/tag/v0.12.0"
        );
        assert_eq!(check.checked_at, 1_000);
        assert!(!run(&fetcher, "0.12.0", 1_000).expect("same").newer);
        assert_eq!(
            fetcher.requests.lock().expect("lock")[0].0,
            "https://github.com/baptgb/mbox-viewer/releases/latest/download/latest.json"
        );
        assert_eq!(USER_AGENT, "mbox-viewer-update-check");
    }
}
