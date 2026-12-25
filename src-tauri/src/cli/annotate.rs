//! Tag and folder commands, annotation class (spec
//! `docs/superpowers/specs/2026-12-06-cli-complete-design.md`, sections 4.5, 5.2, 7 and 8).
//!
//! They never build an `AppState` and never open the instance lock, so they work while the app
//! runs. Each command opens the ready mailbox through the catalog, loads its annotations without
//! side effects (`AnnotationStore::load_read_only`: a corrupt file is refused and never set
//! aside), installs a write check that rereads `mailboxes.json` under the annotations lock (a
//! write never recreates the annotations of a removed mailbox), computes the message keys of a
//! selection from the index outside the lock, then makes every change in one transaction.

use std::collections::HashSet;

use serde_json::{Map, Value, json};

use super::args::{AnnotateCmd, BulkSelection, MAX_BULK_IDS};
use super::{CliError, Invocation, PROGRAM, Reply, clean, load, open, render, stdin_ids};
use crate::annotations::{
    AnnotationStore, FOLDER_ADD_CAP, RefreshScope, TAG_COLOR_COUNT, WriteCheck, check_folder_cap,
    dynamic_folder_not_editable, folder_not_found, tag_not_found, unique_keys,
};
use crate::error::AppError;
use crate::index::MatchingKeys;
use crate::mcp::catalog::{ReadyMailbox, Registry};
use crate::mcp::tools;
use crate::messages::ErrorCode;

/// Unknown ids listed on stderr before the rest is only counted.
const MAX_LISTED_IDS: usize = 20;

pub fn run(invocation: &Invocation, command: &AnnotateCmd) -> Result<Reply, CliError> {
    match command {
        AnnotateCmd::CreateTag {
            mailbox,
            name,
            color,
        } => create_tag(invocation, mailbox, name, *color),
        AnnotateCmd::UpdateTag {
            mailbox,
            tag,
            name,
            color,
        } => update_tag(invocation, mailbox, tag, name.as_deref(), *color),
        AnnotateCmd::DeleteTag { mailbox, tag, yes } => delete_tag(invocation, mailbox, tag, *yes),
        AnnotateCmd::AddTag {
            mailbox,
            tags,
            selection,
            dry_run,
        } => bulk_tags(invocation, mailbox, tags, selection, *dry_run, true),
        AnnotateCmd::RemoveTag {
            mailbox,
            tags,
            selection,
            dry_run,
        } => bulk_tags(invocation, mailbox, tags, selection, *dry_run, false),
        AnnotateCmd::CreateFolder {
            mailbox,
            name,
            query,
        } => create_folder(invocation, mailbox, name, query.as_deref()),
        AnnotateCmd::CreateDynamicFolder {
            mailbox,
            name,
            query,
        } => create_dynamic_folder(invocation, mailbox, name, query),
        AnnotateCmd::RenameFolder {
            mailbox,
            folder,
            name,
        } => rename_folder(invocation, mailbox, folder, name),
        AnnotateCmd::DeleteFolder {
            mailbox,
            folder,
            yes,
        } => delete_folder(invocation, mailbox, folder, *yes),
        AnnotateCmd::AddToFolder {
            mailbox,
            folder,
            selection,
            dry_run,
        } => bulk_folder(invocation, mailbox, folder, selection, *dry_run, true),
        AnnotateCmd::RemoveFromFolder {
            mailbox,
            folder,
            selection,
            dry_run,
        } => bulk_folder(invocation, mailbox, folder, selection, *dry_run, false),
        AnnotateCmd::SetFolderQuery {
            mailbox,
            folder,
            query,
        } => set_folder_query(invocation, mailbox, folder, query),
        AnnotateCmd::RefreshFolders { mailbox, folders } => {
            refresh_folders(invocation, mailbox, folders)
        }
    }
}

// ------------------------------------------------------------------ shared steps

