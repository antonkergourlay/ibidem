import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { setLang } from "../i18n";
import { sourceText, splitRefs, withSources } from "./citations";

const letter = { reference: "M3", from: "Paul Martin", date: Date.UTC(2019, 2, 12, 12) / 1000, subject: "Le toit" };
const report = { ...letter, reference: "M4", file: { name: "CR visite.pdf" } };

beforeEach(() => setLang("fr"));
afterEach(() => setLang("en"));

describe("sources in full", () => {
  it("name the email, and the attached file", () => {
    expect(sourceText(letter)).toBe("[mail de Paul Martin, 12 mars 2019, « Le toit »]");
    expect(sourceText(report)).toBe("[pièce jointe « CR visite.pdf », mail de Paul Martin, 12 mars 2019, « Le toit »]");
    expect(sourceText({ ...letter, from: "Odile" })).toContain("[mail d'Odile, ");
    expect(sourceText({ from: "", date: null, subject: " " })).toBe("[mail]");
  });

  it("are written once for sentences in a row from the same email", () => {
    const [toit, note] = [sourceText(letter), sourceText(report)];
    const text = "Il fuit [M3]. Il est grand [M3]. Il coûte cher [M4]. Il tient [M3].\nEncore [M3]. Bof. Fin [M3].";
    expect(withSources(text, [letter, report])).toBe(`Il fuit. Il est grand ${toit}. Il coûte cher ${note}. Il tient ${toit}.\nEncore ${toit}. Bof. Fin ${toit}.`);
  });

  it("take the place of the references, unknown ones go", () => {
    expect(splitRefs("Il fuit [M3, M12]. Oui")).toEqual(["Il fuit", ["M3", "M12"], ". Oui"]);
    expect(withSources("Il fuit [M3, M12]. Vu [1] à [M9] Tours.", [letter])).toBe("Il fuit [mail de Paul Martin, 12 mars 2019, « Le toit »]. Vu [1] à Tours.");
  });
});
