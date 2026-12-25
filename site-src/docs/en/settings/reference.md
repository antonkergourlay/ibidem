---
title: Settings reference
description: The Settings dialog has four tabs. This page gives the label and default value of each option, the fields of settings.json and where they are stored.
section: settings
order: 2
updated: 2026-12-07
related:
  - settings/language
  - mcp/overview
  - mcp/claude-desktop
  - search/ai-search
  - command-line/settings-and-ai-model
screenshots:
  - file: settings-mcp.png
    alt: MCP server (AI agents) section of the Settings dialog with Enable the MCP server ticked, the All mail mailbox ticked and the Export the Claude Desktop extension button
    caption: The MCP server (AI agents) section holds the options that control what an AI agent may see and do.
faq:
  - q: Where is settings.json on macOS?
    a: >-
      It is at `~/Library/Application Support/com.mboxviewer.viewer/settings.json`. The file is
      readable and writable by your account only, because it holds the MCP access token.
  - q: Where is settings.json on Windows?
    a: >-
      It is at `%LOCALAPPDATA%\com.mboxviewer.viewer\settings.json`. That folder also holds the
      mailbox registry, the indexes and the tags and folders.
  - q: What happens if settings.json is corrupt?
    a: >-
      Mbox Viewer starts with the default settings and writes a warning in its log. The MCP server
      stays off in that case, so a damaged file never opens access to your mail.
  - q: How do I reset every setting to its default?
    a: >-
      Quit Mbox Viewer and delete `settings.json`, then open the app again. The MCP server loses its
      token this way, so every client you connected needs the new token afterwards.
  - q: Is the MCP server on by default?
    a: >-
      No. **Enable the MCP server** is unticked on a new installation. No mailbox is shared, changes
      to tags and folders are refused and no export directory is set.
  - q: Does turning the MCP server off delete the token?
    a: >-
      No. Unticking **Enable the MCP server** keeps the token, so your clients work again as soon as
      you tick it. The token changes only when you click **Regenerate token…**.
  - q: Why does the app refuse the export directory I chose?
    a: >-
      The folder is in a protected location. Mbox Viewer refuses the disk root, your home folder,
      hidden folders under it, startup folders and the folders of the app itself.
  - q: Are tags and virtual folders part of the settings?
    a: >-
      No. Tags and virtual folders are stored per mailbox in the `annotations` folder next to
      `settings.json`. Resetting the settings leaves them untouched.
  - q: Does Mbox Viewer sync settings between computers?
    a: >-
      No. Mbox Viewer has no account and keeps its settings on your computer only. To reuse your
      settings on another computer, copy `settings.json` while the app is closed on both.
  - q: How do I stop the app from offering the AI search model?
    a: >-
      Untick **Suggest the installation at startup** in the **AI search** tab, or click
      **Never** in the startup dialog. Both set `model.prompt` to `"never"` in `settings.json`.
      Removing the model does the same.
  - q: Is the update check on by default?
    a: >-
      No. **Tell me when a new version is out** is unticked on a new installation, so the app never
      checks on its own. **Check now** in the **Updates** tab checks once when you click it.
  - q: Which settings take effect without a restart?
    a: >-
      All of them take effect in Mbox Viewer at once. An MCP client picks up policy changes on its
      next request, but it needs a restart after the first setup or a token change.
  - q: Can I change the settings from the command line?
    a: >-
      Yes. The command `mbox-viewer --settings` shows them while the app is open and never prints
      the MCP token. The command `--set-settings` changes the language, the MCP options and the
      model prompt. It runs only while the app is closed, because the app rewrites `settings.json`
      from its memory.
---

This page lists every option of the Mbox Viewer **Settings** dialog with its exact label, its
default value and its effect. The dialog has four tabs.

| Tab | What it holds |
|---|---|
| **General** | The **Language** and **Reading** sections |
| **AI search** | The **Local model** section, which installs the model of AI search |
| **MCP server** | The **MCP server (AI agents)** section and the buttons that connect a client |
| **Updates** | The optional update check and the **Check now** button |

During a session, the dialog opens again on the tab you used last. The app saves each change as
soon as you make it. The language, the startup suggestion of the AI search model, the MCP server
options and the update check go into a file named `settings.json`. The reading options stay in
the local storage of the app window.

