//! Text output of the command line mode, rendered from the JSON results shared with the MCP
//! tools (every mail-derived string in them is already sanitised: no control character except
//! `\n` and `\t` in a body, none at all in a single-line field). Tables have one record per
//! line, a header line, columns separated by two spaces, a stable column order and no colours.

use serde_json::Value;

use crate::mcp::params::COLOR_NAMES;

/// Text for stdout and lines for stderr (search warnings, unreadable annotations).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Rendered {
    pub stdout: String,
    pub stderr: Vec<String>,
}

impl Rendered {
    fn out(stdout: String) -> Self {
        Rendered {
            stdout,
            stderr: Vec::new(),
        }
    }
}

/// Widest cell of the bounded columns (names, senders): longer values end with `…`.
pub const MAX_CELL_CHARS: usize = 40;

fn str_of<'v>(value: &'v Value, key: &str) -> &'v str {
    value.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn u64_of(value: &Value, key: &str) -> u64 {
    value.get(key).and_then(Value::as_u64).unwrap_or(0)
}

fn items<'v>(value: &'v Value, key: &str) -> &'v [Value] {
    value
        .get(key)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

fn strings(value: &Value, key: &str) -> Vec<String> {
    items(value, key)
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect()
}

/// `a, b and 3 more` for a list with its `*_more` count.
fn joined(value: &Value, key: &str, more_key: &str) -> String {
    let mut text = strings(value, key).join(", ");
    let more = u64_of(value, more_key);
    if more > 0 {
        text.push_str(&format!(" and {more} more"));
    }
    text
}

/// `2024-01-08T10:15:00+01:00` → `2024-01-08 10:15` (local time of the RFC 3339 date).
fn short_date(date: &str) -> String {
    match (date.get(0..10), date.get(11..16)) {
        (Some(day), Some(time)) => format!("{day} {time}"),
        _ => date.to_string(),
    }
}

fn day(date: &str) -> String {
    date.get(0..10).unwrap_or(date).to_string()
}

fn fit(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// Size for the text output, in binary units with one decimal (`512 B`, `12.5 KB`, `3.1 MB`,
/// `4.7 GB`): the scheme of every table and sentence of the command line.
pub(crate) fn size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    let b = bytes as f64;
    if b < KB {
        format!("{bytes} B")
    } else if b < KB * KB {
        format!("{:.1} KB", b / KB)
    } else if b < KB * KB * KB {
        format!("{:.1} MB", b / (KB * KB))
    } else {
        format!("{:.1} GB", b / (KB * KB * KB))
    }
}

/// A count with its thousands grouped by commas (`1204` as `1,204`), the grouping of the
/// command line texts. `--json` and `--count` keep plain numbers.
pub(crate) fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// The name of a serialised enum value (`not_installed`), empty for a value that does not
/// serialise as a string.
pub(crate) fn enum_name<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}

/// A bounded table cell: one line (control characters become spaces), at most
/// [`MAX_CELL_CHARS`] characters, a longer text ending with `…`.
pub fn cell(text: &str) -> String {
    let line: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    fit(&line, MAX_CELL_CHARS)
}

/// Is `cell` a number as the tables print them (`482113`, `482,113`, `12.5`)?
fn is_number(cell: &str) -> bool {
    cell.starts_with(|c: char| c.is_ascii_digit())
        && cell
            .chars()
            .all(|c| c.is_ascii_digit() || c == ',' || c == '.')
}

/// Table of the house rules: a header line, then one line per row, columns separated by two
/// spaces, no trailing spaces. A column whose cells are all numbers (empty cells aside) is
/// right-aligned. Cells are written as given: bound mail-derived text with [`cell`].
pub fn table(header: &[&str], rows: &[Vec<String>]) -> String {
    let right: Vec<bool> = (0..header.len())
        .map(|i| {
            let mut cells = rows
                .iter()
                .filter_map(|row| row.get(i))
                .filter(|c| !c.is_empty())
                .peekable();
            cells.peek().is_some() && cells.all(|c| is_number(c))
        })
        .collect();
    aligned(header, rows, &right)
}

/// `key  value` lines, the values aligned after the widest key.
pub fn key_values(rows: &[(&str, String)]) -> String {
    let width = rows
        .iter()
        .map(|(key, _)| key.chars().count())
        .max()
        .unwrap_or(0);
    let mut out = String::new();
    for (key, value) in rows {
        let line = format!("{key:<width$}  {value}");
        out.push_str(line.trim_end());
        out.push('\n');
    }
    out
}

