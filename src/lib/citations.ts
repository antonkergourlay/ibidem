// The emails behind a text of the local model. On the screen, a short number that opens the email;
// once copied, the source in full, because a number says nothing outside the app.

import type { ClipboardEvent } from "react";
import { getLocale, t } from "../i18n";
import { formatDate } from "./format";

/** What names an email, or a file attached to it, in plain text. */
export interface SourceInfo {
  from: string;
  /** Unix seconds. */
  date: number | null;
  subject: string;
  file?: { name: string };
}

/** « mail d'Odile », « mail de Paul ». */
const VOWEL = /^[aeiouàâäéèêëîïôöùûü]/i;

/** `[email from Paul Martin, 12 Mar 2019, “Subject”]`. */
export function sourceText({ from, date, subject, file }: SourceInfo): string {
  const parts = [
    file && t("source.file", { name: file.name }),
    from ? t(VOWEL.test(from) ? "source.emailVowel" : "source.email", { from }) : t("source.emailOnly"),
    date !== null && formatDate(date, getLocale()),
    subject.trim() && t("source.subject", { subject: subject.trim() }),
  ];
  return `[${parts.filter(Boolean).join(", ")}]`;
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

/**
 * Sentences in a row from the same email: the source in full is written once, after the last one.
 * A sentence without a source between them keeps both, so that it does not seem to have one.
 */
function once(text: string, full: readonly string[]): string {
  const sources = [...new Set(full)];
  return text
    .split("\n")
    .map((line) => {
      const at = sources.flatMap((source) => {
        const found: { source: string; start: number }[] = [];
        for (let i = line.indexOf(source); i !== -1; i = line.indexOf(source, i + source.length)) found.push({ source, start: i });
        return found;
      });
      at.sort((a, b) => b.start - a.start);
      let out = line;
      at.forEach(({ source, start }, i) => {
        const next = at[i - 1];
        const end = start + source.length;
        if (next?.source !== source || (line.slice(end, next.start).match(/[.!?…]\s+\S/g) ?? []).length > 1) return;
        out = out.slice(0, start).trimEnd() + out.slice(end);
      });
      return out;
    })
    .join("\n");
}

/** The text with each reference (`M3`) replaced by its source in full; an unknown one goes. */
export function withSources(text: string, sources: readonly (SourceInfo & { reference: string })[]): string {
  const known = new Map(sources.map((s) => [s.reference.toUpperCase(), s]));
  const full = (ref: string) => {
    const source = known.get(ref);
    return source ? ` ${sourceText(source)}` : "";
  };
  const whole = splitRefs(text)
    .map((piece) => (typeof piece === "string" ? piece : piece.map(full).join("")))
    .join("");
  return once(whole, sources.map(sourceText));
}

/** Lines of a copied passage: each block on its own. */
const BLOCKS = "h1, h2, h3, h4, p, li, div";

/**
 * `onCopy` of a text whose references carry `data-copy={sourceText(source)}`: a passage selected by
 * hand is copied with its sources in full. Anything without a reference is copied as usual.
 */
export function copyWithSources(e: ClipboardEvent<HTMLElement>) {
  const selection = window.getSelection();
  if (!selection || selection.isCollapsed || selection.rangeCount === 0) return;
  const range = selection.getRangeAt(0);
  // A selection that goes out of this text is the browser's.
  if (!e.currentTarget.contains(range.commonAncestorContainer)) return;
  const copy = document.createElement("div");
  copy.append(range.cloneContents());
  const refs = copy.querySelectorAll<HTMLElement>("[data-copy]");
  if (refs.length === 0) return;
  const full = [...refs].map((ref) => ref.dataset.copy ?? "");
  for (const ref of refs) ref.replaceWith(` ${ref.dataset.copy ?? ""}`);
  for (const block of copy.querySelectorAll(BLOCKS)) block.append("\n");
  const text = (copy.textContent ?? "")
    .replace(/[ \t]+/g, " ")
    .replace(/ ?\n+/g, "\n")
    .trim();
  e.preventDefault();
  e.clipboardData.setData("text/plain", once(text, full));
}
