//! The HTTP client of the app. **The only file that names the HTTP client (`ureq`)**: a test
//! fails the build if any other module does. Used by the one-time model download
//! (`model::install`, `dictation::install`), by the download of Ollama (`chat::runtime`), by the
//! optional update check (`update`) and, for this computer only, by the
//! chat ([`LoopbackClient`]).
//!
//! - HTTPS only, at most [`MAX_REDIRECTS`] redirects, each checked against [`allowed_url`]
//!   (Hugging Face for the model, GitHub's release hosts for the update check).
//!   The chat client is the exception: plain HTTP to `127.0.0.1` only.
//! - Redirects are followed by hand (the agent follows none), so every hop is checked.
//! - Proxy from the standard environment variables; the caller gives the `User-Agent`, the
//!   timeouts and an optional total budget for the whole request (every hop and the body
//!   included); no cookie, no authentication.

use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Most redirects followed for one request.
pub const MAX_REDIRECTS: usize = 5;

/// Failure of a request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FetchError {
    /// HTTP 404 or 410: the file is gone (for the model, the int8 copy may have disappeared;
    /// for the update check, no release carries `latest.json`).
    Gone(u16),
    /// Any other HTTP status outside 2xx.
    Status(u16),
    /// Redirect to a place outside the allowlist, or too many redirects.
    Redirect(String),
    /// Network, TLS or protocol failure.
    Network(String),
}

impl std::fmt::Display for FetchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FetchError::Gone(code) | FetchError::Status(code) => write!(f, "HTTP {code}"),
            FetchError::Redirect(why) => write!(f, "redirect refused: {why}"),
            FetchError::Network(why) => f.write_str(why),
        }
    }
}

/// Body of a successful request.
pub struct Fetched {
    /// `true` for a `206 Partial Content` answer to a range request.
    pub partial: bool,
    pub body: Box<dyn Read + Send>,
}

/// HTTP GET of an allowed URL, from byte `from` (0 = whole file). `cancel` is checked between
/// two redirects (a cancelled request ends with any error: the caller checks the flag). The real
/// implementation is [`HttpsFetcher`]; tests use an in-memory one.
pub trait Fetcher: Send + Sync {
    fn get(
        &self,
        url: &str,
        from: u64,
        cancel: &AtomicBool,
    ) -> std::result::Result<Fetched, FetchError>;
}

/// Hosts allowed by their exact name: GitHub's release download and the hosts its redirect
/// goes to.
const GITHUB_HOSTS: [&str; 3] = [
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
];

/// `true` for an HTTPS URL, without user information or explicit port, on `huggingface.co`, a
/// host ending in `.hf.co`, or one of GitHub's release hosts (exact names).
pub fn allowed_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains(['@', ':']) {
        return false;
    }
    let host = authority.to_ascii_lowercase();
    host == "huggingface.co"
        || GITHUB_HOSTS.contains(&host.as_str())
        || (host.ends_with(".hf.co")
            && host.len() > ".hf.co".len()
            && host
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.'))
}

/// Target of a redirect from `current`: absolute, or a path on the same origin.
fn redirect_target(current: &str, location: &str) -> Option<String> {
    if location.starts_with("https://") || location.starts_with("http://") {
        return Some(location.to_string());
    }
    if location.starts_with('/') && !location.starts_with("//") {
        let rest = current.strip_prefix("https://")?;
        let host = rest.split(['/', '?', '#']).next()?;
        return Some(format!("https://{host}{location}"));
    }
    None
}

/// One HTTP answer, before the redirect rules apply.
struct Answer {
    status: u16,
    /// Value of the `Location` header, when present and readable.
    location: Option<String>,
    body: Box<dyn Read + Send>,
}

