---
title: Limits and known issues
description: Mbox Viewer {{version}} parses the first 64 MiB of a message and reads attachments up to 20 MiB. This page lists every limit and the known issues.
section: about
order: 2
updated: 2026-12-07
related:
  - sort-and-classify/dynamic-folders
  - sort-and-classify/export-messages
  - troubleshooting/indexing
  - troubleshooting/search-finds-nothing
  - troubleshooting/mcp
  - sort-and-classify/virtual-folders
  - search/ai-search
faq:
  - q: Is there a maximum size for an mbox file?
    a: >-
      No fixed maximum applies to the file. The app reads it as a stream, and Gmail Takeout exports
      of several gigabytes index normally. The limits apply to single messages and to some actions.
  - q: Is there a maximum size for a zip or .gz file?
    a: >-
      No fixed maximum applies, and zip64 archives over 4 GB open too. The limit is the free space of
      the disk that holds the app data folder, which must fit the uncompressed mbox file plus 5
      percent.
  - q: What happens when the disk fills during an extraction?
    a: >-
      The extraction stops, the partial copy is deleted and the mailbox shows an error in the
      language of the app. The archive itself is never changed. When the archive understates its
      size, the extraction stops before less than 1 GiB stays free on the disk.
  - q: What happens with a message larger than 64 MiB?
    a: >-
      Only its first 64 MiB are indexed and parsed, and its body is cut at 8 MiB with the marker
      `[… content truncated …]`. All its attachments are listed when it is 256 MiB or smaller, and
      only those in its first 64 MiB when it is larger.
  - q: How many mailboxes can be indexed at the same time?
    a: >-
      Two mailboxes are indexed at the same time. The next ones wait with the status **Queued** and
      start in the order you opened them.
  - q: How many messages can a virtual folder receive at once?
    a: >-
      **Save to folder** adds up to 500,000 messages in one action, and a dynamic folder holds
      500,000 messages at most. A larger result is refused with the message "Too many results … for
      a folder". Narrow the search first, then save it again.
  - q: How long can a tag or folder name be?
    a: >-
      A name can have up to 60 characters. It must be unique in the mailbox, ignoring case, and it
      cannot contain quotation marks.
  - q: Does Mbox Viewer support Linux?
    a: >-
      Yes. Since version 0.5.1, each release offers an AppImage and a `.deb` package for x86_64.
      There is no ARM build for Linux, and the Linux files are not signed.
  - q: Can Mbox Viewer send or reply to emails?
    a: >-
      No. Mbox Viewer opens, searches and sorts mbox files. It does not send mail, connect to a mail
      server or sync an account.
  - q: Are tags shared between two mailboxes?
    a: >-
      No. Each mailbox has its own tags and virtual folders. An export of messages does not carry
      them, so back up the `annotations` folder to keep them.
  - q: Which attachments does search read?
    a: >-
      Search reads the text of PDF, Word, PowerPoint, Excel, OpenDocument, plain text, CSV, Markdown,
      HTML, RTF and `.eml` attachments of up to 20 MiB. It indexes the first 2 MiB of text of each one and
      reads no text inside images.
  - q: How much space and memory does AI search use?
    a: >-
      The optional model takes 149 MB on disk and about 200 MB of memory while it is loaded. The
      prepared data takes about 28 MB per 100,000 messages, and the app unloads the model after 5
      idle minutes.
  - q: Why is the app not signed?
    a: >-
      The builds have no Apple Developer ID and no Windows Authenticode certificate, and the Linux
      files carry no GPG signature. macOS and Windows therefore warn on the first launch, and the
      install pages explain how to allow the app once.
---

Mbox Viewer {{version}} opens mbox files of any size, but it bounds single messages, some bulk actions and
the answers it gives to AI agents. These bounds keep the app responsive and the memory use low. The
tables below list each limit with its value from the source code. The last sections list the known
issues and their workarounds.

## What can Mbox Viewer do, and what is out of scope?

The app opens, searches and sorts `.mbox` and `.mbx` files. It also copies `.mbox.gz` and `.mbx.gz`
files, `.zip` archives that hold mbox files, `.eml` and `.emlx` files, folders of them and Maildir
folders into an mbox file of its own, as described in
[Open your first mbox](/docs/getting-started/open-your-first-mbox) and
[Open .eml files, folders and Maildir](/docs/getting-started/open-eml-files-and-folders). It runs on macOS 10.15 Catalina or later,
on Windows 10 and 11 in their x64 editions and on x86_64 Linux with WebKitGTK 4.1. The interface is available in English and French.
The [Docker image](/docs/command-line/docker) has no window, so reading mail in the window needs
the desktop app.

Some features are out of scope on purpose. Mbox Viewer does not:

