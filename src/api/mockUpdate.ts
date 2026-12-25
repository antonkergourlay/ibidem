// Update check of the mock mode (contracts: "Update check (v0.12)"). No network: the answer is
// chosen by the URL parameter `?update=newer|none|failed` (default `newer`, so the UI can be
// exercised), and `window.__mboxMock.update.set(kind)` switches it at runtime. Like the backend,
// every check writes `updates.last_checked` in the mock settings, successful or not, and the
// startup check applies the same rule (`update::should_check`).

import { codedError } from "./mockMessages";
import type { UpdateCheck, UpdateSettings } from "./types";

/** Version of the running app in the mock (`get_app_version`). */
export const MOCK_APP_VERSION = "0.0.0-mock";
/** Release answered by the kind `newer`. */
export const MOCK_LATEST_VERSION = "0.0.1";
const RELEASE_PAGE = "https://github.com/baptgb/mbox-viewer/releases/tag/v";
export const MOCK_RELEASE_URL = `${RELEASE_PAGE}${MOCK_LATEST_VERSION}`;
/** `update::CHECK_INTERVAL_SECS` (Rust): least time between two startup checks. */
export const CHECK_INTERVAL_SECS = 86_400;

export type MockUpdateKind = "newer" | "none" | "failed";

/** The mock settings, as `mock.ts` stores them. */
export interface MockUpdateSettings {
  read(): UpdateSettings;
  writeLastChecked(now: number): void;
}

function isKind(v: unknown): v is MockUpdateKind {
  return v === "newer" || v === "none" || v === "failed";
}

function urlKind(): MockUpdateKind {
  try {
    if (typeof window === "undefined") return "newer";
    const v = new URLSearchParams(window.location.search).get("update");
    return isKind(v) ? v : "newer";
  } catch {
    return "newer";
  }
}

function nowSecs(): number {
  return Math.floor(Date.now() / 1000);
}

/** `update::should_check`: on, and never checked, checked at least 24 h ago, or dated in the future. */
export function shouldCheck(updates: UpdateSettings, now: number): boolean {
  if (!updates.check) return false;
  const last = updates.last_checked;
  return last === null || last > now || now - last >= CHECK_INTERVAL_SECS;
}

export class MockUpdate {
  private kind: MockUpdateKind = urlKind();
  private last: UpdateCheck | null = null;

  constructor(private readonly settings: MockUpdateSettings) {}

  /** Back to the kind of the URL parameter, with no result kept. */
  reset(): void {
    this.kind = urlKind();
    this.last = null;
  }

  /** Switches the answer of the next checks (console, E2E). */
  set(kind: MockUpdateKind): void {
    if (!isKind(kind)) throw new Error(`unknown update kind: ${String(kind)}`);
    this.kind = kind;
  }

  /** `check_for_update`: throws `update_check_failed` for the kind `failed`. */
  check(): UpdateCheck {
    const now = nowSecs();
    this.settings.writeLastChecked(now);
    if (this.kind === "failed") {
      throw codedError("other", "update_check_failed", { reason: "mock: the request failed" });
    }
    const newer = this.kind === "newer";
    const latest = newer ? MOCK_LATEST_VERSION : MOCK_APP_VERSION;
    const result: UpdateCheck = { current: MOCK_APP_VERSION, latest, url: `${RELEASE_PAGE}${latest}`, newer, checked_at: now };
    this.last = result;
    return { ...result };
  }

  /** `startup_update_check`: null when not due; a failure is logged and answers null. */
  startup(): UpdateCheck | null {
    if (!shouldCheck(this.settings.read(), nowSecs())) return null;
    try {
      return this.check();
    } catch (e) {
      console.warn("update check failed", e);
      return null;
    }
  }

  /** `get_update_status`. */
  status(): UpdateCheck | null {
    return this.last ? { ...this.last } : null;
  }
}
