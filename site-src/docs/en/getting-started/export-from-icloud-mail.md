---
title: Export from iCloud Mail
description: Export iCloud Mail with Apple Mail on a Mac or with Thunderbird over IMAP, then open the mbox files in Mbox Viewer on macOS, Windows or Linux.
section: getting-started
order: 6.3
updated: 2026-12-03
published: 2026-12-03
related:
  - getting-started/choose-your-export-path
  - getting-started/export-from-apple-mail
  - getting-started/export-from-thunderbird
  - getting-started/open-eml-files-and-folders
faq:
  - q: Can I export iCloud Mail from iCloud.com?
    a: >-
      No. Apple's help pages describe no export of a whole mailbox from iCloud.com. Use Apple Mail on
      a Mac, or Thunderbird on macOS, Windows or Linux.
  - q: What is the easiest route on a Mac?
    a: >-
      Apple Mail. Select the iCloud mailbox in the Mail sidebar, choose **Mailbox › Export
      Mailbox** and drop the exported `Name.mbox` package onto the Mbox Viewer window.
  - q: How do I export iCloud Mail on Windows or Linux?
    a: >-
      Add the iCloud account to Thunderbird over IMAP with an app-specific password, let it
      download the folders and export them as mbox files with the ImportExportTools NG add-on.
  - q: Why does Thunderbird refuse my Apple Account password?
    a: >-
      iCloud Mail requires an app-specific password for other mail apps. Apple explains how to
      create one, and Thunderbird takes it in place of your usual password.
  - q: Does Apple's data copy include my mail?
    a: >-
      Yes. Apple's page on getting a copy of your data lists email among the iCloud data and says
      that mail comes in formats such as `.eml`. Mbox Viewer opens a folder of `.eml` files, so that
      copy works too.
  - q: Can I export several iCloud mailboxes at once from Apple Mail?
    a: >-
      Yes. Apple Mail exports every mailbox you select into its own `.mbox` package. Open each
      package in Mbox Viewer, and each one becomes a mailbox.
  - q: Are my iCloud folders kept?
    a: >-
      Yes. Each exported mailbox or each Thunderbird folder becomes one
      mailbox in the Mbox Viewer sidebar.
  - q: Does exporting delete anything from iCloud?
    a: >-
      No. Apple Mail and Thunderbird write a copy and leave the mail on the server. Mbox Viewer reads
      the copy and never connects to iCloud.
  - q: Can I compress the exported file to save space?
    a: >-
      Yes. A copy of the `mbox` file compressed with gzip and named `Name.mbox.gz` opens directly.
      Mbox Viewer decompresses it into its own data folder before it indexes it.
---

Apple's help pages describe no export of a whole mailbox from iCloud.com. On a Mac, Apple Mail exports an iCloud mailbox
with **Mailbox › Export Mailbox**, and Mbox Viewer opens the exported package directly. On Windows
or Linux, add the iCloud account to Thunderbird over IMAP with an app-specific password and export
its folders as mbox files. Both routes keep every message and its attachments. This guide describes Mbox Viewer {{version}}.

## How do I export with Apple Mail on a Mac?

The iCloud account has to be set up in Mail first. Apple's
[Set up iCloud Mail on all your devices](https://support.apple.com/guide/icloud/mmdd8d1d47) has
the current steps. Then follow the steps that Apple gives in
[Import or export mailboxes in Mail on Mac](https://support.apple.com/guide/mail/import-or-export-mailboxes-mlhlp1030/mac):

1. In Mail, select one or more iCloud mailboxes in the sidebar.
2. Choose **Mailbox › Export Mailbox**.
3. Choose a folder or create a new one, then click **Choose**.

Mail writes one `.mbox` package per mailbox. A mailbox named Work gives a package named
`Work.mbox`. Drop the package onto the
Mbox Viewer window. The app opens the `mbox` file inside and names the mailbox after the package.
[Export from Apple Mail](/docs/getting-started/export-from-apple-mail) gives more detail on the
package.

## How do I export with Thunderbird on Windows or Linux?

1. Create an app-specific password for your Apple Account, as Apple explains in
   [iCloud Mail server settings for other email client apps](https://support.apple.com/en-us/102525).
2. Add the iCloud account to Thunderbird with your iCloud address and that password. If
   Thunderbird does not find the settings, enter the values from the table below.
3. Turn on **Keep messages for this account on this computer** in the **Synchronization &
   Storage** settings of the account, and wait until the folders are downloaded.
4. Install the [ImportExportTools NG](https://github.com/thunderbird/import-export-tools-ng)
   add-on. Right-click a folder, open **ImportExportTools NG**, then choose
   **Folder Export (mbox)** and **As mbox File**.
5. Open the exported file in Mbox Viewer. If its name has no extension, add `.mbox` first.

| Server setting | Value given by Apple |
|---|---|
| IMAP server | `imap.mail.me.com` |
| Port | 993 |
| SSL | Required |
| User name | The part of your address before the @. Apple suggests the full address if that fails. |
| Password | An app-specific password |

The same route works on a Mac if you prefer Thunderbird to Apple Mail.

## Can I use Apple's copy of my data?

Apple lets you request a copy of the data tied to your Apple Account from its Data and Privacy
page. Apple's page
[Get a copy of the data associated with your Apple Account](https://support.apple.com/en-us/102208)
lists email among the iCloud data and says that mail comes in formats such as `.eml`. Once the
download is extracted, open the folder that holds the `.eml` files in Mbox Viewer. The app
imports every `.eml` file of the folder and its subfolders. Apple prepares the copy after a check
of your identity, and the download stays available for 14 days.

## What do I get in Mbox Viewer?

| Element | In Mbox Viewer |
|---|---|
| Messages and attachments | Every message of the exported mailbox, with its attachments |
| Mailboxes | One mailbox per exported package or per Thunderbird folder |
| Flags and colors set in Mail | Not read. Use [tags](/docs/sort-and-classify/tags) instead |
| Labels | None, because iCloud has folders rather than labels |
