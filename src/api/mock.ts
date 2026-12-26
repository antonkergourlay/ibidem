// Mock implementation of the API (browser, vitest tests, Playwright E2E).
// Two mailboxes: "All mail" (ready, ~45 messages) and "Projects 2019", opened through
// pickMailFiles, whose indexing is simulated (~3 s of indexing-progress events). `pickFolder`
// returns "Exported messages", a folder of .eml files imported like the backend does (v0.5).
// Any path that is not an .mbox, .mbx, .eml, .emlx, .zip or .gz file is taken as a folder; a folder
// whose name contains "empty" holds no mail file, one whose name contains "huge" is over the file
// cap, one whose name contains "maildir" is a Maildir folder (v0.8). Zip archives (v0.8) are told
// apart by file name, like a dropped file: `Takeout.zip` holds two mbox entries, a name ending in
// `-001.zip`, `-002.zip`… holds one part of a split Takeout export, a name containing "all-parts"
// holds the two parts of a split export (re-zipped together), a name containing "empty" holds
// no mbox entry, "damaged" cannot be read, any other zip holds one mbox entry named after it. A zip
// or .gz file whose name contains "huge" does not fit on the disk (`not_enough_disk_space`).
// Like the backend, an archive entry or a .gz file is extracted inside the simulated indexing
// (first phase `extracting`), never during the open call.
//
// Control from the console / Playwright: `window.__mboxMock.openFiles([...])`,
// `window.__mboxMock.reset({ empty: true })`, `window.__mboxMock.api` (mock API called without the
// store, e.g. to play the MCP server). URL parameter `?mock=empty`: start without any mailbox.
// Local model: see mockModel.ts (`?model=ask`, `?model=installed`, `__mboxMock.model`); the
// `semantic` and `hybrid` search modes go through mockSemantic.ts. Update check: see mockUpdate.ts
// (`?update=newer|none|failed`, `__mboxMock.update.set(kind)`).

import { safeFileName } from "../lib/attachments";
import { fold } from "../lib/fold";
import { aggregatePeople, defaultOrder, filterPeople, sortPeople } from "../lib/people";
import { DEFAULT_MCP, normalizeMcp } from "../lib/mcp";
import { splitPart } from "../lib/sources";
import { DEFAULT_UPDATES, normalizeUpdates } from "../lib/updates";
import type { Api, Unsubscribe } from "./index";
import { MockAnnotations, groupThousands } from "./mockAnnotations";
import {
  ARCHIVE_MAILBOX_PATH,
  FOLDER_MAILBOX_PATH,
  MAIN_MAILBOX_PATH,
  buildArchiveMessages,
  buildFolderMessages,
  buildMainMessages,
  buildMaildirMessages,
  type MockMessage,
} from "./mockData";
import { mockChatApi, resetMockChat } from "./mockChat";
import { mockNotebookApi, resetMockNotebook } from "./mockNotebook";
import { mockDictationApi, resetMockDictation } from "./mockDictation";
import { codedError, plainError, sourceWarning } from "./mockMessages";
import { MockModel, type MockModelPreset } from "./mockModel";
import { mockSearch, mockSearchIds, mockSimilar, mockStatistics } from "./mockSearch";
import { mockSemanticSearch } from "./mockSemantic";
import { MOCK_APP_VERSION, MockUpdate, type MockUpdateKind } from "./mockUpdate";
import type {
  AnnotationsView,
  ArchiveEntry,
  ExportSelection,
  IndexingProgress,
  Language,
  LabelCount,
  MailboxInfo,
  MailboxKind,
  McpConfigSnippets,
  McpExecutableWarning,
  McpSettings,
  MessageDetail,
  MessageSummary,
  PeopleProgress,
  Person,
  Settings,
  Suggestion,
} from "./types";

const INDEXING_DURATION_MS = 3000;
const INDEXING_STEPS = 20;

interface MockMailbox {
  info: MailboxInfo;
  messages: MockMessage[];
  timer: ReturnType<typeof setTimeout> | null;
  /** Tags and virtual folders (in memory, specific to the mailbox). */
  ann: MockAnnotations;
  /** Index generation: changes with every completed (re)indexing (dynamic folder staleness). */
  generation: number;
}

type Listener<T> = (payload: T) => void;

const listeners = {
  progress: new Set<Listener<IndexingProgress>>(),
  updated: new Set<Listener<MailboxInfo>>(),
  openFiles: new Set<Listener<string[]>>(),
  people: new Set<Listener<PeopleProgress>>(),
};

/** Page size of the app and cap of `get_people` (backend `APP_PEOPLE_PAGE`). */
const PEOPLE_MAX_LIMIT = 5000;
/** Directory of each mailbox, kept while its index generation is the same (the backend cache). */
const peopleCache = new WeakMap<MockMailbox, { generation: number; people: Person[]; computedAt: number }>();

/** The directory of a ready mailbox: computed on the first call of a generation, with progress events. */
function peopleOf(mb: MockMailbox): { people: Person[]; computedAt: number } {
  const cached = peopleCache.get(mb);
  if (cached && cached.generation === mb.generation) return cached;
  const total = mb.messages.length;
  const people = aggregatePeople(mb.messages.map((m) => m.summary));
  const entry = { generation: mb.generation, people, computedAt: Math.floor(Date.now() / 1000) };
  peopleCache.set(mb, entry);
  for (const cb of listeners.people) cb({ mailbox_id: mb.info.id, done: total, total });
  return entry;
}

const mailboxes = new Map<string, MockMailbox>();

/** Optional local model for meaning search. */
export const mockModel = new MockModel();

/** Settings of the mock (`get_settings` / `set_settings`), persisted in localStorage. */
const SETTINGS_KEY = "mbox-viewer.settings";
const LANGUAGES: readonly Language[] = ["system", "en", "fr"];
const DEFAULT_SETTINGS: Settings = {
  language: "system",
  mcp: { ...DEFAULT_MCP, allowed_mailboxes: [] },
  updates: { ...DEFAULT_UPDATES },
};
/** Plausible location of the installed app (macOS), used by `mcp_config_snippets`. */
const MOCK_EXECUTABLE = "/Applications/Ibidem.app/Contents/MacOS/mbox-viewer";
/** Directory "chosen" by `pickDirectory`. */
export const MOCK_EXPORT_DIR = "/Users/emma/Documents/Mail exports";
/** Path "written" by `exportMcpBundle` (the backend asks through a native "Save as" dialog). */
export const MOCK_BUNDLE_PATH = "/Users/demo/Downloads/Ibidem.mcpb";
/** Time taken by `exportMcpBundle` (the backend copies the whole executable into the zip). */
const BUNDLE_EXPORT_MS = 150;
/** Simulated duration of `export_messages_to_file` (the busy state is visible). */
const MESSAGES_EXPORT_MS = 300;
/** `export::MAX_EXPORT_MESSAGES` (Rust). */
const MAX_EXPORT_MESSAGES = 10_000;
/** Files "written" by `exportMessagesToFile` (`reveal_exported_file` accepts only those). */
const exportedPaths = new Set<string>();

