---
title: Install Mbox Viewer on Linux
description: Install Mbox Viewer on Linux (x86_64) from the AppImage or the .deb package, make the AppImage executable and find where the app keeps its data.
section: getting-started
order: 2.5
updated: 2026-12-07
published: 2026-12-02
related:
  - getting-started/open-your-first-mbox
  - getting-started/where-your-data-lives
  - about/command-line
  - troubleshooting/app-does-not-open
  - mcp/other-clients
faq:
  - q: Which Linux distributions does Mbox Viewer support?
    a: >-
      Mbox Viewer runs on x86_64 distributions with glibc 2.35 or later, such as Ubuntu 22.04 or
      later, Debian 12 or later, Linux Mint 21 or later, Fedora 36 or later and openSUSE Tumbleweed.
      Older systems such as RHEL 9, Debian 11 and Ubuntu 20.04 cannot run it. Each release offers an
      AppImage and a `.deb` package.
  - q: Should I take the AppImage or the .deb package?
    a: >-
      Take the `.deb` package on Debian, Ubuntu and their derivatives, because apt installs its
      dependencies and adds a menu entry. Take the AppImage on any other distribution with glibc 2.35
      or later, or when you cannot install packages system-wide.
  - q: Why does the AppImage not start when I double-click it?
    a: >-
      The file is not executable yet. Run `chmod +x` on it, or tick **Allow executing file as
      program** in the file properties, then open it again.
  - q: The AppImage says that FUSE is missing. What do I install?
    a: >-
      Install the FUSE 2 library. On Ubuntu 24.04 the package is `libfuse2t64`, and on Ubuntu 22.04
      and Debian 12 it is `libfuse2`. You can also start the AppImage with
      `--appimage-extract-and-run`, which needs no FUSE.
  - q: Which dependency does the .deb package need?
    a: >-
      The package needs WebKitGTK 4.1 (`libwebkit2gtk-4.1-0`) and GTK 3 (`libgtk-3-0`).
      `sudo apt install ./<file>.deb` downloads them when they are missing.
  - q: Where does Mbox Viewer keep its data on Linux?
    a: >-
      Mbox Viewer keeps its indexes, tags, folders and settings in
      `~/.local/share/com.mboxviewer.viewer/`, and its logs in the `logs` subfolder. When
      `XDG_DATA_HOME` is set, the folder is `$XDG_DATA_HOME/com.mboxviewer.viewer/` instead.
  - q: Is the Linux build signed?
    a: >-
      No. The AppImage and the `.deb` package carry no GPG signature. Compare the checksum of your
      download with the `SHA256SUMS.txt` file of the release before you install it.
  - q: How do I update Mbox Viewer on Linux?
    a: >-
      Install the `.deb` package of the new version with apt, or replace the AppImage file with the
      new one. Your mailboxes, tags, virtual folders and settings stay in place.
  - q: How do I uninstall Mbox Viewer on Linux?
    a: >-
      Run `sudo apt remove mbox-viewer` for the `.deb` package, or delete the AppImage file. To
      remove your data as well, delete `~/.local/share/com.mboxviewer.viewer/` and
      `~/.config/com.mboxviewer.viewer/`.
  - q: Can an AI agent use Mbox Viewer on Linux?
    a: >-
      Yes. The MCP server works on Linux like on the other systems. Point your client at
      `/usr/bin/mbox-viewer` for the `.deb` package, or at the AppImage file itself.
---

Mbox Viewer runs on 64-bit Linux (x86_64) with glibc 2.35 or later. Each release offers two files.
The AppImage runs on most recent distributions without installation, and the `.deb` package installs the app on Debian, Ubuntu and
their derivatives. Neither file is signed, so check the checksum of your download before you use it.

## What do I download?

