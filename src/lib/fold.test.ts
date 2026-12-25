import { describe, expect, it } from "vitest";
import { fold, foldWithMap } from "./fold";

describe("fold", () => {
  it("removes accents and case", () => {
    expect(fold("Résumé CAFÉ")).toBe("resume cafe");
    expect(fold("Œuvre Straße")).toBe("oeuvre strasse");
  });

  it("keeps the index mapping to the original string", () => {
    const { folded, map } = foldWithMap("Ça œuvre");
    expect(folded).toBe("ca oeuvre");
    // "o" and "e" of "oe" both point to "œ" (index 3)
    expect(map[3]).toBe(3);
    expect(map[4]).toBe(3);
    expect(map[folded.length]).toBe("Ça œuvre".length);
  });
});
