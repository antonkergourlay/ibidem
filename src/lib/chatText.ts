// Text of a chat answer: a small subset of Markdown (paragraphs, lists, headings, bold, code) and
// the references to emails (`[M3]`, `[M1, M4]`, `(M2)`). Parsed into plain data, rendered as React
// elements: nothing a model writes ever becomes HTML, a link or an image.

export type Inline =
  | { kind: "text"; text: string }
  | { kind: "bold"; children: Inline[] }
  | { kind: "code"; text: string }
  | { kind: "refs"; refs: string[] };

export type Block = { kind: "p" | "h"; content: Inline[] } | { kind: "ul" | "ol"; items: Inline[][] };

const INLINE = /\*\*(.+?)\*\*|`([^`]+)`|[[(]\s*(M\d+(?:\s*[,;\u2013-]?\s*(?:et\s+|and\s+)?M\d+)*)\s*[\])]/gi;

export function parseInline(text: string): Inline[] {
  const out: Inline[] = [];
  let last = 0;
  for (const m of text.matchAll(INLINE)) {
    if (m.index > last) out.push({ kind: "text", text: text.slice(last, m.index) });
    if (m[1] !== undefined) out.push({ kind: "bold", children: parseInline(m[1]) });
    else if (m[2] !== undefined) out.push({ kind: "code", text: m[2] });
    else out.push({ kind: "refs", refs: (m[3] ?? "").toUpperCase().match(/M\d+/g) ?? [] });
    last = m.index + m[0].length;
  }
  if (last < text.length) out.push({ kind: "text", text: text.slice(last) });
  return out;
}

export function parseAnswer(text: string): Block[] {
  const blocks: Block[] = [];
  let paragraph: string[] = [];
  const flush = () => {
    if (paragraph.length > 0) blocks.push({ kind: "p", content: parseInline(paragraph.join("\n")) });
    paragraph = [];
  };
  for (const line of text.split("\n")) {
    const heading = /^#{1,6}\s+(.*)$/.exec(line);
    const item = /^\s*(?:([-*•])|\d+[.)])\s+(.*)$/.exec(line);
    if (heading) {
      flush();
      blocks.push({ kind: "h", content: parseInline(heading[1] ?? "") });
    } else if (item) {
      flush();
      const kind = item[1] ? "ul" : "ol";
      const previous = blocks[blocks.length - 1];
      const content = parseInline(item[2] ?? "");
      if (previous?.kind === kind) previous.items.push(content);
      else blocks.push({ kind, items: [content] });
    } else if (line.trim() === "") flush();
    else paragraph.push(line.trim());
  }
  flush();
  return blocks;
}

/** `qwen3.5:9b` → `Qwen 3.5 9B`; `ministral-3:8b` → `Ministral 3 8B`; `gemma4:12b-it-qat` → `Gemma 4 12B`. */
export function modelLabel(name: string): string {
  const [base = name, tag = ""] = name.split(":");
  const short = base.split("/").pop() ?? base;
  const words = short.replace(/([a-z])(\d)/gi, "$1 $2").split(/[-_\s]+/);
  const title = words.map((w) => w.charAt(0).toUpperCase() + w.slice(1)).join(" ");
  const size = tag === "latest" ? "" : tag.replace(/-it-qat$/, "").replace(/(\d)([bm])\b/i, (_, n: string, u: string) => n + u.toUpperCase());
  return size ? `${title} ${size}` : title;
}

/** The answer as plain text, to paste elsewhere: no bold marks, no references. */
export function plainAnswer(text: string): string {
  return text.replace(/\*\*|__/g, "").replace(/ ?\[M\d+(?:[,; ]+M\d+)*\]/gi, "");
}
