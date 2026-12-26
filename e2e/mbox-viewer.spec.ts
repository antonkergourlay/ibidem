import { test as base, expect, type Page } from "@playwright/test";

// E2E of the frontend in mock mode (outside Tauri): "All mail" mailbox (45 messages).
// Every test also checks that no console error / page exception was emitted.
// Project chromium-en (en-US) runs every test except the French smoke tests tagged @fr, which run
// in project chromium-fr (fr-FR).

const test = base.extend<{ consoleErrors: string[] }>({
  consoleErrors: [
    async ({ page }, use) => {
      const errors: string[] = [];
      page.on("console", (msg) => {
        if (msg.type() === "error") errors.push(`console.error: ${msg.text()}`);
      });
      page.on("pageerror", (err) => errors.push(`pageerror: ${err.message}`));
      await use(errors);
      expect(errors, "no console error expected").toEqual([]);
    },
    { auto: true },
  ],
});

const TOTAL = 45;

async function gotoApp(page: Page) {
  await page.goto("/");
  await expect(page.getByTestId("result-count")).toHaveText(/^45 messages$/);
}

async function search(page: Page, query: string) {
  const input = page.getByTestId("search-input");
  await input.fill(query);
  await input.press("Enter");
}

function rows(page: Page) {
  return page.getByTestId("message-row");
}

test.describe("Initial load", () => {
  test("shows the mailbox, the labels with counters and 45 messages", async ({ page }) => {
    await gotoApp(page);

    const mailbox = page.getByTestId("sidebar-mailbox");
    await expect(mailbox).toHaveCount(1);
    await expect(mailbox).toContainText("All mail");
    await expect(mailbox).toContainText(`${TOTAL} messages`);
    await expect(mailbox).toHaveAttribute("aria-current", "true");

    const sidebar = page.getByRole("navigation", { name: "Mailboxes" }).or(page.locator("nav.sidebar"));
    await expect(sidebar.getByRole("heading", { name: "Labels" })).toBeVisible();
    const invoices = page.locator(".lb-item", { hasText: "Invoices" });
    await expect(invoices.locator(".lb-name")).toHaveText("Invoices");
    await expect(invoices.locator(".lb-count")).toHaveText("5");
    await expect(page.locator(".lb-item", { hasText: "Family" }).locator(".lb-count")).toHaveText(/^\d+$/);
    expect(await page.locator(".lb-item").count()).toBeGreaterThan(5);

    await expect(rows(page).first()).toBeVisible();
    expect(await rows(page).count()).toBeGreaterThan(5);
    await expect(page.getByTestId("reader-empty")).toBeVisible();
  });
});

test.describe("Search", () => {
  test("from:sophie cornwall has:attachment → 1 result highlighted in the subject", async ({ page }) => {
    await gotoApp(page);
    await search(page, "from:sophie cornwall has:attachment");
    await expect(page.getByTestId("result-count")).toHaveText("1 result");
    await expect(rows(page)).toHaveCount(1);
    const subject = rows(page).first().locator(".row-subject");
    await expect(subject).toContainText("Re: Weekend in Cornwall");
    await expect(subject.locator("mark")).toHaveText(/^cornwall$/i);
  });

  test("ignores case (SOPHIE CORNWALL) and accents (RESUME finds résumé)", async ({ page }) => {
    await gotoApp(page);
    await search(page, "from:SOPHIE CORNWALL has:attachment");
    await expect(page.getByTestId("result-count")).toHaveText("1 result");

    await search(page, "résumé");
    await expect(page.getByTestId("result-count")).toHaveText(/^\d+ results$/);
    const accented = (await page.getByTestId("result-count").innerText()).trim();
    expect(parseInt(accented, 10)).toBeGreaterThan(1);
    await search(page, "RESUME");
    await expect(page.getByTestId("result-count")).toHaveText(accented);
  });

  test("-from:sophie excludes Sophie's messages", async ({ page }) => {
    await gotoApp(page);
    await search(page, "from:sophie");
    await expect(page.getByTestId("result-count")).toHaveText(/^\d+ results?$/);
    const fromSophie = parseInt((await page.getByTestId("result-count").innerText()).trim(), 10);
    expect(fromSophie).toBeGreaterThan(0);

    await search(page, "-from:sophie");
    await expect(page.getByTestId("result-count")).toHaveText(`${TOTAL - fromSophie} results`);
    await expect(rows(page).locator(".row-from").filter({ hasText: /^Sophie Laurent$/ })).toHaveCount(0);
  });

  test('exact phrase "soccer game"', async ({ page }) => {
    await gotoApp(page);
    await search(page, '"soccer game"');
    await expect(page.getByTestId("result-count")).toHaveText("2 results");
    await expect(rows(page)).toHaveCount(2);
    for (const row of await rows(page).all()) {
      await expect(row.locator(".row-subject")).toContainText(/Soccer game on Sunday/);
    }
  });

  test("clicking the Invoices label fills the query; an empty query restores the list", async ({ page }) => {
    await gotoApp(page);
    const invoices = page.locator(".lb-item", { hasText: "Invoices" });
    await invoices.click();
    await expect(page.getByTestId("search-input")).toHaveValue("label:Invoices");
    await expect(page.getByTestId("result-count")).toHaveText("5 results");
    await expect(invoices).toHaveAttribute("aria-pressed", "true");

    await search(page, "");
    await expect(page.getByTestId("result-count")).toHaveText(`${TOTAL} messages`);
    await expect(invoices).toHaveAttribute("aria-pressed", "false");
  });

  test("a plain label click replaces the query; clicking the active label clears it", async ({ page }) => {
    await gotoApp(page);
    const invoices = page.locator('[data-testid="sidebar-label"][data-label="Invoices"]');
    const inbox = page.locator('[data-testid="sidebar-label"][data-label="Inbox"]');
    await search(page, "atlas");
    await invoices.click();
    await expect(page.getByTestId("search-input")).toHaveValue("label:Invoices");
    await expect(page.getByTestId("result-count")).toHaveText("5 results");

    await inbox.click();
    await expect(page.getByTestId("search-input")).toHaveValue("label:Inbox");
    await expect(inbox).toHaveAttribute("aria-pressed", "true");
    await expect(invoices).toHaveAttribute("aria-pressed", "false");

    await inbox.click();
    await expect(page.getByTestId("search-input")).toHaveValue("");
    await expect(page.getByTestId("result-count")).toHaveText(`${TOTAL} messages`);
    await expect(inbox).toHaveAttribute("aria-pressed", "false");
  });

  test("Cmd/Ctrl+click and Shift+click combine labels (AND) and toggle them", async ({ page }) => {
    await gotoApp(page);
    const invoices = page.locator('[data-testid="sidebar-label"][data-label="Invoices"]');
    const inbox = page.locator('[data-testid="sidebar-label"][data-label="Inbox"]');
    await invoices.click();
    await expect(page.getByTestId("result-count")).toHaveText("5 results");

    await inbox.click({ modifiers: ["ControlOrMeta"] });
    await expect(page.getByTestId("search-input")).toHaveValue("label:Invoices label:Inbox");
    await expect(invoices).toHaveAttribute("aria-pressed", "true");
    await expect(inbox).toHaveAttribute("aria-pressed", "true");
    await expect(page.getByTestId("result-count")).toHaveText(/results?$/);

    await invoices.click({ modifiers: ["Shift"] });
    await expect(page.getByTestId("search-input")).toHaveValue("label:Inbox");
    await expect(invoices).toHaveAttribute("aria-pressed", "false");

    // keyboard: Enter with the modifier held combines too
    await invoices.focus();
    await page.keyboard.press("ControlOrMeta+Enter");
    await expect(page.getByTestId("search-input")).toHaveValue("label:Inbox label:Invoices");
  });

  test("the Clear search button restores the full list", async ({ page }) => {
    await gotoApp(page);
    await search(page, '"soccer game"');
    await expect(page.getByTestId("result-count")).toHaveText("2 results");
    await page.getByRole("button", { name: "Clear search" }).click();
    await expect(page.getByTestId("search-input")).toHaveValue("");
    await expect(page.getByTestId("result-count")).toHaveText(`${TOTAL} messages`);
  });

  test("no results shows the empty state", async ({ page }) => {
    await gotoApp(page);
    await search(page, "zzzqqqxxxnonexistent");
    await expect(page.getByTestId("result-count")).toHaveText("0 results");
    await expect(page.getByTestId("empty-results")).toBeVisible();
  });
});

test.describe("Reading a message", () => {
  test("headers, attachments and conversation thread", async ({ page }) => {
    await gotoApp(page);
    await search(page, "from:sophie cornwall has:attachment");
    await expect(page.getByTestId("result-count")).toHaveText("1 result");
    await rows(page).first().click();

    const view = page.getByTestId("message-view");
    await expect(view).toBeVisible();
    await expect(view.getByRole("heading", { level: 1 })).toContainText("Re: Weekend in Cornwall");
    const from = view.locator(".msg-field", { has: page.locator("dt", { hasText: /^From$/ }) });
    await expect(from.locator("dd")).toContainText("Sophie Laurent");
    await expect(from.locator("dd")).toContainText("sophie.laurent@gmail.com");
    await expect(view.locator(".msg-field", { has: page.locator("dt", { hasText: /^To$/ }) })).toBeVisible();
    await expect(view.locator(".msg-field", { has: page.locator("dt", { hasText: /^Date$/ }) }).locator("dd")).not.toBeEmpty();

    const atts = view.getByTestId("attachment");
    await expect(atts).toHaveCount(2);
    await expect(atts.nth(0)).toContainText("IMG_2041.jpg");
    await expect(atts.nth(1)).toContainText("IMG_2042.jpg");
    await expect(view.getByRole("heading", { name: "2 attachments" })).toBeVisible();

    const thread = view.getByRole("region", { name: "Conversation (4 messages)" });
    await expect(thread).toBeVisible();
    await expect(thread.getByRole("button")).toHaveCount(4);
    await expect(thread.locator('[aria-current="true"]')).toHaveCount(1);

    // Click on the first message of the thread → opens the original message.
    await thread.getByRole("button").first().click();
    await expect(view.getByRole("heading", { level: 1 })).toHaveText(/^Weekend in Cornwall/);
    await expect(view.getByTestId("attachment")).toHaveCount(0);
  });

  test("previous/next navigation and closing with Esc", async ({ page }) => {
    await gotoApp(page);
    await rows(page).nth(0).click();
    const view = page.getByTestId("message-view");
    const subject = view.getByRole("heading", { level: 1 });
    await expect(subject).toBeVisible();
    const first = await subject.innerText();

    const prev = view.getByRole("button", { name: "Previous message (k)" });
    const next = view.getByRole("button", { name: "Next message (j)" });
    await expect(prev).toBeDisabled();
    await next.click();
    await expect(subject).not.toHaveText(first);
    const second = await subject.innerText();
    await expect(rows(page).nth(1)).toHaveAttribute("aria-selected", "true");
    await expect(rows(page).nth(1)).toContainText(second.replace(/\s+$/, "").slice(0, 10));

    await prev.click();
    await expect(subject).toHaveText(first);
    await expect(rows(page).nth(0)).toHaveAttribute("aria-selected", "true");

    await page.keyboard.press("Escape");
    await expect(page.getByTestId("message-view")).toHaveCount(0);
    await expect(page.getByTestId("reader-empty")).toBeVisible();
  });

  test("shows the message source", async ({ page }) => {
    await gotoApp(page);
    await rows(page).first().click();
    const view = page.getByTestId("message-view");
    await view.getByTestId("toggle-details").click();
    await view.getByTestId("toggle-source").click();
    await expect(view.getByTestId("message-source")).toContainText("Message-ID:");
    await view.getByTestId("toggle-source").click();
    await expect(view.getByTestId("message-source")).toHaveCount(0);
  });
});

