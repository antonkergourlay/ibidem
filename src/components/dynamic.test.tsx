// Components: dynamic folders (sidebar row, menus, dialogs, refused drop) and export (v0.7).

import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "../App";
import { MOCK_EXPORT_DIR, mockApi, resetMock } from "../api/mock";
import { setLang } from "../i18n";
import { resetStore, useStore } from "../store";

beforeEach(() => {
  setLang("en");
  resetMock();
  resetStore();
});
afterEach(() => vi.restoreAllMocks());

async function renderApp() {
  render(<App />);
  await waitFor(() => expect(screen.getAllByTestId("message-row").length).toBeGreaterThan(5));
  await screen.findAllByTestId("sidebar-folder");
}

function folderItem(name: string): HTMLElement {
  const el = screen.getAllByTestId("sidebar-folder").find((x) => x.getAttribute("data-name") === name);
  if (!el) throw new Error(`folder "${name}" expected`);
  return el;
}

function rowEl(index: number): HTMLElement {
  const row = screen.getAllByTestId("message-row")[index];
  if (!row) throw new Error(`row ${index} expected`);
  return row;
}

async function createDynamic(name: string, query: string) {
  await act(async () => {
    await useStore.getState().createDynamicFolder(name, query);
  });
}

const toastTexts = () => screen.queryAllByTestId("toast").map((x) => x.textContent ?? "");

describe("Sidebar: dynamic folders", () => {
  it("distinct kind, count and refresh button; static folders have none", async () => {
    await renderApp();
    await createDynamic("Invoices", "label:Invoices");
    const item = folderItem("Invoices");
    expect(item).toHaveAttribute("data-kind", "dynamic");
    expect(within(item).getByTestId("folder-count")).toHaveTextContent("5");
    expect(item.getAttribute("title")).toContain("Dynamic folder: label:Invoices");
    const row = item.closest("li");
    if (!row) throw new Error("row expected");
    expect(within(row).getByTestId("folder-refresh")).toHaveAccessibleName("Refresh Invoices");
    expect(folderItem("Trips")).toHaveAttribute("data-kind", "static");
    expect(within(folderItem("Trips").closest("li") as HTMLElement).queryByTestId("folder-refresh")).toBeNull();
  });

  it("the refresh button runs the query again and reports the count", async () => {
    await renderApp();
    await createDynamic("Invoices", "label:Invoices");
    const spy = vi.spyOn(mockApi, "refreshDynamicFolder");
    const row = folderItem("Invoices").closest("li") as HTMLElement;
    fireEvent.click(within(row).getByTestId("folder-refresh"));
    await waitFor(() => expect(spy).toHaveBeenCalledTimes(1));
    await waitFor(() => expect(toastTexts().some((x) => x.includes("“Invoices” refreshed: 5 messages"))).toBe(true));
  });

  it("a failed refresh shows a warning with the translated reason", async () => {
    await renderApp();
    await createDynamic("Invoices", "label:Invoices");
    const folder = useStore.getState().annotations?.folders.find((f) => f.name === "Invoices");
    if (!folder) throw new Error("folder expected");
    act(() => {
      const cur = useStore.getState().annotations;
      if (!cur) return;
      useStore.setState({
        annotations: {
          ...cur,
          folders: cur.folders.map((f) =>
            f.id === folder.id
              ? { ...f, refresh_error: { code: "folder_cap", params: { count: "600000", max: "500000" }, message: "Too many results" } }
              : f,
          ),
        },
      });
    });
    const warning = within(folderItem("Invoices")).getByTestId("folder-warning");
    expect(warning.getAttribute("title")).toBe("The last refresh failed: Too many results (600,000) for a folder (max 500,000)");
  });

  it("a stale folder shows the out-of-date warning once no sync is running", async () => {
    await renderApp();
    await createDynamic("Invoices", "label:Invoices");
    act(() => {
      const cur = useStore.getState().annotations;
      if (!cur) return;
      useStore.setState({ foldersSyncing: false, annotations: { ...cur, folders: cur.folders.map((f) => (f.name === "Invoices" ? { ...f, stale: true } : f)) } });
    });
    expect(within(folderItem("Invoices")).getByTestId("folder-warning").getAttribute("title")).toMatch(/may be out of date/);
    act(() => useStore.setState({ foldersSyncing: true }));
    expect(within(folderItem("Invoices")).queryByTestId("folder-warning")).toBeNull();
  });

  it("context menu: Refresh, Edit query, Rename, exports and Delete; Edit query counts live and saves", async () => {
    await renderApp();
    await createDynamic("Invoices", "label:Invoices");
    fireEvent.contextMenu(folderItem("Invoices"));
    const menu = screen.getByTestId("context-menu");
    expect(within(menu).getAllByRole("menuitem").map((x) => x.textContent)).toEqual([
      "Refresh",
      "Edit query…",
      "Rename",
      "Export as .mbox…",
      "Export as a zip of .eml…",
      "Delete…",
    ]);
    fireEvent.click(within(menu).getByTestId("menu-edit-query"));
    const dialog = await screen.findByTestId("query-dialog");
    const input = within(dialog).getByTestId("query-input");
    expect(input).toHaveValue("label:Invoices");
    expect(input).toHaveFocus();
    await waitFor(() => expect(within(dialog).getByTestId("query-count")).toHaveTextContent("5 messages match now."));
    fireEvent.change(input, { target: { value: "label:Invoices folder:Nope" } });
    await waitFor(() => expect(within(dialog).getByTestId("query-count")).toHaveTextContent("0 messages match now."));
    expect(within(dialog).getByTestId("query-warnings")).toHaveTextContent("Unknown folder: “Nope”");
    // a self reference is shown in place of the count, before saving
    fireEvent.change(input, { target: { value: 'folder:"invoices" OR from:sophie' } });
    await waitFor(() =>
      expect(within(dialog).getByTestId("query-count")).toHaveTextContent("The query of “Invoices” cannot refer to the folder itself."),
    );
    expect(within(dialog).getByTestId("query-save")).toBeDisabled();
    fireEvent.change(input, { target: { value: "label:Invoices has:attachment" } });
    fireEvent.click(within(dialog).getByTestId("query-save"));
    await waitFor(() => expect(screen.queryByTestId("query-dialog")).toBeNull());
    const folder = useStore.getState().annotations?.folders.find((f) => f.name === "Invoices");
    expect(folder?.query).toBe("label:Invoices has:attachment");
  });

  it("a static folder offers the exports but no Refresh or Edit query", async () => {
    await renderApp();
    fireEvent.contextMenu(folderItem("Trips"));
    const menu = screen.getByTestId("context-menu");
    expect(within(menu).queryByTestId("menu-refresh")).toBeNull();
    expect(within(menu).queryByTestId("menu-edit-query")).toBeNull();
    expect(within(menu).getByTestId("menu-folder-export-mbox")).toBeInTheDocument();
  });

  it("dropping messages on a dynamic folder is refused with a hint", async () => {
    await renderApp();
    await createDynamic("Invoices", "label:Invoices");
    const add = vi.spyOn(mockApi, "addToFolder");
    const folder = folderItem("Invoices");
    fireEvent.pointerDown(rowEl(3), { pointerId: 1, button: 0, clientX: 300, clientY: 200 });
    fireEvent.pointerMove(folder, { pointerId: 1, clientX: 80, clientY: 400 });
    expect(folder.closest("li")).toHaveClass("is-drop-refused");
    expect(folderItem("Trips").closest("li")).toHaveClass("is-drop-candidate");
    fireEvent.pointerUp(folder, { pointerId: 1, clientX: 80, clientY: 400 });
    await waitFor(() => expect(toastTexts().some((x) => x.includes("“Invoices” is a dynamic folder: edit its query"))).toBe(true));
    expect(add).not.toHaveBeenCalled();
  });

  it("the row menu shows dynamic folders disabled with a hint; no Remove inside a dynamic folder", async () => {
    await renderApp();
    await createDynamic("Invoices", "label:Invoices");
    await act(async () => {
      await useStore.getState().runSearch('folder:"Invoices"');
    });
    const add = vi.spyOn(mockApi, "addToFolder");
    fireEvent.contextMenu(rowEl(0));
    const menu = screen.getByTestId("context-menu");
    expect(within(menu).queryByTestId("menu-remove-folder")).toBeNull();
    fireEvent.click(within(menu).getByTestId("menu-folders"));
    const options = within(menu).getAllByTestId("menu-folder-option");
    expect(options.map((x) => x.textContent)).toEqual(["InvoicesDynamic folder: edit its query instead", "Trips"]);
    expect(options[0]).toBeDisabled();
    expect(options[1]).toBeEnabled();
    fireEvent.click(options[0] as HTMLElement);
    expect(add).not.toHaveBeenCalled();
  });
});

