---
title: Search and read mail from a terminal
description: List, search, count and read the messages of your mailboxes from a terminal. Save attachments and message sources, and print JSON for scripts.
section: command-line
order: 2
updated: 2026-12-06
published: 2026-12-06
related:
  - command-line/overview
  - command-line/reference
  - command-line/extract-from-an-archive
  - search/operators
  - search/statistics-and-filters
  - search/ai-search
  - mcp/tools
faq:
  - q: Do the reading commands change anything?
    a: >-
      No. They never write in the data folder of the app and they leave your mail files untouched.
      Only `--raw --out` and `--save-attachment` write a file, in the place you name.
  - q: Can I search while the app is open?
    a: >-
      Yes. Every command of this page works while the app is open or closed. A mailbox that the app
      is indexing at that moment answers `mailbox_not_ready` until the indexing ends.
  - q: Why does a command say that a mailbox is not ready?
    a: >-
      The mailbox has not been indexed yet, its file changed after indexing, or it is being indexed
      right now. Run `mbox-viewer --update` with the app closed, or open the mailbox in the app,
      then run the command again.
  - q: How do I get only the number of matching messages?
    a: >-
      Use `--count`. It prints the number alone on one line, so `n=$(mbox-viewer --count "All mail"
      'from:bank')` stores it in a shell variable.
  - q: Which query syntax do the commands accept?
    a: >-
      They accept the language of the app search box. Operators such as `from:`,
      `has:attachment`, `after:`, `label:`, `tag:` and `folder:` work, and so do `OR`, the minus
      sign and quotes.
  - q: How do I get the original source of a message?
    a: >-
      Run `--raw` with the mailbox and the message id. It writes the bytes of the message as they
      are stored in the mail file, and `--out` saves them into a file that any mail client opens.
  - q: How do I save an attachment?
    a: >-
      Run `--save-attachment` with the mailbox, the message id and the attachment index that
      `--message` prints, plus `--out` and a folder. `--out -` writes the attachment to standard
      output instead.
  - q: Can the command line search by meaning?
    a: >-
      Yes, once the AI search model is installed. Add `--mode hybrid` or `--mode semantic` to
      `--search` or `--search-all`. Without the model, the command stops with `model_not_installed`
      and exit code 1.
  - q: How do I use the results in a script?
    a: >-
      Add `--json`. The command then prints one JSON document on standard output, with the same
      shape as the matching MCP tool, and errors go to standard error with a non-zero exit code.
---

The reading commands list your mailboxes, search them, count matches and print messages, threads,
labels and attachments. They work while the app is open and never change the data of the app.
They read the indexes that Mbox Viewer built, so index each mailbox first, in the app or with
[`--index`](/docs/command-line/index-mailboxes). [Use Mbox Viewer from a
terminal](/docs/command-line/overview) explains how to start the executable and how to name a
mailbox.

## Which reading commands are there?

| Command | Arguments | What it prints |
|---|---|---|
| `--list-mailboxes` | (none) | Every mailbox of the app with its id, kind, status, message count, date range and path |
| `--search` | `<mailbox>`, then an optional query | One page of matching messages with their ids |
| `--search-all` | An optional query | One page of matching messages from every ready mailbox, with the mailbox of each |
| `--count` | `<mailbox>`, then an optional query | The number of matching messages |
| `--message` | `<mailbox> <id>` | The headers, the attachment list and the text of one message |
| `--thread` | `<mailbox> <id>` | The messages of the conversation that contains that message |
| `--raw` | `<mailbox> <id>` | The original source of the message, or the file it was saved to |
| `--attachment-text` | `<mailbox> <id> <index>` | The text extracted from one attachment |
| `--save-attachment` | `<mailbox> <id> <index>` | The path of the saved attachment, or its bytes with `--out -` |
| `--similar` | `<mailbox> <id>` | The messages closest to that message |
| `--stats` | `<mailbox>`, then an optional query | Message counts grouped by the dimension that `--group-by` names |
| `--labels` | `<mailbox>` | The Gmail labels of the mailbox with their message counts |
| `--suggest-senders` | `<mailbox> <prefix>` | The senders whose name or address starts with the prefix |
| `--tags-and-folders` | `<mailbox>` | The tags and folders of the mailbox with their counts |

## How do I list my mailboxes?

```sh
mbox-viewer --list-mailboxes
```

```text
ID                NAME               KIND    STATUS  MESSAGES  FIRST       LAST        PATH
3f9a1c0d5b7e2a64  All mail           mbox    ready     48,213  2009-04-02  2024-11-28  /home/alex/Mail/All mail.mbox
a07c6e19d2f4b851  Thunderbird Inbox  mbox    stale      9,120                          /home/alex/Mail/Inbox.mbox
5d2e8b3f0a9c6714  invoices           folder  ready        312  2021-01-04  2024-10-30  /home/alex/Mail/invoices
```

The status tells you whether a mailbox can be read:

