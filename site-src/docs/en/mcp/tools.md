---
title: Tools reference
description: The Mbox Viewer MCP server provides 19 tools, 3 prompts and resources. This page gives their parameters, answers, limits and error codes.
section: mcp
order: 6
updated: 2026-12-09
related:
  - mcp/overview
  - mcp/permissions
  - mcp/audit-log
  - search/ai-search
faq:
  - q: Which tool should an agent call first?
    a: >-
      The agent should call `list_mailboxes` first. Every other tool takes a mailbox id of 16
      hexadecimal characters, and only this tool returns the ids of the shared mailboxes.
  - q: Which query syntax does search_messages accept?
    a: >-
      It accepts the same query language as the search bar of the app. Operators such as `from:`,
      `subject:`, `has:attachment`, `label:`, `after:`, `newer_than:`, `larger:`, `tag:` and
      `folder:` work, as do `-term`, `OR` and quoted phrases.
  - q: How many results does one search return?
    a: >-
      One search returns 20 results by default and 50 at most. The agent reads the next page by
      passing `next_offset` as `offset`. The offset can go up to 10,000.
  - q: Does get_message return the HTML of an email?
    a: >-
      No. It converts HTML to plain text and returns at most 20,000 characters. It never returns
      HTML, raw headers, images or attachment bytes.
  - q: Which tools change something?
    a: >-
      Seven tools change something. `create_tag`, `set_message_tags`, `create_folder`,
      `add_to_folder` and `remove_from_folder` change tags and folders. `save_attachment` and
      `export_messages` write a file into the export directory.
  - q: Why does a write tool answer writes_not_allowed?
    a: >-
      **Allow changes to tags and folders** is off in Settings. Turn it on in the **MCP server (AI
      agents)** section, and the next call works without a client restart.
  - q: Can the agent delete a tag or a folder?
    a: >-
      No. The server has no tool to rename or delete a tag or a folder, and no tool that deletes a
      message. You do these things in the app.
  - q: What are the mbox:// resources?
    a: >-
      Each shared mailbox is a resource named `mbox://<mailbox id>`. Its tags and folders are at
      `mbox://<mailbox id>/tags` and `mbox://<mailbox id>/folders`, and each message can be read as
      plain text at `mbox://<mailbox id>/messages/<id>`. They apply the same permission checks as
      the tools.
  - q: How many calls can run at the same time?
    a: >-
      Two calls run at the same time in one server process. Each client starts its own process.
  - q: Can the agent export a whole virtual folder?
    a: >-
      Yes. `export_messages` accepts a `folder_id` instead of `ids` or `query`, and writes every
      message of that folder. For a dynamic folder, it exports the messages of the last refresh.
  - q: Can the agent tell a dynamic folder from a static one?
    a: >-
      Yes. Each folder in the answer of `list_tags_and_folders` carries a `kind`, `static` or
      `dynamic`, and the `query` of a dynamic folder. The agent cannot create a dynamic folder or
      change its messages.
  - q: Can the agent search all my mailboxes in one call?
    a: >-
      Yes. `search_all_mailboxes` runs one query over every mailbox you share and merges the results.
      Each result carries the id of its mailbox, and mailboxes that are not shared are never searched.
  - q: Can the agent read the text of a PDF attachment?
    a: >-
      Yes. `get_attachment_text` extracts the text of a PDF, Office, OpenDocument, RTF, text or
      HTML attachment when the agent calls it. It never returns the bytes of the file.
  - q: Can the agent search by meaning instead of keywords?
    a: >-
      Yes, when you installed the AI search model in the app. The agent passes `mode` set to
      `hybrid` or `semantic` to `search_messages` or `search_all_mailboxes`. Without the model, these
      modes answer `model_not_installed`, and the server never downloads the model itself.
  - q: Which prompts does the server offer?
    a: >-
      It offers `summarize_thread`, `find_messages_about` and `who_writes_about`. A client that
      supports MCP prompts lists them in its menu, and Claude Code offers them as slash commands.
---