describe("Saving a search as a dynamic folder", () => {
  it("from the Save to folder menu: dynamic kind selected, query and live count, then created", async () => {
    await renderApp();
    await act(async () => {
      await useStore.getState().runSearch("label:Invoices");
    });
    fireEvent.click(screen.getByTestId("save-to-folder"));
    fireEvent.click(screen.getByTestId("save-dynamic-folder"));
    const dialog = await screen.findByTestId("name-dialog");
    expect(within(dialog).getByTestId("folder-kind-dynamic")).toBeChecked();
    expect(within(dialog).getByTestId("query-input")).toHaveValue("label:Invoices");
    await waitFor(() => expect(within(dialog).getByTestId("query-count")).toHaveTextContent("5 messages match now."));
    fireEvent.change(within(dialog).getByTestId("name-input"), { target: { value: "Bills" } });
    fireEvent.click(within(dialog).getByTestId("name-submit"));
    await waitFor(() => expect(screen.queryByTestId("name-dialog")).toBeNull());
    expect(useStore.getState().annotations?.folders.find((f) => f.name === "Bills")).toMatchObject({ kind: "dynamic", count: 5 });
    expect(toastTexts().some((x) => x.includes("Dynamic folder “Bills” created with 5 messages"))).toBe(true);
  });

  it("New folder… keeps the static kind by default and can switch to dynamic", async () => {
    await renderApp();
    await act(async () => {
      await useStore.getState().runSearch("label:Invoices");
    });
    fireEvent.click(screen.getByTestId("save-to-folder"));
    fireEvent.click(screen.getByTestId("save-folder-new"));
    const dialog = await screen.findByTestId("name-dialog");
    expect(within(dialog).getByTestId("folder-kind-static")).toBeChecked();
    expect(within(dialog).queryByTestId("query-input")).toBeNull();
    fireEvent.click(within(dialog).getByTestId("folder-kind-dynamic"));
    expect(within(dialog).getByTestId("query-input")).toHaveValue("label:Invoices");
    fireEvent.change(within(dialog).getByTestId("query-input"), { target: { value: "  " } });
    expect(within(dialog).getByTestId("name-submit")).toBeDisabled();
  });

  it("the sidebar New folder button offers both kinds, without a search", async () => {
    await renderApp();
    fireEvent.click(screen.getByTestId("new-folder"));
    const dialog = await screen.findByTestId("name-dialog");
    expect(within(dialog).getByTestId("folder-kind-static")).toBeChecked();
    fireEvent.click(within(dialog).getByTestId("folder-kind-dynamic"));
    const query = within(dialog).getByTestId("query-input");
    expect(query).toHaveAttribute("maxlength", "2000");
    fireEvent.change(within(dialog).getByTestId("name-input"), { target: { value: "To review" } });
    fireEvent.change(query, { target: { value: 'from:sophie OR folder:"To review"' } });
    await waitFor(() =>
      expect(within(dialog).getByTestId("query-count")).toHaveTextContent("The query of “To review” cannot refer to the folder itself."),
    );
    expect(within(dialog).getByTestId("name-submit")).toBeDisabled();
    fireEvent.change(query, { target: { value: "label:Invoices" } });
    await waitFor(() => expect(within(dialog).getByTestId("query-count")).toHaveTextContent("5 messages match now."));
    fireEvent.click(within(dialog).getByTestId("name-submit"));
    await waitFor(() => expect(screen.queryByTestId("name-dialog")).toBeNull());
    expect(folderItem("To review")).toHaveAttribute("data-kind", "dynamic");
  });

  it("the sidebar New folder button creates a static folder by default", async () => {
    await renderApp();
    fireEvent.click(screen.getByTestId("new-folder"));
    const dialog = await screen.findByTestId("name-dialog");
    fireEvent.change(within(dialog).getByTestId("name-input"), { target: { value: "Later" } });
    fireEvent.click(within(dialog).getByTestId("name-submit"));
    await waitFor(() => expect(screen.queryByTestId("name-dialog")).toBeNull());
    expect(folderItem("Later")).toHaveAttribute("data-kind", "static");
  });

  it("a folder created for selected messages offers no kind", async () => {
    await renderApp();
    act(() => useStore.getState().openDialog({ kind: "new-folder", ids: [1], query: null, fromSearch: false, name: "" }));
    const dialog = await screen.findByTestId("name-dialog");
    expect(within(dialog).queryByTestId("folder-kind-dynamic")).toBeNull();
  });
});

