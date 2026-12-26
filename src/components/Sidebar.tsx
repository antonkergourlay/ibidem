import { useEffect, useState, type ReactNode } from "react";
import type { IndexingProgress, LabelCount, MailboxInfo, MailboxKind } from "../api";
import { getLocale, t, tn } from "../i18n";
import { formatNumber, formatSize } from "../lib/format";
import { labelColor } from "../lib/colors";
import { isAutomaticLabel, sidebarLabels, splitSidebarLabels, systemLabel, type SystemLabel } from "../lib/labels";
import { indexNeedsRebuild, mailboxLabel, mailboxWarnings, sourceText, sourceTitle, statusText } from "../lib/mailbox";
import { labelTerm, queryHasTerm, selectTerm, sidebarSelectHandlers } from "../lib/query";
import { loadJson, saveJson } from "../lib/storage";
import { useLabelColors } from "../labelColors";
import { useNotebook } from "../notebookStore";
import { joinableArchives, useStore } from "../store";
import {
  ArchiveIcon,
  ChevronDownIcon,
  CompressedFileIcon,
  DraftIcon,
  FolderIcon,
  HelpIcon,
  ImportantIcon,
  InboxIcon,
  KeepIcon,
  MailboxIcon,
  MaildirIcon,
  MboxIcon,
  MoreIcon,
  PeopleIcon,
  PlusIcon,
  SendIcon,
  StarIcon,
  TagIcon,
  WarningIcon,
} from "./Icons";
import { ContextMenu, type MenuEntry } from "./ContextMenu";
import { Modal } from "./Modal";
import { SidebarAnnotations } from "./SidebarAnnotations";
import "./Sidebar.css";

const SYSTEM_ICONS: Partial<Record<SystemLabel, ReactNode>> = {
  inbox: <InboxIcon />,
  starred: <StarIcon />,
  important: <ImportantIcon />,
  sent: <SendIcon />,
  drafts: <DraftIcon />,
};

/**
 * Icon of the mailbox source: an mbox file, a single message (envelope), a folder of messages, a
 * Maildir folder, a zip archive or a compressed (.gz) mbox file.
 */
function KindIcon({ kind }: { kind: MailboxKind }) {
  switch (kind) {
    case "folder":
      return <FolderIcon className="mb-icon" data-icon="folder" />;
    case "maildir":
      return <MaildirIcon className="mb-icon" data-icon="maildir" />;
    case "archive_zip":
      return <ArchiveIcon className="mb-icon" data-icon="archive" />;
    case "gzip":
      return <CompressedFileIcon className="mb-icon" data-icon="compressed" />;
    case "eml":
    case "emlx":
      return <MailboxIcon className="mb-icon" data-icon="envelope" />;
    default:
      return <MboxIcon className="mb-icon" data-icon="mbox" />;
  }
}

function percent(m: MailboxInfo): number {
  const p = m.progress;
  if (!p || p.total_bytes <= 0) return 0;
  return Math.max(0, Math.min(100, Math.round((p.bytes_read / p.total_bytes) * 100)));
}

interface MenuState {
  id: string;
  x: number;
  y: number;
}

function mailboxMenuEntries(mailbox: MailboxInfo): MenuEntry[] {
  const s = useStore.getState();
  const entries: MenuEntry[] = [];
  if (mailbox.status === "indexing" || (mailbox.progress && isRunning(mailbox.progress))) {
    entries.push({ type: "item", key: "cancel", label: t("sidebar.cancel"), onSelect: () => void s.cancelIndexing(mailbox.id) });
  } else if (mailbox.status !== "missing") {
    entries.push({ type: "item", key: "reindex", label: t("sidebar.reindex"), onSelect: () => void s.reindexMailbox(mailbox.id) });
  }
  entries.push({ type: "item", key: "remove", label: t("sidebar.remove"), danger: true, onSelect: () => void s.removeMailbox(mailbox.id) });
  return entries;
}

/** Progress of a (re)indexing still running. */
function isRunning(p: IndexingProgress): boolean {
  return p.phase !== "done" && p.phase !== "cancelled" && p.phase !== "failed";
}

/** "Queued" phase (indexing queue on the backend side). */
function isQueued(p: IndexingProgress | null): boolean {
  return p?.phase === "queued";
}

