import { useVirtualizer } from "@tanstack/react-virtual";
import { memo, useEffect, useLayoutEffect, useMemo, useRef, useState, type MouseEvent, type PointerEvent } from "react";
import type { ExportFormat, FolderInfo, MessageSummary, SortOrder, TagInfo } from "../api";
import { beginRowDrag, cancelDrag, consumeSuppressedClick } from "../dnd";
import { getLocale, t, tn } from "../i18n";
import { activeFolderId, proposedFolderName, sortByName, tagColor, tagState } from "../lib/annotations";
import { exportSelectionName } from "../lib/exportFiles";
import { isDynamic } from "../lib/folders";
import { formatAddress, formatAddressList, formatFullDate, formatListDate, formatSize } from "../lib/format";
import { decodeEntities, highlightText, parseSnippet } from "../lib/highlight";
import { isEditableTarget } from "../lib/focus";
import { hasSystemLabel } from "../lib/labels";
import { useStore } from "../store";
import { Highlighted } from "./Highlighted";
import { TagDots } from "./AnnotationBits";
import { ContextMenu, type MenuEntry } from "./ContextMenu";
import { FacetChips, FacetsPanel, FacetsToggle } from "./FacetsPanel";
import { ChevronDownIcon, CloseIcon, DynamicFolderIcon, FolderIcon, FolderPlusIcon, MeaningIcon, PaperclipIcon, StarIcon } from "./Icons";
import { LabelChips } from "./LabelChips";
import { MailboxWarnings } from "./MailboxState";
import { SearchWarnings } from "./SearchBar";
import "./MessageList.css";

export const ROW_HEIGHT = 62;

function senderText(m: MessageSummary): string {
  if (hasSystemLabel(m.labels, "sent") || hasSystemLabel(m.labels, "drafts")) {
    const names = formatAddressList(m.to);
    if (names) return t("list.to", { names });
  }
  const from = m.from[0];
  return (from && formatAddress(from)) || t("list.unknownSender");
}

interface RowProps {
  m: MessageSummary;
  selected: boolean;
  opened: boolean;
  terms: readonly string[];
  now: Date;
  locale: string;
  start: number;
  tags: ReadonlyMap<string, TagInfo>;
  onPick(id: number, e: MouseEvent): void;
  onOpen(id: number): void;
  onMenu(id: number, e: MouseEvent): void;
  onPointerDown(id: number, e: PointerEvent): void;
}

