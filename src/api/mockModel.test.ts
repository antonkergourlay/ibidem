import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { mockApi, mockModel, resetMock } from "./mock";
import { MOCK_MODEL_BYTES, MOCK_MODEL_ID } from "./mockModel";
import { splitMeaning } from "./mockSemantic";
import type { ModelStatus } from "./types";

const MAIN = "All mail";

async function mainId(): Promise<string> {
  const list = await mockApi.listMailboxes();
  const mb = list.find((m) => m.name === MAIN);
  if (!mb) throw new Error("main mailbox missing");
  return mb.id;
}

beforeEach(() => resetMock());
afterEach(() => {
  vi.useRealTimers();
  resetMock();
});

describe("mock local model (local model)", () => {
  it("starts not installed and not proposed, with the exact download size", async () => {
    const s = await mockApi.getModelStatus();
    expect(s).toMatchObject({
      state: "not_installed",
      model_id: MOCK_MODEL_ID,
      download_bytes: 148_708_079,
      bytes_done: 0,
      installed_at: null,
      error: null,
      fallback_available: false,
      prompt: "never",
      snoozed_until: null,
      model_dir: null,
    });
  });

  it("presets: ask and installed", async () => {
    resetMock({ model: "ask" });
    expect(await mockApi.getModelStatus()).toMatchObject({ state: "not_installed", prompt: "ask" });
    resetMock({ model: "installed" });
    const s = await mockApi.getModelStatus();
    expect(s.state).toBe("installed");
    expect(s.installed_at).toEqual(expect.any(Number));
    expect(s.model_dir).toMatch(/model$/);
  });

  it("a simulated install emits progress, then verifying, then installed, and is persisted", async () => {
    vi.useFakeTimers();
    resetMock({ model: "ask" });
    const seen: ModelStatus[] = [];
    const off = await mockApi.onModelStatus((s) => seen.push(s));
    const first = await mockApi.installModel();
    expect(first.state).toBe("downloading");
    await expect(mockApi.installModel()).rejects.toMatchObject({ code: "model_install_running", kind: "other" });
    await vi.runAllTimersAsync();
    off();
    const states = seen.map((s) => s.state);
    expect(states[0]).toBe("downloading");
    expect(states).toContain("verifying");
    expect(states[states.length - 1]).toBe("installed");
    const downloading = seen.filter((s) => s.state === "downloading").map((s) => s.bytes_done);
    expect(downloading.length).toBeGreaterThan(5);
    expect([...downloading].sort((a, b) => a - b)).toEqual(downloading);
    expect(downloading[downloading.length - 1]).toBe(MOCK_MODEL_BYTES);
    // a reload keeps the installed model
    resetMock();
    expect((await mockApi.getModelStatus()).state).toBe("installed");
  });

  it("cancel stops the download; uninstall removes the model", async () => {
    vi.useFakeTimers();
    await mockApi.installModel();
    await vi.advanceTimersByTimeAsync(250);
    expect((await mockApi.getModelStatus()).bytes_done).toBeGreaterThan(0);
    expect((await mockApi.cancelModelInstall()).state).toBe("not_installed");
    await vi.runAllTimersAsync();
    expect((await mockApi.getModelStatus()).state).toBe("not_installed");
    // idempotent
    expect((await mockApi.cancelModelInstall()).state).toBe("not_installed");

    resetMock({ model: "installed" });
    const s = await mockApi.uninstallModel();
    // removed on purpose: no more proposal at startup
    expect(s).toMatchObject({ state: "not_installed", installed_at: null, bytes_done: 0, prompt: "never", snoozed_until: null });
  });

  it("the original model is offered only after a 404, and a cancel keeps the offer at the usual size", async () => {
    vi.useFakeTimers();
    await expect(mockApi.installModel(true)).rejects.toMatchObject({ kind: "other", code: null });
    mockModel.failNext("model_download_failed", { error: "HTTP 404" }, true);
    await mockApi.installModel();
    await vi.runAllTimersAsync();
    await mockApi.installModel(true);
    await vi.advanceTimersByTimeAsync(250);
    expect(await mockApi.cancelModelInstall()).toMatchObject({
      state: "not_installed",
      fallback_available: true,
      download_bytes: MOCK_MODEL_BYTES,
    });
    await expect(mockApi.uninstallModel()).resolves.toMatchObject({ fallback_available: false });
  });

  it("failNext: the install ends in `failed` with the coded error", async () => {
    vi.useFakeTimers();
    mockModel.failNext("model_download_failed", { error: "connection reset" });
    await mockApi.installModel();
    await vi.runAllTimersAsync();
    const s = await mockApi.getModelStatus();
    expect(s.state).toBe("failed");
    expect(s.error).toMatchObject({
      code: "model_download_failed",
      params: { error: "connection reset" },
      message: "The download of the AI search model failed: connection reset",
    });
  });

  it("reinstall replaces an installed model; refused while an install runs", async () => {
    vi.useFakeTimers();
    resetMock({ model: "installed" });
    expect((await mockApi.reinstallModel()).state).toBe("downloading");
    await expect(mockApi.reinstallModel()).rejects.toMatchObject({ code: "model_install_running" });
    await vi.runAllTimersAsync();
    expect((await mockApi.getModelStatus()).state).toBe("installed");
  });

  it("fallback: a failure can offer the original model, whose install downloads 531 MB", async () => {
    vi.useFakeTimers();
    mockModel.failNext("model_download_failed", { error: "HTTP 404" }, true);
    await mockApi.installModel();
    await vi.runAllTimersAsync();
    // as the backend contract: the failed state that offers the fallback carries its size
    expect(await mockApi.getModelStatus()).toMatchObject({ state: "failed", fallback_available: true, download_bytes: 530_977_691 });
    expect((await mockApi.installModel(true)).download_bytes).toBe(530_977_691);
    await vi.runAllTimersAsync();
    expect(await mockApi.getModelStatus()).toMatchObject({ state: "installed", fallback_available: false });
  });

  it("setModelPrompt stores the snooze date too", async () => {
    expect(await mockApi.setModelPrompt("ask", 2_000_000_000)).toMatchObject({ prompt: "ask", snoozed_until: 2_000_000_000 });
    resetMock();
    expect((await mockApi.getModelStatus()).snoozed_until).toBe(2_000_000_000);
    expect((await mockApi.setModelPrompt("ask")).snoozed_until).toBeNull();
  });

  it("setModelPrompt is stored", async () => {
    expect((await mockApi.setModelPrompt("ask")).prompt).toBe("ask");
    resetMock();
    expect((await mockApi.getModelStatus()).prompt).toBe("ask");
    expect((await mockApi.setModelPrompt("never")).prompt).toBe("never");
    resetMock();
    expect((await mockApi.getModelStatus()).prompt).toBe("never");
  });
});

