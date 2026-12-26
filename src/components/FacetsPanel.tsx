import { useEffect, useRef, useState } from "react";
import { getApi, type StatisticsBucket } from "../api";
import { getLocale, t, tn, type MessageKey } from "../i18n";
import { useLabelColors } from "../labelColors";
import { labelColor, personColor, type LabelColors } from "../lib/colors";
import { errorMessage } from "../lib/errors";
import { FLAGS, facetChips, hasFacet, isPeriod, monthLabel, periodYears, withoutPeriod, type Facet, type PeriodYear } from "../lib/facets";
import { formatNumber } from "../lib/format";
import { isAutomaticLabel, isHiddenLabel, systemLabel, type SystemLabel } from "../lib/labels";
import { useStore } from "../store";
import { CloseIcon, FilterIcon, PaperclipIcon, StarIcon } from "./Icons";
import "./FacetsPanel.css";

/** Senders shown at first, and after "More". */
const SENDERS_SHOWN = 5;
const SENDERS_REQUESTED = 15;
const LABELS_SHOWN = 6;
/** Requested from the backend: hidden labels ("Opened") are dropped before display. */
const LABELS_REQUESTED = 20;
const MONTHS_REQUESTED = 100;

interface FacetData {
  senders: StatisticsBucket[];
  years: PeriodYear[];
  labels: StatisticsBucket[];
}

interface FacetState {
  /** Request the data or the error belongs to (mailbox, query, index date). */
  key: string;
  data: FacetData | null;
  error: string | null;
}

const FLAG_TEXT: Record<(typeof FLAGS)[number], MessageKey> = {
  "is:unread": "facets.unread",
  "has:attachment": "facets.attachment",
  "is:starred": "facets.starred",
};
const flagText = (value: string) => t(FLAG_TEXT[value as keyof typeof FLAG_TEXT]);

/** Same mark as on the rows of the list: blue point, paperclip, star. */
function FlagMark({ value }: { value: string }) {
  if (value === "has:attachment") return <PaperclipIcon size={13} />;
  if (value === "is:starred") return <StarIcon size={13} filled className="row-star" />;
  return <span className="dot" style={{ background: "var(--c-blue)" }} />;
}

/** "Filter" button of the list header: opens the panel, shows how many filters are active. */
export function FacetsToggle() {
  const open = useStore((s) => s.facetsOpen);
  const toggleFacets = useStore((s) => s.toggleFacets);
  const active = useStore((s) => facetChips(s.activeQuery).length);
  return (
    <button
      type="button"
      className="btn list-facets"
      aria-pressed={open}
      aria-expanded={open}
      title={t("facets.toggleTitle")}
      data-testid="facets-toggle"
      onClick={toggleFacets}
    >
      <FilterIcon />
      {t("facets.toggle")}
      {active > 0 && (
        <span className="list-facets-count" aria-label={tn("facets.active", active)}>
          {active}
        </span>
      )}
    </button>
  );
}

function chipText(f: Facet, locale: string): string {
  if (f.kind === "sender") return t("facets.chip.sender", { value: f.value });
  if (f.kind === "label") return t("facets.chip.label", { value: f.value });
  return chipValue(f, locale);
}

function chipValue(f: Facet, locale: string): string {
  if (f.kind === "flag") return flagText(f.value);
  return f.kind === "month" ? monthLabel(f.value, locale) : f.value;
}

function ChipMark({ facet, colors }: { facet: Facet; colors: LabelColors }) {
  if (facet.kind === "flag") return <FlagMark value={facet.value} />;
  if (facet.kind === "sender") return <span className="dot" style={{ background: personColor(facet.value) }} />;
  if (facet.kind === "label") return <span className="dot" style={{ background: labelColor(facet.value, colors) }} />;
  return null;
}

/** Removable chips of the filters of the displayed query. */
export function FacetChips() {
  const activeQuery = useStore((s) => s.activeQuery);
  const status = useStore((s) => s.searchStatus);
  const removeFacet = useStore((s) => s.removeFacet);
  const clearFacets = useStore((s) => s.clearFacets);
  const colors = useLabelColors();
  const listRef = useRef<HTMLUListElement>(null);
  /** Position of the chip removed from its own button: focus goes to its neighbour. */
  const removedAt = useRef<number | null>(null);
  const visible = status === "ready" || status === "loading";
  const chips = visible ? facetChips(activeQuery) : [];
  const chipsKey = chips.map((f) => `${f.kind}:${f.value}`).join("\n");

  useEffect(() => {
    const at = removedAt.current;
    if (at === null) return;
    removedAt.current = null;
    // The next chip (now at the same position), else the previous one, else the facets toggle
    // or the search field: never the page body.
    const buttons = listRef.current?.querySelectorAll<HTMLButtonElement>(".facet-chip-remove");
    const target =
      (buttons && buttons.length > 0 ? buttons[Math.min(at, buttons.length - 1)] : null) ??
      document.querySelector<HTMLElement>('[data-testid="facets-toggle"]') ??
      document.querySelector<HTMLElement>('[data-testid="search-input"]');
    target?.focus();
  }, [chipsKey]);

  if (chips.length === 0) return null;
  const locale = getLocale();
  return (
    <ul ref={listRef} className="facet-chips" aria-label={t("facets.chips")} data-testid="facet-chips">
      {chips.map((f, i) => {
        const label = t("facets.removeChip", { value: chipValue(f, locale) });
        const remove = () => {
          removedAt.current = i;
          void removeFacet(f);
        };
        return (
          <li key={`${f.kind}:${f.value}`} className="facet-chip" data-testid="facet-chip">
            <ChipMark facet={f} colors={colors} />
            <span className="facet-chip-text">{chipText(f, locale)}</span>
            <button type="button" className="facet-chip-remove" aria-label={label} title={label} onClick={remove}>
              <CloseIcon size={10} />
            </button>
          </li>
        );
      })}
      {chips.length > 1 && (
        <li>
          <button
            type="button"
            className="facet-clear"
            data-testid="facets-clear"
            onClick={() => {
              removedAt.current = 0;
              void clearFacets();
            }}
          >
            {t("facets.clear")}
          </button>
        </li>
      )}
    </ul>
  );
}

