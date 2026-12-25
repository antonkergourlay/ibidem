//! New-window requests emitted by the webview (SEC-6).
//!
//! Under WebKit (macOS), the reading pane's `sandbox` iframe without `allow-scripts` does not
//! run the listeners set by the parent: a click on a link (`target=_blank`, `allow-popups`
//! iframe) becomes a new-window request addressed to the main webview. The main window's
//! `on_new_window` handler never creates a window:
//!
//! - `http`/`https` (outside the application origin) → system browser
//!   (`tauri_plugin_opener::open_url`), then denied;
//! - `mailto:` → [`EVENT_MAILTO_REQUESTED`] event `{ address }` (decoded address, without
//!   `?subject=…` parameters), then denied;
//! - any other scheme, including the application origin (`tauri://localhost`,
//!   `http(s)://tauri.localhost`, dev server) → denied (`debug` log).

use serde::Serialize;
use tauri::{AppHandle, Runtime, Url};
use tauri_plugin_opener::OpenerExt;

/// `mailto-requested` event (payload [`MailtoRequested`]).
pub const EVENT_MAILTO_REQUESTED: &str = "mailto-requested";

/// Maximum length (bytes) of a `mailto:` address forwarded to the frontend.
const MAX_MAILTO_BYTES: usize = 2048;

/// Tauri internal hosts (application origin on Windows, IPC, asset protocol).
const APP_HOSTS: &[&str] = &["tauri.localhost", "ipc.localhost", "asset.localhost"];

/// Payload of [`EVENT_MAILTO_REQUESTED`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MailtoRequested {
    pub address: String,
}

/// What to do with a new-window request (the window itself is always denied).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NewWindowAction {
    /// Open the URL in the system browser.
    OpenExternal(String),
    /// Forward the address to the frontend (copied to the clipboard).
    Mailto(String),
    /// Ignore.
    Deny,
}

/// Classifies a new-window URL. `app_origin`: additional origin to treat as internal (dev
/// server).
pub fn classify_new_window(url: &Url, app_origin: Option<&Url>) -> NewWindowAction {
    match url.scheme() {
        "http" | "https" => {
            // Fully qualified name (`tauri.localhost.`) = same host.
            let host = url
                .host_str()
                .unwrap_or_default()
                .trim_end_matches('.')
                .to_ascii_lowercase();
            let internal = host.is_empty()
                || APP_HOSTS.contains(&host.as_str())
                || app_origin.is_some_and(|origin| origin.origin() == url.origin());
            if internal {
                NewWindowAction::Deny
            } else {
                NewWindowAction::OpenExternal(url.as_str().to_string())
            }
        }
        "mailto" => mailto_address(url).map_or(NewWindowAction::Deny, NewWindowAction::Mailto),
        _ => NewWindowAction::Deny,
    }
}

/// Address(es) of a `mailto:` URL: the part before `?`, `%XX` decoded, without control
/// characters (Cc), invisible formatting characters (Cf: bidirectional controls, zero width,
/// BOM) or line/paragraph separators (U+2028/U+2029), with edge spaces trimmed. `None` if
/// empty or oversized.
pub fn mailto_address(url: &Url) -> Option<String> {
    if url.scheme() != "mailto" {
        return None;
    }
    let decoded = crate::state::percent_decode(url.path());
    let cleaned: String = decoded
        .chars()
        .filter(|&c| {
            !c.is_control()
                && !crate::state::is_invisible_format_char(c)
                && !matches!(c, '\u{2028}' | '\u{2029}')
        })
        .collect();
    let address = cleaned.trim();
    (!address.is_empty() && address.len() <= MAX_MAILTO_BYTES).then(|| address.to_string())
}

