import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { mockApi, mockUpdate, resetMock } from "./mock";
import { MOCK_APP_VERSION, MOCK_LATEST_VERSION, MOCK_RELEASE_URL } from "./mockUpdate";
import type { AppError } from "./types";

const NOW = Date.UTC(2026, 11, 7, 12, 0, 0);
const NOW_SECS = NOW / 1000;

async function turnCheckOn(): Promise<void> {
  const settings = await mockApi.getSettings();
  await mockApi.setSettings({ ...settings, updates: { ...settings.updates, check: true } });
}

beforeEach(() => {
  window.localStorage.clear();
  resetMock();
  vi.useFakeTimers();
  vi.setSystemTime(NOW);
});
afterEach(() => {
  vi.useRealTimers();
  window.localStorage.clear();
  resetMock();
});

describe("mock update check", () => {
  it("check answers newer by default, none and failed on request", async () => {
    expect(await mockApi.getAppVersion()).toBe(MOCK_APP_VERSION);
    expect(await mockApi.getUpdateStatus()).toBeNull();

    const newer = await mockApi.checkForUpdate();
    expect(newer).toEqual({
      current: "0.0.0-mock",
      latest: MOCK_LATEST_VERSION,
      url: MOCK_RELEASE_URL,
      newer: true,
      checked_at: NOW_SECS,
    });
    expect(MOCK_LATEST_VERSION).toBe("0.0.1");
    expect(MOCK_RELEASE_URL).toBe("https://github.com/baptgb/mbox-viewer/releases/tag/v0.0.1");
    expect(await mockApi.getUpdateStatus()).toEqual(newer);
    // like the backend, every check writes `last_checked`, even with the setting off
    expect((await mockApi.getSettings()).updates.last_checked).toBe(NOW_SECS);

    mockUpdate.set("none");
    const none = await mockApi.checkForUpdate();
    expect(none).toMatchObject({ current: "0.0.0-mock", latest: "0.0.0-mock", newer: false });
    expect(await mockApi.getUpdateStatus()).toEqual(none);

    mockUpdate.set("failed");
    const err = (await mockApi.checkForUpdate().then(
      () => null,
      (e: unknown) => e,
    )) as AppError | null;
    expect(err).toMatchObject({ kind: "other", code: "update_check_failed" });
    expect(err?.params.reason).toEqual(expect.any(String));
    // a failure keeps the last result
    expect(await mockApi.getUpdateStatus()).toEqual(none);
  });

  it("the kind follows the URL parameter and the console switch", async () => {
    window.history.replaceState(null, "", "/?update=none");
    try {
      resetMock();
      expect((await mockApi.checkForUpdate()).newer).toBe(false);
    } finally {
      window.history.replaceState(null, "", "/");
    }
    const control = (window as unknown as { __mboxMock: { update: { set(kind: string): void } } }).__mboxMock.update;
    control.set("failed");
    await expect(mockApi.checkForUpdate()).rejects.toMatchObject({ code: "update_check_failed" });
    control.set("newer");
    expect((await mockApi.checkForUpdate()).newer).toBe(true);
  });

  it("startup answers null when the setting is off, a result when on, null again within 24 h", async () => {
    expect(await mockApi.startupUpdateCheck()).toBeNull();
    expect((await mockApi.getSettings()).updates.last_checked).toBeNull();
    expect(await mockApi.getUpdateStatus()).toBeNull();

    await turnCheckOn();
    const first = await mockApi.startupUpdateCheck();
    expect(first).toMatchObject({ latest: "0.0.1", newer: true, checked_at: NOW_SECS });
    expect((await mockApi.getSettings()).updates.last_checked).toBe(NOW_SECS);
    expect(await mockApi.getUpdateStatus()).toEqual(first);

    vi.setSystemTime(NOW + (86_400 - 1) * 1000);
    expect(await mockApi.startupUpdateCheck()).toBeNull();
    expect((await mockApi.getSettings()).updates.last_checked).toBe(NOW_SECS);

    vi.setSystemTime(NOW + 86_400 * 1000);
    expect(await mockApi.startupUpdateCheck()).toMatchObject({ checked_at: NOW_SECS + 86_400 });
  });

  it("startup counts a future last_checked as due, and answers null on a failure", async () => {
    await turnCheckOn();
    vi.setSystemTime(NOW + 3600 * 1000);
    expect(await mockApi.startupUpdateCheck()).not.toBeNull();
    // the clock went back one hour: the stored time is in the future
    vi.setSystemTime(NOW);
    mockUpdate.set("failed");
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
    try {
      expect(await mockApi.startupUpdateCheck()).toBeNull();
      expect(warn).toHaveBeenCalledTimes(1);
    } finally {
      warn.mockRestore();
    }
    // the failed request still counts as a check
    expect((await mockApi.getSettings()).updates.last_checked).toBe(NOW_SECS);
  });
});
