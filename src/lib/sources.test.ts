import { afterEach, describe, expect, it } from "vitest";
import { setLang } from "../i18n";
import { MAIL_FILE_EXTENSIONS, isArchiveFile, isMessageFile, mailFileFilters, planOpen, splitPart } from "./sources";

describe("mail sources", () => {
  afterEach(() => setLang("en"));

  it("the file dialog accepts mbox, mbx, eml, emlx, zip archives and gzip files", () => {
    expect([...MAIL_FILE_EXTENSIONS]).toEqual(["mbox", "mbx", "eml", "emlx", "zip", "gz"]);
    expect(mailFileFilters()).toEqual([{ name: "Mail files", extensions: ["mbox", "mbx", "eml", "emlx", "zip", "gz"] }]);
    setLang("fr");
    expect(mailFileFilters()[0]?.name).toBe("Fichiers mail");
  });

  it("recognizes single message files, whatever the case", () => {
    expect(isMessageFile("/a/b/Hello.eml")).toBe(true);
    expect(isMessageFile("C:\\Mail\\12345.EMLX")).toBe(true);
    expect(isMessageFile("/a/All mail.mbox")).toBe(false);
    expect(isMessageFile("/a/folder")).toBe(false);
    expect(isMessageFile("/a/notes.eml.txt")).toBe(false);
  });

  it("recognizes zip archives, whatever the case", () => {
    expect(isArchiveFile("/Users/emma/Downloads/takeout-20261130T091500Z-001.zip")).toBe(true);
    expect(isArchiveFile("C:\\Exports\\TAKEOUT.ZIP")).toBe(true);
    expect(isArchiveFile("/a/All mail.mbox")).toBe(false);
    expect(isArchiveFile("/a/notes.zip.txt")).toBe(false);
  });

  it("split Takeout parts: exactly three digits, in a Takeout archive only (backend rule)", () => {
    const all = "Takeout/Mail/All mail Including Spam and Trash";
    expect(splitPart("/d/export.zip", `${all}-002.mbox`)).toEqual({ key: all, base: "All mail Including Spam and Trash", part: 2 });
    expect(splitPart("C:\\d\\Takeout-1-001.zip", "A-007.mbox.gz")).toEqual({ key: "/A", base: "A", part: 7 });
    expect(splitPart("/d/takeout-1.zip", "Archive-2019.mbox")).toBeNull();
    expect(splitPart("/d/takeout-1.zip", "A-01.mbox")).toBeNull();
    expect(splitPart("/d/takeout-1.zip", "A-001.mbox/mbox")).toBeNull();
    expect(splitPart("/d/reports.zip", "Mail/Reports-123.mbox")).toBeNull();
  });

  it("one path per call, except several message files that become a single open_messages call", () => {
    expect(planOpen(["/a/All mail.mbox", "/b/Archive.mbx"])).toEqual([
      { type: "path", path: "/a/All mail.mbox" },
      { type: "path", path: "/b/Archive.mbx" },
    ]);
    expect(planOpen(["/m/one.eml"])).toEqual([{ type: "path", path: "/m/one.eml" }]);
    expect(planOpen(["/m/one.eml", "/m/two.EMLX", "/m/three.eml"])).toEqual([
      { type: "messages", paths: ["/m/one.eml", "/m/two.EMLX", "/m/three.eml"] },
    ]);
  });

  it("keeps the order, the message group taking the place of its first file", () => {
    expect(planOpen(["/a/x.mbox", "/m/one.eml", "/f/Exported", "/m/two.eml"])).toEqual([
      { type: "path", path: "/a/x.mbox" },
      { type: "messages", paths: ["/m/one.eml", "/m/two.eml"] },
      { type: "path", path: "/f/Exported" },
    ]);
  });

  it("no extension check for anything else: folders (even with a dot) and unknown files go to the backend", () => {
    expect(planOpen(["/Users/emma/Mail.backup", "/tmp/notes.txt"])).toEqual([
      { type: "path", path: "/Users/emma/Mail.backup" },
      { type: "path", path: "/tmp/notes.txt" },
    ]);
  });

  it("a single zip is listed then opened entry by entry; several zips form one open_archives call", () => {
    expect(planOpen(["/d/Takeout.zip"])).toEqual([{ type: "archive", path: "/d/Takeout.zip" }]);
    expect(planOpen(["/d/takeout-001.zip", "/d/takeout-002.ZIP"])).toEqual([
      { type: "archives", paths: ["/d/takeout-001.zip", "/d/takeout-002.ZIP"] },
    ]);
  });

  it("the zip group takes the place of its first archive; .gz files and Maildir folders stay plain paths", () => {
    expect(
      planOpen(["/a/Old mail.mbox.gz", "/d/takeout-001.zip", "/m/one.eml", "/Mail/Maildir", "/d/takeout-002.zip", "/m/two.eml"]),
    ).toEqual([
      { type: "path", path: "/a/Old mail.mbox.gz" },
      { type: "archives", paths: ["/d/takeout-001.zip", "/d/takeout-002.zip"] },
      { type: "messages", paths: ["/m/one.eml", "/m/two.eml"] },
      { type: "path", path: "/Mail/Maildir" },
    ]);
    expect(planOpen(["/m/one.eml", "/d/Takeout.zip"])).toEqual([
      { type: "path", path: "/m/one.eml" },
      { type: "archive", path: "/d/Takeout.zip" },
    ]);
  });

  it("ignores blank paths and duplicates", () => {
    expect(planOpen(["", "  ", "/a/x.mbox", "/a/x.mbox", "/m/1.eml", "/m/1.eml", "/d/t.zip", "/d/t.zip"])).toEqual([
      { type: "path", path: "/a/x.mbox" },
      { type: "path", path: "/m/1.eml" },
      { type: "archive", path: "/d/t.zip" },
    ]);
  });
});
