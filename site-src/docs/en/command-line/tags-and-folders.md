---
title: Tag and file messages from a script
description: Create tags and folders, tag and file messages by query or by id and refresh dynamic folders from a terminal, while the app stays open.
section: command-line
order: 5
updated: 2026-12-06
published: 2026-12-06
related:
  - command-line/overview
  - command-line/search-and-read
  - command-line/reference
  - sort-and-classify/tags
  - sort-and-classify/virtual-folders
  - sort-and-classify/dynamic-folders
  - search/operators
faq:
  - q: Can I tag messages while the app is open?
    a: >-
      Yes. The tag and folder commands change only the tags file of one mailbox, under the same
      lock as the app. The app shows the change the next time it reads the mailbox.
  - q: Does --add-tag create the tag?
    a: >-
      No. `--add-tag` refuses a tag that does not exist with exit code 1. Create it first with
      `--create-tag`, which changes nothing when the tag exists.
  - q: How do I try a change before making it?
    a: >-
      Add `--dry-run` to `--add-tag`, `--remove-tag`, `--add-to-folder` or `--remove-from-folder`.
      The command prints how many messages match and writes nothing.
  - q: Can I run the same command twice?
    a: >-
      Yes. Creating a tag or a folder that exists changes nothing and exits with code 0, and adding a
      tag that a message already has leaves it as it is. A second run reports `"updated": 0`.
  - q: Why does --delete-tag ask for --yes?
    a: >-
      Deleting a tag takes it off every message, and that cannot be undone. Without `--yes`, the
      command says how many messages carry the tag, changes nothing and exits with code 2.
  - q: How do I tag the messages that another command found?
    a: >-
      Pass their ids on standard input with `--ids -`. The ids can be separated by commas, spaces or
      new lines, so the output of `jq -r '.items[].id'` works as it is.
  - q: Does the command line refresh dynamic folders?
    a: >-
      Yes. `--create-dynamic-folder` and `--set-folder-query` fill the folder at once, and
      `--refresh-folders` runs the query again for the folders that are out of date.
  - q: How many messages can one command change?
    a: >-
      One command changes up to 500,000 messages. A query that matches more stops with `folder_cap`
      and exit code 1, and nothing is written.
  - q: Can I file messages into a dynamic folder?
    a: >-
      No. A dynamic folder follows its query, so `--add-to-folder` and `--remove-from-folder` refuse
      it with `dynamic_folder_not_editable` and exit code 1. Change its query with
      `--set-folder-query` instead.
---

The tag and folder commands do what the tag menu and the folder menu of the app do. They create,
rename and delete tags and folders, tag and file messages by query, by id or by folder, and refresh
dynamic folders. They work while the app is open: each change goes through the same locked
transaction as the app, so no change of the app or of the command line is lost. The app shows the
change the next time it reads the mailbox. As in the app, the mailbox must be `ready`.

## Which commands are there?

| Command | Arguments | What it does |
|---|---|---|
| `--create-tag` | `<mailbox> <name>` | It creates a tag. `--color` chooses its colour. |
| `--update-tag` | `<mailbox> <tag>` | It renames a tag with `--name` or changes its colour with `--color`. |
| `--delete-tag` | `<mailbox> <tag> --yes` | It deletes a tag and takes it off its messages. |
| `--add-tag` | `<mailbox> <tag>...` and a selection | It adds one or more existing tags to the selected messages. |
| `--remove-tag` | `<mailbox> <tag>...` and a selection | It takes tags off the selected messages. |
| `--create-folder` | `<mailbox> <name>` | It creates a static folder. With `--query`, it files the current matches. |
| `--create-dynamic-folder` | `<mailbox> <name> --query QUERY` | It creates a dynamic folder that follows its query. |
| `--rename-folder` | `<mailbox> <folder> <new name>` | It renames a static or dynamic folder. |
| `--delete-folder` | `<mailbox> <folder> --yes` | It deletes a folder. Its messages stay in the mailbox. |
| `--add-to-folder` | `<mailbox> <folder>` and a selection | It files the selected messages into a static folder. |
| `--remove-from-folder` | `<mailbox> <folder>` and a selection | It takes the selected messages out of a static folder. |
| `--set-folder-query` | `<mailbox> <folder> --query QUERY` | It changes the query of a dynamic folder and refreshes it. |
| `--refresh-folders` | `<mailbox> [<folder>...]` | It refreshes the named dynamic folders. Without names, every out-of-date one is refreshed. |

