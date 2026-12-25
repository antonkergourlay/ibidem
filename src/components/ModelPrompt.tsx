// Dialog of the optional local model for meaning search (local model, design section 10.1): the
// startup proposal, shown at most once per start by the store (`modelPromptOpen`), also opened by
// the AI search button of the search bar while the model is not installed. It says what the model
// enables (with examples of queries and the subjects they find), the size of the one-time download,
// the network behaviour, and the other AI option (the MCP server, whose agent sends what it reads to
// its model provider), with a link to that section of the Settings. Install starts the download
// (a connection the app opens only because the user clicked) and the dialog then shows its progress with a
// Cancel button; it closes by itself when the model is installed. Not now postpones the proposal by
// 7 days, Never stores `never`, Escape or Close dismisses it for this start only (a running download
// goes on).

import { useEffect, useId, useRef } from "react";
import type { ModelStatus } from "../api";
import { t, type MessageKey } from "../i18n";
import { useStore } from "../store";
import { Modal } from "./Modal";
import {
  MODEL_ACTION_LABEL,
  ModelError,
  ModelFallbackNote,
  ModelProgress,
  isModelBusy,
  modelAction,
  modelFailure,
  modelSize,
  runModelAction,
} from "./ModelBits";

export function ModelPrompt() {
  const open = useStore((s) => s.modelPromptOpen);
  const status = useStore((s) => s.modelStatus);
  if (!open || !status) return null;
  return <ModelPromptDialog status={status} />;
}

function ModelPromptDialog({ status }: { status: ModelStatus }) {
  const answer = useStore((s) => s.answerModelPrompt);
  const installModel = useStore((s) => s.installModel);
  const reinstallModel = useStore((s) => s.reinstallModel);
  const cancel = useStore((s) => s.cancelModelInstall);
  const commandError = useStore((s) => s.modelError);
  const busy = isModelBusy(status);
  const failure = busy ? null : modelFailure(status, commandError);
  const action = modelAction(status, failure);
  const cancelRef = useRef<HTMLButtonElement>(null);
  const installRef = useRef<HTMLButtonElement>(null);

  // the button that had the focus disappears when the download starts or stops
  useEffect(() => {
    if (busy) cancelRef.current?.focus();
    else if (installRef.current && !installRef.current.contains(document.activeElement)) installRef.current.focus();
  }, [busy]);

  return (
    <Modal title={t("model.prompt.title")} onClose={() => void answer("close")} testId="model-prompt" className="model-prompt">
      <div className="model-prompt-text">
        <p data-testid="model-prompt-what">{t("model.prompt.body1")}</p>
        <ModelExamples />
        <p data-testid="model-prompt-size">{t("model.prompt.body2", { size: modelSize(status) })}</p>
        <p data-testid="model-prompt-privacy">{t("model.prompt.body3")}</p>
        <ModelMcpNote />
      </div>
      {busy && (
        <>
          <ModelProgress status={status} />
          <p className="dlg-hint">{t("model.prompt.background")}</p>
        </>
      )}
      {failure && <ModelError error={failure} />}
      {!busy && action === "fallback" && <ModelFallbackNote status={status} />}
      <div className="dlg-actions">
        {busy ? (
          <>
            <button type="button" className="btn" onClick={() => void answer("close")} data-testid="model-close">
              {t("model.prompt.close")}
            </button>
            <button ref={cancelRef} type="button" className="btn" onClick={() => void cancel()} data-testid="model-cancel">
              {t("model.cancel")}
            </button>
          </>
        ) : (
          <>
            <button type="button" className="btn btn-quiet" onClick={() => void answer("never")} data-testid="model-never">
              {t("model.prompt.never")}
            </button>
            <button type="button" className="btn" onClick={() => void answer("later")} data-testid="model-later">
              {t("model.prompt.later")}
            </button>
            <button
              ref={installRef}
              type="button"
              className="btn btn-primary"
              onClick={() => void runModelAction(action, { installModel, reinstallModel })}
              data-autofocus=""
              data-testid="model-install"
              data-action={action}
            >
              {t(MODEL_ACTION_LABEL[action])}
            </button>
          </>
        )}
      </div>
    </Modal>
  );
}

