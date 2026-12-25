//! Read tools of v0.6: `get_attachment_text`, `get_statistics`, `search_similar` and
//! `search_all_mailboxes`, and of v0.13: `list_people`. Same rules as the other read tools
//! ([`super::tools`]): fresh policy, shared mailboxes only, audited, compact JSON, every
//! mail-derived string sanitised with the hygiene flags of `get_message`, bounded lists. The
//! `*_view` functions also serve the command line (`--attachment-text`, `--stats`, `--similar`,
//! `--search-all`, `--people`).

use std::collections::{HashMap, VecDeque};
use std::panic::AssertUnwindSafe;
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::{Map, Value, json};

use super::catalog::{ReadyMailbox, Registry, name_of, status_of};
use super::params::Args;
use super::policy::{self, ToolError};
use super::sanitize::{
    FLAG_HIDDEN_HTML, FLAG_HIDDEN_TEXT, Hygiene, MAX_HEADER_CHARS, hidden_html_suspected,
    truncate_chars,
};
use super::tools::{
    Ctx, MAX_QUERY_CHARS, MAX_RESPONSE_CHARS, SEARCH_DEFAULT_LIMIT, SEARCH_MAX_LIMIT,
    SEARCH_MAX_OFFSET, bound_item, date_str, flags_of, internal, json_len, open_allowed, put,
    shared, shrink_array, summary_json,
};
use crate::annotations::AnnotationStore;
use crate::error::AppError;
use crate::index::{
    DEFAULT_PEOPLE_LIMIT, DEFAULT_STATS_LIMIT, GroupBy, MAX_PEOPLE_LIMIT, MAX_SEARCH_LIMIT,
    MAX_SIMILAR_LIMIT, MAX_STATS_LIMIT, MailboxSource, PeopleDirectory, PeopleFilter, PeopleOrder,
    PeopleSort, SearchOptions, SortOrder, search_many,
};
use crate::mbox::attachment_bytes;
use crate::mbox::extract::{AttachmentFormat, attachment_text};
use crate::settings::Settings;
use crate::state::MAX_ATTACHMENT_SCAN_BYTES;

/// Bounds and default of `get_attachment_text.max_chars`.
pub const ATTACHMENT_MIN_CHARS: u64 = 1000;
pub const ATTACHMENT_MAX_CHARS: u64 = 200_000;
pub const ATTACHMENT_DEFAULT_CHARS: u64 = 20_000;
/// Default `limit` of `search_similar` (maximum [`MAX_SIMILAR_LIMIT`]).
pub const SIMILAR_DEFAULT_LIMIT: u64 = 10;

/// Maximum length of the `query` of `list_people` (and of `--people --query`).
pub const PEOPLE_MAX_QUERY_CHARS: usize = 200;
/// Maximum `offset` of `list_people` (and of `--people --offset`).
pub const PEOPLE_MAX_OFFSET: u64 = 100_000;
/// People directories kept in memory by this process (see [`people_view`]).
const PEOPLE_MEMO_SIZE: usize = 4;

/// `status` of `get_attachment_text`.
pub const STATUS_TEXT: &str = "text";
pub const STATUS_NO_TEXT: &str = "no_text";
pub const STATUS_UNSUPPORTED: &str = "unsupported";

/// Hints of `get_attachment_text` when there is no text to return.
const HINT_NO_TEXT: &str = "This attachment holds no text, for example a scanned document. \
                            There is no text recognition.";
const HINT_UNSUPPORTED: &str = "No text can be read from this attachment: its type is not \
                                supported (images, archives, audio and video are never read), or \
                                the file is damaged or encrypted.";

fn not_found_message(id: u64) -> ToolError {
    ToolError::not_found(format!(
        "No message with id {id} in this mailbox. Use search_messages to find ids."
    ))
}

/// `group_by` argument: `sender`, `domain`, `month`, `label` or `weekday`.
pub fn group_by_of(value: &str) -> Option<GroupBy> {
    match value {
        "sender" => Some(GroupBy::Sender),
        "domain" => Some(GroupBy::Domain),
        "month" => Some(GroupBy::Month),
        "label" => Some(GroupBy::Label),
        "weekday" => Some(GroupBy::Weekday),
        _ => None,
    }
}

