import { describe, expect, it } from "vitest";
import { externalUrl, linkify } from "./linkify";

describe("linkify", () => {
  it("detects URLs, www. and email addresses", () => {
    const parts = linkify("See https://docs.rust-lang.org/book/, www.example.org or support@example.com.");
    expect(parts).toEqual([
      { kind: "text", text: "See " },
      { kind: "link", text: "https://docs.rust-lang.org/book/", href: "https://docs.rust-lang.org/book/" },
      { kind: "text", text: ", " },
      { kind: "link", text: "www.example.org", href: "https://www.example.org" },
      { kind: "text", text: " or " },
      { kind: "link", text: "support@example.com", href: "mailto:support@example.com" },
      { kind: "text", text: "." },
    ]);
  });

  it("does not turn dangerous schemes into links", () => {
    expect(linkify("javascript:alert(1)")).toEqual([{ kind: "text", text: "javascript:alert(1)" }]);
  });
});

describe("externalUrl", () => {
  it("accepts only http, https and mailto", () => {
    expect(externalUrl("https://example.com/x?a=1")).toBe("https://example.com/x?a=1");
    expect(externalUrl("HTTP://Example.com")).toBe("http://example.com/");
    expect(externalUrl("mailto:a@b.c")).toBe("mailto:a@b.c");
    expect(externalUrl("javascript:alert(1)")).toBeNull();
    expect(externalUrl("file:///etc/passwd")).toBeNull();
    expect(externalUrl("about:srcdoc#anchor")).toBeNull();
    expect(externalUrl("tauri://localhost/x")).toBeNull();
    expect(externalUrl("relative/path")).toBeNull();
    expect(externalUrl("")).toBeNull();
    expect(externalUrl(null)).toBeNull();
  });
});
