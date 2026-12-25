---
title: Install Mbox Viewer on Windows
description: Install Mbox Viewer on Windows 10 or 11 (x64) without administrator rights, and get past the SmartScreen warning that the unsigned installer triggers.
section: getting-started
order: 2
updated: 2026-12-07
related:
  - getting-started/open-your-first-mbox
  - getting-started/where-your-data-lives
  - getting-started/install-macos
  - getting-started/install-linux
  - mcp/claude-desktop
faq:
  - q: Which versions of Windows does Mbox Viewer support?
    a: >-
      Mbox Viewer supports Windows 10 and Windows 11 on x64 processors. Each release offers one Windows installer named `Mbox Viewer_<version>_x64-setup.exe`.
  - q: Do I need administrator rights to install Mbox Viewer?
    a: >-
      No. The installer installs the app for the current Windows user only. It never asks for
      administrator rights, so it also works on a computer where your account is a standard user.
  - q: Why does Windows say that it protected my PC?
    a: >-
      Windows SmartScreen shows "Windows protected your PC" because the installer is not signed with
      an Authenticode certificate. Click **More info**, check that the app name is the installer you
      downloaded, then click **Run anyway**.
  - q: What is WebView2 and why does the installer download it?
    a: >-
      WebView2 is the Microsoft runtime that draws the interface of Mbox Viewer. Windows 11 and most
      Windows 10 installations already have it. When it is missing, the installer downloads it, and
      only that step needs an Internet connection.
  - q: Does Mbox Viewer send my mail anywhere?
    a: >-
      No. Mbox Viewer has no account and no telemetry, and your mailboxes and their indexes stay on
      your computer. It connects to the network only when you click something or turn an option
      on. [Privacy and offline use](/docs/about/privacy) lists every connection.
  - q: How do I update Mbox Viewer on Windows?
    a: >-
      Download the installer of the new version and run it. Your mailboxes, tags, virtual folders
      and settings are kept, and a new version may rebuild the search indexes when you open each
      mailbox.
  - q: How do I uninstall Mbox Viewer on Windows?
    a: >-
      Open **Settings › Apps**, select **Mbox Viewer** and choose **Uninstall**. To remove the
      indexes, settings, tags, folders and logs as well, tick **Delete the application data** in the
      uninstaller or delete `%LOCALAPPDATA%\com.mboxviewer.viewer\` afterwards.
  - q: What happens when I double-click a second mbox file while the app is open?
    a: >-
      The running window opens the file. Mbox Viewer runs as a single instance, so a second
      double-click hands the file to the window that is already open instead of starting a second
      copy.
  - q: How do I check that the installer is genuine?
    a: >-
      Compare its SHA-256 checksum with the `SHA256SUMS.txt` file attached to the release. In
      PowerShell, run `Get-FileHash -Algorithm SHA256` on the installer and compare the hash with
      the line for that file.
  - q: Can the installer be used in French?
    a: >-
      Yes. The installer is available in English and French. The app itself follows the Windows
      display language, and you can pick **English** or **Français** later in Settings.
---

Mbox Viewer runs on Windows 10 and Windows 11 (x64). You install it with a setup program that
needs no administrator rights. The installer is not signed, so SmartScreen shows a warning the
first time, and two clicks get past it.

## What do I download?

Download `Mbox Viewer_<version>_x64-setup.exe` from the
[latest release](https://github.com/baptgb/mbox-viewer/releases/latest).

| Item | Value |
|---|---|
| Windows versions | Windows 10 and Windows 11 |
| Processor | x64 |
| File | `Mbox Viewer_<version>_x64-setup.exe` |
| Installation scope | Current user, no administrator rights |
| Installer languages | English and French |
| Checksums | `SHA256SUMS.txt`, attached to each release |
| Price | Free (MIT license) |

## How do I install the app?

1. Run `Mbox Viewer_<version>_x64-setup.exe` from your Downloads folder.
2. If SmartScreen shows "Windows protected your PC", click **More info**, then **Run anyway**.
3. Follow the installer. It installs Mbox Viewer for your Windows account only.
4. If the WebView2 runtime is missing, the installer downloads it. This is the only step that
   needs an Internet connection.
5. Start Mbox Viewer from the Start menu.

> Warning: The installer is unsigned because the project has no Authenticode certificate.
> Download it only from the
> [GitHub releases page](https://github.com/baptgb/mbox-viewer/releases) and check its
> checksum if you got it from anywhere else.

## How do I check the download?

Each release includes a `SHA256SUMS.txt` file. Open PowerShell and run this command, then compare
the hash with the line of `SHA256SUMS.txt` for the same file:

```powershell
Get-FileHash -Algorithm SHA256 "$env:USERPROFILE\Downloads\Mbox Viewer_*_x64-setup.exe"
```

## Which files does the app open?

The installer associates `.mbox` files with Mbox Viewer, so a double-click on one opens it. The
app accepts `.mbox` and `.mbx` files from **File › Open…** (`Ctrl+O`), from the **Open** button
and by drag and drop. It also imports the `.eml` files you open or drop the same way, and the folders you drop onto the
window. Windows hides file extensions by default. If a Thunderbird or Apple Mail
export has no extension, show the extensions in File Explorer before you rename the file.
[Open your first mbox](/docs/getting-started/open-your-first-mbox) covers each way to open a file.

## Where does the app keep its data on Windows?

| What | Location |
|---|---|
| Indexes, settings, tags and virtual folders | `%LOCALAPPDATA%\com.mboxviewer.viewer\` |
| Logs and the MCP audit log | `%LOCALAPPDATA%\com.mboxviewer.viewer\logs\` |
| Attachments you open (temporary) | `%TEMP%\mbox-viewer-attachments\` |

The data lives in the local profile rather than the roaming one, because the indexes are large
and can be rebuilt. [Where your data lives](/docs/getting-started/where-your-data-lives)
describes every file.

## How do I update or uninstall the app?

To update, run the installer of the new version. Your mailboxes, tags, virtual folders and
settings stay in place. A new version can rebuild the indexes the first time you open each
mailbox. If you use the Claude Desktop extension, export it again from Settings after the update.

To uninstall, open **Settings › Apps**, select **Mbox Viewer** and choose **Uninstall**. By default
the uninstaller leaves your data in place. Tick **Delete the application data** in the uninstaller,
or delete `%LOCALAPPDATA%\com.mboxviewer.viewer\` afterwards, to remove it.

## Is there anything special for AI agents on Windows?

An AI agent starts Mbox Viewer from the path of its executable, which is named `mbox-viewer.exe`. If that path
contains `"`, `%`, `$` or a backtick, it cannot be quoted safely in a command line. Settings then
offers only **Export the Claude Desktop extension** and **Copy for Claude Desktop**. Install the
app in a folder without these characters if you need the command-line options. The extension is
installed as described in [Set up Claude Desktop](/docs/mcp/claude-desktop).

## What do I do next?

Open **Settings** with **File › Settings…** (`Ctrl+,`) to pick the language, or open your first
archive with `Ctrl+O`. The guide [Open your first mbox](/docs/getting-started/open-your-first-mbox)
continues from here.
