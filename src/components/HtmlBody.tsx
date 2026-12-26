import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { getApi, type InlineImage } from "../api";
import { t } from "../i18n";
import { createHeightTracker, measureContentHeight } from "../lib/autoHeight";
import { FRAME_SELECTION, listenersRun, relayPointer } from "../lib/framePointer";
import { buildSrcDoc, sanitizeEmailHtml } from "../lib/sanitize";
import { listenZoom, useReaderZoom, type ZoomAnchor } from "../readerZoom";
import { useStore } from "../store";

interface Props {
  html: string;
  inlineImages: readonly InlineImage[];
  allowRemote: boolean;
  onBlocked(count: number): void;
  /** Nothing at all shows in the loaded message, whatever its source holds. */
  onBlank?(): void;
}

const INITIAL_HEIGHT = 240;
const MAX_HEIGHT = 60_000;
/** Widest layout given to a message that does not fit its pane. */
const MAX_WIDTH = 5_000;

/**
 * True when the loaded document shows neither text nor image: browsers stop laying out elements
 * nested too deep, so the text of a badly built message may be there and stay invisible.
 */
function isBlank(doc: Document): boolean {
  return doc.querySelector("img, svg") === null && doc.body?.innerText?.trim() === "";
}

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
 * - Zoom (`readerZoom.ts`): the iframe is laid out in the width it needs, then scaled. Under
 *   WebKit, the mouse goes to the container (`lib/framePointer.ts`), which is what makes the wheel
 *   and the trackpad usable over the message. A transparent cover lies over the iframe there: once
 *   the message is wider than the pane, macOS scrolls it without telling the page, and Cmd + wheel
 *   would scroll instead of zooming. A cover with its own `wheel` listener brings the events back
 *   (a listener on the containers or on the window does not; seen on macOS 27).
 */
