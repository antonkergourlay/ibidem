---
title: Change settings and the AI model from a terminal
description: Read and change the settings of Mbox Viewer, share mailboxes with AI assistants, print the MCP configuration and install the AI search model from a terminal.
section: command-line
order: 6
updated: 2026-12-06
published: 2026-12-06
related:
  - command-line/overview
  - command-line/index-mailboxes
  - command-line/reference
  - settings/reference
  - search/ai-search
  - mcp/overview
  - mcp/permissions
  - getting-started/where-your-data-lives
faq:
  - q: Can I change a setting while the app is open?
    a: >-
      No. `--set-settings`, `--share`, `--unshare` and `--regenerate-mcp-token` exit with code 5 while
      the app runs, because the app would write its own copy of the settings over the change.
      `--settings` reads them at any time.
  - q: Why does --settings not show the MCP token?
    a: >-
      The token is a secret, and settings often end up in logs and support requests. `--settings`
      only says `set` or `not set`. `--mcp-config` prints the token, because an AI assistant needs it.
  - q: How do I set up an AI assistant on a machine without a screen?
    a: >-
      Run `mbox-viewer --set-settings --mcp on`, share the mailboxes with `--share`, then copy the
      output of `mbox-viewer --mcp-config` into the configuration of the assistant.
  - q: What happens to my AI assistants when I regenerate the token?
    a: >-
      They stop working until you set them up again. `--regenerate-mcp-token` asks for `--yes`, and
      the output of `--mcp-config` gives the new configuration.
  - q: How do I install the AI search model without the app?
    a: >-
      Close the app and run `mbox-viewer --install-model`. It downloads 149 MB, installs the model
      and prepares the mailboxes for AI search. The progress is shown on standard error.
  - q: What does --allow-fallback do?
    a: >-
      It accepts in advance the larger download from the fallback server. When the usual copy of the
      model is no longer available, the command then downloads the original model (531 MB) and
      converts it on this computer instead of stopping with exit code 6.
  - q: Does --install-model download the model twice?
    a: >-
      No. When the model is already installed, the command downloads nothing and only prepares the
      mailboxes that still need it. An interrupted download resumes where it stopped.
  - q: What does --uninstall-model delete?
    a: >-
      It deletes the AI search model and the AI search data of every mailbox. The mailboxes, their
      indexes, tags and folders stay, and keyword search keeps working. When no model is installed,
      it changes nothing and exits with code 0, even while the app is open.
  - q: Where are the data folder and the logs?
    a: >-
      Run `mbox-viewer --paths`. It prints the data folder, the logs folder, the MCP audit log, the
      settings file, the model folder and the executable, and it creates nothing.
---

The settings and model commands do what the **Settings** panel of the app does. They read and
change the settings, choose the mailboxes that AI assistants can see, print the configuration that
an AI assistant needs and install or remove the AI search model. They are useful on a server, over
SSH, or in a script that sets up several computers. The commands that change something need the
app to be closed, as [Use Mbox Viewer from a terminal](/docs/command-line/overview) explains.

| Command | While the app is open | What it does |
|---|---|---|
| `--settings` | It works. | It prints the settings. The MCP token is never printed. |
| `--set-settings` | It exits with code 5. | It changes one or more settings. |
| `--share` | It exits with code 5. | It shares mailboxes with AI assistants. |
| `--unshare` | It exits with code 5. | It stops sharing mailboxes. |
| `--regenerate-mcp-token` | It exits with code 5. | It replaces the MCP token. It needs `--yes`. |
| `--mcp-config` | It works. | It prints the MCP configuration of the AI assistants, token included. |
| `--paths` | It works. | It prints the folders and files that Mbox Viewer uses. |
| `--model-status` | It works. | It says whether the AI search model is installed. |
| `--install-model` | It exits with code 5. | It downloads and installs the model. The mailboxes are then prepared for AI search. |
| `--reinstall-model` | It exits with code 5. | It downloads and installs the model again. |
| `--uninstall-model` | It exits with code 5, unless no model is installed. | It removes the model and the AI search data. It needs `--yes`. |

