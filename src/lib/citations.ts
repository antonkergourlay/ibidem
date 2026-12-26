// The emails behind a text of the local model. On the screen, a short number that opens the email;
// once copied, who wrote it and when, because a number says nothing outside the app.

import type { ClipboardEvent } from "react";
import { getLocale, t } from "../i18n";
import { formatDate, formatTime } from "./format";

/** What names an email, or a file attached to it, in plain text. */
export interface SourceInfo {
  from: string;
  /** Unix seconds. */
  date: number | null;
  subject: string;
  file?: { name: string };
}

/** A source and what designates it in the text. */
export type Cited = SourceInfo & { reference: string };

/** « mail d'Odile », « mail de Paul ». */
const VOWEL = /^[aeiouàâäéèêëîïôöùûü]/i;

/** `email from Paul Martin, 12 Mar 2019, 10:30, “Subject”`: the time tells two emails of a day apart. */
function fullText({ from, date, subject, file }: SourceInfo): string {
  const parts = [
    file && t("source.file", { name: file.name }),
    from ? t(VOWEL.test(from) ? "source.emailVowel" : "source.email", { from }) : t("source.emailOnly"),
    date !== null && formatDate(date, getLocale()),
    date !== null && formatTime(date, getLocale()),
    subject.trim() && t("source.subject", { subject: subject.trim() }),
  ];
  return parts.filter(Boolean).join(", ");
}

/** The whole source, in brackets, for a text that has only one. */
export function sourceText(source: SourceInfo): string {
  return `[${fullText(source)}]`;
}

/** `Paul Martin, 12 Mar 2019`, and the time when another source has the same. */
function shortText({ from, date, file }: SourceInfo, time: boolean): string {
  const parts = [
    file && t("source.subject", { subject: file.name }),
    from || t("source.emailOnly"),
    date !== null && formatDate(date, getLocale()),
    time && date !== null && formatTime(date, getLocale()),
  ];
  return parts.filter(Boolean).join(", ");
}

/** Short names of the sources, all different, by reference. */
function shortNames(sources: readonly Cited[]): Map<string, { name: string; rank: string }> {
  const names = sources.map((s) => shortText(s, false));
  const seen = new Map<string, number>();
  return new Map(
    sources.map((s, i) => {
      const name = names.filter((n) => n === names[i]).length > 1 ? shortText(s, true) : (names[i] ?? "");
      const nth = (seen.get(name) ?? 0) + 1;
      seen.set(name, nth);
      return [s.reference, { name, rank: nth > 1 ? ` (${nth})` : "" }];
    }),
  );
}

/** `[M3]`, `[M3, M12]`. */
const GROUP = /\s*\[\s*(M\d+(?:\s*[,;]\s*M\d+)*)\s*\]/gi;

/** The text cut around its references: `["Le toit fuit", ["M3", "M12"], "."]`. */
export function splitRefs(text: string): (string | string[])[] {
  const out: (string | string[])[] = [];
  let last = 0;
  for (const m of text.matchAll(GROUP)) {
    if (m.index > last) out.push(text.slice(last, m.index));
    out.push((m[1] ?? "").toUpperCase().match(/M\d+/g) ?? []);
    last = m.index + m[0].length;
  }
  if (last < text.length) out.push(text.slice(last));
  return out;
}

/** Marks the end of a sentence that another one follows. */
const NEXT_SENTENCE = /[.!?…]\s+(?=[\p{Lu}«“"])/gu;

/**
 * Without the references that the next sentence of the paragraph repeats: the last one of a row is
 * enough. A sentence without a source between them keeps both, so that it does not seem to have one.
 */
function lastOfRow(pieces: (string | string[])[]): (string | string[])[] {
  return pieces.filter((piece, i) => {
    if (typeof piece === "string") return true;
    const between = pieces[i + 1];
    const next = pieces[i + 2];
    if (typeof between !== "string" || !Array.isArray(next) || next.join() !== piece.join()) return true;
    return (between.match(NEXT_SENTENCE) ?? []).length > 1;
  });
}

/**
 * The text as it is copied, without the numbers of the window. With one reference, the source is
 * there in full. With more, each has a short name (`[Paul Martin, 12 Mar 2019]`), enough for a
 * sentence taken alone, and the list of the sources in full follows. An unknown one goes.
 */
export function withSources(text: string, sources: readonly Cited[]): string {
  const known = new Map(sources.map((s) => [s.reference.toUpperCase(), s]));
  const lines = text.split("\n").map((line) => {
    const pieces = splitRefs(line).map((p) => (typeof p === "string" ? p : [...new Set(p)].filter((ref) => known.has(ref))));
    return lastOfRow(pieces.filter((p) => p.length > 0));
  });
  const refs = lines.flat().flatMap((p) => (typeof p === "string" ? [] : p));
  const cited = [...known.values()].filter((s) => refs.includes(s.reference.toUpperCase())).sort((a, b) => (a.date ?? 0) - (b.date ?? 0));
  const write = (one: (refs: string[]) => string) => lines.map((line) => line.map((p) => (typeof p === "string" ? p : ` ${one(p)}`)).join("")).join("\n");
  const [only] = cited;
  if (!only) return write(() => "");
  if (refs.length === 1) return write(() => sourceText(only));
  const names = shortNames(cited.map((s) => ({ ...s, reference: s.reference.toUpperCase() })));
  const short = (ref: string) => `${names.get(ref)?.name ?? ""}${names.get(ref)?.rank ?? ""}`;
  const list = cited.map((s) => `- ${fullText(s)}${names.get(s.reference.toUpperCase())?.rank ?? ""}`);
  return `${write((group) => `[${group.map(short).join(" ; ")}]`).trimEnd()}\n\n${t("source.list")}\n${list.join("\n")}`;
}

/** What a reference on the screen carries, for `copyWithSources`. */
export function sourceData({ reference, from, date, subject, file }: Cited): { "data-source": string } {
  return { "data-source": JSON.stringify({ reference, from, date, subject, file: file && { name: file.name } }) };
}

/** Lines of a copied passage: each block on its own. */
const BLOCKS = "h1, h2, h3, h4, p, li, div";

/**
 * `onCopy` of a text whose references carry `sourceData`: a passage selected by hand is copied with
 * its sources, like the whole text. Anything without a reference is copied as usual.
 */
export function copyWithSources(e: ClipboardEvent<HTMLElement>) {
  const selection = window.getSelection();
  if (!selection || selection.isCollapsed || selection.rangeCount === 0) return;
  const range = selection.getRangeAt(0);
  // A selection that goes out of this text is the browser's.
  if (!e.currentTarget.contains(range.commonAncestorContainer)) return;
  const copy = document.createElement("div");
  copy.append(range.cloneContents());
  const refs = copy.querySelectorAll<HTMLElement>("[data-source]");
  if (refs.length === 0) return;
  const sources = new Map<string, Cited>();
  for (const ref of refs) {
    const source = JSON.parse(ref.dataset.source ?? "") as Cited;
    sources.set(source.reference, source);
    ref.replaceWith(` [${source.reference}]`);
  }
  for (const block of copy.querySelectorAll(BLOCKS)) block.append("\n");
  const text = (copy.textContent ?? "")
    .replace(/[ \t]+/g, " ")
    .replace(/ ?\n+/g, "\n")
    // the numbers of one sentence are side by side on the screen
    .replace(/(M\d+)\] \[(?=M\d+\])/g, "$1, ")
    .trim();
  e.preventDefault();
  e.clipboardData.setData("text/plain", withSources(text, [...sources.values()]));
}
