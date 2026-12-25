import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "../App";
import { mockApi, resetMock } from "../api/mock";
import type { IndexingProgress, MailboxInfo, StatusReason } from "../api";
import { setLang } from "../i18n";
import { connectBackendEvents, resetStore, useStore } from "../store";
import { ContextMenu } from "./ContextMenu";
import { MailboxState } from "./MailboxState";
import { Sidebar } from "./Sidebar";
import { MessageList } from "./MessageList";
import { MessageView } from "./MessageView";
import { TagPicker } from "./TagPicker";

beforeEach(() => {
  setLang("en");
  resetMock();
  resetStore();
});

afterEach(() => {
  vi.restoreAllMocks();
});

async function initStore() {
  await act(async () => {
    await useStore.getState().init();
  });
}

async function renderApp() {
  render(<App />);
  await waitFor(() => expect(screen.getAllByTestId("message-row").length).toBeGreaterThan(5));
  await screen.findAllByTestId("sidebar-tag");
}

function rowEl(index: number): HTMLElement {
  const row = screen.getAllByTestId("message-row")[index];
  if (!row) throw new Error(`row ${index} expected`);
  return row;
}

function rowId(index: number): number {
  return Number(rowEl(index).getAttribute("data-id"));
}

function sidebarItem(kind: "folder" | "tag", name: string): HTMLElement {
  const el = screen.getAllByTestId(`sidebar-${kind}`).find((x) => x.getAttribute("data-name") === name);
  if (!el) throw new Error(`${kind} "${name}" expected`);
  return el;
}

const ann = () => {
  const a = useStore.getState().annotations;
  if (!a) throw new Error("annotations expected");
  return a;
};
const tagId = (name: string) => ann().tags.find((x) => x.name === name)?.id ?? "";
const folderId = (name: string) => ann().folders.find((x) => x.name === name)?.id ?? "";

describe("ContextMenu", () => {
  it("keyboard: arrows (disabled items skipped), submenu → / ←, Esc", () => {
    const onClose = vi.fn();
    render(
      <ContextMenu
        x={10}
        y={10}
        label="Menu"
        onClose={onClose}
        entries={[
          { type: "item", key: "a", label: "Alpha", onSelect: vi.fn() },
          { type: "item", key: "d", label: "Disabled", disabled: true, onSelect: vi.fn() },
          { type: "submenu", key: "s", label: "Submenu", entries: [{ type: "item", key: "x", label: "Xi", onSelect: vi.fn() }] },
        ]}
      />,
    );
    const menu = screen.getByRole("menu", { name: "Menu" });
    expect(menu).toHaveFocus();
    fireEvent.keyDown(menu, { key: "ArrowDown" });
    expect(screen.getByRole("menuitem", { name: "Alpha" })).toHaveFocus();
    fireEvent.keyDown(document.activeElement as Element, { key: "ArrowDown" });
    expect(screen.getByRole("menuitem", { name: "Submenu" })).toHaveFocus();
    fireEvent.keyDown(document.activeElement as Element, { key: "ArrowRight" });
    expect(screen.getByRole("menuitem", { name: "Xi" })).toHaveFocus();
    fireEvent.keyDown(document.activeElement as Element, { key: "ArrowLeft" });
    expect(screen.queryByRole("menuitem", { name: "Xi" })).toBeNull();
    expect(screen.getByRole("menuitem", { name: "Submenu" })).toHaveFocus();
    fireEvent.keyDown(document.activeElement as Element, { key: "End" });
    fireEvent.keyDown(document.activeElement as Element, { key: "ArrowDown" });
    expect(screen.getByRole("menuitem", { name: "Alpha" })).toHaveFocus();
    expect(onClose).not.toHaveBeenCalled();
    fireEvent.keyDown(document.activeElement as Element, { key: "Escape" });
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it("activation on click, checkbox that keeps the menu open, outside click", () => {
    const onClose = vi.fn();
    const onA = vi.fn();
    const onCheck = vi.fn();
    render(
      <ContextMenu
        x={10}
        y={10}
        label="Menu"
        onClose={onClose}
        entries={[
          { type: "item", key: "c", label: "Red", checked: "mixed", keepOpen: true, swatch: "#f00", onSelect: onCheck },
          { type: "item", key: "a", label: "Alpha", onSelect: onA },
        ]}
      />,
    );
    const check = screen.getByRole("menuitemcheckbox", { name: "Red" });
    expect(check).toHaveAttribute("aria-checked", "mixed");
    fireEvent.click(check);
    expect(onCheck).toHaveBeenCalled();
    expect(onClose).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("menuitem", { name: "Alpha" }));
    expect(onA).toHaveBeenCalled();
    expect(onClose).toHaveBeenCalledTimes(1);
    fireEvent.mouseDown(document.body);
    expect(onClose).toHaveBeenCalledTimes(2);
  });

  it("captures the keyboard (no global shortcut behind it) and stays inside the window", () => {
    vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (this: HTMLElement) {
      return this.classList.contains("ctx-menu") ? new DOMRect(0, 0, 200, 300) : new DOMRect(0, 0, 0, 0);
    });
    const onWindowKey = vi.fn();
    window.addEventListener("keydown", onWindowKey);
    try {
      render(<ContextMenu x={950} y={700} label="Menu" onClose={() => {}} entries={[{ type: "item", key: "a", label: "Alpha", onSelect: () => {} }]} />);
      const menu = screen.getByRole("menu");
      fireEvent.keyDown(menu, { key: "j" });
      expect(onWindowKey).not.toHaveBeenCalled();
      // jsdom window: 1024 × 768, 4 px margin
      expect(menu.style.left).toBe("820px");
      expect(menu.style.top).toBe("464px");
    } finally {
      window.removeEventListener("keydown", onWindowKey);
    }
  });
});