/// The redirect loop shared by [`HttpsFetcher`] and the test fetcher: checks the cancel flag,
/// the deadline and [`allowed_url`] before each hop, sends it with `send`, follows at most
/// [`MAX_REDIRECTS`] redirects and maps the final status. With a `budget`, the deadline is
/// `budget` after the first call of `now`; `send` receives the time left (`None` without a
/// budget), which caps everything the hop does, the body read included.
fn follow(
    url: &str,
    cancel: &AtomicBool,
    budget: Option<Duration>,
    now: impl Fn() -> Instant,
    mut send: impl FnMut(&str, Option<Duration>) -> std::result::Result<Answer, FetchError>,
) -> std::result::Result<Fetched, FetchError> {
    let deadline = budget.map(|budget| now() + budget);
    let mut current = url.to_string();
    for _ in 0..=MAX_REDIRECTS {
        if cancel.load(Ordering::SeqCst) {
            return Err(FetchError::Network("cancelled".into()));
        }
        let left = deadline.map(|deadline| deadline.saturating_duration_since(now()));
        if left == Some(Duration::ZERO) {
            return Err(FetchError::Network("timed out".into()));
        }
        if !allowed_url(&current) {
            return Err(FetchError::Redirect(current));
        }
        let answer = send(&current, left)?;
        match answer.status {
            200 | 206 => {
                return Ok(Fetched {
                    partial: answer.status == 206,
                    body: answer.body,
                });
            }
            301 | 302 | 303 | 307 | 308 => {
                let location = answer
                    .location
                    .ok_or_else(|| FetchError::Redirect("no location".into()))?;
                current =
                    redirect_target(&current, &location).ok_or(FetchError::Redirect(location))?;
            }
            404 | 410 => return Err(FetchError::Gone(answer.status)),
            status => return Err(FetchError::Status(status)),
        }
    }
    Err(FetchError::Redirect("too many redirects".into()))
}

/// The real client: `ureq` over `rustls` with the Mozilla roots of `webpki-roots`.
pub struct HttpsFetcher {
    agent: ureq::Agent,
    /// Total time allowed for one [`Fetcher::get`], every hop and the body read included.
    budget: Option<Duration>,
}

impl HttpsFetcher {
    /// Client sending `user_agent`, with `connect` as the connect timeout and `read` as the
    /// timeout of the response headers and of each read of the body. With a `total` budget,
    /// one [`Fetcher::get`] (DNS, every hop and the body read) ends after `total` at the
    /// latest, and the DNS lookup is also bounded by `connect`; without one (the model
    /// download), only the per-phase timeouts apply.
    pub fn new(
        user_agent: &str,
        connect: Duration,
        read: Duration,
        total: Option<Duration>,
    ) -> Self {
        let config = ureq::Agent::config_builder()
            .https_only(true)
            .max_redirects(0)
            .http_status_as_error(false)
            .save_redirect_history(false)
            .proxy(ureq::Proxy::try_from_env())
            .timeout_resolve(total.map(|_| connect))
            .timeout_connect(Some(connect))
            .timeout_recv_response(Some(read))
            .timeout_per_read(Some(read))
            .user_agent(user_agent)
            .build();
        HttpsFetcher {
            agent: config.into(),
            budget: total,
        }
    }

    /// The total budget and the DNS timeout, for the tests of the callers.
    #[cfg(test)]
    pub(crate) fn limits(&self) -> (Option<Duration>, Option<Duration>) {
        (self.budget, self.agent.config().timeouts().resolve)
    }
}

impl Fetcher for HttpsFetcher {
    fn get(
        &self,
        url: &str,
        from: u64,
        cancel: &AtomicBool,
    ) -> std::result::Result<Fetched, FetchError> {
        follow(url, cancel, self.budget, Instant::now, |current, left| {
            let mut request = self.agent.get(current);
            if from > 0 {
                request = request.header("Range", format!("bytes={from}-"));
            }
            if let Some(left) = left {
                // Caps this hop end to end (DNS, connect, headers and body): what is left of
                // the budget when the hop starts.
                request = request.config().timeout_global(Some(left)).build();
            }
            let response = request
                .call()
                .map_err(|e| FetchError::Network(e.to_string()))?;
            let status = response.status().as_u16();
            let location = response
                .headers()
                .get("location")
                .and_then(|v| v.to_str().ok())
                .map(str::to_string);
            Ok(Answer {
                status,
                location,
                body: Box::new(response.into_body().into_with_config().reader()),
            })
        })
    }
}

