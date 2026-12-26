import { afterEach, describe, expect, it } from "vitest";
import type { MailboxInfo, StatusReason } from "../api/types";
import { setLang } from "../i18n";
import { indexNeedsRebuild, mailboxLabel, mailboxWarnings, needsAutoRebuild, sourceText, sourceTitle, statusText } from "./mailbox";

type M = Pick<MailboxInfo, "status" | "status_reason" | "status_message">;
const mb = (status: MailboxInfo["status"], status_reason: StatusReason | null, status_message: string | null = null): M => ({
  status,
  status_reason,
  status_message,
});

describe("mailbox status reason", () => {
  afterEach(() => setLang("en"));

  it("translates every reason through stale.<reason>, in English and French", () => {
    setLang("en");
    expect(statusText(mb("stale", "modified", "File modified since indexing"))).toMatch(/^The file has changed/);
    expect(statusText(mb("stale", "old_format"))).toMatch(/earlier version/);
    expect(statusText(mb("stale", "incomplete"))).toMatch(/did not finish/);
    expect(statusText(mb("stale", "unreadable_index"))).toMatch(/cannot be read/);
    expect(statusText(mb("error", "cancelled"))).toMatch(/cancelled/);
    expect(statusText(mb("error", "internal"))).toMatch(/internal error/);
    expect(statusText(mb("missing", "missing"))).toMatch(/can't be found/);
    setLang("fr");
    expect(statusText(mb("stale", "modified"))).toMatch(/^Le fichier a été modifié/);
    expect(statusText(mb("stale", "old_format"))).toMatch(/version précédente/);
    expect(statusText(mb("error", "cancelled"))).toMatch(/annulée/);
  });

  it("reads status_reason only: the English message is a fallback when there is no reason", () => {
    // no pattern matching on the English text any more
    expect(statusText(mb("stale", null, "Index format outdated"))).toBe("Index format outdated");
    expect(statusText(mb("error", null, "disk on fire"))).toBe("disk on fire");
    expect(statusText(mb("error", null, null))).toBeNull();
    expect(needsAutoRebuild(mb("stale", null, "Index format outdated"))).toBe(false);
  });

  it("automatic rebuild for an outdated format or incomplete indexing only", () => {
    expect(needsAutoRebuild(mb("stale", "old_format"))).toBe(true);
    expect(needsAutoRebuild(mb("stale", "incomplete"))).toBe(true);
    expect(needsAutoRebuild(mb("stale", "unreadable_index"))).toBe(false);
    expect(needsAutoRebuild(mb("stale", "modified"))).toBe(false);
    expect(needsAutoRebuild(mb("error", "cancelled"))).toBe(false);
  });

  it("an index to rebuild although the file did not change", () => {
    expect(indexNeedsRebuild(mb("stale", "old_format"))).toBe(true);
    expect(indexNeedsRebuild(mb("stale", "incomplete"))).toBe(true);
    expect(indexNeedsRebuild(mb("stale", "unreadable_index"))).toBe(true);
    expect(indexNeedsRebuild(mb("stale", "modified"))).toBe(false);
    expect(indexNeedsRebuild(mb("stale", null))).toBe(false);
    expect(indexNeedsRebuild(mb("error", "incomplete"))).toBe(false);
  });
});

describe("folder sources", () => {
  afterEach(() => setLang("en"));

  it("translates the reasons of a folder that can no longer be imported", () => {
    setLang("en");
    expect(statusText(mb("error", "no_mail_files"))).toMatch(/no longer contains any \.eml/);
    expect(statusText(mb("error", "too_many_files"))).toMatch(/more mail files than the app can import/);
    setLang("fr");
    expect(statusText(mb("error", "no_mail_files"))).toMatch(/ne contient plus aucun fichier/);
  });

  it("a job stopped by a full disk is explained in the interface language (v0.8)", () => {
    const full = mb("error", "not_enough_disk_space", "Not enough disk space to extract or index this mailbox");
    setLang("en");
    expect(statusText(full)).toBe("There wasn't enough disk space to extract or index this mailbox. Free up some space and reindex it.");
    setLang("fr");
    expect(statusText(full)).toBe("Il n'y avait pas assez d'espace disque pour extraire ou indexer cette boîte. Libérez de l'espace et réindexez-la.");
  });

  it("tells a selection of files apart from the whole folder", () => {
    setLang("en");
    expect(mailboxLabel({ name: "archive", selected_files: null })).toBe("archive");
    expect(mailboxLabel({ name: "archive", selected_files: 3 })).toBe("archive (3 files)");
    expect(mailboxLabel({ name: "archive", selected_files: 1 })).toBe("archive (1 file)");
    setLang("fr");
    expect(mailboxLabel({ name: "archive", selected_files: 3 })).toBe("archive (3 fichiers)");
  });
});

describe("mailbox kinds (v0.8)", () => {
  afterEach(() => setLang("en"));

  it("the tooltip tells the kind of the source and its path", () => {
    setLang("en");
    expect(sourceTitle({ kind: "mbox", path: "/a/All mail.mbox" })).toBe("/a/All mail.mbox");
    expect(sourceTitle({ kind: "eml", path: "/a/x.eml" })).toBe("Imported from /a/x.eml");
    expect(sourceTitle({ kind: "emlx", path: "/a/1.emlx" })).toBe("Imported from /a/1.emlx");
    expect(sourceTitle({ kind: "folder", path: "/a/Export" })).toBe("Imported from /a/Export");
    expect(sourceTitle({ kind: "maildir", path: "/m/Maildir" })).toBe("Maildir folder imported from /m/Maildir");
    expect(sourceTitle({ kind: "archive_zip", path: "/d/Takeout.zip" })).toBe("Extracted from the zip archive /d/Takeout.zip");
    // the mailboxes of one archive, and a joined split export, are told apart
    const entry = (name: string, path = "/d/Takeout.zip") => ({ path, entry: name });
    expect(sourceTitle({ kind: "archive_zip", path: "/d/Takeout.zip", archive_parts: [entry("Takeout/Mail/Sent.mbox")] })).toBe(
      "Extracted from Takeout/Mail/Sent.mbox in the zip archive /d/Takeout.zip",
    );
    expect(
      sourceTitle({
        kind: "archive_zip",
        path: "/d/t-001.zip",
        archive_parts: [entry("Takeout/Mail/All-001.mbox", "/d/t-001.zip"), entry("Takeout/Mail/All-002.mbox", "/d/t-002.zip")],
      }),
    ).toBe("Joined from the 2 parts of a split export, the first one being Takeout/Mail/All-001.mbox in the zip archive /d/t-001.zip");
    expect(sourceTitle({ kind: "gzip", path: "/a/Old.mbox.gz" })).toBe("Extracted from the compressed file /a/Old.mbox.gz");
    setLang("fr");
    expect(sourceTitle({ kind: "maildir", path: "/m/Maildir" })).toBe("Dossier Maildir importé depuis /m/Maildir");
    expect(sourceTitle({ kind: "archive_zip", path: "/d/Takeout.zip" })).toBe("Extrait de l'archive zip /d/Takeout.zip");
    expect(sourceTitle({ kind: "gzip", path: "/a/Old.mbox.gz" })).toBe("Extrait du fichier compressé /a/Old.mbox.gz");
  });

  it("the line under the counters names the imported sources, not an mbox file or a single message", () => {
    setLang("en");
    expect(sourceText("mbox")).toBeNull();
    expect(sourceText("eml")).toBeNull();
    expect(sourceText("emlx")).toBeNull();
    expect(sourceText("folder")).toBe("Imported from a folder");
    expect(sourceText("maildir")).toBe("Imported from a Maildir folder");
    expect(sourceText("archive_zip")).toBe("Extracted from a zip archive");
    expect(sourceText("gzip")).toBe("Extracted from a .gz file");
    setLang("fr");
    expect(sourceText("archive_zip")).toBe("Extrait d'une archive zip");
  });

  it("an archive read with errors says that mail may be missing", () => {
    setLang("fr");
    const m = { warnings: [], kind: "archive_zip", status: "ready", error_count: 1 } as const;
    expect(mailboxWarnings({ ...m, warnings: [] })).toEqual([expect.stringMatching(/des mails peuvent manquer/)]);
    expect(mailboxWarnings({ ...m, warnings: [], error_count: 0 })).toEqual([]);
    // an mbox file counts its damaged messages, which are still in the list
    expect(mailboxWarnings({ ...m, warnings: [], kind: "mbox" })).toEqual([]);
  });

  it("source warnings are translated by code, the English text being the fallback", () => {
    setLang("en");
    const split = { code: "takeout_split_part", params: { part: "2" }, message: "English text" };
    expect(mailboxWarnings({ warnings: [] })).toEqual([]);
    expect(mailboxWarnings({ warnings: [split] })).toEqual([
      "This mailbox is part 2 of a Google Takeout export split into several zip files. Open all the zip files together to see every message.",
    ]);
    expect(mailboxWarnings({ warnings: [{ code: "something_new", params: {}, message: "Something new" }] })).toEqual(["Something new"]);
    setLang("fr");
    expect(mailboxWarnings({ warnings: [split] })[0]).toMatch(/^Cette boîte mail est la partie 2 d'un export Google Takeout/);
  });
});
