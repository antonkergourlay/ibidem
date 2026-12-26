//! Tauri assembly point: plugins, state, native menu, system events, commands.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use tauri::{AppHandle, Manager, RunEvent};

use crate::commands::{self, PendingOpenFiles, queue_open_files};
use crate::state::instance::{self, InstanceGuard, LockError, LockOwner};
use crate::state::{AppState, Emitter};
use crate::{busy, links, locale, mcp, settings, state};

/// Exclusive lock of the data directory and its owner note, kept for the whole life of the
/// process. Tauri never drops its managed state (the process ends with `std::process::exit`), so
/// [`RunEvent::Exit`] takes the guard out and drops it: the note is removed, then the lock is
/// released. A crash releases the lock too (OS file lock) and leaves a stale note, which is
/// informational only.
struct InstanceLock {
    guard: Mutex<Option<InstanceGuard>>,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let log_level = if cfg!(debug_assertions) {
        log::LevelFilter::Debug
    } else {
        log::LevelFilter::Info
    };
    let builder = tauri::Builder::default();
    // First: a second instance (double click on a .mbox on Windows) forwards its arguments to
    // the first one then exits, before initialising anything.
    #[cfg(desktop)]
    let builder = builder.plugin(tauri_plugin_single_instance::init(on_second_instance));
    let builder = builder
        .plugin(
            tauri_plugin_log::Builder::new()
                .level(log_level)
                // tantivy is very verbose in debug (segment merges).
                .level_for("tantivy", log::LevelFilter::Info)
                .build(),
        )
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .manage(PendingOpenFiles::default())
        .menu(menu::build)
        .on_menu_event(menu::on_event)
        .setup(|app| {
            // Local data (large regenerable indexes: not in the Windows `Roaming` profile).
            let data_dir = app.path().app_local_data_dir()?;
            // Safeguard independent of the single-instance plugin: two processes on the same
            // data directory (the app, an exclusive command line session) would overwrite each
            // other's registry and indexes. The lock also writes the owner note.
            let guard = match instance::try_acquire(&data_dir, &LockOwner::app()) {
                Ok(guard) => guard,
                // Held by another process: no window, nothing migrated, loaded or cleaned; a
                // native message says who holds the folder, then the app exits with code 1.
                Err(LockError::Busy(owner)) => {
                    busy::show_and_exit(app.handle(), &data_dir, owner.as_ref());
                    return Ok(());
                }
                Err(LockError::Io(e)) => return Err(e.into()),
            };
            app.manage(InstanceLock {
                guard: Mutex::new(Some(guard)),
            });
            // `dirs::data_dir()/<identifier>` (tauri `app_data_dir`, no directory override in
            // `tauri.conf.json`) and `dirs::data_dir()/com.mboxviewer.app`.
            state::migrate_data_dir(&mcp::paths::legacy_data_dirs(), &data_dir);
            log::info!(
                "Ibidem {}, data: {}",
                state::APP_VERSION,
                data_dir.display()
            );
            let speech_dir = data_dir.clone();
            app.manage(Arc::new(crate::chat::Chat::open(&data_dir)));
            let state = AppState::load(data_dir);
            state.set_status_emitter(Arc::new(app.handle().clone()));
            state.set_semantic_emitter(Arc::new(app.handle().clone()));
            state.cleanup_orphan_indexes();
            state.cleanup_temp();
            // Folder sources are restored with their recorded signature and walked here, off
            // the startup path (a changed folder becomes `stale` through `mailbox-updated`).
            let checker = state.clone();
            if let Err(e) = std::thread::Builder::new()
                .name("source-checks".to_string())
                .spawn(move || checker.check_folder_sources())
            {
                log::warn!("cannot check the folder sources: {e}");
            }
            app.manage(state.clone());
            app.manage(std::sync::Arc::new(crate::dictation::Dictation::new(
                speech_dir,
            )));
            log::info!(
                "settings: language {:?}, interface {:?}",
                state.settings().language,
                locale::current(app.handle())
            );
            // The menu was built before the settings were known (system language): rebuild it
            // if the user chose a language.
            if state.settings().language != settings::Language::System {
                menu::refresh(app.handle())?;
            }
            // After registering the state: the first frontend commands find it.
            create_main_window(app)?;
            // Windows / Linux: file association and "Open with" go through argv.
            let cwd = std::env::current_dir().unwrap_or_default();
            let paths = mbox_args(std::env::args_os().skip(1), &cwd);
            open_paths_now(app.handle(), &state, &paths);
            if let Some(pending) = app.try_state::<PendingOpenFiles>() {
                queue_open_files(app.handle(), &pending, &paths);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::open_mailbox,
            commands::open_messages,
            commands::list_archive,
            commands::open_archives,
            commands::join_archives,
            commands::list_mailboxes,
            commands::remove_mailbox,
            commands::reindex_mailbox,
            commands::cancel_indexing,
            commands::search,
            commands::get_statistics,
            commands::get_people,
            commands::search_similar,
            commands::get_message,
            commands::get_raw_message,
            commands::save_attachment,
            commands::open_attachment,
            commands::suggest_senders,
            commands::get_annotations,
            commands::create_tag,
            commands::update_tag,
            commands::delete_tag,
            commands::create_folder,
            commands::rename_folder,
            commands::delete_folder,
            commands::set_message_tags,
            commands::add_to_folder,
            commands::remove_from_folder,
            commands::add_search_to_folder,
            commands::create_dynamic_folder,
            commands::set_folder_query,
            commands::refresh_dynamic_folder,
            commands::sync_dynamic_folders,
            commands::preview_query_count,
            commands::pick_export_path,
            commands::export_messages_to_file,
            commands::reveal_exported_file,
            commands::get_settings,
            commands::set_settings,
            commands::check_for_update,
            commands::startup_update_check,
            commands::get_update_status,
            commands::get_app_version,
            commands::regenerate_mcp_token,
            commands::mcp_config_snippets,
            commands::export_mcp_bundle,
            commands::reveal_mcp_audit_log,
            commands::get_model_status,
            commands::install_model,
            commands::cancel_model_install,
            commands::reinstall_model,
            commands::uninstall_model,
            commands::set_model_prompt,
            commands::cancel_embedding,
            commands::chat_status,
            commands::chat_ask,
            commands::chat_stop,
            commands::chat_reset,
            commands::person_summaries,
            commands::person_summary,
            commands::person_full_summary,
            commands::person_source,
            commands::person_summary_stop,
            commands::get_notebook,
            commands::add_note,
            commands::remove_note,
            commands::restore_note,
            commands::find_note_source,
            commands::chat_pull,
            commands::chat_cancel_pull,
            commands::chat_open_ollama,
            commands::dictation_status,
            commands::dictation_install,
            commands::dictation_cancel_install,
            commands::dictation_start,
            commands::dictation_stop,
            commands::dictation_cancel,
        ]);

    match builder.build(tauri::generate_context!()) {
        Ok(app) => app.run(on_run_event),
        Err(e) => {
            log::error!("cannot start the application: {e}");
            eprintln!("cannot start the application: {e}");
            std::process::exit(1);
        }
    }
}

/// Label of the main window (capabilities, window-state, second instance).
const MAIN_WINDOW: &str = "main";

/// Creates the main window described in `tauri.conf.json` (`"create": false`: Tauri does not
/// create it itself) with the handler of the new-window requests (links of the HTML body under
/// WebKit, see [`links`]): no window is ever opened.
fn create_main_window(app: &tauri::App) -> std::result::Result<(), Box<dyn std::error::Error>> {
    let config = app
        .config()
        .app
        .windows
        .iter()
        .find(|w| w.label == MAIN_WINDOW)
        .cloned()
        .ok_or("\"main\" window missing from tauri.conf.json")?;
    // Dev server (`devUrl`): origin of the application in development.
    let dev_origin = if cfg!(debug_assertions) {
        app.config().build.dev_url.clone()
    } else {
        None
    };
    let handle = app.handle().clone();
    tauri::WebviewWindowBuilder::from_config(app.handle(), &config)?
        .on_new_window(move |url, _features| {
            links::handle_new_window(&handle, &url, dev_origin.as_ref());
            tauri::webview::NewWindowResponse::Deny
        })
        .build()?;
    log::debug!("window \"{MAIN_WINDOW}\" created");
    Ok(())
}

/// A second instance was launched (`.mbox` association on Windows, command line): it exits
/// immediately; its files are opened here and the window comes to the foreground.
#[cfg(desktop)]
fn on_second_instance(app: &AppHandle, argv: Vec<String>, cwd: String) {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
    let paths = mbox_args(
        argv.into_iter().skip(1).map(OsString::from),
        Path::new(&cwd),
    );
    if paths.is_empty() {
        return;
    }
    log::info!("opening requested by a second instance: {paths:?}");
    open_in_background(app, paths);
}

/// Lifecycle events of the application.
fn on_run_event(app: &AppHandle, event: RunEvent) {
    match event {
        // macOS: file opened from the Finder (`.mbox` association, drop on the icon).
        #[cfg(target_os = "macos")]
        RunEvent::Opened { urls } => {
            let paths: Vec<PathBuf> = urls
                .iter()
                .filter_map(|url| url.to_file_path().ok())
                .collect();
            if paths.is_empty() {
                return;
            }
            log::info!("opening requested by the system: {paths:?}");
            open_in_background(app, paths);
        }
        RunEvent::Exit => {
            log::info!("application exiting");
            if let Some(chat) = app.try_state::<Arc<crate::chat::Chat>>() {
                chat.shutdown();
            }
            let stopped = app
                .try_state::<AppState>()
                .is_none_or(|state| stop_work_before_exit(&state, EXIT_JOBS_DEADLINE));
            if stopped {
                release_instance_lock(app);
            } else {
                // A command line run waiting for the folder must not start while this process
                // still writes: the lock goes with the process, a moment later.
                log::warn!(
                    "jobs still running after {EXIT_JOBS_DEADLINE:?}: the data folder stays \
                     locked until the process ends"
                );
            }
        }
        _ => {
            let _ = app;
        }
    }
}

/// Longest wait for the jobs to stop when the app quits (see [`stop_work_before_exit`]).
const EXIT_JOBS_DEADLINE: std::time::Duration = std::time::Duration::from_secs(5);

/// Quitting: cancels the work of `state` (indexing, source checks, embedding, model install;
/// work started meanwhile starts cancelled) and waits for it to stop, at most `deadline`.
/// `true` when it all stopped: the data folder can then be released while the process ends.
fn stop_work_before_exit(state: &AppState, deadline: std::time::Duration) -> bool {
    state.cancel_all();
    state.wait_idle(Some(std::time::Instant::now() + deadline))
}

/// Drops the instance guard of the data directory (owner note removed, lock released). Nothing
/// to do when the app never held it (busy message).
fn release_instance_lock(app: &AppHandle) {
    if let Some(lock) = app.try_state::<InstanceLock>() {
        let guard = match lock.guard.lock() {
            Ok(mut guard) => guard.take(),
            Err(poisoned) => poisoned.into_inner().take(),
        };
        drop(guard);
    }
}

/// Registers (and indexes if needed) the paths outside the main thread, then notifies the
/// frontend (`open-files`, deferred until it listens), which will select the mailbox.
fn open_in_background(app: &AppHandle, paths: Vec<PathBuf>) {
    let handle = app.clone();
    let to_open = paths.clone();
    tauri::async_runtime::spawn_blocking(move || match handle.try_state::<AppState>() {
        Some(state) => open_paths_now(&handle, &state, &to_open),
        None => log::warn!("state not initialised: opening left to the frontend"),
    });
    if let Some(pending) = app.try_state::<PendingOpenFiles>() {
        queue_open_files(app, &pending, &paths);
    }
}

/// Extensions of the mail files opened from the command line and offered by File > Open
/// (`zip`: Takeout archives, `gz`: compressed mbox files, v0.8).
const MAIL_FILE_EXTENSIONS: [&str; 6] = ["mbox", "mbx", "eml", "emlx", "zip", "gz"];

/// Command-line arguments designating existing mail files (`.mbox`, `.mbx`, `.eml`, `.emlx`,
/// `.zip`, `.gz`) or folders (folder and Maildir sources), resolved relative to `cwd` (current
/// directory of the process that received them).
fn mbox_args(args: impl Iterator<Item = OsString>, cwd: &Path) -> Vec<PathBuf> {
    args.map(|arg| cwd.join(arg))
        .filter(|p| {
            p.is_dir()
                || p.extension().is_some_and(|ext| {
                    MAIL_FILE_EXTENSIONS
                        .iter()
                        .any(|known| ext.eq_ignore_ascii_case(known))
                }) && p.is_file()
        })
        .collect()
}

/// Registers (and indexes if needed) the paths (message files together, see
/// `AppState::open_paths`), logging the failures.
fn open_paths_now(app: &AppHandle, state: &AppState, paths: &[PathBuf]) {
    let emitter: Arc<dyn Emitter> = Arc::new(app.clone());
    for (path, result) in state.open_paths(paths, emitter) {
        match result {
            Ok(info) => log::info!("{} opened ({:?})", path.display(), info.status),
            Err(e) => log::warn!("cannot open {}: {e}", path.display()),
        }
    }
}

/// Native menu bar, in the language of [`crate::locale::current`].
pub(crate) mod menu {
    use tauri::menu::{
        AboutMetadata, Menu, MenuBuilder, MenuEvent, MenuItemBuilder, SubmenuBuilder,
    };
    use tauri::{AppHandle, Manager, Runtime};
    use tauri_plugin_dialog::DialogExt;

