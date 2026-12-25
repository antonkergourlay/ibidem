import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { MOCK_BUNDLE_PATH, mockApi, resetMock } from "./mock";
import { FOLDER_MAILBOX_PATH, GZIP_MAILBOX_PATH, MAILDIR_MAILBOX_PATH, SPLIT_ZIP_PATHS, TAKEOUT_ZIP_PATH } from "./mockData";
import type { IndexingProgress, Language, MailboxInfo, McpSettings, Settings } from "./types";

describe("mockApi", () => {
  beforeEach(() => resetMock());
  afterEach(() => vi.useRealTimers());

  it("exposes a ready mailbox with labels and counters", async () => {
    const [mb] = await mockApi.listMailboxes();
    expect(mb?.status).toBe("ready");
    expect(mb?.message_count).toBeGreaterThanOrEqual(40);
    expect(mb?.labels.find((l) => l.label === "Inbox")?.count).toBeGreaterThan(0);
  });

  it("getMessage returns a full detail (thread, headers, inline images)", async () => {
    const [mb] = await mockApi.listMailboxes();
    if (!mb) throw new Error("mailbox expected");
    const r = await mockApi.search(mb.id, "subject:collection", 0, 10);
    const id = r.items[0]?.id ?? -1;
    const d = await mockApi.getMessage(mb.id, id);
    expect(d.html_body).toContain("cid:logo@lumen");
    expect(d.inline_images[0]?.data_url).toMatch(/^data:image\/png;base64,/);
    expect(d.headers.some((h) => h.name === "Message-ID")).toBe(true);
    const thread = await mockApi.search(mb.id, "cornwall", 0, 10);
    const detail = await mockApi.getMessage(mb.id, thread.items[0]?.id ?? -1);
    expect(detail.thread.length).toBe(4);
  });

  it("getStatistics groups the results of the query (v0.6)", async () => {
    const [mb] = await mockApi.listMailboxes();
    if (!mb) throw new Error("mailbox expected");
    const all = await mockApi.getStatistics(mb.id, "", "sender", 10);
    expect(all.total).toBe(mb.message_count);
    expect(all.buckets.length).toBeLessThanOrEqual(10);
    const narrowed = await mockApi.getStatistics(mb.id, "from:sophie", "label", 20);
    expect(narrowed.group_by).toBe("label");
    expect(narrowed.total).toBeLessThan(all.total);
    await expect(mockApi.getStatistics("unknown", "", "sender", 10)).rejects.toMatchObject({ kind: "mailbox_not_found" });
  });

  it("searchSimilar returns decorated summaries and rejects an unknown message (v0.6)", async () => {
    const [mb] = await mockApi.listMailboxes();
    if (!mb) throw new Error("mailbox expected");
    const r = await mockApi.search(mb.id, "subject:q3", 0, 10);
    const id = r.items.find((m) => !m.subject.startsWith("Re:"))?.id ?? -1;
    const similar = await mockApi.searchSimilar(mb.id, id, 5);
    expect(similar.length).toBeGreaterThan(0);
    expect(similar.every((m) => Array.isArray(m.tag_ids) && Array.isArray(m.folder_ids))).toBe(true);
    await expect(mockApi.searchSimilar(mb.id, 9999, 5)).rejects.toMatchObject({ kind: "message_not_found" });
  });

  it("throws AppError {kind, message, code, params}", async () => {
    await expect(mockApi.getMessage("unknown", 0)).rejects.toEqual({
      kind: "mailbox_not_found",
      message: "mailbox not found: unknown",
      code: null,
      params: {},
    });
    const [mb] = await mockApi.listMailboxes();
    await expect(mockApi.getMessage(mb?.id ?? "", 9999)).rejects.toMatchObject({ kind: "message_not_found" });
  });

  it("simulates the progressive indexing of a new mailbox", async () => {
    vi.useFakeTimers();
    const progress: IndexingProgress[] = [];
    const updates: MailboxInfo[] = [];
    const off1 = await mockApi.onIndexingProgress((p) => progress.push(p));
    const off2 = await mockApi.onMailboxUpdated((m) => updates.push(m));
    const [path] = await mockApi.pickMailFiles();
    const info = await mockApi.openMailbox(path ?? "");
    expect(info.status).toBe("indexing");
    expect((await mockApi.openMailbox(path ?? "")).id).toBe(info.id);
    await vi.advanceTimersByTimeAsync(3500);
    expect(progress.length).toBeGreaterThan(10);
    expect(progress[progress.length - 1]?.phase).toBe("done");
    expect(updates[updates.length - 1]?.status).toBe("ready");
    off1();
    off2();
  });

  it("ready mailboxes have no status reason; a cancelled first indexing has reason `cancelled`", async () => {
    vi.useFakeTimers();
    const [mb] = await mockApi.listMailboxes();
    expect(mb?.status_reason).toBeNull();
    const [path] = await mockApi.pickMailFiles();
    const info = await mockApi.openMailbox(path ?? "");
    expect(info.status_reason).toBeNull();
    await mockApi.cancelIndexing(info.id);
    const after = (await mockApi.listMailboxes()).find((m) => m.id === info.id);
    expect(after).toMatchObject({ status: "error", status_message: "Indexing cancelled", status_reason: "cancelled" });
    await mockApi.reindexMailbox(info.id);
    await vi.advanceTimersByTimeAsync(3500);
    const ready = (await mockApi.listMailboxes()).find((m) => m.id === info.id);
    expect(ready).toMatchObject({ status: "ready", status_message: null, status_reason: null });
  });
});

