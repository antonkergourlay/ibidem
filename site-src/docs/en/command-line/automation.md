---
title: Automate Mbox Viewer with scheduled jobs
description: Run Mbox Viewer on a schedule with cron, systemd, launchd or GitHub Actions, with examples for archive checks, GDPR extracts and jq pipelines.
section: command-line
order: 6.7
updated: 2026-12-07
published: 2026-12-07
related:
  - command-line/overview
  - command-line/docker
  - command-line/index-mailboxes
  - command-line/extract-from-an-archive
  - command-line/search-and-read
  - command-line/reference
faq:
  - q: Can a job run while the app is open?
    a: >-
      Yes, when it reads, searches, exports, extracts or tags messages. The commands that change the
      mailbox list, the indexes, the settings or the AI search model exit with code 5 while the app
      is open. Add `--wait 6h` so that they start as soon as you quit the app.
  - q: What happens if the job runs while the app indexes?
    a: >-
      A read command answers `mailbox_not_ready` for the mailbox that the app is indexing, and it
      exits with code 1. A command that needs the app to be closed waits with `--wait`, or exits with
      code 5 and changes nothing.
  - q: How do I know a job failed?
    a: >-
      Test its exit code. 0 means success, 5 means that the data folder was busy and 6 means that a
      job ran and failed for at least one mailbox. The error text goes to standard error, which the
      scheduler can keep in a log or send by mail.
  - q: Does --update reindex everything every night?
    a: >-
      No. It compares each mailbox with its source and indexes again only the ones that changed. A
      changed file is read again from the start, because the index is never updated in place.
  - q: Can I keep two libraries apart in jobs?
    a: >-
      Yes. With Docker, give each library its own volume for `/state`. On Linux, set
      `XDG_DATA_HOME` to a different folder for each job, because the data folder is
      `$XDG_DATA_HOME/com.mboxviewer.viewer`.
  - q: Does a scheduled extraction leave anything behind?
    a: >-
      No. `--extract` deletes its work folder when it ends, also after an error or a signal. Only
      the files in the `--out` folder stay.
  - q: How do I keep the logs of a job?
    a: >-
      Redirect standard output to a JSON file and standard error to a log file, as the examples of
      this page do. With systemd, both go to the journal, and `journalctl --user -u` shows them.
  - q: Can I run jobs in parallel?
    a: >-
      Yes, read commands, tag and folder commands and `--extract` run side by side. The commands that need the
      library for themselves take turns. The second one waits with `--wait`, or exits with code 5.
---

Every command of Mbox Viewer prints one JSON document with `--json`, writes its progress to
standard error and returns an exit code that a scheduler can test. That makes it fit for nightly
jobs. A job can keep the library up to date, check an exported archive, extract the mail of one
person or count old messages. This page shows how to write such a job, then how to run it with
cron, systemd, launchd and GitHub Actions. The examples write `mbox-viewer`. The
[overview](/docs/command-line/overview) gives the full path of the executable on each system.

## What should a scheduled command look like?

A job has no terminal, so it should print no progress, keep the result and report failures by its
exit code:

```sh
mbox-viewer --update --wait 6h --json --progress none > update.json
status=$?
```

- `--json` prints the result as one JSON document on standard output.
- `--progress none` keeps standard error for the errors and the notes.
- `--wait 6h` lets a command that needs the app to be closed start as soon as you quit the app. It
  exits with code 5 after six hours if the app is still open.
- `$?` holds the exit code. Test it before you read the JSON file.

| Code | Meaning for a job |
|---|---|
| 0 | The command succeeded. |
| 1 to 4 | Nothing was done. Something was not found, the command line is wrong, or a file cannot be read or written. |
| 5 | The app or another command held the data folder, and nothing was changed. |
| 6 | A job ran and failed for at least one mailbox. The JSON result is still printed. |
| 129, 130, 143 | A signal stopped the command, and its jobs were cancelled cleanly. |

