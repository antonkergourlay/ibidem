---
title: Search inside attachments
description: Mbox Viewer {{version}} indexes the text found in PDF, Office, OpenDocument, RTF, text and HTML attachments, and the attachment operator searches it.
section: search
order: 6
updated: 2026-12-02
published: 2026-12-02
related:
  - search/operators
  - search/dates-sizes-attachments
  - reading/attachments
  - about/limits
  - mcp/tools
screenshots:
  - file: attachment-match.png
    alt: >-
      The search attachment:percentile finds one message, and its row in the list shows an In
      attachment badge. The reading pane says that the search matches the text of an attachment and
      lists the file Q3_report_draft.pdf.
    caption: >-
      The In attachment badge and the line above the attachments show that the word percentile
      appears only inside the PDF.
faq:
  - q: Does Mbox Viewer search inside attachments?
    a: >-
      Yes. Since version 0.6.0, the app extracts the text of PDF, Word, PowerPoint, Excel,
      OpenDocument, RTF, plain text, CSV, Markdown, HTML and `.eml` attachments when it indexes a mailbox,
      and a plain search word also matches that text.
  - q: How do I search only inside attachments?
    a: >-
      Use the `attachment:` operator. `attachment:invoice` finds the word in the text of an
      attachment, and `attachment:"purchase order"` finds the exact phrase. The subject and the body
      are left out.
  - q: Why did my mailboxes reindex after the update to 0.6.0?
    a: >-
      Version 0.6.0 changed the format of the index to hold the text of attachments. Each mailbox
      shows **Index needs rebuilding** once and is indexed again from its file the first time you open
      it. Your tags and virtual folders stay in place.
  - q: Does Mbox Viewer read scanned PDFs or images?
    a: >-
      No. The app reads the text layer of a file and does no optical character recognition. A
      scanned PDF without a text layer, a photo or a screenshot adds no searchable text.
  - q: What does the badge "In attachment" in the message list mean?
    a: >-
      It marks a message that matches your search only through the text of one of its attachments.
      The subject, the addresses and the body of that message do not contain the words you typed.
  - q: Is there a size limit for attachments?
    a: >-
      Yes. The app reads an attachment of up to 20 MiB and indexes the first 2 MiB of the text it
      extracts. A larger PDF, Office or OpenDocument file keeps its name searchable with `filename:`,
      but its content is not indexed. A larger text, CSV, Markdown, HTML or RTF file is read on its
      first 20 MiB.
  - q: Does extracting attachment text send my files anywhere?
    a: >-
      No. The extraction runs inside the app on your computer, with no model, no external program and
      no network connection. The text goes into the local index next to the other fields.
  - q: Can a damaged attachment crash the app?
    a: >-
      No. When a file is corrupt, encrypted or in a format the app does not read, the app skips its
      content and carries on with the next attachment. The message stays searchable by its other
      fields.
  - q: Can an AI agent read the text of an attachment?
    a: >-
      Yes. The MCP tool `get_attachment_text` returns the extracted text of one attachment. It
      returns 200,000 characters at most. It works on the mailboxes you share and needs no extra permission.
---

Since version 0.6.0, Mbox Viewer searches the text inside attachments as well as the messages
themselves. When it indexes a mailbox, the app opens each PDF, Office, OpenDocument, RTF, text and
HTML attachment, extracts its text and stores it in the index. A plain search word then finds a contract
quoted only in a PDF, and the `attachment:` operator restricts the search to that text. Everything
happens on your computer.

## Which attachment formats are read?

| Format | Extensions | What is indexed |
|---|---|---|
| PDF | `.pdf` | The text layer of every page |
| Word | `.docx` | The text of the document, tables included |
| PowerPoint | `.pptx` | The text of the slides |
| Excel | `.xlsx` | The text and numbers of the cells |
| OpenDocument | `.odt`, `.ods`, `.odp` | The text of the document, spreadsheet or presentation |
| Rich Text | `.rtf` | The text of the document, without its formatting |
| Plain text | `.txt`, `.csv`, `.md` | The text itself |
| HTML | `.html`, `.htm` | The visible text, converted the same way as an HTML body |
| Email | `.eml` | The text of the attached message |

