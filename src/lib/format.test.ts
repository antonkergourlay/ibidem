import { describe, expect, it } from "vitest";
import { formatAddress, formatAddressList, formatListDate, formatMegabytes, formatSize } from "./format";

const at = (y: number, m: number, d: number, h = 0, min = 0) => new Date(y, m - 1, d, h, min).getTime() / 1000;

describe("formatListDate", () => {
  const now = new Date(2026, 11, 1, 18, 0);

  it("shows the time for today", () => {
    expect(formatListDate(at(2026, 12, 1, 9, 5), now, "fr")).toBe("09:05");
  });

  it("shows day + month for this year", () => {
    expect(formatListDate(at(2026, 3, 12, 10), now, "fr")).toBe("12 mars");
    expect(formatListDate(at(2026, 3, 12, 10), now, "en")).toBe("Mar 12");
  });

  it("shows the full date for previous years", () => {
    expect(formatListDate(at(2024, 3, 12, 10), now, "fr")).toBe("12/03/2024");
  });

  it("handles an unknown date", () => {
    expect(formatListDate(null, now, "fr")).toBe("");
  });
});

describe("formatSize", () => {
  it("uses localized units", () => {
    expect(formatSize(512, "fr")).toBe("512 o");
    expect(formatSize(1536, "fr")).toBe("1,5 Ko");
    expect(formatSize(25 * 1024 * 1024, "fr")).toBe("25 Mo");
    expect(formatSize(1536, "en")).toBe("1.5 KB");
    expect(formatSize(-3, "en")).toBe("0 B");
  });
});

describe("formatAddress", () => {
  it("prefers the name, otherwise the address", () => {
    expect(formatAddress({ name: "Sophie", address: "sophie@x.com" })).toBe("Sophie");
    expect(formatAddress({ name: null, address: "sophie@x.com" })).toBe("sophie@x.com");
    expect(formatAddress({ name: "  ", address: null })).toBe("");
    expect(formatAddressList([{ name: "A", address: "a@x" }, { name: null, address: "b@x" }], true)).toBe(
      "A <a@x>, b@x",
    );
  });
});

describe("formatMegabytes (download size of the local model)", () => {
  it("rounds to whole decimal megabytes, in the units of the locale", () => {
    expect(formatMegabytes(148_708_079, "en")).toBe("149 MB");
    expect(formatMegabytes(148_708_079, "fr")).toBe("149 Mo");
    expect(formatMegabytes(530_977_691, "en-GB")).toBe("531 MB");
    expect(formatMegabytes(61_000_000, "en")).toBe("61 MB");
    expect(formatMegabytes(1_234_000_000, "fr-FR")).toBe("1 234 Mo");
  });

  it("small, zero and invalid values", () => {
    expect(formatMegabytes(400_000, "en")).toBe("0 MB");
    expect(formatMegabytes(0, "en")).toBe("0 MB");
    expect(formatMegabytes(Number.NaN, "en")).toBe("0 MB");
    expect(formatMegabytes(-5, "fr")).toBe("0 Mo");
  });
});