describe("Multiple selection", () => {
  it("Cmd/Ctrl+click adds, Shift+click selects a range, \"N selected\" counter", async () => {
    await initStore();
    render(<MessageList />);
    fireEvent.click(rowEl(0));
    fireEvent.click(rowEl(2), { metaKey: true });
    expect(useStore.getState().selectedIds).toEqual([rowId(0), rowId(2)]);
    expect(rowEl(2)).toHaveAttribute("aria-selected", "true");
    expect(rowEl(1)).toHaveAttribute("aria-selected", "false");
    expect(screen.getByTestId("selection-count")).toHaveTextContent("2 selected");
    fireEvent.click(rowEl(4), { shiftKey: true });
    expect(useStore.getState().selectedIds).toEqual([rowId(2), rowId(3), rowId(4)]);
    expect(screen.getByTestId("selection-count")).toHaveTextContent("3 selected");
    // Ctrl+click on a selected row: removes it
    fireEvent.click(rowEl(3), { ctrlKey: true });
    expect(useStore.getState().selectedIds).toEqual([rowId(2), rowId(4)]);
  });

  it("Cmd/Ctrl+A selects everything; Esc clears the selection before closing the message", async () => {
    await renderApp();
    fireEvent.click(rowEl(1));
    await waitFor(() => expect(screen.getByTestId("message-view")).toBeInTheDocument());
    fireEvent.keyDown(window, { key: "a", metaKey: true });
    expect(useStore.getState().selectedIds).toHaveLength(useStore.getState().results.length);
    expect(screen.getByTestId("selection-count")).toHaveTextContent(`${useStore.getState().results.length} selected`);
    fireEvent.keyDown(window, { key: "Escape" });
    expect(useStore.getState().selectedIds).toEqual([rowId(1)]);
    expect(screen.queryByTestId("selection-count")).toBeNull();
    expect(screen.getByTestId("message-view")).toBeInTheDocument();
    fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => expect(screen.queryByTestId("message-view")).toBeNull());
  });

  it("Cmd/Ctrl+A in the search field keeps the native behavior", async () => {
    await renderApp();
    const input = screen.getByTestId("search-input");
    input.focus();
    fireEvent.keyDown(input, { key: "a", ctrlKey: true });
    expect(useStore.getState().selectedIds).toEqual([]);
  });
});

describe("Row context menu", () => {
  it("Tags: colored checkboxes, applying and removing on the row", async () => {
    await renderApp();
    const spy = vi.spyOn(mockApi, "setMessageTags");
    const id = rowId(0);
    fireEvent.contextMenu(rowEl(0), { clientX: 100, clientY: 100 });
    const menu = screen.getByRole("menu", { name: "Actions for 1 message" });
    fireEvent.click(within(menu).getByRole("menuitem", { name: "Tags" }));
    const opt = screen.getByRole("menuitemcheckbox", { name: "To review" });
    expect(opt).toHaveAttribute("aria-checked", "false");
    fireEvent.click(opt);
    await waitFor(() => expect(spy).toHaveBeenCalledWith(useStore.getState().activeMailboxId, [id], [tagId("To review")], []));
    await waitFor(() => expect(screen.getByRole("menuitemcheckbox", { name: "To review" })).toHaveAttribute("aria-checked", "true"));
    expect(within(rowEl(0)).getByTestId("row-tags")).toHaveAttribute("title", expect.stringContaining("To review"));
    fireEvent.click(screen.getByRole("menuitemcheckbox", { name: "To review" }));
    await waitFor(() => expect(spy).toHaveBeenLastCalledWith(useStore.getState().activeMailboxId, [id], [], [tagId("To review")]));
  });

  it("acts on the whole selection when the row belongs to it (mixed state)", async () => {
    await renderApp();
    fireEvent.click(rowEl(0));
    fireEvent.click(rowEl(1), { metaKey: true });
    await act(async () => {
      await useStore.getState().setTags([rowId(0)], [tagId("Client Atlas")], []);
    });
    fireEvent.contextMenu(rowEl(1), { clientX: 100, clientY: 100 });
    const menu = screen.getByRole("menu", { name: "Actions for 2 messages" });
    fireEvent.click(within(menu).getByRole("menuitem", { name: "Tags" }));
    expect(screen.getByRole("menuitemcheckbox", { name: "Client Atlas" })).toHaveAttribute("aria-checked", "mixed");
  });

  it("Add to folder, Remove from folder (folder: query) and copy of the sender", async () => {
    await renderApp();
    const copy = vi.spyOn(mockApi, "copyText").mockResolvedValue();
    const add = vi.spyOn(mockApi, "addToFolder");
    const id = rowId(0);
    fireEvent.contextMenu(rowEl(0), { clientX: 100, clientY: 100 });
    expect(screen.queryByRole("menuitem", { name: /Remove from/ })).toBeNull();
    fireEvent.click(screen.getByRole("menuitem", { name: "Add to folder" }));
    fireEvent.click(screen.getByRole("menuitem", { name: "Trips" }));
    await waitFor(() => expect(add).toHaveBeenCalledWith(useStore.getState().activeMailboxId, folderId("Trips"), [id]));
    await waitFor(() => expect(ann().folders.find((f) => f.name === "Trips")?.count).toBe(5));

    const sender = useStore.getState().results.find((m) => m.id === id)?.from[0]?.address;
    fireEvent.contextMenu(rowEl(0), { clientX: 100, clientY: 100 });
    fireEvent.click(screen.getByRole("menuitem", { name: "Copy sender address" }));
    await waitFor(() => expect(copy).toHaveBeenCalledWith(sender));

    await act(async () => {
      await useStore.getState().runSearch('folder:"Trips"');
    });
    expect(useStore.getState().total).toBe(5);
    fireEvent.contextMenu(rowEl(0), { clientX: 100, clientY: 100 });
    fireEvent.click(screen.getByRole("menuitem", { name: "Remove from “Trips”" }));
    await waitFor(() => expect(useStore.getState().total).toBe(4));
    expect(screen.getAllByTestId("message-row")).toHaveLength(4);
  });

  it("\"New tag…\" creates the tag and applies it to the row", async () => {
    await renderApp();
    const id = rowId(2);
    fireEvent.contextMenu(rowEl(2), { clientX: 100, clientY: 100 });
    fireEvent.click(screen.getByRole("menuitem", { name: "Tags" }));
    fireEvent.click(screen.getByRole("menuitem", { name: "New tag…" }));
    const dialog = await screen.findByTestId("name-dialog");
    expect(dialog).toHaveTextContent("It will be applied to the selected message.");
    fireEvent.change(within(dialog).getByTestId("name-input"), { target: { value: "Important to me" } });
    fireEvent.click(within(dialog).getByTestId("color-violet"));
    fireEvent.click(within(dialog).getByTestId("name-submit"));
    await waitFor(() => expect(screen.queryByTestId("name-dialog")).toBeNull());
    const tag = ann().tags.find((x) => x.name === "Important to me");
    expect(tag).toMatchObject({ color: 12, count: 1 });
    expect(useStore.getState().results.find((m) => m.id === id)?.tag_ids).toContain(tag?.id);
  });
});