test.describe("Keyboard", () => {
  test("/ focuses the search; ↓/Enter opens a message; Esc closes", async ({ page }) => {
    await gotoApp(page);
    // Reading pane hidden: selecting does not open the message automatically.
    await page.getByTestId("toggle-reader").click();
    await expect(page.getByTestId("reader-empty")).toHaveCount(0);

    await page.keyboard.press("/");
    await expect(page.getByTestId("search-input")).toBeFocused();
    await page.keyboard.press("Escape"); // closes the suggestions
    await page.keyboard.press("Escape"); // leaves the field
    await expect(page.getByTestId("search-input")).not.toBeFocused();

    await page.keyboard.press("ArrowDown");
    await expect(rows(page).nth(0)).toHaveAttribute("aria-selected", "true");
    await page.keyboard.press("ArrowDown");
    await expect(rows(page).nth(1)).toHaveAttribute("aria-selected", "true");
    await expect(page.getByTestId("message-view")).toHaveCount(0);

    const subject = (await rows(page).nth(1).locator(".row-subject").innerText()).trim();
    await page.keyboard.press("Enter");
    const view = page.getByTestId("message-view");
    await expect(view).toBeVisible();
    await expect(view.getByRole("heading", { level: 1 })).toHaveText(subject);
    await expect(page.getByTestId("message-list")).toHaveCount(0);

    await page.keyboard.press("Escape");
    await expect(page.getByTestId("message-view")).toHaveCount(0);
    await expect(page.getByTestId("message-list")).toBeVisible();
  });

  test("ArrowDown with the reading pane opens the selected message", async ({ page }) => {
    await gotoApp(page);
    await page.keyboard.press("ArrowDown");
    await expect(rows(page).nth(0)).toHaveAttribute("aria-selected", "true");
    await expect(page.getByTestId("message-view")).toBeVisible();
    await page.keyboard.press("j");
    await expect(rows(page).nth(1)).toHaveAttribute("aria-selected", "true");
    await page.keyboard.press("k");
    await expect(rows(page).nth(0)).toHaveAttribute("aria-selected", "true");
  });
});

test.describe("Advanced search", () => {
  test("the form builds the query and runs the search", async ({ page }) => {
    await gotoApp(page);
    await page.getByRole("button", { name: "Advanced search" }).click();
    const adv = page.getByTestId("advanced-search");
    await expect(adv).toBeVisible();
    await expect(adv.getByLabel("From", { exact: true })).toBeFocused();

    await adv.getByLabel("From", { exact: true }).fill("sophie");
    await adv.getByLabel("Has attachment").check();
    await expect(adv.getByTestId("advanced-query")).toHaveText("from:sophie has:attachment");

    await adv.getByRole("button", { name: "Search", exact: true }).click();
    await expect(adv).toHaveCount(0);
    await expect(page.getByTestId("search-input")).toHaveValue("from:sophie has:attachment");
    await expect(page.getByTestId("result-count")).toHaveText("1 result");
  });

  test("a subject with spaces is quoted; Esc closes the popover", async ({ page }) => {
    await gotoApp(page);
    await page.getByRole("button", { name: "Advanced search" }).click();
    const adv = page.getByTestId("advanced-search");
    await adv.getByLabel("Subject").fill("soccer game");
    await expect(adv.getByTestId("advanced-query")).toHaveText('subject:"soccer game"');
    await page.keyboard.press("Escape");
    await expect(adv).toHaveCount(0);
  });
});

test.describe("Sorting", () => {
  test("sorting changes the order of the list", async ({ page }) => {
    await gotoApp(page);
    const dates = async () =>
      Promise.all([0, 1, 2].map((i) => rows(page).nth(i).locator("time").getAttribute("datetime")));
    const firstId = await rows(page).first().getAttribute("data-id");
    const desc = await dates();
    expect(desc[0]! >= desc[1]! && desc[1]! >= desc[2]!).toBe(true);

    await page.getByTestId("sort-select").selectOption("date_asc");
    await expect(rows(page).first()).not.toHaveAttribute("data-id", firstId!);
    const asc = await dates();
    expect(asc[0]! <= asc[1]! && asc[1]! <= asc[2]!).toBe(true);
    await expect(page.getByTestId("result-count")).toHaveText(`${TOTAL} messages`);

    await page.getByTestId("sort-select").selectOption("date_desc");
    await expect(rows(page).first()).toHaveAttribute("data-id", firstId!);
  });

  test("sorting a search by relevance", async ({ page }) => {
    await gotoApp(page);
    await search(page, "cornwall");
    await expect(page.getByTestId("result-count")).toHaveText(/^\d+ results$/);
    await page.getByTestId("sort-select").selectOption("relevance");
    await expect(page.getByTestId("sort-select")).toHaveValue("relevance");
    await expect(rows(page).first().locator(".row-subject")).toContainText(/cornwall/i);
  });
});

test.describe("Help", () => {
  test("the help dialog opens (button and ?) and closes", async ({ page }) => {
    await gotoApp(page);
    await page.getByTestId("help-button").click();
    const dialog = page.getByRole("dialog", { name: "Search operators" });
    await expect(dialog).toBeVisible();
    await expect(dialog.getByRole("table")).toContainText("has:attachment");
    await page.keyboard.press("Escape");
    await expect(dialog).toHaveCount(0);

    await page.keyboard.press("?");
    await expect(dialog).toBeVisible();
    await dialog.getByRole("button", { name: "Close" }).click();
    await expect(dialog).toHaveCount(0);
  });
});

test.describe("Opening a second mailbox", () => {
  test("Open → simulated indexing, then ready in the sidebar", async ({ page }) => {
    await gotoApp(page);
    await page.getByTestId("open-button").click();

    const mailboxes = page.getByTestId("sidebar-mailbox");
    await expect(mailboxes).toHaveCount(2);
    const archive = mailboxes.filter({ hasText: "Projects 2019" });
    await expect(archive).toHaveAttribute("data-status", "indexing");
    await expect(archive.getByRole("progressbar")).toBeVisible();
    await expect(archive).toHaveAttribute("aria-current", "true");
    await expect(page.getByTestId("indexing-panel")).toBeVisible();

    await expect(archive).toHaveAttribute("data-status", "ready", { timeout: 10_000 });
    await expect(archive).toContainText("18 messages");
    await expect(page.getByTestId("result-count")).toHaveText("18 messages");
    await expect(page.getByTestId("toast").filter({ hasText: "Projects 2019" })).toBeVisible();

    // Back to the first mailbox.
    await mailboxes.filter({ hasText: "All mail" }).click();
    await expect(page.getByTestId("result-count")).toHaveText(`${TOTAL} messages`);
  });
});

test.describe("Mail sources (v0.5)", () => {
  test("Welcome: open a folder of .eml files, imported then searchable", async ({ page }) => {
    await page.goto("/?mock=empty");
    await expect(page.getByTestId("welcome")).toBeVisible();
    await page.getByTestId("welcome-open-folder").click();

    const mailbox = page.getByTestId("sidebar-mailbox");
    await expect(mailbox).toHaveCount(1);
    await expect(mailbox).toContainText("Exported messages");
    await expect(mailbox).toHaveAttribute("data-kind", "folder");
    await expect(mailbox).toHaveAttribute("title", "Imported from /Users/emma/Documents/Exported messages");
    await expect(mailbox.locator("[data-icon=folder]")).toBeVisible();
    await expect(mailbox).toHaveAttribute("data-status", "ready", { timeout: 10_000 });
    await expect(mailbox).toContainText("Imported from a folder");
    await expect(page.getByTestId("result-count")).toHaveText("6 messages");

    await search(page, "lease");
    await expect(rows(page)).toHaveCount(2);
  });

  test("toolbar: the Open menu offers files or a folder", async ({ page }) => {
    await gotoApp(page);
    await page.getByTestId("open-menu-button").click();
    const menu = page.getByTestId("open-menu");
    await expect(menu.getByRole("menuitem", { name: "Open mbox, eml, zip or gz files" })).toBeVisible();
    await menu.getByRole("menuitem", { name: "Open a folder of .eml files" }).click();
    await expect(menu).toHaveCount(0);
    const folder = page.getByTestId("sidebar-mailbox").filter({ hasText: "Exported messages" });
    await expect(folder).toHaveAttribute("data-kind", "folder");
    await expect(folder).toHaveAttribute("aria-current", "true");
    await expect(page.getByTestId("sidebar-mailbox").filter({ hasText: "All mail" })).toHaveAttribute("data-kind", "mbox");
  });

  test("several .eml files opened together make one mailbox named after their folder", async ({ page }) => {
    await gotoApp(page);
    const before = await page.getByTestId("sidebar-mailbox").count();
    // same path as a drop or the system's open-files event
    await page.evaluate(() =>
      (window as unknown as { __mboxMock: { openFiles(paths: string[]): void } }).__mboxMock.openFiles([
        "/Users/emma/Desktop/Trip/a.eml",
        "/Users/emma/Desktop/Trip/day 2/b.eml",
      ]),
    );
    await expect(page.getByTestId("sidebar-mailbox")).toHaveCount(before + 1);
    const trip = page.getByTestId("sidebar-mailbox").filter({ hasText: "Trip" });
    await expect(trip).toHaveAttribute("data-kind", "folder");
    // a selection is told apart from the whole folder, which has the same name
    await expect(trip.locator(".mb-name")).toHaveText("Trip (2 files)");
    await expect(trip).toHaveAttribute("title", "Imported from /Users/emma/Desktop/Trip");
    await expect(trip).toHaveAttribute("data-status", "ready", { timeout: 10_000 });
  });
});

