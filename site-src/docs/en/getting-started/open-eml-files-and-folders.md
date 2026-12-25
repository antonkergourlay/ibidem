---
title: Open .eml files, folders and Maildir
description: Open a single .eml or .emlx file, a folder of them or a Maildir folder. Mbox Viewer imports the messages into an mbox copy and indexes it.
section: getting-started
order: 7
updated: 2026-12-03
published: 2026-12-02
related:
  - getting-started/choose-your-export-path
  - getting-started/open-your-first-mbox
  - getting-started/export-from-apple-mail
  - getting-started/export-from-thunderbird
  - getting-started/where-your-data-lives
  - troubleshooting/indexing
faq:
  - q: Which files can Mbox Viewer open?
    a: >-
      Mbox Viewer opens `.mbox` and `.mbx` files, `.mbox.gz` and `.mbx.gz` files, `.zip` archives
      that hold mbox files, single `.eml` and `.emlx` files, folders that contain `.eml` or `.emlx`
      files and Maildir folders. Every source other than a plain mbox file is first copied into an
      mbox file, then indexed like any mbox file.
  - q: Does Mbox Viewer modify my .eml files?
    a: >-
      No. The app only reads the `.eml` and `.emlx` files and the folders that hold them. It writes
      the imported copy to the `imports` folder of its app data folder.
  - q: Why does an imported folder use disk space in the app data folder?
    a: >-
      The import is a full copy of the messages in mbox format. The app stores it as
      `imports/<mailbox id>.mbox`. It takes about as much space as the mail files themselves, and
      the search index comes on top of it. A reindex writes the new copy next to the old one, so it
      needs about twice the size of the source until it ends.
  - q: Which files inside a folder are imported?
    a: >-
      Every file whose name ends in `.eml` or `.emlx` is imported, in the folder and in all its
      subfolders. Hidden files and folders are skipped, and so are files with any other extension.
      The messages are added in the order of their paths.
  - q: Why is my folder refused?
    a: >-
      The folder contains no `.eml` or `.emlx` file, or it contains more than 500,000 of them. In
      both cases nothing is imported, and the app shows an error that names the reason.
  - q: What happens when I add messages to the folder later?
    a: >-
      The mailbox shows **File changed** once the app has checked the folder again. Mbox Viewer
      compares the number of mail files, their total size and the newest modification date. Choose
      **Reindex** to import the folder again and search the new messages.
  - q: Are symbolic links followed during an import?
    a: >-
      Not when they lead out of the folder. A symbolic link that points outside the folder you
      opened is not followed, so the import never reads files from elsewhere on the disk.
  - q: Do my tags survive a new import?
    a: >-
      Yes. As in an mbox file, tags and virtual folders are tied to the Message-ID of each message. A
      message keeps its tags when the folder is imported again.
  - q: Which date does a message without a Date header get?
    a: >-
      It gets the modification date of its file. The import writes that date in the envelope line of
      the message, and the index uses it for sorting and for `before:` and `after:`.
  - q: Can an AI agent search an imported folder?
    a: >-
      Yes. An imported source is a regular mailbox, so you can share it with the MCP server like any
      other. The agent sees it under the name shown in the sidebar.
  - q: How does Mbox Viewer recognise a Maildir folder?
    a: >-
      A folder with a `cur` or `new` subfolder at its root is a Maildir. Every file in `cur` and
      `new` is imported as one message, and the `tmp` subfolder is ignored.
  - q: Do Maildir subfolders become labels?
    a: >-
      Yes. A message from `.Sent` gets the label Sent, one from `.Archive.2020` gets Archive/2020,
      and the messages at the top of the Maildir get Inbox. Search them with `label:` or click the
      label in the sidebar.
  - q: Are the Maildir flags such as seen or replied kept?
    a: >-
      No. Mbox Viewer ignores the flags written after `:2,` in the file names. A message marked as
      trashed in its file name is imported like any other.
  - q: Does Remove from list delete my .eml files?
    a: >-
      No. **Remove from list** deletes the index and the imported copy in `imports`. The `.eml` and
      `.emlx` files and their folder stay where they are.
---