function ProgressLine({ label, pct }: { label: string; pct: number }) {
  return (
    <span className="mb-progress">
      <span className="mb-progress-text">{label}</span>
      <span className="mb-bar" role="progressbar" aria-valuemin={0} aria-valuemax={100} aria-valuenow={pct} aria-label={label}>
        <span style={{ width: `${pct}%` }} />
      </span>
    </span>
  );
}

/** Where the messages come from; mbox files put together (`joinArchives`) have parts without entry. */
function sourceLine(m: MailboxInfo): string | null {
  return m.archive_parts?.some((p) => p.entry === "") ? t("join.source") : sourceText(m.kind);
}

/** Everything about the mailbox, for its tooltip: a narrow sidebar shows the name alone. */
function fullTitle(m: MailboxInfo): string {
  const count = m.status === "ready" ? tn("sidebar.messages", m.message_count) : null;
  return [mailboxLabel(m), [count, sourceLine(m)].filter(Boolean).join(" · "), sourceTitle(m)].filter(Boolean).join("\n");
}

function MailboxStatusLine({ m }: { m: MailboxInfo }) {
  switch (m.status) {
    case "indexing": {
      if (isQueued(m.progress)) {
        return (
          <span className="mb-meta mb-queued" data-testid="mailbox-queued">
            {t("sidebar.queued")}
          </span>
        );
      }
      const pct = percent(m);
      return <ProgressLine label={t("sidebar.indexing", { percent: pct })} pct={pct} />;
    }
    case "missing":
    case "stale":
    case "error": {
      // `stale`: file changed, or index to rebuild although the file has not changed
      return (
        <span className={`mb-status mb-status-${m.status}`} title={statusText(m) ?? undefined}>
          <WarningIcon size={12} />
          {indexNeedsRebuild(m) ? t("sidebar.status.rebuild") : t(`sidebar.status.${m.status}`)}
        </span>
      );
    }
    default:
      // reindexing an unchanged file: the mailbox stays searchable, progress shown
      if (m.progress && isQueued(m.progress)) {
        return (
          <span className="mb-meta mb-queued" data-testid="mailbox-queued">
            {t("sidebar.queued")}
          </span>
        );
      }
      if (m.progress && isRunning(m.progress)) {
        const pct = percent(m);
        return <ProgressLine label={t("sidebar.reindexing", { percent: pct })} pct={pct} />;
      }
      return (
        <>
          <span className="mb-meta mb-detail" title={formatSize(m.size_bytes, getLocale())}>
            {tn("sidebar.messages", m.message_count)}
          </span>
          {sourceLine(m) !== null && <span className="mb-meta mb-detail mb-source">{sourceLine(m)}</span>}
        </>
      );
  }
}

/** Warning sign after the name of a mailbox whose source has warnings (split Takeout part, v0.8). */
function SourceWarningBadge({ m }: { m: MailboxInfo }) {
  const texts = mailboxWarnings(m);
  if (texts.length === 0) return null;
  return (
    <span className="mb-warning" data-testid="mailbox-warning-badge" title={texts.join("\n")} aria-label={t("sidebar.sourceWarning")} role="img">
      <WarningIcon size={12} />
    </span>
  );
}

/** Button that makes one mailbox out of those opened from zip archives, with its confirmation. */
function JoinArchives() {
  const count = useStore((s) => (s.join || s.mailboxes.some((m) => m.status === "indexing") ? 0 : joinableArchives(s.mailboxes).length));
  const joinArchives = useStore((s) => s.joinArchives);
  const [asking, setAsking] = useState(false);
  if (count < 2) return null;
  const close = () => setAsking(false);
  return (
    <>
      <button type="button" className="btn sb-join" onClick={() => setAsking(true)} data-testid="join-archives">
        {t("join.button", { count })}
      </button>
      {asking && (
        <Modal title={t("join.title")} onClose={close} testId="join-dialog">
          <p>{t("join.body", { count })}</p>
          <p className="dlg-hint">{t("join.note")}</p>
          <div className="dlg-actions">
            <button type="button" className="btn" onClick={close}>
              {t("dialog.cancel")}
            </button>
            <button
              type="button"
              className="btn btn-primary"
              data-autofocus=""
              onClick={() => {
                close();
                void joinArchives();
              }}
              data-testid="join-confirm"
            >
              {t("join.confirm")}
            </button>
          </div>
        </Modal>
      )}
    </>
  );
}

