import { describe, expect, it } from "vitest";
import type { FolderInfo } from "../api/types";
import { isDynamic, staticFolders } from "./folders";

const folder = (id: string, kind: FolderInfo["kind"]): FolderInfo => ({ id, name: id, query: null, count: 0, created_at: 0, kind });

describe("folder kinds", () => {
  it("tells a dynamic folder from a static one", () => {
    expect(isDynamic(folder("a", "static"))).toBe(false);
    expect(isDynamic(folder("b", "dynamic"))).toBe(true);
  });

  it("staticFolders keeps the folders whose messages are edited by hand", () => {
    expect(staticFolders([folder("a", "static"), folder("b", "dynamic"), folder("c", "static")]).map((f) => f.id)).toEqual(["a", "c"]);
  });
});
