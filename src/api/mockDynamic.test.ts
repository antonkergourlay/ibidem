// Dynamic folders and export in the mock (v0.7): same rules and codes as the backend contract
// (docs/contracts.md, "Dynamic folders and export (v0.7)"; docs/messages.md).

import { beforeEach, describe, expect, it } from "vitest";
import { MOCK_EXPORT_DIR, mockApi, resetMock } from "./mock";
import { MockAnnotations, annotationTermValues } from "./mockAnnotations";

async function mainId(): Promise<string> {
  const [mb] = await mockApi.listMailboxes();
  if (!mb) throw new Error("mailbox expected");
  return mb.id;
}

async function folderNamed(mailboxId: string, name: string) {
  const f = (await mockApi.getAnnotations(mailboxId)).folders.find((x) => x.name === name);
  if (!f) throw new Error(`folder ${name} expected`);
  return f;
}

describe("annotationTermValues", () => {
  it("lists the values of the folder: terms (negated, quoted, typographic quotes)", () => {
    expect(annotationTermValues('folder:"A b" -folder:C from:x folder:“D”', "folder")).toEqual(["A b", "C", "D"]);
    expect(annotationTermValues('tag:x "folder:not a term"', "folder")).toEqual([]);
  });
});

describe("MockAnnotations: dynamic folders", () => {
  const run = (ids: number[]) => () => ids;

  it("a dynamic folder is filled by its query and fresh until something changes", () => {
    const ann = new MockAnnotations(() => 10);
    const id = ann.createDynamicFolder("Mine", "tag:T", run([1, 2, 3]));
    const f = ann.view("m").folders[0];
    expect(f).toMatchObject({ id, kind: "dynamic", query: "tag:T", count: 3 });
    // optional fields omitted when absent, like the backend
    expect(f && "stale" in f).toBe(false);
    expect(f && "refresh_error" in f).toBe(false);
    expect(typeof f?.refreshed_at).toBe("number");
    const tag = ann.createTag("T", 0);
    expect(ann.view("m").folders[0]?.stale).toBe(true);
    ann.setMessageTags([4], [tag], []);
    expect(ann.syncDynamic(run([1, 4]))).toEqual([id]);
    expect(ann.view("m").folders[0]).toMatchObject({ count: 2 });
    expect(ann.view("m").folders[0]?.stale).toBeUndefined();
    // nothing changed: no query runs
    expect(ann.syncDynamic(run([9]))).toEqual([]);
    expect(ann.view("m").folders[0]?.count).toBe(2);
  });

  it("a query without tag: or folder: terms does not depend on the annotations", () => {
    const ann = new MockAnnotations(() => 10);
    ann.createDynamicFolder("Plain", "from:x", run([1]));
    ann.createTag("T", 0);
    expect(ann.view("m").folders[0]?.stale).toBeUndefined();
  });

  it("an assignment with no effect does not make dynamic folders stale", () => {
    const ann = new MockAnnotations(() => 10);
    const tag = ann.createTag("T", 0);
    ann.setMessageTags([1], [tag], []);
    ann.createDynamicFolder("D", "tag:T", run([1]));
    ann.setMessageTags([1], [tag], []);
    expect(ann.view("m").folders[0]?.stale).toBeUndefined();
  });

  it("a new index generation makes dynamic folders stale", () => {
    let generation = 1;
    const ann = new MockAnnotations(() => 10, () => generation);
    ann.createDynamicFolder("D", "x", run([1]));
    generation = 2;
    expect(ann.view("m").folders[0]?.stale).toBe(true);
  });

  it("refuses an empty query, a self reference (name or id) and a cycle", () => {
    const ann = new MockAnnotations(() => 10);
    expect(() => ann.createDynamicFolder("D", "  ", run([]))).toThrow(expect.objectContaining({ code: "dynamic_folder_query_empty" }));
    expect(() => ann.createDynamicFolder("D", 'folder:"d"', run([]))).toThrow(
      expect.objectContaining({ code: "dynamic_folder_self_reference", params: { name: "D" } }),
    );
    const a = ann.createDynamicFolder("A", "folder:B", run([]));
    expect(() => ann.setFolderQuery(a, `folder:${a}`, run([]))).toThrow(expect.objectContaining({ code: "dynamic_folder_self_reference" }));
    expect(() => ann.createDynamicFolder("B", "folder:A", run([]))).toThrow(expect.objectContaining({ code: "dynamic_folder_cycle" }));
    expect(ann.view("m").folders.map((f) => f.name)).toEqual(["A"]);
  });

  it("refuses a query over 2,000 characters and names shaped like ids", () => {
    const ann = new MockAnnotations(() => 10);
    expect(() => ann.createDynamicFolder("D", "x".repeat(2001), run([]))).toThrow(
      expect.objectContaining({ code: "dynamic_folder_query_too_long", params: { max: "2000" } }),
    );
    expect(() => ann.createFolder("f_c362dd", null)).toThrow(expect.objectContaining({ code: "name_reserved", params: { name: "f_c362dd" } }));
    expect(() => ann.createTag("T_0A", 0)).toThrow(expect.objectContaining({ code: "name_reserved" }));
    ann.createFolder("f_report", null);
    // names compare in NFC
    ann.createFolder("Caf\u00e9", null);
    expect(() => ann.createFolder("CAFE\u0301", null)).toThrow(expect.objectContaining({ code: "folder_exists" }));
  });

  it("refreshes the folders a dynamic folder depends on first", () => {
    const ann = new MockAnnotations(() => 10);
    const order: string[] = [];
    const b = ann.createDynamicFolder("B", "tag:T", run([1, 2]));
    ann.createDynamicFolder("A", "folder:B", () => [...(ann.folderMembers("B") ?? [])]);
    ann.createTag("T", 0);
    const refreshed = ann.syncDynamic((q) => {
      order.push(q);
      return q === "tag:T" ? [1, 2, 3] : [...(ann.folderMembers("B") ?? [])];
    });
    expect(order).toEqual(["tag:T", "folder:B"]);
    expect(refreshed[0]).toBe(b);
    expect(ann.view("m").folders.map((f) => [f.name, f.count, f.stale])).toEqual([
      ["A", 3, undefined],
      ["B", 3, undefined],
    ]);
    // a manual refresh of B whose messages change: A, which depends on it, becomes stale
    ann.refreshDynamic(b, run([1]));
    expect(ann.view("m").folders.map((f) => [f.name, f.count, f.stale])).toEqual([
      ["A", 3, true],
      ["B", 1, undefined],
    ]);
  });

  it("above the cap: creation refused, a failed refresh is recorded and keeps the previous messages", () => {
    const ann = new MockAnnotations(() => 600_000);
    const many = Array.from({ length: 500_001 }, (_, i) => i);
    expect(() => ann.createDynamicFolder("Big", "x", () => many)).toThrow(expect.objectContaining({ code: "folder_cap" }));
    const id = ann.createDynamicFolder("Big", "x", run([1]));
    // a failed refresh is not thrown: it comes back in refresh_error
    ann.refreshDynamic(id, () => many);
    expect(ann.view("m").folders[0]).toMatchObject({ count: 1, refresh_error: { code: "folder_cap", params: { count: "500001", max: "500000" } } });
    ann.refreshDynamic(id, run([1, 2]));
    expect(ann.view("m").folders[0]).toMatchObject({ count: 2 });
    expect(ann.view("m").folders[0]?.refresh_error).toBeUndefined();
  });

  it("membership of a dynamic folder cannot be edited by hand; set_folder_query needs a dynamic folder", () => {
    const ann = new MockAnnotations(() => 10);
    const d = ann.createDynamicFolder("D", "x", run([1]));
    const s = ann.createFolder("S", null);
    const notEditable = expect.objectContaining({ code: "dynamic_folder_not_editable", params: { name: "D" } });
    expect(() => ann.addToFolder(d, [2])).toThrow(notEditable);
    expect(() => ann.removeFromFolder(d, [1])).toThrow(notEditable);
    expect(() => ann.addSearchResults(d, [2])).toThrow(notEditable);
    expect(() => ann.setFolderQuery(s, "x", run([]))).toThrow(expect.objectContaining({ code: "folder_not_dynamic", params: { name: "S" } }));
    expect(() => ann.refreshDynamic(s, run([]))).toThrow(expect.objectContaining({ code: "folder_not_dynamic" }));
  });

  it("renaming a folder rewrites the queries of the dynamic folders that use it", () => {
    const ann = new MockAnnotations(() => 10);
    const s = ann.createFolder("Old", null);
    ann.createDynamicFolder("D", "folder:Old -tag:x", run([]));
    ann.renameFolder(s, "New");
    expect(ann.view("m").folders.find((f) => f.name === "D")?.query).toBe('folder:"New" -tag:x');
  });
});

