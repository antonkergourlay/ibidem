// Annotations layer on the UI side: `tag:` / `folder:` query terms, state of a tag's checkbox
// for a selection, address of a `mailto:` link.

import { TAG_COLORS, type AnnotationsView } from "../api/types";
import { splitTerms } from "./query";

export type AnnotationKind = "tag" | "folder";

/** Comparison key of a name (case and Unicode normalization ignored, like the backend). */
export function nameKey(name: string): string {
  return name.trim().normalize("NFC").toLowerCase();
}

function cleanName(name: string): string {
  return name.replace(/"/g, "").trim();
}

/** `tag:"Name"` (always quoted: the name may contain spaces or `:`). */
export function tagTerm(name: string): string {
  return `tag:"${cleanName(name)}"`;
}

export function folderTerm(name: string): string {
  return `folder:"${cleanName(name)}"`;
}

function termFor(kind: AnnotationKind, name: string): string {
  return kind === "tag" ? tagTerm(name) : folderTerm(name);
}

interface ParsedTerm {
  negated: boolean;
  kind: AnnotationKind;
  name: string;
}

const TERM_RE = /^(-?)(tag|folder):(?:"([^"]*)"?|([^"\s]+))$/i;

function parseTerm(term: string): ParsedTerm | null {
  const m = TERM_RE.exec(term);
  if (!m) return null;
  return {
    negated: m[1] === "-",
    kind: (m[2] ?? "").toLowerCase() as AnnotationKind,
    name: (m[3] ?? m[4] ?? "").trim(),
  };
}

/** Folder designated by a positive `folder:` term of the query (for "Remove from folder"). */
export function activeFolderId(query: string, view: AnnotationsView | null): string | null {
  if (!view) return null;
  for (const term of splitTerms(query)) {
    const p = parseTerm(term);
    if (!p || p.negated || p.kind !== "folder") continue;
    const folder = view.folders.find((f) => nameKey(f.name) === nameKey(p.name));
    if (folder) return folder.id;
  }
  return null;
}

/** Replaces the `kind:oldName` terms with `kind:"newName"`; null if the query contains none. */
export function renameTermInQuery(query: string, kind: AnnotationKind, oldName: string, newName: string): string | null {
  let changed = false;
  const terms = splitTerms(query).map((term) => {
    const p = parseTerm(term);
    if (!p || p.kind !== kind || nameKey(p.name) !== nameKey(oldName)) return term;
    changed = true;
    return `${p.negated ? "-" : ""}${termFor(kind, newName)}`;
  });
  return changed ? terms.join(" ") : null;
}

/** Removes the `kind:name` terms (positive or negative) from the query. */
export function removeTermFromQuery(query: string, kind: AnnotationKind, name: string): string {
  return splitTerms(query)
    .filter((term) => {
      const p = parseTerm(term);
      return !p || p.kind !== kind || nameKey(p.name) !== nameKey(name);
    })
    .join(" ");
}

/** True if the query contains a `kind:name` term. */
export function queryUses(query: string, kind: AnnotationKind, name: string): boolean {
  return renameTermInQuery(query, kind, name, name) !== null;
}

/**
  * True if the query contains any `kind:` operator, including negated, inside parentheses or in
  * an OR. Broad by design (a false positive only costs a search): used to know whether a tag or
  * folder mutation can change the displayed results.
 */
export function queryMentions(query: string, kind: AnnotationKind): boolean {
  return new RegExp(`(?:^|[\\s(\\-])${kind}:`, "i").test(query);
}

/** State of a tag checkbox for the messages `ids`: all (true), some ("mixed"), none (false). */
export function tagState(
  tagId: string,
  ids: readonly number[],
  messages: ReadonlyArray<{ id: number; tag_ids: readonly string[] }>,
): boolean | "mixed" {
  const wanted = new Set(ids);
  let withTag = 0;
  let seen = 0;
  for (const m of messages) {
    if (!wanted.has(m.id)) continue;
    seen++;
    if (m.tag_ids.includes(tagId)) withTag++;
  }
  if (withTag === 0) return false;
  return withTag === seen ? true : "mixed";
}