describe("mock meaning search (local model)", () => {
  it("splitMeaning keeps operators and negations in the filter", () => {
    expect(splitMeaning("facture from:liam -spam")).toEqual({ meaning: ["facture"], filter: "from:liam -spam" });
    expect(splitMeaning('"réunion projet" OR label:Work')).toEqual({ meaning: ["reunion", "projet"], filter: "OR label:Work" });
    expect(splitMeaning("has:attachment")).toEqual({ meaning: [], filter: "has:attachment" });
  });

  it("semantic or hybrid without the model fails with model_not_installed; keyword still works", async () => {
    const id = await mainId();
    await expect(mockApi.search(id, "facture", 0, 50, "relevance", "hybrid")).rejects.toMatchObject({
      code: "model_not_installed",
      message: "The AI search model is not installed: install it in Settings",
    });
    await expect(mockApi.search(id, "facture", 0, 50, "relevance", "semantic")).rejects.toMatchObject({ code: "model_not_installed" });
    const r = await mockApi.search(id, "invoice", 0, 50, "relevance", "keyword");
    expect(r.total).toBeGreaterThan(0);
  });

  it("hybrid: a French word finds English messages by meaning, marked and without snippet", async () => {
    resetMock({ model: "installed" });
    const id = await mainId();
    const keyword = await mockApi.search(id, "facture", 0, 50, "relevance");
    expect(keyword.total).toBe(0);
    const r = await mockApi.search(id, "facture", 0, 50, "relevance", "hybrid");
    expect(r.total).toBeGreaterThan(0);
    expect(r.items.some((m) => /invoice/i.test(m.subject))).toBe(true);
    for (const m of r.items) {
      expect(m.semantic_match).toBe(true);
      expect(m.snippet).toBeNull();
    }
  });

  it("hybrid keeps every keyword match, unmarked, ahead of the meaning-only ones", async () => {
    resetMock({ model: "installed" });
    const id = await mainId();
    const keyword = await mockApi.search(id, "invoice", 0, 200, "relevance");
    const r = await mockApi.search(id, "invoice", 0, 200, "relevance", "hybrid");
    expect(r.total).toBeGreaterThanOrEqual(keyword.total);
    const ids = new Set(keyword.items.map((m) => m.id));
    for (const m of r.items) expect(m.semantic_match).toBe(!ids.has(m.id));
    expect(r.items.slice(0, ids.size).every((m) => ids.has(m.id))).toBe(true);
    expect(r.highlight_terms).toEqual(keyword.highlight_terms);
  });

  it("operators keep filtering; a query without free words falls back to keywords with a warning", async () => {
    resetMock({ model: "installed" });
    const id = await mainId();
    const all = await mockApi.search(id, "vacances", 0, 200, "date_desc", "semantic");
    expect(all.total).toBeGreaterThan(0);
    const filtered = await mockApi.search(id, "vacances -cornwall", 0, 200, "date_desc", "semantic");
    expect(filtered.total).toBeLessThan(all.total);
    for (const m of filtered.items) expect(m.subject).not.toMatch(/cornwall/i);

    const r = await mockApi.search(id, "has:attachment", 0, 50, "date_desc", "hybrid");
    const plain = await mockApi.search(id, "has:attachment", 0, 50, "date_desc");
    expect(r.total).toBe(plain.total);
    expect(r.warnings.map((w) => w.code)).toContain("semantic_query_empty");
    expect(r.warnings.find((w) => w.code === "semantic_query_empty")?.message).toBe(
      "AI search needs words to compare: the query was searched by keywords only",
    );
  });

  it("date sorts order the fused list by date", async () => {
    resetMock({ model: "installed" });
    const id = await mainId();
    const r = await mockApi.search(id, "facture", 0, 50, "date_asc", "hybrid");
    const dates = r.items.map((m) => m.date ?? 0);
    expect([...dates].sort((a, b) => a - b)).toEqual(dates);
  });
});
