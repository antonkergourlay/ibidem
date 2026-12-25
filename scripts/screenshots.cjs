#!/usr/bin/env node
// Captures screenshots from the demo (mock) interface.
// Usage: start the UI first (`npx vite --port 1420`), then
//   NODE_PATH=/opt/homebrew/lib/node_modules node scripts/screenshots.cjs [readme|docs] [http://localhost:1420] [--only=a.png,b.png]
// readme (default): docs/screenshots/{main,search,tags-folders,dark}.png (1280x820, en-US).
// docs: site/docs/img/*.png for the website documentation (1280x820, light, en-US, plus the
//   Settings captures in fr-FR with an "-fr" suffix). See captureDocs() for the list.
//   --only writes the listed docs files and leaves the other files untouched.
const path = require("node:path");
const fs = require("node:fs");
const { chromium } = require("@playwright/test");

const onlyArg = process.argv.slice(2).find((a) => a.startsWith("--only="));
const only = onlyArg ? new Set(onlyArg.slice("--only=".length).split(",").filter(Boolean)) : null;
const args = process.argv.slice(2).filter((a) => !a.startsWith("--only="));
const mode = args[0] === "docs" || args[0] === "readme" ? args.shift() : "readme";
const base = args[0] || "http://localhost:1420";
const out = path.join(__dirname, "..", "docs", "screenshots");

async function page(browser, scheme, locale = "en-US", query = "") {
  const context = await browser.newContext({
    viewport: { width: 1280, height: 820 },
    deviceScaleFactor: 2,
    locale,
    timezoneId: "Europe/London",
    colorScheme: scheme,
  });
  const p = await context.newPage();
  await p.goto(base + query);
  await p.getByTestId("message-row").first().waitFor();
  return { context, p };
}

// ---------------------------------------------------------------------------------------------
// Documentation captures (site/docs/img/), used by the pages under site-src/docs/.

const docsOut = path.join(__dirname, "..", "site", "docs", "img");

async function shot(p, name, options = {}) {
  if (only && !only.has(name)) return;
  await p.evaluate(() => document.fonts.ready);
  const target = options.element || p;
  await target.screenshot({ path: path.join(docsOut, name), animations: "disabled", caret: "hide" });
  console.log(`  ${name}`);
}

/** Opens Settings on a tab (the dialog remembers the last one) and waits for the panel. */
async function openSettings(p, tab = "general") {
  await p.getByTestId("settings-button").click();
  await p.getByTestId("settings-dialog").waitFor();
  // by test id: the tab names are translated (the French captures use the same helpers)
  await p.getByTestId(`settings-tab-${tab}`).click();
}

/** Settings on the MCP server tab, with the server on and the first mailbox shared. */
async function settingsMcp(p, name) {
  await openSettings(p, "mcp");
  const section = p.getByTestId("mcp-section");
  await section.getByTestId("mcp-enable").getByRole("checkbox").check();
  await section.getByTestId("mcp-mailbox").first().getByRole("checkbox").check();
  await section.getByTestId("mcp-token").waitFor();
  await p.getByTestId("mcp-export-bundle").waitFor({ state: "visible" });
  await p.waitForFunction(() => {
    const b = document.querySelector('[data-testid="mcp-export-bundle"]');
    return b && !b.disabled;
  });
  await shot(p, name);
}

