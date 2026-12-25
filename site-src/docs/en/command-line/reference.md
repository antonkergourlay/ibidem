---
title: Command line reference
description: This page lists every command of the Mbox Viewer command line with its arguments, options, class, JSON output and exit codes.
section: command-line
order: 7
updated: 2026-12-09
published: 2026-12-06
related:
  - command-line/overview
  - command-line/search-and-read
  - command-line/index-mailboxes
  - command-line/extract-from-an-archive
  - command-line/tags-and-folders
  - command-line/settings-and-ai-model
  - mcp/tools
faq:
  - q: How many commands are there?
    a: >-
      There are 49 commands in seven groups. `mbox-viewer --help` lists them in the same order as
      this page, and `mbox-viewer --help <command>` prints the details of one.
  - q: Which commands need the app to be closed?
    a: >-
      Twelve commands do. They are `--index`, `--update`, `--reindex`, `--remove`, `--embed`,
      `--set-settings`, `--share`, `--unshare`, `--regenerate-mcp-token`, `--install-model`,
      `--reinstall-model` and `--uninstall-model`.
  - q: Which commands need --yes?
    a: >-
      Five commands need it. They are `--remove`, `--delete-tag`, `--delete-folder`,
      `--regenerate-mcp-token` and `--uninstall-model`. `--set-settings` needs it only to replace a settings file that
      cannot be read.
  - q: Is the JSON output stable?
    a: >-
      Yes. A command that has an MCP twin prints the JSON of that MCP tool, and the other commands
      print the shapes listed on this page. New fields can appear, so a script should ignore the
      fields it does not know.
  - q: Which exit codes can a command return?
    a: >-
      It depends on its class. Every command can return 0, 2 and 4, and commands that read mail
      can also return 1 and 3. Commands that need the app to be closed add 5, 6 and the signal codes
      129, 130 and 143. `--extract` adds 6 and the signal codes.
  - q: Can I abbreviate an option?
    a: >-
      No. Every option is written in full, and an unknown option stops the command with exit code
      2. An option with a value accepts both `--limit 20` and `--limit=20`.
  - q: Where do I find the JSON fields of the MCP results?
    a: >-
      The [Tools reference](/docs/mcp/tools) describes them. `--search` prints the result of
      `search_messages`, `--message` the result of `get_message`, and so on for each command that
      names an MCP tool in the tables.
  - q: What are --mcp and --export-mcpb?
    a: >-
      They start the MCP server and write the MCP bundle of Claude Desktop. They are not commands of
      this list. An AI assistant starts `--mcp`, and the app runs `--export-mcpb` for you.
---

This page lists the 49 commands of Mbox Viewer {{version}} in the order of `mbox-viewer --help`.
[Use Mbox Viewer from a terminal](/docs/command-line/overview) explains how to start the
executable, how to name a mailbox and what the classes mean. Each class appears in the tables as
one of three phrases:

| Class phrase | Classes | Meaning |
|---|---|---|
| Works while the app is open | Info, read, tags and folders | The command runs whether the app is open or not. |
| Needs the app to be closed | Exclusive | While the app or another such command uses the data folder, the command exits with code 5 and changes nothing, unless `--wait` is given. |
| Works on a private copy | Private | The command works in its own temporary folder and leaves nothing in the library. |

`<mailbox>` is a mailbox id, name, path or the start of a name. `<query>` is a query in the
syntax of the app search box. `<id>` is a message id printed by `--search`, and `<index>` is an
attachment number printed by `--message`. "Selection" means exactly one of `--query QUERY`,
`--ids LIST`, `--ids -` and `--folder FOLDER`. A JSON field followed by `?` appears only when it
has a value.

## Read