describe("Tag picker", () => {
  it("shows the tag state for the selection, checks/unchecks and creates a tag", async () => {
    await initStore();
    await act(async () => {
      await useStore.getState().loadAnnotations();
    });
    const [a, b] = useStore.getState().results;
    if (!a || !b) throw new Error("messages expected");
    const atlas = tagId("Client Atlas");
    await act(async () => {
      await useStore.getState().setTags([a.id], [atlas], []);
    });
    act(() => useStore.getState().openTagPicker({ ids: [a.id, b.id], x: 20, y: 20 }));
    render(<TagPicker />);
    const picker = screen.getByTestId("tag-picker");
    const option = () => within(picker).getAllByTestId("tag-picker-option").find((o) => o.textContent?.includes("Client Atlas"));
    expect(option()).toHaveAttribute("data-state", "mixed");
    fireEvent.click(option() as HTMLElement);
    await waitFor(() => expect(option()).toHaveAttribute("data-state", "true"));
    fireEvent.click(option() as HTMLElement);
    await waitFor(() => expect(option()).toHaveAttribute("data-state", "false"));

    const input = within(picker).getByTestId("tag-picker-input");
    expect(input).toHaveFocus();
    fireEvent.change(input, { target: { value: "Reviewed" } });
    expect(within(picker).getByTestId("tag-picker-create")).toHaveTextContent("Create tag “Reviewed”");
    fireEvent.keyDown(input, { key: "Enter" });
    await waitFor(() => expect(ann().tags.some((x) => x.name === "Reviewed")).toBe(true));
    expect(ann().tags.find((x) => x.name === "Reviewed")?.count).toBe(2);
    fireEvent.keyDown(input, { key: "Escape" });
    expect(useStore.getState().tagPicker).toBeNull();
  });

  it("t shortcut: opens the picker on the selection", async () => {
    await renderApp();
    fireEvent.click(rowEl(0));
    fireEvent.keyDown(window, { key: "t" });
    expect(await screen.findByTestId("tag-picker")).toBeInTheDocument();
    expect(useStore.getState().tagPicker?.ids).toEqual([rowId(0)]);
  });
});

describe("Drag and drop (pointer events)", () => {
  it("dragging a row onto a folder: ghost, highlighted target, added, next click ignored", async () => {
    await renderApp();
    const add = vi.spyOn(mockApi, "addToFolder");
    const id = rowId(3);
    const folder = sidebarItem("folder", "Trips");
    fireEvent.pointerDown(rowEl(3), { pointerId: 1, button: 0, clientX: 300, clientY: 200 });
    expect(screen.queryByTestId("drag-ghost")).toBeNull();
    fireEvent.pointerMove(folder, { pointerId: 1, clientX: 80, clientY: 400 });
    expect(screen.getByTestId("drag-ghost")).toHaveTextContent("1 message");
    expect(folder.closest("li")).toHaveClass("is-drop-target");
    expect(sidebarItem("tag", "Client Atlas").closest("li")).toHaveClass("is-drop-candidate");
    fireEvent.pointerUp(folder, { pointerId: 1, clientX: 80, clientY: 400 });
    expect(screen.queryByTestId("drag-ghost")).toBeNull();
    await waitFor(() => expect(add).toHaveBeenCalledWith(useStore.getState().activeMailboxId, folderId("Trips"), [id]));
    await waitFor(() => expect(screen.getAllByTestId("toast").some((x) => x.textContent?.includes("1 message added to “Trips”"))).toBe(true));
    // the synthetic click that follows the release does not change the selection
    fireEvent.click(rowEl(3));
    expect(useStore.getState().selectedId).toBeNull();
    fireEvent.click(rowEl(3));
    expect(useStore.getState().selectedId).toBe(id);
  });

  it("dragging the selection onto a tag applies the tag to every message", async () => {
    await renderApp();
    const spy = vi.spyOn(mockApi, "setMessageTags");
    fireEvent.click(rowEl(0));
    fireEvent.click(rowEl(1), { metaKey: true });
    const ids = [rowId(0), rowId(1)];
    const tag = sidebarItem("tag", "To review");
    fireEvent.pointerDown(rowEl(1), { pointerId: 2, button: 0, clientX: 300, clientY: 200 });
    fireEvent.pointerMove(tag, { pointerId: 2, clientX: 60, clientY: 500 });
    expect(screen.getByTestId("drag-ghost")).toHaveTextContent("2 messages");
    fireEvent.pointerUp(tag, { pointerId: 2, clientX: 60, clientY: 500 });
    await waitFor(() => expect(spy).toHaveBeenCalledWith(useStore.getState().activeMailboxId, ids, [tagId("To review")], []));
  });

  it("Esc cancels the drag; a small move stays a click", async () => {
    await renderApp();
    const add = vi.spyOn(mockApi, "addToFolder");
    const folder = sidebarItem("folder", "Trips");
    fireEvent.pointerDown(rowEl(2), { pointerId: 3, button: 0, clientX: 300, clientY: 200 });
    fireEvent.pointerMove(folder, { pointerId: 3, clientX: 80, clientY: 400 });
    expect(screen.getByTestId("drag-ghost")).toBeInTheDocument();
    fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByTestId("drag-ghost")).toBeNull();
    fireEvent.pointerUp(folder, { pointerId: 3, clientX: 80, clientY: 400 });
    expect(add).not.toHaveBeenCalled();

    const row = rowEl(4);
    fireEvent.pointerDown(row, { pointerId: 4, button: 0, clientX: 300, clientY: 200 });
    fireEvent.pointerMove(row, { pointerId: 4, clientX: 302, clientY: 201 });
    expect(screen.queryByTestId("drag-ghost")).toBeNull();
    fireEvent.pointerUp(row, { pointerId: 4, clientX: 302, clientY: 201 });
    fireEvent.click(row);
    expect(useStore.getState().selectedId).toBe(Number(row.getAttribute("data-id")));
  });
});