/** Maximum length of a copied address, in UTF-8 bytes (like `links::mailto_address`). */
export const MAX_ADDRESS_BYTES = 2048;

/** Control and format characters (bidi, zero width…) and Unicode line/paragraph separators. */
const INVISIBLE = /[\p{Cc}\p{Cf}\u2028\u2029]/gu;

/**
  * Address ready to copy: without control or invisible characters (a CR/LF pasted into a
  * terminal would run what follows), surrounding whitespace removed; null if empty or longer
  * than {@link MAX_ADDRESS_BYTES} bytes. Same rule as the backend for `mailto-requested`.
 */
export function cleanAddress(raw: string): string | null {
  const out = raw.replace(INVISIBLE, "").trim();
  if (!out || new TextEncoder().encode(out).length > MAX_ADDRESS_BYTES) return null;
  return out;
}

/** Address(es) of a `mailto:` link (without parameters), decoded and sanitized; null if it is not a mailto. */
export function mailtoAddress(href: string | null | undefined): string | null {
  if (!href || !/^mailto:/i.test(href)) return null;
  const raw = href.slice("mailto:".length).split("?")[0] ?? "";
  let decoded = raw;
  try {
    decoded = decodeURIComponent(raw);
  } catch {
    // invalid % sequence: raw address
  }
  return cleanAddress(decoded);
}

export type TagColor = (typeof TAG_COLORS)[number];

/** Color of a tag; an index outside the palette (file edited by hand) falls back to the first one. */
export function tagColor(index: number): TagColor {
  return TAG_COLORS[index] ?? (TAG_COLORS[0] as TagColor);
}

/** First palette color not used yet (otherwise rotation). */
export function nextTagColor(view: AnnotationsView | null): number {
  const used = new Set(view?.tags.map((t) => t.color) ?? []);
  for (let i = 0; i < TAG_COLORS.length; i++) if (!used.has(i)) return i;
  return (view?.tags.length ?? 0) % TAG_COLORS.length;
}

/** Display order according to the language ("Élan" before "Zebra"), case and accents ignored. */
export function sortByName<T extends { name: string }>(list: readonly T[], locale: string): T[] {
  let collator: Intl.Collator;
  try {
    collator = new Intl.Collator(locale, { sensitivity: "base", numeric: true });
  } catch {
    collator = new Intl.Collator(undefined, { sensitivity: "base", numeric: true });
  }
  return [...list].sort((a, b) => collator.compare(a.name, b.name));
}

const MAX_NAME_CHARS = 60;
/** Quotation marks refused in a tag or folder name (contract: the name must be writable as `tag:"…"`). */
const NAME_QUOTES = /["“”«»„]/g;

/** Name stripped of what the backend refuses: quotation marks, control characters, repeated spaces; ≤ 60 characters. */
function sanitizeName(raw: string): string {
  const clean = raw.replace(NAME_QUOTES, "").replace(/\s+/g, " ").replace(INVISIBLE, "").trim();
  return Array.from(clean).slice(0, MAX_NAME_CHARS).join("").trim();
}

/** `tag:"Name"`, `label:Name`…: the value of a query reduced to a single positive term. */
const SINGLE_VALUE_TERM = /^(?:tag|label|folder):(?:"([^"]*)"?|([^"\s]+))$/i;

/**
  * Name suggested for a folder created from a search. Query made of a single `tag:` /
  * `label:` / `folder:` term → its value ("To review"), unless a folder already has that name;
  * otherwise the query itself, without quotation marks or characters refused by the backend.
 */
export function proposedFolderName(query: string, folders: ReadonlyArray<{ name: string }> = []): string {
  const terms = splitTerms(query.trim());
  const m = terms.length === 1 ? SINGLE_VALUE_TERM.exec(terms[0] ?? "") : null;
  if (m) {
    const value = sanitizeName(m[1] ?? m[2] ?? "");
    if (value && !folders.some((f) => nameKey(f.name) === nameKey(value))) return value;
  }
  return sanitizeName(query);
}
