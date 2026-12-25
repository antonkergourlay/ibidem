import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";
import App from "../App";
import { resetMock } from "../api/mock";
import { resetMockChat } from "../api/mockChat";
import { resetChat, useChat } from "../chatStore";
import { setLang } from "../i18n";
import { resetStore, useStore } from "../store";

beforeEach(() => {
  setLang("en");
  window.localStorage.clear();
  resetMock();
  resetStore();
  resetChat();
});

async function openChat() {
  render(<App />);
  fireEvent.click(await screen.findByTestId("chat-toggle"));
  return screen.findByTestId("chat-panel");
}

function send(text: string) {
  fireEvent.change(screen.getByTestId("chat-input"), { target: { value: text } });
  fireEvent.keyDown(screen.getByTestId("chat-input"), { key: "Enter" });
}

describe("chat panel", () => {
  it("answers with the searches made and the emails cited, which open", async () => {
    await openChat();
    await screen.findByTestId("chat-input");
    send("Find my latest invoice");
    expect(screen.getByTestId("chat-question")).toHaveTextContent("Find my latest invoice");
    const sources = await screen.findAllByTestId("chat-source", undefined, { timeout: 5000 });
    const answer = screen.getByTestId("chat-answer");
    expect(answer).toHaveTextContent(/Searched invoice · 1 email/);
    // what was written before the search is gone, the references are numbers
    expect(answer).not.toHaveTextContent("Let me look");
    expect(answer).not.toHaveTextContent("[M1]");
    const refs = within(answer).getAllByTestId("chat-ref");
    expect(refs.map((r) => r.textContent)).toEqual(sources.map((_, i) => String(i + 1)));
    fireEvent.click(refs[0]!);
    await waitFor(() => expect(useStore.getState().detailStatus).toBe("ready"));
    expect(useStore.getState().openId).toBe(useChat.getState().messages[1]!.sources[0]!.id);
    // the open email is now part of the examples and of the next question
    fireEvent.click(screen.getByTestId("chat-new"));
    expect(await screen.findByText("Summarise the open email")).toBeTruthy();
  });

  it("explains how to get Ollama, then goes on by itself once it runs", async () => {
    resetMockChat("off");
    await openChat();
    expect(await screen.findByText("Install Ollama to use the chat")).toBeTruthy();
    resetMockChat("closed");
    await act(() => useChat.getState().refresh());
    fireEvent.click(screen.getByTestId("chat-start-ollama"));
    // running, without any model: the one that suits the memory comes first
    const picker = await screen.findByTestId("chat-picker");
    const first = within(picker).getAllByRole("listitem")[0]!;
    expect(first).toHaveTextContent("Qwen 3.5 9B");
    expect(first).toHaveTextContent("Recommended");
    expect(picker).toHaveTextContent("16 GB of memory");
    fireEvent.click(within(first).getByRole("button", { name: "Download" }));
    expect(await screen.findByTestId("chat-input")).toBeTruthy();
    expect(screen.getByTestId("chat-model")).toHaveValue("qwen3.5:9b");
  });

  it("keeps the conversation usable after a failure and a stop", async () => {
    await openChat();
    await screen.findByTestId("chat-input");
    send("fail please");
    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("The model could not answer (mock)");
    fireEvent.click(within(alert).getByRole("button", { name: "Try again" }));
    await screen.findByRole("alert");
    expect(screen.getAllByTestId("chat-question")).toHaveLength(1);
    resetMockChat("ready", 15);
    send("invoice");
    fireEvent.click(await screen.findByTestId("chat-stop"));
    expect(await screen.findByText("Stopped.")).toBeTruthy();
    expect(screen.getByTestId("chat-send")).toBeTruthy();
  });

  it("starts over with another mailbox, and ignores the late answer", async () => {
    await openChat();
    await screen.findByTestId("chat-input");
    resetMockChat("ready", 15);
    send("invoice");
    await waitFor(() => expect(useChat.getState().messages).toHaveLength(2));
    act(() => useChat.getState().followMailbox("another"));
    await new Promise((r) => setTimeout(r, 150));
    expect(useChat.getState().messages).toEqual([]);
    expect(useChat.getState().busy).toBe(false);
  });

  it("speaks French", async () => {
    await openChat();
    await act(() => useStore.getState().setLanguage("fr"));
    expect(await screen.findByText("Discuter avec mes mails")).toBeTruthy();
    expect(screen.getByText("Tout reste sur cet ordinateur.")).toBeTruthy();
  });
});