export function HtmlBody({ html, inlineImages, allowRemote, onBlocked, onBlank }: Props) {
  const sanitized = useMemo(() => sanitizeEmailHtml(html, { inlineImages, allowRemote }), [html, inlineImages, allowRemote]);
  const srcDoc = useMemo(() => buildSrcDoc(sanitized.html, { allowRemote }), [sanitized.html, allowRemote]);
  const frameRef = useRef<HTMLIFrameElement>(null);
  const cleanupRef = useRef<(() => void) | null>(null);
  const [tracker] = useState(() => createHeightTracker(INITIAL_HEIGHT, MAX_HEIGHT));
  const hostRef = useRef<HTMLDivElement>(null);
  const sizerRef = useRef<HTMLDivElement>(null);
  const coverRef = useRef<HTMLDivElement>(null);
  const scaleRef = useRef(1);
  const zoom = useReaderZoom((s) => s.zoom);

  /**
   * Lays the document out in the width it needs, then scales it. A message with images or tables is
   * magnified as it is (an image grows, and the pane scrolls sideways); one made of text only wraps
   * again in the pane, like with the zoom of a browser. `anchor` stays where it is on the screen.
   */
  const layout = useCallback(
    (anchor: ZoomAnchor | null) => {
      const host = hostRef.current;
      const sizer = sizerRef.current;
      const frame = frameRef.current;
      const doc = frame?.contentDocument;
      if (!host || !sizer || !frame || !doc?.documentElement) return;
      const pane = host.clientWidth;
      const wanted = useReaderZoom.getState().zoom;
      if (pane <= 0) return; // not displayed

      // what is under the anchor, to find it again after the text has wrapped differently
      let mark: { el: Element; fx: number; fy: number } | null = null;
      if (anchor) {
        const f = frame.getBoundingClientRect();
        const x = (anchor.x - f.left) / scaleRef.current;
        const y = (anchor.y - f.top) / scaleRef.current;
        const el = doc.elementFromPoint(x, y) ?? doc.body;
        const r = el.getBoundingClientRect();
        if (r.width > 0 && r.height > 0) mark = { el, fx: (x - r.left) / r.width, fy: (y - r.top) / r.height };
      }

      const textOnly = doc.body.querySelector("img, table, svg") === null;
      const available = wanted === "fit" || !textOnly ? pane : pane / wanted;
      frame.style.width = `${available}px`;
      const needed = Math.min(MAX_WIDTH, doc.documentElement.scrollWidth);
      const width = needed > available + 1 ? needed : available;
      frame.style.width = `${width}px`;
      const scale = wanted === "fit" ? Math.min(1, pane / width) : wanted;
      const next = tracker.next(measureContentHeight(doc), false);
      if (next !== null) frame.style.height = `${next}px`;
      frame.style.transform = scale === 1 ? "" : `scale(${scale})`;
      sizer.style.width = `${Math.floor(width * scale)}px`;
      sizer.style.height = `${Math.ceil(tracker.height * scale)}px`;
      scaleRef.current = scale;
      useReaderZoom.getState().applied(scale);

      if (anchor && mark) {
        const f = frame.getBoundingClientRect();
        const r = mark.el.getBoundingClientRect();
        host.scrollLeft += f.left + (r.left + mark.fx * r.width) * scale - anchor.x;
        const scroller = host.closest(".reader-scroll");
        if (scroller) scroller.scrollTop += f.top + (r.top + mark.fy * r.height) * scale - anchor.y;
      }
    },
    [tracker],
  );

  useLayoutEffect(() => layout(useReaderZoom.getState().anchor), [zoom, layout]);

  // the pane changes width (window, columns)
  useEffect(() => {
    const host = hostRef.current;
    if (!host || typeof ResizeObserver === "undefined") return;
    let last = host.clientWidth;
    const ro = new ResizeObserver(() => {
      if (host.clientWidth === last) return;
      last = host.clientWidth;
      layout(null);
    });
    ro.observe(host);
    return () => ro.disconnect();
  }, [layout]);

  useEffect(() => {
    onBlocked(sanitized.blockedRemote);
  }, [sanitized.blockedRemote, onBlocked]);

  // the zoom itself is done by `listenZoom` on the reader: this listener only has to exist
  useEffect(() => {
    const cover = coverRef.current;
    const noop = () => {};
    cover?.addEventListener("wheel", noop, { passive: false });
    return () => cover?.removeEventListener("wheel", noop);
  }, []);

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
      if (next === null) return;
      frame.style.height = `${next}px`;
      if (sizerRef.current) sizerRef.current.style.height = `${Math.ceil(next * scaleRef.current)}px`;
    };
    // an image may also change the width the message needs
    const onImageLoad = () => {
      measure(false);
      layout(null);
    };
    measure(false);
    layout(null);
    // reading the text takes time in a long message, which cannot be blank
    if (tracker.height < INITIAL_HEIGHT && isBlank(doc)) onBlank?.();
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

    // a passage may be selected: the button that keeps it is in the page (Chromium; WebKit has the
    // mouse of the page itself)
    const onSelection = () => window.dispatchEvent(new Event(FRAME_SELECTION));
    doc.addEventListener("mouseup", onSelection);
    doc.addEventListener("keyup", onSelection);

    const place = (x: number, y: number) => {
      const f = frame.getBoundingClientRect();
      return { x: f.left + x * scaleRef.current, y: f.top + y * scaleRef.current };
    };
    const host = hostRef.current;
    const native = listenersRun(doc);
    frame.style.pointerEvents = native ? "" : "none";
    if (coverRef.current) coverRef.current.hidden = native;
    const stopPointer = native
      ? listenZoom(doc, place)
      : host &&
        relayPointer({
          host,
          doc,
          toFrame: (x, y) => {
            const f = frame.getBoundingClientRect();
            return { x: (x - f.left) / scaleRef.current, y: (y - f.top) / scaleRef.current };
          },
          openLink: (link) => void useStore.getState().openLink(link.getAttribute("href")),
          copyText: (text) => void getApi().then((api) => api.copyText(text)),
        });

    cleanupRef.current = () => {
      stopPointer?.();
      ro?.disconnect();
      for (const img of images) img.removeEventListener("load", onImageLoad);
      doc.removeEventListener("click", onLinkClick);
      doc.removeEventListener("auxclick", onLinkClick);
      doc.removeEventListener("keydown", onKeyDown);
      doc.removeEventListener("mouseup", onSelection);
      doc.removeEventListener("keyup", onSelection);
    };
  };

  return (
    <div ref={hostRef} className="html-body" data-testid="message-html-host">
      <div ref={sizerRef} className="html-body-size">
        <iframe
          ref={frameRef}
          title={t("reader.htmlTitle")}
          sandbox="allow-same-origin allow-popups"
          referrerPolicy="no-referrer"
          srcDoc={srcDoc}
          onLoad={onLoad}
          style={{ height: INITIAL_HEIGHT }}
          data-testid="message-html"
        />
        <div ref={coverRef} className="html-body-cover" hidden data-testid="message-html-cover" />
      </div>
    </div>
  );
}
