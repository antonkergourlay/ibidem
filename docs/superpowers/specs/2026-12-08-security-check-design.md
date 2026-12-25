# Mbox Viewer: daily security check (v0.12.x)

Date: 2026-12-08. Status: design, to be implemented on main after 0.12.0. No em dash in this
document. Written against commit `60a6fb7` (0.12.0). Complements `.github/workflows/ci.yml`
(tests on every push) and `release.yml` (installers, Docker image).

## 1. Intent

The owner wants the project to check itself every day for known vulnerabilities and unsafe
dependencies, and to leave a written, dated trace in the repository: what was checked, with which
tools, what was found, what was fixed and what remains. The trace is for two readers: the owner,
who wants to see at a glance that the project is watched, and a visitor of the repository or the
website, for whom a privacy-first mail tool should be able to show its security routine.

The same day, the owner enabled on GitHub: Dependabot alerts, malware alerts and Dependabot
security updates (automatic pull requests for alerts that have a patch). Secret scanning and push
protection were already on. This design builds on that instead of duplicating it.

## 2. Goals

1. One scheduled GitHub Actions workflow runs once a day (and on demand) and scans:
   - the Rust dependencies (`src-tauri/Cargo.lock`): RustSec advisories, yanked crates, licences,
     crate sources;
   - the frontend dependencies (`package-lock.json`): npm advisories;
   - both lock files against the OSV database in one pass (covers the GitHub Advisory Database);
   - the published Docker image (`ghcr.io/baptgb/mbox-viewer:latest`): operating-system packages
     of the runtime image (the Rust binary inside it is built from the `Cargo.lock` of the latest
     release, while cargo-deny and OSV-Scanner read the lock file on main, so a crate fixed on
     main stays in the published image until the next release; Trivy cannot read crates from a
     binary that is not built with `cargo auditable`, and this design does not change the build);
   - the Dependabot side: its open and merged pull requests (readable with the workflow token),
     and its open alerts when a token allows it (section 4), so that the report is the one
     consolidated view.
2. The workflow writes a report in the repository and commits it every day, even when nothing
   changed: the daily line in the journal is the proof that the check ran.
3. The report says what was fixed: the Dependabot pull requests merged since the previous
   report, and every finding that was open in the previous report and is absent from this one
   (whatever fixed it: a merged pull request, a manual bump, an advisory withdrawn). No commit
   convention is asked of the owner; the generator compares states, it does not read commit
   messages.
4. The report is readable by a person: findings with severity, advisory identifier, affected
   package and version, fixed version when known, and the reason when a finding is accepted
   (ignored) instead of fixed.
5. The website documents the routine (what is checked, how often, where to read the report) and
   links to the report on GitHub.

## 3. Non-goals and anti-goals

- The workflow never changes a dependency itself: no `cargo update`, no `npm audit fix`, no lock
  file commit. Dependabot security updates open the pull requests, the CI tests them, the owner
  merges them. A bump of tantivy, mail-parser, ureq or rmcp needs the test suite and a human eye.
- The workflow never fails because of a finding: the report is the output, and the owner is
  already notified by Dependabot. A workflow failure means the workflow itself is broken.
- No Dependabot version updates (non-security bumps) for now: `dependabot.yml` would open pull
  requests for every minor release of 750 packages. It can be added later, grouped and monthly.
- No scanner that needs an account, a token of a third party or a paid plan.
- No report content on the home pages of the website: the documentation page describes the
  routine and links to the report. The home pages keep their one honest sentence about privacy.
- No fix of findings in this design: the first run will show whatever it shows, and fixing is
  ordinary maintenance afterwards.

## 4. Constraints

- Repository rules: English only, no em dash (U+2014), commit trailers of the project; the
  report is a generated file, so the generator holds the wording.
- The commit of the report must not trigger the CI or the website deployment: a push made with
  the workflow token does not start other workflows (GitHub rule), and `pages.yml` is filtered on
  `site/` anyway.
