import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "../App";
import { mockApi, resetMock } from "../api/mock";
import { setLang } from "../i18n";
import { resetStore, useStore } from "../store";
import * as framePointer from "../lib/framePointer";
import { HtmlBody } from "./HtmlBody";
import { MessageList, ROW_HEIGHT } from "./MessageList";
import { HTML_AUTO_RENDER_LIMIT, HTML_MARKUP_LIMIT, MessageView } from "./MessageView";
import type { Attachment, MessageDetail } from "../api";
import { SearchBar } from "./SearchBar";
import { UpdatePrompt } from "./UpdatePrompt";
import { Welcome } from "./Welcome";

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

describe("cover over the HTML body", () => {
  it("is there when the page hears nothing from the iframe (macOS), and only then", () => {
    mountHtmlBody("<p>Hello</p>");
    expect(screen.getByTestId("message-html-cover").hidden).toBe(true);
    cleanup();
    vi.spyOn(framePointer, "listenersRun").mockReturnValue(false);
    const { frame } = mountHtmlBody("<p>Hello</p>");
    expect(frame.style.pointerEvents).toBe("none");
    expect(screen.getByTestId("message-html-cover").hidden).toBe(false);
  });
});

/** Mounts HtmlBody and loads `body` into the iframe document (jsdom does not load srcdoc). */
function mountHtmlBody(body: string) {
  render(<HtmlBody html={body} inlineImages={[]} allowRemote={false} onBlocked={() => {}} />);
  const frame = screen.getByTestId("message-html") as HTMLIFrameElement;
  const doc = frame.contentDocument;
  if (!doc) throw new Error("iframe document expected");
  doc.body.innerHTML = body;
  fireEvent.load(frame);
  return { frame, doc };
}

function click(el: Element, init: MouseEventInit = {}, type = "click"): MouseEvent {
  const ev = new MouseEvent(type, { bubbles: true, cancelable: true, button: 0, ...init });
  el.dispatchEvent(ev);
  return ev;
}

describe("HtmlBody", () => {
  it("opens http(s) links through the API, copies mailto: and blocks any other scheme and any navigation", async () => {
    const open = vi.spyOn(mockApi, "openExternal").mockResolvedValue();
    const copy = vi.spyOn(mockApi, "copyText").mockResolvedValue();
    const { frame, doc } = mountHtmlBody(
      `<a id="web" href="https://example.com/x"><span id="inner">link</span></a>` +
        `<a id="js" href="javascript:alert(1)">js</a><a id="mail" href="mailto:a@b.c">mail</a>` +
        `<a id="anchor" href="#top">anchor</a><a id="rel" href="page.html">relative</a><p id="text">text</p>`,
    );
    const sandbox = frame.getAttribute("sandbox") ?? "";
    expect(sandbox).not.toContain("allow-scripts");
    expect(sandbox).not.toContain("allow-popups-to-escape-sandbox");
    expect(sandbox).not.toContain("allow-top-navigation");

    const clicks = ["inner", "js", "mail", "anchor", "rel"].map((id) => click(doc.getElementById(id) as Element));
    expect(clicks.every((ev) => ev.defaultPrevented)).toBe(true);
    // click outside a link: default behavior kept (text selection…)
    expect(click(doc.getElementById("text") as Element).defaultPrevented).toBe(false);
    // middle click
    expect(click(doc.getElementById("web") as Element, { button: 1 }, "auxclick").defaultPrevented).toBe(true);

    await waitFor(() => expect(open).toHaveBeenCalledTimes(2));
    expect(open.mock.calls.map((c) => c[0])).toEqual(["https://example.com/x", "https://example.com/x"]);
    // mailto: → address copied (read-only archive); javascript: → toast
    await waitFor(() => expect(copy).toHaveBeenCalledWith("a@b.c"));
    expect(useStore.getState().toasts.some((x) => x.message === "This kind of link can't be opened from the app.")).toBe(true);
  });

  it("relays keyboard shortcuts pressed in the iframe to the window", () => {
    const { doc } = mountHtmlBody(`<p id="p">x</p><a id="l" href="https://example.com">l</a>`);
    const seen: string[] = [];
    const onKey = (e: KeyboardEvent) => {
      seen.push(e.key);
      if (e.key === "j") e.preventDefault();
    };
    window.addEventListener("keydown", onKey);
    try {
      const j = new KeyboardEvent("keydown", { key: "j", bubbles: true, cancelable: true });
      doc.getElementById("p")?.dispatchEvent(j);
      expect(j.defaultPrevented).toBe(true);
      doc.getElementById("p")?.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
      // Enter on a focused link: activates the link, does not "open the message"
      doc.getElementById("l")?.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
      expect(seen).toEqual(["j", "Escape"]);
    } finally {
      window.removeEventListener("keydown", onKey);
    }
  });
});

