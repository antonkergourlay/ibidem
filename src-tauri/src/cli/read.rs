//! Read commands of v0.10 (spec `docs/superpowers/specs/2026-12-06-cli-complete-design.md`,
//! sections 4.4, 5.2 and 7): `--count`, `--raw`, `--save-attachment`, `--suggest-senders` and
//! `--list-archive`.
//!
//! They are class R: they read the data folder through the read-only catalog
//! ([`crate::mcp::catalog::ReadyMailbox`]), never open or probe the instance lock, never build an
//! `AppState` and never write in the data folder. `--raw --out` and `--save-attachment --out`
//! write one file outside the data and logs folders, never over the mail of a registered mailbox
//! and never over an existing file without `--overwrite`. `--list-archive` reads no data folder.

use std::io::IsTerminal;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::args::{OutTarget, ReadCmd};
use super::render::{self, cell, table};
use super::{
    CliError, Invocation, Reply, clean, from_tool, load, open, out_folder, outside_app_folders,
};
use crate::error::AppError;
use crate::index::{SearchOptions, SortOrder};
use crate::mcp::catalog::{ReadyMailbox, Registry};
use crate::mcp::tools::{self, Ctx};

pub fn run(invocation: &Invocation, command: &ReadCmd) -> Result<Reply, CliError> {
    match command {
        ReadCmd::Count { mailbox, query } => count(invocation, mailbox, query),
        ReadCmd::Raw {
            mailbox,
            id,
            out,
            overwrite,
        } => raw(invocation, mailbox, *id, out.as_deref(), *overwrite),
        ReadCmd::SaveAttachment {
            mailbox,
            id,
            index,
            out,
            file_name,
            overwrite,
        } => save_attachment(
            invocation,
            mailbox,
            (*id, *index),
            out,
            file_name.as_deref(),
            *overwrite,
        ),
        ReadCmd::SuggestSenders { mailbox, prefix } => suggest_senders(invocation, mailbox, prefix),
        ReadCmd::ListArchive { path } => list_archive(path),
    }
}

// ------------------------------------------------------------------ --count

/// `--count`: the total of the query, `tag:` and `folder:` resolved like `--search`
/// (`preview_query_count` of the app). Text: the number alone; warnings on stderr.
fn count(invocation: &Invocation, arg: &str, query: &str) -> Result<Reply, CliError> {
    let (ctx, registry) = load(invocation)?;
    let mailbox = open(&ctx, &registry, arg)?;
    let mut parsed = crate::query::parse(query);
    let store = mailbox.annotations_for_query(&parsed.root);
    let annotation_warnings = store.resolve_query(&mut parsed.root);
    let opts = SearchOptions {
        offset: 0,
        limit: 0,
        sort: SortOrder::default(),
        with_snippets: false,
    };
    let mut response = mailbox
        .index
        .search(&parsed, &opts)
        .map_err(|e| from_tool(&ctx, &mailbox, tools::internal("count", e), None))?;
    for warning in annotation_warnings {
        crate::query::push_warning(&mut response.warnings, warning);
    }
    let mut value = json!({ "total": response.total });
    if !response.warnings.is_empty() {
        value["warnings"] = serde_json::to_value(&response.warnings)
            .map_err(|e| CliError::Output(format!("cannot write the output: {e}")))?;
    }
    let notes: Vec<String> = response
        .warnings
        .iter()
        .map(|w| format!("warning: {}: {}", w.code, clean(&w.message)))
        .collect();
    let mut reply = Reply::text(value, format!("{}\n", response.total));
    for line in notes {
        reply = reply.note(line);
    }
    Ok(reply)
}

// ------------------------------------------------------------------ --raw

/// `--raw`: the exact bytes of a message (envelope line included). To standard output (shown
/// safely on a terminal), into `--out FILE` (JSON `{ id, size, path }`), or as JSON
/// `{ id, size, raw }`.
fn raw(
    invocation: &Invocation,
    arg: &str,
    id: u64,
    out: Option<&Path>,
    overwrite: bool,
) -> Result<Reply, CliError> {
    let (ctx, registry) = load(invocation)?;
    let mailbox = open(&ctx, &registry, arg)?;
    let dest = out
        .map(|file| out_file(&ctx, &registry, file, overwrite))
        .transpose()?;
    let bytes = message_bytes(&ctx, &mailbox, id)?;
    let size = bytes.len();
    if let Some(dest) = dest {
        write_file(&dest, &bytes, overwrite, false)?;
        let path = dest.to_string_lossy().into_owned();
        let text = saved_line(&dest, size);
        return Ok(Reply::text(
            json!({ "id": id, "size": size, "path": path }),
            text,
        ));
    }
    if invocation.json {
        let raw = String::from_utf8_lossy(&bytes).into_owned();
        return Ok(Reply::text(
            json!({ "id": id, "size": size, "raw": raw }),
            String::new(),
        ));
    }
    if std::io::stdout().is_terminal() {
        let (shown, replaced) = for_terminal(&bytes);
        let mut reply = Reply::text(Value::Null, shown);
        if replaced > 0 {
            reply = reply.note(terminal_note(replaced));
        }
        return Ok(reply);
    }
    Ok(Reply::bytes(Value::Null, bytes))
}

