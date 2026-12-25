// "Open" split button of the toolbar: the main part picks mail files (like Cmd/Ctrl+O), the arrow
// opens a menu that also offers a folder of .eml files.

import { useState } from "react";
import { isMac, t } from "../i18n";
import { useStore } from "../store";
import { ContextMenu, type MenuEntry } from "./ContextMenu";
import { ChevronDownIcon, FileIcon, FolderIcon, FolderOpenIcon } from "./Icons";

export function OpenButton() {
  const pickAndOpen = useStore((s) => s.pickAndOpen);
  const pickFolderAndOpen = useStore((s) => s.pickFolderAndOpen);
  const [menu, setMenu] = useState<{ x: number; y: number } | null>(null);
  const shortcut = isMac() ? "⌘O" : "Ctrl+O";

  const entries: MenuEntry[] = [
    { type: "item", key: "files", label: t("open.files"), icon: <FileIcon />, onSelect: () => void pickAndOpen(), testId: "open-files" },
    {
      type: "item",
      key: "folder",
      label: t("open.folder"),
      icon: <FolderIcon />,
      onSelect: () => void pickFolderAndOpen(),
      testId: "open-folder",
    },
  ];

  return (
    <div className="split-btn">
      <button
        type="button"
        className="btn split-main"
        onClick={() => void pickAndOpen()}
        title={t("toolbar.openTitle", { shortcut })}
        data-testid="open-button"
      >
        <FolderOpenIcon />
        {t("toolbar.open")}
      </button>
      <button
        type="button"
        className="btn split-toggle"
        aria-haspopup="menu"
        aria-expanded={menu !== null}
        aria-label={t("toolbar.openMenu")}
        title={t("toolbar.openMenu")}
        data-testid="open-menu-button"
        onClick={(e) => {
          const r = e.currentTarget.parentElement?.getBoundingClientRect() ?? e.currentTarget.getBoundingClientRect();
          setMenu({ x: r.left, y: r.bottom + 4 });
        }}
      >
        <ChevronDownIcon size={14} />
      </button>
      {menu && (
        <ContextMenu x={menu.x} y={menu.y} label={t("toolbar.openMenu")} entries={entries} onClose={() => setMenu(null)} testId="open-menu" />
      )}
    </div>
  );
}