/// A ready mailbox and its annotations, opened for writing.
struct Target {
    mailbox: ReadyMailbox,
    store: AnnotationStore,
}

/// Opens the mailbox `arg` and its annotations: an unreadable file is refused (exit 1), every
/// annotated key is resolved for the opened index, and the write check is installed.
fn target(invocation: &Invocation, arg: &str) -> Result<Target, CliError> {
    let (ctx, registry) = load(invocation)?;
    let mailbox = open(&ctx, &registry, arg)?;
    let mut store = AnnotationStore::load_read_only(mailbox.annotations_path());
    if store.is_unavailable() {
        return Err(CliError::AnnotationsUnreadable(clean(&mailbox.name)));
    }
    store.set_index_generation(Some(mailbox.index.generation()));
    store
        .ensure_resolution(&mailbox.index)
        .map_err(|_| CliError::Unreadable(clean(&mailbox.name)))?;
    let data = ctx.dirs.data.clone();
    let id = mailbox.meta.id.clone();
    store.set_write_check(Some(WriteCheck::new(move || {
        // A missing, unreadable or corrupt registry fails closed.
        if Registry::load(&data).get(&id).is_some() {
            Ok(())
        } else {
            Err(AppError::MailboxNotFound(id.clone()))
        }
    })));
    Ok(Target { mailbox, store })
}

/// Error of a write transaction: the mailbox removed meanwhile (write check), else the engine
/// error.
fn write_error(mailbox: &ReadyMailbox, error: AppError) -> CliError {
    match error {
        AppError::MailboxNotFound(_) => CliError::Refused(format!(
            "the mailbox \"{}\" was removed from Mbox Viewer while the command ran, so nothing \
             was changed.",
            clean(&mailbox.name)
        )),
        other => CliError::App(other),
    }
}

/// Id of the tag `reference` (id, or name in any case).
fn tag_id(store: &AnnotationStore, reference: &str) -> Result<String, AppError> {
    store
        .tag_by_ref(reference.trim())
        .map(|tag| tag.id.clone())
        .ok_or_else(|| tag_not_found(&clean(reference)))
}

/// Id of the folder `reference` (id, or name in any case).
fn folder_id(store: &AnnotationStore, reference: &str) -> Result<String, AppError> {
    store
        .folder_by_ref(reference.trim())
        .map(|folder| folder.id.clone())
        .ok_or_else(|| folder_not_found(&clean(reference)))
}

/// Id of the folder `reference` if its membership can be edited by hand.
fn editable_folder_id(store: &AnnotationStore, reference: &str) -> Result<String, AppError> {
    let id = folder_id(store, reference)?;
    match store.data().folders.iter().find(|f| f.id == id) {
        Some(folder) if !folder.is_static() => Err(dynamic_folder_not_editable(&folder.name)),
        _ => Ok(id),
    }
}

/// The `list_tags_and_folders` items of `list` (`tags` or `folders`) with the ids `ids`, in
/// that order, read again from disk (`Null` for an item that is gone).
fn listed(mailbox: &ReadyMailbox, list: &str, ids: &[String]) -> Vec<Value> {
    let view = tools::tags_and_folders_view(mailbox);
    let items = view[list].as_array().cloned().unwrap_or_default();
    ids.iter()
        .map(|id| {
            items
                .iter()
                .find(|item| item["id"] == id.as_str())
                .cloned()
                .unwrap_or(Value::Null)
        })
        .collect()
}

/// [`listed`] for one item.
fn listed_one(mailbox: &ReadyMailbox, list: &str, id: &str) -> Value {
    listed(mailbox, list, &[id.to_string()])
        .pop()
        .unwrap_or(Value::Null)
}

fn name_of(item: &Value) -> String {
    clean(item["name"].as_str().unwrap_or_default())
}

fn count_of(item: &Value) -> u64 {
    item["count"].as_u64().unwrap_or(0)
}