function Empty() {
  return <p className="facet-none">{t("facets.none")}</p>;
}

/** Period: one list of years and months instead of a chart to decipher. */
function PeriodSelect({ years, active, locale }: { years: PeriodYear[]; active: Facet | null; locale: string }) {
  const setPeriod = useStore((s) => s.setPeriod);
  const counted = (text: string, count: number | null) => (count === null ? text : `${text} (${formatNumber(count, locale)})`);
  const value = active?.value ?? "";
  const listed = value === "" || years.some((y) => y.year === value || y.months.some((m) => m.key === value));
  return (
    <select
      className="facet-period"
      aria-labelledby="facet-period-title"
      value={value}
      data-testid="facet-period"
      onChange={(e) => {
        const v = e.target.value;
        void setPeriod(v === "" ? null : { kind: v.length === 4 ? "year" : "month", value: v });
      }}
    >
      <option value="">{t("facets.anyDate")}</option>
      {active && !listed && <option value={value}>{chipValue(active, locale)}</option>}
      {years.map((y) => (
        <optgroup key={y.year} label={y.year}>
          <option value={y.year}>{counted(t("facets.wholeYear", { year: y.year }), y.count)}</option>
          {y.months.map((m) => (
            <option key={m.key} value={m.key}>
              {counted(monthLabel(m.key, locale), m.count)}
            </option>
          ))}
        </optgroup>
      ))}
    </select>
  );
}

/** The labels of the user first, then Inbox, Sent…, then the automatic ones (stable: by count inside a group). */
function labelRank(label: string): number {
  return isAutomaticLabel(label) ? 2 : systemLabel(label) ? 1 : 0;
}

/** Button under a list cut to its first items. */
function MoreButton({ open, onClick, more, fewer, testId }: { open: boolean; onClick(): void; more: string; fewer: string; testId: string }) {
  return (
    <button type="button" className="facet-clear" aria-expanded={open} onClick={onClick} data-testid={testId}>
      {open ? fewer : more}
    </button>
  );
}