| Command | Arguments | Options | Class | `--json` |
|---|---|---|---|---|
| `--list-mailboxes` | (none) | `--json` | Works while the app is open | `{ "mailboxes": [ { "id", "name", "path", "kind", "status", "message_count", ... } ] }` (the `list_mailboxes` result) |
| `--search` | `<mailbox> [<query>...]` | `--limit N`, `--offset N`, `--sort ORDER`, `--mode MODE`, `--json` | Works while the app is open | `{ "total", "offset", "limit", "items": [...], "next_offset", "warnings"? }` (the `search_messages` result) |
| `--search-all` | `[<query>...]` | `--limit N`, `--offset N`, `--sort ORDER`, `--mode MODE`, `--json` | Works while the app is open | the `search_all_mailboxes` result |
| `--count` | `<mailbox> [<query>...]` | `--json` | Works while the app is open | `{ "total", "warnings"? }` |
| `--message` | `<mailbox> <id>` | `--max-chars N`, `--json` | Works while the app is open | the `get_message` result |
| `--thread` | `<mailbox> <id>` | `--json` | Works while the app is open | the `get_thread` result |
| `--raw` | `<mailbox> <id>` | `--out FILE`, `--overwrite` (needs `--out`), `--json` | Works while the app is open | `{ "id", "size", "raw" }`, or `{ "id", "size", "path" }` with `--out` |
| `--attachment-text` | `<mailbox> <id> <index>` | `--max-chars N`, `--json` | Works while the app is open | the `get_attachment_text` result |
| `--save-attachment` | `<mailbox> <id> <index>` | `--out FOLDER` or `--out -` (required), `--file-name NAME`, `--overwrite`, `--json` | Works while the app is open | `{ "path", "file_name", "size" }` (the `save_attachment` result). `--out -` writes the bytes and refuses `--json`, `--file-name` and `--overwrite`. |
| `--similar` | `<mailbox> <id>` | `--limit N`, `--json` | Works while the app is open | the `search_similar` result |
| `--stats` | `<mailbox> [<query>...]` | `--group-by GROUP` (required), `--limit N`, `--json` | Works while the app is open | the `get_statistics` result |
| `--people` | `<mailbox>` | `--query TEXT`, `--sort FIELD`, `--order asc\|desc`, `--offset N`, `--limit N`, `--json` | Works while the app is open | `{ "total", "offset", "limit", "people": [ { "address", "name"?, "names"?, "domain"?, "messages", "from", "to", "first_date"?, "last_date"?, "threads", "attachments" } ], "next_offset"? }` (the `list_people` result, where `next_offset` is the `--offset` of the next page) |
| `--labels` | `<mailbox>` | `--json` | Works while the app is open | the `list_labels` result |
| `--suggest-senders` | `<mailbox> <prefix>` | `--json` | Works while the app is open | `{ "suggestions": [ { "value", "count" } ] }` |

[Search and read mail from a terminal](/docs/command-line/search-and-read) describes these
commands with examples.

## Mailboxes

| Command | Arguments | Options | Class | `--json` |
|---|---|---|---|---|
| `--list-archive` | `<zip>` | `--json` | Works while the app is open (it reads no data folder) | `{ "entries": [ { "name", "kind", "size" } ] }` |
| `--index` | `<path>...` | `--entry NAME` (exactly one `.zip` path), `--no-embed`, `--wait DURATION`, `--progress FORMAT`, `--json` | Needs the app to be closed | results |
| `--update` | `[<mailbox>...]`, every mailbox when none is given | `--no-embed`, `--wait DURATION`, `--progress FORMAT`, `--json` | Needs the app to be closed | results |
| `--reindex` | `<mailbox>...` | `--no-embed`, `--wait DURATION`, `--progress FORMAT`, `--json` | Needs the app to be closed | results |
| `--remove` | `<mailbox>...` | `--yes` (required), `--wait DURATION`, `--json` | Needs the app to be closed | results |
| `--embed` | `[<mailbox>...]`, every ready mailbox when none is given | `--wait DURATION`, `--progress FORMAT`, `--json` | Needs the app to be closed | results |

"results" is this object, with one item per path or mailbox:

```json
{
  "results": [
    {
      "input": "<the argument>",
      "action": "indexed",
      "mailbox": { "id": "...", "name": "...", "status": "ready" },
      "messages": 48213,
      "errors": 0,
      "status_reason": "<when the mailbox ended in an error state>",
      "error": { "code": "...", "message": "...", "params": {} },
      "ai_search": { "state": "failed", "error": { "code": "internal", "message": "..." } }
    }
  ]
}
```

`action` is `indexed`, `reindexed`, `unchanged`, `prepared`, `removed`, `failed`, `missing` or
`cancelled`. `mailbox` is the `list_mailboxes` item, or `null` when no mailbox exists for the
target. `messages`, `errors`, `status_reason` and `error` appear only when they apply.
`ai_search` appears when `--index`, `--update` or `--reindex` prepared the mailbox for AI search.
Its `state` is `queued`, `running`, `ready`, `partial`, `cancelled` or `failed`, and a failed state
adds `error` and makes the command exit with code 6. [Index and update mailboxes from a
terminal](/docs/command-line/index-mailboxes) describes these commands.

## Extract

