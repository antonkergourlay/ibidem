---
title: Install Mbox Viewer on macOS
description: Install Mbox Viewer on macOS 10.15 or later from the .dmg, then clear the Gatekeeper warning on first launch with one Terminal command.
section: getting-started
order: 1
updated: 2026-12-07
related:
  - getting-started/open-your-first-mbox
  - getting-started/where-your-data-lives
  - getting-started/install-windows
  - getting-started/install-linux
  - mcp/claude-desktop
faq:
  - q: Which versions of macOS does Mbox Viewer support?
    a: >-
      Mbox Viewer supports macOS 10.15 Catalina and every later version. The `.dmg` contains a
      universal binary, so the same app runs natively on Intel and Apple Silicon Macs.
  - q: Why does macOS say that Mbox Viewer is damaged?
    a: >-
      macOS shows this message because the app is not signed with an Apple Developer ID and the
      download carries the quarantine flag. Run `xattr -cr "/Applications/Mbox Viewer.app"` in
      Terminal and open the app again. The app itself is intact.
  - q: Is the xattr command safe to run?
    a: >-
      Yes. The command removes the extended attributes, including the quarantine flag, from the
      `Mbox Viewer.app` bundle and from the files inside it. It changes nothing else on your Mac.
  - q: Does Mbox Viewer need an Internet connection?
    a: >-
      No. Mbox Viewer works offline and has no account and no telemetry. It connects to the
      network only when you click something or turn an option on, for example to download the
      optional AI search model. [Privacy and offline use](/docs/about/privacy) lists every
      connection.
  - q: How do I update Mbox Viewer on a Mac?
    a: >-
      Download the new `.dmg` from the releases page and drag the app into Applications again to
      replace the old copy. If macOS blocks the new copy, run the `xattr` command once more. A new
      version may rebuild the search indexes on its first launch, and your tags and virtual folders
      are kept.
  - q: How do I uninstall Mbox Viewer?
    a: >-
      Delete `/Applications/Mbox Viewer.app`. To remove its data as well, delete
      `~/Library/Application Support/com.mboxviewer.viewer/` and `~/Library/Logs/com.mboxviewer.viewer/`.
      The first folder holds the indexes, the settings, the tags and the virtual folders.
  - q: Can I open an mbox file with a double-click?
    a: >-
      Yes. The app registers itself for `.mbox` files, so a double-click on one opens it in Mbox
      Viewer. You can also drop a file onto the window or use the Open button.
  - q: How do I check that the download is genuine?
    a: >-
      Compare the SHA-256 checksum of the `.dmg` with the `SHA256SUMS.txt` file attached to the
      release. Run `shasum -a 256` on the file in Terminal and check that the result matches the
      line for that file.
  - q: Why should the app run from the Applications folder?
    a: >-
      AI agents start Mbox Viewer from the path you give them when you connect a client. A copy
      opened from the disk image or from Downloads runs from a temporary path that changes, and the
      Settings dialog warns you about it.
  - q: Is Mbox Viewer free?
    a: >-
      Yes. Mbox Viewer is free and open source under the MIT license. The source code and every
      release are on GitHub.
---

Mbox Viewer runs on macOS 10.15 Catalina and later, on Intel and Apple Silicon Macs. You install
it from a disk image. The first launch needs one extra step because the app is not signed with an
Apple Developer ID.

## What do I download?

Download `Mbox Viewer_<version>_universal.dmg` from the
[latest release](https://github.com/baptgb/mbox-viewer/releases/latest). The same file works on
Intel and Apple Silicon Macs because it contains a universal binary.

| Item | Value |
|---|---|
| macOS versions | 10.15 Catalina or later |
| Processors | Intel and Apple Silicon (universal binary) |
| File | `Mbox Viewer_<version>_universal.dmg` |
| Checksums | `SHA256SUMS.txt`, attached to each release |
| Price | Free (MIT license) |

## How do I install the app?

1. Open the `.dmg` file you downloaded.
2. Drag **Mbox Viewer** onto the **Applications** folder.
3. Eject the disk image, then open Mbox Viewer from Applications.

Always start the app from Applications. A copy started from the disk image disappears when you
eject it, and an AI agent configured from that copy stops working. The location also matters when
you [set up Claude Desktop](/docs/mcp/claude-desktop).

## Why does macOS block the first launch?

The app is signed ad hoc only, so Gatekeeper refuses to open it the first time. macOS shows a
warning, or it says that the app "is damaged". The app is not damaged. Clear the block once with
one of the three methods below, and later launches work normally.

### Method 1: Terminal (recommended)

Open Terminal and run this command:

```sh
xattr -cr "/Applications/Mbox Viewer.app"
```

The command removes the quarantine flag that macOS adds to downloaded files. It also fixes the
"is damaged" message.

### Method 2: Control-click (macOS 14 and earlier)

Control-click the app in Applications and choose **Open**. Then click **Open** again in the
dialog that appears.

### Method 3: Privacy & Security (macOS 15 and later)

Try to open the app once and close the warning. Then open
**System Settings › Privacy & Security** and click **Open Anyway**.

> Note: Mbox Viewer has no account and no telemetry. It connects to the network only when you click
> something or turn an option on, and
> [Privacy and offline use](/docs/about/privacy#does-the-app-connect-to-the-internet) lists every
> connection. Your mail stays on your Mac after the installation.

## How do I check the download?

Each release includes a `SHA256SUMS.txt` file. Run `shasum -a 256` on the `.dmg` in Terminal
and compare the result with the matching line of that file:

```sh
shasum -a 256 ~/Downloads/Mbox\ Viewer_*_universal.dmg
```

## How do I update or uninstall the app?

To update, download the new `.dmg` and drag Mbox Viewer into Applications again. Finder asks
whether to replace the existing copy. Run the `xattr` command again if macOS blocks the new copy.
A new version can rebuild the search indexes the first time you open each mailbox. Your tags and
virtual folders are kept. If you use the Claude Desktop extension, export it again after the
update.

To uninstall, quit the app and delete `/Applications/Mbox Viewer.app`. The app leaves two folders
behind, which you can delete as well:

| What | Location |
|---|---|
| Indexes, settings, tags and virtual folders | `~/Library/Application Support/com.mboxviewer.viewer/` |
| Logs and the MCP audit log | `~/Library/Logs/com.mboxviewer.viewer/` |

The app opens your `.mbox` files read-only and never modifies them. The indexes can always be
rebuilt. Tags and virtual folders cannot, so back up the `annotations` folder if you care about
them. [Where your data lives](/docs/getting-started/where-your-data-lives) describes every file.

## What do I do next?

Open an `.mbox` file with the **Open** button, with `⌘O`, or by dropping it onto the window.
[Open your first mbox](/docs/getting-started/open-your-first-mbox) walks through the first
indexing. To let an AI agent search your archive, follow
[Set up Claude Desktop](/docs/mcp/claude-desktop).