/** The examples of the dialog: a query, then subjects that it finds without containing its words. */
const EXAMPLES: ReadonlyArray<{ query: MessageKey; found: readonly MessageKey[] }> = [
  { query: "model.examples.q1", found: ["model.examples.q1.r1", "model.examples.q1.r2", "model.examples.q1.r3"] },
  { query: "model.examples.q2", found: ["model.examples.q2.r1", "model.examples.q2.r2", "model.examples.q2.r3"] },
  { query: "model.examples.q3", found: ["model.examples.q3.r1", "model.examples.q3.r2"] },
];

/** "You type / it also finds": what a meaning search finds, shown before the size of the download. */
function ModelExamples() {
  const titleId = useId();
  return (
    // focusable: the block scrolls in a short window
    <section className="model-examples" aria-labelledby={titleId} tabIndex={0} data-testid="model-prompt-examples">
      <ModelIllustration />
      <h3 id={titleId} className="model-examples-title">
        {t("model.examples.title")}
      </h3>
      <ul className="model-examples-list">
        {EXAMPLES.map(({ query, found }) => (
          <li key={query} className="model-example" data-testid="model-example">
            <span className="model-example-query" data-testid="model-example-query">
              <SearchGlyph />
              {t(query)}
            </span>
            <svg className="model-example-arrow" width="14" height="10" viewBox="0 0 14 10" aria-hidden="true" focusable="false">
              <path d="M1 5h11M8.5 1.5 12 5l-3.5 3.5" fill="none" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" strokeLinejoin="round" />
            </svg>
            <ul className="model-example-found">
              {found.map((key) => (
                <li key={key} className="model-example-subject" data-testid="model-example-subject">
                  {t(key)}
                </li>
              ))}
            </ul>
          </li>
        ))}
      </ul>
      <p className="model-examples-note" data-testid="model-examples-note">
        {t("model.examples.note")}
      </p>
    </section>
  );
}

function SearchGlyph() {
  return (
    <svg className="model-example-glyph" width="11" height="11" viewBox="0 0 16 16" aria-hidden="true" focusable="false">
      <circle cx="7" cy="7" r="4.5" fill="none" stroke="currentColor" strokeWidth="1.6" />
      <path d="M10.4 10.4 14 14" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" />
    </svg>
  );
}

/** Decorative drawing of the first example: the query linked to the three messages it finds. */
function ModelIllustration() {
  const [first] = EXAMPLES;
  const cardY = [4, 34, 64];
  return (
    <svg
      className="model-illustration"
      width="300"
      height="90"
      viewBox="0 0 300 90"
      aria-hidden="true"
      focusable="false"
      data-testid="model-illustration"
    >
      {cardY.map((y) => (
        <path key={y} className="model-illustration-link" d={`M 118 45 C 128 45, 126 ${y + 11}, 136 ${y + 11}`} />
      ))}
      <rect className="model-illustration-pill" x="1" y="33" width="117" height="24" rx="12" />
      <g className="model-illustration-pill-text" transform="translate(11 39)">
        <circle cx="5" cy="5" r="3.6" fill="none" stroke="currentColor" strokeWidth="1.4" />
        <path d="M7.7 7.7 10.5 10.5" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" />
      </g>
      <text className="model-illustration-query" x="27" y="49">
        {t(first.query)}
      </text>
      {first.found.map((key, i) => (
        <g key={key} transform={`translate(136 ${cardY[i]})`}>
          <rect className="model-illustration-card" x="0.5" y="0.5" width="163" height="21" rx="4" />
          <rect className="model-illustration-dot" x="7" y="8" width="6" height="6" rx="1.5" />
          <text className="model-illustration-subject" x="19" y="15">
            {t(key)}
          </text>
        </g>
      ))}
    </svg>
  );
}

/** Stands for the Settings button inside the translated sentence of `model.prompt.mcp`. */
const SETTINGS_MARK = "\u0000";

/**
 * The other AI option: an external agent through the MCP server, whose model provider receives what
 * it reads. "Settings" closes this dialog and opens the Settings on the MCP section.
 */
function ModelMcpNote() {
  const setSettingsOpen = useStore((s) => s.setSettingsOpen);
  const [before, after = ""] = t("model.prompt.mcp", { settings: SETTINGS_MARK }).split(SETTINGS_MARK);
  return (
    <p className="model-prompt-mcp" data-testid="model-prompt-mcp">
      {before}
      <button type="button" className="model-link" onClick={() => setSettingsOpen(true, "mcp")} data-testid="model-mcp-settings">
        {t("model.prompt.mcpSettings")}
      </button>
      {after}
    </p>
  );
}
