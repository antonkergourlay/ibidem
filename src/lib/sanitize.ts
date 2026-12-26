// Sanitizing email HTML (DOMPurify) + srcdoc document of the sandboxed iframe.
// Defense in depth: DOMPurify (dangerous tags/attributes, remote images)
// + CSP in the iframe document (no script, remote resources forbidden by default)
// + sandboxed iframe without `allow-scripts`.

import DOMPurify from "dompurify";
import type { InlineImage } from "../api/types";
import { t } from "../i18n";
import { CONTENT_END_MARKUP } from "./autoHeight";

export interface SanitizeOptions {
  inlineImages: readonly InlineImage[];
  allowRemote: boolean;
}

export interface SanitizedHtml {
  html: string;
  /** Number of blocked remote resources (0 if `allowRemote`). */
  blockedRemote: number;
}

const FORBID_TAGS = [
  "script",
  "iframe",
  "frame",
  "frameset",
  "object",
  "embed",
  "applet",
  "form",
  "input",
  "button",
  "textarea",
  "select",
  "option",
  "base",
  "link",
  "meta",
  "title",
  "audio",
  "video",
  "source",
  "track",
  "noscript",
  "portal",
];

const FORBID_ATTR = ["srcset", "action", "formaction", "ping", "background", "poster", "xlink:href"];

/** Address that the backend gives to an embedded image left out of a body that is too large. */
const OMITTED_IMAGE = "data:,";

const REMOTE_URL = /^\s*(?:https?:)?\/\//i;
const CSS_REMOTE_URL = /url\(\s*(['"]?)\s*(?:https?:)?\/\/[^)]*\)/gi;
const CSS_IMPORT = /@import\s+[^;]+;?/gi;

/** Normalized Content-ID (without `cid:`, angle brackets, % encoding or case) to compare references. */
export function normalizeCid(value: string): string {
  let v = value.trim();
  if (v.toLowerCase().startsWith("cid:")) v = v.slice(4);
  try {
    v = decodeURIComponent(v);
  } catch {
    // invalid % sequence: keep the raw value
  }
  return v.replace(/^<|>$/g, "").trim().toLowerCase();
}

export function sanitizeEmailHtml(raw: string, options: SanitizeOptions): SanitizedHtml {
  const purify = DOMPurify(window);
  const cidMap = new Map<string, string>();
  for (const img of options.inlineImages) {
    if (img.data_url.startsWith("data:image/")) cidMap.set(normalizeCid(img.content_id), img.data_url);
  }
  let blocked = 0;

  const cleanCss = (css: string): string => {
    if (options.allowRemote) return css;
    let out = css.replace(CSS_IMPORT, () => {
      blocked++;
      return "";
    });
    out = out.replace(CSS_REMOTE_URL, () => {
      blocked++;
      return "none";
    });
    return out;
  };

  // The CSS of <style> elements is cleaned BEFORE the DOMPurify checks (`uponSanitizeElement`):
  // that way, the DOMPurify mXSS probe sees the final text. Changing the text after validation
  // would allow crafting a "</style>" (`<@import a;/style>` → `</style>`) which, once
  // reserialized and reparsed in the srcdoc, would let unsanitized HTML escape from the <style>.
  purify.addHook("uponSanitizeElement", (node) => {
    if (node.nodeName === "STYLE" && node.textContent) {
      node.textContent = cleanCss(node.textContent);
    }
  });

  purify.addHook("afterSanitizeAttributes", (node) => {
    if (!(node instanceof Element)) return;
    const style = node.getAttribute("style");
    if (style) node.setAttribute("style", cleanCss(style));

    if (node.nodeName === "IMG") {
      const src = node.getAttribute("src") ?? "";
      if (src.toLowerCase().startsWith("cid:")) {
        const data = cidMap.get(normalizeCid(src));
        if (data) node.setAttribute("src", data);
        else node.removeAttribute("src");
      } else if (REMOTE_URL.test(src) && !options.allowRemote) {
        blocked++;
        node.removeAttribute("src");
        node.setAttribute("data-blocked", "remote");
      }
    }

    if (node.nodeName === "A" && node.hasAttribute("href")) {
      node.setAttribute("target", "_blank");
      node.setAttribute("rel", "noopener noreferrer");
    }
  });

  const root = purify.sanitize(raw, {
    WHOLE_DOCUMENT: true,
    RETURN_DOM: true,
    FORBID_TAGS,
    FORBID_ATTR,
  });
  const blockedRemote = options.allowRemote ? 0 : blocked;
  if (!root) return { html: "", blockedRemote };

  // Defense in depth: no "<" may remain in the text of a <style> (it could only serve to
  // close the element after reserialization). `\3C ` is the equivalent CSS escape.
  for (const style of Array.from(root.querySelectorAll("style"))) {
    const css = style.textContent ?? "";
    if (css.includes("<")) style.textContent = css.replace(/</g, "\\3C ");
  }

  for (const img of Array.from(root.querySelectorAll(`img[src="${OMITTED_IMAGE}"]`))) {
    const note = root.ownerDocument.createElement("span");
    note.className = "mbv-omitted";
    note.textContent = t("reader.imageOmitted");
    img.replaceWith(note);
  }

  // The <style> elements of the head are kept (newsletter formatting); the rest of the <head> is not.
  const head = root.querySelector("head");
  const body = root.querySelector("body");
  const styles = head ? Array.from(head.querySelectorAll("style"), (s) => s.outerHTML).join("") : "";
  const content = body ? body.innerHTML : root.innerHTML;
  return { html: styles + content, blockedRemote };
}

const BASE_CSS = `
html{color-scheme:light;}
body{margin:0;padding:16px 20px;font:14px/1.5 -apple-system,BlinkMacSystemFont,"Segoe UI",system-ui,sans-serif;color:#1d2129;background:#fff;overflow-wrap:anywhere;}
img{max-width:100%;height:auto;}
img[data-blocked]{display:inline-block;min-width:16px;min-height:16px;background:#eef0f3;border:1px dashed #c9ced6;}
.mbv-omitted{display:inline-block;padding:6px 10px;background:#eef0f3;border:1px dashed #c9ced6;color:#5f6672;font-size:13px;}
table{max-width:100%;}
pre{white-space:pre-wrap;}
a{color:#1f5fbf;}
blockquote{margin:0 0 0 8px;padding-left:12px;border-left:3px solid #d5d9df;color:#5f6672;}
`;

/** Full document for the iframe `srcdoc` attribute. */
export function buildSrcDoc(sanitizedBody: string, options: { allowRemote: boolean }): string {
  const remote = options.allowRemote ? " https: http:" : "";
  const csp = [
    "default-src 'none'",
    `img-src data:${remote}`,
    `style-src 'unsafe-inline'${remote}`,
    `font-src data:${remote}`,
    "script-src 'none'",
    "form-action 'none'",
  ].join("; ");
  return (
    `<!doctype html><html><head><meta charset="utf-8">` +
    `<meta http-equiv="Content-Security-Policy" content="${csp}">` +
    `<base target="_blank"><style>${BASE_CSS}</style></head><body>${sanitizedBody}${CONTENT_END_MARKUP}</body></html>`
  );
}