test.describe("Archives, compressed files and Maildir (v0.8)", () => {
  async function openFiles(page: Page, paths: string[]) {
    await page.evaluate(
      (list) => (window as unknown as { __mboxMock: { openFiles(paths: string[]): void } }).__mboxMock.openFiles(list),
      paths,
    );
  }

  test("a Takeout zip dropped on the window: one mailbox per entry, each extracted in its indexing job", async ({ page }) => {
    await page.goto("/?mock=empty");
    await expect(page.getByTestId("welcome")).toBeVisible();
    // drop of a file named Takeout.zip (the mock builds its path from the name)
    await page.evaluate(() => {
      const data = new DataTransfer();
      data.items.add(new File(["PK"], "Takeout.zip", { type: "application/zip" }));
      window.dispatchEvent(new DragEvent("drop", { dataTransfer: data, bubbles: true, cancelable: true }));
    });
    const mailboxes = page.getByTestId("sidebar-mailbox");
    await expect(mailboxes).toHaveCount(2);
    // the extraction is the first phase of the indexing panel
    await expect(page.getByTestId("indexing-panel").locator(".mbstate-phase")).toHaveText("Extracting the compressed file");
    await expect(mailboxes.locator(".mb-name")).toHaveText(["Takeout: Inbox", "Takeout: Sent"]);
    for (const [m, entry] of (await mailboxes.all()).map((m, i) => [m, ["Inbox", "Sent"][i]] as const)) {
      await expect(m).toHaveAttribute("data-kind", "archive_zip");
      await expect(m).toHaveAttribute("title", `Extracted from Takeout/Mail/${entry}.mbox in the zip archive /Users/emma/Desktop/Takeout.zip`);
      await expect(m.locator("[data-icon=archive]")).toBeVisible();
    }
    const sent = mailboxes.filter({ hasText: "Takeout: Sent" });
    await expect(sent).toHaveAttribute("aria-current", "true");
    await expect(sent).toHaveAttribute("data-status", "ready", { timeout: 10_000 });
    await expect(sent).toContainText("Extracted from a zip archive");
    await expect(page.getByTestId("result-count")).toHaveText("6 messages");
    await mailboxes.filter({ hasText: "Takeout: Inbox" }).click();
    await expect(page.getByTestId("result-count")).toHaveText("18 messages", { timeout: 10_000 });
  });

  test("the parts of a split export opened together make one mailbox; one part alone carries a warning", async ({ page }) => {
    await page.goto("/?mock=empty");
    await expect(page.getByTestId("welcome")).toBeVisible();
    const parts = ["/Users/emma/Downloads/takeout-20261130T091500Z-001.zip", "/Users/emma/Downloads/takeout-20261130T091500Z-002.zip"];
    await openFiles(page, parts);
    const mailboxes = page.getByTestId("sidebar-mailbox");
    await expect(mailboxes).toHaveCount(1);
    await expect(mailboxes.locator(".mb-name")).toHaveText("All mail Including Spam and Trash");
    await expect(mailboxes).toHaveAttribute(
      "title",
      `Joined from the 2 parts of a split export, the first one being Takeout/Mail/All mail Including Spam and Trash-001.mbox in the zip archive ${parts[0]}`,
    );
    await expect(page.getByTestId("mailbox-warning-badge")).toHaveCount(0);
    await expect(mailboxes).toHaveAttribute("data-status", "ready", { timeout: 10_000 });
    await expect(page.getByTestId("result-count")).toHaveText("45 messages");
    await expect(page.getByTestId("mailbox-warnings")).toHaveCount(0);

    await openFiles(page, [parts[1] ?? ""]);
    const part = mailboxes.filter({ hasText: "All mail Including Spam and Trash-002" });
    await expect(part).toHaveAttribute("aria-current", "true");
    const text = "This mailbox is part 2 of a Google Takeout export split into several zip files. Open all the zip files together to see every message.";
    await expect(part.getByTestId("mailbox-warning-badge")).toHaveAttribute("title", text);
    await expect(page.getByTestId("mailbox-warnings")).toHaveText(text);
    await expect(part).toHaveAttribute("data-status", "ready", { timeout: 10_000 });
    await expect(page.getByTestId("mailbox-warnings")).toHaveText(text);
  });

  test("a Maildir folder opens with its subfolders as labels", async ({ page }) => {
    await gotoApp(page);
    await openFiles(page, ["/Users/emma/Mail/Maildir"]);
    const maildir = page.getByTestId("sidebar-mailbox").filter({ hasText: "Maildir" });
    await expect(maildir).toHaveAttribute("data-kind", "maildir");
    await expect(maildir).toHaveAttribute("title", "Maildir folder imported from /Users/emma/Mail/Maildir");
    await expect(maildir.locator("[data-icon=maildir]")).toBeVisible();
    await expect(maildir).toHaveAttribute("data-status", "ready", { timeout: 10_000 });
    await expect(maildir).toContainText("Imported from a Maildir folder");
    await expect(page.getByTestId("result-count")).toHaveText("6 messages");
    const labels = page.getByTestId("sidebar-label");
    await expect(labels.filter({ hasText: "Inbox" })).toBeVisible();
    await expect(labels.filter({ hasText: "Sent" })).toBeVisible();
    const archive = page.locator('[data-testid=sidebar-label][data-label="Archive/2020"]');
    await expect(archive).toBeVisible();
    await archive.click();
    await expect(page.getByTestId("search-input")).toHaveValue("label:Archive/2020");
    await expect(rows(page)).toHaveCount(3);
  });

  test("a .mbox.gz file opens like an mbox file once extracted", async ({ page }) => {
    await gotoApp(page);
    await openFiles(page, ["/Users/emma/Archives/Old mail.mbox.gz"]);
    const gz = page.getByTestId("sidebar-mailbox").filter({ hasText: "Old mail" });
    await expect(gz).toHaveAttribute("data-kind", "gzip");
    await expect(page.getByTestId("indexing-panel").locator(".mbstate-phase")).toHaveText("Extracting the compressed file");
    await expect(gz).toHaveAttribute("title", "Extracted from the compressed file /Users/emma/Archives/Old mail.mbox.gz");
    await expect(gz.locator("[data-icon=compressed]")).toBeVisible();
    await expect(gz).toHaveAttribute("data-status", "ready", { timeout: 10_000 });
    await expect(gz).toContainText("Extracted from a .gz file");
    await expect(page.getByTestId("result-count")).toHaveText("18 messages");
  });
});

test.describe("Dark theme", () => {
  test.use({ colorScheme: "dark" });

  test("dark rendering without console errors", async ({ page }) => {
    await gotoApp(page);
    expect(await page.evaluate(() => matchMedia("(prefers-color-scheme: dark)").matches)).toBe(true);
    const bg = await page.evaluate(() => {
      const el = document.querySelector(".app") ?? document.body;
      const pick = (e: Element | null): string => {
        while (e) {
          const c = getComputedStyle(e).backgroundColor;
          if (c && c !== "rgba(0, 0, 0, 0)" && c !== "transparent") return c;
          e = e.parentElement;
        }
        return getComputedStyle(document.documentElement).backgroundColor;
      };
      return pick(el);
    });
    const [r, g, b] = (bg.match(/[\d.]+/g) ?? []).map(Number);
    const luminance = 0.2126 * r! + 0.7152 * g! + 0.0722 * b!;
    expect(luminance, `dark background expected, got ${bg}`).toBeLessThan(80);

    await rows(page).first().click();
    await expect(page.getByTestId("message-view")).toBeVisible();
    await page.getByTestId("help-button").click();
    await expect(page.getByTestId("help-dialog")).toBeVisible();
    await page.screenshot({ path: test.info().outputPath("dark.png") });
  });
});

test.describe("French smoke @fr", () => {
  test("French UI: loading, search, reading, help @fr", async ({ page }) => {
    await page.goto("/");
    await expect(page.getByTestId("result-count")).toHaveText(`${TOTAL} messages`);
    await expect(page.getByRole("heading", { name: "Libellés" })).toBeVisible();
    await expect(page.getByTestId("sort-select").locator("option:checked")).toHaveText("Plus récents");

    await search(page, "from:sophie cornwall has:attachment");
    await expect(page.getByTestId("result-count")).toHaveText("1 résultat");
    await rows(page).first().click();
    const view = page.getByTestId("message-view");
    await expect(view.getByRole("region", { name: "Conversation (4 messages)" })).toBeVisible();
    await expect(view.getByRole("heading", { name: "2 pièces jointes" })).toBeVisible();

    await page.getByTestId("help-button").click();
    await expect(page.getByRole("dialog", { name: "Opérateurs de recherche" })).toBeVisible();
  });

  test("French UI: folders, tag deletion and translated backend errors @fr", async ({ page }) => {
    await page.goto("/");
    await expect(page.getByTestId("result-count")).toHaveText(`${TOTAL} messages`);
    const trips = page.locator('[data-testid="sidebar-folder"][data-name="Trips"]');
    await trips.click();
    await expect(page.getByTestId("result-count")).toHaveText("4 résultats");

    // English backend message, shown translated in the French interface
    await page.getByTestId("new-tag").click();
    await page.getByTestId("tag-name-input").fill("client atlas");
    await page.getByTestId("tag-name-input").press("Enter");
    await expect(page.getByRole("alert")).toContainText("Un tag nommé « client atlas » existe déjà");
    await page.getByTestId("tag-name-input").press("Escape");

    const atlas = page.locator('[data-testid="sidebar-tag"][data-name="Client Atlas"]');
    await atlas.click({ button: "right" });
    await page.getByTestId("context-menu").getByRole("menuitem", { name: "Supprimer…" }).click();
    const confirm = page.getByTestId("confirm-dialog");
    await expect(confirm).toContainText("Supprimer le tag « Client Atlas » ?");
    await confirm.getByTestId("confirm-delete").click();
    await expect(page.getByTestId("toast").filter({ hasText: "Tag « Client Atlas » supprimé" })).toBeVisible();
  });
});

