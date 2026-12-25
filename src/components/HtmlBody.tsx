import { useEffect, useMemo, useRef, useState } from "react";
import type { InlineImage } from "../api";
import { t } from "../i18n";
import { createHeightTracker, measureContentHeight } from "../lib/autoHeight";
import { buildSrcDoc, sanitizeEmailHtml } from "../lib/sanitize";
import { useStore } from "../store";

interface Props {
  html: string;
  inlineImages: readonly InlineImage[];
  allowRemote: boolean;
  onBlocked(count: number): void;
}

const INITIAL_HEIGHT = 240;
const MAX_HEIGHT = 60_000;

/** Link (`a[href]`, `area[href]`) targeted by a click, including when the target is a text node. */
function linkFromEvent(e: Event): Element | null {
  for (const target of e.composedPath()) {
    // the iframe has its own JS realm: no `instanceof Element` here
    const node = target as Node;
    if (node.nodeType !== 1) continue;
    const el = node as Element;
    if ((el.localName === "a" || el.localName === "area") && el.hasAttribute("href")) return el;
  }
  return null;
}

/**
  * Sanitized HTML body (DOMPurify) rendered in a sandboxed iframe WITHOUT `allow-scripts`: no script
  * can run in the iframe (DOMPurify + CSP `script-src 'none'` + sandbox).
 *
  * - `allow-same-origin`: the parent page measures the content and attaches its listeners in the iframe.
  * - Links: http(s) opened in the default browser, `mailto:` → address copied (read-only
  *   archive), other schemes refused with a toast; never any navigation in the iframe. Chromium (WebView2, browser mode) runs the listeners attached by the
  *   parent page: the click is intercepted here. WebKit (WKWebView, macOS) does NOT run them in
  *   a document without scripts: the link (`target=_blank`, `<base target>`) then produces a
  *   new-window request, hence `allow-popups` (without `allow-popups-to-escape-sandbox`), which the
  *   backend must handle (`on_new_window`: open the filtered URL with the opener, refuse the window).
  * - Same WebKit limitation for relaying keyboard shortcuts pressed inside the iframe.
 */
export function HtmlBody({ html, inlineImages, allowRemote, onBlocked }: Props) {
  const sanitized = useMemo(() => sanitizeEmailHtml(html, { inlineImages, allowRemote }), [html, inlineImages, allowRemote]);
  const srcDoc = useMemo(() => buildSrcDoc(sanitized.html, { allowRemote }), [sanitized.html, allowRemote]);
  const frameRef = useRef<HTMLIFrameElement>(null);
  const cleanupRef = useRef<(() => void) | null>(null);
  const [tracker] = useState(() => createHeightTracker(INITIAL_HEIGHT, MAX_HEIGHT));

  useEffect(() => {
    onBlocked(sanitized.blockedRemote);
  }, [sanitized.blockedRemote, onBlocked]);

  useEffect(
    () => () => {
      cleanupRef.current?.();
      cleanupRef.current = null;
    },
    [],
  );

  const onLoad = () => {
    cleanupRef.current?.();
    cleanupRef.current = null;
    const frame = frameRef.current;
    const doc = frame?.contentDocument;
    if (!frame || !doc?.documentElement) return;

    // Height: follows the content without looping on content that depends on the viewport (100vh…).
    tracker.reset();
    const measure = (fromObserver: boolean) => {
      const next = tracker.next(measureContentHeight(doc), fromObserver);
      if (next !== null) frame.style.height = `${next}px`;
    };
    const onImageLoad = () => measure(false);
    measure(false);
    const images = Array.from(doc.images);
    for (const img of images) img.addEventListener("load", onImageLoad);
    let ro: ResizeObserver | null = null;
    if (typeof ResizeObserver !== "undefined" && doc.body) {
      ro = new ResizeObserver(() => measure(true));
      ro.observe(doc.body);
    }

    // Links: the iframe must never navigate by itself or open a window (Tauri refuses new
    // windows by default); the filtered URL is opened through the API.
    const onLinkClick = (e: MouseEvent) => {
      if (e.type === "auxclick" && e.button !== 1) return;
      const link = linkFromEvent(e);
      if (!link) return;
      e.preventDefault();
      // Raw attribute, not `.href`: a relative URL or an anchor would be resolved against the app's
      // URL (http://tauri.localhost/ on Windows) and opened in the browser.
      void useStore.getState().openLink(link.getAttribute("href"));
    };
    // mailto: links: a click copies the address, the tooltip says so.
    for (const a of Array.from(doc.querySelectorAll("a[href]"))) {
      if (/^\s*mailto:/i.test(a.getAttribute("href") ?? "")) a.setAttribute("title", t("reader.mailtoHint"));
    }
    doc.addEventListener("click", onLinkClick);
    doc.addEventListener("auxclick", onLinkClick);

    // Shortcuts: keys pressed inside the iframe do not bubble up to the parent window.
    const onKeyDown = (e: KeyboardEvent) => {
      // Enter on a focused link of the email: let the link activate (→ onLinkClick)
      const target = e.target as Element | null;
      if (e.key === "Enter" && target?.nodeType === 1 && target.closest("a[href], area[href], summary")) return;
      const relayed = new KeyboardEvent("keydown", {
        key: e.key,
        code: e.code,
        repeat: e.repeat,
        altKey: e.altKey,
        ctrlKey: e.ctrlKey,
        metaKey: e.metaKey,
        shiftKey: e.shiftKey,
        bubbles: true,
        cancelable: true,
      });
      window.dispatchEvent(relayed);
      if (relayed.defaultPrevented) e.preventDefault();
    };
    doc.addEventListener("keydown", onKeyDown);

    cleanupRef.current = () => {
      ro?.disconnect();
      for (const img of images) img.removeEventListener("load", onImageLoad);
      doc.removeEventListener("click", onLinkClick);
      doc.removeEventListener("auxclick", onLinkClick);
      doc.removeEventListener("keydown", onKeyDown);
    };
  };

  return (
    <iframe
      ref={frameRef}
      className="html-body"
      title={t("reader.htmlTitle")}
      sandbox="allow-same-origin allow-popups"
      referrerPolicy="no-referrer"
      srcDoc={srcDoc}
      onLoad={onLoad}
      style={{ height: INITIAL_HEIGHT }}
      data-testid="message-html"
    />
  );
}
