// Text of a note once copied, and the filter of the notebook.

import type { Note } from "../api";
import { t } from "../i18n";
import { plainAnswer } from "./chatText";
import { sourceText, withSources } from "./citations";
import { fold } from "./fold";

/** What the "Copy" button of a note gives. */
export function noteToCopy(note: Note): string {
  if (note.kind === "passage") return [t("notebook.quote", { text: note.text }), ...note.sources.map(sourceText)].join("\n");
  const cited = note.sources.flatMap((s) => (s.reference ? [{ ...s, reference: s.reference }] : []));
  const named = cited.some((s) => note.text.includes(s.reference));
  // A text without references (the summary of one email) is followed by its sources.
  const text = [plainAnswer(withSources(note.text, cited)).replace(/^#{1,6} +/gm, ""), ...(named ? [] : note.sources.map(sourceText))].join("\n\n");
  return note.title ? `${note.title}\n\n${text}` : text;
}

/** Notes with every word of the filter, in their text, title or sources. */
export function filterNotes(notes: readonly Note[], filter: string): Note[] {
  const words = fold(filter).split(/\s+/).filter(Boolean);
  if (words.length === 0) return [...notes];
  return notes.filter((n) => {
    const all = fold([n.title ?? "", n.text, ...n.sources.flatMap((s) => [s.from, s.subject, s.file?.name ?? ""])].join("\n"));
    return words.every((w) => all.includes(w));
  });
}
