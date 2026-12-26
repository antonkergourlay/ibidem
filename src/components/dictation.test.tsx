import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "../App";
import { getApi } from "../api";
import { resetMock } from "../api/mock";
import { hear, resetMockDictation } from "../api/mockDictation";
import { resetChat, useChat } from "../chatStore";
import { MAX_SECONDS, resetDictation, useDictation } from "../dictationStore";
import { setLang } from "../i18n";
import { resetStore } from "../store";

beforeEach(() => {
  setLang("en");
  window.localStorage.clear();
  resetMock();
  resetStore();
  resetChat();
  resetDictation();
});

async function openChat() {
  render(<App />);
  fireEvent.click(await screen.findByTestId("chat-toggle"));
  const input = await screen.findByTestId<HTMLTextAreaElement>("chat-input");
  await waitFor(() => expect(input).toBeEnabled());
  return input;
}

const listening = () => waitFor(() => expect(useDictation.getState().phase).toBe("listening"));

describe("dictation", () => {
  it("puts what was said in the field, after what was typed, and sends nothing", async () => {
    const input = await openChat();
    fireEvent.change(input, { target: { value: "Hello. " } });
    fireEvent.click(screen.getByTestId("dictation-start"));
    await listening();
    expect(screen.getByTestId("dictation-line")).toHaveTextContent("I am listening");
    act(() => hear({ level: 0.5, seconds: 65.2 }));
    expect(screen.getByTestId("dictation-line")).toHaveTextContent("1:05");
    expect(input).not.toBeVisible();
    fireEvent.click(screen.getByTestId("dictation-finish"));
    await waitFor(() => expect(input).toHaveValue("Hello. Find my latest invoice"));
    expect(input).toBeVisible();
    expect(input).toHaveFocus();
    expect(useChat.getState().messages).toEqual([]);
  });

  it("offers the model once, downloads it, then listens", async () => {
    resetMockDictation("new");
    await openChat();
    fireEvent.click(screen.getByTestId("dictation-start"));
    const offer = await screen.findByTestId("dictation-offer");
    expect(offer).toHaveTextContent("671.6 MB");
    expect(offer).toHaveTextContent("Your voice stays on this computer");
    fireEvent.click(screen.getByTestId("dictation-install"));
    fireEvent.click(await screen.findByRole("button", { name: "Cancel" }));
    fireEvent.click(await screen.findByTestId("dictation-install"));
    expect(await screen.findByText("Dictation is ready. Click the microphone and speak.")).toBeTruthy();
    fireEvent.click(screen.getByTestId("dictation-start"));
    await listening();
    expect(screen.queryByText(/Dictation is ready/)).toBeNull();
  });

  it("explains a refused microphone and a silent one", async () => {
    resetMockDictation("denied");
    await openChat();
    fireEvent.click(screen.getByTestId("dictation-start"));
    expect(await screen.findByRole("alert")).toHaveTextContent("not allowed to use the microphone");
    resetMockDictation("silent");
    fireEvent.click(screen.getByTestId("dictation-start"));
    await listening();
    expect(screen.queryByRole("alert")).toBeNull();
    fireEvent.click(screen.getByTestId("dictation-finish"));
    expect(await screen.findByRole("alert")).toHaveTextContent("I heard nothing");
    fireEvent.click(screen.getByRole("button", { name: "Close" }));
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("forgets a cancelled recording, and closes a microphone that opens too late", async () => {
    const input = await openChat();
    fireEvent.click(screen.getByTestId("dictation-start"));
    await listening();
    fireEvent.keyDown(screen.getByTestId("dictation-finish"), { key: "Escape" });
    expect(input).toBeVisible();
    expect(input).toHaveValue("");

    const api = await getApi();
    let opened = () => {};
    const start = vi.spyOn(api, "dictationStart").mockImplementation(() => new Promise((r) => (opened = r)));
    const close = vi.spyOn(api, "dictationCancel");
    fireEvent.click(screen.getByTestId("dictation-start"));
    await waitFor(() => expect(start).toHaveBeenCalled());
    fireEvent.click(screen.getByTestId("dictation-cancel"));
    expect(close).not.toHaveBeenCalled();
    opened();
    await waitFor(() => expect(close).toHaveBeenCalled());
    expect(useDictation.getState().phase).toBe("idle");
    vi.restoreAllMocks();
  });

  it("stops by itself after two minutes", async () => {
    const input = await openChat();
    fireEvent.click(screen.getByTestId("dictation-start"));
    await listening();
    act(() => hear({ level: 0.5, seconds: MAX_SECONDS }));
    await waitFor(() => expect(input).toHaveValue("Find my latest invoice"));
  });
});