describe("Copying addresses and links", () => {
  it("Copy button of a header address → clipboard + \"Address copied\" toast", async () => {
    const copy = vi.spyOn(mockApi, "copyText").mockResolvedValue();
    await initStore();
    render(<MessageView />);
    await act(async () => {
      await useStore.getState().runSearch("from:sophie cornwall has:attachment");
    });
    await act(async () => {
      await useStore.getState().openMessage(useStore.getState().results[0]?.id ?? -1);
    });
    const from = screen.getByTestId("field-from");
    fireEvent.click(within(from).getByRole("button", { name: "Copy address sophie.laurent@gmail.com" }));
    await waitFor(() => expect(copy).toHaveBeenCalledWith("sophie.laurent@gmail.com"));
    expect(useStore.getState().toasts.slice(-1)[0]).toMatchObject({ title: "Address copied", message: "sophie.laurent@gmail.com" });
    expect(screen.getByTestId("field-to")).toBeInTheDocument();
    expect(screen.getByTestId("field-date")).toBeInTheDocument();
  });

  it("plain text: mailto copies the address (link and button), http(s) opens the browser", async () => {
    const copy = vi.spyOn(mockApi, "copyText").mockResolvedValue();
    const open = vi.spyOn(mockApi, "openExternal").mockResolvedValue();
    await initStore();
    render(<MessageView />);
    await act(async () => {
      await useStore.getState().runSearch("subject:migration");
    });
    await act(async () => {
      await useStore.getState().openMessage(useStore.getState().results[0]?.id ?? -1);
    });
    const mail = screen.getByRole("link", { name: "support@devcollective.example" });
    expect(fireEvent.click(mail)).toBe(false);
    await waitFor(() => expect(copy).toHaveBeenCalledWith("support@devcollective.example"));
    fireEvent.click(screen.getByRole("button", { name: "Copy address support@devcollective.example" }));
    await waitFor(() => expect(copy).toHaveBeenCalledTimes(2));
    expect(fireEvent.click(screen.getByRole("link", { name: "https://doc.rust-lang.org/book/" }))).toBe(false);
    await waitFor(() => expect(open).toHaveBeenCalledWith("https://doc.rust-lang.org/book/"));
  });

  it("backend mailto-requested event → copy + toast", async () => {
    const copy = vi.spyOn(mockApi, "copyText").mockResolvedValue();
    let emit: ((address: string) => void) | null = null;
    vi.spyOn(mockApi, "onMailtoRequested").mockImplementation(async (cb) => {
      emit = cb;
      return () => {};
    });
    const off = await connectBackendEvents();
    act(() => emit?.("contact@example.org"));
    await waitFor(() => expect(copy).toHaveBeenCalledWith("contact@example.org"));
    expect(useStore.getState().toasts.slice(-1)[0]?.title).toBe("Address copied");
    off();
  });

  it("reading pane: tag and folder chips, \"+\" opens the picker, × removes the tag", async () => {
    await renderApp();
    await act(async () => {
      await useStore.getState().runSearch("subject:cornwall");
    });
    const id = useStore.getState().results.find((m) => m.tag_ids.length === 0)?.id ?? -1;
    await act(async () => {
      await useStore.getState().setTags([id], [tagId("Client Atlas")], []);
      await useStore.getState().openMessage(id);
    });
    const view = screen.getByTestId("message-view");
    expect(within(view).getAllByTestId("reader-tag").map((x) => x.textContent)).toEqual(["Client Atlas"]);
    expect(within(view).getAllByTestId("reader-folder").map((x) => x.textContent)).toEqual(["Trips"]);
    fireEvent.click(within(view).getByTestId("reader-add-tag"));
    expect(await screen.findByTestId("tag-picker")).toBeInTheDocument();
    fireEvent.keyDown(screen.getByTestId("tag-picker-input"), { key: "Escape" });
    fireEvent.click(within(view).getByRole("button", { name: "Remove tag Client Atlas" }));
    await waitFor(() => expect(within(view).queryAllByTestId("reader-tag")).toHaveLength(0));
    fireEvent.click(within(view).getByTestId("reader-folder"));
    await waitFor(() => expect(useStore.getState().activeQuery).toBe('folder:"Trips"'));
  });
});

