#!/usr/bin/env node
/*
 * Version coherence check, run by the CI on every push and by the release workflow on every tag.
 *
 * The version of package.json is the source of truth. The script checks that:
 *   - package-lock.json, src-tauri/Cargo.toml, src-tauri/Cargo.lock and src-tauri/tauri.conf.json
 *     carry the same version;
 *   - CHANGELOG.md has a section for it ("## X.Y.Z (date)");
 *   - the README, the home pages, the documentation sources and the generated site never name
 *     another version as the current one: "Mbox Viewer X.Y.Z", an asset name "Mbox Viewer_X.Y.Z_",
 *     a download link "releases/download/vX.Y.Z/", a Docker image tag
 *     "ghcr.io/baptgb/mbox-viewer:X.Y.Z", the home page spots (data-version spans and the JSON-LD
 *     softwareVersion). A minimum version ("Mbox Viewer 0.4.0 or later") and the changelog
 *     pages are allowed. Documentation sources write {{version}}, which scripts/build-docs.cjs
 *     replaces, so that a release never leaves a stale number behind.
 *
 * Usage, from the repository root:
 *   npm run check:versions                        exit 1 with "file:line  problem" lines on a mismatch
 *   node scripts/check-versions.cjs --self-test   checks the detection rules themselves
 */
"use strict";

const fs = require("node:fs");
const path = require("node:path");

const ROOT = path.join(__dirname, "..");
const SEMVER = "\\d+\\.\\d+\\.\\d+";
const PATTERNS = [
  { kind: "product version", re: `Mbox[ .]Viewer[ _](${SEMVER})` },
  { kind: "download link", re: `releases/download/v(${SEMVER})/` },
  { kind: "home page version", re: `data-version>(${SEMVER})<` },
  { kind: "softwareVersion", re: `"softwareVersion":\\s*"(${SEMVER})"` },
  { kind: "image tag", re: `ghcr\\.io/baptgb/mbox-viewer:(${SEMVER})` },
];
// A minimum version ("0.4.0 or later") is a legitimate mention of an older version.
const MINIMUM = /^\s*(?:or (?:later|newer)|and later|ou (?:une version )?(?:plus récente?|ultérieure?))\b/;

/** The lines of `text` that name a version other than `current` as the current one. */
function staleVersionClaims(text, current) {
  const out = [];
  text.split("\n").forEach((line, i) => {
    for (const p of PATTERNS) {
      const re = new RegExp(p.re, "g");
      let m;
      while ((m = re.exec(line))) {
        if (m[1] === current) continue;
        if (p.kind === "product version" && MINIMUM.test(line.slice(m.index + m[0].length))) continue;
        out.push({ line: i + 1, found: m[1], kind: p.kind, text: line.trim() });
      }
    }
  });
  return out;
}

function read(file) {
  return fs.readFileSync(path.join(ROOT, file), "utf8");
}

function lineOf(text, index) {
  return text.slice(0, index).split("\n").length;
}

function listFiles(dir, keep) {
  const abs = path.join(ROOT, dir);
  if (!fs.existsSync(abs)) return [];
  const out = [];
  for (const entry of fs.readdirSync(abs, { withFileTypes: true })) {
    const relPath = path.posix.join(dir, entry.name);
    if (entry.isDirectory()) out.push(...listFiles(relPath, keep));
    else if (keep(relPath)) out.push(relPath);
  }
  return out.sort();
}

