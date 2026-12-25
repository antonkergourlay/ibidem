import { describe, expect, it } from "vitest";
import { DEFAULT_MCP, isMcpToken, isTemporaryLocation, maskToken, normalizeMcp } from "./mcp";

const TOKEN = "0123456789abcdef".repeat(4);

describe("MCP settings helpers", () => {
  it("defaults: disabled, no token, nothing shared, read-only, no export directory", () => {
    expect(DEFAULT_MCP).toEqual({ enabled: false, token: null, allowed_mailboxes: [], allow_writes: false, export_dir: null });
  });

  it("a token is exactly 64 lowercase hex characters", () => {
    expect(isMcpToken(TOKEN)).toBe(true);
    expect(isMcpToken(TOKEN.toUpperCase())).toBe(false);
    expect(isMcpToken(TOKEN.slice(1))).toBe(false);
    expect(isMcpToken(`${TOKEN}0`)).toBe(false);
    expect(isMcpToken(`${TOKEN.slice(1)}g`)).toBe(false);
    expect(isMcpToken(null)).toBe(false);
    expect(isMcpToken(42)).toBe(false);
  });

  it("masks the token down to its first 4 characters", () => {
    const masked = maskToken(TOKEN);
    expect(masked.startsWith("0123")).toBe(true);
    expect(masked).not.toContain("4567");
    expect(masked.length).toBeLessThan(16);
  });

  it("normalizes any value received from the backend or storage", () => {
    expect(normalizeMcp(undefined)).toEqual(DEFAULT_MCP);
    expect(normalizeMcp("nope")).toEqual(DEFAULT_MCP);
    expect(normalizeMcp([])).toEqual(DEFAULT_MCP);
    expect(
      normalizeMcp({ enabled: true, token: TOKEN, allowed_mailboxes: ["a", 3, "b", "a"], allow_writes: true, export_dir: "/tmp/x" }),
    ).toEqual({ enabled: true, token: TOKEN, allowed_mailboxes: ["a", "b"], allow_writes: true, export_dir: "/tmp/x" });
    // wrong types fall back to the safe default of each field
    expect(normalizeMcp({ enabled: "yes", token: 12, allowed_mailboxes: "a", allow_writes: 1, export_dir: "" })).toEqual(DEFAULT_MCP);
  });

  it("a malformed token means disabled (fail closed)", () => {
    expect(normalizeMcp({ enabled: true, token: "short" })).toEqual(DEFAULT_MCP);
    expect(normalizeMcp({ enabled: true, token: null })).toEqual(DEFAULT_MCP);
    // a valid token is kept while disabled
    expect(normalizeMcp({ enabled: false, token: TOKEN })).toEqual({ ...DEFAULT_MCP, token: TOKEN });
  });

  it("detects a temporary location of the executable (disk image, translocated or temporary copy)", () => {
    expect(isTemporaryLocation("/Applications/Mbox Viewer.app/Contents/MacOS/mbox-viewer")).toBe(false);
    expect(isTemporaryLocation("C:\\Program Files\\Mbox Viewer\\mbox-viewer.exe")).toBe(false);
    expect(isTemporaryLocation("/Volumes/Mbox Viewer/Mbox Viewer.app/Contents/MacOS/mbox-viewer")).toBe(true);
    expect(
      isTemporaryLocation("/private/var/folders/xy/abc/T/AppTranslocation/1234/d/Mbox Viewer.app/Contents/MacOS/mbox-viewer"),
    ).toBe(true);
    expect(isTemporaryLocation("C:\\Users\\emma\\AppData\\Local\\Temp\\mbox-viewer.exe")).toBe(true);
  });
});
