---
title: Changelog and releases
description: Find the changelog and the installers of Mbox Viewer, see what each version changed, and install a new version without losing your tags.
section: about
order: 4
updated: 2026-12-14
related:
  - getting-started/install-macos
  - getting-started/install-windows
  - getting-started/install-linux
  - getting-started/where-your-data-lives
  - about/limits
faq:
  - q: Where is the changelog of Mbox Viewer?
    a: >-
      The changelog is the file `CHANGELOG.md` at the root of the GitHub repository. It lists every
      release from 0.2.0 onward with its date and groups the changes under New, Changes, Fixes and
      Good to know.
  - q: What is the latest version of Mbox Viewer?
    a: >-
      The latest version is {{version}}. This documentation describes that version, and the table
      of this page gives the date and the main changes of each release.
  - q: Does Mbox Viewer tell me when an update is available?
    a: >-
      Yes, if you turn it on. Tick **Tell me when a new version is out** in the **Updates** tab of
      Settings. The app then checks GitHub when it starts, and it does so at most once a day. It
      shows a dialog once per new version, and **Check now** in the same tab checks at any time.
  - q: How do I update Mbox Viewer?
    a: >-
      Download the installer of the new version from the releases page and install it over the
      current copy. Your mailboxes, tags, virtual folders and settings stay in place.
  - q: Will an update keep my tags and virtual folders?
    a: >-
      Yes. Tags and folders live in the `annotations` folder, apart from the index, and each one is
      tied to the Message-ID of the message. They survive an update and a rebuild of the index.
  - q: Why does a mailbox reindex after an update?
    a: >-
      The new version changed the format of the index. The app then shows **Index needs
      rebuilding** and rebuilds the index from the `.mbox` file the first time you open the
      mailbox. The file itself stays unchanged.
  - q: Do I need to export the Claude Desktop extension again after an update?
    a: >-
      Yes. The `.mcpb` bundle holds a copy of the app executable, so export it again from
      **Settings › MCP server (AI agents)** and open the new file. If Claude Desktop asks for the
      token, click **Copy token** in Mbox Viewer and paste it.
  - q: Which version added the people directory?
    a: >-
      Version 0.13.0 added it. The **People** item of the sidebar lists everyone you exchanged mail
      with, and a card per person searches their messages in one click.
  - q: Which version added AI search?
    a: >-
      Version 0.9.0 added it. AI search finds messages about a topic even without the exact words,
      in French and in English, with an optional model of 149 MB that runs offline once downloaded.
  - q: Which version added Maildir, Takeout zip files and .mbox.gz files?
    a: >-
      Version 0.8.0 added all three. A Maildir folder opens with its subfolders as labels, a Takeout
      `.zip` opens without extraction, split parts included, and a `.mbox.gz` file opens directly.
  - q: Which version added dynamic folders and export from the app?
    a: >-
      Version 0.7.0 added both. A dynamic folder takes its messages from a saved query, and a
      right-click on a folder or a selection exports its messages to one `.mbox` file or a zip of
      `.eml` files.
  - q: Which version added search inside attachments?
    a: >-
      Version 0.6.0 added it. The app indexes the text of PDF, Office, OpenDocument, RTF, text, HTML and
      `.eml` attachments, so each mailbox is indexed again once after the update.
  - q: Which version added Linux and the command line?
    a: >-
      Version 0.5.1 added both. Each release now offers an AppImage and a `.deb` package for x86_64
      Linux, and the executable lists and searches indexed mailboxes from a terminal.
  - q: Which version added support for .eml files and folders?
    a: >-
      Version 0.5.0 added it. Mbox Viewer now imports a single `.eml` or `.emlx` file or a whole
      folder of them into an mbox copy. It then indexes that copy like any mbox file.
  - q: Which version added the MCP server for AI agents?
    a: >-
      Version 0.4.0 added the local MCP server. Since that version, Claude Desktop, Claude Code,
      Cursor and other MCP clients can search the mailboxes you share. The server had 13 tools then
      and has 18 since version 0.6.0.
  - q: Which version added the French interface?
    a: >-
      Version 0.3.0 added the language setting with English and French. By default the app follows
      the language of the system.
---

