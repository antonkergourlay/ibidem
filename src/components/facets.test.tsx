import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { mockApi, resetMock } from "../api/mock";
import type { MessageSummary, Statistics } from "../api";
import { setLang } from "../i18n";
import { resetStore, useStore } from "../store";
import { HelpDialog } from "./HelpDialog";
import { MessageList } from "./MessageList";
import { MessageView } from "./MessageView";

async function initStore() {
  await act(async () => {
    await useStore.getState().init();
  });
}

beforeEach(() => {
  setLang("en");
  resetMock();
  resetStore();
});

afterEach(() => {
  vi.restoreAllMocks();
});

async function openPanel() {
  await initStore();
  render(<MessageList />);
  fireEvent.click(screen.getByTestId("facets-toggle"));
  return screen.findByTestId("facets-panel");
}

describe("facets panel", () => {
  it("the toggle in the list header shows and hides the panel", async () => {
    await initStore();
    render(<MessageList />);
    const toggle = screen.getByTestId("facets-toggle");
    expect(toggle).toHaveAttribute("aria-pressed", "false");
    expect(screen.queryByTestId("facets-panel")).toBeNull();
    fireEvent.click(toggle);
    expect(toggle).toHaveAttribute("aria-pressed", "true");
    expect(await screen.findByTestId("facets-panel")).toBeInTheDocument();
    fireEvent.click(toggle);
    expect(screen.queryByTestId("facets-panel")).toBeNull();
  });

  it("shows the senders, the dates and the labels of the current query with their counts", async () => {
    const stats = vi.spyOn(mockApi, "getStatistics");
    const panel = await openPanel();
    await waitFor(() => expect(within(panel).getAllByTestId("facet-sender").length).toBeGreaterThan(0));
    const senders = within(panel).getAllByTestId("facet-sender");
    expect(senders).toHaveLength(5);
    expect(senders[0]).toHaveTextContent(/@/);
    expect(senders[0]?.querySelector(".facet-count")?.textContent).toMatch(/^\d+$/);
    fireEvent.click(within(panel).getByTestId("facet-more-senders"));
    expect(within(panel).getAllByTestId("facet-sender").length).toBeGreaterThan(5);
    const dates = [...(within(panel).getByTestId("facet-period") as HTMLSelectElement).options].map((o) => o.textContent);
    expect(dates[0]).toBe("Any date");
    expect(dates[1]).toMatch(/^All of \d{4} \(\d+\)$/);
    expect(dates[2]).toMatch(/^[A-Z][a-z]+ \d{4} \(\d+\)$/);
    // the labels of the user come first, the automatic ones behind "More labels"
    expect(within(panel).getAllByTestId("facet-label")[0]).toHaveTextContent("Projects/Atlas");
    fireEvent.click(within(panel).getByTestId("facet-more-labels"));
    const labels = within(panel).getAllByTestId("facet-label");
    expect(labels.some((l) => l.textContent?.includes("Category Promotions"))).toBe(true);
    // the technical "Opened" label is never offered
    expect(labels.some((l) => l.textContent?.includes("Opened"))).toBe(false);
    const groups = stats.mock.calls.map((c) => c[2]).sort();
    expect(groups).toEqual(["label", "month", "sender"]);
    expect(stats.mock.calls.every((c) => c[1] === "")).toBe(true);
  });

  it("quick filters: unread with an attachment, shown as active, counted on the button, then all cleared", async () => {
    const panel = await openPanel();
    const total = useStore.getState().total;
    const flag = (name: string) => within(panel).getByRole("button", { name });
    await act(async () => {
      fireEvent.click(flag("Unread"));
    });
    await waitFor(() => expect(useStore.getState().activeQuery).toBe("is:unread"));
    await act(async () => {
      fireEvent.click(flag("With attachment"));
    });
    await waitFor(() => expect(useStore.getState().activeQuery).toBe("is:unread has:attachment"));
    expect(flag("Unread")).toHaveAttribute("aria-pressed", "true");
    expect(flag("Starred")).toHaveAttribute("aria-pressed", "false");
    expect(screen.getByTestId("facets-toggle")).toHaveTextContent("Filter2");
    expect(screen.getAllByTestId("facet-chip").map((c) => c.textContent)).toEqual(["Unread", "With attachment"]);
    await act(async () => {
      fireEvent.click(screen.getByTestId("facets-clear"));
    });
    await waitFor(() => expect(useStore.getState().total).toBe(total));
    expect(useStore.getState().activeQuery).toBe("");
    expect(screen.queryByTestId("facet-chip")).toBeNull();
  });

  it("clicking a sender narrows the query with from:, shows a chip, and removing the chip restores the results", async () => {
    const panel = await openPanel();
    await waitFor(() => expect(within(panel).getAllByTestId("facet-sender").length).toBeGreaterThan(0));
    const total = useStore.getState().total;
    const first = within(panel).getAllByTestId("facet-sender")[0];
    if (!first) throw new Error("sender expected");
    const address = first.querySelector(".facet-name")?.textContent ?? "";
    const count = Number(first.querySelector(".facet-count")?.textContent);
    await act(async () => {
      fireEvent.click(first);
    });
    await waitFor(() => expect(useStore.getState().activeQuery).toBe(`from:"${address}"`));
    await waitFor(() => expect(useStore.getState().total).toBe(count));
    expect(count).toBeLessThan(total);
    const chip = screen.getByTestId("facet-chip");
    expect(chip).toHaveTextContent(`From: ${address}`);
    // the panel follows the narrowed query: the sender is the only one, shown as active
    await waitFor(() => expect(within(screen.getByTestId("facets-panel")).getAllByTestId("facet-sender")).toHaveLength(1));
    expect(within(screen.getByTestId("facets-panel")).getByTestId("facet-sender")).toHaveAttribute("aria-pressed", "true");

    await act(async () => {
      fireEvent.click(within(chip).getByRole("button", { name: `Remove the filter ${address}` }));
    });
    await waitFor(() => expect(useStore.getState().activeQuery).toBe(""));
    expect(useStore.getState().total).toBe(total);
    expect(screen.queryByTestId("facet-chip")).toBeNull();
  });

  it("a month adds an after:/before: range, a year replaces it, a label adds label:", async () => {
    const panel = await openPanel();
    const select = await within(panel).findByTestId("facet-period");
    const month = [...(select as HTMLSelectElement).options].find((o) => o.value.length === 7)?.value ?? "";
    await act(async () => {
      fireEvent.change(select, { target: { value: month } });
    });
    await waitFor(() => expect(useStore.getState().activeQuery).toMatch(/^after:\d{4}\/\d{2}\/01 before:\d{4}\/\d{2}\/01$/));
    expect(screen.getByTestId("facet-chip")).toHaveTextContent(/^[A-Z][a-z]+ \d{4}$/);
    expect(select).toHaveValue(month);
    const year = month.slice(0, 4);
    await act(async () => {
      fireEvent.change(select, { target: { value: year } });
    });
    await waitFor(() => expect(useStore.getState().activeQuery).toBe(`after:${year}/01/01 before:${Number(year) + 1}/01/01`));
    expect(screen.getByTestId("facet-chip")).toHaveTextContent(year);

    await act(async () => {
      await useStore.getState().runSearch("atlas");
    });
    const label = await waitFor(() => {
      const found = within(screen.getByTestId("facets-panel"))
        .getAllByTestId("facet-label")
        .find((l) => l.textContent?.includes("Projects/Atlas"));
      if (!found) throw new Error("label expected");
      return found;
    });
    await act(async () => {
      fireEvent.click(label);
    });
    await waitFor(() => expect(useStore.getState().activeQuery).toBe('atlas label:"Projects/Atlas"'));
    expect(screen.getByTestId("facet-chip")).toHaveTextContent("Label: Projects/Atlas");
  });

  it("shows the error when the counts fail, without a toast", async () => {
    vi.spyOn(mockApi, "getStatistics").mockRejectedValue({ kind: "index", code: null, params: {}, message: "index is busy" });
    const panel = await openPanel();
    await waitFor(() => expect(within(panel).getByRole("alert")).toHaveTextContent("The counts are not available: index is busy"));
    expect(useStore.getState().toasts).toEqual([]);
  });

  it("empty groups say so", async () => {
    const empty: Statistics = { total: 0, group_by: "sender", buckets: [] };
    vi.spyOn(mockApi, "getStatistics").mockResolvedValue(empty);
    const panel = await openPanel();
    await waitFor(() => expect(within(panel).getAllByText("None")).toHaveLength(2));
  });
});

