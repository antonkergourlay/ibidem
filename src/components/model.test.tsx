import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "../App";
import { mockApi, mockModel, resetMock } from "../api/mock";
import { MOCK_MODEL_DIR, type MockModelPreset } from "../api/mockModel";
import { setLang, t } from "../i18n";
import { resetStore, useStore } from "../store";

beforeEach(() => setLang("en"));

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
  setLang("en");
  resetMock();
  resetStore();
});

async function renderApp(model?: MockModelPreset) {
  resetMock({ model });
  resetStore();
  render(<App />);
  await screen.findByTestId("message-list");
  await waitFor(() => expect(useStore.getState().searchStatus).toBe("ready"));
}

/** Runs the simulated download of the mock (about 1.4 s) to its end, before any toast expires. */
async function finishDownload() {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(2000);
  });
}

/** Opens the Settings on the AI search tab. */
function openSettings() {
  fireEvent.click(screen.getByTestId("settings-button"));
  fireEvent.click(screen.getByTestId("settings-tab-ai"));
  return screen.getByTestId("model-section");
}

describe("startup proposal of the local model (local model)", () => {
  it("says what it enables, the size of the one-time download and the network behaviour, with Install, Not now and Never", async () => {
    await renderApp("ask");
    const dialog = await screen.findByTestId("model-prompt");
    expect(dialog).toHaveAttribute("role", "dialog");
    expect(within(dialog).getByRole("heading", { name: "Enable AI search with a local model?" })).toBeInTheDocument();
    expect(within(dialog).getByTestId("model-prompt-what")).toHaveTextContent(
      /^Mbox Viewer can then find messages about a topic even when they do not contain the words you type, in French and in English, and suggest better similar messages\.$/,
    );
    expect(within(dialog).getByTestId("model-prompt-size")).toHaveTextContent(
      /^This needs a one-time download of 149 MB\. The model is stored in the app data folder on this computer, and you can remove it at any time in Settings\.$/,
    );
    expect(within(dialog).getByTestId("model-prompt-privacy")).toHaveTextContent(
      /^After this download, the model works offline, and AI search sends nothing over the Internet\.$/,
    );
    expect(within(dialog).getAllByRole("button").map((b) => b.textContent)).toEqual(["Settings", "Never", "Not now", "Install"]);
    expect(within(dialog).getByTestId("model-install")).toHaveFocus();
  });

  it("the size comes from download_bytes", async () => {
    resetMock({ model: "ask" });
    resetStore();
    const status = await mockApi.getModelStatus();
    vi.spyOn(mockApi, "getModelStatus").mockResolvedValue({ ...status, download_bytes: 151_500_000 });
    render(<App />);
    expect(await screen.findByTestId("model-prompt-size")).toHaveTextContent("a one-time download of 152 MB.");
  });

  it("after a 404 on the usual copy, offers the original model with its size, then downloads it", async () => {
    await renderApp("ask");
    const dialog = await screen.findByTestId("model-prompt");
    vi.useFakeTimers();
    mockModel.failNext("model_download_failed", { error: "HTTP 404" }, true);
    await act(async () => {
      fireEvent.click(within(dialog).getByTestId("model-install"));
    });
    await finishDownload();
    // download_bytes is now the size of the original model: the model itself is still 149 MB
    expect(useStore.getState().modelStatus?.download_bytes).toBe(530_977_691);
    expect(within(dialog).getByTestId("model-fallback")).toHaveTextContent(
      "The usual copy of the model is no longer available. Mbox Viewer can download the original model instead: 531 MB. It converts it on your computer to the same 149 MB model.",
    );
    expect(within(dialog).getByTestId("model-prompt-size")).toHaveTextContent("a one-time download of 149 MB.");
    const button = within(dialog).getByTestId("model-install");
    expect(button).toHaveTextContent("Download");
    await act(async () => {
      fireEvent.click(button);
    });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(250);
    });
    expect(within(dialog).getByTestId("model-progress-text")).toHaveTextContent(/of 531 MB\.$/);
    await finishDownload();
    expect(screen.queryByTestId("model-prompt")).toBeNull();
    expect(useStore.getState().modelStatus?.state).toBe("installed");
  });

  it("never claims to be the only network connection, nor that the app makes none of its own (en and fr)", async () => {
    for (const lang of ["en", "fr"] as const) {
      setLang(lang);
      const text = t("model.prompt.body3");
      expect(text).not.toMatch(/only network connection|seule connexion réseau|on its own|de lui-même/);
      expect(text).toMatch(
        lang === "en" ? /AI search sends nothing over the Internet\.$/ : /la recherche IA n'envoie rien sur Internet\.$/,
      );
    }
  });

  it("a cancelled download of the original model offers it again at its size, and the model stays 149 MB", async () => {
    await renderApp("ask");
    const dialog = await screen.findByTestId("model-prompt");
    vi.useFakeTimers();
    mockModel.failNext("model_download_failed", { error: "HTTP 404" }, true);
    await act(async () => {
      fireEvent.click(within(dialog).getByTestId("model-install"));
    });
    await finishDownload();
    await act(async () => {
      fireEvent.click(within(dialog).getByTestId("model-install"));
    });
    await act(async () => {
      fireEvent.click(within(dialog).getByTestId("model-cancel"));
    });
    expect(useStore.getState().modelStatus).toMatchObject({ state: "not_installed", fallback_available: true, download_bytes: 148_708_079 });
    expect(within(dialog).getByTestId("model-prompt-size")).toHaveTextContent("a one-time download of 149 MB.");
    expect(within(dialog).getByTestId("model-install")).toHaveAttribute("data-action", "fallback");
    expect(within(dialog).getByTestId("model-fallback")).toHaveTextContent("instead: 531 MB.");
  });

  it("is not shown when the proposal is off (default of the mock)", async () => {
    await renderApp();
    expect(screen.queryByTestId("model-prompt")).toBeNull();
    expect(screen.getByTestId("semantic-toggle")).toHaveAttribute("data-state", "available");
  });

  it("Install: progress bar and Cancel, then the dialog closes and Meaning becomes a real toggle", async () => {
    await renderApp("ask");
    const dialog = await screen.findByTestId("model-prompt");
    vi.useFakeTimers();
    await act(async () => {
      fireEvent.click(within(dialog).getByTestId("model-install"));
    });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(450);
    });
    const bar = within(dialog).getByRole("progressbar", { name: "Download of the model" });
    expect(Number(bar.getAttribute("aria-valuenow"))).toBeGreaterThan(0);
    expect(within(dialog).getByTestId("model-progress-text")).toHaveTextContent(/^Downloading: \d+ MB of 149 MB\.$/);
    expect(within(dialog).getByTestId("model-cancel")).toHaveFocus();
    expect(within(dialog).queryByTestId("model-install")).toBeNull();
    expect(screen.getByTestId("semantic-toggle")).toHaveAttribute("data-state", "installing");
    expect(screen.getByTestId("semantic-toggle")).not.toHaveAttribute("aria-pressed");
    await finishDownload();
    expect(screen.queryByTestId("model-prompt")).toBeNull();
    expect(screen.getByTestId("semantic-toggle")).toHaveAttribute("aria-pressed", "false");
    expect(screen.getByText("The AI search model is installed. Turn on AI search in the search bar to use it.")).toBeInTheDocument();
  });

  it("Cancel stops the download and offers Install again", async () => {
    await renderApp("ask");
    const dialog = await screen.findByTestId("model-prompt");
    vi.useFakeTimers();
    await act(async () => {
      fireEvent.click(within(dialog).getByTestId("model-install"));
    });
    await act(async () => {
      fireEvent.click(within(dialog).getByTestId("model-cancel"));
    });
    expect(within(dialog).getByTestId("model-install")).toHaveTextContent("Install");
    expect(within(dialog).queryByRole("progressbar")).toBeNull();
    expect(useStore.getState().modelStatus?.state).toBe("not_installed");
  });

  it("a failed download shows its translated error with its code, and Try again", async () => {
    await renderApp("ask");
    const dialog = await screen.findByTestId("model-prompt");
    vi.useFakeTimers();
    mockModel.failNext("model_checksum_mismatch", { file: "tokenizer.json" });
    await act(async () => {
      fireEvent.click(within(dialog).getByTestId("model-install"));
    });
    await finishDownload();
    const error = within(dialog).getByTestId("model-error");
    expect(error).toHaveAttribute("data-code", "model_checksum_mismatch");
    // the coded message already names the failure: no "The installation failed:" in front of it
    expect(error).toHaveTextContent(/^The downloaded file tokenizer\.json is not the expected one, so nothing was installed\.$/);
    expect(within(dialog).getByTestId("model-install")).toHaveTextContent("Try again");
  });

  it("an install refused at once (disk full) shows the coded error", async () => {
    await renderApp("ask");
    vi.spyOn(mockApi, "installModel").mockRejectedValue({
      kind: "other",
      code: "model_not_enough_disk_space",
      params: { needed: "156143483", available: "52000000" },
      message: "Not enough disk space to install the AI search model: 156143483 needed, 52000000 available",
    });
    const dialog = await screen.findByTestId("model-prompt");
    fireEvent.click(within(dialog).getByTestId("model-install"));
    const error = await within(dialog).findByTestId("model-error");
    expect(error).toHaveAttribute("data-code", "model_not_enough_disk_space");
    expect(error).toHaveTextContent("156.1 MB needed, 52.0 MB available");
  });

  it("Never closes it and stores the choice; Not now closes it", async () => {
    await renderApp("ask");
    fireEvent.click(within(await screen.findByTestId("model-prompt")).getByTestId("model-never"));
    await waitFor(() => expect(screen.queryByTestId("model-prompt")).toBeNull());
    await waitFor(async () => expect((await mockApi.getModelStatus()).prompt).toBe("never"));

    resetMock({ model: "ask" });
    resetStore();
    await act(async () => {
      await useStore.getState().init();
    });
    fireEvent.click(within(await screen.findByTestId("model-prompt")).getByTestId("model-later"));
    expect(screen.queryByTestId("model-prompt")).toBeNull();
    expect((await mockApi.getModelStatus()).prompt).toBe("ask");
  });

  it("in French", async () => {
    setLang("fr");
    await renderApp("ask");
    const dialog = await screen.findByTestId("model-prompt");
    expect(within(dialog).getByRole("heading", { name: "Activer la recherche IA avec un modèle local ?" })).toBeInTheDocument();
    expect(within(dialog).getByTestId("model-prompt-what")).toHaveTextContent(
      /^Mbox Viewer pourra alors retrouver les messages qui parlent d'un sujet même s'ils ne contiennent pas les mots que vous tapez, en français comme en anglais, et proposer des messages similaires plus pertinents\.$/,
    );
    expect(within(dialog).getByTestId("model-prompt-size")).toHaveTextContent(
      /^Il faut pour cela un téléchargement unique de 149 Mo\. Le modèle est enregistré dans le dossier de données de l'application sur cet ordinateur, et vous pouvez le supprimer à tout moment dans les Paramètres\.$/,
    );
    expect(within(dialog).getByTestId("model-prompt-privacy")).toHaveTextContent(
      /^Après ce téléchargement, le modèle fonctionne hors connexion, et la recherche IA n'envoie rien sur Internet\.$/,
    );
    expect(within(dialog).getAllByRole("button").map((b) => b.textContent)).toEqual(["Paramètres", "Jamais", "Plus tard", "Installer"]);
  });
});

