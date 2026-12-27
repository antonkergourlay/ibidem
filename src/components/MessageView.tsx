import { useCallback, useEffect, useMemo, useRef, useState, type CSSProperties, type MouseEvent, type ReactNode } from "react";
import { getApi, type Address, type Attachment, type MessageDetail, type MessageSummary } from "../api";
import { useChat } from "../chatStore";
import { getLocale, t, tn } from "../i18n";
import { folderTerm, sortByName, tagColor } from "../lib/annotations";
import { displayFileName, visibleAttachments } from "../lib/attachments";
import { displaySubject, translateCutBody } from "../lib/backendText";
import { fileColor } from "../lib/colors";
import { errorMessage } from "../lib/errors";
import { formatAddress, formatFullDate, formatListDate, formatSize } from "../lib/format";
import { decodeEntities, highlightText } from "../lib/highlight";
import { linkify } from "../lib/linkify";
import { listenZoom, useReaderZoom, zoomKey } from "../readerZoom";
import { useStore } from "../store";
import { CopyButton } from "./AnnotationBits";
import { Highlighted } from "./Highlighted";
import { HtmlBody } from "./HtmlBody";
import {
  ChevronDownIcon,
  ChevronUpIcon,
  CloseIcon,
  CodeIcon,
  DownloadIcon,
  ExternalIcon,
  FileIcon,
  FolderIcon,
  ImageIcon,
  PaperclipIcon,
  PlusIcon,
  SummaryIcon,
  ThreadIcon,
  WarningIcon,
  ZoomFitIcon,
  ZoomInIcon,
  ZoomOutIcon,
} from "./Icons";
import { KeepSelection } from "./KeepButton";
import { LabelChips } from "./LabelChips";
import "./MessageView.css";

function AddressList({ list }: { list: readonly Address[] }) {
  return (
    <>
      {list.map((a, i) => {
        const name = a.name?.trim();
        const address = a.address?.trim();
        return (
          <span key={`${address ?? ""}-${i}`} className="addr copy-host">
            {name ? <span className="addr-name">{name}</span> : null}
            {address ? <span className="addr-email">{name ? ` <${address}>` : address}</span> : null}
            {address ? <CopyButton address={address} /> : null}
            {i < list.length - 1 ? ", " : ""}
          </span>
        );
      })}
    </>
  );
}

function TextBody({ text, terms }: { text: string; terms: readonly string[] }) {
  const parts = useMemo(() => linkify(text), [text]);
  const openLink = useStore((s) => s.openLink);
  const onClick = (e: MouseEvent<HTMLAnchorElement>) => {
    // never any navigation in the webview: http(s) → browser, mailto: → address copied
    e.preventDefault();
    void openLink(e.currentTarget.getAttribute("href"));
  };
  return (
    <div className="text-body" data-testid="message-text">
      {parts.map((p, i) =>
        p.kind === "link" ? (
          p.href.startsWith("mailto:") ? (
            <span key={i} className="copy-host">
              <a href={p.href} title={t("reader.mailtoHint")} onClick={onClick}>
                <Highlighted segments={highlightText(p.text, terms)} />
              </a>
              <CopyButton address={p.text} />
            </span>
          ) : (
            <a key={i} href={p.href} target="_blank" rel="noopener noreferrer" onClick={onClick}>
              <Highlighted segments={highlightText(p.text, terms)} />
            </a>
          )
        ) : (
          <Highlighted key={i} segments={highlightText(p.text, terms)} />
        ),
      )}
    </div>
  );
}