describe("mockApi: dynamic folders", () => {
  beforeEach(() => resetMock());

  it("create, stale after a tag change, sync, manual refresh, edit the query", async () => {
    const id = await mainId();
    const folder = await mockApi.createDynamicFolder(id, "Atlas review", 'tag:"Client Atlas" tag:"To review"');
    expect(folder.kind).toBe("dynamic");
    expect(folder.stale).toBeUndefined();
    const before = folder.count;
    const atlas = (await mockApi.search(id, 'tag:"Client Atlas" -tag:"To review"', 0, 1)).items[0];
    if (!atlas) throw new Error("message expected");
    const view = await mockApi.getAnnotations(id);
    const review = view.tags.find((x) => x.name === "To review");
    if (!review) throw new Error("tag expected");
    await mockApi.setMessageTags(id, [atlas.id], [review.id], []);
    expect((await folderNamed(id, "Atlas review")).stale).toBe(true);
    const folders = await mockApi.syncDynamicFolders(id);
    expect(folders.find((f) => f.id === folder.id)).toMatchObject({ count: before + 1 });
    expect(folders.find((f) => f.id === folder.id)?.stale).toBeUndefined();
    expect(folders.some((f) => f.name === "Trips" && f.kind === "static")).toBe(true);
    // folder: searches see the stored membership
    expect((await mockApi.search(id, 'folder:"Atlas review"', 0, 50)).total).toBe(before + 1);

    const refreshed = await mockApi.refreshDynamicFolder(id, folder.id);
    expect(refreshed.count).toBe(before + 1);
    const edited = await mockApi.setFolderQuery(id, folder.id, 'tag:"Client Atlas"');
    expect(edited.query).toBe('tag:"Client Atlas"');
    expect(edited.count).toBe((await mockApi.search(id, 'tag:"Client Atlas"', 0, 1)).total);
  });

  it("previewQueryCount gives the total and the warnings", async () => {
    const id = await mainId();
    const r = await mockApi.previewQueryCount(id, "label:Invoices folder:Nope");
    expect(r.total).toBe(0);
    expect(r.warnings.map((w) => w.code)).toContain("unknown_folder");
    expect((await mockApi.previewQueryCount(id, "label:Invoices")).total).toBe(5);
  });

  it("add_to_folder on a dynamic folder is refused with its code", async () => {
    const id = await mainId();
    const folder = await mockApi.createDynamicFolder(id, "Invoices", "label:Invoices");
    await expect(mockApi.addToFolder(id, folder.id, [0])).rejects.toMatchObject({ code: "dynamic_folder_not_editable" });
  });
});