## How do I open Settings?

Click the gear button in the top bar. On macOS you can also choose **Mbox Viewer › Preferences…**
or press `⌘,`. On Windows the menu item is **File › Settings…** and the shortcut is `Ctrl+,`. Press
`Esc` to close the dialog.

## Language options

| Option | Default | Effect |
|---|---|---|
| **System default (…)** | Selected | Uses French when the system language starts with `fr`, and English otherwise. The parentheses show the language it resolves to. |
| **English** | Not selected | Uses English in the interface and in the native menus and dialogs. |
| **Français** | Not selected | Uses French in the interface and in the native menus and dialogs. |

The change applies at once to the whole app. [Language and preferences](/docs/settings/language)
explains what the setting translates and what it leaves alone.

## Reading options

| Option | Default | Effect |
|---|---|---|
| **Show the reading pane** | Ticked | Shows the message list and the reading pane side by side. When unticked, an opened message replaces the list. |
| **Always show remote images** | Unticked | Loads images from the Internet in every HTML email. When unticked, the app blocks them until you click **Show images**. |

The top bar button **Hide reading pane** or **Show reading pane** toggles the first option. The
**Always show images** button in the reading pane ticks the second one.

## Local model options

The **Local model** section of the **AI search** tab installs and removes the optional model that
enables
[AI search](/docs/search/ai-search). The download is 149 MB, and the app never starts it
on its own.

| Item | Default | Effect |
|---|---|---|
| Status line | "Not installed. The download is 149 MB." | It shows the state of the model. During a download it reads "Downloading: 61 MB of 149 MB." with a progress bar, and once installed it gives the date of the installation. |
| **Install** | Not applicable | It downloads and installs the model in the background. **Cancel** stops the download, and the next **Install** resumes it. |
| **Download again** | Not applicable | It replaces the model files with a fresh copy and keeps the prepared data. It appears in place of **Install** when the model files cannot be read. |
| **Remove the model…** | Not applicable | It deletes the model and the prepared data of every mailbox after a confirmation. AI search stops until you install the model again, and the startup dialog no longer offers the model. |
| Preparation line | Not applicable | It shows how many mailboxes are prepared and the progress of the mailbox being prepared. For instance, it can read "Prepared: 3 of 4 mailboxes." and "Inbox: 12,000 of 50,000 messages." |
| **Suggest the installation at startup** | Ticked | It shows the dialog that offers the model once per start while the model is not installed, as soon as a mailbox is open. **Not now** in that dialog hides it for 7 days. The **AI search** button of the search bar opens the same dialog at any time. |

The section ends with the credits of the model. The model is potion-multilingual-128M by The Minish
Lab, published under the MIT licence, and its vocabulary comes from BAAI/bge-m3.

## MCP server options

The **MCP server (AI agents)** section of the **MCP server** tab controls the local server that AI
agents such as Claude
Desktop, Claude Code or Cursor use to search your mail.

<!-- screenshot: settings-mcp.png -->

| Option | Default | Effect |
|---|---|---|
| **Enable the MCP server** | Unticked | Turns the server on. The first time, the app creates a random access token of 64 hexadecimal characters. |
| **Mailboxes the agent may see** | None ticked | Lists the mailboxes opened in Mbox Viewer. The agent can search and read only the ticked ones. |
| **Allow changes to tags and folders** | Unticked | Lets the agent create tags and folders, tag messages and add messages to virtual folders or remove them. |
| **Export directory for attachments** | None | Sets the only folder where the agent may save attachments. **Choose…** picks a folder and **Clear** removes it. |
| **Access token** | Created on first enable | Shows the first 4 characters of the token. **Regenerate token…** replaces it after a confirmation. |
| **Show audit log** | Not applicable | Shows the file `mcp-audit.jsonl` in Finder or Explorer. |

> Warning: An email can contain instructions written for the agent, which is called prompt
> injection. With **Allow changes to tags and folders** on, such a message could make the agent tag
> or file your messages. Turn the option on only when you need it, and check what the agent does.

> Warning: The agent may write any attachment it reads into the export directory, including one
> that a malicious email asks for. Avoid a folder that opens, runs or syncs files automatically.

