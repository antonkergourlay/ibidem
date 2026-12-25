import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "../App";
import { MOCK_BUNDLE_PATH, MOCK_EXPORT_DIR, mockApi, mockUpdate, resetMock } from "../api/mock";
import { MOCK_APP_VERSION, MOCK_LATEST_VERSION, MOCK_RELEASE_URL } from "../api/mockUpdate";
import type { Language, McpExecutableWarning, Settings, UpdateCheck } from "../api/types";
import { setLang } from "../i18n";
import { resetStore, useStore } from "../store";

const DEFAULT_MCP = { enabled: false, token: null, allowed_mailboxes: [], allow_writes: false, export_dir: null };
const DEFAULT_UPDATES = { check: false, skipped: null, last_checked: null };
const withLang = (language: Language): Settings => ({ language, mcp: { ...DEFAULT_MCP }, updates: { ...DEFAULT_UPDATES } });

beforeEach(() => {
  setLang("en");
  resetMock();
  resetStore();
});

afterEach(() => {
  vi.restoreAllMocks();
  setLang("en");
});

async function renderApp() {
  render(<App />);
  await screen.findByTestId("message-list");
  await waitFor(() => expect(useStore.getState().searchStatus).toBe("ready"));
}

function openPanel() {
  fireEvent.click(screen.getByTestId("settings-button"));
  return screen.getByTestId("settings-dialog");
}