/// Aligned table: header line then one line per row; `right[i]` right-aligns column `i`. The
/// last column is not padded (no trailing spaces).
fn aligned(headers: &[&str], rows: &[Vec<String>], right: &[bool]) -> String {
    let columns = headers.len();
    let mut widths: Vec<usize> = headers.iter().map(|h| h.chars().count()).collect();
    for row in rows {
        for (i, cell) in row.iter().enumerate().take(columns) {
            if let Some(width) = widths.get_mut(i) {
                *width = (*width).max(cell.chars().count());
            }
        }
    }
    let mut out = String::new();
    let header: Vec<String> = headers.iter().map(|h| h.to_string()).collect();
    for row in std::iter::once(&header).chain(rows) {
        let mut line = String::new();
        for (i, cell) in row.iter().enumerate().take(columns) {
            let width = widths.get(i).copied().unwrap_or(0);
            let pad = width.saturating_sub(cell.chars().count());
            let last = i + 1 == columns;
            if i > 0 {
                line.push_str("  ");
            }
            if right.get(i).copied().unwrap_or(false) {
                line.push_str(&" ".repeat(pad));
                line.push_str(cell);
            } else {
                line.push_str(cell);
                if !last {
                    line.push_str(&" ".repeat(pad));
                }
            }
        }
        out.push_str(line.trim_end());
        out.push('\n');
    }
    out
}

/// `--list-mailboxes`.
pub fn mailboxes(value: &Value) -> Rendered {
    let list = items(value, "mailboxes");
    if list.is_empty() {
        return Rendered::out(
            "No mailbox is registered yet. Open a mailbox in Mbox Viewer first.\n".to_string(),
        );
    }
    let rows: Vec<Vec<String>> = list
        .iter()
        .map(|m| {
            vec![
                str_of(m, "id").to_string(),
                fit(str_of(m, "name"), MAX_CELL_CHARS),
                str_of(m, "kind").to_string(),
                str_of(m, "status").to_string(),
                thousands(u64_of(m, "message_count")),
                day(str_of(m, "date_min")),
                day(str_of(m, "date_max")),
                str_of(m, "path").to_string(),
            ]
        })
        .collect();
    Rendered::out(aligned(
        &[
            "ID", "NAME", "KIND", "STATUS", "MESSAGES", "FIRST", "LAST", "PATH",
        ],
        &rows,
        &[false, false, false, false, true, false, false, false],
    ))
}

/// `--search`: the table, then a line with the range shown and the total.
pub fn search(value: &Value) -> Rendered {
    let list = items(value, "items");
    let total = u64_of(value, "total");
    let offset = u64_of(value, "offset");
    let mut stdout = String::new();
    if list.is_empty() {
        if total == 0 {
            stdout.push_str("No message matches the query.\n");
        } else {
            stdout.push_str(&format!(
                "No message at offset {offset}: the query matches {total} messages.\n"
            ));
        }
    } else {
        let rows = message_rows(list);
        stdout.push_str(&aligned(
            &["ID", "DATE", "FROM", "SUBJECT"],
            &rows,
            &[true, false, false, false],
        ));
        stdout.push_str(&range_line(value, list.len()));
    }
    Rendered {
        stdout,
        stderr: warnings(value),
    }
}

/// Lines for stderr from the `warnings` list of a result (search), in text and JSON mode.
pub fn warnings(value: &Value) -> Vec<String> {
    items(value, "warnings")
        .iter()
        .map(|w| format!("warning: {}: {}", str_of(w, "code"), str_of(w, "message")))
        .collect()
}

/// Lines for stderr of a result, in text and JSON mode: the mailboxes `--search-all` skipped,
/// the ids `--export` did not find, then the query warnings.
pub fn notes(value: &Value) -> Vec<String> {
    let mut lines: Vec<String> = items(value, "skipped")
        .iter()
        .map(|m| {
            format!(
                "warning: mailbox_not_ready: mailbox \"{}\" is not ready ({}) and was not searched",
                str_of(m, "name"),
                str_of(m, "status")
            )
        })
        .collect();
    let unknown: Vec<String> = items(value, "unknown_ids")
        .iter()
        .map(Value::to_string)
        .collect();
    if !unknown.is_empty() {
        lines.push(format!(
            "warning: message_not_found: these ids were not found: {}",
            unknown.join(", ")
        ));
    }
    lines.extend(warnings(value));
    lines
}