Download one of these files from the
[latest release](https://github.com/baptgb/mbox-viewer/releases/latest).

| File | Use it on | What it does |
|---|---|---|
| `Mbox Viewer_<version>_amd64.AppImage` | An x86_64 distribution with glibc 2.35 or later and FUSE 2 | It runs from wherever you save it and installs nothing. |
| `Mbox Viewer_<version>_amd64.deb` | Debian 12 or later, Ubuntu 22.04 or later, Linux Mint 21 or later | It installs the app in `/usr/bin` with a menu entry and the `.mbox` file association. |

| Item | Value |
|---|---|
| Processor | x86_64 (amd64). There is no ARM build. |
| C library | glibc 2.35 or later, as in Ubuntu 22.04, Debian 12, Fedora 36, openSUSE Tumbleweed and newer releases |
| Interface library | WebKitGTK 4.1. The AppImage bundles it, and the `.deb` package depends on it. |
| Checksums | `SHA256SUMS.txt`, attached to each release |
| Price | Free (MIT license) |

## How do I install the .deb package?

Open a terminal in the folder of the download and run:

```sh
sudo apt install "./Mbox Viewer_<version>_amd64.deb"
```

The `./` prefix tells apt to install a local file. apt then installs the packages that the
app depends on when they are missing:

| Package | Why the app needs it |
|---|---|
| `libwebkit2gtk-4.1-0` | WebKitGTK 4.1 draws the interface of the app. |
| `libgtk-3-0` | GTK 3 provides the window, the menus and the file dialogs. |
| `xdg-utils` | `xdg-open` opens links in your browser and attachments in their default app. |

`dpkg -i` does not download dependencies. If you used it and the app does not start, run
`sudo apt install -f` to add the missing packages. Start Mbox Viewer from the application menu, or
run `mbox-viewer` in a terminal.

## How do I make the AppImage executable?

A downloaded file is not executable, so the AppImage does not start until you allow it once.

1. Move the AppImage to a permanent folder such as `~/Applications`. AI agents and scripts start the
   app from that path, so keep it there.
2. Make the file executable. In a terminal, run:

   ```sh
   chmod +x ~/Applications/"Mbox Viewer_<version>_amd64.AppImage"
   ```

   In GNOME Files, you can instead open **Properties** and turn on **Executable as Program**. In
   Dolphin, the option is **Properties › Permissions › Is executable**.
3. Double-click the file, or run it from the terminal:

   ```sh
   ~/Applications/"Mbox Viewer_<version>_amd64.AppImage"
   ```

> Note: The file name contains the version. If you rename the file to a fixed name such as
> `~/Applications/mbox-viewer.AppImage`, an update replaces the file without breaking the AI agent
> configurations that point to it.

## What if the AppImage needs FUSE?

An AppImage mounts itself with FUSE 2. Recent distributions ship FUSE 3 only, and the AppImage then
stops with a message about `libfuse.so.2`. Install the FUSE 2 library for your distribution:

| Distribution | Command |
|---|---|
| Ubuntu 24.04 or later | `sudo apt install libfuse2t64` |
| Ubuntu 22.04, Debian 12, Linux Mint 21 | `sudo apt install libfuse2` |
| Fedora | `sudo dnf install fuse-libs` |
| Arch Linux | `sudo pacman -S fuse2` |

If you cannot install packages, start the AppImage with `--appimage-extract-and-run`. It unpacks
the app into a temporary folder for each launch and needs no FUSE.

## What if the AppImage says that GLIBC_2.35 is not found?

The error `version 'GLIBC_2.35' not found` means that your distribution is older than the build. The
AppImage carries WebKitGTK and GTK, but it uses the C library of your system, and the release is
built against glibc 2.35. RHEL, Rocky Linux and AlmaLinux 9, Debian 11, Ubuntu 20.04 and older
openSUSE Leap releases ship an older glibc, so the app cannot run there. Run `ldd --version` to see
the version of your system. Upgrade to a release with glibc 2.35 or later, or
[build the app from source](/docs/about/build-from-source) on your system.

## How do I check the download?

The Linux files are not signed. Each release includes a `SHA256SUMS.txt` file that covers the files
of every platform, so download it into the same folder and run this command before you rename
anything:

```sh
sha256sum --ignore-missing -c SHA256SUMS.txt
```

The command prints `OK` next to each file that matches. A line that says `FAILED` means that the
file is damaged or does not come from the release, so delete it. The message `no file was verified`
means that no file in the folder has the name of a line in `SHA256SUMS.txt`. Keep the name that the
release page gave the file, or compare the output of `sha256sum` on your file with its line by eye.

> Warning: Download Mbox Viewer only from the
> [GitHub releases page](https://github.com/baptgb/mbox-viewer/releases). The project does not
> publish packages in distribution repositories, and it offers no Snap or Flatpak.

## Which files does the app open?

The `.deb` package associates `.mbox` files with Mbox Viewer, so a double-click on one opens it. The
AppImage adds no association. With either file, the app accepts `.mbox` and `.mbx` files from
**File › Open…** (`Ctrl+O`), from the **Open** button and by drag and drop. It also imports `.eml`
and `.emlx` files and folders of them.
[Open your first mbox](/docs/getting-started/open-your-first-mbox) covers each way to open a file.

## Where does the app keep its data on Linux?

| What | Location |
|---|---|
| Indexes, imports, settings, tags and virtual folders | `~/.local/share/com.mboxviewer.viewer/` |
| Logs and the MCP audit log | `~/.local/share/com.mboxviewer.viewer/logs/` |
| Size and position of the window | `~/.config/com.mboxviewer.viewer/` |
| Attachments you open (temporary) | `$XDG_RUNTIME_DIR/com.mboxviewer.viewer/attachments/` |

When the variable `XDG_DATA_HOME` is set, the data folder is `$XDG_DATA_HOME/com.mboxviewer.viewer/`,
and when `XDG_CONFIG_HOME` is set, the window position goes to
`$XDG_CONFIG_HOME/com.mboxviewer.viewer/`. `$XDG_RUNTIME_DIR` is usually `/run/user/<your user id>`,
and only your account can read that folder. Without it, opened attachments go to
`~/.cache/com.mboxviewer.viewer/attachments/`. The data folder also holds the storage of the web
view that draws the interface. The AppImage and the `.deb` package use the same folders, so you can
switch from one to the other without losing anything. `settings.json` is readable and writable by your account only, because it holds the MCP
access token. [Where your data lives](/docs/getting-started/where-your-data-lives) describes every
file.

## How do I update or uninstall the app?

To update the `.deb` package, install the package of the new version with the same `apt` command.
To update the AppImage, replace the file with the new one and make it executable again. Your
mailboxes, tags, virtual folders and settings stay in place, and a new version can rebuild the
indexes the first time you open each mailbox.

To uninstall, run `sudo apt remove mbox-viewer` or delete the AppImage file. Neither step touches
your data. Delete `~/.local/share/com.mboxviewer.viewer/` and `~/.config/com.mboxviewer.viewer/`
afterwards to remove it, and `~/.cache/com.mboxviewer.viewer/` if it exists.

## Can I use the command line and AI agents on Linux?

Yes. The executable path depends on the file you installed:

| File | Executable to give to a script or an AI agent |
|---|---|
| `.deb` package | `/usr/bin/mbox-viewer` |
| AppImage | The full path of the `.AppImage` file, for example `/home/alex/Applications/mbox-viewer.AppImage` |

The [command line](/docs/about/command-line) lists and searches your indexed mailboxes from a
terminal. [Set up Cursor and other clients](/docs/mcp/other-clients) shows how to connect an MCP
client, and [Set up Claude Code](/docs/mcp/claude-code) works the same way on Linux.

## Can I run it on a server or in a container?

Yes. A build of Mbox Viewer without a window runs on servers that have no desktop, and it needs
neither GTK nor WebKitGTK. The official Docker image `ghcr.io/baptgb/mbox-viewer` ships that build
for x86_64 and ARM64. [Run Mbox Viewer in Docker](/docs/command-line/docker) shows how to use it.

## What do I do next?

Open **Settings** with **File › Settings…** (`Ctrl+,`) to pick the language, or open your first
archive with `Ctrl+O`. The guide [Open your first mbox](/docs/getting-started/open-your-first-mbox)
continues from here.
