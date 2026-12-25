// Local model of the mock mode (meaning search, contracts: "Local model (v0.9)"): a status
// persisted in localStorage and a
// simulated download (about 1.4 s of `model-status` events), so the startup proposal, the settings
// section and the Meaning toggle can be exercised in the browser and by the E2E tests.
//
// Starting state: the URL parameter `?model=ask` (not installed, proposed at startup),
// `?model=installed` or `?model=not_installed` wins; otherwise the stored state; otherwise not
// installed and NOT proposed at startup, so that the other tests and the screenshots never see the
// dialog. `window.__mboxMock.model.failNext(code, params, fallback)` makes the next install fail
// with that code (and, with `fallback`, offer the larger download of the original model).

import { codedError, plainError, type ErrorCode } from "./mockMessages";
import { DOWNLOAD_BYTES, FALLBACK_DOWNLOAD_BYTES, type ModelPrompt, type ModelStatus } from "./types";

export const MOCK_MODEL_ID = "potion-multilingual-128M@73908c34/int8-row";
/** Exact size of the real download (design: 148,708,079 bytes, "149 MB"). */
export const MOCK_MODEL_BYTES = DOWNLOAD_BYTES;
export const MOCK_MODEL_DIR = "/Users/emma/Library/Application Support/app.mboxviewer/model";
const STORAGE_KEY = "mbox-viewer.mock-model";
/** Download steps (one `model-status` event each), then one verification step. */
const DOWNLOAD_STEPS = 12;
const STEP_MS = 100;

export type MockModelPreset = "not_installed" | "ask" | "installed";

interface Stored {
  installed_at: number | null;
  prompt: ModelPrompt;
  snoozed_until: number | null;
}

type Listener = (s: ModelStatus) => void;

function readStored(): Stored | null {
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (raw === null) return null;
    const o: unknown = JSON.parse(raw);
    if (typeof o !== "object" || o === null) return null;
    const { installed_at, prompt, snoozed_until } = o as { installed_at?: unknown; prompt?: unknown; snoozed_until?: unknown };
    return {
      installed_at: typeof installed_at === "number" ? installed_at : null,
      prompt: prompt === "ask" ? "ask" : "never",
      snoozed_until: typeof snoozed_until === "number" ? snoozed_until : null,
    };
  } catch {
    return null;
  }
}

function urlPreset(): MockModelPreset | null {
  try {
    if (typeof window === "undefined") return null;
    const v = new URLSearchParams(window.location.search).get("model");
    return v === "ask" || v === "installed" || v === "not_installed" ? v : null;
  } catch {
    return null;
  }
}

function fromPreset(preset: MockModelPreset): Stored {
  if (preset === "installed") return { installed_at: Math.floor(Date.now() / 1000) - 86_400, prompt: "ask", snoozed_until: null };
  return { installed_at: null, prompt: preset === "ask" ? "ask" : "never", snoozed_until: null };
}

function baseStatus(stored: Stored): ModelStatus {
  const installed = stored.installed_at !== null;
  return {
    state: installed ? "installed" : "not_installed",
    model_id: MOCK_MODEL_ID,
    download_bytes: MOCK_MODEL_BYTES,
    bytes_done: installed ? MOCK_MODEL_BYTES : 0,
    installed_at: stored.installed_at,
    error: null,
    fallback_available: false,
    prompt: stored.prompt,
    snoozed_until: stored.snoozed_until,
    model_dir: installed ? MOCK_MODEL_DIR : null,
  };
}

const NOT_STORED: Stored = { installed_at: null, prompt: "never", snoozed_until: null };

export class MockModel {
  private status: ModelStatus = baseStatus(NOT_STORED);
  private timer: ReturnType<typeof setTimeout> | null = null;
  private failure: { code: ErrorCode; params: Record<string, string>; fallback: boolean } | null = null;
  private readonly listeners = new Set<Listener>();

  /** Back to the starting state: `preset`, else the URL parameter, else the stored state. */
  reset(preset?: MockModelPreset): void {
    this.stop();
    this.failure = null;
    const chosen = preset ?? urlPreset();
    this.status = baseStatus(chosen ? fromPreset(chosen) : (readStored() ?? NOT_STORED));
  }

  get(): ModelStatus {
    return structuredClone(this.status);
  }

  isInstalled(): boolean {
    return this.status.state === "installed";
  }

  subscribe(cb: Listener): () => void {
    this.listeners.add(cb);
    return () => this.listeners.delete(cb);
  }

