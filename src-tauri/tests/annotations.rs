//! Annotation layer end to end, without a Tauri runtime: opening a Gmail Takeout export, tags,
//! folder created from a search, `tag:` / `folder:` operators, deletion of a tag and content
//! of the `annotations/<id>.json` file.

use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use mbox_viewer_lib::annotations::AnnotationsView;
use mbox_viewer_lib::index::indexer::IndexingProgress;
use mbox_viewer_lib::index::{SearchResponse, SortOrder};
use mbox_viewer_lib::state::{AppState, Emitter, MailboxInfo, MailboxStatus};

#[derive(Default)]
struct Collector {
    mailboxes: Mutex<Vec<MailboxInfo>>,
    changed: Condvar,
}

impl Emitter for Collector {
    fn emit_progress(&self, _progress: &IndexingProgress) {}

    fn emit_mailbox(&self, mailbox: &MailboxInfo) {
        self.mailboxes.lock().expect("lock").push(mailbox.clone());
        self.changed.notify_all();
    }
}

impl Collector {
    /// Waits (Condvar, no polling) for the end of the indexing of `id`.
    fn wait_settled(&self, id: &str) -> MailboxInfo {
        let guard = self.mailboxes.lock().expect("lock");
        let (guard, timeout) = self
            .changed
            .wait_timeout_while(guard, Duration::from_secs(60), |m| {
                !m.iter().any(|m| m.id == id)
            })
            .expect("wait");
        assert!(!timeout.timed_out(), "indexing not finished");
        guard
            .iter()
            .find(|m| m.id == id)
            .cloned()
            .expect("mailbox-updated")
    }
}

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

fn ids(resp: &SearchResponse) -> Vec<u64> {
    let mut ids: Vec<u64> = resp.items.iter().map(|s| s.id).collect();
    ids.sort_unstable();
    ids
}

fn tag_id(view: &AnnotationsView, name: &str) -> String {
    view.tags
        .iter()
        .find(|t| t.name == name)
        .map(|t| t.id.clone())
        .expect("tag")
}

