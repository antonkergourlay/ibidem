import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { mockApi, mockModel, resetMock } from "./api/mock";
import type { MockModelPreset } from "./api/mockModel";
import { setLang } from "./i18n";
import { MODEL_PROMPT_SNOOZE_SECONDS, connectBackendEvents, resetStore, useStore } from "./store";

const s = () => useStore.getState();
let off: (() => void) | null = null;

async function start(options: { model?: MockModelPreset; empty?: boolean } = {}) {
  off?.();
  off = null;
  resetMock(options);
  resetStore();
  off = await connectBackendEvents();
  await s().init();
}

beforeEach(() => setLang("en"));

afterEach(() => {
  off?.();
  off = null;
  vi.useRealTimers();
  vi.restoreAllMocks();
  resetMock();
  resetStore();
});

describe("store: startup proposal of the local model (local model)", () => {
  it("is shown once after list_mailboxes when the model is not installed and the proposal is wanted", async () => {
    await start({ model: "ask" });
    expect(s().modelStatus?.state).toBe("not_installed");
    expect(s().modelStatus?.download_bytes).toBe(148_708_079);
    expect(s().modelPromptOpen).toBe(true);
    await s().answerModelPrompt("close");
    expect(s().modelPromptOpen).toBe(false);
    // at most once per start
    await s().init();
    expect(s().modelPromptOpen).toBe(false);
  });

  it("is not shown with prompt never, without any mailbox, or when the model is installed", async () => {
    await start();
    expect(s().modelStatus?.prompt).toBe("never");
    expect(s().modelPromptOpen).toBe(false);
    await start({ model: "ask", empty: true });
    expect(s().modelPromptOpen).toBe(false);
    await start({ model: "installed" });
    expect(s().modelPromptOpen).toBe(false);
  });

  it("is not shown while an install runs", async () => {
    vi.useFakeTimers();
    resetMock({ model: "ask" });
    await mockApi.installModel();
    resetStore();
    await s().init();
    expect(s().modelStatus?.state).toBe("downloading");
    expect(s().modelPromptOpen).toBe(false);
  });

  it("Not now postpones it by 7 days through set_model_prompt(ask, snoozedUntil)", async () => {
    await start({ model: "ask" });
    const spy = vi.spyOn(mockApi, "setModelPrompt");
    const now = Math.floor(Date.now() / 1000);
    await s().answerModelPrompt("later");
    expect(s().modelPromptOpen).toBe(false);
    expect(spy).toHaveBeenCalledWith("ask", expect.any(Number));
    const until = s().modelStatus?.snoozed_until ?? 0;
    expect(until).toBeGreaterThanOrEqual(now + MODEL_PROMPT_SNOOZE_SECONDS);
    expect(until).toBeLessThan(now + MODEL_PROMPT_SNOOZE_SECONDS + 60);
    expect((await mockApi.getModelStatus()).snoozed_until).toBe(until);
    resetStore();
    await s().init();
    expect(s().modelPromptOpen).toBe(false);
    // once the 7 days are over, it comes back
    await mockApi.setModelPrompt("ask", now - 1);
    resetStore();
    await s().init();
    expect(s().modelPromptOpen).toBe(true);
  });

  it("Never stores prompt never through set_model_prompt", async () => {
    await start({ model: "ask" });
    const spy = vi.spyOn(mockApi, "setModelPrompt");
    await s().answerModelPrompt("never");
    expect(spy).toHaveBeenCalledWith("never");
    expect(s().modelPromptOpen).toBe(false);
    expect(s().modelStatus?.prompt).toBe("never");
    expect((await mockApi.getModelStatus()).prompt).toBe("never");
  });

  it("a new user without any mailbox at start: proposed once the first opened mailbox is ready", async () => {
    vi.useFakeTimers();
    await start({ model: "ask", empty: true });
    expect(s().mailboxes).toEqual([]);
    expect(s().modelPromptOpen).toBe(false);
    await s().openMailbox("/Users/emma/Mail/Work.mbox");
    // not during the indexing: the user waits for the mailbox first
    expect(s().mailboxes[0]?.status).toBe("indexing");
    expect(s().modelPromptOpen).toBe(false);
    await vi.runAllTimersAsync();
    expect(s().mailboxes[0]?.status).toBe("ready");
    expect(s().modelPromptOpen).toBe(true);
    // still once per start: a second mailbox does not bring it back
    await s().answerModelPrompt("close");
    await s().openMailbox("/Users/emma/Mail/Personal.mbox");
    await vi.runAllTimersAsync();
    expect(s().mailboxes).toHaveLength(2);
    expect(s().modelPromptOpen).toBe(false);
  });

  it("an opened mailbox does not bring it back when it was shown at start, snoozed, refused or installed", async () => {
    vi.useFakeTimers();
    const openAndIndex = async (path: string) => {
      await s().openMailbox(path);
      await vi.runAllTimersAsync();
      expect(s().mailboxes.find((m) => m.path === path)?.status).toBe("ready");
    };
    // shown at start (registered mailboxes), then dismissed
    await start({ model: "ask" });
    expect(s().modelPromptOpen).toBe(true);
    await s().answerModelPrompt("close");
    await openAndIndex("/Users/emma/Mail/Work.mbox");
    expect(s().modelPromptOpen).toBe(false);

    await start({ model: "ask", empty: true });
    await mockApi.setModelPrompt("ask", Math.floor(Date.now() / 1000) + 3600);
    await s().loadModelStatus();
    await openAndIndex("/Users/emma/Mail/Work.mbox");
    expect(s().modelPromptOpen).toBe(false);

    await start({ model: "not_installed", empty: true });
    expect(s().modelStatus?.prompt).toBe("never");
    await openAndIndex("/Users/emma/Mail/Work.mbox");
    expect(s().modelPromptOpen).toBe(false);

    await start({ model: "installed", empty: true });
    await openAndIndex("/Users/emma/Mail/Work.mbox");
    expect(s().modelPromptOpen).toBe(false);
  });

  it("a mailbox ready while an install runs does not bring it back", async () => {
    vi.useFakeTimers();
    await start({ model: "ask", empty: true });
    await s().installModel();
    expect(s().modelStatus?.state).toBe("downloading");
    await s().openMailbox("/Users/emma/Mail/Work.mbox");
    const [opened] = s().mailboxes;
    expect(opened).toBeDefined();
    if (opened) s().applyMailboxUpdate({ ...opened, status: "ready" });
    expect(s().modelPromptOpen).toBe(false);
  });

  it("not over another dialog: a mailbox ready while Settings are open leaves the proposal for later", async () => {
    vi.useFakeTimers();
    await start({ model: "ask", empty: true });
    await s().openMailbox("/Users/emma/Mail/Work.mbox");
    s().setSettingsOpen(true);
    await vi.runAllTimersAsync();
    expect(s().mailboxes[0]?.status).toBe("ready");
    expect(s().modelPromptOpen).toBe(false);
    s().setSettingsOpen(false);
    await s().openMailbox("/Users/emma/Mail/Personal.mbox");
    await vi.runAllTimersAsync();
    expect(s().modelPromptOpen).toBe(true);
  });

  it("the Meaning button opens the same dialog at any time, even after the proposal of this start", async () => {
    await start({ model: "ask" });
    await s().answerModelPrompt("close");
    s().showModelDialog();
    expect(s().modelPromptOpen).toBe(true);
    await s().answerModelPrompt("close");
    // a backend without the local model: nothing to show
    resetMock({ model: "ask" });
    resetStore();
    vi.spyOn(mockApi, "getModelStatus").mockRejectedValue({ kind: "other", message: "unknown command", code: null, params: {} });
    await s().init();
    s().showModelDialog();
    expect(s().modelPromptOpen).toBe(false);
  });

  it("a backend that cannot tell the model status: no proposal, no meaning search, search unchanged", async () => {
    resetMock({ model: "ask" });
    resetStore();
    vi.spyOn(mockApi, "getModelStatus").mockRejectedValue({ kind: "other", message: "unknown command", code: null, params: {} });
    const search = vi.spyOn(mockApi, "search");
    await s().init();
    expect(s().modelStatus).toBeNull();
    expect(s().modelPromptOpen).toBe(false);
    expect(s().toasts).toEqual([]);
    expect(s().searchStatus).toBe("ready");
    s().setSemantic(true);
    await vi.waitFor(() => expect(search).toHaveBeenCalledTimes(2));
    // the mode is never sent while the model is not installed
    for (const call of search.mock.calls) expect(call).toHaveLength(5);
  });
});