/** The rows of the examples block: the query of each row, then the subjects that it finds. */
function exampleRows(block: HTMLElement) {
  return within(block)
    .getAllByTestId("model-example")
    .map((row) => [
      within(row).getByTestId("model-example-query").textContent,
      ...within(row)
        .getAllByTestId("model-example-subject")
        .map((s) => s.textContent),
    ]);
}

describe("the other AI option in the proposal: the MCP server (local model)", () => {
  it("after the privacy paragraph, names the external agents and where their reads go", async () => {
    await renderApp("ask");
    const dialog = await screen.findByTestId("model-prompt");
    const note = within(dialog).getByTestId("model-prompt-mcp");
    const privacy = within(dialog).getByTestId("model-prompt-privacy");
    expect(privacy.compareDocumentPosition(note) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(note).toHaveTextContent(
      /^To let an external AI agent read your mail instead \(Claude Desktop, Claude Code or another MCP client\), enable the MCP server in Settings\. What that agent reads is sent to its model provider \(Anthropic for Claude, or another\), unlike AI search, which stays on this computer\.$/,
    );
    expect(within(note).getByRole("button", { name: "Settings" })).toBeInTheDocument();
  });

  it("in French", async () => {
    setLang("fr");
    await renderApp("ask");
    const note = within(await screen.findByTestId("model-prompt")).getByTestId("model-prompt-mcp");
    expect(note).toHaveTextContent(
      /^Pour laisser un agent IA externe lire votre courrier \(Claude Desktop, Claude Code ou un autre client MCP\), activez le serveur MCP dans les Paramètres\. Ce que cet agent lit est transmis à son fournisseur de modèle \(Anthropic pour Claude, ou un autre\), contrairement à la recherche IA, qui reste sur cet ordinateur\.$/,
    );
    expect(within(note).getByRole("button", { name: "Paramètres" })).toBeInTheDocument();
  });

  it("Settings closes the dialog and opens the Settings on the MCP section, its Enable checkbox focused", async () => {
    await renderApp("ask");
    const dialog = await screen.findByTestId("model-prompt");
    fireEvent.click(within(dialog).getByTestId("model-mcp-settings"));
    expect(screen.queryByTestId("model-prompt")).toBeNull();
    const settings = await screen.findByTestId("settings-dialog");
    const enable = within(within(settings).getByTestId("mcp-enable")).getByRole("checkbox");
    await waitFor(() => expect(enable).toHaveFocus());
    expect(useStore.getState().settingsSection).toBe("mcp");
    // the proposal is closed for this start only: no answer was stored
    expect((await mockApi.getModelStatus()).prompt).toBe("ask");
    // the gear button reopens the last tab, focused on the tab itself
    fireEvent.click(within(settings).getByRole("button", { name: "Close" }));
    fireEvent.click(screen.getByTestId("settings-button"));
    const again = await screen.findByTestId("settings-dialog");
    expect(useStore.getState().settingsSection).toBe("mcp");
    await waitFor(() => expect(within(again).getByRole("tab", { name: "MCP server" })).toHaveFocus());
  });

  it("stays in the dialog while the download runs, and Settings leaves the download running", async () => {
    await renderApp("ask");
    const dialog = await screen.findByTestId("model-prompt");
    vi.useFakeTimers();
    await act(async () => {
      fireEvent.click(within(dialog).getByTestId("model-install"));
    });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(450);
    });
    expect(within(dialog).getByTestId("model-progress")).toBeInTheDocument();
    fireEvent.click(within(within(dialog).getByTestId("model-prompt-mcp")).getByRole("button", { name: "Settings" }));
    expect(screen.queryByTestId("model-prompt")).toBeNull();
    expect(screen.getByTestId("settings-dialog")).toBeInTheDocument();
    expect(useStore.getState().modelStatus?.state).toBe("downloading");
    await finishDownload();
    expect(useStore.getState().modelStatus?.state).toBe("installed");
  });
});

