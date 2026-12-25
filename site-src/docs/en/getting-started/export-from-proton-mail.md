---
title: Export from Proton Mail
description: Export Proton Mail with the official Proton Mail Export Tool, which writes .eml files that Mbox Viewer opens as a folder, or through Bridge and Thunderbird.
section: getting-started
order: 6.4
updated: 2026-12-03
published: 2026-12-03
related:
  - getting-started/choose-your-export-path
  - getting-started/open-eml-files-and-folders
  - getting-started/export-from-thunderbird
  - getting-started/where-your-data-lives
faq:
  - q: Does Proton Mail export to a format Mbox Viewer can read?
    a: >-
      Yes. The Proton Mail Export Tool saves every email as an `.eml` file with a `.json` file of
      metadata next to it. Mbox Viewer opens the folder and imports every `.eml` file.
  - q: Can every Proton user run the Export Tool?
    a: >-
      Yes. Proton says the tool is available for everyone, and its page does not mention a plan or a
      price. It runs on Windows, macOS and Linux.
  - q: What happens to the .json files?
    a: >-
      Mbox Viewer skips them. It imports only the files whose name ends in `.eml` or `.emlx`, so the
      metadata files stay on disk and do not appear as messages.
  - q: Are my Proton labels and folders kept?
    a: >-
      No. The `.eml` files hold the messages themselves, and Mbox Viewer does not read the `.json`
      metadata files next to them. Every message of the export lands in one mailbox, where you can
      classify the messages again with tags and folders.
  - q: Can I use Proton Mail Bridge instead?
    a: >-
      Yes, if you have a paid plan. Bridge lets Thunderbird read the account over IMAP on your computer, and
      Thunderbird then exports the folders as mbox files. Proton says Bridge is available only with a
      paid plan that includes Proton Mail.
  - q: Are the exported messages encrypted?
    a: >-
      No. The export holds your messages in clear text on your disk. Keep the folder in a place that
      is not synced to a shared folder, and delete it once you no longer need it.
  - q: Can I pause an export?
    a: >-
      No. Proton notes that an export cannot be paused and resumed. Start it when the computer can
      stay on until the tool shows that the export is finished.
  - q: What happens when I export again later?
    a: >-
      A new export writes a new folder. Open it as a new mailbox, or replace the old folder at the
      same path and choose **Reindex**. Tags stay on the messages that are still there, because they
      are tied to the Message-ID.
  - q: Does Mbox Viewer connect to Proton?
    a: >-
      No. The app never connects to a mail server. The Export Tool or Bridge does the download, and
      Mbox Viewer reads the files on your disk.
---

Proton Mail offers an official export tool that saves every email as an `.eml` file, and Mbox
Viewer opens that folder directly. Run the Proton Mail Export Tool, choose the backup, wait for the
export to finish, then drop the folder it wrote onto the Mbox Viewer window. On a paid plan,
Proton Mail Bridge with Thunderbird is a second route that gives mbox files. This guide describes Mbox Viewer {{version}}.

## How do I export with the Proton Mail Export Tool?

Proton describes the tool on its
[Proton Mail Export Tool support page](https://proton.me/support/proton-mail-export-tool). The tool
runs in a terminal window:

1. Download the tool for your system from that page and extract the archive.
2. Launch the `proton-mail-export-cli` file.
3. Sign in with your user name, your password and your two-factor code or mailbox password if you
   use one.
4. Choose the backup, then keep the default location or enter another path.
5. Wait for the message that the export is finished.

By default, the tool creates a folder named after your Proton Mail user name in the folder where
you downloaded it. The folder holds the `.eml` files and their `.json` metadata files.

## How do I open the export in Mbox Viewer?

1. Drop the export folder onto the Mbox Viewer window, or choose **File › Open Folder…**
   (`⌘⇧O` on macOS, `Ctrl+Shift+O` on Windows).
2. Wait for the import and the indexing to finish.

Mbox Viewer walks through the folder and its subfolders. It imports every `.eml` file and skips the
`.json` files. The mailbox is named after the folder. The rules of the import, including the limit
of 500,000 mail files per folder, are in
[Open .eml files, folders and Maildir](/docs/getting-started/open-eml-files-and-folders).

> Warning: The export holds your mail unencrypted. Keep it out of shared or synced folders, and
> delete it when you no longer need it. The imported copy that Mbox Viewer keeps sits in the
> [app data folder](/docs/getting-started/where-your-data-lives).

## How do I export through Proton Mail Bridge and Thunderbird?

[Proton Mail Bridge](https://proton.me/mail/bridge) runs on your computer and lets a mail client
such as Thunderbird read your Proton account over IMAP. Proton says it is available only with a
paid plan that includes Proton Mail.

1. Install Bridge and sign in to your Proton account in it.
2. Add the account to Thunderbird with the password shown in the **Mailbox details** of Bridge.
   Do not use your Proton password there. Proton gives the steps in its
   [Bridge Thunderbird setup guide](https://proton.me/support/protonmail-bridge-clients-windows-thunderbird),
   including the certificate exception that Thunderbird asks you to confirm.
3. Turn on **Keep messages for this account on this computer** in the **Synchronization &
   Storage** settings of the account, and wait until the folders are downloaded.
4. Export each folder with the [ImportExportTools NG](https://github.com/thunderbird/import-export-tools-ng)
   add-on. Right-click the folder, open **ImportExportTools NG**, then choose
   **Folder Export (mbox)** and **As mbox File**.
5. Open the mbox file in Mbox Viewer. If its name has no extension, add `.mbox` first.

This route gives one mailbox per exported folder.

## What do I get in Mbox Viewer?

| Element | Export Tool | Bridge and Thunderbird |
|---|---|---|
| Messages and attachments | Every message, with its attachments | Every downloaded message, with its attachments |
| Mailboxes | One mailbox for the whole export | One mailbox per exported folder |
| Proton folders | Not read | Kept as separate mailboxes |
| Read state and stars | Not read | Not read |
