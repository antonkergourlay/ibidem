---
title: Security check
description: The dependencies and the Docker image of Mbox Viewer are checked every day for known vulnerabilities. See what is checked and what becomes of a finding.
section: about
order: 3
updated: 2026-12-08
related:
  - about/privacy
  - about/build-from-source
  - command-line/docker
faq:
  - q: Does the check change the app I installed?
    a: >-
      No. It checks the source code on GitHub and the published Docker image. Routine dependency
      updates are merged automatically after the tests pass; they reach you with the next release,
      as every other fix does.
  - q: Why is a finding still open?
    a: >-
      A finding stays open until the fix is merged. Either no fixed version exists yet ("Fixed in"
      then says none known), or the update is still under review. An accepted finding is listed
      apart, with its reason and its expiry date.
  - q: Can I run the same checks?
    a: >-
      Yes. The section [How do I run the same checks?](#how-do-i-run-the-same-checks) gives the
      commands for a terminal. The four tools are free and need no account.
  - q: How often does the check run?
    a: >-
      The check runs once a day at 05:17 UTC. The maintainer can also start it by hand.
  - q: Does a finding mean that the app is vulnerable?
    a: >-
      Not always. A finding means that a version used by the app matches a published advisory.
      Whether the app uses the affected code is a separate question, which the reason of an
      accepted finding answers.
  - q: Why is the Docker image scanned on its own?
    a: >-
      Its system packages come from the Debian base image, which the dependency lists of the app do
      not cover. These packages are refreshed every week, while the app inside the image changes
      only with a release.
  - q: What happens when a scanner fails?
    a: >-
      The report says so, and the findings of that scanner are kept from the previous report rather
      than counted as fixed.
  - q: How do I report a vulnerability?
    a: >-
      Follow the `SECURITY.md` file at the root of the repository. Do not describe the problem in a
      public issue: ask for a private channel first.
---

Every day, the dependencies of Mbox Viewer and its Docker image are checked against the public
databases of known vulnerabilities. The dated report is in the
[docs/security](https://github.com/baptgb/mbox-viewer/tree/main/docs/security) folder of the
repository.

## What does the check scan?

| Scanner | What it reads | What it reports |
|---|---|---|
| cargo-deny | The Rust dependencies | RustSec advisories, yanked and unmaintained crates, licenses outside the allowed list and crates from an unknown source |
| OSV-Scanner | The Rust and JavaScript dependencies | Known vulnerabilities of the OSV database, which includes the GitHub Advisory Database |
| npm audit | The JavaScript dependencies of the interface | npm advisories |
| Trivy | The published Docker image, `ghcr.io/baptgb/mbox-viewer:latest` | Known vulnerabilities in the system packages of the image. The report lists those of medium severity or higher and counts the others. |
| Dependabot | The pull requests and alerts that Dependabot opens on the repository | Its open and merged pull requests, and its open alerts |

Trivy covers what the dependency lists cannot show, which is the system packages of the image.

## When does it run?

The check runs once a day at 05:17 UTC. The maintainer can also start it by hand at any time.

## Where is the report?

| File | What it holds |
|---|---|
| [docs/security/README.md](https://github.com/baptgb/mbox-viewer/blob/main/docs/security/README.md) | The current state: each scanner with its status and version, the open findings, the Dependabot pull requests, what was fixed since the previous report and the accepted findings. |
| [docs/security/journal](https://github.com/baptgb/mbox-viewer/tree/main/docs/security/journal) | One file per month, with one line per day that gives the counts of open, new and fixed findings and a short note. The journal keeps the last twelve months. |
| [docs/security/accepted.json](https://github.com/baptgb/mbox-viewer/blob/main/docs/security/accepted.json) | The findings that the maintainer accepts, each with a reason and an expiry date. |

## How is a finding handled?

1. When a fixed version exists, Dependabot opens a pull request that updates the dependency, and
   the tests run on it.
2. When Dependabot cannot do it, the maintainer updates the dependency by hand, and the same tests
   run.
3. When no fix exists, or the affected code is not used by the app, the maintainer can accept the
   finding with a reason and an expiry date. After that date, the finding is open again.

The next report lists the finding under "Fixed since the previous report". The fix reaches your
computer with the next release of Mbox Viewer, and the
[Changelog and releases](/docs/about/changelog) page lists every release.

Routine updates, the new minor and patch versions of a dependency, are merged automatically once
the tests pass. The Docker image gets the current Debian fixes every week, even when no new version
comes out. Everything else, such as a major update or a finding without a fix, waits for the
maintainer.

## How do I run the same checks?

Run the commands below from a clone of the repository, as described in
[Build from source](/docs/about/build-from-source).

```sh
cargo deny --manifest-path src-tauri/Cargo.toml --config src-tauri/deny.toml check
osv-scanner scan source --lockfile src-tauri/Cargo.lock --lockfile package-lock.json
npm audit
trivy image --scanners vuln ghcr.io/baptgb/mbox-viewer:latest
```

The last command scans the image that [Run Mbox Viewer in Docker](/docs/command-line/docker)
describes. The connections that the app itself can make are listed in
[Privacy and offline use](/docs/about/privacy).
