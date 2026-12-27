// Chat about the active mailbox with a model that runs on this computer (Ollama). The panel first
// starts Ollama, or offers to install it with a model in one click, then shows the conversation; every
// answer lists the emails it comes from, which open in the reading pane.

import { Fragment, useEffect, useRef, useState, type ReactNode } from "react";
import type { ChatStep } from "../api";
import { getApi } from "../api";
import { activeModel, useChat, type ChatMessage } from "../chatStore";
import { useDictation } from "../dictationStore";
import { getLocale, t, tn } from "../i18n";
import { displaySubject } from "../lib/backendText";
import { copyWithSources, sourceData, sourceText, withSources } from "../lib/citations";
import { modelLabel, parseAnswer, plainAnswer, type Inline } from "../lib/chatText";
import { formatDate, formatDecimalSize } from "../lib/format";
import { useStore } from "../store";
import { DictationButton, DictationLine, DictationNotice } from "./Dictation";
import { ArrowUpIcon, ChatIcon, CloseIcon, CopyIcon, NewChatIcon, StopIcon } from "./Icons";
import { KeepButton } from "./KeepButton";
import { UnreadFiles } from "./UnreadFiles";
import "./ChatPanel.css";

const OLLAMA_DOWNLOAD = "https://ollama.com/download";
/** While Ollama is closed or missing, the panel looks for it again. */
const RECHECK_MS = 3000;
const GIB = 1024 ** 3;

export function ChatPanel() {
  const status = useChat((s) => s.status);
  const picking = useChat((s) => s.picking);
  const model = useChat(activeModel);
  const refresh = useChat((s) => s.refresh);
  const followMailbox = useChat((s) => s.followMailbox);
  const mailboxId = useStore((s) => s.activeMailboxId);
  const running = status?.running ?? false;
  const closed = status !== null && !status.running && status.installed;
  const pulling = useChat((s) => s.pull !== null);
  const started = useRef(false);

  useEffect(() => {
    void refresh();
  }, [refresh]);
  useEffect(() => {
    if (running) return;
    const timer = window.setInterval(() => void refresh(), RECHECK_MS);
    return () => window.clearInterval(timer);
  }, [running, refresh]);
  // Once by itself; after a failure, or if the user closes it meanwhile, a button does it.
  useEffect(() => {
    if (!closed || pulling || started.current) return;
    started.current = true;
    void useChat.getState().openOllama();
  }, [closed, pulling]);
  useEffect(() => followMailbox(mailboxId), [followMailbox, mailboxId]);

  let content: ReactNode;
  if (!status) content = <p className="chat-note">{t("chat.checking")}</p>;
  else if (picking) content = <ModelPicker />;
  else if (pulling && !model) content = <Install />;
  else if (closed) content = <Closed />;
  else if (!running && status.engine_size === null) content = <Setup />;
  else if (!model) content = <Install />;
  else content = <Conversation />;

  return (
    <aside className="chat" aria-label={t("chat.title")} data-testid="chat-panel">
      <Header ready={running && model !== null && !picking} model={model} />
      {content}
    </aside>
  );
}

function Header({ ready, model }: { ready: boolean; model: string | null }) {
  const status = useChat((s) => s.status);
  const busy = useChat((s) => s.busy);
  const empty = useChat((s) => s.messages.length === 0);
  const { setOpen, setPicking, chooseModel, newConversation } = useChat.getState();
  return (
    <header className="chat-head">
      <h2 className="chat-title">{t("chat.title")}</h2>
      <div className="chat-head-actions">
        {ready && (
          <button
            type="button"
            className="icon-btn"
            onClick={newConversation}
            disabled={empty}
            aria-label={t("chat.new")}
            title={t("chat.new")}
            data-testid="chat-new"
          >
            <NewChatIcon />
          </button>
        )}
        <button type="button" className="icon-btn" onClick={() => setOpen(false)} aria-label={t("chat.close")} title={t("chat.close")}>
          <CloseIcon />
        </button>
      </div>
      {ready && model && (
        <select
          className="chat-model"
          aria-label={t("chat.model")}
          value={model}
          disabled={busy}
          onChange={(e) => (e.target.value === "" ? setPicking(true) : chooseModel(e.target.value))}
          data-testid="chat-model"
        >
          {status?.models.map((m) => (
            <option key={m.name} value={m.name}>
              {modelLabel(m.name)}
            </option>
          ))}
          <option value="">{t("chat.moreModels")}</option>
        </select>
      )}
    </header>
  );
}

