import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "../App";
import { mockApi, resetMock } from "../api/mock";
import { resetMockChat } from "../api/mockChat";
import { resetChat, useChat } from "../chatStore";
import { setLang } from "../i18n";
import { resetStore, useStore } from "../store";
import { resetSummaries, useSummaries } from "../summaryStore";

const OLIVIA = "olivia.bennett@brightline.example";
const kept = () => useSummaries.getState().kept[useStore.getState().activeMailboxId ?? ""] ?? {};

beforeEach(() => {
  setLang("en");
  window.localStorage.clear();
  resetMock();
  resetStore();
  resetChat();
  resetSummaries();
});
afterEach(() => vi.restoreAllMocks());

async function openPeople() {
  render(<App />);
  await waitFor(() => expect(screen.getAllByTestId("message-row").length).toBeGreaterThan(0));
  fireEvent.click(screen.getByTestId("sidebar-people"));
  await screen.findAllByTestId("people-row");
}

function pick(address: string) {
  fireEvent.change(screen.getByTestId("people-filter"), { target: { value: address } });
  return waitFor(() => {
    const row = screen.getAllByTestId("people-row").find((r) => r.getAttribute("data-address") === address);
    if (!row) throw new Error("row expected");
    fireEvent.click(row);
  });
}

describe("summary of a person", () => {
  it("is written on a click, by the model of the chat, and kept when the model changes", async () => {
    const ask = vi.spyOn(mockApi, "personSummary");
    await openPeople();
    await pick(OLIVIA);
    expect(await screen.findByText("The AI is reading your emails…")).toBeTruthy();
    expect(await screen.findByTestId("people-summary-text")).toHaveTextContent(/You mostly talk about/);
    expect(screen.getByTestId("people-summary-model")).toHaveTextContent("Written by Gemma 4 12B");

    // another model: the sentence stays, until "Redo"
    await act(() => mockApi.chatPull("qwen3.5:4b"));
    await act(() => useChat.getState().refresh());
    act(() => useChat.getState().chooseModel("qwen3.5:4b"));
    expect(screen.getByTestId("people-summary-model")).toHaveTextContent("Gemma 4 12B");
    expect(ask).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByTestId("people-summary-redo"));
    await waitFor(() => expect(screen.getByTestId("people-summary-model")).toHaveTextContent("Written by Qwen 3.5 4B"));
    expect(Object.keys(kept())).toEqual([OLIVIA]);

    // back on the person later: nothing is asked again
    act(() => useStore.getState().selectPerson(null));
    act(() => useStore.getState().selectPerson(OLIVIA));
    expect(screen.getByTestId("people-summary-text")).toBeTruthy();
    expect(ask).toHaveBeenCalledTimes(2);
  });

  it("is not offered without an AI", async () => {
    resetMockChat("off");
    await openPeople();
    await pick(OLIVIA);
    await waitFor(() => expect(useChat.getState().status).not.toBeNull());
    expect(screen.queryByTestId("people-summary")).toBeNull();
    expect(screen.queryByTestId("people-summarise-all")).toBeNull();
  });

  it("starts an AI that is closed", async () => {
    resetMockChat("closed");
    await openPeople();
    await pick(OLIVIA);
    expect(await screen.findByTestId("people-summary-text")).toBeTruthy();
  });

  it("tells a failure and tries again", async () => {
    vi.spyOn(mockApi, "personSummary").mockRejectedValueOnce({ kind: "other", message: "x", code: "chat_no_answer", params: {} });
    await openPeople();
    await pick(OLIVIA);
    expect(await screen.findByText(/^No summary:/)).toBeTruthy();
    fireEvent.click(screen.getByTestId("people-summary-redo"));
    expect(await screen.findByTestId("people-summary-text")).toBeTruthy();
    expect(screen.queryByText(/^No summary:/)).toBeNull();
  });
});

describe("summaries of everyone", () => {
  it("fill a bar, let a clicked person and the chat go first, and stop", async () => {
    resetMockChat("ready", 15);
    const ask = vi.spyOn(mockApi, "personSummary");
    await openPeople();
    fireEvent.click(await screen.findByTestId("people-summarise-all"));
    const total = useSummaries.getState().batch?.total ?? 0;
    expect(total).toBe(useStore.getState().people?.items.length);
    expect(screen.queryByTestId("people-summarise-all")).toBeNull();
    await waitFor(() => expect(Number(screen.getByRole("progressbar").getAttribute("aria-valuenow"))).toBeGreaterThan(0));

    // someone further down the list is clicked
    const last = useStore.getState().people!.items[total - 1]!.address;
    expect(kept()[last]).toBeUndefined();
    act(() => useStore.getState().selectPerson(last));
    await waitFor(() => expect(kept()[last]).toBeDefined(), { timeout: 3000 });
    expect(Object.keys(kept()).length).toBeLessThan(total);

    // a question of the chat
    act(() => useChat.setState({ busy: true }));
    expect(screen.getByTestId("summary-progress")).toHaveTextContent("Paused while the AI answers you");
    await act(() => new Promise((r) => setTimeout(r, 150)));
    const calls = ask.mock.calls.length;
    await act(() => new Promise((r) => setTimeout(r, 250)));
    expect(ask.mock.calls.length).toBe(calls);
    act(() => useChat.setState({ busy: false }));
    await waitFor(() => expect(ask.mock.calls.length).toBeGreaterThan(calls));

    // the bar stays when the People view closes
    fireEvent.click(screen.getByTestId("people-back"));
    fireEvent.click(screen.getByTestId("summary-stop"));
    expect(screen.queryByTestId("summary-progress")).toBeNull();
    await act(() => new Promise((r) => setTimeout(r, 200)));
    const done = Object.keys(kept()).length;
    expect(done).toBeGreaterThan(0);
    expect(done).toBeLessThan(total);

    // started again: only the people left
    fireEvent.click(screen.getByTestId("sidebar-people"));
    fireEvent.click(await screen.findByTestId("people-summarise-all"));
    expect(useSummaries.getState().batch?.total).toBe(total - done);
  });

  it("go to the end", async () => {
    const ask = vi.spyOn(mockApi, "personSummary");
    await openPeople();
    fireEvent.click(await screen.findByTestId("people-summarise-all"));
    const total = useSummaries.getState().batch?.total ?? 0;
    await waitFor(() => expect(useSummaries.getState().batch).toBeNull(), { timeout: 5000 });
    expect(Object.keys(kept())).toHaveLength(total);
    expect(ask).toHaveBeenCalledTimes(total);
    expect(screen.queryByTestId("people-summarise-all")).toBeNull();
  });

  it("stop with the reason when the AI is gone", async () => {
    vi.spyOn(mockApi, "personSummary").mockRejectedValue({ kind: "other", message: "x", code: "ollama_unreachable", params: {} });
    await openPeople();
    fireEvent.click(await screen.findByTestId("people-summarise-all"));
    expect(await screen.findByText(/^Summaries stopped:/)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Close" }));
    expect(screen.queryByTestId("summary-progress")).toBeNull();
  });
});
