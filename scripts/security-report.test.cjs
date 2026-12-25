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
  assert.equal(f[0].fixedVersion, null);
  assert.deepEqual(f.map((x) => x.severity), ["medium", "medium", "low", "unknown"]);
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
const SUMMARY = JSON.stringify({ type: "summary", fields: { advisories: { errors: 0, warnings: 0 } } });
test("severityOf", () => {
  assert.equal(r.severityOf("MODERATE"), "medium"); assert.equal(r.severityOf("error"), "critical");
  assert.equal(r.severityOf(9.1), "critical"); assert.equal(r.severityOf(undefined), "unknown");
});

test("osv: id, aliases, fix, severity and url of the fixture findings", () => {
  const [rustls, vite] = r.parseOsv(fx("osv.json"));
  assert.equal(rustls.id, "GHSA-qg5g-gv98-5ffh");
  assert.deepEqual(rustls.aliases, ["RUSTSEC-2024-0399"]);
  assert.equal(rustls.package, "rustls"); assert.equal(rustls.version, "0.23.17");
  assert.equal(rustls.fixedVersion, "0.23.18"); assert.equal(rustls.severity, "high");
  assert.equal(rustls.url, "https://osv.dev/vulnerability/GHSA-qg5g-gv98-5ffh");
  assert.equal(vite.ecosystem, "npm"); assert.equal(vite.severity, "medium");
  assert.equal(vite.url, "https://osv.dev/vulnerability/GHSA-vg6x-rcgg-rjx6");
  assert.deepEqual(r.parseOsv(JSON.stringify({ results: [] })), []);
});
test("osv: the fixed version is the one that closes the interval of the installed version", () => {
  const doc = (version, affected) => JSON.stringify({ results: [{ packages: [{ package: { name: "x", version, ecosystem: "crates.io" }, vulnerabilities: [{ id: "RUSTSEC-2026-0001", affected }] }] }] });
  const range = (...events) => ({ package: { name: "x", ecosystem: "crates.io" }, ranges: [{ type: "SEMVER", events }] });
  const multi = [range({ introduced: "0.0.0-0" }, { fixed: "0.21.11" }, { introduced: "0.22.0" }, { fixed: "0.22.4" }, { introduced: "0.23.0" }, { fixed: "0.23.5" })];
  const fix = (version, affected = multi) => r.parseOsv(doc(version, affected))[0].fixedVersion;
  assert.equal(fix("0.23.4"), "0.23.5");
  assert.equal(fix("0.22.1"), "0.22.4");
  assert.equal(fix("0.21.2"), "0.21.11");
  // GitHub records split the branches into several affected entries.
  assert.equal(fix("0.23.4", [range({ introduced: "0" }, { fixed: "0.21.11" }), range({ introduced: "0.23.0" }, { fixed: "0.23.5" })]), "0.23.5");
  // Numeric comparison: 0.9.5 is below 0.10.1.
  assert.equal(fix("0.9.5", [range({ introduced: "0.9.0" }, { fixed: "0.10.1" })]), "0.10.1");
  // Outside every interval: the smallest fixed version above the installed one, else null.
  assert.equal(fix("0.22.7", [range({ introduced: "0.21.0" }, { fixed: "0.21.11" }), range({ introduced: "0.23.0" }, { fixed: "0.23.5" })]), "0.23.5");
  assert.equal(fix("1.0.0"), null);
  assert.equal(fix("0.23.4", [range({ introduced: "0.23.0" }, { last_affected: "0.23.9" })]), null);
});
test("merge: a fixed version above the installed one is preferred", () => {
  const a = { source: "osv", id: "GHSA-1", aliases: [], package: "x", ecosystem: "cargo", version: "0.23.4", fixedVersion: "0.21.11", severity: "high", title: "t", url: null };
  const b = { ...a, source: "dependabot", version: null, fixedVersion: "0.23.5" };
  assert.equal(r.mergeFindings([[a], [b]])[0].fixedVersion, "0.23.5");
  assert.equal(r.mergeFindings([[a]])[0].fixedVersion, "0.21.11");
});
test("cargo-deny: advisory id and aliases, (workspace) lint, help and note dropped", () => {
  const f = r.parseCargoDeny(fx("cargo-deny.jsonl"));
  assert.deepEqual(f.map((x) => x.id), ["RUSTSEC-2024-0399", "RUSTSEC-2024-0384", "license-not-encountered"]);
  assert.deepEqual(f[0].aliases, ["GHSA-qg5g-gv98-5ffh"]); assert.deepEqual(f[1].aliases, []);
  assert.equal(f[0].package, "rustls"); assert.equal(f[0].version, "0.23.17");
  assert.equal(f[0].ecosystem, "cargo"); assert.equal(f[0].url, "https://rustsec.org/advisories/RUSTSEC-2024-0399.html");
  assert.equal(f[2].package, "(workspace)"); assert.equal(f[2].version, null); assert.equal(f[2].url, null);
  assert.throws(() => r.parseCargoDeny(""), /cut short/);
});
test("cargo-deny: the policy level is not a severity, a numeric CVSS score is", () => {
  const f = r.parseCargoDeny(fx("cargo-deny.jsonl"));
  assert.ok(f.every((x) => x.severity === "unknown"));
  const line = (cvss) => JSON.stringify({ type: "diagnostic", fields: { severity: "error", code: "vulnerability", message: "m", graphs: [{ Krate: { name: "a", version: "1" } }], advisory: { id: "RUSTSEC-2026-0001", aliases: [], cvss } } });
  assert.equal(r.parseCargoDeny(`${line(9.8)}\n${SUMMARY}\n`)[0].severity, "critical");
  assert.equal(r.parseCargoDeny(`${line({ score: 5.3 })}\n${SUMMARY}\n`)[0].severity, "medium");
});
test("cargo-deny: a stray non-JSON line is skipped, output with no JSON record throws", () => {
  const text = "2026-12-08 WARN fetching advisory database\n" + fx("cargo-deny.jsonl");
  assert.equal(r.parseCargoDeny(text).length, 3);
  assert.throws(() => r.parseCargoDeny("error: failed to load config\n"));
  assert.throws(() => r.parseCargoDeny('{"type":"diagnostic",'));
});
test("cargo-deny: an ERROR log alone is a failed run, with diagnostics it is not fatal", () => {
  const log = JSON.stringify({ type: "log", fields: { timestamp: "2026-12-08T04:00:12Z", level: "ERROR", message: "failed to fetch advisory database" } });
  assert.throws(() => r.parseCargoDeny(log + "\n"), /failed to fetch advisory database/);
  const f = r.parseCargoDeny(log + "\n" + fx("cargo-deny.jsonl"));
  assert.equal(f.length, 3);
  const warn = JSON.stringify({ type: "log", fields: { level: "WARN", message: "advisory database is stale" } });
  assert.deepEqual(r.parseCargoDeny(`${warn}\n${SUMMARY}`), []);
});
test("cargo-deny: output without the summary record is a run cut short", () => {
  const cut = fx("cargo-deny.jsonl").trimEnd().split("\n").slice(0, -1).join("\n");
  assert.throws(() => r.parseCargoDeny(cut), /^Error: cargo-deny: output ends without the summary record: the run was cut short$/);
  const warn = JSON.stringify({ type: "log", fields: { level: "WARN", message: "advisory database is stale" } });
  assert.throws(() => r.parseCargoDeny(warn), /cut short/);
});
test("error documents throw instead of looking like a clean scan", () => {
  assert.throws(() => r.parseOsv("{}"));
  assert.throws(() => r.parseOsv(JSON.stringify({ results: {} })));
  assert.throws(() => r.parseNpmAudit(JSON.stringify({ error: { code: "ENOLOCK", summary: "This command requires an existing lockfile." } })));
  assert.throws(() => r.parseNpmAudit("{}"));
  assert.throws(() => r.parseNpmAudit(JSON.stringify({ vulnerabilities: [] })));
  assert.throws(() => r.parseTrivy(JSON.stringify({ Results: [] })));
  assert.throws(() => r.parseDependabotPrs(JSON.stringify({ message: "Not Found" })));
  assert.throws(() => r.parseDependabotAlerts(JSON.stringify({ message: "Resource not accessible by integration", status: "403" })));
});
test("npm audit: one finding per advisory, transitive names skipped", () => {
  const f = r.parseNpmAudit(fx("npm-audit.json"));
  assert.deepEqual(f.map((x) => `${x.package} ${x.id}`), ["esbuild GHSA-67mh-4wv8-2f99", "vite GHSA-vg6x-rcgg-rjx6"]);
  assert.equal(f[0].fixedVersion, null); assert.equal(f[1].fixedVersion, "6.1.0");
  assert.equal(f[1].severity, "medium"); assert.equal(f[1].ecosystem, "npm");
  assert.equal(f[1].url, "https://github.com/advisories/GHSA-vg6x-rcgg-rjx6");
});
test("trivy: fields of the fixture findings, results without vulnerabilities skipped", () => {
  const f = r.parseTrivy(fx("trivy.json"));
  assert.equal(f.length, 4);
  assert.equal(f[0].id, "CVE-2024-13176"); assert.equal(f[0].package, "libssl3");
  assert.equal(f[0].fixedVersion, null); assert.equal(f[0].severity, "medium");
  assert.equal(f[1].fixedVersion, "2.36-9+deb12u10"); assert.equal(f[1].severity, "medium");
  assert.deepEqual(r.parseTrivy(JSON.stringify({ SchemaVersion: 2 })), []);
});
test("dependabot pull requests: open and merged kept, closed dropped", () => {
  assert.deepEqual(r.parseDependabotPrs(fx("dependabot-prs.json")), [
    { number: 142, title: "Bump rustls from 0.23.17 to 0.23.18 in /src-tauri", url: "https://github.com/baptgb/mbox-viewer/pull/142", state: "open", mergedAt: null },
    { number: 139, title: "Bump vite from 6.0.7 to 6.1.0", url: "https://github.com/baptgb/mbox-viewer/pull/139", state: "merged", mergedAt: "2026-12-05T09:41:02Z" },
  ]);
  assert.deepEqual(r.parseDependabotPrs("[]"), []);
});
test("dependabot alerts: open alerts only, CVE as alias", () => {
  const f = r.parseDependabotAlerts(fx("dependabot-alerts.json"));
  assert.equal(f.length, 2);
  assert.equal(f[0].ecosystem, "cargo"); assert.deepEqual(f[0].aliases, []); assert.equal(f[0].severity, "high");
  assert.equal(f[1].id, "GHSA-vg6x-rcgg-rjx6"); assert.deepEqual(f[1].aliases, ["CVE-2025-24010"]);
  assert.equal(f[0].fixedVersion, "0.23.18");
  assert.equal(f[1].fixedVersion, "6.0.9"); assert.equal(f[1].source, "dependabot");
  assert.deepEqual(r.parseDependabotAlerts("[]"), []);
});
test("merge: the fixtures of three scanners give one rustls finding", () => {
  const m = r.mergeFindings([r.parseCargoDeny(fx("cargo-deny.jsonl")), r.parseOsv(fx("osv.json")), r.parseDependabotAlerts(fx("dependabot-alerts.json"))]);
  const rustls = m.filter((x) => x.package === "rustls");
  assert.equal(rustls.length, 1);
  assert.equal(rustls[0].key, "rustls@GHSA-qg5g-gv98-5ffh");
  assert.deepEqual(rustls[0].sources, ["cargo-deny", "osv", "dependabot"]);
  assert.equal(rustls[0].severity, "high");
  assert.ok(m.some((x) => x.key === "(workspace)@license-not-encountered"));
});
test("severityOf: other spellings and scores", () => {
  assert.equal(r.severityOf("HIGH"), "high"); assert.equal(r.severityOf("7.5"), "high");
  assert.equal(r.severityOf("warning"), "medium"); assert.equal(r.severityOf(4), "medium");
  assert.equal(r.severityOf("note"), "low"); assert.equal(r.severityOf("help"), "unknown");
  assert.equal(r.severityOf("CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:H/I:H/A:H"), "unknown");
});