function isLanguage(v: unknown): v is Language {
  return typeof v === "string" && (LANGUAGES as readonly string[]).includes(v);
}

function readSettings(): Settings {
  try {
    const raw = window.localStorage.getItem(SETTINGS_KEY);
    if (raw === null) return clone(DEFAULT_SETTINGS);
    const parsed: unknown = JSON.parse(raw);
    const o =
      typeof parsed === "object" && parsed !== null ? (parsed as { language?: unknown; mcp?: unknown; updates?: unknown }) : {};
    return {
      language: isLanguage(o.language) ? o.language : DEFAULT_SETTINGS.language,
      mcp: normalizeMcp(o.mcp),
      updates: normalizeUpdates(o.updates),
    };
  } catch {
    return clone(DEFAULT_SETTINGS);
  }
}

function writeSettings(settings: Settings): void {
  try {
    window.localStorage.setItem(SETTINGS_KEY, JSON.stringify(settings));
  } catch {
    // storage unavailable: the setting lasts for this session only
  }
}

/** Update check; `updates.last_checked` is written here only, like the backend. */
export const mockUpdate = new MockUpdate({
  read: () => readSettings().updates,
  writeLastChecked(now) {
    const stored = readSettings();
    writeSettings({ ...stored, updates: { ...stored.updates, last_checked: now } });
  },
});

/** 32 random bytes as lowercase hex, like the backend (`getrandom`). */
function newMcpToken(): string {
  const bytes = new Uint8Array(32);
  crypto.getRandomValues(bytes);
  return Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
}

/**
 * Subset of the backend rule (which also checks that the directory exists and is not the home
 * folder or inside the app data or logs folders): an absolute path (POSIX or Windows drive), not
 * the disk root, no control character.
 */
function isValidExportDir(dir: string): boolean {
  const absolute = /^\//.test(dir) || /^[A-Za-z]:[\\/]/.test(dir);
  const root = /^\/+$/.test(dir) || /^[A-Za-z]:[\\/]*$/.test(dir);
  return absolute && !root && !/\p{Cc}/u.test(dir);
}

/**
 * Backend rules of `set_settings` for the MCP policy: the incoming token is ignored (the backend
 * owns it), enabling with no stored token generates one, disabling keeps it (so that pasted client
 * configurations stay valid); an invalid `export_dir` is rejected and nothing is stored.
 */
function nextMcp(stored: McpSettings, incoming: McpSettings): McpSettings {
  const exportDir = incoming.export_dir;
  // like the backend, only a changed export_dir is validated
  if (exportDir !== null && exportDir !== stored.export_dir && (typeof exportDir !== "string" || !isValidExportDir(exportDir))) {
    throw codedError("other", "invalid_export_dir");
  }
  const enabled = incoming.enabled === true;
  const token = stored.token ?? (enabled ? newMcpToken() : null);
  const ids = Array.isArray(incoming.allowed_mailboxes) ? incoming.allowed_mailboxes.filter((x) => typeof x === "string") : [];
  return { enabled, token, allowed_mailboxes: [...new Set(ids)], allow_writes: incoming.allow_writes === true, export_dir: exportDir };
}

/** POSIX single quotes, `'` written `'\''` (same as the backend on macOS). */
function shellQuote(s: string): string {
  return `'${s.replace(/'/g, "'\\''")}'`;
}

/** Backend rule (macOS and Linux) for `McpConfigSnippets.executable_warning`. */
function executableWarning(exe: string): McpExecutableWarning | null {
  if (exe.includes("/AppTranslocation/")) return "translocated";
  if (["/Volumes/", "/media/", "/run/media/"].some((root) => exe.startsWith(root))) return "removable_volume";
  return null;
}

function mailboxId(path: string): string {
  // 32-bit FNV-1a: stable identifier per path (the backend uses blake3).
  let h = 0x811c9dc5;
  for (let i = 0; i < path.length; i++) {
    h ^= path.charCodeAt(i);
    h = Math.imul(h, 0x01000193) >>> 0;
  }
  return `mock-${h.toString(16).padStart(8, "0")}`;
}

function lastSegment(path: string): string {
  return path.replace(/[\\/]+$/, "").split(/[\\/]/).pop() || path;
}

function basename(path: string): string {
  const file = lastSegment(path);
  return file.replace(/(\.(mbox|mbx))?\.gz$|\.(mbox|mbx|eml|emlx|zip)$/i, "") || file;
}

/** Cap on the mail files of a folder import (backend: 500,000). */
const MAX_IMPORT_FILES = 500_000;

/** What the backend makes of a path: its kind, or a coded error (unsupported file, folder refused). */
function sourceKind(path: string): MailboxKind {
  const name = lastSegment(path);
  if (/\.(mbox|mbx)$/i.test(name)) return "mbox";
  if (/\.eml$/i.test(name)) return "eml";
  if (/\.emlx$/i.test(name)) return "emlx";
  // .mbox.gz, .mbx.gz, or .gz without an inner extension (a gzipped Thunderbird folder)
  if (/\.gz$/i.test(name)) {
    if (/\.(mbox|mbx)\.gz$/i.test(name) || !/\.[^.]+\.gz$/i.test(name)) return "gzip";
    // the compound extension names what was refused (backend rule): "tar.gz", "eml.gz"
    throw unsupportedFile(/\.([^.]+\.gz)$/i.exec(name)?.[1] ?? "gz");
  }
  if (/\.zip$/i.test(name)) return "archive_zip";
  // the mock has no file system: a name with a common document extension is an unsupported file,
  // anything else a folder (a folder name may contain a dot, such as "Mail.backup")
  const other = /\.(txt|pdf|doc|docx|png|jpg|jpeg|json|csv|html?)$/i.exec(name);
  if (other) throw unsupportedFile(other[1] ?? "");
  if (/empty/i.test(name)) throw codedError("other", "no_mail_files_in_folder");
  if (/huge/i.test(name)) {
    throw codedError("other", "too_many_files", { max: String(MAX_IMPORT_FILES) }, { max: MAX_IMPORT_FILES.toLocaleString("en-US") });
  }
  if (/maildir/i.test(name)) return "maildir";
  return "folder";
}

