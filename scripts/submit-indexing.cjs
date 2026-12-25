#!/usr/bin/env node
/**
 * submit-indexing.cjs: send the website's pages to Google from the command line.
 *
 * Google has no public "request indexing" endpoint for ordinary pages. Two APIs exist:
 *   - the Indexing API (indexing.googleapis.com). Google documents it for pages carrying
 *     JobPosting or BroadcastEvent structured data only. "Instant indexing" WordPress plugins call
 *     it for every page. Observed on 2026-12-06 for this site: Google answers HTTP 200 to the
 *     publish call but without "latestUpdate" (no notifyTime), and the metadata endpoint then
 *     answers 404 "Requested entity was not found": the notification is accepted and dropped. So
 *     for ordinary pages this API records nothing; the publish command reports such answers as
 *     "accepted, not recorded" instead of a success. Default quota: 200 publish calls per day and
 *     per Cloud project, plus a small per-minute quota on the metadata reads.
 *   - the Search Console API (searchconsole.googleapis.com): lists the properties of the account,
 *     lists and (re)submits sitemaps, and reports when Google last downloaded each one.
 * This script drives both. No dependency: Node 22 fetch and crypto only.
 *
 * Usage:
 *   node scripts/submit-indexing.cjs urls            print the URLs read from the sitemap
 *   node scripts/submit-indexing.cjs publish         Indexing API URL_UPDATED for every URL
 *   node scripts/submit-indexing.cjs status          last notification Google recorded per URL
 *   node scripts/submit-indexing.cjs sitemaps        properties visible to the account, then the
 *                                                    sitemaps of the property with Google's fetch state
 *   node scripts/submit-indexing.cjs submit-sitemap  (re)submit the sitemap to Search Console
 *   node scripts/submit-indexing.cjs --self-test     check the URL extraction and the JWT builder
 *
 * Options:
 *   --sitemap <path|url>   sitemap to read the URLs from (default: site/sitemap.xml)
 *   --property <url>       Search Console property (default: baseUrl of site-src/site.json)
 *   --only <text>          keep only the URLs containing this text
 *   --limit <n>            send at most n URLs
 *   --concurrency <n>      parallel requests (default 4)
 *   --delay <ms>           pause after each request, per worker (default 0; the metadata endpoint
 *                          has a small per-minute read quota: use --concurrency 1 --delay 1500)
 *   --token <token>        OAuth access token (also GOOGLE_ACCESS_TOKEN)
 *   --quota-project <id>   Cloud project charged for the calls (x-goog-user-project header)
 *   --verbose              print the raw JSON answer of every API call
 *
 * Credentials, tried in this order:
 *   1. --token or GOOGLE_ACCESS_TOKEN.
 *   2. GOOGLE_APPLICATION_CREDENTIALS pointing to a service-account JSON key. The service account
 *      must be an Owner of the Search Console property (Settings, Users and permissions).
 *   3. gcloud application-default credentials of a Google account that owns the property:
 *        gcloud auth application-default login \
 *          --scopes=https://www.googleapis.com/auth/indexing,https://www.googleapis.com/auth/webmasters,https://www.googleapis.com/auth/cloud-platform
 *        gcloud auth application-default set-quota-project <project with both APIs enabled>
 *      The APIs are enabled with:
 *        gcloud services enable indexing.googleapis.com searchconsole.googleapis.com --project=<id>
 */

const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const crypto = require("node:crypto");
const { execFileSync } = require("node:child_process");

const ROOT = path.resolve(__dirname, "..");
const SCOPES = [
  "https://www.googleapis.com/auth/indexing",
  "https://www.googleapis.com/auth/webmasters",
];
const INDEXING = "https://indexing.googleapis.com/v3";
const SEARCH_CONSOLE = "https://searchconsole.googleapis.com/webmasters/v3";
const TOKEN_URI = "https://oauth2.googleapis.com/token";

const USAGE = `usage: node scripts/submit-indexing.cjs <urls|publish|status|sitemaps|submit-sitemap> [options]
       node scripts/submit-indexing.cjs --self-test
options: --sitemap <path|url> --property <url> --only <text> --limit <n> --concurrency <n>
         --delay <ms> --token <token> --quota-project <id>
Read the header of the script for the credential setup.`;