The Mbox Viewer MCP server provides 19 tools. Twelve of them read data from the shared mailboxes.
Five change tags and virtual folders and need **Allow changes to tags and folders**. The last two,
`save_attachment` and `export_messages`, write a file and need an export directory. Every tool
except `list_mailboxes` and `search_all_mailboxes` takes a `mailbox` parameter, which is the id of
16 hexadecimal characters that `list_mailboxes` returns. The server also offers 3 prompts and
several resources, described at the end of this page.

## Which tools are there?

| Tool | What it does | Access | Since |
|---|---|---|---|
| `list_mailboxes` | Lists the shared mailboxes with their id, name, path, status, message count, date range and labels. | Read | 0.4.0 |
| `search_messages` | Searches one mailbox with the query language of the app and returns one page of summaries. | Read | 0.4.0 |
| `get_message` | Gives the headers, the plain text and the list of attachments of one message. | Read | 0.4.0 |
| `get_thread` | Gives the messages of a conversation in date order and shortens their text. | Read | 0.4.0 |
| `list_labels` | Lists the Gmail labels of a mailbox with their message counts. | Read | 0.4.0 |
| `list_tags_and_folders` | Lists the tags and virtual folders of a mailbox with their counts. It also gives the kind and the query of each folder. | Read | 0.4.0 |
| `suggest_senders` | Suggests up to 10 sender addresses that start with a prefix and puts the most frequent first. | Read | 0.4.0 |
| `get_attachment_text` | Gives the text extracted from one attachment of a message. | Read | 0.6.0 |
| `get_statistics` | Counts the messages of a query by sender, domain, month, label or weekday. | Read | 0.6.0 |
| `list_people` | Lists the people of a mailbox with how many messages were exchanged with each, when, in how many conversations and with how many attachments. | Read | 0.13.0 |
| `search_similar` | Finds the messages closest to one message, from the words of its subject, body, attachment names and attachment text. With the AI search model installed, it also uses the topic of the message. | Read | 0.6.0 |
| `search_all_mailboxes` | Searches every shared mailbox with one query and merges the results. | Read | 0.6.0 |
| `create_tag` | Creates a tag, or returns the existing one with `created: false`. | Write | 0.4.0 |
| `set_message_tags` | Adds tags to messages or removes them. | Write | 0.4.0 |
| `create_folder` | Creates a static virtual folder, or returns the existing one with `created: false`. | Write | 0.4.0 |
| `add_to_folder` | Adds messages to a static virtual folder. | Write | 0.4.0 |
| `remove_from_folder` | Removes messages from a static virtual folder. | Write | 0.4.0 |
| `save_attachment` | Saves one attachment into the export directory and returns the path written. | Export | 0.4.0 |
| `export_messages` | Writes a set of messages into the export directory as one `.mbox` file or as a zip of `.eml` files. | Export | 0.6.0 |

Every tool declares the four MCP annotations with an explicit boolean value. A client can then
warn you before a call that changes something.

| Tools | `readOnlyHint` | `destructiveHint` | `idempotentHint` | `openWorldHint` |
|---|---|---|---|---|
| Read (12 tools) | `true` | `false` | `true` | `false` |
| Write (5 tools) | `false` | `false` | `true` | `false` |
| Export (`save_attachment` and `export_messages`) | `false` | `true` | `false` | `false` |

Repeating a write call changes nothing more. An export can replace a file when the agent passes
`overwrite`. No tool reaches anything outside your shared mailboxes and the export directory.

## Which parameters does each tool take?

Integers also accept a string of digits such as `"20"`. A clamped value outside its range is
brought back into it, and the answer reports the value used. Any other value out of range answers
`invalid_argument`.