const MORE_LABELS_KEY = "mbox-viewer.moreLabels";

/** Labels of the mailbox: the useful ones, the others behind "More labels" (choice kept). */
function Labels({ labels, activeQuery, onSelect }: { labels: LabelCount[]; activeQuery: string; onSelect(label: string, combine: boolean): void }) {
  const [open, setOpen] = useState(() => loadJson(MORE_LABELS_KEY, false, (v): v is boolean => typeof v === "boolean"));
  const { main, more } = splitSidebarLabels(labels);
  const colors = useLabelColors();
  const isSelected = (l: LabelCount) => queryHasTerm(activeQuery, labelTerm(l.label));
  // a label in use is always on the screen
  const shown = open ? [...main, ...more] : [...main, ...more.filter(isSelected)];
  return (
    <>
      <div className="sb-section-head">
        <h2>{t("sidebar.labels")}</h2>
      </div>
      <ul className="sb-list sb-labels">
        {shown.map((l) => {
          const { label, count } = l;
          const sys = systemLabel(label);
          const selected = isSelected(l);
          const color = labelColor(label, colors);
          return (
            <li key={label}>
              <button
                type="button"
                className={`lb-item${selected ? " is-active" : ""}`}
                aria-pressed={selected}
                data-testid="sidebar-label"
                data-label={label}
                title={t("sidebar.labelFilter", { label })}
                {...sidebarSelectHandlers((combine) => onSelect(label, combine))}
              >
                <span className="lb-icon" aria-hidden="true" style={{ color }}>
                  {(sys && SYSTEM_ICONS[sys]) ?? (sys || isAutomaticLabel(label) ? <TagIcon /> : <span className="dot" style={{ background: color }} />)}
                </span>
                <span className="lb-name">{label}</span>
                <span className="lb-count">{count}</span>
              </button>
            </li>
          );
        })}
        {more.length > 0 && (
          <li>
            <button
              type="button"
              className="lb-item lb-more"
              aria-expanded={open}
              data-testid="more-labels"
              onClick={() => {
                setOpen(!open);
                saveJson(MORE_LABELS_KEY, !open);
              }}
            >
              <span className="lb-icon" aria-hidden="true">
                <ChevronDownIcon />
              </span>
              <span className="lb-name">{open ? t("sidebar.fewerLabels") : t("sidebar.moreLabels")}</span>
            </button>
          </li>
        )}
      </ul>
    </>
  );
}