The changelog of Mbox Viewer is the file
[CHANGELOG.md](https://github.com/baptgb/mbox-viewer/blob/main/CHANGELOG.md) in the GitHub
repository. The [releases page](https://github.com/baptgb/mbox-viewer/releases) holds the
installers of each version. This page summarises each release and explains how to follow and
install new ones. The documentation describes version {{version}}.

## Where are the changelog and the downloads?

| Resource | Address | What it contains |
|---|---|---|
| Changelog | [CHANGELOG.md](https://github.com/baptgb/mbox-viewer/blob/main/CHANGELOG.md) | It describes every change since 0.2.0 under the headings New, Changes, Fixes and Good to know. |
| Releases | [github.com/baptgb/mbox-viewer/releases](https://github.com/baptgb/mbox-viewer/releases) | Each release offers the macOS `.dmg` and the Windows `-setup.exe`. From 0.4.1 it also offers a `.mcpb` bundle for macOS and one for Windows. From 0.5.1 it adds the Linux `.AppImage`, the `.deb` package and a Linux `.mcpb` bundle. From 0.11.0 the [Docker image](/docs/command-line/docker) is published on the GitHub Container Registry with each release. |

## What changed in each version?

| Version | Date | Main changes |
|---|---|---|
| 0.13.1 | 14 December 2026 | The libraries that read the messages, the text of PDF attachments and the HTML of messages move to newer versions. Nothing changes in the way you use the app. |
| 0.13.0 | 9 December 2026 | A [People directory](/docs/search/people-directory) lists everyone you exchanged mail with, with their message counts and the dates of their first and last messages. A card per person searches their messages in one click. The MCP server adds the `list_people` tool, and the command line adds `--people`. |
| 0.12.1 | 9 December 2026 | The app is built with newer versions of its libraries. Nothing changes in the way you use the app. |
| 0.12.0 | 7 December 2026 | An optional [update check](/docs/settings/reference) tells you when a new version is out: off by default, one small file read from GitHub at startup, at most once a day, and a **Check now** button. The Settings dialog is wider and has four tabs. The [privacy page](/docs/about/privacy) lists every network connection the app can make. |
| 0.11.2 | 7 December 2026 | The toolbar of the app shows the application icon next to its name. |
| 0.11.1 | 7 December 2026 | The app has a new icon, and the website has a new design with a light and dark theme button. Opening a folder or a Maildir mailbox again right after a search now always imports it again. |
| 0.11.0 | 7 December 2026 | A build without a window runs the command line and the MCP server on servers that have no desktop. The official Docker image `ghcr.io/baptgb/mbox-viewer` ships it for amd64 and arm64 and keeps its data in a `/state` volume. Two new pages explain [the Docker image](/docs/command-line/docker) and [scheduled jobs](/docs/command-line/automation). |
| 0.10.0 | 6 December 2026 | The [command line](/docs/about/command-line) has 48 commands and does almost everything the window does. It indexes files and archives, extracts the messages that match a search from an archive, tags and files messages, changes the settings and installs the AI search model. The commands that change the library wait for the app to close, or exit with code 5 while it runs. |
| 0.9.0 | 3 December 2026 | [AI search](/docs/search/ai-search) finds messages about a topic even when they do not contain the words you type, in French and in English. It uses an optional local model of 149 MB that the app offers once the first mailbox is ready, downloads once and runs offline. The **AI search** button of the search bar merges keyword matches and messages found by meaning, with exact matches first. Similar messages, the MCP tools and the command line can use the model too. |
| 0.8.0 | 3 December 2026 | The app opens [Maildir folders](/docs/getting-started/open-eml-files-and-folders) and turns each subfolder into a label. It opens Google Takeout `.zip` archives directly and joins the parts of a split export opened together. It also opens `.mbox.gz` and `.mbx.gz` files. It checks the free disk space before it extracts an archive. New guides explain [how to export from each mail client](/docs/getting-started/choose-your-export-path). |
| 0.7.0 | 3 December 2026 | [Dynamic folders](/docs/sort-and-classify/dynamic-folders) follow a saved search and refresh after a reindex or a change of the tags or folders that their query names. They never refresh on a timer. A right-click on a folder or a selection [exports the messages](/docs/sort-and-classify/export-messages) to one `.mbox` file or a zip of `.eml` files. `export_messages` and `--export` accept a folder, and the folder lists of the MCP server and the command line give the kind of each folder. |
| 0.6.0 | 2 December 2026 | Search reads the text of PDF, Office, OpenDocument, RTF, text and HTML attachments, and the new `attachment:` operator searches only that text. A Filters panel counts senders, months and labels, and the reading pane lists similar messages. The MCP server adds five tools, three prompts and two resources, and the command line can count, compare and export messages. Existing indexes are rebuilt once. |
| 0.5.1 | 2 December 2026 | Linux joins macOS and Windows with an AppImage and a `.deb` package. A read-only [command line](/docs/about/command-line) lists and searches the indexed mailboxes and prints messages, threads, labels, tags and folders, as text or JSON. |
| 0.5.0 | 2 December 2026 | The app opens `.eml` files, Apple Mail `.emlx` files and folders of them. It imports them into an mbox copy in its data folder and indexes that copy. |
| 0.4.1 | 2 December 2026 | The Settings dialog exports a Claude Desktop extension as a `.mcpb` bundle. Each release attaches a bundle for macOS and one for Windows. |
| 0.4.0 | 2 December 2026 | A local MCP server lets AI agents search the mailboxes you share. It is off by default and writes every call to an audit log. |
| 0.3.1 | 2 December 2026 | A plain click on a label, tag or folder in the sidebar shows only that item. `⌘`+click or `Ctrl`+click and `Shift`+click combine several items. |
| 0.3.0 | 2 December 2026 | The interface is available in English and French. The new Settings dialog holds the language setting and the options of the reading pane and of remote images. |
| 0.2.0 | 1 December 2026 | This version adds tags in 16 colors, virtual folders, the `tag:` and `folder:` operators and multiple selection. The index moves to format version 4. |

The changelog gives the details of each line, including the fixes that this table leaves out.

## How do I know when a new version is out?

Mbox Viewer tells you when you turn the option on. Open **Settings**, choose the **Updates** tab
and tick **Tell me when a new version is out**. The option is off on a new installation.

When the option is on, the app checks about 5 seconds after it opens, and it checks at most once a
day. If a newer version exists, a dialog titled "Mbox Viewer X is out" offers **Later** and **See
the release**. Both buttons close the dialog for that version, so each new version is announced once.
**See the release** opens the release page in your browser.

**Check now** in the same tab checks at any time, even when the option is off. The line next to the
button then reads "Up to date." or "The check failed. Try again later.", or it names the new
version with a **See the release** link. The tab also shows the version you have.

The check reads one small file on GitHub and sends nothing about you or your mail.
[Privacy and offline use](/docs/about/privacy#does-the-app-connect-to-the-internet) lists this
connection with the others. The app never downloads or installs a new version by itself, so you
install it as described in the next section.

To get a notification from GitHub instead, open the
[GitHub repository](https://github.com/baptgb/mbox-viewer), click **Watch**, choose **Custom** and
tick **Releases**. GitHub then notifies you each time a version is published.

## How do I install a new version?

1. Download the installer for your system from the releases page.
2. On macOS, open the `.dmg` and drag Mbox Viewer into Applications to replace the old copy. On
   Windows, run the `-setup.exe` file. On Linux, install the new `.deb` package with apt, or
   replace the AppImage file and make it executable.
3. Open the app. A mailbox whose index format changed shows **Index needs rebuilding**, and the
   app indexes it again when you open it.
4. If you use the Claude Desktop extension, export it again from **Settings › MCP server (AI
   agents)** and open the new `.mcpb` file.

[Install on macOS](/docs/getting-started/install-macos),
[Install on Windows](/docs/getting-started/install-windows) and
[Install on Linux](/docs/getting-started/install-linux) describe the first launch of an
unsigned build in detail.

## What is kept when I update?

An update replaces the program and leaves your data alone. The two folders of the app keep the
indexes, the tags, the virtual folders, the settings and the logs. Tags and folders are tied to the Message-ID of
each message, so they survive a rebuild of the index.
[Where your data lives](/docs/getting-started/where-your-data-lives) gives the paths on macOS,
Windows and Linux.

A Claude Desktop extension embeds its own copy of the server, so export it again after each update.
Since version 0.7.0, the tags and folders of a mailbox that has a dynamic folder use a format that
earlier versions do not read, and an older extension reports them as unavailable.