describe("facet chips", () => {
  it("lists the facets of a typed query too, and none for an OR query", async () => {
    await initStore();
    render(<MessageList />);
    await act(async () => {
      await useStore.getState().runSearch('from:"sophie.laurent@gmail.com" label:"Inbox"');
    });
    expect(screen.getAllByTestId("facet-chip").map((c) => c.textContent)).toEqual(["From: sophie.laurent@gmail.com", "Label: Inbox"]);
    await act(async () => {
      await useStore.getState().runSearch('from:"sophie.laurent@gmail.com" OR label:"Inbox"');
    });
    expect(screen.queryByTestId("facet-chip")).toBeNull();
  });

  it("removing a chip moves the focus to the next chip, then to the facets toggle", async () => {
    await initStore();
    render(<MessageList />);
    await act(async () => {
      await useStore.getState().runSearch('from:"sophie.laurent@gmail.com" label:"Inbox"');
    });
    const removeButtons = () => screen.getAllByTestId("facet-chip").map((c) => within(c).getByRole("button"));
    const first = removeButtons()[0] as HTMLElement;
    first.focus();
    await act(async () => {
      fireEvent.click(first);
    });
    await waitFor(() => expect(screen.getAllByTestId("facet-chip")).toHaveLength(1));
    expect(document.activeElement).toBe(removeButtons()[0]);
    await act(async () => {
      fireEvent.click(removeButtons()[0] as HTMLElement);
    });
    await waitFor(() => expect(screen.queryByTestId("facet-chip")).toBeNull());
    expect(document.activeElement).toBe(screen.getByTestId("facets-toggle"));
  });
});

