// Helpers for the MCP server settings (spec: docs/superpowers/specs/2026-12-02-mcp-server-design.md).
// The token is owned by the backend: the frontend never edits it, never logs it and only shows its
// first characters.

import type { McpSettings } from "../api/types";

export const DEFAULT_MCP: Readonly<McpSettings> = Object.freeze({
  enabled: false,
  token: null,
  allowed_mailboxes: [],
  allow_writes: false,
  export_dir: null,
});

const TOKEN_RE = /^[0-9a-f]{64}$/;

/** A stored token is exactly 64 lowercase hex characters (32 bytes from the OS RNG). */
export function isMcpToken(v: unknown): v is string {
  return typeof v === "string" && TOKEN_RE.test(v);
}

/** Visible form of the token: its first 4 characters only. */
export function maskToken(token: string): string {
  return `${token.slice(0, 4)}${"•".repeat(8)}`;
}

/**
 * Settings received from the backend or storage, with every invalid field replaced by its default.
 * A malformed token means disabled (fail closed, like the server).
 */
export function normalizeMcp(v: unknown): McpSettings {
  if (typeof v !== "object" || v === null || Array.isArray(v)) return { ...DEFAULT_MCP, allowed_mailboxes: [] };
  const o = v as Partial<Record<keyof McpSettings, unknown>>;
  const token = isMcpToken(o.token) ? o.token : null;
  const ids = Array.isArray(o.allowed_mailboxes) ? o.allowed_mailboxes.filter((x): x is string => typeof x === "string") : [];
  return {
    enabled: o.enabled === true && token !== null,
    token,
    allowed_mailboxes: [...new Set(ids)],
    allow_writes: o.allow_writes === true,
    export_dir: typeof o.export_dir === "string" && o.export_dir !== "" ? o.export_dir : null,
  };
}

/**
 * The app runs from a location that will not last (mounted disk image, macOS App Translocation of a
 * quarantined download, temporary directory): a client configuration pointing there breaks later.
 */
export function isTemporaryLocation(executable: string): boolean {
  return (
    /^\/Volumes\//.test(executable) ||
    /\/AppTranslocation\//.test(executable) ||
    /[\\/]AppData[\\/]Local[\\/]Temp[\\/]/i.test(executable)
  );
}
