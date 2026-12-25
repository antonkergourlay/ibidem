// Store: dynamic folders (sync after annotation changes and index refreshes, manual refresh, query
// edits) and export of messages (v0.7), on the mock API.

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { MOCK_EXPORT_DIR, mockApi, resetMock } from "./api/mock";
import { setLang } from "./i18n";
import { resetStore, useStore } from "./store";

const s = () => useStore.getState();
const folderNamed = (name: string) => s().annotations?.folders.find((f) => f.name === name);
const lastToast = () => s().toasts[s().toasts.length - 1];
const tagId = (name: string) => s().annotations?.tags.find((x) => x.name === name)?.id ?? "";

beforeEach(async () => {
  setLang("en");
  resetMock();
  resetStore();
  await s().init();
  await s().loadAnnotations();
});
afterEach(() => vi.restoreAllMocks());

describe("store: dynamic folders", () => {
  it("creates a dynamic folder, which a tag change refreshes through one sync call", async () => {
    const folder = await s().createDynamicFolder("Review", 'tag:"To review"');
    expect(folder.kind).toBe("dynamic");
    expect(folderNamed("Review")).toMatchObject({ kind: "dynamic", count: folder.count });
    // the sync requested by the creation is over
    await s().syncDynamicFolders();

    const sync = vi.spyOn(mockApi, "syncDynamicFolders");
    const other = (await mockApi.search(s().activeMailboxId ?? "", '-tag:"To review"', 0, 1)).items[0]?.id ?? -1;
    await s().setTags([other], [tagId("To review")], []);
    await vi.waitFor(() => expect(folderNamed("Review")?.count).toBe(folder.count + 1));
    expect(folderNamed("Review")?.stale).toBeUndefined();
    expect(sync).toHaveBeenCalledTimes(1);
  });

  it("several mutations in a row are coalesced (one call in flight, at most one more after it)", async () => {
    await s().createDynamicFolder("Review", 'tag:"To review"');
    await vi.waitFor(() => expect(folderNamed("Review")?.stale).toBeUndefined());
    const sync = vi.spyOn(mockApi, "syncDynamicFolders");
    const ids = s().results.slice(0, 3).map((m) => m.id);
    await Promise.all(ids.map((id) => s().setTags([id], [tagId("To review")], [])));
    await s().syncDynamicFolders();
    expect(sync.mock.calls.length).toBeLessThanOrEqual(2);
    expect(folderNamed("Review")?.stale).toBeUndefined();
  });

  it("a folder: view of a dynamic folder follows its refresh", async () => {
    await s().createDynamicFolder("Review", 'tag:"To review"');
    await s().runSearch('folder:"Review"');
    const before = s().total;
    const other = (await mockApi.search(s().activeMailboxId ?? "", '-tag:"To review"', 0, 1)).items[0]?.id ?? -1;
    await s().setTags([other], [tagId("To review")], []);
    await vi.waitFor(() => expect(s().total).toBe(before + 1));
  });

  it("a reindex of the active mailbox syncs the dynamic folders", async () => {
    await s().createDynamicFolder("Review", 'tag:"To review"');
    const sync = vi.spyOn(mockApi, "syncDynamicFolders");
    const mb = s().mailboxes.find((m) => m.id === s().activeMailboxId);
    if (!mb) throw new Error("mailbox expected");
    s().applyMailboxUpdate({ ...mb, indexed_at: (mb.indexed_at ?? 0) + 60 });
    await vi.waitFor(() => expect(sync).toHaveBeenCalled());
  });

  it("manual refresh always runs the query and reports the count", async () => {
    const folder = await s().createDynamicFolder("Review", 'tag:"To review"');
    const refresh = vi.spyOn(mockApi, "refreshDynamicFolder");
    const p = s().refreshFolder(folder.id);
    expect(s().refreshingFolderIds).toContain(folder.id);
    await p;
    expect(refresh).toHaveBeenCalledWith(s().activeMailboxId, folder.id);
    expect(s().refreshingFolderIds).toEqual([]);
    expect(lastToast()?.message).toBe(`“Review” refreshed: ${folder.count} messages`);
  });

  it("a manual refresh that fails reports the failure returned in refresh_error", async () => {
    const folder = await s().createDynamicFolder("Review", 'tag:"To review"');
    vi.spyOn(mockApi, "refreshDynamicFolder").mockResolvedValue({
      ...folder,
      refresh_error: { code: "folder_cap", params: { count: "600000", max: "500000" }, message: "Too many results (600 000) for a folder (max 500 000)" },
    });
    await s().refreshFolder(folder.id);
    expect(lastToast()).toMatchObject({ kind: "error", message: "Too many results (600,000) for a folder (max 500,000)" });
  });

  it("editing the query refreshes the folder and re-runs a view that uses it", async () => {
    const folder = await s().createDynamicFolder("Mine", "label:Invoices");
    await s().runSearch('folder:"Mine"');
    expect(s().total).toBe(5);
    const updated = await s().setFolderQuery(folder.id, 'label:Invoices from:nobody@nowhere.invalid');
    expect(updated.count).toBe(0);
    expect(folderNamed("Mine")).toMatchObject({ query: "label:Invoices from:nobody@nowhere.invalid", count: 0 });
    expect(s().total).toBe(0);
  });

  it("errors keep their code (self reference, membership edited by hand)", async () => {
    await expect(s().createDynamicFolder("Loop", 'folder:"Loop"')).rejects.toMatchObject({ code: "dynamic_folder_self_reference" });
    const folder = await s().createDynamicFolder("Review", 'tag:"To review"');
    await expect(s().addToFolder(folder.id, [0])).rejects.toMatchObject({ code: "dynamic_folder_not_editable" });
  });

  it("previewQueryCount counts the matching messages", async () => {
    expect((await s().previewQueryCount("label:Invoices")).total).toBe(5);
  });
});

