fn main() {
    // Desktop app (default feature `gui`): Tauri code generation, Windows resources and the
    // `desktop` / `mobile` / `dev` cfg aliases. The headless build (`--no-default-features`)
    // needs none of them: it compiles no Tauri code.
    #[cfg(feature = "gui")]
    tauri_build::build()
}
