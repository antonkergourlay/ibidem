import { useEffect, useRef, useState, type CSSProperties } from "react";
import { getApi, type StatisticsBucket } from "../api";
import { getLocale, t, tn } from "../i18n";
import { errorMessage } from "../lib/errors";
import { facetChips, hasFacet, monthLabel, monthStrip, type Facet } from "../lib/facets";
import { formatNumber } from "../lib/format";
import { isHiddenLabel } from "../lib/labels";
import { useStore } from "../store";
import { ChartIcon, CloseIcon } from "./Icons";
import "./FacetsPanel.css";

const SENDERS_SHOWN = 10;
const LABELS_SHOWN = 12;
/** Months of the strip (newest last). */
const MONTHS_SHOWN = 24;
/** Requested from the backend: hidden labels ("Opened") are dropped before display. */
const LABELS_REQUESTED = 20;
const MONTHS_REQUESTED = 100;

interface FacetData {
  senders: StatisticsBucket[];
  months: StatisticsBucket[];
  labels: StatisticsBucket[];
}

interface FacetState {
  /** Request the data or the error belongs to (mailbox, query, index date). */
  key: string;
  data: FacetData | null;
  error: string | null;
}

/** Toggle button of the facets panel, in the list header. */
export function FacetsToggle() {
  const open = useStore((s) => s.facetsOpen);
  const toggleFacets = useStore((s) => s.toggleFacets);
  return (
    <button
      type="button"
      className="btn btn-quiet list-facets"
      aria-pressed={open}
      title={t("facets.toggleTitle")}
      data-testid="facets-toggle"
      onClick={toggleFacets}
    >
      <ChartIcon />
      <span className="list-facets-label">{t("facets.toggle")}</span>
    </button>
  );
}

function chipText(f: Facet, locale: string): string {
  if (f.kind === "sender") return t("facets.chip.sender", { value: f.value });
  if (f.kind === "label") return t("facets.chip.label", { value: f.value });
  return t("facets.chip.month", { value: monthLabel(f.value, locale) });
}

function chipValue(f: Facet, locale: string): string {
  return f.kind === "month" ? monthLabel(f.value, locale) : f.value;
}

/** Removable chips of the sender, month and label filters of the displayed query. */
export function FacetChips() {
  const activeQuery = useStore((s) => s.activeQuery);
  const status = useStore((s) => s.searchStatus);
  const removeFacet = useStore((s) => s.removeFacet);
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
            <span className="facet-chip-text">{chipText(f, locale)}</span>
            <button type="button" className="facet-chip-remove" aria-label={label} title={label} onClick={remove}>
              <CloseIcon size={10} />
            </button>
          </li>
        );
      })}
    </ul>
  );
}

function Empty() {
  return <p className="facet-none">{t("facets.none")}</p>;
}

/** Senders, months and labels of the results of the displayed query, with their counts. */
export function FacetsPanel() {
  const open = useStore((s) => s.facetsOpen);
  const mailboxId = useStore((s) => s.activeMailboxId);
  const activeQuery = useStore((s) => s.activeQuery);
  const ready = useStore((s) => s.mailboxes.find((m) => m.id === s.activeMailboxId)?.status === "ready");
  const indexedAt = useStore((s) => s.mailboxes.find((m) => m.id === s.activeMailboxId)?.indexed_at ?? null);
  const toggleFacet = useStore((s) => s.toggleFacet);
  const [state, setState] = useState<FacetState | null>(null);
  const key = `${mailboxId ?? ""}\n${indexedAt ?? ""}\n${activeQuery}`;

  useEffect(() => {
    if (!open || !mailboxId || !ready) return;
    let cancelled = false;
    void (async () => {
      try {
        const api = await getApi();
        const [senders, months, labels] = await Promise.all([
          api.getStatistics(mailboxId, activeQuery, "sender", SENDERS_SHOWN),
          api.getStatistics(mailboxId, activeQuery, "month", MONTHS_REQUESTED),
          api.getStatistics(mailboxId, activeQuery, "label", LABELS_REQUESTED),
        ]);
        if (cancelled) return;
        setState({
          key,
          data: {
            senders: senders.buckets.slice(0, SENDERS_SHOWN),
            months: monthStrip(months.buckets, MONTHS_SHOWN),
            labels: labels.buckets.filter((b) => !isHiddenLabel(b.key)).slice(0, LABELS_SHOWN),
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
  }, [open, ready, key, mailboxId, activeQuery]);

  if (!open || !mailboxId) return null;
  const locale = getLocale();
  const stale = state?.key !== key;
  const data = state?.data ?? null;
  const pick = (f: Facet) => void toggleFacet(f);
  const maxMonth = data ? Math.max(1, ...data.months.map((b) => b.count)) : 1;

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
    const first = data.months[0];
    const last = data.months[data.months.length - 1];
    body = (
      <div className="facet-groups">
        <section className="facet-group" aria-labelledby="facet-senders-title" data-testid="facet-senders">
          <h3 id="facet-senders-title">{t("facets.senders")}</h3>
          {data.senders.length === 0 ? (
            <Empty />
          ) : (
            <ul className="facet-list">
              {data.senders.map((b) => {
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
                      <span className="facet-name">{b.key}</span>
                      <span className="facet-count">{formatNumber(b.count, locale)}</span>
                    </button>
                  </li>
                );
              })}
            </ul>
          )}
        </section>
        <section className="facet-group" aria-labelledby="facet-months-title" data-testid="facet-months">
          <h3 id="facet-months-title">{t("facets.months")}</h3>
          {!first || !last ? (
            <Empty />
          ) : (
            <>
              <div className="facet-strip">
                {data.months.map((b) => {
                  const f: Facet = { kind: "month", value: b.key };
                  const label = tn("facets.month", b.count, { month: monthLabel(b.key, locale) });
                  return (
                    <button
                      key={b.key}
                      type="button"
                      className="facet-bar"
                      style={{ "--bar": `${Math.round((b.count / maxMonth) * 100)}%` } as CSSProperties}
                      aria-label={label}
                      aria-pressed={hasFacet(activeQuery, f)}
                      title={label}
                      disabled={b.count === 0}
                      data-testid="facet-month"
                      onClick={() => pick(f)}
                    >
                      <span className="facet-bar-fill" />
                    </button>
                  );
                })}
              </div>
              <div className="facet-strip-axis" aria-hidden="true">
                <span>{monthLabel(first.key, locale, "short")}</span>
                {data.months.length > 1 && <span>{monthLabel(last.key, locale, "short")}</span>}
              </div>
            </>
          )}
        </section>
        <section className="facet-group" aria-labelledby="facet-labels-title" data-testid="facet-labels">
          <h3 id="facet-labels-title">{t("facets.labels")}</h3>
          {data.labels.length === 0 ? (
            <Empty />
          ) : (
            <ul className="facet-label-list">
              {data.labels.map((b) => {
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
                      <span className="facet-name">{b.key}</span>
                      <span className="facet-count">{formatNumber(b.count, locale)}</span>
                    </button>
                  </li>
                );
              })}
            </ul>
          )}
        </section>
      </div>
    );
  }

  return (
    <section className={`facets${stale && data ? " is-stale" : ""}`} aria-label={t("facets.label")} aria-busy={stale} data-testid="facets-panel">
      {body}
    </section>
  );
}