describe("store: installing and removing the local model (local model)", () => {
  it("install: progress through model-status events, then a success toast and the dialog closes", async () => {
    vi.useFakeTimers();
    await start({ model: "ask" });
    expect(await s().installModel()).toBe(true);
    expect(s().modelStatus?.state).toBe("downloading");
    expect(s().modelPromptOpen).toBe(true);
    await vi.advanceTimersByTimeAsync(350);
    expect(s().modelStatus?.state).toBe("downloading");
    expect(s().modelStatus?.bytes_done).toBeGreaterThan(0);
    await vi.runAllTimersAsync();
    expect(s().modelStatus?.state).toBe("installed");
    expect(s().modelPromptOpen).toBe(false);
    expect(s().toasts.map((x) => x.message)).toContain(
      "The AI search model is installed. Turn on AI search in the search bar to use it.",
    );
  });

  it("an install refused at once keeps its coded error in modelError", async () => {
    await start({ model: "ask" });
    vi.spyOn(mockApi, "installModel").mockRejectedValue({
      kind: "other",
      code: "model_not_enough_disk_space",
      params: { needed: "156143483", available: "1000" },
      message: "Not enough disk space to install the AI search model: 156143483 needed, 1000 available",
    });
    expect(await s().installModel()).toBe(false);
    expect(s().modelError?.code).toBe("model_not_enough_disk_space");
    expect(s().modelPromptOpen).toBe(true);
  });

  it("a failed download: shown by the open dialog, reported as a toast otherwise", async () => {
    vi.useFakeTimers();
    await start({ model: "ask" });
    mockModel.failNext("model_checksum_mismatch", { file: "model.safetensors" });
    await s().installModel();
    await vi.runAllTimersAsync();
    expect(s().modelStatus?.state).toBe("failed");
    expect(s().modelStatus?.error?.code).toBe("model_checksum_mismatch");
    expect(s().toasts).toEqual([]);

    await s().answerModelPrompt("close");
    mockModel.failNext("model_download_failed", { error: "timed out" });
    await s().installModel();
    await vi.runAllTimersAsync();
    expect(s().toasts.map((x) => x.message)).toEqual(["The download of the AI search model failed: timed out"]);
  });

  it("fallback: after a 404 on the usual copy, install(true) downloads the original model (531 MB)", async () => {
    vi.useFakeTimers();
    await start({ model: "ask" });
    mockModel.failNext("model_download_failed", { error: "HTTP 404" }, true);
    await s().installModel();
    await vi.runAllTimersAsync();
    expect(s().modelStatus).toMatchObject({ state: "failed", fallback_available: true });
    const spy = vi.spyOn(mockApi, "installModel");
    expect(await s().installModel(true)).toBe(true);
    expect(spy).toHaveBeenCalledWith(true);
    expect(s().modelStatus).toMatchObject({ state: "downloading", download_bytes: 530_977_691 });
    await vi.runAllTimersAsync();
    expect(s().modelStatus).toMatchObject({ state: "installed", fallback_available: false });
  });

  it("Download again after model_unreadable goes through reinstall_model", async () => {
    vi.useFakeTimers();
    await start({ model: "installed" });
    const spy = vi.spyOn(mockApi, "reinstallModel");
    expect(await s().reinstallModel()).toBe(true);
    expect(spy).toHaveBeenCalledTimes(1);
    expect(s().modelStatus?.state).toBe("downloading");
    await vi.runAllTimersAsync();
    expect(s().modelStatus?.state).toBe("installed");
  });

  it("cancel stops the download", async () => {
    vi.useFakeTimers();
    await start({ model: "ask" });
    await s().installModel();
    await vi.advanceTimersByTimeAsync(250);
    await s().cancelModelInstall();
    expect(s().modelStatus?.state).toBe("not_installed");
    await vi.runAllTimersAsync();
    expect(s().modelStatus?.state).toBe("not_installed");
  });
});