Changes to the policy apply on the next request of the agent. The first setup and a new token need
a restart of the client. A newly shared mailbox reaches the tools at once, but the resource list of
the client updates only after a restart.

## Connect a client buttons

The **Connect a client** part of the MCP section holds the buttons that hand the configuration to
a client. They stay disabled while the server is off.

| Button | What it does |
|---|---|
| **Export the Claude Desktop extension** | The button saves a `.mcpb` file. Its default name is `Mbox Viewer.mcpb` and it goes to your Downloads folder. Double-click it to install it in Claude Desktop. |
| **Copy token** | Copies the whole access token to the clipboard. Paste it when Claude Desktop asks for it. |
| **Copy for Claude Desktop** | Copies a JSON document with an `mcpServers` entry for `claude_desktop_config.json`. Cursor accepts the same JSON in `~/.cursor/mcp.json`. |
| **Copy for Claude Code** | Copies a `claude mcp add --scope user mbox-viewer` command that you run in a terminal. |
| **Copy for other clients** | Copies a generic command line that starts the server with the token in an environment variable. |

The last three buttons sit under **Other ways to connect**. Each copied text contains the absolute
path of the app and your token, so copy it again if you move the app.
[Set up Claude Desktop](/docs/mcp/claude-desktop) walks through the extension and the manual
method step by step.

> Note: On macOS the export button stays disabled while the app runs from a disk image or a
> quarantined download. Move Mbox Viewer to the Applications folder and open it from there.

## Updates options

