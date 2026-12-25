---
title: Export messages
description: Export a folder or selected messages from Mbox Viewer as one .mbox file or as a zip of .eml files. One export holds 10,000 messages and 2 GiB.
section: sort-and-classify
order: 4
updated: 2026-12-06
published: 2026-12-03
related:
  - sort-and-classify/virtual-folders
  - sort-and-classify/dynamic-folders
  - sort-and-classify/multiple-selection
  - getting-started/open-eml-files-and-folders
  - about/command-line
  - command-line/extract-from-an-archive
screenshots:
  - file: folder-context-menu.png
    alt: >-
      The context menu of the dynamic folder Atlas files is open in the sidebar. It offers Refresh,
      Edit query… and Rename at the top, the two export entries in the middle and Delete… at the
      bottom.
    caption: >-
      The two export entries sit in the middle of the menu that a right-click on a folder opens.
  - file: export-selection-menu.png
    alt: >-
      Two messages are selected in the list, and their context menu is open. The submenu Export
      selected messages shows the entries As .mbox… and As a zip of .eml… next to the menu.
    caption: >-
      The header of the list counts the selected messages, and the submenu exports them all into one
      file.
faq:
  - q: How do I export a folder?
    a: >-
      Right-click the folder in the sidebar and choose **Export as .mbox…** or **Export as a zip of
      .eml…**. Pick a name and a place in the save dialog, and the app writes every message of the
      folder into that file.
  - q: How do I export only some messages?
    a: >-
      Select the messages in the list, right-click the selection and open **Export selected
      messages**. Choose one of the two formats, then pick the file in the save dialog.
  - q: Does exporting change my mailbox?
    a: >-
      No. The app only reads the mailbox file and writes a new file in the place you choose. Your
      `.mbox` file, its index, its tags and its folders stay as they were.
  - q: How many messages can one export hold?
    a: >-
      One export holds up to 10,000 messages and 2 GiB of messages. A larger export is refused
      and leaves no file behind, so split the folder or the selection and export each part.
  - q: Which format should I choose?
    a: >-
      Choose `.mbox` to open the messages in another mail app or in Mbox Viewer again. Choose the zip
      of `.eml` files to share single messages or to open them one by one.
  - q: Are my tags and folders exported?
    a: >-
      No. The export holds the messages as they are in the mailbox file. Tags and virtual folders
      live in a separate file of the app and are not written into the export.
  - q: Can I open an exported mbox in Mbox Viewer?
    a: >-
      Yes. Open the `.mbox` file like any other mailbox, and the app indexes it as a new mailbox.
      Unzip a zip of `.eml` files, then open the folder with **Open a folder of .eml files**.
  - q: Why does the app refuse my destination?
    a: >-
      The file you picked is the file of a mailbox that the app opened, or it lies in a folder of
      messages opened as a mailbox or in the data folder of the app. The app never writes there, and
      the message names the mailbox concerned, so choose another name or another folder.
  - q: Can I export the results of a search without a folder?
    a: >-
      Yes. Select the loaded results and use **Export selected messages**, or save the
      search as a folder and export the folder. The command line also exports a query with
      `--export --query`.
  - q: Are the messages changed during the export?
    a: >-
      No. Each message keeps its original bytes, headers and attachments. The `.mbox` format adds
      the `From ` line that separates messages, and the `.eml` files hold each message without it.
  - q: Can I export the messages of an archive without adding it to the app?
    a: >-
      Yes. The command `mbox-viewer --extract takeout.zip --query 'from:bank' --out ~/Exports`
      indexes the archive in a private temporary folder, writes the export and deletes that folder.
      It works while the app is open and leaves nothing in the list of mailboxes. [Extract the
      messages that match a search](/docs/command-line/extract-from-an-archive) explains the
      options.
---

Mbox Viewer can write the messages of a virtual folder into a new file, and it can do the same
with the messages you select. The file is either one `.mbox` file or one zip file that holds an `.eml` file per message.
You choose its name and its place in the save dialog of your system. The app only reads your
mailbox, so the export never changes it. Export from the app needs Mbox Viewer 0.7.0 or later.

## How do I export a folder?

1. Right-click a folder under **Folders** in the sidebar, or click its **…** button.
2. Choose **Export as .mbox…** or **Export as a zip of .eml…**.
3. In the save dialog, check the file name and pick a folder, then click **Save**.

