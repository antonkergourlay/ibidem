// Prevents additional console window on Windows in release, DO NOT REMOVE!!
// (desktop app only: the headless build is a console program)
#![cfg_attr(
    all(not(debug_assertions), feature = "gui"),
    windows_subsystem = "windows"
)]

fn main() {
    // `mbox-viewer --mcp` (token in MBOX_VIEWER_MCP_TOKEN): MCP server on stdio, dispatched
    // before anything of Tauri (no window, no single-instance plugin, no WebView2, no log
    // plugin writing to stdout).
    // `std::env::args` would panic on a non-Unicode file name (Linux file association): the
    // dispatch reads `argv[1]` only, and the app reads its paths with `args_os`.
    // Without the `gui` feature, `mbox_viewer_lib::run()` prints that this build has no window
    // and exits with code 2.
    let args = match mbox_viewer_lib::cli::process_args(std::env::args_os().collect()) {
        mbox_viewer_lib::cli::ProcessArgs::App => return mbox_viewer_lib::run(),
        mbox_viewer_lib::cli::ProcessArgs::Command(args) => args,
        mbox_viewer_lib::cli::ProcessArgs::NotUnicode { flag } => {
            std::process::exit(mbox_viewer_lib::cli::not_unicode(&flag))
        }
    };
    // `mbox-viewer --export-mcpb <path>`: writes the Claude Desktop extension bundle of this
    // executable, prints its path and exits (CI, scripts/package.sh); no window either.
    if let Some(parsed) = mbox_viewer_lib::mcp::bundle::parse_export_args(&args) {
        std::process::exit(match parsed {
            Ok(dest) => mbox_viewer_lib::mcp::bundle::run_export(&dest),
            Err(message) => mbox_viewer_lib::mcp::bundle::export_error(&message),
        });
    }
    match mbox_viewer_lib::mcp::parse_args(&args) {
        Some(Ok(options)) => std::process::exit(mbox_viewer_lib::mcp::run_stdio(options)),
        Some(Err(message)) => std::process::exit(mbox_viewer_lib::mcp::startup_error(&message)),
        None => {}
    }
    // `mbox-viewer --list-mailboxes`, `--search`, `--index`, `--add-tag`, …: the command line
    // (`cli::spec::COMMANDS`), with no window either. Read and tag commands work while the app
    // runs; the commands that change the mailbox list, the indexes, the settings or the model
    // take the data folder lock and exit with code 5 while the app holds it. Any other `--`
    // flag in `argv[1]` is a usage error rather than an app start.
    match mbox_viewer_lib::cli::parse_args(&args) {
        Some(Ok(invocation)) => std::process::exit(mbox_viewer_lib::cli::run(&invocation)),
        Some(Err(error)) => std::process::exit(mbox_viewer_lib::cli::usage_error(&error)),
        None => mbox_viewer_lib::run(),
    }
}