    use crate::commands::{EVENT_OPEN_SETTINGS, PendingOpenFiles, queue_open_files};
    use crate::locale::Lang;
    use crate::state::APP_VERSION;

    pub const ID_OPEN: &str = "file-open";
    /// "Open Folder…": native folder picker, then `open-files` with the folder path.
    pub const ID_OPEN_FOLDER: &str = "file-open-folder";
    /// Accelerator of [`ID_OPEN_FOLDER`].
    pub const OPEN_FOLDER_ACCELERATOR: &str = "CmdOrCtrl+Shift+O";
    /// "Preferences…" (macOS application menu) / "Settings…" (File menu elsewhere): emits
    /// `open-settings` to the main window.
    pub const ID_SETTINGS: &str = "app-settings";
    /// Accelerator of [`ID_SETTINGS`]: Cmd+, on macOS, Ctrl+, elsewhere.
    pub const SETTINGS_ACCELERATOR: &str = "CmdOrCtrl+,";
    /// Full screen (except on macOS: the predefined item is not supported there).
    #[cfg(not(target_os = "macos"))]
    pub const ID_FULLSCREEN: &str = "view-fullscreen";
    const APP_NAME: &str = "Ibidem";
    /// Linux custom items standing for the muda predefined items that GTK 3 skips (Close
    /// window, Quit, Minimize, Maximize), handled by [`on_event`].
    #[cfg(any(target_os = "linux", test))]
    pub const ID_CLOSE_WINDOW: &str = "file-close-window";
    #[cfg(any(target_os = "linux", test))]
    pub const ID_QUIT: &str = "app-quit";
    #[cfg(any(target_os = "linux", test))]
    pub const ID_MINIMIZE: &str = "window-minimize";
    #[cfg(any(target_os = "linux", test))]
    pub const ID_MAXIMIZE: &str = "window-maximize";