describe("store: Meaning toggle (local model)", () => {
  it("on: hybrid mode sorted by relevance; off: keyword search without a mode", async () => {
    await start({ model: "installed" });
    await s().runSearch("facture");
    expect(s().total).toBe(0);
    const search = vi.spyOn(mockApi, "search");
    s().setSemantic(true);
    expect(s().semantic).toBe(true);
    expect(s().sort).toBe("relevance");
    await vi.waitFor(() => expect(s().total).toBeGreaterThan(0));
    expect(search).toHaveBeenLastCalledWith(s().activeMailboxId, "facture", 0, 50, "relevance", "hybrid");
    expect(s().results.every((m) => m.semantic_match === true)).toBe(true);
    expect(window.sessionStorage.getItem("mbox-viewer.semantic")).toBe("1");

    // the next pages use the same mode
    useStore.setState({ pageSize: 2 });
    await s().runSearch("facture");
    await s().loadMore();
    expect(search.mock.calls[search.mock.calls.length - 1]?.[5]).toBe("hybrid");

    s().setSemantic(false);
    await vi.waitFor(() => expect(s().total).toBe(0));
    expect(search.mock.calls[search.mock.calls.length - 1]).toHaveLength(5);
    expect(window.sessionStorage.getItem("mbox-viewer.semantic")).toBeNull();
  });

  it("the toggle is kept for the session", async () => {
    window.sessionStorage.setItem("mbox-viewer.semantic", "1");
    resetMock({ model: "installed" });
    resetStore();
    expect(s().semantic).toBe(true);
    const search = vi.spyOn(mockApi, "search");
    await s().init();
    expect(search.mock.calls[0]?.[5]).toBe("hybrid");
  });

  it("removing the model turns the toggle off and searches again by keywords", async () => {
    await start({ model: "installed" });
    s().setSemantic(true);
    await s().runSearch("facture");
    expect(s().total).toBeGreaterThan(0);
    await s().uninstallModel();
    expect(s().semantic).toBe(false);
    expect(s().modelStatus?.state).toBe("not_installed");
    await vi.waitFor(() => expect(s().total).toBe(0));
    expect(s().toasts.map((x) => x.message)).toContain("The AI search model was removed.");
  });
});
