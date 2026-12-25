# Daily security check Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A scheduled GitHub Actions workflow scans the Rust and npm dependencies, the Docker image and the Dependabot pull requests every day, and commits a human-readable report under `docs/security/`.

**Architecture:** Two workflow jobs: `scan` (read-only permissions, third-party scanners pinned by SHA, outputs JSON files as an artifact) and `report` (write permission, first-party actions only, runs `scripts/security-report.cjs`, commits). The generator is a dependency-free Node script with parsers per scanner, a state diff against the previous run, and Markdown renderers, tested with fixtures by node's built-in test runner.

**Tech Stack:** GitHub Actions, cargo-deny, OSV-Scanner, npm audit, Trivy, gh CLI, Node 22 (`node:test`), the existing docs generator (`npm run docs:build`).

**Spec:** `docs/superpowers/specs/2026-12-08-security-check-design.md`

## Global Constraints

- Everything in English; never the em dash character (U+2014) in code, comments, docs, generated text or commit messages.
- No new npm or Cargo dependency: the generator uses Node 22 built-ins only (`node:fs`, `node:path`, `node:test`, `node:assert`).
- The generator never changes a dependency, a lock file or anything outside `docs/security/`.
- Workflow permissions: `scan` job `contents: read, pull-requests: read, actions: read`; `report` job `contents: write`; the `report` job uses only `actions/checkout`, `actions/download-artifact` and git. Third-party actions are pinned by full commit SHA with a `# vX.Y.Z` comment.
- The workflow never fails because of a finding; a scanner failure is recorded in the report, not fatal.
- Report files: `docs/security/README.md` (rewritten), `docs/security/journal/YYYY-MM.md` (appended), `docs/security/state.json` (rewritten), `docs/security/accepted.json` (hand-edited, read only). Journals older than twelve months are deleted. Dates are `YYYY-MM-DD` in UTC.
- Ruling (lead): the accepted list is `accepted.json`, not `accepted.toml` as the spec says: Node has no TOML parser and the repository's other configuration files are JSON. It does not feed `deny.toml`.
- Commit message of the daily commit: `Security check YYYY-MM-DD: <n> open, <m> new, <k> fixed`; no trailers.
- Website docs pages follow `docs/superpowers/specs/2026-12-02-website-docs-design.md` section 5 (`npm run docs:build` enforces); the current version is written `{{version}}`.

## Review Focus

1. A scanner's JSON changes shape or lacks a field (no `aliases`, no `FixedVersion`, `severity` missing): the parser must keep the finding with `unknown` where needed, never throw. Tests in Task 1.
2. A scanner failed or produced an empty or unparsable file: the report must list it as failed with the run link and still render the others. Tests in Task 2.
3. First run with no `state.json`: every finding is `new`, nothing is `fixed`, the journal file is created. Test in Task 2.
4. An accepted entry expires (`until` before the run date): the finding goes back to the open table with "accepted until DATE, expired". Test in Task 2.
5. Month boundary and retention: a run dated `2027-01-01` writes `journal/2027-01.md` and deletes `journal/2025-12.md` (older than twelve months) but keeps `journal/2026-01.md`. Test in Task 2.

---

### Task 1: Normalised findings from the scanners' JSON

**Files:**
- Create: `scripts/security-report.cjs` (parsers and merge only in this task; exported for tests, `main` in Task 2)
- Create: `scripts/security-report.test.cjs`
- Create: `scripts/fixtures/security/` with one file per scanner: `cargo-deny.jsonl`, `osv.json`, `npm-audit.json`, `trivy.json`, `dependabot-prs.json`, `dependabot-alerts.json`, each a small realistic sample written from the tools' documented output (cargo-deny `--format json` emits one JSON object per line with `type: "diagnostic"` and `fields.severity`, `fields.code`, `fields.message`, `fields.labels[].span`, `fields.graphs[].Krate{name,version}`; OSV `results[].packages[].{package{name,version,ecosystem},vulnerabilities[]{id,aliases,summary,severity[]{type,score},database_specific{severity},affected[]{ranges[]{events[]{introduced,fixed}}}}}`; npm `vulnerabilities{<name>{name,severity,range,fixAvailable,via[]{source,title,url,severity,range}}}`; Trivy `Results[]{Target,Class,Vulnerabilities[]{VulnerabilityID,PkgName,InstalledVersion,FixedVersion,Severity,Title,PrimaryURL}}`; `gh pr list --json number,title,url,state,mergedAt,createdAt`; Dependabot alerts `[{number,state,html_url,dependency{package{ecosystem,name}},security_advisory{ghsa_id,cve_id,severity,summary},security_vulnerability{first_patched_version{identifier}}}]`).