| Tool | Required | Optional |
|---|---|---|
| `list_mailboxes` | None | None |
| `search_messages` | `mailbox` | `query` (up to 2,000 characters, empty for all messages), `limit` (1 to 50, default 20, clamped), `offset` (0 to 10,000), `sort` (`date_desc` by default, `date_asc` or `relevance`), `mode` (`keyword` by default, `semantic` or `hybrid`) |
| `get_message` | `mailbox`, `id` | `max_chars` (1,000 to 20,000, default 20,000, clamped) |
| `get_thread` | `mailbox`, `id` | `limit` (1 to 50, default 10, clamped) |
| `list_labels` | `mailbox` | None |
| `list_tags_and_folders` | `mailbox` | None |
| `suggest_senders` | `mailbox` | `prefix` (up to 200 characters, empty for the most frequent senders) |
| `get_attachment_text` | `mailbox`, `id`, `attachment_index` (from `get_message`) | `max_chars` (1,000 to 200,000, default 20,000, clamped) |
| `get_statistics` | `mailbox`, `group_by` (`sender`, `domain`, `month`, `label` or `weekday`) | `query` (empty for all messages), `limit` (1 to 100, default 20, clamped) |
| `list_people` | `mailbox` | `query` (up to 200 characters, empty for everyone), `sort` (`messages` by default, `from`, `to`, `first`, `last`, `threads`, `attachments`, `name` or `address`), `order` (`asc` or `desc`), `offset` (0 to 100,000), `limit` (1 to 1,000, default 50, clamped) |
| `search_similar` | `mailbox`, `id` | `limit` (1 to 50, default 10, clamped) |
| `search_all_mailboxes` | None | `query` (up to 2,000 characters, empty for all messages), `limit` (1 to 50, default 20, clamped), `offset` (0 to 10,000), `sort` (`date_desc` by default, `date_asc` or `relevance`), `mode` (`keyword` by default, `semantic` or `hybrid`) |
| `create_tag` | `mailbox`, `name` (up to 60 characters, no quotation marks) | `color` (0 to 15 or a color name, default 0) |
| `set_message_tags` | `mailbox`, `ids` (1 to 200 message ids) | `add` and `remove` (up to 20 tag names or ids each, at least one of the two) |
| `create_folder` | `mailbox`, `name` (up to 60 characters, no quotation marks) | `query` (the search the folder came from) |
| `add_to_folder` | `mailbox`, `folder` (name or id), `ids` (1 to 200) | None |
| `remove_from_folder` | `mailbox`, `folder` (name or id), `ids` (1 to 200) | None |
| `save_attachment` | `mailbox`, `id`, `attachment_index` (from `get_message`) | `file_name` (a plain name, up to 255 characters), `overwrite` (default `false`) |
| `export_messages` | `mailbox`, and exactly one of `ids` (up to 10,000), `query` or `folder_id` (the id or the name of a virtual folder, case ignored) | `format` (`mbox` by default, or `eml_zip`), `file_name` (a plain name, up to 255 characters, default `<mailbox name> export.mbox` or `.zip`), `overwrite` (default `false`) |

The 16 color names of `create_tag` are red, orange, amber, yellow, lime, green, emerald, teal, cyan,
sky, blue, indigo, violet, purple, pink and rose, in palette order from 0 to 15.

Tag and folder references match an exact id first. Otherwise they match a name, and case does
not matter. An unknown tag or
folder answers `not_found` and changes nothing. Create the tag with `create_tag` first.
`add_to_folder` and `remove_from_folder` answer `invalid_argument` for a dynamic folder and change
nothing, because the query of that folder decides its messages.

## What does each tool return?

Every answer is one block of compact JSON. Empty fields are left out. Addresses have the form
`Name <address>`, and dates use RFC 3339 with the local time offset.

