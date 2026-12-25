---
title: Export from Outlook for Windows and Mac
description: Save Outlook messages as .eml files from the new Outlook or Outlook on the web, or export a whole account through Thunderbird, then open them in Mbox Viewer.
section: getting-started
order: 6.1
updated: 2026-12-03
published: 2026-12-03
related:
  - getting-started/choose-your-export-path
  - getting-started/export-from-outlook-com
  - getting-started/export-from-exchange-or-zimbra
  - getting-started/export-from-thunderbird
  - getting-started/open-eml-files-and-folders
faq:
  - q: Can Mbox Viewer open a .pst file?
    a: >-
      No. A `.pst` file is a database in a format of its own to Outlook, not a series of standard
      messages, so reading it would mean reimplementing that format. Save the messages as `.eml`
      files or use the Thunderbird route instead.
  - q: Can Mbox Viewer open .msg files?
    a: >-
      No. A `.msg` file is an Outlook format. Download the message as an `.eml` file from Outlook on
      the web, or use the Thunderbird route for whole folders.
  - q: Which Outlook gives .eml files?
    a: >-
      Outlook on the web is the one that Microsoft documents: its **Download** command saves a
      message as `.eml` or `.msg`. Microsoft's page for the new Outlook for Windows shows a
      **Save as** command without naming the format, and it has no section for Outlook for Mac.
      Thunderbird gives mbox files for every account it reads from a server.
  - q: How do I export a whole Outlook account?
    a: >-
      Add the account to Thunderbird, let it download the folders and export each folder as an mbox
      file. This works for any account that Outlook reads from a server, such as Outlook.com,
      Microsoft 365 or an IMAP account.
  - q: What about an old .pst archive with mail that is no longer on any server?
    a: >-
      Open the `.pst` file in classic Outlook, then move its messages to an account that Thunderbird
      can read over IMAP, or save them as `.eml` files from the new Outlook. Mbox Viewer cannot read
      the `.pst` file itself.
  - q: Does Outlook for Mac export to mbox?
    a: >-
      No. Microsoft documents only the `.olm` format for exports from legacy Outlook for Mac, and
      Mbox Viewer does not read it. Add the account to Thunderbird and export its folders as mbox
      files instead.
  - q: Are Outlook categories and flags kept?
    a: >-
      No. An `.eml` file holds the message as it was sent, without the categories, the flags or the
      folder it was in. Use tags and virtual folders in Mbox Viewer to classify the messages again.
  - q: Do attachments come with the saved messages?
    a: >-
      Yes. An `.eml` file holds the whole message with its attachments. Mbox Viewer lists them in the
      reading pane and indexes the text of documents such as PDF and Word files.
  - q: Do I need Outlook installed to read the files afterwards?
    a: >-
      No. Once the messages are `.eml` or mbox files, Mbox Viewer reads them without Outlook, on
      macOS, Windows or Linux.
---

Mbox Viewer reads `.eml` files and mbox files, not the `.pst`, `.ost`, `.olm` or `.msg` files of
Outlook. For a few messages, save them as `.eml` files, put them in one folder and open that
folder. For a whole account, add it to Thunderbird and export each folder as an mbox file. The
route depends on the Outlook you use. This guide describes Mbox Viewer {{version}}.

## Which Outlook do I have?

| Outlook | How it saves a message | Route for Mbox Viewer |
|---|---|---|
| New Outlook for Windows | **More actions › Save as** (Microsoft names no format) | Save the messages as `.eml` files if offered, or use the Thunderbird route |
| Classic Outlook for Windows | **File › Save As** in an open message | Use the Thunderbird route |
| Outlook for Mac | No `.eml` export documented by Microsoft | Use the Thunderbird route |
| Outlook on the web | **More actions › Download**, as `.eml` or `.msg` | See [Export from Outlook.com](/docs/getting-started/export-from-outlook-com) |

