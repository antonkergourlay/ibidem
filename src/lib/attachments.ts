// Attachments: which parts are actually displayed in the body, and a safe file name to
// suggest in the "Save" dialog.

import type { Attachment, InlineImage } from "../api/types";
import { normalizeCid } from "./sanitize";

export interface InlineContext {
  html_body: string | null;
  inline_images: readonly InlineImage[];
}

const CID_REF = /cid:([^"'\s)>]+)/gi;

function referencedCids(html: string | null): Set<string> {
  const out = new Set<string>();
  if (!html) return out;
  for (const m of html.matchAll(CID_REF)) if (m[1]) out.add(normalizeCid(m[1]));
  return out;
}

/**
  * True only for an inline image actually displayed in the HTML body through `cid:`
  * (present in `inline_images` and referenced by the HTML). Any other part (a PDF marked
  * inline with a Content-ID by Apple Mail, invoices in multipart/related, an image too large for
  * `inline_images` or not referenced) must stay listed and downloadable.
 */
export function isDisplayedInline(a: Attachment, ctx: InlineContext, refs: Set<string> = referencedCids(ctx.html_body)): boolean {
  if (!a.is_inline || !a.content_id || !a.mime_type.toLowerCase().startsWith("image/")) return false;
  const cid = normalizeCid(a.content_id);
  return refs.has(cid) && ctx.inline_images.some((img) => normalizeCid(img.content_id) === cid);
}

/** Attachments to list in the reading pane. */
export function visibleAttachments(detail: InlineContext & { attachments: readonly Attachment[] }): Attachment[] {
  const refs = referencedCids(detail.html_body);
  return detail.attachments.filter((a) => !isDisplayedInline(a, detail, refs));
}

const MAX_FILENAME_LENGTH = 200;
// Characters forbidden on Windows, C0/C1 controls and bidi controls (name "invoice‮fdp.exe").
const UNSAFE_CHARS = /[<>:"/\\|?*\u0000-\u001f\u007f-\u009f؜‎‏‪-‮⁦-⁩]/g;
const RESERVED = /^(con|prn|aux|nul|com\d|lpt\d)$/i;

function truncateKeepingExtension(name: string, max: number): string {
  const chars = Array.from(name);
  if (chars.length <= max) return name;
  const dot = name.lastIndexOf(".");
  const ext = dot > 0 ? Array.from(name.slice(dot)) : [];
  if (ext.length > 0 && ext.length < 16) return chars.slice(0, max - ext.length).join("") + ext.join("");
  return chars.slice(0, max).join("");
}

/**
  * Safe base name for the "Save" dialog (same rules as `sanitize_filename` on the Rust
  * side): never a path or `..`, forbidden characters replaced with `_`, reserved Windows names
  * prefixed, bounded length. The email must not be able to steer the dialog.
 */
export function safeFileName(name: string | null | undefined, fallback: string): string {
  const base = (name ?? "").split(/[\\/]/).pop() ?? "";
  const cleaned = base.replace(UNSAFE_CHARS, "_").replace(/^[.\s]+|[.\s]+$/g, "");
  let out = cleaned || fallback;
  out = truncateKeepingExtension(out, MAX_FILENAME_LENGTH);
  const stem = out.split(".")[0]?.trim() ?? "";
  if (RESERVED.test(stem)) out = `_${out}`;
  return out;
}

// C0/C1 controls and bidi controls: a name "invoice\u202Efdp.exe" would display as "invoiceexe.pdf".
const DISPLAY_UNSAFE = /[\u0000-\u001f\u007f-\u009f\u061c\u200e\u200f\u202a-\u202e\u2066-\u2069]/g;

/** Attachment name to display: control and direction characters replaced with "_". */
export function displayFileName(name: string | null | undefined): string {
  return (name ?? "").replace(DISPLAY_UNSAFE, "_").trim();
}
