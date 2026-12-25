import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { mockApi, mockUpdate, resetMock } from "./api/mock";
import { MOCK_APP_VERSION, MOCK_LATEST_VERSION, MOCK_RELEASE_URL } from "./api/mockUpdate";
import type { UpdateSettings } from "./api/types";
import { setLang } from "./i18n";
import { resetStore, useStore } from "./store";

const s = () => useStore.getState();
const NOW = Date.UTC(2026, 11, 7, 12, 0, 0);
const PROMPT = { version: MOCK_LATEST_VERSION, url: MOCK_RELEASE_URL, current: MOCK_APP_VERSION };

/** Stores the update settings in the mock and loads them into the store, as at startup. */
async function withUpdates(patch: Partial<UpdateSettings>): Promise<void> {
  const settings = await mockApi.getSettings();
  await mockApi.setSettings({ ...settings, updates: { ...settings.updates, ...patch } });
  await s().loadSettings();
}

beforeEach(() => {
  setLang("en");
  window.localStorage.clear();
  vi.useFakeTimers();
  vi.setSystemTime(NOW);
  resetMock();
  resetStore();
});

afterEach(() => {
  resetStore();
  vi.useRealTimers();
  vi.restoreAllMocks();
  window.localStorage.clear();
  resetMock();
});

describe("store: startup update check", () => {
  it("the startup check runs 5 s after init and announces a newer version", async () => {
    await withUpdates({ check: true });
    const startup = vi.spyOn(mockApi, "startupUpdateCheck");
    await s().init();
    // a second init (React StrictMode) does not schedule a second check
    await s().init();
    await vi.advanceTimersByTimeAsync(4_999);
    expect(startup).not.toHaveBeenCalled();
    expect(s().updatePrompt).toBeNull();
    await vi.advanceTimersByTimeAsync(1);
    expect(startup).toHaveBeenCalledTimes(1);
    expect(s().updatePrompt).toEqual(PROMPT);
    expect(s().pendingUpdate).toBeNull();
    // the Updates tab shows what the startup check found
    expect(s().updateCheck).toMatchObject({ latest: MOCK_LATEST_VERSION, newer: true });
    expect(s().updateChecking).toBe(false);
    await vi.advanceTimersByTimeAsync(60_000);
    expect(startup).toHaveBeenCalledTimes(1);
  });

  it("with the update check off, nothing is announced and no request is made", async () => {
    const check = vi.spyOn(mockUpdate, "check");
    await s().init();
    await vi.advanceTimersByTimeAsync(5_000);
    expect(check).not.toHaveBeenCalled();
    expect(s().updatePrompt).toBeNull();
    expect(s().pendingUpdate).toBeNull();
    expect(s().updateCheck).toBeNull();
  });

  it("a version that is not newer, or a failed check, announces nothing and says nothing", async () => {
    await withUpdates({ check: true });
    mockUpdate.set("none");
    await s().init();
    await vi.advanceTimersByTimeAsync(5_000);
    expect(s().updatePrompt).toBeNull();
    expect(s().updateCheck).toMatchObject({ newer: false });

    // a day later (the mock keeps `last_checked`, like the backend)
    resetStore();
    vi.setSystemTime(NOW + 86_400_000);
    mockUpdate.set("failed");
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
    await s().init();
    await vi.advanceTimersByTimeAsync(5_000);
    expect(warn).toHaveBeenCalled();
    expect(s().updatePrompt).toBeNull();
    expect(s().pendingUpdate).toBeNull();
    expect(s().updateCheck).toBeNull();
    expect(s().toasts).toHaveLength(0);
  });

  it("a skipped version is not announced", async () => {
    await withUpdates({ check: true, skipped: MOCK_LATEST_VERSION });
    await s().init();
    await vi.advanceTimersByTimeAsync(5_000);
    expect(s().updatePrompt).toBeNull();
    expect(s().pendingUpdate).toBeNull();
  });

  it("a check turned off while the request is in flight announces nothing", async () => {
    await withUpdates({ check: true });
    let release: () => void = () => {};
    const gate = new Promise<void>((resolve) => {
      release = resolve;
    });
    const real = mockApi.startupUpdateCheck.bind(mockApi);
    vi.spyOn(mockApi, "startupUpdateCheck").mockImplementation(async () => {
      const result = await real();
      await gate;
      return result;
    });
    await s().init();
    await vi.advanceTimersByTimeAsync(5_000);
    await s().setUpdateCheck(false);
    release();
    await vi.advanceTimersByTimeAsync(0);
    expect(s().settings.updates.check).toBe(false);
    // the request did find a newer version
    expect(s().updateCheck).toMatchObject({ latest: MOCK_LATEST_VERSION, newer: true });
    expect(s().updatePrompt).toBeNull();
    expect(s().pendingUpdate).toBeNull();
  });

  it("turning the check off drops a pending or shown announcement without writing skipped", async () => {
    await withUpdates({ check: true });
    await s().init();
    s().setSettingsOpen(true);
    await vi.advanceTimersByTimeAsync(5_000);
    expect(s().pendingUpdate).toEqual(PROMPT);
    await s().setUpdateCheck(false);
    expect(s().pendingUpdate).toBeNull();
    s().setSettingsOpen(false);
    expect(s().updatePrompt).toBeNull();

    await s().setUpdateCheck(true);
    useStore.setState({ updatePrompt: PROMPT });
    await s().setUpdateCheck(false);
    expect(s().updatePrompt).toBeNull();
    expect(s().pendingUpdate).toBeNull();
    expect(s().settings.updates.skipped).toBeNull();
    expect((await mockApi.getSettings()).updates.skipped).toBeNull();
  });

  it("resetStore cancels a scheduled check", async () => {
    await withUpdates({ check: true });
    const startup = vi.spyOn(mockApi, "startupUpdateCheck");
    await s().init();
    resetStore();
    await vi.advanceTimersByTimeAsync(5_000);
    expect(startup).not.toHaveBeenCalled();
  });
});