| Command | Arguments | Options | Class | `--json` |
|---|---|---|---|---|
| `--export` | `<mailbox>` | Selection (required), `--out FOLDER` (required), `--format FORMAT`, `--file-name NAME`, `--overwrite`, `--json` | Works while the app is open | `{ "path", "file_name", "format", "messages", "size" }` (the `export_messages` result) |
| `--extract` | `<path>...` | `--out FOLDER` (required), `--query QUERY` (default: every message), `--entry NAME`, `--format FORMAT`, `--file-name NAME` (one mailbox only), `--overwrite`, `--work-dir FOLDER`, `--progress FORMAT`, `--json` | Works on a private copy | `{ "indexed", "sources": [ <list_mailboxes item> ], "exports": [ <export_messages result> ] }` |

One export file holds 10,000 messages and 2 GiB at most, and `--ids` accepts 10,000 ids for
`--export`. A larger selection stops both commands with `export_too_many` or `export_too_large`
and exit code 1 before any file is written. [Extract the messages that match a
search](/docs/command-line/extract-from-an-archive) describes both commands.

## Tags and folders

| Command | Arguments | Options | Class | `--json` |
|---|---|---|---|---|
| `--tags-and-folders` | `<mailbox>` | `--json` | Works while the app is open | the `list_tags_and_folders` result |
| `--create-tag` | `<mailbox> <name>` | `--color COLOR`, `--json` | Works while the app is open | `{ "tag", "created" }` |
| `--update-tag` | `<mailbox> <tag>` | `--name NAME`, `--color COLOR` (at least one), `--json` | Works while the app is open | `{ "tag" }` |
| `--delete-tag` | `<mailbox> <tag>` | `--yes` (required), `--json` | Works while the app is open | `{ "tag", "deleted": true }` |
| `--add-tag` | `<mailbox> <tag>...` | Selection (required), `--dry-run`, `--json` | Works while the app is open | `{ "updated", "unknown_ids", "matched" }` |
| `--remove-tag` | `<mailbox> <tag>...` | Selection (required), `--dry-run`, `--json` | Works while the app is open | `{ "updated", "unknown_ids", "matched" }` |
| `--create-folder` | `<mailbox> <name>` | `--query QUERY`, `--json` | Works while the app is open | `{ "folder", "created", "added"? }` |
| `--create-dynamic-folder` | `<mailbox> <name>` | `--query QUERY` (required), `--json` | Works while the app is open | `{ "folder" }` |
| `--rename-folder` | `<mailbox> <folder> <new name>` | `--json` | Works while the app is open | `{ "folder" }` |
| `--delete-folder` | `<mailbox> <folder>` | `--yes` (required), `--json` | Works while the app is open | `{ "folder", "deleted": true }` |
| `--add-to-folder` | `<mailbox> <folder>` | Selection (required), `--dry-run`, `--json` | Works while the app is open | `{ "updated", "unknown_ids", "matched" }` |
| `--remove-from-folder` | `<mailbox> <folder>` | Selection (required), `--dry-run`, `--json` | Works while the app is open | `{ "updated", "unknown_ids", "matched" }` |
| `--set-folder-query` | `<mailbox> <folder>` | `--query QUERY` (required), `--json` | Works while the app is open | `{ "folder" }` |
| `--refresh-folders` | `<mailbox> [<folder>...]`, the out-of-date folders when none is given | `--json` | Works while the app is open | `{ "folders": [ <folder item> ] }` |

With `--dry-run`, the four bulk commands print `{ "matched", "unknown_ids", "dry_run": true }`.
Their selection accepts up to 500,000 messages. Tag and folder objects are the items of the
`list_tags_and_folders` result. [Tag and file messages from a
script](/docs/command-line/tags-and-folders) describes these commands.

## Settings and MCP

| Command | Arguments | Options | Class | `--json` |
|---|---|---|---|---|
| `--settings` | (none) | `--json` | Works while the app is open | the settings, with `mcp.token` always `null` and `mcp.token_set` |
| `--set-settings` | (none) | `--language LANGUAGE`, `--mcp on\|off`, `--mcp-writes on\|off`, `--mcp-export-dir FOLDER\|none`, `--model-prompt ask\|never` (at least one), `--yes`, `--wait DURATION`, `--json` | Needs the app to be closed | the settings, as `--settings` prints them |
| `--share` | `<mailbox>...` | `--wait DURATION`, `--json` | Needs the app to be closed | the settings, as `--settings` prints them |
| `--unshare` | `<mailbox>...` | `--wait DURATION`, `--json` | Needs the app to be closed | the settings, as `--settings` prints them |
| `--regenerate-mcp-token` | (none) | `--yes` (required), `--wait DURATION`, `--json` | Needs the app to be closed | the settings, as `--settings` prints them |
| `--mcp-config` | (none) | `--json` | Works while the app is open | the MCP configuration snippets, token included |

