---
title: Report a problem
description: Report a bug in Mbox Viewer on GitHub with the version, the system, the steps and the right log lines. Ask questions in GitHub Discussions.
section: troubleshooting
order: 5
updated: 2026-12-07
related:
  - troubleshooting/app-does-not-open
  - troubleshooting/indexing
  - troubleshooting/mcp
  - about/privacy
faq:
  - q: Where do I report a bug in Mbox Viewer?
    a: >-
      Open an issue at https://github.com/baptgb/mbox-viewer/issues. You need a free GitHub account
      to create one.
  - q: Where do I ask a question about Mbox Viewer?
    a: >-
      Ask it in GitHub Discussions at https://github.com/baptgb/mbox-viewer/discussions. Issues are
      for bugs and precise requests, while Discussions suit questions and ideas.
  - q: How do I find the version of Mbox Viewer?
    a: >-
      Open **Mbox Viewer › About Mbox Viewer** on macOS or **Help › About Mbox Viewer** on Windows.
      The first line of each session in the log file also starts with the version.
  - q: Should I attach my mbox file to an issue?
    a: >-
      No. An mbox file holds your mail, and a GitHub issue is public. Describe the message that
      causes the problem instead, or build a small test file with fake messages that reproduces it.
  - q: Where are the log files?
    a: >-
      The logs folder is `~/Library/Logs/com.mboxviewer.viewer/` on macOS and
      `%LOCALAPPDATA%\com.mboxviewer.viewer\logs\` on Windows. It holds `Mbox Viewer.log` and, when
      you use an AI agent, `mcp-server.log` and `mcp-audit.jsonl`.
  - q: Do the log files contain my emails?
    a: >-
      No. The logs never contain message bodies. They can contain file paths, mailbox names and,
      in the audit log, the search queries of the agent, so read them before you paste them.
  - q: What makes a bug report useful?
    a: >-
      A useful report gives the version, the system, the exact steps, what you expected and what
      happened. The exact text of any error message and the last lines of the log complete it.
  - q: Can I propose a new feature?
    a: >-
      Yes. Start a discussion in GitHub Discussions and describe the problem the feature would
      solve. Mbox Viewer opens, searches and sorts mbox files, and it does not send mail or sync
      accounts.
  - q: Does Mbox Viewer send crash reports by itself?
    a: >-
      No. The app has no telemetry and sends no crash report. It connects to the network only when
      you click something or turn an option on, and none of these connections carries a log. The
      maintainer learns about a problem only when someone reports it.
---

Report a bug in Mbox Viewer by opening an issue at
[github.com/baptgb/mbox-viewer/issues](https://github.com/baptgb/mbox-viewer/issues). Ask
questions and suggest ideas in
[GitHub Discussions](https://github.com/baptgb/mbox-viewer/discussions). The app has no telemetry,
so a report is the only way the maintainer learns about a problem. A good report gives the version,
your system, the steps to reproduce and the relevant log lines. It never includes your mail.

## Should I open an issue or a discussion?

| Your case | Where to post |
|---|---|
| The app crashes, shows an error or gives a wrong result. | [Issues](https://github.com/baptgb/mbox-viewer/issues) |
| A page of this documentation is wrong. | [Issues](https://github.com/baptgb/mbox-viewer/issues) |
| You do not know how to do something. | [Discussions](https://github.com/baptgb/mbox-viewer/discussions) |
| You want to suggest a feature. | [Discussions](https://github.com/baptgb/mbox-viewer/discussions) |

Search the existing issues first. If one describes your problem, add your version and system to it
instead of opening a new one.

## What should the issue contain?

Copy this outline into the issue and fill in each line:

```text
Version: 0.4.1 (Mbox Viewer › About Mbox Viewer, or Help › About Mbox Viewer)
System: macOS 15.1 on Apple Silicon / Windows 11 x64
Source of the mbox file: Gmail Takeout / Thunderbird / Apple Mail / other
Size of the file and number of messages: 2.3 GB, about 180,000 messages
Steps:
  1. ...
  2. ...
Expected result: ...
Actual result: ...
Exact error message: ...
Log lines: (the last lines of the log, after you have read them)
```

The exact error text matters. Mbox Viewer shows each error with a stable wording, and
"Indexing failed: …" and "Unknown operator “foo:” (searched as text)" are two examples. Copy the
text as it appears.

For a search problem, give the query you typed and the warning chips shown under the search bar.
For an AI agent problem, name the client and the error code that the agent received. Claude
Desktop, Claude Code and Cursor are common clients, and `invalid_token` is a common code.

## Where are the log files?

The app writes its logs to one folder per system. Include only the lines around the problem.

| What | macOS | Windows |
|---|---|---|
| Logs folder | `~/Library/Logs/com.mboxviewer.viewer/` | `%LOCALAPPDATA%\com.mboxviewer.viewer\logs\` |
| App log | `Mbox Viewer.log` in the logs folder | `Mbox Viewer.log` in the logs folder |
| MCP server log | `mcp-server.log` in the logs folder | `mcp-server.log` in the logs folder |
| MCP audit log | `mcp-audit.jsonl` in the logs folder | `mcp-audit.jsonl` in the logs folder |
| Claude Desktop log of the server | `~/Library/Logs/Claude/mcp-server-mbox-viewer.log` | `%APPDATA%\Claude\logs\mcp-server-mbox-viewer.log` |

On macOS, open the logs folder from Finder with **Go › Go to Folder…** and paste the path. On
Windows, paste the path into the address bar of File Explorer. The button **Show audit log** in
**Settings › MCP server (AI agents)** shows the audit log in Finder or File Explorer.

## What must I leave out?

> Warning: GitHub issues and discussions are public. Never attach an `.mbox` file, an index, the
> `annotations` folder or a screenshot of a real message.

Also leave out these items:

- The MCP access token. It is a 64-character hexadecimal string in your client configuration and
  in the `MBOX_VIEWER_MCP_TOKEN` variable. If you posted it by mistake, click
  **Regenerate token…** in Settings.
- Personal paths and names in the logs. The logs never contain message bodies, but they contain
  file paths, and the audit log contains the search queries of the agent. Replace them with
  placeholders.
- Email addresses and subjects. Describe the structure of a problem message instead. "An HTML
  message with 3 inline images and a 40 MB attachment" tells enough.

When the bug depends on a specific message, try to build a small mbox file with fake content that
reproduces it. An mbox file is plain text. Each message starts with a line such as
`From sender@example.com Mon Jan  1 00:00:00 2024`, followed by its headers and its body.

## What happens after I report?

The maintainer reads the issue and may ask for more details. Fixes ship in a new release on the
[releases page](https://github.com/baptgb/mbox-viewer/releases), and the changelog in the
repository lists each fix. Subscribe to the issue on GitHub to get a notification when it changes.
