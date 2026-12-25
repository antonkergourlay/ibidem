---
title: Privacy and offline use
description: Mbox Viewer works offline and keeps your mail on your computer. See what it stores, what it blocks and what an AI agent can read.
section: about
order: 1
updated: 2026-12-08
related:
  - mcp/permissions
  - reading/attachments
  - reading/reading-pane
  - about/limits
  - search/ai-search
faq:
  - q: Does Mbox Viewer send my emails anywhere?
    a: >-
      No. Your mail never leaves your computer, and the app sends no telemetry and no identifier.
      It has no account and connects to the network only when you click something or turn an
      option on. This page lists every connection the app can make, and when.
  - q: Does Mbox Viewer modify my mbox file?
    a: >-
      No. The app opens the file read-only. The index, the tags and the virtual folders live in the
      data folder of the app.
  - q: Why are images missing from some HTML emails?
    a: >-
      Mbox Viewer blocks remote images by default, because a sender can use them to learn that you
      opened the message. Click **Show images** to load them for the message you read, or **Always
      show images** to stop blocking them.
  - q: Can an email run code in Mbox Viewer?
    a: >-
      No. HTML emails are cleaned and shown in a sandboxed frame where scripts never run. Links open
      in your browser only when you click them.
  - q: Can Mbox Viewer open a dangerous attachment?
    a: >-
      The app refuses to open executables, scripts, installers and disk images directly, so save
      them first if you need them. It asks for a confirmation before it opens archives, documents
      with macros and HTML files.
  - q: What does an AI agent see of my mail?
    a: >-
      An agent sees nothing until you turn on the MCP server and tick a mailbox. It then reads the
      ticked mailboxes only, and what it reads is sent to its model provider like any file you give
      it.
  - q: Do the log files contain my emails?
    a: >-
      No. The logs never contain message bodies or attachments. The MCP audit log records the
      tool, the mailbox and a summary of the arguments, which can include the search query.
  - q: How do I delete every trace of my mail from the app?
    a: >-
      Remove the mailbox from the sidebar to delete its index, then delete the data folder and the
      logs folder of the app. Your `.mbox` file stays where it is.
  - q: What does the download of the AI search model reveal?
    a: >-
      It reveals the IP address of your computer and the names of the two model files to Hugging
      Face. The request carries no cookie and no account, and nothing about your mail is sent.
  - q: Is my mail encrypted on disk?
    a: >-
      No. Mbox Viewer adds no encryption of its own. The index and the annotations are as protected as
      the rest of your user folder, so use FileVault on macOS or BitLocker on Windows for disk
      encryption.
---