function ErrorLine() {
  const error = useChat((s) => s.error);
  return error ? (
    <p className="chat-error" role="alert">
      {error}
    </p>
  ) : null;
}

/** Ollama is on the computer and does not run yet. */
function Closed() {
  const starting = useChat((s) => s.starting);
  const error = useChat((s) => s.error);
  const { openOllama } = useChat.getState();
  if (starting || !error) return <p className="chat-note">{t("chat.setup.starting")}</p>;
  return (
    <div className="chat-setup" data-testid="chat-setup">
      <h3>{t("chat.setup.closed")}</h3>
      <ErrorLine />
      <button type="button" className="btn btn-primary" onClick={() => void openOllama()} data-testid="chat-start-ollama">
        {t("chat.retry")}
      </button>
    </div>
  );
}

/** Only where Ibidem cannot install Ollama itself. */
function Setup() {
  const { refresh } = useChat.getState();
  return (
    <div className="chat-setup" data-testid="chat-setup">
      <h3>{t("chat.setup.missing")}</h3>
      <p>{t("chat.setup.missingText")}</p>
      <div className="chat-setup-actions">
        <button
          type="button"
          className="btn btn-primary"
          onClick={() => void getApi().then((api) => api.openExternal(OLLAMA_DOWNLOAD))}
          data-testid="chat-get-ollama"
        >
          {t("chat.setup.download")}
        </button>
        <button type="button" className="btn" onClick={() => void refresh()}>
          {t("chat.setup.recheck")}
        </button>
      </div>
      <ErrorLine />
      <PrivateNote />
    </div>
  );
}

/** First use: one button installs everything that the chat needs. */
function Install() {
  const status = useChat((s) => s.status);
  const pull = useChat((s) => s.pull);
  const { setPicking } = useChat.getState();
  if (!status) return null;
  return (
    <div className="chat-setup" data-testid="chat-install">
      <h3>{pull ? t("chat.install.running") : t("chat.install.title")}</h3>
      {!pull && <p>{t("chat.install.text")}</p>}
      <InstallAction primary />
      {!pull && (
        <button type="button" className="btn btn-quiet" onClick={() => setPicking(true)}>
          {t("chat.install.other")}
        </button>
      )}
      {pull ? <p className="chat-note">{t("chat.install.background")}</p> : <PrivateNote />}
    </div>
  );
}

/** The recommended model and its button, then the progress of the download. */
function InstallAction({ primary }: { primary?: boolean }) {
  const status = useChat((s) => s.status);
  const pull = useChat((s) => s.pull);
  const voice = useChat((s) => s.voice);
  const { downloadModel, cancelDownload } = useChat.getState();
  if (!status) return null;
  const name = pull?.model ?? status.recommended;
  const model = status.proposals.find((p) => p.name === name)?.size ?? 0;
  const size = model + (status.installed ? 0 : (status.engine_size ?? 0));
  return (
    <>
      <p className="chat-install-model">
        <strong>{modelLabel(name)}</strong>
        {!pull && ` · ${t("chat.install.size", { size: formatDecimalSize(size, getLocale()) })}`}
      </p>
      {!pull && voice !== null && <p className="chat-note">{t("chat.install.voice", { size: formatDecimalSize(voice, getLocale()) })}</p>}
      {pull && <PullProgress />}
      <ErrorLine />
      {pull ? (
        <button type="button" className="btn" onClick={() => void cancelDownload()}>
          {t("chat.pick.cancel")}
        </button>
      ) : (
        <button type="button" className={primary ? "btn btn-primary" : "btn"} onClick={() => void downloadModel(name)} data-testid="chat-install-go">
          {t("chat.install.go")}
        </button>
      )}
    </>
  );
}