const os = require("node:os");
const { spawnSync } = require("node:child_process");
const FIXTURES = path.join(__dirname, "fixtures", "security");
const tmpDirs = [];
/** A temporary directory, removed after the tests. */
function tmp(prefix) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), prefix));
  tmpDirs.push(dir);
  return dir;
}
test.after(() => { for (const dir of tmpDirs) fs.rmSync(dir, { recursive: true, force: true }); });
/** A copy of the scanner fixtures that a test may change. */
function inputCopy() {
  const inp = tmp("in-");
  for (const n of fs.readdirSync(FIXTURES)) fs.copyFileSync(path.join(FIXTURES, n), path.join(inp, n));
  return inp;
}
/** An output directory holding the accepted list and the previous state of the fixtures. */
function outWithHistory() {
  const out = tmp("sec-");
  fs.copyFileSync(path.join(FIXTURES, "accepted.json"), path.join(out, "accepted.json"));
  fs.copyFileSync(path.join(FIXTURES, "state-previous.json"), path.join(out, "state.json"));
  return out;
}

test("first run: everything new, nothing fixed, journal created", () => {
  const out = tmp("sec-");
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
  const out = tmp("sec-");
  const inp = tmp("in-");
  for (const n of fs.readdirSync(path.join(__dirname, "fixtures", "security"))) fs.copyFileSync(path.join(__dirname, "fixtures", "security", n), path.join(inp, n));
  fs.writeFileSync(path.join(inp, "trivy.json"), "garbage"); fs.writeFileSync(path.join(inp, "trivy.status"), "failed");
  const res = r.writeReport({ inputDir: inp, outDir: out, date: "2026-12-08", runUrl: "https://example/run/2", dryRun: true });
  assert.match(res.readme, /^\| Trivy \| failed, see \[run 2\]\(https:\/\/example\/run\/2\) \| not recorded \| not read \|$/m);
  assert.match(res.readme, /^\| OSV-Scanner \| ok \| not recorded \| 2 \|$/m);
});
test("retention deletes journals older than twelve months only", () => {
  const out = tmp("sec-");
  fs.mkdirSync(path.join(out, "journal"));
  for (const m of ["2025-12", "2026-01", "2026-12"]) fs.writeFileSync(path.join(out, "journal", m + ".md"), "x");
  const del = r.applyRetention(out, "2027-01-01");
  assert.deepEqual(del.map((p) => path.basename(p)), ["2025-12.md"]);
  assert.ok(fs.existsSync(path.join(out, "journal", "2026-01.md")));
});
test("generated text never holds an em dash", () => { assert.throws(() => r.assertAscii("a \u2014 b")); });

