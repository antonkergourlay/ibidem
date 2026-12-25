---
title: Open your first mbox
description: Open an .mbox, .mbox.gz or Takeout .zip file in Mbox Viewer, follow the one-time indexing and see what the sidebar shows once it is ready.
section: getting-started
order: 3
updated: 2026-12-03
related:
  - getting-started/choose-your-export-path
  - getting-started/export-from-gmail
  - getting-started/export-from-thunderbird
  - getting-started/export-from-apple-mail
  - getting-started/open-eml-files-and-folders
  - search/search-basics
  - reading/reading-pane
screenshots:
  - file: sidebar.png
    alt: >-
      Mbox Viewer sidebar with the Mailboxes section listing All mail with 45 messages and 20 MB,
      followed by the Labels, Folders and Tags sections with their message counts
    caption: >-
      The sidebar lists each open mailbox with its message count and size. The labels, folders and
      tags of the selected mailbox appear below it.
  - file: reading-pane.png
    alt: >-
      Mbox Viewer main window with the sidebar on the left, the list of 45 messages in the middle
      and a message open in the reading pane on the right
    caption: >-
      Once indexing ends, the list shows every message from newest to oldest. A click opens a
      message in the reading pane.
faq:
  - q: Which file types can Mbox Viewer open?
    a: >-
      Mbox Viewer opens `.mbox` and `.mbx` files directly. It copies `.mbox.gz` and `.mbx.gz` files,
      `.zip` archives that hold `.mbox` files, single `.eml` and `.emlx` files, folders of them and
      Maildir folders into an mbox file of its own. A file with another extension, or none, is
      refused, so rename an mbox file without an extension before you open it.
  - q: Can I open a compressed mbox file?
    a: >-
      Yes. A `.mbox.gz` or `.mbx.gz` file opens directly, and so does a `.zip` archive that holds
      `.mbox` files. Mbox Viewer checks the free disk space, then
      decompresses the mail into its data folder.
  - q: How long does indexing take?
    a: >-
      Indexing reads the whole file once, so the time grows with the size of the archive. The design target is at least 50 MB per second on an Apple Silicon Mac, which means about 30 seconds for 1 GB. The
      progress bar shows the number of messages read and a percentage.
  - q: Do I have to wait for indexing every time I open the file?
    a: >-
      No. Mbox Viewer keeps the index on disk. When the file has the same size and modification
      date as last time, the mailbox opens at once.
  - q: Does Mbox Viewer modify my mbox file?
    a: >-
      No. The app opens the file read-only. The index, the tags and the virtual folders are stored in the app data folder and never inside the mbox file.
  - q: Can I open several mailboxes at once?
    a: >-
      Yes. Each file you open appears in the **Mailboxes** section of the sidebar. When you open
      several files together, they are indexed two at a time, in the order you opened them, and the
      others show **Queued**.
  - q: What happens if I move or rename the mbox file?
    a: >-
      The sidebar shows **File not found** for the old location. Open the file at its new location
      and Mbox Viewer restores its tags and virtual folders, because it recognises the same size and
      modification date. Then remove the old entry with **Remove from list**.
  - q: What does File changed mean in the sidebar?
    a: >-
      Another program, such as Thunderbird, modified the file after it was indexed. Choose **Reindex** in
      the mailbox menu to search the current version. Tags and folders follow their messages because
      they are tied to the Message-ID.
  - q: Can I stop indexing?
    a: >-
      Yes. Click **Cancel** under the progress bar, or choose **Cancel indexing** in the mailbox
      menu. The partial index is deleted, and the mailbox stays in the list until you reindex or
      remove it.
  - q: Does Remove from list delete my file?
    a: >-
      No. **Remove from list** deletes the index of that mailbox and leaves the mbox file untouched.
      Its tags and folders are set aside and come back if you open the same file again.
  - q: Why is a very large message incomplete?
    a: >-
      Mbox Viewer parses the first 64 MiB of each message. A larger message shows a notice and its
      body may be cut, but every attachment up to 256 MiB is still listed and can be saved.
---

To open an mbox file, click **Open** in the top bar, press `⌘O` on macOS or `Ctrl+O` on Windows,
or drop the file onto the window. Mbox Viewer reads and indexes the file once. When indexing ends,
every message is listed and searchable, and later openings of the same file are instant.

## Where do I get an mbox file?

An mbox file holds many messages one after another in a single file. Most mail services and
clients can produce one:

| Source | How to get the file |
|---|---|
| Gmail | Export with Google Takeout ([guide](/docs/getting-started/export-from-gmail)) |
| Thunderbird | Copy a folder file from the profile ([guide](/docs/getting-started/export-from-thunderbird)) |
| Apple Mail | Use **Mailbox › Export Mailbox…** ([guide](/docs/getting-started/export-from-apple-mail)) |
| Outlook, Outlook.com, iCloud, Proton Mail, Fastmail, Yahoo, Exchange, Zimbra | See [Choose your export path](/docs/getting-started/choose-your-export-path) |

The app opens files whose name ends in `.mbox` or `.mbx`, the same names followed by `.gz`, and
`.zip` archives. Thunderbird produces files without an extension, so rename the copy before you
open it.

Single messages saved as `.eml` files, Apple Mail `.emlx` files, whole folders of them and Maildir
folders open too. Mbox Viewer imports them into an mbox copy first, as explained in
[Open .eml files, folders and Maildir](/docs/getting-started/open-eml-files-and-folders).

## How do I open the file?

Any of these methods works, and the open dialog accepts several files at once:

