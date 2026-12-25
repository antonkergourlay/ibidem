---
title: Choose your export path
description: One table lists, for each mail client and service, the export route to take, the files you get and how Mbox Viewer opens them.
section: getting-started
order: 3.5
updated: 2026-12-03
published: 2026-12-03
related:
  - getting-started/export-from-gmail
  - getting-started/export-from-outlook
  - getting-started/export-from-outlook-com
  - getting-started/export-from-icloud-mail
  - getting-started/export-from-proton-mail
  - getting-started/open-eml-files-and-folders
faq:
  - q: Which formats does Mbox Viewer open?
    a: >-
      Mbox Viewer opens `.mbox` and `.mbx` files, `.mbox.gz` and `.mbx.gz` files, `.zip` archives
      that hold `.mbox` files, single `.eml` and `.emlx` files, folders of them and Maildir folders.
      Every source other than a plain mbox file is first copied into an mbox file that the app owns.
      Opening a `.zip` archive, a `.mbox.gz` file or a Maildir folder needs
      Mbox Viewer 0.8.0 or later.
  - q: Which export route keeps the most information?
    a: >-
      Google Takeout keeps the most, because it writes the Gmail labels, the read state and the
      conversations into the messages. The other routes keep the messages and their attachments.
      Their folders are lost unless the files come from a Maildir, whose subfolders become labels,
      and their flags are lost in every case.
  - q: Does Mbox Viewer read Outlook .pst, .ost, .olm or .msg files?
    a: >-
      No. These are Outlook formats, and the app reads only standard message files. Save the
      messages as `.eml` files or go through Thunderbird, as the Outlook guides explain.
  - q: Why does almost every guide mention Thunderbird?
    a: >-
      Thunderbird is free, runs on macOS, Windows and Linux, and connects to most mail services over
      IMAP. It stores each folder as an mbox file, so it turns any IMAP account into files that Mbox
      Viewer opens.
  - q: Can Mbox Viewer connect to my mail account directly?
    a: >-
      No. The app never connects to a mail server. It works only on files that you exported to your
      computer, which is why every route on this page ends with a file or a folder.
  - q: Do I need to extract a Google Takeout zip?
    a: >-
      No. Mbox Viewer opens the `.zip` file directly and extracts the mbox file it holds into its
      own data folder. A `.tgz` archive from Takeout has to be extracted first.
  - q: Can I open exports from several services together?
    a: >-
      Yes. Each export becomes its own mailbox in the sidebar. You can search all the shared
      mailboxes at once through the MCP server, and you search each mailbox on its own in the app.
  - q: Does an export from these services contain my deleted messages?
    a: >-
      It depends on the service. Takeout includes the trash and spam when you export all mail. An
      IMAP copy through Thunderbird contains the folders you download, including the trash folder if
      you download it.
  - q: Where do the copies that Mbox Viewer makes go?
    a: >-
      They go to the `imports` folder of the app data folder, where each mailbox gets one `.mbox` file. Your
      original files stay where they are. **Remove from list** deletes the copy and the index.
---

Each mail client exports in its own way, and Mbox Viewer opens the most common results directly.
Find your client or service in the table below, follow the linked guide, and open the result with
the **Open** button or by dropping it onto the window. The app never connects to your account, so
every route ends with a file or a folder on your computer. This page describes Mbox Viewer
{{version}}. Mbox Viewer 0.8.0 or later opens `.zip` archives, `.mbox.gz` files and Maildir folders
directly, and an older version refuses them.

## Which route fits my mail client?

