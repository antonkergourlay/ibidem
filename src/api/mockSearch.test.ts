import { describe, expect, it } from "vitest";
import { buildMainMessages } from "./mockData";
import { pushUnique } from "./mockMessages";
import { mockSearch, mockSimilar, mockStatistics } from "./mockSearch";
import type { Warning } from "./types";

const NOW = new Date(2026, 11, 1, 18, 0).getTime();
const messages = buildMainMessages(NOW);
const subjects = (q: string, sort: "date_desc" | "relevance" = "date_desc") =>
  mockSearch(messages, q, 0, 200, sort, NOW).items.map((m) => m.subject);

describe("mockSearch", () => {
  it("empty query → all messages, newest first", () => {
    const r = mockSearch(messages, "", 0, 200, "date_desc", NOW);
    expect(r.total).toBe(messages.length);
    const dates = r.items.map((m) => m.date ?? 0);
    expect([...dates].sort((x, y) => y - x)).toEqual(dates);
  });

  it("free text ignores accents and case", () => {
    expect(subjects("RESUME")).toEqual(subjects("résumé"));
    expect(subjects("resume").length).toBeGreaterThanOrEqual(3);
  });

  it("from:, to:, subject:, has:attachment, label:, is: operators", () => {
    expect(subjects("from:liam").every((s) => s.length > 0)).toBe(true);
    expect(mockSearch(messages, "from:liam", 0, 200, "date_desc", NOW).items.every((m) =>
      m.from.some((f) => f.address?.startsWith("liam")),
    )).toBe(true);
    expect(subjects("to:michael")).toContain("Re: Q3 report: draft for review");
    expect(subjects("subject:invoice")).toEqual(["Your invoice #2024-118 is ready"]);
    expect(mockSearch(messages, "has:attachment", 0, 200, "date_desc", NOW).items.every((m) => m.has_attachment)).toBe(true);
    expect(subjects('label:"Category Promotions"')).toHaveLength(2);
    expect(mockSearch(messages, "is:unread", 0, 200, "date_desc", NOW).items.every((m) => m.labels.includes("Unread"))).toBe(true);
    expect(subjects("in:sent").every((s) => s.startsWith("Re:"))).toBe(true);
  });

  it("negation and exact phrases", () => {
    const withAtt = subjects("has:attachment").length;
    const withoutPdf = subjects("has:attachment -filename:pdf").length;
    expect(withoutPdf).toBeLessThan(withAtt);
    expect(subjects('"indexes inverted"')).toEqual([]);
    expect(subjects('"inverted indexes"').length).toBeGreaterThan(0);
  });

  it("OR and unknown operator (warning)", () => {
    expect(subjects("subject:cornwall OR subject:christmas").length).toBe(6);
    const r = mockSearch(messages, "foo:bar", 0, 10, "date_desc", NOW);
    expect(r.warnings).toEqual([
      { code: "unknown_operator", params: { op: "foo" }, message: 'Unknown operator "foo:" (searched as text)' },
    ]);
  });

  it("pagination, highlight_terms and snippet with <b>", () => {
    const p1 = mockSearch(messages, "", 0, 10, "date_desc", NOW);
    const p2 = mockSearch(messages, "", 10, 10, "date_desc", NOW);
    expect(p1.items).toHaveLength(10);
    expect(p2.items[0]?.id).not.toBe(p1.items[0]?.id);
    const r = mockSearch(messages, "tantivy", 0, 10, "relevance", NOW);
    expect(r.highlight_terms).toContain("tantivy");
    expect(r.items[0]?.subject).toMatch(/tantivy/);
    // the snippet comes from the body: null if the term only appears in the subject
    const withSnippet = r.items.filter((m) => m.snippet !== null);
    expect(withSnippet.length).toBeGreaterThan(0);
    expect(withSnippet.every((m) => /<b>tantivy<\/b>/i.test(m.snippet ?? ""))).toBe(true);
  });

  it("dates and sizes", () => {
    expect(mockSearch(messages, "newer_than:1d", 0, 200, "date_desc", NOW).items.every((m) => (m.date ?? 0) > NOW / 1000 - 86400)).toBe(true);
    expect(mockSearch(messages, "larger:2M", 0, 200, "date_desc", NOW).items.every((m) => m.size > 2 * 1024 * 1024)).toBe(true);
    expect(subjects("before:2000/01/01")).toEqual([]);
    // like the Rust parser: no decimals, condition ignored with a warning
    const decimal = mockSearch(messages, "larger:1.5M", 0, 200, "date_desc", NOW);
    expect(decimal.warnings).toEqual([
      { code: "invalid_size", params: { op: "larger", value: "1.5M" }, message: 'Invalid size for larger: "1.5M"' },
    ]);
    expect(decimal.total).toBe(messages.length);
    expect(mockSearch(messages, "larger:1536K", 0, 200, "date_desc", NOW).items.every((m) => m.size > 1536 * 1024)).toBe(true);
    expect(mockSearch(messages, "smaller:10MB", 0, 200, "date_desc", NOW).warnings).toEqual([]);
  });

  it("every warning carries the code, params and English text of docs/messages.md", () => {
    const warnings = (q: string) => mockSearch(messages, q, 0, 10, "date_desc", NOW).warnings;
    expect(warnings('subject:""')).toEqual([
      { code: "missing_value", params: { op: "subject" }, message: "Missing value for subject: (ignored)" },
    ]);
    expect(warnings("has:wings")).toEqual([
      { code: "unsupported_value", params: { op: "has", value: "wings" }, message: 'Unsupported value for has: "wings" (ignored)' },
    ]);
    expect(warnings("is:sleepy")).toEqual([
      { code: "unsupported_value", params: { op: "is", value: "sleepy" }, message: 'Unsupported value for is: "sleepy" (ignored)' },
    ]);
    expect(warnings("after:someday")).toEqual([
      { code: "invalid_date", params: { op: "after", value: "someday" }, message: 'Invalid date for after: "someday"' },
    ]);
    expect(warnings("newer_than:soon")).toEqual([
      { code: "invalid_duration", params: { op: "newer_than", value: "soon" }, message: 'Invalid duration for newer_than: "soon"' },
    ]);
  });

  it("warnings are deduplicated by (code, params)", () => {
    const r = mockSearch(messages, "foo:a foo:b bar:c larger:x larger:x", 0, 10, "date_desc", NOW);
    expect(r.warnings.map((w) => [w.code, w.params])).toEqual([
      ["unknown_operator", { op: "foo" }],
      ["unknown_operator", { op: "bar" }],
      ["invalid_size", { op: "larger", value: "x" }],
    ]);
  });

  it("dedup of `other` warnings keeps distinct free texts", () => {
    const list: Warning[] = [];
    pushUnique(list, { code: "other", params: {}, message: "First text" });
    pushUnique(list, { code: "other", params: {}, message: "Second text" });
    pushUnique(list, { code: "other", params: {}, message: "First text" });
    expect(list.map((w) => w.message)).toEqual(["First text", "Second text"]);
  });
});