/// Every byte of message `id`, reread from the mail after checking it is the indexed file.
fn message_bytes(ctx: &Ctx, mailbox: &ReadyMailbox, id: u64) -> Result<Vec<u8>, CliError> {
    let (_, length) = mailbox
        .location(id)
        .map_err(|e| from_tool(ctx, mailbox, e, Some(id)))?;
    let (bytes, _) = mailbox
        .read(id, length)
        .map_err(|e| from_tool(ctx, mailbox, e, Some(id)))?;
    Ok(bytes)
}

/// The text shown on a terminal for `bytes`: invalid UTF-8 replaced, and every control
/// character other than tab, carriage return and line feed (escape sequences included) shown
/// as `?`. Returns the text and the number of control characters replaced.
fn for_terminal(bytes: &[u8]) -> (String, usize) {
    let mut replaced = 0;
    let shown = String::from_utf8_lossy(bytes)
        .chars()
        .map(|c| {
            if c.is_control() && !matches!(c, '\t' | '\r' | '\n') {
                replaced += 1;
                '?'
            } else {
                c
            }
        })
        .collect();
    (shown, replaced)
}

fn terminal_note(replaced: usize) -> String {
    let what = if replaced == 1 {
        "1 control character is".to_string()
    } else {
        format!("{replaced} control characters are")
    };
    format!(
        "standard output is a terminal, so {what} shown as \"?\". Redirect the output or use \
         --out for the exact bytes."
    )
}

/// Destination of `--raw --out FILE`: a file name in an existing folder outside the data and
/// logs folders, not a folder, not the mail of a registered mailbox, and not an existing file
/// without `--overwrite`.
fn out_file(
    ctx: &Ctx,
    registry: &Registry,
    file: &Path,
    overwrite: bool,
) -> Result<PathBuf, CliError> {
    let shown = clean(&file.to_string_lossy());
    let name = file
        .file_name()
        .ok_or_else(|| CliError::Usage(format!("--out needs a file path (got {shown})")))?;
    let parent = match file.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    let dir = std::fs::canonicalize(parent)
        .ok()
        .filter(|d| d.is_dir())
        .ok_or_else(|| {
            CliError::Usage(format!(
                "--out must be a file in an existing folder (got {shown})"
            ))
        })?;
    outside_app_folders(ctx, &dir, "--out", file)?;
    let dest = dir.join(name);
    refuse_existing(&dest, overwrite)?;
    refuse_mailbox_source(ctx, registry, &dest)?;
    Ok(dest)
}

// ------------------------------------------------------------------ --save-attachment