[Change settings and the AI model from a terminal](/docs/command-line/settings-and-ai-model)
describes these commands.

## AI search model

| Command | Arguments | Options | Class | `--json` |
|---|---|---|---|---|
| `--model-status` | (none) | `--json` | Works while the app is open | the model status, `{ "state", "model_id", "download_bytes", "bytes_done", "installed_at", "error", "fallback_available", "prompt", "snoozed_until", "model_dir" }` |
| `--install-model` | (none) | `--allow-fallback`, `--no-embed`, `--wait DURATION`, `--progress FORMAT`, `--json` | Needs the app to be closed | the model status |
| `--reinstall-model` | (none) | `--no-embed`, `--wait DURATION`, `--progress FORMAT`, `--json` | Needs the app to be closed | the model status |
| `--uninstall-model` | (none) | `--yes` (required), `--wait DURATION`, `--json` | Needs the app to be closed | the model status |

`state` is `not_installed`, `downloading`, `verifying`, `installed` or `failed`. `--model-status`
reports only `not_installed`, `installed` or `failed`, because it never reads a download of
another process. `--uninstall-model --yes` without an installed model changes nothing and
exits with code 0, even while the app is open.

## Info

| Command | Arguments | Options | Class | `--json` |
|---|---|---|---|---|
| `--paths` | (none) | `--json` | Works while the app is open | `{ "data_dir", "logs_dir", "audit_log", "settings_file", "model_dir", "executable" }` |
| `--help` | `[<command>]` | (none) | Works while the app is open | (text only) |
| `--version` | (none) | (none) | Works while the app is open | (text only: `mbox-viewer {{version}}`, followed by ` (headless)` in the build without a window) |

`--help add-tag` and `--help --add-tag` print the same help. Two flags start the app in another
mode and are not commands of this list. `--mcp` runs the MCP server that AI assistants start, and
`--export-mcpb <path>` writes the bundle that Claude Desktop installs.

The headless build, compiled without the desktop app, accepts every command of this page and
both modes. When it starts without a command, it stops with exit code 2 and points to `--help`. The
[Docker image](/docs/command-line/docker) ships that build.

## Which options are there?

