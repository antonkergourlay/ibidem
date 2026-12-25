---
title: Export from Fastmail
description: Export a Fastmail folder with its mail export under Settings › Migration, or a whole account through Thunderbird, then open the result in Mbox Viewer.
section: getting-started
order: 6.5
updated: 2026-12-03
published: 2026-12-03
related:
  - getting-started/choose-your-export-path
  - getting-started/export-from-thunderbird
  - getting-started/open-eml-files-and-folders
  - getting-started/open-your-first-mbox
faq:
  - q: Does Fastmail have an export feature?
    a: >-
      Yes. Fastmail exports mail with **New mail export** on the **Export** tab of **Settings ›
      Migration**. You download the result as a `.zip` file.
  - q: Can Fastmail export every folder at once?
    a: >-
      No. Fastmail exports one folder at a time, so you repeat the export for each folder. A folder
      that holds only subfolders fails, and its subfolders have to be exported one by one.
  - q: Is there a size limit on a Fastmail export?
    a: >-
      Yes. Fastmail limits an export to 4 GB at a time. Pick a shorter date range when a folder is
      larger, or use the Thunderbird route.
  - q: Can Mbox Viewer open the Fastmail zip directly?
    a: >-
      Only when the zip holds `.mbox` files. Mbox Viewer opens a `.zip` that contains `.mbox` or
      `.mbox.gz` files. For any other content, extract the zip and open the folder or the files it
      holds.
  - q: Which password does Thunderbird need for Fastmail?
    a: >-
      An app password. Fastmail states that third-party apps cannot use your regular Fastmail
      password, so create an app password in the Fastmail settings first.
  - q: Which route is faster for a large account?
    a: >-
      Thunderbird. It downloads every folder of the account in one go, while the Fastmail export
      works folder by folder and stops at 4 GB per export.
  - q: Are Fastmail folders kept?
    a: >-
      Yes. Each exported folder, or each Thunderbird folder, becomes one
      mailbox in the Mbox Viewer sidebar.
  - q: Does Mbox Viewer connect to Fastmail?
    a: >-
      No. The app never connects to a mail server. Fastmail or Thunderbird does the download, and
      Mbox Viewer reads the files on your disk.
---

Fastmail exports mail folder by folder from **Settings › Migration**, and you download each export
as a `.zip` file. Extract the zip and open what it holds in Mbox Viewer. For a whole account,
Thunderbird over IMAP is quicker. It downloads every folder, and the ImportExportTools NG add-on
exports each one as an mbox file. This guide describes Mbox Viewer {{version}}.

## How do I use the Fastmail export?

Fastmail describes its export in
[Download all your data](https://www.fastmail.help/hc/en-us/articles/360060590573-Download-all-your-data):

1. Go to **Settings › Migration** and select the **Export** tab.
2. Select **New mail export**.
3. Choose the folder and the date range on the screen.
4. When the export is ready, download the `.zip` file.

Fastmail sets these rules:

- An export covers one folder. Repeat the steps for each folder you want.
- A folder that holds only subfolders fails to export. Export its subfolders one by one.
- An export is limited to 4 GB.

## How do I open the Fastmail zip in Mbox Viewer?

Fastmail's page does not name the format of the messages inside the zip. Open the zip in Finder or
File Explorer to see what it holds:

| The zip holds | What to do |
|---|---|
| `.mbox` files | Open the `.zip` directly in Mbox Viewer, which opens each `.mbox` file inside as a mailbox |
| `.eml` files | Extract the zip and drop the extracted folder onto the Mbox Viewer window |
| Another format | Use the Thunderbird route below |

A folder of `.eml` files becomes one mailbox named after the folder, as described in
[Open .eml files, folders and Maildir](/docs/getting-started/open-eml-files-and-folders).

## How do I export the whole account through Thunderbird?

1. Create an app password in the Fastmail settings. Fastmail states in
   [Server names and ports](https://www.fastmail.help/hc/en-us/articles/1500000278342-Server-names-and-ports)
   that third-party apps cannot use your regular password.
2. Add the account to Thunderbird with your Fastmail address and the app password. If Thunderbird
   does not find the settings, use the values from the table below.
3. Turn on **Keep messages for this account on this computer** in the **Synchronization &
   Storage** settings of the account, and wait until the folders are downloaded.
4. Install the [ImportExportTools NG](https://github.com/thunderbird/import-export-tools-ng)
   add-on. Right-click a folder, open **ImportExportTools NG**, then choose
   **Folder Export (mbox)** and **As mbox File**.
5. Open the exported file in Mbox Viewer. If its name has no extension, add `.mbox` first.

| Server setting | Value given by Fastmail |
|---|---|
| IMAP server | `imap.fastmail.com` |
| Port | 993 |
| Encryption | SSL/TLS |
| Password | An app password |

[Export from Thunderbird](/docs/getting-started/export-from-thunderbird) explains how to copy the
folder files out of the profile instead of using the add-on.

## What do I get in Mbox Viewer?

Each exported folder becomes one mailbox with its messages and attachments. Fastmail flags and
colors are not part of the messages, so classify them again with
[tags](/docs/sort-and-classify/tags) and [virtual folders](/docs/sort-and-classify/virtual-folders).