function unsupportedFile(extension: string) {
  return codedError("other", "unsupported_file", { extension: extension.toLowerCase() });
}

function extensionOf(path: string): string {
  return /\.([^.\\/]+)$/.exec(path)?.[1] ?? "";
}

/** Sizes of `not_enough_disk_space` in its English message: one decimal, decimal units (backend rule). */
function decimalSize(bytes: number): string {
  if (bytes < 1000) return `${bytes} bytes`;
  const units = ["KB", "MB", "GB", "TB"];
  let value = bytes / 1000;
  let unit = 0;
  while (value >= 1000 && unit < units.length - 1) {
    value /= 1000;
    unit++;
  }
  return `${value.toFixed(1)} ${units[unit] ?? "TB"}`;
}

/** A zip or .gz source whose name contains "huge" does not fit on the disk (checked before extracting). */
function checkDiskSpace(path: string): void {
  if (!/huge/i.test(lastSegment(path))) return;
  const needed = 52_500_000_000;
  const available = 12_000_000_000;
  throw codedError(
    "other",
    "not_enough_disk_space",
    { needed: String(needed), available: String(available) },
    { needed: decimalSize(needed), available: decimalSize(available) },
  );
}

/**
 * The mbox entries of a zip archive of the demo, told apart by the file name (see the header), sorted
 * by name; an archive without any entry or a damaged one is refused like the backend's `list_archive`.
 */
function archiveEntries(path: string): ArchiveEntry[] {
  const name = lastSegment(path);
  if (/damaged/i.test(name)) throw codedError("other", "archive_unreadable");
  if (/empty/i.test(name)) throw codedError("other", "archive_has_no_mailbox");
  if (/^takeout\.zip$/i.test(name)) {
    return [
      { name: "Takeout/Mail/Inbox.mbox", size: 1_840_000, kind: "mbox" },
      { name: "Takeout/Mail/Sent.mbox", size: 420_000, kind: "mbox" },
    ];
  }
  if (/all-parts/i.test(name)) {
    return [
      { name: "Takeout/Mail/All mail Including Spam and Trash-001.mbox", size: 2_100_000, kind: "mbox" },
      { name: "Takeout/Mail/All mail Including Spam and Trash-002.mbox", size: 1_300_000, kind: "mbox" },
    ];
  }
  const part = /-(\d{3})\.zip$/i.exec(name);
  if (part) return [{ name: `Takeout/Mail/All mail Including Spam and Trash-${part[1] ?? ""}.mbox`, size: 2_100_000, kind: "mbox" }];
  return [{ name: `${basename(path)}.mbox`, size: 900_000, kind: "mbox" }];
}

/** File name of an archive entry without its folders and its `.mbox` / `.mbox.gz` extension. */
function entryStem(entry: string): string {
  return basename(entry.split("/").pop() ?? entry);
}

/** Deepest folder containing every path; like the backend, a disk root is refused. */
function commonParent(paths: readonly string[]): string {
  const split = paths.map((p) => p.split(/[\\/]/).slice(0, -1));
  const first = split[0] ?? [];
  let n = first.length;
  for (const parts of split) {
    let i = 0;
    while (i < n && parts[i] === first[i]) i++;
    n = i;
  }
  // "/a" splits into ["", "a"] and "C:\a" into ["C:", "a"]: one segment left is the root
  if (n <= 1) throw codedError("other", "files_in_different_folders");
  const sep = paths[0]?.includes("\\") && !paths[0]?.includes("/") ? "\\" : "/";
  return first.slice(0, n).join(sep);
}

function labelCounts(messages: readonly MockMessage[]): LabelCount[] {
  const counts = new Map<string, number>();
  for (const m of messages) for (const l of m.summary.labels) counts.set(l, (counts.get(l) ?? 0) + 1);
  return [...counts].map(([label, count]) => ({ label, count })).sort((x, y) => y.count - x.count);
}

function readyInfo(path: string, messages: MockMessage[], now: number, kind: MailboxKind = "mbox", key: string = path): MailboxInfo {
  const dates = messages.map((m) => m.summary.date).filter((d): d is number => d !== null);
  return {
    id: mailboxId(key),
    path,
    name: basename(path),
    kind,
    size_bytes: messages.reduce((n, m) => n + m.summary.size, 0),
    modified_at: Math.floor(now / 1000) - 86400 * 3,
    status: "ready",
    status_message: null,
    status_reason: null,
    message_count: messages.length,
    error_count: 0,
    indexed_at: Math.floor(now / 1000) - 3600,
    date_min: dates.length ? Math.min(...dates) : null,
    date_max: dates.length ? Math.max(...dates) : null,
    labels: labelCounts(messages),
    progress: null,
    selected_files: null,
    warnings: [],
    archive_parts: [],
  };
}

function clone<T>(v: T): T {
  return structuredClone(v);
}

function emitUpdated(mb: MockMailbox) {
  const info = clone(mb.info);
  for (const cb of listeners.updated) cb(info);
}

function emitProgress(p: IndexingProgress) {
  for (const cb of listeners.progress) cb(clone(p));
}

/** First phase of an indexing: an archive entry or a .gz file is extracted first (backend rule). */
function firstPhase(kind: MailboxKind): IndexingProgress["phase"] {
  return kind === "archive_zip" || kind === "gzip" ? "extracting" : "scanning";
}

function startIndexing(mb: MockMailbox) {
  if (mb.timer) clearTimeout(mb.timer);
  const first = firstPhase(mb.info.kind);
  const total = mb.info.size_bytes;
  const count = mb.messages.length;
  const started = Date.now();
  mb.info = {
    ...mb.info,
    status: "indexing",
    status_message: null,
    status_reason: null,
    message_count: 0,
    labels: [],
    progress: {
      mailbox_id: mb.info.id,
      phase: first,
      bytes_read: 0,
      total_bytes: total,
      messages: 0,
      errors: 0,
      elapsed_ms: 0,
      message: null,
    },
  };
  let step = 0;
  const tick = () => {
    step++;
    const ratio = Math.min(1, step / INDEXING_STEPS);
    const phase: IndexingProgress["phase"] =
      step < 6 && first === "extracting" ? "extracting" : step < 2 ? "scanning" : step < INDEXING_STEPS ? "indexing" : "committing";
    const progress: IndexingProgress = {
      mailbox_id: mb.info.id,
      phase,
      bytes_read: Math.round(total * ratio),
      total_bytes: total,
      messages: Math.round(count * ratio),
      errors: 0,
      elapsed_ms: Date.now() - started,
      message: null,
    };
    mb.info = { ...mb.info, progress };
    emitProgress(progress);
    if (step < INDEXING_STEPS) {
      mb.timer = setTimeout(tick, INDEXING_DURATION_MS / INDEXING_STEPS);
      return;
    }
    mb.timer = null;
    emitProgress({ ...progress, phase: "done", elapsed_ms: Date.now() - started });
    // same identity, name and source: only the counters and dates are rebuilt
    const { id, name, selected_files, warnings, archive_parts } = mb.info;
    mb.info = {
      ...readyInfo(mb.info.path, mb.messages, Date.now(), mb.info.kind),
      id,
      name,
      selected_files,
      warnings,
      archive_parts,
      indexed_at: Math.floor(Date.now() / 1000),
    };
    mb.generation++;
    emitUpdated(mb);
  };
  mb.timer = setTimeout(tick, INDEXING_DURATION_MS / INDEXING_STEPS);
}