test("loadInputs: status and version files, missing and unparsable outputs", () => {
  const inp = inputCopy();
  fs.writeFileSync(path.join(inp, "osv.version"), "2.0.1\n");
  fs.writeFileSync(path.join(inp, "osv.status"), "ok\n");
  fs.writeFileSync(path.join(inp, "npm-audit.json"), "garbage"); fs.writeFileSync(path.join(inp, "npm-audit.status"), "ok");
  fs.writeFileSync(path.join(inp, "trivy.json"), "garbage");
  fs.rmSync(path.join(inp, "cargo-deny.jsonl"));
  const { findings, prs, scanners } = r.loadInputs(inp);
  const by = Object.fromEntries(scanners.map((s) => [s.name, s]));
  assert.deepEqual(scanners.map((s) => s.name), ["cargo-deny", "osv", "npm-audit", "trivy", "dependabot-prs", "dependabot-alerts"]);
  assert.deepEqual(by.osv, { name: "osv", status: "ok", count: 2, version: "2.0.1" });
  assert.deepEqual(by["npm-audit"], { name: "npm-audit", status: "unparsable", count: 0, version: null });
  assert.equal(by.trivy.status, "failed"); assert.equal(by["cargo-deny"].status, "failed");
  assert.equal(by["dependabot-alerts"].count, 2);
  assert.equal(prs.length, 2);
  assert.ok(findings.every((f) => !f.sources.includes("trivy") && !f.sources.includes("npm-audit")));
});
test("skipped Dependabot alerts: said in the report, pull requests still listed", () => {
  const inp = inputCopy();
  fs.writeFileSync(path.join(inp, "dependabot-alerts.json"), JSON.stringify({ message: "Resource not accessible by integration" }));
  fs.writeFileSync(path.join(inp, "dependabot-alerts.status"), "skipped\n");
  const res = r.writeReport({ inputDir: inp, outDir: tmp("sec-"), date: "2026-12-08", runUrl: "https://example/run/3", dryRun: true });
  assert.ok(res.readme.includes("Dependabot alerts: not read (no token); open Dependabot pull requests are listed below"));
  assert.ok(res.readme.includes("[#142 Bump rustls from 0.23.17 to 0.23.18 in /src-tauri](https://github.com/baptgb/mbox-viewer/pull/142)"));
  assert.match(res.readme, /\| Dependabot alerts \| skipped \|/);
});
test("second run: open since, accepted, expired and fixed from the previous state", () => {
  const out = outWithHistory();
  const res = r.writeReport({ inputDir: FIXTURES, outDir: out, date: "2026-12-08", runUrl: "https://github.com/o/r/actions/runs/77", dryRun: true });
  assert.deepEqual(res.counts, { open: 6, new: 5, fixed: 1 });
  const row = (key) => res.readme.split("\n").find((l) => l.startsWith("|") && l.includes(key));
  assert.match(row("[GHSA-qg5g-gv98-5ffh](https://osv.dev/vulnerability/GHSA-qg5g-gv98-5ffh)"), /\| rustls \| 0\.23\.17 \| high \| 0\.23\.18 \| 2026-11-20 \|$/);
  assert.match(row("[RUSTSEC-2024-0384](https://osv.dev/vulnerability/RUSTSEC-2024-0384)"), /\| new \|$/);
  assert.match(row("license-not-encountered"), /\| license-not-encountered \| \(workspace\) \|/);
  assert.match(row("GHSA-67mh-4wv8-2f99"), /accepted until 2026-12-01, expired/);
  assert.match(res.readme, /## Fixed since the previous report \(2026-12-07\)/);
  assert.match(res.readme, /RUSTSEC-2024-0421.*idna.*medium.*2026-11-20/);
  assert.doesNotMatch(res.readme, /#139/);
  assert.match(res.readme, /CVE-2024-13176.*libssl3.*No fixed package in the Debian base image yet \| 2027-03-01/);
  assert.match(res.readme, /\(\[run 77\]\(https:\/\/github\.com\/o\/r\/actions\/runs\/77\)\)/);
  const sections = [...res.readme.matchAll(/^## (.*)$/gm)].map((m) => m[1].replace(/ \(.*\)$/, ""));
  assert.deepEqual(sections, ["Scanners", "Open findings", "Dependabot", "Fixed since the previous report", "Accepted findings", "How to read this report"]);
  r.assertAscii(res.readme); r.assertAscii(res.journalLine);
});
test("merged pull requests: each one listed once, none on the first run", () => {
  const out = tmp("sec-");
  const prs = JSON.parse(fx("dependabot-prs.json"));
  const run = (date, n, list = prs, status = null) => runOn(out, date, (inp) => {
    fs.writeFileSync(path.join(inp, "dependabot-prs.json"), JSON.stringify(list));
    if (status) fs.writeFileSync(path.join(inp, "dependabot-prs.status"), status);
  }, n);
  const first = run("2026-12-05", 1);
  assert.ok(first.readme.includes("1 Dependabot pull request was merged before this first report."));
  assert.doesNotMatch(first.readme, /#139 Bump vite/);
  assert.deepEqual(readState(out).reportedMergedPrs, [139]);
  const merged = (number, at) => ({ number, title: `Bump p${number}`, url: `https://github.com/baptgb/mbox-viewer/pull/${number}`, state: "MERGED", mergedAt: at });
  // Merged before the run of its day: listed by that run only.
  const withNew = [merged(145, "2026-12-06T03:00:00Z"), ...prs];
  const day = run("2026-12-06", 2, withNew);
  assert.ok(day.readme.includes("[#145 Bump p145](https://github.com/baptgb/mbox-viewer/pull/145), merged on 2026-12-06"));
  assert.doesNotMatch(day.readme, /#139 Bump vite/);
  assert.match(day.journalLine, /fixed: 1 Dependabot PR merged/);
  // A second run on the same date lists it again, the next day does not.
  assert.ok(run("2026-12-06", 3, withNew).readme.includes("#145 Bump p145"));
  const next = run("2026-12-07", 4, withNew);
  assert.doesNotMatch(next.readme, /#145 Bump p145/);
  assert.doesNotMatch(next.journalLine, /Dependabot PR/);
  // The pull requests could not be read: nothing listed, nothing forgotten.
  const withLater = [merged(146, "2026-12-07T10:00:00Z"), ...withNew];
  const failed = run("2026-12-08", 5, withLater, "failed");
  assert.doesNotMatch(failed.readme, /#146/);
  assert.deepEqual(readState(out).reportedMergedPrs, [139, 145]);
  assert.ok(run("2026-12-09", 6, withLater).readme.includes("#146 Bump p146"));
  assert.deepEqual(readState(out).reportedMergedPrs, [139, 145, 146]);
  // Listed by the first run of a day, then a rerun that day cannot read them: not listed again the next day.
  const withMore = [merged(147, "2026-12-10T03:00:00Z"), ...withLater];
  assert.ok(run("2026-12-10", 7, withMore).readme.includes("#147 Bump p147"));
  run("2026-12-10", 8, withMore, "failed");
  assert.deepEqual(readState(out).reportedMergedPrs, [139, 145, 146, 147]);
  assert.doesNotMatch(run("2026-12-11", 9, withMore).readme, /#147/);
  // A previous state without the list: recorded, not listed, and this is not a first report.
  const old = r.writeReport({ inputDir: FIXTURES, outDir: outWithHistory(), date: "2026-12-08", runUrl: "u", dryRun: true }).readme;
  assert.doesNotMatch(old, /#139|before this first report|This is the first report/);
});
test("journal: header on creation, one line appended per run, state written", () => {
  const out = tmp("sec-");
  const run = (date, n) => r.writeReport({ inputDir: FIXTURES, outDir: out, date, runUrl: `https://example/run/${n}`, dryRun: false });
  const first = run("2026-12-08", 1);
  const second = run("2026-12-09", 2);
  assert.deepEqual(second.counts, { open: first.counts.open, new: 0, fixed: 0 });
  const lines = fs.readFileSync(path.join(out, "journal", "2026-12.md"), "utf8").trimEnd().split("\n");
  assert.equal(lines[0], "# Security check journal, 2026-12");
  assert.equal(lines.filter((l) => l.startsWith("| 2026-12-")).length, 2);
  assert.equal(lines[lines.length - 1], second.journalLine);
  assert.match(second.journalLine, /^\| 2026-12-09 \| \[run 2\]\(https:\/\/example\/run\/2\) \| 7 \| 0 \| 0 \| no change \|$/);
  const state = JSON.parse(fs.readFileSync(path.join(out, "state.json"), "utf8"));
  assert.equal(state.date, "2026-12-09");
  assert.deepEqual(state.findings["rustls@GHSA-qg5g-gv98-5ffh"], { firstSeen: "2026-12-08", severity: "high", sources: ["cargo-deny", "osv", "dependabot"], ids: ["GHSA-qg5g-gv98-5ffh", "RUSTSEC-2024-0399"] });
});
test("journal note: at most three ids, new before fixed", () => {
  const f = (id) => ({ key: `p@${id}`, source: "osv", sources: ["osv"], id, aliases: [], package: "p", ecosystem: "npm", version: "1", fixedVersion: null, severity: "low", title: "t", url: null });
  const prev = { date: "2026-12-07", findings: { "q@GHSA-old": { firstSeen: "2026-11-01", severity: "low" } } };
  const rep = r.diffState(prev, [f("GHSA-a"), f("GHSA-b"), f("GHSA-c")], [], "2026-12-08");
  const line = r.renderJournalLine(rep, { runUrl: "https://example/run/5", scanners: [], prs: [], previousDate: "2026-12-07" });
  assert.equal(line, "| 2026-12-08 | [run 5](https://example/run/5) | 3 | 3 | 1 | new: GHSA-a in p; new: GHSA-b in p; new: GHSA-c in p; and 1 more |");
  assert.deepEqual(r.nextState(rep).findings["p@GHSA-a"], { firstSeen: "2026-12-08", severity: "low", sources: ["osv"], ids: ["GHSA-a"] });
  const merged = [{ number: 9, title: "Bump", url: "https://example/pr/9", state: "merged", mergedAt: "2026-12-07T10:00:00Z" }, { number: 8, title: "Old", url: "https://example/pr/8", state: "merged", mergedAt: "2026-12-01T10:00:00Z" }];
  const quiet = r.diffState(prev, [], [], "2026-12-08");
  quiet.mergedPrs = r.mergedPrs({ date: "2026-12-07", reportedMergedPrs: [8] }, merged, true, "2026-12-08");
  assert.equal(r.renderJournalLine(quiet, { runUrl: "https://example/run", scanners: [], prs: merged, previousDate: "2026-12-07" }), "| 2026-12-08 | [run](https://example/run) | 0 | 0 | 1 | fixed: 1 Dependabot PR merged; fixed: GHSA-old in q |");
});
test("no open finding and dashes from the scanners kept out of the text", () => {
  const rep = r.diffState(null, [], [], "2026-12-08");
  const prs = [{ number: 1, title: "Bump a \u2014 b", url: "https://example/pr/1", state: "open", mergedAt: null }];
  const readme = r.renderReadme(rep, { runUrl: "https://example/run/1", scanners: [], prs, previousDate: null });
  assert.ok(readme.includes("No open finding."));
  assert.ok(readme.includes("[#1 Bump a - b](https://example/pr/1)"));
  r.assertAscii(readme);
  assert.throws(() => r.assertAscii("x \u2014 y"), /em dash/);
});
test("command line: prints the counts, dry run writes nothing, usage error exits 1", () => {
  const script = path.join(__dirname, "security-report.cjs");
  const out = path.join(tmp("sec-"), "security");
  const dry = spawnSync(process.execPath, [script, "--input", FIXTURES, "--out", out, "--date", "2026-12-08", "--run-url", "https://example/run/1", "--dry-run"], { encoding: "utf8" });
  assert.equal(dry.status, 0, dry.stderr);
  assert.equal(dry.stdout.trimEnd().split("\n").pop(), "open=7 new=7 fixed=0");
  assert.ok(!fs.existsSync(out));
  const real = spawnSync(process.execPath, [script, "--input", FIXTURES, "--out", out, "--date", "2026-12-08", "--run-url", "https://example/run/1"], { encoding: "utf8" });
  assert.equal(real.status, 0, real.stderr);
  assert.equal(real.stdout, "open=7 new=7 fixed=0\n");
  assert.ok(fs.existsSync(path.join(out, "README.md")) && fs.existsSync(path.join(out, "state.json")));
  for (const args of [[], ["--input", FIXTURES, "--out", out, "--date", "8 Dec", "--run-url", "u"], ["--bogus"], ["--out", out, "--date", "2026-12-08", "--run-url", "u", "--input", "--dry-run"]]) {
    const bad = spawnSync(process.execPath, [script, ...args], { encoding: "utf8" });
    assert.equal(bad.status, 1); assert.match(bad.stderr, /usage/i);
  }
});

/** Runs the report on a copy of the fixtures changed by `change(inputDir)`. */
function runOn(out, date, change = () => {}, n = 1) {
  const inp = inputCopy();
  change(inp);
  return r.writeReport({ inputDir: inp, outDir: out, date, runUrl: `https://example/run/${n}`, dryRun: false });
}
const trivyFailed = (inp) => fs.writeFileSync(path.join(inp, "trivy.status"), "failed");
const trivyEmpty = (inp) => fs.writeFileSync(path.join(inp, "trivy.json"), JSON.stringify({ SchemaVersion: 2 }));
const readState = (out) => JSON.parse(fs.readFileSync(path.join(out, "state.json"), "utf8"));

test("a failed scanner's findings are carried over, not fixed, and not new when it comes back", () => {
  const out = tmp("sec-");
  runOn(out, "2026-12-06");
  const failed = runOn(out, "2026-12-07", trivyFailed, 2);
  assert.deepEqual(failed.counts, { open: 7, new: 0, fixed: 0 });
  assert.match(failed.readme, /\| libssl3 \| unknown \(carried over\) \| medium \| none known \(carried over\) \| 2026-12-06, carried over: Trivy failed this run \|$/m);
  assert.deepEqual(readState(out).findings["libssl3@CVE-2024-13176"], { firstSeen: "2026-12-06", severity: "medium", sources: ["trivy"], ids: ["CVE-2024-13176"] });
  const back = runOn(out, "2026-12-08", () => {}, 3);
  assert.deepEqual(back.counts, { open: 7, new: 0, fixed: 0 });
  assert.equal(readState(out).findings["libssl3@CVE-2024-13176"].firstSeen, "2026-12-06");
  const history = JSON.parse(fx("state-previous.json"));
  const rep = r.diffState(history, [], [{ key: "libssl3@CVE-2024-13176", reason: "r", until: "2027-03-01" }], "2026-12-08", ["trivy", "cargo-deny"]);
  assert.deepEqual(rep.fixed.map((f) => f.key), ["rustls@GHSA-qg5g-gv98-5ffh", "idna@RUSTSEC-2024-0421"]);
  assert.equal(rep.accepted[0].firstSeen, "2026-12-01");
  assert.ok(r.renderReadme(rep, { runUrl: "u", scanners: [], prs: [], previousDate: "2026-12-07" }).includes("| r (carried over: Trivy failed this run) | 2027-03-01 |"));
});
test("a second run on the same date replaces the journal line and keeps the previous report as base", () => {
  const out = tmp("sec-");
  runOn(out, "2026-12-07", trivyEmpty);
  const first = runOn(out, "2026-12-08", () => {}, 2);
  const again = runOn(out, "2026-12-08", () => {}, 3);
  assert.deepEqual(first.counts, { open: 7, new: 2, fixed: 0 });
  assert.deepEqual(again.counts, first.counts);
  assert.match(again.readme, /## Fixed since the previous report \(2026-12-07\)/);
  const gone = runOn(out, "2026-12-09", trivyEmpty, 4);
  const goneAgain = runOn(out, "2026-12-09", trivyEmpty, 5);
  assert.deepEqual(gone.counts, { open: 5, new: 0, fixed: 2 });
  assert.deepEqual(goneAgain.counts, gone.counts);
  assert.match(goneAgain.readme, /## Fixed since the previous report \(2026-12-08\)/);
  const lines = fs.readFileSync(path.join(out, "journal", "2026-12.md"), "utf8").trimEnd().split("\n").filter((l) => /^\| 2026-12-\d\d \|/.test(l));
  assert.deepEqual(lines.map((l) => l.slice(2, 12)), ["2026-12-07", "2026-12-08", "2026-12-09"]);
  assert.match(lines[1], /\[run 3\]/); assert.match(lines[2], /\[run 5\]/);
});
test("accepted entries matching no finding are listed, accepted alerts are not counted as open", () => {
  const out = outWithHistory();
  const accepted = JSON.parse(fx("accepted.json"));
  accepted.push({ key: "gone@GHSA-xxxx-yyyy-zzzz", reason: "old", until: "2027-01-01" }, { key: "vite@GHSA-vg6x-rcgg-rjx6", reason: "dev", until: "2027-01-01" });
  fs.writeFileSync(path.join(out, "accepted.json"), JSON.stringify(accepted));
  const res = r.writeReport({ inputDir: FIXTURES, outDir: out, date: "2026-12-08", runUrl: "u", dryRun: true });
  assert.ok(res.readme.includes("Accepted entries matching no finding: gone@GHSA-xxxx-yyyy-zzzz."));
  assert.ok(res.readme.includes('Dependabot alerts: 1 open, listed under "Open findings"'));
});
test("values from outside are cell-safe and unsafe link targets are dropped", () => {
  const f = { key: "p@weird-1", source: "trivy", sources: ["trivy"], id: "weird-1", aliases: [], package: "p", ecosystem: "debian", version: "1|2", fixedVersion: null, severity: "low", title: "t", url: "https://example/a b)" };
  const prev = { date: "2026-12-07", findings: { "p@weird-1": { firstSeen: "2026|12", severity: "low", sources: ["trivy"] } } };
  const rep = r.diffState(prev, [f], [], "2026-12-08");
  const prs = [{ number: 2, title: "t", url: "javascript:alert(1)", state: "open", mergedAt: null }];
  const readme = r.renderReadme(rep, { runUrl: "https://example/run/1", scanners: [], prs, previousDate: "2026-12-07" });
  assert.ok(readme.includes("| Trivy | weird-1 | p | 1\\|2 | low | none known | 2026\\|12 |"));
  assert.ok(readme.includes("- #2 t\n") && !readme.includes("javascript:"));
});

test("a finding whose advisory gets a new identifier keeps its date and its acceptance", () => {
  const deny = (aliases = []) => ({ source: "cargo-deny", id: "RUSTSEC-2026-0012", aliases, package: "x", ecosystem: "cargo", version: "1.0.0", fixedVersion: null, severity: "unknown", title: "t", url: null });
  const osv = (id, aliases) => ({ source: "osv", id, aliases, package: "x", ecosystem: "cargo", version: "1.0.0", fixedVersion: "1.0.1", severity: "high", title: "t", url: null });
  const day1 = r.mergeFindings([[deny()], [osv("RUSTSEC-2026-0012", [])]]);
  const day2 = r.mergeFindings([[deny()], [osv("GHSA-abcd-efgh-ijkl", ["RUSTSEC-2026-0012"])]]);
  assert.equal(day2[0].key, "x@GHSA-abcd-efgh-ijkl");
  const s1 = r.nextState(r.diffState(null, day1, [], "2026-12-07"));
  assert.deepEqual(s1.findings["x@RUSTSEC-2026-0012"].ids, ["RUSTSEC-2026-0012"]);
  const rep = r.diffState(s1, day2, [], "2026-12-08");
  assert.equal(rep.fixed.length, 0); assert.equal(rep.open.length, 1);
  assert.equal(rep.open[0].isNew, false); assert.equal(rep.open[0].firstSeen, "2026-12-07");
  assert.equal(rep.open[0].key, "x@GHSA-abcd-efgh-ijkl"); assert.equal(rep.open[0].renamedFrom, "RUSTSEC-2026-0012");
  assert.match(r.renderReadme(rep, { runUrl: "u", scanners: [], prs: [], previousDate: "2026-12-07" }), /\| 2026-12-07, was RUSTSEC-2026-0012 \|$/m);
  assert.match(r.renderJournalLine(rep, { runUrl: "u", scanners: [], prs: [], previousDate: "2026-12-07" }), /\| 1 \| 0 \| 0 \| no change \|$/);
  // The acceptance written for the old identifier still applies.
  const accepted = [{ key: "x@RUSTSEC-2026-0012", reason: "r", until: "2027-01-01" }];
  const acc = r.diffState(s1, day2, accepted, "2026-12-08");
  assert.equal(acc.open.length, 0); assert.equal(acc.accepted.length, 1); assert.equal(acc.fixed.length, 0);
  assert.equal(acc.accepted[0].firstSeen, "2026-12-07"); assert.deepEqual(acc.unmatchedAccepted, []);
  // A state written before the identifiers were stored falls back to the id of the key.
  const legacy = { date: "2026-12-07", findings: { "x@RUSTSEC-2026-0012": { firstSeen: "2026-12-01", severity: "high", sources: ["cargo-deny", "osv"] } } };
  const fromLegacy = r.diffState(legacy, day2, [], "2026-12-08");
  assert.equal(fromLegacy.fixed.length, 0); assert.equal(fromLegacy.open[0].firstSeen, "2026-12-01");
  // OSV-Scanner fails the next day: cargo-deny alone gives the RUSTSEC id, the key does not flip back.
  const s2 = r.nextState(rep);
  assert.deepEqual(s2.findings["x@GHSA-abcd-efgh-ijkl"].ids, ["GHSA-abcd-efgh-ijkl", "RUSTSEC-2026-0012"]);
  const day3 = r.diffState(s2, r.mergeFindings([[deny()]]), accepted, "2026-12-09", ["osv"]);
  assert.equal(day3.fixed.length, 0); assert.equal(day3.accepted.length, 1);
  assert.equal(day3.accepted[0].key, "x@GHSA-abcd-efgh-ijkl"); assert.equal(day3.accepted[0].renamedFrom, undefined);
  // A second run on the date of the rename shows it again.
  const again = r.diffState({ ...s2, previousDate: "2026-12-07" }, day2, [], "2026-12-08");
  assert.equal(again.open[0].renamedFrom, "RUSTSEC-2026-0012"); assert.equal(again.open[0].isNew, false);
});
test("trivy findings below medium are counted, not listed, and never open or fixed", () => {
  const res = r.writeReport({ inputDir: FIXTURES, outDir: tmp("sec-"), date: "2026-12-08", runUrl: "https://example/run/1", dryRun: true });
  assert.match(res.readme, /^\| Trivy \| ok \| not recorded \| 2, plus 2 low or unknown not listed \|$/m);
  assert.ok(res.readme.includes("Trivy: 2 low or unknown findings not listed (operating-system packages, mostly without a fix)."));
  assert.doesNotMatch(res.readme, /CVE-2011-3374|TEMP-0841856/);
  assert.deepEqual(res.counts, { open: 7, new: 7, fixed: 0 });
  // A listed finding that a new rating puts below medium leaves the table without being fixed.
  const out = tmp("sec-");
  fs.writeFileSync(path.join(out, "state.json"), JSON.stringify({ date: "2026-12-07", findings: { "apt@CVE-2011-3374": { firstSeen: "2026-12-01", severity: "medium", sources: ["trivy"] } } }));
  const quiet = r.writeReport({ inputDir: FIXTURES, outDir: out, date: "2026-12-08", runUrl: "u", dryRun: false });
  assert.equal(quiet.counts.fixed, 0);
  assert.equal(readState(out).findings["apt@CVE-2011-3374"], undefined);
  const one = r.writeReport({ inputDir: inputCopy(), outDir: tmp("sec-"), date: "2026-12-08", runUrl: "u", dryRun: true });
  assert.ok(one.readme.includes("Trivy: 2 low or unknown findings"));
});
test("carried-over rows say why their version is unknown, and a skipped scanner is not a failed one", () => {
  const prev = { date: "2026-12-07", findings: { "x@GHSA-only-dependabot": { firstSeen: "2026-12-01", severity: "high", sources: ["dependabot"] } } };
  const rep = r.diffState(prev, [], [], "2026-12-08", ["dependabot-alerts"]);
  const readme = r.renderReadme(rep, { runUrl: "u", scanners: [{ name: "dependabot-alerts", status: "skipped", count: 0, version: null }], prs: [], previousDate: "2026-12-07" });
  assert.match(readme, /\| x \| unknown \(carried over\) \| high \| none known \(carried over\) \| 2026-12-01, carried over: Dependabot not read this run \|$/m);
  const failed = r.renderReadme(rep, { runUrl: "u", scanners: [{ name: "dependabot-alerts", status: "unparsable", count: 0, version: null }], prs: [], previousDate: "2026-12-07" });
  assert.match(failed, /carried over: Dependabot failed this run \|$/m);
});
test("the report header links the website page, how to read says when the journal changes", () => {
  const readme = r.renderReadme(r.diffState(null, [], [], "2026-12-08"), { runUrl: "u", scanners: [], prs: [], previousDate: null });
  assert.ok(readme.includes("How the check works: https://baptgb.github.io/mbox-viewer/docs/about/security.html"));
  assert.ok(readme.includes("Every run on main rewrites this file and adds one line per day to the month's file in `journal/` (a second run on the same day replaces that day's line)."));
  assert.ok(readme.includes("low or unknown"));
});

/** A merged finding of `sources` for the alert tests. */
function alertFinding(pkg, id, severity, sources, extra = {}) {
  return { key: `${pkg}@${id}`, source: sources[0], sources, id, aliases: [], package: pkg, ecosystem: "cargo", version: "1.0.0", fixedVersion: null, severity, title: "t", url: null, ...extra };
}
const denyLine = (code, name, version, advisory = null) => JSON.stringify({ type: "diagnostic", fields: { severity: "warning", code, message: "m", graphs: [{ Krate: { name, version } }], ...(advisory ? { advisory: { id: advisory, aliases: [] } } : {}) } });
const scannersOk = (failed = []) => ["cargo-deny", "osv", "npm-audit", "trivy", "dependabot-prs", "dependabot-alerts"].map((name) => ({ name, status: failed.includes(name) ? "failed" : "ok", count: 0, version: null }));
const PREVIOUS = { date: "2026-12-07", findings: {}, fixed: [] };

test("a new high finding of a Rust scanner alerts, a new medium one does not, a new Trivy critical does not", () => {
  const findings = [
    alertFinding("quick-xml", "RUSTSEC-2026-0194", "high", ["cargo-deny", "osv"], { version: "0.38.4", fixedVersion: "0.41.0" }),
    alertFinding("vite", "GHSA-vg6x-rcgg-rjx6", "medium", ["osv", "npm-audit"]),
    alertFinding("zlib1g", "CVE-2023-45853", "critical", ["trivy"]),
    alertFinding("esbuild", "GHSA-crit-crit-crit", "critical", ["npm-audit"], { version: null }),
    alertFinding("rustls", "GHSA-qg5g-gv98-5ffh", "high", ["cargo-deny"]),
  ];
  const prev = { ...PREVIOUS, findings: { "rustls@GHSA-qg5g-gv98-5ffh": { firstSeen: "2026-11-20", severity: "high", sources: ["cargo-deny"] } } };
  const rep = r.diffState(prev, findings, [], "2026-12-08");
  rep.openPrs = [
    { number: 150, title: "Bump quick-xml from 0.38.4 to 0.41.0 in /src-tauri", url: "https://github.com/baptgb/mbox-viewer/pull/150", state: "open" },
    { number: 151, title: "Bump esbuild-wasm from 0.24.0 to 0.25.0", url: "https://github.com/baptgb/mbox-viewer/pull/151", state: "open" },
  ];
  const { items, alerted } = r.alertItems(prev, rep, scannersOk(), "2026-12-08");
  assert.deepEqual(items, [
    { kind: "new-finding", key: "esbuild@GHSA-crit-crit-crit", severity: "critical", package: "esbuild", id: "GHSA-crit-crit-crit", url: "https://osv.dev/vulnerability/GHSA-crit-crit-crit", text: "critical GHSA-crit-crit-crit in `esbuild`, no fix known" },
    { kind: "new-finding", key: "quick-xml@RUSTSEC-2026-0194", severity: "high", package: "quick-xml", id: "RUSTSEC-2026-0194", url: "https://osv.dev/vulnerability/RUSTSEC-2026-0194", text: "high RUSTSEC-2026-0194 in `quick-xml` 0.38.4, fixed in 0.41.0; a Dependabot pull request is open: https://github.com/baptgb/mbox-viewer/pull/150" },
  ]);
  assert.deepEqual(alerted, {});
});
test("a new finding of unknown severity from cargo-deny alerts", () => {
  const f = alertFinding("serde_json", "RUSTSEC-2026-0649", "unknown", ["cargo-deny", "osv"], { version: "1.0.154", fixedVersion: "1.0.157" });
  const rep = r.diffState(PREVIOUS, [f], [], "2026-12-08");
  const { items } = r.alertItems(PREVIOUS, rep, scannersOk(), "2026-12-08");
  assert.equal(items.length, 1);
  assert.equal(items[0].kind, "new-finding"); assert.equal(items[0].severity, "unknown");
  assert.equal(items[0].text, "unknown RUSTSEC-2026-0649 in `serde_json` 1.0.154, fixed in 1.0.157");
  // Low findings never alert, whatever the scanner.
  const low = r.diffState(PREVIOUS, [alertFinding("p", "GHSA-low", "low", ["cargo-deny"])], [], "2026-12-08");
  assert.deepEqual(r.alertItems(PREVIOUS, low, scannersOk(), "2026-12-08").items, []);
});
test("an unmaintained crate alerts as policy", () => {
  const fixture = r.parseCargoDeny(fx("cargo-deny.jsonl"));
  assert.equal(fixture[0].kind, undefined); assert.equal(fixture[1].kind, "unmaintained");
  const deny = r.parseCargoDeny([denyLine("unmaintained", "chrono", "0.4.45", "RUSTSEC-2026-0543"), denyLine("yanked", "pin-project-lite", "0.2.18"), SUMMARY].join("\n"));
  assert.deepEqual(deny.map((f) => f.kind), ["unmaintained", "yanked"]);
  const osv = { source: "osv", id: "RUSTSEC-2026-0543", aliases: [], package: "chrono", ecosystem: "cargo", version: "0.4.45", fixedVersion: null, severity: "low", title: "t", url: null };
  const merged = r.mergeFindings([[osv], deny]);
  assert.equal(merged[0].kind, "unmaintained");
  const rep = r.diffState(PREVIOUS, merged, [], "2026-12-08");
  const { items } = r.alertItems(PREVIOUS, rep, scannersOk(), "2026-12-08");
  assert.deepEqual(items.map((i) => [i.kind, i.key, i.text]), [
    ["policy", "chrono@RUSTSEC-2026-0543", "unmaintained `chrono` 0.4.45 (RUSTSEC-2026-0543)"],
    ["policy", "pin-project-lite@yanked", "yanked `pin-project-lite` 0.2.18"],
  ]);
  assert.equal(items[0].severity, "low"); assert.equal(items[0].url, "https://osv.dev/vulnerability/RUSTSEC-2026-0543");
  // Not new: no alert.
  const next = r.nextState(rep);
  assert.deepEqual(r.alertItems(next, r.diffState(next, merged, [], "2026-12-09"), scannersOk(), "2026-12-09").items, []);
});
test("an expired acceptance alerts once", () => {
  const f = alertFinding("esbuild", "GHSA-67mh-4wv8-2f99", "medium", ["npm-audit"]);
  const accepted = [{ key: "esbuild@GHSA-67mh-4wv8-2f99", reason: "dev only", until: "2026-12-07" }];
  const prev = { ...PREVIOUS, findings: { "esbuild@GHSA-67mh-4wv8-2f99": { firstSeen: "2026-11-01", severity: "medium", sources: ["npm-audit"] } }, alerted: {} };
  const rep = r.diffState(prev, [f], accepted, "2026-12-08");
  const first = r.alertItems(prev, rep, scannersOk(), "2026-12-08");
  assert.deepEqual(first.items, [
    { kind: "expired", key: "expired:esbuild@GHSA-67mh-4wv8-2f99", severity: "medium", package: "esbuild", id: "GHSA-67mh-4wv8-2f99", url: "https://osv.dev/vulnerability/GHSA-67mh-4wv8-2f99", text: "accepted entry `esbuild@GHSA-67mh-4wv8-2f99` expired after 2026-12-07" },
  ]);
  assert.deepEqual(first.alerted, { "expired:esbuild@GHSA-67mh-4wv8-2f99": "2026-12-08" });
  rep.alerted = first.alerted;
  const s1 = r.nextState(rep);
  assert.deepEqual(s1.alerted, first.alerted);
  const second = r.alertItems(s1, r.diffState(s1, [f], accepted, "2026-12-09"), scannersOk(), "2026-12-09");
  assert.deepEqual(second.items, []);
  assert.deepEqual(second.alerted, { "expired:esbuild@GHSA-67mh-4wv8-2f99": "2026-12-08" });
  // The entry removed (or the finding re-accepted): the key is dropped.
  const s2 = { ...s1, date: "2026-12-09", alerted: second.alerted };
  assert.deepEqual(r.alertItems(s2, r.diffState(s2, [f], [], "2026-12-10"), scannersOk(), "2026-12-10").alerted, {});
  const renewed = [{ ...accepted[0], until: "2027-06-01" }];
  assert.deepEqual(r.alertItems(s2, r.diffState(s2, [f], renewed, "2026-12-10"), scannersOk(), "2026-12-10"), { items: [], alerted: {} });
  // A state written before the alerts behaves as empty.
  const legacy = { date: "2026-12-07", findings: prev.findings, fixed: [] };
  assert.equal(r.alertItems(legacy, r.diffState(legacy, [f], accepted, "2026-12-08"), scannersOk(), "2026-12-08").items.length, 1);
});
test("a scanner failing two runs in a row alerts once", () => {
  const rep = (prev, date) => r.diffState(prev, [], [], date, ["osv"]);
  const day1 = { ...PREVIOUS, failedScanners: ["osv"], alerted: {} };
  const first = r.alertItems(day1, rep(day1, "2026-12-08"), scannersOk(["osv"]), "2026-12-08");
  assert.deepEqual(first.items, [
    { kind: "scanner-failed", key: "scanner:osv", severity: null, package: null, id: "osv", url: null, text: "OSV-Scanner failed or was unreadable two runs in a row" },
  ]);
  assert.deepEqual(first.alerted, { "scanner:osv": "2026-12-08" });
  const day2 = { ...PREVIOUS, date: "2026-12-08", failedScanners: ["osv"], alerted: first.alerted };
  const second = r.alertItems(day2, rep(day2, "2026-12-09"), scannersOk(["osv"]), "2026-12-09");
  assert.deepEqual(second, { items: [], alerted: { "scanner:osv": "2026-12-08" } });
  const day3 = { ...day2, date: "2026-12-09" };
  assert.deepEqual(r.alertItems(day3, r.diffState(day3, [], [], "2026-12-10"), scannersOk(), "2026-12-10"), { items: [], alerted: {} });
  // Failed once, or skipped and unparsable: no alert.
  const once = { ...PREVIOUS, failedScanners: [] };
  assert.deepEqual(r.alertItems(once, rep(once, "2026-12-08"), scannersOk(["osv"]), "2026-12-08").items, []);
  const skipped = scannersOk().map((s) => (s.name === "dependabot-alerts" ? { ...s, status: "skipped" } : s));
  assert.deepEqual(r.alertItems({ ...PREVIOUS, failedScanners: ["dependabot-alerts"] }, rep(PREVIOUS, "2026-12-08"), skipped, "2026-12-08").items, []);
});
test("the first run alerts nothing", () => {
  const findings = [alertFinding("quick-xml", "RUSTSEC-2026-0194", "high", ["cargo-deny"]), alertFinding("chrono", "RUSTSEC-2026-0543", "unknown", ["cargo-deny"], { kind: "unmaintained" })];
  const accepted = [{ key: "quick-xml@RUSTSEC-2026-0194", reason: "r", until: "2026-12-01" }];
  const rep = r.diffState(null, findings, accepted, "2026-12-08", ["osv"]);
  assert.equal(rep.expired.length, 1);
  assert.deepEqual(r.alertItems(null, rep, scannersOk(["osv"]), "2026-12-08"), { items: [], alerted: {} });
  // The state still records the failed scanners and an empty alerted.
  const out = tmp("sec-");
  runOn(out, "2026-12-08", (inp) => fs.writeFileSync(path.join(inp, "osv.status"), "failed"));
  const state = readState(out);
  assert.deepEqual(state.failedScanners, ["osv"]); assert.deepEqual(state.alerted, {});
});
test("--alerts writes the items file", () => {
  const out = outWithHistory();
  const file = path.join(tmp("alerts-"), "alerts.json");
  const res = r.writeReport({ inputDir: FIXTURES, outDir: out, date: "2026-12-08", runUrl: "u", dryRun: false, alertsFile: file });
  const items = JSON.parse(fs.readFileSync(file, "utf8"));
  assert.deepEqual(items, res.alerts);
  assert.deepEqual(items.map((i) => [i.kind, i.key]), [
    ["policy", "(workspace)@license-not-encountered"],
    ["policy", "instant@RUSTSEC-2024-0384"],
    ["expired", "expired:esbuild@GHSA-67mh-4wv8-2f99"],
  ]);
  assert.deepEqual(readState(out).alerted, { "expired:esbuild@GHSA-67mh-4wv8-2f99": "2026-12-08" });
  assert.deepEqual(readState(out).failedScanners, []);
  // Nothing to say: an empty array.
  const quiet = path.join(tmp("alerts-"), "alerts.json");
  r.writeReport({ inputDir: FIXTURES, outDir: out, date: "2026-12-09", runUrl: "u", dryRun: false, alertsFile: quiet });
  assert.equal(fs.readFileSync(quiet, "utf8"), "[]\n");
  // The command line: same last line, and a dry run writes no alerts file.
  const script = path.join(__dirname, "security-report.cjs");
  const cli = path.join(tmp("alerts-"), "cli.json");
  const run = (extra) => spawnSync(process.execPath, [script, "--input", FIXTURES, "--out", outWithHistory(), "--date", "2026-12-08", "--run-url", "u", "--alerts", cli, ...extra], { encoding: "utf8" });
  const dry = run(["--dry-run"]);
  assert.equal(dry.status, 0, dry.stderr);
  assert.equal(dry.stdout.trimEnd().split("\n").pop(), "open=6 new=5 fixed=1");
  assert.ok(!fs.existsSync(cli));
  const real = run([]);
  assert.equal(real.stdout, "open=6 new=5 fixed=1\n");
  assert.equal(JSON.parse(fs.readFileSync(cli, "utf8")).length, 3);
});
test("a same-day rerun of the first run alerts nothing", () => {
  const f = alertFinding("quick-xml", "RUSTSEC-2026-0194", "high", ["cargo-deny"]);
  const state = r.nextState(r.diffState(null, [f], [], "2026-12-08"));
  const again = r.diffState(state, [f], [], "2026-12-08");
  assert.equal(again.previousDate, null); assert.equal(again.open[0].isNew, true);
  assert.deepEqual(r.alertItems(state, again, scannersOk(), "2026-12-08"), { items: [], alerted: {} });
  // Through the files: the second run of the first day writes an empty list too.
  const out = tmp("sec-");
  runOn(out, "2026-12-08");
  assert.deepEqual(runOn(out, "2026-12-08", () => {}, 2).alerts, []);
  // The next day compares with a real previous report again.
  const next = runOn(out, "2026-12-09", (inp) => fs.writeFileSync(path.join(inp, "cargo-deny.jsonl"), [denyLine("yanked", "pin-project-lite", "0.2.18"), SUMMARY].join("\n")), 3);
  assert.deepEqual(next.alerts.map((i) => i.key), ["pin-project-lite@yanked"]);
});
test("a condition alerts again after clearing and coming back", () => {
  const out = tmp("sec-");
  const osvFailed = (inp) => fs.writeFileSync(path.join(inp, "osv.status"), "failed");
  const scannerKeys = (res) => res.alerts.filter((i) => i.kind === "scanner-failed").map((i) => i.key);
  assert.deepEqual(scannerKeys(runOn(out, "2026-12-06", osvFailed)), []);
  assert.deepEqual(scannerKeys(runOn(out, "2026-12-07", osvFailed, 2)), ["scanner:osv"]);
  assert.deepEqual(scannerKeys(runOn(out, "2026-12-08", osvFailed, 3)), []);
  assert.deepEqual(readState(out).alerted, { "scanner:osv": "2026-12-07" });
  runOn(out, "2026-12-09", () => {}, 4);
  assert.deepEqual(readState(out).alerted, {});
  assert.deepEqual(scannerKeys(runOn(out, "2026-12-10", osvFailed, 5)), []);
  assert.deepEqual(scannerKeys(runOn(out, "2026-12-11", osvFailed, 6)), ["scanner:osv"]);
  // An expired acceptance renewed, then expired again.
  const f = alertFinding("esbuild", "GHSA-67mh-4wv8-2f99", "medium", ["npm-audit"]);
  const entry = (until) => [{ key: f.key, reason: "dev only", until }];
  let state = { date: "2026-12-07", findings: { [f.key]: { firstSeen: "2026-11-01", severity: "medium", sources: ["npm-audit"] } }, fixed: [] };
  const day = (date, until) => {
    const rep = r.diffState(state, [f], entry(until), date);
    const res = r.alertItems(state, rep, scannersOk(), date);
    rep.alerted = res.alerted;
    state = r.nextState(rep);
    return res.items.map((i) => i.key);
  };
  assert.deepEqual(day("2026-12-08", "2026-12-07"), ["expired:esbuild@GHSA-67mh-4wv8-2f99"]);
  assert.deepEqual(day("2026-12-09", "2026-12-07"), []);
  assert.deepEqual(day("2026-12-10", "2026-12-20"), []);
  assert.deepEqual(state.alerted, {});
  assert.deepEqual(day("2026-12-21", "2026-12-20"), ["expired:esbuild@GHSA-67mh-4wv8-2f99"]);
});
test("an unreadable scanner counts as failed for the two-runs rule", () => {
  const out = tmp("sec-");
  const osvUnreadable = (inp) => { fs.writeFileSync(path.join(inp, "osv.json"), "garbage"); fs.writeFileSync(path.join(inp, "osv.status"), "ok"); };
  runOn(out, "2026-12-07", osvUnreadable);
  assert.deepEqual(readState(out).failedScanners, ["osv"]);
  const res = runOn(out, "2026-12-08", (inp) => fs.writeFileSync(path.join(inp, "osv.status"), "failed"), 2);
  assert.deepEqual(res.alerts.filter((i) => i.kind === "scanner-failed").map((i) => i.text), ["OSV-Scanner failed or was unreadable two runs in a row"]);
});
test("a same-day rerun compares the failed scanners with the previous day, not with the first run", () => {
  const out = tmp("sec-");
  const osvFailed = (inp) => fs.writeFileSync(path.join(inp, "osv.status"), "failed");
  const scannerKeys = (res) => res.alerts.filter((i) => i.kind === "scanner-failed").map((i) => i.key);
  assert.deepEqual(scannerKeys(runOn(out, "2026-12-06")), []);
  assert.deepEqual(scannerKeys(runOn(out, "2026-12-07", osvFailed, 2)), []);
  assert.deepEqual(scannerKeys(runOn(out, "2026-12-07", osvFailed, 3)), []);
  assert.deepEqual(readState(out).failedScannersBase, []);
  assert.deepEqual(scannerKeys(runOn(out, "2026-12-08", osvFailed, 4)), ["scanner:osv"]);
  assert.deepEqual(readState(out).failedScannersBase, ["osv"]);
  // A rerun of that day keeps the base of the previous day and does not alert twice.
  assert.deepEqual(scannerKeys(runOn(out, "2026-12-08", osvFailed, 5)), []);
  assert.deepEqual(readState(out).alerted, { "scanner:osv": "2026-12-08" });
});
test("a finding of Trivy and OSV together alerts", () => {
  const f = alertFinding("zlib", "CVE-2026-0001", "high", ["trivy", "osv"]);
  const rep = r.diffState(PREVIOUS, [f], [], "2026-12-08");
  assert.deepEqual(r.alertItems(PREVIOUS, rep, scannersOk(), "2026-12-08").items.map((i) => i.key), ["zlib@CVE-2026-0001"]);
});
