---
title: Export from Outlook.com
description: Export Outlook.com or Hotmail mail through Thunderbird over IMAP, or download single messages as .eml files, then open them in Mbox Viewer.
section: getting-started
order: 6.2
updated: 2026-12-03
published: 2026-12-03
related:
  - getting-started/choose-your-export-path
  - getting-started/export-from-outlook
  - getting-started/export-from-thunderbird
  - getting-started/open-eml-files-and-folders
  - getting-started/open-your-first-mbox
faq:
  - q: Does Outlook.com have an export to mbox?
    a: >-
      No. Microsoft's own export of an Outlook.com mailbox writes a `.pst` file through desktop
      Outlook, and Mbox Viewer does not read `.pst` files. Thunderbird over IMAP gives mbox files
      instead.
  - q: Do I need to turn on IMAP in Outlook.com?
    a: >-
      Yes. Microsoft states that POP and IMAP access is off by default. Turn on **Let devices and
      apps use IMAP** under **Settings › Mail › Forwarding and IMAP**, then save.
  - q: Which password does Thunderbird ask for?
    a: >-
      None of its own. Outlook.com requires modern authentication (OAuth2), so Thunderbird opens a
      Microsoft sign-in window where you sign in as on the web.
  - q: Does this work for Hotmail and Live addresses?
    a: >-
      Yes. Hotmail, Live and MSN addresses are Outlook.com accounts, and the same IMAP server serves
      them.
  - q: Can I download one message from Outlook on the web?
    a: >-
      Yes. Select the message, click **More actions**, then **Download**, and choose the EML format.
      The browser saves the file in its download folder, which is usually Downloads.
  - q: How long does the Thunderbird download take?
    a: >-
      It depends on the size of the mailbox and on your connection. Thunderbird shows its progress at
      the bottom of the window. Wait until every folder you want has finished before you export.
  - q: Are my Outlook.com folders kept?
    a: >-
      Yes. Thunderbird keeps one mbox file per folder, and each file you open
      becomes one mailbox in the Mbox Viewer sidebar.
  - q: Can I remove the account from Thunderbird afterwards?
    a: >-
      Yes. Once the mbox files are exported and open in Mbox Viewer, removing the account from
      Thunderbird does not change them. Removing an account does not delete the mail on the server.
  - q: Does Mbox Viewer connect to Outlook.com?
    a: >-
      No. The app never connects to a mail server. Thunderbird does the download, and Mbox Viewer
      reads the files on your disk.
---

Outlook.com has no export to a standard file format. For a whole mailbox, turn on IMAP in
Outlook.com, add the account to Thunderbird and export each folder as an mbox file with the
ImportExportTools NG add-on. For a few messages, download them from Outlook on the web as `.eml`
files and open the folder that holds them. The same routes work for Hotmail and Live addresses.
This guide describes Mbox Viewer {{version}}.

## Which route should I take?

| Need | Route | Result |
|---|---|---|
| The whole mailbox or whole folders | Thunderbird over IMAP | One mbox file per folder |
| A handful of messages | **Download** in Outlook on the web | One `.eml` file per message |
| Messages already open in the new Outlook for Windows | **Save as** in the new Outlook | One file per message: Microsoft names no format, so check that it ends in `.eml` |

Microsoft's own route,
[Export your Outlook.com mailbox](https://support.microsoft.com/en-US/Outlook/export-your-outlook-com-mailbox),
writes a `.pst` file through desktop Outlook. Mbox Viewer does not read `.pst` files, so this
guide does not use it.

## How do I export the whole mailbox through Thunderbird?

1. In Outlook.com, open **Settings › Mail › Forwarding and IMAP**. Under **POP and IMAP**, turn on
   **Let devices and apps use IMAP**, then click **Save**. Microsoft documents these steps and the
   server settings on its
   [Outlook.com server settings page](https://support.microsoft.com/en-us/office/pop-imap-and-smtp-settings-for-outlook-com-d088b986-291d-42b8-9564-9c414e2aa040).
2. Install Thunderbird and add the account with your Outlook.com address. Thunderbird finds the
   server and opens a Microsoft sign-in window, because Outlook.com requires modern authentication.
3. Turn on **Keep messages for this account on this computer** in the **Synchronization &
   Storage** settings of the account, and wait until Thunderbird has downloaded the folders.
4. Install the [ImportExportTools NG](https://github.com/thunderbird/import-export-tools-ng)
   add-on. Right-click a folder, open **ImportExportTools NG**, then choose
   **Folder Export (mbox)** and **As mbox File**.
5. Open the exported file in Mbox Viewer. If its name has no extension, add `.mbox` first.

If you prefer not to install the add-on, quit Thunderbird and copy the folder files out of the
profile, as [Export from Thunderbird](/docs/getting-started/export-from-thunderbird) explains.

If the sign-in fails, the [Thunderbird support site](https://support.mozilla.org/products/thunderbird)
has the current account setup steps.

| Server setting | Value given by Microsoft |
|---|---|
| IMAP server | `outlook.office365.com` |
| Port | 993 |
| Encryption | SSL/TLS |
| Authentication | OAuth2 (modern authentication) |

## How do I download single messages from Outlook on the web?

1. Open the message in Outlook on the web.
2. Click **More actions**, then **Download**. A right-click on the message in the list offers
   **Download** too.
3. Choose the EML format when Outlook offers the choice. Microsoft notes that the message can be
   saved as EML or MSG, and Mbox Viewer reads only EML.
4. Move the downloaded files into one folder and drop that folder onto the Mbox Viewer window.

The steps come from the Outlook on the web tab of Microsoft's
[Save a message as a file](https://support.microsoft.com/en-us/office/save-a-message-as-a-file-4821bcd4-7687-4d6d-a486-b89a291a56e2)
page. Mbox Viewer imports every `.eml` file of the folder into one
mailbox, as described in [Open .eml files, folders and Maildir](/docs/getting-started/open-eml-files-and-folders).

## What do I get in Mbox Viewer?

Each mbox file from Thunderbird becomes one mailbox named after the file. A folder of `.eml` files
becomes one mailbox named after the folder. The messages keep their headers, bodies and
attachments. Outlook.com categories and flags are not part of the messages, so classify them again
with [tags](/docs/sort-and-classify/tags) if you need them.
