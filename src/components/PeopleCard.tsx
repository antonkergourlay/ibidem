import { useEffect } from "react";
import type { Person } from "../api";
import { activeModel, useChat } from "../chatStore";
import { getLocale, t, tn } from "../i18n";
import { modelLabel } from "../lib/chatText";
import { personColor } from "../lib/colors";
import { formatDate } from "../lib/format";
import { personInitials } from "../lib/people";
import { useStore } from "../store";
import { currentSummary, useSummaries } from "../summaryStore";
import { CopyButton } from "./AnnotationBits";
import { PaperclipIcon, SearchIcon } from "./Icons";

/** Avatar with the initials of a person, tinted with the colour of the person. */
export function Avatar({ person, size }: { person: Pick<Person, "name" | "address">; size: "s" | "l" }) {
  return (
    <span className={`pp-avatar pp-avatar-${size}`} style={{ background: `${personColor(person.address)}38` }} aria-hidden="true">
      {personInitials(person)}
    </span>
  );
}

/** Before a person clicked is read: going down the list with the arrows reads no one. */
const SUMMARY_DELAY_MS = 400;

/** What the emails with the person are about, in one sentence of the local model. */
function SummaryText({ person, mailboxId }: { person: Person; mailboxId: string }) {
  const { address, messages } = person;
  const loaded = useSummaries((s) => s.kept[mailboxId] !== undefined);
  const summary = useSummaries((s) => currentSummary(s, mailboxId, person));
  const working = useSummaries((s) => s.wanted?.address === address && s.wanted.mailboxId === mailboxId);
  const error = useSummaries((s) => (s.failed?.address === address && s.failed.mailboxId === mailboxId ? s.failed.error : null));
  const model = useChat(activeModel);
  // Ollama may be closed: its models are not known, but it can start.
  const available = useChat((s) => activeModel(s) !== null || (s.status !== null && !s.status.running && s.status.installed));
  const missing = loaded && summary === null && error === null && available;
  const { want, unwant } = useSummaries.getState();

  useEffect(() => {
    if (!missing) return;
    const timer = window.setTimeout(() => want(mailboxId, { address, messages }), SUMMARY_DELAY_MS);
    return () => window.clearTimeout(timer);
  }, [missing, mailboxId, address, messages, want]);
  useEffect(() => () => unwant(mailboxId, address), [mailboxId, address, unwant]);

  if (!summary && !available) return null;
  const redo = () => want(mailboxId, { address, messages });
  let body: React.ReactNode;
  if (working || missing) {
    body = (
      <>
        <p className="pp-summary-wait">{t("people.summary.working")}</p>
        <span className="pp-bar" aria-hidden="true">
          <span className="is-indeterminate" />
        </span>
      </>
    );
  } else if (summary || error !== null) {
    body = (
      <>
        {summary && <p data-testid="people-summary-text">{summary.text}</p>}
        {error !== null && <p role="alert">{t("people.summary.failed", { message: error })}</p>}
      </>
    );
  } else return null;

  return (
    <section className="pp-summary" data-testid="people-summary" aria-label={t("people.summary.title")} aria-live="polite" aria-busy={working || missing}>
      {body}
      {!working && !missing && (
        <div className="pp-summary-foot">
          {summary && <span data-testid="people-summary-model">{t("people.summary.by", { model: modelLabel(summary.model) })}</span>}
          {available && (
            <button
              type="button"
              className="pp-summary-redo"
              data-testid="people-summary-redo"
              title={model ? t("people.summary.redoWith", { model: modelLabel(model) }) : undefined}
              onClick={redo}
            >
              {error !== null ? t("chat.retry") : t("people.summary.redo")}
            </button>
          )}
        </div>
      )}
    </section>
  );
}

/** Right pane of the People view: the selected person, its counts and the searches on it. */
export function PeopleCard() {
  const person = useStore((s) => {
    if (s.peopleSelected === null || s.people?.mailboxId !== s.activeMailboxId) return null;
    return s.people.items.find((p) => p.address === s.peopleSelected) ?? null;
  });
  const mailboxId = useStore((s) => s.activeMailboxId);
  const runPersonQuery = useStore((s) => s.runPersonQuery);

  if (!person) {
    return (
      <aside className="pp-card pp-card-empty">
        <p>{t("people.selectHint")}</p>
      </aside>
    );
  }

  const locale = getLocale();
  const others = person.names.filter((n) => n !== person.name);
  const title = person.name ?? person.address;

  return (
    <aside className="pp-card" data-testid="people-card" aria-label={title}>
      <div className="pp-card-scroll">
        <div className="pp-card-head">
          <Avatar person={person} size="l" />
          <div className="pp-card-ids">
            <h2 className="pp-card-name copy-host">
              {title}
              {!person.name && <CopyButton address={person.address} />}
            </h2>
            {person.name && (
              <p className="pp-card-address copy-host">
                {person.address}
                <CopyButton address={person.address} />
              </p>
            )}
            {person.domain && (
              <p className="pp-card-domain" title={person.domain}>
                {person.domain}
              </p>
            )}
          </div>
        </div>

        {mailboxId !== null && <SummaryText key={`${mailboxId} ${person.address}`} person={person} mailboxId={mailboxId} />}

        <ul className="pp-facts">
          <li className="pp-fact-main">{tn("people.card.messages", person.messages)}</li>
          <li>{t("people.card.fromTo", { from: person.from_count, to: person.to_count })}</li>
          {person.first_date !== null && person.last_date !== null && (
            <li>
              {t("people.card.range", {
                first: formatDate(person.first_date, locale),
                last: formatDate(person.last_date, locale),
              })}
            </li>
          )}
          <li>{tn("people.card.threads", person.threads)}</li>
          <li>{tn("people.card.attachments", person.attachments)}</li>
        </ul>

        {others.length > 0 && (
          <section className="pp-aliases">
            <h3>{t("people.card.alsoSeenAs")}</h3>
            <ul>
              {others.map((n) => (
                <li key={n} className="pp-alias">
                  {n}
                </li>
              ))}
            </ul>
          </section>
        )}

        <div className="pp-actions">
          <button type="button" className="btn btn-primary pp-action-wide" data-testid="people-action-all" onClick={() => runPersonQuery("all")}>
            <SearchIcon size={14} />
            {t("people.action.all")}
          </button>
          <button
            type="button"
            className="btn"
            data-testid="people-action-from"
            disabled={person.from_count === 0}
            onClick={() => runPersonQuery("from")}
          >
            {t("people.action.from")}
          </button>
          <button type="button" className="btn" data-testid="people-action-to" disabled={person.to_count === 0} onClick={() => runPersonQuery("to")}>
            {t("people.action.to")}
          </button>
          <button
            type="button"
            className="btn pp-action-wide"
            data-testid="people-action-attachments"
            disabled={person.attachments === 0}
            onClick={() => runPersonQuery("attachments")}
          >
            <PaperclipIcon size={14} />
            {t("people.action.attachments")}
          </button>
        </div>
      </div>
    </aside>
  );
}
