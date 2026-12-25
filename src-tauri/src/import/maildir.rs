//! Maildir sources (v0.8).
//!
//! Contract:
//! - A Maildir is a folder with a `cur` or `new` subfolder at its root ([`is_maildir`]).
//! - Listing ([`walk`]): every regular file of a `cur/` or `new/` folder is one RFC 822 message
//!   (no extension filter); `tmp/` is ignored, and so are names starting with `.` inside
//!   `cur/` / `new/`, symbolic links (never followed) and hidden files and folders (attribute or
//!   flag, as in [`super::walk`]). Mailbox subfolders are looked for in every other folder, in
//!   both layouts: Maildir++ (`.Sent`, `.Archive.2020`) and the Dovecot FS layout (plain nested
//!   folders such as `Archive/2020`). Files are sorted by path; caps and errors are those of a
//!   folder of `.eml` files (`too_many_files`, `no_mail_files_in_folder`, unreadable entries
//!   counted).
//! - Label of a message ([`label_for`]): `Inbox` for the root `cur/` and `new/`; otherwise the
//!   path of its mailbox folder relative to the root, components joined with `/`. A component
//!   starting with a dot (Maildir++) loses it and its other dots become `/`; a plain component is
//!   kept as is. Names in IMAP modified UTF-7 (`&AOk-`) are decoded, control characters become
//!   spaces.
//! - Flags in file names (`:2,S`, `!2,S`, `;2,S`) are ignored.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use super::{
    PROBE_MAX_DIRS, SourceFile, SourceListing, Visit, WalkEnd, io_error, is_hidden,
    is_reserved_device_name, mtime_secs, too_many_files,
};
use crate::error::{AppError, Result};
use crate::messages::ErrorCode;

/// Label of the messages of the root `cur/` and `new/` folders.
pub const INBOX_LABEL: &str = "Inbox";

/// Does `dir` hold a `cur` or `new` subfolder (links not followed)?
pub fn is_maildir(dir: &Path) -> bool {
    ["cur", "new"]
        .iter()
        .any(|name| std::fs::symlink_metadata(dir.join(name)).is_ok_and(|meta| meta.is_dir()))
}

/// Every message of the Maildir `root`, sorted by path, each with its label.
pub fn walk(root: &Path, cap: usize, cancel: &AtomicBool) -> Result<SourceListing> {
    let mut files = Vec::new();
    let end = visit(root, cancel, usize::MAX, &mut |file| {
        files.push(file);
        if files.len() > cap {
            return Err(too_many_files(cap));
        }
        Ok(Visit::Continue)
    })?;
    if files.is_empty() {
        return Err(AppError::coded(ErrorCode::NoMailFilesInFolder, []));
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(SourceListing {
        files,
        unreadable: end.unreadable,
    })
}

/// Quick check made when a Maildir is opened: it holds a first message (see
/// [`super::probe_folder`]).
pub fn probe(root: &Path) -> Result<()> {
    let never = AtomicBool::new(false);
    let mut found = false;
    let end = visit(root, &never, PROBE_MAX_DIRS, &mut |_| {
        found = true;
        Ok(Visit::Stop)
    })?;
    if found || !end.complete {
        Ok(())
    } else {
        Err(AppError::coded(ErrorCode::NoMailFilesInFolder, []))
    }
}

/// Visits the messages of the Maildir `root`, depth first, at most `max_dirs` folders.
fn visit(
    root: &Path,
    cancel: &AtomicBool,
    max_dirs: usize,
    on_file: &mut dyn FnMut(SourceFile) -> Result<Visit>,
) -> Result<WalkEnd> {
    let meta = std::fs::metadata(root).map_err(|e| io_error(root, e))?;
    if !meta.is_dir() {
        return Err(AppError::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("{} is not a folder", root.display()),
        )));
    }
    let mut unreadable = 0u64;
    let mut visited = 0usize;
    // (folder, path of its mailbox folder relative to the root, label of its messages for a
    // `cur` / `new` folder: computed once per mailbox folder, shared by its `cur` and `new`)
    let mut stack: Vec<(PathBuf, Vec<OsString>, Option<Arc<str>>)> =
        vec![(root.to_path_buf(), vec![], None)];
    while let Some((dir, rel, label)) = stack.pop() {
        let messages = label.is_some();
        if cancel.load(Ordering::SeqCst) {
            return Err(AppError::Cancelled);
        }
        if visited >= max_dirs {
            return Ok(WalkEnd {
                unreadable,
                complete: false,
            });
        }
        visited += 1;
        let entries = match std::fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(e) if dir == root => return Err(io_error(root, e)),
            Err(e) => {
                log::warn!("{} skipped: {e}", dir.display());
                unreadable += 1;
                continue;
            }
        };
        let mut folder_label: Option<Arc<str>> = None;
        for entry in entries {
            let Ok(entry) = entry else {
                unreadable += 1;
                continue;
            };
            let name = entry.file_name();
            let Ok(file_type) = entry.file_type() else {
                unreadable += 1;
                continue;
            };
            if file_type.is_symlink() {
                continue;
            }
            let path = entry.path();
            if messages {
                if !file_type.is_file() || name.as_encoded_bytes().starts_with(b".") {
                    continue;
                }
            } else if !file_type.is_dir() {
                continue;
            }
            let Ok(meta) = entry.metadata() else {
                unreadable += 1;
                continue;
            };
            if is_hidden(&meta) {
                continue;
            }
            if !messages {
                if name == "cur" || name == "new" {
                    let label = folder_label.get_or_insert_with(|| Arc::from(label_for(&rel)));
                    stack.push((path, rel.clone(), Some(Arc::clone(label))));
                } else if name != "tmp" {
                    let mut sub = rel.clone();
                    sub.push(name);
                    stack.push((path, sub, None));
                }
                continue;
            }
            if cfg!(windows) && is_reserved_device_name(&name) {
                log::warn!("{} skipped: reserved device name", path.display());
                unreadable += 1;
                continue;
            }
            let file = SourceFile {
                path,
                size: meta.len(),
                mtime: mtime_secs(&meta),
                label: label.clone(),
            };
            if let Visit::Stop = on_file(file)? {
                return Ok(WalkEnd {
                    unreadable,
                    complete: false,
                });
            }
        }
    }
    Ok(WalkEnd {
        unreadable,
        complete: true,
    })
}

