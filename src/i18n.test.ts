import { afterEach, describe, expect, it } from "vitest";
import messagesDoc from "../docs/messages.md?raw";
import { MODEL_ERRORS, SEMANTIC_WARNINGS } from "./api/mockMessages";
import { MESSAGES, detectLang, getLang, getLocale, localeFor, resolveLanguage, setLang, t, tn, translate } from "./i18n";

/** Codes of a docs/messages.md table whose header contains `heading`. */
function codesOf(heading: string): string[] {
  const start = messagesDoc.indexOf(heading);
  const section = messagesDoc.slice(start, messagesDoc.indexOf("\n## ", start + 1));
  return [...section.matchAll(/^\|[^|]*\| `([a-z_]+)` \|/gm)].map((m) => m[1] ?? "");
}

describe("i18n", () => {
  afterEach(() => setLang("en"));

  it("detects the system language", () => {
    expect(detectLang("fr-CA")).toBe("fr");
    expect(detectLang("en-GB")).toBe("en");
    expect(detectLang("de-DE")).toBe("en");
    expect(detectLang(undefined)).toBe("en");
  });

  it("resolves the language setting (system follows navigator.language)", () => {
    expect(resolveLanguage("system", "fr-FR")).toBe("fr");
    expect(resolveLanguage("system", "en-US")).toBe("en");
    expect(resolveLanguage("system", "es-ES")).toBe("en");
    expect(resolveLanguage("en", "fr-FR")).toBe("en");
    expect(resolveLanguage("fr", "en-US")).toBe("fr");
  });

  it("Intl locale: the system region when it matches the language, the bare language otherwise", () => {
    expect(localeFor("fr", "fr-CA")).toBe("fr-CA");
    expect(localeFor("fr", "en-GB")).toBe("fr");
    expect(localeFor("en", "en-GB")).toBe("en-GB");
    expect(localeFor("en", "de-DE")).toBe("en");
  });

  it("setLang updates the language, the Intl locale and <html lang>", () => {
    setLang("fr", "fr-CA");
    expect(getLang()).toBe("fr");
    expect(getLocale()).toBe("fr-CA");
    expect(document.documentElement.lang).toBe("fr");
  });

  it("translates and interpolates", () => {
    setLang("fr");
    expect(getLang()).toBe("fr");
    expect(t("sidebar.importedFrom", { path: "/Mail/Export" })).toBe("Importé depuis /Mail/Export");
    setLang("en");
    expect(t("sidebar.importedFrom", { path: "/Mail/Export" })).toBe("Imported from /Mail/Export");
  });

  it("translate(): dynamic key, null when the key does not exist", () => {
    expect(translate("error.tag_exists", { name: "A" })).toBe("A tag named “A” already exists");
    expect(translate("error.no_such_code")).toBeNull();
    expect(translate("toString")).toBeNull();
  });

  it("handles plurals", () => {
    setLang("fr");
    expect(tn("list.results", 0)).toBe("0 résultat");
    expect(tn("list.results", 1)).toBe("1 résultat");
    expect(tn("list.results", 1234)).toBe("1\u202f234 résultats");
    setLang("en");
    expect(tn("list.results", 1)).toBe("1 result");
    expect(tn("list.results", 2)).toBe("2 results");
  });

  it("fr and en define exactly the same keys", () => {
    expect(Object.keys(MESSAGES.en).sort()).toEqual(Object.keys(MESSAGES.fr).sort());
    for (const v of Object.values(MESSAGES.en)) expect(v.trim()).not.toBe("");
    for (const v of Object.values(MESSAGES.fr)) expect(v.trim()).not.toBe("");
  });

  it("every code of docs/messages.md has a translation (error.<code>, warning.<code>, stale.<reason>)", () => {
    const errors = [
      ...codesOf("## Annotations"),
      ...codesOf("## Opening a source"),
      ...codesOf("## Dynamic folders and export"),
      ...codesOf("## Update check"),
    ];
    const warnings = [...codesOf("## Search warnings"), ...codesOf("## Mailbox warnings")].filter((c) => c !== "other");
    const reasons = [...messagesDoc.matchAll(/^\| `MSG_[A-Z_]+` \| `([a-z_]+)` \|/gm)].map((m) => m[1] ?? "");
    expect(errors.length).toBeGreaterThanOrEqual(22);
    expect(warnings.length).toBeGreaterThanOrEqual(17);
    expect(reasons).toHaveLength(10);
    const keys = new Set(Object.keys(MESSAGES.en));
    const missing = [
      ...errors.map((c) => `error.${c}`),
      ...warnings.map((c) => `warning.${c}`),
      ...reasons.map((r) => `stale.${r}`),
    ].filter((k) => !keys.has(k));
    expect(missing).toEqual([]);
    // `other` keeps the free English wording of the backend
    expect(keys.has("warning.other")).toBe(false);
  });

  it("every meaning search code (local model) has a translation: model_* as error.<code>, semantic_* as warning.<code>", () => {
    const documented = [...messagesDoc.matchAll(/^\|[^|]*\| `((?:model|semantic)_[a-z_]+)` \|/gm)].map((m) => m[1] ?? "");
    const codes = new Set([...documented, ...Object.keys(MODEL_ERRORS), ...Object.keys(SEMANTIC_WARNINGS)]);
    expect(codes.size).toBeGreaterThanOrEqual(8);
    const keys = new Set(Object.keys(MESSAGES.en));
    const missing = [...codes].map((c) => (c.startsWith("model_") ? `error.${c}` : `warning.${c}`)).filter((k) => !keys.has(k));
    expect(missing).toEqual([]);
  });

  it("no em dash in any UI string", () => {
    for (const lang of ["en", "fr"] as const) {
      for (const v of Object.values(MESSAGES[lang])) expect(v).not.toContain("\u2014");
    }
  });
});