export function Sidebar() {
  const mailboxes = useStore((s) => s.mailboxes);
  const activeId = useStore((s) => s.activeMailboxId);
  const selectMailbox = useStore((s) => s.selectMailbox);
  const pickAndOpen = useStore((s) => s.pickAndOpen);
  const activeQuery = useStore((s) => s.activeQuery);
  const runSearch = useStore((s) => s.runSearch);
  const addHistory = useStore((s) => s.addHistory);
  const setHelpOpen = useStore((s) => s.setHelpOpen);
  const peopleOpen = useStore((s) => s.peopleOpen);
  const openPeople = useStore((s) => s.openPeople);
  const closePeople = useStore((s) => s.closePeople);
  const peopleCount = useStore((s) => (s.activeMailboxId !== null ? s.peopleCounts[s.activeMailboxId] : undefined));
  const notebookOpen = useStore((s) => s.notebookOpen);
  const openNotebook = useStore((s) => s.openNotebook);
  const closeNotebook = useStore((s) => s.closeNotebook);
  const noteCount = useNotebook((s) => s.notes?.length ?? 0);
  const [menu, setMenu] = useState<MenuState | null>(null);
  useEffect(() => void useNotebook.getState().load(), []);

  const active = mailboxes.find((m) => m.id === activeId) ?? null;
  const labels = active?.status === "ready" ? sidebarLabels(active.labels) : [];
  const menuMailbox = menu ? mailboxes.find((m) => m.id === menu.id) : undefined;

  const openMenu = (id: string, x: number, y: number) => setMenu({ id, x, y });

  const applyLabel = (label: string, combine: boolean) => {
    const q = selectTerm(activeQuery, labelTerm(label), combine);
    addHistory(q);
    void runSearch(q);
  };

  return (
    <nav className="sidebar" aria-label={t("sidebar.mailboxes")}>
      <div className="sb-section-head">
        <h2>{t("sidebar.mailboxes")}</h2>
        <button
          type="button"
          className="icon-btn"
          onClick={() => void pickAndOpen()}
          aria-label={t("sidebar.add")}
          title={t("sidebar.add")}
        >
          <PlusIcon />
        </button>
      </div>
      <ul className="sb-list sb-mailboxes">
        {mailboxes.map((m) => (
          <li key={m.id} className={`mb-item${m.id === activeId ? " is-active" : ""}`}>
            <button
              type="button"
              className="mb-main"
              data-testid="sidebar-mailbox"
              data-status={m.status}
              data-kind={m.kind}
              aria-current={m.id === activeId ? "true" : undefined}
              title={sourceTitle(m)}
              onClick={() => {
                if (m.id === activeId) {
                  if (activeQuery) void runSearch("");
                  else if (peopleOpen) closePeople();
                  else if (notebookOpen) closeNotebook();
                } else selectMailbox(m.id);
              }}
              onContextMenu={(e) => {
                e.preventDefault();
                openMenu(m.id, e.clientX, e.clientY);
              }}
            >
              <KindIcon kind={m.kind} />
              <span className="mb-text">
                <span className="mb-title" title={fullTitle(m)}>
                  <span className="mb-name">{mailboxLabel(m)}</span>
                  <SourceWarningBadge m={m} />
                </span>
                <MailboxStatusLine m={m} />
              </span>
            </button>
            <button
              type="button"
              className="icon-btn mb-more"
              aria-label={t("sidebar.actions", { name: mailboxLabel(m) })}
              title={t("sidebar.actions", { name: mailboxLabel(m) })}
              aria-haspopup="menu"
              aria-expanded={menu?.id === m.id}
              onClick={(e) => {
                const r = e.currentTarget.getBoundingClientRect();
                openMenu(m.id, r.left, r.bottom + 4);
              }}
            >
              <MoreIcon />
            </button>
          </li>
        ))}
      </ul>
      <JoinArchives />

      {labels.length > 0 && <Labels labels={labels} activeQuery={activeQuery} onSelect={applyLabel} />}

      <ul className="sb-list sb-people">
        {active?.status === "ready" && (
          <li>
            <button
              type="button"
              className={`lb-item${peopleOpen ? " is-active" : ""}`}
              aria-pressed={peopleOpen}
              data-testid="sidebar-people"
              onClick={() => (peopleOpen ? closePeople() : openPeople())}
            >
              <span className="lb-icon" aria-hidden="true" style={{ color: "var(--c-pink)" }}>
                <PeopleIcon />
              </span>
              <span className="lb-name">{t("sidebar.people")}</span>
              {peopleCount !== undefined && <span className="lb-count">{formatNumber(peopleCount, getLocale())}</span>}
            </button>
          </li>
        )}
        <li>
          <button
            type="button"
            className={`lb-item${notebookOpen ? " is-active" : ""}`}
            aria-pressed={notebookOpen}
            data-testid="sidebar-notebook"
            onClick={() => (notebookOpen ? closeNotebook() : openNotebook())}
          >
            <span className="lb-icon" aria-hidden="true" style={{ color: "var(--c-orange)" }}>
              <KeepIcon />
            </span>
            <span className="lb-name">{t("notebook.title")}</span>
            {noteCount > 0 && <span className="lb-count">{formatNumber(noteCount, getLocale())}</span>}
          </button>
        </li>
      </ul>

      {active?.status === "ready" && <SidebarAnnotations />}

      <div className="sb-foot">
        <button type="button" className="sb-help" onClick={() => setHelpOpen(true)} data-testid="help-button">
          <HelpIcon />
          <span>{t("sidebar.help")}</span>
        </button>
      </div>

      {menu && menuMailbox && (
        <ContextMenu
          x={menu.x}
          y={menu.y}
          label={t("sidebar.actions", { name: mailboxLabel(menuMailbox) })}
          entries={mailboxMenuEntries(menuMailbox)}
          onClose={() => setMenu(null)}
          testId="mailbox-menu"
        />
      )}
    </nav>
  );
}
