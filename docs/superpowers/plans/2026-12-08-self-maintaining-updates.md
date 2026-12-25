# Self-maintaining updates and security: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** the repository merges routine dependency updates by itself, refreshes its Docker image weekly, and opens a GitHub issue for every decision that needs the owner; the findings open today are fixed or accepted.

**Architecture:** four small pieces around the existing daily check: a Dependabot configuration, a merge workflow on `workflow_run` of the CI with a tested Node script that classifies an update, a reusable Docker workflow shared by the release and a weekly refresh (the Dockerfile takes the executable from the published image), and an alert step of the daily check backed by a tested `alertItems` rule. Documentation for the maintainer in `SECURITY.md`, for the user on two site pages.

**Tech Stack:** GitHub Actions, Dependabot, `gh`, Docker buildx, Node 22 built-ins (`node --test`), Rust (cargo, clippy).

**Spec:** `docs/superpowers/specs/2026-12-08-self-maintaining-updates-design.md` (sections 6.1 to 6.7).

## Global Constraints

- English everywhere; never the em dash (U+2014); Node 22 built-ins only; no new dependency without saying so in the report.
- Shells that run cargo or npm start with `export PATH="/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:/opt/homebrew/opt/llvm/bin:$PATH"`. Never `cargo clean`. No `unwrap()` outside tests.
- Script tests: `node --test 'scripts/*.test.cjs'` (the directory form fails on Node 22).
- Workflows: third-party actions pinned by commit SHA with the version in a comment (new ones); first-party `actions/*` and `docker/*` as the existing workflows do. Every `run` block passes `bash -n`; the YAML parses (`python3 -c 'import yaml,sys; yaml.safe_load(open(sys.argv[1]))' <file>` or ruby). Never run a workflow by pushing: the lead opens the pull request.
- Documentation pages: writing rules of `docs/superpowers/specs/2026-12-02-website-docs-design.md` section 5, enforced by `npm run docs:build`; no context leakage (a page says what the reader gets, not how the workflow is wired); `{{version}}` only. `npm run check:versions` passes.
- Commit messages end with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>` and `Claude-Session: https://claude.ai/code/session_01CNEcDAbHszksCyZDE6wK8Q`.
- Read-only on GitHub (`gh` reads are fine); never push; never download or execute binaries outside Docker builds of this repository's Dockerfile.

## Review Focus

1. A Dependabot pull request from a fork, or an old CI run completing after a rebase, must never be merged: the merge workflow checks the repository, the event and the head sha (Task 3 tests the classifier; the workflow conditions are reviewed by reading).
2. A security update without `update-type` lines must be classified from the versions, not treated as major by accident (Task 3 test `security update without update-type lines`).
3. The weekly refresh must not recompile and must not reuse a cached `apt-get` layer (Task 2: `BINARY_IMAGE` plus `fresh: true`; the implementer builds the refresh variant locally).
4. An expired acceptance or a failing scanner must alert once, not every day (Task 4 tests on `alerted`).
5. `quick-xml` 0.38 must not survive in `Cargo.lock` through `plist` (Task 1 step).

---

### Task 1: Rust findings fixed or accepted now

**Files:**
- Modify: `src-tauri/Cargo.toml` (`quick-xml = "0.42"`), `src-tauri/Cargo.lock`
- Modify: `docs/security/accepted.json`
- Modify (only if the API changed): the files that use `quick_xml` (`grep -rl quick_xml src-tauri/src`)

**Interfaces:**
- Produces: `docs/security/accepted.json` entries `{ "key": "<package>@<ID>", "reason": "...", "until": "2027-06-01" }` for `chrono@RUSTSEC-2026-0543`, `zbus_names@RUSTSEC-2026-0371`, `zvariant@RUSTSEC-2026-0370`, `zvariant_derive@RUSTSEC-2026-0372`. The key format is the one `scripts/security-report.cjs` documents (package in lower case, then an identifier).

- [ ] **Step 1: Bump the direct dependency and the lock file**

In `src-tauri/Cargo.toml` set `quick-xml = "0.42"` (keep its features). Then, from `src-tauri`: `cargo update -p quick-xml -p plist -p serde_json -p pin-project-lite`. If `plist` still requires `quick-xml` 0.38, run `cargo update -p plist --precise 1.10.5` (latest; check `cargo search plist` is not needed, the version is in the spec). Expected after the step: `grep -A1 'name = "quick-xml"' src-tauri/Cargo.lock` shows no version below 0.41; `serde_json` at 1.0.157 or later; `pin-project-lite` above 0.2.18.

