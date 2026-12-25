// Pieces shared by the dialog of the local model (ModelPrompt), its settings section
// (SemanticSection) and the Meaning button of the search bar: the download progress and the failure
// text.

import { DOWNLOAD_BYTES, FALLBACK_DOWNLOAD_BYTES, type AppError, type ModelStatus } from "../api";
import { getLocale, t, type MessageKey } from "../i18n";
import { errorMessage } from "../lib/errors";
import { formatMegabytes } from "../lib/format";
import "./Model.css";

/**
 * Size of the model as shown to the user ("149 MB"): the usual download, also while the larger
 * download of the original model is offered or running (`fallback_available`: `download_bytes` is
 * then the size of that download, shown by the fallback note and the progress only).
 */
export function modelSize(status: ModelStatus): string {
  return formatMegabytes(status.fallback_available ? DOWNLOAD_BYTES : status.download_bytes, getLocale());
}

export function isModelBusy(status: ModelStatus | null): boolean {
  return status?.state === "downloading" || status?.state === "verifying";
}

/** Progress of a running install in percent (100 while the files are checked). */
export function modelProgressPercent(status: ModelStatus): number {
  if (status.state === "verifying") return 100;
  return status.download_bytes > 0 ? Math.min(100, Math.floor((status.bytes_done / status.download_bytes) * 100)) : 0;
}

/** Progress bar and text of a running install (`downloading` or `verifying`). */
export function ModelProgress({ status }: { status: ModelStatus }) {
  const locale = getLocale();
  const verifying = status.state === "verifying";
  const pct = modelProgressPercent(status);
  return (
    <div className="model-progress" aria-live="polite">
      <div
        className="model-bar"
        role="progressbar"
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={pct}
        aria-label={t("model.progress")}
        data-testid="model-progress"
      >
        <span style={{ width: `${pct}%` }} />
      </div>
      <p className="dlg-hint model-progress-text" data-testid="model-progress-text">
        {verifying
          ? t("model.verifying")
          : t("model.downloading", {
              done: formatMegabytes(status.bytes_done, locale),
              total: formatMegabytes(status.download_bytes, locale),
            })}
      </p>
    </div>
  );
}

/** The failure to show: a refused command first, else the failure of the last install. */
export function modelFailure(status: ModelStatus | null, commandError: AppError | null): AppError | null {
  if (commandError) return commandError;
  return status?.state === "failed" ? status.error : null;
}

/**
 * Main action offered when the model is not installed: `fallback` after a 404 on the usual copy
 * (the original model, after this confirmation), `reinstall` ("Download again") for an unreadable
 * installed model, `retry` after another failure, `install` otherwise.
 */
export type ModelAction = "install" | "retry" | "fallback" | "reinstall";

export function modelAction(status: ModelStatus, failure: AppError | null): ModelAction {
  // after a 404 on the usual copy (even once a fallback download was cancelled), retrying the copy
  // would only fail again
  if (status.fallback_available && (status.state === "failed" || status.state === "not_installed")) return "fallback";
  if (failure?.code === "model_unreadable") return "reinstall";
  return failure ? "retry" : "install";
}

export const MODEL_ACTION_LABEL: Readonly<Record<ModelAction, MessageKey>> = {
  install: "model.prompt.install",
  retry: "model.prompt.retry",
  fallback: "model.fallback.download",
  reinstall: "model.reinstall",
};

/** Runs a `ModelAction` through the store. */
export function runModelAction(
  action: ModelAction,
  store: { installModel(fallback?: boolean): Promise<boolean>; reinstallModel(): Promise<boolean> },
): Promise<boolean> {
  if (action === "fallback") return store.installModel(true);
  if (action === "reinstall") return store.reinstallModel();
  return store.installModel();
}

/** Confirmation text of the fallback download, with its size. */
export function ModelFallbackNote({ status }: { status: ModelStatus }) {
  const locale = getLocale();
  return (
    <p className="dlg-hint" data-testid="model-fallback">
      {t("model.fallback.body", { size: formatMegabytes(FALLBACK_DOWNLOAD_BYTES, locale), model: modelSize(status) })}
    </p>
  );
}

/** A model failure: its coded message alone (it already names what failed), else "The installation failed: …". */
export function ModelError({ error }: { error: AppError }) {
  const coded = error.code?.startsWith("model_") === true;
  return (
    <p className="dlg-error" role="alert" data-testid="model-error" data-code={error.code ?? undefined}>
      {coded ? errorMessage(error) : t("model.failed", { error: errorMessage(error) })}
    </p>
  );
}