/// `--save-attachment`: one attachment, decoded, into `--out <folder>` (the result of the MCP
/// tool `save_attachment`) or to standard output (`--out -`, the bytes alone).
fn save_attachment(
    invocation: &Invocation,
    arg: &str,
    (id, index): (u64, usize),
    out: &OutTarget,
    file_name: Option<&str>,
    overwrite: bool,
) -> Result<Reply, CliError> {
    let (ctx, registry) = load(invocation)?;
    let dir = match out {
        OutTarget::Dir(dir) => Some(out_folder(&ctx, dir, "--out")?),
        OutTarget::Stdout => None,
    };
    let mailbox = open(&ctx, &registry, arg)?;
    let (_, length) = mailbox
        .location(id)
        .map_err(|e| from_tool(&ctx, &mailbox, e, Some(id)))?;
    if length > crate::state::MAX_ATTACHMENT_SCAN_BYTES {
        return Err(CliError::Refused(format!(
            "message {id} is larger than {} MiB, too large to read its attachments here. Open it \
             in Mbox Viewer.",
            crate::state::MAX_ATTACHMENT_SCAN_BYTES / (1024 * 1024)
        )));
    }
    let raw = message_bytes(&ctx, &mailbox, id)?;
    // A corrupt message never crashes the command (the MIME parser is third-party code).
    let decoded =
        std::panic::catch_unwind(|| crate::mbox::attachment_bytes(&raw, index)).map_err(|_| {
            CliError::Refused(format!(
                "message {id} cannot be decoded, so its attachments cannot be read here. Open it \
                 in Mbox Viewer."
            ))
        })?;
    let (attachment, bytes) = decoded.map_err(|_| CliError::AttachmentNotFound(index))?;
    let Some(dir) = dir else {
        return Ok(Reply::bytes(Value::Null, bytes));
    };
    let name = match file_name {
        Some(name) => name.to_string(),
        None => crate::state::sanitize_filename(
            attachment.filename.as_deref(),
            &attachment.mime_type,
            index,
        ),
    };
    let dest = dir.join(&name);
    if dest.parent() != Some(dir.as_path()) {
        return Err(CliError::Usage(format!(
            "--file-name: \"{}\" is not a plain file name",
            clean(&name)
        )));
    }
    refuse_existing(&dest, overwrite)?;
    refuse_mailbox_source(&ctx, &registry, &dest)?;
    write_file(&dest, &bytes, overwrite, true)?;
    let text = saved_line(&dest, bytes.len());
    Ok(Reply::text(
        json!({
            "path": dest.to_string_lossy(),
            "file_name": name,
            "size": bytes.len(),
        }),
        text,
    ))
}

// ------------------------------------------------------------------ --suggest-senders

/// `--suggest-senders`: the sender addresses starting with the prefix, most frequent first
/// (`suggest_senders` of the app). Text `ADDRESS  NAME  COUNT`, the name taken from the newest
/// message of the sender.
fn suggest_senders(invocation: &Invocation, arg: &str, prefix: &str) -> Result<Reply, CliError> {
    let (ctx, registry) = load(invocation)?;
    let mailbox = open(&ctx, &registry, arg)?;
    let suggestions = mailbox
        .index
        .suggest_senders(prefix, crate::state::SUGGEST_LIMIT)
        .map_err(|e| from_tool(&ctx, &mailbox, tools::internal("suggestions", e), None))?;
    let rows: Vec<Vec<String>> = suggestions
        .iter()
        .map(|s| {
            vec![
                clean(&s.value),
                cell(&sender_name(&mailbox, &s.value).unwrap_or_default()),
                render::thousands(s.count),
            ]
        })
        .collect();
    let value = json!({ "suggestions": suggestions });
    Ok(Reply::text(
        value,
        table(&["ADDRESS", "NAME", "COUNT"], &rows),
    ))
}

/// Display name of `address` in the newest message it sent, if any.
fn sender_name(mailbox: &ReadyMailbox, address: &str) -> Option<String> {
    if address.is_empty()
        || address
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || matches!(c, '"' | '(' | ')'))
    {
        return None;
    }
    let parsed = crate::query::parse(&format!("from:{address}"));
    let opts = SearchOptions {
        offset: 0,
        limit: 1,
        sort: SortOrder::default(),
        with_snippets: false,
    };
    let response = mailbox.index.search(&parsed, &opts).ok()?;
    response
        .items
        .first()?
        .from
        .iter()
        .find(|a| {
            a.address
                .as_deref()
                .is_some_and(|a| a.eq_ignore_ascii_case(address))
        })
        .and_then(|a| a.name.clone())
        .filter(|name| !name.trim().is_empty())
}

// ------------------------------------------------------------------ --list-archive

/// `--list-archive`: the mailbox entries of a `.zip` archive (`list_archive` of the app). Reads
/// the archive only, never the data folder.
fn list_archive(path: &Path) -> Result<Reply, CliError> {
    let canonical = std::fs::canonicalize(path).map_err(|e| {
        CliError::App(AppError::Io(std::io::Error::new(
            e.kind(),
            format!("{}: {e}", path.display()),
        )))
    })?;
    let listing = crate::import::archive::list_archive(&canonical)?;
    let rows: Vec<Vec<String>> = listing
        .entries
        .iter()
        .map(|entry| {
            // The full name: it is the value of --entry.
            vec![
                clean(&entry.name),
                render::enum_name(&entry.kind),
                render::size(entry.size),
            ]
        })
        .collect();
    let value = serde_json::to_value(&listing)
        .map_err(|e| CliError::Output(format!("cannot write the output: {e}")))?;
    Ok(Reply::text(value, table(&["ENTRY", "KIND", "SIZE"], &rows)))
}

// ------------------------------------------------------------------ shared helpers

