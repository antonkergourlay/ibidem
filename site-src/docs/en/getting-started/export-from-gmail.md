---
title: Export your mail from Gmail with Takeout
description: Export Gmail with Google Takeout and open the .zip directly in Mbox Viewer, split parts included, with labels, read status, stars and threads.
section: getting-started
order: 4
updated: 2026-12-03
related:
  - getting-started/choose-your-export-path
  - getting-started/open-your-first-mbox
  - search/operators
  - search/search-basics
  - sort-and-classify/virtual-folders
faq:
  - q: Does Google Takeout export Gmail as an mbox file?
    a: >-
      Yes. Takeout exports the Mail product as an `.mbox` file inside a `.zip` or `.tgz` archive.
      The file sits in the `Takeout/Mail/` folder of the archive.
  - q: Do I have to extract the Takeout zip?
    a: >-
      No. Mbox Viewer opens the `.zip` file directly. It finds the `.mbox` files inside, copies each
      of them into its data folder and indexes the copies. A `.tgz` archive has to be extracted
      first.
  - q: Google split my export into several zip files. What do I do?
    a: >-
      Select every zip file together in the open dialog, or drop them together onto the window.
      Mbox Viewer joins the mbox parts that share a base name into one mailbox, and it follows the
      order of their numbers. A part opened alone becomes a mailbox with a warning that asks for the other
      parts.
  - q: How much disk space does opening the zip need?
    a: >-
      It needs about the uncompressed size of the mbox file plus 5 percent on the disk of the app
      data folder. Mbox Viewer checks the free space before it extracts the file and refuses the import
      with a message that gives both sizes when it does not fit.
  - q: Are my Gmail labels kept in the export?
    a: >-
      Yes. Takeout writes the labels of each message into an `X-Gmail-Labels` header. Mbox Viewer
      lists them under **Labels** in the sidebar with their message counts, and you can search
      them with `label:`.
  - q: How long does Google take to prepare the export?
    a: >-
      Google decides the delay, which ranges from minutes for a small mailbox to hours or days for
      a large one. Google sends an email with the download link when the archive is ready.
  - q: Does the export include spam and trash?
    a: >-
      Yes, when you export all mail. Add `-in:spam -in:trash` to a search in Mbox Viewer to leave
      those messages out of the results.
  - q: Can I export only some labels?
    a: >-
      Yes. In Takeout, click **All Mail data included** under Mail and tick only the labels you
      want. The export then holds only the messages that carry those labels.
  - q: Does Mbox Viewer know which messages were unread or starred?
    a: >-
      Yes. Takeout exports these states as the labels Unread, Starred and Important. Search
      `is:unread`, `is:starred` or `is:important` to find them, and `is:read` for messages without
      the Unread label.
  - q: Does opening the export change anything in my Gmail account?
    a: >-
      No. Mbox Viewer works on the file on your computer and never connects to Gmail. Nothing you
      do in the app, such as tagging or filing messages, reaches your account.
  - q: Are conversations kept together?
    a: >-
      Yes. Takeout writes the Gmail thread identifier into each message. Mbox Viewer uses it to
      list the messages of a conversation below the open message.
  - q: My Gmail is in French. Do the system labels still work?
    a: >-
      Yes. The `is:` and `in:` operators recognise the English names and the French names of the
      system labels, such as "Boîte de réception" for the inbox or "Non lus" for unread messages.
---