/// Label of the mailbox folder whose path relative to the Maildir root is `rel` (see the module
/// contract).
pub fn label_for(rel: &[OsString]) -> String {
    let mut parts: Vec<String> = Vec::new();
    for component in rel {
        let name = component.to_string_lossy();
        match name.strip_prefix('.') {
            Some(dotted) => {
                parts.extend(dotted.split('.').filter(|p| !p.is_empty()).map(decode_name))
            }
            None => parts.push(decode_name(&name)),
        }
    }
    let label = parts
        .iter()
        .map(|p| p.trim())
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("/");
    if label.is_empty() {
        INBOX_LABEL.to_string()
    } else {
        label
    }
}

/// Folder name decoded from IMAP modified UTF-7 when it is valid, control characters replaced
/// with spaces.
fn decode_name(name: &str) -> String {
    let decoded = decode_modified_utf7(name).unwrap_or_else(|| name.to_string());
    decoded
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

/// IMAP modified UTF-7 (RFC 3501, 5.1.3): `&` + modified base64 of UTF-16BE + `-`, `&-` for `&`.
/// `None` when the name is not valid modified UTF-7.
pub fn decode_modified_utf7(name: &str) -> Option<String> {
    use base64::Engine as _;
    if !name.contains('&') {
        return Some(name.to_string());
    }
    let mut out = String::with_capacity(name.len());
    let mut rest = name;
    while let Some(start) = rest.find('&') {
        out.push_str(rest.get(..start)?);
        let after = rest.get(start + 1..)?;
        let end = after.find('-')?;
        let encoded = after.get(..end)?;
        if encoded.is_empty() {
            out.push('&');
        } else {
            let standard = encoded.replace(',', "/");
            let bytes = base64::engine::general_purpose::STANDARD_NO_PAD
                .decode(standard.as_bytes())
                .ok()?;
            if bytes.len() % 2 != 0 {
                return None;
            }
            let units: Vec<u16> = bytes
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| u16::from_be_bytes(*pair))
                .collect();
            out.push_str(&String::from_utf16(&units).ok()?);
        }
        rest = after.get(end + 1..)?;
    }
    out.push_str(rest);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/archives/maildir")
    }

    fn rel(parts: &[&str]) -> Vec<OsString> {
        parts.iter().map(OsString::from).collect()
    }

    #[test]
    fn detects_cur_or_new_at_the_root() {
        assert!(is_maildir(&fixture()));
        assert!(!is_maildir(&fixture().join(".Sent").join("cur")));
        let tmp = tempfile::tempdir().expect("tempdir");
        assert!(!is_maildir(tmp.path()));
        std::fs::create_dir(tmp.path().join("new")).expect("mkdir");
        assert!(is_maildir(tmp.path()));
    }

    #[test]
    fn labels_follow_both_layouts() {
        assert_eq!(label_for(&[]), "Inbox");
        assert_eq!(label_for(&rel(&[".Sent"])), "Sent");
        assert_eq!(label_for(&rel(&[".Archive.2020"])), "Archive/2020");
        assert_eq!(label_for(&rel(&["Archive", "2020"])), "Archive/2020");
        assert_eq!(label_for(&rel(&["Mr.Smith"])), "Mr.Smith");
        assert_eq!(label_for(&rel(&[".Envoy&AOk-s"])), "Envoyés");
        assert_eq!(label_for(&rel(&[".A&-B"])), "A&B");
        assert_eq!(label_for(&rel(&[".Bad&AOk"])), "Bad&AOk");
        assert_eq!(label_for(&rel(&["Tab\there"])), "Tab here");
        assert_eq!(label_for(&rel(&["."])), "Inbox");
    }

    #[test]
    fn modified_utf7_decoding() {
        assert_eq!(decode_modified_utf7("Plain").as_deref(), Some("Plain"));
        assert_eq!(
            decode_modified_utf7("&ZeVnLIqe-").as_deref(),
            Some("\u{65e5}\u{672c}\u{8a9e}")
        );
        assert_eq!(decode_modified_utf7("a&-b").as_deref(), Some("a&b"));
        assert_eq!(decode_modified_utf7("&AOk"), None);
        assert_eq!(decode_modified_utf7("&A-"), None);
    }

    #[test]
    fn walk_lists_cur_and_new_of_every_mailbox_folder() {
        let listing = walk(&fixture(), 100, &AtomicBool::new(false)).expect("walk");
        let found: Vec<(String, String)> = listing
            .files
            .iter()
            .map(|f| {
                (
                    f.path
                        .strip_prefix(fixture())
                        .expect("inside")
                        .to_string_lossy()
                        .replace('\\', "/"),
                    f.label.as_deref().unwrap_or_default().to_string(),
                )
            })
            .collect();
        let expected = [
            (
                ".Archive.2020/cur/1764583205.M5P100.example",
                "Archive/2020",
            ),
            (".Envoy&AOk-s/cur/1764583206.M6P100.example", "Envoyés"),
            (".Sent/cur/1764583204.M4P100.example", "Sent"),
            (
                "Projects/Alpha/new/1764583207.M7P100.example",
                "Projects/Alpha",
            ),
            ("cur/1764583201.M1P100.example,S=200", "Inbox"),
            ("new/1764583202.M2P100.example", "Inbox"),
        ];
        let expected: Vec<(String, String)> = expected
            .iter()
            .map(|(p, l)| (p.to_string(), l.to_string()))
            .collect();
        assert_eq!(found, expected);
        assert_eq!(listing.unreadable, 0);
        assert!(probe(&fixture()).is_ok());
    }

    #[test]
    fn empty_maildir_has_no_mail_files() {
        let tmp = tempfile::tempdir().expect("tempdir");
        for name in ["cur", "new", "tmp"] {
            std::fs::create_dir(tmp.path().join(name)).expect("mkdir");
        }
        std::fs::write(tmp.path().join("tmp").join("1.x"), "From: a\n\nb\n").expect("write");
        std::fs::write(tmp.path().join("cur").join(".DS_Store"), "x").expect("write");
        let code = |e: AppError| e.code().map(ErrorCode::as_str);
        assert_eq!(
            code(walk(tmp.path(), 10, &AtomicBool::new(false)).expect_err("empty")),
            Some("no_mail_files_in_folder")
        );
        assert_eq!(
            code(probe(tmp.path()).expect_err("empty")),
            Some("no_mail_files_in_folder")
        );
    }

    #[test]
    fn cap_and_cancel() {
        let code = walk(&fixture(), 5, &AtomicBool::new(false))
            .expect_err("cap")
            .code()
            .map(ErrorCode::as_str);
        assert_eq!(code, Some("too_many_files"));
        assert!(matches!(
            walk(&fixture(), 100, &AtomicBool::new(true)),
            Err(AppError::Cancelled)
        ));
    }

    #[cfg(unix)]
    #[test]
    fn flags_in_names_are_ignored_and_links_not_followed() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path().join("box");
        std::fs::create_dir_all(root.join("cur")).expect("mkdir");
        let flagged = root.join("cur").join("1764583201.M1P1.host:2,RS");
        std::fs::write(&flagged, "From: a@example.com\nSubject: s\n\nbody\n").expect("write");
        let outside = tmp.path().join("outside");
        std::fs::create_dir_all(outside.join("cur")).expect("mkdir");
        std::fs::write(outside.join("cur").join("1.x"), "From: b\n\nc\n").expect("write");
        std::os::unix::fs::symlink(&outside, root.join(".Linked")).expect("symlink");
        let listing = walk(&root, 10, &AtomicBool::new(false)).expect("walk");
        assert_eq!(listing.files.len(), 1);
        assert_eq!(listing.files[0].path, flagged);
        assert_eq!(listing.files[0].label.as_deref(), Some("Inbox"));
    }
}