describe("mockApi mail sources (v0.5)", () => {
  beforeEach(() => resetMock());
  afterEach(() => vi.useRealTimers());

  it("mbox files have kind `mbox`", async () => {
    const [mb] = await mockApi.listMailboxes();
    expect(mb?.kind).toBe("mbox");
    expect((await mockApi.openMailbox("/tmp/Archive.mbx")).kind).toBe("mbox");
  });

  it("a single .eml or .emlx file is a mailbox named after the file", async () => {
    const eml = await mockApi.openMailbox("/Users/emma/Desktop/Lease signed.eml");
    expect(eml).toMatchObject({ kind: "eml", name: "Lease signed", path: "/Users/emma/Desktop/Lease signed.eml", status: "indexing" });
    const emlx = await mockApi.openMailbox("/Users/emma/Library/Mail/V10/INBOX.mbox/Messages/12345.emlx");
    expect(emlx).toMatchObject({ kind: "emlx", name: "12345" });
    expect((await mockApi.listMailboxes()).find((m) => m.id === emlx.id)?.kind).toBe("emlx");
  });

  it("the folder picker returns the demo folder, opened as a `folder` mailbox", async () => {
    vi.useFakeTimers();
    const folder = await mockApi.pickFolder();
    expect(folder).toBe(FOLDER_MAILBOX_PATH);
    const info = await mockApi.openMailbox(folder ?? "");
    expect(info).toMatchObject({ kind: "folder", name: "Exported messages", path: FOLDER_MAILBOX_PATH, status: "indexing" });
    expect((await mockApi.openMailbox(folder ?? "")).id).toBe(info.id);
    await vi.advanceTimersByTimeAsync(3500);
    const ready = (await mockApi.listMailboxes()).find((m) => m.id === info.id);
    expect(ready?.status).toBe("ready");
    expect(ready?.kind).toBe("folder");
    expect(ready?.message_count).toBeGreaterThan(1);
    // imported messages carry no Gmail label
    expect(ready?.labels).toEqual([]);
  });

  it("any path without a mail extension is taken as a folder (a folder name may contain a dot)", async () => {
    expect((await mockApi.openMailbox("/Users/emma/Mail.backup")).kind).toBe("folder");
  });

  it("refuses an unsupported file, an empty folder and a folder over the cap with coded errors", async () => {
    await expect(mockApi.openMailbox("/tmp/notes.txt")).rejects.toEqual({
      kind: "other",
      code: "unsupported_file",
      params: { extension: "txt" },
      message: "Cannot open this .txt file: open an mbox file (.mbox, .mbx, .mbox.gz), an .eml or .emlx message, a .zip archive, or a folder of messages",
    });
    await expect(mockApi.openMailbox("/Users/emma/Empty folder")).rejects.toEqual({
      kind: "other",
      code: "no_mail_files_in_folder",
      params: {},
      message: "The folder contains no .eml or .emlx file",
    });
    await expect(mockApi.openMailbox("/Volumes/Backup/Huge export")).rejects.toMatchObject({
      code: "too_many_files",
      params: { max: "500000" },
      message: "The folder contains more than 500,000 mail files",
    });
  });

  it("openMessages imports several message files into ONE mailbox named after their common folder", async () => {
    const before = (await mockApi.listMailboxes()).length;
    const paths = ["/Users/emma/Desktop/Trip/a.eml", "/Users/emma/Desktop/Trip/day 2/b.eml", "/Users/emma/Desktop/Trip/c.emlx"];
    const info = await mockApi.openMessages(paths);
    // like the backend: a `folder` mailbox on the common parent folder, importing these files only
    expect(info).toMatchObject({ name: "Trip", path: "/Users/emma/Desktop/Trip", kind: "folder", status: "indexing", selected_files: 3 });
    expect((await mockApi.listMailboxes()).length).toBe(before + 1);
    expect((await mockApi.openMessages([...paths].reverse())).id).toBe(info.id);
    vi.useFakeTimers();
    await mockApi.reindexMailbox(info.id);
    await vi.advanceTimersByTimeAsync(3500);
    expect((await mockApi.listMailboxes()).find((m) => m.id === info.id)).toMatchObject({ kind: "folder", status: "ready" });
    await expect(mockApi.openMessages(["/a/x.eml", "/a/y.PDF"])).rejects.toMatchObject({ code: "unsupported_file", params: { extension: "pdf" } });
  });

  it("openMessages refuses files whose only common folder is the root of a disk", async () => {
    const refused = { code: "files_in_different_folders", message: "The files are in different places: open files from a single folder" };
    await expect(mockApi.openMessages(["/tmp/a.eml", "/Users/emma/b.eml"])).rejects.toMatchObject(refused);
    await expect(mockApi.openMessages(["C:\\a.eml", "D:\\b.eml"])).rejects.toMatchObject(refused);
    expect((await mockApi.openMessages(["/x/a.eml", "/x/b.eml"])).name).toBe("x");
  });
});