| Option | Values | Commands | Effect |
|---|---|---|---|
| `--limit N` | 1 to 1000 (default 50), 1 to 50 for `--similar` (default 10), 1 to 100 for `--stats` (default 20) | `--search`, `--search-all`, `--people`, `--similar`, `--stats` | It sets how many results are printed. |
| `--offset N` | 0 to 10000 (default 0), 0 to 100000 for `--people` | `--search`, `--search-all`, `--people` | It skips that many results first. |
| `--sort ORDER` | `date_desc` (default), `date_asc` or `relevance`, or a field for `--people` | `--search`, `--search-all`, `--people` | It orders the results. With `--people`, the field is `messages` (the default), `from`, `to`, `first`, `last`, `threads`, `attachments`, `name` or `address`. |
| `--order asc\|desc` | `asc` or `desc` | `--people` | It sorts in ascending or descending order. By default, the largest counts and the most recent dates are first, and names and addresses are in alphabetical order. |
| `--mode MODE` | `keyword` (default), `semantic` or `hybrid` | `--search`, `--search-all` | It chooses how the query is matched. The last two need the AI search model. |
| `--max-chars N` | 1000 to 20000 for `--message`, 1000 to 200000 for `--attachment-text` (default 20000) | `--message`, `--attachment-text` | It cuts the text at N characters. |
| `--group-by GROUP` | `sender`, `domain`, `month`, `label` or `weekday` | `--stats` | It chooses how the messages are counted. |
| `--query QUERY` | A query, or for `--people` some words (up to 200 characters) | `--export`, `--extract`, the bulk commands, `--create-folder`, `--create-dynamic-folder`, `--set-folder-query`, `--people` | It selects the messages that match. An empty query selects every message. With `--people`, it keeps the people whose name, address or domain contains every word, with case and accents ignored. |
| `--ids LIST` | Ids separated by commas, or `-` for standard input | `--export`, the bulk commands | It selects the messages with these ids. |
| `--folder FOLDER` | A folder name or id | `--export`, the bulk commands | It selects the messages of the folder. |
| `--format FORMAT` | `mbox` (default) or `eml_zip` | `--export`, `--extract` | It writes one `.mbox` file or a zip of `.eml` files. |
| `--out PATH` | An existing folder, a file for `--raw`, or `-` for `--save-attachment` | `--raw`, `--save-attachment`, `--export`, `--extract` | It names where the output is written. |
| `--file-name NAME` | A plain file name | `--save-attachment`, `--export`, `--extract` | It names the file written. |
| `--overwrite` | (none) | `--raw`, `--save-attachment`, `--export`, `--extract` | It replaces a file of the same name. |
| `--entry NAME` | An entry printed by `--list-archive` | `--index`, `--extract` | It opens one entry of a single zip archive. |
| `--work-dir FOLDER` | An existing folder | `--extract` | It holds the private copy instead of the system temporary folder. |
| `--color COLOR` | 0 to 15, or `red`, `orange`, `amber`, `yellow`, `lime`, `green`, `emerald`, `teal`, `cyan`, `sky`, `blue`, `indigo`, `violet`, `purple`, `pink` or `rose` | `--create-tag`, `--update-tag` | It sets the colour of the tag. |
| `--name NAME` | A tag name | `--update-tag` | It renames the tag. |
| `--dry-run` | (none) | `--add-tag`, `--remove-tag`, `--add-to-folder`, `--remove-from-folder` | It prints how many messages match and changes nothing. |
| `--language LANGUAGE` | `system`, `en` or `fr` | `--set-settings` | It sets the language of the app. |
| `--mcp on\|off` | `on` or `off` | `--set-settings` | It turns the MCP server on or off. |
| `--mcp-writes on\|off` | `on` or `off` | `--set-settings` | It lets AI assistants tag, file and export messages, or not. |
| `--mcp-export-dir FOLDER\|none` | An existing folder, or `none` | `--set-settings` | It sets or clears the export folder of AI assistants. |
| `--model-prompt ask\|never` | `ask` or `never` | `--set-settings` | It shows or hides the proposal to install the AI search model at startup. |
| `--allow-fallback` | (none) | `--install-model` | It accepts the download from the fallback server if the main server fails. |
| `--no-embed` | (none) | `--index`, `--update`, `--reindex`, `--install-model`, `--reinstall-model` | It prepares no mailbox for AI search afterwards. |
| `--yes` | (none) | `--remove`, `--delete-tag`, `--delete-folder`, `--regenerate-mcp-token`, `--uninstall-model`, `--set-settings` | It confirms a change that loses data or breaks connected AI assistants. |
| `--wait DURATION` | `30s`, `90m`, `8h`, `7d` (1 second to 7 days) | Every command that needs the app to be closed | It waits for the data folder instead of exiting with code 5. |
| `--progress FORMAT` | `text` (default), `json` or `none` | `--index`, `--update`, `--reindex`, `--embed`, `--install-model`, `--reinstall-model`, `--extract` | It chooses how the progress is written to standard error. |
| `--json` | (none) | Every command except `--help` and `--version` | It prints the result as JSON. |
| `--` | (none) | Every command | It ends the options, so that a query word can start with `--`. |

## Which exit codes does each class return?

| Code | Meaning | Info | Read, tags and folders | Needs the app to be closed | Private copy |
|---|---|---|---|---|---|
| 0 | The command succeeded. | Yes | Yes | Yes | Yes |
| 1 | Not found or not ready (mailbox, message, attachment, tag, folder, model), an unreadable index or tags file, or a refusal of the app. Nothing was changed. | No | Yes | Yes | Yes |
| 2 | The arguments are wrong, a name matches several mailboxes, a name or colour is not valid, or `--yes` is missing. | Yes | Yes | Yes | Yes |
| 3 | The data folder of the app cannot be read. | No | Yes | Yes | Yes |
| 4 | The output or a file cannot be written. | Yes | Yes | Yes | Yes |
| 5 | The app or another command uses the data folder (after `--wait`, if given). Nothing was changed. | No | No | Yes | No |
| 6 | A job ran and failed for at least one target. The result is still printed. | No | No | Yes | Yes |
| 129, 130, 143 | SIGHUP, Ctrl-C or SIGTERM interrupted the command, and the jobs were cancelled cleanly. | No | No | Yes | Yes |

`--help` and `--version` belong to the info class with `--paths`. A read, tag or folder command
stopped by Ctrl-C ends at once with the default code of the system, and each of its writes is
either complete or absent.
