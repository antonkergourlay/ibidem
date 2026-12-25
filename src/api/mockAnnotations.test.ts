import { beforeEach, describe, expect, it } from "vitest";
import { mockApi, resetMock } from "./mock";
import { buildMainMessages } from "./mockData";
import { MockAnnotations, renameAnnotationTerm } from "./mockAnnotations";
import { mockSearch } from "./mockSearch";

async function mainId(): Promise<string> {
  const [mb] = await mockApi.listMailboxes();
  if (!mb) throw new Error("mailbox expected");
  return mb.id;
}

describe("mock: annotations", () => {
  beforeEach(() => resetMock());

  it("pre-fills two tags and a folder, sorted by name, with counters", async () => {
    const id = await mainId();
    const v = await mockApi.getAnnotations(id);
    expect(v.mailbox_id).toBe(id);
    // backend order: lowercase name, code point order (the UI sorts again according to the language)
    expect(v.tags.map((t) => t.name)).toEqual(["Client Atlas", "To review"]);
    expect(v.tags.every((t) => t.count > 0 && t.color >= 0 && t.color < 16)).toBe(true);
    expect(v.folders).toHaveLength(1);
    expect(v.folders[0]).toMatchObject({ name: "Trips", query: "subject:cornwall", count: 4 });
  });

  it("unknown mailbox → mailbox_not_found", async () => {
    await expect(mockApi.getAnnotations("nope")).rejects.toMatchObject({ kind: "mailbox_not_found" });
  });

  it("createTag validates the name (empty, too long, case-insensitive duplicate) and the color", async () => {
    const id = await mainId();
    await expect(mockApi.createTag(id, "   ", 0)).rejects.toMatchObject({ kind: "other" });
    await expect(mockApi.createTag(id, "x".repeat(61), 0)).rejects.toMatchObject({ kind: "other" });
    await expect(mockApi.createTag(id, "client atlas", 0)).rejects.toMatchObject({ kind: "other", message: 'A tag named "client atlas" already exists' });
    await expect(mockApi.createTag(id, "Ok", 16)).rejects.toMatchObject({ kind: "other" });
    await expect(mockApi.createTag(id, "Ok", 1.5)).rejects.toMatchObject({ kind: "other" });
    const v = await mockApi.createTag(id, "  Urgent ", 0);
    expect(v.tags.find((t) => t.name === "Urgent")).toMatchObject({ color: 0, count: 0 });
    expect(v.tags.map((t) => t.name)).toEqual(["Client Atlas", "To review", "Urgent"]);
    await expect(mockApi.createTag(id, 'Say "yes"', 0)).rejects.toMatchObject({ message: "The name cannot contain quotation marks" });
    await expect(mockApi.createFolder(id, "« Archives »", null)).rejects.toMatchObject({ kind: "other" });
    await expect(mockApi.createTag(id, "a\u0007b", 0)).rejects.toMatchObject({ message: "The name cannot contain control characters" });
    // Rust order: name, then color, then uniqueness
    await expect(mockApi.createTag(id, "client atlas", 99)).rejects.toMatchObject({ message: "Invalid color: 99 (expected 0 to 15)" });
    await expect(mockApi.createTag(id, "x".repeat(61), 0)).rejects.toMatchObject({ message: "The name cannot exceed 60 characters" });
    await expect(mockApi.createTag(id, "  ", 0)).rejects.toMatchObject({ message: "The name cannot be empty" });
    // exactly 60 characters: accepted
    await expect(mockApi.createTag(id, "é".repeat(60), 2)).resolves.toBeTruthy();
  });

  it("errors carry the code and params of docs/messages.md", async () => {
    const id = await mainId();
    const err = (code: string, params: Record<string, string>, message: string) => ({ kind: "other", code, params, message });
    await expect(mockApi.createTag(id, "  ", 0)).rejects.toEqual(err("name_empty", {}, "The name cannot be empty"));
    await expect(mockApi.createTag(id, "x".repeat(61), 0)).rejects.toEqual(
      err("name_too_long", { max: "60" }, "The name cannot exceed 60 characters"),
    );
    await expect(mockApi.createTag(id, "a\u0007b", 0)).rejects.toEqual(
      err("name_control_chars", {}, "The name cannot contain control characters"),
    );
    await expect(mockApi.createTag(id, 'Say "yes"', 0)).rejects.toEqual(err("name_quotes", {}, "The name cannot contain quotation marks"));
    await expect(mockApi.createTag(id, "client atlas", 0)).rejects.toEqual(
      err("tag_exists", { name: "client atlas" }, 'A tag named "client atlas" already exists'),
    );
    await expect(mockApi.createFolder(id, "TRIPS", null)).rejects.toEqual(
      err("folder_exists", { name: "TRIPS" }, 'A folder named "TRIPS" already exists'),
    );
    await expect(mockApi.createTag(id, "Ok", 16)).rejects.toEqual(
      err("invalid_color", { color: "16", max: "15" }, "Invalid color: 16 (expected 0 to 15)"),
    );
    await expect(mockApi.updateTag(id, "t_absent", { color: 1 })).rejects.toEqual(
      err("tag_not_found", { id: "t_absent" }, "Tag not found: t_absent"),
    );
    await expect(mockApi.renameFolder(id, "f_absent", "x")).rejects.toEqual(
      err("folder_not_found", { id: "f_absent" }, "Folder not found: f_absent"),
    );
    const ann = new MockAnnotations(() => 600_000);
    const fid = ann.createFolder("Big", null);
    expect(() => ann.addSearchResults(fid, Array.from({ length: 500_001 }, (_, i) => i))).toThrow(
      expect.objectContaining({ code: "folder_cap", params: { count: "500001", max: "500000" } }),
    );
  });

  it("updateTag: missing fields unchanged; renaming with a case change is allowed", async () => {
    const id = await mainId();
    const tag = (await mockApi.getAnnotations(id)).tags.find((t) => t.name === "Client Atlas");
    if (!tag) throw new Error("tag expected");
    let v = await mockApi.updateTag(id, tag.id, { color: 3 });
    expect(v.tags.find((t) => t.id === tag.id)).toMatchObject({ name: tag.name, color: 3 });
    v = await mockApi.updateTag(id, tag.id, { name: tag.name.toUpperCase() });
    expect(v.tags.find((t) => t.id === tag.id)?.name).toBe(tag.name.toUpperCase());
    await expect(mockApi.updateTag(id, tag.id, { name: "TO REVIEW" })).rejects.toMatchObject({ kind: "other" });
    await expect(mockApi.updateTag(id, "t_absent", { color: 1 })).rejects.toMatchObject({ kind: "other", message: "Tag not found: t_absent" });
  });

  it("setMessageTags: adds/removes, ignores unknown ids, unknown tag → error", async () => {
    const id = await mainId();
    const v0 = await mockApi.createTag(id, "Read", 4);
    const tagId = v0.tags.find((t) => t.name === "Read")?.id ?? "";
    let v = await mockApi.setMessageTags(id, [0, 1, 99999, -1], [tagId], []);
    expect(v.tags.find((t) => t.id === tagId)?.count).toBe(2);
    const detail = await mockApi.getMessage(id, 1);
    expect(detail.summary.tag_ids).toContain(tagId);
    v = await mockApi.setMessageTags(id, [1], [], [tagId]);
    expect(v.tags.find((t) => t.id === tagId)?.count).toBe(1);
    await expect(mockApi.setMessageTags(id, [0], ["t_absent"], [])).rejects.toMatchObject({ kind: "other" });
  });

  it("deleteTag removes the tag from every message", async () => {
    const id = await mainId();
    const tag = (await mockApi.getAnnotations(id)).tags[0];
    if (!tag) throw new Error("tag expected");
    const v = await mockApi.deleteTag(id, tag.id);
    expect(v.tags.some((t) => t.id === tag.id)).toBe(false);
    const r = await mockApi.search(id, "", 0, 200);
    expect(r.items.some((m) => m.tag_ids.includes(tag.id))).toBe(false);
  });

  it("folders: create, add (idempotent), remove, rename, delete", async () => {
    const id = await mainId();
    let v = await mockApi.createFolder(id, "Archives", null);
    const folder = v.folders.find((f) => f.name === "Archives");
    expect(folder).toMatchObject({ query: null, count: 0 });
    const fid = folder?.id ?? "";
    v = await mockApi.addToFolder(id, fid, [2, 3, 3]);
    v = await mockApi.addToFolder(id, fid, [2]);
    expect(v.folders.find((f) => f.id === fid)?.count).toBe(2);
    v = await mockApi.removeFromFolder(id, fid, [3, 3]);
    expect(v.folders.find((f) => f.id === fid)?.count).toBe(1);
    await expect(mockApi.renameFolder(id, fid, "trips")).rejects.toMatchObject({ kind: "other", message: 'A folder named "trips" already exists' });
    v = await mockApi.renameFolder(id, fid, "Filed");
    expect(v.folders.map((f) => f.name)).toEqual(["Filed", "Trips"]);
    v = await mockApi.deleteFolder(id, fid);
    expect(v.folders.map((f) => f.name)).toEqual(["Trips"]);
    expect((await mockApi.getMessage(id, 2)).summary.folder_ids).toEqual([]);
    await expect(mockApi.addToFolder(id, "f_absent", [0])).rejects.toMatchObject({ kind: "other", message: "Folder not found: f_absent" });
  });

  it("addSearchToFolder adds ALL the results (beyond one page)", async () => {
    const id = await mainId();
    let v = await mockApi.createFolder(id, "Everything", "");
    const fid = v.folders.find((f) => f.name === "Everything")?.id ?? "";
    v = await mockApi.addSearchToFolder(id, fid, "");
    expect(v.folders.find((f) => f.id === fid)?.count).toBe(45);
    // empty or blank query → null (like the Rust code)
    expect(v.folders.find((f) => f.id === fid)?.query).toBeNull();
    const r = await mockApi.search(id, 'folder:"everything"', 0, 10);
    expect(r.total).toBe(45);
    expect(r.items.every((m) => m.folder_ids.includes(fid))).toBe(true);
  });

  it("createFolder: query cleaned up; cap reserved to addSearchToFolder (Rust message)", async () => {
    const ann = new MockAnnotations(() => 600_000);
    const fid = ann.createFolder("Big", "  from:a  ");
    expect(ann.view("x").folders[0]?.query).toBe("from:a");
    expect(() => ann.addSearchResults(fid, Array.from({ length: 500_001 }, (_, i) => i))).toThrow(
      expect.objectContaining({ kind: "other", message: "Too many results (500 001) for a folder (max 500 000)" }),
    );
    expect(ann.view("x").folders[0]?.count).toBe(0);
    ann.addToFolder(fid, Array.from({ length: 500_001 }, (_, i) => i));
    expect(ann.view("x").folders[0]?.count).toBe(500_001);
  });

  it("sorts by name (lowercase, code points) then by id, like the Rust code", () => {
    const ann = new MockAnnotations(() => 1);
    ann.createTag("b", 0);
    ann.createTag("\u{1F600}", 0);
    ann.createTag("\uFF5E", 0);
    ann.createTag("A", 0);
    expect(ann.view("x").tags.map((t) => t.name)).toEqual(["A", "b", "\uFF5E", "\u{1F600}"]);
  });

  it("mailbox not ready: CRUD allowed, assignments refused (index error)", async () => {
    const [path] = await mockApi.pickMailFiles();
    const info = await mockApi.openMailbox(path ?? "");
    expect(info.status).toBe("indexing");
    const v = await mockApi.createTag(info.id, "Draft", 3);
    const tag = v.tags.find((x) => x.name === "Draft")?.id ?? "";
    await expect(mockApi.setMessageTags(info.id, [0], [tag], [])).rejects.toMatchObject({
      kind: "index",
      message: 'mailbox "Projects 2019" is not ready (indexing)',
      code: "mailbox_not_ready",
      params: { name: "Projects 2019", status: "indexing" },
    });
    const f = await mockApi.createFolder(info.id, "Later", null);
    const fid = f.folders[0]?.id ?? "";
    await expect(mockApi.addToFolder(info.id, fid, [0])).rejects.toMatchObject({ kind: "index" });
    await expect(mockApi.addSearchToFolder(info.id, fid, "")).rejects.toMatchObject({ kind: "index" });
  });

  it("annotations are specific to each mailbox and removed with it", async () => {
    const id = await mainId();
    await mockApi.createTag(id, "Personal", 5);
    await mockApi.removeMailbox(id);
    await expect(mockApi.getAnnotations(id)).rejects.toMatchObject({ kind: "mailbox_not_found" });
  });
});