/** On the screen without any mailbox: the download can go on while the mail is exported. */
export function WelcomeInstall() {
  const status = useChat((s) => s.status);
  const model = useChat(activeModel);
  useEffect(() => void useChat.getState().refresh(), []);
  // Ollama closed: its models are not known, the chat panel starts it later.
  const missing = status !== null && !model && (status.running || (!status.installed && status.engine_size !== null));
  const pulling = useChat((s) => s.pull !== null);
  if (!missing && !pulling) return null;
  return (
    <section className="welcome-install" data-testid="welcome-install">
      <h2>{pulling ? t("chat.install.running") : t("chat.install.welcome")}</h2>
      <InstallAction />
    </section>
  );
}

function PullProgress() {
  const pull = useChat((s) => s.pull);
  const left = useChat((s) => s.left);
  const locale = getLocale();
  if (!pull) return null;
  return (
    <div className="chat-pull">
      <progress aria-label={t("chat.pick.progress")} value={pull.total > 0 ? pull.done / pull.total : undefined} max={1} />
      {pull.total > 0 && (
        <span>
          {formatDecimalSize(pull.done, locale)} / {formatDecimalSize(pull.total, locale)}
          {left !== null && ` · ${tn("chat.install.left", Math.max(1, Math.round(left / 60)))}`}
        </span>
      )}
    </div>
  );
}

function ModelPicker() {
  const status = useChat((s) => s.status);
  const pull = useChat((s) => s.pull);
  const { downloadModel, cancelDownload, chooseModel, setPicking } = useChat.getState();
  if (!status) return null;
  const ram = Math.round(status.ram_bytes / GIB);
  const installed = new Set(status.models.map((m) => m.name));
  const known = new Set(status.proposals.map((p) => p.name));
  const locale = getLocale();
  const rows = [
    ...status.proposals,
    ...status.models.filter((m) => !known.has(m.name)).map((m) => ({ ...m, min_ram_gib: 0 })),
  ].sort((a, b) => Number(b.name === status.recommended) - Number(a.name === status.recommended));
  return (
    <div className="chat-setup" data-testid="chat-picker">
      <h3>{t("chat.pick.title")}</h3>
      {ram > 0 && (
        <p>
          {t("chat.pick.ram", { ram })} {status.low_memory && t("chat.pick.low")}
        </p>
      )}
      <ErrorLine />
      <ul className="chat-models">
        {rows.map((m) => {
          const loading = pull?.model === m.name;
          const heavy = ram > 0 && m.min_ram_gib > ram;
          const recommended = m.name === status.recommended;
          return (
            <li key={m.name} className={recommended ? "recommended" : undefined}>
              <div className="chat-model-name">
                <strong>{modelLabel(m.name)}</strong>
                <span>
                  {[
                    formatDecimalSize(m.size, locale),
                    recommended && t("chat.pick.recommended"),
                    installed.has(m.name) && t("chat.pick.installed"),
                    heavy && t("chat.pick.heavy", { ram: m.min_ram_gib }),
                  ]
                    .filter(Boolean)
                    .join(" · ")}
                </span>
              </div>
              {loading ? (
                <button type="button" className="btn" onClick={() => void cancelDownload()}>
                  {t("chat.pick.cancel")}
                </button>
              ) : installed.has(m.name) ? (
                <button type="button" className="btn" onClick={() => chooseModel(m.name)}>
                  {t("chat.pick.use")}
                </button>
              ) : (
                <button
                  type="button"
                  className={recommended ? "btn btn-primary" : "btn"}
                  disabled={pull !== null}
                  onClick={() => void downloadModel(m.name)}
                >
                  {t("chat.pick.install")}
                </button>
              )}
              {loading && <PullProgress />}
            </li>
          );
        })}
      </ul>
      {!pull && (
        <button type="button" className="btn btn-quiet" onClick={() => setPicking(false)}>
          {t("chat.pick.back")}
        </button>
      )}
      <PrivateNote />
    </div>
  );
}

