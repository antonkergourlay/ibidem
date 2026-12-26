// Facets of the current results (senders, periods, labels, quick filters): the query operators they stand for,
// adding and removing them with AND semantics, and the chips shown for the facets of a query.

import type { StatisticsBucket } from "../api/types";
import { splitTerms } from "./query";

export type FacetKind = "sender" | "month" | "year" | "label" | "flag";

/** Quick filters: the query term is the value itself. */
export const FLAGS = ["is:unread", "has:attachment", "is:starred"] as const;

/**
 * A facet value: a sender address, a month (`YYYY-MM`, local time like `after:`), a year (`YYYY`),
 * a Gmail label or one of FLAGS.
 */
export interface Facet {
  kind: FacetKind;
  value: string;
}

const MONTH_RE = /^(\d{4})-(\d{2})$/;

function clean(value: string): string {
  return value.replace(/"/g, "").trim();
}

function parseMonth(key: string): { y: number; m: number } | null {
  const match = MONTH_RE.exec(key);
  if (!match) return null;
  const y = Number(match[1]);
  const m = Number(match[2]);
  return m >= 1 && m <= 12 ? { y, m } : null;
}

function monthKey(y: number, m: number): string {
  return `${String(y).padStart(4, "0")}-${String(m).padStart(2, "0")}`;
}

/** Month after `key` (`YYYY-MM`), or null if `key` is not a month. */
export function nextMonth(key: string): string | null {
  const p = parseMonth(key);
  if (!p) return null;
  return p.m === 12 ? monthKey(p.y + 1, 1) : monthKey(p.y, p.m + 1);
}

function dateOf(key: string): string {
  return `${key.replace("-", "/")}/01`;
}

function yearAfter(year: string): string {
  return String(Number(year) + 1).padStart(4, "0");
}

/** Query terms of a facet: `from:"…"`, `label:"…"`, the flag, or `after:` and `before:` around the period. */
export function facetTerms(f: Facet): string[] {
  if (f.kind === "sender") return [`from:"${clean(f.value)}"`];
  if (f.kind === "label") return [`label:"${clean(f.value)}"`];
  if (f.kind === "flag") return [f.value];
  if (f.kind === "year") return /^\d{4}$/.test(f.value) ? [`after:${f.value}/01/01`, `before:${yearAfter(f.value)}/01/01`] : [];
  const next = nextMonth(f.value);
  if (!next) return [];
  return [`after:${dateOf(f.value)}`, `before:${dateOf(next)}`];
}

/** Comparison key of a term: quotes and case ignored (like `queryHasTerm`). */
function termKey(term: string): string {
  return term.replace(/"/g, "").toLowerCase();
}

interface ScannedTerm {
  text: string;
  /** At parenthesis and brace depth 0, without any bracket or `|` of its own outside quotes. */
  plain: boolean;
}

interface Scan {
  terms: ScannedTerm[];
  /** The query has an `OR` (or `|`) outside any group: appending a term would not narrow all of it. */
  topLevelOr: boolean;
}

function scan(query: string): Scan {
  let depth = 0;
  let topLevelOr = false;
  const terms = splitTerms(query.trim()).map((text) => {
    const startDepth = depth;
    let ownSyntax = false;
    let quoted = false;
    for (const c of text) {
      if (c === '"') quoted = !quoted;
      else if (quoted) continue;
      else if (c === "(" || c === "{") {
        depth++;
        ownSyntax = true;
      } else if (c === ")" || c === "}") {
        depth = Math.max(0, depth - 1);
        ownSyntax = true;
      } else if (c === "|") {
        ownSyntax = true;
        if (startDepth === 0 && depth === 0) topLevelOr = true;
      }
    }
    if (text === "OR" && startDepth === 0) topLevelOr = true;
    return { text, plain: startDepth === 0 && !ownSyntax };
  });
  return { terms, topLevelOr };
}

/** Keys of the terms that filter the whole query (AND), or none when it has a top-level OR. */
function andKeys(query: string): Set<string> {
  const s = scan(query);
  if (s.topLevelOr) return new Set();
  return new Set(s.terms.filter((x) => x.plain).map((x) => termKey(x.text)));
}

/** True if every term of the facet filters the whole query. */
export function hasFacet(query: string, f: Facet): boolean {
  const terms = facetTerms(f);
  if (terms.length === 0) return false;
  const keys = andKeys(query);
  return terms.every((x) => keys.has(termKey(x)));
}

/**
 * Adds the facet to the query with AND semantics: a query with a top-level OR is put in
 * parentheses first, the terms already there are not repeated.
 */
export function addFacet(query: string, f: Facet): string {
  const q = query.trim();
  const terms = facetTerms(f);
  if (terms.length === 0 || hasFacet(q, f)) return q;
  const s = scan(q);
  const base = s.topLevelOr ? `(${q})` : q;
  const keys = andKeys(base);
  const missing = terms.filter((x) => !keys.has(termKey(x)));
  return [base, ...missing].filter(Boolean).join(" ");
}

/** Removes the terms of the facet that filter the whole query. */
export function removeFacet(query: string, f: Facet): string {
  const remove = new Set(facetTerms(f).map(termKey));
  const s = scan(query);
  return s.terms
    .filter((x) => s.topLevelOr || !x.plain || !remove.has(termKey(x.text)))
    .map((x) => x.text)
    .join(" ");
}

/** Adds the facet, or removes it when the query already has it. */
export function toggleFacet(query: string, f: Facet): string {
  return hasFacet(query, f) ? removeFacet(query, f) : addFacet(query, f);
}

/** Removes the month and year filters of the query. */
export function withoutPeriod(query: string): string {
  return facetChips(query)
    .filter(isPeriod)
    .reduce((q, f) => removeFacet(q, f), query);
}

/** Replaces the period of the query; null: every date. */
export function setPeriod(query: string, period: Facet | null): string {
  const q = withoutPeriod(query);
  return period ? addFacet(q, period) : q;
}

/** True if the query holds only what a click writes: labels, tags, folders and the filters above. */
export function isClickedFilter(query: string): boolean {
  const typed = facetChips(query).reduce(removeFacet, query);
  return query.trim() !== "" && splitTerms(typed).every((x) => /^(label|tag|folder):./i.test(x));
}

export function isPeriod(f: Facet): boolean {
  return f.kind === "month" || f.kind === "year";
}

const QUOTED_RE = /^(from|label):"([^"]+)"$/i;
const DATE_RE = /^(after|before):(\d{4})\/(\d{2})\/01$/i;