function Attachments({ detail, mailboxId }: { detail: MessageDetail; mailboxId: string }) {
  const reportError = useStore((s) => s.reportError);
  const pushToast = useStore((s) => s.pushToast);
  const list = visibleAttachments(detail);
  if (list.length === 0) return null;
  const locale = getLocale();
  const id = detail.summary.id;
  // name sanitized for display: no control characters or bidi reversal
  const displayName = (a: Attachment) => displayFileName(a.filename) || `${t("reader.attachment")} ${a.index + 1}`;

  const open = async (a: Attachment) => {
    try {
      await (await getApi()).openAttachment(mailboxId, id, a.index);
    } catch (e) {
      reportError(e);
    }
  };
  const save = async (a: Attachment) => {
    try {
      // The "Save As" dialog is opened on the backend side (Downloads, sanitized name):
      // the written path, or null if the user cancelled.
      const written = await (await getApi()).saveAttachment(mailboxId, id, a.index);
      if (!written) return;
      const name = written.split(/[\\/]/).pop() || displayName(a);
      pushToast("success", written, t("reader.saved", { name }));
    } catch (e) {
      reportError(e);
    }
  };

  return (
    <section className="atts" aria-label={tn("reader.attachments", list.length)}>
      <h3 className="atts-title">
        <PaperclipIcon size={14} />
        {tn("reader.attachments", list.length)}
      </h3>
      <ul className="atts-list">
        {list.map((a) => {
          const name = displayName(a);
          return (
            <li key={a.index} className="att" data-testid="attachment">
              <span className="att-icon" style={{ color: fileColor(name, a.mime_type) }} aria-hidden="true">
                {a.mime_type.startsWith("image/") ? <ImageIcon /> : <FileIcon />}
              </span>
              <span className="att-text">
                <span className="att-name" title={name}>
                  {name}
                </span>
                <span className="att-size">{formatSize(a.size, locale)}</span>
              </span>
              <button type="button" className="icon-btn" onClick={() => void open(a)} aria-label={`${t("reader.open")} ${name}`} title={t("reader.open")}>
                <ExternalIcon />
              </button>
              <button type="button" className="icon-btn" onClick={() => void save(a)} aria-label={`${t("reader.save")} ${name}`} title={t("reader.save")}>
                <DownloadIcon />
              </button>
            </li>
          );
        })}
      </ul>
    </section>
  );
}

