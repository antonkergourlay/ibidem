---
title: The app does not open
description: Mbox Viewer is unsigned, so macOS and Windows block its first launch, and the Linux AppImage needs FUSE. This page gives the fix for each symptom.
section: troubleshooting
order: 1
updated: 2026-12-06
related:
  - getting-started/install-macos
  - getting-started/install-windows
  - getting-started/install-linux
  - getting-started/open-your-first-mbox
  - troubleshooting/report-a-problem
  - command-line/overview
faq:
  - q: Why does macOS say that Mbox Viewer is damaged?
    a: >-
      macOS says this because the app is signed ad hoc only and the download carries the
      quarantine flag. The app is intact. Run `xattr -cr "/Applications/Mbox Viewer.app"` in
      Terminal, then open the app again.
  - q: Why does Windows show "Windows protected your PC"?
    a: >-
      Windows SmartScreen shows this warning because the installer has no Authenticode
      signature. Click **More info**, then **Run anyway**. The warning appears for the installer
      only.
  - q: Do I need administrator rights to install Mbox Viewer on Windows?
    a: >-
      No. The installer puts the app in your user account without administrator rights. It needs
      an Internet connection only when the WebView2 runtime is missing.
  - q: Why does nothing happen when I start Mbox Viewer a second time?
    a: >-
      Only one copy of Mbox Viewer runs at a time. A second launch brings the window of the
      running copy to the front and quits. Check the windows behind the active one, or click the
      app icon in the Dock or the taskbar.
  - q: Which systems can run Mbox Viewer?
    a: >-
      Mbox Viewer runs on macOS 10.15 Catalina or later, on Intel and Apple Silicon Macs. It also
      runs on Windows 10 and Windows 11 in their x64 editions, and on x86_64 Linux distributions
      with glibc 2.35 or later, such as Ubuntu 22.04 and Debian 12.
  - q: Why does the Linux AppImage not start?
    a: >-
      The AppImage is either not executable or missing FUSE 2. Run `chmod +x` on the file, then
      install `libfuse2` (`libfuse2t64` on Ubuntu 24.04), or start it with
      `--appimage-extract-and-run`.
  - q: Why is the window blank on Linux?
    a: >-
      Some graphics drivers fail with the GPU renderer of WebKitGTK. Start the app with the
      variable `WEBKIT_DISABLE_DMABUF_RENDERER=1`. The command
      `WEBKIT_DISABLE_DMABUF_RENDERER=1 mbox-viewer` does it for the `.deb` package.
  - q: Why does a double-click on my mail file not open Mbox Viewer?
    a: >-
      The app is associated with the `.mbox` extension only. A Thunderbird folder file or the
      `mbox` file inside an Apple Mail export has no extension, so copy it and rename the copy to
      something like `Inbox.mbox`.
  - q: Where is the log file of the app?
    a: >-
      The log file is `Mbox Viewer.log` in the logs folder. That folder is
      `~/Library/Logs/com.mboxviewer.viewer/` on macOS,
      `%LOCALAPPDATA%\com.mboxviewer.viewer\logs\` on Windows and
      `~/.local/share/com.mboxviewer.viewer/logs/` on Linux.
  - q: Does reinstalling the app delete my tags and folders?
    a: >-
      No. Reinstalling replaces the app only. The indexes, the settings, the tags and the virtual
      folders stay in the data folder, which the installer does not touch.
  - q: What do I do if none of these fixes work?
    a: >-
      Open an issue on GitHub with your app version, your system version, the steps you took and
      the last lines of the log file. [Report a problem](/docs/troubleshooting/report-a-problem)
      gives the full list of details to include.
  - q: Why does Mbox Viewer say that a command is using its data folder?
    a: >-
      A command of the command line, such as `mbox-viewer --index` or `mbox-viewer --update`, holds
      the data folder, and the app cannot use it at the same time. The message names the command,
      its process number and its start time. Wait for the command to finish or stop it with Ctrl-C,
      then open Mbox Viewer again.
---

When Mbox Viewer does not start, the cause is almost always the operating system. The app is not
signed with an Apple Developer ID or a Windows Authenticode certificate, so macOS Gatekeeper and
Windows SmartScreen block its first launch until you allow it once. On Windows the app also needs
the WebView2 runtime to draw its window. On Linux, the AppImage must be made executable and needs
FUSE 2. Find your symptom in the table below and apply the fix.
Later launches work normally.

## Which symptom do I see?

| Symptom | Cause | Fix |
|---|---|---|
| macOS says that "Mbox Viewer" is damaged and can't be opened. | The download carries the quarantine flag and the app is signed ad hoc only. | Run the `xattr` command shown below. |
| macOS refuses to open the app from an unidentified developer. | Gatekeeper blocks unsigned apps on their first launch. | Allow the app once with one of the methods below. |
| Windows shows "Windows protected your PC" when you run the installer. | The installer has no Authenticode signature. | Click **More info**, then **Run anyway**. |
| The Windows installer stops while it downloads a component. | The WebView2 runtime is missing and the computer is offline. | Connect to the Internet and run the installer again. |
| A double-click on the Linux AppImage does nothing. | The downloaded file is not executable. | Run `chmod +x` on the file, as shown below. |
| The AppImage stops with a message about `libfuse.so.2` or FUSE. | The distribution has no FUSE 2 library. | Install the FUSE 2 package, or use `--appimage-extract-and-run`. |
| The AppImage stops with `version 'GLIBC_2.35' not found`. | The distribution is older than Ubuntu 22.04 or Debian 12, so its glibc is too old. | Upgrade to a release with glibc 2.35 or later, or build the app from source. |
| The `.deb` package does not install because `libwebkit2gtk-4.1-0` is missing. | The distribution is too old, or the package was installed with `dpkg -i`. | Use `sudo apt install` on Ubuntu 22.04, Debian 12 or later. |
| The window opens but stays blank on Linux. | The graphics driver fails with the GPU renderer of WebKitGTK. | Start the app with `WEBKIT_DISABLE_DMABUF_RENDERER=1`. |
| A second launch shows nothing new. | Mbox Viewer is already running. | Switch to the open window. |
| A double-click on a mail file opens another program. | The file has no `.mbox` extension. | Rename a copy of the file to `Name.mbox`. |

## How do I fix "is damaged" on macOS?

Open Terminal and run this command:

```sh
xattr -cr "/Applications/Mbox Viewer.app"
```

The command removes the quarantine flag that macOS adds to downloaded files. It changes nothing
else, and the app opens normally afterwards. If you keep the app in another folder, replace the
path with the real location of `Mbox Viewer.app`.

## How do I allow the app without Terminal on macOS?

The method depends on your macOS version:

1. On macOS 14 and earlier, Control-click the app in Applications and choose **Open**. Then click
   **Open** again in the dialog.
2. On macOS 15 and later, try to open the app once and close the warning. Then open
   **System Settings › Privacy & Security** and click **Open Anyway**.

> Note: Run the app from the Applications folder and not from the disk image. A copy started from
> the `.dmg` disappears when you eject it. An AI agent configured from that copy then stops
> working until you [set up Claude Desktop](/docs/mcp/claude-desktop) again from Applications.

## How do I get past SmartScreen on Windows?

Run `Mbox Viewer_<version>_x64-setup.exe`. When SmartScreen shows "Windows protected your PC",
click **More info** and then **Run anyway**. The installer works for your account only and asks
for no administrator rights.

The installer checks for the **WebView2** runtime, which draws the window of the app. Windows 11
and most Windows 10 installations already have it. When it is missing, the installer downloads
it, so the computer needs an Internet connection during that step. If the installer failed
offline, connect the computer and run the installer again.

## How do I start the AppImage on Linux?

A downloaded AppImage is not executable. Make it executable once, then start it:

```sh
chmod +x ~/Applications/"Mbox Viewer_<version>_amd64.AppImage"
~/Applications/"Mbox Viewer_<version>_amd64.AppImage"
```

An AppImage mounts itself with FUSE 2. When the terminal shows a message such as
`dlopen(): error loading libfuse.so.2`, install the FUSE 2 library of your distribution:

| Distribution | Command |
|---|---|
| Ubuntu 24.04 or later | `sudo apt install libfuse2t64` |
| Ubuntu 22.04, Debian 12, Linux Mint 21 | `sudo apt install libfuse2` |
| Fedora | `sudo dnf install fuse-libs` |
| Arch Linux | `sudo pacman -S fuse2` |

When you cannot install packages, add `--appimage-extract-and-run` after the file name. The
AppImage then unpacks itself into a temporary folder at each launch and needs no FUSE.

If the window opens but stays white or grey, the graphics driver fails with the GPU renderer of
WebKitGTK. This happens with some NVIDIA drivers. Start the app with this variable set:

```sh
WEBKIT_DISABLE_DMABUF_RENDERER=1 ~/Applications/"Mbox Viewer_<version>_amd64.AppImage"
```

With the `.deb` package, run `WEBKIT_DISABLE_DMABUF_RENDERER=1 mbox-viewer` instead.
[Install on Linux](/docs/getting-started/install-linux) covers both files in detail.

## Why does a second launch do nothing?

Mbox Viewer runs as a single copy. When you start it while it is already running, the new process
brings the existing window to the front, passes it any `.mbox` file you double-clicked, and quits.
Check the windows behind the active one. You can also click the app icon in the Dock on macOS, in
the taskbar on Windows or in the dock or panel of your Linux desktop.

A second safeguard protects the data folder. The app takes a lock on the `.lock` file of its data
folder at startup and writes the note `.lock-owner.json` that names it. If another process holds
that lock, the app opens no window and shows a message instead. When that process is a
[command line](/docs/command-line/overview) command that changes the mailbox list, such as
`mbox-viewer --index`, the message names the command, its process number and its start time. Wait
for the command to finish or stop it, then open Mbox Viewer again. When the message says that
another Mbox Viewer process uses the folder, quit every Mbox Viewer process in Activity Monitor,
Task Manager or the system monitor of Linux, then start the app again.

## Which files does the app open?

The app opens files with the `.mbox` or `.mbx` extension. A double-click works for `.mbox` files
on both systems because the installer associates that extension with Mbox Viewer. The app also
imports `.eml` and `.emlx` files and folders of them, as described in
[Open .eml files, folders and Maildir](/docs/getting-started/open-eml-files-and-folders). A file with any
other extension is refused with a message that names the file.

Thunderbird stores each folder as an mbox file without an extension, and an Apple Mail export
contains a file named `mbox`. Copy such a file and add `.mbox` to the name of the copy. A Thunderbird
`Inbox` file becomes `Inbox.mbox`. The pages [Export from Thunderbird](/docs/getting-started/export-from-thunderbird)
and [Open your first mbox](/docs/getting-started/open-your-first-mbox) give the details.

## Where do I find the log file?

The app writes `Mbox Viewer.log` in its logs folder. The first line of each session gives the app
version and the data folder. It reads like `Mbox Viewer {{version}}, data: …`.

| What | macOS | Windows | Linux |
|---|---|---|---|
| Logs folder | `~/Library/Logs/com.mboxviewer.viewer/` | `%LOCALAPPDATA%\com.mboxviewer.viewer\logs\` | `~/.local/share/com.mboxviewer.viewer/logs/` |
| Data folder | `~/Library/Application Support/com.mboxviewer.viewer/` | `%LOCALAPPDATA%\com.mboxviewer.viewer\` | `~/.local/share/com.mboxviewer.viewer/` |

To open the logs folder on macOS, choose **Go › Go to Folder…** in Finder and paste the path. On
Windows, paste the path into the address bar of File Explorer. On Linux, press `Ctrl+L` in the file
manager and paste the path. The `.local` folder is hidden, and `Ctrl+H` shows hidden folders.

## What if the app still does not start?

Check that your system is supported. Mbox Viewer needs macOS 10.15 Catalina or later, Windows 10
or 11 in an x64 edition, or an x86_64 Linux distribution with glibc 2.35 or later. On Linux, starting
the app from a terminal shows its error messages directly. If your system qualifies and the fixes above did not help, open an issue
as described in [Report a problem](/docs/troubleshooting/report-a-problem). Attach the last lines of
`Mbox Viewer.log`, and never attach your mail files.
