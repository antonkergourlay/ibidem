// Colour points of the interface: one colour per label, person and kind of item, the same in every
// section. Same palette as the tags (TAG_COLORS); the kinds use the `--c-*` variables of App.css.

import { TAG_COLORS, type LabelCount } from "../api/types";
import { fold } from "./fold";
import { isAutomaticLabel, sidebarLabels, systemLabel, type SystemLabel } from "./labels";

/** Palette order that keeps neighbours far apart: green, pink, blue, amber, violet, cyan, red… */
const ORDER = [5, 14, 10, 2, 12, 8, 0, 4, 1, 7, 13, 9, 11, 3, 6, 15];

const SYSTEM_COLORS: Partial<Record<SystemLabel, string>> = {
  inbox: "var(--c-blue)",
  starred: "var(--c-amber)",
  important: "var(--c-orange)",
  sent: "var(--c-green)",
  drafts: "var(--c-cyan)",
  unread: "var(--c-blue)",
  spam: "var(--c-red)",
};
const NEUTRAL = "var(--text-3)";

/** Colour of a label, by folded name. Only the labels of the user are listed. */
export type LabelColors = ReadonlyMap<string, string>;

const keyOf = (label: string) => fold(label).trim();

/**
 * Colours of the user's labels, in the order of the sidebar. The colours already taken by tags
 * come last, so that a dot stands for one thing only as long as the palette allows it.
 */
export function assignLabelColors(labels: readonly LabelCount[], tagColors: readonly number[]): LabelColors {
  const taken = new Set(tagColors);
  const order = [...ORDER.filter((c) => !taken.has(c)), ...ORDER.filter((c) => taken.has(c))];
  const own = sidebarLabels(labels).filter((l) => !systemLabel(l.label) && !isAutomaticLabel(l.label));
  return new Map(own.map((l, i) => [keyOf(l.label), TAG_COLORS[order[i % order.length] ?? 0]?.bg ?? NEUTRAL]));
}

/** Colour of any label: its own, the one of its kind (Inbox, Sent…), or grey for automatic ones. */
export function labelColor(label: string, colors: LabelColors): string {
  const sys = systemLabel(label);
  return (sys ? SYSTEM_COLORS[sys] : colors.get(keyOf(label))) ?? NEUTRAL;
}

/** The user's own labels among `labels`: those with a colour of their own. */
export function ownLabels(labels: readonly string[], colors: LabelColors): string[] {
  return labels.filter((l) => colors.has(keyOf(l)));
}

/** Stable colour of a person, from the address. */
export function personColor(address: string): string {
  let h = 0;
  for (const c of address.trim().toLowerCase()) h = (h * 31 + (c.codePointAt(0) ?? 0)) >>> 0;
  return TAG_COLORS[h % TAG_COLORS.length]?.bg ?? NEUTRAL;
}

/** Colour of a file by type: PDF red, image pink, table green, archive amber, other blue. */
export function fileColor(name: string, mime: string): string {
  const type = `${mime.toLowerCase()} .${name.toLowerCase().split(".").pop() ?? ""}`;
  if (/pdf/.test(type)) return "var(--c-red)";
  if (/^image\//.test(type)) return "var(--c-pink)";
  if (/csv|spreadsheet|excel|\.(xlsx?|ods|numbers)$/.test(type)) return "var(--c-green)";
  if (/zip|compressed|\.(rar|7z|tar|t?gz)$/.test(type)) return "var(--c-amber)";
  return "var(--c-blue)";
}