/// Client of the Ollama server of THIS computer (chat). The host is not a parameter: every
/// request goes to `127.0.0.1` over plain HTTP, through no proxy and following no redirect, so
/// the mail given to the chat model cannot be sent to another machine by a setting.
#[cfg(feature = "gui")]
pub struct LoopbackClient {
    agent: ureq::Agent,
    port: std::sync::atomic::AtomicU16,
}

#[cfg(feature = "gui")]
impl LoopbackClient {
    /// `connect`: connect timeout. `first`: longest wait for the first byte of an answer (the
    /// model may have to be loaded and to read a long prompt first) and between two reads.
    pub fn new(port: u16, connect: Duration, first: Duration) -> Self {
        let config = ureq::Agent::config_builder()
            .https_only(false)
            .max_redirects(0)
            .http_status_as_error(false)
            .proxy(None)
            .timeout_connect(Some(connect))
            .timeout_recv_response(Some(first))
            .timeout_per_read(Some(first))
            .user_agent("ibidem")
            .build();
        LoopbackClient {
            agent: config.into(),
            port: port.into(),
        }
    }

    /// The next requests go to `port`; 0: to nobody (they fail at once).
    pub fn set_port(&self, port: u16) {
        self.port.store(port, Ordering::SeqCst);
    }

    /// GET (`body` = `None`) or JSON POST of `path`; the status and the body, whatever the status.
    pub fn send(
        &self,
        path: &str,
        body: Option<&[u8]>,
    ) -> std::result::Result<(u16, Box<dyn Read + Send>), FetchError> {
        let port = self.port.load(Ordering::SeqCst);
        if port == 0 {
            return Err(FetchError::Network("no server".into()));
        }
        let url = format!("http://127.0.0.1:{port}{path}");
        let response = match body {
            None => self.agent.get(&url).call(),
            Some(bytes) => self
                .agent
                .post(&url)
                .header("Content-Type", "application/json")
                .send(bytes),
        }
        .map_err(|e| FetchError::Network(e.to_string()))?;
        Ok((
            response.status().as_u16(),
            Box::new(response.into_body().into_with_config().reader()),
        ))
    }
}

/// A scripted answer of the [`FakeFetcher`]: status, headers (name, value), body.
#[cfg(test)]
pub(crate) type Scripted = (u16, Vec<(String, String)>, Vec<u8>);

/// In-memory server for the tests: per URL, a scripted answer (status, headers, body), or a
/// file served with `200` (`206` from a range request), or an error returned instead of an
/// answer. Requests go through the same redirect loop as [`HttpsFetcher`], on a fake clock that
/// moves by `hop_cost` per request. A URL with nothing configured answers `500`.
#[cfg(test)]
#[derive(Default)]
pub(crate) struct FakeFetcher {
    /// Scripted answers.
    pub(crate) answers: std::collections::HashMap<String, Scripted>,
    /// Bodies served with `200`, or `206` from byte `from` of a range request.
    pub(crate) files: std::collections::HashMap<String, Vec<u8>>,
    /// Error returned instead of an answer (checked first).
    pub(crate) errors: std::collections::HashMap<String, FetchError>,
    /// Serve the whole file with `200` even to a range request.
    pub(crate) ignore_range: bool,
    /// Bytes served before the body breaks (simulated network cut), per URL; used once.
    pub(crate) cut_after: std::sync::Mutex<std::collections::HashMap<String, usize>>,
    /// Every request sent (each redirect hop included): URL and `from`.
    pub(crate) requests: std::sync::Mutex<Vec<(String, u64)>>,
    /// Total budget of one `get`, as [`HttpsFetcher`] has.
    pub(crate) budget: Option<Duration>,
    /// Fake time spent by each request.
    pub(crate) hop_cost: Duration,
    /// Fake time elapsed since the fetcher was made.
    pub(crate) elapsed: std::sync::Mutex<Duration>,
    /// Time left given to each request (`None` without a budget).
    pub(crate) left: std::sync::Mutex<Vec<Option<Duration>>>,
}

