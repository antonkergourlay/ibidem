// Common setup of the vitest tests (jsdom environment).
import "@testing-library/jest-dom/vitest";
import { cleanup } from "@testing-library/react";
import { afterEach } from "vitest";

afterEach(() => {
  cleanup();
  try {
    window.localStorage.clear();
    window.sessionStorage.clear();
  } catch {
    // storage unavailable: nothing to clean up
  }
});

// jsdom computes no layout: the virtualized list needs a non-zero height to render
// rows. A 1000×800 window is simulated.
for (const [prop, value] of [
  ["offsetHeight", 800],
  ["offsetWidth", 1000],
  ["clientHeight", 800],
  ["clientWidth", 1000],
] as const) {
  Object.defineProperty(HTMLElement.prototype, prop, { configurable: true, get: () => value });
}

// jsdom does not implement scrollTo / scrollIntoView.
if (!Element.prototype.scrollTo) {
  Element.prototype.scrollTo = function scrollTo() {};
}
if (!Element.prototype.scrollIntoView) {
  Element.prototype.scrollIntoView = function scrollIntoView() {};
}
