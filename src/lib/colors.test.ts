import { describe, expect, it } from "vitest";
import { TAG_COLORS } from "../api/types";
import { assignLabelColors, fileColor, labelColor, ownLabels, personColor } from "./colors";

const of = (...names: string[]) => names.map((label) => ({ label, count: 1 }));

describe("label colours", () => {
  it("gives each label of the user its own colour, whatever the order and the case", () => {
    const colors = assignLabelColors(of("Inbox", "Travaux", "Famille", "Opened", "Category Updates"), []);
    expect(colors.size).toBe(2);
    expect(labelColor("famille", colors)).toBe(labelColor("Famille", colors));
    expect(labelColor("Famille", colors)).not.toBe(labelColor("Travaux", colors));
    expect(assignLabelColors(of("Famille", "Travaux", "Inbox"), [])).toEqual(colors);
    expect(ownLabels(["Inbox", "Famille", "Category Updates"], colors)).toEqual(["Famille"]);
  });

  it("keeps the colours of the tags for the tags while the palette has others", () => {
    const labels = of(...Array.from({ length: 14 }, (_, i) => `Label ${i}`));
    const used = new Set(assignLabelColors(labels, [5, 14]).values());
    expect(used.size).toBe(14);
    expect(used).not.toContain(TAG_COLORS[5]?.bg);
    expect(used).not.toContain(TAG_COLORS[14]?.bg);
    expect(assignLabelColors(of(...Array.from({ length: 20 }, (_, i) => `Label ${i}`)), [5]).size).toBe(20);
  });

  it("system labels have the colour of their kind, automatic ones stay grey", () => {
    const none = assignLabelColors([], []);
    expect(labelColor("Boîte de réception", none)).toBe("var(--c-blue)");
    expect(labelColor("Suivis", none)).toBe("var(--c-amber)");
    expect(labelColor("Category Updates", none)).toBe("var(--text-3)");
  });

  it("a person keeps the same colour", () => {
    expect(personColor(" Emma.Carter@Example.com")).toBe(personColor("emma.carter@example.com"));
  });

  it("a file has the colour of its type", () => {
    expect(fileColor("facture.PDF", "application/octet-stream")).toBe("var(--c-red)");
    expect(fileColor("budget.xlsx", "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet")).toBe("var(--c-green)");
    expect(fileColor("lettre.docx", "application/vnd.openxmlformats-officedocument.wordprocessingml.document")).toBe("var(--c-blue)");
    expect(fileColor("plage.jpg", "image/jpeg")).toBe("var(--c-pink)");
  });
});
