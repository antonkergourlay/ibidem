---
title: Use Mbox Viewer from a terminal
description: Run Mbox Viewer from a terminal or a script. This page shows where the executable is, what works while the app is open and what each exit code means.
section: command-line
order: 1
updated: 2026-12-07
published: 2026-12-06
related:
  - command-line/search-and-read
  - command-line/index-mailboxes
  - command-line/extract-from-an-archive
  - command-line/tags-and-folders
  - command-line/settings-and-ai-model
  - command-line/reference
  - command-line/docker
  - command-line/automation
  - getting-started/where-your-data-lives
  - troubleshooting/app-does-not-open
faq:
  - q: Is the command line a separate program?
    a: >-
      No. It is the app executable started with a command flag such as `--search`. It opens no
      window, needs no token and reads the same data folder as the app.
  - q: Can I run a command while the app is open?
    a: >-
      Yes, most commands do. Reading, searching, exporting, extracting and every tag and folder
      command work while the app runs. The commands that change the mailbox list, the indexes, the
      settings or the AI search model stop with exit code 5 and change nothing until the app is
      closed.
  - q: What does --wait do?
    a: >-
      It makes a command that needs the app to be closed wait for the data folder instead of
      stopping with exit code 5. Give a duration from `1s` to `7d`, as `--wait 6h` does. The
      command starts as soon as the app quits, and it stops with exit code 5 when the time runs out.
  - q: How do I know whether a command worked?
    a: >-
      Read its exit code. 0 means success, 1 to 4 mean that nothing was done, 5 means that the data
      folder was busy and 6 means that a job ran and failed for at least one mailbox. Errors are
      written to standard error after `mbox-viewer:`.
  - q: Why does standard output stay empty when a command fails?
    a: >-
      Scripts can then trust standard output whenever the exit code is 0. The only exception is
      exit code 6, where the JSON result is still printed so that a script sees which mailboxes
      succeeded and which failed.
  - q: What happens when I press Ctrl-C?
    a: >-
      A long command cancels its jobs cleanly, and the work it had not started yet is cancelled
      too. It then exits with code 130, and a mailbox that had an index keeps it. A second Ctrl-C
      stops the command at once, and the next command or app start cleans what it left.
  - q: Where does the progress go?
    a: >-
      It goes to standard error, so standard output keeps only the result. `--progress json` writes
      one JSON object per line for a program, and `--progress none` writes nothing.
  - q: Why does my cmd.exe prompt come back before the output?
    a: >-
      The Windows executable is a windowed program, and an interactive `cmd.exe` does not wait for
      it. Run it through `start "" /wait`, or use `Start-Process -Wait` in PowerShell, as shown on
      this page.
  - q: Which version added the complete command line?
    a: >-
      Version 0.10.0 or later can index, extract, tag, change the settings and install the AI
      search model. Version 0.5.1 or later can search and read. Run `mbox-viewer --version` to see
      the version you have.
---

Mbox Viewer {{version}} has a command line that does almost everything the window does. It
indexes mail files and archives, searches and reads messages, tags and files them, exports and
extracts messages, changes the settings and installs the AI search model. Every command prints
readable text by default and one JSON document with `--json`, so you can use it in shell scripts,
scheduled jobs and other programs. This page explains what every command has in common. The other
pages of this section cover one task each, and the [reference](/docs/command-line/reference) lists
every command with its options, its JSON and its exit codes.

## Where is the executable?

The command line is the app executable started with a command flag. It opens no window.

| System | Executable |
|---|---|
| macOS | `/Applications/Mbox Viewer.app/Contents/MacOS/mbox-viewer` |
| Windows | `%LOCALAPPDATA%\Mbox Viewer\mbox-viewer.exe` in a default installation |
| Linux, `.deb` package | `/usr/bin/mbox-viewer` |
| Linux, AppImage | The `.AppImage` file itself, for example `~/Applications/mbox-viewer.AppImage` |
| Docker image, headless build | `docker run --rm -v mbox-viewer-state:/state ghcr.io/baptgb/mbox-viewer:{{version}}`, as [Run Mbox Viewer in Docker](/docs/command-line/docker) explains |

