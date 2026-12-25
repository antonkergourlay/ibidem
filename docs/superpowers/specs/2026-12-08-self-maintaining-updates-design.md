# Self-maintaining updates and security: design

Date: 2026-12-08. Status: approved by the owner in principle ("boucler le process"), details
decided by the builder and recorded here. Extends the daily security check
(`2026-12-08-security-check-design.md`, "the check").

## 1. Intent

The repository keeps its dependencies, its GitHub Actions and its Docker image up to date without
the owner, and the owner is asked only for the decisions that a routine version bump cannot settle:
a major update, an update that breaks the tests, a serious new finding, a dependency that nobody
maintains, a licence or a source outside the allowed list. Every automatic action leaves a trace
(a merged pull request, a line in the security journal, a GitHub issue for a decision).

## 2. Goals

1. Routine updates (minor and patch versions of crates, npm packages and base images) are
   proposed by Dependabot and merged by a workflow once the CI is green, with a cooldown so that
   a freshly published version waits before it is proposed. Updates of GitHub Actions are
   proposed too, and always wait for the owner (the workflow token cannot merge a change under
   `.github/workflows/`).
2. The published Docker image is rebuilt every week around the executable of the latest
   release (copied from the published image, not recompiled), on a fresh Debian base with the
   current packages, so that operating-system fixes reach users between releases.
3. The owner is alerted through a GitHub issue (GitHub e-mails the owner of the repository) when:
   a Dependabot pull request fails the CI; a Dependabot pull request is a major update or an
   update of a GitHub Action; the daily check finds, in the Rust or npm dependencies, a new
   finding of high, critical or unknown severity (unknown means no score was published: a human
   looks), a new unmaintained or yanked crate, a licence or a source outside the allowed list;
   an accepted finding expired; a scanner failed two days in a row. A condition that persists
   alerts once, not every day.
4. The findings open today that have a fix are fixed in this change (no `quick-xml` below 0.41
   left in the tree, `serde_json` 1.0.157, `pin-project-lite` no longer yanked); those without a fix are accepted
   with a reason and an expiry date (`chrono`, `zbus_names`, `zvariant`, `zvariant_derive`).
5. The maintenance model (who does what, what is automatic, what waits for the owner, what it
   does not cover) is written once, for the maintainer, and the documentation pages say what it
   means for a user in their own terms.

## 3. Non-goals and anti-goals

- No automatic merge of a major update, of a pull request whose CI is red, or of anything that
  is not a Dependabot pull request.
- No branch protection on `main`: the check and the merge workflow push and merge with the
  workflow token, and a required-checks rule would refuse the daily report commit.
- No third-party bot with write access (Renovate, Mergify) and no long-lived token: the merge
  logic is a workflow of this repository using `gh` with the workflow token only. What that
  token cannot do (merge a change of a workflow file) waits for the owner.
- No change of the release process: a release still builds and publishes the image under
  `X.Y.Z`, `X.Y` and `latest`; the weekly rebuild republishes the same tags.
- No alert for operating-system packages of the image: the weekly rebuild handles the fixable
  ones and the rest is noise.

## 4. Constraints

- Repository rules: English, no em dash (U+2014), Node 22 built-ins only in scripts. Pins of
  actions today: `security.yml` pins its third-party action by commit SHA with the version in a
  comment; the other workflows pin by major tag (`actions/*@v4`, `docker/*`, `swatinem/rust-cache`,
  `tauri-apps/tauri-action`) and `dtolnay/rust-toolchain@stable` by branch. This change keeps
  those pins (hardening them is a separate decision, listed in the limits). Writing rules of the website (`2026-12-02-website-docs-design.md` section 5) and
  the "no context leakage" rule: a documentation page says what the reader gets, not how the
  workflow is wired.
- Pushes and merges by `GITHUB_TOKEN` trigger no workflow (so a merge by the bot runs no CI on
  `main`; the CI of the pull request is the gate). `GITHUB_TOKEN` has no `workflows` permission:
  it cannot merge a pull request that changes `.github/workflows/*`.
- Dependabot writes `update-type: version-update:semver-<kind>` lines in the commit body of
  version updates (usually, not always for groups) and not for security updates; the kind is
  therefore worked out from the versions ("Bumps `x` from A to B" and the
  `dependency-version` lines), as `dependabot/fetch-metadata` 3.1 does. `workflow_run` gives
  `head_branch` as a name only: a pull request from a fork can carry the same branch name.
- Docker build cache: a `RUN` layer is reused while its instruction and its parent layer are
  unchanged, so `apt-get upgrade` in a cached stage does not run again on its own.