## How do I read the settings?

```sh
mbox-viewer --settings
```

```text
language               system
mcp.enabled            on
mcp.token              set
mcp.allowed_mailboxes  All mail, Work
mcp.allow_writes       off
mcp.export_dir         none
model.status           installed
model.prompt           ask
model.installed_at     2026-11-30 18:02:11 UTC
model.snoozed_until    none
```

The shared mailboxes are shown by name and the dates in UTC. With `--json`, the command prints the
settings object of the app, with `mcp.token` always `null` and `mcp.token_set` set to `true` or
`false`. `allowed_mailboxes` then holds mailbox ids. When `settings.json` cannot be read, the
command shows the default settings and a note on standard error says so.
[Settings reference](/docs/settings/reference) explains each setting.

## How do I change settings?

```sh
mbox-viewer --set-settings --language fr
mbox-viewer --set-settings --mcp on --mcp-writes on --mcp-export-dir ~/Exports
mbox-viewer --set-settings --mcp-export-dir none --model-prompt never
```

| Option | Values | Setting |
|---|---|---|
| `--language LANGUAGE` | `system`, `en` or `fr` | The language of the window. `system` follows the language of the computer. |
| `--mcp on\|off` | `on` or `off` | The MCP server that gives AI assistants access. Turning it on for the first time creates the token. |
| `--mcp-writes on\|off` | `on` or `off` | Whether AI assistants may tag, file and export messages. |
| `--mcp-export-dir FOLDER\|none` | An existing folder, or `none` | The folder where AI assistants may write exports. `none` clears it. |
| `--model-prompt ask\|never` | `ask` or `never` | Whether the app offers to install the AI search model at startup. |
| `--yes` | (none) | It lets the command replace a `settings.json` that cannot be read. |

Give at least one option. The command prints the new settings in the same form as `--settings`. A
relative export folder is taken from the current folder. A folder that does not exist, the home folder, a disk root or a folder
inside the data folder of the app stops the command with `invalid_export_dir` and exit code 2.
When the MCP server is off, a note reminds you that AI assistants see the change once it is on.

When `settings.json` cannot be read, `--set-settings` refuses to replace it and exits with code 2,
because the file may hold your token and your shared mailboxes. The message says `--yes replaces it
with the default settings plus this change (MCP token and shared mailboxes included)`. Run the
command again with `--yes` to replace it with the default settings plus your change. `--share`, `--unshare` and
`--regenerate-mcp-token` refuse in that case too, and the message gives the command that repairs
the file.

## How do I share mailboxes with AI assistants?

```sh
mbox-viewer --set-settings --mcp on
mbox-viewer --share "All mail" Work
mbox-viewer --unshare Work
mbox-viewer --mcp-config
```

`--share` adds mailboxes to the list that AI assistants can see, and `--unshare` takes them off.
Each mailbox is named as in the other commands, by id, name, path or the start of its name. An
unknown mailbox stops the command with exit code 1 before anything changes, and sharing a mailbox
twice changes nothing. [Permissions](/docs/mcp/permissions) explains what a shared mailbox gives
access to.

### How do I get the configuration of an AI assistant?

`--mcp-config` prints the configuration that Claude Desktop, Cursor, Claude Code and other MCP
clients need, in three labelled parts:

```text
Claude Desktop and Cursor (mcpServers JSON):
{ "mcpServers": { "mbox-viewer": { "command": "...", "args": ["--mcp"], "env": { "MBOX_VIEWER_MCP_TOKEN": "..." } } } }

Claude Code:
claude mcp add --scope user mbox-viewer -e MBOX_VIEWER_MCP_TOKEN=... -- '/Applications/Mbox Viewer.app/Contents/MacOS/mbox-viewer' --mcp

Other clients:
MBOX_VIEWER_MCP_TOKEN=... '/Applications/Mbox Viewer.app/Contents/MacOS/mbox-viewer' --mcp
```

> Warning: The output holds the MCP token, which gives access to your shared mailboxes. Keep it
> out of shared documents, tickets and screenshots. When standard output is a terminal, the
> command reminds you of this on standard error.