**Interfaces:**
- Produces, in `scripts/security-report.cjs`:
  - `parseCargoDeny(text) -> Finding[]`, `parseOsv(text) -> Finding[]`, `parseNpmAudit(text) -> Finding[]`, `parseTrivy(text) -> Finding[]`, `parseDependabotPrs(text) -> Pr[]`, `parseDependabotAlerts(text) -> Finding[]`. Each throws on unparsable JSON (the caller records the failure), returns `[]` on an empty results set.
  - `Finding = { source: "cargo-deny"|"osv"|"npm-audit"|"trivy"|"dependabot", id: string, aliases: string[], package: string, ecosystem: "cargo"|"npm"|"debian"|"other", version: string|null, fixedVersion: string|null, severity: "critical"|"high"|"medium"|"low"|"unknown", title: string, url: string|null }`.
  - `Pr = { number: number, title: string, url: string, state: "open"|"merged", mergedAt: string|null }`.
  - `mergeFindings(lists: Finding[][]) -> Merged[]` where `Merged = Finding & { key: string, sources: string[] }`; key is `package.toLowerCase() + "@" + canonicalId`, canonical id is the first of a GHSA, then RUSTSEC, then CVE, then the scanner's own id, searched over `id` and `aliases`; two findings with the same key become one with the union of `sources` and `aliases`, the highest severity, and the first non-null `fixedVersion` and `url`.
  - `severityOf(value) -> severity`: maps `CRITICAL`, `error`, CVSS score >= 9 to `critical`; `HIGH`, score >= 7 to `high`; `MEDIUM`/`MODERATE`, `warning`, score >= 4 to `medium`; `LOW`, `note` to `low`; anything else to `unknown`.
  - cargo-deny mapping: `fields.code` is the id (RUSTSEC ids, or the lint name such as `license-not-encountered`, `unmaintained`, `yanked`); a lint without a crate in `graphs` gets `package: "(workspace)"`; `fields.severity` is `error` or `warning`; only `type === "diagnostic"` records count, and `help`/`note` severities are dropped.

- [ ] **Step 1: Write the fixtures and the failing tests**

