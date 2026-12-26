import type { MailboxInfo, MailboxKind, StatusReason } from "../api/types";
import { t, tn } from "../i18n";
import { warningMessage } from "./errors";

type WithReason = Pick<MailboxInfo, "status" | "status_reason" | "status_message">;

/** Index unusable although the file has not changed: rebuilt without waiting for a click. */
const AUTO_REBUILD: ReadonlySet<StatusReason> = new Set(["old_format", "incomplete"]);
/** Index to rebuild although the file has not changed (badge "Index needs rebuilding"). */
const REBUILD: ReadonlySet<StatusReason> = new Set(["old_format", "incomplete", "unreadable_index"]);

/**
 * Translated explanation of the mailbox status, read from `status_reason` only (`stale.<reason>`
 * keys, codes of docs/messages.md); the English `status_message` when there is no reason, null when
 * there is neither.
 */
export function statusText(m: Pick<MailboxInfo, "status_reason" | "status_message">): string | null {
  if (m.status_reason) return t(`stale.${m.status_reason}`);
  return m.status_message;
}

/** A `stale` index to rebuild although the file itself has not changed. */
export function indexNeedsRebuild(m: WithReason): boolean {
  return m.status === "stale" && m.status_reason !== null && REBUILD.has(m.status_reason);
}

/**
 * Index to rebuild without waiting for a click: built by an earlier version (format changed) or
 * interrupted indexing (app quit, cancellation). The file itself has not changed.
 */
export function needsAutoRebuild(m: WithReason): boolean {
  return m.status === "stale" && m.status_reason !== null && AUTO_REBUILD.has(m.status_reason);
}

/**
 * Name shown for a mailbox: a selection of message files carries its number of files, so that it
 * is not confused with the whole folder, which has the same name.
 */
export function mailboxLabel(m: Pick<MailboxInfo, "name" | "selected_files">): string {
  return m.selected_files != null ? tn("sidebar.selection", m.selected_files, { name: m.name }) : m.name;
}

/** Kinds whose messages were imported or extracted from another source, named under the counters. */
type SourceTextKind = "folder" | "maildir" | "archive_zip" | "gzip";
const SOURCE_TEXT_KINDS: ReadonlySet<MailboxKind> = new Set<SourceTextKind>(["folder", "maildir", "archive_zip", "gzip"]);

function hasSourceText(kind: MailboxKind): kind is SourceTextKind {
  return SOURCE_TEXT_KINDS.has(kind);
}

/**
 * Tooltip of a mailbox: the path of an mbox file, or where its messages were imported or
 * extracted from, naming the kind of the source (v0.8: Maildir folder, zip archive, .gz file). An
 * archive mailbox names its entry, or the number of parts of a joined split export, so that the
 * mailboxes of one archive are told apart.
 */
export function sourceTitle(m: Pick<MailboxInfo, "kind" | "path"> & Partial<Pick<MailboxInfo, "archive_parts">>): string {
  const parts = m.archive_parts ?? [];
  const first = parts[0];
  switch (m.kind) {
    case "mbox":
      return m.path;
    case "archive_zip":
      if (!first) return t("sidebar.kindTitle.archive_zip", { path: m.path });
      return parts.length > 1
        ? parts.some((p) => p.entry === "")
          ? parts.map((p) => (p.entry ? `${p.path}: ${p.entry}` : p.path)).join("\n")
          : t("sidebar.kindTitle.archiveJoined", { count: parts.length, entry: first.entry, path: first.path })
        : t("sidebar.kindTitle.archiveEntry", { entry: first.entry, path: first.path });
    case "maildir":
    case "gzip":
      return t(`sidebar.kindTitle.${m.kind}`, { path: m.path });
    default:
      return t("sidebar.importedFrom", { path: m.path });
  }
}

/** Line under the counters of a ready mailbox naming its source kind; null for an mbox file or a message. */
export function sourceText(kind: MailboxKind): string | null {
  return hasSourceText(kind) ? t(`sidebar.source.${kind}`) : null;
}

/**
 * Translated warnings about the source of a mailbox (`MailboxInfo.warnings`, v0.8). A zip or .gz
 * file cut by the download opens with what could be read of it: errors there mean that mail is
 * probably missing, and nothing else on the screen says so.
 */
export function mailboxWarnings(m: Pick<MailboxInfo, "warnings"> & Partial<Pick<MailboxInfo, "kind" | "status" | "error_count">>): string[] {
  const texts = m.warnings.map(warningMessage);
  const compressed = m.kind === "archive_zip" || m.kind === "gzip";
  if (compressed && m.status === "ready" && (m.error_count ?? 0) > 0) texts.push(t("mailbox.damagedArchive"));
  return texts;
}