test.describe("Annotations: tags and folders", () => {
  function sidebarTag(page: Page, name: string) {
    return page.locator(`[data-testid="sidebar-tag"][data-name="${name}"]`);
  }
  function sidebarFolder(page: Page, name: string) {
    return page.locator(`[data-testid="sidebar-folder"][data-name="${name}"]`);
  }

  test("create a tag, apply it with a right click, find it through the sidebar and through tag:", async ({ page }) => {
    await gotoApp(page);
    await expect(page.getByTestId("sidebar-tags")).toBeVisible();

    await page.getByTestId("new-tag").click();
    await page.getByTestId("tag-name-input").fill("Proofread");
    await page.getByTestId("tag-form").getByTestId("color-teal").click();
    await page.getByTestId("tag-name-input").press("Enter");
    await expect(sidebarTag(page, "Proofread")).toContainText("0");

    const subject = (await rows(page).nth(2).locator(".row-subject").innerText()).trim();
    await rows(page).nth(2).click({ button: "right" });
    const menu = page.getByTestId("context-menu");
    await menu.getByRole("menuitem", { name: "Tags" }).click();
    await menu.getByRole("menuitemcheckbox", { name: "Proofread" }).click();
    await expect(menu.getByRole("menuitemcheckbox", { name: "Proofread" })).toHaveAttribute("aria-checked", "true");
    // Esc first closes the submenu, then the menu (like a native menu)
    await page.keyboard.press("Escape");
    await expect(menu.getByRole("menuitemcheckbox", { name: "Proofread" })).toHaveCount(0);
    await page.keyboard.press("Escape");
    await expect(menu).toHaveCount(0);
    await expect(rows(page).nth(2).getByTestId("row-tags")).toHaveAttribute("title", /Proofread/);
    await expect(sidebarTag(page, "Proofread")).toContainText("1");

    await sidebarTag(page, "Proofread").click();
    await expect(page.getByTestId("search-input")).toHaveValue('tag:"Proofread"');
    await expect(page.getByTestId("result-count")).toHaveText("1 result");
    await expect(rows(page).first().locator(".row-subject")).toHaveText(subject);

    await search(page, "tag:proofread");
    await expect(page.getByTestId("result-count")).toHaveText("1 result");
    await search(page, "-tag:proofread");
    await expect(page.getByTestId("result-count")).toHaveText(`${TOTAL - 1} results`);
  });

  test("create a folder from a search, then drag a message into it", async ({ page }) => {
    await gotoApp(page);
    await search(page, "label:Invoices");
    await expect(page.getByTestId("result-count")).toHaveText("5 results");

    await page.getByTestId("save-to-folder").click();
    await page.getByRole("menuitem", { name: "New folder…" }).click();
    const dialog = page.getByTestId("name-dialog");
    // single-term query: its label is suggested as the name
    await expect(dialog.getByTestId("name-input")).toHaveValue("Invoices");
    await expect(dialog).toContainText("All 5 results");
    await dialog.getByTestId("name-input").fill("Accounting");
    await dialog.getByTestId("name-submit").click();
    await expect(dialog).toHaveCount(0);
    await expect(sidebarFolder(page, "Accounting")).toContainText("5");

    // drag and drop (pointer events) of a message from outside the folder
    await search(page, "from:sophie cornwall has:attachment");
    await expect(page.getByTestId("result-count")).toHaveText("1 result");
    const row = rows(page).first();
    const from = await row.boundingBox();
    const to = await sidebarFolder(page, "Accounting").boundingBox();
    if (!from || !to) throw new Error("positions expected");
    await page.mouse.move(from.x + 80, from.y + 20);
    await page.mouse.down();
    await page.mouse.move(from.x + 60, from.y + 30, { steps: 3 });
    await page.mouse.move(to.x + 40, to.y + to.height / 2, { steps: 8 });
    await expect(page.getByTestId("drag-ghost")).toHaveText("1 message");
    await expect(sidebarFolder(page, "Accounting").locator("xpath=..")).toHaveClass(/is-drop-target/);
    await page.mouse.up();
    await expect(page.getByTestId("drag-ghost")).toHaveCount(0);
    await expect(page.getByTestId("toast").filter({ hasText: "1 message added to “Accounting”" })).toBeVisible();
    await expect(sidebarFolder(page, "Accounting")).toContainText("6");

    await sidebarFolder(page, "Accounting").click();
    await expect(page.getByTestId("search-input")).toHaveValue('folder:"Accounting"');
    await expect(page.getByTestId("result-count")).toHaveText("6 results");
  });

  test("rename a folder and delete a tag (with confirmation)", async ({ page }) => {
    await gotoApp(page);
    await sidebarFolder(page, "Trips").click();
    await expect(page.getByTestId("result-count")).toHaveText("4 results");

    await sidebarFolder(page, "Trips").click({ button: "right" });
    await page.getByTestId("context-menu").getByRole("menuitem", { name: "Rename" }).click();
    const input = page.getByTestId("folder-name-input");
    await expect(input).toHaveValue("Trips");
    await input.fill("Holidays");
    await input.press("Enter");
    await expect(sidebarFolder(page, "Holidays")).toBeVisible();
    await expect(sidebarFolder(page, "Trips")).toHaveCount(0);
    await expect(page.getByTestId("search-input")).toHaveValue('folder:"Holidays"');
    await expect(page.getByTestId("result-count")).toHaveText("4 results");

    await sidebarTag(page, "Client Atlas").click({ button: "right" });
    await page.getByTestId("context-menu").getByRole("menuitem", { name: "Delete…" }).click();
    const confirm = page.getByTestId("confirm-dialog");
    await expect(confirm).toContainText("Delete tag “Client Atlas”?");
    await confirm.getByRole("button", { name: "Cancel" }).click();
    await expect(sidebarTag(page, "Client Atlas")).toBeVisible();

    await sidebarTag(page, "Client Atlas").click({ button: "right" });
    await page.getByTestId("context-menu").getByRole("menuitem", { name: "Delete…" }).click();
    await confirm.getByTestId("confirm-delete").click();
    await expect(sidebarTag(page, "Client Atlas")).toHaveCount(0);
    await expect(page.getByTestId("toast").filter({ hasText: "Tag “Client Atlas” deleted" })).toBeVisible();
  });

  test("multiple selection, keyboard context menu; Esc closes the menu without closing the message", async ({ page }) => {
    await gotoApp(page);
    await rows(page).nth(0).click();
    await expect(page.getByTestId("message-view")).toBeVisible();
    await rows(page).nth(3).click({ modifiers: ["Shift"] });
    await expect(page.getByTestId("selection-count")).toHaveText("4 selected");

    await rows(page).nth(1).click({ button: "right" });
    const menu = page.getByRole("menu", { name: "Actions for 4 messages" });
    await expect(menu).toBeFocused();
    await page.keyboard.press("ArrowDown");
    await page.keyboard.press("ArrowRight");
    await expect(page.getByRole("menuitem", { name: "New tag…" })).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(page.getByRole("menuitem", { name: "New tag…" })).toHaveCount(0);
    await page.keyboard.press("Escape");
    await expect(page.getByTestId("context-menu")).toHaveCount(0);
    await expect(page.getByTestId("message-view")).toBeVisible();
    await expect(page.getByTestId("selection-count")).toHaveText("4 selected");

    await page.keyboard.press("Escape");
    await expect(page.getByTestId("selection-count")).toHaveCount(0);
    await expect(page.getByTestId("message-view")).toBeVisible();
  });

  test("tag view: suggested folder name accepted, tag removed from the keyboard (Shift+F10)", async ({ page }) => {
    await gotoApp(page);
    await sidebarTag(page, "To review").click();
    await expect(page.getByTestId("search-input")).toHaveValue('tag:"To review"');
    const count = await rows(page).count();
    expect(count).toBeGreaterThan(1);
    await expect(page.getByTestId("result-count")).toHaveText(`${count} results`);

    await page.getByTestId("save-to-folder").click();
    await page.getByRole("menuitem", { name: "New folder…" }).click();
    const dialog = page.getByTestId("name-dialog");
    await expect(dialog.getByTestId("name-input")).toHaveValue("To review");
    await dialog.getByTestId("name-submit").click();
    await expect(dialog).toHaveCount(0);
    await expect(sidebarFolder(page, "To review")).toContainText(String(count));

    // keyboard only: selection, row context menu, tag removal
    const list = page.getByTestId("message-list");
    await list.focus();
    await page.keyboard.press("j");
    const first = await rows(page).first().getAttribute("data-id");
    await page.keyboard.press("Shift+F10");
    const menu = page.getByRole("menu", { name: "Actions for 1 message" });
    await expect(menu).toBeVisible();
    await expect(menu).toBeFocused();
    await page.keyboard.press("ArrowDown"); // "Tags"
    await page.keyboard.press("ArrowRight");
    await expect(page.getByRole("menuitemcheckbox", { name: "Client Atlas" })).toBeFocused();
    await page.keyboard.press("ArrowDown");
    await expect(page.getByRole("menuitemcheckbox", { name: "To review" })).toBeFocused();
    await page.keyboard.press("Enter");
    await page.keyboard.press("Escape");
    await page.keyboard.press("Escape");
    await expect(page.getByTestId("context-menu")).toHaveCount(0);
    await expect(list).toBeFocused();
    // the removed row leaves the view, the counter follows the sidebar one
    await expect(page.getByTestId("result-count")).toHaveText(`${count - 1} results`);
    await expect(page.locator(`[data-testid="message-row"][data-id="${first}"]`)).toHaveCount(0);
    await expect(sidebarTag(page, "To review")).toContainText(String(count - 1));
  });

  test("\"New tag\" dialog: Tab stays inside the dialog, Esc closes it", async ({ page }) => {
    await gotoApp(page);
    await rows(page).nth(1).click({ button: "right" });
    const menu = page.getByTestId("context-menu");
    await menu.getByRole("menuitem", { name: "Tags" }).click();
    await menu.getByRole("menuitem", { name: "New tag…" }).click();
    const dialog = page.getByTestId("name-dialog");
    await expect(dialog.getByTestId("name-input")).toBeFocused();
    await page.keyboard.type("X");
    for (let i = 0; i < 6; i++) {
      await page.keyboard.press("Tab");
      expect(await page.evaluate(() => document.activeElement?.closest("[data-testid=name-dialog]") !== null)).toBe(true);
    }
    await page.keyboard.press("Shift+Tab");
    expect(await page.evaluate(() => document.activeElement?.closest("[data-testid=name-dialog]") !== null)).toBe(true);
    await page.keyboard.press("Escape");
    await expect(dialog).toHaveCount(0);
  });

  test("tags written by the MCP server appear when the window regains the focus", async ({ page }) => {
    await gotoApp(page);
    await rows(page).first().click();
    await expect(page.getByTestId("message-view")).toBeVisible();
    const id = Number(await rows(page).first().getAttribute("data-id"));
    // the agent creates a tag and applies it, in another process: the app is not told
    await page.evaluate(async (messageId) => {
      type View = { tags: Array<{ id: string; name: string }> };
      const api = (window as unknown as {
        __mboxMock: {
          api: {
            listMailboxes(): Promise<Array<{ id: string }>>;
            createTag(mailboxId: string, name: string, color: number): Promise<View>;
            setMessageTags(mailboxId: string, ids: number[], add: string[], remove: string[]): Promise<View>;
          };
        };
      }).__mboxMock.api;
      const [mailbox] = await api.listMailboxes();
      if (!mailbox) throw new Error("mailbox expected");
      const view = await api.createTag(mailbox.id, "FromAgent", 3);
      const tag = view.tags.find((x) => x.name === "FromAgent");
      if (!tag) throw new Error("tag expected");
      await api.setMessageTags(mailbox.id, [messageId], [tag.id], []);
    }, id);
    await expect(sidebarTag(page, "FromAgent")).toHaveCount(0);
    await page.evaluate(() => window.dispatchEvent(new Event("focus")));
    await expect(sidebarTag(page, "FromAgent")).toContainText("1");
    await expect(rows(page).first().getByTestId("row-tags")).toHaveAttribute("title", /FromAgent/);
    await expect(page.getByTestId("message-view").getByTestId("reader-tag").filter({ hasText: "FromAgent" })).toBeVisible();
  });

  test("copy an address from the reading pane", async ({ page, context }) => {
    await context.grantPermissions(["clipboard-read", "clipboard-write"]);
    await gotoApp(page);
    await search(page, "from:sophie cornwall has:attachment");
    await rows(page).first().click();
    const from = page.getByTestId("field-from");
    await from.locator(".addr").first().hover();
    await from.getByRole("button", { name: "Copy address sophie.laurent@gmail.com" }).click();
    await expect(page.getByTestId("toast").filter({ hasText: "Address copied" })).toContainText("sophie.laurent@gmail.com");
    expect(await page.evaluate(() => navigator.clipboard.readText())).toBe("sophie.laurent@gmail.com");
  });
});