describe("mockApi archives, compressed files and Maildir (v0.8)", () => {
  beforeEach(() => resetMock());
  afterEach(() => vi.useRealTimers());

  const SPLIT_ENTRY = (n: string) => `Takeout/Mail/All mail Including Spam and Trash-${n}.mbox`;

  it("listArchive lists the mbox entries of the demo Takeout zip, matched by file name", async () => {
    const listing = await mockApi.listArchive(TAKEOUT_ZIP_PATH);
    expect(listing.entries.map((e) => e.name)).toEqual(["Takeout/Mail/Inbox.mbox", "Takeout/Mail/Sent.mbox"]);
    expect(listing.entries.every((e) => e.kind === "mbox" && e.size > 0)).toBe(true);
    // a dropped file only gives its name in the browser
    expect((await mockApi.listArchive("/Users/emma/Desktop/Takeout.zip")).entries).toHaveLength(2);
    expect((await mockApi.listArchive(SPLIT_ZIP_PATHS[1] ?? "")).entries.map((e) => e.name)).toEqual([SPLIT_ENTRY("002")]);
    await expect(mockApi.listArchive("/tmp/notes.txt")).rejects.toMatchObject({ code: "unsupported_file" });
    await expect(mockApi.listArchive("/Users/emma/Downloads/empty export.zip")).rejects.toEqual({
      kind: "other",
      code: "archive_has_no_mailbox",
      params: {},
      message: "The archive contains no mbox file",
    });
    await expect(mockApi.listArchive("/Users/emma/Downloads/damaged.zip")).rejects.toMatchObject({ code: "archive_unreadable" });
  });

  it("each entry of a zip with several entries opens as its own mailbox named after the zip and the entry", async () => {
    await expect(mockApi.openMailbox(TAKEOUT_ZIP_PATH)).rejects.toEqual({
      kind: "other",
      code: "archive_entry_required",
      params: { count: "2" },
      message: "The archive contains 2 mailboxes: choose the one to open",
    });
    const inbox = await mockApi.openMailbox(TAKEOUT_ZIP_PATH, "Takeout/Mail/Inbox.mbox");
    const sent = await mockApi.openMailbox(TAKEOUT_ZIP_PATH, "Takeout/Mail/Sent.mbox");
    expect(inbox).toMatchObject({ kind: "archive_zip", name: "Takeout: Inbox", path: TAKEOUT_ZIP_PATH, status: "indexing" });
    expect(sent).toMatchObject({ kind: "archive_zip", name: "Takeout: Sent", path: TAKEOUT_ZIP_PATH });
    expect(sent.id).not.toBe(inbox.id);
    expect((await mockApi.openMailbox(TAKEOUT_ZIP_PATH, "Takeout/Mail/Inbox.mbox")).id).toBe(inbox.id);
    await expect(mockApi.openMailbox(TAKEOUT_ZIP_PATH, "Takeout/Mail/Spam.mbox")).rejects.toMatchObject({
      code: "archive_entry_not_found",
      params: { entry: "Takeout/Mail/Spam.mbox" },
      message: 'The archive contains no mailbox named "Takeout/Mail/Spam.mbox"',
    });
    // `entry` is ignored for any other source
    expect((await mockApi.openMailbox("/tmp/Archive.mbx", "whatever")).kind).toBe("mbox");
    vi.useFakeTimers();
    await mockApi.reindexMailbox(inbox.id);
    await vi.advanceTimersByTimeAsync(3500);
    // the name and the kind survive the indexing
    expect((await mockApi.listMailboxes()).find((m) => m.id === inbox.id)).toMatchObject({ name: "Takeout: Inbox", kind: "archive_zip", status: "ready" });
  });

  it("one part of a split Takeout export opened alone carries the takeout_split_part warning", async () => {
    const part = await mockApi.openMailbox(SPLIT_ZIP_PATHS[0] ?? "", SPLIT_ENTRY("001"));
    expect(part).toMatchObject({ kind: "archive_zip", name: "All mail Including Spam and Trash-001" });
    expect(part.warnings).toEqual([expect.objectContaining({ code: "takeout_split_part", params: { part: "1" } })]);
    vi.useFakeTimers();
    await mockApi.reindexMailbox(part.id);
    await vi.advanceTimersByTimeAsync(3500);
    expect((await mockApi.listMailboxes()).find((m) => m.id === part.id)).toMatchObject({
      status: "ready",
      name: "All mail Including Spam and Trash-001",
      warnings: [expect.objectContaining({ code: "takeout_split_part" })],
    });
  });

  it("openArchives joins the parts of a split export into one mailbox named after the base, in suffix order", async () => {
    const before = (await mockApi.listMailboxes()).length;
    const opened = await mockApi.openArchives([...SPLIT_ZIP_PATHS].reverse());
    expect(opened).toHaveLength(1);
    expect(opened[0]).toMatchObject({ kind: "archive_zip", name: "All mail Including Spam and Trash", status: "indexing" });
    expect(opened[0]?.warnings).toEqual([]);
    expect((await mockApi.listMailboxes()).length).toBe(before + 1);
    expect((await mockApi.openArchives([...SPLIT_ZIP_PATHS]))[0]?.id).toBe(opened[0]?.id);
    // a zip with several entries among them: one mailbox per entry, plus the joined parts
    const all = await mockApi.openArchives([TAKEOUT_ZIP_PATH, ...SPLIT_ZIP_PATHS]);
    expect(all.map((m) => m.name)).toEqual(["Takeout: Inbox", "Takeout: Sent", "All mail Including Spam and Trash"]);
    // a year in a name is not a part number (exactly three digits, Takeout archives only)
    const years = await mockApi.openArchives(["/a/Archive-2019.zip", "/a/Archive-2020.zip"]);
    expect(years.map((m) => [m.name, m.warnings.length])).toEqual([
      ["Archive-2019", 0],
      ["Archive-2020", 0],
    ]);
    // every archive is checked before anything is opened
    const count = (await mockApi.listMailboxes()).length;
    await expect(mockApi.openArchives(["/a/x.zip", "/a/y.mbox"])).rejects.toMatchObject({ code: "unsupported_file", params: { extension: "mbox" } });
    await expect(mockApi.openArchives(["/a/x.zip", "/a/empty.zip"])).rejects.toMatchObject({ code: "archive_has_no_mailbox" });
    expect((await mockApi.listMailboxes()).length).toBe(count);
  });

  it("a .mbox.gz file opens as a `gzip` mailbox named without its extensions", async () => {
    const info = await mockApi.openMailbox(GZIP_MAILBOX_PATH);
    expect(info).toMatchObject({ kind: "gzip", name: "Old mail", path: GZIP_MAILBOX_PATH, status: "indexing" });
    expect((await mockApi.openMailbox("/tmp/Inbox.MBX.GZ")).kind).toBe("gzip");
    // no inner extension: a gzipped Thunderbird folder
    expect(await mockApi.openMailbox("/tmp/Archives.gz")).toMatchObject({ kind: "gzip", name: "Archives" });
    await expect(mockApi.openMailbox("/tmp/photos.tar.gz")).rejects.toMatchObject({ code: "unsupported_file", params: { extension: "tar.gz" } });
    // the compound extension names what was refused (backend rule)
    await expect(mockApi.openMailbox("/tmp/note.EML.gz")).rejects.toMatchObject({ code: "unsupported_file", params: { extension: "eml.gz" } });
  });

  it("an extraction larger than the free space is refused with not_enough_disk_space", async () => {
    const refused = {
      kind: "other",
      code: "not_enough_disk_space",
      params: { needed: "52500000000", available: "12000000000" },
      message: "Not enough disk space to extract this mailbox: 52.5 GB needed, 12.0 GB available",
    };
    const before = (await mockApi.listMailboxes()).length;
    await expect(mockApi.openMailbox("/Users/emma/Downloads/huge-export.zip")).rejects.toEqual(refused);
    await expect(mockApi.openMailbox("/Users/emma/Archives/huge mail.mbox.gz")).rejects.toEqual(refused);
    await expect(mockApi.openArchives([TAKEOUT_ZIP_PATH, "/Users/emma/Downloads/huge-export.zip"])).rejects.toEqual(refused);
    expect((await mockApi.listMailboxes()).length).toBe(before);
  });

  it("every other mailbox has an empty warnings list", async () => {
    expect((await mockApi.listMailboxes()).map((m) => m.warnings)).toEqual([[]]);
    expect((await mockApi.openMailbox(GZIP_MAILBOX_PATH)).warnings).toEqual([]);
    expect((await mockApi.openMessages(["/x/a.eml", "/x/b.eml"])).warnings).toEqual([]);
  });

  it("a Maildir folder opens as a `maildir` mailbox whose subfolders are labels", async () => {
    vi.useFakeTimers();
    const info = await mockApi.openMailbox(MAILDIR_MAILBOX_PATH);
    expect(info).toMatchObject({ kind: "maildir", name: "Maildir", status: "indexing" });
    await vi.advanceTimersByTimeAsync(3500);
    const ready = (await mockApi.listMailboxes()).find((m) => m.id === info.id);
    expect(ready?.kind).toBe("maildir");
    expect(ready?.labels.map((l) => l.label).sort()).toEqual(["Archive/2020", "Inbox", "Sent"]);
    const r = await mockApi.search(info.id, "label:archive/2020", 0, 50);
    expect(r.total).toBeGreaterThan(0);
    // the label header added by the import is never shown as a user header
    const detail = await mockApi.getMessage(info.id, r.items[0]?.id ?? -1);
    expect(detail.headers.some((h) => /^X-(Gmail|Mbox-Viewer)-Labels$/i.test(h.name))).toBe(false);
  });
});

