//! The documentation of the command line cannot drift from the parser: every command flag and
//! every option of `cli::spec::COMMANDS` is named in the section "Command line, complete (v0.10)"
//! of `docs/contracts.md` and in the English and French `command-line/reference` pages of the
//! site, every Tauri command of `cli::spec::GUI_COVERAGE` is in that section, and no documentation
//! source contains the em dash character (U+2014).

use std::fs;
use std::path::{Path, PathBuf};

use mbox_viewer_lib::cli::spec::{COMMANDS, GUI_COVERAGE};

const SECTION: &str = "## Command line, complete (v0.10)";
const EM_DASH: char = '\u{2014}';

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("src-tauri has a parent folder")
        .to_path_buf()
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
}

/// The v0.10 section of the contract, up to the next `## ` heading.
fn contract_section() -> String {
    let text = read(&repo().join("docs/contracts.md"));
    let start = text
        .find(SECTION)
        .unwrap_or_else(|| panic!("docs/contracts.md has no section \"{SECTION}\""));
    let rest = &text[start + SECTION.len()..];
    let end = rest.find("\n## ").unwrap_or(rest.len());
    rest[..end].to_string()
}

/// Every command flag and every option the commands accept, once each, in table order.
fn flags() -> Vec<&'static str> {
    let mut flags: Vec<&'static str> = Vec::new();
    for command in COMMANDS {
        for flag in std::iter::once(&command.flag).chain(command.options.iter()) {
            if !flags.contains(flag) {
                flags.push(flag);
            }
        }
    }
    flags
}

fn is_flag_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-'
}

/// Whether `text` names `flag` as a whole word: `--mcp` is not found inside `--mcp-config`.
fn mentions(text: &str, flag: &str) -> bool {
    text.match_indices(flag).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + flag.len()..].chars().next();
        !before.is_some_and(is_flag_char) && !after.is_some_and(is_flag_char)
    })
}

fn assert_names_every_flag(text: &str, place: &str) {
    let missing: Vec<&str> = flags().into_iter().filter(|f| !mentions(text, f)).collect();
    assert!(
        missing.is_empty(),
        "{place} does not name these flags of cli::spec::COMMANDS: {}",
        missing.join(", ")
    );
}

fn reference_page(lang: &str) -> String {
    read(&repo().join(format!("site-src/docs/{lang}/command-line/reference.md")))
}

fn files_under(dir: &Path, out: &mut Vec<PathBuf>) {
    let entries =
        fs::read_dir(dir).unwrap_or_else(|e| panic!("cannot list {}: {e}", dir.display()));
    for entry in entries {
        let path = entry.expect("directory entry").path();
        if path.is_dir() {
            files_under(&path, out);
        } else {
            out.push(path);
        }
    }
}

#[test]
fn mentions_matches_whole_flags_only() {
    assert!(mentions("`--mcp on|off`", "--mcp"));
    assert!(mentions("--mcp", "--mcp"));
    assert!(!mentions("`--mcp-config`", "--mcp"));
    assert!(!mentions("`--remove-tag`", "--remove"));
    assert!(!mentions("`--add-tag`", "--tag"));
    assert!(mentions("(`--ids -`)", "--ids"));
}

#[test]
fn the_table_has_the_49_commands() {
    assert_eq!(COMMANDS.len(), 49);
}

#[test]
fn the_contract_section_names_every_command_and_option() {
    assert_names_every_flag(&contract_section(), "docs/contracts.md, section v0.10,");
}

#[test]
fn the_contract_section_names_every_tauri_command_of_the_gui_coverage() {
    let section = contract_section();
    let missing: Vec<&str> = GUI_COVERAGE
        .iter()
        .map(|(name, _)| *name)
        .filter(|name| !section.contains(&format!("`{name}`")))
        .collect();
    assert!(
        missing.is_empty(),
        "the GUI coverage table of docs/contracts.md misses: {}",
        missing.join(", ")
    );
}

#[test]
fn the_english_reference_page_names_every_command_and_option() {
    assert_names_every_flag(
        &reference_page("en"),
        "site-src/docs/en/command-line/reference.md",
    );
}

#[test]
fn the_french_reference_page_names_every_command_and_option() {
    assert_names_every_flag(
        &reference_page("fr"),
        "site-src/docs/fr/command-line/reference.md",
    );
}

#[test]
fn no_em_dash_in_the_site_sources_or_the_contract() {
    let mut files = Vec::new();
    files_under(&repo().join("site-src/docs"), &mut files);
    files.push(repo().join("docs/contracts.md"));
    let mut found = Vec::new();
    for file in &files {
        let Ok(text) = fs::read_to_string(file) else {
            continue;
        };
        for (n, line) in text.lines().enumerate() {
            if line.contains(EM_DASH) {
                found.push(format!("{}:{}", file.display(), n + 1));
            }
        }
    }
    assert!(
        found.is_empty(),
        "em dash (U+2014) found at: {}",
        found.join(", ")
    );
}
