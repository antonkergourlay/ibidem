//! Native message of an app that starts while another process holds the data folder (spec
//! `2026-12-06-cli-complete-design.md`, section 4.7).
//!
//! The message is shown before any window exists, so no frontend renders it: its texts live
//! here, in English and French, and not in `docs/messages.md` (decision table of section 3).

use std::path::Path;

use chrono::{DateTime, Local, TimeZone};
use tauri::{AppHandle, Runtime};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};

use crate::cli::PROGRAM;
use crate::locale::{self, Lang};
use crate::settings;
use crate::state::instance::{LockOwner, OwnerKind};

/// Title and body of the busy message in `lang`, for the data folder `data_dir` held by `owner`
/// (`None` when the owner note is missing or unreadable).
pub fn busy_text(lang: Lang, data_dir: &Path, owner: Option<&LockOwner>) -> (String, String) {
    busy_text_at(lang, data_dir, owner, Local::now())
}

/// [`busy_text`] with the current local time `now` (which decides whether the start date of a
/// command line owner is worth naming).
fn busy_text_at(
    lang: Lang,
    data_dir: &Path,
    owner: Option<&LockOwner>,
    now: DateTime<Local>,
) -> (String, String) {
    let title = match lang {
        Lang::En => "Data folder in use",
        Lang::Fr => "Dossier de données en cours d’utilisation",
    };
    let body = match owner {
        Some(owner) if owner.kind == OwnerKind::CommandLine => command_line_text(lang, owner, now),
        // The app, or an unknown holder: the note of a killed process can be stale, so the text
        // stays generic.
        _ => {
            let path = data_dir.display();
            match lang {
                Lang::En => format!(
                    "Another Mbox Viewer process is using the data folder {path}. Close it, then \
                     open Mbox Viewer again."
                ),
                Lang::Fr => format!(
                    "Un autre processus Mbox Viewer utilise le dossier de données\u{a0}: {path}. \
                     Fermez-le, puis rouvrez Mbox Viewer."
                ),
            }
        }
    };
    (title.to_string(), body)
}

/// Body for a command line owner: the command, its process and its start time.
fn command_line_text(lang: Lang, owner: &LockOwner, now: DateTime<Local>) -> String {
    let command = match owner.command.as_deref() {
        Some(flag) if !flag.is_empty() => format!("{PROGRAM} {flag}"),
        _ => PROGRAM.to_string(),
    };
    let started = Local.timestamp_opt(owner.started_at, 0).single();
    let pid = owner.pid;
    match lang {
        Lang::En => {
            let when = match started {
                Some(t) if t.date_naive() == now.date_naive() => {
                    format!(", started at {}", t.format("%H:%M"))
                }
                Some(t) => format!(
                    ", started on {} at {}",
                    t.format("%Y-%m-%d"),
                    t.format("%H:%M")
                ),
                None => String::new(),
            };
            format!(
                "Mbox Viewer cannot open its data folder because the command “{command}” \
                 (process {pid}{when}) is using it. Wait for it to finish or stop it, then open \
                 Mbox Viewer again."
            )
        }
        Lang::Fr => {
            let when = match started {
                Some(t) if t.date_naive() == now.date_naive() => {
                    format!(", lancée à {}", t.format("%H:%M"))
                }
                Some(t) => format!(
                    ", lancée le {} à {}",
                    t.format("%d/%m/%Y"),
                    t.format("%H:%M")
                ),
                None => String::new(),
            };
            format!(
                "Mbox Viewer ne peut pas ouvrir son dossier de données, car la commande \
                 «\u{a0}{command}\u{a0}» (processus {pid}{when}) l’utilise. Attendez qu’elle se \
                 termine ou arrêtez-la, puis rouvrez Mbox Viewer."
            )
        }
    }
}