| Tool | Main fields of the answer |
|---|---|
| `list_mailboxes` | `mailboxes` with `id`, `name`, `path`, `status`, `message_count`, `date_min`, `date_max` and `labels`, plus a `hint` when no mailbox is shared |
| `search_messages` | `total`, `offset`, `limit`, `next_offset` (null at the end) and `items` with `id`, `date`, `from`, `to`, `subject`, `snippet`, `has_attachment`, `labels`, `tags`, `folders` and `flags`, plus `attachment_match: true` when only the text of an attachment matched and `semantic_match: true` when only the meaning of the message matched |
| `get_message` | The headers, `message_id`, `attachments` (index, file name, type and size), `text`, `text_source` (`plain` or `html`), `truncated`, `max_chars` and `flags` |
| `get_thread` | `thread_id`, `total`, `limit`, `omitted` and `messages`, each with its summary and text |
| `list_labels` | `labels` with `name` and `count` |
| `list_tags_and_folders` | The answer holds `tags` with `id`, `name`, `color` and `count`, and `folders` with `id`, `name`, `kind` (`static` or `dynamic`), `count` and `query`. A dynamic folder also carries `refreshed_at`, `stale: true` when its content may be out of date and `refresh_error` (a code) after a failed refresh |
| `suggest_senders` | `senders` with `address` and `count` |
| `create_tag`, `create_folder` | The tag or folder, and `created` |
| `set_message_tags`, `add_to_folder`, `remove_from_folder` | `updated` (the number of messages found) and `unknown_ids` |
| `save_attachment` | `path`, `file_name` and `size` |
| `get_attachment_text` | `id`, `attachment_index`, `filename`, `mime`, `size`, `format`, `status` (`text`, `no_text` or `unsupported`), `text`, `truncated`, `max_chars`, a `hint` when there is no text, and `flags` |
| `get_statistics` | `group_by`, `total`, `limit`, `distinct` (the number of groups before the limit), `missing` (the messages without a value for the grouping) and `buckets`, each with `key` and `count` |
| `list_people` | `total` (the people that match `query`), `offset`, `limit` and `people`, each with `address`, `name`, `names` (up to 5 names seen with the address), `domain`, `messages`, `from`, `to`, `first_date`, `last_date`, `threads` and `attachments`, plus `next_offset` when more people remain. A long page can return fewer people than `limit`, with `truncated: true`, and `next_offset` then starts right after the last person returned |
| `search_similar` | `id`, `limit` and `items`, with the same fields as the items of `search_messages` |
| `search_all_mailboxes` | The same fields as `search_messages`, and each item also carries its `mailbox` id. `mailboxes` lists the mailboxes searched with `id` and `name`, and `skipped` lists the shared mailboxes that are not ready with `id`, `name` and `status` |
| `export_messages` | `path`, `file_name`, `format`, `messages` (the number written), `size`, and `unknown_ids` when some ids do not exist |

A mailbox has one of five statuses. The status `ready` means the tools can use it. `indexing` means
the app is building its index. `stale` means the file changed since indexing, `missing` means the
file is gone, and `error` covers the other cases.

## What limits apply to the answers?

The server bounds every answer to keep the context of the agent small.

| Item | Limit |
|---|---|
| Search results per page | 20 by default, 50 at most |
| People per page | 50 by default, 1,000 at most |
| Search snippet | 200 characters, without markup |
| Text of one message | 20,000 characters, with `truncated: true` beyond |
| Messages of one thread | 10 by default, 50 at most |
| Text per thread message | 2,000 characters, and 40,000 for the whole thread |
| Attachments listed per message | 100, inline images excluded |
| Header field | 1,000 characters |
| Addresses per list | 50, with a `from_more` or `to_more` count beyond |
| Labels per message | 100, with a `labels_more` count beyond |
| Messages per write call | 200 |
| Text of one attachment | 20,000 characters by default and 200,000 at most, with `truncated: true` beyond |
| Statistics buckets | 20 by default, 100 at most |
| Similar messages | 10 by default, 50 at most |
| Messages per export | 10,000, and 2 GiB of messages in total |
| Files written by one session | 4 GiB in total for `save_attachment` and `export_messages`, and never more than half of the free space of the disk |
| Whole answer | 120,000 characters, with `truncated: true` beyond, except `get_attachment_text`, which can return up to 200,000 characters of text |
| Calls running at once | 2 per server process |

## What do the flags mean?