/// `no message`, `1 message`, `1,204 messages`.
fn messages(n: u64) -> String {
    match n {
        0 => "no message".to_string(),
        1 => "1 message".to_string(),
        n => format!("{} messages", render::thousands(n)),
    }
}

/// `"a"`, `"a" and "b"`, `"a", "b" and "c"`.
fn quoted_list(names: &[String]) -> String {
    let quoted: Vec<String> = names.iter().map(|n| format!("\"{}\"", clean(n))).collect();
    match quoted.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        Some((last, _)) => last.clone(),
        None => String::new(),
    }
}

// ------------------------------------------------------------------ selections

/// Messages of a bulk selection: `(id, key)` of each, the ids not found, the query warnings.
struct Selected {
    pairs: Vec<(u64, String)>,
    unknown: Vec<u64>,
    warnings: Vec<crate::query::Warning>,
}

impl Selected {
    fn matched(&self) -> usize {
        self.pairs
            .iter()
            .map(|(id, _)| *id)
            .collect::<HashSet<u64>>()
            .len()
    }

    /// stderr lines: the unknown ids (bounded), then the query warnings.
    fn notes(&self) -> Vec<String> {
        let mut lines = Vec::new();
        if !self.unknown.is_empty() {
            let shown: Vec<String> = self
                .unknown
                .iter()
                .take(MAX_LISTED_IDS)
                .map(u64::to_string)
                .collect();
            let mut line = format!(
                "warning: message_not_found: these ids were not found: {}",
                shown.join(", ")
            );
            if self.unknown.len() > MAX_LISTED_IDS {
                line.push_str(&format!(
                    " and {} more",
                    render::thousands((self.unknown.len() - MAX_LISTED_IDS) as u64)
                ));
            }
            lines.push(line);
        }
        lines.extend(render::warnings(&json!({ "warnings": self.warnings })));
        lines
    }
}

/// Resolves a selection outside the annotations lock. Every given id unknown: exit 1.
fn select(target: &Target, selection: &BulkSelection) -> Result<Selected, CliError> {
    let mailbox = &target.mailbox;
    let unreadable = |_| CliError::Unreadable(clean(&mailbox.name));
    match selection {
        BulkSelection::Ids(ids) => by_ids(mailbox, ids),
        BulkSelection::IdsFromStdin => by_ids(mailbox, &stdin_ids(MAX_BULK_IDS)?),
        BulkSelection::Query(query) => query_pairs(target, query),
        BulkSelection::Folder(reference) => {
            let id = folder_id(&target.store, reference)?;
            let ids = target.store.ids_in_folder(&id);
            let pairs = mailbox.index.keys_for_ids(&ids).map_err(unreadable)?;
            Ok(Selected {
                pairs,
                unknown: Vec::new(),
                warnings: Vec::new(),
            })
        }
    }
}

fn by_ids(mailbox: &ReadyMailbox, ids: &[u64]) -> Result<Selected, CliError> {
    let pairs = mailbox
        .index
        .keys_for_ids(ids)
        .map_err(|_| CliError::Unreadable(clean(&mailbox.name)))?;
    let known: HashSet<u64> = pairs.iter().map(|(id, _)| *id).collect();
    if known.is_empty() {
        return Err(CliError::Refused(format!(
            "none of the given ids exists in mailbox \"{}\", so nothing was changed. Run \
             \"{PROGRAM} --search\" for the message ids.",
            clean(&mailbox.name)
        )));
    }
    let unknown = ids
        .iter()
        .copied()
        .filter(|id| !known.contains(id))
        .collect();
    Ok(Selected {
        pairs,
        unknown,
        warnings: Vec::new(),
    })
}