| Status | Meaning |
|---|---|
| `ready` | The index matches the file, so every command works on the mailbox. |
| `indexing` | The app or a command is indexing the mailbox right now. |
| `stale` | The file changed since indexing, or the index format is outdated. Run `--update` or `--reindex`. |
| `missing` | The file or folder is no longer at its path. |
| `error` | The index cannot be read, or the last indexing failed. Run `--reindex`. |

With `--json`, the command prints the result of the `list_mailboxes` MCP tool. Empty fields are
left out, so `date_min`, `date_max` and `labels` appear only when the mailbox has them. The same
mailbox object appears in the results of `--index`, `--update` and `--extract`, so one `jq`
filter reads all of them.

## How do I search a mailbox?

Give the mailbox first, then the query:

```sh
mbox-viewer --search "All mail" 'from:olivia has:attachment after:2024/01/01' --limit 3
```

```text
     ID  DATE              FROM                                SUBJECT
1834217  2024-03-14 09:12  Olivia Martin <olivia@example.com>  Mockups for the Atlas launch
1790544  2024-02-27 16:48  Olivia Martin <olivia@example.com>  Re: Brand guide, second draft
1722091  2024-01-09 11:03  Olivia Martin <olivia@example.com>  Signed contract
Messages 1 to 3 of 14. Use --offset 3 for the next page.
```

The ID column holds the message id that the other commands accept. Several query words without
quotes are joined with spaces, and no query at all lists every message. A query can hold up to
2000 characters.

| Option | Values | Effect |
|---|---|---|
| `--limit N` | 1 to 1000 | It sets the number of results on the page. The default is 50. |
| `--offset N` | 0 to 10000 | It skips that many results to show the next page. The default is 0. |
| `--sort ORDER` | `date_desc`, `date_asc` or `relevance` | It orders the results. The default is `date_desc`. It puts the newest message first. |
| `--mode MODE` | `keyword`, `semantic` or `hybrid` | It chooses how the query is matched. The default is `keyword`. |

With `--json`, the command prints the result of the `search_messages` MCP tool. `next_offset`
is `null` on the last page. When the query has a problem that the app would show as a warning,
such as an unknown operator, the warning goes to standard error as `mbox-viewer: warning: <code>:
<message>`. The JSON document then carries the same warnings in its `warnings` list.

`--search-all 'subject:"annual report"'` runs the query on every mailbox that is `ready`. It merges
the results and puts the newest first. Each line shows the mailbox the message comes from, and
each JSON item carries its `mailbox` id.

## How do I count the messages that match a query?

```sh
mbox-viewer --count "All mail" 'from:bank after:2024/01/01'
```

```text
482
```

`--count` prints the number alone, so a shell script can store it with
`n=$(mbox-viewer --count "All mail" 'from:bank')`. It accepts the same queries as `--search`,
`tag:` and `folder:` included. With `--json`, it prints `{ "total": 482 }`, plus a `warnings`
list when the query has a problem. A warning also goes to standard error.

`--stats` counts by group instead. It groups the matching messages by sender, domain, month, label
or weekday, and `--group-by` is required:

```sh
mbox-viewer --stats "All mail" 'after:2024/01/01' --group-by sender --limit 10
```

Months are written `YYYY-MM` and weekdays go from `1` for Monday to `7` for Sunday. Both are
counted in the time zone of the computer. [Statistics and
filters](/docs/search/statistics-and-filters) explains the counts.

## How do I read a message or a thread?

```sh
mbox-viewer --message "All mail" 1834217
```

```text
Id: 1834217
Date: 2024-03-14T09:12:40+01:00
From: Olivia Martin <olivia@example.com>
To: Alex Moreau <alex@example.com>
Subject: Mockups for the Atlas launch
Message-ID: a1b2c3@example.com
Labels: Projects/Atlas
Tags: Client Atlas
Attachments:
  0. atlas-mockups.pdf (application/pdf, 2.4 MB)

Here are the three mockups we discussed on Tuesday.
```

The text comes from the plain text part of the message, or from its HTML part converted to text.
`--max-chars` cuts a long text at 1000 to 20000 characters, and a line at the end says so. The
numbers in the attachment list are the indexes that `--attachment-text` and `--save-attachment`
accept.

`--thread "All mail" 1834217` prints the conversation of that message, one block per message in
date order. It shows at most 50 messages around the one you named, and each text is cut at 2000
characters. Run `--thread` again with the first or last id shown to see the earlier or later
messages.

## How do I get the original source of a message?

```sh
mbox-viewer --raw "All mail" 1834217 > message.eml
mbox-viewer --raw "All mail" 1834217 --out ~/Desktop/message.eml
```

`--raw` writes the bytes of the message exactly as the mail file stores them, headers and
encoded attachments included. With `--out`, it writes them into that file and prints a line such
as `Saved /Users/alex/Desktop/message.eml (479 B).`

- When standard output is a terminal, control characters other than tab and line breaks are shown
  as `?`, so that a crafted message cannot take over the terminal. Standard error says how many
  were replaced. A pipe or a redirection receives the exact bytes.