/// `sort` argument of the search tools.
pub fn sort_of(value: Option<&str>) -> Result<SortOrder, ToolError> {
    match value {
        None | Some("date_desc") => Ok(SortOrder::DateDesc),
        Some("date_asc") => Ok(SortOrder::DateAsc),
        Some("relevance") => Ok(SortOrder::Relevance),
        Some(_) => Err(ToolError::invalid(
            "Parameter 'sort' must be one of date_desc, date_asc, relevance. Fix the argument and \
             retry.",
        )),
    }
}

/// `sort` argument of `list_people` and value of `--people --sort`.
pub fn people_sort_of(value: &str) -> Option<PeopleSort> {
    serde_json::from_value(Value::String(value.to_string())).ok()
}

/// `order` argument of `list_people` and value of `--people --order`.
pub fn people_order_of(value: &str) -> Option<PeopleOrder> {
    serde_json::from_value(Value::String(value.to_string())).ok()
}

/// The values of `sort` of `list_people`, in the order of the documentation.
pub const PEOPLE_SORTS: [&str; 9] = [
    "messages",
    "from",
    "to",
    "first",
    "last",
    "threads",
    "attachments",
    "name",
    "address",
];

/// `mode` argument of the search tools (`keyword` when absent).
pub fn mode_of(value: Option<&str>) -> Result<crate::index::SearchMode, ToolError> {
    match value {
        None => Ok(crate::index::SearchMode::Keyword),
        Some(v) => crate::index::SearchMode::parse(v).ok_or_else(|| {
            ToolError::invalid(
                "Parameter 'mode' must be one of keyword, semantic, hybrid. Fix the argument and \
                 retry.",
            )
        }),
    }
}

/// Meaning of `query` for a `semantic` or `hybrid` search in the data folder `data_dir` (the
/// installed model, loaded read-only in this process); `None` for `keyword`.
pub(crate) fn meaning_of(
    data_dir: &std::path::Path,
    query: &crate::query::Query,
    mode: crate::index::SearchMode,
) -> Result<Option<crate::model::Meaning>, ToolError> {
    if mode == crate::index::SearchMode::Keyword {
        return Ok(None);
    }
    let host = crate::model::shared_host(data_dir);
    match crate::model::query_meaning(&host, query) {
        Ok(meaning) => Ok(Some(meaning)),
        Err(e) if e.code() == Some(crate::messages::ErrorCode::ModelNotInstalled) => {
            Err(ToolError::model_not_installed())
        }
        Err(e) if e.code() == Some(crate::messages::ErrorCode::ModelUnreadable) => {
            Err(ToolError::model_unreadable())
        }
        Err(e) => Err(internal("meaning", e)),
    }
}

// ------------------------------------------------------------------ get_attachment_text

pub(crate) fn get_attachment_text(
    ctx: &Ctx,
    settings: &Settings,
    registry: &Registry,
    args: &Args<'_>,
) -> Result<Value, ToolError> {
    let id = args.id("id")?;
    let index = args.opt_int("attachment_index", 0, 10_000)?.ok_or_else(|| {
        ToolError::invalid(
            "Parameter 'attachment_index' is required (the index from get_message attachments). \
             Pass it and retry.",
        )
    })?;
    let index = usize::try_from(index).unwrap_or(0);
    let max_chars = args.clamped(
        "max_chars",
        ATTACHMENT_DEFAULT_CHARS,
        ATTACHMENT_MIN_CHARS,
        ATTACHMENT_MAX_CHARS,
    )?;
    let mailbox = open_allowed(ctx, settings, registry, args)?;
    attachment_text_view(&mailbox, id, index, max_chars)
}

