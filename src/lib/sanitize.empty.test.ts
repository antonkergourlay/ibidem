import { describe, expect, it, vi } from "vitest";

// DOMPurify may return no document at all (its typings allow null with RETURN_DOM since 3.5.1).
vi.mock("dompurify", () => ({
  default: () => ({ addHook: () => undefined, sanitize: () => null }),
}));

import { sanitizeEmailHtml } from "./sanitize";

describe("sanitizeEmailHtml without a sanitized document", () => {
  it("returns an empty body instead of throwing", () => {
    expect(sanitizeEmailHtml("<p>Hello</p>", { inlineImages: [], allowRemote: false })).toEqual({
      html: "",
      blockedRemote: 0,
    });
  });
});