```js
// scripts/security-report.test.cjs
const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const r = require("./security-report.cjs");
const fx = (n) => fs.readFileSync(path.join(__dirname, "fixtures", "security", n), "utf8");

test("osv: one finding per package and advisory, GHSA preferred as id", () => {
  const f = r.parseOsv(fx("osv.json"));
  assert.equal(f.length, 2);
  assert.equal(f[0].source, "osv");
  assert.equal(f[0].ecosystem, "cargo");
  assert.ok(f[0].aliases.length >= 1);
});
test("osv: missing severity and aliases give unknown and []", () => {
  const f = r.parseOsv(JSON.stringify({ results: [{ packages: [{ package: { name: "x", version: "1", ecosystem: "npm" }, vulnerabilities: [{ id: "GHSA-1" }] }] }] }));
  assert.equal(f[0].severity, "unknown"); assert.deepEqual(f[0].aliases, []); assert.equal(f[0].fixedVersion, null);
});
test("cargo-deny: diagnostics only, lint without crate is (workspace)", () => {
  const f = r.parseCargoDeny(fx("cargo-deny.jsonl"));
  assert.ok(f.some((x) => x.id.startsWith("RUSTSEC-")));
  assert.ok(f.every((x) => x.source === "cargo-deny"));
});
test("npm audit: empty vulnerabilities give []", () => {
  assert.deepEqual(r.parseNpmAudit(JSON.stringify({ vulnerabilities: {} })), []);
});
test("trivy: FixedVersion absent gives null, severity mapped", () => {
  const f = r.parseTrivy(fx("trivy.json"));
  assert.equal(f[0].ecosystem, "debian");
  assert.ok(["critical", "high", "medium", "low", "unknown"].includes(f[0].severity));
});
test("unparsable input throws", () => { assert.throws(() => r.parseOsv("not json")); });
test("merge: same advisory from two scanners is one finding with both sources", () => {
  const a = { source: "osv", id: "GHSA-1", aliases: ["RUSTSEC-2026-0001"], package: "Hyper", ecosystem: "cargo", version: "1.0", fixedVersion: null, severity: "medium", title: "t", url: null };
  const b = { source: "cargo-deny", id: "RUSTSEC-2026-0001", aliases: [], package: "hyper", ecosystem: "cargo", version: "1.0", fixedVersion: "1.1", severity: "high", title: "t", url: "u" };
  const m = r.mergeFindings([[a], [b]]);
  assert.equal(m.length, 1);
  assert.equal(m[0].key, "hyper@GHSA-1");
  assert.deepEqual(m[0].sources.sort(), ["cargo-deny", "osv"]);
  assert.equal(m[0].severity, "high"); assert.equal(m[0].fixedVersion, "1.1"); assert.equal(m[0].url, "u");
});
test("severityOf", () => {
  assert.equal(r.severityOf("MODERATE"), "medium"); assert.equal(r.severityOf("error"), "critical");
  assert.equal(r.severityOf(9.1), "critical"); assert.equal(r.severityOf(undefined), "unknown");
});
```

- [ ] **Step 2: Run `node --test scripts/` and see it fail** (module not found).
- [ ] **Step 3: Implement the parsers, `severityOf` and `mergeFindings` in `scripts/security-report.cjs`** (`module.exports = {...}`; a `// Security report generator: see docs/superpowers/specs/2026-12-08-security-check-design.md` header comment).
- [ ] **Step 4: Run `node --test scripts/`: all pass.**
- [ ] **Step 5: Commit** `git add scripts/security-report.cjs scripts/security-report.test.cjs scripts/fixtures/security && git commit -m "Security report: parsers for cargo-deny, OSV, npm audit, Trivy and Dependabot"`.

### Task 2: State diff, accepted entries, renderers and the command line of the generator

**Files:**
- Modify: `scripts/security-report.cjs`
- Modify: `scripts/security-report.test.cjs`
- Create: `scripts/fixtures/security/accepted.json`, `scripts/fixtures/security/state-previous.json`