/// `get_attachment_text` result for a ready mailbox (also the command line `--attachment-text`):
/// the text extracted from the attachment `index` of the message `id`, sanitised like a message
/// body, at most `max_chars` characters. `not_found` for an unknown message or attachment.
pub(crate) fn attachment_text_view(
    mailbox: &ReadyMailbox,
    id: u64,
    index: usize,
    max_chars: u64,
) -> Result<Value, ToolError> {
    let (_, length) = mailbox.location(id)?;
    if length > MAX_ATTACHMENT_SCAN_BYTES {
        return Err(ToolError::invalid(format!(
            "This message is larger than {} MiB, too large to read its attachments here. Tell the \
             user to open the attachment in Mbox Viewer.",
            MAX_ATTACHMENT_SCAN_BYTES / (1024 * 1024)
        )));
    }
    let (raw, _) = mailbox.read(id, length)?;
    let decoded = std::panic::catch_unwind(|| attachment_bytes(&raw, index))
        .map_err(|_| internal("attachment", "MIME parser panic"))?;
    let (attachment, bytes) = decoded.map_err(|_| {
        ToolError::not_found(format!(
            "Message {id} has no attachment with index {index}. Call get_message to list its \
             attachments."
        ))
    })?;
    // The readers already run under `catch_unwind`; this guard covers detection as well.
    let extracted = std::panic::catch_unwind(AssertUnwindSafe(|| {
        attachment_text(
            &bytes,
            &attachment.mime_type,
            attachment.filename.as_deref(),
        )
    }))
    .unwrap_or_else(|_| {
        log::warn!("attachment text extraction panicked: attachment skipped");
        None
    });
    let mut h = Hygiene::default();
    let mut m = Map::new();
    m.insert("id".into(), json!(id));
    m.insert("attachment_index".into(), json!(index));
    put(
        &mut m,
        "filename",
        json!(attachment.filename.as_deref().map(|f| h.line(f, 255))),
    );
    m.insert("mime".into(), json!(h.line(&attachment.mime_type, 100)));
    m.insert("size".into(), json!(bytes.len()));
    let max = usize::try_from(max_chars).unwrap_or(usize::MAX);
    let mut body_flags: Vec<&'static str> = Vec::new();
    match extracted {
        None => {
            m.insert("status".into(), json!(STATUS_UNSUPPORTED));
            m.insert("truncated".into(), json!(false));
            m.insert("hint".into(), json!(HINT_UNSUPPORTED));
        }
        Some(found) => {
            put(
                &mut m,
                "format",
                serde_json::to_value(found.format).unwrap_or(Value::Null),
            );
            h.invisible_removed |= found.invisible_chars_removed;
            let clean = h.text(&found.text);
            let (text, cut) = truncate_chars(clean.trim(), max);
            if text.is_empty() {
                m.insert("status".into(), json!(STATUS_NO_TEXT));
                m.insert("hint".into(), json!(HINT_NO_TEXT));
            } else {
                m.insert("status".into(), json!(STATUS_TEXT));
            }
            m.insert("truncated".into(), json!(found.truncated || cut));
            if found.format == AttachmentFormat::Html
                && hidden_html_suspected(&String::from_utf8_lossy(&bytes))
            {
                body_flags.push(FLAG_HIDDEN_HTML);
            }
            if found.hidden_text_suspected {
                body_flags.push(FLAG_HIDDEN_TEXT);
            }
            put(&mut m, "text", json!(text));
        }
    }
    m.insert("max_chars".into(), json!(max_chars));
    put(&mut m, "flags", Value::Array(flags_of(&h, &body_flags)));
    Ok(Value::Object(m))
}

// ------------------------------------------------------------------ get_statistics