describe("Export", () => {
  it("folder menu: Export as a zip of .eml writes through the dialog and shows the path with a reveal action", async () => {
    await renderApp();
    const write = vi.spyOn(mockApi, "exportMessagesToFile");
    const reveal = vi.spyOn(mockApi, "revealExportedFile");
    fireEvent.contextMenu(folderItem("Trips"));
    fireEvent.click(screen.getByTestId("menu-folder-export-eml-zip"));
    await screen.findByTestId("export-busy");
    const path = `${MOCK_EXPORT_DIR}/Trips.zip`;
    await waitFor(() => expect(toastTexts().some((x) => x.includes("4 messages exported") && x.includes(`Saved to ${path}`))).toBe(true));
    expect(screen.queryByTestId("export-busy")).toBeNull();
    const folderId = useStore.getState().annotations?.folders.find((f) => f.name === "Trips")?.id;
    expect(write).toHaveBeenCalledWith(useStore.getState().activeMailboxId, { folder_id: folderId }, "eml_zip", path);
    fireEvent.click(screen.getByTestId("toast-action"));
    await waitFor(() => expect(reveal).toHaveBeenCalledWith(path));
  });

  it("row menu: Export selected messages as .mbox exports the selection", async () => {
    await renderApp();
    const write = vi.spyOn(mockApi, "exportMessagesToFile");
    fireEvent.click(rowEl(0));
    fireEvent.click(rowEl(2), { shiftKey: true });
    const ids = useStore.getState().selectedIds;
    expect(ids).toHaveLength(3);
    fireEvent.contextMenu(rowEl(1));
    const menu = screen.getByTestId("context-menu");
    fireEvent.click(within(menu).getByTestId("menu-export"));
    fireEvent.click(within(menu).getByTestId("menu-export-mbox"));
    await waitFor(() => expect(toastTexts().some((x) => x.includes("3 messages exported"))).toBe(true));
    expect(write).toHaveBeenCalledWith(useStore.getState().activeMailboxId, { ids }, "mbox", `${MOCK_EXPORT_DIR}/3 messages.mbox`);
  });
});
