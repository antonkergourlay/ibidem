import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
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
    fireEvent.click(await screen.findByTestId("people-summary-redo"));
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

describe("full summary of a person", () => {
  const steps = () => useSummaries.getState().kept[useStore.getState().activeMailboxId ?? ""]?.[OLIVIA]?.full;
  const wait = (ms: number) => act(() => new Promise((r) => setTimeout(r, ms)));

  it("tells how many emails between other people were left out", async () => {
    const real = mockApi.personFullSummary.bind(mockApi);
    vi.spyOn(mockApi, "personFullSummary").mockImplementation(async (r) => {
      const s = await real(r);
      return s?.full ? { ...s, full: { ...s.full, aside: 65 } } : s;
    });
    await openPeople();
    await pick(OLIVIA);
    expect(await screen.findByTestId("people-full-aside")).toHaveTextContent("65 group emails between other people were left out.");
  });

  it("follows the sentence, says from how many emails, and is copied", async () => {
    await openPeople();
    await pick(OLIVIA);
    const by = await screen.findByTestId("people-full-by");
    expect(by).toHaveTextContent(new RegExp(`^From ${steps()?.read} emails and 2 attachments, written by Gemma 4 12B$`));
    expect(steps()?.done).toBe(steps()?.total);
    expect(within(screen.getByTestId("people-full-text")).getAllByRole("heading").length).toBeGreaterThan(1);
    const copy = vi.spyOn(mockApi, "copyText").mockResolvedValue();
    fireEvent.click(screen.getByTestId("people-full-copy"));
    await waitFor(() => expect(copy).toHaveBeenCalled());
    expect(copy.mock.calls[0]?.[0]).not.toContain("#");
    expect(copy.mock.calls[0]?.[0]).not.toMatch(/\[M?\d+\]/);
    expect(copy.mock.calls[0]?.[0]).toMatch(/ \[Olivia Bennett, .+ 20\d\d[^\]]*\]/);
    expect(copy.mock.calls[0]?.[0]).toMatch(/\n\nSources\n- email from .+, .+ 20\d\d, .+M, “.+”/);
  });

  it("opens the email behind a number, and comes back", async () => {
    await openPeople();
    await pick(OLIVIA);
    await screen.findByTestId("people-full-by");
    const [ref] = screen.getAllByTestId("source-ref");
    expect(ref).toHaveTextContent("[1]");
    const source = steps()?.sources?.[0];
    fireEvent.click(ref!);
    fireEvent.click(await screen.findByTestId("back-to-summary"));
    expect(useStore.getState().detail?.summary.subject).toBe(source?.subject);
    expect(screen.getByTestId("people-full-text")).toBeTruthy();

    // an email removed since
    vi.spyOn(mockApi, "personSource").mockResolvedValueOnce(null);
    fireEvent.keyDown(screen.getAllByTestId("source-ref")[0]!, { key: "Enter" });
    expect(await screen.findByText("This email is not in the mailbox any more.")).toBeTruthy();
    expect(screen.getByTestId("people-full-text")).toBeTruthy();
  });

  it("gives the sources in full in a passage selected by hand", async () => {
    await openPeople();
    await pick(OLIVIA);
    await screen.findByTestId("people-full-by");
    const line = screen.getAllByTestId("source-ref")[0]!.closest("p")!;
    window.getSelection()?.selectAllChildren(line);
    const setData = vi.fn();
    fireEvent.copy(line, { clipboardData: { setData } });
    expect(setData).toHaveBeenCalledWith("text/plain", expect.stringMatching(/^The email says: .* \[email from .+”\]$/));
  });

  it("stops, goes on where it was, and is not lost while it is written again", async () => {
    resetMockChat("ready", 15);
    const ask = vi.spyOn(mockApi, "personFullSummary");
    await openPeople();
    await pick(OLIVIA);
    await waitFor(() => expect(steps()?.done).toBe(1), { timeout: 4000 });
    expect(steps()?.total).toBeGreaterThan(1);
    expect(screen.getByTestId("people-full")).toHaveTextContent(`The AI is reading your emails, part 2 of ${steps()?.total}…`);
    fireEvent.click(screen.getByTestId("people-full-stop"));
    const calls = ask.mock.calls.length;
    await wait(700);
    expect(ask).toHaveBeenCalledTimes(calls);
    expect(steps()?.done).toBe(1);
    fireEvent.click(screen.getByTestId("people-full-resume"));
    // a question of the chat goes first, and the part starts again after it
    await wait(50);
    act(() => useChat.setState({ busy: true }));
    expect(screen.getByTestId("people-full")).toHaveTextContent("Paused while the AI answers you");
    act(() => useChat.setState({ busy: false }));
    await waitFor(() => expect(steps()?.done).toBe(steps()?.total), { timeout: 4000 });

    const text = steps()?.text;
    fireEvent.click(await screen.findByTestId("people-summary-redo"));
    await wait(150);
    expect(steps()?.text).toBe(text);
    expect(screen.getByTestId("people-full-text")).toBeTruthy();
    await waitFor(() => expect(steps()?.done).toBe(1), { timeout: 4000 });
  });

  it("goes on when the card closes, with a line that stops it", async () => {
    resetMockChat("ready", 15);
    await openPeople();
    await pick(OLIVIA);
    await waitFor(() => expect(steps()?.done).toBe(1), { timeout: 4000 });
    expect(screen.queryByTestId("summary-progress")).toBeNull();
    fireEvent.click(screen.getByTestId("people-back"));
    expect(screen.getByTestId("summary-progress")).toHaveTextContent(/Summary of .*Olivia.*: part 2 of/);
    fireEvent.click(screen.getByTestId("summary-stop"));
    expect(screen.queryByTestId("summary-progress")).toBeNull();
    await wait(400);
    expect(steps()?.done).toBe(1);
  });

  it("tells a failure under the sentence and tries again", async () => {
    vi.spyOn(mockApi, "personFullSummary").mockRejectedValueOnce({ kind: "other", message: "x", code: "chat_no_answer", params: {} });
    await openPeople();
    await pick(OLIVIA);
    expect(await screen.findByText(/^No summary:/)).toBeTruthy();
    expect(screen.getByTestId("people-summary-text")).toBeTruthy();
    fireEvent.click(screen.getByTestId("people-summary-redo"));
    expect(await screen.findByTestId("people-full-by")).toBeTruthy();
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
