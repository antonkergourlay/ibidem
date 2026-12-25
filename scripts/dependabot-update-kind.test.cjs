// scripts/dependabot-update-kind.test.cjs
const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { spawnSync } = require("node:child_process");
const { classify, compareKind, isDependabotCommit } = require("./dependabot-update-kind.cjs");

const SCRIPT = path.join(__dirname, "dependabot-update-kind.cjs");

const LOCK = ["src-tauri/Cargo.lock", "src-tauri/Cargo.toml"];

/** A single-dependency Dependabot commit message; `updateType` null leaves the line out. */
function single(name, from, to, updateType) {
  return [
    `Bump ${name} from ${from} to ${to} in /src-tauri`,
    "",
    `Bumps [${name}](https://github.com/example/${name}) from ${from} to ${to}.`,
    `- [Release notes](https://github.com/example/${name}/releases)`,
    `- [Commits](https://github.com/example/${name}/compare/v${from}...v${to})`,
    "",
    "---",
    "updated-dependencies:",
    `- dependency-name: ${name}`,
    `  dependency-version: ${to}`,
    "  dependency-type: direct:production",
    ...(updateType ? [`  update-type: version-update:semver-${updateType}`] : []),
    "...",
    "",
    "Signed-off-by: dependabot[bot] <support@github.com>",
  ].join("\n");
}

/** A grouped Dependabot commit message; each update is [name, from, to, updateType or null]. */
function grouped(updates) {
  const lines = [
    `Bump the rust-minor-and-patch group across 1 directory with ${updates.length} updates`,
    "",
    `Bumps the rust-minor-and-patch group with ${updates.length} updates in the /src-tauri directory: ` +
      updates.map(([n]) => `[${n}](https://github.com/example/${n})`).join(", ") + ".",
    "",
  ];
  for (const [n, from, to] of updates) {
    lines.push(`Updates \`${n}\` from ${from} to ${to}`, `- [Commits](https://github.com/example/${n}/compare/v${from}...v${to})`, "");
  }
  lines.push("---", "updated-dependencies:");
  for (const [n, , to, type] of updates) {
    lines.push(`- dependency-name: ${n}`, `  dependency-version: ${to}`, "  dependency-type: direct:production");
    if (type) lines.push(`  update-type: version-update:semver-${type}`);
    lines.push("  dependency-group: rust-minor-and-patch");
  }
  lines.push("...", "", "Signed-off-by: dependabot[bot] <support@github.com>");
  return lines.join("\n");
}

test("version update with update-type lines", () => {
  assert.equal(classify([grouped([["serde", "1.0.1", "1.0.2", "patch"], ["regex", "1.11.0", "1.11.1", "patch"]])], LOCK), "patch");
  assert.equal(
    classify([grouped([["serde", "1.0.1", "1.0.2", "patch"], ["tokio", "1.40.0", "1.41.0", "minor"], ["regex", "1.11.0", "1.11.1", "patch"]])], LOCK),
    "minor",
  );
  assert.equal(
    classify([grouped([["serde", "1.0.1", "1.0.2", "patch"], ["zip", "8.6.0", "9.0.5", "major"], ["regex", "1.11.0", "1.11.1", "patch"]])], LOCK),
    "major",
  );
});

test("the higher of the update-type line and the versions wins", () => {
  assert.equal(classify([single("tantivy", "0.27.1", "0.28.0", "minor")], LOCK), "major");
  assert.equal(classify([single("tauri", "2.1.0", "2.2.0", "patch")], LOCK), "minor");
  assert.equal(classify([single("tauri", "2.1.0", "3.0.0", "patch")], LOCK), "major");
  // Versions that are not plain MAJOR.MINOR.PATCH (a Docker tag) leave the update-type line alone.
  assert.equal(classify([single("rust", "1.85-bookworm", "1.86-bookworm", "minor")], LOCK), "minor");
});

test("the first sentence of a dependency wins, quoted release notes are ignored", () => {
  const msg = [
    "Bump zip from 8.6.0 to 9.0.5 in /src-tauri",
    "",
    "Bumps [zip](https://github.com/zip-rs/zip2) from 8.6.0 to 9.0.5.",
    "Bump zip from 9.0.4 to 9.0.5",
    "",
    "---",
    "Bump zip from 9.0.4 to 9.0.5",
    "updated-dependencies:",
    "- dependency-name: zip",
    "  dependency-version: 9.0.5",
    "...",
  ].join("\n");
  assert.equal(classify([msg], LOCK), "major");
  // Nothing after the first <details> line is read: serde does not count.
  const details = [
    "Bumps [zip](https://github.com/zip-rs/zip2) from 9.0.4 to 9.0.5.",
    "<details>",
    "Bump serde from 1.0.0 to 2.0.0",
    "</details>",
    "Updates `serde` from 1.0.0 to 2.0.0",
  ].join("\n");
  assert.equal(classify([details], LOCK), "patch");
});

test("security update without update-type lines", () => {
  assert.equal(classify([single("zip", "8.6.0", "9.0.5", null)], LOCK), "major");
  assert.equal(classify([single("serde_with", "3.17.0", "3.25.0", null)], LOCK), "minor");
  assert.equal(classify([single("serde_json", "1.0.154", "1.0.157", null)], LOCK), "patch");
});

test("pre-1.0 minor is major", () => {
  assert.equal(classify([single("tantivy", "0.38.4", "0.41.0", null)], LOCK), "major");
  assert.equal(classify([single("quick-xml", "0.2.18", "0.2.19", null)], LOCK), "patch");
});