describe("store: export", () => {
  it("asks for a destination, shows a busy state, then a toast with the count, the path and a reveal action", async () => {
    const trips = folderNamed("Trips");
    if (!trips) throw new Error("folder expected");
    const pick = vi.spyOn(mockApi, "pickExportPath");
    const reveal = vi.spyOn(mockApi, "revealExportedFile");
    const p = s().exportMessages({ folder_id: trips.id }, "eml_zip", trips.name);
    await vi.waitFor(() => expect(s().exporting).toBe(true));
    const r = await p;
    expect(pick).toHaveBeenCalledWith("Trips.zip", "eml_zip");
    expect(r).toMatchObject({ path: `${MOCK_EXPORT_DIR}/Trips.zip`, messages: trips.count });
    expect(s().exporting).toBe(false);
    const toast = lastToast();
    expect(toast).toMatchObject({ kind: "success", title: `${trips.count} messages exported`, message: `Saved to ${MOCK_EXPORT_DIR}/Trips.zip` });
    toast?.action?.run();
    await vi.waitFor(() => expect(reveal).toHaveBeenCalledWith(`${MOCK_EXPORT_DIR}/Trips.zip`));
  });

  it("a cancelled dialog exports nothing", async () => {
    vi.spyOn(mockApi, "pickExportPath").mockResolvedValue(null);
    const write = vi.spyOn(mockApi, "exportMessagesToFile");
    expect(await s().exportMessages({ ids: [0] }, "mbox", "1 message")).toBeNull();
    expect(write).not.toHaveBeenCalled();
    expect(s().exporting).toBe(false);
  });

  it("an export error is reported with its translated code", async () => {
    vi.spyOn(mockApi, "pickExportPath").mockResolvedValue(`${MOCK_EXPORT_DIR}/x.mbox`);
    expect(await s().exportMessages({ query: "zzzznothing" }, "mbox", "x")).toBeNull();
    expect(lastToast()).toMatchObject({ kind: "error", message: "There are no messages to export." });
    expect(s().exporting).toBe(false);
  });
});