async function captureDocs(browser) {
  fs.mkdirSync(docsOut, { recursive: true });

  // English, light theme.
  let { context, p } = await page(browser, "light");

  await settingsMcp(p, "settings-mcp.png");
  await p.keyboard.press("Escape");
  await p.getByTestId("settings-dialog").waitFor({ state: "detached" });

  await openSettings(p);
  await shot(p, "settings-language.png");
  await p.keyboard.press("Escape");
  await p.getByTestId("settings-dialog").waitFor({ state: "detached" });

  // Reading pane: a message with an attachment open on the right.
  await p.getByTestId("message-row").nth(2).click();
  await p.getByTestId("message-view").waitFor();
  await shot(p, "reading-pane.png");

  // Sidebar alone: mailboxes, Gmail labels, tags and virtual folders.
  await shot(p, "sidebar.png", { element: p.locator("nav.sidebar") });

  // Tag picker, opened with the t shortcut on the selected message.
  await p.getByTestId("message-row").nth(1).click();
  await p.getByTestId("message-list").focus();
  await p.keyboard.press("t");
  await p.getByTestId("tag-picker").waitFor();
  await shot(p, "tag-picker.png");
  await p.keyboard.press("Escape");
  await p.getByTestId("tag-picker").waitFor({ state: "detached" });

  // Row context menu with the Tags submenu.
  await p.getByTestId("message-row").nth(1).click({ button: "right" });
  await p.getByTestId("menu-tags").click();
  await p.getByTestId("menu-tag-option").first().waitFor();
  await shot(p, "context-menu.png");
  await p.keyboard.press("Escape");
  await p.keyboard.press("Escape");
  await p.getByTestId("context-menu").waitFor({ state: "detached" });

  // Advanced search popover, with the From field filled in.
  await p.locator("[data-advanced-toggle]").click();
  const adv = p.getByTestId("advanced-search");
  await adv.waitFor();
  // fields in order: From, To, Subject, Has the words, Doesn't have
  await adv.locator("input[type=text]").nth(0).fill("olivia");
  await adv.locator("input[type=text]").nth(3).fill("mockups");
  await shot(p, "advanced-search.png");
  await p.keyboard.press("Escape");
  await p.getByTestId("advanced-search").waitFor({ state: "detached" });

  // "Save to folder" menu after a search.
  await p.getByTestId("search-input").fill("from:olivia");
  await p.getByTestId("search-input").press("Enter");
  await p.getByTestId("result-count").waitFor();
  await p.getByTestId("save-to-folder").click();
  await p.getByTestId("save-folder-new").waitFor();
  await shot(p, "save-to-folder.png");
  await p.keyboard.press("Escape");
  await p.getByTestId("save-folder-new").waitFor({ state: "detached" });

  // Search and shortcut help.
  await p.getByTestId("search-input").fill("");
  await p.getByTestId("search-input").press("Enter");
  await p.getByTestId("help-button").click();
  await p.getByTestId("help-dialog").waitFor();
  await shot(p, "help-dialog.png");
  await context.close();

  // French Settings captures.
  ({ context, p } = await page(browser, "light", "fr-FR"));
  await settingsMcp(p, "settings-mcp-fr.png");
  await p.keyboard.press("Escape");
  await p.getByTestId("settings-dialog").waitFor({ state: "detached" });
  await openSettings(p);
  await shot(p, "settings-language-fr.png");
  await context.close();

  await captureSearchAndFolders(browser);

  // AI search: the dialog that proposes the local model once the first mailbox is ready.
  ({ context, p } = await page(browser, "light", "en-US", "/?model=ask"));
  await p.getByTestId("model-prompt").waitFor();
  await p.getByTestId("model-illustration").waitFor();
  await shot(p, "ai-search-dialog.png");
  await context.close();

  console.log(`Documentation screenshots written to ${docsOut}`);
}

/** Runs `query` in the search bar and waits for the result count. */
async function runSearch(p, query) {
  await p.getByTestId("search-input").fill(query);
  await p.getByTestId("search-input").press("Enter");
  await p.getByTestId("result-count").waitFor();
  await p.waitForFunction(
    (q) => {
      const input = document.querySelector('[data-testid="search-input"]');
      const rows = document.querySelectorAll('[data-testid="message-row"]');
      return input && input.value === q && (rows.length > 0 || q === "");
    },
    query,
  );
}

