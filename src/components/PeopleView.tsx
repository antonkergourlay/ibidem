import { useVirtualizer } from "@tanstack/react-virtual";
import { memo, useDeferredValue, useEffect, useMemo, useRef, type KeyboardEvent } from "react";
import type { PeopleOrder, PeopleSort, Person } from "../api";
import { activeModel, useChat } from "../chatStore";
import { getLocale, t, tn, type MessageKey } from "../i18n";
import { formatAddressList, formatMonth, formatNumber } from "../lib/format";
import { mailboxLabel } from "../lib/mailbox";
import { filterPeople, sortPeople } from "../lib/people";
import { useStore } from "../store";
import { currentSummary, useSummaries } from "../summaryStore";
import { ArrowLeftIcon, SearchIcon } from "./Icons";
import { Avatar, PeopleCard } from "./PeopleCard";
import "./PeopleView.css";

const PEOPLE_ROW_HEIGHT = 52;
/** Height of the sticky column header inside the scroll area (`.pp-colhead`). */
const HEADER_HEIGHT = 34;

interface Column {
  sort: PeopleSort;
  label: MessageKey;
  numeric: boolean;
}

const COLUMNS: readonly Column[] = [
  { sort: "name", label: "people.col.person", numeric: false },
  { sort: "messages", label: "people.col.messages", numeric: true },
  { sort: "from", label: "people.col.from", numeric: true },
  { sort: "to", label: "people.col.to", numeric: true },
  { sort: "first", label: "people.col.first", numeric: true },
  { sort: "last", label: "people.col.last", numeric: true },
  { sort: "threads", label: "people.col.threads", numeric: true },
  { sort: "attachments", label: "people.col.attachments", numeric: true },
];

interface RowProps {
  p: Person;
  index: number;
  start: number;
  selected: boolean;
  locale: string;
  onPick(address: string): void;
}

const Row = memo(function Row({ p, index, start, selected, locale, onPick }: RowProps) {
  // a person without a name: the address first, the domain under it
  const title = p.name ?? p.address;
  const sub = p.name ? p.address : (p.domain ?? "");
  return (
    <div
      id={`pp-row-${index}`}
      className={`pp-row${selected ? " is-selected" : ""}`}
      role="row"
      aria-rowindex={index + 2}
      aria-selected={selected}
      data-testid="people-row"
      data-address={p.address}
      title={formatAddressList([p], true)}
      style={{ transform: `translateY(${start}px)`, height: PEOPLE_ROW_HEIGHT }}
      onClick={() => onPick(p.address)}
    >
      <span className="pp-cell pp-person" role="gridcell">
        <Avatar person={p} size="s" />
        <span className="pp-names">
          <span className="pp-line">{title}</span>
          <span className="pp-sub">{sub}</span>
        </span>
      </span>
      <span className="pp-cell pp-num pp-messages" role="gridcell">
        {formatNumber(p.messages, locale)}
      </span>
      <span className="pp-cell pp-num" role="gridcell">
        {formatNumber(p.from_count, locale)}
      </span>
      <span className="pp-cell pp-num" role="gridcell">
        {formatNumber(p.to_count, locale)}
      </span>
      <span className="pp-cell pp-num pp-date" role="gridcell">
        {formatMonth(p.first_date, locale)}
      </span>
      <span className="pp-cell pp-num pp-date" role="gridcell">
        {formatMonth(p.last_date, locale)}
      </span>
      <span className="pp-cell pp-num" role="gridcell">
        {formatNumber(p.threads, locale)}
      </span>
      <span className="pp-cell pp-num" role="gridcell">
        {formatNumber(p.attachments, locale)}
      </span>
    </div>
  );
});

function ariaSort(active: boolean, order: PeopleOrder): "ascending" | "descending" | "none" {
  if (!active) return "none";
  return order === "asc" ? "ascending" : "descending";
}