describe("Settings panel", () => {
  it("opens from the gear button of the top bar, with the language options", async () => {
    await renderApp();
    const button = screen.getByTestId("settings-button");
    expect(button).toHaveAccessibleName("Settings");
    const dialog = openPanel();
    expect(dialog).toHaveAttribute("role", "dialog");
    expect(within(dialog).getByRole("heading", { name: "Settings" })).toBeInTheDocument();
    const group = within(dialog).getByRole("radiogroup", { name: "Language" });
    const radios = within(group).getAllByRole("radio");
    expect(radios.map((r) => r.closest("label")?.textContent)).toEqual(["System default (English)", "English", "Français"]);
    expect(within(group).getByRole("radio", { name: "System default (English)" })).toBeChecked();
    // the selected tab takes the focus
    expect(within(dialog).getByRole("tab", { name: "General" })).toHaveFocus();
  });

  it("opens on the General tab with four tabs, and keeps the fieldsets", async () => {
    await renderApp();
    const dialog = openPanel();
    const list = within(dialog).getByRole("tablist", { name: "Settings" });
    const tabs = within(list).getAllByRole("tab");
    expect(tabs.map((tab) => tab.textContent)).toEqual(["General", "AI search", "MCP server", "Updates"]);
    expect(tabs.map((tab) => tab.getAttribute("aria-selected"))).toEqual(["true", "false", "false", "false"]);
    expect(tabs.map((tab) => tab.tabIndex)).toEqual([0, -1, -1, -1]);
    const panel = within(dialog).getByTestId("settings-panel");
    expect(panel).toHaveAttribute("role", "tabpanel");
    expect(panel).toHaveAttribute("id", "settings-panel-general");
    expect(panel).toHaveAccessibleName("General");
    expect(tabs[0]).toHaveAttribute("aria-controls", "settings-panel-general");
    expect(within(panel).getByText("Language")).toHaveAttribute("id", "settings-language");
    expect(within(panel).getByText("Reading")).toBeInTheDocument();
    expect(within(dialog).queryByTestId("model-section")).toBeNull();
    expect(within(dialog).queryByTestId("mcp-section")).toBeNull();

    const mcpTab = within(list).getByRole("tab", { name: "MCP server" });
    fireEvent.click(mcpTab);
    expect(mcpTab).toHaveAttribute("aria-selected", "true");
    expect(within(dialog).getByTestId("settings-panel")).toHaveAttribute("id", "settings-panel-mcp");
    expect(within(dialog).getByTestId("mcp-section")).toBeInTheDocument();
    expect(within(dialog).queryByRole("radiogroup", { name: "Language" })).toBeNull();
  });

  it("the arrow keys move between tabs and the panel follows", async () => {
    await renderApp();
    const dialog = openPanel();
    const tab = (name: string) => within(dialog).getByRole("tab", { name });
    fireEvent.keyDown(tab("General"), { key: "ArrowDown" });
    expect(tab("AI search")).toHaveAttribute("aria-selected", "true");
    expect(tab("AI search")).toHaveFocus();
    expect(tab("AI search").tabIndex).toBe(0);
    expect(tab("General").tabIndex).toBe(-1);
    expect(within(dialog).getByTestId("settings-panel")).toHaveAccessibleName("AI search");
    expect(within(dialog).getByTestId("model-section")).toBeInTheDocument();
    fireEvent.keyDown(tab("AI search"), { key: "ArrowRight" });
    expect(tab("MCP server")).toHaveFocus();
    expect(within(dialog).getByTestId("mcp-section")).toBeInTheDocument();
    fireEvent.keyDown(tab("MCP server"), { key: "ArrowUp" });
    expect(tab("AI search")).toHaveFocus();
    fireEvent.keyDown(tab("AI search"), { key: "ArrowLeft" });
    expect(tab("General")).toHaveFocus();
    // wrapping at both ends
    fireEvent.keyDown(tab("General"), { key: "ArrowUp" });
    expect(tab("Updates")).toHaveFocus();
    expect(tab("Updates")).toHaveAttribute("aria-selected", "true");
    fireEvent.keyDown(tab("Updates"), { key: "ArrowDown" });
    expect(tab("General")).toHaveFocus();
    fireEvent.keyDown(tab("General"), { key: "End" });
    expect(tab("Updates")).toHaveFocus();
    expect(within(dialog).getByTestId("settings-panel")).toHaveAttribute("id", "settings-panel-updates");
    fireEvent.keyDown(tab("Updates"), { key: "Home" });
    expect(tab("General")).toHaveFocus();
    expect(within(dialog).getByRole("radiogroup", { name: "Language" })).toBeInTheDocument();
  });

  it('setSettingsOpen(true, "mcp") opens the MCP tab with the Enable checkbox focused', async () => {
    await renderApp();
    act(() => useStore.getState().setSettingsOpen(true, "mcp"));
    const dialog = screen.getByTestId("settings-dialog");
    expect(within(dialog).getByRole("tab", { name: "MCP server" })).toHaveAttribute("aria-selected", "true");
    const enable = within(within(dialog).getByTestId("mcp-enable")).getByRole("checkbox");
    await waitFor(() => expect(enable).toHaveFocus());
  });

  it('setSettingsOpen(true, "general") focuses the selected language', async () => {
    await renderApp();
    act(() => useStore.getState().setSettingsOpen(true, "general"));
    const dialog = screen.getByTestId("settings-dialog");
    expect(within(dialog).getByRole("tab", { name: "General" })).toHaveAttribute("aria-selected", "true");
    expect(within(dialog).getByRole("radio", { name: "System default (English)" })).toHaveFocus();
  });

  it("the last tab is remembered for the session", async () => {
    await renderApp();
    let dialog = openPanel();
    fireEvent.click(within(dialog).getByRole("tab", { name: "Updates" }));
    fireEvent.click(within(dialog).getByRole("button", { name: "Close" }));
    expect(screen.queryByTestId("settings-dialog")).toBeNull();
    dialog = openPanel();
    const updates = within(dialog).getByRole("tab", { name: "Updates" });
    expect(updates).toHaveAttribute("aria-selected", "true");
    expect(updates).toHaveFocus();
    expect(within(dialog).getByTestId("settings-panel")).toHaveAttribute("id", "settings-panel-updates");
  });

  it("a tab chosen after opening on a section keeps the focus on the tabs", async () => {
    await renderApp();
    act(() => useStore.getState().setSettingsOpen(true, "mcp"));
    const dialog = screen.getByTestId("settings-dialog");
    const tab = (name: string) => within(dialog).getByRole("tab", { name });
    tab("MCP server").focus();
    fireEvent.keyDown(tab("MCP server"), { key: "ArrowUp" });
    fireEvent.keyDown(tab("AI search"), { key: "ArrowDown" });
    expect(tab("MCP server")).toHaveFocus();
  });

  it("the system option names the OS language", async () => {
    vi.spyOn(navigator, "language", "get").mockReturnValue("fr-FR");
    window.localStorage.setItem("mbox-viewer.settings", JSON.stringify({ language: "en" }));
    await act(async () => {
      await useStore.getState().loadSettings();
    });
    await renderApp();
    const dialog = openPanel();
    expect(within(dialog).getByRole("radio", { name: "System default (Français)" })).not.toBeChecked();
    expect(within(dialog).getByRole("radio", { name: "English" })).toBeChecked();
  });

  it("choosing Français re-renders the whole UI in French at once and persists the choice", async () => {
    await renderApp();
    const save = vi.spyOn(mockApi, "setSettings");
    const dialog = openPanel();
    fireEvent.click(within(dialog).getByRole("radio", { name: "Français" }));

    // the panel itself, the top bar, the search box and the sidebar follow immediately
    expect(within(dialog).getByRole("heading", { name: "Paramètres" })).toBeInTheDocument();
    expect(within(dialog).getByRole("radiogroup", { name: "Langue" })).toBeInTheDocument();
    expect(screen.getByTestId("settings-button")).toHaveAccessibleName("Paramètres");
    expect(screen.getByTestId("search-input")).toHaveAttribute("placeholder", "Rechercher dans les messages");
    expect(screen.getByRole("heading", { name: "Libellés" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Boîtes mail" })).toBeInTheDocument();
    expect(document.documentElement.lang).toBe("fr");
    await waitFor(() => expect(save).toHaveBeenCalledWith(withLang("fr")));
    expect(useStore.getState().settings).toEqual(withLang("fr"));
    expect(await mockApi.getSettings()).toEqual(withLang("fr"));

    fireEvent.click(within(dialog).getByRole("radio", { name: "English" }));
    expect(screen.getByTestId("search-input")).toHaveAttribute("placeholder", "Search mail");
    expect(screen.getByRole("heading", { name: "Labels" })).toBeInTheDocument();
    expect(document.documentElement.lang).toBe("en");
  });

  it("search warning chips and dates follow the language without a new search", async () => {
    await renderApp();
    await act(async () => {
      await useStore.getState().runSearch("foo:bar");
    });
    expect(screen.getByTestId("search-warnings")).toHaveTextContent("Unknown operator “foo:” (searched as text)");
    const search = vi.spyOn(mockApi, "search");
    const firstDate = () => screen.getAllByTestId("message-row")[0]?.querySelector("time")?.getAttribute("title") ?? "";
    await act(async () => {
      await useStore.getState().runSearch("");
    });
    const englishDate = firstDate();
    await act(async () => {
      await useStore.getState().runSearch("foo:bar");
    });
    search.mockClear();
    const dialog = openPanel();
    fireEvent.click(within(dialog).getByRole("radio", { name: "Français" }));
    expect(screen.getByTestId("search-warnings")).toHaveTextContent("Opérateur inconnu « foo: » (recherché comme texte)");
    expect(search).not.toHaveBeenCalled();
    fireEvent.keyDown(dialog, { key: "Escape" });
    await act(async () => {
      await useStore.getState().runSearch("");
    });
    expect(firstDate()).not.toBe(englishDate);
  });

  it("Escape closes the panel and gives the focus back to the gear button", async () => {
    await renderApp();
    const button = screen.getByTestId("settings-button");
    button.focus();
    const dialog = openPanel();
    fireEvent.keyDown(within(dialog).getByRole("radio", { name: "English" }), { key: "Escape" });
    expect(screen.queryByTestId("settings-dialog")).toBeNull();
    expect(button).toHaveFocus();
  });

  it("the close button and a click on the backdrop close the panel", async () => {
    await renderApp();
    let dialog = openPanel();
    fireEvent.click(within(dialog).getByRole("button", { name: "Close" }));
    expect(screen.queryByTestId("settings-dialog")).toBeNull();
    dialog = openPanel();
    const backdrop = dialog.parentElement;
    if (!backdrop) throw new Error("backdrop expected");
    fireEvent.mouseDown(backdrop);
    expect(screen.queryByTestId("settings-dialog")).toBeNull();
  });

  it("Tab stays inside the panel (focus trap)", async () => {
    await renderApp();
    const dialog = openPanel();
    const close = within(dialog).getByRole("button", { name: "Close" });
    const last = within(dialog).getByRole("checkbox", { name: "Always show remote images" });
    last.focus();
    fireEvent.keyDown(last, { key: "Tab" });
    expect(close).toHaveFocus();
    close.focus();
    fireEvent.keyDown(close, { key: "Tab", shiftKey: true });
    expect(last).toHaveFocus();
  });

  it("opens on the open-settings event of the native menu", async () => {
    let fire: (() => void) | null = null;
    vi.spyOn(mockApi, "onOpenSettings").mockImplementation(async (cb) => {
      fire = cb;
      return () => {
        fire = null;
      };
    });
    await renderApp();
    expect(screen.queryByTestId("settings-dialog")).toBeNull();
    act(() => (fire as (() => void) | null)?.());
    expect(screen.getByTestId("settings-dialog")).toBeInTheDocument();
  });

  it("lists the reading preferences, kept in step with the top bar", async () => {
    await renderApp();
    const dialog = openPanel();
    const pane = within(dialog).getByRole("checkbox", { name: "Show the reading pane" });
    const images = within(dialog).getByRole("checkbox", { name: "Always show remote images" });
    expect(pane).toBeChecked();
    expect(images).not.toBeChecked();
    fireEvent.click(pane);
    expect(useStore.getState().readerVisible).toBe(false);
    expect(screen.getByTestId("toggle-reader")).toHaveAttribute("aria-pressed", "false");
    fireEvent.click(images);
    expect(useStore.getState().showRemoteImages).toBe(true);
  });
});

describe("Settings panel: MCP server section", () => {
  const HEX64 = /[0-9a-f]{64}/;

  function section() {
    const dialog = openPanel();
    fireEvent.click(within(dialog).getByRole("tab", { name: "MCP server" }));
    return within(dialog).getByTestId("mcp-section");
  }

  async function enable(sec: HTMLElement) {
    fireEvent.click(within(sec).getByRole("checkbox", { name: "Enable the MCP server" }));
    await waitFor(() => expect(within(sec).getByRole("button", { name: "Export the Claude Desktop extension" })).toBeEnabled());
  }

  /** Opens the collapsed "Other ways to connect" block that holds the snippet copy buttons. */
  function showOtherWays(sec: HTMLElement) {
    const details = within(sec).getByTestId("mcp-other-ways");
    if (!details.hasAttribute("open")) fireEvent.click(within(details).getByText("Other ways to connect"));
    expect(details).toHaveAttribute("open");
  }

  /** Settings stored with MCP on and the snippets the next `mcpConfigSnippets` calls return. */
  async function enabledWithWarning(warning: McpExecutableWarning | null) {
    await mockApi.setSettings({ ...(await mockApi.getSettings()), mcp: { ...DEFAULT_MCP, enabled: true } });
    const real = await mockApi.mcpConfigSnippets();
    vi.spyOn(mockApi, "mcpConfigSnippets").mockResolvedValue({ ...real, executable_warning: warning });
    await act(async () => {
      await useStore.getState().loadSettings();
    });
  }

  it("starts disabled: explanation, toggles in order, copy buttons disabled, no token shown", async () => {
    await renderApp();
    const sec = section();
    showOtherWays(sec);
    expect(sec.tagName).toBe("FIELDSET");
    expect(sec).toHaveAccessibleName("MCP server (AI agents)");
    expect(sec).toHaveTextContent("Lets a local AI agent search and read the mailboxes you choose.");
    expect(within(sec).getByRole("checkbox", { name: "Enable the MCP server" })).not.toBeChecked();
    for (const name of ["Copy for Claude Desktop", "Copy for Claude Code", "Copy for other clients"]) {
      expect(within(sec).getByRole("button", { name })).toBeDisabled();
    }
    expect(sec).toHaveTextContent("Enable the server to export the extension or copy a configuration.");
    expect(within(sec).queryByTestId("mcp-token")).toBeNull();
    expect(within(sec).getByRole("checkbox", { name: "Allow changes to tags and folders" })).not.toBeChecked();
    expect(sec).toHaveTextContent("prompt injection");
    expect(within(sec).getByTestId("mcp-export-path")).toHaveTextContent("None: the agent cannot save attachments.");
    expect(sec).toHaveTextContent("Policy changes apply on the agent's next request");
    // controls follow the order of the spec (enable, mailboxes, writes, export, copy, token, audit)
    const order = ["mcp-enable", "mcp-mailboxes", "mcp-writes", "mcp-export", "mcp-config", "mcp-audit"].map((id) =>
      within(sec).getByTestId(id),
    );
    for (let i = 1; i < order.length; i++) {
      const prev = order[i - 1];
      const cur = order[i];
      if (!prev || !cur) throw new Error("element expected");
      expect(prev.compareDocumentPosition(cur) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    }
  });

  it("enabling asks the backend for a token, shows only its first 4 characters and enables the copy buttons", async () => {
    await renderApp();
    const save = vi.spyOn(mockApi, "setSettings");
    const sec = section();
    await enable(sec);
    expect(save).toHaveBeenCalledWith({ ...withLang("system"), mcp: { ...DEFAULT_MCP, enabled: true } });
    const token = useStore.getState().settings.mcp.token ?? "";
    expect(token).toMatch(HEX64);
    const shown = within(sec).getByTestId("mcp-token");
    expect(shown).toHaveTextContent(token.slice(0, 4));
    expect(document.body.textContent ?? "").not.toContain(token);
    expect(document.body.textContent ?? "").not.toMatch(HEX64);
    expect(within(sec).getByTestId("mcp-executable")).toHaveTextContent("/Applications/Mbox Viewer.app/Contents/MacOS/mbox-viewer");
  });

  it("routine saves raise no toast: nothing piles up over the panel", async () => {
    await renderApp();
    const sec = section();
    await enable(sec);
    const writes = within(sec).getByRole("checkbox", { name: "Allow changes to tags and folders" });
    fireEvent.click(writes);
    await waitFor(() => expect(useStore.getState().settings.mcp.allow_writes).toBe(true));
    fireEvent.click(writes);
    await waitFor(() => expect(useStore.getState().settings.mcp.allow_writes).toBe(false));
    const mailbox = within(sec).getAllByTestId("mcp-mailbox")[0];
    if (!mailbox) throw new Error("mailbox option expected");
    fireEvent.click(within(mailbox).getByRole("checkbox"));
    await waitFor(() => expect(useStore.getState().settings.mcp.allowed_mailboxes).toHaveLength(1));
    fireEvent.click(within(sec).getByRole("button", { name: "Choose…" }));
    await waitFor(() => expect(within(sec).getByTestId("mcp-export-path")).toHaveTextContent(MOCK_EXPORT_DIR));
    fireEvent.click(within(sec).getByRole("button", { name: "Clear the export directory" }));
    await waitFor(() => expect(within(sec).getByTestId("mcp-export-path")).toHaveTextContent("None"));
    expect(screen.queryAllByTestId("toast")).toHaveLength(0);
  });

  it("the masked token is announced by its label, not as bullet characters", async () => {
    await renderApp();
    const sec = section();
    await enable(sec);
    const token = useStore.getState().settings.mcp.token ?? "";
    const row = within(sec).getByTestId("mcp-token-row");
    expect(within(sec).getByTestId("mcp-token")).toHaveAttribute("aria-hidden", "true");
    expect(within(row).getByText(`Access token starting with ${token.slice(0, 4)}`)).toHaveClass("visually-hidden");
  });

  it("each copy button copies its snippet with a toast; the token never shows on screen", async () => {
    await renderApp();
    const copy = vi.spyOn(mockApi, "copyText").mockResolvedValue();
    const sec = section();
    await enable(sec);
    showOtherWays(sec);
    const snippets = await mockApi.mcpConfigSnippets();
    const cases: Array<[string, string, string]> = [
      ["Copy for Claude Desktop", snippets.claude_desktop_json, "Edit Config"],
      ["Copy for Claude Code", snippets.claude_code_command, "Run in a terminal."],
      ["Copy for other clients", snippets.generic_command, "~/.cursor/mcp.json"],
    ];
    for (const [name, text, hint] of cases) {
      expect(sec).toHaveTextContent(hint);
      fireEvent.click(within(sec).getByRole("button", { name }));
      await waitFor(() => expect(copy).toHaveBeenLastCalledWith(text));
    }
    expect(copy).toHaveBeenCalledTimes(3);
    await waitFor(() => expect(screen.getAllByTestId("toast").some((x) => x.textContent?.includes("Configuration copied"))).toBe(true));
    expect(document.body.textContent ?? "").not.toMatch(HEX64);
  });

  it("a failed copy is reported", async () => {
    await renderApp();
    vi.spyOn(mockApi, "copyText").mockRejectedValue({ kind: "other", message: "Could not copy to the clipboard", code: null, params: {} });
    const sec = section();
    await enable(sec);
    showOtherWays(sec);
    fireEvent.click(within(sec).getByRole("button", { name: "Copy for Claude Code" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Could not copy to the clipboard");
  });

  it("disabling keeps the token, hides it and disables the copy buttons; re-enabling restores the same snippet", async () => {
    await renderApp();
    const copy = vi.spyOn(mockApi, "copyText").mockResolvedValue();
    const sec = section();
    await enable(sec);
    showOtherWays(sec);
    fireEvent.click(within(sec).getByRole("button", { name: "Copy for Claude Desktop" }));
    await waitFor(() => expect(copy).toHaveBeenCalledTimes(1));
    const first = copy.mock.calls[0]?.[0];
    fireEvent.click(within(sec).getByRole("checkbox", { name: "Enable the MCP server" }));
    await waitFor(() => expect(within(sec).getByRole("button", { name: "Copy for Claude Desktop" })).toBeDisabled());
    expect(within(sec).queryByTestId("mcp-token")).toBeNull();
    expect(useStore.getState().settings.mcp.enabled).toBe(false);
    await enable(sec);
    fireEvent.click(within(sec).getByRole("button", { name: "Copy for Claude Desktop" }));
    await waitFor(() => expect(copy).toHaveBeenCalledTimes(2));
    expect(copy.mock.calls[1]?.[0]).toBe(first);
  });

  it("mailbox checkboxes: name, path and count; warning while none is ticked; persisted ids", async () => {
    await renderApp();
    const [mb] = useStore.getState().mailboxes;
    if (!mb) throw new Error("mailbox expected");
    const sec = section();
    const group = within(sec).getByRole("group", { name: "Mailboxes the agent may see" });
    const box = within(group).getByRole("checkbox", { name: mb.name });
    expect(box).not.toBeChecked();
    expect(group).toHaveTextContent(mb.path);
    expect(group).toHaveTextContent(`${mb.message_count} messages`);
    expect(within(sec).getByTestId("mcp-no-mailbox")).toHaveTextContent("The agent will see no mailbox.");
    fireEvent.click(box);
    await waitFor(() => expect(useStore.getState().settings.mcp.allowed_mailboxes).toEqual([mb.id]));
    expect((await mockApi.getSettings()).mcp.allowed_mailboxes).toEqual([mb.id]);
    expect(within(sec).queryByTestId("mcp-no-mailbox")).toBeNull();
    fireEvent.click(box);
    await waitFor(() => expect(useStore.getState().settings.mcp.allowed_mailboxes).toEqual([]));
  });

  it("a mailbox whose file is missing is greyed; an id that no longer exists shows as removed and can be unticked", async () => {
    await renderApp();
    const [mb] = useStore.getState().mailboxes;
    if (!mb) throw new Error("mailbox expected");
    act(() => useStore.getState().applyMailboxUpdate({ ...mb, status: "missing", status_reason: "missing" }));
    await act(async () => {
      await useStore.getState().updateMcp({ allowed_mailboxes: ["0123456789abcdef"] });
    });
    const sec = section();
    const group = within(sec).getByRole("group", { name: "Mailboxes the agent may see" });
    const missing = within(group).getByRole("checkbox", { name: mb.name });
    expect(missing.closest("[data-testid=mcp-mailbox]")).toHaveAttribute("data-missing", "true");
    expect(group).toHaveTextContent("file not found");
    const removed = within(group).getByRole("checkbox", { name: "0123456789abcdef (removed)" });
    expect(removed).toBeChecked();
    fireEvent.click(removed);
    await waitFor(() => expect(useStore.getState().settings.mcp.allowed_mailboxes).toEqual([]));
    expect(within(group).queryByRole("checkbox", { name: "0123456789abcdef (removed)" })).toBeNull();
  });

  it("explains that no mailbox can be shared before one is opened", async () => {
    resetMock({ empty: true });
    render(<App />);
    await waitFor(() => expect(useStore.getState().initialized).toBe(true));
    const sec = section();
    expect(sec).toHaveTextContent("Open a mailbox in Mbox Viewer first");
  });

  it("the writes toggle is persisted and carries its warning", async () => {
    await renderApp();
    const sec = section();
    const writes = within(sec).getByRole("checkbox", { name: "Allow changes to tags and folders" });
    expect(writes).toHaveAccessibleDescription(/prompt injection/);
    fireEvent.click(writes);
    await waitFor(() => expect(useStore.getState().settings.mcp.allow_writes).toBe(true));
    expect((await mockApi.getSettings()).mcp.allow_writes).toBe(true);
  });

  it("export directory: chosen through the native picker only, cleared, with its warning", async () => {
    await renderApp();
    const sec = section();
    expect(within(sec).queryByRole("textbox")).toBeNull();
    expect(within(sec).getByRole("button", { name: "Clear the export directory" })).toBeDisabled();
    expect(within(sec).getByTestId("mcp-export")).toHaveTextContent("malicious email");
    fireEvent.click(within(sec).getByRole("button", { name: "Choose…" }));
    await waitFor(() => expect(within(sec).getByTestId("mcp-export-path")).toHaveTextContent(MOCK_EXPORT_DIR));
    expect((await mockApi.getSettings()).mcp.export_dir).toBe(MOCK_EXPORT_DIR);
    fireEvent.click(within(sec).getByRole("button", { name: "Clear the export directory" }));
    await waitFor(() => expect(within(sec).getByTestId("mcp-export-path")).toHaveTextContent("None"));
    expect((await mockApi.getSettings()).mcp.export_dir).toBeNull();
  });

  it("export directory: a cancelled picker changes nothing; a rejected path shows the translated backend error", async () => {
    await renderApp();
    const pick = vi.spyOn(mockApi, "pickDirectory").mockResolvedValueOnce(null);
    const save = vi.spyOn(mockApi, "setSettings");
    const sec = section();
    fireEvent.click(within(sec).getByRole("button", { name: "Choose…" }));
    await waitFor(() => expect(pick).toHaveBeenCalledTimes(1));
    expect(save).not.toHaveBeenCalled();
    pick.mockResolvedValueOnce("relative/dir");
    fireEvent.click(within(sec).getByRole("button", { name: "Choose…" }));
    expect(await within(sec).findByRole("alert")).toHaveTextContent(
      "The export folder must be an existing folder, other than the disk root, your home folder or the app data folders.",
    );
    expect(within(sec).getByTestId("mcp-export-path")).toHaveTextContent("None");
    // a successful choice clears the error
    fireEvent.click(within(sec).getByRole("button", { name: "Choose…" }));
    await waitFor(() => expect(within(sec).queryByRole("alert")).toBeNull());
  });

  it("regenerating the token asks for confirmation first", async () => {
    await renderApp();
    const regen = vi.spyOn(mockApi, "regenerateMcpToken");
    const sec = section();
    await enable(sec);
    const before = useStore.getState().settings.mcp.token;
    fireEvent.click(within(sec).getByRole("button", { name: "Regenerate token…" }));
    const confirm = within(sec).getByTestId("mcp-regenerate-confirm");
    expect(confirm).toHaveTextContent("Existing client configurations stop working");
    const cancel = within(confirm).getByRole("button", { name: "Cancel" });
    expect(cancel).toHaveFocus();
    fireEvent.click(cancel);
    expect(within(sec).queryByTestId("mcp-regenerate-confirm")).toBeNull();
    expect(regen).not.toHaveBeenCalled();
    fireEvent.click(within(sec).getByRole("button", { name: "Regenerate token…" }));
    fireEvent.click(within(within(sec).getByTestId("mcp-regenerate-confirm")).getByRole("button", { name: "Regenerate" }));
    await waitFor(() => expect(useStore.getState().settings.mcp.token).not.toBe(before));
    expect(regen).toHaveBeenCalledTimes(1);
    const after = useStore.getState().settings.mcp.token ?? "";
    await waitFor(() => expect(within(sec).getByTestId("mcp-token")).toHaveTextContent(after.slice(0, 4)));
    expect(screen.getAllByTestId("toast").some((x) => x.textContent?.includes("New token"))).toBe(true);
  });

  it("Escape in the regenerate confirmation cancels it and keeps the panel open", async () => {
    await renderApp();
    const regen = vi.spyOn(mockApi, "regenerateMcpToken");
    const sec = section();
    await enable(sec);
    fireEvent.click(within(sec).getByRole("button", { name: "Regenerate token…" }));
    const cancel = within(within(sec).getByTestId("mcp-regenerate-confirm")).getByRole("button", { name: "Cancel" });
    expect(cancel).toHaveFocus();
    fireEvent.keyDown(cancel, { key: "Escape" });
    expect(screen.getByTestId("settings-dialog")).toBeInTheDocument();
    expect(within(sec).queryByTestId("mcp-regenerate-confirm")).toBeNull();
    await waitFor(() => expect(within(sec).getByRole("button", { name: "Regenerate token…" })).toHaveFocus());
    expect(regen).not.toHaveBeenCalled();
    // a second Escape, outside the confirmation, closes the panel as usual
    fireEvent.keyDown(within(sec).getByRole("button", { name: "Regenerate token…" }), { key: "Escape" });
    expect(screen.queryByTestId("settings-dialog")).toBeNull();
  });

  it("the audit log button asks the backend to reveal the file", async () => {
    await renderApp();
    const reveal = vi.spyOn(mockApi, "revealMcpAuditLog");
    const sec = section();
    expect(sec).toHaveTextContent("never the message contents");
    fireEvent.click(within(sec).getByRole("button", { name: "Show audit log" }));
    await waitFor(() => expect(reveal).toHaveBeenCalledTimes(1));
  });

  it("warns when the app runs from a temporary location", async () => {
    await renderApp();
    const real = await (async () => {
      await mockApi.setSettings({ ...(await mockApi.getSettings()), mcp: { ...DEFAULT_MCP, enabled: true } });
      return mockApi.mcpConfigSnippets();
    })();
    vi.spyOn(mockApi, "mcpConfigSnippets").mockResolvedValue({
      ...real,
      executable: "/Volumes/Mbox Viewer/Mbox Viewer.app/Contents/MacOS/mbox-viewer",
    });
    await act(async () => {
      await useStore.getState().loadSettings();
    });
    const sec = section();
    await waitFor(() => expect(within(sec).getByTestId("mcp-executable")).toHaveTextContent("temporary location"));
  });

  it("shows the backend executable_warning above the copy buttons", async () => {
    await renderApp();
    await mockApi.setSettings({ ...(await mockApi.getSettings()), mcp: { ...DEFAULT_MCP, enabled: true } });
    const real = await mockApi.mcpConfigSnippets();
    vi.spyOn(mockApi, "mcpConfigSnippets").mockResolvedValue({ ...real, executable_warning: "translocated" });
    await act(async () => {
      await useStore.getState().loadSettings();
    });
    const sec = section();
    const warning = await within(sec).findByTestId("mcp-executable-warning");
    expect(warning).toHaveTextContent("Move Mbox Viewer to the Applications folder");
    const copyDesktop = within(sec).getByTestId("mcp-copy-desktop");
    expect(warning.compareDocumentPosition(copyDesktop) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });

  it("a disk image location is warned about once, by the backend warning only", async () => {
    await renderApp();
    await mockApi.setSettings({ ...(await mockApi.getSettings()), mcp: { ...DEFAULT_MCP, enabled: true } });
    const real = await mockApi.mcpConfigSnippets();
    const executable = "/Volumes/Mbox Viewer/Mbox Viewer.app/Contents/MacOS/mbox-viewer";
    vi.spyOn(mockApi, "mcpConfigSnippets").mockResolvedValue({ ...real, executable, executable_warning: "removable_volume" });
    await act(async () => {
      await useStore.getState().loadSettings();
    });
    const sec = section();
    await within(sec).findByTestId("mcp-executable-warning");
    const line = within(sec).getByTestId("mcp-executable");
    expect(line).toHaveTextContent(executable);
    expect(line).not.toHaveTextContent("temporary location");
    expect(line).toHaveClass("dlg-hint");
    expect(within(sec).getByTestId("mcp-config").querySelectorAll(".mcp-warning")).toHaveLength(1);
  });

  it("unquotable_path: only the JSON configuration can be copied", async () => {
    await renderApp();
    await mockApi.setSettings({ ...(await mockApi.getSettings()), mcp: { ...DEFAULT_MCP, enabled: true } });
    const real = await mockApi.mcpConfigSnippets();
    vi.spyOn(mockApi, "mcpConfigSnippets").mockResolvedValue({
      ...real,
      executable: "C:\\Users\\a%b\\mbox-viewer.exe",
      claude_code_command: "",
      generic_command: "",
      executable_warning: "unquotable_path",
    });
    await act(async () => {
      await useStore.getState().loadSettings();
    });
    const sec = section();
    expect(await within(sec).findByTestId("mcp-executable-warning")).toHaveTextContent("cannot be written safely");
    await waitFor(() => expect(within(sec).getByTestId("mcp-copy-desktop")).toBeEnabled());
    expect(within(sec).getByTestId("mcp-copy-code")).toBeDisabled();
    expect(within(sec).getByTestId("mcp-copy-generic")).toBeDisabled();
  });

  it("connect a client: export, copy token, manual path, then the other ways collapsed", async () => {
    await renderApp();
    const sec = section();
    const config = within(sec).getByTestId("mcp-config");
    expect(within(config).getByRole("heading", { name: "Connect a client" })).toBeInTheDocument();
    const steps = within(config).getByRole("list");
    expect(steps.tagName).toBe("OL");
    const items = within(steps).getAllByRole("listitem");
    expect(items).toHaveLength(3);
    const [exportStep, tokenStep, manualStep] = items;
    if (!exportStep || !tokenStep || !manualStep) throw new Error("three steps expected");
    const exportButton = within(exportStep).getByRole("button", { name: "Export the Claude Desktop extension" });
    expect(exportButton).toHaveClass("btn-primary");
    expect(exportButton).toHaveAccessibleDescription("Double-click the exported .mcpb file: Claude Desktop installs it and asks for the token.");
    expect(within(tokenStep).getByRole("button", { name: "Copy token" })).toBeInTheDocument();
    expect(manualStep).toHaveTextContent("Settings > Desktop App > Extensions > Manage > Local MCP Server > Edit Config");
    expect(manualStep).toHaveTextContent("mcpServers is a top-level key of claude_desktop_config.json");
    // the snippet copy buttons come after the steps, in a native details block closed by default
    const details = within(config).getByTestId("mcp-other-ways");
    expect(details.tagName).toBe("DETAILS");
    expect(details).not.toHaveAttribute("open");
    expect(details.querySelector("summary")).toHaveTextContent("Other ways to connect");
    expect(steps.compareDocumentPosition(details) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    for (const id of ["mcp-copy-desktop", "mcp-copy-code", "mcp-copy-generic"]) expect(details).toContainElement(within(sec).getByTestId(id));
  });

  it("export and copy token are disabled while MCP is off", async () => {
    await renderApp();
    const exportBundle = vi.spyOn(mockApi, "exportMcpBundle");
    const sec = section();
    expect(within(sec).getByRole("button", { name: "Export the Claude Desktop extension" })).toBeDisabled();
    expect(within(sec).getByRole("button", { name: "Copy token" })).toBeDisabled();
    await enable(sec);
    expect(within(sec).getByRole("button", { name: "Copy token" })).toBeEnabled();
    fireEvent.click(within(sec).getByRole("checkbox", { name: "Enable the MCP server" }));
    await waitFor(() => expect(within(sec).getByRole("button", { name: "Export the Claude Desktop extension" })).toBeDisabled());
    expect(within(sec).getByRole("button", { name: "Copy token" })).toBeDisabled();
    expect(exportBundle).not.toHaveBeenCalled();
  });

  it("export asks the backend for the bundle and toasts the written path", async () => {
    await renderApp();
    const exportBundle = vi.spyOn(mockApi, "exportMcpBundle");
    const sec = section();
    await enable(sec);
    const button = within(sec).getByRole("button", { name: "Export the Claude Desktop extension" });
    fireEvent.click(button);
    // no second "Save as" dialog while the first export runs
    expect(button).toBeDisabled();
    fireEvent.click(button);
    const toast = await screen.findByText(/Mbox Viewer\.mcpb/);
    expect(toast.closest("[data-testid=toast]")).toHaveTextContent(MOCK_BUNDLE_PATH);
    expect(toast.closest("[data-testid=toast]")).toHaveTextContent("Claude Desktop extension exported");
    expect(exportBundle).toHaveBeenCalledTimes(1);
    await waitFor(() => expect(button).toBeEnabled());
  });

  it("a cancelled export raises no toast", async () => {
    await renderApp();
    const exportBundle = vi.spyOn(mockApi, "exportMcpBundle").mockResolvedValue(null);
    const sec = section();
    await enable(sec);
    const button = within(sec).getByRole("button", { name: "Export the Claude Desktop extension" });
    fireEvent.click(button);
    await waitFor(() => expect(exportBundle).toHaveBeenCalledTimes(1));
    await waitFor(() => expect(button).toBeEnabled());
    expect(screen.queryAllByTestId("toast")).toHaveLength(0);
  });

  it("a failed export is reported, translated by its code", async () => {
    await renderApp();
    vi.spyOn(mockApi, "exportMcpBundle").mockRejectedValue({ kind: "other", message: "English text", code: "mcp_disabled", params: {} });
    const sec = section();
    await enable(sec);
    fireEvent.click(within(sec).getByRole("button", { name: "Export the Claude Desktop extension" }));
    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("Turn on the MCP server first.");
    expect(alert).not.toHaveTextContent("English text");
  });

  it("copy token copies exactly the token, with a toast, and never shows it", async () => {
    await renderApp();
    const copy = vi.spyOn(mockApi, "copyText").mockResolvedValue();
    const sec = section();
    await enable(sec);
    const token = useStore.getState().settings.mcp.token ?? "";
    expect(token).toMatch(HEX64);
    fireEvent.click(within(sec).getByRole("button", { name: "Copy token" }));
    await waitFor(() => expect(copy).toHaveBeenCalledWith(token));
    expect(copy).toHaveBeenCalledTimes(1);
    const toast = await screen.findByText("Token copied");
    expect(toast.closest("[data-testid=toast]")).not.toBeNull();
    expect(document.body.textContent ?? "").not.toMatch(HEX64);
  });

  it("a failed token copy is reported", async () => {
    await renderApp();
    vi.spyOn(mockApi, "copyText").mockRejectedValue({ kind: "other", message: "Could not copy to the clipboard", code: null, params: {} });
    const sec = section();
    await enable(sec);
    fireEvent.click(within(sec).getByRole("button", { name: "Copy token" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Could not copy to the clipboard");
  });

  it.each([
    ["translocated", "temporary location"],
    ["removable_volume", "disk image"],
  ] as const)("%s: the export is disabled and the warning says why", async (warning, text) => {
    await renderApp();
    await enabledWithWarning(warning);
    const sec = section();
    const shown = await within(sec).findByTestId("mcp-executable-warning");
    expect(shown).toHaveTextContent(text);
    expect(shown).toHaveTextContent("export the extension");
    await waitFor(() => expect(within(sec).getByTestId("mcp-copy-desktop")).toBeEnabled());
    expect(within(sec).getByRole("button", { name: "Export the Claude Desktop extension" })).toBeDisabled();
    expect(within(sec).getByRole("button", { name: "Copy token" })).toBeEnabled();
  });

  it.each([
    ["dev_build", "development build"],
    // the bundle carries its own copy of the executable: the original path is never quoted
    ["unquotable_path", "Export the extension instead"],
  ] as const)("%s: the warning shows but the export stays available", async (warning, text) => {
    await renderApp();
    await enabledWithWarning(warning);
    const sec = section();
    expect(await within(sec).findByTestId("mcp-executable-warning")).toHaveTextContent(text);
    await waitFor(() => expect(within(sec).getByRole("button", { name: "Export the Claude Desktop extension" })).toBeEnabled());
  });

  it("is translated into French", async () => {
    await renderApp();
    const dialog = openPanel();
    fireEvent.click(within(dialog).getByRole("radio", { name: "Français" }));
    expect(within(dialog).getByRole("tablist", { name: "Paramètres" })).toBeInTheDocument();
    expect(within(dialog).getAllByRole("tab").map((tab) => tab.textContent)).toEqual([
      "Général",
      "Recherche IA",
      "Serveur MCP",
      "Mises à jour",
    ]);
    fireEvent.click(within(dialog).getByRole("tab", { name: "Serveur MCP" }));
    const sec = within(dialog).getByTestId("mcp-section");
    expect(sec).toHaveAccessibleName("Serveur MCP (agents IA)");
    expect(within(sec).getByRole("checkbox", { name: "Activer le serveur MCP" })).toBeInTheDocument();
    expect(within(sec).getByRole("button", { name: "Afficher le journal d'audit" })).toBeInTheDocument();
    expect(within(sec).getByRole("heading", { name: "Connecter un client" })).toBeInTheDocument();
    expect(within(sec).getByRole("button", { name: "Exporter l'extension Claude Desktop" })).toBeDisabled();
    expect(within(sec).getByRole("button", { name: "Copier le jeton" })).toBeDisabled();
    expect(within(sec).getByTestId("mcp-other-ways").querySelector("summary")).toHaveTextContent("Autres façons de se connecter");
    expect(sec).toHaveTextContent("Settings > Desktop App > Extensions > Manage > Local MCP Server > Edit Config");
  });
});

describe("Settings panel: Updates tab", () => {
  function section() {
    const dialog = openPanel();
    fireEvent.click(within(dialog).getByRole("tab", { name: "Updates" }));
    return within(dialog).getByTestId("updates-section");
  }

  const checkNow = (sec: HTMLElement) => within(sec).getByTestId("updates-check-now");
  const status = (sec: HTMLElement) => within(sec).getByTestId("updates-status");

  it("the checkbox persists updates.check through set_settings", async () => {
    await renderApp();
    const save = vi.spyOn(mockApi, "setSettings");
    const sec = section();
    expect(sec.tagName).toBe("FIELDSET");
    expect(sec).toHaveAccessibleName("Updates");
    const box = within(sec).getByTestId("updates-check");
    expect(box).toHaveAccessibleName("Tell me when a new version is out");
    expect(box).toHaveAccessibleDescription(
      "When this is on, Mbox Viewer reads one small file on GitHub at startup, at most once a day. Nothing about you or your mail is sent.",
    );
    expect(box).not.toBeChecked();
    fireEvent.click(box);
    await waitFor(() => expect(save).toHaveBeenCalledWith({ ...withLang("system"), updates: { ...DEFAULT_UPDATES, check: true } }));
    expect(box).toBeChecked();
    expect((await mockApi.getSettings()).updates.check).toBe(true);
    fireEvent.click(box);
    await waitFor(() => expect(save).toHaveBeenLastCalledWith(expect.objectContaining({ updates: expect.objectContaining({ check: false }) })));
    expect(box).not.toBeChecked();
    expect((await mockApi.getSettings()).updates.check).toBe(false);
    // the version line comes from get_app_version
    expect(await within(sec).findByText(`You have ${MOCK_APP_VERSION}.`)).toBeInTheDocument();
  });

  it("Check now shows up to date, then a new version with a link, then a failure", async () => {
    await renderApp();
    const sec = section();
    expect(status(sec)).toBeEmptyDOMElement();
    // a manual check works with the setting off
    expect(within(sec).getByTestId("updates-check")).not.toBeChecked();

    mockUpdate.set("none");
    fireEvent.click(checkNow(sec));
    await waitFor(() => expect(status(sec)).toHaveTextContent("Up to date."));
    expect(within(sec).queryByTestId("updates-see")).toBeNull();

    mockUpdate.set("newer");
    fireEvent.click(checkNow(sec));
    await waitFor(() => expect(status(sec)).toHaveTextContent(`Version ${MOCK_LATEST_VERSION} is out:`));
    expect(within(sec).getByTestId("updates-see")).toHaveTextContent("See the release");

    mockUpdate.set("failed");
    fireEvent.click(checkNow(sec));
    await waitFor(() => expect(status(sec)).toHaveTextContent("The check failed. Try again later."));
    expect(within(sec).queryByTestId("updates-see")).toBeNull();
    // the status line shows the failure: no error toast
    expect(screen.queryByRole("alert")).toBeNull();
    expect(useStore.getState().toasts).toEqual([]);
    expect(checkNow(sec)).toBeEnabled();
  });

  it("check_now_is_disabled_while_it_runs", async () => {
    await renderApp();
    let finish: (r: UpdateCheck) => void = () => {};
    const check = vi.spyOn(mockApi, "checkForUpdate").mockImplementation(
      () =>
        new Promise<UpdateCheck>((resolve) => {
          finish = resolve;
        }),
    );
    const sec = section();
    expect(checkNow(sec)).toHaveTextContent("Check now");
    fireEvent.click(checkNow(sec));
    await waitFor(() => expect(checkNow(sec)).toBeDisabled());
    expect(checkNow(sec)).toHaveTextContent("Checking…");
    expect(check).toHaveBeenCalledTimes(1);
    await act(async () => {
      finish({ current: MOCK_APP_VERSION, latest: MOCK_APP_VERSION, url: MOCK_RELEASE_URL, newer: false, checked_at: 1 });
    });
    expect(checkNow(sec)).toBeEnabled();
    expect(checkNow(sec)).toHaveTextContent("Check now");
    expect(status(sec)).toHaveTextContent("Up to date.");
  });

  it("the button is enabled again after a failure", async () => {
    await renderApp();
    let fail: (e: unknown) => void = () => {};
    vi.spyOn(mockApi, "checkForUpdate").mockImplementation(
      () =>
        new Promise<UpdateCheck>((_, reject) => {
          fail = reject;
        }),
    );
    const sec = section();
    fireEvent.click(checkNow(sec));
    await waitFor(() => expect(checkNow(sec)).toBeDisabled());
    await act(async () => {
      fail({ kind: "other", message: "Could not check for updates", code: "update_check_failed", params: { reason: "offline" } });
    });
    expect(checkNow(sec)).toBeEnabled();
    expect(status(sec)).toHaveTextContent("The check failed. Try again later.");
  });

  it("See the release calls openExternal with the url", async () => {
    await renderApp();
    const open = vi.spyOn(mockApi, "openExternal").mockResolvedValue();
    const sec = section();
    mockUpdate.set("newer");
    fireEvent.click(checkNow(sec));
    fireEvent.click(await within(sec).findByTestId("updates-see"));
    await waitFor(() => expect(open).toHaveBeenCalledWith(MOCK_RELEASE_URL));
    expect(open).toHaveBeenCalledTimes(1);
  });

  it("the tab shows the result of the last check when reopened", async () => {
    await renderApp();
    // a check made before the panel opens (the startup check) is read from get_update_status
    mockUpdate.set("newer");
    await mockApi.checkForUpdate();
    const statusCalls = vi.spyOn(mockApi, "getUpdateStatus");
    let sec = section();
    await waitFor(() => expect(status(sec)).toHaveTextContent(`Version ${MOCK_LATEST_VERSION} is out:`));
    expect(statusCalls).toHaveBeenCalledTimes(1);

    mockUpdate.set("none");
    fireEvent.click(checkNow(sec));
    await waitFor(() => expect(status(sec)).toHaveTextContent("Up to date."));
    fireEvent.click(within(screen.getByTestId("settings-dialog")).getByRole("button", { name: "Close" }));
    sec = within(openPanel()).getByTestId("updates-section");
    expect(status(sec)).toHaveTextContent("Up to date.");
    await waitFor(() => expect(statusCalls).toHaveBeenCalledTimes(2));
    expect(status(sec)).toHaveTextContent("Up to date.");

    // a failure stays shown: the older successful result of the backend does not replace it
    mockUpdate.set("failed");
    fireEvent.click(checkNow(sec));
    await waitFor(() => expect(status(sec)).toHaveTextContent("The check failed. Try again later."));
    fireEvent.click(within(screen.getByTestId("settings-dialog")).getByRole("button", { name: "Close" }));
    sec = within(openPanel()).getByTestId("updates-section");
    await waitFor(() => expect(statusCalls).toHaveBeenCalledTimes(3));
    expect(status(sec)).toHaveTextContent("The check failed. Try again later.");
  });

  it('setSettingsOpen(true, "updates") opens the Updates tab with the checkbox focused', async () => {
    await renderApp();
    act(() => useStore.getState().setSettingsOpen(true, "updates"));
    const dialog = screen.getByTestId("settings-dialog");
    expect(within(dialog).getByRole("tab", { name: "Updates" })).toHaveAttribute("aria-selected", "true");
    await waitFor(() => expect(within(dialog).getByTestId("updates-check")).toHaveFocus());
  });

  it("is translated into French", async () => {
    await renderApp();
    const dialog = openPanel();
    fireEvent.click(within(dialog).getByRole("radio", { name: "Français" }));
    fireEvent.click(within(dialog).getByRole("tab", { name: "Mises à jour" }));
    const sec = within(dialog).getByTestId("updates-section");
    expect(sec).toHaveAccessibleName("Mises à jour");
    expect(within(sec).getByTestId("updates-check")).toHaveAccessibleName("Me prévenir quand une nouvelle version sort");
    expect(await within(sec).findByText(`Vous avez la version ${MOCK_APP_VERSION}.`)).toBeInTheDocument();
    expect(checkNow(sec)).toHaveTextContent("Vérifier maintenant");
    fireEvent.click(checkNow(sec));
    await waitFor(() => expect(status(sec)).toHaveTextContent(`La version ${MOCK_LATEST_VERSION} est disponible :`));
    expect(within(sec).getByTestId("updates-see")).toHaveTextContent("Voir la release");
  });
});
