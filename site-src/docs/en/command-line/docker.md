---
title: Run Mbox Viewer in Docker
description: Run the Mbox Viewer command line and MCP server in Docker. This page covers the image tags, the /state volume, indexing, search, the AI model and backups.
section: command-line
order: 6.5
updated: 2026-12-08
published: 2026-12-07
related:
  - command-line/overview
  - command-line/automation
  - command-line/index-mailboxes
  - command-line/extract-from-an-archive
  - mcp/other-clients
  - getting-started/where-your-data-lives
  - command-line/reference
faq:
  - q: Is the image the same program as the desktop app?
    a: >-
      Yes, but it has no window. The image holds the same `mbox-viewer` executable built without the
      desktop app, so the 49 commands, the MCP server and `--export-mcpb` behave as they do on your
      computer. `--version` adds `(headless)` to the version number.
  - q: Which architectures are there?
    a: >-
      The image exists for `linux/amd64` and `linux/arm64`. Docker pulls the one that matches the
      host, so the same tag works on an x86 server, a Raspberry Pi 4 or 5 with a 64-bit system and
      a Mac with Apple Silicon.
  - q: Why does docker run without a command print the help?
    a: >-
      The default command of the image is `--help`. A container has no window to open, so the
      image shows the usage instead. When you start the executable itself without any argument, it
      exits with code 2 and points to `--help`.
  - q: Can the container and the desktop app share one library?
    a: >-
      No. Keep the data folder of the app out of the container. The app records host paths that the
      container cannot read, the container records `/data` paths that the app cannot read, and the
      file lock that keeps them apart does not reliably cross the virtual machine of Docker Desktop.
  - q: Where is the MCP token?
    a: >-
      It is in `settings.json` inside the `/state` volume. `--mcp-config --json` prints it, and the
      `jq` command of this page extracts it. `--regenerate-mcp-token --yes` replaces it.
  - q: Why add --init?
    a: >-
      It makes Ctrl-C and `docker stop` end the command at once. Without it, the command runs as
      process 1 of the container, and a read command or the MCP server then ignores those signals
      until Docker kills it after 10 seconds.
  - q: How do I update to a new version?
    a: >-
      Pull the new tag and use it in your commands. The `/state` volume stays as it is. When a new
      version changes the index format, `--list-mailboxes` shows the mailbox as `stale`, and
      `--reindex` rebuilds its index, as the app does when you open it. The image of the latest
      release is refreshed every week with the current system packages: `docker pull` again to get
      them.
  - q: Can I build the image myself?
    a: >-
      Yes. Clone the repository and run `docker build -t mbox-viewer .` from its root. The build
      compiles the executable inside Docker, so it needs no Rust or Node on your computer.
  - q: Does the container need network access?
    a: >-
      Only `--install-model` and `--reinstall-model` use the network, to download the AI search
      model once. Every other command reads the mounted mail and the volume, so `--network none`
      works for them.
---

The official image `ghcr.io/baptgb/mbox-viewer` runs the build of Mbox Viewer {{version}} that has
no window. It holds the same commands and the same MCP server as the desktop app, for `linux/amd64`
and `linux/arm64`. It suits servers, NAS boxes and scheduled jobs, where no desktop is available.
This page shows how to keep its data in a volume, index and search your mail, connect an AI
assistant and back up the library. The [overview](/docs/command-line/overview) explains the
command line itself.

## Which image do I pull?

The image is published on the GitHub Container Registry with three kinds of tags:

| Tag | What it points to |
|---|---|
| `{{version}}` | This release. The executable never changes; while this is the latest release, the system packages of the image are refreshed every week. Use this tag in scripts and MCP configurations. |
| `X.Y`, the minor version | The latest patch release of that minor version. |
| `latest` | The latest release. |

```sh
docker pull ghcr.io/baptgb/mbox-viewer:{{version}}
docker run --rm ghcr.io/baptgb/mbox-viewer:{{version}} --version
```

The second command prints `mbox-viewer {{version}} (headless)`. The `(headless)` suffix tells a
script that it runs the build without a window.

## Where does the container keep its data?

Everything the container keeps lives under `/state`. Mount a named volume there, and create it
once:

```sh
docker volume create mbox-viewer-state
```

| What | Path in the container |
|---|---|
| Data folder (mailbox list, indexes, imports, tags and folders) | `/state/com.mboxviewer.viewer/` |
| Settings and MCP token | `/state/com.mboxviewer.viewer/settings.json` |
| Logs, MCP server log and audit log | `/state/com.mboxviewer.viewer/logs/` (`mcp-server.log`, `mcp-audit.jsonl`) |
| AI search model | `/state/com.mboxviewer.viewer/models/` |