const NO_CREDENTIALS = `no Google credentials found. Either:
  - pass --token <access token> (or set GOOGLE_ACCESS_TOKEN), or
  - set GOOGLE_APPLICATION_CREDENTIALS to a service-account JSON key whose account is an Owner of
    the Search Console property, or
  - run: gcloud auth application-default login --scopes=${SCOPES.join(",")},https://www.googleapis.com/auth/cloud-platform
    then: gcloud auth application-default set-quota-project <project with the APIs enabled>`;

// ---------- arguments ----------

const BOOLEAN_FLAGS = new Set(["self-test", "help", "verbose"]);
let VERBOSE = false;

function parseArgs(argv) {
  const parsed = { command: null, flags: {} };
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i];
    if (arg.startsWith("--")) {
      const key = arg.slice(2);
      if (BOOLEAN_FLAGS.has(key)) parsed.flags[key] = true;
      else if (i + 1 < argv.length) parsed.flags[key] = argv[++i];
      else throw new Error(`--${key} needs a value`);
    } else if (parsed.command === null) {
      parsed.command = arg;
    } else {
      throw new Error(`unexpected argument: ${arg}`);
    }
  }
  return parsed;
}

// ---------- sitemap ----------

function decodeXml(text) {
  return text
    .replace(/&lt;/g, "<")
    .replace(/&gt;/g, ">")
    .replace(/&quot;/g, '"')
    .replace(/&apos;/g, "'")
    .replace(/&amp;/g, "&");
}

function extractUrls(xml) {
  const urls = [];
  const re = /<loc>\s*([^<\s]+)\s*<\/loc>/g;
  let match;
  while ((match = re.exec(xml))) urls.push(decodeXml(match[1]));
  return [...new Set(urls)];
}

async function loadSitemap(source) {
  if (/^https?:\/\//.test(source)) {
    const res = await fetch(source);
    if (!res.ok) throw new Error(`${source}: HTTP ${res.status}`);
    return res.text();
  }
  return fs.readFileSync(path.resolve(ROOT, source), "utf8");
}

function defaultProperty() {
  const site = JSON.parse(fs.readFileSync(path.join(ROOT, "site-src", "site.json"), "utf8"));
  return site.baseUrl;
}

// ---------- credentials ----------