describe("examples of the proposal (local model)", () => {
  it("between the first paragraph and the size: You type / it also finds, three rows and the exact-words note", async () => {
    await renderApp("ask");
    const dialog = await screen.findByTestId("model-prompt");
    const block = within(dialog).getByTestId("model-prompt-examples");
    // order in the dialog: what it enables, the examples, then the size
    const what = within(dialog).getByTestId("model-prompt-what");
    const size = within(dialog).getByTestId("model-prompt-size");
    expect(what.compareDocumentPosition(block) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(block.compareDocumentPosition(size) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(within(block).getByRole("heading", { name: "You type / it also finds" })).toBeInTheDocument();
    expect(block).toHaveAccessibleName("You type / it also finds");
    expect(exampleRows(block)).toEqual([
      ["March invoice", "Facture de mars", "Invoice for March services", "Your payment of 03/2026"],
      ["wifi connection problem", "Le routeur ne répond plus", "Can't connect to the network", "Box en panne depuis hier"],
      ["dentist appointment", "Rappel : consultation du 12 mai", "Dental appointment confirmation"],
    ]);
    expect(within(block).getByTestId("model-examples-note")).toHaveTextContent(
      /^Exact words still come first: an order number or an address is found as before\.$/,
    );
    // the drawing is decorative: hidden from assistive technologies, it shows the first example
    const drawing = within(block).getByTestId("model-illustration");
    expect(drawing).toHaveAttribute("aria-hidden", "true");
    expect(drawing).toHaveTextContent("March invoice");
    for (const subject of ["Facture de mars", "Invoice for March services", "Your payment of 03/2026"]) expect(drawing).toHaveTextContent(subject);
    expect(drawing.querySelector("linearGradient, radialGradient")).toBeNull();
  });

  it("in French", async () => {
    setLang("fr");
    await renderApp("ask");
    const block = within(await screen.findByTestId("model-prompt")).getByTestId("model-prompt-examples");
    expect(within(block).getByRole("heading", { name: "Vous tapez / il trouve aussi" })).toBeInTheDocument();
    expect(exampleRows(block)).toEqual([
      ["facture de mars", "March invoice", "Invoice for March services", "Votre règlement du 03/2026"],
      ["problème de connexion wifi", "Can't connect to the network", "Le routeur ne répond plus", "Box en panne depuis hier"],
      ["rendez-vous chez le dentiste", "Dental appointment confirmation", "Rappel : consultation du 12 mai"],
    ]);
    expect(within(block).getByTestId("model-examples-note")).toHaveTextContent(
      /^Les mots exacts restent en tête : un numéro de commande ou une adresse se retrouvent comme avant\.$/,
    );
    expect(within(block).getByTestId("model-illustration")).toHaveTextContent("facture de mars");
  });

  it("stay visible while the download runs, also in the dialog opened by the AI search button", async () => {
    await renderApp("not_installed");
    fireEvent.click(screen.getByTestId("semantic-toggle"));
    const dialog = await screen.findByTestId("model-prompt");
    expect(within(dialog).getByTestId("model-prompt-examples")).toBeInTheDocument();
    vi.useFakeTimers();
    await act(async () => {
      fireEvent.click(within(dialog).getByTestId("model-install"));
    });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(450);
    });
    expect(within(dialog).getByTestId("model-progress")).toBeInTheDocument();
    const block = within(dialog).getByTestId("model-prompt-examples");
    expect(within(block).getAllByTestId("model-example")).toHaveLength(3);
    expect(within(block).getByTestId("model-examples-note")).toBeInTheDocument();
    await finishDownload();
    expect(screen.queryByTestId("model-prompt")).toBeNull();
  });
});