  /**
   * The next install fails at the end of the download with this coded error; `fallback`: the usual
   * copy is gone (404), the original model can be downloaded instead (`fallback_available`).
   */
  failNext(code: ErrorCode, params: Record<string, string> = {}, fallback = false): void {
    this.failure = { code, params, fallback };
  }

  install(fallback = false): ModelStatus {
    if (this.status.state === "downloading" || this.status.state === "verifying") {
      throw codedError("other", "model_install_running");
    }
    if (this.status.state === "installed") return this.get();
    // as the backend: the original model only after a 404 on the usual copy
    if (fallback && !this.status.fallback_available) {
      throw plainError("other", "the original model is downloaded only after the usual copy is gone");
    }
    const total = fallback ? FALLBACK_DOWNLOAD_BYTES : MOCK_MODEL_BYTES;
    this.update({ state: "downloading", download_bytes: total, bytes_done: 0, error: null, installed_at: null });
    let step = 0;
    const tick = () => {
      step++;
      if (step <= DOWNLOAD_STEPS) {
        this.update({ bytes_done: Math.round((total * step) / DOWNLOAD_STEPS) });
      } else if (step === DOWNLOAD_STEPS + 1) {
        this.update({ state: "verifying" });
      } else {
        this.timer = null;
        this.finish();
        return;
      }
      this.timer = setTimeout(tick, STEP_MS);
    };
    this.timer = setTimeout(tick, STEP_MS);
    return this.get();
  }

  cancel(): ModelStatus {
    if (this.status.state === "downloading" || this.status.state === "verifying") {
      this.stop();
      // as the backend: the usual size again, the fallback still offered when it was
      this.update({ state: "not_installed", download_bytes: MOCK_MODEL_BYTES, bytes_done: 0 });
    }
    return this.get();
  }

  /** "Download again": the installed files are deleted, then the install starts. */
  reinstall(): ModelStatus {
    if (this.status.state === "downloading" || this.status.state === "verifying") {
      throw codedError("other", "model_install_running");
    }
    this.update({ state: "not_installed", installed_at: null, model_dir: null });
    this.persist();
    return this.install();
  }

  uninstall(): ModelStatus {
    if (this.status.state === "downloading" || this.status.state === "verifying") {
      throw codedError("other", "model_install_running");
    }
    this.stop();
    // removed on purpose: no proposal at the next start (the setting can be ticked again)
    this.update({
      prompt: "never",
      snoozed_until: null,
      state: "not_installed",
      download_bytes: MOCK_MODEL_BYTES,
      bytes_done: 0,
      installed_at: null,
      error: null,
      fallback_available: false,
      model_dir: null,
    });
    this.persist();
    return this.get();
  }

  setPrompt(prompt: ModelPrompt, snoozedUntil: number | null = null): ModelStatus {
    this.update({ prompt, snoozed_until: snoozedUntil });
    this.persist();
    return this.get();
  }

  private finish(): void {
    const failure = this.failure;
    this.failure = null;
    if (failure) {
      // as the backend: a failure that offers the fallback carries the size of that download
      this.update({
        state: "failed",
        download_bytes: failure.fallback ? FALLBACK_DOWNLOAD_BYTES : MOCK_MODEL_BYTES,
        bytes_done: 0,
        error: codedError("other", failure.code, failure.params),
        fallback_available: failure.fallback,
      });
      return;
    }
    this.update({
      state: "installed",
      download_bytes: MOCK_MODEL_BYTES,
      bytes_done: MOCK_MODEL_BYTES,
      installed_at: Math.floor(Date.now() / 1000),
      fallback_available: false,
      model_dir: MOCK_MODEL_DIR,
    });
    this.persist();
  }

  private stop(): void {
    if (this.timer) clearTimeout(this.timer);
    this.timer = null;
  }

  private update(patch: Partial<ModelStatus>): void {
    this.status = { ...this.status, ...patch };
    const snapshot = this.get();
    for (const cb of this.listeners) cb(structuredClone(snapshot));
  }

  private persist(): void {
    const stored: Stored = {
      installed_at: this.status.installed_at,
      prompt: this.status.prompt === "ask" ? "ask" : "never",
      snoozed_until: this.status.snoozed_until,
    };
    try {
      window.localStorage.setItem(STORAGE_KEY, JSON.stringify(stored));
    } catch {
      // storage unavailable: the state lasts for this session only
    }
  }
}