describe("mockApi settings", () => {
  const KEY = "mbox-viewer.settings";
  const DEFAULT_MCP = { enabled: false, token: null, allowed_mailboxes: [], allow_writes: false, export_dir: null };
  const DEFAULT_UPDATES = { check: false, skipped: null, last_checked: null };
  const settingsWith = (language: Language, mcp: Partial<McpSettings> = {}): Settings => ({
    language,
    mcp: { ...DEFAULT_MCP, ...mcp },
    updates: { ...DEFAULT_UPDATES },
  });

  it("defaults to the system language and a disabled MCP server when nothing is stored", async () => {
    expect(await mockApi.getSettings()).toEqual(settingsWith("system"));
  });

  it("persists the settings in localStorage and returns the stored value", async () => {
    expect(await mockApi.setSettings(settingsWith("fr"))).toEqual(settingsWith("fr"));
    expect(JSON.parse(window.localStorage.getItem(KEY) ?? "null")).toEqual(settingsWith("fr"));
    expect(await mockApi.getSettings()).toEqual(settingsWith("fr"));
  });

  it("ignores corrupted or unknown stored values", async () => {
    window.localStorage.setItem(KEY, "{not json");
    expect(await mockApi.getSettings()).toEqual(settingsWith("system"));
    window.localStorage.setItem(KEY, JSON.stringify({ language: "de" }));
    expect(await mockApi.getSettings()).toEqual(settingsWith("system"));
    // v0.3 file without the mcp object, or a malformed token: MCP stays disabled
    window.localStorage.setItem(KEY, JSON.stringify({ language: "fr" }));
    expect(await mockApi.getSettings()).toEqual(settingsWith("fr"));
    window.localStorage.setItem(KEY, JSON.stringify({ language: "en", mcp: { enabled: true, token: "1234" } }));
    expect(await mockApi.getSettings()).toEqual(settingsWith("en"));
  });

  it("onOpenSettings subscribes without ever firing", async () => {
    const cb = vi.fn();
    const off = await mockApi.onOpenSettings(cb);
    off();
    expect(cb).not.toHaveBeenCalled();
  });
});

