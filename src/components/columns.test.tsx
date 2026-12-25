import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "../App";
import { resetMock } from "../api/mock";
import { resetChat, useChat } from "../chatStore";
import { clampColumn, splitFits, useColumns } from "../columns";
import { setLang } from "../i18n";
import { resetStore } from "../store";

const cssWidth = (name: string) => document.documentElement.style.getPropertyValue(`--${name}-w`);

beforeEach(() => {
  setLang("en");
  window.localStorage.clear();
  resetMock();
  resetStore();
  resetChat();
  useColumns.setState({ sidebar: null, list: null, chat: null });
  Object.defineProperty(window, "innerWidth", { value: 1470, configurable: true, writable: true });
});

/** Presses the handle, slides it by `dx`, releases it; the column measures `width` before. */
function slide(name: string, width: number, dx: number) {
  const handle = screen.getByTestId(`column-handle-${name}`);
  const el = (name === "chat" ? handle.nextElementSibling : handle.previousElementSibling) as HTMLElement;
  const rect = vi.spyOn(el, "getBoundingClientRect").mockReturnValue({ width } as DOMRect);
  fireEvent.pointerDown(handle, { button: 0, clientX: 500, pointerId: 1 });
  expect(document.body).toHaveClass("resizing-columns");
  fireEvent.pointerMove(handle, { clientX: 500 + dx, pointerId: 1 });
  fireEvent.pointerUp(handle, { pointerId: 1 });
  expect(document.body).not.toHaveClass("resizing-columns");
  // released: the mouse passing over it changes nothing
  fireEvent.pointerMove(handle, { clientX: 900, pointerId: 1 });
  rect.mockRestore();
}

describe("columns", () => {
  it("each line slides, the widths are kept, a double click resets", async () => {
    render(<App />);
    fireEvent.click(await screen.findByTestId("chat-toggle"));
    slide("sidebar", 232, 60);
    slide("list", 300, -40);
    slide("chat", 360, 80); // towards the right: a smaller chat
    expect([cssWidth("sidebar"), cssWidth("list"), cssWidth("chat")]).toEqual(["292px", "260px", "280px"]);
    expect(JSON.parse(window.localStorage.getItem("mbox-viewer.columns") ?? "")).toEqual({ sidebar: 292, list: 260, chat: 280 });
    fireEvent.doubleClick(screen.getByTestId("column-handle-chat"));
    expect(cssWidth("chat")).toBe("");
    // keyboard
    const handle = screen.getByTestId("column-handle-list");
    vi.spyOn(handle.previousElementSibling as HTMLElement, "getBoundingClientRect").mockReturnValue({ width: 260 } as DOMRect);
    fireEvent.keyDown(handle, { key: "ArrowRight" });
    expect(cssWidth("list")).toBe("276px");
  });

  it("no column can push the others out", () => {
    act(() => useChat.setState({ open: true }));
    expect(clampColumn("chat", 5000)).toBe(1470 - 240 - 600);
    expect(clampColumn("list", 5000)).toBe(1470 - 240 - 380 - 320);
    expect(clampColumn("sidebar", 5000)).toBe(460);
    expect(clampColumn("chat", 10)).toBe(280);
    expect(clampColumn("sidebar", 10)).toBe(180);
    // a small window shows the list or the message, not both
    expect(splitFits(1470)).toBe(true);
    expect(splitFits(1050)).toBe(false);
    act(() => useChat.setState({ open: false }));
    expect(splitFits(1050)).toBe(true);
  });
});