describe("settings section of the local model (local model)", () => {
  it("not installed: size, Install with progress, then the installed date and Remove", async () => {
    await renderApp();
    vi.useFakeTimers();
    const section = openSettings();
    expect(within(section).getByText("Local model")).toBeInTheDocument();
    expect(within(section).getByTestId("model-status-line")).toHaveTextContent("Not installed. The download is 149 MB.");
    expect(within(section).queryByTestId("model-folder")).toBeNull();
    expect(within(section).getByText(/potion-multilingual-128M by The Minish Lab \(MIT licence\)/)).toBeInTheDocument();
    await act(async () => {
      fireEvent.click(within(section).getByTestId("model-settings-install"));
    });
    expect(within(section).getByRole("progressbar")).toBeInTheDocument();
    expect(within(section).getByTestId("model-settings-cancel")).toBeInTheDocument();
    await finishDownload();
    expect(within(section).getByTestId("model-status-line")).toHaveTextContent(/^Installed on .+\. The model uses 149 MB in the app data folder\.$/);
    expect(within(section).queryByTestId("model-settings-install")).toBeNull();
    expect(within(section).getByTestId("model-remove")).toBeInTheDocument();
    expect(within(section).getByTestId("model-folder")).toHaveTextContent(`The model is stored in ${MOCK_MODEL_DIR}.`);
  });

  it("Remove asks first, then removes the model and Meaning offers the installation again", async () => {
    await renderApp("installed");
    expect(screen.getByTestId("semantic-toggle")).toHaveAttribute("aria-pressed", "false");
    const section = openSettings();
    fireEvent.click(within(section).getByTestId("model-remove"));
    const confirm = within(section).getByTestId("model-remove-confirm");
    expect(confirm).toHaveTextContent("Remove the model and the prepared data of every mailbox?");
    // Escape backs out of the confirmation only
    fireEvent.keyDown(within(confirm).getByRole("button", { name: "Cancel" }), { key: "Escape" });
    expect(within(section).queryByTestId("model-remove-confirm")).toBeNull();
    expect(screen.getByTestId("settings-dialog")).toBeInTheDocument();
    fireEvent.click(within(section).getByTestId("model-remove"));
    fireEvent.click(within(section).getByTestId("model-remove-yes"));
    await waitFor(() => expect(within(section).getByTestId("model-status-line")).toHaveTextContent("Not installed."));
    expect(screen.getByTestId("semantic-toggle")).toHaveAttribute("data-state", "available");
    expect(screen.getByTestId("semantic-toggle")).not.toHaveAttribute("aria-pressed");
  });

  it("an unreadable model offers Download again (reinstall_model)", async () => {
    resetMock({ model: "installed" });
    const status = await mockApi.getModelStatus();
    vi.spyOn(mockApi, "getModelStatus").mockResolvedValue({
      ...status,
      state: "failed",
      error: {
        kind: "other",
        code: "model_unreadable",
        params: {},
        message: "The AI search model cannot be read: download it again in Settings",
      },
    });
    const reinstall = vi.spyOn(mockApi, "reinstallModel");
    await renderApp("installed");
    const section = openSettings();
    expect(within(section).getByTestId("model-error")).toHaveTextContent(
      /^The AI search model can't be read\. Download it again in Settings\.$/,
    );
    const button = within(section).getByTestId("model-settings-install");
    expect(button).toHaveTextContent("Download again");
    fireEvent.click(button);
    await waitFor(() => expect(reinstall).toHaveBeenCalledTimes(1));
  });

  it("the startup proposal checkbox calls set_model_prompt", async () => {
    await renderApp();
    const spy = vi.spyOn(mockApi, "setModelPrompt");
    const section = openSettings();
    const box = within(section).getByRole("checkbox", { name: "Suggest the installation at startup" });
    expect(box).not.toBeChecked();
    fireEvent.click(box);
    await waitFor(() => expect(box).toBeChecked());
    expect(spy).toHaveBeenCalledWith("ask");
    fireEvent.click(box);
    await waitFor(() => expect(box).not.toBeChecked());
    expect(spy).toHaveBeenLastCalledWith("never");
  });

  it("shows how many mailboxes are prepared and the live progress of the running one", async () => {
    await renderApp("installed");
    const [first] = useStore.getState().mailboxes;
    const second = { ...first, id: "0123456789abcdef" };
    const section = openSettings();
    // no mailbox carries preparation data: no line
    expect(within(section).queryByTestId("model-preparation")).toBeNull();
    act(() => {
      useStore.getState().applyMailboxUpdate({
        ...first,
        semantic: { state: "ready", done: first.message_count, total: first.message_count, failed: 0, reason: null },
      });
      useStore.getState().applyMailboxUpdate({
        ...second,
        name: "Inbox",
        semantic: { state: "running", done: 0, total: 50000, failed: 0, reason: null },
      });
      useStore.getState().applyEmbeddingProgress({ mailbox_id: second.id, phase: "embedding", done: 12000, total: 50000 });
    });
    const preparation = within(section).getByTestId("model-preparation");
    expect(preparation).toHaveTextContent("Prepared: 1 of 2 mailboxes.");
    expect(preparation).toHaveTextContent("Inbox: 12,000 of 50,000 messages.");
    act(() => {
      useStore.getState().applyEmbeddingProgress({ mailbox_id: second.id, phase: "done", done: 50000, total: 50000 });
      useStore.getState().applyMailboxUpdate({
        ...second,
        name: "Inbox",
        semantic: { state: "ready", done: 50000, total: 50000, failed: 0, reason: null },
      });
    });
    expect(within(section).getByTestId("model-preparation")).toHaveTextContent(/^Prepared: 2 of 2 mailboxes\.$/);
  });

  it("names a mailbox whose preparation stopped, in French too", async () => {
    await renderApp("installed");
    const [first] = useStore.getState().mailboxes;
    act(() => {
      setLang("fr");
      useStore.getState().applyMailboxUpdate({
        ...first,
        name: "Archives",
        semantic: { state: "failed", done: 10, total: 12000, failed: 0, reason: "not_enough_disk_space" },
      });
    });
    const section = openSettings();
    const preparation = within(section).getByTestId("model-preparation");
    expect(preparation).toHaveTextContent("Archives : la préparation s'est arrêtée à 10 sur 12 000 messages.");
  });

  it("hidden when the backend cannot tell the model status", async () => {
    vi.spyOn(mockApi, "getModelStatus").mockRejectedValue(new Error("unknown command get_model_status"));
    await renderApp();
    expect(screen.queryByTestId("semantic-toggle")).toBeNull();
    fireEvent.click(screen.getByTestId("settings-button"));
    fireEvent.click(screen.getByTestId("settings-tab-ai"));
    expect(screen.queryByTestId("model-section")).toBeNull();
    fireEvent.click(screen.getByTestId("settings-tab-mcp"));
    expect(screen.getByTestId("mcp-section")).toBeInTheDocument();
  });
});