function ColumnHeader({ sort, order, onSort }: { sort: PeopleSort; order: PeopleOrder; onSort(s: PeopleSort): void }) {
  return (
    <div className="pp-colhead" role="row" aria-rowindex={1}>
      {COLUMNS.map((c) => {
        const active = c.sort === sort;
        const label = t(c.label);
        return (
          <div
            key={c.sort}
            className={`pp-cell${c.numeric ? " pp-num" : ""}${active ? " is-sorted" : ""}`}
            role="columnheader"
            aria-sort={ariaSort(active, order)}
            data-testid={`people-header-${c.sort}`}
          >
            <button type="button" className="pp-sort" title={t("people.sortBy", { column: label })} onClick={() => onSort(c.sort)}>
              <span className="pp-sort-label">{label}</span>
              <span className="pp-arrow" aria-hidden="true">
                {active ? (order === "asc" ? "▴" : "▾") : ""}
              </span>
            </button>
          </div>
        );
      })}
    </div>
  );
}

/** Sums up everyone who has no sentence yet, those with the most emails first. */
function SummariseAll({ mailboxId, people }: { mailboxId: string; people: readonly Person[] }) {
  const available = useChat((s) => activeModel(s) !== null);
  const running = useSummaries((s) => s.batch !== null && s.batch.error === null);
  const left = useSummaries((s) => (s.kept[mailboxId] ? people.reduce((n, p) => n + (currentSummary(s, mailboxId, p) ? 0 : 1), 0) : 0));
  if (!available || running || left === 0) return null;
  return (
    <button
      type="button"
      className="pp-back pp-summarise"
      data-testid="people-summarise-all"
      title={tn("people.summary.allHint", left)}
      onClick={() => useSummaries.getState().startAll(mailboxId, people)}
    >
      {t("people.summary.all")}
    </button>
  );
}