describe("Sidebar: folders and tags", () => {
  it("sections with counters, language-aware sorting, Opened label hidden, stable data-testid", async () => {
    await renderApp();
    const folders = screen.getByTestId("sidebar-folders");
    expect(within(folders).getByRole("heading", { name: "Folders" })).toBeInTheDocument();
    expect(sidebarItem("folder", "Trips")).toHaveTextContent("Trips4");
    expect(screen.getAllByTestId("sidebar-tag").map((x) => x.getAttribute("data-name"))).toEqual(["Client Atlas", "To review"]);
    expect(sidebarItem("tag", "Client Atlas")).toHaveTextContent("7");
    const labels = screen.getAllByTestId("sidebar-label").map((x) => x.getAttribute("data-label"));
    expect(labels).toContain("Invoices");
    expect(labels).not.toContain("Opened");
  });

  it("clicking a tag or a folder → tag:\"…\" / folder:\"…\" query", async () => {
    await renderApp();
    fireEvent.click(sidebarItem("tag", "Client Atlas"));
    await waitFor(() => expect(useStore.getState().activeQuery).toBe('tag:"Client Atlas"'));
    await waitFor(() => expect(screen.getByTestId("result-count")).toHaveTextContent("7 results"));
    expect(sidebarItem("tag", "Client Atlas")).toHaveAttribute("aria-pressed", "true");
    fireEvent.click(sidebarItem("folder", "Trips"));
    await waitFor(() => expect(screen.getByTestId("result-count")).toHaveTextContent("4 results"));
    expect(sidebarItem("folder", "Trips")).toHaveAttribute("aria-pressed", "true");
  });

  it("tags and folders: plain click selects one item, Cmd/Ctrl/Shift+click combines (AND)", async () => {
    await renderApp();
    fireEvent.click(sidebarItem("tag", "Client Atlas"));
    await waitFor(() => expect(useStore.getState().activeQuery).toBe('tag:"Client Atlas"'));
    fireEvent.click(sidebarItem("folder", "Trips"), { metaKey: true });
    await waitFor(() => expect(useStore.getState().activeQuery).toBe('tag:"Client Atlas" folder:"Trips"'));
    expect(sidebarItem("tag", "Client Atlas")).toHaveAttribute("aria-pressed", "true");
    expect(sidebarItem("folder", "Trips")).toHaveAttribute("aria-pressed", "true");
    fireEvent.click(sidebarItem("tag", "To review"), { shiftKey: true });
    await waitFor(() => expect(useStore.getState().activeQuery).toBe('tag:"Client Atlas" folder:"Trips" tag:"To review"'));
    fireEvent.click(sidebarItem("tag", "Client Atlas"), { ctrlKey: true });
    await waitFor(() => expect(useStore.getState().activeQuery).toBe('folder:"Trips" tag:"To review"'));
    expect(sidebarItem("tag", "Client Atlas")).toHaveAttribute("aria-pressed", "false");
    // plain click: only that folder, then a second plain click clears the query
    fireEvent.click(sidebarItem("folder", "Trips"));
    await waitFor(() => expect(useStore.getState().activeQuery).toBe('folder:"Trips"'));
    expect(sidebarItem("tag", "To review")).toHaveAttribute("aria-pressed", "false");
    fireEvent.click(sidebarItem("folder", "Trips"));
    await waitFor(() => expect(useStore.getState().activeQuery).toBe(""));
    expect(sidebarItem("folder", "Trips")).toHaveAttribute("aria-pressed", "false");
    // keyboard with a modifier combines
    fireEvent.keyDown(sidebarItem("tag", "To review"), { key: " ", metaKey: true });
    await waitFor(() => expect(useStore.getState().activeQuery).toBe('tag:"To review"'));
  });

  it("in-place tag creation (color grid) and duplicate error", async () => {
    await renderApp();
    fireEvent.click(screen.getByTestId("new-tag"));
    const input = screen.getByTestId("tag-name-input");
    expect(input).toHaveFocus();
    expect(within(screen.getByTestId("tag-form")).getAllByRole("radio")).toHaveLength(16);
    fireEvent.change(input, { target: { value: "client atlas" } });
    fireEvent.submit(screen.getByTestId("tag-form"));
    expect(await screen.findByRole("alert")).toHaveTextContent("A tag named “client atlas” already exists");
    fireEvent.change(input, { target: { value: "Personal" } });
    fireEvent.click(screen.getByTestId("color-green"));
    fireEvent.submit(screen.getByTestId("tag-form"));
    await waitFor(() => expect(screen.queryByTestId("tag-form")).toBeNull());
    expect(ann().tags.find((x) => x.name === "Personal")?.color).toBe(5);
    expect(sidebarItem("tag", "Personal")).toBeInTheDocument();
    // Esc cancels a creation
    fireEvent.click(screen.getByTestId("new-tag"));
    fireEvent.keyDown(screen.getByTestId("tag-name-input"), { key: "Escape" });
    expect(screen.queryByTestId("tag-form")).toBeNull();
  });

  it("renaming a folder (right click) updates the current query that mentions it", async () => {
    await renderApp();
    fireEvent.click(sidebarItem("folder", "Trips"));
    await waitFor(() => expect(useStore.getState().activeQuery).toBe('folder:"Trips"'));
    fireEvent.contextMenu(sidebarItem("folder", "Trips"), { clientX: 40, clientY: 300 });
    fireEvent.click(screen.getByRole("menuitem", { name: "Rename" }));
    const input = screen.getByTestId("folder-name-input");
    expect(input).toHaveValue("Trips");
    fireEvent.change(input, { target: { value: "Holidays" } });
    fireEvent.submit(screen.getByTestId("folder-form"));
    await waitFor(() => expect(sidebarItem("folder", "Holidays")).toBeInTheDocument());
    await waitFor(() => expect(useStore.getState().activeQuery).toBe('folder:"Holidays"'));
    expect(useStore.getState().total).toBe(4);
  });

  it("changing a tag color, re-running the original search of a folder", async () => {
    await renderApp();
    const update = vi.spyOn(mockApi, "updateTag");
    fireEvent.contextMenu(sidebarItem("tag", "Client Atlas"), { clientX: 40, clientY: 400 });
    fireEvent.click(screen.getByRole("menuitem", { name: "Change color" }));
    expect(screen.getByRole("menuitemcheckbox", { name: "Indigo" })).toHaveAttribute("aria-checked", "true");
    fireEvent.click(screen.getByRole("menuitemcheckbox", { name: "Green" }));
    await waitFor(() => expect(update).toHaveBeenCalledWith(useStore.getState().activeMailboxId, tagId("Client Atlas"), { color: 5 }));
    fireEvent.contextMenu(sidebarItem("folder", "Trips"), { clientX: 40, clientY: 300 });
    fireEvent.click(screen.getByRole("menuitem", { name: "Run the original search again" }));
    await waitFor(() => expect(useStore.getState().activeQuery).toBe("subject:cornwall"));
  });

  it("renaming a tag: \"Run the original search again\" uses the rewritten saved query", async () => {
    const [mb] = await mockApi.listMailboxes();
    if (!mb) throw new Error("mailbox expected");
    await mockApi.createFolder(mb.id, "Atlas follow-up", '-tag:"client atlas" subject:cornwall');
    await renderApp();
    fireEvent.contextMenu(sidebarItem("tag", "Client Atlas"), { clientX: 40, clientY: 400 });
    fireEvent.click(screen.getByRole("menuitem", { name: "Rename" }));
    fireEvent.change(screen.getByTestId("tag-name-input"), { target: { value: "Atlas Inc" } });
    fireEvent.submit(screen.getByTestId("tag-form"));
    await waitFor(() => expect(sidebarItem("tag", "Atlas Inc")).toBeInTheDocument());
    expect(ann().folders.find((f) => f.name === "Atlas follow-up")?.query).toBe('-tag:"Atlas Inc" subject:cornwall');
    fireEvent.contextMenu(sidebarItem("folder", "Atlas follow-up"), { clientX: 40, clientY: 300 });
    fireEvent.click(screen.getByRole("menuitem", { name: "Run the original search again" }));
    await waitFor(() => expect(useStore.getState().activeQuery).toBe('-tag:"Atlas Inc" subject:cornwall'));
    await waitFor(() => expect(useStore.getState().searchStatus).toBe("ready"));
    // the new name is known: no "Unknown tag" warning
    expect(useStore.getState().warnings).toEqual([]);
  });

  it("deleting a tag asks for confirmation and removes it from the messages", async () => {
    await renderApp();
    const id = tagId("Client Atlas");
    fireEvent.contextMenu(sidebarItem("tag", "Client Atlas"), { clientX: 40, clientY: 400 });
    fireEvent.click(screen.getByRole("menuitem", { name: "Delete…" }));
    const dialog = screen.getByTestId("confirm-dialog");
    expect(dialog).toHaveTextContent("Delete tag “Client Atlas”?");
    expect(dialog).toHaveTextContent("It will be removed from 7 messages.");
    fireEvent.click(within(dialog).getByTestId("confirm-delete"));
    await waitFor(() => expect(screen.queryByTestId("confirm-dialog")).toBeNull());
    expect(screen.getAllByTestId("sidebar-tag").map((x) => x.getAttribute("data-name"))).toEqual(["To review"]);
    expect(useStore.getState().results.some((m) => m.tag_ids.includes(id))).toBe(false);
  });
});

