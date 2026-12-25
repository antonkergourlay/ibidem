---
title: Index and update mailboxes from a terminal
description: Add mail files, folders and Google Takeout archives to Mbox Viewer from a terminal, keep them up to date and schedule a nightly update.
section: command-line
order: 3
updated: 2026-12-06
published: 2026-12-06
related:
  - command-line/overview
  - command-line/extract-from-an-archive
  - command-line/settings-and-ai-model
  - command-line/reference
  - getting-started/open-your-first-mbox
  - getting-started/export-from-gmail
  - troubleshooting/indexing
faq:
  - q: Can I index a mailbox while the app is open?
    a: >-
      No. `--index`, `--update`, `--reindex`, `--remove` and `--embed` change the mailbox list and
      the indexes, so they exit with code 5 while the app runs. Quit the app, or add `--wait 2h` to
      start as soon as it quits.
  - q: Does --index copy or change my mail files?
    a: >-
      No. It reads your files and writes the index into the data folder of the app. A zip archive or a
      `.gz` file is extracted into that data folder, and the original file stays as it is.
  - q: How do I index a Google Takeout export split into several zip files?
    a: >-
      Give every part in the same command. `mbox-viewer --index takeout-001.zip takeout-002.zip`
      is an example. The parts of one mailbox are joined, and each mailbox of the archive appears
      once.
  - q: What is the difference between --update and --reindex?
    a: >-
      `--update` indexes again only the mailboxes whose file changed, and reports the others as
      `unchanged`. `--reindex` rebuilds the index of the mailboxes you name, even when nothing
      changed.
  - q: Does --remove delete my mail?
    a: >-
      No. It takes the mailbox off the list and deletes its index, and the mail file stays where it
      is. The tags and folders are set aside and come back when you open the same file again.
  - q: What happens if I press Ctrl-C during indexing?
    a: >-
      The command cancels the indexing and exits with code 130. A mailbox that had an index keeps
      it, and a new mailbox is marked cancelled until `--reindex` indexes it again.
  - q: Why does the command exit with code 6?
    a: >-
      A job ran and failed for at least one path or mailbox. A path that does not exist and a
      mailbox that could not be prepared for AI search count too. The result is still printed, and
      standard error has one line per failure with its code and its message.
  - q: Do I need --embed after --index?
    a: >-
      No. When the AI search model is installed, `--index`, `--update` and `--reindex` prepare the
      mailboxes for AI search on their own, unless you add `--no-embed`. `--embed` prepares the
      mailboxes that were skipped.
  - q: How do I run an update every night?
    a: >-
      Use cron, launchd or the Windows Task Scheduler to start
      `mbox-viewer --update --progress none --wait 6h --json`. The examples on this page keep the result in a file.
---

The mailbox commands do what the **Open** buttons and the mailbox menu of the app do. They add mail
files, folders and zip archives to the library, index them, check them for changes, rebuild an
index, remove a mailbox from the list and prepare mailboxes for AI search. Because they change the
mailbox list and the indexes, they need the app to be closed. While the app runs, they exit with
code 5 and change nothing, unless `--wait` lets them wait for it.
[Use Mbox Viewer from a terminal](/docs/command-line/overview) explains `--wait`, the progress
output and the exit codes.

| Command | Arguments | What it does |
|---|---|---|
| `--list-archive` | `<zip>` | It lists the mailboxes inside a zip archive. It works at any time. |
| `--index` | `<path>...` | It adds files, folders and zip archives to the library and indexes them. |
| `--update` | `[<mailbox>...]` | It indexes again the mailboxes whose source changed. With no mailbox, it checks every mailbox. |
| `--reindex` | `<mailbox>...` | It rebuilds the index of the mailboxes, even when nothing changed. |
| `--remove` | `<mailbox>... --yes` | It takes mailboxes off the list and deletes their index. The mail files are kept. |
| `--embed` | `[<mailbox>...]` | It prepares mailboxes for AI search. Without a mailbox, every ready mailbox that needs it is prepared. |

## How do I add a mailbox?

```sh
mbox-viewer --index ~/Mail/Archive.mbox
```

```text
ACTION   NAME     STATUS  MESSAGES  ERRORS  PATH
indexed  Archive  ready     48,213       0  /Users/alex/Mail/Archive.mbox
Indexed 1 mailbox (48,213 messages).
```

`--index` accepts several paths at once, and it groups them the way the app does:

- A file whose name ends in `.mbox`, `.mbx`, `.mbox.gz` or `.mbx.gz` becomes one mailbox.
- A folder becomes one mailbox. This covers a Maildir and a folder of `.eml` or `.emlx` files.
- Two or more `.eml` or `.emlx` files given in the same command become one mailbox.
- Every `.zip` path of the command is opened together. Each mailbox inside becomes its own
  mailbox, and the parts of a split Google Takeout export are joined.