A tag or a folder is named by its name, in any case, or by the id that `--tags-and-folders
--json` prints. `--tags-and-folders` lists them with their counts, as [Search and read mail from a
terminal](/docs/command-line/search-and-read) shows.

## How do I create and change tags?

```sh
mbox-viewer --create-tag "All mail" urgent --color red
mbox-viewer --update-tag "All mail" urgent --name Urgent --color blue
mbox-viewer --delete-tag "All mail" Urgent --yes
```

```text
Created the tag "urgent".
Updated the tag "Urgent".
Deleted the tag "Urgent" (it was on 12 messages).
```

`--color` takes a number from 0 to 15 or one of the 16 colour names of the app:

| Numbers | Names |
|---|---|
| 0 to 7 | `red`, `orange`, `amber`, `yellow`, `lime`, `green`, `emerald`, `teal` |
| 8 to 15 | `cyan`, `sky`, `blue`, `indigo`, `violet`, `purple`, `pink`, `rose` |

Without `--color`, a new tag takes the next colour of that list. `--create-tag` with the name of an
existing tag changes nothing, prints the existing tag and exits with code 0. Names follow the rules
of the app. A name that is empty, too long or holds quotes or control characters stops the command
with a `name_` error code and exit code 2, and a rename onto the name of another tag stops it with `tag_exists` and exit code 1.

## How do I choose the messages to change?

`--add-tag`, `--remove-tag`, `--add-to-folder` and `--remove-from-folder` take exactly one
selection:

| Selection | Messages selected |
|---|---|
| `--query QUERY` | It selects every message that matches the query. `tag:` and `folder:` work in it. |
| `--ids LIST` | It selects the messages whose ids are listed. Commas separate the ids. |
| `--ids -` | It reads the ids from standard input. The ids are separated by commas, spaces or new lines. |
| `--folder FOLDER` | It selects the messages of a static or dynamic folder, given by name or id. |

```sh
mbox-viewer --add-tag "All mail" urgent --query 'from:boss has:attachment' --dry-run
mbox-viewer --add-tag "All mail" urgent --query 'from:boss has:attachment'
mbox-viewer --remove-tag "All mail" urgent --ids 1834217,1790544
mbox-viewer --add-tag "All mail" urgent review --folder Invoices
```

```text
42 messages match; nothing was changed (--dry-run).
Tagged 42 messages with "urgent".
Took "urgent" off 2 messages.
```

One command changes up to 500,000 messages. A query that matches more stops with `folder_cap` and
exit code 1. Ids that the mailbox does not have are listed on standard error and skipped. When
none of the ids exists, the command exits with code 1 and changes nothing. A query that matches no
message changes nothing and exits with code 0.

### How do I pass ids from another command?

`--ids -` reads the ids from standard input, so the result of a search can feed a tag or a folder:

```sh
mbox-viewer --similar "All mail" 1834217 --json | jq -r '.items[].id' \
  | mbox-viewer --add-to-folder "All mail" Related --ids -
```

The input can hold up to 16 MiB of ids. An empty input or a word that is not an id stops the
command with exit code 2 before anything is written.

### What does --dry-run print?

`--dry-run` resolves the selection, counts the messages and writes nothing. With `--json`, it
prints `{ "matched": 42, "unknown_ids": [], "dry_run": true }`. Without `--dry-run`, the JSON is
`{ "updated": 42, "unknown_ids": [], "matched": 42 }`. `matched` counts the selected messages and
`updated` counts the ones that really changed. A message that already has the tag, or already sits
in the folder, is not counted in `updated`, so a second run reports `"updated": 0` and writes
nothing.

## How do I create and fill folders?

```sh
mbox-viewer --create-folder "All mail" Keep --query 'from:alice'
mbox-viewer --add-to-folder "All mail" Keep --ids 1834217
mbox-viewer --remove-from-folder "All mail" Keep --folder Atlas
mbox-viewer --rename-folder "All mail" Keep Kept
mbox-viewer --delete-folder "All mail" Kept --yes
```