describe("Saving a search to a folder", () => {
  it("absent without a query; \"New folder…\" suggests the query as name and adds all the results", async () => {
    await renderApp();
    expect(screen.queryByTestId("save-to-folder")).toBeNull();
    await act(async () => {
      await useStore.getState().runSearch("has:attachment");
    });
    const total = useStore.getState().total;
    fireEvent.click(screen.getByTestId("save-to-folder"));
    fireEvent.click(screen.getByRole("menuitem", { name: "New folder…" }));
    const dialog = await screen.findByTestId("name-dialog");
    expect(within(dialog).getByTestId("name-input")).toHaveValue("has:attachment");
    expect(dialog).toHaveTextContent(`All ${total} results of “has:attachment” will be added to it.`);
    fireEvent.change(within(dialog).getByTestId("name-input"), { target: { value: "With attachments" } });
    fireEvent.click(within(dialog).getByTestId("name-submit"));
    await waitFor(() => expect(ann().folders.find((f) => f.name === "With attachments")).toMatchObject({ count: total, query: "has:attachment" }));
    expect(useStore.getState().results.every((m) => m.folder_ids.includes(folderId("With attachments")))).toBe(true);
  });

  it("existing folder → add_search_to_folder with the current query", async () => {
    await renderApp();
    const spy = vi.spyOn(mockApi, "addSearchToFolder");
    await act(async () => {
      await useStore.getState().runSearch("from:liam");
    });
    fireEvent.click(screen.getByTestId("save-to-folder"));
    fireEvent.click(screen.getByRole("menuitem", { name: "Trips" }));
    await waitFor(() => expect(spy).toHaveBeenCalledWith(useStore.getState().activeMailboxId, folderId("Trips"), "from:liam"));
    await waitFor(() => expect(screen.getAllByTestId("toast").some((x) => x.textContent?.includes("saved to “Trips”"))).toBe(true));
  });
});

