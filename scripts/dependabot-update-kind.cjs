// Dependabot update classifier: see docs/superpowers/specs/2026-12-08-self-maintaining-updates-design.md
// (section 6.2, step 2).
//
// Reads the commits and the changed files of a Dependabot pull request and prints one word:
// - `foreign` when a commit is not Dependabot's (author other than dependabot[bot], or a signature
//   GitHub does not mark verified): someone added a commit to the branch, so nothing is merged;
// - `workflow` when a changed file is under .github/workflows/ (the workflow token cannot merge it);
// - otherwise the highest kind (`patch` < `minor` < `major`) among the updated dependencies. For
//   each dependency, the higher of the `update-type: version-update:semver-<kind>` line of the
//   commit's YAML block (version updates) and the semver comparison of its versions, whichever of
//   the two can be read. The versions come from the first "Bump x from A to B",
//   "Bumps [x](...) from A to B" or "Updates `x` from A to B" sentence of the dependency, read only
//   before the first `---` or `<details>` line (quoted release notes do not count), the
//   `dependency-version` line giving the new version when present (security updates carry no
//   update-type line). A different major, or a different minor below 1.0.0, or any change of a
//   0.0.x version, is `major`; a different minor is `minor`; else `patch`. Without an update-type
//   line, a version that is not plain MAJOR.MINOR.PATCH (pre-release, tag) is `major`; so is a
//   dependency with neither, or a pull request where no dependency can be read at all. A
//   dependency named by two items of one YAML block (two versions of one crate) is ranked by its
//   update-type lines only (its sentences and items cannot be paired), `major` when an item has none.
//
// Usage: node scripts/dependabot-update-kind.cjs --commits <commits.json> --files <files.json>
//   commits.json: the array of `gh api repos/{owner}/{repo}/pulls/<n>/commits` (`commit.message`,
//   `author.login`, `commit.verification.verified`);
//   files.json: the array of `gh pr view <n> --json files --jq .files` (`path`).
// Prints the kind and exits 0; exits 1 with a message on unreadable input.
"use strict";

const fs = require("node:fs");

const RANK = { patch: 0, minor: 1, major: 2 };

/** The kind of the update from `from` to `to`, or null when either is not MAJOR.MINOR.PATCH. */
function semverKind(from, to) {
  const re = /^(\d+)\.(\d+)\.(\d+)$/;
  const a = re.exec(String(from));
  const b = re.exec(String(to));
  if (!a || !b) return null;
  const [, aMajor, aMinor, aPatch] = a.map(Number);
  const [, bMajor, bMinor, bPatch] = b.map(Number);
  if (aMajor !== bMajor) return "major";
  if (aMinor !== bMinor) return aMajor === 0 ? "major" : "minor";
  if (aPatch !== bPatch && aMajor === 0 && aMinor === 0) return "major";
  return "patch";
}

/** The kind of the update from version `from` to version `to`; unparsable versions are `major`. */
function compareKind(from, to) {
  return semverKind(from, to) || "major";
}

/** Whether a commit of `gh api .../pulls/<n>/commits` was made by Dependabot. */
function isDependabotCommit(c) {
  return Boolean(
    c && c.author && c.author.login === "dependabot[bot]" &&
      c.commit && c.commit.verification && c.commit.verification.verified === true,
  );
}

/** A dependency name as written in a sentence: `[x](url)`, `` `x` `` or `x`. */
function cleanName(raw) {
  const link = /^\[([^\]]+)\]\([^)]*\)$/.exec(raw);
  return (link ? link[1] : raw).replace(/^`|`$/g, "").trim();
}

/**
 * The dependencies of one commit message: name -> { from, to, updateType, items, untyped }, where
 * `items` counts the YAML items of the name and `untyped` those without an update-type line;
 * `updateType` is the highest of its lines.
 */