function Source({ mailboxId, id }: { mailboxId: string; id: number }) {
  const [raw, setRaw] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let cancelled = false;
    void (async () => {
      try {
        const text = await (await getApi()).getRawMessage(mailboxId, id);
        if (!cancelled) setRaw(text);
      } catch (e) {
        if (!cancelled) setError(errorMessage(e));
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [mailboxId, id]);
  if (error) return <p className="reader-error">{t("reader.error", { message: error })}</p>;
  if (raw === null) return <p className="reader-muted">{t("reader.sourceLoading")}</p>;
  return (
    <pre className="raw" data-testid="message-source">
      {raw}
    </pre>
  );
}

function Thread({ detail }: { detail: MessageDetail }) {
  const openMessage = useStore((s) => s.openMessage);
  if (detail.thread.length < 2) return null;
  const now = new Date();
  const locale = getLocale();
  return (
    <section className="thread" aria-label={t("reader.thread", { count: detail.thread.length })}>
      <h3 className="thread-title">{t("reader.thread", { count: detail.thread.length })}</h3>
      <ol className="thread-list">
        {detail.thread.map((m) => {
          const current = m.id === detail.summary.id;
          const from = m.from[0] ? formatAddress(m.from[0]) : t("list.unknownSender");
          const address = m.from.find((a) => a.address?.trim())?.address?.trim();
          return (
            <li key={m.id} className="thread-row">
              <button
                type="button"
                className={`thread-item${current ? " is-current" : ""}`}
                aria-current={current ? "true" : undefined}
                onClick={() => {
                  if (!current) void openMessage(m.id);
                }}
              >
                <span className="thread-from">{from}</span>
                <span className="thread-preview">{decodeEntities(m.preview)}</span>
                <time className="thread-date" title={formatFullDate(m.date, locale)}>
                  {formatListDate(m.date, now, locale)}
                </time>
              </button>
              {address && <CopyButton address={address} className="thread-copy" />}
            </li>
          );
        })}
      </ol>
    </section>
  );
}

/**
 * Similar messages shown at most: those of the thread are left out (the thread list shows them),
 * and each other conversation appears once, with its closest message.
 */
export const SIMILAR_SHOWN = 5;

/** "Similar messages" (`search_similar`), below the thread; hidden when there are none. */
function SimilarMessages({ detail, mailboxId }: { detail: MessageDetail; mailboxId: string }) {
  const openMessage = useStore((s) => s.openMessage);
  const [items, setItems] = useState<MessageSummary[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const id = detail.summary.id;
  const threadSize = detail.thread.length;

  useEffect(() => {
    let cancelled = false;
    void (async () => {
      try {
        // the thread and the repeats of a conversation are filtered out below: ask for enough
        // messages to still fill the section
        const list = await (await getApi()).searchSimilar(mailboxId, id, Math.min(50, SIMILAR_SHOWN * 4 + threadSize));
        if (!cancelled) setItems(list);
      } catch (e) {
        if (!cancelled) setError(errorMessage(e));
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [mailboxId, id, threadSize]);

  const inThread = new Set(detail.thread.map((m) => m.id));
  const threads = new Set<string>([detail.summary.thread_id]);
  const shown = (items ?? [])
    .filter((m) => {
      if (m.id === id || inThread.has(m.id) || threads.has(m.thread_id)) return false;
      threads.add(m.thread_id);
      return true;
    })
    .slice(0, SIMILAR_SHOWN);
  if (!error && shown.length === 0) return null;
  const now = new Date();
  const locale = getLocale();
  return (
    <section className="thread similar" aria-label={t("reader.similar")} data-testid="similar-messages">
      <h3 className="thread-title">{t("reader.similar")}</h3>
      {error ? (
        <p className="similar-error">{t("reader.similarError", { message: error })}</p>
      ) : (
        <ol className="thread-list">
          {shown.map((m) => {
            const from = m.from[0] ? formatAddress(m.from[0]) : t("list.unknownSender");
            const subject = displaySubject(m.subject);
            return (
              <li key={m.id} className="thread-row">
                <button type="button" className="thread-item" data-testid="similar-item" onClick={() => void openMessage(m.id)}>
                  <span className="thread-from">{from}</span>
                  <span className="thread-preview" title={subject}>
                    {subject}
                  </span>
                  <time className="thread-date" title={formatFullDate(m.date, locale)}>
                    {formatListDate(m.date, now, locale)}
                  </time>
                </button>
              </li>
            );
          })}
        </ol>
      )}
    </section>
  );
}

/** Tags (with "+" opening the picker) and folders of the message, below the subject. */
function MessageAnnotations({ summary, details }: { summary: MessageSummary; details: boolean }) {
  const annotations = useStore((st) => st.annotations);
  const openTagPicker = useStore((st) => st.openTagPicker);
  const setTags = useStore((st) => st.setTags);
  const guard = useStore((st) => st.guard);
  const runSearch = useStore((st) => st.runSearch);
  const addHistory = useStore((st) => st.addHistory);
  if (!annotations) return null;
  const locale = getLocale();
  const tags = sortByName(annotations.tags.filter((x) => summary.tag_ids.includes(x.id)), locale);
  const folders = sortByName(annotations.folders.filter((x) => summary.folder_ids.includes(x.id)), locale);

  return (
    <div className="msg-annots" data-testid="reader-annotations">
      <LabelChips labels={summary.labels} all={details} />
      <ul className="msg-tags" aria-label={t("reader.tags")} data-testid="reader-tags">
        {tags.map((tag) => {
          const c = tagColor(tag.color);
          return (
            <li key={tag.id} className="tag-chip" data-testid="reader-tag" style={{ "--tag-bg": c.bg } as CSSProperties}>
              <span className="tag-chip-dot" aria-hidden="true" />
              <span className="tag-chip-name">{tag.name}</span>
              <button
                type="button"
                className="tag-chip-remove"
                aria-label={t("reader.removeTag", { name: tag.name })}
                title={t("reader.removeTag", { name: tag.name })}
                onClick={() => void guard(setTags([summary.id], [], [tag.id]))}
              >
                <CloseIcon size={10} />
              </button>
            </li>
          );
        })}
        <li>
          <button
            type="button"
            className="tag-add"
            aria-label={t("reader.addTag")}
            title={t("reader.addTag")}
            data-testid="reader-add-tag"
            onClick={(e) => {
              const r = e.currentTarget.getBoundingClientRect();
              openTagPicker({ ids: [summary.id], x: r.left, y: r.bottom + 4 });
            }}
          >
            <PlusIcon size={12} />
            {tags.length === 0 && <span>{t("reader.addTag")}</span>}
          </button>
        </li>
      </ul>
      {folders.length > 0 && (
        <ul className="msg-folders" aria-label={t("reader.folders")} data-testid="reader-folders">
          {folders.map((f) => (
            <li key={f.id}>
              <button
                type="button"
                className="folder-chip"
                data-testid="reader-folder"
                title={t("reader.openFolder", { name: f.name })}
                onClick={() => {
                  const q = folderTerm(f.name);
                  addHistory(q);
                  void runSearch(q);
                }}
              >
                <FolderIcon size={12} />
                {f.name}
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

/**
 * Beyond these sizes, the HTML is not displayed automatically: sanitizing it (≈ 0.3 s per MB) and
 * laying it out (1 s per MB and more for tables) both happen on the UI thread, the app would
 * freeze. The markup is what costs time: the images written inside it (`data:`) only count for the
 * total.
 */
export const HTML_AUTO_RENDER_LIMIT = 5 * 1024 * 1024;
export const HTML_MARKUP_LIMIT = 1024 * 1024;

function isHtmlTooLarge(html: string): boolean {
  if (html.length <= HTML_MARKUP_LIMIT) return false;
  if (html.length > HTML_AUTO_RENDER_LIMIT) return true;
  let markup = html.length;
  // a regular expression over a value of several MB may exhaust the stack of the engine
  for (let at = html.indexOf("data:image/"); at !== -1; ) {
    const end = html.indexOf(html[at - 1] === "'" ? "'" : '"', at);
    if (end === -1) break;
    markup -= end - at;
    at = html.indexOf("data:image/", end);
  }
  return markup > HTML_MARKUP_LIMIT;
}

/** `Le 14 mars 2019, Zoe a écrit :`, the headers copied by Outlook: older messages under the email. */
function quotesOlder(detail: MessageDetail): boolean {
  const text = detail.text_body ?? "";
  if (text.trim() === "") return /gmail_quote|divRplyFwdMsg|<blockquote/i.test(detail.html_body ?? "");
  return /^[> ]*(?:(?:le|on)\b[^\n]*\d[\s\S]{0,200}?\b(?:a\s+écrit|wrote)\s*:|\*?(?:de|from)\s?:.*\n[> ]*\*?(?:envoyé|sent|date)\s?:|\d{4}[-/]\d\d?[-/]\d\d?.*<[^<>]*@[^<>]*>\s*:)/im.test(text.slice(0, 200_000));
}

/** The summary of the email, or of its whole conversation, in the chat on the right. */
function SummariseButton({ thread = false }: { thread?: boolean }) {
  const busy = useChat((s) => s.busy);
  const label = t(busy ? "chat.summarise.busy" : thread ? "chat.summarise.threadTitle" : "chat.summarise.title");
  return (
    <button
      type="button"
      className="btn msg-summarise"
      disabled={busy}
      title={label}
      onClick={() => void useChat.getState().summariseOpenMail(thread)}
      data-testid={thread ? "summarise-thread" : "summarise-mail"}
    >
      {thread ? <ThreadIcon /> : <SummaryIcon />}
      {t(thread ? "chat.summarise.thread" : "chat.summarise")}
    </button>
  );
}

function MessageContent({ detail, mailboxId }: { detail: MessageDetail; mailboxId: string }) {
  const showRemoteDefault = useStore((s) => s.showRemoteImages);
  const setShowRemoteImages = useStore((s) => s.setShowRemoteImages);
  const terms = useStore((s) => s.highlightTerms);
  // computed by `search` for the displayed results only (get_message does not set it)
  const attachmentMatch = useStore(
    (st) => detail.summary.attachment_match === true || st.results.some((m) => m.id === detail.summary.id && m.attachment_match === true),
  );
  const [allowRemote, setAllowRemote] = useState(showRemoteDefault);
  const [blocked, setBlocked] = useState(0);
  const [showSource, setShowSource] = useState(false);
  const [details, setDetails] = useState(false);
  const [forceHtml, setForceHtml] = useState(false);
  const onBlocked = useCallback((n: number) => setBlocked(n), []);
  const s = detail.summary;
  const locale = getLocale();
  const subject = displaySubject(s.subject);
  const html = useMemo(() => (detail.html_body ? translateCutBody(detail.html_body) : null), [detail.html_body]);
  const tooLarge = useMemo(() => !!html && isHtmlTooLarge(html), [html]);
  const htmlTooLarge = tooLarge && !forceHtml;
  const [blank, setBlank] = useState(false);
  const onBlank = useCallback(() => setBlank(true), []);
  const renderHtml = !!html && !htmlTooLarge && !(blank && detail.text_body?.trim());

  const rows: Array<[string, string, readonly Address[]]> = [
    ["from", t("reader.from"), s.from],
    ["to", t("reader.to"), s.to],
  ];
  const moreRows: typeof rows = [
    ["cc", t("reader.cc"), s.cc],
    ["bcc", t("reader.bcc"), detail.bcc],
    ["reply-to", t("reader.replyTo"), detail.reply_to],
  ];

  return (
    <article className="reader-article">
      <header className="msg-head">
        <h1 className="msg-subject">
          <Highlighted segments={highlightText(subject, terms)} />
        </h1>
        <dl className="msg-fields">
          {[...rows, ...(details ? moreRows : [])]
            .filter(([, , list]) => list.length > 0)
            .map(([key, label, list]) => (
              <div key={key} className="msg-field" data-testid={`field-${key}`}>
                <dt>{label}</dt>
                <dd>
                  <AddressList list={list} />
                </dd>
              </div>
            ))}
          <div className="msg-field" data-testid="field-date">
            <dt>{t("reader.date")}</dt>
            <dd title={detail.date_raw ?? undefined}>{formatFullDate(s.date, locale) || detail.date_raw || ""}</dd>
          </div>
        </dl>
        <div className="msg-tools">
          <SummariseButton />
          {(detail.thread.length > 1 || quotesOlder(detail)) && <SummariseButton thread />}
          <button type="button" className="btn btn-quiet" aria-expanded={details} onClick={() => setDetails((v) => !v)} data-testid="toggle-details">
            <ChevronDownIcon size={14} />
            {details ? t("reader.hideDetails") : t("reader.details")}
          </button>
          {(details || showSource) && (
            <button type="button" className="btn btn-quiet" aria-pressed={showSource} onClick={() => setShowSource((v) => !v)} data-testid="toggle-source">
              <CodeIcon />
              {showSource ? t("reader.showMessage") : t("reader.showSource")}
            </button>
          )}
        </div>
        <MessageAnnotations summary={s} details={details} />
      </header>

      {detail.truncated && (
        <div className="remote-banner" role="status" data-testid="truncated-banner">
          <WarningIcon />
          <span>{t("reader.truncated")}</span>
        </div>
      )}

      {attachmentMatch && (
        <div className="remote-banner att-match-note" role="note" data-testid="reader-attachment-match">
          <PaperclipIcon />
          <span>{t("reader.attachmentMatch")}</span>
        </div>
      )}

      <Attachments detail={detail} mailboxId={mailboxId} />

      {showSource ? (
        <Source mailboxId={mailboxId} id={s.id} />
      ) : (
        <>
          {htmlTooLarge && (
            <div className="remote-banner" role="status" data-testid="large-html-banner">
              <CodeIcon />
              <span>{t("reader.htmlTooLarge", { size: formatSize(html?.length ?? 0, locale) })}</span>
              <button type="button" className="btn" onClick={() => setForceHtml(true)} data-testid="show-large-html">
                {t("reader.showHtmlAnyway")}
              </button>
            </div>
          )}
          {renderHtml && !allowRemote && blocked > 0 && (
            <div className="remote-banner" role="status" data-testid="remote-images-banner">
              <ImageIcon />
              <span>{tn("reader.remoteBlocked", blocked)}</span>
              <button type="button" className="btn" onClick={() => setAllowRemote(true)} data-testid="show-images">
                {t("reader.showImages")}
              </button>
              <button
                type="button"
                className="btn btn-quiet"
                onClick={() => {
                  setShowRemoteImages(true);
                  setAllowRemote(true);
                }}
              >
                {t("reader.alwaysShowImages")}
              </button>
            </div>
          )}
          <KeepSelection mailboxId={mailboxId} id={s.id}>
            {renderHtml ? (
              <HtmlBody html={html} inlineImages={detail.inline_images} allowRemote={allowRemote} onBlocked={onBlocked} onBlank={onBlank} />
            ) : detail.text_body?.trim() ? (
              <ZoomedText>
                <TextBody text={translateCutBody(detail.text_body)} terms={terms} />
              </ZoomedText>
            ) : (
              <p className="reader-muted">{t("reader.noBody")}</p>
            )}
          </KeepSelection>
        </>
      )}

      <Thread detail={detail} />
      <SimilarMessages detail={detail} mailboxId={mailboxId} />
    </article>
  );
}

/** Plain text body: the zoom enlarges the letters, the lines still wrap in the pane. */
function ZoomedText({ children }: { children: ReactNode }) {
  const zoom = useReaderZoom((s) => (s.zoom === "fit" ? 1 : s.zoom));
  const applied = useReaderZoom((s) => s.applied);
  useEffect(() => applied(zoom), [applied, zoom]);
  return <div style={{ zoom }}>{children}</div>;
}

function ZoomButtons() {
  const scale = useReaderZoom((s) => s.scale);
  const { step, zoomTo } = useReaderZoom.getState();
  const percent = `${Math.round(scale * 100)} %`;
  return (
    <div className="reader-zoom" role="group" aria-label={t("zoom.label")}>
      <button type="button" className="icon-btn" onClick={() => step(-1)} aria-label={t("zoom.out")} title={t("zoom.out")} data-testid="zoom-out">
        <ZoomOutIcon />
      </button>
      <button
        type="button"
        className="reader-zoom-value"
        onClick={() => zoomTo(1)}
        aria-label={t("zoom.actual", { percent })}
        title={t("zoom.actual", { percent })}
        data-testid="zoom-value"
      >
        {percent}
      </button>
      <button type="button" className="icon-btn" onClick={() => step(1)} aria-label={t("zoom.in")} title={t("zoom.in")} data-testid="zoom-in">
        <ZoomInIcon />
      </button>
      <button type="button" className="icon-btn" onClick={() => zoomTo("fit")} aria-label={t("zoom.fit")} title={t("zoom.fit")} data-testid="zoom-fit">
        <ZoomFitIcon />
      </button>
    </div>
  );
}

/** Zoom of the open message with the keyboard, the wheel and the trackpad. */
function useZoomInput(openId: number | null, active: boolean) {
  const scroller = useRef<HTMLDivElement>(null);
  // every message opens whole
  useEffect(() => useReaderZoom.getState().zoomTo("fit"), [openId]);
  useEffect(() => {
    const el = scroller.current;
    if (!active || !el) return;
    const stop = listenZoom(el);
    const onKey = (e: KeyboardEvent) => {
      const key = zoomKey(e);
      if (!key) return;
      e.preventDefault();
      const zoom = useReaderZoom.getState();
      if (key === "fit") zoom.zoomTo("fit");
      else zoom.step(key === "in" ? 1 : -1);
    };
    window.addEventListener("keydown", onKey);
    return () => {
      stop();
      window.removeEventListener("keydown", onKey);
    };
  }, [active]);
  return scroller;
}

export function MessageView() {
  const detail = useStore((s) => s.detail);
  const status = useStore((s) => s.detailStatus);
  const error = useStore((s) => s.detailError);
  const openId = useStore((s) => s.openId);
  const results = useStore((s) => s.results);
  const total = useStore((s) => s.total);
  const mailboxId = useStore((s) => s.activeMailboxId);
  const closeMessage = useStore((s) => s.closeMessage);
  const fromPeople = useStore((s) => s.fromPeople);
  const openPeople = useStore((s) => s.openPeople);
  const fromNotebook = useStore((s) => s.fromNotebook);
  const openNotebook = useStore((s) => s.openNotebook);
  const openMessage = useStore((s) => s.openMessage);
  const loadMore = useStore((s) => s.loadMore);
  const scroller = useZoomInput(openId, !(openId === null || status === "idle" || !mailboxId));

  if (openId === null || status === "idle" || !mailboxId) {
    return (
      <section className="reader reader-placeholder" aria-label={t("reader.label")} data-testid="reader-empty">
        <p>{t("reader.empty")}</p>
      </section>
    );
  }

  const index = results.findIndex((m) => m.id === openId);
  const prev = index > 0 ? results[index - 1] : undefined;
  const hasNext = index >= 0 && (index < results.length - 1 || results.length < total);
  const goNext = async () => {
    if (index >= results.length - 1) await loadMore();
    const next = useStore.getState().results[index + 1];
    if (next) await openMessage(next.id);
  };

  return (
    <section className="reader" aria-label={t("reader.label")} data-testid="message-view" aria-busy={status === "loading"}>
      <div className="reader-bar">
        <button type="button" className="icon-btn" onClick={closeMessage} aria-label={t("reader.close")} title={t("reader.close")} data-testid="close-message">
          <CloseIcon />
        </button>
        {fromNotebook && (
          <button type="button" className="btn btn-quiet" onClick={openNotebook} data-testid="back-to-notebook">
            <span aria-hidden="true">←</span> {t("notebook.back")}
          </button>
        )}
        {fromPeople && (
          <button type="button" className="btn btn-quiet" onClick={openPeople} data-testid="back-to-summary">
            <span aria-hidden="true">←</span> {t("people.full.back")}
          </button>
        )}
        <span className="reader-bar-spacer" />
        {status === "ready" && <ZoomButtons />}
        <span className="reader-bar-spacer" />
        <button
          type="button"
          className="icon-btn"
          disabled={!prev}
          onClick={() => prev && void openMessage(prev.id)}
          aria-label={t("reader.prev")}
          title={t("reader.prev")}
        >
          <ChevronUpIcon />
        </button>
        <button type="button" className="icon-btn" disabled={!hasNext} onClick={() => void goNext()} aria-label={t("reader.next")} title={t("reader.next")}>
          <ChevronDownIcon />
        </button>
      </div>
      <div className="reader-scroll" ref={scroller}>
        {status === "error" ? (
          <p className="reader-error" role="alert">
            {t("reader.error", { message: error ?? "" })}
          </p>
        ) : detail && detail.summary.id === openId ? (
          <MessageContent key={openId} detail={detail} mailboxId={mailboxId} />
        ) : (
          <p className="reader-muted">{t("reader.loading")}</p>
        )}
      </div>
    </section>
  );
}