function Conversation() {
  const messages = useChat((s) => s.messages);
  const log = useRef<HTMLDivElement>(null);
  /** The view follows the answer unless the user scrolled up. */
  const follow = useRef(true);
  const count = useRef(messages.length);
  useEffect(() => {
    const el = log.current;
    // a new question shows, also when it comes from the open email
    if (messages.length !== count.current) follow.current = true;
    count.current = messages.length;
    if (el && follow.current) el.scrollTop = el.scrollHeight;
  }, [messages]);
  return (
    <>
      <div
        ref={log}
        className="chat-log"
        role="log"
        onScroll={(e) => {
          const el = e.currentTarget;
          follow.current = el.scrollHeight - el.scrollTop - el.clientHeight < 40;
        }}
      >
        {messages.length === 0 ? (
          <Examples />
        ) : (
          messages.map((m, i) =>
            m.role === "user" ? (
              <p key={m.id} className="chat-question" data-testid="chat-question">
                {m.text}
              </p>
            ) : (
              <AnswerView key={m.id} message={m} question={messages[i - 1] ?? null} last={i === messages.length - 1} />
            ),
          )
        )}
      </div>
      <Composer />
    </>
  );
}

/** "Everything stays on this computer." */
function PrivateNote() {
  return (
    <p className="chat-note chat-private">
      <span className="dot" /> {t("chat.private")}
    </p>
  );
}

function Examples() {
  const { ask, summariseOpenMail } = useChat.getState();
  const mailOpen = useStore((s) => s.openId !== null && s.detailStatus === "ready");
  const examples: { text: string; color: string; run?: () => Promise<void> }[] = [
    ...(mailOpen ? [{ text: t("chat.example.open"), color: "var(--ai)", run: () => summariseOpenMail() }] : []),
    { text: t("chat.example.invoice"), color: "var(--c-green)" },
    { text: t("chat.example.sender"), color: "var(--c-pink)" },
    ...(mailOpen ? [] : [{ text: t("chat.example.meeting"), color: "var(--c-amber)" }]),
  ];
  return (
    <div className="chat-empty">
      <p>{t("chat.empty")}</p>
      {examples.map(({ text, color, run }) => (
        <button key={text} type="button" className="chat-example" onClick={() => void (run ? run() : ask(text))}>
          <span className="dot" style={{ background: color }} />
          <span>{text}</span>
        </button>
      ))}
    </div>
  );
}

/** `facture · from:free · has:attachment` in words. */
function filterText(detail: string): string {
  return detail
    .split(" · ")
    .map((part) => {
      const [, name, value = ""] = /^(from|to|after|before|has):(.*)$/.exec(part) ?? [];
      switch (name) {
        case "from":
          return t("chat.filter.from", { value });
        case "to":
          return t("chat.filter.to", { value });
        case "after":
          return t("chat.filter.after", { value });
        case "before":
          return t("chat.filter.before", { value });
        case "has":
          return t("chat.filter.attachment");
        default:
          return part;
      }
    })
    .join(", ");
}

function stepText(step: ChatStep): string {
  const detail = step.tool === "search_mail" || step.tool === "count_mail" ? filterText(step.detail) : step.detail;
  switch (step.tool) {
    case "read_mail":
      return t("chat.step.read_mail", { detail });
    case "read_thread":
      return t("chat.step.read_thread", { detail });
    case "read_part": {
      const [part = "", parts = ""] = detail.split("/");
      return t("chat.step.read_part", { part, parts });
    }
    case "find_contact":
      return t("chat.step.find_contact", { detail });
    case "count_mail":
      return detail ? t("chat.step.count_mail", { detail }) : t("chat.step.count_all");
    default:
      return detail ? t("chat.step.search_mail", { detail }) : t("chat.step.search_all");
  }
}

/** The text of an answer with its sources in full; those of an answer without references follow it. */
function answerToCopy(m: ChatMessage): string {
  const text = plainAnswer(withSources(m.text, m.sources));
  return m.sources.some((s) => s.cited) ? text : [text.trim(), ...m.sources.map(sourceText)].join("\n\n");
}

function openSource(id: number) {
  const s = useStore.getState();
  if (s.peopleOpen) s.closePeople();
  void s.openMessage(id);
}

