// Building text queries (advanced search, labels) and local history.

/** Quotes a value if it contains spaces or syntax characters. */
export function quoteValue(value: string): string {
  const v = value.replace(/"/g, "").trim();
  if (v === "" || /[\s:(){}]/.test(v)) return `"${v}"`;
  return v;
}

export function labelTerm(label: string): string {
  return `label:${quoteValue(label)}`;
}

/** Splits into terms while respecting quotes ("a b" stays a single term). */
export function splitTerms(input: string): string[] {
  return input.match(/-?(?:[^\s"]*"[^"]*"?|[^\s"]+)/g) ?? [];
}

/** Appends `term` to the query unless it is already there. */
export function addTermToQuery(query: string, term: string): string {
  const q = query.trim();
  if (splitTerms(q).includes(term)) return q;
  return q ? `${q} ${term}` : term;
}

/** Comparison key of a term: quotes and case ignored (the index folds case). */
function termKey(term: string): string {
  return term.replace(/"/g, "").toLowerCase();
}

/** True if the query contains `term` (quotes and case ignored). */
export function queryHasTerm(query: string, term: string): boolean {
  const key = termKey(term);
  return splitTerms(query).some((x) => termKey(x) === key);
}

/**
 * Sidebar selection of a label, tag or folder term. Plain click (`combine` false): the query
 * becomes exactly `term`, or empty if `term` already was the whole query. Combine click
 * (Cmd/Ctrl/Shift): toggles `term` in the query and keeps the rest (implicit AND).
 */
export function selectTerm(query: string, term: string, combine: boolean): string {
  const terms = splitTerms(query.trim());
  const key = termKey(term);
  if (!combine) return terms.length === 1 && termKey(terms[0] ?? "") === key ? "" : term;
  if (terms.some((x) => termKey(x) === key)) return terms.filter((x) => termKey(x) !== key).join(" ");
  return addTermToQuery(query, term);
}

interface ModifierState {
  metaKey: boolean;
  ctrlKey: boolean;
  shiftKey: boolean;
}

/** Cmd (macOS), Ctrl (Windows) or Shift held: the click combines instead of selecting. */
export function isCombineEvent(e: ModifierState): boolean {
  return e.metaKey || e.ctrlKey || e.shiftKey;
}

/**
 * Click and keyboard handlers of a sidebar item. Enter/Space without modifier fall back to the
 * native button click (plain selection); with a modifier they combine.
 */
export function sidebarSelectHandlers(onSelect: (combine: boolean) => void) {
  return {
    onClick: (e: ModifierState) => onSelect(isCombineEvent(e)),
    onKeyDown: (e: ModifierState & { key: string; preventDefault(): void }) => {
      if ((e.key === "Enter" || e.key === " ") && isCombineEvent(e)) {
        e.preventDefault();
        onSelect(true);
      }
    },
  };
}

export type SizeOp = "larger" | "smaller";
export type SizeUnit = "M" | "K" | "";

export interface AdvancedCriteria {
  from: string;
  to: string;
  subject: string;
  hasWords: string;
  notWords: string;
  sizeOp: SizeOp;
  size: string;
  sizeUnit: SizeUnit;
  /** YYYY-MM-DD (value of an <input type="date">). */
  after: string;
  before: string;
  hasAttachment: boolean;
}

export function emptyCriteria(): AdvancedCriteria {
  return {
    from: "",
    to: "",
    subject: "",
    hasWords: "",
    notWords: "",
    sizeOp: "larger",
    size: "",
    sizeUnit: "M",
    after: "",
    before: "",
    hasAttachment: false,
  };
}

function dateValue(iso: string): string | null {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(iso.trim());
  return m ? `${m[1]}/${m[2]}/${m[3]}` : null;
}

const UNIT_BYTES: Record<SizeUnit, number> = { "": 1, K: 1024, M: 1024 * 1024 };

/**
  * Size for `larger:`/`smaller:`. The Rust parser only accepts integers: a decimal value is
  * converted to the exact lower unit (1.5M → 1536K, 0.5K → 512), otherwise to bytes.
 */
function sizeValue(size: number, unit: SizeUnit): string | null {
  if (Number.isSafeInteger(size)) return `${size}${unit}`;
  const bytes = Math.max(1, Math.round(size * UNIT_BYTES[unit]));
  if (!Number.isSafeInteger(bytes)) return null;
  if (bytes % UNIT_BYTES.M === 0) return `${bytes / UNIT_BYTES.M}M`;
  if (bytes % UNIT_BYTES.K === 0) return `${bytes / UNIT_BYTES.K}K`;
  return String(bytes);
}

/** Criteria of the "Advanced search" form → text query (like Gmail). */
export function buildAdvancedQuery(c: AdvancedCriteria): string {
  const parts: string[] = [];
  const field = (name: string, value: string) => {
    if (value.trim()) parts.push(`${name}:${quoteValue(value)}`);
  };
  field("from", c.from);
  field("to", c.to);
  field("subject", c.subject);
  if (c.hasWords.trim()) parts.push(c.hasWords.trim());
  for (const term of splitTerms(c.notWords)) {
    const t = term.replace(/^-+/, "");
    if (t && t !== '""') parts.push(`-${t}`);
  }
  if (c.hasAttachment) parts.push("has:attachment");
  const size = Number(c.size.trim().replace(",", "."));
  if (c.size.trim() && Number.isFinite(size) && size > 0) {
    const value = sizeValue(size, c.sizeUnit);
    if (value) parts.push(`${c.sizeOp}:${value}`);
  }
  const after = dateValue(c.after);
  if (after) parts.push(`after:${after}`);
  const before = dateValue(c.before);
  if (before) parts.push(`before:${before}`);
  return parts.join(" ");
}

export const HISTORY_MAX = 10;

/** Adds a query at the top of the history (no duplicates, 10 max). */
export function pushHistory(history: readonly string[], query: string, max = HISTORY_MAX): string[] {
  const q = query.trim();
  if (!q) return history as string[];
  return [q, ...history.filter((h) => h !== q)].slice(0, max);
}