#[cfg(test)]
impl FakeFetcher {
    /// Adds a scripted answer for `url`.
    pub(crate) fn with_answer(
        mut self,
        url: &str,
        status: u16,
        headers: &[(&str, &str)],
        body: &[u8],
    ) -> Self {
        let headers = headers
            .iter()
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect();
        self.answers
            .insert(url.to_string(), (status, headers, body.to_vec()));
        self
    }

    fn answer(&self, url: &str, from: u64) -> std::result::Result<Answer, FetchError> {
        self.requests
            .lock()
            .expect("lock")
            .push((url.to_string(), from));
        if let Some(e) = self.errors.get(url) {
            return Err(e.clone());
        }
        let (status, location, body) = if let Some((status, headers, body)) = self.answers.get(url)
        {
            let location = headers
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case("location"))
                .map(|(_, value)| value.clone());
            (*status, location, body.clone())
        } else if let Some(data) = self.files.get(url) {
            if from > 0 && !self.ignore_range {
                (206, None, data[from as usize..].to_vec())
            } else {
                (200, None, data.clone())
            }
        } else {
            return Ok(Answer {
                status: 500,
                location: None,
                body: Box::new(std::io::empty()),
            });
        };
        let body: Box<dyn Read + Send> = match self.cut_after.lock().expect("lock").remove(url) {
            Some(cut) => Box::new(Broken(std::io::Cursor::new(body[..cut].to_vec()))),
            None => Box::new(std::io::Cursor::new(body)),
        };
        Ok(Answer {
            status,
            location,
            body,
        })
    }
}

#[cfg(test)]
impl Fetcher for FakeFetcher {
    fn get(
        &self,
        url: &str,
        from: u64,
        cancel: &AtomicBool,
    ) -> std::result::Result<Fetched, FetchError> {
        let start = Instant::now();
        follow(
            url,
            cancel,
            self.budget,
            || start + *self.elapsed.lock().expect("lock"),
            |current, left| {
                self.left.lock().expect("lock").push(left);
                *self.elapsed.lock().expect("lock") += self.hop_cost;
                self.answer(current, from)
            },
        )
    }
}

/// Body that fails with "connection reset" once its bytes are read.
#[cfg(test)]
struct Broken(std::io::Cursor<Vec<u8>>);

#[cfg(test)]
impl Read for Broken {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match self.0.read(buf)? {
            0 => Err(std::io::Error::other("connection reset")),
            n => Ok(n),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    #[test]
    fn github_release_hosts_are_allowed() {
        for u in [
            "https://github.com/baptgb/mbox-viewer/releases/latest/download/latest.json",
            "https://objects.githubusercontent.com/x",
            "https://release-assets.githubusercontent.com/x",
            "https://huggingface.co/x",
            "https://cdn-lfs.hf.co/x",
        ] {
            assert!(allowed_url(u), "{u}");
        }
    }

    #[test]
    fn other_hosts_and_plain_http_are_refused() {
        for u in [
            "http://github.com/x",
            "https://gitlab.com/x",
            "https://github.com.evil.test/x",
            "https://user:pw@github.com/x",
            "https://evilgithub.com/x",
        ] {
            assert!(!allowed_url(u), "{u}");
        }
    }