function AnswerView({ message: m, question: asked, last }: { message: ChatMessage; question: ChatMessage | null; last: boolean }) {
  const mailboxId = useChat((s) => s.mailboxId);
  const summary = asked?.summaryOf ?? null;
  const question = asked?.text ?? null;
  const retry = useChat((s) => s.retry);
  const working = m.state === "working";
  const numbers = new Map(m.sources.map((s, i) => [s.reference, { n: i + 1, source: s }]));
  const cited = m.sources.some((s) => s.cited);
  const refs = (references: string[]) =>
    // the sources arrive with the end of the answer; an unknown reference is not shown
    references.map((ref) => {
      const known = numbers.get(ref);
      if (!known) return working ? <span key={ref} className="chat-ref pending" aria-hidden="true" /> : null;
      const { subject, file } = known.source;
      const label = file ? t("chat.sourceFile", { n: known.n, file: file.name, subject }) : t("chat.source", { n: known.n, subject });
      const open = () => openSource(known.source.id);
      return (
        // Not a <button>: WebKit leaves its text out of a selection.
        <span
          key={ref}
          role="button"
          tabIndex={0}
          className="chat-ref"
          {...sourceData(known.source)}
          onClick={open}
          onKeyDown={(e) => {
            if (e.key !== "Enter" && e.key !== " ") return;
            e.preventDefault();
            open();
          }}
          aria-label={label}
          title={file ? `${file.name} · ${subject}` : subject}
          data-testid="chat-ref"
        >
          {known.n}
        </span>
      );
    });
  return (
    <div className="chat-answer" data-testid="chat-answer" aria-busy={working}>
      {m.steps.length > 0 && (
        <ul className="chat-steps">
          {m.steps.map((s, i) => (
            <li key={i}>
              {stepText(s)}
              {s.count !== null && s.tool !== "read_mail" && (
                <span> · {tn(s.tool === "find_contact" ? "chat.people" : "chat.found", s.count)}</span>
              )}
            </li>
          ))}
        </ul>
      )}
      {m.text !== "" && <AnswerText text={m.text} refs={refs} />}
      {working && m.text === "" && <p className="chat-working">{t("chat.working")}</p>}
      {m.state === "stopped" && <p className="chat-note">{t("chat.stopped")}</p>}
      {m.cut && <p className="chat-note">{t("chat.cut")}</p>}
      {m.partial && <p className="chat-note">{t(summary?.thread ? "chat.summarise.threadPartial" : "chat.summarise.partial")}</p>}
      {m.older && <p className="chat-note">{t("chat.summarise.older")}</p>}
      <UnreadFiles files={m.unread} />
      {m.state === "error" && (
        <div className="chat-error" role="alert">
          <p>{m.error}</p>
          {last && (
            <button type="button" className="btn" onClick={() => void retry()}>
              {t("chat.retry")}
            </button>
          )}
        </div>
      )}
      {m.text !== "" && !working && m.state !== "error" && (
        <div className="chat-actions">
          {summary !== null && (
            <button type="button" className="chat-copy" onClick={() => void useStore.getState().copySummary(answerToCopy(m))} data-testid="chat-copy">
              <CopyIcon size={13} />
              {t("reader.copyShort")}
            </button>
          )}
          {mailboxId !== null && (
            <KeepButton
              className="chat-copy"
              note={{
                mailbox_id: mailboxId,
                kind: summary ? "summary" : "answer",
                text: m.text,
                title: question,
                model: m.model,
                sources: m.sources.map(({ reference, id, file }) => ({ reference, id, ...(file && { file }) })),
              }}
            />
          )}
        </div>
      )}
      {m.sources.length > 0 && (
        <section className="chat-sources" aria-label={cited ? t("chat.sources") : t("chat.sourcesRead")}>
          <h3>{cited ? t("chat.sources") : t("chat.sourcesRead")}</h3>
          <ol>
            {m.sources.map((s) => (
              <li key={s.reference}>
                <button type="button" onClick={() => openSource(s.id)} data-testid="chat-source">
                  <span className="chat-source-subject">{s.file?.name ?? displaySubject(s.subject)}</span>
                  <span className="chat-source-meta">
                    {[s.file && t("chat.sourceIn", { subject: displaySubject(s.subject) }), s.from, formatDate(s.date, getLocale())].filter(Boolean).join(" · ")}
                  </span>
                </button>
              </li>
            ))}
          </ol>
        </section>
      )}
    </div>
  );
}