function base64url(input) {
  return Buffer.from(input)
    .toString("base64")
    .replace(/=+$/, "")
    .replace(/\+/g, "-")
    .replace(/\//g, "_");
}

/** Builds the signed JWT a service account exchanges for an access token. */
function buildJwt(key, nowSeconds) {
  const header = base64url(JSON.stringify({ alg: "RS256", typ: "JWT" }));
  const claims = base64url(
    JSON.stringify({
      iss: key.client_email,
      scope: SCOPES.join(" "),
      aud: key.token_uri || TOKEN_URI,
      iat: nowSeconds,
      exp: nowSeconds + 3600,
    }),
  );
  const signer = crypto.createSign("RSA-SHA256");
  signer.update(`${header}.${claims}`);
  const signature = base64url(signer.sign(key.private_key));
  return `${header}.${claims}.${signature}`;
}

async function tokenFromServiceAccount(key) {
  const assertion = buildJwt(key, Math.floor(Date.now() / 1000));
  const body = new URLSearchParams({
    grant_type: "urn:ietf:params:oauth:grant-type:jwt-bearer",
    assertion,
  });
  const res = await fetch(key.token_uri || TOKEN_URI, { method: "POST", body });
  const json = await res.json().catch(() => ({}));
  if (!res.ok || !json.access_token) {
    throw new Error(`token exchange failed (HTTP ${res.status}): ${JSON.stringify(json)}`);
  }
  return { token: json.access_token, source: `service account ${key.client_email}` };
}

function credentialsFile() {
  if (process.env.GOOGLE_APPLICATION_CREDENTIALS) return process.env.GOOGLE_APPLICATION_CREDENTIALS;
  const base = process.env.CLOUDSDK_CONFIG || path.join(os.homedir(), ".config", "gcloud");
  return path.join(base, "application_default_credentials.json");
}

function gcloudAccessToken() {
  try {
    return execFileSync("gcloud", ["auth", "application-default", "print-access-token"], {
      encoding: "utf8",
      stdio: ["ignore", "pipe", "pipe"],
    }).trim();
  } catch (e) {
    const detail = (e.stderr || e.message || "").toString().trim().split("\n").pop();
    throw new Error(`gcloud could not print an access token (${detail}). Pass --token instead.`);
  }
}

async function resolveCredentials(flags) {
  let quotaProject =
    flags["quota-project"] || process.env.GOOGLE_CLOUD_PROJECT || process.env.CLOUDSDK_CORE_PROJECT || null;
  const explicit = flags.token || process.env.GOOGLE_ACCESS_TOKEN;
  if (explicit) return { token: explicit, quotaProject, source: "access token from the command line" };

  const file = credentialsFile();
  if (!fs.existsSync(file)) throw new Error(NO_CREDENTIALS);
  const json = JSON.parse(fs.readFileSync(file, "utf8"));
  if (json.type === "service_account") {
    return { ...(await tokenFromServiceAccount(json)), quotaProject };
  }
  if (json.type === "authorized_user") {
    quotaProject = quotaProject || json.quota_project_id || null;
    return {
      token: gcloudAccessToken(),
      quotaProject,
      source: `gcloud application-default credentials (${file})`,
    };
  }
  throw new Error(`${file}: unsupported credential type "${json.type}"`);
}

// ---------- Google APIs ----------

async function callApi(creds, method, url, body) {
  const headers = { Authorization: `Bearer ${creds.token}`, Accept: "application/json" };
  if (creds.quotaProject) headers["x-goog-user-project"] = creds.quotaProject;
  if (body !== undefined) headers["Content-Type"] = "application/json";
  const res = await fetch(url, {
    method,
    headers,
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const text = await res.text();
  let json = null;
  if (text) {
    try {
      json = JSON.parse(text);
    } catch {
      json = { raw: text };
    }
  }
  if (VERBOSE) console.log(`      ${method} ${url}\n      -> HTTP ${res.status} ${text.replace(/\s+/g, " ").slice(0, 600)}`);
  return { status: res.status, ok: res.ok, json };
}

function describeError(result) {
  const error = result.json && result.json.error;
  const message = error ? `${error.status || error.code}: ${error.message}` : JSON.stringify(result.json);
  return `HTTP ${result.status} ${message}${hintFor(result)}`;
}

function hintFor(result) {
  const message = (result.json && result.json.error && result.json.error.message) || "";
  if (result.status === 401) return "\n      hint: token expired or missing the indexing/webmasters scopes";
  if (result.status === 429) {
    return /per minute/i.test(message)
      ? "\n      hint: per-minute quota reached; wait a minute, then retry with --concurrency 1 --delay 1500"
      : "\n      hint: daily quota reached (200 publish calls per project by default)";
  }
  if (result.status === 403 && /has not been used|is disabled|enable it/i.test(message)) {
    return "\n      hint: enable the API: gcloud services enable indexing.googleapis.com searchconsole.googleapis.com --project=<id>";
  }
  if (result.status === 403 && /ownership|owner|permission/i.test(message)) {
    return "\n      hint: the account behind the token must be a verified Owner of the Search Console property";
  }
  if (result.status === 403 && /quota project|x-goog-user-project/i.test(message)) {
    return "\n      hint: pass --quota-project <id> or run gcloud auth application-default set-quota-project <id>";
  }
  return "";
}

/** Runs fn over items with a bounded number of parallel calls; stops early when fn returns false. */
async function forEachLimited(items, concurrency, delayMs, fn) {
  let index = 0;
  let stop = false;
  async function worker() {
    while (!stop && index < items.length) {
      const item = items[index++];
      const keepGoing = await fn(item);
      if (keepGoing === false) stop = true;
      else if (delayMs > 0) await new Promise((resolve) => setTimeout(resolve, delayMs));
    }
  }
  const workers = Array.from({ length: Math.max(1, Math.min(concurrency, items.length)) }, worker);
  await Promise.all(workers);
  return stop;
}

// ---------- commands ----------

async function runPublish(urls, creds, pace) {
  const recorded = [];
  const dropped = [];
  const failed = [];
  const stopped = await forEachLimited(urls, pace.concurrency, pace.delayMs, async (url) => {
    const result = await callApi(creds, "POST", `${INDEXING}/urlNotifications:publish`, {
      url,
      type: "URL_UPDATED",
    });
    if (result.ok) {
      const meta = result.json && result.json.urlNotificationMetadata;
      const latest = meta && meta.latestUpdate;
      if (latest && latest.notifyTime) {
        recorded.push(url);
        console.log(`ok    ${url}  (${latest.notifyTime})`);
      } else {
        dropped.push(url);
        console.log(`DROP  ${url}  (HTTP 200 without latestUpdate: accepted, not recorded)`);
      }
      return true;
    }
    failed.push(url);
    console.log(`FAIL  ${url}\n      ${describeError(result)}`);
    return ![401, 403, 429].includes(result.status);
  });
  const skipped = urls.length - recorded.length - dropped.length - failed.length;
  console.log(`\npublish: ${recorded.length} recorded, ${dropped.length} accepted but not recorded, ${failed.length} failed, ${skipped} not attempted${stopped ? " (stopped after an error no retry would fix)" : ""}`);
  if (dropped.length) {
    console.log("Google records Indexing API notifications only for pages with JobPosting or BroadcastEvent structured data; the other pages were accepted and dropped. Use Search Console (URL Inspection, Request indexing) for them.");
  }
  if (failed.length || skipped || dropped.length) process.exitCode = 1;
}

async function runStatus(urls, creds, pace) {
  const rows = new Map();
  await forEachLimited(urls, pace.concurrency, pace.delayMs, async (url) => {
    const result = await callApi(
      creds,
      "GET",
      `${INDEXING}/urlNotifications/metadata?url=${encodeURIComponent(url)}`,
    );
    if (result.ok) {
      const latest = result.json && result.json.latestUpdate;
      rows.set(url, latest ? `${latest.notifyTime}  ${latest.type}` : "no notification recorded");
      return true;
    }
    if (result.status === 404) {
      rows.set(url, "never notified");
      return true;
    }
    rows.set(url, describeError(result));
    return ![401, 403, 429].includes(result.status);
  });
  for (const url of urls) if (rows.has(url)) console.log(`${rows.get(url).padEnd(44)} ${url}`);
  const notified = [...rows.values()].filter((v) => /^\d{4}-/.test(v)).length;
  console.log(`\nstatus: ${notified} of ${urls.length} URLs have a recorded notification`);
}

function encodeSite(property) {
  return encodeURIComponent(property);
}

async function runSitemaps(creds, property) {
  const sites = await callApi(creds, "GET", `${SEARCH_CONSOLE}/sites`);
  if (!sites.ok) throw new Error(`listing properties failed: ${describeError(sites)}`);
  const entries = (sites.json && sites.json.siteEntry) || [];
  console.log(`properties visible to this account: ${entries.length}`);
  for (const entry of entries) console.log(`  ${entry.permissionLevel.padEnd(22)} ${entry.siteUrl}`);

  const list = await callApi(creds, "GET", `${SEARCH_CONSOLE}/sites/${encodeSite(property)}/sitemaps`);
  if (!list.ok) throw new Error(`listing sitemaps of ${property} failed: ${describeError(list)}`);
  const sitemaps = (list.json && list.json.sitemap) || [];
  console.log(`\nsitemaps submitted for ${property}: ${sitemaps.length}`);
  for (const s of sitemaps) {
    console.log(`  ${s.path}`);
    console.log(`    last submitted:  ${s.lastSubmitted || "unknown"}`);
    console.log(`    last downloaded: ${s.lastDownloaded || "never (Google has not fetched it yet)"}`);
    console.log(`    pending: ${s.isPending ? "yes" : "no"}   errors: ${s.errors || 0}   warnings: ${s.warnings || 0}`);
    for (const c of s.contents || []) {
      console.log(`    ${c.type}: ${c.submitted} submitted, ${c.indexed} indexed`);
    }
  }
}

async function runSubmitSitemap(creds, property, sitemapUrl) {
  const result = await callApi(
    creds,
    "PUT",
    `${SEARCH_CONSOLE}/sites/${encodeSite(property)}/sitemaps/${encodeURIComponent(sitemapUrl)}`,
  );
  if (!result.ok) throw new Error(`submitting ${sitemapUrl} failed: ${describeError(result)}`);
  console.log(`submitted ${sitemapUrl} to the property ${property}`);
}

// ---------- self-test ----------

function assert(condition, message) {
  if (!condition) throw new Error(`self-test failed: ${message}`);
}

function selfTest() {
  const xml = `<?xml version="1.0"?>
<!-- comment -->
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml">
  <url><loc>https://example.test/a/</loc><xhtml:link rel="alternate" hreflang="fr" href="https://example.test/fr/a/"/></url>
  <url><loc> https://example.test/b.html?x=1&amp;y=2 </loc></url>
  <url><loc>https://example.test/a/</loc></url>
</urlset>`;
  const urls = extractUrls(xml);
  assert(urls.length === 2, `expected 2 unique URLs, got ${urls.length}`);
  assert(urls[0] === "https://example.test/a/", "first URL");
  assert(urls[1] === "https://example.test/b.html?x=1&y=2", "entity decoding and trimming");

  const parsed = parseArgs(["publish", "--limit", "3", "--self-test"]);
  assert(parsed.command === "publish" && parsed.flags.limit === "3" && parsed.flags["self-test"] === true, "argument parsing");

  const { publicKey, privateKey } = crypto.generateKeyPairSync("rsa", { modulusLength: 2048 });
  const key = {
    client_email: "indexer@example-project.iam.gserviceaccount.com",
    private_key: privateKey.export({ type: "pkcs8", format: "pem" }),
  };
  const jwt = buildJwt(key, 1_700_000_000);
  const [header, claims, signature] = jwt.split(".");
  const decode = (part) => JSON.parse(Buffer.from(part, "base64url").toString("utf8"));
  assert(decode(header).alg === "RS256", "JWT header");
  const body = decode(claims);
  assert(body.iss === key.client_email && body.aud === TOKEN_URI && body.exp - body.iat === 3600, "JWT claims");
  assert(body.scope === SCOPES.join(" "), "JWT scopes");
  const verifier = crypto.createVerify("RSA-SHA256");
  verifier.update(`${header}.${claims}`);
  assert(verifier.verify(publicKey, Buffer.from(signature, "base64url")), "JWT signature verifies");

  assert(encodeSite("https://baptgb.github.io/mbox-viewer/") === "https%3A%2F%2Fbaptgb.github.io%2Fmbox-viewer%2F", "property encoding");
  console.log("submit-indexing: self-test passed");
}

// ---------- main ----------

async function main() {
  const { command, flags } = parseArgs(process.argv.slice(2));
  if (flags["self-test"]) return selfTest();
  VERBOSE = flags.verbose === true;
  if (!command || flags.help) {
    console.log(USAGE);
    return;
  }
  const property = flags.property || defaultProperty();
  const source = flags.sitemap || "site/sitemap.xml";
  const sitemapUrl = /^https?:\/\//.test(source) ? source : property + path.basename(source);
  const pace = { concurrency: Number(flags.concurrency || 4), delayMs: Number(flags.delay || 0) };

  let urls = [];
  if (["urls", "publish", "status"].includes(command)) {
    urls = extractUrls(await loadSitemap(source));
    if (flags.only) urls = urls.filter((u) => u.includes(flags.only));
    if (flags.limit) urls = urls.slice(0, Number(flags.limit));
    const outside = urls.filter((u) => !u.startsWith(property));
    if (outside.length) {
      console.warn(`warning: ${outside.length} URLs are outside the property ${property}; Google rejects notifications for URLs you do not own`);
    }
  }

  if (command === "urls") {
    for (const u of urls) console.log(u);
    console.log(`${urls.length} URLs from ${source}`);
    return;
  }

  const creds = await resolveCredentials(flags);
  console.log(`credentials: ${creds.source}${creds.quotaProject ? `, quota project ${creds.quotaProject}` : ""}`);

  switch (command) {
    case "publish":
      return runPublish(urls, creds, pace);
    case "status":
      return runStatus(urls, creds, pace);
    case "sitemaps":
      return runSitemaps(creds, property);
    case "submit-sitemap":
      return runSubmitSitemap(creds, property, sitemapUrl);
    default:
      throw new Error(`unknown command "${command}"\n${USAGE}`);
  }
}

main().catch((e) => {
  console.error(`submit-indexing: ${e.message}`);
  process.exit(1);
});