const Row = memo(function Row({ m, selected, opened, terms, now, locale, start, tags, onPick, onOpen, onMenu, onPointerDown }: RowProps) {
  const unread = hasSystemLabel(m.labels, "unread");
  const starred = hasSystemLabel(m.labels, "starred");
  const subject = m.subject.trim() || t("list.noSubject");
  const subjectSegs = useMemo(() => highlightText(subject, terms), [subject, terms]);
  const excerpt = useMemo(
    // `preview` is HTML-escaped (contract): decoded before highlighting
    () => (m.snippet ? parseSnippet(m.snippet) : highlightText(decodeEntities(m.preview), terms)),
    [m.snippet, m.preview, terms],
  );
  const sender = senderText(m);
  const senderSegs = useMemo(() => highlightText(sender, terms), [sender, terms]);
  const cls = ["row", unread && "is-unread", selected && "is-selected", opened && "is-open"].filter(Boolean).join(" ");

  return (
    <div
      id={`msg-${m.id}`}
      role="option"
      aria-selected={selected}
      data-testid="message-row"
      data-id={m.id}
      className={cls}
      style={{ transform: `translateY(${start}px)`, height: ROW_HEIGHT }}
      onClick={(e) => onPick(m.id, e)}
      onDoubleClick={() => onOpen(m.id)}
      onContextMenu={(e) => onMenu(m.id, e)}
      onPointerDown={(e) => onPointerDown(m.id, e)}
    >
      <div className="row-line">
        <span className="row-flag" aria-hidden="true">
          {starred ? <StarIcon size={13} filled className="row-star" /> : unread ? <span className="row-dot" /> : null}
        </span>
        <span className="row-from" title={sender}>
          <Highlighted segments={senderSegs} />
        </span>
        <span className="row-meta">
          <TagDots tagIds={m.tag_ids} tags={tags} />
          {m.has_attachment && (
            <span className="row-clip" title={tn("list.attachments", m.attachment_count)}>
              <PaperclipIcon size={13} />
              <span className="visually-hidden">{tn("list.attachments", m.attachment_count)}</span>
            </span>
          )}
          <span className="row-size">{formatSize(m.size, locale)}</span>
          <time
            className="row-date"
            dateTime={m.date !== null ? new Date(m.date * 1000).toISOString() : undefined}
            title={formatFullDate(m.date, locale)}
          >
            {formatListDate(m.date, now, locale)}
          </time>
        </span>
      </div>
      <div className="row-line row-line-2">
        <span className="row-flag" />
        <span className="row-text">
          <LabelChips labels={m.labels} />
          {m.attachment_match === true && (
            <span className="row-att-match" title={t("list.attachmentMatchTitle")} data-testid="attachment-match">
              <PaperclipIcon size={11} />
              {t("list.attachmentMatch")}
            </span>
          )}
          {m.semantic_match === true && (
            <span className="row-att-match row-sem-match" title={t("list.semanticMatchTitle")} data-testid="semantic-match">
              <MeaningIcon size={11} />
              {t("list.semanticMatch")}
            </span>
          )}
          <span className="row-subject">
            <Highlighted segments={subjectSegs} />
          </span>
          {excerpt.length > 0 && (
            <span className="row-snippet">
              <span className="row-sep"> · </span>
              <Highlighted segments={excerpt} />
            </span>
          )}
        </span>
      </div>
    </div>
  );
});

/**
 * Overrides of a folder entry of "Add to folder" and "Save to folder" for a dynamic folder: shown
 * with its icon, disabled, with the reason under its name.
 */
function dynamicFolderEntry(folder: FolderInfo): Partial<Extract<MenuEntry, { type: "item" }>> {
  if (!isDynamic(folder)) return {};
  return { icon: <DynamicFolderIcon size={14} />, disabled: true, hint: t("menu.dynamicFolderHint") };
}

function SaveToFolder() {
  const activeQuery = useStore((s) => s.activeQuery);
  const annotations = useStore((s) => s.annotations);
  const [menu, setMenu] = useState<{ x: number; y: number } | null>(null);
  if (!annotations) return null;

  const entries = (): MenuEntry[] => {
    const s = useStore.getState();
    const query = activeQuery;
    // dynamic folders take their messages from their own query: listed, but not selectable
    const folders: MenuEntry[] = sortByName(annotations.folders, getLocale()).map((f) => ({
      type: "item",
      key: f.id,
      label: f.name,
      icon: <FolderIcon size={14} />,
      testId: "save-folder-option",
      ...dynamicFolderEntry(f),
      onSelect: () =>
        void (async () => {
          const ok = await s.guard(s.addSearchToFolder(f.id, query).then(() => true));
          if (ok) s.pushToast("success", t("toast.searchSaved", { name: f.name }));
        })(),
    }));
    return [
      ...folders,
      ...(folders.length ? [{ type: "separator", key: "sep" } as MenuEntry] : []),
      {
        type: "item",
        key: "new",
        label: t("menu.newFolder"),
        testId: "save-folder-new",
        onSelect: () => s.openDialog({ kind: "new-folder", ids: [], query, fromSearch: true, name: proposedFolderName(query, annotations.folders) }),
      },
      {
        type: "item",
        key: "dynamic",
        label: t("list.saveDynamic"),
        icon: <DynamicFolderIcon size={14} />,
        testId: "save-dynamic-folder",
        onSelect: () =>
          s.openDialog({ kind: "new-folder", ids: [], query, fromSearch: true, name: proposedFolderName(query, annotations.folders), dynamic: true }),
      },
    ];
  };

  return (
    <>
      <button
        type="button"
        className="btn btn-quiet list-save"
        aria-haspopup="menu"
        aria-expanded={menu !== null}
        aria-label={t("list.saveToFolder")}
        title={t("list.saveToFolder")}
        data-testid="save-to-folder"
        onClick={(e) => {
          const r = e.currentTarget.getBoundingClientRect();
          setMenu({ x: r.left, y: r.bottom + 4 });
        }}
      >
        <FolderPlusIcon />
        <span className="list-save-label">{t("list.saveToFolder")}</span>
        <ChevronDownIcon size={12} />
      </button>
      {menu && <ContextMenu x={menu.x} y={menu.y} label={t("list.saveToFolder")} entries={entries()} onClose={() => setMenu(null)} />}
    </>
  );
}

