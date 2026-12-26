import { afterEach, describe, expect, it } from "vitest";
import type { AppError, Warning } from "../api/types";
import { setLang } from "../i18n";
import { errorMessage, toAppError, warningMessage } from "./errors";

const coded = (code: string | null, params: Record<string, string>, message: string, kind: AppError["kind"] = "other"): AppError => ({
  kind,
  message,
  code,
  params,
});

describe("errorMessage: translation by code", () => {
  afterEach(() => setLang("en"));

  it("English: every annotation code, params interpolated", () => {
    setLang("en");
    expect(errorMessage(coded("name_empty", {}, "x"))).toBe("The name cannot be empty");
    expect(errorMessage(coded("name_too_long", { max: "60" }, "x"))).toBe("The name cannot exceed 60 characters");
    expect(errorMessage(coded("name_control_chars", {}, "x"))).toBe("The name cannot contain control characters");
    expect(errorMessage(coded("name_quotes", {}, "x"))).toBe("The name cannot contain quotation marks");
    expect(errorMessage(coded("tag_exists", { name: "client atlas" }, "x"))).toBe("A tag named “client atlas” already exists");
    expect(errorMessage(coded("folder_exists", { name: "Trips" }, "x"))).toBe("A folder named “Trips” already exists");
    expect(errorMessage(coded("invalid_color", { color: "16", max: "15" }, "x"))).toBe("Invalid color: 16 (expected 0 to 15)");
    expect(errorMessage(coded("tag_not_found", { id: "t_1" }, "x"))).toBe("Tag not found: t_1");
    expect(errorMessage(coded("folder_not_found", { id: "f_2" }, "x"))).toBe("Folder not found: f_2");
    expect(errorMessage(coded("folder_cap", { count: "612345", max: "500000" }, "x"))).toBe(
      "Too many results (612,345) for a folder (max 500,000)",
    );
    expect(errorMessage(coded("mailbox_not_ready", { name: "Archive", status: "stale" }, "x", "index"))).toBe(
      "The mailbox “Archive” is not ready: wait for indexing to finish or reindex it.",
    );
    expect(errorMessage(coded("attachment_open_declined", {}, "x"))).toBe("The attachment was not opened.");
    expect(errorMessage(coded("indexing_start_failed", { error: "disk full" }, "x"))).toBe("Indexing could not start: disk full");
  });

  it("French: the same codes, translated", () => {
    setLang("fr");
    expect(errorMessage(coded("file_not_found", {}, "I/O: /a.mbox: No such file", "io"))).toMatch(/^Le fichier est introuvable/);
    expect(errorMessage(coded("file_access_denied", {}, "I/O: /a.mbox: denied", "io"))).toMatch(/^L'ordinateur ne laisse pas Ibidem/);
    expect(errorMessage(coded("source_modified", { path: "/a.mbox" }, "x"))).toMatch(/a changé depuis son indexation/);
    expect(errorMessage(coded("not_a_mailbox", { name: "notes.mbox" }, "x"))).toMatch(/^« notes\.mbox » n'est pas une boîte mail/);
    expect(errorMessage(coded("attachment_refused", { name: "jeu.exe" }, "x"))).toMatch(/^Par sécurité, « jeu\.exe » ne s'ouvre pas d'ici/);
    expect(errorMessage(coded("name_empty", {}, "x"))).toBe("Le nom ne peut pas être vide");
    expect(errorMessage(coded("name_too_long", { max: "60" }, "x"))).toBe("Le nom ne doit pas dépasser 60 caractères");
    expect(errorMessage(coded("tag_exists", { name: "X" }, "x"))).toBe("Un tag nommé « X » existe déjà");
    expect(errorMessage(coded("folder_cap", { count: "612345", max: "500000" }, "x"))).toBe(
      "Trop de résultats (612 345) pour un dossier (max 500 000)",
    );
    expect(errorMessage(coded("mailbox_not_ready", { name: "Boîte", status: "indexing" }, "x", "index"))).toBe(
      "La boîte mail « Boîte » n'est pas prête : attendez la fin de l'indexation ou réindexez-la.",
    );
    expect(errorMessage(coded("indexing_start_failed", { error: "disk full" }, "x"))).toBe("L'indexation n'a pas pu démarrer : disk full");
  });

  it("archive codes (v0.8): byte counts of not_enough_disk_space shown as sizes, in English and French", () => {
    setLang("en");
    expect(errorMessage(coded("not_enough_disk_space", { needed: "52500000000", available: "12000000000" }, "x"))).toBe(
      "There isn't enough disk space to extract this mailbox: 52.5 GB needed, 12.0 GB available. Free up some space and try again.",
    );
    expect(errorMessage(coded("archive_entry_required", { count: "1200" }, "x"))).toBe(
      "The archive contains 1,200 mailboxes. Choose the one to open.",
    );
    expect(errorMessage(coded("archive_entry_not_found", { entry: "Takeout/Mail/Work.mbox" }, "x"))).toBe(
      "The archive contains no mailbox named “Takeout/Mail/Work.mbox”.",
    );
    expect(errorMessage(coded("archive_has_no_mailbox", {}, "x"))).toBe("The archive contains no mbox file.");
    expect(errorMessage(coded("archive_unreadable", {}, "x"))).toBe(
      "The archive can't be read. It may be damaged, incomplete or encrypted.",
    );
    setLang("fr");
    expect(errorMessage(coded("not_enough_disk_space", { needed: "52500000000", available: "12000000000" }, "x"))).toBe(
      "Il n'y a pas assez d'espace disque pour extraire cette boîte : 52,5 Go nécessaires, 12,0 Go disponibles. Libérez de l'espace et réessayez.",
    );
    expect(errorMessage(coded("not_enough_disk_space", { needed: "900", available: "512000000" }, "x"))).toBe(
      "Il n'y a pas assez d'espace disque pour extraire cette boîte : 900 octets nécessaires, 512,0 Mo disponibles. Libérez de l'espace et réessayez.",
    );
    // a value that is not plain digits is shown as received
    setLang("en");
    expect(errorMessage(coded("not_enough_disk_space", { needed: "about 5 GB", available: "1 GB" }, "x"))).toMatch(/: about 5 GB needed, 1 GB available\./);
  });

  it("a name made of digits is not reformatted as a number", () => {
    expect(errorMessage(coded("tag_exists", { name: "2024" }, "x"))).toBe("A tag named “2024” already exists");
  });

  it("falls back to the English message: no code, unknown code, or the English text alone", () => {
    expect(errorMessage(new Error("boom"))).toBe("boom");
    expect(errorMessage(coded(null, {}, "Unexpected error"))).toBe("Unexpected error");
    expect(errorMessage(coded("brand_new_code", {}, "Something new happened"))).toBe("Something new happened");
    // no more matching on English text: an old-style error without a code is shown as is
    setLang("fr");
    expect(errorMessage({ kind: "other", message: "The name cannot be empty" })).toBe("The name cannot be empty");
  });
});

describe("toAppError", () => {
  it("keeps code and params of a backend error", () => {
    expect(toAppError(coded("tag_exists", { name: "A" }, 'A tag named "A" already exists'))).toEqual(
      coded("tag_exists", { name: "A" }, 'A tag named "A" already exists'),
    );
  });

  it("normalises missing or malformed code/params", () => {
    expect(toAppError({ kind: "io", message: "I/O: x" })).toEqual({ kind: "io", message: "I/O: x", code: null, params: {} });
    expect(toAppError({ kind: "weird", message: "m", code: 3, params: { a: 1, b: "two" } })).toEqual({
      kind: "other",
      message: "m",
      code: null,
      params: { b: "two" },
    });
    expect(toAppError("plain")).toEqual({ kind: "other", message: "plain", code: null, params: {} });
    expect(toAppError(new Error("e"))).toEqual({ kind: "other", message: "e", code: null, params: {} });
  });
});

describe("warningMessage: search warnings translated by code", () => {
  afterEach(() => setLang("en"));
  const w = (code: string, params: Record<string, string>, message = "fallback"): Warning => ({ code, params, message });

  it("English and French, params interpolated", () => {
    setLang("en");
    expect(warningMessage(w("unknown_operator", { op: "foo" }))).toBe("Unknown operator “foo:” (searched as text)");
    expect(warningMessage(w("invalid_date", { op: "after", value: "someday" }))).toBe("Invalid date for after: “someday”");
    expect(warningMessage(w("unknown_tag", { name: "Work" }))).toBe("Unknown tag: “Work”");
    expect(warningMessage(w("nesting_too_deep", { max: "32" }))).toBe("Nesting too deep: groups flattened beyond 32 levels");
    setLang("fr");
    expect(warningMessage(w("unknown_operator", { op: "foo" }))).toBe("Opérateur inconnu « foo: » (recherché comme texte)");
    expect(warningMessage(w("invalid_size", { op: "larger", value: "1.5M" }))).toBe("Taille invalide pour larger : « 1.5M »");
    expect(warningMessage(w("unknown_folder", { name: "Trips" }))).toBe("Dossier inconnu : « Trips »");
    expect(warningMessage(w("unclosed_paren", {}))).toBe("Parenthèse non fermée");
  });

  it("code `other` or unknown code: English message", () => {
    setLang("fr");
    expect(warningMessage(w("other", {}, "Something odd"))).toBe("Something odd");
    expect(warningMessage(w("future_code", { a: "b" }, "Future text"))).toBe("Future text");
  });
});

describe("meaning search codes (local model)", () => {
  afterEach(() => setLang("en"));

  it("semantic_index_incomplete groups the counts of the current locale", () => {
    const w: Warning = { code: "semantic_index_incomplete", params: { done: "12000", total: "50000" }, message: "x" };
    setLang("en", "en-US");
    expect(warningMessage(w)).toBe("AI search covers 12,000 of 50,000 messages for now");
    setLang("fr", "fr-FR");
    expect(warningMessage(w)).toBe("La recherche IA couvre 12 000 messages sur 50 000 pour l'instant");
  });

  it("model_not_enough_disk_space writes the byte counts as sizes", () => {
    setLang("en", "en-US");
    const e = { kind: "other", code: "model_not_enough_disk_space", params: { needed: "156143483", available: "52000000" }, message: "x" };
    expect(errorMessage(e)).toBe(
      "There isn't enough disk space to install the AI search model: 156.1 MB needed, 52.0 MB available. Free up some space and try again.",
    );
  });
});