describe("MessageList", () => {
  it("shows the counter and the rows of the mock mailbox", async () => {
    await initStore();
    render(<MessageList />);
    expect(screen.getByTestId("result-count")).toHaveTextContent(/45 messages/);
    const rows = screen.getAllByTestId("message-row");
    expect(rows.length).toBeGreaterThan(5);
    expect(rows[0]).toHaveTextContent("[atlas/api] Pull request #42: full-text search");
  });

  it("highlights the search terms and the snippet", async () => {
    await initStore();
    render(<MessageList />);
    await act(async () => {
      await useStore.getState().runSearch("tantivy");
    });
    expect(screen.getByTestId("result-count")).toHaveTextContent(/results?/);
    const marks = screen.getAllByTestId("message-row").flatMap((row) => Array.from(row.querySelectorAll("mark")));
    expect(marks.length).toBeGreaterThan(0);
    expect(marks.every((m) => /tantivy/i.test(m.textContent ?? ""))).toBe(true);
    // the backend snippet (<b>) is never injected as HTML
    expect(document.querySelector(".row b")).toBeNull();
  });

  it("explicit empty state", async () => {
    await initStore();
    render(<MessageList />);
    await act(async () => {
      await useStore.getState().runSearch("zzzznotfound");
    });
    expect(screen.getByTestId("empty-results")).toHaveTextContent("No messages match your search.");
  });

  it("a click selects the row and opens the message", async () => {
    await initStore();
    render(
      <>
        <MessageList />
        <MessageView />
      </>,
    );
    const row = screen.getAllByTestId("message-row")[1];
    if (!row) throw new Error("row expected");
    fireEvent.click(row);
    await waitFor(() => expect(screen.getByTestId("message-view")).toBeInTheDocument());
    expect(row).toHaveAttribute("aria-selected", "true");
    await waitFor(() => expect(within(screen.getByTestId("message-view")).getByRole("heading", { level: 1 })).toHaveTextContent("Soccer game on Sunday"));
  });
});

/** Scrolls the element like the user does (scrollTop + scroll event). */
function userScroll(el: HTMLElement, top: number) {
  el.scrollTop = top;
  fireEvent.scroll(el);
}

/** jsdom does not implement scrollTo: the requested position is applied to track the real state. */
function trackScrollTo(target: Element | typeof Element.prototype) {
  return vi.spyOn(target, "scrollTo").mockImplementation(function (this: Element, arg?: ScrollToOptions | number) {
    const top = typeof arg === "object" ? arg.top : arg;
    if (typeof top === "number") this.scrollTop = top;
  } as Element["scrollTo"]);
}

function scrollCalls(spy: { mock: { calls: unknown[][] } }): number[] {
  return spy.mock.calls.map((c) => {
    const arg = c[0] as ScrollToOptions | number | undefined;
    return typeof arg === "object" ? (arg.top ?? -1) : (arg ?? -1);
  });
}

describe("MessageList: scrolling", () => {
  it("loading a page does not scroll the list back to the selected message", async () => {
    useStore.setState({ pageSize: 10 });
    await initStore();
    render(<MessageList />);
    const row = screen.getAllByTestId("message-row")[2];
    if (!row) throw new Error("row expected");
    fireEvent.click(row);
    const list = screen.getByTestId("message-list");
    userScroll(list, 500);
    const spy = trackScrollTo(list);
    await act(async () => {
      await useStore.getState().loadMore();
    });
    expect(useStore.getState().results.length).toBeGreaterThan(10);
    expect(scrollCalls(spy).filter((top) => top < 500)).toEqual([]);
    expect(list.scrollTop).toBe(500);
  });

  it("keyboard navigation scrolls to an off-screen selection", async () => {
    await initStore();
    render(<MessageList />);
    const list = screen.getByTestId("message-list");
    // jsdom does not compute scrollHeight (the virtualizer bounds scrolling with it)
    Object.defineProperty(list, "scrollHeight", { configurable: true, get: () => useStore.getState().results.length * ROW_HEIGHT });
    const spy = trackScrollTo(list);
    await act(async () => {
      useStore.getState().select(useStore.getState().results[30]?.id ?? -1);
    });
    await waitFor(() => expect(spy).toHaveBeenCalled());
    expect(list.scrollTop).toBeGreaterThanOrEqual(31 * ROW_HEIGHT - 800);
    expect(list.scrollTop).toBeLessThanOrEqual(30 * ROW_HEIGHT);
  });

  it("changing the sort or re-running the same search scrolls back to the top", async () => {
    await initStore();
    render(<MessageList />);
    const list = screen.getByTestId("message-list");
    userScroll(list, 900);
    const spy = trackScrollTo(list);
    await act(async () => {
      useStore.getState().setSort("date_asc");
    });
    await waitFor(() => expect(useStore.getState().searchStatus).toBe("ready"));
    expect(scrollCalls(spy)).toContain(0);
    spy.mockClear();
    userScroll(list, 900);
    await act(async () => {
      await useStore.getState().runSearch(useStore.getState().query);
    });
    expect(scrollCalls(spy)).toContain(0);
  });
});

describe("SearchBar", () => {
  it("runs the search on Enter and stores the history", async () => {
    await initStore();
    render(
      <>
        <SearchBar />
        <MessageList />
      </>,
    );
    const input = screen.getByTestId("search-input");
    fireEvent.change(input, { target: { value: "from:liam" } });
    fireEvent.submit(input.closest("form") as HTMLFormElement);
    await waitFor(() => expect(useStore.getState().activeQuery).toBe("from:liam"));
    await waitFor(() => expect(screen.getByTestId("result-count")).toHaveTextContent(/^3 results$/));
    expect(useStore.getState().history[0]).toBe("from:liam");

    fireEvent.click(screen.getByRole("button", { name: "Clear search" }));
    await waitFor(() => expect(screen.getByTestId("result-count")).toHaveTextContent("45 messages"));
  });

  it("searches automatically after the debounce", async () => {
    await initStore();
    render(<SearchBar />);
    fireEvent.change(screen.getByTestId("search-input"), { target: { value: "cornwall" } });
    expect(useStore.getState().activeQuery).toBe("");
    await waitFor(() => expect(useStore.getState().activeQuery).toBe("cornwall"), { timeout: 2000 });
    await waitFor(() => expect(useStore.getState().total).toBe(4));
  });

  it("the advanced search builds the text query", async () => {
    await initStore();
    render(<SearchBar />);
    fireEvent.click(screen.getByRole("button", { name: "Advanced search" }));
    const dialog = screen.getByTestId("advanced-search");
    fireEvent.change(within(dialog).getByLabelText("From"), { target: { value: "Sophie Laurent" } });
    fireEvent.click(within(dialog).getByLabelText("Has attachment"));
    expect(screen.getByTestId("advanced-query")).toHaveTextContent('from:"Sophie Laurent" has:attachment');
    fireEvent.submit(dialog);
    await waitFor(() => expect(useStore.getState().activeQuery).toBe('from:"Sophie Laurent" has:attachment'));
    expect(screen.getByTestId("search-input")).toHaveValue('from:"Sophie Laurent" has:attachment');
    expect(screen.queryByTestId("advanced-search")).toBeNull();
  });

  it("shows the parser warnings as chips", async () => {
    await initStore();
    const { SearchWarnings } = await import("./SearchBar");
    render(<SearchWarnings />);
    await act(async () => {
      await useStore.getState().runSearch("foo:bar");
    });
    expect(screen.getByTestId("search-warnings")).toHaveTextContent("Unknown operator “foo:” (searched as text)");
  });
});