/** Quick filters, period, senders and labels of the results of the displayed query. */
export function FacetsPanel() {
  const open = useStore((s) => s.facetsOpen);
  const mailboxId = useStore((s) => s.activeMailboxId);
  const activeQuery = useStore((s) => s.activeQuery);
  const mailbox = useStore((s) => s.mailboxes.find((m) => m.id === s.activeMailboxId) ?? null);
  const toggleFacet = useStore((s) => s.toggleFacet);
  const colors = useLabelColors();
  const [state, setState] = useState<FacetState | null>(null);
  const [allSenders, setAllSenders] = useState(false);
  const [allLabels, setAllLabels] = useState(false);
  const ready = mailbox?.status === "ready";
  const indexedAt = mailbox?.indexed_at ?? null;
  const firstYear = mailbox?.date_min != null ? new Date(mailbox.date_min * 1000).getFullYear() : null;
  const key = `${mailboxId ?? ""}\n${indexedAt ?? ""}\n${activeQuery}`;

  useEffect(() => {
    if (!open || !mailboxId || !ready) return;
    let cancelled = false;
    void (async () => {
      try {
        const api = await getApi();
        const [senders, months, labels] = await Promise.all([
          api.getStatistics(mailboxId, activeQuery, "sender", SENDERS_REQUESTED),
          // without the period already chosen: another one can be picked directly
          api.getStatistics(mailboxId, withoutPeriod(activeQuery), "month", MONTHS_REQUESTED),
          api.getStatistics(mailboxId, activeQuery, "label", LABELS_REQUESTED),
        ]);
        if (cancelled) return;
        setState({
          key,
          data: {
            senders: senders.buckets,
            years: periodYears(months.buckets, months.buckets.length < MONTHS_REQUESTED, firstYear),
            // "Unread" and "Starred" are quick filters
            labels: labels.buckets
              .filter((b) => !isHiddenLabel(b.key) && !["unread", "starred"].includes(systemLabel(b.key) ?? ""))
              .sort((a, b) => labelRank(a.key) - labelRank(b.key)),
          },
          error: null,
        });
      } catch (e) {
        if (!cancelled) setState({ key, data: null, error: errorMessage(e) });
      }
    })();
    return () => {
      cancelled = true;
    };
    // `key` changes with the index date too (mailbox rebuilt)
  }, [open, ready, key, mailboxId, activeQuery, firstYear]);

  if (!open || !mailboxId) return null;
  const locale = getLocale();
  const stale = state?.key !== key;
  const data = state?.data ?? null;
  const pick = (f: Facet) => void toggleFacet(f);
  const period = facetChips(activeQuery).find(isPeriod) ?? null;
  // mailboxes that record neither the unread nor the starred messages do not offer these filters
  const has = (which: SystemLabel) => mailbox?.labels.some((l) => systemLabel(l.label) === which) === true;
  const flags = FLAGS.filter(
    (f) => f === "has:attachment" || has(f === "is:unread" ? "unread" : "starred") || hasFacet(activeQuery, { kind: "flag", value: f }),
  );

  let body: React.ReactNode;
  if (state?.error && !stale) {
    body = (
      <p className="facet-error" role="alert">
        {t("facets.error", { message: state.error })}
      </p>
    );
  } else if (!data) {
    body = <p className="facet-none">{t("facets.loading")}</p>;
  } else {
    const senders = allSenders ? data.senders : data.senders.slice(0, SENDERS_SHOWN);
    // a label in use stays on the screen
    const labels = allLabels
      ? data.labels
      : data.labels.filter((b, i) => i < LABELS_SHOWN || hasFacet(activeQuery, { kind: "label", value: b.key }));
    body = (
      <div className="facet-groups">
        <section className="facet-group" aria-labelledby="facet-period-title">
          <h3 id="facet-period-title">{t("facets.period")}</h3>
          <PeriodSelect years={data.years} active={period} locale={locale} />
        </section>
        <section className="facet-group" aria-labelledby="facet-labels-title" data-testid="facet-labels">
          <h3 id="facet-labels-title">{t("facets.labels")}</h3>
          {data.labels.length === 0 ? (
            <Empty />
          ) : (
            <ul className="facet-label-list">
              {labels.map((b) => {
                const f: Facet = { kind: "label", value: b.key };
                return (
                  <li key={b.key}>
                    <button
                      type="button"
                      className="facet-label"
                      aria-pressed={hasFacet(activeQuery, f)}
                      title={t("facets.filterLabel", { value: b.key })}
                      data-testid="facet-label"
                      onClick={() => pick(f)}
                    >
                      <span className="dot" style={{ background: labelColor(b.key, colors) }} />
                      <span className="facet-name">{b.key}</span>
                      <span className="facet-count">{formatNumber(b.count, locale)}</span>
                    </button>
                  </li>
                );
              })}
            </ul>
          )}
          {data.labels.length > LABELS_SHOWN && (
            <MoreButton
              open={allLabels}
              onClick={() => setAllLabels(!allLabels)}
              more={t("sidebar.moreLabels")}
              fewer={t("sidebar.fewerLabels")}
              testId="facet-more-labels"
            />
          )}
        </section>
        <section className="facet-group facet-group-wide" aria-labelledby="facet-senders-title" data-testid="facet-senders">
          <h3 id="facet-senders-title">{t("facets.senders")}</h3>
          {data.senders.length === 0 ? (
            <Empty />
          ) : (
            <ul className="facet-list">
              {senders.map((b) => {
                const f: Facet = { kind: "sender", value: b.key };
                return (
                  <li key={b.key}>
                    <button
                      type="button"
                      className="facet-item"
                      aria-pressed={hasFacet(activeQuery, f)}
                      title={t("facets.filterSender", { value: b.key })}
                      data-testid="facet-sender"
                      onClick={() => pick(f)}
                    >
                      <span className="dot" style={{ background: personColor(b.key) }} />
                      <span className="facet-name">{b.key}</span>
                      <span className="facet-count">{formatNumber(b.count, locale)}</span>
                    </button>
                  </li>
                );
              })}
            </ul>
          )}
          {data.senders.length > SENDERS_SHOWN && (
            <MoreButton
              open={allSenders}
              onClick={() => setAllSenders(!allSenders)}
              more={t("facets.moreSenders")}
              fewer={t("facets.fewerSenders")}
              testId="facet-more-senders"
            />
          )}
        </section>
      </div>
    );
  }

  return (
    <section className={`facets${stale && data ? " is-stale" : ""}`} aria-label={t("facets.label")} aria-busy={stale} data-testid="facets-panel">
      <ul className="facet-label-list facet-flags" aria-label={t("facets.quick")}>
        {flags.map((value) => {
          const f: Facet = { kind: "flag", value };
          return (
            <li key={value}>
              <button type="button" className="facet-label" aria-pressed={hasFacet(activeQuery, f)} data-testid="facet-flag" onClick={() => pick(f)}>
                <FlagMark value={value} />
                <span className="facet-name">{flagText(value)}</span>
              </button>
            </li>
          );
        })}
      </ul>
      {body}
    </section>
  );
}