- Repository settings today: no branch protection, auto-merge disabled, merge commits allowed,
  "delete branch on merge" off. Dependabot security updates and alerts are enabled by the owner;
  there is no `.github/dependabot.yml` yet (so no version updates until this change).
- `cargo-deny` 0.22.3, OSV-Scanner 2.7.1, Trivy 0.77.0, as pinned by the check.

## 5. Approaches considered

1. **Branch protection and GitHub's native auto-merge.** Dependabot pull requests get
   `gh pr merge --auto`; GitHub merges them when the required checks pass. Rejected: a
   required-checks rule on `main` refuses the direct push of the daily report (a commit with no
   checks), and the owner's own pushes would need a bypass.
2. **A merge workflow on `workflow_run` of the CI (chosen).** When the CI of a `dependabot/`
   branch completes, a workflow of the base repository reads the update types from Dependabot's
   commit message and merges minor and patch updates; majors and red CIs become an issue. It
   runs no code of the pull request (no checkout), only `gh` with the workflow token.
3. **Renovate.** Built-in automerge, grouping, cooldown ("minimumReleaseAge"). Rejected: a
   third-party app with write access to the repository, and a second bot next to Dependabot
   (which the owner enabled for security updates).

## 6. Design

### 6.1 Dependabot configuration (`.github/dependabot.yml`)

Four ecosystems, all weekly on Monday 04:00 UTC (before the Monday image rebuild and the daily
check), with `cooldown: default-days: 7` (security updates ignore the cooldown):

| Ecosystem | Directory | Grouping |
|---|---|---|
| `cargo` | `/src-tauri` | one group `rust-minor-and-patch` for `minor` and `patch` update types, without the direct crates below 1.0; those have a group `rust-zero-x-patch` for `patch` only, so a 0.x minor (which waits, 6.2) comes alone and does not hold the group; majors stay single |
| `npm` | `/` | one group `npm-minor-and-patch`, same rule |
| `github-actions` | `/` | one group `actions`, all update types; monthly instead of weekly; every such pull request waits for the owner (6.2) |
| `docker` | `/` | no group (two base images, `rust:*-bookworm` and `debian:bookworm-slim`) |

`open-pull-requests-limit` 10 for cargo (the tree is large), 5 for the others. Commit messages
use the default Dependabot format. No labels (the repository has none yet; the merge workflow
does not rely on labels).

### 6.2 Merge workflow (`.github/workflows/dependabot-merge.yml`, name "Dependabot merge")

Trigger: `workflow_run` of the workflow "CI", `types: [completed]`. One job, `ubuntu-latest`,
`permissions: contents: write, pull-requests: write, issues: write`, one sparse checkout of the
classifier (see the end of this section), `gh` and `jq`. Steps:

1. Stop unless all of: `github.event.workflow_run.event == 'pull_request'`,
   `head_repository.full_name == github.repository` (no fork), `head_branch` starts with
   `dependabot/`, and exactly one open pull request matches `gh pr list --head <branch>
   --author app/dependabot --state open --json number,title,headRefOid,headRefName,...` with
   `headRefName` equal to the branch (with `--author`, gh searches and `--head` is a prefix), whose
   `headRefOid` equals `workflow_run.head_sha` (the CI tested this very commit; an older run
   that completes after a rebase does not match).
2. Classify the update with `scripts/dependabot-update-kind.cjs` (Node 22 built-ins, unit
   tested): input the commit messages of the pull request (`gh api
   repos/{owner}/{repo}/pulls/<n>/commits`) and the list of changed files; output one word.
   `foreign` when a commit is not Dependabot's (author other than `dependabot[bot]`, or a
   signature GitHub does not mark verified); `workflow` when a changed file is under
   `.github/workflows/` (the token cannot merge it); otherwise the highest kind among the
   dependencies, each taking the higher of its `update-type: version-update:semver-<kind>` line
   and the semver comparison of its versions, whichever of the two can be read (the versions come
   from the `dependency-version` lines and the first "Bumps/Updates `x` from A to B" sentence of
   the dependency, read before the first `---` or `<details>` line; semver comparison: a
   different major, or a different minor below 1.0.0, or any change of a 0.0.x version, is
   `major`; a different minor is `minor`; else `patch`), so a different minor below 1.0.0 is
   `major` even when Dependabot labels it `semver-minor`; `major` when nothing can be read.
   Security updates get the same treatment: a patch-level security fix is merged, a major one
   waits.
