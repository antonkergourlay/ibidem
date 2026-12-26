// Page of the notebook: what the user kept, the last one first, each with the emails it comes from.

import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { Note, NoteKind, NoteSource } from "../api";
import { getLocale, t, tn, type MessageKey } from "../i18n";
import { displaySubject } from "../lib/backendText";
import { modelLabel } from "../lib/chatText";
import { copyWithSources } from "../lib/citations";
import { formatDate } from "../lib/format";
import { filterNotes, noteToCopy } from "../lib/noteText";
import { useNotebook } from "../notebookStore";
import { useStore } from "../store";
import { AnswerText } from "./ChatPanel";
import { ArrowLeftIcon, CopyIcon, KeepIcon, MailboxIcon, SearchIcon, TrashIcon } from "./Icons";
import { SourcedText } from "./SourcedText";
import "./NotebookView.css";
import "./PeopleView.css";

const KINDS: Record<NoteKind, { label: MessageKey; color: string }> = {
  passage: { label: "notebook.kind.passage", color: "var(--c-amber)" },
  summary: { label: "notebook.kind.summary", color: "var(--ai)" },
  answer: { label: "notebook.kind.answer", color: "var(--ai)" },
};
/** Longer texts are folded. */
const LONG_CHARS = 700;
const LONG_LINES = 12;
/** Sources shown before "Show the n emails". */
const SOURCES_SHOWN = 3;
/** Cards drawn at first, then at each "Show more". */
const PAGE = 50;

function Source({ source }: { source: NoteSource }) {
  const meta = [source.from, formatDate(source.date, getLocale()), source.file?.name].filter(Boolean).join(" · ");
  return (
    <li>
      <button type="button" title={t("notebook.openMail")} onClick={() => void useNotebook.getState().openSource(source)} data-testid="note-source">
        <span className="nb-source-mark" aria-hidden="true">
          {source.reference?.slice(1) ?? <MailboxIcon size={14} />}
        </span>
        <span>
          <span className="nb-source-subject">{displaySubject(source.subject)}</span>
          <span className="nb-source-meta">{meta}</span>
        </span>
      </button>
    </li>
  );
}

function NoteCard({ note }: { note: Note }) {
  const [open, setOpen] = useState(false);
  const [allSources, setAllSources] = useState(false);
  const { openSource, remove } = useNotebook.getState();
  const long = note.text.length > LONG_CHARS || note.text.split("\n").length > LONG_LINES;
  const kind = KINDS[note.kind];
  const cited = note.sources.flatMap((s) => (s.reference ? [{ ...s, reference: s.reference }] : []));
  const sources = allSources ? note.sources : note.sources.slice(0, SOURCES_SHOWN);
  return (
    <li className="nb-note" data-testid="note" data-kind={note.kind}>
      <p className="nb-kind">
        <span className="dot" style={{ background: kind.color }} />
        <span>
          {t(kind.label)}
          {note.model && ` · ${modelLabel(note.model)}`}
        </span>
      </p>
      {note.title && <h2 className="nb-note-title">{note.title}</h2>}
      <div className={long && !open ? "nb-text is-folded" : "nb-text"} onCopy={copyWithSources} data-testid="note-text">
        {note.kind === "passage" ? (
          <p className="nb-passage">{note.text}</p>
        ) : (
          <AnswerText text={note.text} refs={(refs) => <SourcedText text={`[${refs.join(", ")}]`} sources={cited} onOpen={(s) => void openSource(s)} />} />
        )}
      </div>
      {long && (
        <button type="button" className="nb-link" aria-expanded={open} onClick={() => setOpen(!open)} data-testid="note-unfold">
          {t(open ? "notebook.less" : "notebook.more")}
        </button>
      )}
      {sources.length > 0 && (
        <ul className="nb-sources" aria-label={t("chat.sources")}>
          {sources.map((s, i) => (
            <Source key={i} source={s} />
          ))}
        </ul>
      )}
      {sources.length < note.sources.length && (
        <button type="button" className="nb-link" onClick={() => setAllSources(true)}>
          {t("notebook.allSources", { count: note.sources.length })}
        </button>
      )}
      <div className="nb-actions">
        <button type="button" className="chat-copy" onClick={() => void useStore.getState().copyNote(noteToCopy(note))} data-testid="note-copy">
          <CopyIcon size={13} />
          {t("reader.copyShort")}
        </button>
        <button type="button" className="chat-copy" onClick={() => void remove(note)} data-testid="note-remove">
          <TrashIcon size={13} />
          {t("notebook.remove")}
        </button>
      </div>
    </li>
  );
}

/** Where the list was, to come back to the same note after reading an email. */
let place = { scroll: 0, shown: PAGE };

export function NotebookView() {
  const notes = useNotebook((s) => s.notes);
  const error = useNotebook((s) => s.error);
  const filter = useNotebook((s) => s.filter);
  const [shown, setShown] = useState(place.shown);
  const { load, setFilter } = useNotebook.getState();
  const scroller = useRef<HTMLDivElement>(null);

  useEffect(() => void load(), [load]);
  useLayoutEffect(() => {
    const el = scroller.current;
    if (el) el.scrollTop = place.scroll;
  }, []);
  useEffect(() => {
    place.shown = shown;
  }, [shown]);

  const found = filterNotes(notes ?? [], filter);
  return (
    <div className="notebook" data-testid="notebook">
      <header className="pp-head">
        <div className="pp-head-row nb-head">
          <h1 className="pp-title">{t("notebook.title")}</h1>
          {notes !== null && notes.length > 0 && (
            <label className="pp-filter">
              <SearchIcon />
              <input
                type="search"
                value={filter}
                placeholder={t("notebook.filter")}
                aria-label={t("notebook.filter")}
                data-testid="notebook-filter"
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
          )}
        </div>
        <button type="button" className="pp-back" data-testid="notebook-back" onClick={useStore.getState().closeNotebook}>
          <ArrowLeftIcon size={14} />
          {t("people.back")}
        </button>
      </header>
      <div
        className="nb-scroll"
        ref={scroller}
        onScroll={(e) => {
          place.scroll = e.currentTarget.scrollTop;
        }}
      >
        {error !== null && (
          <div className="nb-empty" role="alert">
            <p>{t("notebook.error", { message: error })}</p>
            <button type="button" className="btn" onClick={() => void load()}>
              {t("list.retry")}
            </button>
          </div>
        )}
        {notes?.length === 0 && error === null && (
          <div className="nb-empty" data-testid="notebook-empty">
            <KeepIcon size={24} />
            <p>{t("notebook.empty")}</p>
            <p>{t("notebook.emptyHow")}</p>
          </div>
        )}
        {notes !== null && notes.length > 0 && found.length === 0 && <p className="nb-empty">{t("notebook.noMatch")}</p>}
        {found.length > 0 && (
          <ul className="nb-list">
            {found.slice(0, shown).map((n) => (
              <NoteCard key={n.id} note={n} />
            ))}
          </ul>
        )}
        {found.length > shown && (
          <button type="button" className="btn nb-next" onClick={() => setShown(shown + PAGE)}>
            {tn("notebook.next", found.length - shown)}
          </button>
        )}
      </div>
    </div>
  );
}

/** Tests: back to the top. */
export function resetNotebookPlace() {
  place = { scroll: 0, shown: PAGE };
}
