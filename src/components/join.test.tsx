import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "../App";
import { mockApi, resetMock } from "../api/mock";
import { setLang } from "../i18n";
import { resetStore, useStore } from "../store";

beforeEach(() => {
  setLang("en");
  window.localStorage.clear();
  resetMock();
  resetStore();
});

const names = () => useStore.getState().mailboxes.map((m) => m.name);

async function openTwo() {
  render(<App />);
  await screen.findByTestId("chat-toggle");
  expect(screen.queryByTestId("join-archives")).toBeNull();
  await act(() => useStore.getState().openPaths(["/tmp/first.zip", "/tmp/second.zip"]));
  return screen.findByTestId("join-archives", undefined, { timeout: 15000 });
}

describe("putting the archives together", () => {
  it("replaces the zip archives and the mbox file once the joined one is ready", async () => {
    const button = await openTwo();
    const before = names();
    expect(before).toHaveLength(3);
    expect(button).toHaveTextContent("Put the 3 mailboxes together");
    fireEvent.click(button);
    fireEvent.click(screen.getByTestId("join-confirm"));
    await waitFor(() => expect(names().filter((n) => n === "All mail")).toHaveLength(2)); // the mbox file of the mock has this name too
    // still being made: nothing is removed, and the button is gone
    expect(names()).toHaveLength(4);
    expect(screen.queryByTestId("join-archives")).toBeNull();
    await waitFor(() => expect(names()).toHaveLength(1), { timeout: 15000 });
    const joinedId = () => useStore.getState().mailboxes.find((m) => m.name === "All mail" && m.kind === "archive_zip")?.id;
    await waitFor(() => expect(useStore.getState().activeMailboxId).toBe(joinedId()));
    const s = useStore.getState();
    const joined = s.mailboxes.find((m) => m.name === "All mail" && m.kind === "archive_zip");
    expect(joined).toMatchObject({ status: "ready" });
    // a narrow sidebar shows the name alone: the rest is in its tooltip
    const line = screen.getByText("All mail", { selector: ".mb-name" }).parentElement;
    expect(line?.title).toMatch(/^All mail\n\d+ messages · .+\n/);
    expect(await mockApi.listMailboxes()).toHaveLength(1);
  }, 40000);

  it("keeps them when it fails", async () => {
    fireEvent.click(await openTwo());
    vi.spyOn(mockApi, "joinArchives").mockRejectedValueOnce({ kind: "other", message: "no", code: null, params: {} });
    fireEvent.click(screen.getByTestId("join-confirm"));
    await waitFor(() => expect(useStore.getState().toasts.length).toBeGreaterThan(0));
    expect(names()).toHaveLength(3);
    expect(useStore.getState().join).toBeNull();
    vi.restoreAllMocks();
  }, 40000);
});
