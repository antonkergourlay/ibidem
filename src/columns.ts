// Widths of the columns of the window, set with the handles between them (ColumnHandle) and kept.
// null: the usual width, from the style sheet.

import { create } from "zustand";
import { useChat } from "./chatStore";
import { loadJson, saveJson } from "./lib/storage";
import { useStore } from "./store";

export type Column = "sidebar" | "list" | "chat";

export const COLUMN_LIMITS: Record<Column, { min: number; max: number }> = {
  sidebar: { min: 180, max: 460 },
  list: { min: 240, max: 900 },
  chat: { min: 280, max: 900 },
};
/** Least width of the open message. */
const READER_MIN = 320;
/** Least width of the list and the open message side by side. */
export const SPLIT_MIN = COLUMN_LIMITS.list.min + READER_MIN + 40;

const KEY = "mbox-viewer.columns";
type Widths = Record<Column, number | null>;

interface Columns extends Widths {
  setWidth(column: Column, width: number | null): void;
}

function load(): Widths {
  const raw = loadJson<Partial<Widths>>(KEY, {}, (v): v is Partial<Widths> => typeof v === "object" && v !== null && !Array.isArray(v));
  const read = (c: Column) => {
    const w = raw[c];
    return typeof w === "number" && Number.isFinite(w) ? limit(c, w) : null;
  };
  return { sidebar: read("sidebar"), list: read("list"), chat: read("chat") };
}

function limit(column: Column, width: number): number {
  const { min, max } = COLUMN_LIMITS[column];
  return Math.round(Math.min(max, Math.max(min, width)));
}

export const useColumns = create<Columns>((set, get) => ({
  ...load(),
  setWidth(column, width) {
    set({ [column]: width });
    const { sidebar, list, chat } = get();
    saveJson(KEY, { sidebar, list, chat });
  },
}));

const DEFAULTS = { sidebar: 240, sidebarSmall: 208, chat: 380 };

/** Widths on the screen of the columns around the mail (0 for a closed chat). */
function around(windowWidth: number): { sidebar: number; chat: number } {
  const s = useColumns.getState();
  return {
    sidebar: s.sidebar ?? (windowWidth <= 1100 ? DEFAULTS.sidebarSmall : DEFAULTS.sidebar),
    chat: useChat.getState().open ? (s.chat ?? DEFAULTS.chat) : 0,
  };
}

/** The list and the open message fit side by side between the other columns. */
export function splitFits(windowWidth: number): boolean {
  const { sidebar, chat } = around(windowWidth);
  return chat === 0 || windowWidth - sidebar - chat >= SPLIT_MIN;
}

/** `width` within its limits, and so that the other columns keep their least width. */
export function clampColumn(column: Column, width: number, windowWidth = window.innerWidth): number {
  const { sidebar, chat } = around(windowWidth);
  // a column never makes the list and the message fall back to one at a time
  const middle = useStore.getState().readerVisible && splitFits(windowWidth) ? SPLIT_MIN : COLUMN_LIMITS.list.min;
  const room =
    column === "sidebar" ? windowWidth - chat - middle : column === "chat" ? windowWidth - sidebar - middle : windowWidth - sidebar - chat - READER_MIN;
  return limit(column, Math.min(width, Math.max(room, COLUMN_LIMITS[column].min)));
}

/** Gives the widths to the style sheet; no component has to render again while a column moves. */
function applyWidths(widths: Widths) {
  const { style } = document.documentElement;
  for (const column of ["sidebar", "list", "chat"] as const) {
    const width = widths[column];
    if (width === null) style.removeProperty(`--${column}-w`);
    else style.setProperty(`--${column}-w`, `${width}px`);
  }
}
applyWidths(useColumns.getState());
useColumns.subscribe(applyWidths);