- `--entry` opens a single entry of a zip archive. It needs exactly one `.zip` path.

A path that is already in the library and has not changed is reported `unchanged`, and the
command exits with code 0. A file that changed is indexed again. A path that cannot be opened does
not stop the others. It gets a `failed` line, and the command exits with code 6 once every other
path is done. A path that does not exist gets a `missing` line with the error code `missing`. When
none of the paths exists, the command exits with code 6 without touching the data folder.

## How do I index a Google Takeout archive?

Google Takeout exports Gmail as one or more zip files. List what an archive holds first:

```sh
mbox-viewer --list-archive ~/Downloads/takeout-20241201T101500Z-001.zip
```

```text
ENTRY                                                KIND  SIZE
Takeout/Mail/All mail Including Spam and Trash.mbox  mbox  2.1 GB
Takeout/Mail/Important.mbox                          mbox  80.3 MB
```

`--list-archive` reads the zip only. It needs no data folder and works while the app is open.
With `--json`, it prints `{ "entries": [ { "name", "kind", "size" } ] }`. Then index every part
in one command:

```sh
mbox-viewer --index ~/Downloads/takeout-20241201T101500Z-001.zip ~/Downloads/takeout-20241201T101500Z-002.zip
mbox-viewer --index ~/Downloads/takeout-20241201T101500Z-001.zip --entry "Takeout/Mail/Important.mbox"
```

The first command adds every mailbox of the archive. The second adds one entry only. Once a zip is
indexed, its path also names its mailbox in the other commands, as long as the archive holds a
single mailbox. [Export from Gmail](/docs/getting-started/export-from-gmail) explains how to get
the archive.

## How do I read the result?

Every mailbox command prints one table line per target, then a sentence that sums up the result.
With `--json`, it prints one item per target:

```json
{
  "results": [
    {
      "input": "/Users/alex/Mail/Archive.mbox",
      "action": "indexed",
      "messages": 48213,
      "errors": 0,
      "mailbox": { "id": "3f9a1c0d5b7e2a64", "name": "Archive", "status": "ready", "message_count": 48213 }
    }
  ]
}
```

`mailbox` is the same object as in `--list-mailboxes`, shortened here, or `null` when no mailbox
was created. A failed target carries `error` with a `code`, a `message` and its `params`, and a
mailbox that ended in an error state carries its `status_reason`. When `--index`, `--update` or
`--reindex` prepares a mailbox for AI search, its item also carries `ai_search`. An example
is `{ "state": "ready" }`. The state is `queued`, `running`, `ready`, `partial`, `cancelled` or
`failed`, and a failed state adds `error` with a `code` and a `message`.

| Action | Meaning |
|---|---|
| `indexed` | The mailbox is new and its index was built. |
| `reindexed` | The index was built again. |
| `unchanged` | Nothing needed to change. |
| `prepared` | The mailbox was prepared for AI search (`--embed`). |
| `removed` | The mailbox was taken off the list (`--remove`). |
| `failed` | The path could not be opened, or the job ended in an error. |
| `missing` | The path does not exist, or the source file or folder is no longer at its path. |
| `cancelled` | A signal cancelled the job. |

`failed`, `missing` and `cancelled` make the command exit with code 6, and standard error gets
one line per target in the form `<input>: <code>: <message>`. A failed AI search preparation also
gives exit code 6. The line keeps its action, such as `indexed`, because the index itself is
fine. Standard error then says `preparing "<name>" for AI search failed: <code>: <message>`, and
`--embed` prepares the mailbox again later.

## How do I keep mailboxes up to date?

```sh
mbox-viewer --update
mbox-viewer --update "All mail" invoices
mbox-viewer --reindex "All mail"
```

`--update` compares each mailbox with its source and indexes again the ones that changed. A folder
is walked to find added and removed files. Without arguments it checks every mailbox of the
library, and each line reads `unchanged`, `reindexed`, `missing` or `failed`. A mailbox that was
`stale`, `error` or cancelled is indexed again when its source is back.

`--reindex` rebuilds the index of the mailboxes you name, even when the source did not change. The
mailbox keeps its id, its tags and its folders. On Windows, a rebuilt index cannot replace the
previous one while another program, such as an AI assistant connected through MCP, has its files
open. The line then reads `unchanged`, and standard error says `the rebuilt index of "<name>" could
not replace the previous one because another program uses its files; run --reindex again later`.

## How do I remove a mailbox?

```sh
mbox-viewer --remove "Old archive" --yes
```

`--remove` takes the mailbox off the list and deletes its index. Your mail file stays where it is.
The tags and folders of the mailbox are set aside and come back when you open the same file again.
Without `--yes`, the command changes nothing, exits with code 2 and says what it would do:

```text
mbox-viewer: --remove would remove the mailbox "Old archive" (9,120 messages) from the mailbox list, with the index. Its tags and folders are set aside and come back when the same file is opened again. Run the command again with --yes to confirm.
```

