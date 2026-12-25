// "Local model" section of the settings panel (local model, design section 10.2): status of the optional
// model for meaning search, Install (with progress and Cancel) or Remove (inline confirmation),
// the startup proposal preference and the credits. Hidden when the backend cannot tell the status.

import { useEffect, useId, useRef, useState, type KeyboardEvent } from "react";
import type { MailboxInfo, ModelStatus, SemanticInfo } from "../api";
import { getLocale, t } from "../i18n";
import { formatNumber } from "../lib/format";
import { useStore } from "../store";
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

function installedDate(status: ModelStatus, locale: string): string {
  const d = new Date((status.installed_at ?? 0) * 1000);
  try {
    return new Intl.DateTimeFormat(locale, { dateStyle: "long" }).format(d);
  } catch {
    return d.toISOString().slice(0, 10);
  }
}

export function SemanticSection() {
  const status = useStore((s) => s.modelStatus);
  if (!status) return null;
  return <SemanticSettings status={status} />;
}

function SemanticSettings({ status }: { status: ModelStatus }) {
  const installModel = useStore((s) => s.installModel);
  const reinstallModel = useStore((s) => s.reinstallModel);
  const cancel = useStore((s) => s.cancelModelInstall);
  const setPrompt = useStore((s) => s.setModelPrompt);
  const commandError = useStore((s) => s.modelError);
  const ids = useId();
  const busy = isModelBusy(status);
  const failure = busy ? null : modelFailure(status, commandError);
  const installed = status.state === "installed";
  const action = modelAction(status, failure);
  // the Install button keeps its own label; a failure offers the matching action
  const label = action === "install" ? "settings.model.install" : MODEL_ACTION_LABEL[action];

  return (
    <fieldset className="settings-group mcp model" data-testid="model-section">
      <legend className="settings-legend">{t("settings.model")}</legend>
      <p className="dlg-hint">{t("settings.model.intro")}</p>

      <div className="mcp-block">
        {status.state === "installed" && (
          <p className="model-status" data-testid="model-status-line">
            {t("settings.model.installed", { date: installedDate(status, getLocale()), size: modelSize(status) })}
          </p>
        )}
        {(status.state === "not_installed" || status.state === "failed") && (
          <p className="model-status" data-testid="model-status-line">
            {t("settings.model.notInstalled", { size: modelSize(status) })}
          </p>
        )}
        {busy && <ModelProgress status={status} />}
        {failure && <ModelError error={failure} />}
        {!busy && action === "fallback" && <ModelFallbackNote status={status} />}
        <div className="mcp-row">
          {busy && (
            <button type="button" className="btn" onClick={() => void cancel()} data-testid="model-settings-cancel">
              {t("model.cancel")}
            </button>
          )}
          {!busy && !installed && (
            <button
              type="button"
              className="btn btn-primary"
              onClick={() => void runModelAction(action, { installModel, reinstallModel })}
              data-testid="model-settings-install"
              data-action={action}
            >
              {t(label)}
            </button>
          )}
        </div>
        {installed && <Preparation />}
        {installed && <RemoveModel />}
        {status.model_dir && (
          <p className="dlg-hint" data-testid="model-folder">
            {t("settings.model.folder", { path: status.model_dir })}
          </p>
        )}
      </div>

      <div className="mcp-block">
        <label className="settings-option">
          <input
            type="checkbox"
            checked={status.prompt !== "never"}
            onChange={(e) => void setPrompt(e.currentTarget.checked ? "ask" : "never")}
            aria-describedby={`${ids}-credits`}
            data-testid="model-prompt-toggle"
          />
          <span>{t("settings.model.prompt")}</span>
        </label>
        <p id={`${ids}-credits`} className="dlg-hint">
          {t("settings.model.credits")}
        </p>
      </div>
    </fieldset>
  );
}

type PreparedMailbox = MailboxInfo & { semantic: SemanticInfo };

/**
 * Preparation of the mailboxes for meaning search (design section 10.2): how many are ready, then
 * one line per mailbox still queued or running (live counts from `embedding-progress`) or stopped.
 */
function Preparation() {
  const mailboxes = useStore((s) => s.mailboxes);
  const embedding = useStore((s) => s.embedding);
  const tracked = mailboxes.filter((m): m is PreparedMailbox => !!m.semantic);
  if (tracked.length === 0) return null;
  const locale = getLocale();
  const n = (value: number) => formatNumber(value, locale);
  const isReady = (m: PreparedMailbox) => m.semantic.state === "ready" || m.semantic.state === "partial";
  const ready = tracked.filter(isReady).length;
  return (
    <div className="dlg-hint" data-testid="model-preparation">
      <p>{t("settings.model.prepared", { done: n(ready), total: n(tracked.length) })}</p>
      {tracked
        .filter((m) => !isReady(m))
        .map((m) => {
          const live = embedding[m.id];
          const stopped = m.semantic.state === "failed" || m.semantic.state === "cancelled";
          const params = {
            name: m.name,
            done: n(live && !stopped ? live.done : m.semantic.done),
            total: n(live && !stopped ? live.total : m.semantic.total),
          };
          return <p key={m.id}>{t(stopped ? "settings.model.prepareStopped" : "settings.model.preparing", params)}</p>;
        })}
    </div>
  );
}

/** "Remove the model…" and its inline confirmation (the settings panel stays the only modal). */
function RemoveModel() {
  const uninstall = useStore((s) => s.uninstallModel);
  const [confirming, setConfirming] = useState(false);
  const [busy, setBusy] = useState(false);
  const cancelRef = useRef<HTMLButtonElement>(null);
  const ids = useId();

  useEffect(() => {
    if (confirming) cancelRef.current?.focus();
  }, [confirming]);

  // Escape backs out of the confirmation only (the Modal leaves `data-escape-local` areas alone)
  function onConfirmKey(e: KeyboardEvent<HTMLDivElement>) {
    if (e.key !== "Escape") return;
    e.preventDefault();
    e.stopPropagation();
    if (!busy) setConfirming(false);
  }

  async function confirm() {
    setBusy(true);
    await uninstall();
    setBusy(false);
    setConfirming(false);
  }

  if (!confirming) {
    return (
      <div className="mcp-row">
        <button type="button" className="btn" onClick={() => setConfirming(true)} data-testid="model-remove">
          {t("settings.model.remove")}
        </button>
      </div>
    );
  }
  return (
    <div
      className="mcp-confirm"
      role="group"
      aria-labelledby={`${ids}-confirm`}
      data-testid="model-remove-confirm"
      data-escape-local=""
      onKeyDown={onConfirmKey}
    >
      <p id={`${ids}-confirm`} className="mcp-warning">
        {t("settings.model.removeConfirm")}
      </p>
      <div className="dlg-actions">
        <button ref={cancelRef} type="button" className="btn" onClick={() => setConfirming(false)} disabled={busy}>
          {t("dialog.cancel")}
        </button>
        <button type="button" className="btn btn-danger" onClick={() => void confirm()} disabled={busy} data-testid="model-remove-yes">
          {t("settings.model.removeYes")}
        </button>
      </div>
    </div>
  );
}