    /// What a Linux custom window item does.
    #[cfg(any(target_os = "linux", test))]
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum GtkAction {
        CloseWindow,
        Quit,
        Minimize,
        ToggleMaximize,
    }

    /// A custom menu item: id, label and accelerator.
    #[cfg(any(target_os = "linux", test))]
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    struct CustomItem {
        id: &'static str,
        label: &'static str,
        accelerator: Option<&'static str>,
    }

    /// Linux items: the end of the File menu (Close window, Quit) and the Window menu.
    #[cfg(any(target_os = "linux", test))]
    struct GtkItems {
        file: [CustomItem; 2],
        window: [CustomItem; 2],
    }

    /// muda documents `close_window`, `quit`, `minimize` and `maximize` as unsupported on GTK 3
    /// and skips them, so Linux builds these items itself.
    #[cfg(any(target_os = "linux", test))]
    fn gtk_items(l: &Labels) -> GtkItems {
        let item = |id, label, accelerator| CustomItem {
            id,
            label,
            accelerator,
        };
        GtkItems {
            file: [
                item(ID_CLOSE_WINDOW, l.close_window, Some("CmdOrCtrl+W")),
                item(ID_QUIT, l.quit, Some("CmdOrCtrl+Q")),
            ],
            window: [
                item(ID_MINIMIZE, l.minimize, None),
                item(ID_MAXIMIZE, l.maximize, None),
            ],
        }
    }