/** Facets of the query (the forms `facetTerms` writes), in query order. */
export function facetChips(query: string): Facet[] {
  const s = scan(query);
  if (s.topLevelOr) return [];
  const plain = s.terms.filter((x) => x.plain).map((x) => x.text);
  const befores = new Set(
    plain
      .map((x) => DATE_RE.exec(x))
      .filter((m): m is RegExpExecArray => m !== null && (m[1] ?? "").toLowerCase() === "before")
      .map((m) => `${m[2]}-${m[3]}`),
  );
  const out: Facet[] = [];
  for (const term of plain) {
    const quoted = QUOTED_RE.exec(term);
    if (quoted) {
      const value = (quoted[2] ?? "").trim();
      if (value) out.push({ kind: (quoted[1] ?? "").toLowerCase() === "from" ? "sender" : "label", value });
      continue;
    }
    const flag = FLAGS.find((x) => x === term.toLowerCase());
    if (flag) {
      out.push({ kind: "flag", value: flag });
      continue;
    }
    const date = DATE_RE.exec(term);
    if (!date || (date[1] ?? "").toLowerCase() !== "after") continue;
    const key = `${date[2]}-${date[3]}`;
    const next = nextMonth(key);
    if (next && befores.has(next)) out.push({ kind: "month", value: key });
    else if (date[3] === "01" && befores.has(`${yearAfter(date[2] ?? "")}-01`)) out.push({ kind: "year", value: date[2] ?? "" });
  }
  return out;
}

/** "March 2026" (`long`) or "Mar 2026" (`short`) for a `YYYY-MM` key, in `locale`; the key itself if invalid. */
export function monthLabel(key: string, locale: string, month: "long" | "short" = "long"): string {
  const p = parseMonth(key);
  if (!p) return key;
  const date = new Date(Date.UTC(p.y, p.m - 1, 1));
  try {
    return new Intl.DateTimeFormat(locale, { month, year: "numeric", timeZone: "UTC" }).format(date);
  } catch {
    return key;
  }
}

export interface PeriodYear {
  year: string;
  /** Messages of the year, null when the counts do not cover all of it. */
  count: number | null;
  /** Months with messages, newest first. */
  months: StatisticsBucket[];
}

/**
 * Years and months offered by the period filter, newest first. `complete` is false when the
 * backend cut the oldest months: the years from `firstYear` on are then offered without a count.
 */
export function periodYears(buckets: readonly StatisticsBucket[], complete: boolean, firstYear: number | null): PeriodYear[] {
  const byYear = new Map<number, StatisticsBucket[]>();
  for (const b of buckets) {
    const p = parseMonth(b.key);
    if (p && b.count > 0) byYear.set(p.y, [...(byYear.get(p.y) ?? []), b]);
  }
  const known = [...byYear.keys()].sort((a, b) => b - a);
  const oldest = known[known.length - 1];
  if (oldest === undefined) return [];
  const years = known.map((y): PeriodYear => {
    const months = (byYear.get(y) ?? []).sort((a, b) => (a.key < b.key ? 1 : -1));
    return { year: String(y), count: complete || y !== oldest ? months.reduce((n, b) => n + b.count, 0) : null, months };
  });
  if (!complete && firstYear !== null) for (let y = oldest - 1; y >= firstYear; y--) years.push({ year: String(y), count: null, months: [] });
  return years;
}