/// Messages matching `query`, its `tag:` and `folder:` terms resolved with the annotations;
/// `folder_cap` above [`FOLDER_ADD_CAP`] matches.
fn query_pairs(target: &Target, query: &str) -> Result<Selected, CliError> {
    let mut parsed = crate::query::parse(query);
    let mut warnings = target.store.resolve_query(&mut parsed.root);
    for warning in &parsed.warnings {
        if !warnings.contains(warning) {
            warnings.push(warning.clone());
        }
    }
    match target
        .mailbox
        .index
        .keys_matching(&parsed, FOLDER_ADD_CAP)
        .map_err(CliError::App)?
    {
        MatchingKeys::TooMany(total) => Err(CliError::App(AppError::coded(
            ErrorCode::FolderCap,
            [
                ("count", total.to_string()),
                ("max", FOLDER_ADD_CAP.to_string()),
            ],
        ))),
        MatchingKeys::Found(pairs) => Ok(Selected {
            pairs,
            unknown: Vec::new(),
            warnings,
        }),
    }
}

/// `--dry-run` result: what matches, nothing written.
fn dry_run_reply(selected: &Selected) -> Reply {
    let matched = selected.matched() as u64;
    let sentence = match matched {
        0 => "No message matches".to_string(),
        1 => "1 message matches".to_string(),
        n => format!("{} messages match", render::thousands(n)),
    };
    let reply = Reply::text(
        json!({ "matched": matched, "unknown_ids": selected.unknown, "dry_run": true }),
        format!("{sentence}; nothing was changed (--dry-run).\n"),
    );
    with_notes(reply, selected.notes())
}

fn with_notes(reply: Reply, notes: Vec<String>) -> Reply {
    notes.into_iter().fold(reply, Reply::note)
}

/// Result of a bulk write; `done` is the sentence when something changed.
fn bulk_reply(selected: &Selected, updated: u64, done: String) -> Reply {
    let matched = selected.matched() as u64;
    let text = if matched == 0 {
        "No message matches; nothing was changed.".to_string()
    } else if updated == 0 {
        match matched {
            1 => "The matching message was already up to date; nothing was changed.".to_string(),
            n => format!(
                "The {} matching messages were already up to date; nothing was changed.",
                render::thousands(n)
            ),
        }
    } else if updated < matched {
        format!(
            "{done} (the other {} already up to date).",
            match matched - updated {
                1 => "matching message was".to_string(),
                n => format!("{} matching messages were", render::thousands(n)),
            }
        )
    } else {
        format!("{done}.")
    };
    let reply = Reply::text(
        json!({ "updated": updated, "unknown_ids": selected.unknown, "matched": matched }),
        format!("{text}\n"),
    );
    with_notes(reply, selected.notes())
}

/// Number of messages of `pairs` whose key `changes`.
fn changed_messages(pairs: &[(u64, String)], changes: impl Fn(&str) -> bool) -> u64 {
    let mut seen = HashSet::new();
    pairs
        .iter()
        .filter(|(id, key)| changes(key) && seen.insert(*id))
        .count() as u64
}

// ------------------------------------------------------------------ tags

fn create_tag(
    invocation: &Invocation,
    mailbox: &str,
    name: &str,
    color: Option<u8>,
) -> Result<Reply, CliError> {
    let Target { mailbox, mut store } = target(invocation, mailbox)?;
    let (id, name, color, created) = store
        .transact(|s| {
            if let Some(tag) = s.tag_by_name(name) {
                return Ok((tag.id.clone(), tag.name.clone(), tag.color, false));
            }
            let color = color.unwrap_or_else(|| {
                u8::try_from(s.data().tags.len() % usize::from(TAG_COLOR_COUNT)).unwrap_or(0)
            });
            let id = s.create_tag(name, color)?;
            let stored = s
                .data()
                .tags
                .iter()
                .find(|t| t.id == id)
                .map(|t| t.name.clone())
                .unwrap_or_default();
            Ok((id, stored, color, true))
        })
        .map_err(|e| write_error(&mailbox, e))?;
    let name = clean(&name);
    let text = if created {
        format!("Created the tag \"{name}\".\n")
    } else {
        format!("The tag \"{name}\" already exists; nothing was changed.\n")
    };
    Ok(Reply::text(
        json!({ "tag": { "id": clean(&id), "name": name, "color": color }, "created": created }),
        text,
    ))
}

