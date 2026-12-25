---
title: Extract the messages that match a search
description: Export the messages that match a query straight from an mbox file or a Google Takeout archive, without adding it to the library and while the app stays open.
section: command-line
order: 4
updated: 2026-12-06
published: 2026-12-06
related:
  - command-line/overview
  - command-line/index-mailboxes
  - command-line/search-and-read
  - command-line/reference
  - sort-and-classify/export-messages
  - getting-started/export-from-gmail
  - search/operators
faq:
  - q: What is the difference between --extract and --export?
    a: >-
      `--export` writes messages of a mailbox that is already in the library. `--extract` takes
      mail files or zip archives, indexes a private copy, exports the matches and deletes the copy,
      so the library never sees the files.
  - q: Can I run --extract while the app is open?
    a: >-
      Yes. It works in its own temporary folder and never writes in the data folder of the app, so
      it runs with the app open or closed.
  - q: Does --extract leave anything behind?
    a: >-
      No. It deletes its work folder when it ends, also after an error or Ctrl-C. Only the export
      files stay, in the folder named by `--out`.
  - q: Which messages does --extract export when I give no query?
    a: >-
      It exports every message. Without `--query`, each mailbox of the paths is exported whole,
      within the limit of 10,000 messages and 2 GiB per file.
  - q: How many messages can one export hold?
    a: >-
      One file holds up to 10,000 messages and 2 GiB of messages. A larger selection is refused
      before any file is written, so narrow the query with `after:` and `before:` and run the
      command once per period.
  - q: Why is the archive not indexed again when I extract from it?
    a: >-
      It is already in the library. When every path names a mailbox that is ready, `--extract`
      exports from the existing index and indexes nothing, and its JSON says `"indexed": false`.
  - q: What do I do when the disk is full?
    a: >-
      Add `--work-dir` with a folder on a larger disk. The private copy and its index are written
      there instead of the system temporary folder, and they are deleted at the end.
  - q: Can I name the export file?
    a: >-
      Yes. `--file-name` names the file when the paths hold a single mailbox. With several
      mailboxes, each file is named after its mailbox and `--file-name` is refused.
  - q: Can --extract search by meaning?
    a: >-
      No. The private copy has no AI search data, so the query is matched by keyword. Index the
      archive with `--index` to use AI search on it.
---

`--extract` exports the messages that match a query straight from mail files or zip archives.
It does not add them to the library. It is the command to use when you need a few hundred messages
out of a large Google Takeout export and do not want to keep the archive in Mbox Viewer.
`--export` does the same for a mailbox that is already in the library. Both commands work while
the app is open.

## How do I extract messages from an archive?

```sh
mbox-viewer --extract takeout-001.zip takeout-002.zip --query 'from:bank after:2024/01/01' \
  --out ~/Exports --format eml_zip
```

```text
Exported 482 messages to /Users/alex/Exports/takeout-001_ All mail Including Spam and Trash export.zip (31.4 MB).
```

The command takes one or more paths, then these options:

| Option | Values | Effect |
|---|---|---|
| `--out FOLDER` | An existing folder | It receives the export files. It is required. |
| `--query QUERY` | A query | It selects the messages to export. The default selects every message. |
| `--format FORMAT` | `mbox` or `eml_zip` | It writes one `.mbox` file or one zip of `.eml` files per mailbox. The default is `mbox`. |
| `--file-name NAME` | A plain file name | It names the file when the paths hold one mailbox. |
| `--overwrite` | (none) | It replaces a file of the same name. Without it, an existing file stops the command with exit code 4 before any file is written. |
| `--entry NAME` | An entry listed by `--list-archive` | It opens one entry of the archive. It needs exactly one `.zip` path. |
| `--work-dir FOLDER` | An existing folder | It holds the private copy instead of the system temporary folder. |
| `--progress FORMAT` | `text`, `json` or `none` | It chooses how the progress is written to standard error. |
| `--json` | (none) | It prints the result as JSON. |

The paths follow the rules of [`--index`](/docs/command-line/index-mailboxes). Every zip of the
command is opened together, so the parts of a split Takeout export are joined. Two or more `.eml`
or `.emlx` files form one mailbox, and a folder or an mbox file forms one mailbox. The query uses
the language of the app search box, and keyword matching applies.

## What happens to the archive during an extraction?

`--extract` works in a private copy that the library never sees:

1. It creates a folder named `mbox-viewer-extract-` followed by random letters, in the system
   temporary folder or in the folder named by `--work-dir`. On macOS and Linux, only your account can open it.
2. It indexes the paths in that folder, as `--index` would, and shows the progress on standard
   error.
3. It exports the matching messages of each mailbox into the `--out` folder.
4. It deletes the work folder, then prints the result.

The data folder of the app is never written, so the app can stay open and the archive does not
appear in its sidebar. The work folder is deleted after an error or Ctrl-C too. Its files are
deleted while the command still holds the folder, so a crash during that step leaves a folder that
the next `--extract` deletes. A crash at the very last moment can leave an empty
`mbox-viewer-extract-` folder that stays, and you can delete it by hand. A `--work-dir` inside the
data folder or the logs folder of the app is refused with exit code 2.

When every path names a mailbox that is already in the library and `ready`, the command skips the
private copy. It exports from the existing index and indexes nothing. A path names a library
mailbox when that mailbox was opened from it, and a zip counts only when every mailbox entry is in
the library and every part of a split export is given. The id or the name of a mailbox works too.
`mbox-viewer --extract "All mail" --query 'from:bank' --out ~/Exports` is an example.