function ListHeader() {
  const total = useStore((s) => s.total);
  const activeQuery = useStore((s) => s.activeQuery);
  const tookMs = useStore((s) => s.tookMs);
  const status = useStore((s) => s.searchStatus);
  const sort = useStore((s) => s.sort);
  const setSort = useStore((s) => s.setSort);
  const selectedCount = useStore((s) => s.selectedIds.length);
  const clearSelection = useStore((s) => s.clearSelection);

  return (
    <div className="list-head">
      {selectedCount > 1 ? (
        <span className="list-selection" data-testid="selection-count" aria-live="polite">
          {tn("list.selected", selectedCount)}
          <button type="button" className="icon-btn" onClick={clearSelection} aria-label={t("list.clearSelection")} title={t("list.clearSelection")}>
            <CloseIcon size={12} />
          </button>
        </span>
      ) : null}
      <span className={`list-count${selectedCount > 1 ? " visually-hidden" : ""}`} data-testid="result-count" aria-live="polite">
        {status === "ready" || status === "loading"
          ? activeQuery
            ? tn("list.results", total)
            : tn("list.messages", total)
          : ""}
      </span>
      {status === "ready" && selectedCount <= 1 && <span className="list-took">{t("list.took", { ms: tookMs })}</span>}
      <span className="list-head-spacer" />
      {activeQuery && status === "ready" && total > 0 && <SaveToFolder />}
      {(status === "ready" || status === "loading") && <FacetsToggle />}
      <label className="list-sort">
        <span>{t("list.sort")}</span>
        <select value={sort} onChange={(e) => setSort(e.target.value as SortOrder)} data-testid="sort-select">
          <option value="date_desc">{t("sort.date_desc")}</option>
          <option value="date_asc">{t("sort.date_asc")}</option>
          <option value="relevance">{t("sort.relevance")}</option>
        </select>
      </label>
    </div>
  );
}