describe("mockSearch: tag: / folder:", () => {
  const NOW = new Date(2026, 11, 1, 18, 0).getTime();
  const messages = buildMainMessages(NOW);
  const ann = new MockAnnotations(() => messages.length);
  const urgent = ann.createTag("Urgent", 0);
  const perso = ann.createTag("Home and family", 5);
  const folder = ann.createFolder("Filed", null);
  ann.setMessageTags([0, 1, 2], [urgent], []);
  ann.setMessageTags([2, 3], [perso], []);
  ann.addToFolder(folder, [1, 2, 4]);
  const ids = (q: string) =>
    mockSearch(messages, q, 0, 200, "date_asc", NOW, ann)
      .items.map((m) => m.id)
      .sort((a, b) => a - b);

  it("case ignored, word or phrase", () => {
    expect(ids("tag:urgent")).toEqual([0, 1, 2]);
    expect(ids('tag:"HOME AND FAMILY"')).toEqual([2, 3]);
    expect(ids('folder:"filed"')).toEqual([1, 2, 4]);
  });

  it("negation and combination", () => {
    expect(ids("tag:urgent -tag:\"home and family\"")).toEqual([0, 1]);
    expect(ids("tag:urgent folder:filed")).toEqual([1, 2]);
    expect(ids("tag:urgent OR folder:filed")).toEqual([0, 1, 2, 4]);
    expect(ids("-folder:filed").length).toBe(messages.length - 3);
  });

  it("unknown name → no results and a warning; the name is not highlighted", () => {
    const r = mockSearch(messages, "tag:nonexistent", 0, 10, "date_desc", NOW, ann);
    expect(r.total).toBe(0);
    // same text as `AnnotationStore::resolve_query` (Rust), without duplicates
    expect(r.warnings).toEqual([{ code: "unknown_tag", params: { name: "nonexistent" }, message: 'Unknown tag: "nonexistent"' }]);
    const f = mockSearch(messages, "folder:zz OR folder:zz", 0, 10, "date_desc", NOW, ann);
    expect(f.warnings).toEqual([{ code: "unknown_folder", params: { name: "zz" }, message: 'Unknown folder: "zz"' }]);
    expect(mockSearch(messages, "tag:urgent", 0, 10, "date_desc", NOW, ann).highlight_terms).toEqual([]);
  });

  it("summaries decorated with tag_ids and folder_ids", () => {
    const r = mockSearch(messages, "folder:filed", 0, 10, "date_asc", NOW, ann);
    const m2 = r.items.find((m) => m.id === 2);
    expect(m2?.tag_ids.sort()).toEqual([urgent, perso].sort());
    expect(m2?.folder_ids).toEqual([folder]);
  });

  it("in:/is: recognize the French labels (mirror of the Rust parser)", () => {
    const fr = buildMainMessages(NOW).map((m) => ({
      ...m,
      summary: { ...m.summary, labels: m.summary.labels.map((l) => (l === "Sent" ? "Envoyés" : l === "Unread" ? "Non lus" : l)) },
    }));
    const sent = mockSearch(fr, "in:sent", 0, 200, "date_desc", NOW);
    expect(sent.total).toBeGreaterThan(0);
    expect(sent.items.every((m) => m.labels.includes("Envoyés"))).toBe(true);
    expect(mockSearch(fr, "is:unread", 0, 200, "date_desc", NOW).total).toBeGreaterThan(0);
  });
});