The **Updates** tab tells you when a new version of Mbox Viewer is out. It never downloads or
installs anything. [Changelog and releases](/docs/about/changelog#how-do-i-install-a-new-version)
explains how to install a new version, and your mailboxes, tags and folders stay in place.

| Item | Default | Effect |
|---|---|---|
| **Tell me when a new version is out** | Unticked | When ticked, the app reads one small file on GitHub about 5 seconds after it opens. It skips this check when the last one is less than 24 hours old. A dialog then shows each newer version that you have not dismissed. |
| Version line | Not applicable | It shows the version that runs. For instance, it reads "You have {{version}}." |
| **Check now** | Not applicable | It checks at once, whether the checkbox is ticked or not. The button reads "Checking…" during the request. |
| Status line | Empty | It shows the result of the last check since the app opened. It reads "Up to date." or "The check failed. Try again later." When a newer version exists, it reads "Version X is out:" with the number of that version, followed by a **See the release** link that opens the release page in your browser. |

The request sends nothing about you or your mail. As for any web page, GitHub sees the IP address
of your computer. [Privacy and offline use](/docs/about/privacy#does-the-app-connect-to-the-internet)
lists this connection with the others.

When the startup check finds a newer version, a dialog titled "Mbox Viewer X is out" says which
version you have. It waits until no other dialog is open.

| Button | Effect |
|---|---|
| **Later** | It closes the dialog. The app does not announce this version again. `Esc` does the same. |
| **See the release** | It opens the release page in your browser and closes the dialog. The app does not announce this version again. |

A later version is announced once in the same way. The Updates tab still shows a version that you
dismissed when you click **Check now**.

## Where are settings stored?

Mbox Viewer keeps its data in two folders per platform. Your `.mbox` files are never modified.

| What | macOS | Windows |
|---|---|---|
| `settings.json` (language, AI search suggestion, MCP server and update check) | `~/Library/Application Support/com.mboxviewer.viewer/` | `%LOCALAPPDATA%\com.mboxviewer.viewer\` |
| Mailbox registry and indexes | same folder | same folder |
| Tags and virtual folders | same folder, `annotations/` | same folder, `annotations\` |
| AI search model, when installed | same folder, `models/` | same folder, `models\` |
| Logs | `~/Library/Logs/com.mboxviewer.viewer/` | `%LOCALAPPDATA%\com.mboxviewer.viewer\logs\` |
| MCP audit log | logs folder, `mcp-audit.jsonl` | logs folder, `mcp-audit.jsonl` |

On macOS the app writes `settings.json` with permissions that let only your account read it,
because the file holds the access token. Every write goes through a temporary file, so a crash
never leaves a half-written file.

## What does settings.json contain?

The file holds the language, the startup suggestion of the AI search model, the MCP server
policy and the update check. A missing file means default settings. A
corrupt file also means default settings, and the app writes a warning in its log.

| Field | Values | Default |
|---|---|---|
| `language` | `"system"`, `"en"` or `"fr"` | `"system"` |
| `mcp.enabled` | `true` or `false` | `false` |
| `mcp.token` | 64 lowercase hexadecimal characters, or `null` | `null` until the server is first enabled |
| `mcp.allowed_mailboxes` | List of mailbox identifiers | Empty list |
| `mcp.allow_writes` | `true` or `false` | `false` |
| `mcp.export_dir` | Absolute path of a folder, or `null` | `null` |
| `model.prompt` | `"ask"` or `"never"` | `"ask"` |
| `model.snoozed_until` | Unix time in seconds until which the startup dialog stays hidden, or `null` | `null` |
| `model.status` | `"not_installed"`, `"installing"`, `"installed"` or `"failed"` | `"not_installed"` |
| `model.installed_at` | Unix time in seconds of the installation, or `null` | `null` |
| `updates.check` | `true` or `false`. It is the checkbox **Tell me when a new version is out**. | `false` |
| `updates.skipped` | The version of the last update dialog you closed, or `null` | `null` |
| `updates.last_checked` | Unix time in seconds of the last check, or `null` | `null` |

Here is a file with the server enabled and one mailbox shared:

```json
{
  "language": "fr",
  "mcp": {
    "enabled": true,
    "token": "<64 hexadecimal characters>",
    "allowed_mailboxes": ["<mailbox id>"],
    "allow_writes": false,
    "export_dir": null
  },
  "model": {
    "status": "not_installed",
    "prompt": "ask",
    "installed_at": null,
    "snoozed_until": null
  },
  "updates": {
    "check": false,
    "skipped": null,
    "last_checked": null
  }
}
```

The app manages the `model` object itself. It changes `model.prompt` and `model.snoozed_until`
through the buttons of the startup dialog and the checkbox of the **Local model** section, and it
keeps its own `model.status` and `model.installed_at` when a setting changes. In the same way,
the app writes `updates.last_checked` after each check, successful or not, and keeps it when a
setting changes. `updates.skipped` changes when you close the update dialog.

> Warning: A token that is not exactly 64 lowercase hexadecimal characters turns the server off.
> Edit the file only while Mbox Viewer is closed, and prefer the Settings dialog when you can.

## Which folders can be the export directory?

The export directory must be an existing folder given by its absolute path. Mbox Viewer refuses the
following locations and shows "The export folder must be an existing folder, other than the disk
root, your home folder or the app data folders."

- The root of a disk is refused.
- Your home folder itself is refused. Any folder under a hidden folder of your home, such as
  `~/.ssh`, is refused too.
- Startup folders are refused. On macOS these are `~/Library/LaunchAgents`,
  `~/Library/LaunchDaemons`, `~/Library/StartupItems` and their counterparts under `/Library`. On
  Windows these are the per-user and common Startup folders.
- The app data folder and the logs folder of Mbox Viewer are refused, and so is any folder inside
  them.

A subfolder of your Documents folder that you created for this purpose works well.

## What else does the app remember?

A few conveniences are remembered outside the Settings dialog, in the local storage of the app
window.

| Item | What is kept |
|---|---|
| Sort order | The app keeps the last choice among **Newest**, **Oldest** and **Relevance**. The default is **Newest**. |
| Last mailbox | The mailbox that was selected when you closed the app opens again at the next start. |
| Recent searches | The app keeps the last 10 searches and lists them under **Recent searches** in the search box. |
| Recently opened | The welcome screen lists the last 8 mbox files you opened under **Recently opened**. |
| **AI search** button | The app keeps the state of the **AI search** button of the search bar. It is off by default. |

## How do I reset the settings?

1. Quit Mbox Viewer.
2. Delete `settings.json` from the app data folder listed above.
3. Open Mbox Viewer again. The language goes back to **System default** and the MCP server is off.
   The AI search model stays installed.

Deleting the file also deletes the MCP access token. When you turn the server on again, the app
creates a new token, and each client you connected needs it. Your mailboxes, indexes, tags and
virtual folders stay where they are.
