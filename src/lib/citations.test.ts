import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { setLang } from "../i18n";
import { sourceText, splitRefs, withSources } from "./citations";

const letter = { reference: "M3", from: "Paul Martin", date: Date.UTC(2019, 2, 12, 12) / 1000, subject: "Le toit" };
const report = { ...letter, reference: "M4", file: { name: "CR visite.pdf" } };

beforeEach(() => setLang("fr"));
afterEach(() => setLang("en"));

describe("sources of a copied text", () => {
  it("name the email with its time, and the attached file", () => {
    expect(sourceText(letter)).toMatch(/^\[mail de Paul Martin, 12 mars 2019, \d\d:00, « Le toit »\]$/);
    expect(sourceText(report)).toMatch(/^\[pièce jointe « CR visite.pdf », mail de Paul Martin, 12 mars 2019, \d\d:00, « Le toit »\]$/);
    expect(sourceText({ ...letter, from: "Odile" })).toContain("[mail d'Odile, ");
    expect(sourceText({ from: "", date: null, subject: " " })).toBe("[mail]");
  });

  it("are in full in the place of a lone reference, unknown ones go", () => {
    expect(splitRefs("Il fuit [M3, M12]. Oui")).toEqual(["Il fuit", ["M3", "M12"], ". Oui"]);
    expect(withSources("Il fuit [M3, M12]. Vu [1] à [M9] Tours.", [letter])).toBe(`Il fuit ${sourceText(letter)}. Vu [1] à Tours.`);
    expect(withSources("Il fuit [M9].", [letter])).toBe("Il fuit.");
  });

  it("have a short name and one list when there are several references", () => {
    const text = "- Il fuit [M3]. Il est grand [M3].\n- Il coûte cher [M4].\n- Il tient [M3]. Bof. Fin [M3, M4].";
    expect(withSources(text, [letter, report])).toBe(
      [
        "- Il fuit. Il est grand [Paul Martin, 12 mars 2019].",
        "- Il coûte cher [« CR visite.pdf », Paul Martin, 12 mars 2019].",
        "- Il tient [Paul Martin, 12 mars 2019]. Bof. Fin [Paul Martin, 12 mars 2019 ; « CR visite.pdf », Paul Martin, 12 mars 2019].",
        "",
        "Sources",
        `- ${sourceText(letter).slice(1, -1)}`,
        `- ${sourceText(report).slice(1, -1)}`,
      ].join("\n"),
    );
  });

  it("are told apart when the same person wrote twice the same day, even the same minute", () => {
    const later = { ...letter, reference: "M5", date: letter.date + 600 };
    const twin = { ...later, reference: "M6", subject: "Le toit (suite)" };
    const copied = withSources("Un [M3]. Deux [M5]. Trois [M6].", [letter, later, twin]);
    expect(copied).toMatch(/^Un \[Paul Martin, 12 mars 2019, \d\d:00\]\. Deux \[Paul Martin, 12 mars 2019, \d\d:10\]\. Trois \[Paul Martin, 12 mars 2019, \d\d:10 \(2\)\]\./);
    expect(copied).toMatch(/« Le toit \(suite\) » \(2\)$/);
  });
});