The app recognises a format from the content type of the attachment and from its extension. Other
files, such as images, audio, video, archives and the old `.doc`, `.xls` and `.ppt` formats, keep
their name searchable with `filename:`. Their content is not indexed.

## How do I search inside attachments?

A plain word searches every field, attachment text included. When you sort by relevance, every
message that matches through its subject, addresses or body comes before the messages found only
through the text of an attachment. A long newsletter that names your word once thus stays above a
PDF that repeats it.

| Query | Finds |
|---|---|
| `budget` | "budget" in the subject, the addresses, the body, the attachment names or the attachment text |
| `attachment:budget` | "budget" in the text of an attachment only |
| `attachment:"purchase order"` | the exact phrase in the text of an attachment |
| `-attachment:draft` | messages whose attachments do not contain "draft" |
| `from:olivia attachment:contract` | messages from Olivia with "contract" in an attachment |

`attachment:` searches the content of a file, while `filename:` searches its name. Combine them to
look for a word in one kind of file. The query `filename:pdf attachment:signature` finds "signature"
inside PDF files.

## How do I see where an attachment matched?

When a message matches only through an attachment, its row in the message list shows an
**In attachment** badge. The snippet under the subject then comes from the text of the attachment
instead of the body, with the matching words highlighted. When the body also matches, the snippet
comes from the body and the row shows no badge.

Open the message to see the attachment in the reading pane. A line above the attachments says
"Your search matches the text of an attachment of this message." The reading pane lists the
attachments under the headers. **Open** and **Save…** give you the file itself, as
[Attachments](/docs/reading/attachments) describes.

<!-- screenshot: attachment-match.png -->

## Why does my mailbox reindex after the update?

The text of attachments lives in a new field of the index, so version 0.6.0 uses a new index
format. The first time you open a mailbox after the update, the app shows **Index needs
rebuilding** and indexes the file again. A mailbox of a few gigabytes takes about as long as its
first indexing. PDF and Office attachments add some time, because the app reads each one.

> Note: The rebuild reads your `.mbox` file and never changes it. Tags and virtual folders are tied
> to the Message-ID of each message and stay in place.

## Which limits apply?

The app bounds the work on each attachment to keep indexing fast and the index small.

| Item | Limit | What happens beyond it |
|---|---|---|
| Size of an attachment that is read | 20 MiB | A PDF, Office or OpenDocument file is skipped and its name stays searchable. A text, CSV, Markdown, HTML or RTF file is read up to 20 MiB. |
| Text indexed per attachment | 2 MiB | The rest of the text is ignored. |
| Attachments read per message | 64 | Further attachments keep their name searchable. |
| Attachment text indexed per message | 8 MiB | The text of further attachments is ignored. |
| Attachment text kept for snippets per message | 64 KiB for all the attachments together | A match further in the text finds the message, and the row shows the start of the message body instead of a snippet. |
| Work on one PDF | 64 MiB of decompressed content and 10 seconds | The text read so far is indexed. |
| Scanned pages and images | No text | The app does no optical character recognition. |
| Encrypted or password-protected files | No text | The content is skipped. |
| Hidden text | Left out | Word text marked hidden and OpenDocument text set to `display: none` are not indexed. |

A corrupt or unusual file never stops the indexing. The app gives up on that attachment, keeps the
rest of the message and moves on.

## Can an AI agent or a script read attachment text?

Yes. The MCP tool `get_attachment_text` returns the extracted text of one attachment, given the
message id and the `attachment_index` that `get_message` lists. It returns 20,000 characters by
default and 200,000 at most. The command line offers the same text with
`mbox-viewer --attachment-text <mailbox> <id> <index>`. The [Tools reference](/docs/mcp/tools) and
the [command line page](/docs/about/command-line) give the details.