pub(crate) fn get_statistics(
    ctx: &Ctx,
    settings: &Settings,
    registry: &Registry,
    args: &Args<'_>,
) -> Result<Value, ToolError> {
    let query = args.opt_str("query", MAX_QUERY_CHARS)?.unwrap_or("");
    let group_by = args
        .opt_str("group_by", 20)?
        .and_then(group_by_of)
        .ok_or_else(|| {
            ToolError::invalid(
                "Parameter 'group_by' is required and must be one of sender, domain, month, \
                 label, weekday. Fix the argument and retry.",
            )
        })?;
    let limit = args.clamped(
        "limit",
        DEFAULT_STATS_LIMIT as u64,
        1,
        MAX_STATS_LIMIT as u64,
    )?;
    let mailbox = open_allowed(ctx, settings, registry, args)?;
    statistics_view(
        &mailbox,
        query,
        group_by,
        usize::try_from(limit).unwrap_or(DEFAULT_STATS_LIMIT),
    )
}

/// `get_statistics` result for a ready mailbox (also the command line `--stats`): `tag:` and
/// `folder:` resolved like `search_messages`, bucket keys sanitised (they come from the mail).
pub(crate) fn statistics_view(
    mailbox: &ReadyMailbox,
    query: &str,
    group_by: GroupBy,
    limit: usize,
) -> Result<Value, ToolError> {
    let mut parsed = crate::query::parse(query);
    let store = mailbox.annotations_for_query(&parsed.root);
    let annotation_warnings = store.resolve_query(&mut parsed.root);
    let mut stats = mailbox
        .index
        .statistics(
            &parsed,
            group_by,
            limit,
            crate::query::ParseContext::local().zone,
        )
        .map_err(|e| internal("statistics", e))?;
    for warning in annotation_warnings {
        crate::query::push_warning(&mut stats.warnings, warning);
    }
    let mut h = Hygiene::default();
    let buckets: Vec<Value> = stats
        .buckets
        .iter()
        .map(|b| json!({ "key": h.line(&b.key, MAX_HEADER_CHARS), "count": b.count }))
        .collect();
    let mut value = json!({
        "group_by": stats.group_by,
        "total": stats.total,
        "limit": limit.clamp(1, MAX_STATS_LIMIT),
        "distinct": stats.distinct,
        "missing": stats.missing,
        "buckets": buckets,
    });
    let warnings = warnings_json(&stats.warnings);
    if !warnings.is_empty() {
        value["warnings"] = Value::Array(warnings);
    }
    let flags = flags_of(&h, &[]);
    if !flags.is_empty() {
        value["flags"] = Value::Array(flags);
    }
    Ok(value)
}

fn warnings_json(warnings: &[crate::query::Warning]) -> Vec<Value> {
    warnings
        .iter()
        .map(|w| json!({ "code": w.code, "message": Hygiene::default().line(&w.message, 300) }))
        .collect()
}

// ------------------------------------------------------------------ list_people

pub(crate) fn list_people(
    ctx: &Ctx,
    settings: &Settings,
    registry: &Registry,
    args: &Args<'_>,
) -> Result<Value, ToolError> {
    let query = args.opt_str("query", PEOPLE_MAX_QUERY_CHARS)?;
    let sort = match args.opt_str("sort", 20)? {
        None => None,
        Some(value) => Some(people_sort_of(value).ok_or_else(|| {
            ToolError::invalid(format!(
                "Parameter 'sort' must be one of {}. Fix the argument and retry.",
                PEOPLE_SORTS.join(", ")
            ))
        })?),
    };
    let order = match args.opt_str("order", 20)? {
        None => None,
        Some(value) => Some(people_order_of(value).ok_or_else(|| {
            ToolError::invalid("Parameter 'order' must be asc or desc. Fix the argument and retry.")
        })?),
    };
    let offset = args
        .opt_int("offset", 0, i128::from(PEOPLE_MAX_OFFSET))?
        .unwrap_or(0);
    let limit = args.clamped(
        "limit",
        DEFAULT_PEOPLE_LIMIT as u64,
        1,
        MAX_PEOPLE_LIMIT as u64,
    )?;
    let filter = PeopleFilter {
        query: query.map(str::to_string),
        sort,
        order,
        offset: usize::try_from(offset).unwrap_or(0),
        limit: Some(usize::try_from(limit).unwrap_or(DEFAULT_PEOPLE_LIMIT)),
    };
    let mailbox = open_allowed(ctx, settings, registry, args)?;
    people_view(&mailbox, &filter, true)
}