    #[test]
    fn only_https_hugging_face_hosts_are_allowed() {
        for ok in [
            "https://huggingface.co/a/b",
            "https://us.aws.cdn.hf.co/x?y=1",
            "https://cas-bridge.xethub.hf.co/x",
        ] {
            assert!(allowed_url(ok), "{ok}");
        }
        for refused in [
            "http://huggingface.co/a",
            "https://huggingface.co.evil.example/a",
            "https://evil.example/huggingface.co",
            "https://user@huggingface.co/a",
            "https://huggingface.co:8443/a",
            "https://hf.co/a",
            "https://evil_host.hf.co/a",
            "ftp://huggingface.co/a",
            "https:///a",
        ] {
            assert!(!allowed_url(refused), "{refused}");
        }
        assert_eq!(
            redirect_target("https://huggingface.co/a/b", "/api/x").as_deref(),
            Some("https://huggingface.co/api/x")
        );
        assert_eq!(
            redirect_target("https://huggingface.co/a", "https://us.aws.cdn.hf.co/f").as_deref(),
            Some("https://us.aws.cdn.hf.co/f")
        );
        assert_eq!(
            redirect_target("https://huggingface.co/a", "//evil/x"),
            None
        );
        assert_eq!(
            redirect_target("https://huggingface.co/a", "relative"),
            None
        );
    }

    #[test]
    fn the_real_client_refuses_plain_http_without_any_connection() {
        let fetcher = HttpsFetcher::new(
            "Mbox-Viewer/test",
            Duration::from_secs(30),
            Duration::from_secs(60),
            Some(Duration::from_secs(10)),
        );
        let cancel = AtomicBool::new(false);
        assert!(matches!(
            fetcher.get("http://huggingface.co/x", 0, &cancel),
            Err(FetchError::Redirect(_))
        ));
        assert!(matches!(
            fetcher.get("https://example.com/x", 0, &cancel),
            Err(FetchError::Redirect(_))
        ));
        // A cancelled request stops before any connection.
        cancel.store(true, Ordering::SeqCst);
        assert!(fetcher.get("https://huggingface.co/x", 0, &cancel).is_err());
    }

    const LATEST: &str =
        "https://github.com/baptgb/mbox-viewer/releases/latest/download/latest.json";
    const ASSET: &str = "https://objects.githubusercontent.com/asset";

    fn body(fetched: Fetched) -> Vec<u8> {
        let mut out = Vec::new();
        let mut reader = fetched.body;
        reader.read_to_end(&mut out).expect("read");
        out
    }

    #[test]
    fn the_fake_follows_an_allowed_redirect() {
        let fetcher = FakeFetcher::default()
            .with_answer(LATEST, 302, &[("Location", ASSET)], b"")
            .with_answer(ASSET, 200, &[], b"{}");
        let cancel = AtomicBool::new(false);
        let fetched = fetcher.get(LATEST, 0, &cancel).expect("fetched");
        assert!(!fetched.partial);
        assert_eq!(body(fetched), b"{}");
        let requests = fetcher.requests.lock().expect("lock").clone();
        assert_eq!(
            requests,
            vec![(LATEST.to_string(), 0), (ASSET.to_string(), 0)]
        );
    }

    #[test]
    fn redirects_outside_the_allowlist_or_too_many_are_refused() {
        let cancel = AtomicBool::new(false);
        let outside = FakeFetcher::default().with_answer(
            LATEST,
            302,
            &[("location", "https://example.com/x")],
            b"",
        );
        assert_eq!(
            outside.get(LATEST, 0, &cancel).err(),
            Some(FetchError::Redirect("https://example.com/x".into()))
        );
        // Only the first request was sent.
        assert_eq!(outside.requests.lock().expect("lock").len(), 1);

        let no_location = FakeFetcher::default().with_answer(LATEST, 302, &[], b"");
        assert_eq!(
            no_location.get(LATEST, 0, &cancel).err(),
            Some(FetchError::Redirect("no location".into()))
        );

        let looping = FakeFetcher::default().with_answer(LATEST, 302, &[("Location", LATEST)], b"");
        assert_eq!(
            looping.get(LATEST, 0, &cancel).err(),
            Some(FetchError::Redirect("too many redirects".into()))
        );
        assert_eq!(
            looping.requests.lock().expect("lock").len(),
            MAX_REDIRECTS + 1
        );
    }