Mbox Viewer keeps your mail on your computer. The app has no account and no telemetry. It opens
a network connection only when you click something or turn an option on, and the table under
[Does the app connect to the Internet?](#does-the-app-connect-to-the-internet) lists every one of
them. It reads `.mbox` files read-only and writes
its index, settings, tags and virtual folders to a data folder in your user account. Remote images
are blocked and scripts in emails never run. An AI agent can read your mail only after you turn on
the MCP server and tick a mailbox.

## What does the app store, and where?

| What | macOS | Windows |
|---|---|---|
| Mailbox list and indexes | `~/Library/Application Support/com.mboxviewer.viewer/` | `%LOCALAPPDATA%\com.mboxviewer.viewer\` |
| Tags and virtual folders | `annotations/` in the same folder | `annotations\` in the same folder |
| Settings and the MCP token | `settings.json` in the same folder | `settings.json` in the same folder |
| AI search model, when installed | `models/` in the same folder | `models\` in the same folder |
| Prepared data for AI search | `vectors.bin` in the index folder of each mailbox | `vectors.bin` in the index folder of each mailbox |
| Logs and the MCP audit log | `~/Library/Logs/com.mboxviewer.viewer/` | `%LOCALAPPDATA%\com.mboxviewer.viewer\logs\` |
| Attachments you open | `mbox-viewer-attachments/` in the system temporary folder | `%TEMP%\mbox-viewer-attachments\` |

The index contains the text of your messages, because search needs it. The `vectors.bin` file
holds numbers computed from the subject and body of each message, so it gets the same protection
as the index and is deleted with it. Treat the data folder with
the same care as the `.mbox` files. On macOS, `settings.json` is readable and writable by your
account only.

## Does the app connect to the Internet?

The app opens no connection unless you click something or turn an option on. The table lists
every connection that Mbox Viewer can make, with when it happens, where it goes and what it sends.

| Connection | When | Where | What is sent |
|---|---|---|---|
| AI search model download | When you click the button that installs the model in the dialog that offers it or in the **AI search** tab of Settings. The button reads **Install**, **Try again**, **Download** or **Download again**. The command `mbox-viewer --install-model` or `--reinstall-model` does the same. | `huggingface.co`, with redirects only to the Hugging Face and GitHub download hosts listed below the table | As with any download, Hugging Face sees the names of the files and the IP address of your computer. The request carries no cookie, no account and nothing about your mail. |
| Update check | At startup, at most once a day, only when **Tell me when a new version is out** is ticked in the **Updates** tab of Settings. It also runs each time you click **Check now** in that tab. | `github.com`, with redirects only to the Hugging Face and GitHub download hosts listed below the table | Nothing about you or your mail is sent. The app asks for one fixed address, with no version number and no identifier. GitHub sees your IP address. |
| Remote images of an email | When you click **Show images** in a message, or for every message once **Always show remote images** is ticked in the **General** tab of Settings (the **Always show images** button ticks it) | The servers named in the email | The usual image requests are sent. A sender can learn that you opened the message, which is why the app blocks them by default. |
| A link you click | When you click an `http` or `https` link | Your default browser opens it | The browser handles the request. The app sends nothing. |
| WebView2 runtime | On Windows, when the installer finds that the computer lacks the runtime | Microsoft | The installer downloads it. The app itself plays no part. |

The MCP server opens no network port and sends nothing over the Internet by itself. What an AI
agent reads goes to its model provider, as explained under
[What can an AI agent read?](#what-can-an-ai-agent-read).

A `mailto:` link copies the address instead of opening a mail program. Other kinds of links are
ignored.

The model download and the update check use HTTPS only and follow at most 5 redirects. Each
redirect must lead to one of the Hugging Face and GitHub download hosts, and the app refuses any
other address. These hosts are `huggingface.co`, any host whose name ends in `.hf.co`,
`github.com`, `objects.githubusercontent.com` and `release-assets.githubusercontent.com`.

The model download fetches two files with a total of 149 MB from `huggingface.co` over HTTPS. The
app checks each file against a SHA-256 checksum built into it. Hugging Face sees the IP address of
your computer and the names of the files. The request carries no cookie, no account and nothing
about your mail. The model then runs on your computer. The MCP server never downloads it, and the
command line downloads it only when you run `--install-model` or `--reinstall-model`.

The update check is off on a new installation. When it is on, the app reads one small file,
`latest.json`, at `https://github.com/baptgb/mbox-viewer/releases/latest/download/latest.json`,
about 5 seconds after it opens and at most once every 24 hours. The request is a single HTTPS GET
with the User-Agent `mbox-viewer-update-check`. It carries no cookie, no version number and no
identifier. The command line,
the MCP server and the Docker image never check for updates. The app never downloads or installs
a new version. **See the release** opens the release page in your browser,
and [Changelog and releases](/docs/about/changelog) explains how to install it.

The project itself is checked every day for vulnerable dependencies. The
[Security check](/docs/about/security) page explains what is checked and where the report is.

## How does the app protect me from a malicious email?

| Risk | What Mbox Viewer does |
|---|---|
| Tracking pixels | Remote images are blocked by default, and the message shows how many were blocked. |
| Scripts in HTML | HTML is cleaned, then shown in a sandboxed frame where scripts never run. |
| Hidden links | A link opens only on a click, and only `http`, `https` and `mailto:` links work. |
| Dangerous attachments | Executables, scripts, installers and disk images are refused for direct opening. |
| Risky attachments | Archives, documents with macros and HTML files open only after you confirm. |
| Downloaded files | An opened attachment carries the macOS quarantine flag or the Windows Mark-of-the-Web. |

You can [open or save attachments](/docs/reading/attachments) from the reading pane.

## What can an AI agent read?

The MCP server is off by default. When you turn it on, an agent on your computer can read only the
mailboxes you tick under **Mailboxes the agent may see**. It cannot change tags or folders unless
you turn on **Allow changes to tags and folders**. It can save attachments only into the
**Export directory for attachments** you choose.

The server answers only a local client that holds the access token. It opens no network port and
shows no window. Answers never contain raw HTML or the bytes of an attachment. The text extracted
from an attachment reaches the agent only when it calls `get_attachment_text`.

> Warning: What the agent reads is sent to its model provider, as with any file you give to the
> agent. Share only the mailboxes you want the provider to process, and check the privacy terms of
> your client.

> Warning: An email can contain text written to steer the agent, which is called prompt injection.
> Leave changes and the export directory off unless you need them, and check what the agent
> proposes.

Every call of the agent is recorded in `mcp-audit.jsonl` in the logs folder. The audit log never
holds message content. The rules that bound the agent are set out in
[Permissions and the security model](/docs/mcp/permissions).

## What do the logs contain?

The logs never contain message bodies, attachments or the MCP token. They can contain the paths of
your `.mbox` files and the names of your mailboxes. The audit log also records a summary of the
arguments of each agent call, which can include a search query or message ids. Read a log before
you share it, and remove the parts listed in [Report a problem](/docs/troubleshooting/report-a-problem).

## How do I remove my data?

1. In the sidebar, right-click each mailbox and choose **Remove from list**. This deletes its index
   and sets its tags and folders aside in `annotations/removed/`.
2. Quit Mbox Viewer.
3. Delete the data folder and the logs folder listed above. The data folder also holds the AI
   search model, which **Remove the model…** in Settings deletes on its own.
4. Delete the app itself, or uninstall it on Windows from **Settings › Apps**.

Your `.mbox` files are never touched by these steps. Delete them yourself if you no longer need
them.
