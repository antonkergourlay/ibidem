// "Folders" and "Tags" sections of the sidebar: in-place creation of a tag and renaming, folder
// creation in the name dialog (static or dynamic), context menu, drop targets for dragging
// messages.

import { useEffect, useRef, useState, type FocusEvent, type FormEvent, type MouseEvent } from "react";
import type { ExportFormat, FolderInfo, TagInfo } from "../api";
import { dropTargetProps, useDnd } from "../dnd";
import { getLocale, t } from "../i18n";
import { folderTerm, nextTagColor, sortByName, tagColor, tagTerm } from "../lib/annotations";
import { errorMessage } from "../lib/errors";
import { isDynamic } from "../lib/folders";
import { queryHasTerm, selectTerm, sidebarSelectHandlers } from "../lib/query";
import { useStore } from "../store";
import { ColorGrid, colorName } from "./ColorGrid";
import { ContextMenu, type MenuEntry } from "./ContextMenu";
import { DynamicFolderIcon, FolderIcon, MoreIcon, PlusIcon, RefreshIcon, WarningIcon } from "./Icons";
import "./Annotations.css";

type Kind = "folder" | "tag";

interface InlineFormProps {
  kind: Kind;
  initialName?: string;
  initialColor?: number;
  /** Creation: shows the color grid for a tag. */
  withColor: boolean;
  onSubmit(name: string, color: number): Promise<void>;
  onCancel(): void;
}

/** In-place name input (creation or renaming). Enter confirms, Esc cancels. */
function InlineNameForm({ kind, initialName = "", initialColor = 0, withColor, onSubmit, onCancel }: InlineFormProps) {
  const [name, setName] = useState(initialName);
  const [color, setColor] = useState(initialColor);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const label = kind === "folder" ? t("sidebar.folderName") : t("sidebar.tagName");
  const formRef = useRef<HTMLFormElement>(null);
  useEffect(() => {
    formRef.current?.scrollIntoView({ block: "nearest" });
  }, []);

  const submit = async (e?: FormEvent) => {
    e?.preventDefault();
    if (busy) return;
    if (!name.trim() || name.trim() === initialName) {
      onCancel();
      return;
    }
    setBusy(true);
    try {
      await onSubmit(name, color);
    } catch (err) {
      setError(errorMessage(err));
      setBusy(false);
    }
  };

  const onBlur = (e: FocusEvent<HTMLFormElement>) => {
    if (e.relatedTarget instanceof Node && e.currentTarget.contains(e.relatedTarget)) return;
    // renaming: the input is confirmed when leaving the field; empty creation: abandoned
    if (initialName) void submit();
    else if (!name.trim()) onCancel();
  };

  return (
    <form
      ref={formRef}
      className="an-form"
      onSubmit={(e) => void submit(e)}
      onBlur={onBlur}
      onKeyDown={(e) => {
        e.stopPropagation();
        if (e.key === "Escape") {
          e.preventDefault();
          onCancel();
        }
      }}
      data-testid={`${kind}-form`}
    >
      <input
        className="an-input"
        type="text"
        value={name}
        autoFocus
        maxLength={60}
        placeholder={label}
        aria-label={label}
        aria-invalid={error ? true : undefined}
        autoComplete="off"
        spellCheck={false}
        onFocus={(e) => e.currentTarget.select()}
        onChange={(e) => {
          setName(e.target.value);
          setError(null);
        }}
        data-testid={`${kind}-name-input`}
      />
      {withColor && <ColorGrid value={color} onChange={setColor} label={t("dialog.color")} />}
      {error && (
        <p className="an-error" role="alert">
          {error}
        </p>
      )}
    </form>
  );
}

interface MenuState {
  kind: Kind;
  id: string;
  x: number;
  y: number;
}

/** `refused`: a dynamic folder, whose messages cannot be dropped by hand. */
function useDropState(kind: Kind, id: string, refused = false) {
  return useDnd((s) => {
    if (!s.drag) return "";
    const over = s.drag.over?.kind === kind && s.drag.over.id === id;
    if (refused) return over ? " is-drop-refused" : "";
    return over ? " is-drop-target" : " is-drop-candidate";
  });
}

