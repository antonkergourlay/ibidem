// Zoom of the open message: "fit" shows it whole in the width of the pane (never larger than its
// real size), a number is a scale chosen by the user. The body applies it and reports the scale on
// the screen; the buttons, the keyboard, the wheel and the trackpad only change `zoom`.

import { create } from "zustand";

export const ZOOM_MIN = 0.25;
export const ZOOM_MAX = 5;
const STEPS = [0.25, 0.33, 0.5, 0.67, 0.75, 0.8, 0.9, 1, 1.1, 1.25, 1.5, 1.75, 2, 2.5, 3, 4, 5];

/** Point of the window that must not move while the scale changes. */
export interface ZoomAnchor {
  x: number;
  y: number;
}

interface ReaderZoom {
  zoom: "fit" | number;
  /** Scale on the screen (in "fit", the one that fits). */
  scale: number;
  anchor: ZoomAnchor | null;
  zoomTo(zoom: "fit" | number, anchor?: ZoomAnchor): void;
  /** One step up (1) or down (-1), as a browser does. */
  step(direction: 1 | -1): void;
  applied(scale: number): void;
}

const clamp = (z: number) => Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, z));

export const useReaderZoom = create<ReaderZoom>((set, get) => ({
  zoom: "fit",
  scale: 1,
  anchor: null,
  zoomTo(zoom, anchor) {
    set({ zoom: zoom === "fit" ? "fit" : clamp(zoom), anchor: anchor ?? null });
  },
  step(direction) {
    const { scale } = get();
    const next =
      direction > 0 ? STEPS.find((s) => s > scale * 1.02) ?? ZOOM_MAX : [...STEPS].reverse().find((s) => s < scale / 1.02) ?? ZOOM_MIN;
    get().zoomTo(next);
  },
  applied(scale) {
    if (Math.abs(get().scale - scale) > 0.001) set({ scale });
  },
}));

/** Scale factor of one wheel event: a notch of a mouse is about 25 %, a trackpad pinch is smooth. */
export function wheelFactor(e: Pick<WheelEvent, "deltaX" | "deltaY" | "deltaMode">): number {
  // Shift or Option may turn the wheel sideways
  const raw = e.deltaY !== 0 ? e.deltaY : e.deltaX;
  const pixels = e.deltaMode === 0 ? raw : raw * 25;
  return Math.exp(-Math.min(25, Math.max(-25, pixels)) * 0.01);
}

/** `true` when the wheel zooms: Ctrl (also what a pinch sends on Windows), Cmd or Option / Alt. */
export function isZoomWheel(e: Pick<WheelEvent, "ctrlKey" | "metaKey" | "altKey">): boolean {
  return e.ctrlKey || e.metaKey || e.altKey;
}

/** Zoom asked by a wheel event at the window position (x, y). */
export function zoomByWheel(e: WheelEvent, x: number, y: number) {
  const s = useReaderZoom.getState();
  // several events may come before the scale is on the screen: they add up
  const from = s.zoom === "fit" ? s.scale : s.zoom;
  s.zoomTo(from * wheelFactor(e), { x, y });
}

/** Zoom key of a keyboard event with Cmd or Ctrl, on every layout; null for another key. */
export function zoomKey(e: Pick<KeyboardEvent, "key" | "code" | "metaKey" | "ctrlKey" | "altKey">): "in" | "out" | "fit" | null {
  if (!(e.metaKey || e.ctrlKey) || e.altKey) return null;
  if (e.key === "+" || e.key === "=" || e.code === "NumpadAdd") return "in";
  if (e.key === "-" || e.key === "_" || e.code === "NumpadSubtract") return "out";
  // on a French keyboard, the key 0 types "à" without Shift
  if (e.key === "0" || e.code === "Digit0" || e.code === "Numpad0") return "fit";
  return null;
}

/** Event of WebKit for a pinch on a trackpad (macOS). */
interface GestureEvent extends UIEvent {
  scale: number;
  clientX: number;
  clientY: number;
}

/**
 * Wheel and pinch on `target`. `place` converts the position of an event into window coordinates
 * (events of a document inside a scaled frame have their own).
 */
export function listenZoom(target: Document | HTMLElement, place: (x: number, y: number) => ZoomAnchor = (x, y) => ({ x, y })): () => void {
  let start = 1;
  const onWheel = (event: Event) => {
    const e = event as WheelEvent;
    if (!isZoomWheel(e)) return;
    e.preventDefault();
    const at = place(e.clientX, e.clientY);
    zoomByWheel(e, at.x, at.y);
  };
  const onGestureStart = (e: Event) => {
    e.preventDefault();
    start = useReaderZoom.getState().scale;
  };
  const onGestureChange = (event: Event) => {
    const e = event as GestureEvent;
    e.preventDefault();
    if (e.scale > 0) useReaderZoom.getState().zoomTo(start * e.scale, place(e.clientX, e.clientY));
  };
  const options = { passive: false } as const;
  target.addEventListener("wheel", onWheel, options);
  target.addEventListener("gesturestart", onGestureStart, options);
  target.addEventListener("gesturechange", onGestureChange, options);
  target.addEventListener("gestureend", onGestureChange, options);
  return () => {
    target.removeEventListener("wheel", onWheel);
    target.removeEventListener("gesturestart", onGestureStart);
    target.removeEventListener("gesturechange", onGestureChange);
    target.removeEventListener("gestureend", onGestureChange);
  };
}
