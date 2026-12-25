import type { MailboxInfo } from "../api";
import { t } from "../i18n";
import { mailboxWarnings, statusText } from "../lib/mailbox";
import { useStore } from "../store";
import { WarningIcon } from "./Icons";
import "./MailboxState.css";

/**
 * Warnings about the source of a mailbox (v0.8, e.g. one part of a split Takeout export opened
 * alone), shown as chips like the search warnings, above the list and in the indexing panel.
 */
export function MailboxWarnings({ mailbox }: { mailbox: MailboxInfo }) {
  const texts = mailboxWarnings(mailbox);
  if (texts.length === 0) return null;
  return (
    <ul className="search-warnings mailbox-warnings" aria-label={t("mailbox.warnings")} data-testid="mailbox-warnings">
      {texts.map((text) => (
        <li key={text} className="search-warning">
          <WarningIcon size={13} />
          {text}
        </li>
      ))}
    </ul>
  );
}

/** Panel shown instead of the list when the active mailbox cannot be searched. */
export function MailboxState({ mailbox }: { mailbox: MailboxInfo }) {
  const cancel = useStore((s) => s.cancelIndexing);
  const reindex = useStore((s) => s.reindexMailbox);
  const remove = useStore((s) => s.removeMailbox);

  if (mailbox.status === "indexing") {
    const p = mailbox.progress;
    const pct = p && p.total_bytes > 0 ? Math.min(100, Math.round((p.bytes_read / p.total_bytes) * 100)) : 0;
    return (
      <section className="mbstate" data-testid="indexing-panel" aria-live="polite">
        <h2>{t("index.title", { name: mailbox.name })}</h2>
        <p className="mbstate-phase">{p ? t(`index.phase.${p.phase}`) : t("index.phase.scanning")}</p>
        <div
          className="mbstate-bar"
          role="progressbar"
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={pct}
          aria-label={t("index.title", { name: mailbox.name })}
        >
          <span style={{ width: `${pct}%` }} />
        </div>
        <p className="mbstate-count">{t("index.progress", { messages: p?.messages ?? 0, percent: pct })}</p>
        <p className="mbstate-hint">{t("index.hint")}</p>
        <MailboxWarnings mailbox={mailbox} />
        <button type="button" className="btn" onClick={() => void cancel(mailbox.id)}>
          {t("index.cancel")}
        </button>
      </section>
    );
  }

  // translated from `status_reason`; the English `status_message` only when there is no reason
  const text =
    mailbox.status === "missing"
      ? t("index.missing", { path: mailbox.path })
      : mailbox.status === "stale"
        ? (statusText(mailbox) ?? t("stale.modified"))
        : mailbox.status_reason
          ? t(`stale.${mailbox.status_reason}`)
          : mailbox.status_message
            ? t("index.error", { message: mailbox.status_message })
            : t("index.errorUnknown");

  return (
    <section className={`mbstate mbstate-${mailbox.status}`} data-testid="mailbox-state" role="alert">
      <WarningIcon size={22} className="mbstate-icon" />
      <p>{text}</p>
      <div className="mbstate-actions">
        {mailbox.status !== "missing" && (
          <button type="button" className="btn btn-primary" onClick={() => void reindex(mailbox.id)}>
            {t("sidebar.reindex")}
          </button>
        )}
        <button type="button" className="btn" onClick={() => void remove(mailbox.id)}>
          {t("sidebar.remove")}
        </button>
      </div>
    </section>
  );
}
