import { describe, expect, it } from "vitest";
import { chipLabels, isHiddenLabel, sidebarLabels, systemLabel } from "./labels";

describe("system labels (mirror of query/parser.rs)", () => {
  it("recognizes the French and English aliases, case and accents ignored", () => {
    const cases: Array<[string, string]> = [
      ["Envoyés", "sent"],
      ["Messages envoyés", "sent"],
      ["Sent", "sent"],
      ["Non lus", "unread"],
      ["Brouillons", "drafts"],
      ["Draft", "drafts"],
      ["Suivis", "starred"],
      ["Corbeille", "trash"],
      ["Boîte de réception", "inbox"],
      ["BOITE DE RECEPTION", "inbox"],
      ["Spam", "spam"],
      ["Important", "important"],
    ];
    for (const [label, expected] of cases) expect(systemLabel(label), label).toBe(expected);
    expect(systemLabel("Invoices")).toBeNull();
  });

  it("hides the technical Opened label in chips and in the sidebar", () => {
    expect(isHiddenLabel("Opened")).toBe(true);
    expect(chipLabels(["Opened", "Invoices", "Envoyés"])).toEqual(["Invoices"]);
    const shown = sidebarLabels([
      { label: "Opened", count: 30 },
      { label: "Invoices", count: 5 },
      { label: "Inbox", count: 40 },
    ]).map((l) => l.label);
    expect(shown).toEqual(["Inbox", "Invoices"]);
  });
});