describe("Sidebar: progress", () => {
  const progress = (phase: string, read: number): IndexingProgress => ({
    mailbox_id: "",
    phase: phase as IndexingProgress["phase"],
    bytes_read: read,
    total_bytes: 100,
    messages: 10,
    errors: 0,
    elapsed_ms: 1,
    message: null,
  });

  it("ready mailbox being reindexed: progress shown, still searchable", async () => {
    await renderApp();
    const mb = useStore.getState().mailboxes[0] as MailboxInfo;
    act(() => useStore.getState().applyProgress({ ...progress("indexing", 50), mailbox_id: mb.id }));
    const item = screen.getByTestId("sidebar-mailbox");
    expect(item).toHaveAttribute("data-status", "ready");
    expect(item).toHaveTextContent("Reindexing… 50%");
    expect(within(item).getByRole("progressbar")).toHaveAttribute("aria-valuenow", "50");
    expect(screen.getByTestId("message-list")).toBeInTheDocument();
  });

  it("\"queued\" phase: \"Queued\"", async () => {
    await renderApp();
    const mb = useStore.getState().mailboxes[0] as MailboxInfo;
    act(() => useStore.setState({ mailboxes: [{ ...mb, status: "indexing", progress: { ...progress("queued", 0), mailbox_id: mb.id } }] }));
    expect(screen.getByTestId("mailbox-queued")).toHaveTextContent("Queued");
  });

  it("the mock reindexes a ready mailbox without making it unavailable", async () => {
    vi.useFakeTimers();
    try {
      const [mb] = await mockApi.listMailboxes();
      const info = await mockApi.reindexMailbox(mb?.id ?? "");
      expect(info.status).toBe("ready");
      expect(info.progress).not.toBeNull();
      expect((await mockApi.search(info.id, "", 0, 5)).total).toBe(45);
      await vi.advanceTimersByTimeAsync(3500);
      const [after] = await mockApi.listMailboxes();
      expect(after?.status).toBe("ready");
      expect(after?.progress).toBeNull();
    } finally {
      vi.useRealTimers();
    }
  });
});

describe("Help", () => {
  it("lists the tag: and folder: operators", async () => {
    await renderApp();
    fireEvent.click(screen.getByTestId("help-button"));
    const table = within(screen.getByTestId("help-dialog")).getByRole("table");
    expect(table).toHaveTextContent('tag:"Client Atlas"');
    expect(table).toHaveTextContent("folder:Trips");
  });
});

