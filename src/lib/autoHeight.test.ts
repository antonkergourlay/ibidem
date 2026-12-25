import { describe, expect, it } from "vitest";
import { createHeightTracker } from "./autoHeight";

/**
 * Simulates the real loop: measurement on load, then every resize of the iframe triggers the
 * body's ResizeObserver (if its size changes) and therefore a new measurement.
 */
function settle(contentFor: (frameHeight: number) => number, initial = 240, max = 60_000) {
  const tracker = createHeightTracker(initial, max);
  let updates = 0;
  let next = tracker.next(contentFor(tracker.height), false);
  while (next !== null && updates < 1000) {
    updates++;
    next = tracker.next(contentFor(tracker.height), true);
  }
  return { height: tracker.height, updates };
}

describe("createHeightTracker", () => {
  it("adopts the content height (larger or smaller)", () => {
    expect(settle(() => 900)).toEqual({ height: 900, updates: 1 });
    expect(settle(() => 120)).toEqual({ height: 120, updates: 1 });
    expect(settle(() => 240)).toEqual({ height: 240, updates: 0 });
  });

  it("converges when the content height follows the viewport height (100vh, height:100%)", () => {
    // min-height:100vh + 16 px padding top and bottom: content = viewport + 32, endlessly
    const vh = settle((h) => h + 32);
    expect(vh.updates).toBeLessThanOrEqual(2);
    expect(vh.height).toBeLessThan(400);
    // html,body{height:100%}: content = viewport
    expect(settle((h) => h).updates).toBe(0);
    // content taller than the viewport, then body at 100%: stable
    expect(settle((h) => Math.max(h, 1500))).toEqual({ height: 1500, updates: 1 });
  });

  it("caps the height at the maximum", () => {
    expect(settle(() => 1e9, 240, 60_000).height).toBe(60_000);
  });

  it("follows successive content growth (images of the same size loading)", () => {
    const tracker = createHeightTracker(240, 60_000);
    expect(tracker.next(500, false)).toBe(500);
    expect(tracker.next(500, true)).toBeNull(); // the resize changed nothing
    expect(tracker.next(700, false)).toBe(700); // 200 px image (load event)
    expect(tracker.next(900, false)).toBe(900); // another 200 px image
    expect(tracker.next(900, true)).toBeNull(); // ResizeObserver (body enlarged by the image)
    expect(tracker.next(1100, true)).toBe(1100); // content enlarged without a prior resize
  });

  it("reset() forgets the history (new iframe load)", () => {
    const tracker = createHeightTracker(240, 60_000);
    expect(tracker.next(272, false)).toBe(272);
    tracker.reset();
    expect(tracker.next(304, true)).toBe(304);
  });
});