describe("AI search notice", () => {
  it("is shown for a typed search without words, not after a click on a label", async () => {
    await initStore();
    const { SearchWarnings } = await import("./SearchBar");
    render(<SearchWarnings />);
    const warnings = [{ code: "semantic_query_empty", params: {}, message: "" }];
    act(() => useStore.setState({ activeQuery: "to:emma", warnings }));
    expect(screen.getByTestId("search-warnings")).toHaveTextContent("AI search is on hold");
    act(() => useStore.setState({ activeQuery: "label:Invoices", warnings }));
    expect(screen.queryByTestId("search-warnings")).toBeNull();
  });
});

describe("MessageView", () => {
  it("renders the sanitized HTML in a sandboxed iframe and blocks remote images", async () => {
    await initStore();
    render(<MessageView />);
    await act(async () => {
      await useStore.getState().runSearch("subject:collection");
    });
    const id = useStore.getState().results[0]?.id ?? -1;
    await act(async () => {
      await useStore.getState().openMessage(id);
    });
    const frame = screen.getByTestId("message-html");
    expect(frame).toHaveAttribute("sandbox");
    expect(frame.getAttribute("sandbox")).not.toContain("allow-scripts");
    const doc = frame.getAttribute("srcdoc") ?? "";
    expect(doc).not.toMatch(/<script/i);
    expect(doc).not.toContain("onclick");
    expect(doc).toContain("data:image/png;base64,");
    expect(doc).not.toContain("images.lumen-store.example");
    const banner = await screen.findByTestId("remote-images-banner");
    expect(banner).toHaveTextContent("2 remote images");
    fireEvent.click(screen.getByTestId("show-images"));
    await waitFor(() => expect(screen.getByTestId("message-html").getAttribute("srcdoc")).toContain("images.lumen-store.example"));
    expect(screen.queryByTestId("remote-images-banner")).toBeNull();
  });

  it("plain text: clickable links, attachments and thread", async () => {
    await initStore();
    render(<MessageView />);
    await act(async () => {
      await useStore.getState().runSearch("subject:migration");
    });
    await act(async () => {
      await useStore.getState().openMessage(useStore.getState().results[0]?.id ?? -1);
    });
    const link = screen.getByRole("link", { name: "https://doc.rust-lang.org/book/" });
    expect(link).toHaveAttribute("target", "_blank");
    expect(link).toHaveAttribute("rel", "noopener noreferrer");

    await act(async () => {
      await useStore.getState().runSearch("cornwall has:attachment");
    });
    await act(async () => {
      await useStore.getState().openMessage(useStore.getState().results[0]?.id ?? -1);
    });
    expect(screen.getAllByTestId("attachment")).toHaveLength(2);
    expect(screen.getByText("Conversation (4 messages)")).toBeInTheDocument();
  });

  it("shows the raw source", async () => {
    await initStore();
    render(<MessageView />);
    await act(async () => {
      await useStore.getState().openMessage(0);
    });
    expect(screen.queryByTestId("toggle-source")).toBeNull();
    fireEvent.click(screen.getByTestId("toggle-details"));
    fireEvent.click(screen.getByTestId("toggle-source"));
    expect(await screen.findByTestId("message-source")).toHaveTextContent("Message-ID:");
  });
});