`docker run --rm -v mbox-viewer-state:/state ghcr.io/baptgb/mbox-viewer:{{version}} --paths`
prints these folders. Two things are not kept in the volume:

- `--extract` works in a temporary folder under `/tmp` in the container, and deletes it at the end.
- The files written by `--out` go where you point them. Without a mounted folder, `--rm` deletes
  them with the container.

## How do I index my first mailbox?

Mount the folder that holds your mail at `/data`, read-only, and give the path inside the container:

```sh
docker run --rm -v mbox-viewer-state:/state -v "$HOME/Mail:/data:ro" \
  ghcr.io/baptgb/mbox-viewer:{{version}} --index /data/Takeout/takeout-001.zip
```

The library records the path that the container sees. Here it is `/data/Takeout/takeout-001.zip`.
Reading a message later reads that file again, so always mount the mail at the same path, for every
later command and for the MCP server. A Google Takeout zip or a `.gz` file is extracted into the
volume before it is indexed, so `/state` needs room for the uncompressed mail plus its index.

A mailbox indexed from a zip archive takes the name of its entry instead of the name of the archive.
A Takeout zip that holds one mailbox gives `All mail Including Spam and Trash`. It never gives
`Takeout`. The JSON of
`--index --json` gives the name in `mailbox.name`, and `--list-mailboxes` lists every mailbox.
The path of the source also names its mailbox, as long as the same `/data` mount is present. The
examples of this page use it.

[Index and update mailboxes from a terminal](/docs/command-line/index-mailboxes) describes every
kind of source and the result of `--index`.

## How do I search, read and export?

Name the mailbox by its source path or by its name:

```sh
docker run --rm -v mbox-viewer-state:/state -v "$HOME/Mail:/data:ro" \
  ghcr.io/baptgb/mbox-viewer:{{version}} \
  --search /data/Takeout/takeout-001.zip 'from:alice has:attachment' --json

docker run --rm -v mbox-viewer-state:/state -v "$HOME/Mail:/data:ro" \
  ghcr.io/baptgb/mbox-viewer:{{version}} \
  --message "All mail Including Spam and Trash" 1834217
```

An export writes a file, so it needs a writable folder mounted in the container. Create the folder
first, because a folder that Docker creates for a bind mount belongs to root and the container
cannot write to it:

```sh
mkdir -p out
docker run --rm -v mbox-viewer-state:/state -v "$HOME/Mail:/data:ro" -v "$PWD/out:/out" \
  ghcr.io/baptgb/mbox-viewer:{{version}} \
  --export /data/Takeout/takeout-001.zip --query 'label:Invoices' --out /out
```

The container writes as the user with id 1000, so the folder must be writable by that user. The
section on users below gives the other options. With `-t`, `docker run` shows the progress line of a
long command updated in place, as a terminal does.

## How do I extract the messages of an archive?

`--extract` exports the matches of a query straight from an archive, without adding it to the
library:

```sh
mkdir -p out
docker run --rm --init -v mbox-viewer-state:/state -v "$HOME/Mail:/data:ro" -v "$PWD/out:/out" \
  ghcr.io/baptgb/mbox-viewer:{{version}} --extract /data/Takeout/takeout-001.zip \
  --query 'from:alice@example.com OR to:alice@example.com' --out /out
```

The private copy of the archive and its index go to `/tmp` inside the container. For a large
archive, mount a folder with enough space and pass it to `--work-dir`. For example, add
`-v /srv/scratch:/work` and `--work-dir /work`. `--tmpfs /tmp` keeps the copy in memory instead.
[Extract the messages that match a search](/docs/command-line/extract-from-an-archive) explains the
options and the limits.

## How do I connect an AI assistant to the container?

The MCP server runs in the container and talks to the assistant over standard input and output.
First turn it on, share a mailbox and read the token:

```sh
docker run --rm -v mbox-viewer-state:/state ghcr.io/baptgb/mbox-viewer:{{version}} --set-settings --mcp on
docker run --rm -v mbox-viewer-state:/state -v "$HOME/Mail:/data:ro" \
  ghcr.io/baptgb/mbox-viewer:{{version}} --share /data/Takeout/takeout-001.zip
docker run --rm -v mbox-viewer-state:/state ghcr.io/baptgb/mbox-viewer:{{version}} --mcp-config --json \
  | jq -r '.claude_desktop_json | fromjson | .mcpServers["mbox-viewer"].env.MBOX_VIEWER_MCP_TOKEN'
```

`--share` mounts `/data` too, because the path must exist in the container to name the mailbox.
`--mcp-config` prints snippets that start `/usr/local/bin/mbox-viewer`, which your assistant cannot
run on the host. Write the `docker run` form instead. For Claude Desktop, the configuration reads:

```json
{
  "mcpServers": {
    "mbox-viewer": {
      "command": "docker",
      "args": ["run", "-i", "--rm", "--init",
               "-v", "mbox-viewer-state:/state",
               "-v", "/home/alex/Mail:/data:ro",
               "-e", "MBOX_VIEWER_MCP_TOKEN",
               "ghcr.io/baptgb/mbox-viewer:{{version}}", "--mcp"],
      "env": { "MBOX_VIEWER_MCP_TOKEN": "<token>" }
    }
  }
}
```

For Claude Code, the same server is added with one command:

```sh
claude mcp add --scope user mbox-viewer -e MBOX_VIEWER_MCP_TOKEN=<token> -- \
  docker run -i --rm --init -v mbox-viewer-state:/state -v /home/alex/Mail:/data:ro \
  -e MBOX_VIEWER_MCP_TOKEN ghcr.io/baptgb/mbox-viewer:{{version}} --mcp
```

- `-i` keeps standard input open for the messages of the assistant. Leave out `-t`, because a
  terminal would alter the protocol.
- `-e MBOX_VIEWER_MCP_TOKEN` without a value passes the token from the environment of the
  assistant, so the token never appears in the arguments.
- `--init` lets the assistant stop the server when it quits.
- The mail mount must be the same as the one used by `--index`.

When you let the assistant export messages, choose a mounted folder as its export folder. Run
`--set-settings --mcp-export-dir /exports` with `-v "$HOME/Exports:/exports"`, because the folder
must exist in the container. Then add the same mount to the `args` of the configuration.
[Set up Cursor and other clients](/docs/mcp/other-clients) shows where each client keeps its
configuration.

## How do I install the AI search model?

Run `--install-model` once. The model goes into the volume, and every later container finds it
there:

```sh
docker run --rm --init -v mbox-viewer-state:/state ghcr.io/baptgb/mbox-viewer:{{version}} --install-model
```

The download weighs 149 MB. Behind a proxy, pass `-e HTTPS_PROXY=http://proxy.example.com:3128`,
and `-e NO_PROXY` for the hosts to reach directly. Once the model is installed, `--index` prepares
each new mailbox for AI search.
[Change settings and the AI model from a terminal](/docs/command-line/settings-and-ai-model)
describes the model commands.

## How do I back up and restore the data?

Copy the whole volume into an archive while no indexing or other command that needs the library
for itself is running:

```sh
docker run --rm -v mbox-viewer-state:/state:ro -v "$PWD:/backup" debian:bookworm-slim \
  tar -C /state -czf /backup/mbox-viewer-state.tgz .
```

To restore it into an empty volume, run:

```sh
docker run --rm -v mbox-viewer-state:/state -v "$PWD:/backup:ro" debian:bookworm-slim \
  tar -C /state -xzf /backup/mbox-viewer-state.tgz
```

The archive holds the indexes, the tags and folders, the settings and the token. Keep it as
private as the mail itself. The tags and folders are the only part that cannot be rebuilt from the
mail.

## Which user does the container run as?

The container runs as the user with id 1000 and group id 1000. A named volume works as it is,
because Docker gives it the owner of the `/state` folder of the image.

- A bind mount for `/state` must belong to id 1000. Run `sudo chown 1000:1000` on the folder first.
- Mail mounts only need to be readable.
- Every folder the container writes to must exist before the run and be writable by id 1000. That
  covers `--out`, `--work-dir` and the export folder of the MCP server.

On a host where your user has another id, such as a GitHub runner, run the container with your own
id instead:

```sh
mkdir -p state out
docker run --rm --user "$(id -u):$(id -g)" -v "$PWD/state:/state" -v "$PWD/out:/out" \
  ghcr.io/baptgb/mbox-viewer:{{version}} --paths
```

With `--user`, mount `/state` from a folder that this user owns. A named volume belongs to id 1000
and only that user can open it.

## What are the limits?

- The image has no window. `mbox-viewer` started without a command exits with code 2.
- One volume holds one library. The data folder is always `/state/com.mboxviewer.viewer`, so two
  libraries need two volumes that you mount in turn.
- Never mount the data folder of the desktop app into the container, as the FAQ below explains.
- Mail must stay mounted at the path that it had when it was indexed.
- `--mcp-config` prints paths of the container. Write the `docker run` form of this page in the
  configuration of the assistant.
- The container runs in UTC. Pass `-e TZ=Europe/Paris` to print local times in the text output and
  to count `--stats` months in your time zone.
- Without `--init`, Ctrl-C and `docker stop` wait 10 seconds before Docker kills a read command or
  the MCP server. The commands that need the library for themselves handle the signal and cancel
  their jobs cleanly.
- Two containers that share a volume on one host take turns like two commands on a computer. On a
  network file system, the file lock is not guaranteed, so keep `/state` on a local volume.