#[test]
fn tag_folder_search_and_delete_round_trip() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let data_dir = tmp.path().join("data");
    let state = AppState::new(data_dir.clone()).with_temp_dir(tmp.path().join("tmp"));
    let collector = Arc::new(Collector::default());
    let opened = state
        .open_mailbox(&fixture("gmail-takeout-sample.mbox"), collector.clone())
        .expect("open_mailbox");
    let ready = collector.wait_settled(&opened.id);
    assert_eq!(ready.status, MailboxStatus::Ready, "{ready:?}");
    let id = ready.id.as_str();

    // 1. No file as long as nothing is annotated.
    let file = data_dir.join("annotations").join(format!("{id}.json"));
    assert_eq!(state.annotations_path(id), file);
    let empty = state.get_annotations(id).expect("get_annotations");
    assert_eq!(empty.mailbox_id, id);
    assert!(empty.tags.is_empty() && empty.folders.is_empty());
    assert!(!file.exists());

    // 2. Tag applied to the "Atlas project kickoff meeting" thread (messages 0 to 3).
    let view = state
        .create_tag(id, "Client Atlas", 11)
        .expect("create_tag");
    let atlas = tag_id(&view, "Client Atlas");
    let view = state
        .set_message_tags(id, &[0, 1, 2, 3], std::slice::from_ref(&atlas), &[])
        .expect("set_message_tags");
    assert_eq!(view.tags[0].count, 4);
    let tagged = state
        .search(id, "tag:\"client atlas\"", 0, 50, Some(SortOrder::DateAsc))
        .expect("search tag");
    assert_eq!(ids(&tagged), vec![0, 1, 2, 3]);
    assert!(
        tagged
            .items
            .iter()
            .all(|m| m.tag_ids == vec![atlas.clone()])
    );
    let with_pdf = state
        .search(id, "tag:\"Client Atlas\" has:attachment", 0, 50, None)
        .expect("search tag + has");
    assert_eq!(ids(&with_pdf), vec![2]);
    let not_tagged = state
        .search(id, "-tag:\"Client Atlas\"", 0, 50, None)
        .expect("search -tag");
    assert_eq!(not_tagged.total, 26);
    assert!(not_tagged.items.iter().all(|m| m.tag_ids.is_empty()));
    let detail = state.get_message(id, 1).expect("get_message");
    assert_eq!(detail.summary.tag_ids, vec![atlas.clone()]);
    assert_eq!(detail.thread.len(), 4);
    assert!(
        detail
            .thread
            .iter()
            .all(|m| m.tag_ids == vec![atlas.clone()])
    );

    // Second tag (on message 2), which will survive the deletion of the first one.
    let view = state.create_tag(id, "À la carte", 3).expect("create_tag");
    let relire = tag_id(&view, "À la carte");
    state
        .set_message_tags(id, &[2], std::slice::from_ref(&relire), &[])
        .expect("set_message_tags");
    let detail = state.get_message(id, 2).expect("get_message");
    // creation order of the tags
    assert_eq!(detail.summary.tag_ids, vec![atlas.clone(), relire.clone()]);

    // 3. Folder created from a search (all the results, not only one page).
    let query = "label:Newsletters";
    let view = state
        .create_folder(id, "Editor's picks", Some(query))
        .expect("create_folder");
    let folder = view.folders[0].id.clone();
    let view = state
        .add_search_to_folder(id, &folder, query)
        .expect("add_search_to_folder");
    assert_eq!(view.folders[0].count, 5);
    let in_folder = state
        .search(id, "folder:\"editor's picks\"", 0, 50, None)
        .expect("search folder");
    assert_eq!(ids(&in_folder), vec![12, 13, 14, 15, 16]);
    assert!(
        in_folder
            .items
            .iter()
            .all(|m| m.folder_ids == vec![folder.clone()])
    );
    let combined = state
        .search(
            id,
            "folder:\"Editor's picks\" OR tag:\"Client Atlas\"",
            0,
            50,
            None,
        )
        .expect("search or");
    assert_eq!(combined.total, 9);

    // 4. Deletion of the tag: references removed everywhere.
    let view = state.delete_tag(id, &atlas).expect("delete_tag");
    assert_eq!(view.tags.len(), 1);
    assert_eq!(view.tags[0].id, relire);
    assert_eq!(view.tags[0].count, 1);
    let gone = state
        .search(id, "tag:\"Client Atlas\"", 0, 50, None)
        .expect("search");
    assert_eq!(gone.total, 0);
    assert_eq!(
        serde_json::to_value(&gone.warnings).expect("json"),
        serde_json::json!([{
            "code": "unknown_tag",
            "params": { "name": "Client Atlas" },
            "message": "Unknown tag: \"Client Atlas\""
        }])
    );
    let message = state.get_message(id, 2).expect("get_message");
    assert_eq!(message.summary.tag_ids, vec![relire.clone()]);
    assert!(message.thread.iter().all(|m| !m.tag_ids.contains(&atlas)));

    // 5. File on disk: documented format (spec §3), lowercase `mid:` keys.
    let json: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&file).expect("read")).expect("json");
    assert_eq!(json["version"], 1);
    assert_eq!(json["tags"].as_array().map(Vec::len), Some(1));
    assert_eq!(json["tags"][0]["id"], relire.as_str());
    assert_eq!(json["tags"][0]["name"], "À la carte");
    assert_eq!(json["tags"][0]["color"], 3);
    assert_eq!(json["folders"][0]["id"], folder.as_str());
    assert_eq!(json["folders"][0]["name"], "Editor's picks");
    assert_eq!(json["folders"][0]["query"], query);
    let messages = json["messages"].as_object().expect("messages");
    // 5 messages of the folder + message 2 ("À la carte" tag)
    assert_eq!(messages.len(), 6);
    let mut tagged_keys = 0;
    for (key, refs) in messages {
        assert!(key.starts_with("mid:"), "{key}");
        assert_eq!(key.to_lowercase(), *key);
        if refs["tags"] == serde_json::json!([relire.as_str()]) {
            tagged_keys += 1;
            assert_eq!(refs["folders"], serde_json::json!([]));
        } else {
            assert_eq!(refs["tags"], serde_json::json!([]));
            assert_eq!(refs["folders"], serde_json::json!([folder.as_str()]));
        }
    }
    assert_eq!(tagged_keys, 1);
    let before_restart = state.get_annotations(id).expect("get_annotations");

    // 6. Restart (new AppState on the same directory): annotations reread and resolved.
    drop(state);
    let restarted = AppState::load(data_dir.clone());
    assert_eq!(
        restarted.get_annotations(id).expect("get_annotations"),
        before_restart
    );
    let again = restarted
        .search(id, "folder:\"Editor's picks\"", 0, 50, None)
        .expect("search after restart");
    assert_eq!(ids(&again), vec![12, 13, 14, 15, 16]);
    let relu = restarted
        .search(id, "tag:\"à la carte\"", 0, 50, None)
        .expect("search tag after restart");
    assert_eq!(ids(&relu), vec![2]);
    assert_eq!(
        restarted
            .get_message(id, 2)
            .expect("get_message")
            .summary
            .tag_ids,
        vec![relire.clone()]
    );

    // 7. Reindexing (new index): the annotations follow the messages by Message-ID.
    let reindexed = Arc::new(Collector::default());
    restarted
        .reindex(id, reindexed.clone())
        .expect("reindex_mailbox");
    let ready = reindexed.wait_settled(id);
    assert_eq!(ready.status, MailboxStatus::Ready, "{ready:?}");
    assert!(ready.progress.is_none(), "{ready:?}");
    assert_eq!(
        restarted.get_annotations(id).expect("get_annotations"),
        before_restart
    );
    let relu = restarted
        .search(id, "tag:\"À LA CARTE\"", 0, 50, None)
        .expect("search tag after reindex");
    assert_eq!(ids(&relu), vec![2]);

    // 8. Removal of the mailbox → file deleted.
    restarted.remove(id).expect("remove");
    assert!(!file.exists());
}