The examples of this section write `mbox-viewer`. On macOS, an alias saves typing:

```sh
alias mbox-viewer='/Applications/Mbox\ Viewer.app/Contents/MacOS/mbox-viewer'
```

`mbox-viewer --paths` prints the path of the executable that runs, next to the data folder, the
logs and the model folder.

## Is there a build without a window?

Yes. The same executable can be built without the desktop app, with `cargo build --release
--no-default-features` in the `src-tauri` folder of the source code. That build keeps every
command and the MCP server, and it needs no graphics library, so it runs on servers. The official
[Docker image](/docs/command-line/docker) ships it.

- `mbox-viewer --version` prints `mbox-viewer {{version}} (headless)` in that build.
- When it starts without a command, or with only a file path, it stops with exit code 2 and points
  to `--help`.
- Every other command behaves as in the desktop app.

## How is a command line built?

The first argument is the command. The mailbox comes next, then the objects the command works on
(a tag, a folder, a message id or an attachment index). Options follow in any order.

```sh
mbox-viewer --add-tag "All mail" urgent --query 'from:boss has:attachment' --dry-run
```

- An option with a value accepts both `--limit 20` and `--limit=20`.
- A number outside its range is refused instead of being rounded to the nearest limit.
- An option given twice, an option of another command, a missing argument and an extra argument
  stop the command with exit code 2.
- `--` ends the options, so that a query word can start with `--`.
- A first argument that does not start with `--` opens the app as usual, so
  `mbox-viewer Inbox.mbox` still opens a file in the window. The headless build stops with exit
  code 2 instead.

`mbox-viewer --help` lists every command by group. `mbox-viewer --help add-tag` prints the usage,
the options, the JSON shape and the exit codes of one command, with or without the leading `--`.

### How do I name a mailbox?

Most commands take a `<mailbox>` argument. Mbox Viewer looks for it in this order, and case does
not matter for names:

1. It takes the mailbox whose 16-character id is exactly the argument.
2. It takes the only mailbox whose name equals the argument.
3. When the argument is the path of an existing file or folder, it takes the mailbox that was
   opened from that path. The path of one part of a split Google Takeout archive also works.
4. It takes the only mailbox whose name starts with the argument.

When the argument matches several mailboxes, the command lists the candidates and exits with code
2. A zip archive that holds several mailboxes is such a case, so pass the name of the mailbox
instead. `mbox-viewer --list-mailboxes` prints the id, the name and the path of every mailbox.

### How do I write a query?

A query uses the language of the app search box, with operators such as `from:`,
`has:attachment`, `after:`, `label:`, `tag:` and `folder:`. Quote it, because the shell treats
`(`, `)`, `$` and `!` as special characters. Single quotes keep them intact in bash and zsh. In
PowerShell and `cmd.exe`, use double quotes. An empty query selects every message. The
[operators page](/docs/search/operators) lists the whole syntax.

## Which commands work while the app is open?

Every command belongs to one of five classes. The class decides what the command may change and
whether it can run while the app is open.

| Class | Commands | What it changes | While the app is open |
|---|---|---|---|
| Info | `--paths`, `--help`, `--version` | Nothing, and it reads no mail | It works. |
| Read | `--search`, `--count`, `--message`, `--raw`, `--export`, `--settings`, `--model-status` and the other reading commands | Nothing in the data folder. `--raw --out`, `--save-attachment` and `--export` write one file in the place you name. | It works. A mailbox that the app is indexing answers `mailbox_not_ready`. |
| Tags and folders | The 13 commands of [Tag and file messages from a script](/docs/command-line/tags-and-folders) | Only the tags and folders of one mailbox | It works. The app shows the change the next time it reads the mailbox. |
| Needs the app to be closed | `--index`, `--update`, `--reindex`, `--remove`, `--embed`, `--set-settings`, `--share`, `--unshare`, `--regenerate-mcp-token`, `--install-model`, `--reinstall-model`, `--uninstall-model` | The mailbox list, the indexes, the settings or the AI search model | It exits with code 5 and changes nothing, unless `--wait` is given. |
| Private copy | `--extract` | Only its own temporary work folder and the export files | It works, and it leaves nothing in the library. |