function run() {
  const problems = [];
  const add = (file, line, message, text) => problems.push({ file, line, message, text });

  const current = JSON.parse(read("package.json")).version;
  if (!new RegExp(`^${SEMVER}$`).test(String(current))) add("package.json", null, `version "${current}" is not of the form X.Y.Z`);

  const lock = JSON.parse(read("package-lock.json"));
  if (lock.version !== current) add("package-lock.json", null, `version ${lock.version} differs from ${current} (run: npm version ${current} --no-git-tag-version)`);
  const rootPkg = lock.packages && lock.packages[""];
  if (rootPkg && rootPkg.version !== current) add("package-lock.json", null, `packages[""].version ${rootPkg.version} differs from ${current}`);

  const cargo = read("src-tauri/Cargo.toml");
  const cm = cargo.match(/^\[package\][^[]*?^version\s*=\s*"([^"]+)"/m);
  if (!cm) add("src-tauri/Cargo.toml", null, "no version in [package]");
  else if (cm[1] !== current) add("src-tauri/Cargo.toml", lineOf(cargo, cm.index + cm[0].length - 1), `version ${cm[1]} differs from ${current}`);

  const cargoLock = read("src-tauri/Cargo.lock");
  const lm = cargoLock.match(/^name = "mbox-viewer"\nversion = "([^"]+)"/m);
  if (!lm) add("src-tauri/Cargo.lock", null, "no mbox-viewer package");
  else if (lm[1] !== current) add("src-tauri/Cargo.lock", lineOf(cargoLock, lm.index) + 1, `version ${lm[1]} differs from ${current} (run cargo check in src-tauri)`);

  const tauri = JSON.parse(read("src-tauri/tauri.conf.json"));
  if (tauri.version !== current) add("src-tauri/tauri.conf.json", null, `version ${tauri.version} differs from ${current}`);

  const changelog = read("CHANGELOG.md");
  if (!new RegExp(`^## ${current.replace(/\./g, "\\.")}(?:\\s|\\(|$)`, "m").test(changelog)) add("CHANGELOG.md", null, `no "## ${current}" section`);

  const isMarkdown = (f) => f.endsWith(".md") && !f.endsWith("/about/changelog.md");
  const isHtml = (f) => f.endsWith(".html") && !f.endsWith("/about/changelog.html");
  const files = [
    "README.md",
    "site/index.html",
    "site/fr/index.html",
    "site/llms.txt",
    "site/llms-full.txt",
    ...listFiles("site-src/docs", isMarkdown),
    ...listFiles("site/docs", isHtml),
    ...listFiles("site/fr/docs", isHtml),
  ].filter((f) => fs.existsSync(path.join(ROOT, f)));
  for (const file of files) {
    const generated = file.startsWith("site/") && !/^site\/(fr\/)?index\.html$/.test(file);
    for (const c of staleVersionClaims(read(file), current)) {
      const hint = generated ? "regenerate with npm run docs:build" : file.startsWith("site-src/") ? "write {{version}}" : `write ${current}`;
      add(file, c.line, `${c.kind} ${c.found} differs from the current version ${current} (${hint})`, c.text);
    }
  }

  if (problems.length) {
    const lines = problems.map((p) => `  ${p.line ? `${p.file}:${p.line}` : p.file}  ${p.message}${p.text ? `\n      "${p.text.replace(/\s+/g, " ").trim()}"` : ""}`);
    console.error(`check-versions: ${problems.length} problem${problems.length > 1 ? "s" : ""} found.\n${lines.join("\n")}`);
    process.exit(1);
  }
  console.log(`check-versions: version ${current} everywhere (${files.length + 5} files checked).`);
}

function selfTest() {
  const assert = require("node:assert");
  const v = "0.5.1";
  assert.deepStrictEqual(staleVersionClaims("Mbox Viewer 0.5.1 opens mbox files of any size.", v), []);
  assert.strictEqual(staleVersionClaims("Mbox Viewer 0.5.0 opens mbox files of any size.", v).length, 1);
  assert.deepStrictEqual(staleVersionClaims("You need Mbox Viewer 0.4.0 or later.", v), []);
  assert.deepStrictEqual(staleVersionClaims("Il vous faut Mbox Viewer 0.4.0 ou plus récent.", v), []);
  assert.deepStrictEqual(staleVersionClaims("Il vous faut Mbox Viewer 0.4.0 ou une version ultérieure.", v), []);
  assert.deepStrictEqual(staleVersionClaims("Version 0.4.0 added the MCP server.", v), []);
  assert.deepStrictEqual(staleVersionClaims('sudo apt install "./Mbox Viewer_<version>_amd64.deb"', v), []);
  assert.strictEqual(staleVersionClaims("Open `Mbox Viewer_0.5.0_universal.dmg`.", v).length, 1);
  assert.strictEqual(staleVersionClaims("Mbox.Viewer_0.4.1_x64-setup.exe", v).length, 1);
  assert.strictEqual(staleVersionClaims("https://github.com/baptgb/mbox-viewer/releases/download/v0.5.0/x.dmg", v).length, 1);
  assert.strictEqual(staleVersionClaims('<span id="version" data-version>0.5.0</span>', v).length, 1);
  assert.strictEqual(staleVersionClaims('  "softwareVersion": "0.5.0",', v).length, 1);
  assert.deepStrictEqual(staleVersionClaims('  "softwareVersion": "0.5.1",', v), []);
  assert.strictEqual(staleVersionClaims("docker pull ghcr.io/baptgb/mbox-viewer:0.5.0", v).length, 1);
  assert.deepStrictEqual(staleVersionClaims("docker pull ghcr.io/baptgb/mbox-viewer:0.5.1", v), []);
  assert.deepStrictEqual(staleVersionClaims("docker pull ghcr.io/baptgb/mbox-viewer:latest", v), []);
  const two = staleVersionClaims("first line\nMbox Viewer 0.4.0 here\n", v);
  assert.strictEqual(two.length, 1);
  assert.strictEqual(two[0].line, 2);
  assert.strictEqual(two[0].found, "0.4.0");
  console.log("check-versions: self-test passed");
}

module.exports = { staleVersionClaims };

if (require.main === module) {
  if (process.argv.includes("--self-test")) selfTest();
  else run();
}
