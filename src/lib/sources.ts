// Mail sources the app opens: mbox files, single messages (.eml, Apple Mail .emlx), folders of
// messages and Maildir folders (v0.5, v0.8), compressed mbox files (.mbox.gz) and zip archives such
// as a Gmail Takeout export (v0.8). The backend decides what a path is; the frontend only groups the
// message files opened together so that they become one mailbox (`open_messages`), and the zip
// archives opened together so that the parts of a split Takeout export are joined (`open_archives`).

import { t } from "../i18n";

/** Extensions offered by the file dialog. Folders are picked through `Api.pickFolder`. */
export const MAIL_FILE_EXTENSIONS = ["mbox", "mbx", "eml", "emlx", "zip", "gz"] as const;

const MESSAGE_FILE = /\.(eml|emlx)$/i;
const ARCHIVE_FILE = /\.zip$/i;

/** Filters of the native file dialog (the name follows the interface language). */
export function mailFileFilters(): { name: string; extensions: string[] }[] {
  return [{ name: t("dialog.mailFiles"), extensions: [...MAIL_FILE_EXTENSIONS] }];
}

/** A single message file (.eml or .emlx). */
export function isMessageFile(path: string): boolean {
  return MESSAGE_FILE.test(path.trim());
}

/** A zip archive (Gmail Takeout export), listed through `list_archive` before it is opened. */
export function isArchiveFile(path: string): boolean {
  return ARCHIVE_FILE.test(path.trim());
}

/** Last segment of a path (`/` or `\\` separators). */
function lastSegment(path: string): string {
  return path.replace(/[\\/]+$/, "").split(/[\\/]/).pop() || path;
}

/**
 * Part of a split Google Takeout export (backend `import::archive::split_part`): an entry of a
 * Takeout archive (an archive named `takeout-…`, or an entry under a `Takeout/` folder, any case)
 * whose file name without its mailbox extension ends in `-` and exactly three digits (`-001` to
 * `-999`). `key` (folder and base name) groups the parts, `base` names the joined mailbox. An Apple
 * Mail bundle entry (`X.mbox/mbox`) is never a part.
 */
export function splitPart(archive: string, entry: string): { key: string; base: string; part: number } | null {
  const segments = entry.split("/");
  const file = segments.pop() ?? entry;
  const folders = segments;
  if (file === "mbox" && /\.mbox$/i.test(folders[folders.length - 1] ?? "")) return null;
  const takeout = /^takeout-/i.test(lastSegment(archive)) || folders.some((f) => f.toLowerCase() === "takeout");
  if (!takeout) return null;
  const stem = file.replace(/\.(mbox|mbx)(\.gz)?$/i, "");
  const m = /^(.+)-(\d{3})$/.exec(stem);
  if (!m) return null;
  const base = m[1] ?? "";
  return { key: `${folders.join("/")}/${base}`, base, part: Number(m[2]) };
}

/**
 * Backend calls: `open_mailbox(path)`, `open_messages(paths)`, one zip archive (`list_archive`, then
 * `open_mailbox(path, entry)` for each entry) or several zip archives (`open_archives(paths)`).
 */
export type OpenRequest =
  | { type: "path"; path: string }
  | { type: "messages"; paths: string[] }
  | { type: "archive"; path: string }
  | { type: "archives"; paths: string[] };

/**
 * Turns the paths opened at once (dialog, drop, `open-files`) into backend calls, in order: one
 * `path` per path, except the message files when there are several of them, which form a single
 * `messages` request at the place of the first one (several .eml at once = one mailbox), and the
 * zip archives: one alone is an `archive` request, several form a single `archives` request at the
 * place of the first one (the parts of a split Takeout export are joined). Nothing else is checked
 * here: a folder may contain a dot, so the backend decides and refuses the rest.
 */
export function planOpen(paths: readonly string[]): OpenRequest[] {
  const unique = [...new Set(paths.filter((p) => p.trim() !== ""))];
  const messages = unique.filter(isMessageFile);
  const archives = unique.filter(isArchiveFile);
  const out: OpenRequest[] = [];
  let messagesGrouped = false;
  let archivesGrouped = false;
  for (const path of unique) {
    if (messages.length > 1 && isMessageFile(path)) {
      if (!messagesGrouped) out.push({ type: "messages", paths: messages });
      messagesGrouped = true;
    } else if (archives.length > 1 && isArchiveFile(path)) {
      if (!archivesGrouped) out.push({ type: "archives", paths: archives });
      archivesGrouped = true;
    } else if (isArchiveFile(path)) {
      out.push({ type: "archive", path });
    } else {
      out.push({ type: "path", path });
    }
  }
  return out;
}