- Permissions: a job that declares a `permissions:` block gets `none` for every scope it does not
  list. The Dependabot job declares `pull-requests: read` and nothing else, and it is the only
  job that receives the alerts token; the scanning job declares `contents: read, actions: read`
  and nothing else; the commit job declares `contents: write` and runs no third-party action (see
  6.1). The Dependabot alerts endpoint is gated by the "Dependabot alerts" permission, which the
  workflow token cannot carry: the report lists the alerts only when the secret
  `DEPENDABOT_ALERTS_TOKEN` (a fine-grained token with read access to Dependabot alerts, created
  by the owner if they want that section) is present, and otherwise says "Dependabot alerts: not
  read (no token); open Dependabot pull requests are listed below". The pull requests are the
  useful part anyway: an alert with a patch becomes a pull request, and the advisories themselves
  are in the OSV results.
- The Docker scan reads the public image: no login.
- Runtime budget: under ten minutes on `ubuntu-latest`; cargo-deny and OSV-Scanner need no Rust
  build (lock files only).

## 5. Approaches considered

1. **Dependabot alone.** Free, already on, opens fixing pull requests. But its alerts live in the
   GitHub security tab only (no history in the repository, nothing to show on the website), it
   does not scan the Docker runtime image, licences or crate sources, and it says nothing on a
   quiet day. Rejected as the whole answer, kept as the fixing side.
2. **A daily workflow that scans, fixes and commits** (the first idea). The automatic fixes are
   the risky part: a lock file bump committed on main without a human, on a project whose core
   dependencies are pinned for a reason, and whose tests take fifteen minutes on three platforms.
   Rejected: the fixes go through Dependabot pull requests and the CI.
3. **A daily workflow that scans, reports and commits the report; Dependabot fixes** (chosen).
   The two do not step on each other: the workflow only reads (lock files, image, API) and writes
   one folder; Dependabot only writes pull requests. The report lists Dependabot's open alerts and
   merged pull requests, so the two appear in one place.

## 6. Design

### 6.1 Workflow

`.github/workflows/security.yml`, name "Security check":

