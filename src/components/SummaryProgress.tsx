import { useChat } from "../chatStore";
import { getLocale, t, tn } from "../i18n";
import { formatNumber } from "../lib/format";
import { useSummaries } from "../summaryStore";
import "./SummaryProgress.css";

/** Line under the main pane, on the right, while everyone is being summed up. */
export function SummaryProgress() {
  const batch = useSummaries((s) => s.batch);
  const paused = useChat((s) => s.busy);
  if (!batch) return null;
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