Without a token, the command exits with code 1 and says `the MCP server has no token: enable it
first with --set-settings --mcp on`. It also warns on standard error when the MCP server is off,
and when the executable runs from a place that the configuration cannot rely on. A removable
volume and the temporary location that macOS uses for an app outside the Applications folder are
two examples. With `--json`, it prints the same snippets as the app. The pages on [Claude
Desktop](/docs/mcp/claude-desktop), [Claude Code](/docs/mcp/claude-code) and [other
clients](/docs/mcp/other-clients) say where each part goes.

### How do I replace the MCP token?

```sh
mbox-viewer --regenerate-mcp-token --yes
mbox-viewer --mcp-config
```

The old token stops working, so every AI assistant must be set up again with the new
output of `--mcp-config`. Without `--yes`, the command explains this, changes nothing and exits
with code 2.

## Where are the files of Mbox Viewer?

```sh
mbox-viewer --paths
```

```text
data_dir       /Users/alex/Library/Application Support/com.mboxviewer.viewer
logs_dir       /Users/alex/Library/Logs/com.mboxviewer.viewer
audit_log      /Users/alex/Library/Logs/com.mboxviewer.viewer/mcp-audit.jsonl
settings_file  /Users/alex/Library/Application Support/com.mboxviewer.viewer/settings.json
model_dir      /Users/alex/Library/Application Support/com.mboxviewer.viewer/models/potion-multilingual-128M-int8
executable     /Applications/Mbox Viewer.app/Contents/MacOS/mbox-viewer
```

`--paths` reads nothing and creates nothing, so it also works before the first start of the app.
With `--json`, it prints the same six keys, and `executable` is `null` when the path of the
program cannot be found. [Where your data lives](/docs/getting-started/where-your-data-lives)
describes each folder.

## How do I install the AI search model?

```sh
mbox-viewer --model-status
mbox-viewer --install-model
```

`--model-status` reads the state of the model without changing anything. It prints `state`
(`not_installed`, `installed` or `failed`), the model id, the download size and the install date.
With `--json`, it prints the model status object of the app, whose `state` field gives the same
value. It never reports a download that another process is running.

`--install-model` downloads the model (149 MB), checks it, installs it and then prepares every
ready mailbox for AI search. The progress goes to standard error, with sizes in binary units, so
the 149 MB download reads `141.8 MB`:

```text
Downloading the AI search model: 48.6 MB of 141.8 MB (34%)
```

- `--no-embed` installs the model and prepares no mailbox. `--embed` prepares them later, as
  [Index and update mailboxes from a terminal](/docs/command-line/index-mailboxes) shows.
- When the model is already installed, the command downloads nothing. It prepares the mailboxes
  that still need it and says `the AI search model is already installed`.
- Ctrl-C cancels the download and exits with code 130. The next `--install-model` resumes it.
- A download that fails exits with code 6 and gives the reason on standard error. The same
  applies to a mailbox that cannot be prepared.

### What if the usual copy of the model is gone?

The model comes from an int8 copy that may disappear one day. When it does, the command exits
with code 6 and suggests `--allow-fallback`:

```sh
mbox-viewer --install-model --allow-fallback
```

With `--allow-fallback`, the command downloads the original model from its official repository
(531 MB) when the usual copy fails, and converts it on this computer into the same model. Without
the option, it never downloads the larger file. [AI search](/docs/search/ai-search) explains
where the files come from.

### How do I reinstall or remove the model?

```sh
mbox-viewer --reinstall-model
mbox-viewer --uninstall-model --yes
```

`--reinstall-model` deletes the installed model and downloads it again, which repairs damaged
files. It never falls back to the original model, so run `--install-model --allow-fallback` when
it asks for that. `--uninstall-model` deletes the model and the AI search data of every mailbox.
Without `--yes`, it explains what it would delete, changes nothing and exits with code 2. Without
an installed model, `--uninstall-model --yes` changes nothing, keeps your settings and exits with
code 0, even while the app is open. It prints the model status and the note `the AI search model
is not installed; nothing was changed`. Both commands print the new model status, and keyword
search keeps working without the model.
