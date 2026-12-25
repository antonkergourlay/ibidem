// Gmail labels: display order, "system" labels (not shown as chips), chip hue.

import type { LabelCount } from "../api/types";
import { fold } from "./fold";

export type SystemLabel = "inbox" | "starred" | "important" | "sent" | "drafts" | "unread" | "spam" | "trash";

// Mirror of the `UNREAD`, `STARRED`, `INBOX`, `SENT`, `DRAFTS`, `SPAM`, `TRASH`, `IMPORTANT` tables of
// src-tauri/src/query/parser.rs (English and French names of the Gmail labels), folded keys.
const SYSTEM: Record<string, SystemLabel> = {
  inbox: "inbox",
  "boite de reception": "inbox",
  starred: "starred",
  suivis: "starred",
  important: "important",
  sent: "sent",
  envoyes: "sent",
  "messages envoyes": "sent",
  drafts: "drafts",
  draft: "drafts",
  brouillons: "drafts",
  unread: "unread",
  "non lus": "unread",
  spam: "spam",
  trash: "trash",
  corbeille: "trash",
};

const ORDER: SystemLabel[] = ["inbox", "starred", "important", "sent", "drafts", "unread", "spam", "trash"];

/** Technical Gmail labels ("opened" state): hidden everywhere. */
const TECHNICAL = new Set(["opened", "ouverts"]);
/** Labels not worth a chip in the list. */
const HIDDEN_IN_ROW = new Set([...TECHNICAL, "archived", "archives", "category personal", "categorie personnel"]);

/** Purely technical label ("Opened"): never displayed. */
export function isHiddenLabel(label: string): boolean {
  return TECHNICAL.has(fold(label).trim());
}

export function systemLabel(label: string): SystemLabel | null {
  return SYSTEM[fold(label).trim()] ?? null;
}

export function sortLabels(labels: readonly LabelCount[]): LabelCount[] {
  return [...labels].sort((a, b) => {
    const sa = systemLabel(a.label);
    const sb = systemLabel(b.label);
    if (sa && sb) return ORDER.indexOf(sa) - ORDER.indexOf(sb);
    if (sa) return -1;
    if (sb) return 1;
    return a.label.localeCompare(b.label);
  });
}

/** Sidebar labels: system order then alphabetical, without the technical labels. */
export function sidebarLabels(labels: readonly LabelCount[]): LabelCount[] {
  return sortLabels(labels.filter((l) => !isHiddenLabel(l.label)));
}

/** Labels shown before "More labels". */
export const LABELS_SHOWN = 10;

/** Labels that Gmail sets by itself ("Category Updates", "Archived"…), less useful to browse. */
function isAutomaticLabel(label: string): boolean {
  const sys = systemLabel(label);
  if (sys) return sys === "unread" || sys === "spam" || sys === "trash";
  const f = fold(label).trim();
  return f === "archived" || f === "archives" || /^categor(y|ie)\b/.test(f);
}

/** Splits the sidebar labels: those always listed, and those behind "More labels". */
export function splitSidebarLabels(labels: readonly LabelCount[]): { main: LabelCount[]; more: LabelCount[] } {
  const own = labels.filter((l) => !isAutomaticLabel(l.label));
  const automatic = labels.filter((l) => isAutomaticLabel(l.label));
  // one label left behind the button would take as much room as the button
  if (own.length + automatic.length <= LABELS_SHOWN && automatic.length < 2) return { main: [...labels], more: [] };
  return { main: own.slice(0, LABELS_SHOWN), more: [...own.slice(LABELS_SHOWN), ...automatic] };
}

/** Labels to display as chips on a list row or in a message header. */
export function chipLabels(labels: readonly string[]): string[] {
  return labels.filter((l) => !systemLabel(l) && !HIDDEN_IN_ROW.has(fold(l).trim()));
}

export function hasSystemLabel(labels: readonly string[], which: SystemLabel): boolean {
  return labels.some((l) => systemLabel(l) === which);
}

/** Stable hue (0-359) derived from the name. */
export function labelHue(label: string): number {
  let h = 0;
  for (let i = 0; i < label.length; i++) h = (h * 31 + label.charCodeAt(i)) >>> 0;
  return h % 360;
}