/**
 * Reindexing of a ready mailbox whose file has not changed (`reindex_mailbox` contract):
 * it stays `ready` and searchable, with `progress` set until the index is replaced.
 */
function startReindex(mb: MockMailbox) {
  if (mb.timer) clearTimeout(mb.timer);
  const total = mb.info.size_bytes;
  const count = mb.messages.length;
  const started = Date.now();
  let step = 0;
  const progressAt = (phase: IndexingProgress["phase"], ratio: number): IndexingProgress => ({
    mailbox_id: mb.info.id,
    phase,
    bytes_read: Math.round(total * ratio),
    total_bytes: total,
    messages: Math.round(count * ratio),
    errors: 0,
    elapsed_ms: Date.now() - started,
    message: null,
  });
  mb.info = { ...mb.info, progress: progressAt(firstPhase(mb.info.kind), 0) };
  const tick = () => {
    step++;
    const ratio = Math.min(1, step / INDEXING_STEPS);
    const progress = progressAt(step < INDEXING_STEPS ? "indexing" : "committing", ratio);
    mb.info = { ...mb.info, progress };
    emitProgress(progress);
    if (step < INDEXING_STEPS) {
      mb.timer = setTimeout(tick, INDEXING_DURATION_MS / INDEXING_STEPS);
      return;
    }
    mb.timer = null;
    emitProgress({ ...progress, phase: "done" });
    mb.info = { ...mb.info, progress: null, indexed_at: Math.floor(Date.now() / 1000) };
    mb.generation++;
    emitUpdated(mb);
  };
  mb.timer = setTimeout(tick, INDEXING_DURATION_MS / INDEXING_STEPS);
}

function getMailbox(id: string): MockMailbox {
  const mb = mailboxes.get(id);
  if (!mb) throw plainError("mailbox_not_found", id);
  return mb;
}

function getMsg(mb: MockMailbox, id: number): MockMessage {
  const msg = mb.messages[id];
  if (!msg) throw plainError("message_not_found", String(id));
  return msg;
}

function rawSource(m: MockMessage): string {
  const head = m.headers.map((h) => `${h.name}: ${h.value}`).join("\r\n");
  const parts = [`From ${m.summary.from[0]?.address ?? "MAILER-DAEMON"} ${m.date_raw ?? ""}`, head, ""];
  if (m.html_body || m.attachments.length) {
    parts.push("--mock", "Content-Type: text/plain; charset=utf-8", "", m.text_body ?? "");
    if (m.html_body) parts.push("--mock", "Content-Type: text/html; charset=utf-8", "", m.html_body);
    for (const att of m.attachments) {
      parts.push(
        "--mock",
        `Content-Type: ${att.mime_type}; name="${att.filename ?? ""}"`,
        `Content-Disposition: ${att.is_inline ? "inline" : "attachment"}; filename="${att.filename ?? ""}"`,
        ...(att.content_id ? [`Content-ID: ${att.content_id}`] : []),
        "Content-Transfer-Encoding: base64",
        "",
        "(binary content omitted in demo mode)",
      );
    }
    parts.push("--mock--");
  } else {
    parts.push(m.text_body ?? "");
  }
  return parts.join("\r\n");
}

/** Examples for the main mailbox: two tags and a folder created from a search. */
function seedAnnotations(ann: MockAnnotations, messages: readonly MockMessage[]) {
  const todo = ann.createTag("To review", 1);
  const atlas = ann.createTag("Client Atlas", 11);
  const ids = (pred: (labels: string[]) => boolean) => messages.filter((m) => pred(m.summary.labels)).map((m) => m.summary.id);
  ann.setMessageTags(ids((l) => l.includes("Projects/Atlas")), [atlas], []);
  ann.setMessageTags(ids((l) => l.includes("Unread") && !l.some((x) => x.startsWith("Category"))), [todo], []);
  const query = "subject:cornwall";
  const folder = ann.createFolder("Trips", query);
  ann.addToFolder(folder, mockSearchIds(messages, query));
}

function decorate(mb: MockMailbox, summary: MessageSummary): MessageSummary {
  return { ...summary, ...mb.ann.decorate(summary.id) };
}

function addMailbox(path: string, messages: MockMessage[], ready: boolean, kind: MailboxKind = "mbox", key: string = path): MockMailbox {
  let generation = 1;
  const ann = new MockAnnotations(
    () => messages.length,
    () => generation,
  );
  if (path === MAIN_MAILBOX_PATH) seedAnnotations(ann, messages);
  const mb: MockMailbox = {
    info: readyInfo(path, messages, Date.now(), kind, key),
    messages,
    timer: null,
    ann,
    get generation() {
      return generation;
    },
    set generation(v: number) {
      generation = v;
    },
  };
  mailboxes.set(mb.info.id, mb);
  if (!ready) startIndexing(mb);
  return mb;
}

/**
 * Resets the mock state (tests, E2E). `model`: starting state of the local model (default: the
 * URL parameter, else the stored state, else not installed and not proposed at startup).
 */
export function resetMock(options: { empty?: boolean; model?: MockModelPreset } = {}) {
  for (const mb of mailboxes.values()) if (mb.timer) clearTimeout(mb.timer);
  mailboxes.clear();
  mockModel.reset(options.model);
  mockUpdate.reset();
  resetMockChat();
  resetMockNotebook();
  resetMockDictation();
  if (!options.empty) addMailbox(MAIN_MAILBOX_PATH, buildMainMessages(Date.now()), true);
}

function initialEmpty(): boolean {
  try {
    return typeof window !== "undefined" && new URLSearchParams(window.location.search).get("mock") === "empty";
  } catch {
    return false;
  }
}

resetMock({ empty: initialEmpty() });

function annotationsView(mb: MockMailbox): AnnotationsView {
  return mb.ann.view(mb.info.id);
}