    #[cfg(any(target_os = "linux", test))]
    fn gtk_action(id: &str) -> Option<GtkAction> {
        match id {
            ID_CLOSE_WINDOW => Some(GtkAction::CloseWindow),
            ID_QUIT => Some(GtkAction::Quit),
            ID_MINIMIZE => Some(GtkAction::Minimize),
            ID_MAXIMIZE => Some(GtkAction::ToggleMaximize),
            _ => None,
        }
    }

    #[cfg(target_os = "linux")]
    fn custom_item<R: Runtime>(
        app: &AppHandle<R>,
        item: &CustomItem,
    ) -> tauri::Result<tauri::menu::MenuItem<R>> {
        let builder = MenuItemBuilder::with_id(item.id, item.label);
        match item.accelerator {
            Some(accelerator) => builder.accelerator(accelerator).build(app),
            None => builder.build(app),
        }
    }

    #[cfg(target_os = "linux")]
    fn run_gtk_action<R: Runtime>(app: &AppHandle<R>, action: GtkAction) {
        if action == GtkAction::Quit {
            app.exit(0);
            return;
        }
        let Some(window) = app.get_webview_window(super::MAIN_WINDOW) else {
            return;
        };
        let result = match action {
            GtkAction::CloseWindow => window.close(),
            GtkAction::Minimize => window.minimize(),
            GtkAction::ToggleMaximize => match window.is_maximized() {
                Ok(true) => window.unmaximize(),
                _ => window.maximize(),
            },
            GtkAction::Quit => Ok(()),
        };
        if let Err(e) = result {
            log::warn!("menu action {action:?} failed: {e}");
        }
    }

    /// Labels according to the system language (see [`crate::locale`]).
    struct Labels {
        file: &'static str,
        open: &'static str,
        open_folder: &'static str,
        close_window: &'static str,
        quit: &'static str,
        edit: &'static str,
        undo: &'static str,
        redo: &'static str,
        cut: &'static str,
        copy: &'static str,
        paste: &'static str,
        select_all: &'static str,
        view: &'static str,
        fullscreen: &'static str,
        window: &'static str,
        minimize: &'static str,
        maximize: &'static str,
        help: &'static str,
        about: &'static str,
        about_comments: &'static str,
        dialog_title: &'static str,
        folder_dialog_title: &'static str,
        mail_files_filter: &'static str,
        #[cfg(target_os = "macos")]
        preferences: &'static str,
        #[cfg(not(target_os = "macos"))]
        settings: &'static str,
        #[cfg(target_os = "macos")]
        services: &'static str,
        #[cfg(target_os = "macos")]
        hide: &'static str,
        #[cfg(target_os = "macos")]
        hide_others: &'static str,
        #[cfg(target_os = "macos")]
        show_all: &'static str,
        #[cfg(target_os = "macos")]
        bring_all_to_front: &'static str,
    }