/// Directories computed by this process, most recent last, keyed by (mailbox id, `indexed_at`):
/// paging through `list_people` on a mailbox without a valid cache file scans its index once.
type PeopleMemo = VecDeque<((String, i64), Arc<PeopleDirectory>)>;
static PEOPLE_MEMO: Mutex<PeopleMemo> = Mutex::new(VecDeque::new());

/// People directory of a ready mailbox, never written to disk: the cache file of the app when
/// it was computed from the current index, else the memo of this process, else a scan of the
/// index (kept in the memo, at most [`PEOPLE_MEMO_SIZE`] directories).
fn people_directory(mailbox: &ReadyMailbox) -> Result<Arc<PeopleDirectory>, ToolError> {
    let indexed_at = mailbox.meta.indexed_at;
    if let Some(directory) = crate::index::people::load_cache(&mailbox.index_dir(), indexed_at) {
        return Ok(Arc::new(directory));
    }
    let key = (mailbox.meta.id.clone(), indexed_at);
    let memoized = PEOPLE_MEMO
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, directory)| Arc::clone(directory));
    if let Some(directory) = memoized {
        return Ok(directory);
    }
    let directory = Arc::new(
        mailbox
            .index
            .people(indexed_at, &mut |_, _| {})
            .map_err(|e| internal("people", e))?,
    );
    let mut memo = PEOPLE_MEMO.lock().unwrap_or_else(PoisonError::into_inner);
    memo.retain(|(k, _)| *k != key);
    memo.push_back((key, Arc::clone(&directory)));
    while memo.len() > PEOPLE_MEMO_SIZE {
        memo.pop_front();
    }
    Ok(directory)
}

/// `list_people` result for a ready mailbox (also the command line `--people`):
/// `{ total, offset, limit, people: [...], next_offset? }`, `limit` clamped to 1..1000, each
/// person with `from` and `to` for `from_count` and `to_count`, dates as RFC 3339 local strings,
/// names, addresses and domains sanitised (they come from the mail), `flags` when the sanitising
/// removed something. `fit` applies the MCP response budget ([`finish_people_page`]).
pub(crate) fn people_view(
    mailbox: &ReadyMailbox,
    filter: &PeopleFilter,
    fit: bool,
) -> Result<Value, ToolError> {
    let directory = people_directory(mailbox)?;
    let mut filter = filter.clone();
    filter.limit = Some(
        filter
            .limit
            .unwrap_or(DEFAULT_PEOPLE_LIMIT)
            .clamp(1, MAX_PEOPLE_LIMIT),
    );
    let response = directory.select(&filter);
    let mut h = Hygiene::default();
    let people: Vec<Value> = response
        .people
        .iter()
        .map(|person| {
            let mut m = Map::new();
            m.insert(
                "address".into(),
                json!(h.line(&person.address, MAX_HEADER_CHARS)),
            );
            put(
                &mut m,
                "name",
                json!(person.name.as_deref().map(|n| h.line(n, MAX_HEADER_CHARS))),
            );
            let names: Vec<String> = person
                .names
                .iter()
                .map(|n| h.line(n, MAX_HEADER_CHARS))
                .collect();
            put(&mut m, "names", json!(names));
            put(
                &mut m,
                "domain",
                json!(
                    person
                        .domain
                        .as_deref()
                        .map(|d| h.line(d, MAX_HEADER_CHARS))
                ),
            );
            m.insert("messages".into(), json!(person.messages));
            m.insert("from".into(), json!(person.from_count));
            m.insert("to".into(), json!(person.to_count));
            put(&mut m, "first_date", json!(date_str(person.first_date)));
            put(&mut m, "last_date", json!(date_str(person.last_date)));
            m.insert("threads".into(), json!(person.threads));
            m.insert("attachments".into(), json!(person.attachments));
            Value::Object(m)
        })
        .collect();
    let mut value = json!({
        "total": response.total,
        "offset": response.offset,
        "limit": response.limit,
        "people": people,
    });
    let flags = flags_of(&h, &[]);
    if !flags.is_empty() {
        value["flags"] = Value::Array(flags);
    }
    finish_people_page(&mut value, fit);
    Ok(value)
}

