import { describe, expect, it } from "vitest";
import messagesDoc from "../../docs/messages.md?raw";
import { DICTATION_ERRORS, ERRORS, MODEL_ERRORS, SEMANTIC_WARNINGS, SOURCE_WARNINGS, UPDATE_ERRORS, WARNINGS } from "./mockMessages";

/** `[code, message]` of the rows of the docs/messages.md section starting at `heading`. */
function rowsOf(heading: string): [string, string][] {
  const start = messagesDoc.indexOf(heading);
  const section = messagesDoc.slice(start, messagesDoc.indexOf("\n## ", start + 1));
  return [...section.matchAll(/^\|[^|]*\| `([a-z_]+)` \|[^|]*\| `(.+)` \|$/gm)].map((m) => [m[1] ?? "", m[2] ?? ""]);
}

describe("mock message tables follow docs/messages.md", () => {
  it("error codes and English templates", () => {
    const rows = [...rowsOf("## Annotations"), ...rowsOf("## Opening a source"), ...rowsOf("## Dynamic folders and export")].filter(
      ([code]) => !(code in MODEL_ERRORS),
    );
    expect(rows.length).toBeGreaterThanOrEqual(28);
    expect(Object.entries(ERRORS).sort()).toEqual(rows.sort());
  });

  it("dictation codes and English templates", () => {
    expect(Object.entries(DICTATION_ERRORS).sort()).toEqual(rowsOf("## Dictation").sort());
  });

  it("warning codes and English templates (`other` has no template)", () => {
    const rows = rowsOf("## Search warnings").filter(([code]) => code !== "other" && !(code in SEMANTIC_WARNINGS));
    expect(rows.length).toBeGreaterThanOrEqual(17);
    expect(Object.entries(WARNINGS).sort()).toEqual(rows.sort());
  });

  it("meaning search codes (local model): every documented model_ or semantic_ row has the same template here", () => {
    const ours: Record<string, string> = { ...MODEL_ERRORS, ...SEMANTIC_WARNINGS };
    expect(Object.keys(ours).sort()).toEqual([
      "model_checksum_mismatch",
      "model_download_failed",
      "model_install_running",
      "model_not_enough_disk_space",
      "model_not_installed",
      "model_unreadable",
      "semantic_index_incomplete",
      "semantic_query_empty",
    ]);
    const documented = [...messagesDoc.matchAll(/^\|[^|]*\| `((?:model|semantic)_[a-z_]+)` \|[^|]*\| `(.+)` \|$/gm)];
    for (const [, code = "", message] of documented) expect([code, ours[code]]).toEqual([code, message]);
  });

  it("update check codes and English templates (v0.12)", () => {
    const rows = rowsOf("## Update check");
    expect(rows.length).toBeGreaterThanOrEqual(1);
    expect(Object.entries(UPDATE_ERRORS).sort()).toEqual(rows.sort());
  });

  it("mailbox warning codes and English templates (v0.8)", () => {
    const rows = rowsOf("## Mailbox warnings");
    expect(rows.length).toBeGreaterThanOrEqual(1);
    expect(Object.entries(SOURCE_WARNINGS).sort()).toEqual(rows.sort());
  });
});