The export works on static and dynamic folders alike. A dynamic folder exports the messages of its
last refresh, so click **Refresh** first if you want the latest results. The
[Dynamic folders](/docs/sort-and-classify/dynamic-folders) page explains refreshes.

<!-- screenshot: folder-context-menu.png -->

## How do I export selected messages?

1. Select the messages in the list. See
   [Select several messages](/docs/sort-and-classify/multiple-selection) for `⌘`+click,
   `Shift`+click and `⌘A`.
2. Right-click the selection.
3. Open **Export selected messages** and choose **As .mbox…** or **As a zip of .eml…**.
4. Pick the file in the save dialog.

The selection holds only the messages loaded in the list. To export every result of a search,
save the search to a folder with **Save to folder**, then export that folder.

<!-- screenshot: export-selection-menu.png -->

## Which format should I choose?

| Format | File | What it holds | Use it to |
|---|---|---|---|
| `.mbox` | One `.mbox` file | Every message with its original bytes, each one after a `From ` separator line (the mboxrd variant) | Open the messages in Mbox Viewer, Thunderbird, Apple Mail or another app that reads mbox |
| Zip of `.eml` | One `.zip` file | One `.eml` file per message, named `<id>-<subject>.eml` and dated with the date of its message | Share single messages, attach them to a ticket or open them one by one |

In both formats the messages keep their headers, their body and their attachments. In the `.mbox`
format, a line of the body that starts with `From ` gets a `>` in front of it, which every mbox
reader removes again. Subjects in `.eml` names keep their letters, digits and hyphens, and other
characters become `_`.

## What are the limits?

| Item | Limit |
|---|---|
| Messages per export | 10,000 |
| Size of the messages per export | 2 GiB |
| Destination | Any folder you can write to, except the file of a mailbox that the app opened, a folder of messages opened as a mailbox and the data folder of the app |

The app checks the number of messages before it writes, and the size while it writes. Over a
limit, it shows an error that names the limit, and no file is left behind. An empty folder has
nothing to export, and the app says so. Split a large folder with a narrower search, for example
by year with `after:` and `before:`, and export each part.

## Where does the file go, and what happens while it is written?

The save dialog opens in your Downloads folder and suggests a name that ends in `.mbox` or `.zip`.
The file goes where you save it. While the app writes it, the app shows that an export is running.
When the file is complete, a confirmation gives the number of messages and the path of the file.
Its **Show in folder** button opens the folder that holds the file in the Finder or the Explorer.

The app first writes a hidden temporary file in the same folder. It gives the file its final name
only once every message is written, so a file under that name is always complete. When an export
fails, the app deletes the temporary file and leaves any older file of the same name untouched.

> Note: The app refuses to write over the file of a mailbox it opened, even when the save dialog
> asked to replace it. Your mail can never be lost through an export.

The refusal names the mailbox whose mail is at stake. A mailbox opened from a folder of messages
also protects that whole folder and its subfolders. A mailbox opened from several `.eml` files
picked at once protects only those files. You can therefore export next to them, for example into
the Downloads folder that holds one of them.

## Does exporting change the mailbox?

No. The app opens your mailbox read-only and reads each message from it. The export does not move,
delete or mark any message. Your tags, virtual folders and index stay as they were, and the
exported messages stay in the mailbox.

Tags and virtual folders are not written into the export, because they live in a separate file of
the app. To keep them, back up the `annotations` folder described in
[Where your data lives](/docs/getting-started/where-your-data-lives).

## How do I open an exported file again?

- An exported `.mbox` file opens like any mailbox. Click **Open**, or choose **File › Open…**, and
  select the file. The app indexes it as a new mailbox, with no tags and no folders.
- A zip of `.eml` files must be unzipped first. Then click **Open a folder of .eml files**, or choose
  **File › Open Folder…**, and select the unzipped folder.
  [Open .eml files, folders and Maildir](/docs/getting-started/open-eml-files-and-folders) explains the import.

The export keeps the bytes of each message, so a message keeps its Message-ID header when it has
one. A tag you put on such a message in the new mailbox stays tied to it even after a reindex.

## Can I export from the command line or an AI agent?

Yes. The command line exports a query, a list of ids or a folder with `--export`, as the
[Command line](/docs/about/command-line) page shows. An AI agent uses the `export_messages` tool of
the MCP server, which writes only into the export directory you chose in Settings. The
[Tools reference](/docs/mcp/tools) describes it. Both follow the same limits as the app.