A tag and folder command takes the same lock on the tags file as the app, so the app and the
command line can change tags at the same time without losing a change. A command that needs the
app to be closed takes the data folder for itself while it runs. While it holds the folder, the
app does not start and shows a message that names the command, its process number and its start
time.

### What does the busy message say?

When the app holds the data folder, a command that needs it closed prints this on standard error
and exits with code 5:

```text
mbox-viewer: the data folder /Users/alex/Library/Application Support/com.mboxviewer.viewer is in use by Mbox Viewer (process 4242). --reindex changes the mailbox list and the indexes, so it runs only while the app is closed. Quit Mbox Viewer and run the command again, or add --wait <duration> to start as soon as it quits.
```

For `--index`, a second line gives the command that opens the file in the running app instead.
When another command holds the folder, the message names that command, as in `the command
"mbox-viewer --index" (process 5151, started at 14:02)`, and asks you to wait for it to end.

### How do I wait for the app to close?

Add `--wait` with a duration to any command that needs the app to be closed. The duration is a
number followed by `s`, `m`, `h` or `d`. It goes from `1s` to `7d`.

```sh
mbox-viewer --update --wait 6h
```

The command prints `mbox-viewer: waiting for Mbox Viewer (process 4242) to release the data
folder…` and starts as soon as the folder is free. When the duration runs out, it prints `the data
folder is still in use after waiting 6h, so nothing was changed.` and exits with code 5. Ctrl-C
during the wait stops the command at once, and nothing was started.

The command reads the mailbox list once it holds the data folder. `--update` without a mailbox
therefore also checks a mailbox that you added in the app during the wait. When you quit the app,
it first stops its running jobs, such as an indexing or a model download. It waits for them for at
most 5 seconds and then releases the data folder.

## Which exit codes does it return?

| Code | Meaning | Example |
|---|---|---|
| 0 | The command succeeded. | A search with no match, a tag that already exists, or a reader such as `head` that stops early |
| 1 | Something was not found or not ready, or the app refused the change. Nothing was changed. | An unknown mailbox, message, tag or folder, a mailbox that is not `ready`, a missing AI search model, an unreadable tags file, or an export above 10,000 messages or 2 GiB |
| 2 | The command line is wrong. | An unknown option, a name that matches several mailboxes, a name that is not valid, or a missing `--yes` |
| 3 | The data folder of the app cannot be read. Nothing was changed. | An unreadable data folder or a corrupt `mailboxes.json` |
| 4 | The output cannot be written. | A full disk, or a file that exists without `--overwrite` |
| 5 | The app or another command uses the data folder. Nothing was changed. | `--reindex` while the app runs, or a `--wait` that ran out |
| 6 | A job ran and failed for at least one target. The result is still printed. | A file that cannot be indexed or does not exist, a full disk during an extraction, a mailbox that could not be prepared for AI search, or a model download that failed |
| 130, 143, 129 | Ctrl-C, SIGTERM or SIGHUP interrupted the command. The jobs were cancelled cleanly. | Ctrl-C during `--index` |

Every error writes its text to standard error after `mbox-viewer:`. Standard output stays empty,
except with exit code 6, where the JSON result still lists every target with its outcome. A script
can therefore test the exit code and parse standard output only when the code is 0 or 6:

```sh
mbox-viewer --update --json --progress none > update.json
case $? in
  0) echo "up to date" ;;
  5) echo "the app is open, try again later" ;;
  6) echo "some mailboxes failed, see update.json" ;;
  *) echo "the command failed" >&2 ;;
esac
```

## How is the progress shown?

The commands that run long jobs (`--index`, `--update`, `--reindex`, `--embed`,
`--install-model`, `--reinstall-model` and `--extract`) write their progress to standard error.
`--progress` chooses the format.

