import { describe, expect, it } from "vitest";
import {
  addFacet,
  facetChips,
  facetTerms,
  hasFacet,
  isClickedFilter,
  monthLabel,
  nextMonth,
  periodYears,
  removeFacet,
  setPeriod,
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

describe("quick filters and period", () => {
  it("reads and writes the quick filters", () => {
    expect(addFacet("atlas", { kind: "flag", value: "is:unread" })).toBe("atlas is:unread");
    expect(facetChips("is:unread atlas HAS:attachment -is:starred")).toEqual([
      { kind: "flag", value: "is:unread" },
      { kind: "flag", value: "has:attachment" },
    ]);
  });

  it("tells a clicked filter from a typed search", () => {
    for (const q of ["label:Invoices", 'tag:"To review" is:unread', 'folder:"Trips" after:2026/03/01 before:2026/04/01']) expect(isClickedFilter(q), q).toBe(true);
    for (const q of ["", "to:emma", "label:Invoices energy", "label:a OR label:b"]) expect(isClickedFilter(q), q).toBe(false);
  });

  it("replaces the period instead of adding a second one", () => {
    const year: Facet = { kind: "year", value: "2025" };
    const q = setPeriod("atlas after:2026/03/01 before:2026/04/01", year);
    expect(q).toBe("atlas after:2025/01/01 before:2026/01/01");
    expect(facetChips(q)).toEqual([year]);
    expect(setPeriod(q, march)).toBe("atlas after:2026/03/01 before:2026/04/01");
    expect(setPeriod(q, null)).toBe("atlas");
    // January is not a year
    expect(facetChips("after:2025/01/01 before:2025/02/01")).toEqual([{ kind: "month", value: "2025-01" }]);
  });

  it("lists the years and their months, newest first", () => {
    const buckets = [
      { key: "2025-12", count: 1 },
      { key: "2026-01", count: 2 },
      { key: "2026-03", count: 4 },
      { key: "nonsense", count: 3 },
    ];
    const years = periodYears(buckets, true, 2010);
    expect(years.map((y) => [y.year, y.count])).toEqual([["2026", 6], ["2025", 1]]);
    expect(years[0]?.months.map((m) => m.key)).toEqual(["2026-03", "2026-01"]);
    // counts cut by the backend: the older years are offered without a number
    expect(periodYears(buckets, false, 2023).map((y) => [y.year, y.count])).toEqual([["2026", 6], ["2025", null], ["2024", null], ["2023", null]]);
    expect(periodYears([], true, null)).toEqual([]);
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