Mbox Viewer opens single `.eml` files, Apple Mail `.emlx` files, whole folders of them and Maildir
folders, as well as `.mbox` files. It imports the messages into an mbox file of its own, then indexes that copy
like any mbox file. Search, tags, virtual folders and the MCP server then work on the imported
mailbox exactly as on an mbox file. Maildir folders, `.zip` archives and `.mbox.gz` files need Mbox
Viewer 0.8.0 or later, and this page describes version {{version}}.

## Which sources can I open?

| Source | What Mbox Viewer reads | Mailbox name |
|---|---|---|
| One `.eml` file | One message in the standard format of an email, without an mbox envelope | The file name without its extension |
| One `.emlx` file | One message saved by Apple Mail. The app reads the byte count on the first line and the message that follows. It ignores the property list at the end. | The file name without its extension |
| Several `.eml` files at once | Every selected file, in one mailbox | The name of the folder that contains them |
| A folder | Every `.eml` and `.emlx` file in the folder and its subfolders | The folder name |
| A Maildir folder | Every file in its `cur` and `new` subfolders, and in those of its Maildir subfolders | The folder name |

Most mail clients save a message as an `.eml` file when you drag it to the desktop or choose
**Save As**. Apple Mail keeps each message of its own storage as an `.emlx` file.

## How do I open an .eml file or a folder?

| What to open | How |
|---|---|
| One `.eml` or `.emlx` file | Click **Open** and select the file, or drop it onto the window |
| Several `.eml` files | Select them together in the open dialog, or drop them together onto the window |
| A folder | Click **Open a folder of .eml files** on the welcome screen or in the menu of the arrow next to **Open**, choose **File › Open Folder…** (`⌘⇧O` on macOS, `Ctrl+Shift+O` on Windows), or drop the folder onto the window |

Mbox Viewer imports the messages first. The import writes them to an mbox file in the app data
folder, then indexing starts as described in
[Open your first mbox](/docs/getting-started/open-your-first-mbox). The progress bar and the
**Indexing… N%** status work the same way.

When you select or drop several `.eml` files at once, they become one mailbox. The mailbox is named
after the folder that contains them. For files from different folders, it is the deepest folder
that contains all of them.

## Which files does a folder import include?

Mbox Viewer walks through the folder and all its subfolders:

- It imports every file whose name ends in `.eml` or `.emlx`.
- It skips hidden files, such as `.DS_Store`, and every file with another extension.
- It skips hidden folders. On a Mac this includes `~/Library`, so opening your home folder does not
  import the messages that Apple Mail keeps there.
- It counts a subfolder it cannot read as an error. The mailbox then shows its number of errors.
- It adds the messages in the alphabetical order of their paths.
- It does not follow a symbolic link that leads out of the folder.
- It reads the files one by one, so a large folder does not fill the memory.

A folder with no `.eml` or `.emlx` file is refused with an error, and so is a folder with more than
500,000 of them. Split a larger folder into several folders and open each one.

## How do I open a Maildir folder?

Maildir stores each message in its own file. A Maildir folder holds a `cur` subfolder for the
messages already seen by a mail client, a `new` subfolder for new messages and a `tmp` subfolder
for deliveries in progress. Mail servers such as Dovecot and Courier, sync tools such as mbsync and
OfflineIMAP, and Thunderbird with its maildir storage write this layout.

Open a Maildir folder like any folder. Drop it onto the window or choose **File › Open Folder…**
(`⌘⇧O` on macOS, `Ctrl+Shift+O` on Windows). Mbox Viewer treats a folder as a Maildir when it has a
`cur` or a `new` subfolder at its root:

- It imports every file in `cur` and `new` as one message. The name of the file does not matter.
- It ignores `tmp`, which holds messages that were not fully delivered.
- It ignores hidden files, files whose name starts with a dot and loose files next to `cur` and
  `new`. It never follows a symbolic link.
- It includes the Maildir++ subfolders. These are folders whose name starts with a dot, such as
  `.Sent` or `.Archive.2020`, and that hold their own `cur` or `new`.
- It includes plain nested folders that hold their own `cur` or `new`. In `Archive/2020/cur`, the
  folder `Archive/2020` is one of them. Dovecot calls this the FS layout.

