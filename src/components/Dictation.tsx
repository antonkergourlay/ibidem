// Dictation of a question, in the field of the chat: the button, the line shown while the
// microphone listens, and the notice above the field (download of the speech model, problems).

import { useEffect } from "react";
import { BARS, connectDictationEvents, MAX_SECONDS, useDictation } from "../dictationStore";
import { getLocale, t } from "../i18n";
import { formatDecimalSize } from "../lib/format";
import { CloseIcon, MicIcon } from "./Icons";
import "./Dictation.css";

export function DictationButton({ disabled }: { disabled: boolean }) {
  const phase = useDictation((s) => s.phase);
  const { begin } = useDictation.getState();
  return (
    <button
      type="button"
      className="chat-tool"
      disabled={disabled || phase === "installing"}
      onClick={() => void begin()}
      aria-label={t("dictation.start")}
      title={t("dictation.start")}
      data-testid="dictation-start"
    >
      <MicIcon />
    </button>
  );
}

const clock = (seconds: number) => `${Math.floor(seconds / 60)}:${String(Math.floor(seconds % 60)).padStart(2, "0")}`;

/** Takes the place of the text while the microphone listens; `onText` receives what was said. */
export function DictationLine({ onText }: { onText(text: string): void }) {
  const phase = useDictation((s) => s.phase);
  const levels = useDictation((s) => s.levels);
  const seconds = useDictation((s) => s.seconds);
  const { finish, cancel } = useDictation.getState();
  const listening = phase === "listening";
  const full = seconds >= MAX_SECONDS;
  const end = () => void finish().then((text) => text !== null && onText(text));

  useEffect(() => {
    if (listening && full) end();
  }, [listening, full]);

  const label = phase === "opening" ? t("dictation.opening") : phase === "writing" ? t("dictation.writing") : t("dictation.listening");
  return (
    <div
      className="dictation"
      role="group"
      aria-label={t("dictation.start")}
      onKeyDown={(e) => {
        if (e.key !== "Escape") return;
        e.stopPropagation();
        cancel();
      }}
      data-testid="dictation-line"
    >
      <button type="button" className="chat-tool" onClick={cancel} aria-label={t("dictation.cancel")} title={t("dictation.cancel")} data-testid="dictation-cancel">
        <CloseIcon />
      </button>
      {listening && seconds >= 1 ? (
        <>
          <span className="visually-hidden" role="status">
            {label}
          </span>
          <span className="dictation-voice" aria-hidden="true">
            {Array.from({ length: BARS }, (_, i) => (
              <i key={i} style={{ height: `${3 + 19 * (levels[levels.length - BARS + i] ?? 0)}px` }} />
            ))}
          </span>
          <span className="dictation-time">{clock(seconds)}</span>
        </>
      ) : (
        <span className="dictation-label" role="status">
          {label}
        </span>
      )}
      {/* Mounted from the start so that it takes the focus: Enter or Space ends the dictation. */}
      <button
        type="button"
        className="dictation-finish"
        autoFocus
        aria-disabled={!listening}
        onClick={end}
        data-testid="dictation-finish"
      >
        {t("dictation.finish")}
      </button>
    </div>
  );
}

/** Above the field. */
export function DictationNotice() {
  const { phase, size, progress, error, nothing, ready } = useDictation();
  const { install, cancelInstall, cancel } = useDictation.getState();
  const locale = getLocale();

  useEffect(() => {
    let off: (() => void) | undefined;
    let gone = false;
    void connectDictationEvents().then((f) => {
      if (gone) f();
      else off = f;
    });
    return () => {
      gone = true;
      off?.();
      // The panel closes: the microphone too.
      useDictation.getState().cancel();
    };
  }, []);

  const problem = error ?? (nothing ? t("dictation.nothing") : null);
  if (phase === "installing") {
    return (
      <div className="dictation-notice" data-testid="dictation-installing">
        <p>{t("dictation.installing")}</p>
        <progress aria-label={t("dictation.installing")} value={progress ? progress.done / progress.total : undefined} max={1} />
        <div className="dictation-actions">
          <span className="chat-note">
            {progress && `${formatDecimalSize(progress.done, locale)} / ${formatDecimalSize(progress.total, locale)}`}
          </span>
          <button type="button" className="btn" onClick={() => void cancelInstall()}>
            {t("dictation.stopInstall")}
          </button>
        </div>
      </div>
    );
  }
  if (phase === "offer") {
    return (
      <div className="dictation-notice" data-testid="dictation-offer">
        {problem && <p role="alert">{problem}</p>}
        <p>{t("dictation.offer", { size: formatDecimalSize(size, locale) })}</p>
        <div className="dictation-actions">
          <button type="button" className="btn btn-primary" onClick={() => void install()} data-testid="dictation-install">
            {t("dictation.install")}
          </button>
          <button type="button" className="btn" onClick={cancel}>
            {t("dictation.later")}
          </button>
        </div>
        <p className="chat-note">{t("dictation.credit")}</p>
      </div>
    );
  }
  const message = problem ?? (ready ? t("dictation.ready") : null);
  if (phase !== "idle" || !message) return null;
  return (
    <div className="dictation-notice dictation-message" role={problem ? "alert" : "status"}>
      <p>{message}</p>
      <button type="button" className="chat-tool" onClick={cancel} aria-label={t("dictation.dismiss")} title={t("dictation.dismiss")}>
        <CloseIcon />
      </button>
    </div>
  );
}
