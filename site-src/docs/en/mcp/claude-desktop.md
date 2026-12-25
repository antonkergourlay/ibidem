---
title: Set up Claude Desktop
description: Connect Claude Desktop to Mbox Viewer in three steps. Export the .mcpb extension from Settings, install it with a double-click and paste the token.
section: mcp
order: 2
updated: 2026-12-03
related:
  - mcp/overview
  - mcp/permissions
  - mcp/tools
  - getting-started/install-macos
  - getting-started/install-linux
screenshots:
  - file: settings-mcp.png
    alt: Mbox Viewer Settings dialog with Enable the MCP server ticked, one mailbox shared and the Export the Claude Desktop extension button
    caption: The MCP server (AI agents) section shows the server enabled and one mailbox shared with the agent.
faq:
  - q: Does Mbox Viewer need to be open for Claude to use it?
    a: >-
      No. Claude Desktop starts its own copy of the server, which reads the indexes, tags and
      folders of the app whether Mbox Viewer is open or not. Open each mailbox in Mbox Viewer at
      least once so that it is indexed.
  - q: Where do I find the access token?
    a: >-
      Click **Copy token** in the **MCP server (AI agents)** section of Settings. The section shows
      only the first 4 characters of the token, and the button copies the whole token to the
      clipboard.
  - q: Why is the Export the Claude Desktop extension button disabled?
    a: >-
      The button stays disabled while the server is off or while the app runs from a temporary
      location. Tick **Enable the MCP server**. On macOS, move Mbox Viewer to Applications and open
      it from there before you export.
  - q: Do I need to export the extension again after updating Mbox Viewer?
    a: >-
      Yes. Export and install the extension again after each update so that Claude Desktop and the
      app run the same version. The token stays the same. An extension exported before version
      0.7.0 cannot read the tags and folders of a mailbox that has a dynamic folder.
  - q: Claude Desktop asks for the token again after an update. Is that normal?
    a: >-
      Yes. Installing a new version of the extension can ask for its settings again. Click
      **Copy token** in Mbox Viewer and paste it, because the token only changes when you click
      **Regenerate token…**.
  - q: The tools answer invalid_token. What happened?
    a: >-
      The token was regenerated in Mbox Viewer, so the one stored in Claude Desktop no longer
      matches. Click **Copy token** and paste the new token into the extension settings in Claude
      Desktop.
  - q: Why does a mailbox I shared not appear in Claude?
    a: >-
      The tools see a newly shared mailbox at once, but the resource list of Claude Desktop
      updates only after a restart. Quit Claude completely and open it again.
  - q: Can Claude delete or modify my emails?
    a: >-
      No. The server opens the `.mbox` files read-only and has no tool that deletes a message. With
      **Allow changes to tags and folders** on, Claude can create tags and folders, tag messages
      and add messages to virtual folders or remove them.
  - q: Where are the Claude Desktop logs for the server?
    a: >-
      On macOS the logs are in `~/Library/Logs/Claude/`, and on Windows they are in
      `%APPDATA%\Claude\logs\`. The extension writes to a file whose name contains Mbox Viewer.
  - q: Does the Claude Desktop extension work on Linux?
    a: >-
      Yes, with a Claude Desktop build that runs on Linux. Export the extension from the app, or
      download `Mbox Viewer_<version>_linux.mcpb`, whose server needs the WebKitGTK 4.1 libraries
      on the computer.
  - q: How do I stop Claude from reading my mail?
    a: >-
      Untick the mailboxes or turn off **Enable the MCP server** in Settings. The change applies on
      the next request of the agent. The token is kept, so turning the server on again needs no
      change in Claude Desktop.
---

Claude Desktop connects to Mbox Viewer through an extension file that you export from the app.
You install the file with a double-click and paste an access token. Claude can then search and
read the mailboxes you shared, and no configuration file needs editing.

## What do I need before I start?

- You need Mbox Viewer 0.4.1 or later. Version 0.4.0 added the MCP server, and version 0.4.1
  added the extension export. On macOS the app must sit in the Applications folder
  ([Install on macOS](/docs/getting-started/install-macos) explains why).
- Claude Desktop must be installed on the same computer. On Linux, the extension works with a
  Claude Desktop build that runs on Linux, and [Claude Code](/docs/mcp/claude-code) is the other
  option there.
- At least one mailbox must be open in Mbox Viewer and fully indexed. The server never indexes a
  file itself.

## Step 1: turn on the MCP server

1. Open **Settings** with the gear button in the top bar. You can also press `⌘,` on macOS or
   `Ctrl+,` on Windows and Linux.
2. In the **MCP server (AI agents)** section, tick **Enable the MCP server**. The app creates a
   random access token of 64 hexadecimal characters.
3. Under **Mailboxes the agent may see**, tick each mailbox that Claude may search. Nothing is
   shared until you tick one.
4. Leave **Allow changes to tags and folders** off unless you want Claude to tag and file
   messages.

<!-- screenshot: settings-mcp.png -->

## Step 2: export and install the extension

1. Under **Connect a client**, click **Export the Claude Desktop extension** and save the file.
   Its default name is `Mbox Viewer.mcpb`, and it goes to your Downloads folder.
2. Double-click the `.mcpb` file. Claude Desktop opens and shows its install dialog.
3. Click **Install**.

<!-- Maintainer: a capture of the Claude Desktop install dialog can go here. -->

The file holds a copy of the Mbox Viewer executable, a manifest and an icon. It never contains the
token.

> Warning: On macOS the export is refused while the app runs from the disk image, from an external
> disk or from a quarantined download. Move Mbox Viewer to Applications, open it from there and
> export again.

## Step 3: paste the access token

Claude Desktop asks for the access token after the installation. Go back to Mbox Viewer and click
**Copy token** in the same section. Paste the token into the Claude Desktop form, save it and
check that the extension is enabled.

Claude can now use the Mbox Viewer tools. Ask it to find the invoices you received in 2024, for
instance, or to summarize a thread.

## Can I download the extension instead of exporting it?

Yes. Each release on the [releases page](https://github.com/baptgb/mbox-viewer/releases) has one
bundle per platform:

| System | Bundle |
|---|---|
| macOS | `Mbox Viewer_<version>_macos.mcpb` |
| Windows | `Mbox Viewer_<version>_windows.mcpb` |
| Linux | `Mbox Viewer_<version>_linux.mcpb` |

Take the one that matches the version of your installed app, then follow steps 2 and 3. The Linux
bundle holds the plain `mbox-viewer` executable, which needs the WebKitGTK 4.1 libraries on the
computer (`libwebkit2gtk-4.1-0` on Debian and Ubuntu). The `.deb` package installs them. With the
AppImage only, install them or export the extension from the app, which then copies the AppImage
file into the bundle. That bundle weighs about as much as the AppImage, roughly 100 MB, and the
server mounts it with FUSE 2 each time Claude Desktop starts it. Without FUSE 2 the server cannot
start, so install the FUSE 2 library described in
[Install on Linux](/docs/getting-started/install-linux) before you export it.

> Warning: A bundle downloaded on macOS carries the quarantine flag of the download, and macOS
> can refuse to run the server inside it. A bundle exported from the app has no such flag, so the
> export is the safer choice on a Mac.

## How do I configure Claude Desktop by hand?

The configuration file is the alternative to the extension. Use one method only, because Claude
shows two servers when both are set up.

1. In Claude Desktop, open
   **Settings › Desktop App › Extensions › Manage › Local MCP Server › Edit Config**. Claude
   Desktop creates `claude_desktop_config.json` if needed and shows it in Finder or Explorer.
2. In Mbox Viewer, open **Other ways to connect** and click **Copy for Claude Desktop**.
3. Add the `mcpServers` key at the top level of the file and keep the keys already there. If the
   file is empty, paste the copied text as it is.
4. Save the file and quit Claude completely before you open it again. On macOS press `⌘Q`. On
   Windows and Linux use **File › Exit** or the tray icon, because closing the window is not
   enough.

| System | Configuration file |
|---|---|
| macOS | `~/Library/Application Support/Claude/claude_desktop_config.json` |
| Windows | `%APPDATA%\Claude\claude_desktop_config.json` |
| Linux | `~/.config/Claude/claude_desktop_config.json` |

A file that already holds preferences looks like this after the change:

```json
{
  "preferences": {
    "menuBarEnabled": false
  },
  "mcpServers": {
    "mbox-viewer": {
      "command": "/Applications/Mbox Viewer.app/Contents/MacOS/mbox-viewer",
      "args": ["--mcp"],
      "env": { "MBOX_VIEWER_MCP_TOKEN": "<token>" }
    }
  }
}
```

On Windows the copied text already doubles the backslashes of the path, as JSON requires.

On Linux, `command` is `/usr/bin/mbox-viewer` for the `.deb` package. For the AppImage, it is the
path of the `.AppImage` file, and **Copy for Claude Desktop** writes that path even though the app
runs from a temporary mount point. Keep the AppImage at a fixed path, because moving or renaming it
breaks the configuration. The AppImage needs FUSE 2 at each server start. Without FUSE 2, add
`"APPIMAGE_EXTRACT_AND_RUN": "1"` to the `env` block next to the token, so that the server unpacks
itself into a temporary folder instead.

## What can Claude do with my mailboxes?

Claude searches the shared mailboxes with the same operators as the app, reads messages and
threads, and lists labels, tags and folders. Changes to tags and virtual folders need
**Allow changes to tags and folders** to be on. Attachments are saved only into the
**Export directory for attachments** that you choose. The app records every request in
`mcp-audit.jsonl` in its logs folder, and that log never contains message content. Every tool appears in the
[Tools reference](/docs/mcp/tools), and each setting has its reason in
[Permissions and the security model](/docs/mcp/permissions).

> Warning: What Claude reads goes to its model provider, as with any file you give it. An email
> can also contain instructions aimed at the agent (prompt injection), so leave changes and the
> export directory off unless you need them.