    #[test]
    fn the_total_budget_spans_every_hop() {
        let cancel = AtomicBool::new(false);
        // Each hop takes 4 s of a 10 s budget: the third hop gets 2 s, the fourth never starts.
        let looping = FakeFetcher {
            budget: Some(Duration::from_secs(10)),
            hop_cost: Duration::from_secs(4),
            ..FakeFetcher::default()
        }
        .with_answer(LATEST, 302, &[("Location", LATEST)], b"");
        assert_eq!(
            looping.get(LATEST, 0, &cancel).err(),
            Some(FetchError::Network("timed out".into()))
        );
        assert_eq!(
            *looping.left.lock().expect("lock"),
            [10, 6, 2].map(|s| Some(Duration::from_secs(s)))
        );

        // Without a budget, nothing is capped (the model download).
        let unbounded = FakeFetcher {
            hop_cost: Duration::from_secs(3600),
            ..FakeFetcher::default()
        }
        .with_answer(LATEST, 302, &[("Location", ASSET)], b"")
        .with_answer(ASSET, 200, &[], b"{}");
        assert_eq!(
            body(unbounded.get(LATEST, 0, &cancel).expect("fetched")),
            b"{}"
        );
        assert_eq!(*unbounded.left.lock().expect("lock"), [None, None]);
    }

    #[test]
    fn the_real_client_carries_its_limits() {
        let second = Duration::from_secs(1);
        let bounded = HttpsFetcher::new("t", 5 * second, 10 * second, Some(10 * second));
        assert_eq!(bounded.limits(), (Some(10 * second), Some(5 * second)));
        let unbounded = HttpsFetcher::new("t", 30 * second, 60 * second, None);
        assert_eq!(unbounded.limits(), (None, None));
    }

    #[test]
    fn the_fake_maps_statuses_ranges_and_cuts() {
        let cancel = AtomicBool::new(false);
        let mut fetcher = FakeFetcher::default()
            .with_answer(LATEST, 404, &[], b"")
            .with_answer(ASSET, 503, &[], b"");
        fetcher
            .files
            .insert("https://huggingface.co/f".into(), b"abcdef".to_vec());
        assert_eq!(
            fetcher.get(LATEST, 0, &cancel).err(),
            Some(FetchError::Gone(404))
        );
        assert_eq!(
            fetcher.get(ASSET, 0, &cancel).err(),
            Some(FetchError::Status(503))
        );
        assert_eq!(
            fetcher.get("https://huggingface.co/none", 0, &cancel).err(),
            Some(FetchError::Status(500))
        );
        let ranged = fetcher
            .get("https://huggingface.co/f", 2, &cancel)
            .expect("range");
        assert!(ranged.partial);
        assert_eq!(body(ranged), b"cdef");
        fetcher
            .cut_after
            .lock()
            .expect("lock")
            .insert("https://huggingface.co/f".into(), 3);
        let mut cut = fetcher
            .get("https://huggingface.co/f", 0, &cancel)
            .expect("cut")
            .body;
        let mut out = Vec::new();
        assert!(cut.read_to_end(&mut out).is_err());
        assert_eq!(out, b"abc");
        // The cut is used once.
        assert_eq!(
            body(
                fetcher
                    .get("https://huggingface.co/f", 0, &cancel)
                    .expect("whole")
            ),
            b"abcdef"
        );
        fetcher.ignore_range = true;
        let whole = fetcher
            .get("https://huggingface.co/f", 2, &cancel)
            .expect("ignored");
        assert!(!whole.partial);
        assert_eq!(body(whole), b"abcdef");
    }

    /// The single HTTP client: no module but this one names it.
    #[test]
    fn no_other_module_uses_the_http_client() {
        let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut stack = vec![src.clone()];
        let mut offenders = Vec::new();
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).expect("read_dir").flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().is_some_and(|e| e == "rs")
                    && path != src.join("net.rs")
                    && std::fs::read_to_string(&path)
                        .expect("read")
                        .contains(concat!("ure", "q::"))
                {
                    offenders.push(path);
                }
            }
        }
        assert!(offenders.is_empty(), "{offenders:?}");
    }
}
