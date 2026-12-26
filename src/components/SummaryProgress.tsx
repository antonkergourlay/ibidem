import { useChat } from "../chatStore";
import { getLocale, t, tn } from "../i18n";
import { formatNumber } from "../lib/format";
import { useStore } from "../store";
import { currentFull, type SummaryBatch, useSummaries } from "../summaryStore";
import "./SummaryProgress.css";

/** Line under the main pane, on the right, while a summary is written that no card shows. */
export function SummaryProgress() {
  const batch = useSummaries((s) => s.batch);
  return batch ? <EveryoneProgress batch={batch} /> : <PersonProgress />;
}

/** The person asked for, once their card is closed. */
function PersonProgress() {
  const wanted = useSummaries((s) => s.wanted);
  const full = useSummaries((s) => (s.wanted ? currentFull(s, s.wanted.mailboxId, s.wanted) : null));
  const paused = useChat((s) => s.busy);
  const shown = useStore((s) => s.peopleOpen && s.peopleSelected === wanted?.address && s.activeMailboxId === wanted.mailboxId);
  const name = useStore((s) => s.people?.items.find((p) => p.address === wanted?.address)?.name);
  if (!wanted || shown) return null;
  const who = { name: name ?? wanted.address };
  const known = full !== null && full.done < full.total;
  const label = known && full.total > 1 ? t("people.full.stripPart", { ...who, part: full.done + 1, total: full.total }) : t("people.full.strip", who);
  const pct = known ? Math.floor((full.done / full.total) * 100) : 0;
  return (
    <div className="summary-progress" data-testid="summary-progress">
      <span className="summary-progress-text">{paused ? t("people.summary.paused") : label}</span>
      <span className="summary-progress-bar" role="progressbar" aria-label={label} aria-valuemin={0} aria-valuemax={100} aria-valuenow={pct}>
        <span style={{ width: `${pct}%` }} />
      </span>
      <button type="button" className="btn btn-quiet" data-testid="summary-stop" onClick={() => useSummaries.getState().stopWanted()}>
        {t("people.summary.stop")}
      </button>
    </div>
  );
}

function EveryoneProgress({ batch }: { batch: SummaryBatch }) {
  const paused = useChat((s) => s.busy);
  const { stopAll } = useSummaries.getState();
  if (batch.error !== null) {
    return (
      <div className="summary-progress" role="alert" data-testid="summary-progress">
        <span className="summary-progress-text">{t("people.summary.stopped", { message: batch.error })}</span>
        <button type="button" className="btn btn-quiet" onClick={stopAll}>
          {t("people.summary.close")}
        </button>
      </div>
    );
  }
  const locale = getLocale();
  const pct = Math.floor((batch.done / batch.total) * 100);
  const label = t("people.summary.progress", { done: formatNumber(batch.done, locale), total: formatNumber(batch.total, locale) });
  const left = batch.left === null ? null : tn("chat.install.left", Math.max(1, Math.round(batch.left / 60)));
  return (
    <div className="summary-progress" data-testid="summary-progress">
      <span className="summary-progress-text">{paused ? t("people.summary.paused") : left === null ? label : `${label} · ${left}`}</span>
      <span className="summary-progress-bar" role="progressbar" aria-label={label} aria-valuemin={0} aria-valuemax={100} aria-valuenow={pct}>
        <span style={{ width: `${pct}%` }} />
      </span>
      <span className="summary-progress-pct">{new Intl.NumberFormat(locale, { style: "percent" }).format(pct / 100)}</span>
      <button type="button" className="btn btn-quiet" data-testid="summary-stop" onClick={stopAll}>
        {t("people.summary.stop")}
      </button>
    </div>
  );
}