**Interfaces:**
- Consumes: Task 1 exports.
- Produces:
  - `loadInputs(dir) -> { findings: Merged[], prs: Pr[], scanners: ScannerStatus[] }`: reads `cargo-deny.jsonl`, `osv.json`, `npm-audit.json`, `trivy.json`, `dependabot-prs.json`, `dependabot-alerts.json` and, for each, `<name>.status` (a text file holding `ok`, `failed` or `skipped`, written by the workflow); `ScannerStatus = { name, status: "ok"|"failed"|"skipped"|"unparsable", count: number, version: string|null }` where version comes from `<name>.version` if present. A missing or unparsable file gives `failed`/`unparsable` with `count 0`; an `alerts` file with status `skipped` renders as "Dependabot alerts: not read (no token); open Dependabot pull requests are listed below".
  - `diffState(previous: State|null, findings: Merged[], accepted: Accepted[], date) -> Report` with `State = { date, findings: { [key]: { firstSeen: date, severity } } }`, `Accepted = { key, reason, until: date }` (from `accepted.json`, an array), `Report = { date, open: (Merged & { firstSeen, isNew })[], accepted: (Merged & { reason, until })[], expired: (Merged & { until })[], fixed: { key, package, id, severity, firstSeen }[] }`. `fixed` are the keys present in `previous.findings` and absent now; accepted entries whose `until` is before `date` are `expired` and also counted in `open`.
  - `renderReadme(report, meta) -> string` and `renderJournalLine(report, meta) -> string` with `meta = { runUrl, scanners: ScannerStatus[], prs: Pr[], previousDate }`; `renderReadme` produces the sections of spec 6.2 in that order, with one Markdown table row per finding (`| Scanner(s) | Id | Package | Version | Severity | Fixed in | Since |`), ids linked (`https://osv.dev/vulnerability/<id>` for GHSA, RUSTSEC and CVE ids, the finding's `url` otherwise), and the line "No open finding." when the table is empty. `renderJournalLine` gives `| YYYY-MM-DD | [run](url) | open | new | fixed | note |` where note lists at most three ids prefixed `new:` or `fixed:`, or "no change".
  - `nextState(report) -> State`.
  - `applyRetention(outDir, date) -> string[]` deletes `journal/YYYY-MM.md` files whose month is more than twelve months before `date` and returns the deleted paths.
  - `writeReport({ inputDir, outDir, date, runUrl, dryRun }) -> { readme, journalLine, deleted, counts: { open, new, fixed } }`: reads `accepted.json` and `state.json` from `outDir` (missing means empty), writes `README.md`, appends to `journal/YYYY-MM.md` (creating it with a header `# Security check journal, YYYY-MM` and the table header), writes `state.json`, applies retention; with `dryRun` writes nothing and returns the strings.
  - Command line: `node scripts/security-report.cjs --input <dir> --out <dir> --date YYYY-MM-DD --run-url <url> [--dry-run]`; prints `counts` as `open=<n> new=<m> fixed=<k>` on stdout (the workflow reads it for the commit message); exit code 0 on success, 1 on a usage error.
  - Every generated string passes `assertAscii(text)` which throws if U+2014 appears (the writing rule), tested.

- [ ] **Step 1: Add the failing tests**

```js
test("first run: everything new, nothing fixed, journal created", () => {
  const out = fs.mkdtempSync(path.join(require("node:os").tmpdir(), "sec-"));
  const res = r.writeReport({ inputDir: path.join(__dirname, "fixtures", "security"), outDir: out, date: "2026-12-08", runUrl: "https://example/run/1", dryRun: false });
  assert.equal(res.counts.fixed, 0); assert.ok(res.counts.new > 0); assert.equal(res.counts.new, res.counts.open);
  assert.ok(fs.existsSync(path.join(out, "journal", "2026-12.md")));
  assert.match(fs.readFileSync(path.join(out, "README.md"), "utf8"), /## Open findings/);
});
test("second run: a finding that disappeared is listed as fixed", () => {
  const prev = { date: "2026-12-07", findings: { "gone@GHSA-0": { firstSeen: "2026-11-01", severity: "high" } } };
  const rep = r.diffState(prev, [], [], "2026-12-08");
  assert.equal(rep.fixed.length, 1); assert.equal(rep.fixed[0].firstSeen, "2026-11-01");
});
test("accepted entry moves out of open until it expires", () => {
  const f = { key: "x@GHSA-9", source: "osv", sources: ["osv"], id: "GHSA-9", aliases: [], package: "x", ecosystem: "npm", version: "1", fixedVersion: null, severity: "low", title: "t", url: null };
  const ok = r.diffState(null, [f], [{ key: "x@GHSA-9", reason: "dev only", until: "2027-01-01" }], "2026-12-08");
  assert.equal(ok.open.length, 0); assert.equal(ok.accepted.length, 1);
  const exp = r.diffState(null, [f], [{ key: "x@GHSA-9", reason: "dev only", until: "2026-12-01" }], "2026-12-08");
  assert.equal(exp.open.length, 1); assert.equal(exp.expired.length, 1);
});
test("failed scanner is reported, others still rendered", () => {
  const out = fs.mkdtempSync(path.join(require("node:os").tmpdir(), "sec-"));
  const inp = fs.mkdtempSync(path.join(require("node:os").tmpdir(), "in-"));
  for (const n of fs.readdirSync(path.join(__dirname, "fixtures", "security"))) fs.copyFileSync(path.join(__dirname, "fixtures", "security", n), path.join(inp, n));
  fs.writeFileSync(path.join(inp, "trivy.json"), "garbage"); fs.writeFileSync(path.join(inp, "trivy.status"), "failed");
  const res = r.writeReport({ inputDir: inp, outDir: out, date: "2026-12-08", runUrl: "https://example/run/2", dryRun: true });
  assert.match(res.readme, /trivy.*failed/i); assert.match(res.readme, /osv/i);
});
test("retention deletes journals older than twelve months only", () => {
  const out = fs.mkdtempSync(path.join(require("node:os").tmpdir(), "sec-"));
  fs.mkdirSync(path.join(out, "journal"));
  for (const m of ["2025-12", "2026-01", "2026-12"]) fs.writeFileSync(path.join(out, "journal", m + ".md"), "x");
  const del = r.applyRetention(out, "2027-01-01");
  assert.deepEqual(del.map((p) => path.basename(p)), ["2025-12.md"]);
  assert.ok(fs.existsSync(path.join(out, "journal", "2026-01.md")));
});
test("generated text never holds an em dash", () => { assert.throws(() => r.assertAscii("a \u2014 b")); });
```

- [ ] **Step 2: Run `node --test scripts/`: the new tests fail.**
- [ ] **Step 3: Implement `loadInputs`, `diffState`, `renderReadme`, `renderJournalLine`, `nextState`, `applyRetention`, `writeReport`, `assertAscii` and the `main` guarded by `require.main === module`.** The README header: `# Security check` then one paragraph "Generated by the Security check workflow on DATE (run N). Nothing here is edited by hand except accepted.json. How the check works: <link to https://baptgb.github.io/mbox-viewer/docs/about/security.html>." Tool versions table from `ScannerStatus.version`.
- [ ] **Step 4: Run `node --test scripts/`: all pass. Run a dry run on the fixtures and read the output:** `node scripts/security-report.cjs --input scripts/fixtures/security --out /tmp/sec-out --date 2026-12-08 --run-url https://example/run/1 --dry-run` prints `open=... new=... fixed=0`.
- [ ] **Step 5: Commit** `git commit -m "Security report: state diff, accepted entries, renderers and command line"`.

### Task 3: The workflow, deny.toml and the CI test step

**Files:**
- Create: `.github/workflows/security.yml`
- Create: `src-tauri/deny.toml`
- Modify: `.github/workflows/ci.yml` (one step `node --test scripts/` in the `test` job, after the existing Node steps)

**Interfaces:**
- Consumes: the generator command line of Task 2 and the input file names of `loadInputs` (`<name>.json`/`.jsonl`, `<name>.status`, `<name>.version`).
- Produces: the artifact `security-scan` holding the input directory; the `report` job's commit.

- [ ] **Step 1: Write `src-tauri/deny.toml`.** Run `cargo deny` is not installed locally: write the file from the cargo-deny 0.18 documentation: `[advisories] version = 2, yanked = "deny"` (unmaintained and unsound are findings by default), `[licenses] version = 2, allow = [...]` listing exactly the licences present in the tree (compute them with `cargo metadata --format-version 1 | node -e '...'` over `packages[].license`, split on `OR`/`/`, unique, and list each; `confidence-threshold = 0.8`), `[bans] multiple-versions = "allow"` (the tree has duplicates by design, a ban would be noise), `wildcards = "deny"`, `[sources] unknown-registry = "deny", unknown-git = "deny"`. Commit the list of licences you found in the task report.
- [ ] **Step 2: Write `.github/workflows/security.yml`.** `name: Security check`; `on: schedule: [{cron: "17 5 * * *"}]`, `workflow_dispatch`, and `pull_request: paths: [".github/workflows/security.yml", "scripts/security-report.cjs", "scripts/fixtures/security/**", "src-tauri/deny.toml"]` (the scan job runs on such a pull request, the report job does not). `concurrency: { group: security-check, cancel-in-progress: false }`. Job `scan` (`ubuntu-latest`, `permissions: { contents: read, pull-requests: read, actions: read }`, `timeout-minutes: 20`): checkout; `mkdir -p scan`; for each scanner one step with `continue-on-error: true` that writes `scan/<name>.json` (or `.jsonl`), `scan/<name>.version` and `scan/<name>.status` (`ok` on success, `failed` otherwise, written by a following step with `if: always()` reading `steps.<id>.outcome`):
  - cargo-deny: `EmbarkStudios/cargo-deny-action` pinned by SHA (resolve the SHA of its latest `v2.x` tag with `gh api repos/EmbarkStudios/cargo-deny-action/git/ref/tags/<tag>`), `manifest-path: src-tauri/Cargo.toml`, `command: check`, `arguments: --format json`, `log-level: warn`; its stderr/stdout redirected to `scan/cargo-deny.jsonl` (if the action cannot redirect, install the binary from its GitHub release instead, pinned by version and sha256, and run `cargo deny --manifest-path src-tauri/Cargo.toml --format json check 2> scan/cargo-deny.jsonl`; say which in the report).
  - OSV-Scanner: `google/osv-scanner-action/osv-scanner-action` pinned by SHA, `scan-args: --format json --output scan/osv.json --lockfile src-tauri/Cargo.lock --lockfile package-lock.json` (the exit code is non-zero when findings exist: `continue-on-error` covers it; treat exit codes 0 and 1 as `ok`, others as `failed`).
  - npm audit: `npm audit --json > scan/npm-audit.json || true` after `actions/setup-node` with `cache: npm` (no install).
  - Trivy: `aquasecurity/trivy-action` pinned by SHA, `image-ref: ghcr.io/baptgb/mbox-viewer:latest`, `format: json`, `output: scan/trivy.json`, `scanners: vuln`, `exit-code: 0`, `ignore-unfixed: false`.
  - Dependabot pull requests: `gh pr list --repo ${{ github.repository }} --author app/dependabot --state all --limit 100 --json number,title,url,state,mergedAt,createdAt > scan/dependabot-prs.json` with `GH_TOKEN: ${{ github.token }}`.
  - Dependabot alerts: if `secrets.DEPENDABOT_ALERTS_TOKEN` is empty write `skipped` to `scan/dependabot-alerts.status` and `[]` to the json; else `gh api "repos/${{ github.repository }}/dependabot/alerts?state=open&per_page=100" > scan/dependabot-alerts.json` with that token.
  - Dry report: `node scripts/security-report.cjs --input scan --out docs/security --date "$(date -u +%F)" --run-url "$RUN_URL" --dry-run > scan/dry-run.txt` (so a pull request run shows the rendered report in the artifact).
  - `actions/upload-artifact` of `scan/` as `security-scan`, `retention-days: 30`.
  Job `report` (`needs: scan`, `if: github.event_name != 'pull_request'`, `permissions: { contents: write }`): `actions/checkout` with `ref: main`; `actions/download-artifact` `security-scan` into `scan/`; `COUNTS=$(node scripts/security-report.cjs --input scan --out docs/security --date "$(date -u +%F)" --run-url "$RUN_URL")`; `git config user.name "github-actions[bot]"`, `user.email "41898282+github-actions[bot]@users.noreply.github.com"`; `git add docs/security`; commit `Security check $(date -u +%F): <open> open, <new> new, <fixed> fixed` parsed from `$COUNTS`; `git push || (git pull --rebase origin main && git push)`. `RUN_URL` is `${{ github.server_url }}/${{ github.repository }}/actions/runs/${{ github.run_id }}`.
- [ ] **Step 3: Validate the YAML** with `node -e "require('node:fs').readFileSync('.github/workflows/security.yml','utf8')"` is not enough: run `npx --no-install yaml` is absent, so parse with `python3 -c "import yaml,sys; yaml.safe_load(open('.github/workflows/security.yml'))"` (PyYAML is present on this Mac; if not, `ruby -ryaml -e 'YAML.load_file(".github/workflows/security.yml")'`). Expected: no error. Check every `uses:` of a third-party action is a 40-hex SHA with a version comment: `grep -nE "uses: (EmbarkStudios|google|aquasecurity)" .github/workflows/security.yml` shows `@<sha> # vX.Y.Z` on each.
- [ ] **Step 4: Add to `ci.yml`, job `test`, a step `- name: Script tests` / `run: node --test scripts/`** right after the step that runs `npm run check:versions` (or the last Node step). Run `node --test scripts/` locally: pass.
- [ ] **Step 5: Commit** `git commit -m "Security check workflow: scan job, report job, deny.toml, script tests in CI"`.

### Task 4: Report folder, SECURITY.md, README line and the website page

**Files:**
- Create: `docs/security/README.md`, `docs/security/accepted.json` (`[]`), `docs/security/journal/.gitkeep` is not used: create `docs/security/journal/2026-12.md` by a dry run? No: the first real run creates it. Generate the initial `README.md` with `node scripts/security-report.cjs --input scripts/fixtures/security --out /tmp/x --dry-run ...` is wrong too (fixture findings would be published). Write `README.md` by hand with the same header as the generator and the sentence "The first run of the workflow replaces this page."; no `state.json` (its absence means first run).
- Create: `SECURITY.md` (root): how to report a vulnerability (open a private vulnerability report on GitHub if enabled, otherwise an issue without details and a request for a private channel; the owner's GitHub handle `baptgb`), supported versions (the latest release only), a link to `docs/security/README.md` and to the website page.
- Modify: `README.md` (one line under the badges or in the "Privacy" part: "A daily security check scans the dependencies and the Docker image and publishes its report in docs/security.")
- Create: `site-src/docs/en/about/security.md`, `site-src/docs/fr/about/security.md` (`section: about`, `order: 2`, `updated: 2026-12-08`, related: `about/privacy`, `about/build-from-source`, `command-line/docker`; content per spec 6.4: what is checked and by which tool, when, what the workflow never does, where the report lives (links to `https://github.com/baptgb/mbox-viewer/blob/main/docs/security/README.md` and the journal folder), how a finding is handled; three FAQ entries: "Does the check change the app I installed?" (no, it reads; a fix ships in the next release), "Why is a finding still open?" (no fix published, or accepted with a reason in accepted.json), "Can I run the same checks?" (yes: the commands of the workflow file)). Mind the writing rules (full sentences, no fragment after a comma, no em dash, `{{version}}` only).
- Modify: `site-src/docs/en/about/privacy.md` and `fr`: one sentence at the end of the network connections part: "The project itself is checked every day for vulnerable dependencies: see the Security page." / French equivalent, with the relative link the other pages use.
- Modify: `site-src/docs/sections.json` `about` description, both languages, to mention the security check in the same sentence style.

- [ ] **Step 1: Write the files above.**
- [ ] **Step 2: Run `npm run docs:build`** (writes `site/`): no rule violation; then `npm run check:versions`: pass; `node --test scripts/`: pass.
- [ ] **Step 3: Open `site/docs/about/security.html` and `site/fr/docs/about/security.html` in a browser served locally** (`python3 -m http.server 1435` from `site/`, screenshots in `.playwright-mcp/`), check the page renders like `about/privacy` (same template, nav entry present).
- [ ] **Step 4: Commit** everything including the generated `site/` files: `git commit -m "Security check: report folder, SECURITY.md, README line, website page in English and French"`.

### Task 5 (lead, no subagent): pull request, scan on the pull request, first run after merge

- [ ] Push the branch, open the pull request (title "Daily security check", body from the spec's section 1 and 6.3 table, the usual footer).
- [ ] Watch the "Security check" workflow triggered by the pull request (the `scan` job only): download the `security-scan` artifact, read `dry-run.txt` and each `.status`; if a parser disagrees with the real output of a scanner, dispatch a fix round on Task 1 or 2 with the real file added as a fixture.
- [ ] Notify the owner with: the pull request link, what the scan found on the branch (counts by severity), the licences list of `deny.toml`, the note that the first daily commit happens after the merge (or by `gh workflow run security.yml` on main), and the optional `DEPENDABOT_ALERTS_TOKEN` secret (fine-grained token, repository `mbox-viewer`, permission "Dependabot alerts: read").