```text
Created the folder "Keep" and filed 2 messages in it.
Filed 1 message in "Keep".
Took 1 message out of "Keep".
Renamed the folder "Keep" to "Kept".
```

`--create-folder` with `--query` records the query with the folder and files its current matches
once. Later messages are not added on their own. Use a dynamic folder for that. When a static
folder of that name exists, the command changes nothing and reports `"created": false`. Use
`--add-to-folder --query` to file new matches into it. `--delete-folder` without `--yes` says how
many messages the folder holds, changes nothing and exits with code 2. The messages themselves
always stay in the mailbox.

## How do I work with dynamic folders?

A [dynamic folder](/docs/sort-and-classify/dynamic-folders) is a saved search whose messages
follow its query.

```sh
mbox-viewer --create-dynamic-folder "All mail" Invoices --query 'subject:invoice has:attachment'
mbox-viewer --set-folder-query "All mail" Invoices --query 'subject:invoice -tag:paid'
mbox-viewer --refresh-folders "All mail"
mbox-viewer --refresh-folders "All mail" Invoices
```

```text
Created the dynamic folder "Invoices" (48 messages).
Changed the query of the dynamic folder "Invoices" (9 messages).
Every dynamic folder is up to date; nothing was changed.
```

- `--create-dynamic-folder` and `--set-folder-query` run the query at once and store the
  messages. A query that names the folder itself, or that makes a loop of folders, stops with exit
  code 2.
- A dynamic folder becomes out of date when the mailbox is indexed again or when a tag or folder
  that its query names changes. `--refresh-folders` without folder names refreshes those, and
  with names it refreshes the named ones even when they are up to date. It prints the refreshed
  folders as a `KIND NAME COUNT DETAIL` table.
- A refresh that fails, such as a query with more than 500,000 results, keeps the previous
  messages of the folder. The JSON item carries a `refresh_error`, standard error gets a
  warning, and the exit code stays 0.
- `--create-dynamic-folder` with the name and the query of an existing dynamic folder changes
  nothing. Another query, or the name of a static folder, stops with `folder_exists` and exit code
  1.

The app refreshes dynamic folders on its own when you select a mailbox. The command line refreshes
them only when you run one of these commands, and the MCP server never does.

## Which JSON do the commands print?

| Command | `--json` |
|---|---|
| `--create-tag` | `{ "tag": { "id", "name", "color" }, "created" }` |
| `--update-tag` | `{ "tag" }` |
| `--delete-tag` | `{ "tag", "deleted": true }` |
| `--add-tag`, `--remove-tag`, `--add-to-folder`, `--remove-from-folder` | `{ "updated", "unknown_ids", "matched" }`, or `{ "matched", "unknown_ids", "dry_run": true }` with `--dry-run` |
| `--create-folder` | `{ "folder", "created" }`, plus `"added"` with `--query` |
| `--create-dynamic-folder`, `--set-folder-query`, `--rename-folder` | `{ "folder" }` |
| `--delete-folder` | `{ "folder", "deleted": true }` |
| `--refresh-folders` | `{ "folders": [ ... ] }` |

Tag and folder objects are the items of the `list_tags_and_folders` MCP tool, which the [Tools
reference](/docs/mcp/tools) describes. A deleted tag or folder is printed as it was before the
deletion.

## What can go wrong?

| Text after `mbox-viewer:` | Exit code |
|---|---|
| `tag_not_found: Tag not found: <name>` | 1 |
| `folder_cap: ...` when a selection or a dynamic folder holds more than 500,000 messages | 1 |
| `dynamic_folder_not_editable: ...` when a command tries to file messages into a dynamic folder | 1 |
| `the tags and folders of mailbox "<name>" cannot be read.` | 1 |
| `the mailbox "<name>" was removed from Mbox Viewer while the command ran, so nothing was changed.` | 1 |
| `--delete-tag would remove the tag "urgent" from 1,204 messages. Run the command again with --yes to confirm.` | 2 |
| A `name_` code, `invalid_color`, or a `dynamic_folder_query_` code | 2 |

The command line never repairs or replaces a tags file that it cannot read. Open the mailbox in
the app to repair the file, then run the command again.