- [ ] **Step 2: Build, adapt, test**

`cargo check --all-targets` and `cargo check --no-default-features --all-targets`; fix the `quick_xml` call sites if the 0.42 API changed (read `~/.cargo/registry/src/*/quick-xml-0.42.*/CHANGELOG.md`). Then `cargo clippy --all-targets -- -D warnings`, `cargo clippy --no-default-features --all-targets -- -D warnings`, `cargo test --no-default-features`. Expected: all green.

- [ ] **Step 3: Accept the findings without a fix**

Write `docs/security/accepted.json` with the four entries. Reasons (English, one sentence each): chrono: "Direct dependency, unmaintained advisory without a vulnerability; moving to jiff or time is a separate decision." zbus_names, zvariant, zvariant_derive: "Linux-only transitive dependency of Tauri's GTK stack; revisited when Tauri moves." `until` 2027-06-01 for all. Check: `node -e 'JSON.parse(require("fs").readFileSync("docs/security/accepted.json","utf8"))'`.

- [ ] **Step 4: Dry-run the report with the fixtures to prove the file still loads**

`node scripts/security-report.cjs --input scripts/fixtures/security --out docs/security --date 2026-12-09 --run-url https://example.invalid/run --dry-run` writes nothing and must not fail (the fixtures' findings do not match the accepted keys; the "Accepted entries matching no finding" line may appear).

- [ ] **Step 5: Commit**

```bash
git add src-tauri/Cargo.toml src-tauri/Cargo.lock docs/security/accepted.json src-tauri/src
git commit -m "Dependencies: quick-xml 0.42 and plist, serde_json 1.0.157, pin-project-lite refreshed; unmaintained crates accepted until 2027-06-01"
```

### Task 2: Dockerfile with a binary source, reusable Docker workflow, weekly refresh

**Files:**
- Modify: `Dockerfile`
- Create: `.github/workflows/docker-image.yml` (reusable, `on: workflow_call`)
- Modify: `.github/workflows/release.yml` (the `docker` and `docker-manifest` jobs become one call)
- Create: `.github/workflows/docker-refresh.yml`

**Interfaces:**
- Produces: `docker-image.yml` inputs `ref` (string, required), `version` (string, required, `X.Y.Z`), `push` (boolean, default false), `binary_image` (string, default ""), `fresh` (boolean, default false). Outputs: none. Secrets: inherited `GITHUB_TOKEN` (`packages: write` from the caller).

- [ ] **Step 1: Dockerfile**

Add `ARG BINARY_IMAGE=builder` as the first instruction after the comment block. In the builder stage, install to `/usr/local/bin/mbox-viewer` instead of `/out/mbox-viewer`. Add `FROM ${BINARY_IMAGE} AS binary` between the builder and the runtime stage. In the runtime `RUN`, add `&& apt-get upgrade -y` right after `apt-get update`. Change the `COPY --from=builder /out/mbox-viewer ...` line to `COPY --from=binary /usr/local/bin/mbox-viewer /usr/local/bin/mbox-viewer`. Update the header comment (two lines: a release compiles; the weekly refresh passes `BINARY_IMAGE=ghcr.io/baptgb/mbox-viewer:X.Y.Z` and reuses the published executable; spec reference `2026-12-08-self-maintaining-updates-design.md` 6.3).

- [ ] **Step 2: Build the refresh variant locally and smoke-test it**

`docker build --pull --no-cache --build-arg BINARY_IMAGE=ghcr.io/baptgb/mbox-viewer:0.12.0 --build-arg VERSION=0.12.0 -t mbox-viewer:refresh .` then `scripts/docker-smoke.sh mbox-viewer:refresh 0.12.0`. Expected: the build pulls the published image and never runs cargo; the smoke test passes. (The compiling variant is exercised by the CI's headless job on the pull request; do not run it locally.)

- [ ] **Step 3: Reusable workflow `docker-image.yml`**

Move the two jobs of `release.yml` (lines of the `docker` matrix job and `docker-manifest`) into `docker-image.yml` under `on: workflow_call` with the inputs above. Differences from today: checkout `ref: ${{ inputs.ref }}`; the version comes from `inputs.version` (no `jq .version package.json`); `build-args` gain `BINARY_IMAGE=${{ inputs.binary_image }}` only when it is not empty (use a step that writes the list of build args to an output); `pull: ${{ inputs.fresh }}` and `no-cache: ${{ inputs.fresh }}` on both build steps; the push steps and the manifest job run when `inputs.push`; the manifest job computes the three tags from `inputs.version` with shell (`X.Y.Z`, `X.Y`, `latest`) and no longer uses `docker/metadata-action`; `cache-from`/`cache-to` only when not `fresh`. Keep the smoke test, the digest artifact round trip and the annotations as they are.

- [ ] **Step 4: `release.yml` calls it**

Replace the two jobs with:

```yaml
  docker:
    needs: prepare
    if: ${{ !cancelled() && (needs.prepare.result == 'success' || needs.prepare.result == 'skipped') }}
    permissions:
      contents: read
      packages: write
    uses: ./.github/workflows/docker-image.yml
    with:
      ref: ${{ github.ref }}
      version: ${{ needs.prepare.outputs.version || '' }}
      push: ${{ github.ref_type == 'tag' }}
```

Check how `prepare` exposes the version (it reads package.json); if it has no output, add `outputs: version` to `prepare` and, for manual runs where `prepare` is skipped, read the version in the reusable workflow when `inputs.version` is empty (`jq -r .version package.json` after checkout). Update the header comment of `release.yml`.

- [ ] **Step 5: `docker-refresh.yml`**

```yaml
name: Docker refresh
on:
  schedule:
    - cron: "41 4 * * 1"
  workflow_dispatch:
permissions: {}
jobs:
  release:
    runs-on: ubuntu-latest
    permissions:
      contents: read
    outputs:
      version: ${{ steps.latest.outputs.version }}
    steps:
      - name: Latest published release
        id: latest
        env:
          GH_TOKEN: ${{ github.token }}
        run: |
          TAG="$(gh release view --repo "$GITHUB_REPOSITORY" --json tagName --jq .tagName)"
          [[ "$TAG" =~ ^v([0-9]+\.[0-9]+\.[0-9]+)$ ]] || { echo "unexpected tag $TAG" >&2; exit 1; }
          echo "version=${BASH_REMATCH[1]}" >> "$GITHUB_OUTPUT"
  image:
    needs: release
    permissions:
      contents: read
      packages: write
    uses: ./.github/workflows/docker-image.yml
    with:
      ref: main
      version: ${{ needs.release.outputs.version }}
      push: true
      binary_image: ghcr.io/baptgb/mbox-viewer:${{ needs.release.outputs.version }}
      fresh: true
```

Header comment: what it does, when, and that a run from the Actions tab does the same.

- [ ] **Step 6: Validate the three YAML files and every run block**

Parse the YAML; `bash -n` each `run` block (extract with a small script or by hand); the files hold no U+2014 character (grep for it by code point). Check with `gh api repos/baptgb/mbox-viewer/actions/workflows` that no name collides. Expected: no error.

- [ ] **Step 7: Commit**

```bash
git add Dockerfile .github/workflows/docker-image.yml .github/workflows/release.yml .github/workflows/docker-refresh.yml
git commit -m "Docker: weekly refresh of the published image around the released executable, Docker jobs shared by the release and the refresh"
```

### Task 3: Dependabot configuration, update classifier, merge workflow

**Files:**
- Create: `.github/dependabot.yml`
- Create: `scripts/dependabot-update-kind.cjs`, `scripts/dependabot-update-kind.test.cjs`
- Create: `.github/workflows/dependabot-merge.yml`

**Interfaces:**
- Produces: `node scripts/dependabot-update-kind.cjs --commits <file.json> --files <file.json>` prints one of `patch`, `minor`, `major`, `workflow` and exits 0; exits 1 with a message on unreadable input. `commits` is the JSON array that `gh api repos/{owner}/{repo}/pulls/<n>/commits` returns (each with `commit.message`); `files` is the JSON array of `gh pr view <n> --json files --jq .files` (each with `path`). Exports `classify(commitMessages: string[], paths: string[]): "patch"|"minor"|"minor"|"major"|"workflow"` and `compareKind(from, to)`.

- [ ] **Step 1: Write the failing tests** (`scripts/dependabot-update-kind.test.cjs`, `node:test` + `node:assert/strict`)

Cases, each with a realistic Dependabot commit body:
- `version update with update-type lines` : body with `update-type: version-update:semver-patch` twice gives `patch`; one `semver-minor` among them gives `minor`; one `semver-major` gives `major`.
- `security update without update-type lines` : body "Bumps [zip](https://github.com/zip-rs/zip2) from 8.6.0 to 9.0.5." plus a YAML block with `dependency-name: zip` and `dependency-version: 9.0.5` and no `update-type` gives `major`; "from 3.17.0 to 3.25.0" gives `minor`; "from 1.0.154 to 1.0.157" gives `patch`.
- `pre-1.0 minor is major` : "from 0.38.4 to 0.41.0" gives `major`; "from 0.2.18 to 0.2.19" gives `patch`.
- `grouped update` : body "Bumps the rust-minor-and-patch group with 3 updates" followed by three "Updates `x` from A to B" lines gives the highest kind of the three.
- `workflow file` : paths containing `.github/workflows/ci.yml` give `workflow` whatever the versions.
- `nothing readable is major` : an empty body gives `major`.
- `compareKind` : `("1.2.3","1.2.4")` patch, `("1.2.3","1.3.0")` minor, `("1.2.3","2.0.0")` major, `("0.9.1","0.10.0")` major, `("1.2.3","1.2.3-rc1")` major (unparsable or pre-release target counts as major).

- [ ] **Step 2: Run them to see them fail** : `node --test 'scripts/*.test.cjs'` fails on the missing module.

- [ ] **Step 3: Implement `scripts/dependabot-update-kind.cjs`**

Header comment with usage and the rule (spec 6.2 step 2). `compareKind` parses `^(\d+)\.(\d+)\.(\d+)$` on both sides, returns `major` when either does not parse. `classify` collects, per dependency: `update-type:` lines if present; else pairs from `/\bfrom (\S+) to (\S+)/` sentences (`Bumps`/`Updates`/`Bump`) and `dependency-version` with the previous version from the same sentence. Returns `workflow` first when a path starts with `.github/workflows/`. The command line reads the two JSON files and prints the kind.

- [ ] **Step 4: Run the tests, expect pass. Also run the script on this repository's real data**: `gh api repos/baptgb/mbox-viewer/pulls/5/commits > /tmp/c.json; gh pr view 5 --repo baptgb/mbox-viewer --json files --jq .files > /tmp/f.json; node scripts/dependabot-update-kind.cjs --commits /tmp/c.json --files /tmp/f.json` must print `major` (zip 8.6.0 to 9.0.5); the same for pull request 2 (serde_with) must print `minor`.

- [ ] **Step 5: `.github/dependabot.yml`** (spec 6.1)

```yaml
version: 2
updates:
  - package-ecosystem: cargo
    directory: /src-tauri
    schedule: { interval: weekly, day: monday, time: "04:00", timezone: Etc/UTC }
    cooldown: { default-days: 7 }
    open-pull-requests-limit: 10
    groups:
      rust-minor-and-patch:
        update-types: [minor, patch]
  - package-ecosystem: npm
    directory: /
    schedule: { interval: weekly, day: monday, time: "04:00", timezone: Etc/UTC }
    cooldown: { default-days: 7 }
    open-pull-requests-limit: 5
    groups:
      npm-minor-and-patch:
        update-types: [minor, patch]
  - package-ecosystem: github-actions
    directory: /
    schedule: { interval: monthly }
    cooldown: { default-days: 7 }
    open-pull-requests-limit: 5
    groups:
      actions:
        patterns: ["*"]
  - package-ecosystem: docker
    directory: /
    schedule: { interval: weekly, day: monday, time: "04:00", timezone: Etc/UTC }
    cooldown: { default-days: 7 }
    open-pull-requests-limit: 5
```

Write it in block style with a header comment (what each entry covers, the merge workflow that follows). Validate with the YAML parser and against the Dependabot options reference (web) for every key used.

- [ ] **Step 6: `.github/workflows/dependabot-merge.yml`** (spec 6.2)

```yaml
name: Dependabot merge
on:
  workflow_run:
    workflows: ["CI"]
    types: [completed]
permissions: {}
concurrency:
  group: dependabot-merge-${{ github.event.workflow_run.head_branch }}
  cancel-in-progress: false
jobs:
  decide:
    if: ${{ github.event.workflow_run.event == 'pull_request' && github.event.workflow_run.head_repository.full_name == github.repository && startsWith(github.event.workflow_run.head_branch, 'dependabot/') }}
    runs-on: ubuntu-latest
    timeout-minutes: 10
    permissions:
      contents: write
      pull-requests: write
      issues: write
    steps:
      - uses: actions/checkout@v4
        with:
          sparse-checkout: scripts/dependabot-update-kind.cjs
          sparse-checkout-cone-mode: false
      - uses: actions/setup-node@v4
        with:
          node-version: 22
      - name: Merge or ask
        env:
          GH_TOKEN: ${{ github.token }}
          BRANCH: ${{ github.event.workflow_run.head_branch }}
          HEAD_SHA: ${{ github.event.workflow_run.head_sha }}
          CONCLUSION: ${{ github.event.workflow_run.conclusion }}
          RUN_URL: ${{ github.event.workflow_run.html_url }}
        run: |
          ...
```

The run block: list the open pull requests of the branch by Dependabot (`gh pr list --head "$BRANCH" --author app/dependabot --state open --json number,title,headRefOid,url`); exactly one, else exit 0 with a message; its `headRefOid` must equal `HEAD_SHA`, else exit 0 ("the CI run is not for the current head"); fetch commits and files; `KIND=$(node scripts/dependabot-update-kind.cjs ...)`; if `CONCLUSION == success` and `KIND` is `minor` or `patch`: `gh pr merge "$NUMBER" --merge --delete-branch --match-head-commit "$HEAD_SHA"`; else: title `Dependabot: <title> needs a decision`; `gh issue list --search "<title> in:title" --state open --json number` empty: `gh issue create --title ... --body-file body.md` where the body names the reason (the CI failed with the run link; major update; update of a workflow file), the pull request link and the three options (spec 6.2 step 4). The checkout reads only the classifier from `main` (the workflow runs on the default branch): no pull request code runs.

- [ ] **Step 7: Validate** : YAML parses; `bash -n` of the run block; no em dash; `node --test 'scripts/*.test.cjs'` green.

- [ ] **Step 8: Commit**

```bash
git add .github/dependabot.yml scripts/dependabot-update-kind.cjs scripts/dependabot-update-kind.test.cjs .github/workflows/dependabot-merge.yml
git commit -m "Dependabot: weekly version updates with a cooldown, minor and patch updates merged by a workflow once the CI is green, the rest asked in an issue"
```

### Task 4: Alerts of the daily check

**Files:**
- Modify: `scripts/security-report.cjs` (new `alertItems`, state `alerted` and `failedScanners`, `--alerts` option), `scripts/security-report.test.cjs`
- Modify: `.github/workflows/security.yml` (report job: `issues: write`, one step after the commit)
- Modify: `docs/superpowers/specs/2026-12-08-security-check-design.md` section 6.1 (one paragraph: the alert step) and 6.3 (two rows: merge workflow, weekly refresh)

**Interfaces:**
- Consumes: `diffState` report (`open`, `fixed`, `accepted`, `unmatchedAccepted`, `carried`), `loadInputs` scanners (`name`, `status`), `nextState`.
- Produces: `alertItems(previous, report, scanners, date)` returns `{ items: [{ kind, key, severity, package, id, url, text }], alerted: {...} }` where `kind` is one of `new-finding`, `policy`, `expired`, `scanner-failed`; `nextState` stores `alerted` and `failedScanners` (names with status `failed` or `skipped`? no: `failed` only). `node scripts/security-report.cjs ... --alerts <file>` writes the items as JSON to `<file>` in addition to the normal run (empty array when none) and prints the usual counts.

- [ ] **Step 1: Failing tests** (append to `scripts/security-report.test.cjs`, using the existing helpers and fixtures)

- `a new high finding of a Rust scanner alerts, a new medium one does not, a new Trivy critical does not`.
- `a new finding of unknown severity from cargo-deny alerts` (kind `new-finding`, the serde_json case).
- `an unmaintained crate alerts as policy` (cargo-deny `unmaintained` kind; key `chrono@RUSTSEC-...`).
- `an expired acceptance alerts once` : previous state with `alerted: {}`, an accepted entry with `until` before the date: first run gives one `expired` item and `alerted["expired:<key>"] = date`; a second run with that `alerted` gives no item; after the entry is removed from accepted.json (the finding fixed or re-accepted), `alerted` drops the key.
- `a scanner failing two runs in a row alerts once` : previous `failedScanners: ["osv"]`, today `osv` failed: one `scanner-failed` item; next day still failed: none; a day with `osv` ok clears `alerted["scanner:osv"]`.
- `the first run alerts nothing` (no previous state: every finding is new; the first report is not an alert storm).
- `--alerts writes the items file` through `writeReport` with a temporary out dir (dry run false, fixtures) and checks the JSON array.

- [ ] **Step 2: Run, see them fail.**

- [ ] **Step 3: Implement**

`alertItems` per spec 6.4; `nextState` gains `alerted` (object) and `failedScanners` (array of names with status `failed`); `writeReport` takes `alertsFile` and writes the JSON; `parseArgs` accepts `--alerts <file>`; the first run (no previous state) returns no item. The `url` of an item: the OSV link used by the README (`linkText`/the existing advisory link helper). `text` is one English sentence for the issue body: "<severity> <id> in <package> <version>, fixed in <x> or none known; a Dependabot pull request is open: <url>" when `report` knows one (match on the package name in the open pull request titles).

- [ ] **Step 4: Tests pass; the dry run on the fixtures still prints `open=... new=... fixed=...` as its last line; the README snapshot tests unchanged.**

- [ ] **Step 5: Workflow step** (`security.yml`, report job): add `issues: write` to its permissions; the generator call gains `--alerts "$RUNNER_TEMP/alerts.json"`; after the push, a step "Ask for decisions" (`if: always()` is wrong here: only after a successful commit step) that reads the file with `jq length`; when above 0, builds the body (title `Security check <date>: <n> findings need a decision`; one bullet per item from `.text`, then the three options and the link to the report) and `gh issue create` unless an open issue with the same title exists. Update the header comment and spec 6.1 (one paragraph) and 6.3 (rows "Dependabot merge workflow" and "Weekly image refresh": Finds/Fixes/Trace/Noise cells).

- [ ] **Step 6: Validate** : YAML, `bash -n`, no em dash, `node --test 'scripts/*.test.cjs'`.

- [ ] **Step 7: Commit**

```bash
git add scripts/security-report.cjs scripts/security-report.test.cjs .github/workflows/security.yml docs/superpowers/specs/2026-12-08-security-check-design.md
git commit -m "Security check: a GitHub issue asks for a decision on new serious findings, policy findings, expired acceptances and scanners failing twice"
```

### Task 5: Documentation

**Files:**
- Modify: `SECURITY.md` (new last section "How the repository maintains itself", spec 6.6)
- Modify: `site-src/docs/en/about/security.md`, `site-src/docs/fr/about/security.md` (spec 6.7)
- Modify: `site-src/docs/en/command-line/docker.md`, `site-src/docs/fr/command-line/docker.md` (tag table row of `{{version}}`, the FAQ "How do I update to a new version?")
- Regenerate: `site/` (`npm run docs:build`)

- [ ] **Step 1: `SECURITY.md`** : the six-line model and the limits, exactly the content of spec 6.6, as two short lists under the heading. Maintainer-facing: workflow names and file names are fine here.

- [ ] **Step 2: Security page, both languages** : in the body after "What does the check scan?" or in "How is a finding handled?": one paragraph for the reader: routine updates are merged automatically once the tests pass; the Docker image gets the current Debian fixes every week; the maintainer is asked for the rest (major updates, failed tests, findings without a fix). The FAQ "Does the check change the app I installed?" gains the sentence "Routine updates are merged automatically after the tests pass; they reach you with the next release." Keep eight FAQ entries. No workflow names, no token, no issue mechanics, no branch names.

- [ ] **Step 3: Docker page, both languages** : tag row `{{version}}`: "This release. The executable never changes; the system packages of the image are refreshed every week. Use it in scripts and MCP configurations." FAQ on updates: add "The image of a version is refreshed every week with the current system packages: `docker pull` again to get them." French mirrors it with French typography.

- [ ] **Step 4: Build and check** : `npm run docs:build` (fix every reported problem), `npm run docs:check`, `npm run check:versions`, no em dash in the five source files. Commit the regenerated `site/` files.

- [ ] **Step 5: Commit**

```bash
git add SECURITY.md site-src site
git commit -m "Docs: how the repository maintains itself, what it means for the app and the Docker image"
```