| Flag | Meaning |
|---|---|
| `invisible_chars_removed` | The server removed invisible or bidirectional characters from the message. |
| `hidden_html_suspected` | The HTML hides some text, for example with `display:none`, a tiny font or text in the background color. |
| `hidden_text_suspected` | Returned by `get_attachment_text`: the document holds text that its reader does not see. Word text marked hidden and OpenDocument text with `display: none` are left out of `text`. White or tiny text, and PDF text drawn invisible, stay in `text`. A scanned PDF with a text layer from character recognition also sets this flag. |
| `alternative_mismatch` | The plain-text version differs from the HTML that you see in the app. The `text` then comes from the HTML, and `text_source` is `html`. |

## What do the error codes mean?

An error answer starts with a stable code, followed by one sentence and the next step.

| Code | Cause | Fix |
|---|---|---|
| `mcp_disabled` | The server is off in Settings. | Tick **Enable the MCP server**. No client restart is needed. |
| `invalid_token` | The client holds an old or wrong token. | Copy the token or the configuration again and restart the client. |
| `mailbox_not_allowed` | The mailbox is not ticked, or the id does not exist. | Tick the mailbox under **Mailboxes the agent may see**. |
| `mailbox_not_ready` | The mailbox is being indexed, or its file changed or is missing. | Open the mailbox in Mbox Viewer and let indexing finish. |
| `writes_not_allowed` | A write tool was called while changes are off. | Tick **Allow changes to tags and folders**. |
| `export_dir_not_set` | No usable export directory is set. | Choose an **Export directory for attachments**. |
| `not_found` | The message, attachment, tag or folder does not exist. | Check the id or create the tag or folder first. |
| `invalid_argument` | A parameter is missing, has the wrong type or is out of range. | The message names the parameter and the allowed range. |
| `model_not_installed` | A search asked for `mode` `semantic` or `hybrid`, and the AI search model is not installed. | Install the model in **Settings › AI search**, or search with `mode` `keyword`. |
| `model_unreadable` | A search asked for `mode` `semantic` or `hybrid`, and the files of the installed model fail their checks. | Click **Download again** in **Settings › AI search**, or search with `mode` `keyword`. |
| `internal` | The server could not complete the call. | Retry once, then check the server log. |

## How do the tools work in detail?

Every tool works on the same index as the app and needs no network connection. The tools below
deserve more detail than the table gives.

- `get_attachment_text` extracts the text of a PDF, Word, PowerPoint, Excel, OpenDocument, RTF,
  plain text, CSV, Markdown, HTML or `.eml` attachment when the agent calls it. It uses the same
  reader as indexing. Take the `attachment_index` from the `attachments` list of `get_message`.
  The `status` is `unsupported` for another format and for a PDF, Office or OpenDocument file
  larger than 20 MiB. A file that holds no text, such as a scanned page, gives `no_text`. The tool
  reads the first 20 MiB of a larger text file and sets `truncated: true`.
  [Search inside attachments](/docs/search/attachments-content) lists the formats.
- `get_statistics` counts the messages that match `query` and groups them by `group_by`. The
  largest groups come first. Months instead come in calendar order and cover the most recent months
  with messages. Months are written `YYYY-MM`, weekdays go from `1` for Monday to `7` for Sunday,
  and both are counted in the time zone of the computer, like `after:` and `before:`. The domain is
  the part of the sender address after the @.
  [Statistics and filters](/docs/search/statistics-and-filters) shows the same counts in the app.
- `list_people` lists every address seen in From, To or Cc. `messages` counts the messages where
  the address appears, `from` the ones it sent, and `to` the ones it received in To or Cc. A
  message someone sent to themselves counts once in `from`. `threads` counts the conversations
  and `attachments` the attachments of those messages. `name` is the name seen most often with
  the address. The people with the most messages come first. By default, the largest counts and
  the most recent dates are first, and names and addresses are in alphabetical order.
- `search_similar` picks the distinctive words of one message, from its subject, its body, the
  names of its attachments and their text, and returns the messages that share the most of them.
  When the AI search model is installed and the message is prepared, it merges these
  messages with the messages whose topic is closest. It leaves out the message itself, the other
  messages of its conversation and every copy with the same Message-ID.
- `search_all_mailboxes` runs one query over every shared mailbox that is ready and merges the
  results by date (newest first by default) or by relevance. Each item carries the `mailbox` id to
  pass to `get_message`. Paging stops at 10,000 results, so `next_offset` is null beyond.