/// Ends a `people_view` page. With `fit` (MCP), a page over [`MAX_RESPONSE_CHARS`] first loses
/// the people its average size says cannot fit, then one person at a time from the end until it
/// fits, and gets `truncated: true`. Then `next_offset` (offset + people returned) is set when
/// more people remain after the page and the tool accepts that offset; `total` and `limit` are
/// kept.
pub(crate) fn finish_people_page(value: &mut Value, fit: bool) {
    let mut removed = 0;
    if fit {
        let len = json_len(value);
        if len > MAX_RESPONSE_CHARS
            && let Some(list) = value.get_mut("people").and_then(Value::as_array_mut)
        {
            let count = list.len();
            let average = (len / count.max(1)).max(1);
            let keep = (MAX_RESPONSE_CHARS / average).clamp(1, count.max(1));
            if keep < count {
                list.truncate(keep);
                removed += count - keep;
            }
        }
        removed += shrink_array(value, "people");
    }
    if removed > 0 {
        value["truncated"] = json!(true);
    }
    let offset = value.get("offset").and_then(Value::as_u64).unwrap_or(0);
    let returned = value
        .get("people")
        .and_then(Value::as_array)
        .map_or(0, Vec::len) as u64;
    let total = value.get("total").and_then(Value::as_u64).unwrap_or(0);
    let next = offset.saturating_add(returned);
    if next < total && next <= PEOPLE_MAX_OFFSET {
        value["next_offset"] = json!(next);
    }
}

// ------------------------------------------------------------------ search_similar

pub(crate) fn search_similar(
    ctx: &Ctx,
    settings: &Settings,
    registry: &Registry,
    args: &Args<'_>,
) -> Result<Value, ToolError> {
    let id = args.id("id")?;
    let limit = args.clamped("limit", SIMILAR_DEFAULT_LIMIT, 1, MAX_SIMILAR_LIMIT as u64)?;
    let mailbox = open_allowed(ctx, settings, registry, args)?;
    similar_view(&mailbox, id, usize::try_from(limit).unwrap_or(10), true)
}

/// `search_similar` result for a ready mailbox (also the command line `--similar`): summaries
/// like `search_messages` items, best first, the message itself and its thread left out. `fit`
/// applies the MCP response budget.
pub(crate) fn similar_view(
    mailbox: &ReadyMailbox,
    id: u64,
    limit: usize,
    fit: bool,
) -> Result<Value, ToolError> {
    let limit = limit.clamp(1, MAX_SIMILAR_LIMIT);
    // With the local model and a vector for the message, the cosine neighbours are fused in.
    let host = crate::model::shared_host(mailbox.data_dir());
    let vectors = crate::model::store::store_path(&mailbox.index_dir());
    let similar = if host.is_installed() && vectors.is_file() {
        mailbox
            .index
            .similar_meaning(id, limit, &vectors, host.catalog().spec.dim)
    } else {
        mailbox.index.similar(id, limit)
    };
    let mut found = match similar {
        Ok(found) => found,
        Err(AppError::MessageNotFound(_)) => return Err(not_found_message(id)),
        Err(e) => return Err(internal("similar", e)),
    };
    let page: Vec<u64> = found.iter().map(|s| s.id).collect();
    let store = mailbox.annotations_for_page(&page);
    let items: Vec<Value> = found
        .iter_mut()
        .map(|summary| {
            let mut item = summary_json(&store, summary, true);
            bound_item(&mut item);
            Value::Object(item)
        })
        .collect();
    let mut value = json!({ "id": id, "limit": limit, "items": items });
    if fit && shrink_array(&mut value, "items") > 0 {
        value["truncated"] = json!(true);
    }
    Ok(value)
}

// ------------------------------------------------------------------ search_all_mailboxes