/// Table rows `ID DATE FROM SUBJECT` of search-like items (`--search`, `--similar`).
fn message_rows(list: &[Value]) -> Vec<Vec<String>> {
    list.iter()
        .map(|item| {
            let mut from = strings(item, "from").first().cloned().unwrap_or_default();
            let others =
                strings(item, "from").len().saturating_sub(1) as u64 + u64_of(item, "from_more");
            if others > 0 {
                from.push_str(&format!(" +{others}"));
            }
            vec![
                u64_of(item, "id").to_string(),
                short_date(str_of(item, "date")),
                fit(&from, MAX_CELL_CHARS),
                str_of(item, "subject").to_string(),
            ]
        })
        .collect()
}

/// The range line of a paged result: `Messages <first> to <last> of <total>.` and the next
/// offset.
fn range_line(value: &Value, shown: usize) -> String {
    let total = u64_of(value, "total");
    let offset = u64_of(value, "offset");
    let last = offset.saturating_add(shown as u64);
    let mut line = format!(
        "Messages {} to {last} of {total}.",
        offset.saturating_add(1)
    );
    if let Some(next) = value.get("next_offset").and_then(Value::as_u64) {
        line.push_str(&format!(" Use --offset {next} for the next page."));
    }
    line.push('\n');
    line
}

/// Day names of the weekday keys `1` (Monday) to `7` (Sunday).
const WEEKDAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

/// `--stats`: a table of keys and counts, then a summary line.
pub fn stats(value: &Value) -> Rendered {
    let group = str_of(value, "group_by");
    let list = items(value, "buckets");
    let total = u64_of(value, "total");
    if total == 0 {
        return Rendered {
            stdout: "No message matches the query.\n".to_string(),
            stderr: notes(value),
        };
    }
    let rows: Vec<Vec<String>> = list
        .iter()
        .map(|b| {
            let key = str_of(b, "key");
            let key = match (group, key.parse::<usize>()) {
                ("weekday", Ok(day @ 1..=7)) => format!("{key} {}", WEEKDAYS[day - 1]),
                _ => key.to_string(),
            };
            vec![key, thousands(u64_of(b, "count"))]
        })
        .collect();
    let mut out = aligned(
        &[&group.to_ascii_uppercase(), "COUNT"],
        &rows,
        &[false, true],
    );
    let messages = if total == 1 {
        "1 message matches".to_string()
    } else {
        format!("{} messages match", thousands(total))
    };
    out.push_str(&format!("{messages} the query."));
    let distinct = u64_of(value, "distinct");
    if (list.len() as u64) < distinct {
        let which = if group == "month" {
            "most recent"
        } else {
            "largest"
        };
        out.push_str(&format!(
            " The {} {which} of {distinct} values are shown.",
            list.len()
        ));
    }
    let missing = u64_of(value, "missing");
    if missing > 0 {
        let what = match group {
            "sender" | "domain" => "sender address",
            "label" => "label",
            _ => "date",
        };
        out.push_str(&format!(" {missing} of them have no {what}."));
    }
    out.push('\n');
    Rendered {
        stdout: out,
        stderr: notes(value),
    }
}

/// `--people`: a table of the people, then `<n> people (showing <k>)`. `filtered` says that the
/// request had a query, so an empty result speaks of the query and not of the mailbox.
pub fn people(value: &Value, filtered: bool) -> Rendered {
    let total = u64_of(value, "total");
    if total == 0 {
        let sentence = if filtered {
            "No person matches the query.\n"
        } else {
            "No person in this mailbox.\n"
        };
        return Rendered::out(sentence.to_string());
    }
    let list = items(value, "people");
    let rows: Vec<Vec<String>> = list
        .iter()
        .map(|p| {
            vec![
                cell(str_of(p, "name")),
                cell(str_of(p, "address")),
                thousands(u64_of(p, "messages")),
                thousands(u64_of(p, "from")),
                thousands(u64_of(p, "to")),
                day(str_of(p, "first_date")),
                day(str_of(p, "last_date")),
                thousands(u64_of(p, "threads")),
                thousands(u64_of(p, "attachments")),
            ]
        })
        .collect();
    let mut out = aligned(
        &[
            "NAME",
            "ADDRESS",
            "MESSAGES",
            "FROM",
            "TO",
            "FIRST",
            "LAST",
            "THREADS",
            "ATTACHMENTS",
        ],
        &rows,
        &[false, false, true, true, true, false, false, true, true],
    );
    let people = if total == 1 { "person" } else { "people" };
    out.push_str(&format!(
        "{} {people} (showing {})\n",
        thousands(total),
        list.len()
    ));
    Rendered::out(out)
}

