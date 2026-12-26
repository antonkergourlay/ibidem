import { describe, expect, it } from "vitest";
import type { InlineImage } from "../api/types";
import { buildSrcDoc, sanitizeEmailHtml } from "./sanitize";

const PNG = "data:image/png;base64,iVBORw0KGgo=";
const inline: InlineImage[] = [{ content_id: "<logo@lumen>", mime_type: "image/png", data_url: PNG }];

describe("sanitizeEmailHtml", () => {
  it("removes scripts, iframes, forms and on* handlers", () => {
    const { html } = sanitizeEmailHtml(
      `<p onclick="steal()">Hello</p><script>alert(1)</script><iframe src="https://x"></iframe>
       <object data="x"></object><form action="https://x"><input name="a"></form><img src="x" onerror="alert(1)">`,
      { inlineImages: [], allowRemote: false },
    );
    expect(html).toContain("Hello");
    expect(html).not.toMatch(/<script|<iframe|<object|<form|<input|onclick|onerror|alert/i);
  });

  it("replaces cid: images with data URLs", () => {
    const { html } = sanitizeEmailHtml(`<img src="cid:logo@lumen" alt="logo"><img src="cid:unknown">`, {
      inlineImages: inline,
      allowRemote: false,
    });
    expect(html).toContain(`src="${PNG}"`);
    expect(html).not.toContain("cid:");
  });

  it("shows a note in place of an image left out by the backend", () => {
    const { html } = sanitizeEmailHtml(`<p>before</p><img src="data:,"><img src="${PNG}"><p>after</p>`, { inlineImages: [], allowRemote: false });
    expect(html).toContain('<p>before</p><span class="mbv-omitted">Image too large to be shown</span>');
    expect(html).toContain(`src="${PNG}"`);
  });

  it("blocks remote images by default, then allows them", () => {
    const raw = `<img src="https://tracker.example.com/pixel.gif"><div style="background:url(http://x.com/a.png)">t</div>`;
    const blocked = sanitizeEmailHtml(raw, { inlineImages: [], allowRemote: false });
    expect(blocked.blockedRemote).toBe(2);
    expect(blocked.html).not.toContain("tracker.example.com");
    expect(blocked.html).not.toContain("x.com/a.png");

    const allowed = sanitizeEmailHtml(raw, { inlineImages: [], allowRemote: true });
    expect(allowed.blockedRemote).toBe(0);
    expect(allowed.html).toContain("https://tracker.example.com/pixel.gif");
  });

  it("keeps head styles and opens links externally", () => {
    const { html } = sanitizeEmailHtml(
      `<html><head><style>.a{color:red}</style><title>t</title></head><body><a href="https://ex.com">x</a><a href="javascript:alert(1)">y</a></body></html>`,
      { inlineImages: [], allowRemote: false },
    );
    expect(html).toContain(".a{color:red}");
    expect(html).toContain('target="_blank"');
    expect(html).toContain('rel="noopener noreferrer"');
    expect(html).not.toContain("javascript:");
  });
});

describe("buildSrcDoc", () => {
  it("sets a CSP that forbids scripts and, by default, remote resources", () => {
    const doc = buildSrcDoc("<p>x</p>", { allowRemote: false });
    expect(doc).toContain("Content-Security-Policy");
    expect(doc).toContain("default-src 'none'");
    expect(doc).not.toContain("img-src data: https:");
    expect(buildSrcDoc("<p>x</p>", { allowRemote: true })).toContain("img-src data: https: http:");
  });
});

describe("sanitizeEmailHtml: CSS changed after validation (mXSS)", () => {
  const payload = (where: "head" | "body") => {
    const style =
      "<style>p{}<@import a;/style><@import a;img src=x onerror=alert(1)><@import a;link rel=preconnect href=https://t.example>" +
      "<@import a;form><@import a;input name=password><@import a;iframe src=https://t.example><@import a;base href=https://t.example/></style>";
    return where === "head"
      ? `<html><head>${style}</head><body>b</body></html>`
      : `<html><head></head><body>${style}b</body></html>`;
  };

  for (const where of ["head", "body"] as const) {
    it(`a "</style>" crafted by the CSS cleanup does not escape from the <style> (${where})`, () => {
      const { html } = sanitizeEmailHtml(payload(where), { inlineImages: [], allowRemote: false });
      expect(html).not.toMatch(/onerror|<link|<form|<input|<iframe|<base/i);
      const doc = new DOMParser().parseFromString(buildSrcDoc(html, { allowRemote: false }), "text/html");
      expect(doc.querySelector("img[onerror], link, form, input, iframe, base[href]")).toBeNull();
      expect(doc.body.textContent).toContain("b");
      // no <style> contains a "<" (at most the base CSS remains)
      for (const s of Array.from(doc.querySelectorAll("style"))) expect(s.textContent).not.toContain("<");
    });
  }

  it("neutralizes any \"<\" left in the text of a <style>", () => {
    const { html } = sanitizeEmailHtml(`<style>p::after{content:"a < b"}</style><p>t</p>`, { inlineImages: [], allowRemote: false });
    expect(html).toContain('content:"a \\3C  b"');
    expect(html).not.toMatch(/<style>[^<]*<[^/]/);
  });

  it("a legitimate style with @import and a remote url() is still cleaned normally", () => {
    const r = sanitizeEmailHtml(
      `<html><head><style>@import url(https://f.example/a.css); p{background:url(https://x.example/a.png)}</style></head><body>t</body></html>`,
      { inlineImages: [], allowRemote: false },
    );
    expect(r.html).toContain("<style>");
    expect(r.html).toContain("p{background:none}");
    expect(r.html).not.toContain("example");
    expect(r.blockedRemote).toBe(2);
  });
});
