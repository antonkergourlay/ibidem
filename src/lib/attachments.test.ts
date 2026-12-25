import { describe, expect, it } from "vitest";
import type { Attachment, InlineImage } from "../api/types";
import { displayFileName, isDisplayedInline, safeFileName, visibleAttachments } from "./attachments";

const att = (over: Partial<Attachment>): Attachment => ({
  index: 0,
  filename: "x",
  mime_type: "application/octet-stream",
  size: 10,
  content_id: null,
  is_inline: false,
  ...over,
});

const LOGO: InlineImage = { content_id: "<logo@example.com>", mime_type: "image/png", data_url: "data:image/png;base64,AA==" };

describe("isDisplayedInline / visibleAttachments", () => {
  const logo = att({ index: 0, filename: "logo.png", mime_type: "image/png", content_id: "logo@example.com", is_inline: true });
  const invoice = att({ index: 1, filename: "invoice.pdf", mime_type: "application/pdf", content_id: "invoice@example.com", is_inline: true });
  const orphan = att({ index: 2, filename: "photo.jpg", mime_type: "image/jpeg", content_id: "photo@example.com", is_inline: true });
  const html = '<p>Hello</p><img src="cid:logo@example.com">';

  it("hides only the images displayed in the body through cid:", () => {
    const detail = { html_body: html, inline_images: [LOGO], attachments: [logo, invoice, orphan] };
    expect(isDisplayedInline(logo, detail)).toBe(true);
    expect(isDisplayedInline(invoice, detail)).toBe(false);
    expect(isDisplayedInline(orphan, detail)).toBe(false);
    expect(visibleAttachments(detail).map((a) => a.filename)).toEqual(["invoice.pdf", "photo.jpg"]);
  });

  it("an inline image missing from inline_images (too large) or not referenced stays downloadable", () => {
    expect(isDisplayedInline(logo, { html_body: html, inline_images: [] })).toBe(false);
    expect(isDisplayedInline(logo, { html_body: "<p>no image</p>", inline_images: [LOGO] })).toBe(false);
    expect(isDisplayedInline(logo, { html_body: null, inline_images: [LOGO] })).toBe(false);
  });

  it("compares Content-IDs ignoring case, angle brackets and % encoding", () => {
    const detail = { html_body: '<img src="CID:Logo%40Example.com">', inline_images: [LOGO] };
    expect(isDisplayedInline({ ...logo, content_id: "<LOGO@example.com>" }, detail)).toBe(true);
  });
});

describe("safeFileName", () => {
  it("keeps only the base name, without path or ..", () => {
    expect(safeFileName("/Users/Shared/../../Applications/Utilities/x.command", "f")).toBe("x.command");
    expect(safeFileName("..\\..\\Roaming\\Microsoft\\Windows\\Start Menu\\Programs\\Startup\\update.bat", "f")).toBe("update.bat");
    expect(safeFileName("C:\\Documents and Settings\\x\\quote.doc", "f")).toBe("quote.doc");
    expect(safeFileName("..", "attachment.pdf")).toBe("attachment.pdf");
    expect(safeFileName(null, "attachment.pdf")).toBe("attachment.pdf");
    expect(safeFileName("   ", "attachment.pdf")).toBe("attachment.pdf");
  });

  it("replaces forbidden, control and bidi characters", () => {
    expect(safeFileName("RE: Project?.eml", "f")).toBe("RE_ Project_.eml");
    expect(safeFileName("a:b.pdf", "f")).toBe("a_b.pdf");
    expect(safeFileName("a\u0000b\nc|d*e\"f<g>h.txt", "f")).toBe("a_b_c_d_e_f_g_h.txt");
    expect(safeFileName("invoice\u202Efdp.exe", "f")).toBe("invoice_fdp.exe");
    expect(safeFileName("  report.pdf. ", "f")).toBe("report.pdf");
  });

  it("prefixes reserved Windows names and bounds the length while keeping the extension", () => {
    expect(safeFileName("CON.txt", "f")).toBe("_CON.txt");
    expect(safeFileName("com1", "f")).toBe("_com1");
    const long = safeFileName(`${"é".repeat(300)}.pdf`, "f");
    expect(long.length).toBeLessThanOrEqual(200);
    expect(long.endsWith(".pdf")).toBe(true);
  });
});

describe("displayFileName", () => {
  it("replaces control and direction (bidi) characters", () => {
    expect(displayFileName("invoice‮fdp.exe")).toBe("invoice_fdp.exe");
    expect(displayFileName("a\u0000b‏c⁦d")).toBe("a_b_c_d");
    expect(displayFileName("  Résumé café.pdf ")).toBe("Résumé café.pdf");
    expect(displayFileName(null)).toBe("");
  });
});
