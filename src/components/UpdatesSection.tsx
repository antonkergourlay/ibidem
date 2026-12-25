// "Updates" tab of the settings panel (spec: docs/superpowers/specs/2026-12-07-update-check-design.md,
// §7.1): the opt-in startup check, the running version and a manual "Check now" whose result is
// kept in the store for the session. A manual check is allowed whether or not the option is on.

import { useId } from "react";
import { getApi } from "../api";
import { t } from "../i18n";
import { useStore } from "../store";

/** `initial`: the panel opens on this tab at a caller's request, its checkbox focused. */
export function UpdatesSection({ initial = false }: { initial?: boolean }) {
  const check = useStore((s) => s.settings.updates.check);
  const setUpdateCheck = useStore((s) => s.setUpdateCheck);
  const appVersion = useStore((s) => s.appVersion);
  const result = useStore((s) => s.updateCheck);
  const checking = useStore((s) => s.updateChecking);
  const checkForUpdate = useStore((s) => s.checkForUpdate);
  const reportError = useStore((s) => s.reportError);
  const ids = useId();

  async function openRelease(url: string) {
    try {
      await (await getApi()).openExternal(url);
    } catch (e) {
      reportError(e);
    }
  }

  return (
    <fieldset className="settings-group" data-testid="updates-section">
      <legend className="settings-legend">{t("settings.updates.legend")}</legend>
      <label className="settings-option">
        <input
          type="checkbox"
          checked={check}
          onChange={(e) => void setUpdateCheck(e.currentTarget.checked)}
          aria-describedby={`${ids}-hint`}
          data-testid="updates-check"
          data-autofocus={initial ? "" : undefined}
        />
        <span>{t("settings.updates.check")}</span>
      </label>
      <p id={`${ids}-hint`} className="dlg-hint">
        {t("settings.updates.checkHint")}
      </p>
      {appVersion !== null && <p className="updates-version">{t("settings.updates.current", { version: appVersion })}</p>}
      <div className="updates-row">
        <button type="button" className="btn" disabled={checking} onClick={() => void checkForUpdate()} data-testid="updates-check-now">
          {checking ? t("settings.updates.checking") : t("settings.updates.checkNow")}
        </button>
        <span className="updates-status" aria-live="polite" data-testid="updates-status">
          {result === "failed" && t("settings.updates.failed")}
          {result !== null && result !== "failed" && !result.newer && t("settings.updates.upToDate")}
          {result !== null && result !== "failed" && result.newer && (
            <>
              {t("settings.updates.available", { version: result.latest })}{" "}
              <button type="button" className="updates-link" onClick={() => void openRelease(result.url)} data-testid="updates-see">
                {t("settings.updates.see")}
              </button>
            </>
          )}
        </span>
      </div>
    </fieldset>
  );
}