/**
 * Annotation mutation. `needsIndex`: assignments (message tags/folders) require a ready mailbox
 * (contract: `index` error otherwise); tag and folder CRUD remains possible.
 */
function mutate(mailboxId: string, fn: (ann: MockAnnotations) => void, needsIndex = false): AnnotationsView {
  const mb = getMailbox(mailboxId);
  if (needsIndex && mb.info.status !== "ready") {
    throw codedError("index", "mailbox_not_ready", { name: mb.info.name, status: mb.info.status });
  }
  fn(mb.ann);
  return annotationsView(mb);
}

/** Ids of ALL the messages matching a query in the mailbox (dynamic folders, export). */
function queryIds(mb: MockMailbox): (query: string) => number[] {
  return (query) => mockSearchIds(mb.messages, query, Date.now(), mb.ann);
}

/** Dynamic folder commands and exports read the index: the mailbox must be ready. */
function readyMailbox(mailboxId: string): MockMailbox {
  const mb = getMailbox(mailboxId);
  if (mb.info.status !== "ready") {
    throw codedError("index", "mailbox_not_ready", { name: mb.info.name, status: mb.info.status });
  }
  return mb;
}

/** Absolute POSIX or Windows path to a file (not a folder). */
function isFilePath(path: string): boolean {
  return (path.startsWith("/") || /^[A-Za-z]:[\\/]/.test(path)) && !/[\\/]$/.test(path);
}

/** Message ids of an export selection (exactly one selector), sorted, without duplicates. */
function selectionIds(mb: MockMailbox, selection: ExportSelection): number[] {
  const selectors = ["ids", "folder_id", "query"].filter((k) => k in selection);
  if (selectors.length !== 1) throw plainError("other", "exactly one of ids, folder_id or query is expected");
  let ids: number[];
  if ("ids" in selection) ids = selection.ids.filter((id) => Number.isInteger(id) && id >= 0 && id < mb.messages.length);
  else if ("folder_id" in selection) ids = mb.ann.membersOf(selection.folder_id);
  else ids = queryIds(mb)(selection.query);
  return [...new Set(ids)].sort((a, b) => a - b);
}

/**
 * One mbox entry of a zip archive (already extracted): its own mailbox, named after the archive and
 * the entry when the archive holds several entries. One part of a split export carries the
 * `takeout_split_part` warning.
 */
function openArchiveEntry(zip: string, entry: ArchiveEntry, several: boolean): MailboxInfo {
  const key = `${zip}\n${entry.name}`;
  const existing = mailboxes.get(mailboxId(key));
  if (existing) return existing.info;
  const now = Date.now();
  const split = splitPart(zip, entry.name);
  const messages = /sent/i.test(entryStem(entry.name)) ? buildFolderMessages(now) : buildArchiveMessages(now);
  const mb = addMailbox(zip, messages, false, "archive_zip", key);
  const name = several ? `${basename(zip)}: ${entryStem(entry.name)}` : entryStem(entry.name);
  mb.info = {
    ...mb.info,
    name,
    warnings: split ? [sourceWarning("takeout_split_part", { part: String(split.part) })] : [],
    archive_parts: [{ path: zip, entry: entry.name }],
  };
  return mb.info;
}

/** The parts of a split Takeout export, joined in suffix order into one mailbox named after the base. */
function openJoinedParts(base: string, parts: readonly { zip: string; entry: ArchiveEntry; part: number }[]): MailboxInfo {
  const sorted = [...parts].sort((x, y) => x.part - y.part);
  const key = `split:${base}\n${sorted.map((p) => p.zip).join("\n")}`;
  const existing = mailboxes.get(mailboxId(key));
  if (existing) return existing.info;
  const mb = addMailbox(sorted[0]?.zip ?? base, buildMainMessages(Date.now()), false, "archive_zip", key);
  mb.info = { ...mb.info, name: base, archive_parts: sorted.map((p) => ({ path: p.zip, entry: p.entry.name })) };
  return mb.info;
}