const ENTITY = /&(amp|lt|gt|quot|#\d+);/;

/** Replaces the detail returned by the mock API for the opened message. */
function patchDetail(patch: (d: MessageDetail) => MessageDetail) {
  const original = mockApi.getMessage.bind(mockApi);
  vi.spyOn(mockApi, "getMessage").mockImplementation(async (mailboxId, id) => patch(await original(mailboxId, id)));
}

async function openFirst(query: string) {
  await act(async () => {
    await useStore.getState().runSearch(query);
  });
  await act(async () => {
    await useStore.getState().openMessage(useStore.getState().results[0]?.id ?? -1);
  });
}

const attachment = (over: Partial<Attachment>): Attachment => ({
  index: 0,
  filename: null,
  mime_type: "application/octet-stream",
  size: 1000,
  content_id: null,
  is_inline: false,
  ...over,
});

describe("previews (HTML-escaped by the backend)", () => {
  it("list, empty query: \">\" and \"&\" shown decoded", async () => {
    await initStore();
    // empty query (snippet null): only the relevant messages are kept (virtualized list)
    const wanted = useStore.getState().results.filter((m) => /budget|^Re: Kickoff meeting/.test(m.subject));
    expect(useStore.getState().activeQuery).toBe("");
    expect(wanted.every((m) => m.snippet === null)).toBe(true);
    act(() => useStore.setState({ results: wanted }));
    render(<MessageList />);
    const snippets = screen.getAllByTestId("message-row").map((r) => r.querySelector(".row-snippet")?.textContent ?? "");
    expect(snippets.some((t) => t.includes("> How about"))).toBe(true);
    expect(snippets.some((t) => t.includes("(R&D included)"))).toBe(true);
    expect(snippets.some((t) => ENTITY.test(t))).toBe(false);
  });

  it("list, filter without a text term, then a text term highlighted on the decoded text", async () => {
    await initStore();
    render(<MessageList />);
    await act(async () => {
      await useStore.getState().runSearch("subject:budget");
    });
    const row = () => screen.getAllByTestId("message-row")[0]?.querySelector(".row-snippet");
    expect(row()?.textContent).toContain("(R&D included)");
    expect(row()?.textContent).not.toMatch(ENTITY);
    await act(async () => {
      useStore.setState({ results: useStore.getState().results.map((m) => ({ ...m, snippet: null })), highlightTerms: ["included"] });
    });
    expect(row()?.querySelector("mark")?.textContent).toBe("included");
    expect(row()?.textContent).toContain("(R&D included)");
  });

  it("thread: decoded previews", async () => {
    await initStore();
    render(<MessageView />);
    await openFirst("subject:kickoff");
    const previews = Array.from(document.querySelectorAll(".thread-preview"), (e) => e.textContent ?? "");
    expect(previews.length).toBeGreaterThan(1);
    expect(previews.some((t) => t.includes("> How about"))).toBe(true);
    expect(previews.some((t) => ENTITY.test(t))).toBe(false);
  });
});

describe("attachments", () => {
  it("lists an inline PDF with a Content-ID and hides only the image displayed through cid:", async () => {
    patchDetail((d) => ({
      ...d,
      html_body: '<p>Hello</p><img src="cid:logo@example.com">',
      attachments: [
        attachment({ index: 0, filename: "logo.png", mime_type: "image/png", content_id: "logo@example.com", is_inline: true }),
        attachment({ index: 1, filename: "invoice.pdf", mime_type: "application/pdf", content_id: "invoice@example.com", is_inline: true }),
        attachment({ index: 2, filename: "photo.jpg", mime_type: "image/jpeg", content_id: "photo@example.com", is_inline: true }),
      ],
      inline_images: [{ content_id: "logo@example.com", mime_type: "image/png", data_url: "data:image/png;base64,AA==" }],
    }));
    await initStore();
    render(<MessageView />);
    await openFirst("subject:migration");
    const names = screen.getAllByTestId("attachment").map((li) => li.querySelector(".att-name")?.textContent);
    expect(names).toEqual(["invoice.pdf", "photo.jpg"]);
  });

  it("\"Save\" delegates the dialog to the backend and shows the written path", async () => {
    const save = vi.spyOn(mockApi, "saveAttachment").mockResolvedValue("/Users/emma/Downloads/x.command");
    await initStore();
    render(<MessageView />);
    await openFirst("cornwall has:attachment");
    fireEvent.click(screen.getAllByRole("button", { name: /^Save… / })[0] as HTMLElement);
    await waitFor(() => expect(save).toHaveBeenCalledWith(useStore.getState().activeMailboxId, useStore.getState().openId, 0));
    await waitFor(() => expect(useStore.getState().toasts.slice(-1)[0]).toMatchObject({ kind: "success", message: "/Users/emma/Downloads/x.command" }));
  });

  it("\"Save\" cancelled (null): no toast", async () => {
    vi.spyOn(mockApi, "saveAttachment").mockResolvedValue(null);
    await initStore();
    render(<MessageView />);
    await openFirst("cornwall has:attachment");
    fireEvent.click(screen.getAllByRole("button", { name: /^Save… / })[0] as HTMLElement);
    await act(async () => {});
    expect(useStore.getState().toasts).toEqual([]);
  });

  it("an attachment with a Content-ID but is_inline=false is listed (Apple Mail style invoice)", async () => {
    await initStore();
    render(<MessageView />);
    await openFirst("subject:invoice");
    const att = useStore.getState().detail?.attachments[0];
    expect(att?.content_id).not.toBeNull();
    expect(att?.is_inline).toBe(false);
    expect(screen.getAllByTestId("attachment").map((li) => li.textContent)).toEqual([expect.stringContaining("Invoice_2024-118.pdf")]);
  });

  it("shows the sanitized attachment name (control and bidi characters replaced)", async () => {
    patchDetail((d) => ({ ...d, attachments: [attachment({ index: 0, filename: "invoice\u202Efdp.exe" })] }));
    await initStore();
    render(<MessageView />);
    await openFirst("subject:migration");
    expect(screen.getByTestId("attachment").querySelector(".att-name")?.textContent).toBe("invoice_fdp.exe");
  });
});

describe("large HTML", () => {
  it("shows the text beyond the threshold and the HTML only on demand", async () => {
    patchDetail((d) => ({
      ...d,
      html_body: `<p>${"x".repeat(HTML_AUTO_RENDER_LIMIT)}</p>`,
      text_body: "Plain text version of the message",
    }));
    await initStore();
    render(<MessageView />);
    await openFirst("subject:migration");
    expect(screen.getByTestId("large-html-banner")).toBeInTheDocument();
    expect(screen.queryByTestId("message-html")).toBeNull();
    expect(screen.getByTestId("message-text")).toHaveTextContent("Plain text version of the message");
    fireEvent.click(screen.getByTestId("show-large-html"));
    expect(await screen.findByTestId("message-html")).toBeInTheDocument();
    expect(screen.queryByTestId("large-html-banner")).toBeNull();
  });

  it.each([
    ["an image written inside it", `<img src="data:image/png;base64,${"A".repeat(HTML_MARKUP_LIMIT)}">`, false],
    ["markup", "<b>x</b>".repeat(HTML_MARKUP_LIMIT / 8 + 1), true],
  ])("counts the markup, not the images: %s", async (_, html, large) => {
    patchDetail((d) => ({ ...d, html_body: html }));
    await initStore();
    render(<MessageView />);
    await openFirst("subject:migration");
    expect(screen.queryByTestId("large-html-banner") !== null).toBe(large);
  });

  it("a message whose HTML shows nothing falls back to its text", async () => {
    patchDetail((d) => ({ ...d, html_body: `${"<div>".repeat(600)}deep`, text_body: "deep" }));
    await initStore();
    render(<MessageView />);
    await openFirst("subject:migration");
    const frame = screen.getByTestId<HTMLIFrameElement>("message-html");
    // jsdom has no layout: `innerText` stands for what the browser draws
    Object.defineProperty(frame.contentDocument!.body, "innerText", { value: "\n" });
    fireEvent.load(frame);
    expect(await screen.findByTestId("message-text")).toHaveTextContent("deep");
    expect(screen.queryByTestId("message-html")).toBeNull();
  });

  it("truncated message (truncated: true): discreet banner, en then fr; absent otherwise", async () => {
    await initStore();
    const { unmount } = render(<MessageView />);
    await openFirst("subject:migration");
    expect(screen.queryByTestId("truncated-banner")).toBeNull();
    await openFirst('subject:"Christmas photos" -subject:Re');
    const banner = screen.getByTestId("truncated-banner");
    expect(banner).toHaveAttribute("role", "status");
    expect(banner).toHaveTextContent("Very large message: only the first 64 MiB were parsed, the body may be incomplete.");
    unmount();
    setLang("fr");
    render(<MessageView />);
    expect(screen.getByTestId("truncated-banner")).toHaveTextContent(
      "Message très volumineux : seuls les 64 premiers Mio ont été analysés, le corps peut être incomplet.",
    );
  });
});

describe("Welcome", () => {
  it("highlights the drop zone while files hover natively", async () => {
    let hover: ((active: boolean) => void) | null = null;
    const off = vi.fn();
    vi.spyOn(mockApi, "onDragHover").mockImplementation(async (cb) => {
      hover = cb;
      return off;
    });
    const { unmount } = render(<Welcome />);
    await waitFor(() => expect(hover).not.toBeNull());
    const zone = screen.getByTestId("welcome-drop");
    expect(zone).not.toHaveClass("is-dragging");
    act(() => hover?.(true));
    expect(zone).toHaveClass("is-dragging");
    act(() => hover?.(false));
    expect(zone).not.toHaveClass("is-dragging");
    unmount();
    expect(off).toHaveBeenCalled();
  });

  it("mock mode: file dragenter/dragleave on the window", async () => {
    const subscribe = vi.spyOn(mockApi, "onDragHover");
    render(<Welcome />);
    await waitFor(() => expect(subscribe).toHaveBeenCalled());
    await subscribe.mock.results[0]?.value;
    const zone = screen.getByTestId("welcome-drop");
    const drag = (type: string) => {
      const ev = new Event(type, { bubbles: true });
      Object.defineProperty(ev, "dataTransfer", { value: { types: ["Files"] } });
      window.dispatchEvent(ev);
    };
    act(() => drag("dragenter"));
    await waitFor(() => expect(zone).toHaveClass("is-dragging"));
    act(() => drag("dragleave"));
    await waitFor(() => expect(zone).not.toHaveClass("is-dragging"));
  });
});

describe("App", () => {
  it("shows the welcome screen when no mailbox is open", async () => {
    resetMock({ empty: true });
    render(<App />);
    expect(await screen.findByTestId("welcome")).toBeInTheDocument();
    expect(screen.getByTestId("open-button")).toBeInTheDocument();
  });

  it("shows the mock mailbox, navigates with the keyboard and closes with Esc", async () => {
    render(<App />);
    expect(await screen.findByTestId("sidebar-mailbox")).toHaveTextContent("All mail");
    await waitFor(() => expect(screen.getAllByTestId("message-row").length).toBeGreaterThan(0));
    fireEvent.keyDown(window, { key: "j" });
    await waitFor(() => expect(screen.getByTestId("message-view")).toBeInTheDocument());
    fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => expect(screen.queryByTestId("message-view")).toBeNull());
    fireEvent.keyDown(window, { key: "/" });
    expect(screen.getByTestId("search-input")).toHaveFocus();
  });

  it("hidden reading pane: closing a message restores the list position", async () => {
    render(<App />);
    await waitFor(() => expect(screen.getAllByTestId("message-row").length).toBeGreaterThan(0));
    fireEvent.click(screen.getByTestId("toggle-reader"));
    userScroll(screen.getByTestId("message-list"), 1500);
    const row = screen.getAllByTestId("message-row").find((r) => r.getAttribute("data-id") === String(useStore.getState().results[22]?.id));
    if (!row) throw new Error("row expected");
    fireEvent.click(row);
    fireEvent.keyDown(window, { key: "Enter" });
    await waitFor(() => expect(screen.getByTestId("message-view")).toBeInTheDocument());
    expect(screen.queryByTestId("message-list")).toBeNull();
    trackScrollTo(Element.prototype);
    fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => expect(screen.getByTestId("message-list")).toBeInTheDocument());
    await waitFor(() => expect(screen.getByTestId("message-list").scrollTop).toBe(1500));
    // the selected row is visible (rendered by the virtualized list)
    expect(screen.getByTestId("message-list").querySelector('[aria-selected="true"]')).not.toBeNull();
  });

  it("a stale mailbox shows its state and the Reindex button, not an empty list", async () => {
    // file changed since the last session: restored as "stale" by list_mailboxes
    const original = mockApi.listMailboxes.bind(mockApi);
    vi.spyOn(mockApi, "listMailboxes").mockImplementation(async () =>
      (await original()).map((m) => ({
        ...m,
        status: "stale" as const,
        status_reason: "modified" as const,
        status_message: "File modified since indexing",
      })),
    );
    const search = vi.spyOn(mockApi, "search");
    render(<App />);
    const panel = await screen.findByTestId("mailbox-state");
    expect(panel).toHaveTextContent("The file has changed");
    expect(within(panel).getByRole("button", { name: "Reindex" })).toBeInTheDocument();
    expect(screen.queryByTestId("message-list")).toBeNull();
    expect(screen.queryByText("Searching…")).toBeNull();
    expect(search).not.toHaveBeenCalled();
  });

  it("the automatic labels stay behind More labels, except the one in use", async () => {
    render(<App />);
    const more = await screen.findByTestId("more-labels");
    const names = () => screen.getAllByTestId("sidebar-label").map((x) => x.getAttribute("data-label"));
    expect(names()).toContain("Family");
    expect(names()).not.toContain("Category Promotions");
    act(() => void useStore.getState().runSearch('label:"Category Promotions"'));
    await waitFor(() => expect(names()).toContain("Category Promotions"));
    expect(names()).not.toContain("Archived");
    fireEvent.click(more);
    expect(more).toHaveAttribute("aria-expanded", "true");
    expect(names()).toContain("Archived");
  });

  it("clicking a label selects only that label; clicking it again clears the query", async () => {
    render(<App />);
    fireEvent.click(await screen.findByTestId("more-labels"));
    const promotions = screen.getByRole("button", { name: /Category Promotions/ });
    const invoices = screen.getByRole("button", { name: /Invoices/ });
    fireEvent.click(promotions);
    await waitFor(() => expect(useStore.getState().activeQuery).toBe('label:"Category Promotions"'));
    await waitFor(() => expect(screen.getByTestId("result-count")).toHaveTextContent("2 results"));
    expect(promotions).toHaveAttribute("aria-pressed", "true");
    // a plain click on another label replaces the query (no accumulation)
    fireEvent.click(invoices);
    await waitFor(() => expect(useStore.getState().activeQuery).toBe("label:Invoices"));
    expect(promotions).toHaveAttribute("aria-pressed", "false");
    expect(invoices).toHaveAttribute("aria-pressed", "true");
    // free text is replaced too
    act(() => void useStore.getState().runSearch("invoice from:liam"));
    await waitFor(() => expect(invoices).toHaveAttribute("aria-pressed", "false"));
    fireEvent.click(invoices);
    await waitFor(() => expect(useStore.getState().activeQuery).toBe("label:Invoices"));
    // plain click on the label that is the whole query: deselected, full list
    fireEvent.click(invoices);
    await waitFor(() => expect(useStore.getState().activeQuery).toBe(""));
    expect(invoices).toHaveAttribute("aria-pressed", "false");
    await waitFor(() => expect(screen.getByTestId("result-count")).toHaveTextContent("45 messages"));
  });

  it("Cmd/Ctrl/Shift+click (or Enter with the modifier) combines labels by toggling them", async () => {
    render(<App />);
    fireEvent.click(await screen.findByTestId("more-labels"));
    const promotions = screen.getByRole("button", { name: /Category Promotions/ });
    const invoices = screen.getByRole("button", { name: /Invoices/ });
    fireEvent.click(promotions);
    await waitFor(() => expect(useStore.getState().activeQuery).toBe('label:"Category Promotions"'));
    fireEvent.click(invoices, { metaKey: true });
    await waitFor(() => expect(useStore.getState().activeQuery).toBe('label:"Category Promotions" label:Invoices'));
    expect(promotions).toHaveAttribute("aria-pressed", "true");
    expect(invoices).toHaveAttribute("aria-pressed", "true");
    // combine click on a present label removes only that label
    fireEvent.click(promotions, { ctrlKey: true });
    await waitFor(() => expect(useStore.getState().activeQuery).toBe("label:Invoices"));
    expect(promotions).toHaveAttribute("aria-pressed", "false");
    fireEvent.click(promotions, { shiftKey: true });
    await waitFor(() => expect(useStore.getState().activeQuery).toBe('label:Invoices label:"Category Promotions"'));
    // keyboard: Enter with a modifier combines (removes here)
    fireEvent.keyDown(invoices, { key: "Enter", ctrlKey: true });
    await waitFor(() => expect(useStore.getState().activeQuery).toBe('label:"Category Promotions"'));
    // Enter without modifier is left to the native button click (plain selection)
    const plain = fireEvent.keyDown(invoices, { key: "Enter" });
    expect(plain).toBe(true);
    expect(useStore.getState().activeQuery).toBe('label:"Category Promotions"');
    // combine keeps free text
    act(() => void useStore.getState().runSearch("invoice"));
    await waitFor(() => expect(promotions).toHaveAttribute("aria-pressed", "false"));
    fireEvent.click(invoices, { metaKey: true });
    await waitFor(() => expect(useStore.getState().activeQuery).toBe("invoice label:Invoices"));
  });
});