/// `--similar`: the table of `--search`.
pub fn similar(value: &Value) -> Rendered {
    let list = items(value, "items");
    if list.is_empty() {
        return Rendered::out("No similar message was found.\n".to_string());
    }
    Rendered::out(aligned(
        &["ID", "DATE", "FROM", "SUBJECT"],
        &message_rows(list),
        &[true, false, false, false],
    ))
}

/// `--attachment-text`: header lines, a blank line and the text (or why there is none).
pub fn attachment_text(value: &Value) -> Rendered {
    let mut out = String::new();
    header(&mut out, "Message", &u64_of(value, "id").to_string());
    header(
        &mut out,
        "Attachment",
        &u64_of(value, "attachment_index").to_string(),
    );
    header(&mut out, "File", str_of(value, "filename"));
    header(&mut out, "Type", str_of(value, "mime"));
    header(&mut out, "Size", &size(u64_of(value, "size")));
    header(&mut out, "Format", str_of(value, "format"));
    header(&mut out, "Flags", &strings(value, "flags").join(", "));
    out.push('\n');
    match (str_of(value, "text"), str_of(value, "hint")) {
        ("", "") => out.push_str("(This attachment has no text.)\n"),
        ("", hint) => {
            out.push_str(hint);
            out.push('\n');
        }
        (text, _) => {
            out.push_str(text);
            out.push('\n');
        }
    }
    if value.get("truncated").and_then(Value::as_bool) == Some(true) {
        out.push_str(&format!(
            "\n[The text is truncated at {} characters or at the extraction limits.]\n",
            u64_of(value, "max_chars")
        ));
    }
    Rendered::out(out)
}

/// `--search-all`: the table of `--search` with the mailbox name first, then the range line.
pub fn search_all(value: &Value) -> Rendered {
    let list = items(value, "items");
    let total = u64_of(value, "total");
    let names: std::collections::HashMap<&str, &str> = items(value, "mailboxes")
        .iter()
        .map(|m| (str_of(m, "id"), str_of(m, "name")))
        .collect();
    let mut stdout = String::new();
    if list.is_empty() {
        if total == 0 {
            stdout.push_str("No message matches the query.\n");
        } else {
            stdout.push_str(&format!(
                "No message at offset {}: the query matches {total} messages.\n",
                u64_of(value, "offset")
            ));
        }
    } else {
        let rows: Vec<Vec<String>> = list
            .iter()
            .zip(message_rows(list))
            .map(|(item, row)| {
                let mailbox = str_of(item, "mailbox");
                let name = names.get(mailbox).copied().unwrap_or(mailbox);
                std::iter::once(fit(name, MAX_CELL_CHARS))
                    .chain(row)
                    .collect()
            })
            .collect();
        stdout.push_str(&aligned(
            &["MAILBOX", "ID", "DATE", "FROM", "SUBJECT"],
            &rows,
            &[false, true, false, false, false],
        ));
        stdout.push_str(&range_line(value, list.len()));
    }
    Rendered {
        stdout,
        stderr: notes(value),
    }
}

/// `--export`: one line with the number of messages, the path and the size.
pub fn export(value: &Value) -> Rendered {
    let messages = u64_of(value, "messages");
    let what = if messages == 1 {
        "1 message".to_string()
    } else {
        format!("{} messages", thousands(messages))
    };
    Rendered {
        stdout: format!(
            "Exported {what} to {} ({}).\n",
            str_of(value, "path"),
            size(u64_of(value, "size"))
        ),
        stderr: notes(value),
    }
}

fn header(out: &mut String, name: &str, text: &str) {
    if !text.is_empty() {
        out.push_str(&format!("{name}: {text}\n"));
    }
}

