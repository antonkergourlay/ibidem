import { useEffect } from "react";
import type { Person, SummarySource } from "../api";
import { activeModel, useChat } from "../chatStore";
import { getLocale, t, tn } from "../i18n";
import { modelLabel } from "../lib/chatText";
import { personColor } from "../lib/colors";
import { formatDate, formatNumber } from "../lib/format";
import { personInitials } from "../lib/people";
import { copyWithSources, withSources } from "../lib/citations";
import { useStore } from "../store";
import { currentFull, currentSummary, isComplete, useSummaries } from "../summaryStore";
import { CopyButton } from "./AnnotationBits";
import { SourcedText } from "./SourcedText";
import { UnreadFiles } from "./UnreadFiles";
import { PaperclipIcon, SearchIcon } from "./Icons";
import { KeepButton } from "./KeepButton";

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

/** What the card knows of the summary of its person; null while there is nothing to show. */
function useSummary(mailboxId: string, person: Person) {
  const { address, messages } = person;
  const isThis = (o: { mailboxId: string; address: string } | null) => o?.address === address && o.mailboxId === mailboxId;
  const loaded = useSummaries((s) => s.kept[mailboxId] !== undefined);
  const sentence = useSummaries((s) => currentSummary(s, mailboxId, person));
  const full = useSummaries((s) => currentFull(s, mailboxId, person));
  const complete = useSummaries((s) => isComplete(s, mailboxId, person));
  const working = useSummaries((s) => isThis(s.wanted));
  const held = useSummaries((s) => isThis(s.held));
  const error = useSummaries((s) => (isThis(s.failed) ? (s.failed?.error ?? null) : null));
  const model = useChat(activeModel);
  // Ollama may be closed: its models are not known, but it can start.
  const available = useChat((s) => activeModel(s) !== null || (s.status !== null && !s.status.running && s.status.installed));
  const missing = loaded && !complete && !held && error === null && available;
  const { want } = useSummaries.getState();

  useEffect(() => {
    if (!missing) return;
    const timer = window.setTimeout(() => want(mailboxId, { address, messages }), SUMMARY_DELAY_MS);
    return () => window.clearTimeout(timer);
  }, [missing, mailboxId, address, messages, want]);

  return { sentence, full, complete, busy: working || missing, held, error, model, available, want: (again: boolean) => want(mailboxId, { address, messages }, again) };
}

type Summary = ReturnType<typeof useSummary>;

/** What the emails with the person are about, in one sentence of the local model. */
function SummarySentence({ summary }: { summary: Summary }) {
  const { sentence, complete, busy, error, model, available, want } = summary;
  const waiting = busy && !sentence;
  if (!waiting && !sentence && error === null) return null;
  return (
    <section className="pp-summary" data-testid="people-summary" aria-label={t("people.summary.title")} aria-live="polite" aria-busy={waiting}>
      {waiting ? (
        <>
          <p className="pp-summary-wait">{t("people.summary.working")}</p>
          <span className="pp-bar" aria-hidden="true">
            <span className="is-indeterminate" />
          </span>
        </>
      ) : (
        sentence && (
          <>
            <p data-testid="people-summary-text">{sentence.text}</p>
            <div className="pp-summary-foot">
              <span data-testid="people-summary-model">{t("people.summary.by", { model: modelLabel(sentence.model) })}</span>
              {available && complete && !busy && error === null && (
                <button
                  type="button"
                  className="pp-summary-redo"
                  data-testid="people-summary-redo"
                  title={model ? t("people.summary.redoWith", { model: modelLabel(model) }) : undefined}
                  onClick={() => want(true)}
                >
                  {t("people.summary.redo")}
                </button>
              )}
            </div>
          </>
        )
      )}
      {!sentence && error !== null && <SummaryError summary={summary} />}
    </section>
  );
}

function SummaryError({ summary: { error, available, want } }: { summary: Summary }) {
  return (
    <>
      <p role="alert">{t("people.summary.failed", { message: error ?? "" })}</p>
      {available && (
        <div className="pp-summary-foot">
          <button type="button" className="pp-summary-redo" data-testid="people-summary-redo" onClick={() => want(false)}>
            {t("chat.retry")}
          </button>
        </div>
      )}
    </>
  );
}

type Cited = SummarySource & { reference: string };

/** The lines of a full summary: titles, paragraphs and lists, as text only. */
function FullText({ text, sources }: { text: string; sources: readonly Cited[] }) {
  const openSource = useStore((s) => s.openPersonSource);
  const sourced = (line: string) => <SourcedText text={line} sources={sources} onOpen={(s) => void openSource(s.key)} />;
  return (
    <div className="pp-full-text" data-testid="people-full-text" onCopy={copyWithSources}>
      {text
        .split("\n")
        .filter((line) => line !== "")
        .map((line, i) => {
          if (line.startsWith("## ")) return <h4 key={i}>{line.slice(3)}</h4>;
          if (line.startsWith("- "))
            return (
              <p key={i} className="pp-full-item">
                {sourced(line.slice(2))}
              </p>
            );
          return <p key={i}>{sourced(line)}</p>;
        })}
    </div>
  );
}