| Value | What standard error shows |
|---|---|
| `text` | In a terminal, one line is shown and updated in place. It reads like `Indexing "Takeout" (extracting): 1.2 GB of 4.7 GB, 25%`. When standard error goes to a file or a pipe, it writes one line per phase and per 10 percent step. This is the default. |
| `json` | The command writes one JSON object per line in the form `{"event": ..., "payload": ...}`. The events are `indexing-progress`, `mailbox-updated`, `model-status` and `embedding-progress`. |
| `none` | The command writes no progress. Errors and notes are still written. |

Sizes in the progress lines and in the tables use binary units with one decimal, so a 5 GB file
reads `4.7 GB`. Counts are grouped with commas, so 48213 messages read `48,213`. The JSON output
keeps plain numbers.
Standard output only receives the result, whatever `--progress` says. A scheduled job usually
passes `--progress none --json` and keeps the result in a file.

## What happens when I press Ctrl-C?

Read, tag and folder commands stop at once, because each of their writes is complete or absent.
A command that runs jobs reacts in two steps:

1. The first Ctrl-C cancels every job and prints `mbox-viewer: cancelling, press Ctrl-C again to
   stop at once`. The work that the command had not started yet, such as the next path of an
   `--index` or the AI search preparation that follows an indexing, starts cancelled and does
   nothing. The command waits for the jobs to stop, releases the data folder and exits with
   code 130 (143 for SIGTERM, 129 for SIGHUP). Standard error says what was cancelled. For
   example, `interrupted: indexing of "Takeout" was cancelled. Its previous index is kept.`
2. A second Ctrl-C ends the command at once, even while the first one is still cancelling. The
   next command that needs the data folder, or the next app start, removes the unfinished index.
   An unfinished model download resumes the next time.

A mailbox that had an index keeps it. A mailbox indexed for the first time is marked cancelled,
and `--reindex` indexes it again. On Windows, Ctrl-C and Ctrl-Break count as SIGINT, and closing
the console window counts as SIGHUP.

## How do I run it from cmd.exe or PowerShell?

On Windows, the executable is a windowed program. An interactive `cmd.exe` prompt does not wait
for it and does not set `%ERRORLEVEL%` to its exit code, so the prompt can come back before the
output. PowerShell waits only when you pipe or redirect the output. A batch file, Git Bash and
other POSIX shells wait on their own.

In `cmd.exe`, run the executable through `start "" /wait`. The empty `""` is the window title that
`start` expects before a quoted path, and `/wait` makes the prompt wait for the exit code:

```bat
start "" /wait "%LOCALAPPDATA%\Mbox Viewer\mbox-viewer.exe" --list-mailboxes --json > out.json
echo %ERRORLEVEL%
```

In PowerShell, `Start-Process` waits, writes the output to a file and returns the exit code:

```powershell
$exe = "$env:LOCALAPPDATA\Mbox Viewer\mbox-viewer.exe"
$p = Start-Process -FilePath $exe -ArgumentList '--list-mailboxes','--json' -NoNewWindow -Wait -PassThru -RedirectStandardOutput out.json
$p.ExitCode
```

An argument that holds a space needs its own double quotes inside the single quotes. For example,
write `'"All mail"'` for the mailbox `All mail`. You can also pipe the output into `Out-String`,
as `& $exe --list-mailboxes | Out-String` does. PowerShell then waits and sets `$LASTEXITCODE`.
Windows PowerShell 5.1 decodes a pipe or a `>` redirection with the console code page, which
garbles accented letters. Run `[Console]::OutputEncoding = [System.Text.Encoding]::UTF8` first to
avoid that. `-RedirectStandardOutput` writes the bytes unchanged.

## Does the command line use the MCP permissions?

No. The command line answers the person at the keyboard and runs under your own account. It needs
no MCP token, sees every mailbox of the sidebar and writes nothing to the MCP audit log. The
settings that limit AI assistants, such as the shared mailboxes and the write permission, apply to
[the MCP server](/docs/mcp/overview) only.