## What does --extract print?

Each export file gets one line of text, which the example above shows. The file is named after its mailbox,
followed by ` export.mbox` or ` export.zip`. When a zip archive holds several mailboxes, each one is named
after the archive and the entry. Characters that a file name cannot hold are replaced by `_`. With `--json`, the
command prints:

```json
{
  "indexed": true,
  "sources": [
    { "id": "513b8cacaa6e27a0", "name": "takeout-001: All mail Including Spam and Trash", "kind": "archive_zip", "status": "ready", "message_count": 182044 }
  ],
  "exports": [
    { "path": "/Users/alex/Exports/takeout-001_ All mail Including Spam and Trash export.mbox", "file_name": "takeout-001_ All mail Including Spam and Trash export.mbox", "format": "mbox", "messages": 482, "size": 32917504 }
  ]
}
```

`indexed` is `false` when the command exported from the library. `sources` holds one mailbox
object per mailbox. It is the same object as in `--list-mailboxes`, and the example shortens it. `exports` holds one
`--export` result per file written. A mailbox in which nothing matches is left out. When the paths hold
several mailboxes, a note on standard error names it.

## Which limits and errors apply?

The command checks every export before it writes the first file. A refusal of this table with
exit code 1, 2 or 4 therefore leaves no export file behind, even when the paths hold several
mailboxes.

| Situation | What happens | Exit code |
|---|---|---|
| More than 10,000 messages match in one mailbox | The command prints `export_too_many: Too many messages to export (max 10 000) in "<name>"` and asks you to narrow the query. Nothing is written. | 1 |
| The matching messages of one mailbox exceed 2 GiB | The command prints `export_too_large: The messages to export exceed 2 GiB in "<name>"` and asks you to narrow the query. Nothing is written. | 1 |
| No message matches in any mailbox | `no message matches the query, so nothing was exported` | 1 |
| An export file would replace the mail file of a mailbox in the library | The command refuses it even with `--overwrite`. Nothing is written. | 1 |
| `--file-name` with several mailboxes | The command names the mailboxes and asks you to leave the option out. | 2 |
| An export file already exists and `--overwrite` is missing | `<file> already exists, so nothing was exported`, followed by the options that avoid it | 4 |
| Two mailboxes would get the same file name | The command names both mailboxes and asks you to extract them in separate runs. Names that differ only in case count as the same. | 4 |
| A path cannot be opened or indexed | The other paths are still exported, the JSON result is printed and standard error has one line per failure. | 6 |
| An export fails while it is written, after another file was written | The other mailboxes are still exported and the JSON result lists the files written. Standard error has one line per failed mailbox, and a last line that starts with `already written:` lists the files. | 6 |
| The disk of the work folder is full | Standard error ends with `use --work-dir to extract on another disk`. | 6 |
| Ctrl-C | The work folder is deleted, and standard error lists the files already written. | 130 |

`--out` must be an existing folder outside the data folder and the logs folder of the app. Even
with `--overwrite`, the command refuses to write over the mail file of a mailbox in the library.
The private copy needs free space for the extracted mail and its index. Point `--work-dir` at a
larger disk when the system disk is short.

## How do I export from a mailbox of the library?

`--export` writes messages of a mailbox that is already indexed. It takes exactly one selection:

| Selection | What it exports |
|---|---|
| `--query QUERY` | It exports every message that matches the query. An empty query selects every message. |
| `--ids LIST` | It exports the messages whose ids are listed. Commas separate the ids. |
| `--ids -` | It reads the ids from standard input. The ids are separated by commas, spaces or new lines. |
| `--folder FOLDER` | It exports every message of a static or dynamic folder, given by name or id. |

```sh
mbox-viewer --export "All mail" --query 'label:Projects/Atlas' --format mbox --out ~/Exports
mbox-viewer --export "All mail" --ids 1834217,1790544 --format eml_zip --out ~/Exports
mbox-viewer --export "All mail" --folder Invoices --out ~/Exports
mbox-viewer --search "All mail" 'from:olivia' --json | jq -r '.items[].id' \
  | mbox-viewer --export "All mail" --ids - --out ~/Exports --file-name olivia
```

The command prints `Exported <count> messages to <path> (<size>).`, or the result of the
`export_messages` MCP tool with `--json`. `--format`, `--file-name` and `--overwrite` work as for
`--extract`, and the default file name is `<mailbox name> export`.

- The `mbox` format writes one `.mbox` file that holds the original bytes of each message, with a
  `From ` line before each one (the mboxrd variant). The `eml_zip` format writes one zip file with
  one `.eml` file per message.
- One export holds 10,000 messages and 2 GiB of messages at most. A larger selection stops
  `--export` with `export_too_many` or `export_too_large` and exit code 1, and no file is written.
- A dynamic folder exports the messages of its last refresh. Run `--refresh-folders` first when
  its query should run again.
- The command exits with code 1 when none of the given ids exists. Unknown ids among known ones
  are listed on standard error.
- The file appears under its final name only once it is complete, and the source mailbox, its tags
  and its folders never change.

[Export messages](/docs/sort-and-classify/export-messages) describes the same export from the
window, and the [operators page](/docs/search/operators) lists the query syntax.