- `on: schedule` (one cron a day, early morning UTC) and `workflow_dispatch`.
- Three jobs on `ubuntu-latest`, so that no third-party action ever runs with write access to the
  repository (in March 2026 the tags of `aquasecurity/trivy-action` were rewritten by an attacker
  to steal secrets, GHSA-69fq-xp46-6x23; `main` has no branch protection), and so that the alerts
  token never shares a job with third-party code (every step of a job can read the secrets the
  job uses):
  - `dependabot`: `permissions: pull-requests: read`; no checkout, `gh` only; reads the Dependabot
    pull requests and, with `DEPENDABOT_ALERTS_TOKEN`, the open alerts, and uploads its files as
    the artifact `security-dependabot`.
  - `scan`: `needs: dependabot`, `permissions: contents: read, actions: read`; checks out main,
    downloads the Dependabot files (so that its dry run renders the full report), runs the
    scanners, each writing a JSON file under a work directory, each with `continue-on-error` so
    one broken scanner does not hide the others (the report then says "scanner X failed: see run
    N"), and uploads the work directory as the artifact `security-scan`. Third-party actions are
    pinned by commit SHA, not by tag. Its timeout is above the sum of its step timeouts, so that a
    stalled scanner is marked failed and the report is still written.
  - `report`: `needs: scan`, `permissions: contents: write`, uses only `actions/checkout`,
    `actions/setup-node`, `actions/download-artifact` (both artifacts) and git; runs the report
    generator; commits and pushes. A `concurrency` group on the workflow so two runs never race on
    the commit.
- Status files: next to its output, each scanner writes `<name>.version` and, only where the step
  outcome means something, `<name>.status` (`ok`, `failed` or `skipped`): Trivy and the two
  Dependabot queries from their outcome, `skipped` for the alerts without a token, `failed` for
  OSV-Scanner on an exit code above 1 and for cargo-deny when its output has no summary record.
  cargo-deny, OSV-Scanner and npm audit exit non-zero when they find something, so without a
  status file the generator decides from the output: a missing output, an error document or an
  unparsable output is a failed scan (`unparsable` when the status file said `ok`).
- Scanners and how they run (exact versions and actions are the builder's choice, pinned by tag
  or commit):
  - cargo-deny (`EmbarkStudios/cargo-deny-action` or the binary): `advisories` (RustSec, yanked),
    `licenses`, `sources`, `bans` with a `src-tauri/deny.toml` committed by this work. The
    licence allow-list is what the project already depends on at the first run, listed
    explicitly; a new licence in a later run is a finding, not a silent pass.
  - OSV-Scanner (`google/osv-scanner-action` or the binary) on `src-tauri/Cargo.lock` and
    `package-lock.json`, JSON output.
  - `npm audit --json` (no install needed beyond the lock file; `npm ci` only if the builder finds
    it required).
  - Trivy (`aquasecurity/trivy-action`) on `ghcr.io/baptgb/mbox-viewer:latest`, JSON output,
    `os` and `library` scanners, severities MEDIUM and above listed, lower ones (low, unknown)
    counted: they stay out of the open findings, the state and the new and fixed counts, and one
    line under the open findings gives their number.
  - Dependabot: open and merged pull requests by `app/dependabot` (`gh pr list`, JSON; a merged
    pull request is listed once, `state.json` keeping the numbers already reported, and the first
    report only counts those merged before it); open alerts through
    `gh api repos/.../dependabot/alerts` only when `DEPENDABOT_ALERTS_TOKEN` is set (section 4).
- Commit: the GitHub Actions bot identity, message
  `Security check YYYY-MM-DD: <n> open, <m> new, <k> fixed`; the project trailers are not
  required on a bot commit (they identify an AI session; the daily commit has none). Push to
  main; if the push is rejected (someone pushed meanwhile), pull with rebase once and push again.
  Known cost, accepted by the owner: a commit lands on main every day, so a local main must be
  pulled before each push (the sessions that push already do), and a release commit and its tag
  may be followed by a bot commit the same day, which changes nothing for the tag.

Alerts (`docs/superpowers/specs/2026-12-08-self-maintaining-updates-design.md`, section 6.4): the
generator also writes, with `--alerts <file>`, the items that need a decision from the owner, and
the `report` job (`issues: write`) has a step after the commit, run whenever the generator step
succeeded (also on a day when the report did not change), that opens one issue
`Security check <date>: <n> findings need a decision`, assigned to the owner, when the list is not
empty; when an open issue of that day exists, it comments on it with the full list instead. An item is a finding first seen in this run that a scanner other than Trivy
reports with severity high, critical or unknown; a new cargo-deny policy finding (unmaintained,
yanked, license, source) whatever its severity; an accepted entry past its date whose finding is
still reported; or a scanner failed or unreadable (status `failed` or `unparsable`) in this run
and in the previous day's run. Low and medium findings and Trivy-only findings never alert, and the
first report (no previous state, or a second run on its date) alerts nothing. The two
conditions that persist (an expired acceptance, a failing scanner) alert once: `state.json` keeps
`alerted` (condition key to the date it alerted), `failedScanners` and `failedScannersBase` (what
a second run on the same date compares with), and a key leaves `alerted`
when its condition clears, so it alerts again only if the condition comes back. The issue body
gives one line per item and the three ways out: wait for the Dependabot pull request, accept the
finding in `accepted.json` with a reason and a date, or replace the dependency.

### 6.2 Report files

Folder `docs/security/`:

- `README.md`: the current state, rewritten entirely at every run. Sections: header (date, run
  link, tool versions), summary table (per scanner: findings by severity, status), open findings
  (one table row each: scanner, identifier with link, package and version, severity, fixed
  version, state: new / open since DATE / accepted with reason), Dependabot (open alerts and open
  pull requests), fixed since the previous report (merged Dependabot pull requests, closed alerts,
  findings that disappeared), accepted findings (from `accepted.json`, see below), and how to read
  the report.
- `journal/YYYY-MM.md`: one file per month, one line per day appended at the end by a run on
  main (a second run on the same day replaces that day's line): date, run number with link,
  counts (open, new, fixed), and a short note on every line, "no change" when nothing changed
  ("new: RUSTSEC-2026-0012 in hyper", "fixed: 2 Dependabot PRs merged"). A month is about thirty
  lines.
- `accepted.json`: findings the owner accepts, with the identifier, the reason and an expiry
  date; the generator moves them out of "open" and lists them under "accepted" until they expire.
  Hand-edited by the owner, never by the workflow. (cargo-deny has its own `ignore` list in
  `deny.toml`; `accepted.json` does not feed it: a finding accepted there is still reported by
  cargo-deny and moved by the generator.)
- Retention: at every run the generator deletes the journal files older than twelve months
  (git keeps their history: nothing is lost, the tree stays small). Nothing else is deleted.

The generator is a Node script, `scripts/security-report.cjs`, without dependencies (like the
other scripts of the repository), unit-tested with fixtures of each scanner's JSON with node's
built-in test runner (`node --test 'scripts/*.test.cjs'`; vitest only includes `src/**`), run by the CI, so that a change of
output format in one scanner is caught by a test and not by a broken report. The script enforces
the repository's writing rules on what it writes (no em dash, ASCII punctuation in generated
text) and renders dates as `YYYY-MM-DD`.

### 6.3 Dependabot and the workflow, side by side

| | Finds | Fixes | Trace | Noise |
|---|---|---|---|---|
| Dependabot (GitHub) | advisories of the GitHub Advisory Database for Cargo and npm, and new versions of the Cargo, npm, GitHub Actions and Docker dependencies | opens a pull request with the bump | security tab, emails, pull requests | one pull request per fixable alert, plus the weekly grouped version updates |
| Daily workflow (this design) | the same through OSV, plus RustSec, yanked crates, licences, crate sources, the Docker image | nothing | `docs/security/` in the repository, one commit a day; an issue when a decision is needed | one commit a day touching one line when nothing changed; at most one issue a day, only for new serious or policy findings, expired acceptances and a scanner failing twice |
| Dependabot merge workflow | nothing: it reads the Dependabot pull requests that the CI tested | merges, once the CI is green, a patch update or a minor update at 1.0.0 or above | the merge commit on main; an issue for a pull request it does not merge | one issue per pull request that waits for the owner (a 0.x minor, a 0.0.x change, a major update, a workflow file, a commit not made by Dependabot, a failed CI or a failed merge) |
| Weekly image refresh | nothing: the daily check reads the image it publishes | rebuilds the image of the highest release tag on current Debian packages, without compiling | the images `X.Y.Z`, `X.Y` and `latest` pushed again on Monday | one image publication a week, nothing in the repository |

### 6.4 Website and documentation

- A documentation page `about/security` (English and French): what is checked, by which tools,
  how often, what the workflow never does (no fix, no network beyond the scanners' databases and
  the public image), where the report lives (link to `docs/security/README.md` on GitHub), and
  how the owner handles a finding (Dependabot pull request, or manual fix, or accepted with a
  reason). Eight FAQ entries, the minimum that the docs build requires (docs design, section 5).
- The privacy page gets one sentence linking to the security page. `SECURITY.md` at the
  repository root (GitHub's conventional file): how to report a vulnerability (the owner's
  GitHub, private vulnerability reporting if the owner enables it) and a link to the report.
- `README.md`: one line in the existing badges or links area pointing to the report.

### 6.5 First run

The builder runs the workflow by hand once (`workflow_dispatch`) after merging, checks that the
report is right against the raw JSON files of the run, and reports to the owner what the first
run found, without fixing. If the Dependabot API call is refused with the workflow token, the
report says so (constraint in section 4) and the owner decides about a token.

## 7. Left to the builder

- Exact actions and versions, cron hour, the layout of the JSON work directory.
- The exact Markdown of the report and the journal, within section 6.2.
- Whether `accepted.json` feeds `deny.toml` or not (it does not, see 6.2).
- How the generator decides "new" and "fixed": by comparing with the previous `README.md` state
  stored as JSON alongside (`docs/security/state.json`, committed) is the suggested way.