- `--out` refuses a file that exists (exit code 4) unless `--overwrite` is given.
- `--out` refuses a file inside the data folder or the logs folder of the app, and the mail file
  of any mailbox.
- With `--json`, the command prints `{ "id", "size", "raw" }`, where `raw` is the source as text
  with invalid bytes replaced. With `--out` and `--json`, it prints `{ "id", "size", "path" }`.

## How do I read or save an attachment?

```sh
mbox-viewer --attachment-text "All mail" 1834217 0
mbox-viewer --save-attachment "All mail" 1834217 0 --out ~/Downloads
mbox-viewer --save-attachment "All mail" 1834217 0 --out - > mockups.pdf
```

`--attachment-text` extracts the text of a PDF, Office, OpenDocument or text attachment with the
reader that the app uses to index it. `--max-chars` accepts 1000 to 200000 characters, and the
default is 20000. [Search inside attachments](/docs/search/attachments-content) lists the
formats.

`--save-attachment` decodes the attachment and writes it into the folder named by `--out`. The
file takes the name of the attachment, and `--file-name` chooses another one. The command prints
`Saved <path> (<size>).`, or `{ "path", "file_name", "size" }` with `--json`. On macOS, the file
is marked as downloaded, as a file saved from the app is. These rules apply:

- `--out` must be an existing folder outside the data folder and the logs folder of the app.
- An existing file stops the command with exit code 4, unless `--overwrite` is given.
- `--out -` writes the bytes to standard output. It cannot be combined with `--json`,
  `--file-name` or `--overwrite`.
- An attachment index that the message does not have stops the command with exit code 1.

## How do I find senders by prefix?

```sh
mbox-viewer --suggest-senders "All mail" bo
```

```text
ADDRESS                 NAME        COUNT
bob.dupont@example.com  Bob Dupont      2
```

The command returns the senders whose name or address starts with the prefix, like the
suggestions of the app search box, with the number of messages of each. With `--json`, it prints
`{ "suggestions": [ { "value", "count" } ] }`, where `value` is the address to put after `from:`.

## How do I list labels, tags and folders?

```sh
mbox-viewer --labels "All mail"
mbox-viewer --tags-and-folders "All mail"
```

```text
KIND     NAME          COUNT  DETAIL
tag      Client Atlas     12  color blue
folder   Invoices         48  query subject:invoice
dynamic  Unpaid            9  query folder:Invoices -tag:paid
```

`--labels` prints one line per Gmail label with its message count. `--tags-and-folders` lists the
tags first and the folders after them. The `KIND` column says `folder` for a static folder and
`dynamic` for a dynamic folder, and `DETAIL` gives the saved query. The count of a dynamic folder
is the one of its last refresh, by the app or by `--refresh-folders`. [Tag and file messages from
a script](/docs/command-line/tags-and-folders) shows how to change them.

## How do I use AI search from the command line?

```sh
mbox-viewer --search "All mail" 'from:olivia contract renewal' --mode hybrid
mbox-viewer --search-all 'facture impayée' --mode semantic --sort relevance
mbox-viewer --similar "All mail" 1834217
```

`--mode` works with `--search` and `--search-all`, and it needs the [AI search
model](/docs/search/ai-search). The search itself never downloads the model. Install it with
`--install-model`, as [Change settings and the AI model from a
terminal](/docs/command-line/settings-and-ai-model) explains.

| Mode | What the command prints |
|---|---|
| `keyword` | The command prints the messages that contain the words of the query. This is the default. |
| `semantic` | The command prints the messages whose topic is closest to the plain words of the query. `--sort relevance` orders them by closeness. |
| `hybrid` | The command merges the keyword results and the semantic results, like the **AI search** button of the app. |

Operators such as `from:` and `after:` filter the results in every mode. With `--json`, an item
found only by meaning carries `semantic_match: true`. While a mailbox is still being prepared,
the command writes the warning `semantic_index_incomplete` to standard error.

`--similar` prints the messages closest to one message and puts the closest first. It leaves out
the message itself and the other messages of its conversation. When the model is installed and
the mailbox is prepared, it also compares the topics. [Similar
messages](/docs/reading/similar-messages) explains how the app compares messages.

## Which errors can a reading command return?

| Text after `mbox-viewer:` | Exit code |
|---|---|
| `mailbox not found: <argument>` | 1 |
| `mailbox_not_ready: mailbox "<name>" is not ready (<status>)` | 1 |
| `message not found: <id>` | 1 |
| `model_not_installed: The AI search model is not installed: install it in Settings` | 1 |
| `the tags and folders of mailbox "<name>" cannot be read.` | 1 |
| `"<argument>" matches several mailboxes:` followed by the candidates | 2 |
| `<path> already exists: pass --overwrite to replace it, or choose another name` | 4 |

Every error leaves standard output empty, so a script can parse standard output only when the exit
code is 0. The [reference](/docs/command-line/reference) lists the JSON of every command.