function dependenciesOf(message) {
  const deps = new Map();
  const entry = (name) => {
    if (!deps.has(name)) deps.set(name, { from: null, to: null, updateType: null, items: 0, untyped: 0 });
    return deps.get(name);
  };
  // Sentences: only before the first `---` or `<details>` line; the first one of a name wins.
  const prose = message.split(/^[ \t]*(?:---|<details>)[ \t]*$/m, 1)[0];
  const sentence = /^[ \t]*(?:Bumps|Bump|Updates)[ \t]+(\S+)[ \t]+from[ \t]+(\S+)[ \t]+to[ \t]+(\S+)/gm;
  for (const m of prose.matchAll(sentence)) {
    const dep = entry(cleanName(m[1]));
    if (dep.from !== null) continue;
    dep.from = m[2];
    dep.to = m[3].replace(/\.$/, "");
  }
  // The YAML block, from its last `updated-dependencies:` line: one `- dependency-name:` item per
  // dependency, until the next item or `...`.
  const start = message.lastIndexOf("updated-dependencies:");
  const yaml = start === -1 ? "" : message.slice(start);
  const items = yaml.split(/^- dependency-name:[ \t]*/m).slice(1);
  for (const item of items) {
    const name = item.split("\n", 1)[0].trim();
    const body = item.split(/^\.\.\.$/m, 1)[0];
    const dep = entry(name);
    dep.items += 1;
    const version = /^[ \t]+dependency-version:[ \t]*(\S+)/m.exec(body);
    if (version) dep.to = version[1];
    const type = /^[ \t]+update-type:[ \t]*version-update:semver-(major|minor|patch)\b/m.exec(body);
    if (!type) dep.untyped += 1;
    else if (dep.updateType === null || RANK[type[1]] > RANK[dep.updateType]) dep.updateType = type[1];
  }
  return deps;
}

/** The kind of a Dependabot pull request from its commit messages and changed file paths. */
function classify(commitMessages, paths) {
  if (paths.some((p) => p.startsWith(".github/workflows/"))) return "workflow";
  let kind = null;
  for (const message of commitMessages) {
    for (const dep of dependenciesOf(message).values()) {
      const fromVersions = dep.from && dep.to ? semverKind(dep.from, dep.to) : null;
      let k;
      if (dep.items > 1) k = dep.untyped === 0 ? dep.updateType : "major";
      else if (dep.updateType && fromVersions) k = RANK[fromVersions] > RANK[dep.updateType] ? fromVersions : dep.updateType;
      else k = dep.updateType || fromVersions || "major";
      if (kind === null || RANK[k] > RANK[kind]) kind = k;
    }
  }
  return kind || "major";
}

function readJsonArray(file, what) {
  let data;
  try {
    data = JSON.parse(fs.readFileSync(file, "utf8"));
  } catch (e) {
    throw new Error(`cannot read the ${what} file ${file}: ${e.message}`);
  }
  if (!Array.isArray(data)) throw new Error(`the ${what} file ${file} is not a JSON array`);
  return data;
}

function main(argv) {
  const args = {};
  for (let i = 0; i < argv.length; i += 2) {
    if (argv[i] !== "--commits" && argv[i] !== "--files") throw new Error(`unknown argument ${argv[i]}`);
    if (argv[i + 1] === undefined) throw new Error(`${argv[i]} needs a file`);
    args[argv[i].slice(2)] = argv[i + 1];
  }
  if (!args.commits || !args.files) throw new Error("usage: dependabot-update-kind.cjs --commits <file.json> --files <file.json>");
  const commits = readJsonArray(args.commits, "commits");
  const files = readJsonArray(args.files, "files");
  if (!commits.every(isDependabotCommit)) return "foreign";
  const messages = commits.map((c) => {
    const message = c && c.commit && c.commit.message;
    if (typeof message !== "string") throw new Error(`a commit of ${args.commits} has no commit.message`);
    return message;
  });
  const paths = files.map((f) => {
    if (!f || typeof f.path !== "string") throw new Error(`a file of ${args.files} has no path`);
    return f.path;
  });
  return classify(messages, paths);
}

if (require.main === module) {
  try {
    process.stdout.write(`${main(process.argv.slice(2))}\n`);
  } catch (e) {
    process.stderr.write(`dependabot-update-kind: ${e.message}\n`);
    process.exit(1);
  }
}

module.exports = { classify, compareKind, isDependabotCommit };
