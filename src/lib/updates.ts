// Helpers for the update check settings (spec: docs/superpowers/specs/2026-12-07-update-check-design.md).
// `check` and `skipped` are written by the UI; `last_checked` is owned by the backend.

import type { UpdateSettings } from "../api/types";

export const DEFAULT_UPDATES: Readonly<UpdateSettings> = Object.freeze({
  check: false,
  skipped: null,
  last_checked: null,
});

/** `Settings.updates` received from the backend or storage, each value of another shape replaced by its default. */
export function normalizeUpdates(v: unknown): UpdateSettings {
  if (typeof v !== "object" || v === null) return { ...DEFAULT_UPDATES };
  const o = v as { check?: unknown; skipped?: unknown; last_checked?: unknown };
  return {
    check: o.check === true,
    skipped: typeof o.skipped === "string" ? o.skipped : null,
    last_checked: typeof o.last_checked === "number" && Number.isFinite(o.last_checked) ? o.last_checked : null,
  };
}
