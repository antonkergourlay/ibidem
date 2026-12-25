//! `mbox-viewer --export-mcpb <path>` end to end: the built binary writes the Claude Desktop
//! extension bundle of itself (no window), prints its path, and refuses usage errors with exit
//! code 2 and a message on stderr.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Component, Path};
use std::process::{Command, Output};

use mbox_viewer_lib::mcp::bundle::{self, BundlePlatform};
use serde_json::Value;

const TOKEN: &str = "5f1d3c2b4a69788796a5b4c3d2e1f0a1b2c3d4e5f60718293a4b5c6d7e8f9012";

fn export(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_mbox-viewer"))
        .args(args)
        // A token in the environment must never end up in the bundle.
        .env("MBOX_VIEWER_MCP_TOKEN", TOKEN)
        .output()
        .expect("run mbox-viewer")
}

fn entries(path: &Path) -> BTreeMap<String, (Vec<u8>, Option<u32>, u64)> {
    let file = std::fs::File::open(path).expect("open bundle");
    let mut archive = zip::ZipArchive::new(file).expect("zip");
    let mut out = BTreeMap::new();
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).expect("entry");
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).expect("read entry");
        out.insert(
            entry.name().expect("entry name").into_owned(),
            (bytes, entry.unix_mode(), entry.size()),
        );
    }
    out
}

/// `printed` is an absolute path without `.` or `..` components that resolves to `expected`.
fn assert_same_file(printed: &Path, expected: &Path) {
    assert!(printed.is_absolute(), "{}", printed.display());
    assert!(
        printed
            .components()
            .all(|c| !matches!(c, Component::ParentDir | Component::CurDir)),
        "{}",
        printed.display()
    );
    assert_eq!(
        std::fs::canonicalize(printed).expect("printed path exists"),
        std::fs::canonicalize(expected).expect("expected path exists")
    );
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

#[test]
fn export_writes_a_bundle_of_the_running_binary() {
    let tmp = tempfile::tempdir().expect("tmp");
    let dest = tmp.path().join("Mbox Viewer.mcpb");
    let output = export(&["--export-mcpb", dest.to_str().expect("utf-8 path")]);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.status.code(), Some(0));
    // The printed path is absolute, without `..`, and names the written file.
    let printed = String::from_utf8_lossy(&output.stdout)
        .trim_end()
        .to_string();
    assert_same_file(Path::new(&printed), &dest);
    assert!(
        output.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let platform = BundlePlatform::current();
    let entries = entries(&dest);
    let mut names: Vec<&str> = entries.keys().map(String::as_str).collect();
    names.sort_unstable();
    let mut expected = vec!["icon.png", "manifest.json", platform.server_entry()];
    expected.sort_unstable();
    assert_eq!(names, expected);

    // The server entry is a byte copy of the running binary, executable.
    let exe = std::fs::canonicalize(env!("CARGO_BIN_EXE_mbox-viewer")).expect("exe");
    let exe_bytes = std::fs::read(&exe).expect("read exe");
    let (server, mode, size) = &entries[platform.server_entry()];
    assert_eq!(*size, exe_bytes.len() as u64);
    assert!(
        server == &exe_bytes,
        "the bundled server differs from the running binary"
    );
    assert_eq!(mode.map(|m| m & 0o777), Some(0o755));

    let (icon, _, icon_size) = &entries["icon.png"];
    assert_eq!(icon.as_slice(), bundle::ICON);
    assert_eq!(*icon_size, bundle::ICON.len() as u64);

    let (manifest, _, _) = &entries["manifest.json"];
    let manifest: Value = serde_json::from_slice(manifest).expect("manifest JSON");
    assert_eq!(manifest["manifest_version"], "0.3");
    assert_eq!(manifest["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(manifest["server"]["entry_point"], platform.server_entry());
    assert_eq!(
        manifest["compatibility"]["platforms"],
        serde_json::json!([platform.name()])
    );
    assert_eq!(manifest["user_config"]["token"]["sensitive"], true);

    // No token anywhere: neither in the archive bytes nor in any decompressed entry.
    let raw = std::fs::read(&dest).expect("read bundle");
    assert!(!contains(&raw, TOKEN.as_bytes()));
    for (name, (bytes, _, _)) in &entries {
        assert!(!contains(bytes, TOKEN.as_bytes()), "token found in {name}");
    }

    // No temporary file left next to the bundle.
    let names: Vec<String> = std::fs::read_dir(tmp.path())
        .expect("dir")
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, vec!["Mbox Viewer.mcpb".to_string()]);
}

#[test]
fn export_refuses_usage_errors_and_existing_files_with_exit_code_2() {
    let tmp = tempfile::tempdir().expect("tmp");
    let existing = tmp.path().join("existing.mcpb");
    std::fs::write(&existing, b"keep me").expect("write");
    let missing_parent = tmp.path().join("nope").join("x.mcpb");
    let cases: Vec<Vec<String>> = vec![
        vec!["--export-mcpb".into()],
        vec!["--export-mcpb".into(), String::new()],
        vec!["--export-mcpb".into(), "a.mcpb".into(), "b.mcpb".into()],
        vec!["--export-mcpb".into(), "--mcp".into()],
        vec![
            "--export-mcpb".into(),
            missing_parent.to_string_lossy().into_owned(),
        ],
        vec![
            "--export-mcpb".into(),
            existing.to_string_lossy().into_owned(),
        ],
        vec![
            "--export-mcpb".into(),
            tmp.path().to_string_lossy().into_owned(),
        ],
        // A path ending in a separator names a folder: refused before anything is written.
        vec![
            "--export-mcpb".into(),
            format!(
                "{}{}",
                tmp.path().join("newdir").display(),
                std::path::MAIN_SEPARATOR
            ),
        ],
    ];
    for args in cases {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let output = export(&args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.starts_with("mbox-viewer --export-mcpb: "),
            "{args:?}: {stderr}"
        );
    }
    assert_eq!(std::fs::read(&existing).expect("read"), b"keep me");
    assert!(!tmp.path().join("nope").exists());
    assert!(!tmp.path().join("newdir").exists());
    let mut names: Vec<String> = std::fs::read_dir(tmp.path())
        .expect("dir")
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(
        names,
        vec!["existing.mcpb".to_string()],
        "nothing else is written"
    );
}

#[test]
fn export_prints_a_normalised_path_for_a_relative_destination() {
    let tmp = tempfile::tempdir().expect("tmp");
    std::fs::create_dir(tmp.path().join("a")).expect("dir");
    let output = Command::new(env!("CARGO_BIN_EXE_mbox-viewer"))
        .args(["--export-mcpb", "a/../trav.mcpb"])
        .current_dir(tmp.path())
        .output()
        .expect("run mbox-viewer");
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let printed = String::from_utf8_lossy(&output.stdout)
        .trim_end()
        .to_string();
    assert!(!printed.contains(".."), "{printed}");
    assert!(printed.ends_with("trav.mcpb"), "{printed}");
    assert_same_file(Path::new(&printed), &tmp.path().join("trav.mcpb"));
}
