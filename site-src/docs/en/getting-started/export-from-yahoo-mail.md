---
title: Export from Yahoo Mail
description: Export Yahoo Mail through Thunderbird over IMAP with an app password and the ImportExportTools NG add-on, then open the mbox files in Mbox Viewer.
section: getting-started
order: 6.6
updated: 2026-12-03
published: 2026-12-03
related:
  - getting-started/choose-your-export-path
  - getting-started/export-from-thunderbird
  - getting-started/open-your-first-mbox
  - getting-started/export-from-outlook-com
faq:
  - q: Can I export Yahoo Mail to mbox?
    a: >-
      Yes. Thunderbird does the conversion. Add the Yahoo account to Thunderbird over IMAP, let it download the
      folders, then export each folder as an mbox file with the ImportExportTools NG add-on.
  - q: Which password does Thunderbird need for Yahoo?
    a: >-
      An app password. Yahoo's IMAP settings page asks for one, and you create it on the Yahoo
      Account Security page with **Create app password**.
  - q: What are the Yahoo IMAP settings?
    a: >-
      The server is `imap.mail.yahoo.com` on port 993 with SSL. Thunderbird usually finds these
      values on its own when you enter a Yahoo address.
  - q: What about Yahoo's own data download?
    a: >-
      Yahoo documents it in
      [View and manage data associated with your account](https://help.yahoo.com/kb/SLN28671.html):
      **Download My Data** in the privacy controls gives your information in JSON, and mail goes
      through a "Get my data" page. Yahoo does not state the format of the mail, so this guide
      relies on Thunderbird, which gives standard mbox files.
  - q: Are my Yahoo folders kept?
    a: >-
      Yes. Thunderbird keeps one file per Yahoo folder, and each file you open
      becomes one mailbox in the Mbox Viewer sidebar.
  - q: Do I need ImportExportTools NG?
    a: >-
      No. You can also quit Thunderbird and copy the folder files out of its profile. The add-on adds
      a menu command and saves you from looking for the profile.
  - q: Can I remove the account from Thunderbird afterwards?
    a: >-
      Yes. The exported mbox files do not depend on Thunderbird. Removing the account from
      Thunderbird does not delete the mail on the Yahoo server.
  - q: Does Mbox Viewer connect to Yahoo?
    a: >-
      No. The app never connects to a mail server. Thunderbird does the download, and Mbox Viewer
      reads the files on your disk.
---

The Yahoo help pages describe no export of a mailbox to a standard mail file, so the dependable
route goes through Thunderbird.
Create a Yahoo app password, add the account to Thunderbird over IMAP, let it download the folders
and export each folder as an mbox file with the ImportExportTools NG add-on. Then open the mbox
files in Mbox Viewer. This guide describes Mbox Viewer {{version}}.

## How do I export Yahoo Mail through Thunderbird?

1. Sign in to the Yahoo Account Security page. Under **External connections**, select **Create app
   password**, enter a name such as Thunderbird and select **Generate password**. Yahoo describes
   these steps in
   [Generate and manage 3rd-party app passwords](https://help.yahoo.com/kb/SLN15241.html).
2. Add the account to Thunderbird with your Yahoo address and the app password. If Thunderbird does
   not find the settings, enter the values from the table below.
3. Turn on **Keep messages for this account on this computer** in the **Synchronization &
   Storage** settings of the account, and wait until the folders are downloaded.
4. Install the [ImportExportTools NG](https://github.com/thunderbird/import-export-tools-ng)
   add-on. Right-click a folder, open **ImportExportTools NG**, then choose
   **Folder Export (mbox)** and **As mbox File**. To keep the subfolders, choose
   **Structured With Subfolders** instead.
5. Open the exported file in Mbox Viewer. If its name has no extension, add `.mbox` first.

| Server setting | Value given by Yahoo |
|---|---|
| IMAP server | `imap.mail.yahoo.com` |
| Port | 993 |
| SSL | Required |
| Password | An app password |

The values come from Yahoo's
[IMAP server settings for Yahoo Mail](https://help.yahoo.com/kb/SLN4075.html).
[Export from Thunderbird](/docs/getting-started/export-from-thunderbird) explains how to copy the
folder files out of the profile instead of using the add-on.

## What about Yahoo's data download?

Yahoo describes it in
[View and manage data associated with your account](https://help.yahoo.com/kb/SLN28671.html). In
the **Manage Your Information** section of your privacy controls, **Download and view your data**
leads to **Download My Data**, where you choose the products and request the download. Yahoo says
that the information comes formatted in JSON, that the download can take up to 30 days to be ready
and that it stays available for 30 days. For mail, the page points to a "Get my data" page and
does not state the format of the messages, so this guide does not rely on it. If you have such a
download, open it and check its content. An `.mbox` file opens directly, and a folder of `.eml`
files opens as a folder.

## What do I get in Mbox Viewer?

Each exported folder becomes one mailbox named after its file, with every message and its
attachments. Yahoo stars and read states are not read from the files, so mark important messages
again with [tags](/docs/sort-and-classify/tags).