describe("Meaning toggle of the search bar (local model)", () => {
  it("with its tooltip; on, a French word finds English messages marked By meaning", async () => {
    await renderApp("installed");
    const toggle = screen.getByTestId("semantic-toggle");
    expect(toggle).toHaveAttribute("data-state", "installed");
    expect(toggle).not.toHaveAttribute("aria-haspopup");
    expect(toggle).toHaveAccessibleName("AI search");
    expect(toggle).toHaveAttribute("title", "Also find messages about the same topic, in French or English");
    await act(async () => {
      await useStore.getState().runSearch("facture");
    });
    expect(screen.queryAllByTestId("message-row")).toHaveLength(0);
    fireEvent.click(toggle);
    expect(toggle).toHaveAttribute("aria-pressed", "true");
    await waitFor(() => expect(screen.getAllByTestId("message-row").length).toBeGreaterThan(0));
    const badges = screen.getAllByTestId("semantic-match");
    expect(badges.length).toBe(screen.getAllByTestId("message-row").length);
    expect(badges[0]).toHaveTextContent("By meaning");
    expect(screen.getAllByTestId("message-row").some((r) => /invoice/i.test(r.textContent ?? ""))).toBe(true);
    fireEvent.click(toggle);
    expect(toggle).toHaveAttribute("aria-pressed", "false");
    await waitFor(() => expect(screen.queryAllByTestId("message-row")).toHaveLength(0));
  });

  it("not installed: always visible, not a toggle, its tooltip gives the size, and a click opens the install dialog", async () => {
    await renderApp();
    vi.useFakeTimers();
    const toggle = screen.getByTestId("semantic-toggle");
    expect(toggle).toHaveAccessibleName("AI search");
    expect(toggle).toHaveAttribute("title", "AI search: install the local model (149 MB, once)");
    expect(toggle).not.toHaveAttribute("aria-pressed");
    expect(toggle).toHaveAttribute("aria-haspopup", "dialog");
    expect(toggle).toBeEnabled();
    fireEvent.click(toggle);
    const dialog = screen.getByTestId("model-prompt");
    expect(within(dialog).getByRole("heading", { name: "Enable AI search with a local model?" })).toBeInTheDocument();
    expect(within(dialog).getAllByRole("button").map((b) => b.textContent)).toEqual(["Settings", "Never", "Not now", "Install"]);
    // the search does not change: no meaning search without the model
    expect(useStore.getState().semantic).toBe(false);
    await act(async () => {
      fireEvent.click(within(dialog).getByTestId("model-install"));
    });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(450);
    });
    expect(within(dialog).getByRole("progressbar", { name: "Download of the model" })).toBeInTheDocument();
    expect(within(dialog).getByTestId("model-cancel")).toBeInTheDocument();
    await finishDownload();
    expect(screen.queryByTestId("model-prompt")).toBeNull();
    expect(toggle).toHaveAttribute("data-state", "installed");
    expect(toggle).toHaveAttribute("aria-pressed", "false");
    expect(toggle).not.toHaveAttribute("aria-haspopup");
    expect(toggle).toHaveAttribute("title", "Also find messages about the same topic, in French or English");
    fireEvent.click(toggle);
    expect(toggle).toHaveAttribute("aria-pressed", "true");
    expect(screen.queryByTestId("model-prompt")).toBeNull();
  });

  it("while an install runs: a small progress, and a click opens the dialog with the progress and Cancel", async () => {
    await renderApp();
    vi.useFakeTimers();
    const section = openSettings();
    // the Install button of Settings runs the same install
    await act(async () => {
      fireEvent.click(within(section).getByTestId("model-settings-install"));
    });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(450);
    });
    fireEvent.keyDown(screen.getByTestId("settings-dialog"), { key: "Escape" });
    expect(screen.queryByTestId("settings-dialog")).toBeNull();
    const toggle = screen.getByTestId("semantic-toggle");
    expect(toggle).toHaveAttribute("data-state", "installing");
    expect(toggle).not.toHaveAttribute("aria-pressed");
    expect(toggle).toHaveAttribute("title", expect.stringMatching(/^AI search: installing the local model \(\d+%\)$/));
    const mini = within(toggle).getByTestId("semantic-toggle-progress");
    expect(Number.parseFloat(mini.style.width)).toBeGreaterThan(0);
    fireEvent.click(toggle);
    const dialog = screen.getByTestId("model-prompt");
    expect(within(dialog).getByRole("progressbar", { name: "Download of the model" })).toBeInTheDocument();
    await act(async () => {
      fireEvent.click(within(dialog).getByTestId("model-cancel"));
    });
    expect(toggle).toHaveAttribute("data-state", "available");
    expect(within(dialog).getByTestId("model-install")).toHaveTextContent("Install");
  });

  it("after a failed install: still offers the installation, and the dialog shows the failure", async () => {
    await renderApp();
    vi.useFakeTimers();
    mockModel.failNext("model_download_failed", { error: "timed out" });
    await act(async () => {
      await useStore.getState().installModel();
    });
    await finishDownload();
    expect(useStore.getState().modelStatus?.state).toBe("failed");
    const toggle = screen.getByTestId("semantic-toggle");
    expect(toggle).toHaveAttribute("data-state", "available");
    expect(toggle).not.toHaveAttribute("aria-pressed");
    fireEvent.click(toggle);
    const dialog = screen.getByTestId("model-prompt");
    expect(within(dialog).getByTestId("model-error")).toHaveAttribute("data-code", "model_download_failed");
    expect(within(dialog).getByTestId("model-install")).toHaveTextContent("Try again");
  });

  it("in French: the tooltip of the installation", async () => {
    setLang("fr");
    await renderApp();
    const toggle = screen.getByTestId("semantic-toggle");
    expect(toggle).toHaveAccessibleName("Recherche IA");
    expect(toggle).toHaveAttribute("title", "Recherche IA : installer le modèle local (149 Mo, une fois)");
  });

  it("switches to relevance while on and brings back the previous sort, which stays the saved one", async () => {
    await renderApp("installed");
    act(() => useStore.getState().setSort("date_asc"));
    act(() => useStore.getState().setSemantic(true));
    expect(useStore.getState().sort).toBe("relevance");
    // another preference saved meanwhile keeps the sort of the user, not the forced relevance
    act(() => useStore.getState().toggleFacets());
    expect(JSON.parse(window.localStorage.getItem("mbox-viewer.prefs") ?? "{}")).toMatchObject({ sort: "date_asc" });
    act(() => useStore.getState().setSemantic(false));
    expect(useStore.getState().sort).toBe("date_asc");
    // a sort picked while Meaning is on is the choice of the user
    act(() => useStore.getState().setSemantic(true));
    act(() => useStore.getState().setSort("date_desc"));
    act(() => useStore.getState().setSemantic(false));
    expect(useStore.getState().sort).toBe("date_desc");
    expect(JSON.parse(window.localStorage.getItem("mbox-viewer.prefs") ?? "{}")).toMatchObject({ sort: "date_desc" });
  });
});