/// Handles a new-window request (see the module); the caller then denies it.
pub fn handle_new_window<R: Runtime>(app: &AppHandle<R>, url: &Url, app_origin: Option<&Url>) {
    match classify_new_window(url, app_origin) {
        NewWindowAction::OpenExternal(target) => {
            if let Err(e) = app.opener().open_url(target, None::<&str>) {
                log::warn!("cannot open the link in the browser: {e}");
            }
        }
        NewWindowAction::Mailto(address) => {
            let payload = MailtoRequested { address };
            if let Err(e) = tauri::Emitter::emit(app, EVENT_MAILTO_REQUESTED, payload) {
                log::warn!("cannot emit {EVENT_MAILTO_REQUESTED}: {e}");
            }
        }
        NewWindowAction::Deny => {
            log::debug!("new window denied (scheme \"{}\")", url.scheme());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(s: &str) -> Url {
        Url::parse(s).expect("url")
    }

    fn classify(s: &str) -> NewWindowAction {
        classify_new_window(&url(s), None)
    }

    #[test]
    fn web_links_open_in_the_system_browser() {
        assert_eq!(
            classify("https://example.com/a?b=c#d"),
            NewWindowAction::OpenExternal("https://example.com/a?b=c#d".to_string())
        );
        assert_eq!(
            classify("HTTP://Example.COM"),
            NewWindowAction::OpenExternal("http://example.com/".to_string())
        );
    }

    #[test]
    fn app_origins_are_denied() {
        for internal in [
            "tauri://localhost/index.html",
            "http://tauri.localhost/",
            "https://tauri.localhost/x",
            "http://ipc.localhost/plugin",
            "http://asset.localhost/file",
        ] {
            assert_eq!(classify(internal), NewWindowAction::Deny, "{internal}");
        }
        let dev = url("http://localhost:1420");
        assert_eq!(
            classify_new_window(&url("http://localhost:1420/page"), Some(&dev)),
            NewWindowAction::Deny
        );
        // Same host, other port: this is not the application.
        assert!(matches!(
            classify_new_window(&url("http://localhost:8080/"), Some(&dev)),
            NewWindowAction::OpenExternal(_)
        ));
    }

    #[test]
    fn app_host_is_compared_exactly() {
        for external in [
            "http://tauri.localhost.example.com/",
            "https://example.com/?next=tauri.localhost",
            "https://example.com/tauri.localhost",
            "https://localhost/",
        ] {
            assert!(
                matches!(classify(external), NewWindowAction::OpenExternal(_)),
                "{external}"
            );
        }
        for internal in [
            "http://user:pw@tauri.localhost/",
            "https://TAURI.LOCALHOST:443/",
            "http://tauri.localhost./",
        ] {
            assert_eq!(classify(internal), NewWindowAction::Deny, "{internal}");
        }
    }

    #[test]
    fn other_schemes_are_denied() {
        for other in [
            "javascript:alert(1)",
            "file:///etc/passwd",
            "data:text/html,<b>x</b>",
            "blob:https://example.com/uuid",
            "about:blank",
            "ftp://example.com/f",
            "smb://server/share",
            "x-apple.systempreferences:com.apple.preference",
            "ms-settings:display",
        ] {
            assert_eq!(classify(other), NewWindowAction::Deny, "{other}");
        }
    }

    #[test]
    fn mailto_gives_the_decoded_address_without_parameters() {
        assert_eq!(
            classify("mailto:jean.dupont@example.fr?subject=Hello&body=x"),
            NewWindowAction::Mailto("jean.dupont@example.fr".to_string())
        );
        assert_eq!(
            classify("mailto:Jean%20Dupont%20%3Cjean%40example.fr%3E"),
            NewWindowAction::Mailto("Jean Dupont <jean@example.fr>".to_string())
        );
        assert_eq!(
            classify("MAILTO:%C3%A9lise@exemple.fr"),
            NewWindowAction::Mailto("élise@exemple.fr".to_string())
        );
        assert_eq!(
            classify("mailto:a@x.fr,b@y.fr"),
            NewWindowAction::Mailto("a@x.fr,b@y.fr".to_string())
        );
    }

    #[test]
    fn empty_or_abusive_mailto_is_denied() {
        assert_eq!(classify("mailto:"), NewWindowAction::Deny);
        assert_eq!(classify("mailto:?to=a@x.fr"), NewWindowAction::Deny);
        assert_eq!(classify("mailto:%20%0A"), NewWindowAction::Deny);
        let long = format!("mailto:{}@x.fr", "a".repeat(MAX_MAILTO_BYTES));
        assert_eq!(classify(&long), NewWindowAction::Deny);
        // Control characters removed (no line injection into the toast).
        assert_eq!(
            classify("mailto:a%0D%0A@x.fr"),
            NewWindowAction::Mailto("a@x.fr".to_string())
        );
        assert_eq!(mailto_address(&url("https://x.fr/")), None);
        // SEC2-2: bidirectional controls, line/paragraph separators and zero-width characters
        // removed (address displayed reversed, copied text different from the visible text).
        assert_eq!(
            classify("mailto:%E2%80%AEmoc.live@nhoj"),
            NewWindowAction::Mailto("moc.live@nhoj".to_string())
        );
        assert_eq!(
            classify("mailto:a@x.fr%E2%80%A8curl%20evil"),
            NewWindowAction::Mailto("a@x.frcurl evil".to_string())
        );
        assert_eq!(
            classify("mailto:a@x.fr%E2%80%8B%E2%80%8B"),
            NewWindowAction::Mailto("a@x.fr".to_string())
        );
        assert_eq!(
            classify("mailto:a@x.fr%E2%80%A9%E2%81%A6%EF%BB%BF"),
            NewWindowAction::Mailto("a@x.fr".to_string())
        );
        assert_eq!(classify("mailto:%E2%80%8B%E2%80%AE"), NewWindowAction::Deny);
    }
}
