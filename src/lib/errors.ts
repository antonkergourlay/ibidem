import type { AppError, Warning } from "../api/types";
import { getLocale, translate } from "../i18n";
import { formatDecimalSize } from "./format";

const KINDS: ReadonlySet<string> = new Set([
  "io",
  "mailbox_not_found",
  "message_not_found",
  "attachment_not_found",
  "invalid_query",
  "index",
  "parse",
  "cancelled",
  "other",
]);

/** Params rendered as numbers (digit grouping of the current locale); the others stay text. */
const NUMERIC_PARAMS: ReadonlySet<string> = new Set(["count", "max", "done", "total"]);
/**
 * Byte counts rendered as sizes (`not_enough_disk_space`, v0.8): decimal units with one decimal,
 * like the backend's English message, so both texts of one failure give the same numbers.
 */
const SIZE_PARAMS: ReadonlySet<string> = new Set(["needed", "available"]);

function stringParams(v: unknown): Record<string, string> {
  const out: Record<string, string> = {};
  if (typeof v !== "object" || v === null || Array.isArray(v)) return out;
  for (const [k, x] of Object.entries(v)) if (typeof x === "string") out[k] = x;
  return out;
}

/** Normalizes any rejected value (backend AppError, JS Error, string…) into an AppError. */
export function toAppError(e: unknown): AppError {
  if (typeof e === "object" && e !== null) {
    const o = e as { kind?: unknown; message?: unknown; code?: unknown; params?: unknown };
    if (typeof o.kind === "string" && typeof o.message === "string") {
      return {
        kind: (KINDS.has(o.kind) ? o.kind : "other") as AppError["kind"],
        message: o.message,
        code: typeof o.code === "string" ? o.code : null,
        params: stringParams(o.params),
      };
    }
    if (e instanceof Error) return { kind: "other", message: e.message, code: null, params: {} };
  }
  if (typeof e === "string") return { kind: "other", message: e, code: null, params: {} };
  return { kind: "other", message: String(e), code: null, params: {} };
}

function displayParams(params: Record<string, string>): Record<string, string | number> {
  const out: Record<string, string | number> = {};
  for (const [k, v] of Object.entries(params)) {
    const digits = /^\d+$/.test(v);
    out[k] = digits && SIZE_PARAMS.has(k) ? formatDecimalSize(Number(v), getLocale()) : digits && NUMERIC_PARAMS.has(k) ? Number(v) : v;
  }
  return out;
}

/** `prefix.<code>` translated with its params, or null (no code, or a code the catalog does not know). */
function byCode(prefix: "error" | "warning", code: string | null, params: Record<string, string>): string | null {
  if (!code) return null;
  return translate(`${prefix}.${code}`, displayParams(params));
}

/** Error text to display: translated through `error.<code>` (docs/messages.md), else the English message. */
export function errorMessage(e: unknown): string {
  const err = toAppError(e);
  return byCode("error", err.code, err.params) ?? err.message;
}

/** Search warning chip: translated through `warning.<code>`, else the English message (`other`). */
export function warningMessage(w: Warning): string {
  return byCode("warning", w.code, w.params) ?? w.message;
}
