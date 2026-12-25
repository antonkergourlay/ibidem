---
title: Export from Microsoft 365, Exchange or Zimbra
description: Get work mail out of Microsoft 365, Exchange or Zimbra as .eml or mbox files, through Outlook, Thunderbird or the Zimbra web client, and open it in Mbox Viewer.
section: getting-started
order: 6.7
updated: 2026-12-03
published: 2026-12-03
related:
  - getting-started/choose-your-export-path
  - getting-started/export-from-outlook
  - getting-started/export-from-outlook-com
  - getting-started/open-eml-files-and-folders
  - getting-started/export-from-thunderbird
faq:
  - q: Can I export my Microsoft 365 mailbox to mbox?
    a: >-
      Yes, through Thunderbird when your organization allows IMAP. Add the account to Thunderbird,
      let it download the folders and export each one as an mbox file with ImportExportTools NG.
  - q: What if my organization blocks IMAP?
    a: >-
      Download the messages you need as `.eml` files from Outlook on the web. For a full mailbox,
      ask your administrator, who decides which access is allowed.
  - q: My administrator gave me a .pst file. Can Mbox Viewer open it?
    a: >-
      No. Mbox Viewer does not read `.pst` files. Ask for the messages as `.eml` files, or open the
      `.pst` file in classic Outlook and follow the routes of the Outlook guide.
  - q: What does the Zimbra export contain?
    a: >-
      A `.tgz` archive in which each email is an `.eml` file. Contacts are `.vcf` files and
      calendars are `.appt.meta` files, which Mbox Viewer skips.
  - q: Can Mbox Viewer open the Zimbra .tgz file directly?
    a: >-
      No. Mbox Viewer opens `.zip` archives and `.gz` files that hold one mbox file, not a `.tgz`
      archive of many files. Extract the archive first, then open the folder.
  - q: How do I extract a .tgz file?
    a: >-
      On macOS, double-click it in Finder. On Windows 10 and 11, run `tar -xzf` followed by the file
      name in Command Prompt, which writes the files into the current folder.
  - q: Are the Zimbra folders kept?
    a: >-
      Not as labels. A folder of `.eml` files becomes one mailbox. Open a subfolder of the extracted
      archive on its own when you want one mailbox per Zimbra folder.
  - q: Is it allowed to export my work mail?
    a: >-
      Check the rules of your organization first. Work mail often falls under retention and privacy
      policies, and an export copies it out of the systems your organization controls.
---

Work mail on Microsoft 365, Exchange or Zimbra stays on the server of your organization, and Mbox
Viewer needs it as files. On Microsoft 365 and Exchange, download messages as `.eml` files from
Outlook on the web, or export whole folders through Thunderbird when IMAP is allowed. On Zimbra,
the web client exports the account as a `.tgz` archive of `.eml` files. Extract it and open the
folder. This guide describes Mbox Viewer {{version}}.

> Warning: Work mail is often covered by retention and privacy policies. Check what your
> organization allows before you copy it to your computer.

## How do I export from Microsoft 365 or Exchange?

| Route | When to use it | Result |
|---|---|---|
| **More actions › Download** in Outlook on the web | A few messages | One `.eml` file per message |
| **More actions › Save as** in the new Outlook for Windows | A few messages | One file per message: Microsoft names no format, so check that it ends in `.eml` |
| Thunderbird over IMAP | Whole folders, when IMAP is allowed | One mbox file per folder |

Microsoft gives the save steps for each Outlook in
[Save a message as a file](https://support.microsoft.com/en-us/office/save-a-message-as-a-file-4821bcd4-7687-4d6d-a486-b89a291a56e2).
Choose EML when Outlook offers a choice of format, because Mbox Viewer does not read `.msg` files.
Put the saved files in one folder and drop it onto the Mbox Viewer window.
[Export from Outlook for Windows and Mac](/docs/getting-started/export-from-outlook) gives the
details for each Outlook.

## How do I use Thunderbird with Microsoft 365?

1. Ask your administrator whether IMAP is allowed for your mailbox. An organization can turn it
   off.
2. Add the account to Thunderbird with your work address. For Microsoft 365, Thunderbird opens the
   Microsoft sign-in window of your organization. For an Exchange server in your organization, ask
   the administrator for the IMAP server name.
3. Turn on **Keep messages for this account on this computer** in the **Synchronization &
   Storage** settings of the account, and wait until the folders are downloaded.
4. Install the [ImportExportTools NG](https://github.com/thunderbird/import-export-tools-ng)
   add-on. Right-click a folder, open **ImportExportTools NG**, then choose
   **Folder Export (mbox)** and **As mbox File**.
5. Open the exported file in Mbox Viewer. If its name has no extension, add `.mbox` first.

The [Thunderbird support site](https://support.mozilla.org/products/thunderbird) has the current
account setup steps.

## How do I export from Zimbra?

The Zextras community guide
[How to Import/Export Account Data in Zimbra](https://community.zextras.com/how-to-import-export-account-data-in-zimbra/)
describes the export of the web client:

1. Sign in to the Zimbra web client and open the **Preferences** tab.
2. Select **Import / Export** in the left pane.
3. Under **Export**, set the type to **Account**.
4. Pick the folder to export in the **Source** field.
5. Optional: open **Advanced settings** to filter by type of data, date range or search query.
6. Click **Export**.

The browser downloads a `.tgz` file. In it, each email is an `.eml` file, each contact a `.vcf`
file and each calendar an `.appt.meta` file. The menus can differ with the Zimbra edition that
your organization runs, and its help pages have the current labels.

## How do I open the Zimbra archive in Mbox Viewer?

1. Extract the `.tgz` file into an empty folder. On macOS, double-click it in Finder. On Windows
   10 and 11, open Command Prompt in an empty folder and run `tar -xzf` followed by the path of
   the file.
2. Drop the extracted folder onto the Mbox Viewer window, or choose **File › Open Folder…**.

Mbox Viewer imports every `.eml` file of the folder and its subfolders into one mailbox named after
the folder. It skips the contacts, the calendars and every file with another extension. To get one
mailbox per Zimbra folder, open each subfolder of the extracted archive on its own. The rules of
the import are in [Open .eml files, folders and Maildir](/docs/getting-started/open-eml-files-and-folders).

## What do I get in Mbox Viewer?

| Element | In Mbox Viewer |
|---|---|
| Messages and attachments | Every exported message, with its attachments |
| Folders of the server | One mailbox per mbox file or per folder you open |
| Categories, flags and Zimbra tags | Not read. Use [tags](/docs/sort-and-classify/tags) instead |
| Contacts and calendars | Skipped |