fn update_tag(
    invocation: &Invocation,
    mailbox: &str,
    tag: &str,
    name: Option<&str>,
    color: Option<u8>,
) -> Result<Reply, CliError> {
    let Target { mailbox, mut store } = target(invocation, mailbox)?;
    let id = store
        .transact(|s| {
            let id = tag_id(s, tag)?;
            s.update_tag(&id, name, color)?;
            Ok(id)
        })
        .map_err(|e| write_error(&mailbox, e))?;
    let item = listed_one(&mailbox, "tags", &id);
    let text = format!("Updated the tag \"{}\".\n", name_of(&item));
    Ok(Reply::text(json!({ "tag": item }), text))
}

fn delete_tag(
    invocation: &Invocation,
    mailbox: &str,
    tag: &str,
    yes: bool,
) -> Result<Reply, CliError> {
    let Target { mailbox, mut store } = target(invocation, mailbox)?;
    let id = tag_id(&store, tag)?;
    let item = listed_one(&mailbox, "tags", &id);
    let name = name_of(&item);
    let count = count_of(&item);
    if !yes {
        return Err(CliError::NeedsYes(format!(
            "--delete-tag would remove the tag \"{name}\" from {}. Run the command again with \
             --yes to confirm.",
            messages(count)
        )));
    }
    store
        .transact(|s| {
            let id = tag_id(s, &id)?;
            s.delete_tag(&id)
        })
        .map_err(|e| write_error(&mailbox, e))?;
    let text = format!(
        "Deleted the tag \"{name}\" (it was on {}).\n",
        messages(count)
    );
    Ok(Reply::text(json!({ "tag": item, "deleted": true }), text))
}

fn bulk_tags(
    invocation: &Invocation,
    mailbox: &str,
    tags: &[String],
    selection: &BulkSelection,
    dry_run: bool,
    add: bool,
) -> Result<Reply, CliError> {
    let target = target(invocation, mailbox)?;
    let names = tags
        .iter()
        .map(|reference| {
            let id = tag_id(&target.store, reference)?;
            Ok(target
                .store
                .data()
                .tags
                .iter()
                .find(|t| t.id == id)
                .map(|t| t.name.clone())
                .unwrap_or_default())
        })
        .collect::<Result<Vec<String>, AppError>>()?;
    let selected = select(&target, selection)?;
    if dry_run {
        return Ok(dry_run_reply(&selected));
    }
    let Target { mailbox, mut store } = target;
    let keys = unique_keys(selected.pairs.clone());
    let updated = if keys.is_empty() {
        0
    } else {
        store
            .transact(|s| {
                let ids = tags
                    .iter()
                    .map(|reference| tag_id(s, reference))
                    .collect::<Result<Vec<String>, AppError>>()?;
                let changed = changed_messages(&selected.pairs, |key| {
                    let current = s
                        .data()
                        .messages
                        .get(key)
                        .map(|refs| refs.tags.as_slice())
                        .unwrap_or_default();
                    if add {
                        ids.iter().any(|id| !current.contains(id))
                    } else {
                        ids.iter().any(|id| current.contains(id))
                    }
                });
                if changed > 0 {
                    let (on, off) = if add {
                        (ids, Vec::new())
                    } else {
                        (Vec::new(), ids)
                    };
                    s.set_tags(&keys, &on, &off)?;
                }
                Ok(changed)
            })
            .map_err(|e| write_error(&mailbox, e))?
    };
    let done = if add {
        format!("Tagged {} with {}", messages(updated), quoted_list(&names))
    } else {
        format!("Took {} off {}", quoted_list(&names), messages(updated))
    };
    Ok(bulk_reply(&selected, updated, done))
}

// ------------------------------------------------------------------ folders