describe("renaming: saved folder queries (mirror of query::rename_annotation_term)", () => {
  beforeEach(() => resetMock());

  it("same cases as the Rust test renaming_annotation_terms_rewrites_only_matching_operator_values", () => {
    const r = renameAnnotationTerm;
    expect(r("-tag:Reviewed from:x", "tag", "reviewed", "Done")).toBe('-tag:"Done" from:x');
    expect(r('(TAG:"reviewed " OR folder:Reviewed) subject:"tag:Reviewed"', "tag", "Reviewed", "To check")).toBe(
      '(TAG:"To check" OR folder:Reviewed) subject:"tag:Reviewed"',
    );
    expect(r("(tag:Reviewed)|tag:«Reviewed» tag:“Reviewed”", "tag", "Reviewed", "Done")).toBe('(tag:"Done")|tag:"Done" tag:"Done"');
    expect(r('from:a tag:"Reviewed', "tag", "Reviewed", "Done")).toBe('from:a tag:"Done"');
    expect(r("folder:Docs tag:Docs", "folder", "docs", "Documents 2026")).toBe('folder:"Documents 2026" tag:Docs');
    for (const untouched of ["tag:Reviewer", "from:tag:Reviewed", "foo:tag:Reviewed", '"tag:Reviewed"', "tag: Reviewed", "tag:", ""]) {
      expect(r(untouched, "tag", "Reviewed", "Done"), untouched).toBeNull();
    }
    expect(r("--tag:Reviewed", "tag", "Reviewed", "Done")).toBe('--tag:"Done"');
  });

  it("renaming a tag rewrites tag: and -tag: in folder queries; the others stay unchanged", async () => {
    const id = await mainId();
    let v = await mockApi.createFolder(id, "Follow-up", '(tag:"client atlas" OR -TAG:Client) from:x');
    v = await mockApi.createFolder(id, "Negative", "-tag:client");
    v = await mockApi.createFolder(id, "Other", "tag:Clients folder:Client");
    const tag = v.tags.find((t) => t.name === "Client Atlas");
    if (!tag) throw new Error("tag expected");
    v = await mockApi.updateTag(id, tag.id, { name: "Client" });
    v = await mockApi.updateTag(id, tag.id, { name: "  Renamed  " });
    const q = (name: string) => v.folders.find((f) => f.name === name)?.query;
    expect(q("Follow-up")).toBe('(tag:"Renamed" OR -TAG:"Renamed") from:x');
    expect(q("Negative")).toBe('-tag:"Renamed"');
    expect(q("Other")).toBe("tag:Clients folder:Client");
    expect(q("Trips")).toBe("subject:cornwall");
    // color only: nothing is rewritten
    v = await mockApi.updateTag(id, tag.id, { color: 2 });
    expect(q("Follow-up")).toBe('(tag:"Renamed" OR -TAG:"Renamed") from:x');
  });

  it("renaming a folder rewrites folder: (including in its own query), not tag:", async () => {
    const id = await mainId();
    let v = await mockApi.createFolder(id, "Combo", "folder:trips -folder:\u201cTrips\u201d tag:Trips");
    const trips = v.folders.find((f) => f.name === "Trips");
    if (!trips) throw new Error("folder expected");
    v = await mockApi.renameFolder(id, trips.id, "Holidays");
    expect(v.folders.find((f) => f.name === "Combo")?.query).toBe('folder:"Holidays" -folder:"Holidays" tag:Trips');
    const combo = v.folders.find((f) => f.name === "Combo");
    if (!combo) throw new Error("folder expected");
    v = await mockApi.renameFolder(id, combo.id, "Combo 2");
    expect(v.folders.find((f) => f.name === "Combo 2")?.query).toBe('folder:"Holidays" -folder:"Holidays" tag:Trips');
  });

  it("rename refused (duplicate): queries unchanged", async () => {
    const id = await mainId();
    let v = await mockApi.createFolder(id, "Follow-up", "tag:client atlas");
    const tag = v.tags.find((t) => t.name === "Client Atlas");
    if (!tag) throw new Error("tag expected");
    await expect(mockApi.updateTag(id, tag.id, { name: "to review" })).rejects.toMatchObject({ kind: "other" });
    v = await mockApi.getAnnotations(id);
    expect(v.folders.find((f) => f.name === "Follow-up")?.query).toBe("tag:client atlas");
  });
});
