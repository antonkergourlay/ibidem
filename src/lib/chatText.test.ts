import { describe, expect, it } from "vitest";
import { modelLabel, parseAnswer, parseInline, plainAnswer } from "./chatText";

describe("chat answers", () => {
  it("copies as plain text", () => {
    expect(plainAnswer("**Appuis** : 14 mm [M1].\n- 2,35 millions [M1, M2]")).toBe("Appuis : 14 mm.\n- 2,35 millions");
  });

  it("finds the references to emails and leaves the rest as text", () => {
    expect(parseInline("29,99 € [M1], voir [M2, m3] et (M4).")).toEqual([
      { kind: "text", text: "29,99 € " },
      { kind: "refs", refs: ["M1"] },
      { kind: "text", text: ", voir " },
      { kind: "refs", refs: ["M2", "M3"] },
      { kind: "text", text: " et " },
      { kind: "refs", refs: ["M4"] },
      { kind: "text", text: "." },
    ]);
    expect(parseInline("Un MacBook M1 (2020)")).toEqual([{ kind: "text", text: "Un MacBook M1 (2020)" }]);
    expect(parseInline("18 emails [M1-M24].")).toEqual([
      { kind: "text", text: "18 emails " },
      { kind: "refs", refs: ["M1", "M24"] },
      { kind: "text", text: "." },
    ]);
    expect(parseInline("**Free [M1]**")).toEqual([
      { kind: "bold", children: [{ kind: "text", text: "Free " }, { kind: "refs", refs: ["M1"] }] },
    ]);
  });

  it("splits paragraphs, headings and lists", () => {
    const blocks = parseAnswer("Deux mails :\n- un [M1]\n- deux\n\n1. a\n2) b\n### Fin\nVoilà\nla suite");
    expect(blocks.map((b) => b.kind)).toEqual(["p", "ul", "ol", "h", "p"]);
    expect(blocks[1]).toMatchObject({ items: [{ length: 2 }, { length: 1 }] });
  });

  it("never makes a link or HTML", () => {
    const text = '[clique](https://evil.example) <img src="x">';
    expect(parseInline(text)).toEqual([{ kind: "text", text }]);
  });

  it("names the models", () => {
    expect(modelLabel("qwen3.5:9b")).toBe("Qwen 3.5 9B");
    expect(modelLabel("gemma4:12b-it-qat")).toBe("Gemma 4 12B");
    expect(modelLabel("ministral-3:8b")).toBe("Ministral 3 8B");
    expect(modelLabel("llama3.3:latest")).toBe("Llama 3.3");
    expect(modelLabel("user/my-model:4b-q4")).toBe("My Model 4B-q4");
  });
});
