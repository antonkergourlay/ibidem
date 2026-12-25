// Dialog of the update check (spec: docs/superpowers/specs/2026-12-07-update-check-design.md, 7.2):
// shown by the store when the startup check finds a newer version that was not skipped, never over
// another modal. "See the release" opens the release page; it, "Later", Escape and the close button
// all store the version as skipped, so a version is announced at startup once.

import { t } from "../i18n";
import { useStore } from "../store";
import { Modal } from "./Modal";

export function UpdatePrompt() {
  const prompt = useStore((s) => s.updatePrompt);
  const answer = useStore((s) => s.answerUpdatePrompt);
  if (!prompt) return null;
  return (
    <Modal title={t("update.prompt.title", { version: prompt.version })} onClose={() => void answer("later")} testId="update-prompt">
      <p className="dlg-hint">{t("update.prompt.body", { current: prompt.current })}</p>
      <div className="dlg-actions">
        <button type="button" className="btn" onClick={() => void answer("later")} data-testid="update-later">
          {t("update.prompt.later")}
        </button>
        <button type="button" className="btn btn-primary" onClick={() => void answer("see")} data-autofocus="" data-testid="update-see">
          {t("update.prompt.see")}
        </button>
      </div>
    </Modal>
  );
}