[Which exit codes does it return?](/docs/command-line/overview#which-exit-codes-does-it-return)
gives every case.

## How do I run it with cron?

Run `crontab -e` and add a line. This one updates the library at 02:00 every night:

```sh
0 2 * * * /usr/bin/mbox-viewer --update --wait 6h --json --progress none > "$HOME/mbox-update.json" 2>> "$HOME/mbox-update.log"
```

cron starts jobs with a short `PATH`, so write the full path of the executable. With the AppImage,
write the path of the `.AppImage` file instead of `/usr/bin/mbox-viewer`. With the Docker image,
the same job reads:

```sh
0 2 * * * /usr/bin/docker run --rm --init -v mbox-viewer-state:/state -v /home/alex/Mail:/data:ro ghcr.io/baptgb/mbox-viewer:{{version}} --update --wait 1h --json --progress none > "$HOME/mbox-update.json" 2>> "$HOME/mbox-update.log"
```

In the container, `--wait` covers another container that uses the same volume.
[Run Mbox Viewer in Docker](/docs/command-line/docker) explains the volume and the mounts.

## How do I use a systemd timer?

A user timer runs the job under your account. Save this service as
`~/.config/systemd/user/mbox-viewer-update.service`:

```ini
[Unit]
Description=Update the Mbox Viewer mailboxes

[Service]
Type=oneshot
ExecStart=/usr/bin/mbox-viewer --update --wait 6h --json --progress none
```

Save the timer next to it as `~/.config/systemd/user/mbox-viewer-update.timer`:

```ini
[Unit]
Description=Update the Mbox Viewer mailboxes every day

[Timer]
OnCalendar=daily
Persistent=true

[Install]
WantedBy=timers.target
```

Then turn the timer on:

```sh
systemctl --user daemon-reload
systemctl --user enable --now mbox-viewer-update.timer
journalctl --user -u mbox-viewer-update
```

`Persistent=true` runs a missed job at the next start of the computer. The JSON result and the
errors go to the journal, and the last command shows them. A user timer runs only while you are
logged in, unless `loginctl enable-linger` allows it to run without a session.

## How do I schedule it on macOS?

launchd runs the job with the executable of the app. Save this file as
`~/Library/LaunchAgents/com.example.mbox-viewer-update.plist` and replace `alex` with your user
name:

```xml
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>com.example.mbox-viewer-update</string>
  <key>ProgramArguments</key>
  <array>
    <string>/Applications/Mbox Viewer.app/Contents/MacOS/mbox-viewer</string>
    <string>--update</string>
    <string>--wait</string>
    <string>6h</string>
    <string>--json</string>
    <string>--progress</string>
    <string>none</string>
  </array>
  <key>StandardOutPath</key>
  <string>/Users/alex/mbox-update.json</string>
  <key>StandardErrorPath</key>
  <string>/Users/alex/mbox-update.log</string>
  <key>StartCalendarInterval</key>
  <dict>
    <key>Hour</key>
    <integer>2</integer>
    <key>Minute</key>
    <integer>0</integer>
  </dict>
</dict>
</plist>
```

Load it once:

```sh
launchctl bootstrap gui/$(id -u) ~/Library/LaunchAgents/com.example.mbox-viewer-update.plist
```

launchd runs the job at 02:00, or at the next wake if the Mac was asleep. The Windows Task
Scheduler works too, and
[Index and update mailboxes from a terminal](/docs/command-line/index-mailboxes#how-do-i-schedule-a-nightly-update)
shows the batch file and the `schtasks` command.

## How do I check an exported archive in GitHub Actions?

A workflow can index an mbox file with the Docker image and fail when the file is damaged or
incomplete. In this example, an earlier job named `export-archive` uploads the file as the
artifact `mail-archive`. The check expects 12,000 messages:

```yaml
jobs:
  # export-archive: the job that uploads the artifact mail-archive (not shown)
  check-archive:
    needs: export-archive
    runs-on: ubuntu-24.04
    steps:
      - uses: actions/download-artifact@v4
        with:
          name: mail-archive
          path: mail

      - name: Index the archive
        run: |
          mkdir -p "$RUNNER_TEMP/state"
          docker run --rm --user "$(id -u):$(id -g)" \
            -v "$RUNNER_TEMP/state:/state" -v "$PWD/mail:/data:ro" \
            ghcr.io/baptgb/mbox-viewer:{{version}} \
            --index /data/archive.mbox --json --progress none > index.json
          jq -e '.results[0].action == "indexed"
            and .results[0].mailbox.status == "ready"
            and (.results[0].errors // 0) == 0' index.json

      - name: Count the messages
        run: |
          total="$(docker run --rm --user "$(id -u):$(id -g)" \
            -v "$RUNNER_TEMP/state:/state" -v "$PWD/mail:/data:ro" \
            ghcr.io/baptgb/mbox-viewer:{{version}} \
            --count /data/archive.mbox --json | jq .total)"
          test "$total" -eq 12000
```

- The runner user has the id 1001, and the image runs as 1000 by default. Every `docker run` of
  the job therefore passes `--user "$(id -u):$(id -g)"`.
- `/state` comes from a folder that the job creates with `mkdir -p`. A named volume would belong to
  id 1000, and the runner user could not open it.
- An output folder, such as the one of an `--export`, must also be created in the workspace before
  the first run.
- `--index` exits with code 6 when the file cannot be indexed, which fails the step at once.
  `jq -e` fails it when messages could not be read.

## How do I extract the mail of one person?

A GDPR access request asks for every message that a person sent or received. `--extract` exports
them straight from an archive, without adding it to the library:

```sh
mkdir -p requests/alice
mbox-viewer --extract ~/Archives/takeout-001.zip \
  --query 'from:alice@example.com OR to:alice@example.com OR cc:alice@example.com' \
  --out requests/alice --format eml_zip
```

`--format` takes `mbox`, the default, or `eml_zip` for one `.eml` file per message in a zip file.
On a mailbox that is already indexed, `--export "All mail" --query ...` does the same without the
private copy. A loop handles a list of addresses, one per line in `addresses.txt`:

```sh
while read -r address; do
  mkdir -p "requests/$address"
  mbox-viewer --extract ~/Archives/takeout-001.zip \
    --query "from:$address OR to:$address OR cc:$address" \
    --out "requests/$address" --format eml_zip --progress none
done < addresses.txt
```

With the Docker image, create `requests/` first, mount it as `-v "$PWD/requests:/out"` and write
`--out /out/alice`. The folder must be writable by the user of the container, as
[Which user does the container run as?](/docs/command-line/docker#which-user-does-the-container-run-as)
explains. A query that matches nothing exits with code 1 and writes no file.

## How do I count messages past a retention period?

`--count` gives the number of messages older than a date, and `--stats` shows how they spread
over the months:

```sh
mbox-viewer --count "All mail" 'before:2019-01-01'
mbox-viewer --stats "All mail" 'before:2019-01-01' --group-by month --limit 100 --json
```

The date is an example of a retention limit. Mbox Viewer never deletes mail from a source file, so
the count is a report for the person who cleans the mail server or the archive. Months are
counted in the time zone of the computer.

## How do I process the results with jq?

The JSON output is stable, so `jq` can turn it into the input of another command or into a CSV
file.

Tag the 50 most recent messages of a search. `--add-tag` reads the ids from standard input with
`--ids -`, and the tag must exist:

```sh
mbox-viewer --create-tag "All mail" review
mbox-viewer --search "All mail" 'from:bank has:attachment' --limit 50 --json \
  | jq -r '.items[].id' \
  | mbox-viewer --add-tag "All mail" review --ids -
```

Write the senders of the last year into a CSV file:

```sh
mbox-viewer --stats "All mail" 'newer_than:1y' --group-by sender --limit 100 --json \
  | jq -r '.buckets[] | [.key, .count] | @csv' > senders.csv
```

List the mailboxes that are ready, one name per line:

```sh
mbox-viewer --list-mailboxes --json | jq -r '.mailboxes[] | select(.status == "ready") | .name'
```

The [reference](/docs/command-line/reference) gives the JSON shape of every command.

## What are the limits?

- `--update` reads a changed source file again from the start and rebuilds its index. It does not
  append new messages to an existing index.
- The commands that need the app to be closed exit with code 5 while it is open, unless `--wait`
  is given.
- On Windows, the executable is a windowed program. A scheduled batch file waits for it, but an
  interactive `cmd.exe` needs `start "" /wait`, and PowerShell needs `Start-Process -Wait`.
- Mbox Viewer sends no notification of its own. Use the mail of cron, the journal of systemd or the
  exit code to learn about a failure.