- send, reply to or forward mail;
- connect to a mail server, an IMAP account or a cloud service;
- change the `.mbox` file, which it opens read-only;
- read the `.pst`, `.ost`, `.olm` or `.msg` files of Outlook;
- open `.tgz` or `.tar.gz` archives, which have to be extracted first;
- read the flags of Maildir file names, such as seen or replied;
- update an index incrementally, so a modified file is indexed again in full.

## Which limits apply to files and messages?

| Item | Limit | What happens beyond it |
|---|---|---|
| Size of a `.mbox` file | No fixed limit | The file is read as a stream. |
| Mail files in one imported folder or Maildir | 500,000 | The folder is refused and nothing is imported. |
| Free disk space for an import | About the size of the source, and twice that during a reindex | The import stops with a disk error, and a reindex keeps the previous copy. |
| Size of a `.zip` archive | No fixed limit, zip64 included | The entry is extracted as a stream. |
| Free disk space to extract a `.zip` or `.gz` file | The uncompressed size plus 5 percent | The import is refused before it starts, with the space needed and the space available. |
| Uncompressed size recorded in a `.gz` file | Exact up to 4 GiB | Beyond that, the app checks the free space while it writes and stops before less than 1 GiB stays free. |
| Mailbox entries of `.zip` archives | 500 per archive, and 500 mailboxes per opening of several archives | The opening is refused and nothing is extracted. |
| Parts of a split Takeout export | Opened together, in one selection | A part opened alone becomes its own mailbox with a warning. |
| Mailboxes indexed at the same time | 2 | The others wait as **Queued**. |
| Part of a message that is parsed | 64 MiB | Only the beginning is indexed and shown. |
| Body shown in the reading pane | 8 MiB | The body ends with `[… content truncated …]`. |
| Attachments of a message over 64 MiB | 256 MiB | Up to 256 MiB, every attachment of the message is listed. Above that, only the attachments in its first 64 MiB are listed. |
| HTML body drawn automatically | 5,242,880 characters | The text version is shown with a **Show HTML (may be slow)** button. |
| Inline images of one message | 200 images of 2 MiB at most, and 20 MiB in total | Further images are not embedded. |
| Messages of a conversation in the reading pane | 200 | Further messages of the thread are not listed. |
| Copied email address | 2,048 bytes | A longer address is not copied. |
| Attachment read for its text | 20 MiB | The content of a PDF, Office or OpenDocument file is not indexed, and the name stays searchable. A text, CSV, Markdown, HTML or RTF file is read on its first 20 MiB. |
| Text indexed per attachment | 2 MiB | The rest of the text is ignored. |
| Attachment text kept for snippets | 64 KiB per message, for all its attachments together | A match further in the text finds the message, and the row shows the start of the body instead of a snippet. |

The raw source, shown with **Show original**, and the saved attachments always read the whole
message from the file.

## Which limits apply to search, tags and folders?

| Item | Limit |
|---|---|
| Results loaded per page in the list | 50 per page, and the list loads more as you scroll |
| Sender suggestions | 10 |
| Messages per export, from the app, `--export` or `export_messages` | 10,000, and 2 GiB in total |
| Recent searches remembered | 10 |
| Messages added by **Save to folder** | 500,000 per action |
| Messages in a dynamic folder | 500,000. A larger result makes the refresh fail, and the folder keeps its previous messages. |
| Query of a dynamic folder | 2,000 characters |
| Tag and folder names | 60 characters at most. A name is unique per mailbox and has no quotation marks. A name such as `f_3a9c01`, shaped like the id of a tag or folder, is refused. |
| Tag colors | 16 |
| Recent files on the welcome screen | 8 |

Search has no stemming. It reads the text of PDF, Office, OpenDocument, RTF, text, HTML and
`.eml` attachments, but not the text inside images or scanned pages, as
[Search inside attachments](/docs/search/attachments-content) explains. A word longer than 64 bytes
is cut to its first 64 bytes in the index. Highlighting of a prefix search such as `invoic*`
is limited to the most frequent matches, while the results themselves are complete. When a query
returns less than you expect, check it against [Search finds nothing](/docs/troubleshooting/search-finds-nothing).

## Which limits apply to AI search?

[AI search](/docs/search/ai-search) needs an optional model that you download once. These
limits apply only when it is installed.

| Item | Limit |
|---|---|
| Download of the model | The model is downloaded once and weighs 149 MB. When the usual copy is gone, the download of the original model weighs 531 MB and needs your confirmation. |
| Free disk space for the installation | The size of the download plus 5 percent |
| Memory while the model is loaded | About 200 MB. The app unloads the model after 5 minutes without an AI search or a preparation. |
| Prepared data | About 28 MB per 100,000 messages, stored with the index of each mailbox |
| Text compared per message | The subject and the first 2,000 characters of the body. Quoted lines, the signature and the text of attachments are left out. |
| Text compared per query or message | 512 tokens, which is roughly 3,500 characters |
| Results found by meaning | 1,000 per search at most. Messages too far from the query are dropped. |
| Mailboxes prepared at the same time | 1, after the indexing jobs |

