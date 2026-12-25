import { describe, expect, it } from "vitest";
import { decodeEntities, highlightText, parseSnippet } from "./highlight";

describe("parseSnippet", () => {
  it("splits on <b> and decodes entities", () => {
    expect(parseSnippet("the <b>résumé</b> &amp; the &lt;plan&gt;")).toEqual([
      { text: "the ", hit: false },
      { text: "résumé", hit: true },
      { text: " & the <plan>", hit: false },
    ]);
  });

  it("never produces an active HTML tag", () => {
    const segs = parseSnippet("&lt;script&gt;alert(1)&lt;/script&gt; <i>x</i>");
    expect(segs.map((s) => s.text).join("")).toBe("<script>alert(1)</script> <i>x</i>");
    expect(segs.every((s) => !s.hit)).toBe(true);
  });

  it("tolerates an unclosed tag", () => {
    expect(parseSnippet("a <b>b")).toEqual([
      { text: "a ", hit: false },
      { text: "b", hit: true },
    ]);
  });
});

describe("decodeEntities", () => {
  it("decodes numeric entities", () => {
    expect(decodeEntities("&#233;t&#xE9; &#39;x&#39; &quot;")).toBe("été 'x' \"");
  });
});

describe("highlightText", () => {
  it("highlights regardless of accents and case", () => {
    expect(highlightText("Attached is my Résumé", ["resume"])).toEqual([
      { text: "Attached is my ", hit: false },
      { text: "Résumé", hit: true },
    ]);
  });

  it("highlights only at word starts and merges overlaps", () => {
    const segs = highlightText("planning plan", ["plan", "planning"]);
    expect(segs).toEqual([
      { text: "planning", hit: true },
      { text: " ", hit: false },
      { text: "plan", hit: true },
    ]);
    expect(highlightText("explanation", ["plan"])).toEqual([{ text: "explanation", hit: false }]);
  });

  it("returns the plain text without terms", () => {
    expect(highlightText("abc", [])).toEqual([{ text: "abc", hit: false }]);
  });
});