| Client or service | Recommended route | What you get | How Mbox Viewer opens it |
|---|---|---|---|
| Gmail | Google Takeout with Mail only ([guide](/docs/getting-started/export-from-gmail)) | A `.zip` that holds one `.mbox` file, or several parts for a large mailbox | Open the `.zip` directly, and select every part together |
| Thunderbird | Copy the folder file, or use the ImportExportTools NG add-on ([guide](/docs/getting-started/export-from-thunderbird)) | An mbox file without an extension, or a Maildir folder | Add `.mbox` to the copy, or open the Maildir folder |
| Apple Mail | **Mailbox › Export Mailbox** ([guide](/docs/getting-started/export-from-apple-mail)) | A `Name.mbox` package that holds a file named `mbox` | Drop the package onto the window |
| Outlook for Windows or Mac | The Thunderbird route, or `.eml` files from the new Outlook for Windows ([guide](/docs/getting-started/export-from-outlook)) | mbox files from Thunderbird, or `.eml` files | Open the mbox file, or the folder of `.eml` files |
| Outlook.com | Thunderbird over IMAP, or **Download** in Outlook on the web ([guide](/docs/getting-started/export-from-outlook-com)) | mbox files, or `.eml` files | Open the file or the folder |
| iCloud Mail | Apple Mail on a Mac, or Thunderbird ([guide](/docs/getting-started/export-from-icloud-mail)) | A `Name.mbox` package, or mbox files | Drop the package, or open the file |
| Proton Mail | The Proton Mail Export Tool ([guide](/docs/getting-started/export-from-proton-mail)) | A folder of `.eml` and `.json` files | Open the folder |
| Fastmail | The Fastmail mail export, or Thunderbird ([guide](/docs/getting-started/export-from-fastmail)) | A `.zip` per folder, or mbox files | Extract the zip and open the result, or open the mbox file |
| Yahoo Mail | Thunderbird over IMAP with ImportExportTools NG ([guide](/docs/getting-started/export-from-yahoo-mail)) | mbox files | Open the file |
| Microsoft 365 and Exchange | Outlook `.eml` files, or Thunderbird ([guide](/docs/getting-started/export-from-exchange-or-zimbra)) | `.eml` files, or mbox files | Open the folder or the file |
| Zimbra | **Preferences › Import/Export** in the web client ([guide](/docs/getting-started/export-from-exchange-or-zimbra)) | A `.tgz` archive of `.eml` files | Extract the archive and open the folder |
| A mail server or a sync tool | Copy the Maildir folder ([guide](/docs/getting-started/open-eml-files-and-folders)) | A folder with `cur` and `new` subfolders | Open the folder |

## Which file types does Mbox Viewer accept?

| What you open | What Mbox Viewer does |
|---|---|
| `.mbox` or `.mbx` file | Indexes the file where it is, read-only |
| `.mbox.gz` or `.mbx.gz` file | Decompresses it into an mbox copy, then indexes the copy |
| `.zip` archive | Lists the `.mbox` and `.mbox.gz` files inside, copies each of them into its own mailbox, then indexes the copies |
| `.eml` or `.emlx` file, or several `.eml` files | Imports the messages into an mbox copy |
| Folder of `.eml` or `.emlx` files | Imports every mail file of the folder and its subfolders |
| Maildir folder, with `cur` or `new` inside | Imports every message and turns each subfolder into a label |
| Apple Mail `Name.mbox` package | Opens the `mbox` file inside |

The details of each import are in [Open your first mbox](/docs/getting-started/open-your-first-mbox)
and [Open .eml files, folders and Maildir](/docs/getting-started/open-eml-files-and-folders).

## Why does the Thunderbird route come back so often?

Many services have no export button that writes standard files. Thunderbird fills that gap. It is a
free mail client for macOS, Windows and Linux that connects to most services over IMAP and stores
each folder as an mbox file. The route has three steps:

1. Add the account to Thunderbird and let it download the folders you want.
2. Export each folder with the ImportExportTools NG add-on, or copy the folder file out of the
   Thunderbird profile.
3. Open the mbox file in Mbox Viewer.

[Export from Thunderbird](/docs/getting-started/export-from-thunderbird) gives each step. Once
the export is done, you can remove the account from Thunderbird.

## Which formats stay out of reach?

Mbox Viewer reads standard message files only. It does not open these formats:

| Format | Produced by | What to do instead |
|---|---|---|
| `.pst` and `.ost` | Outlook for Windows | Use the Thunderbird route, or save the messages as `.eml` files |
| `.olm` | Outlook for Mac | Use the Thunderbird route |
| `.msg` | Classic Outlook for Windows | Use the Thunderbird route, or download the message as `.eml` from Outlook on the web |
| `.tgz` and `.tar.gz` | Takeout, Zimbra | Extract the archive, then open the `.mbox` file or the folder |

> Note: Mail services change their menus from time to time. Each guide links the help page of the
> vendor, which has the current menu path.