The model ignores word order and negation, and it can miss a paraphrase that shares no concept
with the query. Keyword matches always stay in the results of the **AI search** button.

## Which limits apply to AI agents?

The MCP server bounds its answers to keep the context of the agent small.

| Tool | Limit |
|---|---|
| `search_messages` | 20 results per page by default and 50 at most. The offset stops at 10,000, and the query at 2,000 characters. Snippets have 200 characters at most. |
| `get_message` | The text is cut at 20,000 characters and flagged as truncated. |
| `get_thread` | It returns 10 messages by default and 50 at most, with 2,000 characters per message and 40,000 in total. |
| `suggest_senders` | It returns 10 addresses at most. |
| `get_attachment_text` | It returns 20,000 characters by default and 200,000 at most. |
| `get_statistics` | It returns 20 groups by default and 100 at most. |
| `search_similar` | It returns 50 messages at most. |
| `search_all_mailboxes` | It returns 20 results per page by default and 50 at most. It searches the shared mailboxes only. |
| `export_messages` | One call writes 10,000 messages and 2 GiB at most. The file goes into the export directory only. |
| `set_message_tags`, `add_to_folder`, `remove_from_folder` | Each call handles 200 messages at most. |
| Every tool | An answer has 120,000 characters at most, or 200,000 characters of text for `get_attachment_text`, and never contains raw HTML or the bytes of an attachment. |

The server handles 2 calls at the same time. The [Tools reference](/docs/mcp/tools) gives every
parameter range.

## What are the known issues?

| Issue | Workaround |
|---|---|
| macOS says that the app "is damaged" on first launch. | Run `xattr -cr "/Applications/Mbox Viewer.app"` in Terminal. |
| Windows SmartScreen blocks the installer. | Click **More info**, then **Run anyway**. |
| The Linux AppImage does not start, or asks for `libfuse.so.2`. | Run `chmod +x` on the file and install the FUSE 2 library, as [Install on Linux](/docs/getting-started/install-linux) shows. |
| An AppImage runs from a temporary mount point on Linux. | Keep the `.AppImage` file at a fixed path. AI agents start that file. |
| An app started from the disk image or from Downloads runs from a temporary path on macOS. | Move it to Applications before you configure an AI agent. |
| On Windows, a path that contains `"`, `%`, `$` or a backtick cannot be quoted in a command line. | Use **Export the Claude Desktop extension** or **Copy for Claude Desktop**, or install the app in another folder. |
| The npm `claude.ps1` shim of Claude Code can swallow the `--` in PowerShell. | Run the copied command from `cmd.exe`. |
| macOS asks the AI client, such as Claude, for access to `~/Documents`, `~/Desktop` or `~/Downloads`. | Allow the client in **System Settings › Privacy & Security › Files and Folders**. |
| A newly shared mailbox does not appear in the resources of the client. | Restart the client. The tools see the mailbox at once. |
| Claude Desktop asks for the token again after an update of the extension. | Click **Copy token** and paste the same token. |
| Messages that share a Message-ID share their tags and folders. | No workaround exists. The Message-ID is what identifies a message. |
| Tags and folders can be created during the first indexing but applied only once the mailbox is ready. | Wait for the indexing to finish. |
| A dynamic folder whose query uses `newer_than:` or `older_than:` does not follow the clock. | Click the refresh button of the folder in the sidebar. |
| AI search treats "the payment arrived" and "the payment never arrived" alike. | Search with a keyword that the message contains, or turn **AI search** off. |
| The download of the AI search model fails behind a proxy or a firewall that blocks `huggingface.co` or `*.hf.co`. | Allow these hosts for the computer, then click **Install** again. The download resumes where it stopped. |
| A version before 0.7.0 does not read the tags and folders of a mailbox that has a dynamic folder. Its MCP server reports them as unavailable, and so does a Claude Desktop extension exported by that version. The app of that version renames the file to `<mailbox id>.json.bak-<date>` in the `annotations` folder and starts with no tags or folders. | Export the Claude Desktop extension again after each update. After going back to an earlier version and then updating again, quit the app and rename the newest `.bak-` file back to `<mailbox id>.json`. |

## Where do I follow changes?

The changelog in the repository lists each release, and the
[releases page](https://github.com/baptgb/mbox-viewer/releases) holds the installers. If you hit a
limit that blocks your work, describe your case in a discussion.
[Report a problem](/docs/troubleshooting/report-a-problem) says what to include.
