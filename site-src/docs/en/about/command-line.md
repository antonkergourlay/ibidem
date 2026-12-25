---
title: Command line
description: Mbox Viewer has a command line that indexes, searches, tags, exports and extracts mail from scripts. This page links the guide for each task.
section: about
order: 6
updated: 2026-12-07
published: 2026-12-02
related:
  - command-line/overview
  - command-line/search-and-read
  - command-line/index-mailboxes
  - command-line/extract-from-an-archive
  - command-line/tags-and-folders
  - command-line/settings-and-ai-model
  - command-line/reference
faq:
  - q: Does the command line change my mailboxes?
    a: >-
      It depends on the command. The reading commands, such as `--search`, `--count` and `--export`,
      change nothing in the data folder and leave your mail files untouched. The tag and folder
      commands change only the tags and folders of one mailbox, the same way the app does. The
      commands that change the mailbox list, the indexes, the settings or the AI search model, such
      as `--index`, `--remove` and `--install-model`, run only while the app is closed.
  - q: Can I run a command while the app is open?
    a: >-
      Yes, most commands do. Reading, searching, exporting, extracting and every tag and folder
      command work while the app runs. The other commands exit with code 5 and change nothing, and
      `--wait` makes them start as soon as the app quits.
  - q: Where is the executable on my system?
    a: >-
      On macOS it is `/Applications/Mbox Viewer.app/Contents/MacOS/mbox-viewer`. On Windows it is
      `mbox-viewer.exe` in the installation folder, and on Linux it is `/usr/bin/mbox-viewer` or the
      AppImage file.
  - q: Can I index a mailbox without opening the app?
    a: >-
      Yes. `mbox-viewer --index ~/Mail/Archive.mbox` adds the file to the library and indexes it.
      It accepts mbox files, folders, groups of `.eml` files and Google Takeout zip archives.
  - q: Can I get a few messages out of an archive without adding it to the library?
    a: >-
      Yes. `--extract` indexes a private copy of the archive, exports the messages that match a
      query and deletes the copy. It works while the app is open and leaves nothing in the library.
  - q: Do I need the MCP token to use the command line?
    a: >-
      No. The command line runs under your own account and reads the data folder of the app
      directly. It needs no token, sees every mailbox and writes nothing to the MCP audit log.
  - q: How do I use the results in a script?
    a: >-
      Add `--json`. The command prints one JSON document on standard output and its errors on
      standard error, and the exit code tells success from failure.
  - q: How do I see the options of one command?
    a: >-
      Run `mbox-viewer --help <command>`. `mbox-viewer --help extract` is an example. It prints the
      usage, the options, the JSON shape and the exit codes of that command.
---

Mbox Viewer has a command line that does almost everything the window does. It is the app
executable started with a command flag, such as `mbox-viewer --search`, and it opens no window.
Each command prints readable text, or one JSON document with `--json`, so it fits shell scripts,
scheduled jobs and other programs. Version 0.5.1 or later can search and read. Version 0.10.0 or
later also indexes mailboxes, extracts messages from archives, tags and files messages, changes the
settings and installs the AI search model. A build without a window runs it on servers through
the [Docker image](/docs/command-line/docker), and [scheduled jobs](/docs/command-line/automation)
run it every night.

```sh
mbox-viewer --index ~/Downloads/takeout-001.zip ~/Downloads/takeout-002.zip
mbox-viewer --search "All mail" 'from:olivia has:attachment' --limit 10
mbox-viewer --add-tag "All mail" urgent --query 'from:boss has:attachment'
mbox-viewer --extract takeout-001.zip --query 'from:bank after:2024/01/01' --out ~/Exports
```

## Which page covers my task?

| Page | What it covers |
|---|---|
| [Use Mbox Viewer from a terminal](/docs/command-line/overview) | It shows where the executable is and how a command line is built. It also explains what works while the app is open, `--wait`, the exit codes, the progress output and the Windows forms. |
| [Search and read mail from a terminal](/docs/command-line/search-and-read) | It covers listing, searching, counting and reading messages, the original source, attachments and AI search. |
| [Index and update mailboxes from a terminal](/docs/command-line/index-mailboxes) | It explains adding files and archives, keeping them up to date, removing them and scheduling a nightly update. |
| [Extract the messages that match a search](/docs/command-line/extract-from-an-archive) | It covers `--extract` on an archive that stays out of the library, and `--export` from a mailbox of the library. |
| [Tag and file messages from a script](/docs/command-line/tags-and-folders) | It explains tags, static folders, dynamic folders, the selection options and `--dry-run`. |
| [Change settings and the AI model from a terminal](/docs/command-line/settings-and-ai-model) | It covers the settings, sharing with AI assistants, the MCP configuration and the AI search model. |
| [Run Mbox Viewer in Docker](/docs/command-line/docker) | It covers the official image, the `/state` volume, the mounts, the MCP server in a container and the backups. |
| [Automate Mbox Viewer with scheduled jobs](/docs/command-line/automation) | It shows jobs for cron, systemd, launchd and GitHub Actions, GDPR extracts, retention counts and `jq` pipelines. |
| [Command line reference](/docs/command-line/reference) | It lists every command with its options, its JSON and its exit codes. |

## What is the command line not meant for?

The command line answers the person at the keyboard. It uses neither the MCP token nor the list of
mailboxes shared with AI assistants, and it writes nothing to the MCP audit log. For an AI agent,
use [the MCP server](/docs/mcp/overview), which applies those permissions and logs every request.
A few window features have no command, because they open a dialog or another application. Saving
an attachment with `--save-attachment` and opening it with `open`, `xdg-open` or `start` replaces
**Open** in the reading pane.
