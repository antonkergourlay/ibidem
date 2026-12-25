//! Language of the native texts (menus, dialogs): single resolution point.
//!
//! The user setting (`settings::Language`) wins; `System` follows the OS locale with the same
//! rule as the frontend (`src/i18n.ts`): French if the preferred system language starts with
//! "fr", English otherwise. `sys-locale` reads the system preference (Windows:
//! `GetUserDefaultLocaleName`, macOS: `CFLocale`), unlike `LANG`, which is missing from
//! applications launched from Explorer or the Finder. `current` exists only in the desktop app
//! build (Cargo feature `gui`).

#[cfg(feature = "gui")]
use tauri::{AppHandle, Manager, Runtime};

use crate::settings::Language;
#[cfg(feature = "gui")]
use crate::state::AppState;

/// Resolved language of the native texts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Fr,
}

/// Language for `preference`; `system_locale` is only consulted for [`Language::System`].
pub fn resolve(preference: Language, system_locale: impl FnOnce() -> Option<String>) -> Lang {
    match preference {
        Language::En => Lang::En,
        Language::Fr => Lang::Fr,
        Language::System => {
            if is_french_locale(system_locale().as_deref()) {
                Lang::Fr
            } else {
                Lang::En
            }
        }
    }
}

/// Does the locale designate French (`fr`, `fr-FR`, `FR_ca`…)?
pub fn is_french_locale(locale: Option<&str>) -> bool {
    locale.is_some_and(|l| l.trim().to_ascii_lowercase().starts_with("fr"))
}

/// Current language of the native texts: settings of the [`AppState`] once it is registered,
/// system locale before that.
#[cfg(feature = "gui")]
pub fn current<R: Runtime>(app: &AppHandle<R>) -> Lang {
    let preference = app
        .try_state::<AppState>()
        .map(|state| state.settings().language)
        .unwrap_or_default();
    resolve(preference, sys_locale::get_locale)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_language_follows_frontend_rule() {
        assert!(is_french_locale(Some("fr-FR")));
        assert!(is_french_locale(Some("FR_ca")));
        assert!(is_french_locale(Some("fr")));
        assert!(!is_french_locale(Some("en-US")));
        assert!(!is_french_locale(Some("de-DE")));
        assert!(!is_french_locale(None));
    }

    #[test]
    fn setting_overrides_the_system_locale() {
        let fr_system = || Some("fr-FR".to_string());
        let en_system = || Some("en-US".to_string());
        assert_eq!(resolve(Language::System, fr_system), Lang::Fr);
        assert_eq!(resolve(Language::System, en_system), Lang::En);
        assert_eq!(resolve(Language::System, || None), Lang::En);
        assert_eq!(resolve(Language::En, fr_system), Lang::En);
        assert_eq!(resolve(Language::Fr, en_system), Lang::Fr);
    }

    #[test]
    fn explicit_language_does_not_read_the_system_locale() {
        let unreachable = || -> Option<String> { panic!("system locale read") };
        assert_eq!(resolve(Language::Fr, unreachable), Lang::Fr);
        assert_eq!(resolve(Language::En, unreachable), Lang::En);
    }
}
