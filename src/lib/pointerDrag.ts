// Internal drag-and-drop with pointer events (not the HTML5 API: Tauri's native interception of
// file drops breaks it on WebView2). Dragging only starts beyond a threshold, so as not to
// interfere with clicking or selecting.

export interface PointerDragOptions {
  startX: number;
  startY: number;
  pointerId: number;
  /** Distance (px) to travel before dragging starts. */
  threshold?: number;
  onStart(x: number, y: number): void;
  onMove(x: number, y: number, under: Element | null): void;
  onDrop(under: Element | null): void;
  onCancel(): void;
}

/** Element under the pointer (elementFromPoint if available, otherwise the event target). */
function elementUnder(e: PointerEvent): Element | null {
  const fromPoint = typeof document.elementFromPoint === "function" ? document.elementFromPoint(e.clientX, e.clientY) : null;
  if (fromPoint) return fromPoint;
  return e.target instanceof Element ? e.target : null;
}

/** Tracks a pointer from a pointerdown. Returns a function that stops tracking. */
export function trackPointerDrag(opts: PointerDragOptions): () => void {
  const threshold = opts.threshold ?? 5;
  let started = false;
  let disposed = false;

  const dispose = () => {
    if (disposed) return;
    disposed = true;
    window.removeEventListener("pointermove", onMove, true);
    window.removeEventListener("pointerup", onUp, true);
    window.removeEventListener("pointercancel", onCancel, true);
    window.removeEventListener("keydown", onKey, true);
    window.removeEventListener("blur", onCancel);
  };

  const cancel = () => {
    const wasStarted = started;
    dispose();
    if (wasStarted) opts.onCancel();
  };

  function onMove(e: PointerEvent) {
    if (e.pointerId !== opts.pointerId) return;
    if (!started) {
      if (Math.hypot(e.clientX - opts.startX, e.clientY - opts.startY) < threshold) return;
      started = true;
      opts.onStart(e.clientX, e.clientY);
    }
    e.preventDefault();
    opts.onMove(e.clientX, e.clientY, elementUnder(e));
  }

  function onUp(e: PointerEvent) {
    if (e.pointerId !== opts.pointerId) return;
    const wasStarted = started;
    const under = wasStarted ? elementUnder(e) : null;
    dispose();
    if (wasStarted) opts.onDrop(under);
  }

  function onCancel() {
    cancel();
  }

  function onKey(e: KeyboardEvent) {
    if (e.key !== "Escape" || !started) return;
    e.preventDefault();
    e.stopPropagation();
    cancel();
  }

  window.addEventListener("pointermove", onMove, true);
  window.addEventListener("pointerup", onUp, true);
  window.addEventListener("pointercancel", onCancel, true);
  window.addEventListener("keydown", onKey, true);
  window.addEventListener("blur", onCancel);
  return cancel;
}