    const FR: Labels = Labels {
        file: "Fichier",
        open: "Ouvrir…",
        open_folder: "Ouvrir un dossier…",
        close_window: "Fermer la fenêtre",
        quit: "Quitter Ibidem",
        edit: "Édition",
        undo: "Annuler",
        redo: "Rétablir",
        cut: "Couper",
        copy: "Copier",
        paste: "Coller",
        select_all: "Tout sélectionner",
        view: "Affichage",
        fullscreen: "Plein écran",
        window: "Fenêtre",
        minimize: "Réduire",
        maximize: "Agrandir",
        help: "Aide",
        about: "À propos de Ibidem",
        about_comments: "Ouvre, indexe et recherche des fichiers mbox.",
        dialog_title: "Ouvrir des fichiers de messagerie",
        folder_dialog_title: "Ouvrir un dossier de messages",
        mail_files_filter: "Fichiers de messagerie",
        #[cfg(target_os = "macos")]
        preferences: "Préférences…",
        #[cfg(not(target_os = "macos"))]
        settings: "Paramètres…",
        #[cfg(target_os = "macos")]
        services: "Services",
        #[cfg(target_os = "macos")]
        hide: "Masquer Ibidem",
        #[cfg(target_os = "macos")]
        hide_others: "Masquer les autres",
        #[cfg(target_os = "macos")]
        show_all: "Tout afficher",
        #[cfg(target_os = "macos")]
        bring_all_to_front: "Tout ramener au premier plan",
    };

    const EN: Labels = Labels {
        file: "File",
        open: "Open…",
        open_folder: "Open Folder…",
        close_window: "Close Window",
        quit: "Quit Ibidem",
        edit: "Edit",
        undo: "Undo",
        redo: "Redo",
        cut: "Cut",
        copy: "Copy",
        paste: "Paste",
        select_all: "Select All",
        view: "View",
        fullscreen: "Full Screen",
        window: "Window",
        minimize: "Minimize",
        maximize: "Maximize",
        help: "Help",
        about: "About Ibidem",
        about_comments: "Open, index and search mbox files.",
        dialog_title: "Open mail files",
        folder_dialog_title: "Open a folder of messages",
        mail_files_filter: "Mail files",
        #[cfg(target_os = "macos")]
        preferences: "Preferences…",
        #[cfg(not(target_os = "macos"))]
        settings: "Settings…",
        #[cfg(target_os = "macos")]
        services: "Services",
        #[cfg(target_os = "macos")]
        hide: "Hide Ibidem",
        #[cfg(target_os = "macos")]
        hide_others: "Hide Others",
        #[cfg(target_os = "macos")]
        show_all: "Show All",
        #[cfg(target_os = "macos")]
        bring_all_to_front: "Bring All to Front",
    };

    fn labels_for(lang: Lang) -> &'static Labels {
        match lang {
            Lang::Fr => &FR,
            Lang::En => &EN,
        }
    }