test("grouped update", () => {
  const msg = grouped([
    ["serde", "1.0.1", "1.0.2", null],
    ["tokio", "1.40.0", "1.41.0", null],
    ["regex", "1.11.0", "1.11.1", null],
  ]);
  assert.equal(classify([msg], LOCK), "minor");
  const patches = grouped([
    ["serde", "1.0.1", "1.0.2", null],
    ["regex", "1.11.0", "1.11.1", null],
    ["log", "0.4.20", "0.4.22", null],
  ]);
  assert.equal(classify([patches], LOCK), "patch");
});

test("a dependency of the YAML block without a readable previous version is major", () => {
  const msg = [
    "Bump the npm-minor-and-patch group with 2 updates",
    "",
    "Updates `vite` from 7.0.0 to 7.0.1",
    "",
    "---",
    "updated-dependencies:",
    "- dependency-name: vite",
    "  dependency-version: 7.0.1",
    "- dependency-name: typescript",
    "  dependency-version: 5.9.0",
    "...",
  ].join("\n");
  assert.equal(classify([msg], ["package.json", "package-lock.json"]), "major");
});

test("a dependency named twice in the YAML block (two versions) is ranked by its update-type lines only", () => {
  // Two versions of one crate: the first sentence's `from` and the last item's `to` do not pair.
  assert.equal(classify([grouped([["rand", "0.8.5", "0.8.6", "patch"], ["rand", "0.9.0", "0.9.1", "patch"]])], LOCK), "patch");
  assert.equal(classify([grouped([["rand", "0.8.5", "0.8.6", "patch"], ["rand", "1.1.0", "1.2.0", "minor"]])], LOCK), "minor");
  // An item without an update-type line: nothing can be read for it, so major.
  assert.equal(classify([grouped([["rand", "0.8.5", "0.8.6", "patch"], ["rand", "0.9.0", "0.9.1", null]])], LOCK), "major");
  assert.equal(classify([grouped([["rand", "0.8.5", "0.8.6", null], ["rand", "0.9.0", "0.9.1", null]])], LOCK), "major");
});

test("workflow file", () => {
  assert.equal(classify([single("serde", "1.0.1", "1.0.2", "patch")], [".github/workflows/ci.yml"]), "workflow");
  assert.equal(classify([""], ["src-tauri/Cargo.lock", ".github/workflows/ci.yml"]), "workflow");
});

test("nothing readable is major", () => {
  assert.equal(classify([""], LOCK), "major");
  assert.equal(classify([], []), "major");
});

test("compareKind", () => {
  assert.equal(compareKind("1.2.3", "1.2.4"), "patch");
  assert.equal(compareKind("1.2.3", "1.3.0"), "minor");
  assert.equal(compareKind("1.2.3", "2.0.0"), "major");
  assert.equal(compareKind("0.9.1", "0.10.0"), "major");
  assert.equal(compareKind("1.2.3", "1.2.3-rc1"), "major");
  assert.equal(compareKind("v4", "v5"), "major");
});

test("0.0.x: any change is major", () => {
  // Cargo and npm carets treat every 0.0.x release as incompatible.
  assert.equal(compareKind("0.0.3", "0.0.4"), "major");
});

test("isDependabotCommit: author dependabot[bot] and a verified signature", () => {
  const ok = { author: { login: "dependabot[bot]" }, commit: { message: "x", verification: { verified: true } } };
  assert.equal(isDependabotCommit(ok), true);
  assert.equal(isDependabotCommit({ ...ok, author: { login: "someone" } }), false);
  assert.equal(isDependabotCommit({ ...ok, author: null }), false);
  assert.equal(isDependabotCommit({ ...ok, commit: { message: "x", verification: { verified: false } } }), false);
  assert.equal(isDependabotCommit({ ...ok, commit: { message: "x" } }), false);
});

/** Runs the command line on two temporary JSON files; `files` null leaves that file out. */
function runCli(commits, files) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "dependabot-kind-"));
  try {
    const c = path.join(dir, "commits.json");
    const f = path.join(dir, files === null ? "missing.json" : "files.json");
    fs.writeFileSync(c, JSON.stringify(commits));
    if (files !== null) fs.writeFileSync(f, JSON.stringify(files));
    return spawnSync(process.execPath, [SCRIPT, "--commits", c, "--files", f], { encoding: "utf8" });
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
}

const dependabotCommit = (message) => ({
  author: { login: "dependabot[bot]" },
  commit: { message, verification: { verified: true } },
});

test("command line prints the kind and exits 0", () => {
  const r = runCli([dependabotCommit(single("serde_with", "3.17.0", "3.25.0", null))], [{ path: "src-tauri/Cargo.lock" }]);
  assert.equal(r.status, 0);
  assert.equal(r.stdout, "minor\n");
});

test("command line: a commit not made by Dependabot gives foreign, before workflow", () => {
  const foreign = { author: { login: "someone" }, commit: { message: "Fix the build", verification: { verified: true } } };
  const r = runCli([dependabotCommit(single("serde", "1.0.1", "1.0.2", "patch")), foreign], [{ path: ".github/workflows/ci.yml" }]);
  assert.equal(r.status, 0);
  assert.equal(r.stdout, "foreign\n");
});

test("command line: a missing file exits 1 with a message", () => {
  const r = runCli([dependabotCommit("")], null);
  assert.equal(r.status, 1);
  assert.equal(r.stdout, "");
  assert.match(r.stderr, /cannot read the files file/);
});