/** People directory, facets, attachment text, similar messages, dynamic folders and export (English, light). */
async function captureSearchAndFolders(browser) {
  const { context, p } = await page(browser, "light");

  // People directory, with a person selected and its card on the right.
  await p.getByTestId("sidebar-people").click();
  await p.getByTestId("people-row").first().waitFor();
  await p.getByTestId("people-row").filter({ hasText: "olivia.bennett@brightline.example" }).click();
  await p.getByTestId("people-card").waitFor();
  await p.mouse.move(1000, 700);
  await shot(p, "people-directory.png");
  await p.getByTestId("people-back").click();
  await p.getByTestId("people-view").waitFor({ state: "detached" });

  // Filters panel with the sender, month and label facets, after a click on a label facet.
  await p.getByTestId("facets-toggle").click();
  const panel = p.getByTestId("facets-panel");
  await panel.getByTestId("facet-label").filter({ hasText: "Projects/Atlas" }).click();
  await p.getByTestId("facet-chip").waitFor();
  await panel.getByTestId("facet-label").first().waitFor();
  await p.waitForFunction(() => {
    const el = document.querySelector('[data-testid="facets-panel"]');
    return el && el.getAttribute("aria-busy") !== "true";
  });
  await p.mouse.move(1000, 700);
  await shot(p, "filters-panel.png");
  await p.getByTestId("facet-chip").getByRole("button").click();
  await p.getByTestId("facet-chip").waitFor({ state: "detached" });
  await p.getByTestId("facets-toggle").click();
  await panel.waitFor({ state: "detached" });

  // A word found only in an attachment: the row badge and the reading pane notice.
  await runSearch(p, "attachment:percentile");
  await p.getByTestId("message-row").first().getByTestId("attachment-match").waitFor();
  await p.getByTestId("message-row").first().click();
  await p.getByTestId("reader-attachment-match").waitFor();
  await p.mouse.move(440, 600);
  await shot(p, "attachment-match.png");

  // Similar messages under the body of a message.
  // The original message of the thread, the oldest of the three results.
  await runSearch(p, 'subject:"Q3 report: draft for review"');
  await p.getByTestId("message-row").last().click();
  const similar = p.getByTestId("similar-messages");
  await similar.getByTestId("similar-item").first().waitFor();
  await similar.evaluate((el) => el.scrollIntoView({ block: "end" }));
  await p.mouse.move(440, 600);
  await shot(p, "similar-messages.png");
  await p.keyboard.press("Escape");
  await p.getByTestId("message-view").waitFor({ state: "detached" });

  // A dynamic folder saved from a search.
  await runSearch(p, 'label:"Projects/Atlas" has:attachment');
  await p.getByTestId("save-to-folder").click();
  await p.getByRole("menuitem", { name: "Save search as dynamic folder…" }).click();
  const nameDialog = p.getByTestId("name-dialog");
  await nameDialog.getByTestId("name-input").fill("Atlas files");
  await nameDialog.getByTestId("name-submit").click();
  await nameDialog.waitFor({ state: "detached" });
  const folder = p.locator('[data-testid="sidebar-folder"][data-name="Atlas files"]');
  await folder.waitFor();
  const toast = p.getByTestId("toast");
  await toast.locator("button.icon-btn").click();
  await toast.waitFor({ state: "detached" });
  await runSearch(p, "");

  // Sidebar alone, with the refresh button shown on the hovered dynamic folder row.
  await folder.hover();
  await folder.locator("xpath=..").getByTestId("folder-refresh").waitFor();
  await shot(p, "dynamic-folder-row.png", { element: p.locator("nav.sidebar") });

  // Folder context menu with the export entries.
  await folder.click({ button: "right" });
  const menu = p.getByTestId("context-menu");
  await menu.getByRole("menuitem", { name: "Export as .mbox…" }).waitFor();
  await shot(p, "folder-context-menu.png");
  await p.keyboard.press("Escape");
  await menu.waitFor({ state: "detached" });

  // Edit query dialog with the live count.
  await folder.click({ button: "right" });
  await menu.getByRole("menuitem", { name: "Edit query…" }).click();
  const queryDialog = p.getByTestId("query-dialog");
  const queryCount = queryDialog.getByTestId("query-count");
  await p.waitForFunction(() => {
    const el = document.querySelector('[data-testid="query-dialog"] [data-testid="query-count"]');
    return el && / now\.$/.test(el.textContent || "");
  });
  const before = await queryCount.textContent();
  // A narrower query: the count below the field follows it.
  await queryDialog.getByTestId("query-input").fill('label:"Projects/Atlas" from:olivia');
  await p.waitForFunction((old) => {
    const el = document.querySelector('[data-testid="query-dialog"] [data-testid="query-count"]');
    return el && / now\.$/.test(el.textContent || "") && el.textContent !== old;
  }, before);
  // show the start of the query rather than its end
  await queryDialog.getByTestId("query-input").evaluate((el) => {
    el.setSelectionRange(0, 0);
    el.scrollLeft = 0;
  });
  await shot(p, "edit-query-dialog.png");
  await p.keyboard.press("Escape");
  await queryDialog.waitFor({ state: "detached" });

  // Two selected messages and the Export selected messages submenu.
  await p.getByTestId("message-row").nth(0).click();
  await p.getByTestId("message-row").nth(1).click({ modifiers: ["Shift"] });
  await p.getByTestId("message-row").nth(0).click({ button: "right" });
  await menu.getByRole("menuitem", { name: "Export selected messages" }).click();
  await menu.getByRole("menuitem", { name: "As a zip of .eml…" }).waitFor();
  await shot(p, "export-selection-menu.png");
  await context.close();
}

async function captureReadme(browser) {
  fs.mkdirSync(out, { recursive: true });

  // 1. Inbox with a message open (light).
  let { context, p } = await page(browser, "light");
  await p.getByTestId("message-row").nth(2).click();
  await p.getByTestId("message-view").waitFor();
  await p.waitForTimeout(400);
  await p.screenshot({ path: path.join(out, "main.png") });

  // 2. Search with operators and highlighted results.
  await p.getByTestId("search-input").fill("from:olivia mockups has:attachment");
  await p.getByTestId("search-input").press("Enter");
  await p.getByTestId("result-count").waitFor();
  await p.waitForTimeout(400);
  await p.getByTestId("message-row").first().click();
  await p.waitForTimeout(400);
  await p.screenshot({ path: path.join(out, "search.png") });

  // 3. Context menu with the Tags submenu, tags and folders in the sidebar.
  await p.getByTestId("search-input").fill("");
  await p.getByTestId("search-input").press("Enter");
  await p.waitForTimeout(400);
  await p.getByTestId("message-row").nth(1).click({ button: "right" });
  await p.getByTestId("menu-tags").click();
  await p.waitForTimeout(300);
  await p.screenshot({ path: path.join(out, "tags-folders.png") });
  await context.close();

  // 4. Dark theme.
  ({ context, p } = await page(browser, "dark"));
  await p.getByTestId("message-row").nth(4).click();
  await p.getByTestId("message-view").waitFor();
  await p.waitForTimeout(400);
  await p.screenshot({ path: path.join(out, "dark.png") });
  await context.close();
  console.log(`Screenshots written to ${out}`);
}

(async () => {
  const browser = await chromium.launch();
  if (mode === "docs") await captureDocs(browser);
  else await captureReadme(browser);
  await browser.close();
})().catch((err) => {
  console.error(err);
  process.exit(1);
});
