import { fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";
import { mockApi, resetMock } from "./api/mock";
import { setLang } from "./i18n";
import { resetStore } from "./store";
import { useTheme } from "./theme";

beforeEach(() => {
  setLang("en");
  resetMock();
  resetStore();
  useTheme.getState().choose("system");
});
afterEach(() => vi.restoreAllMocks());

const shown = () => document.documentElement.dataset.theme;

describe("theme", () => {
  it("the button of the toolbar goes from light to dark and back, and the choice is kept", async () => {
    const native = vi.spyOn(mockApi, "setWindowTheme");
    render(<App />);
    expect(shown()).toBe("light");
    fireEvent.click(await screen.findByRole("button", { name: "Switch to dark mode" }));
    expect(shown()).toBe("dark");
    expect(window.localStorage.getItem("mbox-viewer.theme")).toBe('"dark"');
    await vi.waitFor(() => expect(native).toHaveBeenLastCalledWith("dark"));
    fireEvent.click(screen.getByRole("button", { name: "Switch to light mode" }));
    expect(shown()).toBe("light");
  });

  it("the settings also offer the theme of the computer", async () => {
    render(<App />);
    fireEvent.click(await screen.findByTestId("settings-button"));
    fireEvent.click(screen.getByRole("radio", { name: "Dark" }));
    expect(shown()).toBe("dark");
    fireEvent.click(screen.getByRole("radio", { name: "Same as the computer" }));
    expect(shown()).toBe("light");
    expect(useTheme.getState().choice).toBe("system");
  });
});