/// Header lines shared by a message and a thread member.
fn summary_headers(out: &mut String, value: &Value) {
    header(out, "Labels", &joined(value, "labels", "labels_more"));
    header(out, "Tags", &strings(value, "tags").join(", "));
    header(out, "Folders", &strings(value, "folders").join(", "));
    header(out, "Flags", &strings(value, "flags").join(", "));
}

/// `--message`: header lines, attachments, a blank line and the text.
pub fn message(value: &Value) -> Rendered {
    let mut out = String::new();
    header(&mut out, "Id", &u64_of(value, "id").to_string());
    header(&mut out, "Date", str_of(value, "date"));
    header(&mut out, "From", &joined(value, "from", "from_more"));
    header(&mut out, "To", &joined(value, "to", "to_more"));
    header(&mut out, "Cc", &joined(value, "cc", "cc_more"));
    header(&mut out, "Subject", str_of(value, "subject"));
    header(&mut out, "Message-ID", str_of(value, "message_id"));
    summary_headers(&mut out, value);
    let attachments = items(value, "attachments");
    if !attachments.is_empty() {
        out.push_str("Attachments:\n");
        for a in attachments {
            let name = match str_of(a, "filename") {
                "" => "(no name)",
                name => name,
            };
            out.push_str(&format!(
                "  {}. {name} ({}, {})\n",
                u64_of(a, "index"),
                str_of(a, "mime"),
                size(u64_of(a, "size"))
            ));
        }
        let more = u64_of(value, "attachments_more");
        if more > 0 {
            out.push_str(&format!("  {more} more attachments are not listed.\n"));
        }
    }
    out.push('\n');
    match str_of(value, "text") {
        "" => out.push_str("(This message has no text.)\n"),
        text => {
            out.push_str(text);
            out.push('\n');
        }
    }
    if value.get("truncated").and_then(Value::as_bool) == Some(true) {
        out.push_str(&format!(
            "\n[The text is truncated at {} characters.]\n",
            u64_of(value, "max_chars")
        ));
    }
    Rendered::out(out)
}

/// `--thread`: one block per message, in date order.
pub fn thread(value: &Value) -> Rendered {
    let messages = items(value, "messages");
    let total = u64_of(value, "total");
    let omitted = u64_of(value, "omitted");
    let mut out = format!(
        "Thread {} has {total} messages.",
        str_of(value, "thread_id")
    );
    if omitted > 0 {
        out.push_str(&format!(
            " This view shows {} of them. Run --thread with the first or last id shown to see \
             the earlier or later messages.",
            messages.len()
        ));
    }
    out.push('\n');
    for m in messages {
        out.push('\n');
        let from = joined(m, "from", "from_more");
        out.push_str(&format!(
            "--- {}  {}  {from}\n",
            u64_of(m, "id"),
            short_date(str_of(m, "date"))
        ));
        header(&mut out, "To", &joined(m, "to", "to_more"));
        header(&mut out, "Subject", str_of(m, "subject"));
        summary_headers(&mut out, m);
        if m.get("has_attachment").and_then(Value::as_bool) == Some(true) {
            out.push_str("Attachments: yes\n");
        }
        out.push('\n');
        match str_of(m, "text") {
            "" => out.push_str("(This message has no text.)\n"),
            text => {
                out.push_str(text);
                out.push('\n');
            }
        }
        if m.get("truncated").and_then(Value::as_bool) == Some(true) {
            out.push_str("[The text is truncated. Read the whole message with --message.]\n");
        }
    }
    Rendered::out(out)
}

/// `--labels`.
pub fn labels(value: &Value) -> Rendered {
    let list = items(value, "labels");
    if list.is_empty() {
        return Rendered::out("This mailbox has no label.\n".to_string());
    }
    let rows: Vec<Vec<String>> = list
        .iter()
        .map(|l| vec![str_of(l, "name").to_string(), thousands(u64_of(l, "count"))])
        .collect();
    let mut out = aligned(&["LABEL", "COUNT"], &rows, &[false, true]);
    let more = u64_of(value, "labels_more");
    if more > 0 {
        out.push_str(&format!("{more} more labels are not shown.\n"));
    }
    Rendered::out(out)
}