describe("mockSearch: attachment text (v0.6)", () => {
  const search = (q: string) => mockSearch(messages, q, 0, 200, "date_desc", NOW);

  it("free text also finds words found only in an attachment, flagged attachment_match", () => {
    const r = search("percentile");
    expect(r.items.map((m) => m.subject)).toEqual(["Q3 report: draft for review"]);
    expect(r.items[0]?.attachment_match).toBe(true);
    // the snippet comes from the attachment text when the body has no match
    expect(r.items[0]?.snippet).toContain("<b>percentile</b>");
  });

  it("a match in the body or subject is not an attachment match", () => {
    const r = search("cornwall");
    expect(r.items.length).toBeGreaterThan(0);
    expect(r.items.every((m) => m.attachment_match === false)).toBe(true);
    // "search performance" is both in the body and in the attachment of the Q3 report
    const both = search('"search performance"');
    expect(both.items.find((m) => m.subject === "Q3 report: draft for review")?.attachment_match).toBe(false);
  });

  it("attachment: searches the attachment text only, with phrases", () => {
    expect(search("attachment:gearbox").items.map((m) => m.subject)).toEqual(["Kickoff meeting: Atlas project"]);
    expect(search('attachment:"412 kilowatt"').items.map((m) => m.subject)).toEqual(["Your invoice #2024-118 is ready"]);
    // a word of the body only is not in the attachments
    expect(search("attachment:cornwall").total).toBe(0);
    expect(search("attachment:gearbox").items[0]?.attachment_match).toBe(true);
    expect(search("attachment:gearbox").highlight_terms).toContain("gearbox");
  });

  it("attachment: without a value is a missing_value warning", () => {
    expect(search("attachment:").warnings.map((w) => w.code)).toEqual(["missing_value"]);
  });
});