test.describe("Settings: interface language", () => {
  test("switches to French at once, keeps it after a reload, then back to English", async ({ page }) => {
    await gotoApp(page);
    const sidebar = page.locator("nav.sidebar");
    await page.getByTestId("settings-button").click();
    const dialog = page.getByTestId("settings-dialog");
    await expect(dialog.getByRole("heading", { name: "Settings" })).toBeVisible();
    await expect(dialog.getByRole("radio", { name: "System default (English)" })).toBeChecked();

    await dialog.getByRole("radio", { name: "Français", exact: true }).check();
    await expect(dialog.getByRole("heading", { name: "Paramètres" })).toBeVisible();
    await expect(page.getByTestId("search-input")).toHaveAttribute("placeholder", "Rechercher dans les messages");
    await expect(sidebar.getByRole("heading", { name: "Boîtes mail" })).toBeVisible();
    await expect(sidebar.getByRole("heading", { name: "Libellés" })).toBeVisible();
    await expect(page.locator("html")).toHaveAttribute("lang", "fr");
    await page.keyboard.press("Escape");
    await expect(dialog).toBeHidden();
    await expect(page.getByTestId("settings-button")).toBeFocused();

    await page.reload();
    await expect(page.getByTestId("result-count")).toHaveText(`${TOTAL} messages`);
    await expect(page.getByTestId("search-input")).toHaveAttribute("placeholder", "Rechercher dans les messages");
    await expect(sidebar.getByRole("heading", { name: "Libellés" })).toBeVisible();
    await expect(page.getByTestId("settings-button")).toHaveAccessibleName("Paramètres");

    await page.getByTestId("settings-button").click();
    await expect(dialog.getByRole("radio", { name: "Français", exact: true })).toBeChecked();
    await dialog.getByRole("radio", { name: "English", exact: true }).check();
    await expect(page.getByTestId("search-input")).toHaveAttribute("placeholder", "Search mail");
    await expect(sidebar.getByRole("heading", { name: "Labels" })).toBeVisible();
    await expect(page.locator("html")).toHaveAttribute("lang", "en");
    await page.reload();
    await expect(page.getByTestId("search-input")).toHaveAttribute("placeholder", "Search mail");
  });

  test("French system: the system option names Français, English can be forced @fr", async ({ page }) => {
    await page.goto("/");
    await expect(page.getByTestId("result-count")).toHaveText(`${TOTAL} messages`);
    await page.getByTestId("settings-button").click();
    const dialog = page.getByRole("dialog", { name: "Paramètres" });
    await expect(dialog.getByRole("radio", { name: "Langue du système (Français)" })).toBeChecked();
    await dialog.getByRole("radio", { name: "English", exact: true }).check();
    await expect(page.getByRole("dialog", { name: "Settings" }).getByRole("radio", { name: "System default (Français)" })).toBeVisible();
    await expect(page.getByTestId("search-input")).toHaveAttribute("placeholder", "Search mail");
  });
});

test.describe("MCP server settings", () => {
  test("enable, share a mailbox, copy the Claude Desktop snippet, disable; re-enabling keeps the snippet", async ({ page, context }) => {
    await context.grantPermissions(["clipboard-read", "clipboard-write"]);
    await gotoApp(page);
    await page.getByTestId("settings-button").click();
    const dialog = page.getByTestId("settings-dialog");
    await dialog.getByRole("tab", { name: "MCP server" }).click();
    const section = dialog.getByTestId("mcp-section");
    const enable = section.getByRole("checkbox", { name: "Enable the MCP server" });
    const copyDesktop = section.getByRole("button", { name: "Copy for Claude Desktop" });

    await expect(enable).not.toBeChecked();
    // the snippet copy buttons sit in the collapsed "Other ways to connect" block
    await expect(copyDesktop).toHaveCount(0);
    await section.getByText("Other ways to connect").click();
    await expect(copyDesktop).toBeDisabled();
    await expect(section.getByTestId("mcp-token")).toHaveCount(0);

    await enable.check();
    await expect(copyDesktop).toBeEnabled();
    await expect(section.getByTestId("mcp-token")).toHaveText(/^[0-9a-f]{4}•+$/);
    await expect(section.getByTestId("mcp-executable")).toContainText("/Applications/Ibidem.app");

    await expect(section.getByTestId("mcp-no-mailbox")).toBeVisible();
    await section.getByRole("checkbox", { name: "All mail" }).check();
    await expect(section.getByTestId("mcp-no-mailbox")).toHaveCount(0);

    await copyDesktop.click();
    await expect(page.getByTestId("toast").filter({ hasText: "Configuration copied" })).toBeVisible();
    const first = await page.evaluate(() => navigator.clipboard.readText());
    const config = JSON.parse(first) as {
      mcpServers: { "mbox-viewer": { command: string; args: string[]; env: { MBOX_VIEWER_MCP_TOKEN: string } } };
    };
    const server = config.mcpServers["mbox-viewer"];
    expect(server.args).toEqual(["--mcp"]);
    const token = server.env.MBOX_VIEWER_MCP_TOKEN;
    expect(token).toMatch(/^[0-9a-f]{64}$/);
    // the token reaches the clipboard only: it is never displayed
    await expect(page.locator("body")).not.toContainText(token);
    await section.getByRole("button", { name: "Copy token" }).click();
    await expect(page.getByTestId("toast").filter({ hasText: "Token copied" })).toBeVisible();
    await expect.poll(() => page.evaluate(() => navigator.clipboard.readText())).toBe(token);

    await enable.uncheck();
    await expect(copyDesktop).toBeDisabled();
    await expect(section.getByTestId("mcp-token")).toHaveCount(0);
    await expect(section).toContainText("Enable the server to export the extension or copy a configuration.");

    await enable.check();
    await expect(copyDesktop).toBeEnabled();
    await page.evaluate(() => navigator.clipboard.writeText(""));
    await copyDesktop.click();
    await expect.poll(() => page.evaluate(() => navigator.clipboard.readText())).toBe(first);

    // the policy survives a reload (persisted through set_settings)
    await page.reload();
    await expect(page.getByTestId("result-count")).toHaveText(`${TOTAL} messages`);
    await page.getByTestId("settings-button").click();
    await page.getByTestId("settings-dialog").getByRole("tab", { name: "MCP server" }).click();
    const after = page.getByTestId("settings-dialog").getByTestId("mcp-section");
    await expect(after.getByRole("checkbox", { name: "Enable the MCP server" })).toBeChecked();
    await expect(after.getByRole("checkbox", { name: "All mail" })).toBeChecked();
  });

  test("export the Claude Desktop extension: disabled while off, then a toast with the written .mcpb path", async ({ page }) => {
    await gotoApp(page);
    await page.getByTestId("settings-button").click();
    await page.getByTestId("settings-dialog").getByRole("tab", { name: "MCP server" }).click();
    const section = page.getByTestId("settings-dialog").getByTestId("mcp-section");
    const exportButton = section.getByRole("button", { name: "Export the Claude Desktop extension" });
    await expect(exportButton).toBeDisabled();
    await section.getByRole("checkbox", { name: "Enable the MCP server" }).check();
    await expect(exportButton).toBeEnabled();
    await exportButton.click();
    const toast = page.getByTestId("toast").filter({ hasText: "Claude Desktop extension exported" });
    await expect(toast).toBeVisible();
    await expect(toast).toContainText(".mcpb");
    await expect(exportButton).toBeEnabled();
  });

  test("toggles raise no toast over the panel; Escape cancels the regenerate confirmation only", async ({ page }) => {
    await gotoApp(page);
    await page.getByTestId("settings-button").click();
    const dialog = page.getByTestId("settings-dialog");
    await dialog.getByRole("tab", { name: "MCP server" }).click();
    const section = dialog.getByTestId("mcp-section");
    await section.getByRole("checkbox", { name: "Enable the MCP server" }).check();
    const writes = section.getByRole("checkbox", { name: "Allow changes to tags and folders" });
    await writes.check();
    await writes.uncheck();
    await section.getByRole("checkbox", { name: "All mail" }).check();
    await expect(page.getByTestId("toast")).toHaveCount(0);

    // nothing covers "Regenerate token…": a click there reaches the button
    const regenerate = section.getByRole("button", { name: "Regenerate token…" });
    await regenerate.scrollIntoViewIfNeeded();
    const hit = await regenerate.evaluate((el) => {
      const r = el.getBoundingClientRect();
      return el.contains(document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2));
    });
    expect(hit).toBe(true);

    await regenerate.focus();
    await page.keyboard.press("Enter");
    const confirm = section.getByTestId("mcp-regenerate-confirm");
    await expect(confirm.getByRole("button", { name: "Cancel" })).toBeFocused();
    await page.keyboard.press("Escape");
    await expect(confirm).toHaveCount(0);
    await expect(dialog).toBeVisible();
    await expect(regenerate).toBeFocused();
    await page.keyboard.press("Escape");
    await expect(dialog).toHaveCount(0);
    await expect(page.getByTestId("settings-button")).toBeFocused();
  });
});

test.describe("Facets, attachment text and similar messages (v0.6)", () => {
  test("open the facets panel, click a sender: chip and narrowed count, then remove the chip", async ({ page }) => {
    await gotoApp(page);
    await page.getByTestId("facets-toggle").click();
    const panel = page.getByTestId("facets-panel");
    await expect(panel.getByRole("heading", { name: "Senders" })).toBeVisible();
    await expect(panel.getByTestId("facet-period")).toBeVisible();
    await expect(panel.getByTestId("facet-label").first()).toBeVisible();

    const sender = panel.getByTestId("facet-sender").first();
    const address = (await sender.locator(".facet-name").textContent()) ?? "";
    const count = Number(await sender.locator(".facet-count").textContent());
    expect(count).toBeGreaterThan(0);
    expect(count).toBeLessThan(TOTAL);
    await sender.click();

    await expect(page.getByTestId("search-input")).toHaveValue(`from:"${address}"`);
    await expect(page.getByTestId("result-count")).toHaveText(count === 1 ? "1 result" : `${count} results`);
    await expect(rows(page)).toHaveCount(count);
    const chip = page.getByTestId("facet-chip");
    await expect(chip).toHaveText(`From: ${address}`);
    await expect(panel.getByTestId("facet-sender")).toHaveCount(1);
    await expect(panel.getByTestId("facet-sender")).toHaveAttribute("aria-pressed", "true");

    await chip.getByRole("button", { name: `Remove the filter ${address}` }).click();
    await expect(page.getByTestId("result-count")).toHaveText(`${TOTAL} messages`);
    await expect(page.getByTestId("facet-chip")).toHaveCount(0);
  });

  test("a word found only in an attachment flags the row; the reading pane lists similar messages", async ({ page }) => {
    await gotoApp(page);
    await search(page, "percentile");
    await expect(page.getByTestId("result-count")).toHaveText("1 result");
    const row = rows(page).first();
    await expect(row.getByTestId("attachment-match")).toHaveText("In attachment");
    await row.click();
    await expect(page.getByTestId("reader-attachment-match")).toBeVisible();
    const similar = page.getByTestId("similar-messages");
    await expect(similar.getByRole("heading", { name: "Similar messages" })).toBeVisible();
    const item = similar.getByTestId("similar-item").first();
    const subject = (await item.locator(".thread-preview").textContent()) ?? "";
    await item.click();
    await expect(page.getByTestId("message-view").getByRole("heading", { level: 1 })).toHaveText(subject);
  });
});