/** What the emails with the person say, written part by part from their text. */
function SummaryFull({ summary, person, mailboxId }: { summary: Summary; person: Person; mailboxId: string }) {
  const { sentence, full, complete, busy, held, error, available, want } = summary;
  const copyFull = useStore((s) => s.copySummary);
  const paused = useChat((s) => s.busy);
  // The sentence says that the AI is at work, and what went wrong, until it is there.
  if (!sentence || (!full && !busy && !held && error === null)) return null;
  if (complete && full?.text === "" && !busy) return null;
  const locale = getLocale();
  const sources = (full?.sources ?? []).map((s) => ({ ...s, reference: `M${s.number}` }));
  // Written again: the text before stays until the first part is there.
  const part = full && full.total > 0 && !complete ? full.done + 1 : null;
  let progress = t("people.full.working");
  if (paused) progress = t("people.summary.paused");
  else if (part !== null && full && full.total > 1) progress = t("people.full.part", { part, total: full.total });
  return (
    <section className="pp-full" data-testid="people-full" aria-label={t("people.full.title")} aria-busy={busy}>
      <h3>{t("people.full.title")}</h3>
      {busy && (
        <div className="pp-full-progress" role="status">
          <span>{progress}</span>
          <button type="button" className="pp-summary-redo" data-testid="people-full-stop" onClick={() => useSummaries.getState().stopWanted()}>
            {t("people.summary.stop")}
          </button>
          <span className="pp-bar" aria-hidden="true">
            {part !== null && full && full.done > 0 ? (
              <span style={{ width: `${(full.done / full.total) * 100}%` }} />
            ) : (
              <span className="is-indeterminate" />
            )}
          </span>
        </div>
      )}
      {full && <FullText text={full.text} sources={sources} />}
      {full && full.text !== "" && !busy && (
        <>
          {full.aside ? (
            <p className="chat-note" data-testid="people-full-aside">
              {tn("people.full.aside", full.aside)}
            </p>
          ) : null}
          {full.files_cut ? <p className="chat-note">{tn("people.full.cut", full.files_cut)}</p> : null}
          <UnreadFiles files={full.unread ?? []} />
        </>
      )}
      {error !== null && <SummaryError summary={summary} />}
      {!busy && error === null && (
        <div className="pp-summary-foot">
          {full && full.text !== "" && (
            <span data-testid="people-full-by">
              {full.files
                ? t("people.full.withFiles", {
                    what: tn("people.full.files", full.files, {
                      emails: tn("people.full.emails", full.read, { count: formatNumber(full.read, locale) }),
                      count: formatNumber(full.files, locale),
                    }),
                    model: modelLabel(full.model),
                  })
                : tn("people.full.by", full.read, { model: modelLabel(full.model), count: formatNumber(full.read, locale) })}
            </span>
          )}
          <span className="pp-full-actions">
            {full && full.text !== "" && (
              <button type="button" className="pp-summary-redo" data-testid="people-full-copy" onClick={() => void copyFull(withSources(full.text, sources))}>
                {t("reader.copyShort")}
              </button>
            )}
            {full && full.text !== "" && (
              <KeepButton
                className="pp-summary-redo pp-keep"
                note={{
                  mailbox_id: mailboxId,
                  kind: "summary",
                  text: full.text,
                  title: t("people.full.strip", { name: person.name ?? person.address }),
                  model: full.model,
                  sources: sources.map(({ reference, key, file }) => ({ reference, key, ...(file && { file }) })),
                }}
              />
            )}
            {available && !complete && (
              <button type="button" className="pp-summary-redo" data-testid="people-full-resume" onClick={() => want(false)}>
                {t("people.full.resume")}
              </button>
            )}
          </span>
        </div>
      )}
    </section>
  );
}

/** Around the searches: the sentence above them, the full summary under them. */
function WithSummary({ person, mailboxId, children }: { person: Person; mailboxId: string; children: React.ReactNode }) {
  const summary = useSummary(mailboxId, person);
  return (
    <>
      <SummarySentence summary={summary} />
      {children}
      <SummaryFull summary={summary} person={person} mailboxId={mailboxId} />
    </>
  );
}

/** Where the card of a person was, for the way back from a source. */
let lastScroll = { address: "", top: 0 };

/** Puts the card back where it was, and follows it. */
function keepScroll(address: string) {
  return (el: HTMLElement | null) => {
    if (!el) return;
    if (lastScroll.address === address) el.scrollTop = lastScroll.top;
    else lastScroll = { address, top: 0 };
    const follow = () => {
      lastScroll = { address, top: el.scrollTop };
    };
    el.addEventListener("scroll", follow, { passive: true });
    return () => el.removeEventListener("scroll", follow);
  };
}

/** Right pane of the People view: the selected person, its counts and the searches on it. */
export function PeopleCard() {
  const person = useStore((s) => {
    if (s.peopleSelected === null || s.people?.mailboxId !== s.activeMailboxId) return null;
    return s.people.items.find((p) => p.address === s.peopleSelected) ?? null;
  });
  const mailboxId = useStore((s) => s.activeMailboxId);
  const runPersonQuery = useStore((s) => s.runPersonQuery);

  if (!person || mailboxId === null) {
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
      <div className="pp-card-scroll" ref={keepScroll(person.address)}>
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

        <WithSummary key={`${mailboxId} ${person.address}`} person={person} mailboxId={mailboxId}>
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
        </WithSummary>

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
      </div>
    </aside>
  );
}