| Method | What to do |
|---|---|
| Welcome screen | Click **Open mbox, eml, zip or gz files**, or drop the file onto the window |
| Top bar | Click **Open** |
| Sidebar | Click **+** next to **Mailboxes** |
| Menu | Choose **File › Open…** (`⌘O` on macOS, `Ctrl+O` on Windows) |
| Finder or File Explorer | Double-click a `.mbox` file |

To open a folder of `.eml` or `.emlx` files, click **Open a folder of .eml files** on the welcome
screen or in the menu of the arrow next to **Open**. You can also choose **File › Open Folder…**
(`⌘⇧O` on macOS, `Ctrl+Shift+O` on Windows) or drop the folder onto the window. Several `.eml`
files selected or dropped together become one mailbox.

The welcome screen also lists up to 8 files under **Recently opened**. A click on one opens it
again.

## How do I open a .gz file or a zip archive?

Open it like an mbox file, with **Open**, the menu or a drop onto the window. The open dialog lists
`.gz` and `.zip` files next to the mbox files.

| What you open | What Mbox Viewer does |
|---|---|
| `.mbox.gz` or `.mbx.gz` file, or a `.gz` file with no other extension | Decompresses the file into an mbox copy in its `imports` folder, then indexes the copy |
| `.zip` archive with one `.mbox`, `.mbx`, `.mbox.gz` or `.mbx.gz` file | Extracts that file into an mbox copy, then indexes it |
| `.zip` archive with several of them | Opens each of them as its own mailbox, one after the other |
| Several Takeout zip files selected together | Joins the numbered parts of a split export into one mailbox, as [Export from Gmail](/docs/getting-started/export-from-gmail) explains |

Before it writes the copy, Mbox Viewer compares the uncompressed size with the free space of the
disk that holds its data folder. It refuses to start when the copy and a margin of 5 percent do not
fit, and the message gives the space needed and the space available. A gzip file records its
uncompressed size only up to 4 GiB, so the app also checks the free space while it writes. If the
disk fills, the app stops, deletes the partial copy and shows an error. Damaged data in the middle
of an entry counts as one error on the mailbox, and the messages read before it stay searchable.
The same check runs again before a **Reindex**.

The original `.gz` or `.zip` file is only read. The mailbox shows **File changed** when its size or
modification date changes, and **Reindex** then extracts it again.

## What happens during indexing?

The main area shows **Indexing “name”** with a progress bar, the number of messages read and a
percentage. Indexing goes through three phases:

1. **Reading the file**
2. **Indexing messages**
3. **Finalizing the index**

The sidebar shows **Indexing… N%** next to the mailbox. When it is done, a notification says
**“name” is ready: N messages**. Search becomes available at that moment.

The name of a mailbox is the file name without its extension. A Gmail export named
`All mail Including Spam and Trash.mbox` therefore appears as "All mail Including Spam and Trash".
Rename the file before you open it if you want a shorter name.

> Note: Mbox Viewer never writes to the mbox file. A message it cannot fully decode is still
> indexed with what could be read, and **Show original** in the reading pane shows its raw text.

## What does the window show once the mailbox is ready?

<!-- screenshot: sidebar.png -->

The sidebar lists the open mailboxes with their message count and size. Under the selected mailbox it shows its **Labels** (for Gmail exports), its virtual **Folders** and its **Tags**. Each entry shows its message count. **Search help** at the bottom opens the list of search operators.

<!-- screenshot: reading-pane.png -->

The message list shows every message from newest to oldest. A click opens the message in the
reading pane. The search bar at the top accepts words and operators such as `from:` or
`has:attachment`. [Search basics](/docs/search/search-basics) explains the query language. Each
part of the message view is listed under [the reading pane](/docs/reading/reading-pane).

## How do I manage an open mailbox?

Click the **…** button of a mailbox in the sidebar to open its menu:

| Menu item | What it does |
|---|---|
| **Reindex** | Reads the file again and rebuilds its index |
| **Cancel indexing** | Stops an indexing in progress and deletes the partial index |
| **Remove from list** | Deletes the index and removes the mailbox from the sidebar. The file stays on disk |

A mailbox can show one of these statuses in the sidebar:

| Status | Meaning and fix |
|---|---|
| **Queued** | Two other mailboxes are being indexed. It starts when one of them finishes. |
| **File changed** | The file changed after indexing. Choose **Reindex**. |
| **Index needs rebuilding** | The index comes from an earlier version or an interrupted run. The rebuild starts when you open the mailbox. |
| **File not found** | The file was moved, renamed or deleted. Put it back, or open it at its new location and remove the old entry. |
| **Error** | Indexing failed. Try **Reindex**. |

## What are the limits?

| Item | Limit |
|---|---|
| Extensions opened directly | `.mbox` and `.mbx` |
| Compressed files decompressed into an mbox copy | `.mbox.gz`, `.mbx.gz` and `.zip` archives that hold `.mbox` or `.mbox.gz` files |
| Extensions imported into an mbox copy | `.eml` and `.emlx`, alone or in a folder |
| Folders imported into an mbox copy | Folders of `.eml` and `.emlx` files, and Maildir folders |
| Free disk space for a decompressed copy | The uncompressed size plus 5 percent |
| Mail files in one imported folder | 500,000 |
| Files associated with the app | `.mbox` |
| Part of a message that is parsed | First 64 MiB |
| Attachments listed in a very large message | Up to 256 MiB into the message |
| Files under **Recently opened** | 8 |

Multi-gigabyte Gmail Takeout files are a normal use. The file is read as a stream, so its size is
limited by your disk rather than by memory.