3. If the CI conclusion is `success` and the kind is `minor` or `patch`: `gh pr merge <n>
   --merge --delete-branch --match-head-commit <sha>`; the merge commit keeps Dependabot's
   title. Log one line, and close the open decision issue of the pull request (step 4) with a
   comment naming the CI run. A merge refused because the pull request is not mergeable (the
   error says "not mergeable" or "conflict") opens no issue: Dependabot rebases it and the next
   CI run retries.
4. Otherwise, open an issue (see 6.4) titled `Dependabot: <pull request title> needs a decision`
   with the reason (`the CI ended with <conclusion>: <run url>`, `major update`, `update of a
   workflow file (the workflow token cannot merge it)`, `a commit not made by Dependabot` or
   `the merge failed: <error>`),
   the pull request link and what the owner can do (merge after a fix, merge by hand for a
   workflow file, close, or ignore the dependency in `dependabot.yml`). One issue per pull
   request: before creating, search open issues with the same title; if one exists, add
   nothing. The issue is assigned to the owner of the repository.
5. Concurrency group `dependabot-merge-<branch>` so two CI completions of the same branch
   (synchronize after a rebase) do not race.
6. A last step, on failure of the job, opens an issue `Dependabot merge workflow failed` (or
   comments on the open one) with the run link and the branch, assigned to the owner: GitHub's
   failure e-mail goes to the actor of the CI run, Dependabot.

The workflow is safe to run with write permissions: its only checkout is a sparse checkout of
`scripts/dependabot-update-kind.cjs` from the default branch, so nothing of the pull request runs;
its commits and files are read through the API as data. A merge happens only when every commit of
the pull request is Dependabot's with a verified signature and the CI of this repository tested
that very sha.

### 6.3 Weekly image rebuild (`.github/workflows/docker-refresh.yml`, name "Docker refresh")

Trigger: cron `41 4 * * 1` (Monday 04:41 UTC, 36 minutes before the daily check) and
`workflow_dispatch`. It takes the highest release tag `vX.Y.Z` of the repository (`gh api
--paginate repos/<repo>/tags`, `sort -V`, version `X.Y.Z` without the `v`), not the latest
published GitHub release (`gh release view` skips drafts, and a release stays a draft for a while
after its tag is pushed and its image is already published as `latest`: reading it would roll
`latest` and `X.Y` back to the previous version). It checks out `main` (for the Dockerfile and
the smoke script) and builds the image with the executable taken from the published image `X.Y.Z`
instead of a compilation. For that, the Dockerfile gets a build argument `BINARY_IMAGE`:

```
ARG BINARY_IMAGE=builder
FROM rust:1.100-bookworm AS builder
...  cargo build ... && install -D -m 0755 target/release/mbox-viewer /usr/local/bin/mbox-viewer
FROM ${BINARY_IMAGE} AS binary
FROM debian:bookworm-slim
...
COPY --from=binary /usr/local/bin/mbox-viewer /usr/local/bin/mbox-viewer
```

A release build leaves the default (`builder`, the stage); the refresh passes
`BINARY_IMAGE=ghcr.io/baptgb/mbox-viewer:X.Y.Z` and buildx skips the compilation and copies the
executable of the matching platform. The runtime stage gains `apt-get upgrade -y` after
`apt-get update`. The refresh builds with `pull: true` and `no-cache: true` (cheap: no
compilation), so the base image and the packages are current; a release build keeps its cache.

To avoid two copies of the Docker jobs, the two jobs of `release.yml` (`docker` and
`docker-manifest`) move to a reusable workflow `.github/workflows/docker-image.yml`
(`on: workflow_call`) with inputs `ref` (git ref to check out), `version`, `push` (boolean),
`binary_image` (string, empty for a compilation) and `fresh` (boolean: `pull` and `no-cache`).
`release.yml` calls it with the tag, `push: github.ref_type == 'tag'`, no binary image;
`docker-refresh.yml` calls it with `main`, the release version, `push: true`, the published
image and `fresh: true`. The tags pushed are the same three (`X.Y.Z`, `X.Y`, `latest`),
computed from the version input (not from the git ref). The `org.opencontainers.image.version`
label stays the release version. The smoke test runs on the rebuilt image before the push, as
for a release. The `docker` job of `release.yml` and the `image` job of `docker-refresh.yml` share
the concurrency group `docker-image-publish` (`cancel-in-progress: false`), so a release and a
refresh never push the image at the same time.

### 6.4 Alerts from the daily check

The single report invocation of `security.yml` gains an argument `--alerts <file>`: the
generator writes the alert items to that file as a JSON array (an empty array when there are
none; nothing in a dry run). A step after the commit reads it and, when the list is not empty,
creates one issue `Security check <date>: <n> findings need a decision` with `issues: write`. The alert items,
each with the finding, its id, the package and the link of the advisory:

- new finding of severity `high`, `critical` or `unknown` reported by any scanner other than
  Trivy (cargo-deny, OSV-Scanner, npm audit, Dependabot alerts);
- new finding of cargo-deny kind `unmaintained`, `yanked`, `license` or `source` (severity
  `unknown`, policy findings);
- an accepted entry whose `until` date passed (the finding is open again);
- a scanner failed or unreadable (status `failed` or `unparsable`, not `skipped`) today and in
  the previous day's run (two days in a row); the state gains `failedScanners` for that, and
  `failedScannersBase` (the list the run compared with), which a second run on the same date
  reads instead, so a rerun does not count one day's failure twice.

"New" means first seen in this run. The two conditions that can persist (an expired acceptance,
a failing scanner) alert once: the state keeps `alerted` (condition key to the date it was
alerted) and the entry is dropped when the condition clears, so it alerts again only if it comes
back. Findings of Trivy alone never alert; findings of severity `low` or `medium` never alert
either, whatever the scanner (Dependabot and the merge workflow handle them). The first report
alerts nothing (every finding is new in it), and neither does a second run on its date. The issue body
says, for each item, what the owner can do: wait for the Dependabot pull request (linked when
open), accept it in `accepted.json` with a reason and a date, or replace the dependency. One
issue per day at most, assigned to the owner: a second run on the same day adds its full list as
a comment on that day's open issue; nothing when the list is empty.

The generator exposes `alertItems(previous, report, scanners, date)`, which returns
`{ items, alerted }` (the items, and the `alerted` map for the next state), so that the rule is
unit-tested like the rest.

### 6.5 Findings fixed or accepted now

- `quick-xml`: the direct dependency goes to `0.42` in `src-tauri/Cargo.toml` and `plist`
  (pulled by Tauri, which required `quick-xml` 0.38) is updated with `cargo update -p plist`
  so that no `quick-xml` below 0.41 remains in `Cargo.lock` (two high advisories); the code is
  adapted if the API changed; tests and clippy must pass on both feature sets.
- `serde_json` to 1.0.157 and `pin-project-lite` to a non-yanked version through
  `cargo update -p`.
- `accepted.json`: `chrono@RUSTSEC-2026-0543` (unmaintained; direct dependency; migration to
  `jiff` or `time` is a separate decision; until 2027-06-01), `zbus_names@RUSTSEC-2026-0371`,
  `zvariant@RUSTSEC-2026-0370`, `zvariant_derive@RUSTSEC-2026-0372` (D-Bus dependencies of
  `tauri-plugin-opener` and `tauri-plugin-single-instance`, built for Linux only and only with the
  `gui` feature; until 2027-06-01, revisited when those plugins move).
- `deny.toml` unchanged (`unmaintained = "all"` stays; the accepted list carries the exceptions).

### 6.6 The maintenance model, written once

A new section "How the repository maintains itself" at the end of `SECURITY.md` (maintainer and
researcher facing), in six lines: Dependabot proposes (weekly, after a 7-day cooldown; at once
for a security update); the CI tests; the merge workflow merges minor and patch updates with a
green CI; the owner decides on majors, updates of workflow files, red CIs and the findings
listed in a "needs a decision" issue; the daily check reports under `docs/security/`; the
Monday rebuild refreshes the image. And its limits: a passing test suite is the only gate of an
automatic merge; a compromised upstream release is caught only if the 7-day cooldown lets
someone else notice it first; unmaintained dependencies wait for a human; operating-system
findings without a fix stay listed; most actions are pinned by tag, not by commit; GitHub's
e-mail on a new issue is the alert channel, so the owner must watch the repository.

### 6.7 Documentation pages (user-facing, no context leakage)

- `site-src/docs/<lang>/about/security.md`: the FAQ "Does the check change the app I installed?"
  and the body gain the user-facing consequence only: routine updates are merged automatically
  once the tests pass, the Docker image gets the current Debian fixes every week, and the
  maintainer is asked for the rest. No workflow names, no token, no issue mechanics.
- `site-src/docs/<lang>/command-line/docker.md`: the tag table says that `{{version}}` always
  holds the same executable and receives the system-package fixes of the week; the FAQ entry on
  updates follows.
- `docs/superpowers/specs/2026-12-08-security-check-design.md` section 6.3 table gains the
  merge workflow and the weekly rebuild rows (maintainer-facing).

## 7. Left to the builder

The issue body wording (English, no em dash), the split of the reusable Docker workflow, the
test cases of `alertItems` and of the update-kind script, the order of the commits. The owner is
told which GitHub notification setting delivers the issues.