describe("mockStatistics (get_statistics)", () => {
  it("counts the results by sender address, largest first, with the total", () => {
    const s = mockStatistics(messages, "", "sender", 3, NOW);
    expect(s.group_by).toBe("sender");
    expect(s.total).toBe(messages.length);
    expect(s.buckets).toHaveLength(3);
    const counts = s.buckets.map((b) => b.count);
    expect([...counts].sort((x, y) => y - x)).toEqual(counts);
    expect(s.buckets.every((b) => b.key === b.key.toLowerCase() && b.key.includes("@"))).toBe(true);
    const top = s.buckets[0];
    if (!top) throw new Error("bucket expected");
    expect(mockSearch(messages, `from:"${top.key}"`, 0, 200, "date_desc", NOW).total).toBe(top.count);
  });

  it("narrows the counts to the query", () => {
    const s = mockStatistics(messages, "from:sophie", "sender", 20, NOW);
    expect(s.buckets).toEqual([{ key: "sophie.laurent@gmail.com", count: s.total }]);
  });

  it("every month bucket counts what its after:/before: filter finds (local time)", () => {
    for (const b of mockStatistics(messages, "", "month", 100, NOW).buckets) {
      const [y, m] = b.key.split("-").map(Number) as [number, number];
      const next = m === 12 ? `${y + 1}/01` : `${y}/${String(m + 1).padStart(2, "0")}`;
      const q = `after:${y}/${String(m).padStart(2, "0")}/01 before:${next}/01`;
      expect(mockSearch(messages, q, 0, 200, "date_desc", NOW).total).toBe(b.count);
    }
  });

  it("a quoted full address matches that address only", () => {
    const address = messages[0]?.summary.from[0]?.address ?? "";
    const longer = messages.map((m) => ({
      ...m,
      summary: { ...m.summary, from: [{ name: null, address: `john.${address}` }] },
    }));
    expect(mockSearch([...messages, ...longer], `from:"${address}"`, 0, 500, "date_desc", NOW).total).toBe(
      mockSearch(messages, `from:"${address}"`, 0, 500, "date_desc", NOW).total,
    );
  });

  it("groups by domain, label and month", () => {
    const domains = mockStatistics(messages, "", "domain", 100, NOW);
    expect(domains.buckets.find((b) => b.key === "brightline.example")?.count).toBeGreaterThan(1);
    const labels = mockStatistics(messages, "", "label", 100, NOW);
    expect(labels.buckets.find((b) => b.key === "Category Promotions")?.count).toBe(2);
    const months = mockStatistics(messages, "", "month", 100, NOW);
    expect(months.buckets.every((b) => /^\d{4}-\d{2}$/.test(b.key))).toBe(true);
    const keys = months.buckets.map((b) => b.key);
    expect([...keys].sort()).toEqual(keys);
    expect(months.buckets.reduce((n, b) => n + b.count, 0)).toBe(messages.length);
  });

  it("month buckets keep the most recent months when limited; weekday keys are 1 to 7", () => {
    const all = mockStatistics(messages, "", "month", 100, NOW).buckets;
    const two = mockStatistics(messages, "", "month", 2, NOW).buckets;
    expect(two).toEqual(all.slice(-2));
    const days = mockStatistics(messages, "", "weekday", 100, NOW).buckets;
    expect(days.every((b) => /^[1-7]$/.test(b.key))).toBe(true);
  });

  it("clamps the limit to 1..100", () => {
    expect(mockStatistics(messages, "", "sender", 0, NOW).buckets).toHaveLength(1);
    expect(mockStatistics(messages, "", "sender", 1000, NOW).buckets.length).toBeLessThanOrEqual(100);
  });
});

describe("mockSimilar (search_similar)", () => {
  const q3 = messages.find((m) => m.summary.subject === "Q3 report: draft for review");

  it("returns messages sharing words with the message, itself excluded", () => {
    if (!q3) throw new Error("message expected");
    const similar = mockSimilar(messages, q3.summary.id, 5);
    expect(similar.length).toBeGreaterThan(0);
    expect(similar.length).toBeLessThanOrEqual(5);
    expect(similar.some((m) => m.id === q3.summary.id)).toBe(false);
    expect(similar.map((m) => m.subject)).toContain("Re: Q3 report: draft for review");
  });

  it("excludes copies of the message (same Message-ID) and caps the limit at 50", () => {
    if (!q3) throw new Error("message expected");
    const copy = { ...q3, summary: { ...q3.summary, id: 9999 } };
    const similar = mockSimilar([...messages, copy], q3.summary.id, 1000);
    expect(similar.some((m) => m.id === 9999)).toBe(false);
    expect(similar.length).toBeLessThanOrEqual(50);
  });

  it("unknown message: no result", () => {
    expect(mockSimilar(messages, 123456, 5)).toEqual([]);
  });
});