test.describe("Dynamic folders and export (v0.7)", () => {
  const EXPORT_DIR = "/Users/emma/Documents/Mail exports";

  function sidebarFolder(page: Page, name: string) {
    return page.locator(`[data-testid="sidebar-folder"][data-name="${name}"]`);
  }
  function folderRow(page: Page, name: string) {
    return sidebarFolder(page, name).locator("xpath=..");
  }
  const messages = (n: number) => (n === 1 ? "1 message" : `${n} messages`);

  /** Saves the search `query` as the dynamic folder `name`; returns its count. */
  async function saveDynamic(page: Page, query: string, name: string): Promise<number> {
    await search(page, query);
    await expect(page.getByTestId("result-count")).toHaveText(/results?$/);
    const count = Number((await page.getByTestId("result-count").innerText()).split(" ")[0]);
    await page.getByTestId("save-to-folder").click();
    await page.getByRole("menuitem", { name: "Save search as dynamic folder…" }).click();
    const dialog = page.getByTestId("name-dialog");
    await expect(dialog.getByTestId("folder-kind-dynamic")).toBeChecked();
    await expect(dialog.getByTestId("query-input")).toHaveValue(query);
    await expect(dialog.getByTestId("query-count")).toHaveText(`${messages(count)} ${count === 1 ? "matches" : "match"} now.`);
    await dialog.getByTestId("name-input").fill(name);
    await dialog.getByTestId("name-submit").click();
    await expect(dialog).toHaveCount(0);
    return count;
  }

  test("save a search as a dynamic folder; a tag change updates its count; manual refresh", async ({ page }) => {
    await gotoApp(page);
    const count = await saveDynamic(page, 'tag:"To review"', "Review queue");
    await expect(page.getByTestId("toast").filter({ hasText: `Dynamic folder “Review queue” created with ${messages(count)}` })).toBeVisible();
    await expect(sidebarFolder(page, "Review queue")).toHaveAttribute("data-kind", "dynamic");
    await expect(sidebarFolder(page, "Review queue").getByTestId("folder-count")).toHaveText(String(count));

    // a tag applied to a message outside the folder: the folder follows after the sync
    await search(page, '-tag:"To review"');
    await rows(page).first().click({ button: "right" });
    const menu = page.getByTestId("context-menu");
    await menu.getByRole("menuitem", { name: "Tags" }).click();
    await menu.getByRole("menuitemcheckbox", { name: "To review" }).click();
    await page.keyboard.press("Escape");
    await page.keyboard.press("Escape");
    await expect(sidebarFolder(page, "Review queue").getByTestId("folder-count")).toHaveText(String(count + 1));
    await expect(sidebarFolder(page, "Review queue").getByTestId("folder-warning")).toHaveCount(0);

    await sidebarFolder(page, "Review queue").click();
    await expect(page.getByTestId("search-input")).toHaveValue('folder:"Review queue"');
    await expect(page.getByTestId("result-count")).toHaveText(`${count + 1} results`);

    // manual refresh: the row button and the context menu entry
    await sidebarFolder(page, "Review queue").hover();
    await folderRow(page, "Review queue").getByTestId("folder-refresh").click();
    await expect(page.getByTestId("toast").filter({ hasText: `“Review queue” refreshed: ${messages(count + 1)}` })).toBeVisible();
    await sidebarFolder(page, "Review queue").click({ button: "right" });
    await page.getByTestId("context-menu").getByRole("menuitem", { name: "Refresh" }).click();
    await expect(page.getByTestId("toast").filter({ hasText: `“Review queue” refreshed: ${messages(count + 1)}` })).toHaveCount(2);
  });

  test("edit the query with a live count; a self reference is refused", async ({ page }) => {
    await gotoApp(page);
    await saveDynamic(page, "label:Invoices", "Bills");
    await expect(sidebarFolder(page, "Bills").getByTestId("folder-count")).toHaveText("5");

    await sidebarFolder(page, "Bills").click({ button: "right" });
    await page.getByTestId("context-menu").getByRole("menuitem", { name: "Edit query…" }).click();
    const dialog = page.getByTestId("query-dialog");
    const input = dialog.getByTestId("query-input");
    await expect(input).toBeFocused();
    await expect(dialog.getByTestId("query-count")).toHaveText("5 messages match now.");
    await input.fill('folder:"Bills" OR from:sophie');
    await expect(dialog.getByTestId("query-count")).toHaveText("The query of “Bills” cannot refer to the folder itself.");
    await expect(dialog.getByTestId("query-save")).toBeDisabled();
    await input.fill("label:Invoices has:attachment");
    await expect(dialog.getByTestId("query-count")).toHaveText(/match(es)? now\.$/);
    const expected = Number((await dialog.getByTestId("query-count").innerText()).split(" ")[0]);
    await dialog.getByTestId("query-save").click();
    await expect(dialog).toHaveCount(0);
    await expect(sidebarFolder(page, "Bills").getByTestId("folder-count")).toHaveText(String(expected));
  });

  test("the sidebar New folder button creates a dynamic folder without a search; counts stay aligned", async ({ page }) => {
    await gotoApp(page);
    await page.getByTestId("new-folder").click();
    const dialog = page.getByTestId("name-dialog");
    await expect(dialog.getByTestId("folder-kind-static")).toBeChecked();
    await dialog.getByTestId("folder-kind-dynamic").check();
    await dialog.getByTestId("name-input").fill("Sophie mail");
    await dialog.getByTestId("query-input").fill("from:sophie");
    await expect(dialog.getByTestId("query-count")).toHaveText(/match(es)? now\.$/);
    await dialog.getByTestId("name-submit").click();
    await expect(dialog).toHaveCount(0);
    await expect(sidebarFolder(page, "Sophie mail")).toHaveAttribute("data-kind", "dynamic");
    await page.mouse.move(900, 600);
    const right = async (name: string) => {
      const box = await sidebarFolder(page, name).getByTestId("folder-count").boundingBox();
      if (!box) throw new Error(`count of ${name} expected`);
      return Math.round(box.x + box.width);
    };
    expect(await right("Sophie mail")).toBe(await right("Trips"));
  });

  test("a message dropped on a dynamic folder is refused with a hint", async ({ page }) => {
    await gotoApp(page);
    await saveDynamic(page, "label:Invoices", "Bills");
    await search(page, "from:sophie cornwall has:attachment");
    const from = await rows(page).first().boundingBox();
    const to = await sidebarFolder(page, "Bills").boundingBox();
    if (!from || !to) throw new Error("positions expected");
    await page.mouse.move(from.x + 80, from.y + 20);
    await page.mouse.down();
    await page.mouse.move(from.x + 60, from.y + 30, { steps: 3 });
    await page.mouse.move(to.x + 40, to.y + to.height / 2, { steps: 8 });
    await expect(folderRow(page, "Bills")).toHaveClass(/is-drop-refused/);
    await page.mouse.up();
    await expect(page.getByTestId("toast").filter({ hasText: "“Bills” is a dynamic folder: edit its query to change its messages." })).toBeVisible();
    await expect(sidebarFolder(page, "Bills").getByTestId("folder-count")).toHaveText("5");
  });

  test("export a folder as .mbox and a selection as a zip of .eml: busy state, then the count and the path", async ({ page }) => {
    await gotoApp(page);
    await sidebarFolder(page, "Trips").click({ button: "right" });
    await page.getByTestId("context-menu").getByRole("menuitem", { name: "Export as .mbox…" }).click();
    await expect(page.getByTestId("export-busy")).toHaveText("Exporting messages…");
    const toast = page.getByTestId("toast").filter({ hasText: "4 messages exported" });
    await expect(toast).toContainText(`Saved to ${EXPORT_DIR}/Trips.mbox`);
    await expect(page.getByTestId("export-busy")).toHaveCount(0);
    await toast.getByTestId("toast-action").click();
    await expect(toast).toHaveCount(0);

    await rows(page).nth(0).click();
    await rows(page).nth(1).click({ modifiers: ["Shift"] });
    await rows(page).nth(0).click({ button: "right" });
    const menu = page.getByTestId("context-menu");
    await menu.getByRole("menuitem", { name: "Export selected messages" }).click();
    await menu.getByRole("menuitem", { name: "As a zip of .eml…" }).click();
    await expect(page.getByTestId("toast").filter({ hasText: "2 messages exported" })).toContainText(`Saved to ${EXPORT_DIR}/2 messages.zip`);
  });
});