/** Tooltip of the warning icon of a dynamic folder: failed refresh, or stale content not refreshed yet. */
function folderWarning(folder: FolderInfo, syncing: boolean): string | null {
  if (!isDynamic(folder)) return null;
  if (folder.refresh_error) return t("sidebar.folderRefreshFailed", { message: errorMessage({ kind: "other", ...folder.refresh_error }) });
  if (folder.stale && !syncing) return t("sidebar.folderStale");
  return null;
}

function FolderRow({ folder, selected, menuOpen, onMenu, onSelect }: { folder: FolderInfo; selected: boolean; menuOpen: boolean; onMenu(e: MouseEvent, anchor?: boolean): void; onSelect(combine: boolean): void }) {
  const dynamic = isDynamic(folder);
  const drop = useDropState("folder", folder.id, dynamic);
  const refreshing = useStore((s) => s.refreshingFolderIds.includes(folder.id));
  const syncing = useStore((s) => s.foldersSyncing);
  const warning = folderWarning(folder, syncing || refreshing);
  const filterTitle = t("sidebar.folderFilter", { name: folder.name });
  return (
    <li className={`an-row${drop}`} {...dropTargetProps({ kind: "folder", id: folder.id })}>
      <button
        type="button"
        className={`an-item${selected ? " is-active" : ""}`}
        aria-pressed={selected}
        title={dynamic ? `${filterTitle}\n${t("sidebar.dynamicFolder", { query: folder.query ?? "" })}` : filterTitle}
        data-testid="sidebar-folder"
        data-name={folder.name}
        data-kind={dynamic ? "dynamic" : "static"}
        {...sidebarSelectHandlers(onSelect)}
        onContextMenu={(e) => onMenu(e)}
      >
        <span className="an-icon" aria-hidden="true">
          {dynamic ? <DynamicFolderIcon /> : <FolderIcon />}
        </span>
        <span className="an-name">{folder.name}</span>
        {warning && (
          <span className="an-warn" title={warning} data-testid="folder-warning">
            <WarningIcon size={13} />
            <span className="visually-hidden">{warning}</span>
          </span>
        )}
        <span className="an-count" data-testid="folder-count">
          {folder.count}
        </span>
      </button>
      {dynamic && (
        <button
          type="button"
          className={`icon-btn an-refresh${refreshing ? " is-busy" : ""}`}
          aria-label={t("sidebar.refreshFolder", { name: folder.name })}
          title={t("sidebar.refreshFolder", { name: folder.name })}
          aria-busy={refreshing}
          disabled={refreshing}
          data-testid="folder-refresh"
          onClick={() => {
            const s = useStore.getState();
            void s.guard(s.refreshFolder(folder.id));
          }}
        >
          <RefreshIcon size={14} />
        </button>
      )}
      <button
        type="button"
        className="icon-btn an-more"
        aria-label={t("sidebar.folderActions", { name: folder.name })}
        title={t("sidebar.folderActions", { name: folder.name })}
        aria-haspopup="menu"
        aria-expanded={menuOpen}
        onClick={(e) => onMenu(e, true)}
      >
        <MoreIcon />
      </button>
    </li>
  );
}

function TagRow({ tag, selected, menuOpen, onMenu, onSelect }: { tag: TagInfo; selected: boolean; menuOpen: boolean; onMenu(e: MouseEvent, anchor?: boolean): void; onSelect(combine: boolean): void }) {
  const drop = useDropState("tag", tag.id);
  return (
    <li className={`an-row${drop}`} {...dropTargetProps({ kind: "tag", id: tag.id })}>
      <button
        type="button"
        className={`an-item${selected ? " is-active" : ""}`}
        aria-pressed={selected}
        title={t("sidebar.tagFilter", { name: tag.name })}
        data-testid="sidebar-tag"
        data-name={tag.name}
        {...sidebarSelectHandlers(onSelect)}
        onContextMenu={(e) => onMenu(e)}
      >
        <span className="an-icon" aria-hidden="true">
          <span className="an-dot" style={{ background: tagColor(tag.color).bg }} />
        </span>
        <span className="an-name">{tag.name}</span>
        <span className="an-count">{tag.count}</span>
      </button>
      <button
        type="button"
        className="icon-btn an-more"
        aria-label={t("sidebar.tagActions", { name: tag.name })}
        title={t("sidebar.tagActions", { name: tag.name })}
        aria-haspopup="menu"
        aria-expanded={menuOpen}
        onClick={(e) => onMenu(e, true)}
      >
        <MoreIcon />
      </button>
    </li>
  );
}