Microsoft explains the new Outlook, classic Outlook and Outlook on the web in
[Save a message as a file](https://support.microsoft.com/en-us/office/save-a-message-as-a-file-4821bcd4-7687-4d6d-a486-b89a291a56e2).
That page has the current menu paths. It has no section for Outlook for Mac.

## How do I save messages from the new Outlook for Windows?

1. Select the message in the list.
2. Click **More actions** (the three dots next to **Reply**, **Reply all** and **Forward**), then
   **Save as**. A right-click on the message in the list offers **Save as** too.
3. If Outlook offers a choice of format, choose EML. Microsoft's page does not name the format
   that **Save as** writes, so check that the saved file ends in `.eml`.
4. Pick a folder such as `Documents/Outlook export` and save.

Repeat these steps for each message and save every file into the same folder. Then drop the folder onto the Mbox Viewer
window, or choose **File › Open Folder…**. The app imports every `.eml` file of the folder into one
mailbox named after the folder. If the files end in `.msg`, use the Thunderbird route below.

## How do I get messages out of Outlook for Mac?

Use the Thunderbird route below. The only export format that Microsoft documents for Outlook for
Mac is `.olm`, in
[Export items to an archive file in Outlook for Mac](https://support.microsoft.com/office/281a62bf-cc42-46b1-9ad5-6bda80ca3106),
and Mbox Viewer does not read `.olm` files.

Third-party guides, such as the
[CodeTwo guide to saving emails as files](https://www.codetwo.com/kb/export-email-to-file/), say
that dragging messages from the Outlook for Mac list to a folder in Finder writes one `.eml` file
per message. Microsoft does not document this, and it may depend on the version of Outlook for Mac.
If it works on your Mac, drop that folder onto the Mbox Viewer window.

## What do I do with classic Outlook for Windows?

Classic Outlook saves a message as a `.msg` file when you drag it to a folder, and its
**File › Save As** command offers the Outlook message format, HTML and text. None of these is
`.eml`. Two routes work:

- Use the Thunderbird route below, which exports whole folders at once.
- Open the same account in the new Outlook for Windows and save the messages with the steps above,
  if it saves them as `.eml` files.

## How do I export a whole account through Thunderbird?

Thunderbird is a free mail client that stores each folder as an mbox file. It reads the account
from the server, so this route works for Outlook.com, Microsoft 365, Exchange with IMAP turned on,
and any IMAP account.

1. Install Thunderbird and add the account. Thunderbird finds the server settings for most
   providers. The [Thunderbird support site](https://support.mozilla.org/products/thunderbird) has
   the current account setup steps.
2. Let Thunderbird download the folders. Turn on **Keep messages for this account on this
   computer** in the **Synchronization & Storage** settings of the account, so that each folder
   holds every message.
3. Install the [ImportExportTools NG](https://github.com/thunderbird/import-export-tools-ng)
   add-on. Right-click a folder, open **ImportExportTools NG**, then choose
   **Folder Export (mbox)** and **As mbox File**.
4. Open the exported file in Mbox Viewer. If its name has no extension, add `.mbox` first.

[Export from Thunderbird](/docs/getting-started/export-from-thunderbird) covers the other ways to
get the mbox files, such as copying them out of the profile.

## Why doesn't Mbox Viewer read .pst files?

A `.pst` file is a database in a format of its own to Outlook, not a series of standard messages,
so reading it would mean reimplementing that format inside an app built around mbox files. The
routes above turn the same mail into `.eml` or mbox files, which keep every message and its
attachments.

## What does Mbox Viewer show from Outlook messages?

| Element | In Mbox Viewer |
|---|---|
| Headers, text and HTML body | Shown in the reading pane, with remote images blocked by default |
| Attachments | Listed in the reading pane and indexed for search |
| Conversations | Grouped from the `References` and `In-Reply-To` headers |
| Outlook folders | Lost in `.eml` files. A Thunderbird export gives one mailbox per folder |
| Categories and flags | Not kept |

Classify the messages again with [tags](/docs/sort-and-classify/tags) and
[virtual folders](/docs/sort-and-classify/virtual-folders).