describe("store: the update prompt never covers another modal", () => {
  it("the prompt waits for an open modal (settings)", async () => {
    await withUpdates({ check: true });
    await s().init();
    s().setSettingsOpen(true);
    await vi.advanceTimersByTimeAsync(5_000);
    expect(s().updatePrompt).toBeNull();
    expect(s().pendingUpdate).toEqual(PROMPT);
    s().setSettingsOpen(false);
    expect(s().updatePrompt).toEqual(PROMPT);
    expect(s().pendingUpdate).toBeNull();
  });

  it("the prompt waits for the help, a dialog, the tag picker and the model prompt", async () => {
    await withUpdates({ check: true });
    await s().init();
    s().setHelpOpen(true);
    await vi.advanceTimersByTimeAsync(5_000);
    expect(s().updatePrompt).toBeNull();
    // the help closes on a dialog of another kind: still one modal open
    s().setHelpOpen(false);
    expect(s().updatePrompt).toEqual(PROMPT);

    useStore.setState({ updatePrompt: null, pendingUpdate: PROMPT, dialog: { kind: "new-tag", ids: [] } });
    s().closeDialog();
    expect(s().updatePrompt).toEqual(PROMPT);

    useStore.setState({ updatePrompt: null, pendingUpdate: PROMPT, tagPicker: { ids: [1], x: 0, y: 0 } });
    s().closeTagPicker();
    expect(s().updatePrompt).toEqual(PROMPT);

    useStore.setState({ updatePrompt: null, pendingUpdate: PROMPT, modelPromptOpen: true });
    await s().answerModelPrompt("close");
    expect(s().updatePrompt).toEqual(PROMPT);
  });

  it("opening the settings over the prompt hides it without writing skipped, and it comes back", async () => {
    await withUpdates({ check: true });
    await s().init();
    await vi.advanceTimersByTimeAsync(5_000);
    expect(s().updatePrompt).toEqual(PROMPT);
    s().setSettingsOpen(true);
    expect(s().updatePrompt).toBeNull();
    expect(s().pendingUpdate).toEqual(PROMPT);
    expect(s().settings.updates.skipped).toBeNull();
    expect((await mockApi.getSettings()).updates.skipped).toBeNull();
    s().setSettingsOpen(false);
    expect(s().updatePrompt).toEqual(PROMPT);
  });

  it("the model proposal does not open over the update prompt", async () => {
    resetMock({ model: "ask", empty: true });
    resetStore();
    await s().init();
    expect(s().modelStatus?.state).toBe("not_installed");
    useStore.setState({ updatePrompt: PROMPT });
    const mailbox = await mockApi.openMailbox("/tmp/a.mbox");
    s().applyMailboxUpdate({ ...mailbox, status: "ready" });
    expect(s().modelPromptOpen).toBe(false);
  });
});

describe("store: answering the update prompt", () => {
  it("Later and See the release write skipped; only See the release opens the url", async () => {
    const open = vi.spyOn(mockApi, "openExternal").mockResolvedValue();
    useStore.setState({ updatePrompt: PROMPT });
    await s().answerUpdatePrompt("later");
    expect(s().updatePrompt).toBeNull();
    expect(s().settings.updates.skipped).toBe(MOCK_LATEST_VERSION);
    expect((await mockApi.getSettings()).updates.skipped).toBe(MOCK_LATEST_VERSION);
    expect(open).not.toHaveBeenCalled();

    await withUpdates({ skipped: null });
    useStore.setState({ updatePrompt: PROMPT });
    await s().answerUpdatePrompt("see");
    expect(s().updatePrompt).toBeNull();
    expect(open).toHaveBeenCalledWith(MOCK_RELEASE_URL);
    expect((await mockApi.getSettings()).updates.skipped).toBe(MOCK_LATEST_VERSION);
  });
});
