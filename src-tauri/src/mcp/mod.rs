//! Local MCP server over stdio (`mbox-viewer --mcp`, token in `MBOX_VIEWER_MCP_TOKEN`).
//!
//! Spec: `docs/superpowers/specs/2026-12-02-mcp-server-design.md`; contract: `docs/contracts.md`,
//! "MCP server (v0.4)". `main` dispatches to [`parse_args`] / [`run_stdio`] before anything of
//! Tauri (no window, no single-instance plugin, no WebView2, no `tauri_plugin_log`).
//!
//! Rules of this mode:
//! - No side effect on the app state: a read-only catalog ([`catalog`]) parses `mailboxes.json`
//!   and the index metadata; the server never writes `settings.json` or `mailboxes.json`, never
//!   takes the instance lock, never migrates or cleans up. Only explicit write tools touch the
//!   annotation files (cross-process lock protocol of [`crate::annotations`]) and only
//!   `save_attachment` and `export_messages` write into the user-chosen export directory.
//! - The policy (`settings.json`) and the registry are reread on every request: revocation takes
//!   effect on the next call (a read already running when access is revoked still completes;
//!   writes recheck the policy under the annotations lock right before mutating).
//! - The tantivy index is opened per request and dropped before the reply (no index cache), so
//!   the app can swap a rebuilt index into place, including on Windows.
//! - stdout carries only rmcp JSON-RPC; diagnostics go to `<logs>/mcp-server.log`, fatal startup
//!   errors to stderr (exit code 2), every call to the audit log `<logs>/mcp-audit.jsonl`.

pub mod audit;
pub mod bundle;
pub mod catalog;
pub mod export_tool;
pub mod insight;
mod logger;
pub mod params;
pub mod paths;
pub mod policy;
pub mod prompts;
pub mod sanitize;
pub mod server;
pub mod snippets;
pub mod tools;

use serde::{Deserialize, Serialize};

/// Why a copied configuration may stop working (shown by the Settings UI above the copy
/// buttons): app translocated by macOS Gatekeeper (path changes after a reboot), run from a
/// mounted disk image (gone on eject), development build, or (Windows) a path that cannot be
/// quoted safely for the command line (the command snippets are then empty).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutableWarning {
    Translocated,
    RemovableVolume,
    DevBuild,
    UnquotablePath,
}

/// Ready-to-copy client configurations, mirrored in `src/api/types.ts`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpConfigSnippets {
    /// How the Claude Desktop bundle (.mcpb) is obtained: always `"export"` from the app.
    pub bundle_hint: String,
    /// Canonical absolute path of the running executable, or of the AppImage file it runs from
    /// on Linux ([`snippets::client_executable`]).
    pub executable: String,
    /// `["--mcp"]` (the token goes in the environment, see [`snippets::TOKEN_ENV`]).
    pub args: Vec<String>,
    /// Complete `{"mcpServers": {"mbox-viewer": {command, args, env}}}` document.
    pub claude_desktop_json: String,
    /// `claude mcp add --scope user mbox-viewer -e MBOX_VIEWER_MCP_TOKEN=<t> -- <exe> --mcp`.
    pub claude_code_command: String,
    /// `MBOX_VIEWER_MCP_TOKEN=<t> <exe> --mcp` (cmd.exe `set` form on Windows).
    pub generic_command: String,
    pub executable_warning: Option<ExecutableWarning>,
}

/// Command line options of the MCP mode.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct McpOptions {
    /// Token from `MBOX_VIEWER_MCP_TOKEN` (preferred) or `--token`.
    pub token: Option<String>,
    /// Overrides the app data directory (debug builds only: integration tests).
    pub data_dir: Option<std::path::PathBuf>,
}

/// Exit code of a configuration error (missing token, bad arguments).
pub const EXIT_CONFIG: i32 = 2;

/// Parses the process arguments: `None` when `argv[1]` is not `--mcp` (normal app start);
/// otherwise the options, or an error message for stderr (exit code 2). Accepted after `--mcp`:
/// `--token <t>` (fallback for the environment variable; both given and different is an error)
/// and, in debug builds only, `--data-dir <path>`. Unknown, duplicate or extra arguments are
/// errors.
pub fn parse_args(args: &[String]) -> Option<Result<McpOptions, String>> {
    let env_token = std::env::var(snippets::TOKEN_ENV).ok();
    parse_args_with_env(args, env_token)
}

fn parse_args_with_env(
    args: &[String],
    env_token: Option<String>,
) -> Option<Result<McpOptions, String>> {
    if args.get(1).map(String::as_str) != Some("--mcp") {
        return None;
    }
    Some(parse_options(args.get(2..).unwrap_or_default(), env_token))
}

