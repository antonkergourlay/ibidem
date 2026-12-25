// Tab list of the settings panel, one tab per section. Roving tabindex: only the selected tab is a
// Tab stop; the arrow keys (wrapping), Home and End select and focus a tab (selection follows focus).

import { useRef, type KeyboardEvent } from "react";
import { t, type MessageKey } from "../i18n";
import type { SettingsSection } from "../store";

// No "updates" tab in this fork: the check reads the releases of the original project, which have
// no chat. The code stays for the day this fork publishes its own releases.
const TABS: ReadonlyArray<{ key: SettingsSection; label: MessageKey }> = [
  { key: "general", label: "settings.tab.general" },
  { key: "ai", label: "settings.tab.ai" },
  { key: "mcp", label: "settings.tab.mcp" },
];

export const settingsTabId = (key: SettingsSection) => `settings-tab-${key}`;
export const settingsPanelId = (key: SettingsSection) => `settings-panel-${key}`;

/** `autofocus`: the selected tab takes the first focus of the dialog. */
export function SettingsTabs({
  selected,
  autofocus,
  onSelect,
}: {
  selected: SettingsSection;
  autofocus: boolean;
  onSelect(key: SettingsSection): void;
}) {
  const refs = useRef(new Map<SettingsSection, HTMLButtonElement>());

  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    const index = TABS.findIndex((tab) => tab.key === selected);
    const last = TABS.length - 1;
    let next: number;
    if (e.key === "ArrowDown" || e.key === "ArrowRight") next = index === last ? 0 : index + 1;
    else if (e.key === "ArrowUp" || e.key === "ArrowLeft") next = index === 0 ? last : index - 1;
    else if (e.key === "Home") next = 0;
    else if (e.key === "End") next = last;
    else return;
    e.preventDefault();
    const key = TABS[next]?.key;
    if (!key) return;
    onSelect(key);
    refs.current.get(key)?.focus();
  };

  return (
    <div role="tablist" aria-label={t("settings.title")} aria-orientation="vertical" className="settings-tabs" onKeyDown={onKeyDown}>
      {TABS.map(({ key, label }) => {
        const isSelected = key === selected;
        return (
          <button
            key={key}
            ref={(el) => {
              if (el) refs.current.set(key, el);
              else refs.current.delete(key);
            }}
            type="button"
            role="tab"
            id={settingsTabId(key)}
            className="settings-tab"
            aria-selected={isSelected}
            aria-controls={settingsPanelId(key)}
            data-testid={`settings-tab-${key}`}
            tabIndex={isSelected ? 0 : -1}
            data-autofocus={autofocus && isSelected ? "" : undefined}
            onClick={() => onSelect(key)}
          >
            {t(label)}
          </button>
        );
      })}
    </div>
  );
}