test.describe("AI search and local model", () => {
  const MODEL_DIR = "/Users/emma/Library/Application Support/app.mboxviewer/model";

  async function gotoModel(page: Page, model: "ask" | "installed" | "not_installed") {
    await page.goto(`/?model=${model}`);
    await expect(page.getByTestId("result-count")).toHaveText(/^45 messages$/);
  }

  test("startup proposal: what it enables, size and network, then Install shows the progress and AI search becomes a toggle", async ({ page }) => {
    await gotoModel(page, "ask");
    const dialog = page.getByTestId("model-prompt");
    await expect(dialog.getByRole("heading", { name: "Enable AI search with a local model?" })).toBeVisible();
    await expect(dialog.getByTestId("model-prompt-what")).toHaveText(
      "Ibidem can then find messages about a topic even when they do not contain the words you type, in French and in English, and suggest better similar messages.",
    );
    await expect(dialog.getByTestId("model-prompt-size")).toHaveText(
      "This needs a one-time download of 149 MB. The model is stored in the app data folder on this computer, and you can remove it at any time in Settings.",
    );
    await expect(dialog.getByTestId("model-prompt-privacy")).toHaveText(
      "After this download, the model works offline, and AI search sends nothing over the Internet.",
    );
    const examples = dialog.getByTestId("model-prompt-examples");
    await expect(examples).toBeVisible();
    await expect(examples.getByRole("heading", { name: "You type / it also finds" })).toBeVisible();
    await expect(examples.getByTestId("model-example-query")).toHaveText(["March invoice", "wifi connection problem", "dentist appointment"]);
    await expect(examples.getByTestId("model-example").first().getByTestId("model-example-subject")).toHaveText([
      "Facture de mars",
      "Invoice for March services",
      "Your payment of 03/2026",
    ]);
    await expect(examples.getByTestId("model-examples-note")).toHaveText(
      "Exact words still come first: an order number or an address is found as before.",
    );
    await expect(examples.getByTestId("model-illustration")).toBeVisible();
    await expect(dialog.getByTestId("model-prompt-mcp")).toHaveText(
      "To let an external AI agent read your mail instead (Claude Desktop, Claude Code or another MCP client), enable the MCP server in Settings. What that agent reads is sent to its model provider (Anthropic for Claude, or another), unlike AI search, which stays on this computer.",
    );
    await expect(page.getByTestId("semantic-toggle")).toHaveAttribute("data-state", "available");

    await dialog.getByRole("button", { name: "Install" }).click();
    await expect(dialog.getByRole("progressbar", { name: "Download of the model" })).toBeVisible();
    await expect(examples).toBeVisible();
    await expect(dialog.getByTestId("model-prompt-mcp")).toBeVisible();
    await expect(dialog.getByTestId("model-progress-text")).toContainText(/Downloading: \d+ MB of 149 MB\.|Checking the downloaded files\./);
    await expect(dialog.getByRole("button", { name: "Cancel" })).toBeVisible();

    await expect(dialog).toHaveCount(0);
    await expect(page.getByTestId("toast").filter({ hasText: "The AI search model is installed." })).toBeVisible();
    await expect(page.getByTestId("semantic-toggle")).toBeVisible();
    await expect(page.getByTestId("semantic-toggle")).toHaveAttribute("aria-pressed", "false");
  });

  test("the proposal names the MCP server: Settings opens the Settings on the MCP section", async ({ page }) => {
    await gotoModel(page, "ask");
    const dialog = page.getByTestId("model-prompt");
    await dialog.getByTestId("model-prompt-mcp").getByRole("button", { name: "Settings" }).click();
    await expect(dialog).toHaveCount(0);
    const section = page.getByTestId("settings-dialog").getByTestId("mcp-section");
    await expect(section).toBeInViewport();
    await expect(section.getByRole("checkbox", { name: "Enable the MCP server" })).toBeFocused();
  });

  test("Never hides the proposal for good, and Settings shows the choice", async ({ page }) => {
    await gotoModel(page, "ask");
    await page.getByTestId("model-prompt").getByRole("button", { name: "Never" }).click();
    await expect(page.getByTestId("model-prompt")).toHaveCount(0);

    await page.goto("/");
    await expect(page.getByTestId("result-count")).toHaveText(/^45 messages$/);
    await expect(page.getByTestId("model-prompt")).toHaveCount(0);
    await page.getByTestId("settings-button").click();
    await page.getByTestId("settings-dialog").getByRole("tab", { name: "AI search" }).click();
    const section = page.getByTestId("model-section");
    await expect(section.getByTestId("model-status-line")).toHaveText("Not installed. The download is 149 MB.");
    await expect(section.getByRole("checkbox", { name: "Suggest the installation at startup" })).not.toBeChecked();
  });

  test("the AI search toggle runs a search by meaning: a French word finds English mail, marked By meaning", async ({ page }) => {
    await gotoModel(page, "installed");
    await expect(page.getByTestId("model-prompt")).toHaveCount(0);
    const toggle = page.getByTestId("semantic-toggle");
    await expect(toggle).toHaveAttribute("title", "Also find messages about the same topic, in French or English");

    await search(page, "facture");
    await expect(page.getByTestId("empty-results")).toBeVisible();
    await toggle.click();
    await expect(toggle).toHaveAttribute("aria-pressed", "true");
    await expect(rows(page).first()).toBeVisible();
    await expect(rows(page).filter({ hasText: "Your invoice #2024-118 is ready" })).toHaveCount(1);
    await expect(rows(page).first().getByTestId("semantic-match")).toHaveText("By meaning");
    await expect(page.getByTestId("result-count")).toHaveText(/^\d+ results?$/);

    // kept for the session
    await page.reload();
    await expect(page.getByTestId("semantic-toggle")).toHaveAttribute("aria-pressed", "true");

    await page.getByTestId("semantic-toggle").click();
    await search(page, "facture");
    await expect(page.getByTestId("empty-results")).toBeVisible();
  });

  test("removing the model in Settings turns AI search back into an install entry", async ({ page }) => {
    await gotoModel(page, "installed");
    await page.getByTestId("settings-button").click();
    await page.getByTestId("settings-dialog").getByRole("tab", { name: "AI search" }).click();
    const section = page.getByTestId("model-section");
    await expect(section.getByTestId("model-status-line")).toContainText("Installed on");
    await expect(section.getByTestId("model-folder")).toHaveText(`The model is stored in ${MODEL_DIR}.`);
    await section.getByRole("button", { name: "Remove the model…" }).click();
    await section.getByTestId("model-remove-yes").click();
    await expect(section.getByTestId("model-status-line")).toHaveText("Not installed. The download is 149 MB.");
    await expect(page.getByTestId("semantic-toggle")).toHaveAttribute("data-state", "available");
    await expect(page.getByTestId("semantic-toggle")).not.toHaveAttribute("aria-pressed", /.*/);
  });

  test("a new user: open a mailbox from the Welcome screen, then the proposal appears once it is ready", async ({ page }) => {
    await page.goto("/?mock=empty&model=ask");
    await expect(page.getByTestId("welcome")).toBeVisible();
    await expect(page.getByTestId("model-prompt")).toHaveCount(0);
    await page.getByTestId("welcome-open-folder").click();
    const mailbox = page.getByTestId("sidebar-mailbox");
    await expect(mailbox).toHaveAttribute("data-status", "ready", { timeout: 10_000 });
    const dialog = page.getByTestId("model-prompt");
    await expect(dialog.getByRole("heading", { name: "Enable AI search with a local model?" })).toBeVisible();
    await dialog.getByRole("button", { name: "Not now" }).click();
    await expect(dialog).toHaveCount(0);
    await expect(page.getByTestId("result-count")).toHaveText("6 messages");
  });

  test("the AI search button without the model opens the install dialog; after Install it is a real toggle", async ({ page }) => {
    await gotoModel(page, "not_installed");
    await expect(page.getByTestId("model-prompt")).toHaveCount(0);
    const toggle = page.getByTestId("semantic-toggle");
    await expect(toggle).toBeVisible();
    await expect(toggle).toHaveAttribute("title", "AI search: install the local model (149 MB, once)");
    await expect(toggle).toHaveAttribute("aria-haspopup", "dialog");
    await expect(toggle).not.toHaveAttribute("aria-pressed", /.*/);

    // keyboard access: Enter on the focused button opens the dialog
    await toggle.focus();
    await page.keyboard.press("Enter");
    const dialog = page.getByTestId("model-prompt");
    await expect(dialog.getByRole("heading", { name: "Enable AI search with a local model?" })).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(dialog).toHaveCount(0);

    await toggle.click();
    await dialog.getByRole("button", { name: "Install" }).click();
    await expect(dialog.getByRole("progressbar", { name: "Download of the model" })).toBeVisible();
    await expect(dialog).toHaveCount(0);
    await expect(toggle).toHaveAttribute("data-state", "installed");
    await expect(toggle).toHaveAttribute("aria-pressed", "false");
    await expect(toggle).toHaveAttribute("title", "Also find messages about the same topic, in French or English");
    await toggle.click();
    await expect(toggle).toHaveAttribute("aria-pressed", "true");
    await expect(page.getByTestId("model-prompt")).toHaveCount(0);
  });

  test("French proposal @fr", async ({ page }) => {
    await page.goto("/?model=ask");
    const dialog = page.getByTestId("model-prompt");
    await expect(dialog.getByRole("heading", { name: "Activer la recherche IA avec un modèle local ?" })).toBeVisible();
    await expect(dialog).toContainText("Il faut pour cela un téléchargement unique de 149 Mo.");
    await expect(dialog).toContainText(
      "Après ce téléchargement, le modèle fonctionne hors connexion, et la recherche IA n'envoie rien sur Internet.",
    );
    const examples = dialog.getByTestId("model-prompt-examples");
    await expect(examples.getByRole("heading", { name: "Vous tapez / il trouve aussi" })).toBeVisible();
    await expect(examples.getByTestId("model-example-query")).toHaveText(["facture de mars", "problème de connexion wifi", "rendez-vous chez le dentiste"]);
    await expect(page.getByTestId("semantic-toggle")).toHaveText("Recherche IA");
    await expect(page.getByTestId("semantic-toggle")).toHaveAttribute("title", "Recherche IA : installer le modèle local (149 Mo, une fois)");
    await dialog.getByRole("button", { name: "Plus tard" }).click();
    await expect(dialog).toHaveCount(0);
  });
});

test.describe("Update check", () => {
  /**
   * Turns the mock clock of the update check back: the mock writes `last_checked` on every check,
   * like the backend, so the next start would wait 24 h before checking again.
   */
  async function forgetLastCheck(page: Page) {
    await page.evaluate(() => {
      const key = "mbox-viewer.settings";
      const stored = JSON.parse(window.localStorage.getItem(key) ?? "{}");
      window.localStorage.setItem(key, JSON.stringify({ ...stored, updates: { ...stored.updates, last_checked: null } }));
    });
  }

  test.skip("Update check: Check now and the startup dialog", async ({ page }) => {
    await page.goto("/?update=newer");
    await expect(page.getByTestId("result-count")).toHaveText(/^45 messages$/);
    await page.getByTestId("settings-button").click();
    const settings = page.getByTestId("settings-dialog");
    await settings.getByTestId("settings-tab-updates").click();
    await settings.getByTestId("updates-check").check();
    await settings.getByTestId("updates-check-now").click();
    await expect(settings.getByTestId("updates-see")).toBeVisible();
    await expect(settings.getByTestId("updates-status")).toContainText("Version 0.0.1 is out");

    // next start: the setting is kept and the startup check (about 5 s after load) shows the dialog
    await forgetLastCheck(page);
    await page.reload();
    await expect(page.getByTestId("result-count")).toHaveText(/^45 messages$/);
    const prompt = page.getByTestId("update-prompt");
    await expect(prompt).toBeVisible({ timeout: 10_000 });
    await expect(prompt.getByRole("heading")).toHaveText("Ibidem 0.0.1 is out");
    await expect(prompt).toContainText("You have 0.0.0-mock.");
    await expect(prompt.getByTestId("update-see")).toBeFocused();
    await prompt.getByTestId("update-later").click();
    await expect(prompt).toHaveCount(0);

    // the start after: the check runs again but the skipped version is not announced; its result
    // reaches the Updates tab, and closing the Settings brings no dialog
    await forgetLastCheck(page);
    await page.reload();
    await expect(page.getByTestId("result-count")).toHaveText(/^45 messages$/);
    await page.getByTestId("settings-button").click();
    await settings.getByTestId("settings-tab-updates").click();
    await expect(settings.getByTestId("updates-check")).toBeChecked();
    await expect(settings.getByTestId("updates-see")).toBeVisible({ timeout: 10_000 });
    await page.keyboard.press("Escape");
    await expect(settings).toHaveCount(0);
    await expect(prompt).toHaveCount(0);
  });
});

test.describe("People directory", () => {
  test("a clicked person gets a sentence of the AI, and everyone on request", async ({ page }) => {
    await page.goto("/");
    await page.getByTestId("sidebar-people").click();
    await page.getByTestId("people-row").nth(1).click();
    await expect(page.getByTestId("people-summary-text")).toContainText("You mostly talk about");
    await expect(page.getByTestId("people-summary-model")).toHaveText("Written by Gemma 4 12B");
    await expect(page.getByTestId("people-full-by")).toHaveText(/^From \d+ emails?, written by Gemma 4 12B$/);
    await page.getByTestId("people-summarise-all").click();
    await expect(page.getByTestId("people-summarise-all")).toHaveCount(0);
    await page.getByTestId("people-row").nth(5).click();
    await expect(page.getByTestId("people-summary-text")).toBeVisible();
  });

  test("the people directory lists correspondents and runs a search from the card", async ({ page }) => {
    await gotoApp(page);
    await page.getByTestId("sidebar-people").click();
    await expect(page.getByTestId("people-view")).toBeVisible();
    await expect(page.getByTestId("people-row").first()).toBeVisible();
    await page.getByTestId("people-filter").fill("olivia");
    await expect(page.getByTestId("people-row")).toHaveCount(1);
    await page.getByTestId("people-row").first().click();
    await expect(page.getByTestId("people-card")).toContainText("olivia.bennett@brightline.example");
    await page.getByTestId("people-action-from").click();
    await expect(page.getByTestId("search-input")).toHaveValue('from:"olivia.bennett@brightline.example"');
    await expect(page.getByTestId("people-view")).toBeHidden();
    await expect(page.getByTestId("message-row").first()).toBeVisible();
  });

  test("sorting by name flips on the second click", async ({ page }) => {
    await gotoApp(page);
    await page.getByTestId("sidebar-people").click();
    const header = page.getByTestId("people-header-name");
    await expect(header).toHaveAttribute("aria-sort", "none");
    await expect(page.getByTestId("people-header-messages")).toHaveAttribute("aria-sort", "descending");

    await header.getByRole("button").click();
    await expect(header).toHaveAttribute("aria-sort", "ascending");
    await expect(page.getByTestId("people-header-messages")).toHaveAttribute("aria-sort", "none");
    const firstAscending = await page.getByTestId("people-row").first().getAttribute("data-address");

    await header.getByRole("button").click();
    await expect(header).toHaveAttribute("aria-sort", "descending");
    await expect(page.getByTestId("people-row").first()).not.toHaveAttribute("data-address", firstAscending ?? "");
  });

  test("escape closes the directory", async ({ page }) => {
    await gotoApp(page);
    await page.getByTestId("sidebar-people").click();
    await expect(page.getByTestId("people-view")).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(page.getByTestId("people-view")).toBeHidden();
    await expect(rows(page).first()).toBeVisible();
  });

  test("the directory is in French @fr", async ({ page }) => {
    await page.goto("/");
    await expect(page.getByTestId("result-count")).toHaveText(`${TOTAL} messages`);
    const item = page.getByTestId("sidebar-people");
    await expect(item.locator(".lb-name")).toHaveText("Personnes");
    await item.click();
    const view = page.getByTestId("people-view");
    await expect(view.getByRole("heading", { level: 1 })).toContainText("Personnes");
    await page.getByTestId("people-row").first().click();
    await expect(page.getByTestId("people-action-from")).toHaveText("De cette personne");
  });
});