/** Text of the model; `refs` draws its references (`["M3", "M12"]`). */
export function AnswerText({ text, refs }: { text: string; refs(references: string[]): ReactNode }) {
  const inline = (list: Inline[]): ReactNode =>
    list.map((x, i) => {
      switch (x.kind) {
        case "text":
          return <Fragment key={i}>{x.text}</Fragment>;
        case "bold":
          return <strong key={i}>{inline(x.children)}</strong>;
        case "code":
          return <code key={i}>{x.text}</code>;
        case "refs":
          return <Fragment key={i}>{refs(x.refs)}</Fragment>;
      }
    });
  return (
    <div className="chat-text" onCopy={copyWithSources}>
      {parseAnswer(text).map((b, i) => {
        switch (b.kind) {
          case "p":
            return <p key={i}>{inline(b.content)}</p>;
          case "h":
            return <h4 key={i}>{inline(b.content)}</h4>;
          case "ul":
          case "ol": {
            const List = b.kind;
            return (
              <List key={i}>
                {b.items.map((item, n) => (
                  <li key={n}>{inline(item)}</li>
                ))}
              </List>
            );
          }
        }
      })}
    </div>
  );
}

function Composer() {
  const [draft, setDraft] = useState("");
  const busy = useChat((s) => s.busy);
  const { ask, stop } = useChat.getState();
  const ready = useStore((s) => s.mailboxes.find((m) => m.id === s.activeMailboxId)?.status === "ready");
  const input = useRef<HTMLTextAreaElement>(null);

  const dictating = useDictation((s) => s.phase === "opening" || s.phase === "listening" || s.phase === "writing");

  // on opening, and when the text comes back after a dictation
  useEffect(() => {
    if (!dictating) input.current?.focus();
  }, [dictating]);
  useEffect(() => {
    const el = input.current;
    if (!el) return;
    el.style.height = "auto";
    el.style.height = `${Math.min(el.scrollHeight, 140)}px`;
  }, [draft, dictating]);

  const send = () => {
    if (busy || !ready || draft.trim() === "") return;
    void ask(draft);
    setDraft("");
  };
  return (
    <form
      className="chat-composer"
      onSubmit={(e) => {
        e.preventDefault();
        send();
      }}
    >
      <DictationNotice />
      <div className="chat-field">
        {dictating && <DictationLine onText={(text) => setDraft((d) => (d.trim() === "" ? text : `${d.trimEnd()} ${text}`))} />}
        <textarea
          ref={input}
          rows={1}
          hidden={dictating}
          value={draft}
          placeholder={ready ? t("chat.placeholder") : t("chat.notReady")}
          aria-label={t("chat.input")}
          disabled={!ready}
          onChange={(e) => setDraft(e.target.value)}
          onKeyDown={(e) => {
            // Enter that validates an accent or a suggestion of the keyboard does not send
            if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) {
              e.preventDefault();
              send();
            }
          }}
          data-testid="chat-input"
        />
        {!dictating && <DictationButton disabled={!ready} />}
        {dictating ? null : busy ? (
          <button type="button" className="chat-send" onClick={() => void stop()} aria-label={t("chat.stop")} title={t("chat.stop")} data-testid="chat-stop">
            <StopIcon />
          </button>
        ) : (
          <button type="submit" className="chat-send" disabled={!ready || draft.trim() === ""} aria-label={t("chat.send")} title={t("chat.send")} data-testid="chat-send">
            <ArrowUpIcon />
          </button>
        )}
      </div>
      <PrivateNote />
    </form>
  );
}

/** Toolbar button that shows and hides the panel. */
export function ChatButton() {
  const open = useChat((s) => s.open);
  const setOpen = useChat((s) => s.setOpen);
  return (
    <button type="button" className="btn chat-toggle" aria-pressed={open} onClick={() => setOpen(!open)} data-testid="chat-toggle">
      <ChatIcon />
      {t("chat.open")}
    </button>
  );
}