/// `--tags-and-folders`: one table, tags first, then folders (`KIND` `folder`, or `dynamic`
/// for a saved search; an unreadable annotations file is an error of [`super::execute`], never
/// rendered).
pub fn tags_and_folders(value: &Value) -> Rendered {
    let mut rows: Vec<Vec<String>> = Vec::new();
    for t in items(value, "tags") {
        let color = usize::try_from(u64_of(t, "color"))
            .ok()
            .and_then(|i| COLOR_NAMES.get(i))
            .copied()
            .unwrap_or_default();
        rows.push(vec![
            "tag".to_string(),
            fit(str_of(t, "name"), MAX_CELL_CHARS),
            thousands(u64_of(t, "count")),
            format!("color {color}"),
        ]);
    }
    for f in items(value, "folders") {
        let query = str_of(f, "query");
        let kind = if str_of(f, "kind") == "dynamic" {
            "dynamic"
        } else {
            "folder"
        };
        rows.push(vec![
            kind.to_string(),
            fit(str_of(f, "name"), MAX_CELL_CHARS),
            thousands(u64_of(f, "count")),
            if query.is_empty() {
                String::new()
            } else {
                format!("query {query}")
            },
        ]);
    }
    if rows.is_empty() {
        return Rendered::out("This mailbox has no tag and no folder.\n".to_string());
    }
    Rendered::out(aligned(
        &["KIND", "NAME", "COUNT", "DETAIL"],
        &rows,
        &[false, false, true, false],
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn generic_tables_key_values_and_cells() {
        let out = table(
            &["ACTION", "NAME", "MESSAGES", "PATH"],
            &[
                vec![
                    "indexed".into(),
                    "All mail".into(),
                    "482,113".into(),
                    "/a".into(),
                ],
                vec!["failed".into(), "Work".into(), String::new(), "/b/c".into()],
            ],
        );
        assert_eq!(
            out,
            "ACTION   NAME      MESSAGES  PATH\nindexed  All mail   482,113  /a\nfailed   Work                /b/c\n"
        );
        assert_eq!(table(&["A", "B"], &[]), "A  B\n");
        assert_eq!(
            key_values(&[
                ("language", "fr".into()),
                ("mcp.token", "set".into()),
                ("empty", String::new())
            ]),
            "language   fr\nmcp.token  set\nempty\n"
        );
        assert_eq!(cell("a\tb\nc"), "a b c");
        let long = cell(&"x".repeat(100));
        assert_eq!(long.chars().count(), MAX_CELL_CHARS);
        assert!(long.ends_with('…'));
        assert_eq!(cell("short"), "short");
    }

    #[test]
    fn tables_align_columns_without_trailing_spaces() {
        let out = aligned(
            &["ID", "NAME", "N"],
            &[
                vec!["1".into(), "é long name".into(), "3".into()],
                vec!["22".into(), "b".into(), "1000".into()],
            ],
            &[true, false, true],
        );
        assert_eq!(
            out,
            "ID  NAME            N\n 1  é long name     3\n22  b            1000\n"
        );
        assert!(out.lines().all(|l| !l.ends_with(' ')));
    }

    #[test]
    fn mailboxes_table_and_empty_registry() {
        let value = json!({ "mailboxes": [{
            "id": "0123456789abcdef", "name": "archive", "path": "/tmp/archive.mbox", "kind": "mbox",
            "status": "ready", "message_count": 30,
            "date_min": "2024-01-08T10:15:00+01:00", "date_max": "2024-09-15T08:00:00+02:00"
        }]});
        let out = mailboxes(&value).stdout;
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].starts_with("ID"));
        assert!(lines[0].ends_with("PATH"));
        assert!(lines[1].contains("0123456789abcdef  archive"));
        assert!(lines[1].contains("2024-01-08  2024-09-15  /tmp/archive.mbox"));
        assert!(
            mailboxes(&json!({ "mailboxes": [] }))
                .stdout
                .starts_with("No mailbox")
        );
    }

    #[test]
    fn search_table_footer_and_warnings() {
        let value = json!({
            "total": 31, "offset": 0, "limit": 2, "next_offset": 2,
            "items": [
                { "id": 4, "date": "2024-03-01T09:30:00+01:00", "from": ["Alice <alice@example.com>"], "subject": "Plan" },
                { "id": 12, "from": ["A <a@x>", "B <b@x>"], "from_more": 1, "subject": "" }
            ],
            "warnings": [{ "code": "unknown_tag", "message": "Unknown tag: \"x\"" }]
        });
        let rendered = search(&value);
        let lines: Vec<&str> = rendered.stdout.lines().collect();
        assert_eq!(
            lines[0],
            "ID  DATE              FROM                       SUBJECT"
        );
        assert_eq!(
            lines[1],
            " 4  2024-03-01 09:30  Alice <alice@example.com>  Plan"
        );
        assert_eq!(lines[2], "12                    A <a@x> +2");
        assert_eq!(
            lines[3],
            "Messages 1 to 2 of 31. Use --offset 2 for the next page."
        );
        assert_eq!(
            rendered.stderr,
            ["warning: unknown_tag: Unknown tag: \"x\""]
        );
        let empty = search(&json!({ "total": 0, "offset": 0, "items": [] }));
        assert_eq!(empty.stdout, "No message matches the query.\n");
        let beyond = search(&json!({ "total": 3, "offset": 10, "items": [] }));
        assert!(beyond.stdout.contains("matches 3 messages"));
    }

    #[test]
    fn counts_are_grouped_by_thousands() {
        assert_eq!(thousands(0), "0");
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(1000), "1,000");
        assert_eq!(thousands(1204), "1,204");
        assert_eq!(thousands(482_113), "482,113");
        assert_eq!(thousands(1_234_567), "1,234,567");
        assert_eq!(thousands(u64::MAX), "18,446,744,073,709,551,615");
    }

    #[test]
    fn sizes_use_binary_units_up_to_gigabytes() {
        assert_eq!(size(0), "0 B");
        assert_eq!(size(512), "512 B");
        assert_eq!(size(1023), "1023 B");
        assert_eq!(size(2048), "2.0 KB");
        assert_eq!(size(3 * 1024 * 1024), "3.0 MB");
        assert_eq!(size(5_000_000_000), "4.7 GB");
        assert_eq!(size(2 * 1024 * 1024 * 1024), "2.0 GB");
    }

    #[test]
    fn enum_names_are_the_serialised_names() {
        assert_eq!(
            enum_name(&crate::model::ModelState::NotInstalled),
            "not_installed"
        );
        assert_eq!(enum_name(&crate::settings::Language::Fr), "fr");
        // Not a string: empty.
        assert_eq!(enum_name(&3), "");
    }

    #[test]
    fn older_tables_group_their_counts() {
        let value = json!({ "mailboxes": [{
            "id": "0123456789abcdef", "name": "archive", "path": "/a.mbox", "kind": "mbox",
            "status": "ready", "message_count": 482_113
        }]});
        assert!(mailboxes(&value).stdout.contains("  482,113  "));
        let out = labels(&json!({ "labels": [{ "name": "Inbox", "count": 12_345 }] })).stdout;
        assert_eq!(out, "LABEL   COUNT\nInbox  12,345\n");
        let out = stats(&json!({
            "group_by": "year", "total": 12_000, "distinct": 1,
            "buckets": [{ "key": "2024", "count": 12_000 }]
        }))
        .stdout;
        assert_eq!(
            out,
            "YEAR   COUNT\n2024  12,000\n12,000 messages match the query.\n"
        );
        let out =
            export(&json!({ "messages": 1204, "path": "/x/a.mbox", "size": 5_000_000_000u64 }))
                .stdout;
        assert_eq!(out, "Exported 1,204 messages to /x/a.mbox (4.7 GB).\n");
    }

    #[test]
    fn people_table_and_summary() {
        let value = json!({ "total": 1204, "offset": 0, "limit": 2, "people": [
            { "address": "sam@example.net", "name": "Sam Owner", "messages": 1500, "from": 900,
              "to": 600, "first_date": "2019-03-01T09:30:00+01:00",
              "last_date": "2024-09-30T18:00:00+02:00", "threads": 410, "attachments": 12 },
            { "address": "x@example.org", "messages": 2, "from": 0, "to": 2, "threads": 1,
              "attachments": 0 }
        ]});
        assert_eq!(
            people(&value, false).stdout,
            "NAME       ADDRESS          MESSAGES  FROM   TO  FIRST       LAST        THREADS  ATTACHMENTS\n\
             Sam Owner  sam@example.net     1,500   900  600  2019-03-01  2024-09-30      410           12\n\
             \x20          x@example.org           2     0    2                                1            0\n\
             1,204 people (showing 2)\n"
        );
        let empty = json!({ "total": 0, "offset": 0, "limit": 50, "people": [] });
        assert_eq!(people(&empty, false).stdout, "No person in this mailbox.\n");
        assert_eq!(people(&empty, true).stdout, "No person matches the query.\n");
        let one = json!({ "total": 1, "people": [{ "address": "a@b.c", "messages": 1 }] });
        assert!(people(&one, true).stdout.ends_with("\n1 person (showing 1)\n"));
    }

    #[test]
    fn long_cells_are_cut_with_an_ellipsis() {
        assert_eq!(fit("abcdef", 4), "abc…");
        assert_eq!(fit("abc", 4), "abc");
    }

    #[test]
    fn message_headers_attachments_and_text() {
        let value = json!({
            "id": 3, "date": "2024-03-01T09:30:00+01:00", "from": ["Alice <alice@example.com>"],
            "to": ["Bob <bob@example.com>"], "to_more": 2, "subject": "Plan",
            "labels": ["Inbox"], "attachments": [{ "index": 1, "filename": "plan.pdf", "mime": "application/pdf", "size": 2048 }],
            "text": "Hello\nWorld", "text_source": "plain", "truncated": true, "max_chars": 1000
        });
        let out = message(&value).stdout;
        assert!(out.starts_with(
            "Id: 3\nDate: 2024-03-01T09:30:00+01:00\nFrom: Alice <alice@example.com>\n"
        ));
        assert!(out.contains("To: Bob <bob@example.com> and 2 more\n"));
        assert!(out.contains("Labels: Inbox\n"));
        assert!(!out.contains("Cc:"));
        assert!(
            out.contains("Attachments:\n  1. plan.pdf (application/pdf, 2.0 KB)\n\nHello\nWorld\n")
        );
        assert!(out.ends_with("[The text is truncated at 1000 characters.]\n"));
        assert!(
            message(&json!({ "id": 1 }))
                .stdout
                .contains("(This message has no text.)")
        );
    }

    #[test]
    fn thread_blocks() {
        let value = json!({
            "thread_id": "t1", "total": 3, "omitted": 1,
            "messages": [
                { "id": 1, "date": "2024-03-01T09:30:00+01:00", "from": ["A <a@x>"], "subject": "Hi", "text": "One" },
                { "id": 2, "from": ["B <b@x>"], "subject": "Re: Hi", "text": "Two", "truncated": true }
            ]
        });
        let out = thread(&value).stdout;
        assert!(out.starts_with("Thread t1 has 3 messages. This view shows 2 of them. Run --thread with the first or last id shown to see the earlier or later messages.\n\n--- 1  2024-03-01 09:30  A <a@x>\nSubject: Hi\n\nOne\n"));
        assert!(out.contains("--- 2    B <b@x>\nSubject: Re: Hi\n\nTwo\n[The text is truncated."));
    }

    #[test]
    fn labels_tags_and_folders() {
        let out = labels(&json!({ "labels": [{ "name": "Inbox", "count": 12 }, { "name": "Work", "count": 3 }] })).stdout;
        assert_eq!(out, "LABEL  COUNT\nInbox     12\nWork       3\n");
        assert_eq!(
            labels(&json!({ "labels": [] })).stdout,
            "This mailbox has no label.\n"
        );
        let out = tags_and_folders(&json!({
            "tags": [{ "id": "t1", "name": "urgent", "color": 0, "count": 2 }],
            "folders": [{ "id": "f1", "name": "Taxes", "count": 5, "kind": "static", "query": "subject:tax" }, { "id": "f2", "name": "Kept", "count": 1, "kind": "static" }, { "id": "f3", "name": "Unread", "count": 7, "kind": "dynamic", "query": "is:unread" }]
        }))
        .stdout;
        assert_eq!(
            out,
            "KIND     NAME    COUNT  DETAIL\ntag      urgent      2  color red\nfolder   Taxes       5  query subject:tax\nfolder   Kept        1\ndynamic  Unread      7  query is:unread\n"
        );
        assert!(
            tags_and_folders(&json!({ "tags": [], "folders": [] }))
                .stdout
                .contains("no tag")
        );
    }
}
