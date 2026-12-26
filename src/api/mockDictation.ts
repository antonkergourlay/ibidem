// Mock of the dictation (browser, vitest, Playwright): no microphone, a sentence said in advance.
// `?dictation=new` (model not downloaded yet), `?dictation=denied`, `?dictation=silent`.

import type { Api, Unsubscribe } from "./index";
import { codedError } from "./mockMessages";
import type { DictationLevel, DictationProgress } from "./types";

type Preset = "ready" | "new" | "denied" | "silent";

type DictationApi = Pick<
  Api,
  | "dictationStatus"
  | "dictationInstall"
  | "dictationCancelInstall"
  | "dictationStart"
  | "dictationStop"
  | "dictationCancel"
  | "onDictationInstall"
  | "onDictationLevel"
>;

const SIZE = 671_607_391;
const progress = new Set<(p: DictationProgress) => void>();
const levels = new Set<(p: DictationLevel) => void>();
let preset: Preset = "ready";
let installed = true;
let cancelled = false;
let said = "Find my latest invoice";
let timer: number | undefined;

function presetFromUrl(): Preset {
  const v = typeof window === "undefined" ? null : new URLSearchParams(window.location.search).get("dictation");
  return v === "new" || v === "denied" || v === "silent" ? v : "ready";
}

export function resetMockDictation(next: Preset = presetFromUrl(), sentence = "Find my latest invoice") {
  window.clearInterval(timer);
  preset = next;
  installed = next !== "new";
  cancelled = false;
  said = next === "silent" ? "" : sentence;
}

/** Tests: what the microphone hears. */
export function hear(level: DictationLevel) {
  levels.forEach((cb) => cb(level));
}

function subscribe<T>(set: Set<(p: T) => void>, cb: (p: T) => void): Promise<Unsubscribe> {
  set.add(cb);
  return Promise.resolve(() => void set.delete(cb));
}

export function mockDictationApi(): DictationApi {
  return {
    async dictationStatus() {
      return { installed, download_bytes: SIZE };
    },
    async dictationInstall() {
      cancelled = false;
      for (let i = 1; i <= 10; i++) {
        await new Promise((r) => setTimeout(r, 20));
        if (cancelled) return false;
        progress.forEach((cb) => cb({ done: (SIZE / 10) * i, total: SIZE }));
      }
      installed = true;
      return true;
    },
    async dictationCancelInstall() {
      cancelled = true;
    },
    async dictationStart() {
      if (preset === "denied") throw codedError("other", "microphone_denied", {});
      const start = Date.now();
      window.clearInterval(timer);
      timer = window.setInterval(() => {
        const seconds = (Date.now() - start) / 1000;
        hear({ level: preset === "silent" ? 0 : 0.35 + 0.35 * Math.sin(seconds * 9), seconds });
      }, 80);
    },
    async dictationStop() {
      window.clearInterval(timer);
      return said;
    },
    async dictationCancel() {
      window.clearInterval(timer);
    },
    onDictationInstall: (cb) => subscribe(progress, cb),
    onDictationLevel: (cb) => subscribe(levels, cb),
  };
}