- `export_messages` writes a set of messages into the export directory. Pass their `ids`, a
  `query` to export every message that matches it, or a `folder_id` to export every message of a
  virtual folder. Give exactly one of the three. A dynamic folder exports the messages of its last
  refresh in the app, because the server never runs the query of a folder. When that folder is
  stale or its last refresh failed, the answer carries a warning with the date of the refresh. An
  unknown or empty folder answers `not_found`. The `mbox` format writes one `.mbox` file with
  the original bytes of each message (mboxrd, with a `From ` line before each message). The
  `eml_zip` format writes one zip file that holds one `.eml` file per message. Each name has the
  form `<id>-<subject>.eml`, where the subject is cleaned of unsafe characters, and each file
  carries the date of its message.
  One call exports 10,000 messages and 2 GiB at most. The file appears only once it is complete,
  and an existing file is replaced only with `overwrite: true`. The server never writes over the
  file of a mailbox that Mbox Viewer opened, shared or not, even with `overwrite: true`, and it
  refuses every export when the export directory lies inside a folder of messages that the app
  opened. `save_attachment` follows the same rule.

## How does the mode parameter work?

`search_messages` and `search_all_mailboxes` accept `mode`, which chooses how the query is
matched. The modes other than `keyword` need the [AI search model](/docs/search/ai-search),
which you install in the app.

| Mode | What the tool returns |
|---|---|
| `keyword` | The tool returns the messages that contain the words of the query. This is the default, and it matches the search bar of the app. |
| `semantic` | The tool returns the messages whose topic is closest to the plain words of the query. `sort` `relevance` orders them by closeness, and the date sorts order them by date. |
| `hybrid` | The tool merges the keyword results and the semantic results by reciprocal rank fusion, like the **AI search** button of the app. Exact keyword matches stay near the top. |

Operators such as `from:`, `label:` and `after:`, and words with a minus sign, filter the results
in every mode. An item found only by meaning carries `semantic_match: true` and has no snippet.
The answer carries the warning `semantic_index_incomplete` while a mailbox is still being
prepared. It carries `semantic_query_empty` when the query holds only operators, and the tool then
searches by keywords.

The server never downloads the model and never prepares a mailbox. It loads the model that the app
installed, computes the vector of the query only and reads the data that the app prepared. It
unloads the model after 5 idle minutes. Without the model, a mode other than `keyword` answers
`model_not_installed`, and the agent can retry with `keyword`. The audit log records the mode of
each search.

## What resources does the server expose?

Some clients read MCP resources in addition to the tools.

| Resource | Content |
|---|---|
| `mbox://<mailbox id>` | One shared mailbox, as JSON with the same fields as an item of `list_mailboxes` |
| `mbox://<mailbox id>/tags` | The tags of the mailbox with their id, name, color and message count, as JSON |
| `mbox://<mailbox id>/folders` | The virtual folders of the mailbox with their id, name, kind, message count and query, as JSON |
| `mbox://<mailbox id>/messages/<id>` | One message as plain text, between untrusted-content markers |

Resources apply the same permission checks and the same cleaning as the tools, and the audit log
records them. A mailbox you share later appears in the resource list only after a client restart,
while the tools see it at once.

## Which prompts does the server offer?

A prompt is a ready-made request that the client fills in and sends to the model. The model then
calls the tools above to answer it. Clients that support MCP prompts list them in a menu, and
Claude Code offers them as slash commands such as `/mcp__mbox-viewer__summarize_thread`.

| Prompt | Arguments | What it asks the model |
|---|---|---|
| `summarize_thread` | `mailbox`, `id` | Read the conversation of that message with `get_thread` and summarize it. |
| `find_messages_about` | `topic` | Search the shared mailboxes for the topic and list the messages that match. |
| `who_writes_about` | `topic` | Find who writes about the topic, with `get_statistics` grouped by sender. |

A prompt only shapes the request. The tools it leads to apply the same permissions as any other
call, and the audit log records each of them.
