// Mouse on the HTML body for WebKit (macOS, Linux). WebKit runs no listener in a document without
// scripts, so the page hears nothing of what happens over the body: neither the wheel, nor a pinch,
// nor a click. There, the frame lets the mouse through (`pointer-events: none`) and its container
// does the work: links, cursor, selection of text and copy. Chromium runs the listeners: the frame
// keeps its own behaviour and this file is not used.

/** Event of the window: the selection may have changed inside the frame. */
export const FRAME_SELECTION = "mbx-frame-selection";

/** `true` when listeners attached to `doc` by the page run. */
export function listenersRun(doc: Document): boolean {
  let ran = false;
  const probe = () => {
    ran = true;
  };
  doc.addEventListener("mbx-probe", probe);
  const EventClass = doc.defaultView?.Event ?? Event;
  doc.dispatchEvent(new EventClass("mbx-probe"));
  doc.removeEventListener("mbx-probe", probe);
  return ran;
}

type CaretDocument = { caretRangeFromPoint?(x: number, y: number): Range | null };

interface Options {
  /** Element under the mouse, around the frame. */
  host: HTMLElement;
  doc: Document;
  /** Window position → position in the document of the frame. */
  toFrame(x: number, y: number): { x: number; y: number };
  openLink(link: Element): void;
  copyText(text: string): void;
}

const DRAG = 4;

export function relayPointer({ host, doc, toFrame, openLink, copyText }: Options): () => void {
  const selection = () => doc.getSelection();
  const caret = (e: MouseEvent) => {
    const p = toFrame(e.clientX, e.clientY);
    return (doc as unknown as CaretDocument).caretRangeFromPoint?.(p.x, p.y) ?? null;
  };
  const under = (e: MouseEvent) => {
    const p = toFrame(e.clientX, e.clientY);
    return doc.elementFromPoint(p.x, p.y);
  };
  const linkUnder = (e: MouseEvent) => under(e)?.closest("a[href], area[href]") ?? null;

  let press: { x: number; y: number; node: Node; offset: number } | null = null;
  let dragged = false;

  const onDown = (e: MouseEvent) => {
    if (e.button !== 0) return;
    // the page must not start a selection of its own around the frame
    e.preventDefault();
    if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
    window.getSelection()?.removeAllRanges();
    dragged = false;
    const sel = selection();
    const range = caret(e);
    if (!sel || !range) {
      press = null;
      return;
    }
    if (e.shiftKey && sel.anchorNode) {
      sel.extend(range.startContainer, range.startOffset);
      dragged = true;
      return;
    }
    sel.collapse(range.startContainer, range.startOffset);
    if (e.detail === 2) {
      sel.modify("move", "backward", "word");
      sel.modify("extend", "forward", "word");
      dragged = true;
    } else if (e.detail >= 3) {
      sel.modify("move", "backward", "paragraphboundary");
      sel.modify("extend", "forward", "paragraphboundary");
      dragged = true;
    }
    press = e.detail > 1 ? null : { x: e.clientX, y: e.clientY, node: range.startContainer, offset: range.startOffset };
  };
  const onMove = (e: MouseEvent) => {
    if (press && e.buttons & 1) {
      if (!dragged && Math.hypot(e.clientX - press.x, e.clientY - press.y) < DRAG) return;
      dragged = true;
      const range = caret(e);
      if (range) selection()?.setBaseAndExtent(press.node, press.offset, range.startContainer, range.startOffset);
      return;
    }
    press = null;
    if (!host.contains(e.target as Node)) return;
    const link = linkUnder(e);
    const text = !link && caret(e)?.startContainer.nodeType === 3 && under(e)?.localName !== "img";
    host.style.cursor = link ? "pointer" : text ? "text" : "default";
    const title = link?.getAttribute("title") ?? "";
    if (host.title !== title) host.title = title;
  };
  const onUp = () => {
    press = null;
  };
  const onClick = (e: MouseEvent) => {
    if (e.type === "auxclick" && e.button !== 1) return;
    const link = linkUnder(e);
    if (!link || (dragged && e.button === 0)) return;
    e.preventDefault();
    openLink(link);
  };

  /** Text selected in the body, unless something else is selected or typed in. */
  const selected = () => {
    const active = document.activeElement;
    if (active instanceof HTMLInputElement || active instanceof HTMLTextAreaElement) return "";
    if (window.getSelection()?.isCollapsed === false) return "";
    return selection()?.toString() ?? "";
  };
  const onBeforeCopy = (e: Event) => {
    // enables "Copy" in the menus
    if (selected()) e.preventDefault();
  };
  const onCopy = (e: ClipboardEvent) => {
    const text = selected();
    if (!text) return;
    e.preventDefault();
    e.clipboardData?.setData("text/plain", text);
  };
  const onKey = (e: KeyboardEvent) => {
    if (!(e.metaKey || e.ctrlKey) || e.altKey || e.key.toLowerCase() !== "c") return;
    const text = selected();
    if (text) copyText(text);
  };

  host.addEventListener("mousedown", onDown);
  host.addEventListener("click", onClick);
  host.addEventListener("auxclick", onClick);
  window.addEventListener("mousemove", onMove);
  window.addEventListener("mouseup", onUp);
  document.addEventListener("beforecopy", onBeforeCopy);
  document.addEventListener("copy", onCopy);
  window.addEventListener("keydown", onKey);
  return () => {
    host.removeEventListener("mousedown", onDown);
    host.removeEventListener("click", onClick);
    host.removeEventListener("auxclick", onClick);
    window.removeEventListener("mousemove", onMove);
    window.removeEventListener("mouseup", onUp);
    document.removeEventListener("beforecopy", onBeforeCopy);
    document.removeEventListener("copy", onCopy);
    window.removeEventListener("keydown", onKey);
    host.style.cursor = "";
    host.title = "";
  };
}