/// Refuses a folder, and an existing file without `--overwrite` (exit 4).
fn refuse_existing(dest: &Path, overwrite: bool) -> Result<(), CliError> {
    if dest.is_dir() {
        return Err(CliError::Output(format!(
            "{} is a folder: choose a file name",
            dest.display()
        )));
    }
    if !overwrite && std::fs::symlink_metadata(dest).is_ok() {
        return Err(CliError::Output(format!(
            "{} already exists: pass --overwrite to replace it, or choose another name",
            dest.display()
        )));
    }
    Ok(())
}

/// The protection of `--export` ([`super::refuse_mailbox_source`]): never over the mail of a
/// registered mailbox, never inside the source folder of a folder mailbox.
fn refuse_mailbox_source(ctx: &Ctx, registry: &Registry, dest: &Path) -> Result<(), CliError> {
    super::refuse_mailbox_source(ctx, registry, dest, "the command line", "--out")
}

/// Writes `bytes` to `dest` atomically (temporary file, then rename). Without `overwrite` the
/// existence check is repeated right before the rename; `downloaded` marks the file as
/// downloaded (quarantine, Mark-of-the-Web), as the app does for a saved attachment.
fn write_file(
    dest: &Path,
    bytes: &[u8],
    overwrite: bool,
    downloaded: bool,
) -> Result<(), CliError> {
    let result = crate::state::write_atomic_with(dest, bytes, |tmp| {
        if downloaded {
            crate::state::mark_downloaded_best_effort(tmp)?;
        }
        if !overwrite && std::fs::symlink_metadata(dest).is_ok() {
            return Err(AppError::Other(format!(
                "{} already exists: pass --overwrite to replace it, or choose another name",
                dest.display()
            )));
        }
        Ok(())
    });
    result.map_err(|e| match e {
        AppError::Other(message) => CliError::Output(message),
        e => CliError::Output(format!("cannot write {}: {e}", dest.display())),
    })
}

/// `Saved <path> (<size>).`
fn saved_line(dest: &Path, size: usize) -> String {
    format!(
        "Saved {} ({}).\n",
        dest.display(),
        render::size(u64::try_from(size).unwrap_or(u64::MAX))
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_terminal_sees_control_characters_as_question_marks() {
        let (shown, replaced) = for_terminal(b"Subject: hi\x1b[31m\r\n\tbody\x07\x00end\x7f\n");
        assert_eq!(shown, "Subject: hi?[31m\r\n\tbody??end?\n");
        assert_eq!(replaced, 4);
        // C1 controls (CSI as U+009B) are replaced too; invalid UTF-8 is not a control.
        let (shown, replaced) = for_terminal("a\u{9b}2Jb".as_bytes());
        assert_eq!(shown, "a?2Jb");
        assert_eq!(replaced, 1);
        let (shown, replaced) = for_terminal(b"caf\xe9\n");
        assert_eq!(shown, "caf\u{fffd}\n");
        assert_eq!(replaced, 0);
        assert!(terminal_note(1).contains("1 control character is"));
        assert!(terminal_note(3).contains("3 control characters are"));
    }

    #[test]
    fn sizes_and_saved_lines() {
        assert_eq!(
            saved_line(Path::new("/tmp/m.eml"), 10),
            "Saved /tmp/m.eml (10 B).\n"
        );
        assert_eq!(
            saved_line(Path::new("/tmp/m.eml"), 3 * 1024 * 1024),
            "Saved /tmp/m.eml (3.0 MB).\n"
        );
    }

    #[test]
    fn a_write_without_overwrite_never_replaces_a_file() {
        let tmp = tempfile::tempdir().expect("tmp");
        let dest = tmp.path().join("m.eml");
        write_file(&dest, b"one", false, false).expect("first write");
        assert_eq!(std::fs::read(&dest).expect("read"), b"one");
        let error = write_file(&dest, b"two", false, false).expect_err("exists");
        assert_eq!(error.exit_code(), super::super::EXIT_OUTPUT);
        assert_eq!(std::fs::read(&dest).expect("read"), b"one");
        write_file(&dest, b"two", true, false).expect("overwrite");
        assert_eq!(std::fs::read(&dest).expect("read"), b"two");
        assert_eq!(
            std::fs::read_dir(tmp.path()).expect("dir").count(),
            1,
            "no temporary file left"
        );
        assert!(refuse_existing(&dest, false).is_err());
        assert!(refuse_existing(&dest, true).is_ok());
        assert_eq!(
            refuse_existing(tmp.path(), true).map_err(|e| e.exit_code()),
            Err(super::super::EXIT_OUTPUT)
        );
    }
}
