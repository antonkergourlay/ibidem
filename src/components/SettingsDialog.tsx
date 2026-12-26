// Settings panel, one tab per section: General (interface language, persisted through the API, and
// the reading preferences), AI search (the optional local model for meaning search), MCP server
// (the policy of the local MCP server) and Updates. Opened by the gear button of the top bar or by
// the native menu (`open-settings` event) on the last tab of the session, or by a caller on a tab.

import type { Language } from "../api";
import { systemLang, t, type MessageKey } from "../i18n";
import { useStore } from "../store";
import { useTheme, type ThemeChoice } from "../theme";
import { CloseIcon } from "./Icons";
import { McpSection } from "./McpSection";
import { Modal } from "./Modal";
import { SemanticSection } from "./SemanticSection";
import { SettingsTabs, settingsPanelId, settingsTabId } from "./SettingsTabs";
import { UpdatesSection } from "./UpdatesSection";
import "./SettingsDialog.css";

const LANG_NAME: Record<"en" | "fr", MessageKey> = { en: "settings.lang.en", fr: "settings.lang.fr" };

export function SettingsDialog() {
  const open = useStore((s) => s.settingsOpen);
  if (!open) return null;
  return <SettingsPanel />;
}

function SettingsPanel() {
  const setSettingsOpen = useStore((s) => s.setSettingsOpen);
  const close = () => setSettingsOpen(false);
  const section = useStore((s) => s.settingsSection);
  // opened on a tab by a caller (e.g. the dialog of the local model): that tab's first control
  // takes the focus instead of the tab itself
  const requested = useStore((s) => s.settingsSectionRequested);
  const selectSection = useStore((s) => s.selectSettingsSection);

  return (
    <Modal
      title={t("settings.title")}
      onClose={close}
      testId="settings-dialog"
      className="settings"
      headerExtra={
        <button type="button" className="icon-btn" onClick={close} aria-label={t("settings.close")} title={t("settings.close")}>
          <CloseIcon />
        </button>
      }
    >
      <div className="settings-body">
        <SettingsTabs selected={section} autofocus={!requested} onSelect={selectSection} />
        <div
          role="tabpanel"
          id={settingsPanelId(section)}
          aria-labelledby={settingsTabId(section)}
          className="settings-panel"
          data-testid="settings-panel"
          tabIndex={-1}
        >
          {section === "general" && <GeneralSection focusLanguage={requested} />}
          {section === "ai" && <SemanticSection />}
          {section === "mcp" && <McpSection initial={requested} />}
          {section === "updates" && <UpdatesSection initial={requested} />}
        </div>
      </div>
    </Modal>
  );
}

/** `focusLanguage`: the selected language option takes the first focus of the dialog. */
function GeneralSection({ focusLanguage }: { focusLanguage: boolean }) {
  const language = useStore((s) => s.settings.language);
  const setLanguage = useStore((s) => s.setLanguage);
  const readerVisible = useStore((s) => s.readerVisible);
  const toggleReader = useStore((s) => s.toggleReader);
  const showRemoteImages = useStore((s) => s.showRemoteImages);
  const setShowRemoteImages = useStore((s) => s.setShowRemoteImages);

  const theme = useTheme((s) => s.choice);
  const themes: Array<{ value: ThemeChoice; label: string }> = [
    { value: "system", label: t("settings.theme.system") },
    { value: "light", label: t("settings.theme.light") },
    { value: "dark", label: t("settings.theme.dark") },
  ];
  const options: Array<{ value: Language; label: string }> = [
    { value: "system", label: t("settings.languageSystem", { language: t(LANG_NAME[systemLang()]) }) },
    { value: "en", label: t("settings.lang.en") },
    { value: "fr", label: t("settings.lang.fr") },
  ];

  return (
    <>
      <fieldset className="settings-group" role="radiogroup" aria-labelledby="settings-language" aria-describedby="settings-language-hint">
        <legend id="settings-language" className="settings-legend">
          {t("settings.language")}
        </legend>
        {options.map((o) => (
          <label key={o.value} className="settings-option">
            <input
              type="radio"
              name="settings-language"
              value={o.value}
              checked={language === o.value}
              onChange={() => void setLanguage(o.value)}
              data-autofocus={focusLanguage && language === o.value ? "" : undefined}
            />
            <span lang={o.value === "system" ? undefined : o.value}>{o.label}</span>
          </label>
        ))}
        <p id="settings-language-hint" className="dlg-hint">
          {t("settings.languageHint")}
        </p>
      </fieldset>

      <fieldset className="settings-group" role="radiogroup" aria-labelledby="settings-theme">
        <legend id="settings-theme" className="settings-legend">
          {t("settings.theme")}
        </legend>
        {themes.map((o) => (
          <label key={o.value} className="settings-option">
            <input type="radio" name="settings-theme" value={o.value} checked={theme === o.value} onChange={() => useTheme.getState().choose(o.value)} />
            <span>{o.label}</span>
          </label>
        ))}
      </fieldset>

      <fieldset className="settings-group">
        <legend className="settings-legend">{t("settings.reading")}</legend>
        <label className="settings-option">
          <input type="checkbox" checked={readerVisible} onChange={toggleReader} />
          <span>{t("settings.readerVisible")}</span>
        </label>
        <label className="settings-option">
          <input
            type="checkbox"
            checked={showRemoteImages}
            onChange={(e) => setShowRemoteImages(e.currentTarget.checked)}
            aria-describedby="settings-images-hint"
          />
          <span>{t("settings.remoteImages")}</span>
        </label>
        <p id="settings-images-hint" className="dlg-hint">
          {t("settings.remoteImagesHint")}
        </p>
      </fieldset>
    </>
  );
}
