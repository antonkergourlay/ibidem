import type { CSSProperties } from "react";
import type { Person } from "../api";
import { getLocale, t, tn } from "../i18n";
import { formatDate } from "../lib/format";
import { labelHue } from "../lib/labels";
import { personInitials } from "../lib/people";
import { useStore } from "../store";
import { CopyButton } from "./AnnotationBits";
import { PaperclipIcon, SearchIcon } from "./Icons";

/** Avatar with the initials of a person, its hue derived from the address. */
export function Avatar({ person, size }: { person: Pick<Person, "name" | "address">; size: "s" | "l" }) {
  return (
    <span className={`pp-avatar pp-avatar-${size}`} style={{ "--avatar-h": labelHue(person.address) } as CSSProperties} aria-hidden="true">
      {personInitials(person)}
    </span>
  );
}

/** Right pane of the People view: the selected person, its counts and the searches on it. */
export function PeopleCard() {
  const person = useStore((s) => {
    if (s.peopleSelected === null || s.people?.mailboxId !== s.activeMailboxId) return null;
    return s.people.items.find((p) => p.address === s.peopleSelected) ?? null;
  });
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