export function SidebarAnnotations() {
  const annotations = useStore((s) => s.annotations);
  const activeQuery = useStore((s) => s.activeQuery);
  const runSearch = useStore((s) => s.runSearch);
  const addHistory = useStore((s) => s.addHistory);
  const [creating, setCreating] = useState(false);
  const [editing, setEditing] = useState<{ kind: Kind; id: string } | null>(null);
  const [menu, setMenu] = useState<MenuState | null>(null);

  if (!annotations) return null;
  const locale = getLocale();
  const folders = sortByName(annotations.folders, locale);
  const tags = sortByName(annotations.tags, locale);

  const open = (q: string) => {
    addHistory(q);
    void runSearch(q);
  };
  const select = (term: string, combine: boolean) => open(selectTerm(activeQuery, term, combine));

  const openMenu = (kind: Kind, id: string) => (e: MouseEvent, anchor = false) => {
    e.preventDefault();
    if (anchor) {
      const r = e.currentTarget.getBoundingClientRect();
      setMenu({ kind, id, x: r.left, y: r.bottom + 4 });
    } else setMenu({ kind, id, x: e.clientX, y: e.clientY });
  };

  const guard = useStore.getState().guard;
  const menuEntries = (): MenuEntry[] => {
    if (!menu) return [];
    const s = useStore.getState();
    if (menu.kind === "folder") {
      const folder = annotations.folders.find((f) => f.id === menu.id);
      if (!folder) return [];
      const entries: MenuEntry[] = [];
      if (isDynamic(folder)) {
        entries.push(
          { type: "item", key: "refresh", label: t("menu.refresh"), onSelect: () => void guard(s.refreshFolder(folder.id)), testId: "menu-refresh" },
          { type: "item", key: "edit-query", label: t("menu.editQuery"), onSelect: () => s.openDialog({ kind: "edit-query", folderId: folder.id }), testId: "menu-edit-query" },
        );
      }
      entries.push({ type: "item", key: "rename", label: t("menu.rename"), onSelect: () => setEditing({ kind: "folder", id: folder.id }), testId: "menu-rename" });
      if (folder.query !== null && !isDynamic(folder)) {
        const q = folder.query;
        entries.push({ type: "item", key: "rerun", label: t("menu.rerun"), onSelect: () => open(q), testId: "menu-rerun" });
      }
      const exportAs = (format: ExportFormat) => () => void s.exportMessages({ folder_id: folder.id }, format, folder.name);
      const noExport = folder.count === 0 || s.exporting;
      entries.push(
        { type: "separator", key: "sep-export" },
        { type: "item", key: "export-mbox", label: t("menu.exportMbox"), disabled: noExport, onSelect: exportAs("mbox"), testId: "menu-folder-export-mbox" },
        { type: "item", key: "export-eml-zip", label: t("menu.exportEmlZip"), disabled: noExport, onSelect: exportAs("eml_zip"), testId: "menu-folder-export-eml-zip" },
        { type: "separator", key: "sep" },
        {
          type: "item",
          key: "delete",
          label: t("menu.delete"),
          danger: true,
          onSelect: () => s.openDialog({ kind: "confirm-delete", target: "folder", id: folder.id }),
          testId: "menu-delete",
        },
      );
      return entries;
    }
    const tag = annotations.tags.find((x) => x.id === menu.id);
    if (!tag) return [];
    return [
      { type: "item", key: "rename", label: t("menu.rename"), onSelect: () => setEditing({ kind: "tag", id: tag.id }), testId: "menu-rename" },
      {
        type: "submenu",
        key: "color",
        label: t("menu.color"),
        testId: "menu-color",
        entries: Array.from({ length: 16 }, (_, i) => ({
          type: "item" as const,
          key: `c${i}`,
          label: colorName(i),
          swatch: tagColor(i).bg,
          checked: tag.color === i,
          onSelect: () => void guard(s.updateTag(tag.id, { color: i })),
          testId: `menu-color-${i}`,
        })),
      },
      { type: "separator", key: "sep" },
      {
        type: "item",
        key: "delete",
        label: t("menu.delete"),
        danger: true,
        onSelect: () => s.openDialog({ kind: "confirm-delete", target: "tag", id: tag.id }),
        testId: "menu-delete",
      },
    ];
  };

  const menuItem = menu
    ? menu.kind === "folder"
      ? annotations.folders.find((f) => f.id === menu.id)
      : annotations.tags.find((x) => x.id === menu.id)
    : undefined;

  return (
    <>
      <section className="sb-annots" data-testid="sidebar-folders" aria-labelledby="sb-folders-title">
        <div className="sb-section-head">
          <h2 id="sb-folders-title">{t("sidebar.folders")}</h2>
          <button
            type="button"
            className="icon-btn"
            onClick={() => useStore.getState().openDialog({ kind: "new-folder", ids: [], query: null, fromSearch: false, name: "" })}
            aria-label={t("sidebar.newFolder")}
            title={t("sidebar.newFolder")}
            data-testid="new-folder"
          >
            <PlusIcon />
          </button>
        </div>
        <ul className="sb-list an-list">
          {folders.map((folder) =>
            editing?.kind === "folder" && editing.id === folder.id ? (
              <li key={folder.id} className="an-editing">
                <InlineNameForm
                  kind="folder"
                  initialName={folder.name}
                  withColor={false}
                  onCancel={() => setEditing(null)}
                  onSubmit={async (name) => {
                    await useStore.getState().renameFolder(folder.id, name);
                    setEditing(null);
                  }}
                />
              </li>
            ) : (
              <FolderRow
                key={folder.id}
                folder={folder}
                selected={queryHasTerm(activeQuery, folderTerm(folder.name))}
                menuOpen={menu?.kind === "folder" && menu.id === folder.id}
                onSelect={(combine) => select(folderTerm(folder.name), combine)}
                onMenu={openMenu("folder", folder.id)}
              />
            ),
          )}
          {folders.length === 0 && <li className="an-empty">{t("sidebar.noFolders")}</li>}
        </ul>
      </section>

      <section className="sb-annots" data-testid="sidebar-tags" aria-labelledby="sb-tags-title">
        <div className="sb-section-head">
          <h2 id="sb-tags-title">{t("sidebar.tags")}</h2>
          <button
            type="button"
            className="icon-btn"
            onClick={() => setCreating(true)}
            aria-label={t("sidebar.newTag")}
            title={t("sidebar.newTag")}
            data-testid="new-tag"
          >
            <PlusIcon />
          </button>
        </div>
        <ul className="sb-list an-list">
          {creating && (
            <li className="an-editing">
              <InlineNameForm
                kind="tag"
                withColor
                initialColor={nextTagColor(annotations)}
                onCancel={() => setCreating(false)}
                onSubmit={async (name, color) => {
                  await useStore.getState().createTag(name, color);
                  setCreating(false);
                }}
              />
            </li>
          )}
          {tags.map((tag) =>
            editing?.kind === "tag" && editing.id === tag.id ? (
              <li key={tag.id} className="an-editing">
                <InlineNameForm
                  kind="tag"
                  initialName={tag.name}
                  withColor={false}
                  onCancel={() => setEditing(null)}
                  onSubmit={async (name) => {
                    await useStore.getState().updateTag(tag.id, { name });
                    setEditing(null);
                  }}
                />
              </li>
            ) : (
              <TagRow
                key={tag.id}
                tag={tag}
                selected={queryHasTerm(activeQuery, tagTerm(tag.name))}
                menuOpen={menu?.kind === "tag" && menu.id === tag.id}
                onSelect={(combine) => select(tagTerm(tag.name), combine)}
                onMenu={openMenu("tag", tag.id)}
              />
            ),
          )}
          {tags.length === 0 && !creating && <li className="an-empty">{t("sidebar.noTags")}</li>}
        </ul>
      </section>

      {menu && menuItem && (
        <ContextMenu
          x={menu.x}
          y={menu.y}
          label={t(menu.kind === "folder" ? "sidebar.folderActions" : "sidebar.tagActions", { name: menuItem.name })}
          entries={menuEntries()}
          onClose={() => setMenu(null)}
        />
      )}
    </>
  );
}
