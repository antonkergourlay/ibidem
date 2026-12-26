import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "../App";
import type { NewNote } from "../api";
import { mockApi, resetMock } from "../api/mock";
import { resetChat, useChat } from "../chatStore";
import { setLang } from "../i18n";
import { filterNotes, noteToCopy } from "../lib/noteText";
import { sourceText } from "../lib/citations";
import { resetNotebook, useNotebook } from "../notebookStore";
import { resetStore, useStore } from "../store";
import { resetNotebookPlace } from "./NotebookView";

beforeEach(() => {
  setLang("en");
  window.localStorage.clear();
  resetMock();
  resetStore();
  resetChat();
  resetNotebook();
  resetNotebookPlace();
});

async function start() {
  render(<App />);
  await waitFor(() => expect(useStore.getState().results.length).toBeGreaterThan(2));
  await waitFor(() => expect(useNotebook.getState().notes).not.toBeNull());
  return useStore.getState().activeMailboxId!;
}

const passage = (mailbox_id: string, id: number, text: string): NewNote => ({
  mailbox_id,
  kind: "passage",
  text,
  title: null,
  model: null,
  sources: [{ reference: null, id }],
});

/** Selects a text of the page: jsdom has no layout. */
function select(node: Node) {
  Range.prototype.getBoundingClientRect = () => new DOMRect(10, 10, 100, 20);
  window.getSelection()!.selectAllChildren(node);
  fireEvent.mouseUp(node.parentElement!);
}

describe("notebook", () => {
  it("keeps the passage selected in an email, whose source opens the email again", async () => {
    await start();
    const mail = useStore.getState().results.find((m) => m.preview.length > 20)!;
    const detail = await mockApi.getMessage(useStore.getState().activeMailboxId!, mail.id);
    vi.spyOn(mockApi, "getMessage").mockResolvedValue({ ...detail, html_body: null, text_body: "Meet me on Thursday." });
    await act(() => useStore.getState().openMessage(mail.id));
    const body = await screen.findByTestId("message-text");
    expect(screen.queryByTestId("keep-selection")).toBeNull();
    select(body);
    fireEvent.click(await screen.findByTestId("keep-selection"));
    await waitFor(() => expect(useNotebook.getState().notes).toHaveLength(1));
    await waitFor(() => expect(screen.queryByTestId("keep-selection")).toBeNull());

    // the message says where it went
    fireEvent.click(screen.getByTestId("toast-action"));
    const note = await screen.findByTestId("note");
    expect(within(note).getByTestId("note-text")).toHaveTextContent("Meet me on Thursday.");
    expect(note).toHaveTextContent("Passage of an email");
    expect(screen.getByTestId("sidebar-notebook")).toHaveTextContent("Notebook1");
    fireEvent.click(within(note).getByTestId("note-source"));
    await waitFor(() => expect(useStore.getState().openId).toBe(mail.id));
    expect(screen.queryByTestId("notebook")).toBeNull();
    fireEvent.click(await screen.findByTestId("back-to-notebook"));
    expect(await screen.findByTestId("note")).toBeTruthy();
    vi.restoreAllMocks();
  });

  it("keeps an answer of the AI with the emails it cites", async () => {
    await start();
    fireEvent.click(screen.getByTestId("chat-toggle"));
    fireEvent.change(await screen.findByTestId("chat-input"), { target: { value: "Find my latest invoice" } });
    fireEvent.keyDown(screen.getByTestId("chat-input"), { key: "Enter" });
    const keep = await screen.findByTestId("keep", undefined, { timeout: 5000 });
    fireEvent.click(keep);
    await waitFor(() => expect(screen.getByTestId("keep")).toHaveTextContent("Kept"));
    const [note] = useNotebook.getState().notes!;
    const answer = useChat.getState().messages[1]!;
    expect(note).toMatchObject({ kind: "answer", title: "Find my latest invoice", model: answer.model, text: answer.text });
    expect(note!.sources.map((s) => s.reference)).toEqual(answer.sources.map((s) => s.reference));
    // once kept, the same button shows the notebook
    fireEvent.click(screen.getByTestId("keep"));
    const card = await screen.findByTestId("note");
    expect(card).not.toHaveTextContent("[M1]");
    fireEvent.click(within(card).getAllByTestId("source-ref")[0]!);
    await waitFor(() => expect(useStore.getState().openId).toBe(answer.sources[0]!.id));
  });

  it("copies with the source written out, removes and puts back", async () => {
    const mailbox = await start();
    const mail = useStore.getState().results[0]!;
    await act(async () => void (await useNotebook.getState().keep(passage(mailbox, mail.id, "First"))));
    await act(async () => void (await useNotebook.getState().keep(passage(mailbox, mail.id, "Second"))));
    // the same passage again is the same note
    await act(async () => void (await useNotebook.getState().keep(passage(mailbox, mail.id, "First"))));
    expect(screen.getAllByTestId("toast")).toHaveLength(1);
    act(() => useStore.getState().openNotebook());
    const texts = () => screen.getAllByTestId("note-text").map((n) => n.textContent);
    expect(texts()).toEqual(["Second", "First"]);
    const copy = vi.spyOn(mockApi, "copyText");
    fireEvent.click(screen.getAllByTestId("note-copy")[0]!);
    await waitFor(() => expect(copy).toHaveBeenCalled());
    expect(copy.mock.calls[0]![0]).toMatch(/^“Second”\n\[email from .+, .+\d{4}, .+M, “.+”\]$/);

    act(() => useStore.setState({ toasts: [] }));
    fireEvent.click(screen.getAllByTestId("note-remove")[0]!);
    await waitFor(() => expect(texts()).toEqual(["First"]));
    fireEvent.click(await screen.findByTestId("toast-action"));
    await waitFor(() => expect(texts()).toEqual(["Second", "First"]));

    fireEvent.change(screen.getByTestId("notebook-filter"), { target: { value: "firs" } });
    expect(texts()).toEqual(["First"]);
    fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByTestId("notebook")).toBeNull();
  });

  it("says so when the email of a source is gone, and leaves the notebook open", async () => {
    const mailbox = await start();
    await act(async () => void (await useNotebook.getState().keep(passage(mailbox, useStore.getState().results[0]!.id, "Kept"))));
    act(() => useStore.getState().openNotebook());
    vi.spyOn(mockApi, "findNoteSource").mockResolvedValue(null);
    act(() => useStore.setState({ toasts: [] }));
    fireEvent.click(await screen.findByTestId("note-source"));
    expect(await screen.findByTestId("toast")).toHaveTextContent("Open its mailbox again");
    expect(screen.getByTestId("notebook")).toBeTruthy();
    vi.restoreAllMocks();
  });

  it("writes the sources of an AI text in place of its references", () => {
    const source = { mailbox_id: "m", key: "mid:1", from: "Paul Martin", date: 1552392000, subject: "Bridge" };
    const note = { id: "1", kind: "summary" as const, title: "Summary of Paul", model: "qwen3.5:9b", created_at: 1, text: "## Works\n- It **leaks** [M3].\n- Unknown [M9].", sources: [{ ...source, reference: "M3" }] };
    expect(noteToCopy(note)).toBe(`Summary of Paul\n\nWorks\n- It leaks ${sourceText(source)}.\n- Unknown.`);
    expect(filterNotes([note], "bridge MARTIN")).toHaveLength(1);
    expect(filterNotes([note], "bridge dupont")).toHaveLength(0);
  });
});