When the mailbox is shared with AI assistants, the text adds this sentence before the last one:
`It is no longer shared with AI assistants: run --share again after opening it.` This refusal
comes before the command takes the data folder, so it answers even while the app is open.

## How do I prepare mailboxes for AI search?

When the [AI search model](/docs/search/ai-search) is installed, `--index`, `--update` and
`--reindex` prepare each new or rebuilt mailbox for AI search before they exit. `--no-embed`
skips that step, which makes a large indexing finish sooner. `--embed` prepares the mailboxes
later:

```sh
mbox-viewer --index ~/Mail/Archive.mbox --no-embed
mbox-viewer --embed "Archive"
mbox-viewer --embed
```

Without arguments, `--embed` prepares every ready mailbox that still needs it. A mailbox whose AI
search data is complete is reported `unchanged`, and a mailbox that was prepared is reported
`prepared`. Without the model, the command stops with `model_not_installed` and exit code 1.
[Change settings and the AI model from a terminal](/docs/command-line/settings-and-ai-model)
explains how to install it.

## What happens when I press Ctrl-C?

The first Ctrl-C cancels the running jobs, and the paths or mailboxes that the command had not
started yet are cancelled too. The command waits for the jobs to stop, releases the data folder
and exits with code 130. Standard output stays empty, and standard error says what was cancelled:

```text
mbox-viewer: cancelling, press Ctrl-C again to stop at once
mbox-viewer: interrupted: indexing of "Takeout" was cancelled. Its previous index is kept.
```

A mailbox that had an index keeps it. A mailbox indexed for the first time is marked cancelled,
and the message says `It is marked cancelled: run --reindex to index it again.` A second Ctrl-C
ends the command at once. The next mailbox command, or the next app start, removes the unfinished
files. SIGTERM and SIGHUP do the same cleanup and exit with codes 143 and 129.

## How do I schedule a nightly update?

A scheduled job should not print progress, should keep the JSON result and should wait for the app
if it is still open. This command line does all three:

```sh
mbox-viewer --update --progress none --wait 6h --json
```

`--wait 6h` lets the job start as soon as you quit the app. If the app is still open after six
hours, the job exits with code 5 and changes nothing. Read the exit code in the log of the
scheduler to tell an update that failed from a busy data folder. The job reads the mailbox list
only once the app has quit. A mailbox that you added or removed in the app while the job waited
is therefore checked or left out as it should be. A mailbox named on the command line and removed
meanwhile stops the job with `mailbox not found` and exit code 1.

### With cron on Linux

Run `crontab -e` and add this line, which runs the update at 02:00 every night:

```sh
0 2 * * * /usr/bin/mbox-viewer --update --progress none --wait 6h --json > "$HOME/mbox-update.json" 2>> "$HOME/mbox-update.log"
```

With the AppImage, write the path of the `.AppImage` file instead of `/usr/bin/mbox-viewer`.

### With launchd on macOS

Save this file as `~/Library/LaunchAgents/com.example.mbox-viewer-update.plist`:

```xml
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>com.example.mbox-viewer-update</string>
  <key>ProgramArguments</key>
  <array>
    <string>/bin/sh</string>
    <string>-c</string>
    <string>"/Applications/Mbox Viewer.app/Contents/MacOS/mbox-viewer" --update --progress none --wait 6h --json &gt; "$HOME/mbox-update.json" 2&gt;&gt; "$HOME/mbox-update.log"</string>
  </array>
  <key>StartCalendarInterval</key>
  <dict>
    <key>Hour</key>
    <integer>2</integer>
    <key>Minute</key>
    <integer>0</integer>
  </dict>
</dict>
</plist>
```

Then load it once:

```sh
launchctl bootstrap gui/$(id -u) ~/Library/LaunchAgents/com.example.mbox-viewer-update.plist
```

launchd runs the job at 02:00, or at the next wake if the Mac was asleep. `launchctl bootout
gui/$(id -u)/com.example.mbox-viewer-update` stops it.

### With the Task Scheduler on Windows

The executable is a windowed program, and a batch file waits for it. Save these two lines as
`%USERPROFILE%\mbox-update.bat`:

```bat
@echo off
"%LOCALAPPDATA%\Mbox Viewer\mbox-viewer.exe" --update --progress none --wait 6h --json > "%USERPROFILE%\mbox-update.json" 2>> "%USERPROFILE%\mbox-update.log"
```

Then create the task from `cmd.exe`:

```bat
schtasks /Create /TN "Mbox Viewer update" /SC DAILY /ST 02:00 /TR "\"%USERPROFILE%\mbox-update.bat\""
```

The task runs under your account while you are signed in, which is what the command needs to find
your data folder. The **Last Run Result** column of the Task Scheduler shows the exit code, such
as `0x5` when the app stayed open.