/** Texts and controls that stick out of the padding of their column, or whose own text is cut without an ellipsis. */
function stickingOut(page: Page, column: string) {
  return page.locator(column).evaluate((root) => {
    const style = getComputedStyle(root);
    const box = root.getBoundingClientRect();
    const left = box.left + root.clientLeft + parseFloat(style.paddingLeft);
    const right = box.left + root.clientLeft + root.clientWidth - parseFloat(style.paddingRight);
    const out: string[] = [];
    for (const e of root.querySelectorAll<HTMLElement>("*")) {
      if (e.closest("svg, .visually-hidden, .copy-btn") || !e.checkVisibility({ opacityProperty: true, visibilityProperty: true })) continue;
      const text = [...e.childNodes].some((n) => n.nodeType === Node.TEXT_NODE && n.textContent?.trim());
      if (!text && !e.matches("button, input, [role=progressbar]")) continue;
      // the ring of the chosen colour is drawn around it
      const ring = e.matches("[role=radio][aria-checked=true]") ? 4 : 0;
      const r = e.getBoundingClientRect();
      const name = `${e.className} "${e.textContent?.trim().slice(0, 30)}"`;
      if (r.right + ring > right + 1 || r.left - ring < left - 1) out.push(`out: ${name}`);
      const s = getComputedStyle(e);
      if (text && s.display !== "inline" && s.textOverflow !== "ellipsis" && !e.querySelector(".copy-btn") && e.scrollWidth > e.clientWidth + 1) out.push(`cut: ${name}`);
    }
    return out;
  });
}

test.describe("Narrow columns", () => {
  const LONG = "Home and car insurance of the whole family";

  for (const sidebar of [180, 205, 240]) {
    test(`nothing sticks out of a sidebar of ${sidebar} px: creation, renaming, menus`, async ({ page }) => {
      await page.addInitScript((w) => localStorage.setItem("mbox-viewer.columns", JSON.stringify({ sidebar: w, list: null, chat: null })), sidebar);
      await gotoApp(page);
      await expect.poll(async () => Math.round((await page.locator(".sidebar").boundingBox())?.width ?? 0)).toBe(sidebar);
      const fits = async () => expect(await stickingOut(page, ".sidebar")).toEqual([]);
      await fits();

      await page.getByTestId("new-tag").click();
      for (const last of [7, 15]) {
        await page.locator(".color-swatch").nth(last).click();
        await fits();
      }
      const swatch = await page.locator(".color-swatch").last().boundingBox();
      expect(swatch?.width).toBeGreaterThanOrEqual(12);
      expect(Math.abs((swatch?.width ?? 0) - (swatch?.height ?? 0))).toBeLessThan(0.5);
      await page.getByTestId("tag-name-input").fill(LONG);
      await fits();
      await page.keyboard.press("Enter");
      const tag = page.locator(`[data-testid=sidebar-tag][data-name="${LONG}"]`);
      await expect(tag).toBeVisible();
      await fits();
      await tag.hover();
      await fits();
      await tag.click({ button: "right" });
      await page.getByTestId("menu-rename").click();
      await fits();
      await page.keyboard.press("Escape");

      const folder = page.getByTestId("sidebar-folder").first();
      await folder.hover();
      await fits();
      await folder.click({ button: "right" });
      await page.getByTestId("menu-rename").click();
      await page.getByTestId("folder-name-input").fill(LONG);
      await fits();
      await page.keyboard.press("Enter");
      await expect(page.locator(`[data-testid=sidebar-folder][data-name="${LONG}"]`)).toBeVisible();
      await fits();
    });
  }

  test("nothing sticks out of the card of a person nor of the progress of the summaries", async ({ page }) => {
    await page.setViewportSize({ width: 900, height: 760 });
    await page.addInitScript(() => localStorage.setItem("mbox-viewer.columns", JSON.stringify({ sidebar: 240, list: null, chat: 280 })));
    await page.goto("/?chatDelay=40");
    await page.getByTestId("chat-toggle").click();
    await page.getByTestId("sidebar-people").click();
    await page.getByTestId("people-row").nth(1).click();
    await expect(page.getByTestId("people-summary-text")).toBeVisible();
    await page.getByTestId("people-summarise-all").click();
    await expect(page.getByTestId("summary-progress")).toBeVisible();
    expect(await stickingOut(page, ".summary-progress")).toEqual([]);
    expect(await stickingOut(page, ".pp-card-scroll")).toEqual([]);
    expect(await stickingOut(page, ".people-view")).toEqual([]);
  });

  for (const width of [820, 1280]) {
    test(`the open email is summarised in the chat in one click, window of ${width} px`, async ({ page }) => {
      await page.setViewportSize({ width, height: 760 });
      await page.addInitScript(() => localStorage.setItem("mbox-viewer.columns", JSON.stringify({ sidebar: 240, list: null, chat: 280 })));
      await gotoApp(page);
      await page.getByTestId("message-row").first().click();
      const button = page.getByTestId("summarise-mail");
      await button.click();
      await expect(page.getByTestId("chat-question")).toContainText("Summarise the email");
      await expect(page.getByTestId("chat-copy")).toBeVisible();
      await expect(page.getByTestId("chat-source")).toHaveCount(1);
      expect(await stickingOut(page, ".chat")).toEqual([]);
      if (await button.isVisible()) expect(await stickingOut(page, ".msg-tools")).toEqual([]);
    });
  }

  // 900 px is the narrowest the window goes
  for (const width of [900, 1280]) {
    test(`a whole conversation is summarised with its sources, window of ${width} px`, async ({ page }) => {
      await page.setViewportSize({ width, height: 760 });
      await page.addInitScript(() => localStorage.setItem("mbox-viewer.columns", JSON.stringify({ sidebar: 200, list: null, chat: 280 })));
      await gotoApp(page);
      await page.getByTestId("message-row").filter({ hasText: "Soccer game" }).first().click();
      expect(await stickingOut(page, ".msg-tools")).toEqual([]);
      await page.getByTestId("summarise-thread").click();
      await expect(page.getByTestId("chat-copy")).toBeVisible();
      expect(await stickingOut(page, ".chat")).toEqual([]);
      expect(await stickingOut(page, ".msg-tools")).toEqual([]);
      // a selected passage is copied with its source in full
      const copied = await page.locator(".chat-text li").last().evaluate((li) => {
        const range = document.createRange();
        range.selectNodeContents(li);
        const selection = window.getSelection()!;
        selection.removeAllRanges();
        selection.addRange(range);
        const data = new DataTransfer();
        li.dispatchEvent(new ClipboardEvent("copy", { clipboardData: data, bubbles: true, cancelable: true }));
        return data.getData("text/plain");
      });
      expect(copied).toMatch(/ \[email from .+Soccer game.+\]$/);
    });
  }

  for (const width of [820, 1280]) {
    test(`a passage and an answer are kept in the notebook, window of ${width} px`, async ({ page }) => {
      await page.setViewportSize({ width, height: 760 });
      await page.addInitScript(() => localStorage.setItem("mbox-viewer.columns", JSON.stringify({ sidebar: 180, list: null, chat: 280 })));
      await gotoApp(page);
      await search(page, "winter collection");
      await rows(page).first().click();
      // an HTML body: the selection is in the frame
      const frame = page.getByTestId("message-html");
      await frame.scrollIntoViewIfNeeded();
      // the frame runs no script, not even those of a locator inside it
      const at = await frame.evaluate((f: HTMLIFrameElement) => {
        const p = [...f.contentDocument!.querySelectorAll("p")].find((e) => e.textContent?.includes("WINTER30"))!;
        p.scrollIntoView({ block: "center" });
        const [r, out, scale] = [p.getBoundingClientRect(), f.getBoundingClientRect(), f.getBoundingClientRect().width / f.offsetWidth];
        return { x: out.left + (r.left + 40) * scale, y: out.top + (r.top + 8) * scale };
      });
      await page.mouse.click(at.x, at.y, { clickCount: 3 });
      const keep = page.getByTestId("keep-selection");
      await expect(keep).toBeInViewport({ ratio: 1 });
      expect(await stickingOut(page, ".msg-body")).toEqual([]);
      await keep.click();
      await expect(keep).toHaveCount(0);
      await page.getByTestId("toast-action").click();
      const note = page.getByTestId("note");
      await expect(note.getByTestId("note-text")).toHaveText(/^Enjoy 30% off with the code WINTER30\. Free shipping/);
      await page.getByTestId("chat-toggle").click();
      await page.getByTestId("chat-input").fill("Find my latest invoice");
      await page.keyboard.press("Enter");
      await page.getByTestId("chat-panel").getByTestId("keep").click();
      await expect(note).toHaveCount(2);
      expect(await stickingOut(page, ".notebook")).toEqual([]);
      expect(await stickingOut(page, ".chat")).toEqual([]);
      await note.last().getByTestId("note-source").click();
      await page.getByTestId("back-to-notebook").click();
      await expect(note).toHaveCount(2);
    });
  }

  test("the button that deletes is red, the menu button of a row stands out from the row", async ({ page }) => {
    await gotoApp(page);
    const background = (selector: string) => page.locator(selector).first().evaluate((e) => getComputedStyle(e).backgroundColor);
    const row = page.locator(".an-row:has([data-testid=sidebar-tag])").first();
    await row.hover();
    expect(await row.locator(".an-more").evaluate((e) => getComputedStyle(e).backgroundColor)).toBe("rgba(0, 0, 0, 0)");
    await row.locator(".an-more").hover();
    expect(await row.locator(".an-more").evaluate((e) => getComputedStyle(e).backgroundColor)).toBe("rgba(0, 0, 0, 0.1)");
    await row.locator(".an-more").click();
    await expect(row.locator(".an-more")).toHaveAttribute("aria-expanded", "true");
    await expect.poll(() => row.locator(".an-more").evaluate((e) => getComputedStyle(e).backgroundColor)).toBe("rgba(0, 0, 0, 0.2)");
    await page.getByTestId("menu-delete").click();
    expect(await background(".btn-danger")).toBe("rgb(179, 38, 30)");
    await page.locator(".btn-danger").hover();
    expect(await background(".btn-danger")).toBe("rgb(179, 38, 30)");
  });
});