Google Takeout exports your Gmail mail as an `.mbox` file inside a `.zip` archive. Go to
[takeout.google.com](https://takeout.google.com), select only **Mail**, create the export and
download the archive when Google emails you the link. Open the `.zip` file in Mbox Viewer as it is.
You do not need to extract it. The labels, the read state, the stars and the conversations come with it.
When Google splits a large export into several zip files, open them all together. Opening the
`.zip` file directly needs Mbox Viewer 0.8.0 or later, and this guide describes version
{{version}}.

## How do I create the export?

1. Open [takeout.google.com](https://takeout.google.com) and sign in to the Google account whose
   mail you want.
2. Click **Deselect all**, then tick **Mail**.
3. Optional: click **All Mail data included** and keep only the labels you want.
4. Click **Next step**.
5. Choose the delivery method, for example a download link sent by email, and choose to export
   once.
6. Pick **Zip files** as the file type, so that Mbox Viewer can open the archive directly. Pick the
   largest archive size offered, so that the mail is less likely to be split.
7. Click **Create export**.

Google prepares the archive in the background. A large mailbox can take hours or days. Google
sends an email when the archive is ready. Google's help page
[How to download your Google data](https://support.google.com/accounts/answer/3024190) says that the
archive expires in about 7 days and can be downloaded 5 times.

> Note: Takeout is a Google service, and Google can rename its buttons. The steps above match the
> Takeout page at the time of writing, and Google's help page has the current labels.

## How do I open the Takeout zip?

Open the `.zip` file like an mbox file. Click **Open**, press `⌘O` on macOS or `Ctrl+O` on
Windows, or drop the file onto the window. Mbox Viewer then works in this order:

1. It lists the `.mbox`, `.mbx`, `.mbox.gz` and `.mbx.gz` files in the archive, wherever they are.
   Takeout puts them in `Takeout/Mail/`. The other files of the archive are ignored.
2. When the archive holds several mbox files, it opens them one after the other, each as its own
   mailbox.
3. It checks that the disk of its data folder has room for the uncompressed file plus 5 percent.
4. It extracts the file as a stream into its own `imports` folder, so the archive is never loaded
   into memory.
5. It indexes the copy like any mbox file.

The mailbox takes the name of the mbox file without its extension. For an account in English, that
name is `All mail Including Spam and Trash`. When the archive holds several mbox files, the name of
the zip comes first and gives a name like
`takeout-20261203T101500Z-001: All mail Including Spam and Trash`. The exact
file names depend on the language of your Google account.

If you chose `.tgz` in Takeout, extract the archive first and open the `.mbox` file from the
`Takeout/Mail/` folder. Mbox Viewer reads `.zip` archives but cannot read `.tgz` ones.

> Warning: The export holds your whole mailbox in clear text. Keep the archive in a place that is
> not synced to a shared folder. The copy that Mbox Viewer extracts sits in the
> [app data folder](/docs/getting-started/where-your-data-lives).

## What if Google split the export into several zip files?

Google's help page says that archives larger than the size limit you chose are split into multiple
files. The page does not describe the file names. In the exports seen so far, the zip files are
named like `takeout-20261203T101500Z-001.zip` and `takeout-20261203T101500Z-002.zip`, and the
mailbox inside them is split to match into `All mail Including Spam and Trash-001.mbox`,
`All mail Including Spam and Trash-002.mbox` and so on.

1. Download every part into the same folder.
2. In Mbox Viewer, click **Open** and select all the zip files at once, or drop them onto the window
   together.

Mbox Viewer finds the mbox parts that share a base name with a `-001`, `-002` suffix and joins them
in the order of their number into one mailbox. The mailbox gets the base name, which is
`All mail Including Spam and Trash` for an account in English, and its tooltip gives the number of
parts. The disk space check covers all the parts together. The suffix must have exactly three
digits and the zip file must come from Takeout, so a mailbox named after a year, such as
`Archive-2019`, is never taken for a part. A single zip file that holds several parts, such as
parts you zipped again together, is joined the same way.

A part opened alone is imported alone. Its mailbox shows a warning with the number of the part,
which tells you to open every part together. Remove that mailbox from the list, then open all the
zip files at once.

## What does Mbox Viewer read from a Gmail export?

| Gmail data | Stored by Takeout as | In Mbox Viewer |
|---|---|---|
| Labels | `X-Gmail-Labels` header | **Labels** section of the sidebar, `label:` operator |
| Conversations | `X-GM-THRID` header | Conversation list under the open message |
| Unread, starred, important | Labels Unread, Starred and Important | `is:unread`, `is:read`, `is:starred`, `is:important` |
| Inbox, sent, drafts, spam, trash | System labels | `in:inbox`, `in:sent`, `in:drafts`, `in:spam`, `in:trash` |
| Categories | Labels such as Category Social | `label:"Category Social"` |
| Nested labels | Label names with `/` | `label:Projects/Atlas` |

A click on a label in the sidebar shows only its messages. A second click shows everything again.
`in:anywhere` matches every message, including spam and trash.

## Which searches are useful on a Gmail export?

| Goal | Query |
|---|---|
| Leave spam and trash out | `-in:spam -in:trash` |
| Messages you sent | `in:sent` |
| Starred messages with an attachment | `is:starred has:attachment` |
| Unread messages from one sender | `is:unread from:alice` |
| One label over one year | `label:Invoices after:2025/01/01 before:2026/01/01` |

Every other operator is in the [Operators reference](/docs/search/operators). To keep a set of
results, save them in one of your [virtual folders](/docs/sort-and-classify/virtual-folders).

## What if I export again later?

A new Takeout export is a new archive. Open it as a new mailbox, or put it in place of the old
archive, with the same name and at the same path, and choose **Reindex**. Mbox Viewer then extracts
the new archive again. Tags and virtual folders are tied to the Message-ID of each message, so they
come back on the messages that are still in the new export.

## What are the limits of a Takeout zip?

| Item | Limit |
|---|---|
| Archive formats opened directly | `.zip`, including zip64 archives over 4 GB |
| Entries listed in an archive | Files ending in `.mbox`, `.mbx`, `.mbox.gz` or `.mbx.gz` |
| Free space needed | The uncompressed size of the mbox file, plus 5 percent |
| Archives that need extracting first | `.tgz` and `.tar.gz` |

An extraction that fails midway, for example when the disk fills, removes the partial copy and
leaves the archive untouched. Damaged data in the middle of an entry counts as one error on the
mailbox, and the messages extracted before it stay searchable.