describe("mail sources (v0.5)", () => {
  it("Welcome: the folder button imports the picked folder", async () => {
    resetMock({ empty: true });
    render(<App />);
    fireEvent.click(await screen.findByTestId("welcome-open-folder"));
    const item = await screen.findByTestId("sidebar-mailbox");
    expect(item).toHaveTextContent("Exported messages");
    expect(item).toHaveAttribute("data-kind", "folder");
  });

  it("toolbar: the Open button picks files, its menu offers files or a folder", async () => {
    render(<App />);
    await screen.findByTestId("sidebar-mailbox");
    const pickFiles = vi.spyOn(mockApi, "pickMailFiles");
    const pickFolder = vi.spyOn(mockApi, "pickFolder");
    fireEvent.click(screen.getByTestId("open-button"));
    await waitFor(() => expect(pickFiles).toHaveBeenCalledTimes(1));

    const toggle = screen.getByTestId("open-menu-button");
    expect(toggle).toHaveAttribute("aria-haspopup", "menu");
    expect(toggle).toHaveAttribute("aria-label", "More ways to open");
    fireEvent.click(toggle);
    const menu = await screen.findByTestId("open-menu");
    expect(within(menu).getByRole("menuitem", { name: "Open mbox, eml, zip or gz files" })).toBeInTheDocument();
    fireEvent.click(within(menu).getByRole("menuitem", { name: "Open a folder of .eml files" }));
    await waitFor(() => expect(pickFolder).toHaveBeenCalledTimes(1));
    expect(screen.queryByTestId("open-menu")).toBeNull();
    await waitFor(() => expect(screen.getAllByTestId("sidebar-mailbox").some((m) => m.getAttribute("data-kind") === "folder")).toBe(true));
  });

  it("sidebar: an icon per kind, the source path in the tooltip and the folder status text", async () => {
    render(<App />);
    await screen.findByTestId("sidebar-mailbox");
    await act(async () => {
      await useStore.getState().openPaths(["/Users/emma/Desktop/Lease signed.eml"]);
      await useStore.getState().openPaths(["/Users/emma/Documents/Exported messages"]);
    });
    const items = await screen.findAllByTestId("sidebar-mailbox");
    const byKind = (kind: string) => items.find((m) => m.getAttribute("data-kind") === kind);
    const mbox = byKind("mbox");
    const eml = byKind("eml");
    const folder = byKind("folder");
    if (!mbox || !eml || !folder) throw new Error("three mailboxes expected");

    expect(mbox.querySelector("[data-icon=mbox]")).not.toBeNull();
    expect(eml.querySelector("[data-icon=envelope]")).not.toBeNull();
    expect(folder.querySelector("[data-icon=folder]")).not.toBeNull();

    expect(mbox).toHaveAttribute("title", "/Users/emma/Takeout/Mail/All mail.mbox");
    expect(eml).toHaveAttribute("title", "Imported from /Users/emma/Desktop/Lease signed.eml");
    expect(folder).toHaveAttribute("title", "Imported from /Users/emma/Documents/Exported messages");

    // ready folder mailbox: "Imported from a folder" under the counters
    act(() => {
      const st = useStore.getState();
      const info = st.mailboxes.find((m) => m.kind === "folder");
      if (info) st.applyMailboxUpdate({ ...info, status: "ready", progress: null });
    });
    await waitFor(() => expect(within(folder).getByText("Imported from a folder")).toBeInTheDocument());
    expect(within(mbox).queryByText("Imported from a folder")).toBeNull();

    act(() => setLang("fr"));
    act(() => useStore.setState({ lang: "fr" }));
    await waitFor(() => expect(within(folder).getByText("Importé depuis un dossier")).toBeInTheDocument());
  });
});

