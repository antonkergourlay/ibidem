import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "../App";
import { mockApi, resetMock } from "../api/mock";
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

  it("summarises the open email in one click, from the reading pane", async () => {
    render(<App />);
    const id = await waitFor(() => {
      const first = useStore.getState().results[0]?.id;
      expect(first).toBeDefined();
      return first!;
    });
    await act(() => useStore.getState().openMessage(id));
    const { subject } = useStore.getState().detail!.summary;
    // the panel is closed: it opens, then asks
    fireEvent.click(await screen.findByTestId("summarise-mail"));
    expect(await screen.findByTestId("chat-question")).toHaveTextContent(`Summarise the email “${subject}”`);
    await waitFor(() => expect(useChat.getState().busy).toBe(false));
    const [question, answer] = useChat.getState().messages;
    expect(question!.summaryOf).toEqual({ id, thread: false });
    expect(answer!.steps.map((s) => s.tool)).toEqual(["read_mail"]);
    expect(answer!.sources.map((s) => s.id)).toEqual([id]);
    const copy = vi.spyOn(mockApi, "copyText");
    fireEvent.click(screen.getByTestId("chat-copy"));
    // the only source follows the text
    await waitFor(() => expect(copy).toHaveBeenCalledWith(expect.stringMatching(/\n\n\[email from .+\]$/)));
    // with the panel open too
    fireEvent.click(screen.getByTestId("summarise-mail"));
    await waitFor(() => expect(screen.getAllByTestId("chat-question")).toHaveLength(2));
  });

  it("summarises a whole conversation, its emails cited and named in the copy", async () => {
    render(<App />);
    const id = await waitFor(() => {
      const { results } = useStore.getState();
      const reply = results.find((m) => results.some((o) => o.id !== m.id && o.thread_id === m.thread_id));
      expect(reply).toBeDefined();
      return reply!.id;
    });
    await act(() => useStore.getState().openMessage(id));
    const { thread } = useStore.getState().detail!;
    fireEvent.click(await screen.findByTestId("summarise-thread"));
    const answer = await screen.findByTestId("chat-answer");
    await waitFor(() => expect(useChat.getState().busy).toBe(false));
    expect(answer).toHaveTextContent(`· ${thread.length} emails`);
    const refs = within(answer).getAllByTestId("chat-ref");
    expect(refs).toHaveLength(thread.length);
    const copy = vi.spyOn(mockApi, "copyText");
    fireEvent.click(screen.getByTestId("chat-copy"));
    await waitFor(() => expect(copy).toHaveBeenCalled());
    const text = copy.mock.calls[0]![0];
    expect(text).not.toMatch(/\[M\d|##/);
    // each email by its author and date after what it says, and in full in the list at the end
    const [said = "", list = ""] = text.split("\n\nSources\n");
    expect(said.match(/\[[^\]]+, \w+ \d+, \d{4}[^\]]*\]/g)).toHaveLength(thread.length);
    expect(list.match(/^- email from .+”/gm)).toHaveLength(thread.length);
    fireEvent.keyDown(refs[0]!, { key: "Enter" });
    await waitFor(() => expect(useStore.getState().openId).toBe(thread[0]!.id));
    // an email alone in its conversation has one button
    const { results } = useStore.getState();
    const alone = results.find((m) => !results.some((o) => o.id !== m.id && o.thread_id === m.thread_id))!;
    await act(() => useStore.getState().openMessage(alone.id));
    expect(screen.queryByTestId("summarise-thread")).toBeNull();
    expect(screen.getByTestId("summarise-mail")).toBeTruthy();
    // unless it quotes older messages, which may be nowhere else
    const quoting = async (text_body: string | null, html_body: string | null = null) => {
      await act(async () => useStore.setState((s) => ({ detail: { ...s.detail!, text_body, html_body } })));
      return screen.queryByTestId("summarise-thread") !== null;
    };
    expect(await quoting("Oui.\n\nLe 14 mars 2019 à 10:17, Zoe <zoe@x.example> a\nécrit :\n> Qui ?")).toBe(true);
    expect(await quoting("Oui.\n\nDe : Zoe\nEnvoyé : jeudi 14 mars 2019\nÀ : Marc\n\nQui ?")).toBe(true);
    expect(await quoting(null, "<div class='gmail_quote'>Qui ?</div>")).toBe(true);
    expect(await quoting("Le 14 mars, Zoe a dit oui.\nDe : la colle.")).toBe(false);
  });

  it("tells that an email quotes older messages", async () => {
    render(<App />);
    await waitFor(() => expect(useStore.getState().results.length).toBeGreaterThan(0));
    await act(() => useStore.getState().openMessage(useStore.getState().results[0]!.id));
    fireEvent.click(await screen.findByTestId("summarise-mail"));
    await screen.findByTestId("chat-copy", undefined, { timeout: 5000 });
    const note = () => screen.queryByText(/quotes older messages/);
    expect(note()).toBeNull();
    await act(async () => useChat.setState((s) => ({ messages: s.messages.map((m) => ({ ...m, older: true })) })));
    expect(note()).toBeTruthy();
  });

  it("names the attached file behind what comes from it, on the screen, in the copy and in the notebook", async () => {
    render(<App />);
    await waitFor(() => expect(useStore.getState().results.length).toBeGreaterThan(0));
    const mail = (await mockApi.search(useStore.getState().activeMailboxId!, "filename:pdf", 0, 1)).items[0]!;
    const name = mail.attachment_names.find((n) => n.endsWith(".pdf"))!;
    await act(() => useStore.getState().openMessage(mail.id));
    fireEvent.click(await screen.findByTestId("summarise-mail"));
    const button = await screen.findByTestId("chat-copy", undefined, { timeout: 5000 });
    const refs = screen.getAllByTestId("chat-ref");
    expect(refs[0]!.title).toBe(mail.subject);
    expect(refs[1]!.title).toBe(`${name} · ${mail.subject}`);
    const listed = screen.getAllByTestId("chat-source");
    expect(listed[1]).toHaveTextContent(name);
    expect(listed[1]).toHaveTextContent(`attached to “${mail.subject}”`);
    const copy = vi.spyOn(mockApi, "copyText");
    fireEvent.click(button);
    await waitFor(() => expect(copy).toHaveBeenCalled());
    expect(copy.mock.calls[0]![0]).toContain(`${name} [“${name}”, `);
    expect(copy.mock.calls[0]![0]).toContain(`\n- attached file “${name}”, email from `);
    const keep = vi.spyOn(mockApi, "addNote");
    fireEvent.click(within(screen.getByTestId("chat-answer")).getByTestId("keep"));
    await waitFor(() => expect(keep).toHaveBeenCalled());
    expect(keep.mock.calls[0]![0].sources[1]).toMatchObject({ reference: "M2", id: mail.id, file: { name } });
    // the file opens its email
    act(() => useStore.setState({ openId: null }));
    fireEvent.click(refs[1]!);
    await waitFor(() => expect(useStore.getState().openId).toBe(mail.id));
  });

  it("tells the attached files that a summary leaves out", async () => {
    render(<App />);
    await waitFor(() => expect(useStore.getState().results.length).toBeGreaterThan(0));
    const mail = (await mockApi.search(useStore.getState().activeMailboxId!, "filename:fig", 0, 1)).items[0]!;
    await act(() => useStore.getState().openMessage(mail.id));
    fireEvent.click(await screen.findByTestId("summarise-mail"));
    expect(await screen.findByTestId("unread-files", undefined, { timeout: 5000 })).toHaveTextContent("Attachments that the AI could not read: Atlas_mockups_v2.fig (format not read).");
  });

  it("starts the AI for a summary, and forgets it when another email is opened", async () => {
    resetMockChat("closed");
    render(<App />);
    await waitFor(() => expect(useStore.getState().results.length).toBeGreaterThan(1));
    const [first, second] = useStore.getState().results;
    await act(() => useStore.getState().openMessage(first!.id));
    fireEvent.click(await screen.findByTestId("summarise-mail"));
    expect(await screen.findByTestId("chat-question")).toBeTruthy();
    await waitFor(() => expect(useChat.getState().busy).toBe(false));

    act(() => useChat.setState({ status: null, messages: [] }));
    resetMockChat("nomodel");
    fireEvent.click(screen.getByTestId("summarise-mail"));
    expect(await screen.findByTestId("chat-install")).toBeTruthy();
    expect(useChat.getState().wanted?.id).toBe(first!.id);
    await act(() => useStore.getState().openMessage(second!.id));
    await act(() => useChat.getState().refresh());
    expect(useChat.getState().wanted).toBeNull();
    expect(useChat.getState().messages).toHaveLength(0);
  });

  it("installs Ollama and the recommended model with one button", async () => {
    resetMockChat("off");
    await openChat();
    const install = await screen.findByTestId("chat-install");
    expect(install).toHaveTextContent("Gemma 4 12B · 7.2 GB to download");
    fireEvent.click(screen.getByTestId("chat-install-go"));
    expect(await screen.findByTestId("chat-input")).toBeTruthy();
    expect(screen.getByTestId("chat-model")).toHaveValue("gemma4:12b-it-qat");
  });

  it("lets another model be chosen for the installation, the recommended one first", async () => {
    resetMockChat("off");
    await openChat();
    fireEvent.click(await screen.findByRole("button", { name: "Choose another model" }));
    const picker = await screen.findByTestId("chat-picker");
    const rows = within(picker).getAllByRole("listitem");
    expect(rows[0]).toHaveTextContent("Recommended");
    expect(picker).toHaveTextContent("16 GB of memory");
    fireEvent.click(within(rows[1]!).getByRole("button", { name: "Download" }));
    expect(await screen.findByTestId("chat-input")).toBeTruthy();
    expect(screen.getByTestId("chat-model")).toHaveValue("qwen3.5:9b");
  });

  it("starts Ollama by itself when it is closed", async () => {
    resetMockChat("closed");
    await openChat();
    expect(await screen.findByTestId("chat-input")).toBeTruthy();
  });

  it("explains how to get Ollama where Ibidem cannot install it", async () => {
    resetMockChat("unsupported");
    await openChat();
    expect(await screen.findByText("Install Ollama to use the chat")).toBeTruthy();
  });

  it("goes on with a download after a restart, and forgets a cancelled one", async () => {
    resetMockChat("off", 300);
    await openChat();
    fireEvent.click(await screen.findByTestId("chat-install-go"));
    const stored = () => (JSON.parse(window.localStorage.getItem("mbox-viewer.chat") ?? "{}") as { pending?: string }).pending;
    expect(await screen.findByRole("progressbar")).toBeTruthy();
    expect(stored()).toBe("gemma4:12b-it-qat");
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    await screen.findByTestId("chat-install-go");
    expect(stored()).toBeNull();
  });

  it("tells the time left once the speed is known", () => {
    useChat.setState({ pull: { model: "m", done: 0, total: 0 } });
    const now = vi.spyOn(Date, "now").mockReturnValue(1_000_000);
    useChat.getState().applyPull({ model: "m", done: 100, total: 1000 });
    expect(useChat.getState().left).toBeNull();
    now.mockReturnValue(1_010_000);
    useChat.getState().applyPull({ model: "m", done: 200, total: 1000 });
    expect(useChat.getState().left).toBe(80);
    now.mockRestore();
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