describe("mockApi: export", () => {
  beforeEach(() => resetMock());

  it("exports a folder, ids or a query and returns the count and a size", async () => {
    const id = await mainId();
    const trips = await folderNamed(id, "Trips");
    const path = await mockApi.pickExportPath("Trips.mbox", "mbox");
    expect(path).toBe(`${MOCK_EXPORT_DIR}/Trips.mbox`);
    if (!path) throw new Error("path expected");
    const r = await mockApi.exportMessagesToFile(id, { folder_id: trips.id }, "mbox", path);
    expect(r).toMatchObject({ path, messages: trips.count });
    expect(r.bytes).toBeGreaterThan(0);
    expect((await mockApi.exportMessagesToFile(id, { ids: [0, 1, 1, 9999] }, "eml_zip", `${MOCK_EXPORT_DIR}/x.zip`)).messages).toBe(2);
    expect((await mockApi.exportMessagesToFile(id, { query: "label:Invoices" }, "mbox", `${MOCK_EXPORT_DIR}/i.mbox`)).messages).toBe(5);
  });

  it("refuses an empty selection, an unknown folder and the mailbox file as destination", async () => {
    const id = await mainId();
    const [mb] = await mockApi.listMailboxes();
    await expect(mockApi.exportMessagesToFile(id, { query: "zzzznothing" }, "mbox", `${MOCK_EXPORT_DIR}/e.mbox`)).rejects.toMatchObject({ code: "export_empty" });
    await expect(mockApi.exportMessagesToFile(id, { folder_id: "f_nope" }, "mbox", `${MOCK_EXPORT_DIR}/e.mbox`)).rejects.toMatchObject({ code: "folder_not_found" });
    await expect(mockApi.exportMessagesToFile(id, { ids: [0] }, "mbox", mb?.path ?? "")).rejects.toMatchObject({
      code: "export_destination_mailbox",
      params: { name: mb?.name },
    });
    await expect(mockApi.exportMessagesToFile(id, { ids: [0] }, "mbox", "relative.mbox")).rejects.toMatchObject({ code: "export_destination_refused" });
  });

  it("reveals only a file it exported", async () => {
    const id = await mainId();
    await expect(mockApi.revealExportedFile(`${MOCK_EXPORT_DIR}/other.mbox`)).rejects.toMatchObject({ code: "export_destination_refused" });
    await mockApi.exportMessagesToFile(id, { ids: [0] }, "mbox", `${MOCK_EXPORT_DIR}/one.mbox`);
    await expect(mockApi.revealExportedFile(`${MOCK_EXPORT_DIR}/one.mbox`)).resolves.toBeUndefined();
  });
});