/// v0.7: a dynamic folder (saved search) is created and refreshed by the app, survives a restart
/// without being refreshed again, follows a tag change and a reindex lazily, and exports its
/// messages to a file chosen outside the mail.
#[test]
fn dynamic_folders_refresh_lazily_and_export() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let data_dir = tmp.path().join("data");
    let state = AppState::new(data_dir.clone()).with_temp_dir(tmp.path().join("tmp"));
    let collector = Arc::new(Collector::default());
    let opened = state
        .open_mailbox(&fixture("gmail-takeout-sample.mbox"), collector.clone())
        .expect("open_mailbox");
    let ready = collector.wait_settled(&opened.id);
    assert_eq!(ready.status, MailboxStatus::Ready, "{ready:?}");
    let id = ready.id.as_str();

    let view = state.create_tag(id, "Atlas", 3).expect("create_tag");
    let atlas = tag_id(&view, "Atlas");
    state
        .set_message_tags(id, &[0, 1], std::slice::from_ref(&atlas), &[])
        .expect("tags");
    let dynamic = state
        .create_dynamic_folder(id, "Atlas with files", "tag:Atlas OR has:attachment")
        .expect("create_dynamic_folder");
    let first_count = dynamic.count;
    assert!(first_count >= 2);
    let file = state.annotations_path(id);
    let written = std::fs::read(&file).expect("annotations file");

    // Restart: nothing is stale, so the sync writes nothing.
    drop(state);
    let restarted = AppState::load(data_dir.clone());
    let folders = restarted.sync_dynamic_folders(id).expect("sync");
    assert_eq!(folders.len(), 1);
    assert!(!folders[0].stale && folders[0].count == first_count);
    assert_eq!(std::fs::read(&file).expect("annotations file"), written);

    // A tag change: stale until the next sync.
    restarted
        .set_message_tags(id, &[0, 1], &[], std::slice::from_ref(&atlas))
        .expect("untag");
    assert!(restarted.get_annotations(id).expect("view").folders[0].stale);
    let synced = restarted.sync_dynamic_folders(id).expect("sync");
    assert!(!synced[0].stale);
    let with_files = restarted
        .preview_query_count(id, "has:attachment")
        .expect("count");
    assert_eq!(synced[0].count, with_files.total);
    let members = restarted
        .search(id, "folder:\"Atlas with files\"", 0, 200, None)
        .expect("folder search");
    assert_eq!(members.total, with_files.total);

    // A reindex: a new index generation, refreshed on the next sync.
    let reindexed = Arc::new(Collector::default());
    restarted.reindex(id, reindexed.clone()).expect("reindex");
    let ready = reindexed.wait_settled(id);
    assert_eq!(ready.status, MailboxStatus::Ready, "{ready:?}");
    assert!(restarted.get_annotations(id).expect("view").folders[0].stale);
    assert!(!restarted.sync_dynamic_folders(id).expect("sync")[0].stale);

    // Export of the folder to a file outside the mail.
    let out = tmp.path().join("out");
    std::fs::create_dir_all(&out).expect("out");
    let selection = mbox_viewer_lib::state::ExportSelection {
        folder_id: Some(synced[0].id.clone()),
        ..Default::default()
    };
    let outcome = restarted
        .export_to_file(
            id,
            &selection,
            mbox_viewer_lib::export::ExportFormat::Mbox,
            &out.join("atlas.mbox"),
        )
        .expect("export");
    assert_eq!(outcome.messages, with_files.total);
    let bytes = std::fs::read(out.join("atlas.mbox")).expect("export file");
    assert_eq!(
        mbox_viewer_lib::mbox::split_mbox_bytes(&bytes).len() as u64,
        with_files.total
    );
    let refused = restarted
        .export_to_file(
            id,
            &selection,
            mbox_viewer_lib::export::ExportFormat::Mbox,
            &fixture("gmail-takeout-sample.mbox"),
        )
        .expect_err("the mail itself");
    let refused = serde_json::to_value(&refused).expect("json");
    assert_eq!(refused["code"], "export_destination_mailbox");
    assert_eq!(refused["params"]["name"], ready.name.as_str());
}