pub(crate) fn search_all_mailboxes(
    ctx: &Ctx,
    settings: &Settings,
    registry: &Registry,
    args: &Args<'_>,
) -> Result<Value, ToolError> {
    let query = args.opt_str("query", MAX_QUERY_CHARS)?.unwrap_or("");
    let limit = args.clamped("limit", SEARCH_DEFAULT_LIMIT, 1, SEARCH_MAX_LIMIT)?;
    let offset = args.opt_int("offset", 0, SEARCH_MAX_OFFSET)?.unwrap_or(0);
    let sort = sort_of(args.opt_str("sort", 20)?)?;
    let mode = mode_of(args.opt_str("mode", 20)?)?;
    let metas = shared(settings, registry);
    if metas.is_empty() {
        return Ok(json!({
            "total": 0,
            "items": [],
            "mailboxes": [],
            "hint": "No mailbox is shared yet: ask the user to tick mailboxes in Mbox Viewer > \
                     Settings > MCP server."
        }));
    }
    let (ready, skipped) = open_all(&ctx.dirs.data, &metas);
    let offset = usize::try_from(offset).unwrap_or(0);
    let limit = usize::try_from(limit).unwrap_or(1);
    search_all_view(&ready, skipped, query, offset, limit, (sort, mode), true)
}

/// Opens every mailbox of `metas` that is ready; the others are listed as
/// `{ id, name, status }` (they are not searched).
pub(crate) fn open_all(
    data_dir: &std::path::Path,
    metas: &[&crate::state::MailboxMeta],
) -> (Vec<ReadyMailbox>, Vec<Value>) {
    let mut ready = Vec::new();
    let mut skipped = Vec::new();
    for meta in metas {
        match ReadyMailbox::open(data_dir, meta) {
            Ok(mailbox) => ready.push(mailbox),
            Err(_) => {
                let status = match status_of(data_dir, meta) {
                    // A ready index that cannot be opened is being swapped into place.
                    "ready" => "indexing",
                    status => status,
                };
                skipped.push(json!({
                    "id": meta.id,
                    "name": Hygiene::default().line(&name_of(meta), MAX_HEADER_CHARS),
                    "status": status,
                }));
            }
        }
    }
    (ready, skipped)
}