/// Shows the busy message without blocking the event loop, then exits with code 1 once the
/// user dismisses it. Called by the setup instead of creating the main window: nothing else is
/// loaded, migrated or cleaned.
pub fn show_and_exit<R: Runtime>(app: &AppHandle<R>, data_dir: &Path, owner: Option<&LockOwner>) {
    match owner {
        Some(owner) => log::warn!(
            "data folder {} in use by {:?} (process {}, command {:?}, started at {}, version {}): \
             not starting",
            data_dir.display(),
            owner.kind,
            owner.pid,
            owner.command,
            owner.started_at,
            owner.version
        ),
        None => log::warn!(
            "data folder {} in use by another process (no owner note): not starting",
            data_dir.display()
        ),
    }
    // Read only: the settings file belongs to the holder, it is never written here.
    let lang = locale::resolve(settings::load(data_dir).language, sys_locale::get_locale);
    let (title, body) = busy_text(lang, data_dir, owner);
    let handle = app.clone();
    app.dialog()
        .message(body)
        .title(title)
        .kind(MessageDialogKind::Warning)
        .show(move |_| handle.exit(1));
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use chrono::TimeZone;

    use super::*;
    use crate::state::instance::OwnerKind;

    fn data_dir() -> PathBuf {
        PathBuf::from("/data/com.mboxviewer.viewer")
    }

    fn command_owner(command: Option<&str>, started_at: i64) -> LockOwner {
        LockOwner {
            kind: OwnerKind::CommandLine,
            pid: 5151,
            command: command.map(str::to_string),
            started_at,
            version: "0.10.0".to_string(),
        }
    }

    fn app_owner() -> LockOwner {
        LockOwner {
            kind: OwnerKind::App,
            pid: 4242,
            command: None,
            started_at: chrono::Local::now().timestamp(),
            version: "0.10.0".to_string(),
        }
    }

    /// A fixed local instant (one clock read per test would still race with midnight).
    fn local(y: i32, mo: u32, d: u32, h: u32, mi: u32, s: u32) -> DateTime<Local> {
        Local
            .with_ymd_and_hms(y, mo, d, h, mi, s)
            .earliest()
            .expect("local time")
    }

    /// "Now" of the time-of-day tests: an afternoon, far from midnight.
    fn now() -> DateTime<Local> {
        local(2026, 12, 6, 14, 30, 0)
    }

    /// A start time earlier the same day as [`now`].
    fn earlier_today() -> i64 {
        now().timestamp() - 60
    }

    fn hh_mm(unix: i64) -> String {
        chrono::Local
            .timestamp_opt(unix, 0)
            .single()
            .expect("local time")
            .format("%H:%M")
            .to_string()
    }

    fn assert_no_em_dash(title: &str, body: &str) {
        assert!(!title.contains('\u{2014}'), "{title}");
        assert!(!body.contains('\u{2014}'), "{body}");
    }

    /// French typography: a non-breaking space (never an ordinary one) before `:` `;` `!` `?`
    /// and `»`, and after `«`.
    fn assert_french_typography(text: &str) {
        let chars: Vec<char> = text.chars().collect();
        for (i, c) in chars.iter().enumerate() {
            if matches!(c, ':' | ';' | '!' | '?' | '»') && i > 0 {
                assert!(
                    !chars[i - 1].is_ascii_whitespace(),
                    "ordinary space before {c:?} in {text:?}"
                );
            }
            if matches!(c, ';' | '!' | '?' | '»') {
                assert!(
                    i > 0 && matches!(chars[i - 1], '\u{a0}' | '\u{202f}'),
                    "no non-breaking space before {c:?} in {text:?}"
                );
            }
            if *c == '«' {
                assert!(
                    matches!(chars.get(i + 1), Some('\u{a0}' | '\u{202f}')),
                    "no non-breaking space after « in {text:?}"
                );
            }
        }
    }

    #[test]
    fn command_line_owner_in_english_names_the_command_the_process_and_the_time() {
        let started = earlier_today();
        let owner = command_owner(Some("--index"), started);
        let (title, body) = busy_text_at(Lang::En, &data_dir(), Some(&owner), now());
        assert_eq!(title, "Data folder in use");
        assert_eq!(
            body,
            format!(
                "Mbox Viewer cannot open its data folder because the command \
                 “mbox-viewer --index” (process 5151, started at {}) is using it. Wait for it \
                 to finish or stop it, then open Mbox Viewer again.",
                hh_mm(started)
            )
        );
        assert_no_em_dash(&title, &body);
    }

    #[test]
    fn command_line_owner_in_french_names_the_command_the_process_and_the_time() {
        let started = earlier_today();
        let owner = command_owner(Some("--reindex"), started);
        let (title, body) = busy_text_at(Lang::Fr, &data_dir(), Some(&owner), now());
        assert_eq!(title, "Dossier de données en cours d’utilisation");
        assert_eq!(
            body,
            format!(
                "Mbox Viewer ne peut pas ouvrir son dossier de données, car la commande \
                 «\u{a0}mbox-viewer --reindex\u{a0}» (processus 5151, lancée à {}) l’utilise. \
                 Attendez qu’elle se termine ou arrêtez-la, puis rouvrez Mbox Viewer.",
                hh_mm(started)
            )
        );
        assert_no_em_dash(&title, &body);
        assert_french_typography(&title);
        assert_french_typography(&body);
    }

    #[test]
    fn a_start_on_another_day_gives_the_date_too() {
        let started = now().timestamp() - 3 * 86_400;
        let date = chrono::Local
            .timestamp_opt(started, 0)
            .single()
            .expect("local time");
        let owner = command_owner(Some("--embed"), started);
        let (_, en) = busy_text_at(Lang::En, &data_dir(), Some(&owner), now());
        assert!(
            en.contains(&format!(
                "(process 5151, started on {} at {})",
                date.format("%Y-%m-%d"),
                date.format("%H:%M")
            )),
            "{en}"
        );
        let (_, fr) = busy_text_at(Lang::Fr, &data_dir(), Some(&owner), now());
        assert!(
            fr.contains(&format!(
                "(processus 5151, lancée le {} à {})",
                date.format("%d/%m/%Y"),
                date.format("%H:%M")
            )),
            "{fr}"
        );
        assert_french_typography(&fr);
    }

    /// Just after midnight, a start a minute before it is on another day.
    #[test]
    fn a_start_just_before_midnight_gives_the_date() {
        let started = local(2026, 12, 5, 23, 59, 0).timestamp();
        let owner = command_owner(Some("--index"), started);
        let (_, en) = busy_text_at(
            Lang::En,
            &data_dir(),
            Some(&owner),
            local(2026, 12, 6, 0, 0, 30),
        );
        assert!(
            en.contains("(process 5151, started on 2026-12-05 at 23:59)"),
            "{en}"
        );
        let (_, same_day) = busy_text_at(
            Lang::En,
            &data_dir(),
            Some(&owner),
            local(2026, 12, 5, 23, 59, 59),
        );
        assert!(
            same_day.contains("(process 5151, started at 23:59)"),
            "{same_day}"
        );
    }

    #[test]
    fn an_impossible_start_time_is_left_out() {
        let owner = command_owner(Some("--index"), i64::MAX);
        let (_, en) = busy_text(Lang::En, &data_dir(), Some(&owner));
        assert!(
            en.contains("“mbox-viewer --index” (process 5151) is using it."),
            "{en}"
        );
        let (_, fr) = busy_text(Lang::Fr, &data_dir(), Some(&owner));
        assert!(
            fr.contains("«\u{a0}mbox-viewer --index\u{a0}» (processus 5151) l’utilise."),
            "{fr}"
        );
    }

    #[test]
    fn a_command_line_owner_without_a_command_still_names_the_program() {
        let owner = command_owner(None, i64::MAX);
        let (_, en) = busy_text(Lang::En, &data_dir(), Some(&owner));
        assert!(
            en.contains("the command “mbox-viewer” (process 5151)"),
            "{en}"
        );
    }

    #[test]
    fn app_owner_gives_the_generic_text_with_the_folder() {
        let path = data_dir();
        let owner = app_owner();
        let (title, body) = busy_text(Lang::En, &path, Some(&owner));
        assert_eq!(title, "Data folder in use");
        assert_eq!(
            body,
            format!(
                "Another Mbox Viewer process is using the data folder {}. Close it, then open \
                 Mbox Viewer again.",
                path.display()
            )
        );
        assert_no_em_dash(&title, &body);
        let (title, body) = busy_text(Lang::Fr, &path, Some(&owner));
        assert_eq!(
            body,
            format!(
                "Un autre processus Mbox Viewer utilise le dossier de données\u{a0}: {}. \
                 Fermez-le, puis rouvrez Mbox Viewer.",
                path.display()
            )
        );
        assert!(body.contains("\u{a0}:"), "{body}");
        assert_no_em_dash(&title, &body);
        assert_french_typography(&body);
    }

    #[test]
    fn a_missing_or_garbage_note_gives_the_generic_text() {
        let path = data_dir();
        for lang in [Lang::En, Lang::Fr] {
            assert_eq!(
                busy_text(lang, &path, None),
                busy_text(lang, &path, Some(&app_owner()))
            );
        }
        let (_, body) = busy_text(Lang::En, &path, None);
        assert!(!body.contains("process 4242"), "{body}");
    }

    #[test]
    fn a_windows_path_keeps_its_drive_colon() {
        let path = PathBuf::from(r"C:\Users\me\AppData\Local\com.mboxviewer.viewer");
        let (_, body) = busy_text(Lang::Fr, &path, None);
        assert!(body.contains(&path.display().to_string()), "{body}");
        assert_french_typography(&body);
    }
}