describe("v0.2 review: dialogs, menus and errors", () => {
  it("\"New folder…\" from a sidebar tag suggests a name accepted as is", async () => {
    await renderApp();
    fireEvent.click(sidebarItem("tag", "To review"));
    await waitFor(() => expect(useStore.getState().activeQuery).toBe('tag:"To review"'));
    await waitFor(() => expect(screen.getByTestId("save-to-folder")).toBeInTheDocument());
    const total = useStore.getState().total;
    fireEvent.click(screen.getByTestId("save-to-folder"));
    fireEvent.click(screen.getByRole("menuitem", { name: "New folder…" }));
    const dialog = await screen.findByTestId("name-dialog");
    expect(within(dialog).getByTestId("name-input")).toHaveValue("To review");
    fireEvent.click(within(dialog).getByTestId("name-submit"));
    await waitFor(() => expect(screen.queryByTestId("name-dialog")).toBeNull());
    expect(ann().folders.find((f) => f.name === "To review")).toMatchObject({ count: total, query: 'tag:"To review"' });
  });

  it("validation errors translated in the French interface", async () => {
    setLang("fr");
    await renderApp();
    fireEvent.click(screen.getByTestId("new-tag"));
    fireEvent.change(screen.getByTestId("tag-name-input"), { target: { value: "client atlas" } });
    fireEvent.submit(screen.getByTestId("tag-form"));
    expect(await screen.findByRole("alert")).toHaveTextContent("Un tag nommé « client atlas » existe déjà");
    fireEvent.change(screen.getByTestId("tag-name-input"), { target: { value: 'a"b' } });
    fireEvent.submit(screen.getByTestId("tag-form"));
    await waitFor(() => expect(screen.getByRole("alert")).toHaveTextContent("Le nom ne peut pas contenir de guillemets"));
  });

  it("modal dialog: Tab cycles inside the dialog, Esc closes it even if the focus left it", async () => {
    await renderApp();
    act(() => useStore.getState().openDialog({ kind: "new-tag", ids: [] }));
    const dialog = await screen.findByTestId("name-dialog");
    const input = within(dialog).getByTestId("name-input");
    expect(input).toHaveFocus();
    fireEvent.change(input, { target: { value: "X" } });
    const submit = within(dialog).getByTestId("name-submit");
    submit.focus();
    fireEvent.keyDown(submit, { key: "Tab" });
    expect(input).toHaveFocus();
    fireEvent.keyDown(input, { key: "Tab", shiftKey: true });
    expect(submit).toHaveFocus();
    // focus lost (click on a non-focusable area): Tab comes back into the dialog
    (document.activeElement as HTMLElement).blur();
    fireEvent.keyDown(document.body, { key: "Tab" });
    expect(dialog.contains(document.activeElement)).toBe(true);
    // no global shortcut behind the modal, Esc closes it
    (document.activeElement as HTMLElement).blur();
    const before = useStore.getState().selectedId;
    fireEvent.keyDown(document.body, { key: "j" });
    expect(useStore.getState().selectedId).toBe(before);
    fireEvent.keyDown(document.body, { key: "Escape" });
    await waitFor(() => expect(screen.queryByTestId("name-dialog")).toBeNull());
  });

  it("creation succeeded but assignment failed: a retry only assigns", async () => {
    await renderApp();
    const create = vi.spyOn(mockApi, "createTag");
    const assign = vi
      .spyOn(mockApi, "setMessageTags")
      .mockRejectedValueOnce({
        kind: "index",
        message: 'mailbox "Archive" is not ready (stale)',
        code: "mailbox_not_ready",
        params: { name: "Archive", status: "stale" },
      });
    const id = rowId(0);
    act(() => useStore.getState().openDialog({ kind: "new-tag", ids: [id] }));
    const dialog = await screen.findByTestId("name-dialog");
    fireEvent.change(within(dialog).getByTestId("name-input"), { target: { value: "Follow up" } });
    fireEvent.click(within(dialog).getByTestId("name-submit"));
    expect(await within(dialog).findByRole("alert")).toHaveTextContent(
      "“Follow up” was created but could not be applied: The mailbox “Archive” is not ready",
    );
    expect(within(dialog).getByTestId("name-input")).toHaveAttribute("readonly");
    expect(within(dialog).getByTestId("name-submit")).toHaveTextContent("Retry");
    fireEvent.click(within(dialog).getByTestId("name-submit"));
    await waitFor(() => expect(screen.queryByTestId("name-dialog")).toBeNull());
    expect(create).toHaveBeenCalledTimes(1);
    expect(assign).toHaveBeenCalledTimes(2);
    expect(useStore.getState().results.find((m) => m.id === id)?.tag_ids).toContain(tagId("Follow up"));
  });

  it("row context menu from the keyboard: Shift+F10, Menu key, contextmenu on the list", async () => {
    await renderApp();
    const list = screen.getByTestId("message-list");
    list.focus();
    fireEvent.keyDown(list, { key: "j" });
    await waitFor(() => expect(useStore.getState().detailStatus).toBe("ready"));
    const id = useStore.getState().selectedId;
    expect(id).not.toBeNull();
    fireEvent.keyDown(list, { key: "F10", shiftKey: true });
    const menu = screen.getByRole("menu", { name: "Actions for 1 message" });
    expect(menu.contains(document.activeElement)).toBe(true);
    fireEvent.keyDown(menu, { key: "Escape" });
    expect(screen.queryByTestId("context-menu")).toBeNull();
    expect(list).toHaveFocus();
    fireEvent.keyDown(list, { key: "ContextMenu" });
    expect(screen.getByTestId("context-menu")).toBeInTheDocument();
    fireEvent.keyDown(screen.getByRole("menu"), { key: "Escape" });
    // native keyboard contextmenu (target = the focused list): row menu, native menu prevented
    const ev = new MouseEvent("contextmenu", { bubbles: true, cancelable: true });
    act(() => {
      list.dispatchEvent(ev);
    });
    expect(ev.defaultPrevented).toBe(true);
    fireEvent.click(within(screen.getByRole("menu")).getByRole("menuitem", { name: "Add to folder" }));
    fireEvent.click(screen.getByRole("menuitem", { name: "Trips" }));
    await waitFor(() => expect(useStore.getState().results.find((m) => m.id === id)?.folder_ids).toContain(folderId("Trips")));
    // the tag picker (t) also returns the focus to the list
    list.focus();
    fireEvent.keyDown(list, { key: "t" });
    expect(screen.getByTestId("tag-picker-input")).toHaveFocus();
    fireEvent.keyDown(screen.getByTestId("tag-picker-input"), { key: "Escape" });
    expect(screen.queryByTestId("tag-picker")).toBeNull();
    expect(list).toHaveFocus();
  });

  it("menus and the tag picker close when scrolling behind them", async () => {
    await renderApp();
    fireEvent.contextMenu(rowEl(0), { clientX: 100, clientY: 100 });
    const menu = screen.getByTestId("context-menu");
    fireEvent.wheel(within(menu).getAllByRole("menuitem")[0] as HTMLElement);
    expect(screen.getByTestId("context-menu")).toBeInTheDocument();
    fireEvent.wheel(screen.getByTestId("message-list"));
    expect(screen.queryByTestId("context-menu")).toBeNull();
    act(() => useStore.getState().openTagPicker({ ids: [rowId(0)], x: 100, y: 100 }));
    fireEvent.wheel(screen.getByTestId("tag-picker-input"));
    expect(screen.getByTestId("tag-picker")).toBeInTheDocument();
    fireEvent.wheel(screen.getByTestId("message-list"));
    expect(screen.queryByTestId("tag-picker")).toBeNull();
  });
});

describe("Stale mailbox: actual reason shown", () => {
  it("index format, incomplete indexing, unreadable index, file changed", async () => {
    await initStore();
    const base = useStore.getState().mailboxes[0] as MailboxInfo;
    const cases: Array<[StatusReason, string, RegExp, string]> = [
      ["old_format", "Index format outdated", /earlier version/, "Index needs rebuilding"],
      ["incomplete", "Indexing incomplete", /did not finish/, "Index needs rebuilding"],
      ["unreadable_index", "Index unreadable", /cannot be read/, "Index needs rebuilding"],
      ["modified", "File modified since indexing", /The file has changed/, "File changed"],
    ];
    for (const [reason, message, panel, badge] of cases) {
      const mb: MailboxInfo = { ...base, status: "stale", status_reason: reason, status_message: message };
      const view = render(<MailboxState mailbox={mb} />);
      expect(screen.getByTestId("mailbox-state")).toHaveTextContent(panel);
      view.unmount();
      act(() => useStore.setState({ mailboxes: [mb] }));
      const side = render(<Sidebar />);
      expect(screen.getByText(badge)).toBeInTheDocument();
      side.unmount();
    }
  });
});