fn parse_options(rest: &[String], env_token: Option<String>) -> Result<McpOptions, String> {
    let mut arg_token: Option<String> = None;
    let mut data_dir: Option<std::path::PathBuf> = None;
    let mut iter = rest.iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--token" if arg_token.is_none() => {
                let value = iter.next().ok_or("--token needs a value")?;
                arg_token = Some(value.clone());
            }
            "--data-dir" if cfg!(debug_assertions) && data_dir.is_none() => {
                let value = iter.next().ok_or("--data-dir needs a value")?;
                data_dir = Some(std::path::PathBuf::from(value));
            }
            "--token" | "--data-dir" if cfg!(debug_assertions) || arg == "--token" => {
                return Err(format!("{arg} given twice"));
            }
            _ => {
                // Never echo the argument: it may be a token pasted at the wrong place.
                return Err("unknown argument after --mcp (accepted: --token <token>)".to_string());
            }
        }
    }
    let env_token = env_token.filter(|t| !t.is_empty());
    let token = match (env_token, arg_token) {
        (Some(env), Some(arg)) if env != arg => {
            return Err(format!(
                "{} and --token are both set and differ: keep only {}",
                snippets::TOKEN_ENV,
                snippets::TOKEN_ENV
            ));
        }
        (Some(env), _) => Some(env),
        (None, arg) => arg,
    };
    Ok(McpOptions { token, data_dir })
}

/// Writes a fatal startup error to stderr and returns [`EXIT_CONFIG`]. On Windows release
/// builds (GUI subsystem) the process first attaches to the console of its parent, so that the
/// message is visible when run by hand from cmd.exe; MCP clients show stderr in their logs
/// (Claude Desktop: `~/Library/Logs/Claude/mcp-server-mbox-viewer.log`, `%APPDATA%\Claude\logs\`
/// on Windows; Claude Code: `/mcp` and `--debug`).
pub fn startup_error(message: &str) -> i32 {
    attach_parent_console();
    eprintln!("mbox-viewer --mcp: {message}");
    EXIT_CONFIG
}

/// Windows release builds (GUI subsystem): attaches to the console of the parent process so
/// that stderr (and stdout) reach it. No effect elsewhere.
#[cfg(windows)]
pub(crate) fn attach_parent_console() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn AttachConsole(process_id: u32) -> i32;
    }
    const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
    // SAFETY: plain Win32 call without pointers; failure (already attached, no parent console)
    // is harmless.
    let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
}

#[cfg(not(windows))]
pub(crate) fn attach_parent_console() {}

/// Runs the MCP server on stdin/stdout until the client closes the connection (stdin EOF).
/// Returns the process exit code: 0 on a clean shutdown, 1 on a transport failure, 2 on a
/// configuration error (missing token: refused before the handshake).
pub fn run_stdio(options: McpOptions) -> i32 {
    let Some(token) = options.token.filter(|t| !t.is_empty()) else {
        return startup_error(&format!(
            "missing token: set {} as copied from Mbox Viewer > Settings > MCP server",
            snippets::TOKEN_ENV
        ));
    };
    let Some(dirs) = paths::Dirs::resolve(options.data_dir.as_deref()) else {
        return startup_error("cannot locate the user data directory");
    };
    logger::init(&dirs.logs);
    log::info!("MCP server {} starting", env!("CARGO_PKG_VERSION"));
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(e) => {
            log::error!("cannot start the async runtime: {e}");
            return startup_error("cannot start the async runtime");
        }
    };
    let ctx = tools::Ctx {
        dirs,
        token,
        written: Default::default(),
    };
    let code = runtime.block_on(async move {
        use rmcp::ServiceExt;
        let running = match server::McpServer::new(ctx)
            .serve(rmcp::transport::stdio())
            .await
        {
            Ok(running) => running,
            Err(e) => {
                log::warn!("MCP handshake failed: {e}");
                return 1;
            }
        };
        match running.waiting().await {
            Ok(reason) => {
                log::info!("MCP server stopped ({reason:?})");
                0
            }
            Err(e) => {
                log::error!("MCP server task failed: {e}");
                1
            }
        }
    });
    // A blocked stdin read cannot be cancelled: do not wait for it (`main` exits right after).
    runtime.shutdown_background();
    code
}

#[cfg(test)]
mod tests {
    use super::*;

    fn argv(rest: &[&str]) -> Vec<String> {
        std::iter::once("mbox-viewer")
            .chain(rest.iter().copied())
            .map(str::to_string)
            .collect()
    }