export function PeopleView() {
  const mailbox = useStore((s) => s.mailboxes.find((m) => m.id === s.activeMailboxId) ?? null);
  const people = useStore((s) => s.people);
  const filter = useStore((s) => s.peopleFilter);
  const sort = useStore((s) => s.peopleSort);
  const order = useStore((s) => s.peopleOrder);
  const selected = useStore((s) => s.peopleSelected);
  const setFilter = useStore((s) => s.setPeopleFilter);
  const setSort = useStore((s) => s.setPeopleSort);
  const selectPerson = useStore((s) => s.selectPerson);
  const closePeople = useStore((s) => s.closePeople);
  const loadPeople = useStore((s) => s.loadPeople);

  const current = people && people.mailboxId === mailbox?.id ? people : null;
  const items = useMemo(() => current?.items ?? [], [current]);
  // typing stays responsive on a large directory: the table follows the field a moment later
  const deferredFilter = useDeferredValue(filter);
  const shown = useMemo(() => sortPeople(filterPeople(items, deferredFilter), sort, order), [items, deferredFilter, sort, order]);
  const selectedIndex = selected === null ? -1 : shown.findIndex((p) => p.address === selected);
  const locale = getLocale();

  const scrollRef = useRef<HTMLDivElement>(null);
  const virtualizer = useVirtualizer({
    count: shown.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => PEOPLE_ROW_HEIGHT,
    overscan: 10,
    scrollMargin: HEADER_HEIGHT,
    // a row scrolled into view by the keyboard stops below the sticky header, not under it
    scrollPaddingStart: HEADER_HEIGHT,
  });
  const virtualItems = virtualizer.getVirtualItems();
  // aria-activedescendant must name a row in the DOM: the selected row may be virtualized out
  const selectedRendered = selectedIndex >= 0 && virtualItems.some((vi) => vi.index === selectedIndex);

  // a new sort or filter starts from the top
  useEffect(() => {
    scrollRef.current?.scrollTo?.({ top: 0 });
  }, [deferredFilter, sort, order]);

  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
    if (shown.length === 0) return;
    e.preventDefault();
    const next =
      selectedIndex < 0 ? (e.key === "ArrowDown" ? 0 : shown.length - 1) : Math.max(0, Math.min(shown.length - 1, selectedIndex + (e.key === "ArrowDown" ? 1 : -1)));
    const p = shown[next];
    if (!p) return;
    selectPerson(p.address);
    virtualizer.scrollToIndex(next, { align: "auto" });
  };

  const mailboxId = mailbox?.id ?? null;
  useEffect(() => {
    void useChat.getState().refresh();
    if (mailboxId !== null) void useSummaries.getState().load(mailboxId);
  }, [mailboxId]);

  // the count is known from the first page on
  const total = current?.total ?? 0;
  const known = current !== null && (current.status === "ready" || items.length > 0);
  let countText = "";
  if (known) countText = deferredFilter.trim() ? t("people.filtered", { shown: shown.length, count: total }) : tn("people.count", total);

  let body: React.ReactNode;
  if (!current || (current.status === "loading" && items.length === 0)) {
    const progress = current?.progress ?? null;
    const pct = progress && progress.total > 0 ? Math.min(100, Math.round((progress.done / progress.total) * 100)) : null;
    body = (
      <div className="pp-state" data-testid="people-loading" aria-busy="true">
        <p>{progress ? t("people.loading", { done: progress.done, total: progress.total }) : t("people.loadingStart")}</p>
        <span className="pp-bar" role="progressbar" aria-valuemin={0} aria-valuemax={100} aria-valuenow={pct ?? undefined}>
          <span className={pct === null ? "is-indeterminate" : undefined} style={pct === null ? undefined : { width: `${pct}%` }} />
        </span>
      </div>
    );
  } else if (current.status === "error" && items.length === 0) {
    body = (
      <div className="pp-state" role="alert" data-testid="people-error">
        <p>{t("people.error", { message: current.error ?? "" })}</p>
        <button type="button" className="btn" onClick={() => void loadPeople(current.mailboxId)}>
          {t("list.retry")}
        </button>
      </div>
    );
  } else if (shown.length === 0) {
    body = (
      <div className="pp-state" data-testid="people-empty">
        <p>{items.length === 0 ? t("people.empty") : t("people.noMatch")}</p>
      </div>
    );
  } else {
    body = (
      <div className="pp-inner" style={{ height: virtualizer.getTotalSize() }}>
        {virtualItems.map((vi) => {
          const p = shown[vi.index];
          if (!p) return null;
          return (
            <Row
              key={p.address}
              p={p}
              index={vi.index}
              start={vi.start - HEADER_HEIGHT}
              selected={vi.index === selectedIndex}
              locale={locale}
              onPick={selectPerson}
            />
          );
        })}
      </div>
    );
  }

  return (
    <div className="people-view" data-testid="people-view">
      <header className="pp-head">
        <div className="pp-head-row">
          <h1 className="pp-title">
            {t("people.title")}
            {mailbox && <span className="pp-mailbox">{mailboxLabel(mailbox)}</span>}
          </h1>
          <label className="pp-filter">
            <SearchIcon />
            <input
              type="search"
              value={filter}
              placeholder={t("people.filter")}
              aria-label={t("people.filter")}
              data-testid="people-filter"
              spellCheck={false}
              onChange={(e) => setFilter(e.target.value)}
              onKeyDown={(e) => {
                // Escape in the field clears it first
                if (e.key === "Escape" && filter) {
                  e.preventDefault();
                  e.stopPropagation();
                  setFilter("");
                }
              }}
            />
          </label>
          <span className="pp-count" data-testid="people-count" aria-live="polite">
            {countText}
          </span>
        </div>
        <div className="pp-head-row pp-head-links">
          <button type="button" className="pp-back" data-testid="people-back" onClick={closePeople}>
            <ArrowLeftIcon size={14} />
            {t("people.back")}
          </button>
          {mailboxId !== null && current?.status === "ready" && <SummariseAll mailboxId={mailboxId} people={items} />}
        </div>
      </header>
      {current?.status === "error" && items.length > 0 && (
        // a later page failed: the rows already loaded stay, the error and Retry show above them
        <div className="pp-alert" role="alert" data-testid="people-error">
          <span>{t("people.error", { message: current.error ?? "" })}</span>
          <button type="button" className="btn" onClick={() => void loadPeople(current.mailboxId)}>
            {t("list.retry")}
          </button>
        </div>
      )}
      <div className="pp-body">
        <div
          ref={scrollRef}
          className="pp-scroll"
          role="grid"
          aria-label={t("people.title")}
          aria-rowcount={shown.length + 1}
          aria-busy={current?.status === "loading"}
          aria-activedescendant={selectedRendered ? `pp-row-${selectedIndex}` : undefined}
          tabIndex={0}
          onKeyDown={onKeyDown}
        >
          <ColumnHeader sort={sort} order={order} onSort={setSort} />
          {body}
        </div>
        <PeopleCard />
      </div>
    </div>
  );
}
