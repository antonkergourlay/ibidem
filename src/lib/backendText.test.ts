import { afterEach, describe, expect, it } from "vitest";
import { setLang } from "../i18n";
import { displaySubject, translateCutBody } from "./backendText";

afterEach(() => setLang("en"));

describe("constants written by the backend", () => {
  it("subject of a message that could not be read, or without subject", () => {
    setLang("fr");
    expect(displaySubject("(unreadable message)")).toBe("(message illisible)");
    expect(displaySubject("  ")).toBe("(sans objet)");
    expect(displaySubject(" Bonjour ")).toBe("Bonjour");
  });

  it("marker of a cut body, at the end only", () => {
    setLang("fr");
    expect(translateCutBody("a\n\n[… content truncated …]")).toBe("a\n\n[… suite non affichée …]");
    expect(translateCutBody("<b>a</b>\n<p>[… content truncated …]</p>")).toBe("<b>a</b>\n<p>[… suite non affichée …]</p>");
    expect(translateCutBody("[… content truncated …] was quoted")).toBe("[… content truncated …] was quoted");
  });
});
