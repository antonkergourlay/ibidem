// Theme of the window: light, dark, or the one of the system. The choice is kept on this computer.
// The style sheets read `data-theme` on the root element, never the media query, so that a choice
// wins over the system everywhere.

import { create } from "zustand";
import { getApi } from "./api";
import { loadJson, saveJson } from "./lib/storage";

export type ThemeChoice = "system" | "light" | "dark";
export type Theme = "light" | "dark";

const KEY = "mbox-viewer.theme";
const media = typeof window.matchMedia === "function" ? window.matchMedia("(prefers-color-scheme: dark)") : null;

const isChoice = (v: unknown): v is ThemeChoice => v === "system" || v === "light" || v === "dark";
const shown = (choice: ThemeChoice): Theme => (choice !== "system" ? choice : media?.matches ? "dark" : "light");

interface ThemeState {
  choice: ThemeChoice;
  /** Theme on the screen. */
  theme: Theme;
  choose(choice: ThemeChoice): void;
  /** The other theme than the one on the screen. */
  toggle(): void;
}

const first = loadJson<ThemeChoice>(KEY, "system", isChoice);

export const useTheme = create<ThemeState>((set, get) => ({
  choice: first,
  theme: shown(first),
  choose(choice) {
    saveJson(KEY, choice);
    set({ choice, theme: shown(choice) });
    paintWindow(choice);
  },
  toggle() {
    get().choose(get().theme === "dark" ? "light" : "dark");
  },
}));

/** Title bar and native menus. The page keeps its theme when the window cannot follow. */
function paintWindow(choice: ThemeChoice) {
  void getApi()
    .then((api) => api.setWindowTheme(choice === "system" ? null : choice))
    .catch(() => undefined);
}

function applyTheme(theme: Theme) {
  document.documentElement.dataset.theme = theme;
}

applyTheme(useTheme.getState().theme);
useTheme.subscribe((s) => applyTheme(s.theme));
media?.addEventListener?.("change", () => useTheme.setState((s) => ({ theme: shown(s.choice) })));
if (first !== "system") paintWindow(first);
