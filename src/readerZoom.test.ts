import { beforeEach, describe, expect, it } from "vitest";
import { isZoomWheel, listenZoom, useReaderZoom, wheelFactor, zoomKey } from "./readerZoom";

const wheel = (init: WheelEventInit) => new WheelEvent("wheel", { cancelable: true, bubbles: true, ...init });

beforeEach(() => useReaderZoom.setState({ zoom: "fit", scale: 0.5, anchor: null }));

describe("zoom of the open message", () => {
  it("goes up and down by steps from the scale on the screen, within limits", () => {
    const { step, applied, zoomTo } = useReaderZoom.getState();
    step(1);
    expect(useReaderZoom.getState().zoom).toBe(0.67);
    applied(0.67);
    step(-1);
    expect(useReaderZoom.getState().zoom).toBe(0.5);
    zoomTo(80);
    expect(useReaderZoom.getState().zoom).toBe(5);
    applied(5);
    step(1);
    expect(useReaderZoom.getState().zoom).toBe(5);
    zoomTo(0.01);
    expect(useReaderZoom.getState().zoom).toBe(0.25);
  });

  it("zooms with the wheel and Ctrl, Cmd or Option, never with the wheel alone", () => {
    const el = document.createElement("div");
    const stop = listenZoom(el);
    const plain = wheel({ deltaY: -100 });
    el.dispatchEvent(plain);
    expect(plain.defaultPrevented).toBe(false);
    expect(useReaderZoom.getState().zoom).toBe("fit");
    for (const key of ["ctrlKey", "metaKey", "altKey"] as const) {
      useReaderZoom.setState({ zoom: "fit", scale: 1 });
      const e = wheel({ deltaY: -100, [key]: true, clientX: 30, clientY: 40 });
      el.dispatchEvent(e);
      expect(e.defaultPrevented, key).toBe(true);
      const s = useReaderZoom.getState();
      expect(s.zoom, key).toBeCloseTo(1.284, 2);
      expect(s.anchor).toEqual({ x: 30, y: 40 });
    }
    stop();
    el.dispatchEvent(wheel({ deltaY: -100, ctrlKey: true }));
    expect(useReaderZoom.getState().zoom).toBeCloseTo(1.284, 2);
  });

  it("follows a pinch from where it started", () => {
    const el = document.createElement("div");
    listenZoom(el);
    const gesture = (type: string, scale: number) =>
      el.dispatchEvent(Object.assign(new Event(type, { cancelable: true }), { scale, clientX: 1, clientY: 2 }));
    gesture("gesturestart", 1);
    gesture("gesturechange", 2);
    useReaderZoom.getState().applied(1);
    gesture("gesturechange", 3);
    expect(useReaderZoom.getState().zoom).toBe(1.5);
  });

  it("a mouse notch is a clear step and a trackpad a small one", () => {
    expect(wheelFactor({ deltaX: 0, deltaY: -120, deltaMode: 0 })).toBeCloseTo(1.284, 2);
    expect(wheelFactor({ deltaX: 0, deltaY: 3, deltaMode: 1 })).toBeCloseTo(0.779, 2);
    expect(wheelFactor({ deltaX: 0, deltaY: -2, deltaMode: 0 })).toBeCloseTo(1.02, 2);
    // Option or Shift may turn the wheel sideways
    expect(wheelFactor({ deltaX: -120, deltaY: 0, deltaMode: 0 })).toBeGreaterThan(1.2);
    expect(isZoomWheel({ ctrlKey: false, metaKey: false, altKey: false })).toBe(false);
  });

  it("knows the zoom keys on a French keyboard too", () => {
    const key = (k: string, code: string, mod = { metaKey: true, ctrlKey: false }) => zoomKey({ key: k, code, altKey: false, ...mod });
    expect(key("=", "Equal")).toBe("in");
    expect(key("+", "Equal", { metaKey: false, ctrlKey: true })).toBe("in");
    expect(key("-", "Digit6")).toBe("out");
    expect(key("à", "Digit0")).toBe("fit");
    expect(key("6", "Digit6")).toBeNull();
    expect(key("+", "Equal", { metaKey: false, ctrlKey: false })).toBeNull();
  });
});