describe("mockApi MCP settings (mirror of the backend rules)", () => {
  const HEX64 = /^[0-9a-f]{64}$/;
  const base = (): Promise<Settings> => mockApi.getSettings();

  it("enabling generates a 64-hex token; an incoming token is always ignored", async () => {
    const chosen = "a".repeat(64);
    const off = await mockApi.setSettings({ ...(await base()), mcp: { ...(await base()).mcp, token: chosen } });
    expect(off.mcp.token).toBeNull();
    const on = await mockApi.setSettings({ ...off, mcp: { ...off.mcp, enabled: true, token: chosen } });
    expect(on.mcp.enabled).toBe(true);
    expect(on.mcp.token).toMatch(HEX64);
    expect(on.mcp.token).not.toBe(chosen);
    const again = await mockApi.setSettings({ ...on, mcp: { ...on.mcp, token: "b".repeat(64) } });
    expect(again.mcp.token).toBe(on.mcp.token);
    expect((await base()).mcp.token).toBe(on.mcp.token);
  });

  it("two enablings give different tokens (random source)", async () => {
    const a = await mockApi.setSettings({ ...(await base()), mcp: { ...(await base()).mcp, enabled: true } });
    resetMock();
    window.localStorage.clear();
    const b = await mockApi.setSettings({ ...(await base()), mcp: { ...(await base()).mcp, enabled: true } });
    expect(a.mcp.token).not.toBe(b.mcp.token);
  });

  it("disabling keeps the token, so re-enabling keeps every client configuration valid", async () => {
    const on = await mockApi.setSettings({ ...(await base()), mcp: { ...(await base()).mcp, enabled: true } });
    const off = await mockApi.setSettings({ ...on, mcp: { ...on.mcp, enabled: false, token: null } });
    expect(off.mcp).toMatchObject({ enabled: false, token: on.mcp.token });
    const back = await mockApi.setSettings({ ...off, mcp: { ...off.mcp, enabled: true } });
    expect(back.mcp.token).toBe(on.mcp.token);
  });

  it("regenerateMcpToken replaces the token and keeps the rest of the settings", async () => {
    const on = await mockApi.setSettings({
      language: "fr",
      mcp: { enabled: true, token: null, allowed_mailboxes: ["mock-1"], allow_writes: true, export_dir: "/Users/emma/Exports" },
      updates: { check: false, skipped: null, last_checked: null },
    });
    const next = await mockApi.regenerateMcpToken();
    expect(next.mcp.token).toMatch(HEX64);
    expect(next.mcp.token).not.toBe(on.mcp.token);
    expect(next).toEqual({ ...on, mcp: { ...on.mcp, token: next.mcp.token } });
    expect(await base()).toEqual(next);
  });

  it("stores the mailbox ids without duplicates and the writes flag", async () => {
    const s = await mockApi.setSettings({ ...(await base()), mcp: { ...(await base()).mcp, allowed_mailboxes: ["x", "y", "x"], allow_writes: true } });
    expect(s.mcp.allowed_mailboxes).toEqual(["x", "y"]);
    expect(s.mcp.allow_writes).toBe(true);
  });

  it("export_dir: an absolute path or null is stored, anything else is rejected with invalid_export_dir", async () => {
    const dir = await mockApi.pickDirectory();
    expect(dir).toMatch(/^\//);
    const ok = await mockApi.setSettings({ ...(await base()), mcp: { ...(await base()).mcp, export_dir: dir } });
    expect(ok.mcp.export_dir).toBe(dir);
    for (const bad of ["relative/dir", "", "/tmp/a\nb", "~/Exports"]) {
      await expect(mockApi.setSettings({ ...(await base()), mcp: { ...(await base()).mcp, export_dir: bad } })).rejects.toMatchObject({
        kind: "other",
        code: "invalid_export_dir",
      });
    }
    expect((await base()).mcp.export_dir).toBe(dir);
    expect((await mockApi.setSettings({ ...(await base()), mcp: { ...(await base()).mcp, export_dir: null } })).mcp.export_dir).toBeNull();
  });

  it("mcpConfigSnippets passes the token through the environment, never through argv", async () => {
    const on = await mockApi.setSettings({ ...(await base()), mcp: { ...(await base()).mcp, enabled: true } });
    const token = on.mcp.token ?? "";
    const s = await mockApi.mcpConfigSnippets();
    expect(s.executable).toMatch(/^\/Applications\/.+mbox-viewer$/);
    expect(s.args).toEqual(["--mcp"]);
    expect(JSON.parse(s.claude_desktop_json)).toEqual({
      mcpServers: { "mbox-viewer": { command: s.executable, args: ["--mcp"], env: { MBOX_VIEWER_MCP_TOKEN: token } } },
    });
    // same format as the backend (src-tauri/src/mcp/snippets.rs): POSIX single quotes, --scope user
    expect(s.claude_code_command).toBe(`claude mcp add --scope user mbox-viewer -e MBOX_VIEWER_MCP_TOKEN=${token} -- '${s.executable}' --mcp`);
    expect(s.generic_command).toBe(`MBOX_VIEWER_MCP_TOKEN=${token} '${s.executable}' --mcp`);
    expect(s.executable_warning).toBeNull();
  });

  it("export_dir: the disk root is rejected like in the backend", async () => {
    await expect(mockApi.setSettings({ ...(await base()), mcp: { ...(await base()).mcp, export_dir: "/" } })).rejects.toMatchObject({
      code: "invalid_export_dir",
    });
  });

  it("mcpConfigSnippets fails while no token exists", async () => {
    await expect(mockApi.mcpConfigSnippets()).rejects.toMatchObject({ kind: "other" });
  });

  it("mcpConfigSnippets: the bundle is exported from the app", async () => {
    await mockApi.setSettings({ ...(await base()), mcp: { ...(await base()).mcp, enabled: true } });
    expect((await mockApi.mcpConfigSnippets()).bundle_hint).toBe("export");
  });

  it("exportMcpBundle returns the written .mcpb path while MCP is on", async () => {
    await mockApi.setSettings({ ...(await base()), mcp: { ...(await base()).mcp, enabled: true } });
    await expect(mockApi.exportMcpBundle()).resolves.toBe(MOCK_BUNDLE_PATH);
    expect(MOCK_BUNDLE_PATH).toMatch(/\.mcpb$/);
  });

  it("exportMcpBundle fails with the coded mcp_disabled error while MCP is off", async () => {
    await expect(mockApi.exportMcpBundle()).rejects.toMatchObject({ kind: "other", code: "mcp_disabled", params: {} });
    const on = await mockApi.setSettings({ ...(await base()), mcp: { ...(await base()).mcp, enabled: true } });
    await mockApi.setSettings({ ...on, mcp: { ...on.mcp, enabled: false } });
    await expect(mockApi.exportMcpBundle()).rejects.toMatchObject({ code: "mcp_disabled" });
  });

  it("revealMcpAuditLog resolves without doing anything", async () => {
    await expect(mockApi.revealMcpAuditLog()).resolves.toBeUndefined();
  });
});
