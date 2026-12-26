// State of the dictation: the download of the speech model, then the microphone. The text goes to
// the field of the chat, where it is read again before it is sent.

import { create } from "zustand";
import { getApi, type DictationLevel, type DictationProgress } from "./api";
import { errorMessage } from "./lib/errors";

/** The recording stops by itself: the backend keeps nothing beyond (`mic::MAX_SECONDS`). */
export const MAX_SECONDS = 120;
/** Levels kept for the drawing of the voice. */
export const BARS = 48;

export type DictationPhase =
  | "idle"
  /** The model is missing: its download is offered. */
  | "offer"
  | "installing"
  /** The microphone opens; the system may be asking for the permission. */
  | "opening"
  | "listening"
  | "writing";

export interface DictationState {
  phase: DictationPhase;
  size: number;
  progress: DictationProgress | null;
  levels: number[];
  seconds: number;
  error: string | null;
  /** The microphone heard no word. */
  nothing: boolean;
  /** The download has just ended. */
  ready: boolean;

  /** The button: starts to listen, or offers the download. */
  begin(): Promise<void>;
  install(): Promise<void>;
  cancelInstall(): Promise<void>;
  /** The text of what was said; null when there is none to insert. */
  finish(): Promise<string | null>;
  /** Forgets the recording, or closes the offer or the message. */
  cancel(): void;
  applyLevel(p: DictationLevel): void;
  applyProgress(p: DictationProgress): void;
}

const initial = () => ({
  phase: "idle" as DictationPhase,
  size: 0,
  progress: null,
  levels: [] as number[],
  seconds: 0,
  error: null,
  nothing: false,
  ready: false,
});

/** Changes with each recording: a microphone that opens after a cancellation is closed again. */
let turn = 0;

export const useDictation = create<DictationState>((set, get) => {
  const open = async () => {
    const mine = ++turn;
    set({ phase: "opening", levels: [], seconds: 0, error: null, nothing: false });
    const api = await getApi();
    try {
      await api.dictationStart();
    } catch (e) {
      if (mine === turn) set({ phase: "idle", error: errorMessage(e) });
      return;
    }
    if (mine === turn) set({ phase: "listening" });
    else await api.dictationCancel();
  };

  return {
    ...initial(),

    async begin() {
      if (get().phase !== "idle" && get().phase !== "offer") return;
      set({ error: null, nothing: false, ready: false });
      try {
        const status = await (await getApi()).dictationStatus();
        if (status.installed) await open();
        else set({ phase: "offer", size: status.download_bytes });
      } catch (e) {
        set({ phase: "idle", error: errorMessage(e) });
      }
    },

    async install() {
      if (get().phase !== "offer") return;
      set({ phase: "installing", progress: null, error: null });
      try {
        const done = await (await getApi()).dictationInstall();
        // The microphone does not open by itself after a long download: the person may be away.
        set({ phase: done ? "idle" : "offer", ready: done, progress: null });
      } catch (e) {
        set({ phase: "offer", progress: null, error: errorMessage(e) });
      }
    },

    async cancelInstall() {
      await (await getApi()).dictationCancelInstall();
    },

    async finish() {
      if (get().phase !== "listening") return null;
      const mine = turn;
      set({ phase: "writing" });
      try {
        const text = await (await getApi()).dictationStop();
        if (mine !== turn) return null;
        set({ phase: "idle", nothing: text === "" });
        return text === "" ? null : text;
      } catch (e) {
        if (mine === turn) set({ phase: "idle", error: errorMessage(e) });
        return null;
      }
    },

    cancel() {
      const { phase } = get();
      if (phase === "installing") return;
      turn++;
      set({ phase: "idle", error: null, nothing: false, ready: false });
      if (phase === "listening") void getApi().then((api) => api.dictationCancel());
    },

    applyLevel(p) {
      const { phase, levels } = get();
      if (phase === "listening") set({ levels: [...levels, p.level].slice(-BARS), seconds: p.seconds });
    },

    applyProgress(p) {
      if (get().phase === "installing") set({ progress: p });
    },
  };
});

/** Subscribes to the backend; returns the unsubscribe function. */
export async function connectDictationEvents(): Promise<() => void> {
  const api = await getApi();
  const offs = await Promise.all([
    api.onDictationLevel((p) => useDictation.getState().applyLevel(p)),
    api.onDictationInstall((p) => useDictation.getState().applyProgress(p)),
  ]);
  return () => offs.forEach((off) => off());
}

/** Tests: back to the first start. */
export function resetDictation() {
  turn++;
  useDictation.setState(initial());
}