export const mockApi: Api = {
  ...mockDictationApi(),
  ...mockNotebookApi((id, message) => mailboxes.get(id)?.messages[message]?.summary ?? null),
  ...mockChatApi((id, query, limit) => mockApi.search(id, query, 0, limit)),
  async openMailbox(path, entry) {
    if (/missing/i.test(path)) throw plainError("io", `file not found: ${path}`);
    const kind = sourceKind(path);
    if (kind === "archive_zip") {
      const entries = archiveEntries(path);
      const chosen = entry === undefined ? (entries.length === 1 ? entries[0] : undefined) : entries.find((e) => e.name === entry);
      if (!chosen) {
        throw entry === undefined
          ? codedError("other", "archive_entry_required", { count: String(entries.length) })
          : codedError("other", "archive_entry_not_found", { entry });
      }
      if (!mailboxes.has(mailboxId(`${path}\n${chosen.name}`))) checkDiskSpace(path);
      return clone(openArchiveEntry(path, chosen, entries.length > 1));
    }
    const existing = mailboxes.get(mailboxId(path));
    if (existing) return clone(existing.info);
    if (kind === "gzip") checkDiskSpace(path);
    const now = Date.now();
    const messages =
      kind === "folder"
        ? buildFolderMessages(now)
        : kind === "maildir"
          ? buildMaildirMessages(now)
          : kind === "eml" || kind === "emlx"
            ? buildFolderMessages(now, 1)
            : path === MAIN_MAILBOX_PATH
              ? buildMainMessages(now)
              : buildArchiveMessages(now);
    return clone(addMailbox(path, messages, false, kind).info);
  },

  async listArchive(path) {
    if (/missing/i.test(path)) throw plainError("io", `file not found: ${path}`);
    const kind = sourceKind(path);
    if (kind !== "archive_zip") throw unsupportedFile(extensionOf(path));
    return { entries: archiveEntries(path) };
  },

  async joinArchives(ids, name) {
    const parts = ids.flatMap((id) => mailboxes.get(id)?.info.archive_parts ?? []);
    const key = `join:${parts.map((p) => `${p.path}\n${p.entry}`).sort().join("\n")}`;
    const existing = mailboxes.get(mailboxId(key));
    if (existing) return clone(existing.info);
    const mb = addMailbox(parts[0]?.path ?? key, buildMainMessages(Date.now()), false, "archive_zip", key);
    mb.info = { ...mb.info, name, archive_parts: parts };
    return clone(mb.info);
  },

  async openArchives(paths) {
    const zips = [...new Set(paths)];
    // every archive is checked before anything is opened
    const listed = zips.map((zip) => {
      if (/missing/i.test(zip)) throw plainError("io", `file not found: ${zip}`);
      if (sourceKind(zip) !== "archive_zip") throw unsupportedFile(extensionOf(zip));
      return { zip, entries: archiveEntries(zip) };
    });
    for (const { zip } of listed) checkDiskSpace(zip);
    // entries in order; the parts of a split export take the place of their first part
    type Part = { zip: string; entry: ArchiveEntry; part: number; several: boolean };
    const order: ({ zip: string; entry: ArchiveEntry; several: boolean } | { group: string })[] = [];
    const groups = new Map<string, { base: string; parts: Part[] }>();
    for (const { zip, entries } of listed) {
      const several = entries.length > 1;
      for (const entry of entries) {
        const split = splitPart(zip, entry.name);
        if (!split) {
          order.push({ zip, entry, several });
          continue;
        }
        const group = groups.get(split.key);
        if (group) group.parts.push({ zip, entry, part: split.part, several });
        else {
          groups.set(split.key, { base: split.base, parts: [{ zip, entry, part: split.part, several }] });
          order.push({ group: split.key });
        }
      }
    }
    return order.map((item) => {
      if (!("group" in item)) return clone(openArchiveEntry(item.zip, item.entry, item.several));
      const group = groups.get(item.group);
      const only = group?.parts.length === 1 ? group.parts[0] : undefined;
      // a part without its siblings imports alone, with the takeout_split_part warning
      if (only) return clone(openArchiveEntry(only.zip, only.entry, only.several));
      return clone(openJoinedParts(group?.base ?? item.group, group?.parts ?? []));
    });
  },

  async openMessages(paths) {
    const files = [...new Set(paths)].sort();
    for (const p of files) {
      const kind = sourceKind(p);
      if (kind !== "eml" && kind !== "emlx") throw unsupportedFile(/\.([^.\\/]+)$/.exec(p)?.[1] ?? "");
    }
    // one mailbox per set of files, whatever their order
    const key = `messages:${files.join("\n")}`;
    const existing = mailboxes.get(mailboxId(key));
    if (existing) return clone(existing.info);
    // like the backend: a `folder` mailbox on their common parent folder, importing these files only
    const mb = addMailbox(commonParent(files), buildFolderMessages(Date.now(), files.length), false, "folder", key);
    mb.info = { ...mb.info, selected_files: files.length };
    return clone(mb.info);
  },

  async listMailboxes() {
    return [...mailboxes.values()].map((mb) => clone(mb.info));
  },

  async removeMailbox(mailboxId) {
    const mb = getMailbox(mailboxId);
    if (mb.timer) clearTimeout(mb.timer);
    mailboxes.delete(mailboxId);
  },

  async reindexMailbox(mailboxId) {
    const mb = getMailbox(mailboxId);
    if (mb.info.status === "ready") startReindex(mb);
    else startIndexing(mb);
    return clone(mb.info);
  },

  async cancelIndexing(mailboxId) {
    const mb = mailboxes.get(mailboxId);
    if (!mb || !mb.timer) return;
    clearTimeout(mb.timer);
    mb.timer = null;
    const progress = mb.info.progress;
    if (progress) emitProgress({ ...progress, phase: "cancelled" });
    // reindexing a ready mailbox: the previous index is kept
    mb.info =
      mb.info.status === "ready"
        ? { ...mb.info, progress: null }
        : { ...mb.info, status: "error", status_message: "Indexing cancelled", status_reason: "cancelled", progress: null };
    emitUpdated(mb);
  },

  async search(mailboxId, query, offset, limit, sort, mode) {
    const mb = getMailbox(mailboxId);
    if (mode === "semantic" || mode === "hybrid") {
      if (!mockModel.isInstalled()) throw codedError("other", "model_not_installed");
      if (mb.info.status !== "ready") return { total: 0, items: [], highlight_terms: [], warnings: [], took_ms: 0 };
      return mockSemanticSearch(mb.messages, query, offset, limit, sort ?? "date_desc", mode, Date.now(), mb.ann);
    }
    if (mb.info.status !== "ready") return { total: 0, items: [], highlight_terms: [], warnings: [], took_ms: 0 };
    return mockSearch(mb.messages, query, offset, limit, sort ?? "date_desc", Date.now(), mb.ann);
  },

  async getStatistics(mailboxId, query, groupBy, limit) {
    const mb = getMailbox(mailboxId);
    if (mb.info.status !== "ready") return { total: 0, group_by: groupBy, buckets: [] };
    return mockStatistics(mb.messages, query, groupBy, limit, Date.now(), mb.ann);
  },

  async getPeople(mailboxId, filter) {
    const mb = readyMailbox(mailboxId);
    const { people, computedAt } = peopleOf(mb);
    const sort = filter.sort ?? "messages";
    const order = filter.order ?? defaultOrder(sort);
    const offset = Math.max(0, Math.floor(filter.offset ?? 0));
    const limit = Math.min(PEOPLE_MAX_LIMIT, Math.max(1, Math.floor(filter.limit ?? 50)));
    const matching = sortPeople(filterPeople(people, filter.query ?? ""), sort, order);
    return clone({
      total: matching.length,
      offset,
      limit,
      people: matching.slice(offset, offset + limit),
      indexed_at: mb.info.indexed_at ?? 0,
      computed_at: computedAt,
    });
  },

  async searchSimilar(mailboxId, id, limit) {
    const mb = getMailbox(mailboxId);
    getMsg(mb, id);
    return mockSimilar(mb.messages, id, limit).map((summary) => decorate(mb, summary));
  },

  async getMessage(mailboxId, id): Promise<MessageDetail> {
    const mb = getMailbox(mailboxId);
    const m = getMsg(mb, id);
    const thread = mb.messages
      .filter((x) => x.summary.thread_id === m.summary.thread_id)
      .map((x) => decorate(mb, x.summary))
      .sort((x, y) => (x.date ?? 0) - (y.date ?? 0));
    return clone({
      summary: decorate(mb, m.summary),
      bcc: [],
      reply_to: [],
      in_reply_to: m.in_reply_to,
      references: m.references,
      date_raw: m.date_raw,
      headers: m.headers,
      text_body: m.text_body,
      html_body: m.html_body,
      attachments: m.attachments,
      inline_images: m.inline_images,
      thread,
      truncated: m.truncated,
    });
  },

  async getRawMessage(mailboxId, id) {
    return rawSource(getMsg(getMailbox(mailboxId), id));
  },

  async saveAttachment(mailboxId, id, attachmentIndex) {
    const m = getMsg(getMailbox(mailboxId), id);
    const att = m.attachments[attachmentIndex];
    if (!att) throw plainError("attachment_not_found", String(attachmentIndex));
    // the backend opens the "Save As" dialog (Downloads, sanitized name) and returns the written path
    return `/Users/emma/Downloads/${safeFileName(att.filename, `attachment-${attachmentIndex + 1}`)}`;
  },

  async openAttachment(mailboxId, id, attachmentIndex) {
    const m = getMsg(getMailbox(mailboxId), id);
    if (!m.attachments[attachmentIndex]) throw plainError("attachment_not_found", String(attachmentIndex));
  },

  async suggestSenders(mailboxId, prefix): Promise<Suggestion[]> {
    const mb = getMailbox(mailboxId);
    const p = fold(prefix.trim());
    const counts = new Map<string, number>();
    for (const m of mb.messages) {
      for (const f of m.summary.from) {
        const addr = f.address ?? "";
        if (!addr) continue;
        if (!p || fold(addr).startsWith(p) || fold(f.name ?? "").split(/\s+/).some((w) => w.startsWith(p))) {
          counts.set(addr, (counts.get(addr) ?? 0) + 1);
        }
      }
    }
    return [...counts]
      .map(([value, count]) => ({ value, count }))
      .sort((x, y) => y.count - x.count || x.value.localeCompare(y.value))
      .slice(0, 10);
  },

  async pickMailFiles() {
    return [ARCHIVE_MAILBOX_PATH];
  },

  async pickFolder() {
    return FOLDER_MAILBOX_PATH;
  },

  async setWindowTheme() {},
  async openExternal(url) {
    if (typeof window !== "undefined") window.open(url, "_blank", "noopener");
  },

  async copyText(text) {
    if (typeof navigator !== "undefined" && navigator.clipboard?.writeText) {
      try {
        await navigator.clipboard.writeText(text);
        return;
      } catch {
        // permission denied (document without focus…): fallback below
      }
    }
    if (typeof document !== "undefined" && typeof document.execCommand === "function") {
      const area = document.createElement("textarea");
      area.value = text;
      area.setAttribute("readonly", "");
      area.style.position = "fixed";
      area.style.opacity = "0";
      document.body.appendChild(area);
      area.select();
      const ok = document.execCommand("copy");
      area.remove();
      if (ok) return;
    }
    throw plainError("other", "Could not copy to the clipboard");
  },

  async getSettings() {
    return readSettings();
  },

  async setSettings(settings) {
    const stored = readSettings();
    const next: Settings = {
      language: isLanguage(settings.language) ? settings.language : DEFAULT_SETTINGS.language,
      mcp: nextMcp(stored.mcp, settings.mcp ?? DEFAULT_SETTINGS.mcp),
      // like the backend: `check` and `skipped` come from the caller, `last_checked` stays the stored one
      updates: { ...normalizeUpdates(settings.updates), last_checked: stored.updates.last_checked },
    };
    writeSettings(next);
    return clone(next);
  },

  async checkForUpdate() {
    return mockUpdate.check();
  },

  async startupUpdateCheck() {
    return mockUpdate.startup();
  },

  async getUpdateStatus() {
    return mockUpdate.status();
  },

  async getAppVersion() {
    return MOCK_APP_VERSION;
  },

  async regenerateMcpToken() {
    const stored = readSettings();
    const next: Settings = { ...stored, mcp: { ...stored.mcp, token: newMcpToken() } };
    writeSettings(next);
    return clone(next);
  },

  async mcpConfigSnippets(): Promise<McpConfigSnippets> {
    const token = readSettings().mcp.token;
    if (token === null) throw plainError("other", "the MCP server has no token: enable it first");
    const exe = MOCK_EXECUTABLE;
    const env = `MBOX_VIEWER_MCP_TOKEN=${token}`;
    const desktop = { mcpServers: { "mbox-viewer": { command: exe, args: ["--mcp"], env: { MBOX_VIEWER_MCP_TOKEN: token } } } };
    return {
      executable: exe,
      args: ["--mcp"],
      claude_desktop_json: JSON.stringify(desktop, null, 2),
      claude_code_command: `claude mcp add --scope user mbox-viewer -e ${env} -- ${shellQuote(exe)} --mcp`,
      generic_command: `${env} ${shellQuote(exe)} --mcp`,
      executable_warning: executableWarning(exe),
      bundle_hint: "export",
    };
  },

  async exportMcpBundle() {
    if (!readSettings().mcp.enabled) throw codedError("other", "mcp_disabled");
    await new Promise((resolve) => setTimeout(resolve, BUNDLE_EXPORT_MS));
    return MOCK_BUNDLE_PATH;
  },

  async pickDirectory() {
    return MOCK_EXPORT_DIR;
  },

  async revealMcpAuditLog() {
    // the backend reveals <logs dir>/mcp-audit.jsonl in Finder / Explorer; nothing to do here
  },

  async onOpenSettings(): Promise<Unsubscribe> {
    // Browser: there is no native menu, the event is never emitted.
    return () => {};
  },

  async getAnnotations(mailboxId) {
    return annotationsView(getMailbox(mailboxId));
  },

  async createTag(mailboxId, name, color) {
    return mutate(mailboxId, (ann) => void ann.createTag(name, color));
  },

  async updateTag(mailboxId, tagId, patch) {
    return mutate(mailboxId, (ann) => ann.updateTag(tagId, patch));
  },

  async deleteTag(mailboxId, tagId) {
    return mutate(mailboxId, (ann) => ann.deleteTag(tagId));
  },

  async createFolder(mailboxId, name, query) {
    return mutate(mailboxId, (ann) => void ann.createFolder(name, query ?? null));
  },

  async renameFolder(mailboxId, folderId, name) {
    return mutate(mailboxId, (ann) => ann.renameFolder(folderId, name));
  },

  async deleteFolder(mailboxId, folderId) {
    return mutate(mailboxId, (ann) => ann.deleteFolder(folderId));
  },

  async setMessageTags(mailboxId, ids, add, remove) {
    return mutate(mailboxId, (ann) => ann.setMessageTags(ids, add, remove), true);
  },

  async addToFolder(mailboxId, folderId, ids) {
    return mutate(mailboxId, (ann) => ann.addToFolder(folderId, ids), true);
  },

  async removeFromFolder(mailboxId, folderId, ids) {
    return mutate(mailboxId, (ann) => ann.removeFromFolder(folderId, ids), true);
  },

  async addSearchToFolder(mailboxId, folderId, query) {
    const mb = getMailbox(mailboxId);
    return mutate(mailboxId, (ann) => ann.addSearchResults(folderId, mockSearchIds(mb.messages, query, Date.now(), ann)), true);
  },

  async createDynamicFolder(mailboxId, name, query) {
    const mb = readyMailbox(mailboxId);
    return mb.ann.folderInfo(mb.ann.createDynamicFolder(name, query, queryIds(mb)));
  },

  async setFolderQuery(mailboxId, folderId, query) {
    const mb = readyMailbox(mailboxId);
    mb.ann.setFolderQuery(folderId, query, queryIds(mb));
    return mb.ann.folderInfo(folderId);
  },

  async refreshDynamicFolder(mailboxId, folderId) {
    const mb = readyMailbox(mailboxId);
    mb.ann.refreshDynamic(folderId, queryIds(mb));
    return mb.ann.folderInfo(folderId);
  },

  async syncDynamicFolders(mailboxId) {
    const mb = getMailbox(mailboxId);
    // without an index, the stored messages stay as they are (refreshed once it is ready)
    if (mb.info.status === "ready") mb.ann.syncDynamic(queryIds(mb));
    return mb.ann.folderList();
  },

  async previewQueryCount(mailboxId, query) {
    const mb = readyMailbox(mailboxId);
    const r = mockSearch(mb.messages, query, 0, 0, "date_desc", Date.now(), mb.ann);
    return { total: r.total, warnings: r.warnings };
  },

  async exportMessagesToFile(mailboxId, selection, format, path) {
    const mb = readyMailbox(mailboxId);
    if (!isFilePath(path)) throw codedError("other", "export_destination_refused");
    if (path === mb.info.path) throw codedError("other", "export_destination_mailbox", { name: mb.info.name });
    const ids = selectionIds(mb, selection);
    if (ids.length === 0) throw codedError("other", "export_empty");
    if (ids.length > MAX_EXPORT_MESSAGES) {
      throw codedError("other", "export_too_many", { max: String(MAX_EXPORT_MESSAGES) }, { max: groupThousands(MAX_EXPORT_MESSAGES) });
    }
    // nothing is written: a plausible size (mbox: the raw messages; zip: deflated)
    const raw = ids.reduce((sum, id) => sum + (mb.messages[id]?.summary.size ?? 0), 0);
    await new Promise((resolve) => setTimeout(resolve, MESSAGES_EXPORT_MS));
    exportedPaths.add(path);
    return { path, messages: ids.length, bytes: format === "mbox" ? raw : Math.ceil(raw * 0.6) + 22 * ids.length };
  },

  async pickExportPath(defaultName) {
    return `${MOCK_EXPORT_DIR}/${defaultName}`;
  },

  async revealExportedFile(path) {
    // the backend shows the file in Finder / Explorer; it only accepts a file it exported
    if (!exportedPaths.has(path)) throw codedError("other", "export_destination_refused");
  },

  async onMailtoRequested(): Promise<Unsubscribe> {
    // Browser: HtmlBody intercepts mailto: clicks itself; the event is never emitted.
    return () => {};
  },

  async getModelStatus() {
    return mockModel.get();
  },

  async installModel(fallback) {
    return mockModel.install(fallback === true);
  },

  async cancelModelInstall() {
    return mockModel.cancel();
  },

  async reinstallModel() {
    return mockModel.reinstall();
  },

  async uninstallModel() {
    return mockModel.uninstall();
  },

  async setModelPrompt(prompt, snoozedUntil) {
    if (prompt !== "ask" && prompt !== "never") throw plainError("other", `invalid prompt: ${String(prompt)}`);
    return mockModel.setPrompt(prompt, typeof snoozedUntil === "number" ? snoozedUntil : null);
  },

  async onModelStatus(cb): Promise<Unsubscribe> {
    return mockModel.subscribe(cb);
  },

  // the mock prepares nothing: its mailboxes carry no `semantic` data and no progress is sent
  async onEmbeddingProgress(): Promise<Unsubscribe> {
    return () => {};
  },

  async onIndexingProgress(cb): Promise<Unsubscribe> {
    listeners.progress.add(cb);
    return () => listeners.progress.delete(cb);
  },

  async onPeopleProgress(cb): Promise<Unsubscribe> {
    listeners.people.add(cb);
    return () => listeners.people.delete(cb);
  },

  async onMailboxUpdated(cb): Promise<Unsubscribe> {
    listeners.updated.add(cb);
    return () => listeners.updated.delete(cb);
  },

  async onOpenFiles(cb): Promise<Unsubscribe> {
    listeners.openFiles.add(cb);
    return () => listeners.openFiles.delete(cb);
  },

  async onDragHover(cb): Promise<Unsubscribe> {
    if (typeof window === "undefined") return () => {};
    // counter: dragenter/dragleave are emitted for every element hovered
    let depth = 0;
    const hasFiles = (e: DragEvent) => Array.from(e.dataTransfer?.types ?? []).includes("Files");
    const enter = (e: DragEvent) => {
      if (!hasFiles(e)) return;
      depth++;
      cb(true);
    };
    const leave = (e: DragEvent) => {
      if (!hasFiles(e)) return;
      depth = Math.max(0, depth - 1);
      if (depth === 0) cb(false);
    };
    const drop = () => {
      depth = 0;
      cb(false);
    };
    window.addEventListener("dragenter", enter);
    window.addEventListener("dragleave", leave);
    window.addEventListener("drop", drop);
    return () => {
      window.removeEventListener("dragenter", enter);
      window.removeEventListener("dragleave", leave);
      window.removeEventListener("drop", drop);
    };
  },

  async onDropFiles(cb): Promise<Unsubscribe> {
    // Browser: no real path, so a path is built from the dropped file's name.
    if (typeof window === "undefined") return () => {};
    const over = (e: DragEvent) => e.preventDefault();
    const drop = (e: DragEvent) => {
      e.preventDefault();
      const files = Array.from(e.dataTransfer?.files ?? []);
      if (files.length) cb(files.map((f) => `/Users/emma/Desktop/${f.name}`));
    };
    window.addEventListener("dragover", over);
    window.addEventListener("drop", drop);
    return () => {
      window.removeEventListener("dragover", over);
      window.removeEventListener("drop", drop);
    };
  },
};

/** Simulates the backend `open-files` event (File › Open menu, .mbox file association). */
export function emitMockOpenFiles(paths: string[]) {
  for (const cb of listeners.openFiles) cb([...paths]);
}

if (typeof window !== "undefined") {
  (window as unknown as { __mboxMock?: unknown }).__mboxMock = {
    openFiles: emitMockOpenFiles,
    reset: resetMock,
    // local model: `model.failNext("model_download_failed", { error: "..." }, fallback?)`
    model: mockModel,
    // update check: `update.set("newer" | "none" | "failed")`
    update: { set: (kind: MockUpdateKind) => mockUpdate.set(kind) },
    // calls that bypass the store, like the MCP server writing the annotations file (E2E)
    api: mockApi,
  };
}