    #[test]
    fn app_mode_without_mcp_as_first_argument() {
        assert_eq!(parse_args_with_env(&argv(&[]), None), None);
        assert_eq!(parse_args_with_env(&argv(&["/tmp/a.mbox"]), None), None);
        assert_eq!(
            parse_args_with_env(&argv(&["/tmp/a.mbox", "--mcp"]), None),
            None
        );
    }

    #[test]
    fn token_comes_from_the_environment_or_the_flag() {
        let t = "ab".repeat(32);
        assert_eq!(
            parse_args_with_env(&argv(&["--mcp"]), Some(t.clone())),
            Some(Ok(McpOptions {
                token: Some(t.clone()),
                data_dir: None
            }))
        );
        assert_eq!(
            parse_args_with_env(&argv(&["--mcp", "--token", &t]), None),
            Some(Ok(McpOptions {
                token: Some(t.clone()),
                data_dir: None
            }))
        );
        assert_eq!(
            parse_args_with_env(&argv(&["--mcp", "--token", &t]), Some(t.clone())),
            Some(Ok(McpOptions {
                token: Some(t.clone()),
                data_dir: None
            }))
        );
        assert!(matches!(
            parse_args_with_env(&argv(&["--mcp", "--token", "other"]), Some(t.clone())),
            Some(Err(_))
        ));
        assert_eq!(
            parse_args_with_env(&argv(&["--mcp"]), None),
            Some(Ok(McpOptions::default()))
        );
    }

    #[test]
    fn unknown_duplicate_or_incomplete_arguments_are_errors() {
        let t = "ab".repeat(32);
        for rest in [
            vec!["--mcp", "--verbose"],
            vec!["--mcp", "--token"],
            vec!["--mcp", "--token", "a", "--token", "a"],
            vec!["--mcp", "extra"],
            vec!["--mcp", "--mcp"],
        ] {
            let parsed = parse_args_with_env(&argv(&rest), None);
            assert!(matches!(parsed, Some(Err(_))), "{rest:?}");
        }
        // The unknown argument is never echoed (it may be a token).
        let Some(Err(message)) = parse_args_with_env(&argv(&["--mcp", &t]), None) else {
            panic!("error expected");
        };
        assert!(!message.contains(&t));
    }

    #[test]
    fn data_dir_override_exists_in_debug_builds_only() {
        let parsed = parse_args_with_env(&argv(&["--mcp", "--data-dir", "/tmp/d"]), None);
        if cfg!(debug_assertions) {
            assert_eq!(
                parsed,
                Some(Ok(McpOptions {
                    token: None,
                    data_dir: Some("/tmp/d".into())
                }))
            );
        } else {
            assert!(matches!(parsed, Some(Err(_))));
        }
    }

    #[test]
    fn missing_token_exits_with_code_2() {
        assert_eq!(run_stdio(McpOptions::default()), EXIT_CONFIG);
        assert_eq!(
            run_stdio(McpOptions {
                token: Some(String::new()),
                data_dir: None
            }),
            EXIT_CONFIG
        );
    }

    /// stdout is reserved for JSON-RPC: no `print!`, `println!` or `dbg!` outside tests in the
    /// crate sources.
    #[test]
    fn no_stdout_printing_in_the_sources() {
        fn scan(dir: &std::path::Path, offenders: &mut Vec<String>) {
            for entry in std::fs::read_dir(dir).expect("src").filter_map(Result::ok) {
                let path = entry.path();
                if path.is_dir() {
                    scan(&path, offenders);
                    continue;
                }
                // Test-only modules (`tests.rs`, `perf_tests.rs`) are declared `#[cfg(test)]`.
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                if path.extension().is_none_or(|e| e != "rs") || name.ends_with("tests.rs") {
                    continue;
                }
                let text = std::fs::read_to_string(&path).expect("read");
                // Only the code before the first test module.
                let code = text.split("#[cfg(test)]").next().unwrap_or_default();
                for (n, line) in code.lines().enumerate() {
                    let line = line.trim_start();
                    if line.starts_with("//") {
                        continue;
                    }
                    for bad in ["println!(", "print!(", "dbg!("] {
                        if line.contains(bad) && !line.contains(&format!("e{bad}")) {
                            offenders.push(format!("{}:{}", path.display(), n + 1));
                        }
                    }
                }
            }
        }
        let mut offenders = Vec::new();
        scan(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut offenders,
        );
        assert!(offenders.is_empty(), "stdout printing: {offenders:?}");
    }
}
