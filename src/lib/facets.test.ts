import { describe, expect, it } from "vitest";
import {
  addFacet,
  facetChips,
  facetTerms,
  hasFacet,
  monthLabel,
  monthStrip,
  nextMonth,
  removeFacet,
  toggleFacet,
  type Facet,
} from "./facets";

const liam: Facet = { kind: "sender", value: "liam.walker@brightline.example" };
const march: Facet = { kind: "month", value: "2026-03" };
const inbox: Facet = { kind: "label", value: "Category Promotions" };

describe("facet terms", () => {
  it("builds one operator per sender and label, a date range per month", () => {
    expect(facetTerms(liam)).toEqual(['from:"liam.walker@brightline.example"']);
    expect(facetTerms(inbox)).toEqual(['label:"Category Promotions"']);
    expect(facetTerms(march)).toEqual(["after:2026/03/01", "before:2026/04/01"]);
    expect(facetTerms({ kind: "month", value: "2026-12" })).toEqual(["after:2026/12/01", "before:2027/01/01"]);
  });

  it("drops quotation marks from the value", () => {
    expect(facetTerms({ kind: "label", value: 'My "big" label' })).toEqual(['label:"My big label"']);
  });

  it("nextMonth rolls over the year", () => {
    expect(nextMonth("2026-01")).toBe("2026-02");
    expect(nextMonth("2026-12")).toBe("2027-01");
    expect(nextMonth("bad")).toBeNull();
    expect(nextMonth("2026-13")).toBeNull();
  });
});

describe("addFacet (AND semantics)", () => {
  it("appends the operator to the query", () => {
    expect(addFacet("", liam)).toBe('from:"liam.walker@brightline.example"');
    expect(addFacet("atlas", liam)).toBe('atlas from:"liam.walker@brightline.example"');
    expect(addFacet("atlas", march)).toBe("atlas after:2026/03/01 before:2026/04/01");
  });

  it("does not add a facet twice (quotes and case ignored)", () => {
    const q = addFacet("atlas", liam);
    expect(addFacet(q, liam)).toBe(q);
    expect(addFacet('label:"category promotions"', inbox)).toBe('label:"category promotions"');
  });

  it("groups a query with a top-level OR so the facet narrows all of it", () => {
    expect(addFacet("from:sophie OR from:jack", inbox)).toBe('(from:sophie OR from:jack) label:"Category Promotions"');
    expect(addFacet("a | b", inbox)).toBe('(a | b) label:"Category Promotions"');
    expect(addFacet("a|b", inbox)).toBe('(a|b) label:"Category Promotions"');
  });

  it("does not group an OR that is already inside parentheses, braces or quotes", () => {
    expect(addFacet("(a OR b) c", inbox)).toBe('(a OR b) c label:"Category Promotions"');
    expect(addFacet("{a b}", inbox)).toBe('{a b} label:"Category Promotions"');
    expect(addFacet('"this OR that"', inbox)).toBe('"this OR that" label:"Category Promotions"');
  });
});

describe("removeFacet and toggleFacet", () => {
  it("removes every term of the facet and keeps the rest", () => {
    expect(removeFacet('atlas from:"liam.walker@brightline.example" is:unread', liam)).toBe("atlas is:unread");
    expect(removeFacet("atlas after:2026/03/01 before:2026/04/01", march)).toBe("atlas");
    expect(removeFacet("atlas", liam)).toBe("atlas");
  });

  it("hasFacet needs every term of the facet", () => {
    expect(hasFacet("after:2026/03/01 before:2026/04/01", march)).toBe(true);
    expect(hasFacet("after:2026/03/01", march)).toBe(false);
    expect(hasFacet('FROM:"Liam.Walker@brightline.example"', liam)).toBe(true);
  });

  it("toggles a facet in and out of the query", () => {
    const on = toggleFacet("atlas", inbox);
    expect(on).toBe('atlas label:"Category Promotions"');
    expect(toggleFacet(on, inbox)).toBe("atlas");
  });
});

describe("facetChips", () => {
  it("finds the sender, label and month filters of the query, in order", () => {
    const q = 'atlas from:"liam.walker@brightline.example" after:2026/03/01 before:2026/04/01 label:"Category Promotions"';
    expect(facetChips(q)).toEqual([liam, march, inbox]);
  });

  it("ignores loose words, unquoted operators, negations, partial ranges and grouped terms", () => {
    expect(facetChips("atlas from:liam -label:\"Spam\" after:2026/03/01")).toEqual([]);
    expect(facetChips('(from:"a@b.example" OR from:"c@d.example")')).toEqual([]);
    expect(facetChips('x OR from:"a@b.example"')).toEqual([]);
    expect(facetChips('from:"a@b.example" | y')).toEqual([]);
    // a range that is not exactly one month is not a month facet
    expect(facetChips("after:2026/03/01 before:2026/05/01")).toEqual([]);
  });

  it("keeps the chips of an AND group added after an OR query", () => {
    const q = addFacet("from:sophie OR from:jack", inbox);
    expect(facetChips(q)).toEqual([inbox]);
  });
});

describe("monthStrip", () => {
  it("orders the months chronologically, fills the gaps and keeps the newest window", () => {
    const strip = monthStrip(
      [
        { key: "2026-03", count: 4 },
        { key: "2025-12", count: 1 },
        { key: "2026-01", count: 2 },
      ],
      24,
    );
    expect(strip).toEqual([
      { key: "2025-12", count: 1 },
      { key: "2026-01", count: 2 },
      { key: "2026-02", count: 0 },
      { key: "2026-03", count: 4 },
    ]);
  });

  it("caps the strip to the newest months and ignores invalid keys", () => {
    const strip = monthStrip(
      [
        { key: "2020-01", count: 9 },
        { key: "2026-03", count: 4 },
        { key: "nonsense", count: 3 },
      ],
      3,
    );
    expect(strip).toEqual([
      { key: "2026-01", count: 0 },
      { key: "2026-02", count: 0 },
      { key: "2026-03", count: 4 },
    ]);
    expect(monthStrip([], 24)).toEqual([]);
  });
});

describe("monthLabel", () => {
  it("names the month in the interface language, whatever the time zone", () => {
    expect(monthLabel("2026-03", "en")).toBe("March 2026");
    expect(monthLabel("2026-03", "fr")).toBe("mars 2026");
    expect(monthLabel("2026-01", "en", "short")).toBe("Jan 2026");
    expect(monthLabel("garbage", "en")).toBe("garbage");
  });
});