/// `{ id, name, query? }` of a folder (the MCP `create_folder` shape).
fn folder_json(id: &str, name: &str, query: Option<&str>) -> Value {
    let mut folder = Map::new();
    folder.insert("id".into(), json!(clean(id)));
    folder.insert("name".into(), json!(clean(name)));
    if let Some(query) = query {
        folder.insert("query".into(), json!(clean(query)));
    }
    Value::Object(folder)
}

fn create_folder(
    invocation: &Invocation,
    mailbox: &str,
    name: &str,
    query: Option<&str>,
) -> Result<Reply, CliError> {
    let target = target(invocation, mailbox)?;
    let selected = query.map(|q| query_pairs(&target, q)).transpose()?;
    let Target { mailbox, mut store } = target;
    let (id, name, stored_query, created) = store
        .transact(|s| {
            if let Some(folder) = s.folder_by_name(name) {
                if !folder.is_static() {
                    return Err(AppError::coded(
                        ErrorCode::FolderExists,
                        [("name", folder.name.clone())],
                    ));
                }
                return Ok((
                    folder.id.clone(),
                    folder.name.clone(),
                    folder.query.clone(),
                    false,
                ));
            }
            let id = s.create_folder(name, query)?;
            if let Some(selected) = &selected {
                let keys = unique_keys(selected.pairs.clone());
                if !keys.is_empty() {
                    s.add_to_folder(&id, &keys)?;
                }
            }
            let folder = s.data().folders.iter().find(|f| f.id == id);
            Ok((
                id.clone(),
                folder.map(|f| f.name.clone()).unwrap_or_default(),
                folder.and_then(|f| f.query.clone()),
                true,
            ))
        })
        .map_err(|e| write_error(&mailbox, e))?;
    let mut value = json!({
        "folder": folder_json(&id, &name, stored_query.as_deref()),
        "created": created,
    });
    let added = match (&selected, created) {
        (Some(selected), true) => Some(selected.matched() as u64),
        (Some(_), false) => Some(0),
        (None, _) => None,
    };
    if let Some(added) = added {
        value["added"] = json!(added);
    }
    let name = clean(&name);
    let text = match (created, added) {
        (true, Some(added)) => format!(
            "Created the folder \"{name}\" and filed {} in it.\n",
            messages(added)
        ),
        (true, None) => format!("Created the folder \"{name}\".\n"),
        (false, _) => format!("The folder \"{name}\" already exists; nothing was changed.\n"),
    };
    let notes = selected.map(|s| s.notes()).unwrap_or_default();
    Ok(with_notes(Reply::text(value, text), notes))
}

fn create_dynamic_folder(
    invocation: &Invocation,
    mailbox: &str,
    name: &str,
    query: &str,
) -> Result<Reply, CliError> {
    let Target { mailbox, mut store } = target(invocation, mailbox)?;
    let index = &mailbox.index;
    let (id, created) = store
        .transact(|s| {
            s.ensure_resolution(index)?;
            if let Some(folder) = s.folder_by_name(name)
                && folder.is_dynamic()
                && folder.query.as_deref().map(str::trim) == Some(query.trim())
            {
                return Ok((folder.id.clone(), false));
            }
            let id = s.create_dynamic_folder(name, query, |s, q| {
                check_folder_cap(s, index, q, FOLDER_ADD_CAP)
            })?;
            s.refresh_dynamic_folders(index, RefreshScope::Folder(&id), FOLDER_ADD_CAP)?;
            Ok((id, true))
        })
        .map_err(|e| write_error(&mailbox, e))?;
    let item = listed_one(&mailbox, "folders", &id);
    let text = if created {
        format!(
            "Created the dynamic folder \"{}\" ({}).\n",
            name_of(&item),
            messages(count_of(&item))
        )
    } else {
        format!(
            "The dynamic folder \"{}\" already exists; nothing was changed.\n",
            name_of(&item)
        )
    };
    Ok(with_notes(
        Reply::text(json!({ "folder": item }), text),
        refresh_notes(std::slice::from_ref(&item)),
    ))
}

