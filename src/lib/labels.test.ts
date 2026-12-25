import { describe, expect, it } from "vitest";
import { chipLabels, isHiddenLabel, sidebarLabels, systemLabel, LABELS_SHOWN, splitSidebarLabels } from "./labels";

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

  it("puts the automatic labels and the end of a long list behind More labels", () => {
    const of = (...names: string[]) => names.map((label) => ({ label, count: 1 }));
    const names = (list: { label: string }[]) => list.map((l) => l.label);
    const { main, more } = splitSidebarLabels(of("Inbox", "Unread", "Spam", "Archivés", "Catégorie : Promotions", "Category Social", "Famille", "Categories"));
    expect(names(main)).toEqual(["Inbox", "Famille", "Categories"]);
    expect(names(more)).toEqual(["Unread", "Spam", "Archivés", "Catégorie : Promotions", "Category Social"]);
    const many = splitSidebarLabels(of(...Array.from({ length: 14 }, (_, i) => `Label ${i}`)));
    expect([many.main.length, many.more.length]).toEqual([LABELS_SHOWN, 4]);
    // nothing to hide: no button
    expect(splitSidebarLabels(of("Inbox", "Unread", "Famille")).more).toEqual([]);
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