/** Context menu of a row: tags, folders, copy of the sender address. */
function RowMenu({ x, y, rowId, ids, onClose }: { x: number; y: number; rowId: number; ids: number[]; onClose(): void }) {
  const annotations = useStore((s) => s.annotations);
  const results = useStore((s) => s.results);
  const activeQuery = useStore((s) => s.activeQuery);
  if (!annotations) return null;
  const s = useStore.getState();
  const locale = getLocale();
  const row = results.find((m) => m.id === rowId);
  const sender = row?.from.find((a) => a.address?.trim())?.address?.trim() ?? null;
  const currentFolder = annotations.folders.find((f) => f.id === activeFolderId(activeQuery, annotations));

  const tagEntries: MenuEntry[] = sortByName(annotations.tags, locale).map((tag) => {
    const state = tagState(tag.id, ids, results);
    return {
      type: "item",
      key: tag.id,
      label: tag.name,
      swatch: tagColor(tag.color).bg,
      checked: state,
      keepOpen: true,
      testId: "menu-tag-option",
      onSelect: () => void s.guard(state === true ? s.setTags(ids, [], [tag.id]) : s.setTags(ids, [tag.id], [])),
    };
  });
  // dynamic folders cannot be chosen: their messages come from their query
  const folderEntries: MenuEntry[] = sortByName(annotations.folders, locale).map((f) => ({
    type: "item",
    key: f.id,
    label: f.name,
    icon: <FolderIcon size={14} />,
    testId: "menu-folder-option",
    ...dynamicFolderEntry(f),
    onSelect: () =>
      void (async () => {
        const ok = await s.guard(s.addToFolder(f.id, ids).then(() => true));
        if (ok) s.pushToast("success", tn("toast.addedToFolder", ids.length, { name: f.name }));
      })(),
  }));

  const entries: MenuEntry[] = [
    {
      type: "submenu",
      key: "tags",
      label: t("menu.tags"),
      testId: "menu-tags",
      entries: [
        ...tagEntries,
        ...(tagEntries.length ? [{ type: "separator", key: "sep-t" } as MenuEntry] : []),
        { type: "item", key: "new-tag", label: t("menu.newTag"), testId: "menu-new-tag", onSelect: () => s.openDialog({ kind: "new-tag", ids }) },
      ],
    },
    {
      type: "submenu",
      key: "folders",
      label: t("menu.addToFolder"),
      testId: "menu-folders",
      entries: [
        ...folderEntries,
        ...(folderEntries.length ? [{ type: "separator", key: "sep-f" } as MenuEntry] : []),
        {
          type: "item",
          key: "new-folder",
          label: t("menu.newFolder"),
          testId: "menu-new-folder",
          onSelect: () => s.openDialog({ kind: "new-folder", ids, query: null, fromSearch: false, name: "" }),
        },
      ],
    },
  ];
  // a dynamic folder takes its messages from its query: nothing to remove by hand
  if (currentFolder && !isDynamic(currentFolder)) {
    entries.push({
      type: "item",
      key: "remove-folder",
      label: t("menu.removeFromFolder", { name: currentFolder.name }),
      testId: "menu-remove-folder",
      onSelect: () => {
        void (async () => {
          const ok = await s.guard(s.removeFromFolder(currentFolder.id, ids).then(() => true));
          if (ok) s.pushToast("success", tn("toast.removedFromFolder", ids.length, { name: currentFolder.name }));
        })();
      },
    });
  }
  const exportAs = (format: ExportFormat) => () => void s.exportMessages({ ids }, format, exportSelectionName(ids.length));
  entries.push(
    {
      type: "submenu",
      key: "export",
      label: t("menu.exportSelected"),
      testId: "menu-export",
      disabled: s.exporting,
      entries: [
        { type: "item", key: "export-mbox", label: t("menu.exportAsMbox"), testId: "menu-export-mbox", onSelect: exportAs("mbox") },
        { type: "item", key: "export-eml-zip", label: t("menu.exportAsEmlZip"), testId: "menu-export-eml-zip", onSelect: exportAs("eml_zip") },
      ],
    },
    { type: "separator", key: "sep" },
    {
      type: "item",
      key: "copy-sender",
      label: t("menu.copySender"),
      disabled: !sender,
      testId: "menu-copy-sender",
      onSelect: () => {
        if (sender) void s.copyAddress(sender);
      },
    },
  );
  return <ContextMenu x={x} y={y} label={tn("menu.messages", ids.length)} entries={entries} onClose={onClose} />;
}

/**
  * Scroll position stored outside the component: the list is unmounted when a message opens
  * full screen (reading pane hidden) and must get its position back when it closes.
  * Key = mailbox + search: a new search starts from the top.
 */
let scrollMemory: { key: string; top: number } | null = null;