describe("mail sources (v0.8)", () => {
  const TAKEOUT = "/Users/emma/Downloads/Takeout.zip";

  it("sidebar: an icon, a tooltip and a source line for Maildir folders, zip archives and .gz files", async () => {
    render(<App />);
    await screen.findByTestId("sidebar-mailbox");
    await act(async () => {
      await useStore.getState().openPaths(["/Users/emma/Mail/Maildir", "/Users/emma/Archives/Old mail.mbox.gz", TAKEOUT]);
    });
    const items = await screen.findAllByTestId("sidebar-mailbox");
    const byKind = (kind: string) => items.filter((m) => m.getAttribute("data-kind") === kind);
    const [maildir] = byKind("maildir");
    const [gzip] = byKind("gzip");
    const zips = byKind("archive_zip");
    if (!maildir || !gzip || zips.length !== 2) throw new Error("a Maildir, a .gz and two zip entries expected");

    expect(maildir.querySelector("[data-icon=maildir]")).not.toBeNull();
    expect(gzip.querySelector("[data-icon=compressed]")).not.toBeNull();
    expect(zips.every((z) => z.querySelector("[data-icon=archive]") !== null)).toBe(true);
    expect(maildir).toHaveAttribute("title", "Maildir folder imported from /Users/emma/Mail/Maildir");
    expect(gzip).toHaveAttribute("title", "Extracted from the compressed file /Users/emma/Archives/Old mail.mbox.gz");
    expect(zips[0]).toHaveAttribute("title", `Extracted from Takeout/Mail/Inbox.mbox in the zip archive ${TAKEOUT}`);
    expect(zips.map((z) => z.querySelector(".mb-name")?.textContent)).toEqual(["Takeout: Inbox", "Takeout: Sent"]);

    act(() => {
      const st = useStore.getState();
      for (const info of st.mailboxes) if (info.status === "indexing") st.applyMailboxUpdate({ ...info, status: "ready", progress: null });
    });
    await waitFor(() => expect(within(maildir).getByText("Imported from a Maildir folder")).toBeInTheDocument());
    await waitFor(() => expect(within(gzip).getByText("Extracted from a .gz file")).toBeInTheDocument());
    await waitFor(() =>
      expect(within(zips[0] as HTMLElement).getByText("Extracted from a zip archive")).toBeInTheDocument(),
    );
  });

  it("the indexing panel shows the extraction of an archive, which happens in the indexing job", async () => {
    render(<App />);
    await screen.findByTestId("sidebar-mailbox");
    await act(async () => {
      await useStore.getState().openPaths([TAKEOUT]);
    });
    const panel = await screen.findByTestId("indexing-panel");
    expect(within(panel).getByText("Extracting the compressed file")).toBeInTheDocument();
    // the mailboxes of one archive are told apart by their tooltip
    const titles = screen
      .getAllByTestId("sidebar-mailbox")
      .filter((m) => m.getAttribute("data-kind") === "archive_zip")
      .map((m) => m.getAttribute("title"));
    expect(titles).toEqual([
      `Extracted from Takeout/Mail/Inbox.mbox in the zip archive ${TAKEOUT}`,
      `Extracted from Takeout/Mail/Sent.mbox in the zip archive ${TAKEOUT}`,
    ]);
  });

  it("one part of a split export: a warning sign in the sidebar and the warning above the list", async () => {
    render(<App />);
    await screen.findByTestId("sidebar-mailbox");
    await act(async () => {
      await useStore.getState().openPaths(["/Users/emma/Downloads/takeout-20261130T091500Z-001.zip"]);
    });
    const text =
      "This mailbox is part 1 of a Google Takeout export split into several zip files. Open all the zip files together to see every message.";
    const badge = await screen.findByTestId("mailbox-warning-badge");
    expect(badge).toHaveAttribute("title", text);
    // shown in the indexing panel, then above the list
    expect(within(screen.getByTestId("indexing-panel")).getByTestId("mailbox-warnings")).toHaveTextContent(text);
    act(() => {
      const st = useStore.getState();
      const info = st.mailboxes.find((m) => m.id === st.activeMailboxId);
      if (info) st.applyMailboxUpdate({ ...info, status: "ready", progress: null });
    });
    await waitFor(() => expect(screen.queryByTestId("indexing-panel")).toBeNull());
    expect(await screen.findByTestId("mailbox-warnings")).toHaveTextContent(text);
    act(() => setLang("fr"));
    act(() => useStore.setState({ lang: "fr" }));
    await waitFor(() => expect(screen.getByTestId("mailbox-warnings")).toHaveTextContent(/^Cette boîte mail est la partie 1/));
  });

  it("Welcome: a recent zip archive is listed again and every entry reopens", async () => {
    resetMock({ empty: true });
    useStore.setState({ recentPaths: [TAKEOUT] });
    const list = vi.spyOn(mockApi, "listArchive");
    render(<App />);
    fireEvent.click(await screen.findByTestId("recent-file"));
    await waitFor(() => expect(screen.getAllByTestId("sidebar-mailbox")).toHaveLength(2));
    expect(list).toHaveBeenCalledWith(TAKEOUT);
  });
});