fn rename_folder(
    invocation: &Invocation,
    mailbox: &str,
    folder: &str,
    name: &str,
) -> Result<Reply, CliError> {
    let Target { mailbox, mut store } = target(invocation, mailbox)?;
    let (id, old) = store
        .transact(|s| {
            let id = folder_id(s, folder)?;
            let old = s
                .data()
                .folders
                .iter()
                .find(|f| f.id == id)
                .map(|f| f.name.clone())
                .unwrap_or_default();
            s.rename_folder(&id, name)?;
            Ok((id, old))
        })
        .map_err(|e| write_error(&mailbox, e))?;
    let item = listed_one(&mailbox, "folders", &id);
    let text = format!(
        "Renamed the folder \"{}\" to \"{}\".\n",
        clean(&old),
        name_of(&item)
    );
    Ok(Reply::text(json!({ "folder": item }), text))
}

fn delete_folder(
    invocation: &Invocation,
    mailbox: &str,
    folder: &str,
    yes: bool,
) -> Result<Reply, CliError> {
    let Target { mailbox, mut store } = target(invocation, mailbox)?;
    let id = folder_id(&store, folder)?;
    let item = listed_one(&mailbox, "folders", &id);
    let name = name_of(&item);
    let count = count_of(&item);
    if !yes {
        let holds = match count {
            0 => "which holds no message".to_string(),
            n => format!("which holds {} (they stay in the mailbox)", messages(n)),
        };
        return Err(CliError::NeedsYes(format!(
            "--delete-folder would delete the folder \"{name}\", {holds}. Run the command again \
             with --yes to confirm."
        )));
    }
    store
        .transact(|s| {
            let id = folder_id(s, &id)?;
            s.delete_folder(&id)
        })
        .map_err(|e| write_error(&mailbox, e))?;
    let text = format!(
        "Deleted the folder \"{name}\" (it held {}).\n",
        messages(count)
    );
    Ok(Reply::text(
        json!({ "folder": item, "deleted": true }),
        text,
    ))
}

fn bulk_folder(
    invocation: &Invocation,
    mailbox: &str,
    folder: &str,
    selection: &BulkSelection,
    dry_run: bool,
    add: bool,
) -> Result<Reply, CliError> {
    let target = target(invocation, mailbox)?;
    let id = editable_folder_id(&target.store, folder)?;
    let name = target
        .store
        .data()
        .folders
        .iter()
        .find(|f| f.id == id)
        .map(|f| clean(&f.name))
        .unwrap_or_default();
    let selected = select(&target, selection)?;
    if dry_run {
        return Ok(dry_run_reply(&selected));
    }
    let Target { mailbox, mut store } = target;
    let keys = unique_keys(selected.pairs.clone());
    let updated = if keys.is_empty() {
        0
    } else {
        store
            .transact(|s| {
                let id = editable_folder_id(s, &id)?;
                let changed = changed_messages(&selected.pairs, |key| {
                    let inside = s
                        .data()
                        .messages
                        .get(key)
                        .is_some_and(|refs| refs.folders.contains(&id));
                    inside != add
                });
                if changed > 0 {
                    if add {
                        s.add_to_folder(&id, &keys)?;
                    } else {
                        s.remove_from_folder(&id, &keys)?;
                    }
                }
                Ok(changed)
            })
            .map_err(|e| write_error(&mailbox, e))?
    };
    let done = if add {
        format!("Filed {} in \"{name}\"", messages(updated))
    } else {
        format!("Took {} out of \"{name}\"", messages(updated))
    };
    Ok(bulk_reply(&selected, updated, done))
}