export function MessageList() {
  const results = useStore((s) => s.results);
  const total = useStore((s) => s.total);
  const status = useStore((s) => s.searchStatus);
  const error = useStore((s) => s.searchError);
  const loadingMore = useStore((s) => s.loadingMore);
  const selectedId = useStore((s) => s.selectedId);
  const openId = useStore((s) => s.openId);
  const terms = useStore((s) => s.highlightTerms);
  const activeQuery = useStore((s) => s.activeQuery);
  const selectedIds = useStore((s) => s.selectedIds);
  const clickRow = useStore((s) => s.clickRow);
  const annotations = useStore((s) => s.annotations);
  const openMessage = useStore((s) => s.openMessage);
  const loadMore = useStore((s) => s.loadMore);
  const runSearch = useStore((s) => s.runSearch);
  const searchGen = useStore((s) => s.searchGen);
  const mailboxId = useStore((s) => s.activeMailboxId);
  const activeMailbox = useStore((s) => s.mailboxes.find((m) => m.id === s.activeMailboxId) ?? null);
  const memoryKey = `${mailboxId ?? ""}#${searchGen}`;

  const scrollRef = useRef<HTMLDivElement>(null);
  const [restore] = useState(() => (scrollMemory && scrollMemory.key === memoryKey ? scrollMemory : null));
  const virtualizer = useVirtualizer({
    count: results.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => ROW_HEIGHT,
    overscan: 12,
    initialOffset: restore?.top ?? 0,
  });
  const virtualItems = virtualizer.getVirtualItems();
  const lastIndex = virtualItems.length ? (virtualItems[virtualItems.length - 1]?.index ?? -1) : -1;

  // Infinite scrolling: loads the next page when approaching the end.
  useEffect(() => {
    if (lastIndex >= 0 && lastIndex >= results.length - 10 && results.length < total) void loadMore();
  }, [lastIndex, results.length, total, loadMore]);

  // Remount (reading pane hidden, message closed): scroll position restored.
  const restoredRef = useRef(false);
  useLayoutEffect(() => {
    if (restoredRef.current || !scrollRef.current) return;
    restoredRef.current = true;
    if (restore && restore.key === memoryKey && restore.top > 0) virtualizer.scrollToOffset(restore.top);
  });

  // Keeps the selection visible when IT changes (keyboard navigation, next page loaded
  // by moveSelection), not when pages are appended while the user is scrolling.
  const lastScrolledId = useRef<number | null>(null);
  useEffect(() => {
    if (selectedId === null) {
      lastScrolledId.current = null;
      return;
    }
    if (selectedId === lastScrolledId.current) return;
    const index = results.findIndex((m) => m.id === selectedId);
    if (index < 0) return;
    lastScrolledId.current = selectedId;
    const el = scrollRef.current;
    const top = index * ROW_HEIGHT;
    if (el && top >= el.scrollTop && top + ROW_HEIGHT <= el.scrollTop + el.clientHeight) return;
    virtualizer.scrollToIndex(index, { align: "auto" });
  }, [selectedId, results, virtualizer]);

  // New search (including a changed sort or the same query re-run) → back to the top.
  const searchGenRef = useRef(searchGen);
  useEffect(() => {
    if (searchGenRef.current === searchGen) return;
    searchGenRef.current = searchGen;
    if (scrollRef.current) virtualizer.scrollToOffset(0);
  }, [searchGen, virtualizer]);

  const selectedSet = useMemo(() => new Set(selectedIds), [selectedIds]);
  const tagMap = useMemo(() => new Map((annotations?.tags ?? []).map((x) => [x.id, x] as const)), [annotations]);
  const [menu, setMenu] = useState<{ x: number; y: number; rowId: number; ids: number[] } | null>(null);
  const onPick = useMemo(
    () => (id: number, e: MouseEvent) => {
      if (consumeSuppressedClick()) return;
      clickRow(id, { toggle: e.metaKey || e.ctrlKey, range: e.shiftKey });
    },
    [clickRow],
  );
  const onMenu = useMemo(
    () => (id: number, e: MouseEvent) => {
      e.preventDefault();
      const st = useStore.getState();
      // right click outside the selection: the row becomes the selection (like the Finder)
      if (!st.selectedIds.includes(id)) st.select(id);
      setMenu({ x: e.clientX, y: e.clientY, rowId: id, ids: useStore.getState().targetIds(id) });
    },
    [],
  );
  // Keyboard context menu (Shift+F10, Menu key): rows are not focusable
  // (aria-activedescendant), so the menu targets the selected row, opened below it.
  const openSelectionMenu = useMemo(
    () => () => {
      const st = useStore.getState();
      const id = st.selectedId;
      if (id === null || !st.results.some((m) => m.id === id)) return false;
      const row = document.getElementById(`msg-${id}`);
      const r = (row ?? scrollRef.current)?.getBoundingClientRect();
      setMenu({
        x: r ? r.left + 24 : window.innerWidth / 2,
        y: r ? (row ? r.bottom + 2 : r.top + 24) : window.innerHeight / 3,
        rowId: id,
        ids: st.targetIds(id),
      });
      return true;
    },
    [],
  );
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const isMenuKey = e.key === "ContextMenu" || (e.key === "F10" && e.shiftKey);
      if (!isMenuKey || e.defaultPrevented || e.metaKey || e.ctrlKey || e.altKey) return;
      const st = useStore.getState();
      if (st.helpOpen || st.dialog || isEditableTarget(e.target)) return;
      // elsewhere (sidebar…), the menu of the focused element stays in charge
      const inList = e.target instanceof Node && scrollRef.current?.contains(e.target);
      if (!inList && e.target !== document.body) return;
      if (openSelectionMenu()) e.preventDefault();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [openSelectionMenu]);
  const onPointerDown = useMemo(
    () => (id: number, e: PointerEvent) => {
      if (e.button !== 0 || e.pointerType === "touch") return;
      beginRowDrag(e, id);
    },
    [],
  );
  useEffect(() => () => cancelDrag(), []);

  // "now" is recomputed for every new result set (relative dates).
  const now = useMemo(() => new Date(), [results]);
  const locale = getLocale();

  let body: React.ReactNode;
  if (status === "error") {
    body = (
      <div className="list-state" role="alert">
        <p>{t("list.error", { message: error ?? "" })}</p>
        <button type="button" className="btn" onClick={() => void runSearch()}>
          {t("list.retry")}
        </button>
      </div>
    );
  } else if ((status === "loading" || status === "idle") && results.length === 0) {
    body = (
      <div className="list-state list-loading" aria-busy="true">
        <p>{t("list.loading")}</p>
      </div>
    );
  } else if (status === "ready" && results.length === 0) {
    body = (
      <div className="list-state" data-testid="empty-results">
        <p className="list-empty-title">{activeQuery ? t("list.empty") : t("list.emptyMailbox")}</p>
        {activeQuery && <p className="list-empty-hint">{t("list.emptyHint")}</p>}
      </div>
    );
  } else {
    body = (
      <div
        ref={scrollRef}
        className={`list-scroll${status === "loading" ? " is-stale" : ""}`}
        role="listbox"
        tabIndex={0}
        aria-label={t("list.label")}
        aria-activedescendant={selectedId !== null ? `msg-${selectedId}` : undefined}
        aria-multiselectable="true"
        aria-busy={status === "loading" || loadingMore}
        data-testid="message-list"
        onContextMenu={(e) => {
          // native keyboard contextmenu: it targets the focused element, the list itself
          if (e.target !== e.currentTarget || e.defaultPrevented) return;
          e.preventDefault();
          openSelectionMenu();
        }}
        onScroll={(e) => {
          scrollMemory = { key: memoryKey, top: e.currentTarget.scrollTop };
        }}
      >
        <div className="list-inner" style={{ height: virtualizer.getTotalSize() + (loadingMore ? 36 : 0) }}>
          {virtualItems.map((vi) => {
            const m = results[vi.index];
            if (!m) return null;
            return (
              <Row
                key={m.id}
                m={m}
                selected={selectedSet.has(m.id) || m.id === selectedId}
                opened={m.id === openId}
                terms={terms}
                now={now}
                locale={locale}
                start={vi.start}
                tags={tagMap}
                onPick={onPick}
                onOpen={openMessage}
                onMenu={onMenu}
                onPointerDown={onPointerDown}
              />
            );
          })}
          {loadingMore && (
            <div className="list-more" style={{ transform: `translateY(${virtualizer.getTotalSize()}px)` }}>
              {t("list.loadingMore")}
            </div>
          )}
        </div>
      </div>
    );
  }

  return (
    <section className="list" aria-label={t("list.label")}>
      <ListHeader />
      <FacetsPanel />
      <FacetChips />
      {activeMailbox && <MailboxWarnings mailbox={activeMailbox} />}
      <SearchWarnings />
      {body}
      {menu && <RowMenu x={menu.x} y={menu.y} rowId={menu.rowId} ids={menu.ids} onClose={() => setMenu(null)} />}
    </section>
  );
}