describe("attachment match badge", () => {
  it("flags the rows that match only through an attachment, and the reading pane", async () => {
    await initStore();
    render(
      <>
        <MessageList />
        <MessageView />
      </>,
    );
    await act(async () => {
      await useStore.getState().runSearch("percentile OR cornwall");
    });
    const rows = screen.getAllByTestId("message-row");
    const flagged = rows.filter((r) => within(r).queryByTestId("attachment-match"));
    expect(flagged).toHaveLength(1);
    expect(flagged[0]).toHaveTextContent("Q3 report: draft for review");
    expect(within(flagged[0] as HTMLElement).getByTestId("attachment-match")).toHaveTextContent("In attachment");

    fireEvent.click(flagged[0] as HTMLElement);
    expect(await screen.findByTestId("reader-attachment-match")).toHaveTextContent(
      "Your search matches the text of an attachment of this message.",
    );

    const other = rows.find((r) => !within(r).queryByTestId("attachment-match"));
    fireEvent.click(other as HTMLElement);
    await waitFor(() => expect(screen.getByRole("heading", { level: 1 })).not.toHaveTextContent("Q3 report"));
    expect(screen.queryByTestId("reader-attachment-match")).toBeNull();
  });

  it("is translated into French", async () => {
    setLang("fr");
    await initStore();
    render(<MessageList />);
    await act(async () => {
      await useStore.getState().runSearch("attachment:gearbox");
    });
    expect(screen.getByTestId("attachment-match")).toHaveTextContent("Dans une pièce jointe");
  });
});

describe("similar messages", () => {
  it("lists the similar messages in the reading pane, without the thread, and opens one on click", async () => {
    const similar = vi.spyOn(mockApi, "searchSimilar");
    await initStore();
    render(
      <>
        <MessageList />
        <MessageView />
      </>,
    );
    await act(async () => {
      await useStore.getState().runSearch("subject:q3 -subject:re");
    });
    fireEvent.click(screen.getAllByTestId("message-row")[0] as HTMLElement);
    const section = await screen.findByTestId("similar-messages");
    expect(within(section).getByRole("heading")).toHaveTextContent("Similar messages");
    const detail = useStore.getState().detail;
    if (!detail) throw new Error("detail expected");
    expect(similar).toHaveBeenCalledWith(useStore.getState().activeMailboxId, detail.summary.id, expect.any(Number));
    const items = within(section).getAllByTestId("similar-item");
    expect(items.length).toBeGreaterThan(0);
    expect(items.length).toBeLessThanOrEqual(5);
    const threadIds = new Set(detail.thread.map((m) => m.id));
    const target = similar.mock.results[0]?.value as Promise<MessageSummary[]>;
    // one message per other conversation, the closest one
    const seen = new Set([detail.summary.thread_id]);
    const shown = (await target).filter((m) => {
      if (threadIds.has(m.id) || seen.has(m.thread_id)) return false;
      seen.add(m.thread_id);
      return true;
    });
    expect(items).toHaveLength(Math.min(5, shown.length));
    const shownThreads = items.map((_, i) => shown[i]?.thread_id);
    expect(new Set(shownThreads).size).toBe(shownThreads.length);
    const first = shown[0];
    if (!first) throw new Error("similar message expected");
    fireEvent.click(items[0] as HTMLElement);
    await waitFor(() => expect(useStore.getState().openId).toBe(first.id));
  });

  it("no similar message: no section; an error is shown quietly", async () => {
    vi.spyOn(mockApi, "searchSimilar").mockResolvedValueOnce([]);
    await initStore();
    render(<MessageView />);
    const id = useStore.getState().results[0]?.id ?? -1;
    await act(async () => {
      await useStore.getState().openMessage(id);
    });
    await waitFor(() => expect(screen.getByRole("heading", { level: 1 })).toBeInTheDocument());
    expect(screen.queryByTestId("similar-messages")).toBeNull();

    vi.spyOn(mockApi, "searchSimilar").mockRejectedValueOnce({ kind: "index", code: null, params: {}, message: "broken" });
    const other = useStore.getState().results[1]?.id ?? -1;
    await act(async () => {
      await useStore.getState().openMessage(other);
    });
    expect(await screen.findByTestId("similar-messages")).toHaveTextContent("Similar messages are not available: broken");
    expect(useStore.getState().toasts).toEqual([]);
  });
});

describe("help dialog", () => {
  it("lists the attachment: operator with a working example", async () => {
    await initStore();
    useStore.setState({ helpOpen: true });
    render(<HelpDialog />);
    const row = screen.getByText("attachment:").closest("tr");
    if (!row) throw new Error("row expected");
    expect(row).toHaveTextContent("Words in the text of the attachments");
    await act(async () => {
      fireEvent.click(within(row).getByRole("button"));
    });
    await waitFor(() => expect(useStore.getState().activeQuery).toBe("attachment:percentile"));
    expect(useStore.getState().total).toBe(1);
  });
});