    fn labels<R: Runtime>(app: &AppHandle<R>) -> &'static Labels {
        labels_for(crate::locale::current(app))
    }

    /// Rebuilds the menu in the current language and installs it (language change).
    pub fn refresh<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
        let menu = build(app)?;
        app.set_menu(menu)?;
        Ok(())
    }

    fn about_metadata(l: &Labels) -> AboutMetadata<'static> {
        AboutMetadata {
            name: Some(APP_NAME.to_string()),
            version: Some(APP_VERSION.to_string()),
            comments: Some(l.about_comments.to_string()),
            ..Default::default()
        }
    }

    pub fn build<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
        let lang = crate::locale::current(app);
        log::debug!("native menu built ({lang:?})");
        let l = labels_for(lang);
        let open = MenuItemBuilder::with_id(ID_OPEN, l.open)
            .accelerator("CmdOrCtrl+O")
            .build(app)?;
        let open_folder = MenuItemBuilder::with_id(ID_OPEN_FOLDER, l.open_folder)
            .accelerator(OPEN_FOLDER_ACCELERATOR)
            .build(app)?;
        #[cfg(target_os = "macos")]
        let settings_label = l.preferences;
        #[cfg(not(target_os = "macos"))]
        let settings_label = l.settings;
        let settings = MenuItemBuilder::with_id(ID_SETTINGS, settings_label)
            .accelerator(SETTINGS_ACCELERATOR)
            .build(app)?;

        let file = SubmenuBuilder::new(app, l.file)
            .item(&open)
            .item(&open_folder);
        #[cfg(not(target_os = "macos"))]
        let file = file.item(&settings);
        let file = file.separator();
        #[cfg(not(target_os = "linux"))]
        let file = file.close_window_with_text(l.close_window);
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        let file = file.separator().quit_with_text(l.quit);
        #[cfg(target_os = "linux")]
        let GtkItems {
            file: [close_window, quit],
            window: [minimize, maximize],
        } = gtk_items(l);
        #[cfg(target_os = "linux")]
        let (close_window, quit) = (custom_item(app, &close_window)?, custom_item(app, &quit)?);
        #[cfg(target_os = "linux")]
        let file = file.item(&close_window).separator().item(&quit);
        let file = file.build()?;

        let edit = SubmenuBuilder::new(app, l.edit)
            .undo_with_text(l.undo)
            .redo_with_text(l.redo)
            .separator()
            .cut_with_text(l.cut)
            .copy_with_text(l.copy)
            .paste_with_text(l.paste)
            .select_all_with_text(l.select_all)
            .build()?;
        #[cfg(target_os = "macos")]
        let view = SubmenuBuilder::new(app, l.view)
            .fullscreen_with_text(l.fullscreen)
            .build()?;
        #[cfg(not(target_os = "macos"))]
        let view = {
            let fullscreen = MenuItemBuilder::with_id(ID_FULLSCREEN, l.fullscreen)
                .accelerator("F11")
                .build(app)?;
            SubmenuBuilder::new(app, l.view).item(&fullscreen).build()?
        };
        let window = SubmenuBuilder::new(app, l.window);
        #[cfg(not(target_os = "linux"))]
        let window = window
            .minimize_with_text(l.minimize)
            .maximize_with_text(l.maximize);
        #[cfg(target_os = "linux")]
        let (minimize, maximize) = (custom_item(app, &minimize)?, custom_item(app, &maximize)?);
        #[cfg(target_os = "linux")]
        let window = window.item(&minimize).item(&maximize);
        #[cfg(target_os = "macos")]
        let window = window
            .separator()
            .bring_all_to_front_with_text(l.bring_all_to_front);
        let window = window.build()?;
        let help = SubmenuBuilder::new(app, l.help);
        #[cfg(not(target_os = "macos"))]
        let help = help.about_with_text(l.about, Some(about_metadata(l)));
        let help = help.build()?;

        #[cfg(target_os = "macos")]
        {
            let app_menu = SubmenuBuilder::new(app, APP_NAME)
                .about_with_text(l.about, Some(about_metadata(l)))
                .separator()
                .item(&settings)
                .separator()
                .services_with_text(l.services)
                .separator()
                .hide_with_text(l.hide)
                .hide_others_with_text(l.hide_others)
                .show_all_with_text(l.show_all)
                .separator()
                .quit_with_text(l.quit)
                .build()?;
            window.set_as_windows_menu_for_nsapp()?;
            help.set_as_help_menu_for_nsapp()?;
            MenuBuilder::new(app)
                .items(&[&app_menu, &file, &edit, &view, &window, &help])
                .build()
        }
        #[cfg(not(target_os = "macos"))]
        {
            MenuBuilder::new(app)
                .items(&[&file, &edit, &view, &window, &help])
                .build()
        }
    }

    pub fn on_event<R: Runtime>(app: &AppHandle<R>, event: MenuEvent) {
        #[cfg(target_os = "linux")]
        if let Some(action) = gtk_action(event.id().0.as_str()) {
            run_gtk_action(app, action);
            return;
        }
        if event.id() == ID_SETTINGS {
            if let Err(e) =
                tauri::Emitter::emit_to(app, super::MAIN_WINDOW, EVENT_OPEN_SETTINGS, ())
            {
                log::warn!("cannot emit {EVENT_OPEN_SETTINGS}: {e}");
            }
            return;
        }
        #[cfg(not(target_os = "macos"))]
        if event.id() == ID_FULLSCREEN {
            if let Some(window) = app.get_webview_window(super::MAIN_WINDOW) {
                let fullscreen = window.is_fullscreen().unwrap_or(false);
                if let Err(e) = window.set_fullscreen(!fullscreen) {
                    log::warn!("cannot toggle full screen: {e}");
                }
            }
            return;
        }
        if event.id() == ID_OPEN {
            let handle = app.clone();
            // Non-blocking version of the dialog (the handler runs on the main thread), attached
            // to the main window (modal sheet on macOS).
            let mut dialog = app
                .dialog()
                .file()
                .set_title(labels(app).dialog_title)
                .add_filter(labels(app).mail_files_filter, &super::MAIL_FILE_EXTENSIONS);
            if let Some(window) = app.get_webview_window(super::MAIN_WINDOW) {
                dialog = dialog.set_parent(&window);
            }
            dialog.pick_files(move |picked| {
                let paths: Vec<std::path::PathBuf> = picked
                    .unwrap_or_default()
                    .into_iter()
                    .filter_map(|p| p.into_path().ok())
                    .collect();
                if let Some(pending) = handle.try_state::<PendingOpenFiles>() {
                    queue_open_files(&handle, &pending, &paths);
                }
            });
            return;
        }
        if event.id() == ID_OPEN_FOLDER {
            let handle = app.clone();
            let mut dialog = app
                .dialog()
                .file()
                .set_title(labels(app).folder_dialog_title);
            if let Some(window) = app.get_webview_window(super::MAIN_WINDOW) {
                dialog = dialog.set_parent(&window);
            }
            dialog.pick_folder(move |picked| {
                let Some(folder) = picked.and_then(|p| p.into_path().ok()) else {
                    return;
                };
                if let Some(pending) = handle.try_state::<PendingOpenFiles>() {
                    queue_open_files(&handle, &pending, &[folder]);
                }
            });
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn labels_follow_language() {
            assert_eq!(labels_for(Lang::Fr).file, "Fichier");
            assert_eq!(labels_for(Lang::Fr).undo, "Annuler");
            assert_eq!(labels_for(Lang::En).file, "File");
            assert_eq!(labels_for(Lang::En).fullscreen, "Full Screen");
            assert_eq!(labels_for(Lang::En).open_folder, "Open Folder…");
            assert_eq!(labels_for(Lang::Fr).open_folder, "Ouvrir un dossier…");
            assert_ne!(ID_OPEN_FOLDER, ID_OPEN);
            assert_eq!(OPEN_FOLDER_ACCELERATOR, "CmdOrCtrl+Shift+O");
        }

        #[test]
        fn gtk_menus_replace_the_items_gtk_3_skips() {
            for lang in [Lang::En, Lang::Fr] {
                let l = labels_for(lang);
                let items = gtk_items(l);
                let file: Vec<(&str, &str, Option<&str>)> = items
                    .file
                    .iter()
                    .map(|i| (i.id, i.label, i.accelerator))
                    .collect();
                assert_eq!(
                    file,
                    [
                        (ID_CLOSE_WINDOW, l.close_window, Some("CmdOrCtrl+W")),
                        (ID_QUIT, l.quit, Some("CmdOrCtrl+Q")),
                    ]
                );
                // The Window menu is never empty, and every item has a label and an action.
                assert!(!items.window.is_empty());
                for item in items.file.iter().chain(&items.window) {
                    assert!(!item.label.is_empty());
                    assert!(gtk_action(item.id).is_some(), "{}", item.id);
                }
            }
            assert_eq!(gtk_action(ID_QUIT), Some(GtkAction::Quit));
            assert_eq!(gtk_action(ID_MAXIMIZE), Some(GtkAction::ToggleMaximize));
            for other in [ID_OPEN, ID_OPEN_FOLDER, ID_SETTINGS] {
                assert_eq!(gtk_action(other), None);
            }
        }

        #[test]
        fn settings_item_is_localised() {
            #[cfg(target_os = "macos")]
            {
                assert_eq!(labels_for(Lang::En).preferences, "Preferences…");
                assert_eq!(labels_for(Lang::Fr).preferences, "Préférences…");
            }
            #[cfg(not(target_os = "macos"))]
            {
                assert_eq!(labels_for(Lang::En).settings, "Settings…");
                assert_eq!(labels_for(Lang::Fr).settings, "Paramètres…");
            }
            assert_eq!(SETTINGS_ACCELERATOR, "CmdOrCtrl+,");
            assert_eq!(crate::commands::EVENT_OPEN_SETTINGS, "open-settings");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture_copy(work: &Path, name: &str) -> PathBuf {
        let dest = work.join(name);
        std::fs::copy(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures")
                .join(name),
            &dest,
        )
        .expect("copy");
        dest
    }

    /// Quitting cancels the running work and waits for it before the data folder is released;
    /// work started meanwhile starts cancelled.
    #[test]
    fn quitting_cancels_the_jobs_and_waits_for_them() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let work = tmp.path().join("work");
        std::fs::create_dir_all(&work).expect("mkdir");
        let state = AppState::new(tmp.path().join("data"));
        let path = fixture_copy(&work, "gmail-takeout-sample.mbox");
        state
            .open_mailbox(&path, Arc::new(state::NoopEmitter))
            .expect("open");
        assert!(stop_work_before_exit(
            &state,
            std::time::Duration::from_secs(180)
        ));
        assert!(state.wait_idle(Some(std::time::Instant::now())));

        let late = fixture_copy(&work, "gmail-labels.mbox");
        let opened = state
            .open_mailbox(&late, Arc::new(state::NoopEmitter))
            .expect("open");
        assert!(stop_work_before_exit(
            &state,
            std::time::Duration::from_secs(180)
        ));
        let after = state
            .list()
            .into_iter()
            .find(|m| m.id == opened.id)
            .expect("registered");
        assert_eq!(
            after.status_reason,
            Some(state::StatusReason::Cancelled),
            "{after:?}"
        );
    }

    /// A job that does not stop does not hold the quit: the deadline wins.
    #[test]
    fn quitting_gives_up_waiting_at_the_deadline() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let state = AppState::new(tmp.path().join("data"));
        let stuck = state.begin_activity();
        assert!(!stop_work_before_exit(&state, std::time::Duration::ZERO));
        drop(stuck);
        assert!(stop_work_before_exit(&state, std::time::Duration::ZERO));
    }

    #[test]
    fn mbox_args_keeps_archives_and_gzip_files() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let zip = tmp.path().join("takeout-001.ZIP");
        let gz = tmp.path().join("Inbox.mbox.gz");
        for p in [&zip, &gz] {
            std::fs::write(p, b"").expect("write");
        }
        let args = [zip.clone().into_os_string(), gz.clone().into_os_string()];
        assert_eq!(mbox_args(args.into_iter(), tmp.path()), vec![zip, gz]);
    }

    #[test]
    fn mbox_args_keeps_existing_mail_files_only() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let a = tmp.path().join("a.mbox");
        let b = tmp.path().join("B.MBOX");
        let c = tmp.path().join("c.txt");
        let d = tmp.path().join("d.eml");
        let e = tmp.path().join("e.EMLX");
        for p in [&a, &b, &c, &d, &e] {
            std::fs::write(p, b"").expect("write");
        }
        let elsewhere = tempfile::tempdir().expect("tempdir");
        let args = [
            a.clone().into_os_string(),
            "-psn_0_12345".into(),
            b.clone().into_os_string(),
            c.into_os_string(),
            tmp.path().join("absent.mbox").into_os_string(),
            d.clone().into_os_string(),
            e.clone().into_os_string(),
            tmp.path().into(),
        ];
        // Absolute paths: the current directory plays no part. A directory is a folder source.
        assert_eq!(
            mbox_args(args.into_iter(), elsewhere.path()),
            vec![a, b, d, e, tmp.path().to_path_buf()]
        );
    }

    #[test]
    fn mbox_args_resolves_relative_paths_against_cwd() {
        let tmp = tempfile::tempdir().expect("tempdir");
        std::fs::create_dir_all(tmp.path().join("sub")).expect("mkdir");
        let rel = tmp.path().join("sub").join("Rel.MBOX");
        std::fs::write(&rel, b"").expect("write");
        let args: Vec<OsString> = vec![
            "sub/Rel.MBOX".into(),
            "sub/absent.mbox".into(),
            "Rel.MBOX".into(), // does not exist relative to `cwd`
        ];
        assert_eq!(
            mbox_args(args.into_iter(), tmp.path()),
            vec![tmp.path().join("sub/Rel.MBOX")]
        );
        // With another current directory, nothing is kept.
        let other = tempfile::tempdir().expect("tempdir");
        assert!(mbox_args(["sub/Rel.MBOX".into()].into_iter(), other.path()).is_empty());
    }

    #[test]
    fn main_window_is_created_by_setup_with_its_configuration() {
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).expect("tauri.conf.json");
        let windows = config["app"]["windows"].as_array().expect("app.windows");
        let main = windows
            .iter()
            .find(|w| w["label"] == MAIN_WINDOW)
            .expect("main window");
        // Created by `create_main_window` (`on_new_window` handler), not by Tauri.
        assert_eq!(main["create"], false);
        assert_eq!(main["dragDropEnabled"], true);
        assert_eq!(main["width"], 1280);
        assert_eq!(main["height"], 820);
        let capability: serde_json::Value =
            serde_json::from_str(include_str!("../capabilities/default.json")).expect("capability");
        assert!(
            capability["windows"]
                .as_array()
                .expect("windows")
                .iter()
                .any(|w| w == MAIN_WINDOW)
        );
    }

    #[test]
    fn webview_permissions_are_least_privilege() {
        // SEC2-4: the webview only uses `open` (dialog), http(s) `openUrl` (opener) and
        // `writeText` (clipboard); "Save as" and the confirmations are opened on the Rust side,
        // which needs no permission.
        let capability: serde_json::Value =
            serde_json::from_str(include_str!("../capabilities/default.json")).expect("capability");
        let permissions = capability["permissions"].as_array().expect("permissions");
        let identifiers: Vec<&str> = permissions
            .iter()
            .filter_map(|p| p.as_str().or_else(|| p["identifier"].as_str()))
            .collect();
        for forbidden in [
            "opener:default",
            "opener:allow-reveal-item-in-dir",
            "opener:allow-open-path",
            "opener:allow-default-urls",
            "dialog:default",
            "dialog:allow-save",
            "dialog:allow-message",
            "clipboard-manager:default",
            "clipboard-manager:allow-read-text",
        ] {
            assert!(!identifiers.contains(&forbidden), "{forbidden}");
        }
        assert!(identifiers.contains(&"dialog:allow-open"));
        assert!(identifiers.contains(&"clipboard-manager:allow-write-text"));
        let open_url = permissions
            .iter()
            .find(|p| p["identifier"] == "opener:allow-open-url")
            .expect("opener:allow-open-url with scope");
        let mut urls: Vec<&str> = open_url["allow"]
            .as_array()
            .expect("allow")
            .iter()
            .filter_map(|u| u["url"].as_str())
            .collect();
        urls.sort_unstable();
        assert_eq!(urls, vec!["http://*", "https://*"]);
    }
}