describe("update prompt", () => {
  const PROMPT = { version: "0.0.1", url: "https://github.com/baptgb/mbox-viewer/releases/tag/v0.0.1", current: "0.0.0-mock" };
  afterEach(() => window.localStorage.removeItem("mbox-viewer.settings"));

  it("update prompt: shows the versions, focuses See the release, Escape writes skipped", async () => {
    const open = vi.spyOn(mockApi, "openExternal").mockResolvedValue();
    useStore.setState({ updatePrompt: PROMPT });
    render(<UpdatePrompt />);
    const dialog = screen.getByTestId("update-prompt");
    expect(within(dialog).getByText("Ibidem 0.0.1 is out")).toBeTruthy();
    expect(dialog.textContent).toContain(
      "You have 0.0.0-mock. Download it from the release page, then install it as you did the first time; your mailboxes, tags and folders stay.",
    );
    expect(document.activeElement).toBe(screen.getByTestId("update-see"));
    expect(screen.getByTestId("update-later").textContent).toBe("Later");
    expect(screen.getByTestId("update-see").textContent).toBe("See the release");
    fireEvent.keyDown(document.activeElement ?? document.body, { key: "Escape" });
    await waitFor(() => expect(screen.queryByTestId("update-prompt")).toBeNull());
    await waitFor(async () => expect((await mockApi.getSettings()).updates.skipped).toBe("0.0.1"));
    expect(useStore.getState().settings.updates.skipped).toBe("0.0.1");
    expect(open).not.toHaveBeenCalled();
  });

  it("update prompt: See the release opens the url and writes skipped", async () => {
    const open = vi.spyOn(mockApi, "openExternal").mockResolvedValue();
    useStore.setState({ updatePrompt: PROMPT });
    render(<UpdatePrompt />);
    fireEvent.click(screen.getByTestId("update-see"));
    await waitFor(() => expect(open).toHaveBeenCalledWith(PROMPT.url));
    await waitFor(async () => expect((await mockApi.getSettings()).updates.skipped).toBe("0.0.1"));
    expect(screen.queryByTestId("update-prompt")).toBeNull();
  });

  it("update prompt: Later writes skipped without opening anything, in French too", async () => {
    setLang("fr");
    const open = vi.spyOn(mockApi, "openExternal").mockResolvedValue();
    useStore.setState({ updatePrompt: PROMPT });
    render(<UpdatePrompt />);
    expect(screen.getByText("Ibidem 0.0.1 est disponible")).toBeTruthy();
    fireEvent.click(screen.getByTestId("update-later"));
    await waitFor(async () => expect((await mockApi.getSettings()).updates.skipped).toBe("0.0.1"));
    expect(open).not.toHaveBeenCalled();
    expect(screen.queryByTestId("update-prompt")).toBeNull();
  });
});