fn set_folder_query(
    invocation: &Invocation,
    mailbox: &str,
    folder: &str,
    query: &str,
) -> Result<Reply, CliError> {
    let Target { mailbox, mut store } = target(invocation, mailbox)?;
    let index = &mailbox.index;
    let id = store
        .transact(|s| {
            s.ensure_resolution(index)?;
            let id = folder_id(s, folder)?;
            s.set_folder_query(&id, query, |s, q| {
                check_folder_cap(s, index, q, FOLDER_ADD_CAP)
            })?;
            s.refresh_dynamic_folders(index, RefreshScope::Folder(&id), FOLDER_ADD_CAP)?;
            Ok(id)
        })
        .map_err(|e| write_error(&mailbox, e))?;
    let item = listed_one(&mailbox, "folders", &id);
    let text = format!(
        "Changed the query of the dynamic folder \"{}\" ({}).\n",
        name_of(&item),
        messages(count_of(&item))
    );
    Ok(with_notes(
        Reply::text(json!({ "folder": item }), text),
        refresh_notes(std::slice::from_ref(&item)),
    ))
}

/// One stderr line per folder whose last refresh failed.
fn refresh_notes(items: &[Value]) -> Vec<String> {
    items
        .iter()
        .filter_map(|item| {
            item["refresh_error"].as_str().map(|code| {
                format!(
                    "warning: the query of the dynamic folder \"{}\" failed ({code}); its \
                     previous messages are kept",
                    name_of(item)
                )
            })
        })
        .collect()
}

fn refresh_folders(
    invocation: &Invocation,
    mailbox: &str,
    folders: &[String],
) -> Result<Reply, CliError> {
    let Target { mailbox, mut store } = target(invocation, mailbox)?;
    let index = &mailbox.index;
    let ids: Vec<String> = if folders.is_empty() {
        store
            .data()
            .folders
            .iter()
            .filter(|f| store.is_stale(f))
            .map(|f| f.id.clone())
            .collect()
    } else {
        let mut ids: Vec<String> = Vec::new();
        for reference in folders {
            let id = folder_id(&store, reference)?;
            store.dynamic_folder(&id)?;
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        ids
    };
    if ids.is_empty() {
        return Ok(Reply::text(
            json!({ "folders": [] }),
            "Every dynamic folder is up to date; nothing was changed.\n".to_string(),
        ));
    }
    store
        .transact(|s| {
            s.ensure_resolution(index)?;
            if folders.is_empty() {
                return s.refresh_dynamic_folders(index, RefreshScope::Stale, FOLDER_ADD_CAP);
            }
            for id in &ids {
                s.dynamic_folder(id)?;
                s.refresh_dynamic_folders(index, RefreshScope::Folder(id), FOLDER_ADD_CAP)?;
            }
            Ok(())
        })
        .map_err(|e| write_error(&mailbox, e))?;
    let items: Vec<Value> = listed(&mailbox, "folders", &ids)
        .into_iter()
        .filter(|item| !item.is_null())
        .collect();
    let text = render::tags_and_folders(&json!({ "folders": items })).stdout;
    let notes = refresh_notes(&items);
    Ok(with_notes(
        Reply::text(json!({ "folders": items }), text),
        notes,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_and_name_lists_read_as_sentences() {
        assert_eq!(messages(0), "no message");
        assert_eq!(messages(1), "1 message");
        assert_eq!(messages(1204), "1,204 messages");
        assert_eq!(quoted_list(&["a".to_string()]), "\"a\"");
        assert_eq!(
            quoted_list(&["a".to_string(), "b".to_string(), "c".to_string()]),
            "\"a\", \"b\" and \"c\""
        );
    }

    #[test]
    fn changed_messages_counts_each_id_once() {
        let pairs = vec![
            (1, "k1".to_string()),
            (2, "k1".to_string()),
            (3, "k2".to_string()),
            (3, "k2".to_string()),
        ];
        assert_eq!(changed_messages(&pairs, |key| key == "k1"), 2);
        assert_eq!(changed_messages(&pairs, |key| key == "k2"), 1);
        assert_eq!(changed_messages(&pairs, |_| false), 0);
    }
}