/// `search_all_mailboxes` result over the ready mailboxes `mailboxes` (also the command line
/// `--search-all`): one merged page (`index::search_many`), each item a `search_messages` item
/// with its `mailbox` id. `tag:` and `folder:` are resolved per mailbox. A `limit` above the
/// per-call cap of the index is served in several searches; `fit` applies the MCP response
/// budget.
pub(crate) fn search_all_view(
    mailboxes: &[ReadyMailbox],
    skipped: Vec<Value>,
    query: &str,
    offset: usize,
    limit: usize,
    (sort, mode): (SortOrder, crate::index::SearchMode),
    fit: bool,
) -> Result<Value, ToolError> {
    let mut queries = Vec::with_capacity(mailboxes.len());
    let mut stores: HashMap<&str, AnnotationStore> = HashMap::new();
    let mut annotation_warnings = Vec::new();
    for mailbox in mailboxes {
        let mut parsed = crate::query::parse(query);
        let store = mailbox.annotations_for_query(&parsed.root);
        annotation_warnings.extend(store.resolve_query(&mut parsed.root));
        stores.insert(mailbox.meta.id.as_str(), store);
        queries.push(parsed);
    }
    let sources: Vec<MailboxSource<'_>> = mailboxes
        .iter()
        .zip(&queries)
        .map(|(mailbox, query)| MailboxSource {
            mailbox_id: &mailbox.meta.id,
            index: &mailbox.index,
            query,
        })
        .collect();
    // The text of meaning is the same in every mailbox (only tag: and folder: differ).
    let meaning = match (mailboxes.first(), queries.first()) {
        (Some(first), Some(query)) => meaning_of(first.data_dir(), query, mode)?,
        _ => None,
    };
    let vectors: Vec<std::path::PathBuf> = mailboxes
        .iter()
        .map(|m| crate::model::store::store_path(&m.index_dir()))
        .collect();
    let vector_stores: Vec<&std::path::Path> = vectors.iter().map(|p| p.as_path()).collect();
    let search = |skip: usize, wanted: usize| {
        let opts = SearchOptions {
            offset: offset.saturating_add(skip),
            limit: wanted,
            sort,
            with_snippets: true,
        };
        match &meaning {
            Some(crate::model::Meaning::Vector(vector)) => {
                crate::index::search_many_meaning(&sources, &vector_stores, vector, &opts, mode)
            }
            _ => search_many(&sources, &opts),
        }
        .map_err(|e| internal("search_all", e))
    };
    let (total, mut found, mut warnings) = if sources.is_empty() {
        (0, Vec::new(), Vec::new())
    } else {
        let mut wanted = limit.min(MAX_SEARCH_LIMIT);
        let mut response = search(0, wanted)?;
        let mut got = response.items.len();
        while got == wanted && response.items.len() < limit {
            let fetched = response.items.len();
            wanted = (limit - fetched).min(MAX_SEARCH_LIMIT);
            let chunk = search(fetched, wanted)?;
            got = chunk.items.len();
            response.items.extend(chunk.items);
        }
        (response.total, response.items, response.warnings)
    };
    for warning in annotation_warnings {
        crate::query::push_warning(&mut warnings, warning);
    }
    if meaning == Some(crate::model::Meaning::Empty) {
        crate::query::push_warning(&mut warnings, crate::index::semantic::query_empty_warning());
    }
    // Decoration: the page ids of each mailbox, resolved in its own annotations.
    let mut pages: HashMap<String, Vec<u64>> = HashMap::new();
    for item in &found {
        pages
            .entry(item.mailbox_id.clone())
            .or_default()
            .push(item.summary.id);
    }
    for mailbox in mailboxes {
        if let (Some(store), Some(page)) = (
            stores.get_mut(mailbox.meta.id.as_str()),
            pages.get(&mailbox.meta.id),
        ) {
            mailbox.resolve_page(store, page);
        }
    }
    let items: Vec<Value> = found
        .iter_mut()
        .map(|item| {
            // Every item comes from one of `mailboxes`, so its store exists.
            let mut summary = match stores.get(item.mailbox_id.as_str()) {
                Some(store) => summary_json(store, &mut item.summary, true),
                None => Map::from_iter([("id".to_string(), json!(item.summary.id))]),
            };
            summary.insert("mailbox".into(), json!(item.mailbox_id));
            bound_item(&mut summary);
            Value::Object(summary)
        })
        .collect();
    let searched: Vec<Value> = mailboxes
        .iter()
        .map(|m| json!({ "id": m.meta.id, "name": Hygiene::default().line(&m.name, MAX_HEADER_CHARS) }))
        .collect();
    let mut value = json!({
        "total": total,
        "offset": offset,
        "limit": limit,
        "items": items,
        "mailboxes": searched,
    });
    let removed = if fit {
        shrink_array(&mut value, "items")
    } else {
        0
    };
    let returned = value["items"].as_array().map_or(0, Vec::len);
    let next = offset.saturating_add(returned);
    let window_end = next < crate::index::MAX_MULTI_SEARCH_WINDOW;
    value["next_offset"] = if (next as u64) < total && window_end {
        json!(next)
    } else {
        Value::Null
    };
    if removed > 0 {
        value["truncated"] = json!(true);
    }
    if !skipped.is_empty() {
        value["skipped"] = Value::Array(skipped);
    }
    let warnings = warnings_json(&warnings);
    if !warnings.is_empty() {
        value["warnings"] = Value::Array(warnings);
    }
    Ok(value)
}

/// Shared mailbox check of a tool that names one (`summarize_thread` prompt).
pub(crate) fn check_shared(ctx: &Ctx, settings: &Settings, id: &str) -> Result<(), ToolError> {
    let registry = Registry::load(&ctx.dirs.data);
    policy::check_mailbox(settings, &registry, id).map(drop)
}