A folder with no `cur` or `new` at its root is imported as a folder of `.eml` files, even when some
of its subfolders are Maildirs. The message files of those subfolders have no `.eml` extension, so
the import skips them. To read such a Maildir, open the subfolder that holds `cur` and `new`.

## Which labels do Maildir messages get?

Each message gets one label that names the folder it came from. Mbox Viewer lists these labels
under **Labels** in the sidebar, and `label:` searches them as it searches the labels of a Gmail
export.

| Where the message file is | Label |
|---|---|
| `cur` or `new` at the root of the Maildir | Inbox |
| `.Sent/cur` | Sent |
| `.Archive.2020/new` | Archive/2020 |
| `Archive/2020/cur` | Archive/2020 |

The leading dot of a Maildir++ folder is removed, and each dot inside its name becomes a `/`. A
folder name encoded the IMAP way, such as `&AOk-` for é, is decoded. A
search such as `label:Archive/2020` then finds the messages of that folder. The import writes the
label into an `X-Mbox-Viewer-Labels` header, the first header of each message of the copy, and the
reading pane does not list that header among the headers of the message. The app reads the label
only from that first header, as it was written, so a header of the same name inside a message does
not add labels. A plain mbox file whose messages start with that header gets these labels too, as
it would with the `X-Gmail-Labels` header of a Gmail export.

The file name of a Maildir message can end with flags after `:2,`, such as `S` for seen, `R` for
replied, `F` for flagged or `T` for trashed. Mbox Viewer ignores these flags. A message marked as
trashed is imported like the others, and `is:unread` or `is:starred` find nothing in a Maildir.

## How is the imported copy built?

The import writes each message into `imports/<mailbox id>.mbox` in the
[app data folder](/docs/getting-started/where-your-data-lives). Each message starts with a standard
`From ` envelope line:

| Part of the envelope | Value |
|---|---|
| Sender | The address of the sender, or `MAILER-DAEMON` when the message has none |
| Date | The `Date` header of the message, or the modification date of the file when the header is missing |

The import follows the mboxrd convention: it adds a `>` in front of each body line that starts with `From `.
The app removes that `>` again when it shows the message, so the text you read is the original
one. The copy belongs to the app, and you never need to open or edit it.

> Note: Your `.eml` and `.emlx` files are never modified. The import only reads them.

## How does Mbox Viewer notice that the source changed?

The app records a signature of the source when it imports it. It compares the signature of a
`.eml` or `.emlx` file at every start, at every opening and each time you read a message. It checks
a folder in the background after each start and each opening. A search checks the folder again at
most once a minute.

| Source | Signature |
|---|---|
| `.eml` or `.emlx` file | The size and the modification date of the file |
| Folder | The number of `.eml` and `.emlx` files, their total size and the newest modification date among them |
| Maildir folder | The number of message files, their total size, the newest modification date among them and the number of messages in each subfolder |

A message moved to another Maildir folder therefore changes the signature, and its label is updated
at the next import. A flag change renames the file inside the same folder and does not count as a
change. When the signature differs, the mailbox shows **File changed**. Opening the folder again imports it
again at once. Otherwise, choose **Reindex** in the mailbox menu to import the source again and
rebuild the index. A folder that no longer holds any mail file shows an error instead. Your tags and virtual folders stay on their
messages, because they are tied to the Message-ID. When the file or folder is gone, the mailbox
shows **File not found**.

## What happens when I remove the mailbox?

**Remove from list** deletes the index and the imported copy in `imports`. Your `.eml` and `.emlx`
files and their folder stay on disk. Opening the same source again imports it again.

## What are the limits?

| Item | Limit |
|---|---|
| Mail files in one folder, subfolders included | 500,000 |
| Extensions read inside a folder | `.eml` and `.emlx` |
| Files read inside a Maildir | Every file of `cur` and `new`, whatever its extension |
| Maildir flags in file names | Ignored |
| Symbolic links leading out of the folder | Not followed |
| Disk space of the imported copy | About the total size of the mail files |
| Flags and colors set in Apple Mail | Not read |

The other limits of a mailbox, such as the 64 MiB parsed per message, are listed in
[Limits and known issues](/docs/about/limits).
