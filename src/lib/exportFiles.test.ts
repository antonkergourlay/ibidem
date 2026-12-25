import { afterEach, describe, expect, it } from "vitest";
import { setLang } from "../i18n";
import { exportFileName, exportSelectionName } from "./exportFiles";

describe("export file names", () => {
  afterEach(() => setLang("en"));

  it("adds the extension of the format", () => {
    expect(exportFileName("Invoices", "mbox")).toBe("Invoices.mbox");
    expect(exportFileName("Invoices", "eml_zip")).toBe("Invoices.zip");
  });

  it("keeps an extension already present (any case)", () => {
    expect(exportFileName("Archive.MBOX", "mbox")).toBe("Archive.MBOX");
    expect(exportFileName("Archive.zip", "eml_zip")).toBe("Archive.zip");
  });

  it("never proposes a path or forbidden characters", () => {
    expect(exportFileName("../a/b:c", "mbox")).toBe("b_c.mbox");
    expect(exportFileName("Client: A/B?", "eml_zip")).toBe("B_.zip");
    expect(exportFileName("   ", "mbox")).toBe("messages.mbox");
    expect(exportFileName("con", "mbox")).toBe("_con.mbox");
  });

  it("names a selection after its size, in the interface language", () => {
    expect(exportSelectionName(1)).toBe("1 message");
    expect(exportSelectionName(3)).toBe("3 messages");
    setLang("fr");
    expect(exportSelectionName(3)).toBe("3 messages");
  });
});
