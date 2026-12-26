// Global application state (zustand). Every backend interaction goes through getApi().

import { create } from "zustand";
import {
  getApi,
  type AnnotationsView,
  type EmbeddingProgress,
  type ExportFormat,
  type ExportResult,
  type ExportSelection,
  type FolderInfo,
  type IndexingProgress,
  type AppError,
  type Language,
  type MailboxInfo,
  type McpSettings,
  type MessageDetail,
  type MessageSummary,
  type ModelPrompt,
  type ModelStatus,
  type PeopleOrder,
  type PeopleProgress,
  type PeopleSort,
  type Person,
  type QueryCount,
  type SearchMode,
  type SearchResponse,
  type Settings,
  type SortOrder,
  type TagInfo,
  type UpdateCheck,
  type Warning,
} from "./api";
import { getLang, localeFor, resolveLanguage, setLang, t, tn, type Lang } from "./i18n";
import {
  cleanAddress,
  mailtoAddress,
  queryMentions,
  queryUses,
  removeTermFromQuery,
  renameTermInQuery,
  type AnnotationKind,
} from "./lib/annotations";
import { errorMessage, toAppError } from "./lib/errors";
import { exportFileName } from "./lib/exportFiles";
import { facetChips, removeFacet as removeFacetFromQuery, setPeriod as setPeriodInQuery, toggleFacet as toggleFacetInQuery, type Facet } from "./lib/facets";
import { hasExplicitScheme, httpUrl } from "./lib/linkify";
import { needsAutoRebuild } from "./lib/mailbox";
import { defaultOrder, personQueries } from "./lib/people";
import { DEFAULT_MCP, normalizeMcp } from "./lib/mcp";
import { pushHistory } from "./lib/query";
import { planOpen, splitPart } from "./lib/sources";
import { isStringArray, loadJson, saveJson } from "./lib/storage";
import { DEFAULT_UPDATES, normalizeUpdates } from "./lib/updates";

export const PAGE_SIZE = 50;
/** Page of `get_people` asked by the People view (the cap of the command, `APP_PEOPLE_PAGE`). */
export const PEOPLE_PAGE = 5000;
/** Cap on `limit` applied by the `search` command (contract). */
const MAX_SEARCH_LIMIT = 200;
const RECENT_MAX = 8;

const KEY_PREFS = "mbox-viewer.prefs";
const KEY_HISTORY = "mbox-viewer.history";
const KEY_RECENT = "mbox-viewer.recent";
/** Meaning toggle of the search bar (local model), kept for the session (sessionStorage). */
const KEY_SEMANTIC = "mbox-viewer.semantic";
/** "Not now" postpones the startup proposal by 7 days (`snoozed_until`, design section 10.1). */
export const MODEL_PROMPT_SNOOZE_SECONDS = 7 * 24 * 3600;

export type ToastKind = "info" | "success" | "error";

export interface ToastAction {
  label: string;
  run(): void;
}

export interface Toast {
  id: number;
  kind: ToastKind;
  title: string | null;
  message: string;
  /** Button shown in the toast (e.g. "Show in folder" after an export). */
  action?: ToastAction;
}

/** Change to the MCP policy; the token is owned by the backend and never sent from here. */
export type McpPatch = Partial<Omit<McpSettings, "token">>;

export interface Prefs {
  readerVisible: boolean;
  sort: SortOrder;
  showRemoteImages: boolean;
  lastMailboxId: string | null;
  /** Facets panel (senders, months, labels of the results) shown above the list. */
  facetsOpen: boolean;
}

const DEFAULT_PREFS: Prefs = {
  readerVisible: true,
  sort: "date_desc",
  showRemoteImages: false,
  lastMailboxId: null,
  facetsOpen: false,
};

function isPrefs(v: unknown): v is Partial<Prefs> {
  return typeof v === "object" && v !== null && !Array.isArray(v);
}

function loadPrefs(): Prefs {
  const raw = loadJson<Partial<Prefs>>(KEY_PREFS, {}, isPrefs);
  const sort = raw.sort === "date_asc" || raw.sort === "relevance" ? raw.sort : "date_desc";
  return {
    readerVisible: typeof raw.readerVisible === "boolean" ? raw.readerVisible : DEFAULT_PREFS.readerVisible,
    sort,
    showRemoteImages: raw.showRemoteImages === true,
    lastMailboxId: typeof raw.lastMailboxId === "string" ? raw.lastMailboxId : null,
    facetsOpen: raw.facetsOpen === true,
  };
}

/** Dialogs of the annotations layer (rendered by AnnotationDialogs). */
export type DialogRequest =
  /** Create a tag, then apply it to `ids` (may be empty). */
  | { kind: "new-tag"; ids: number[] }
  /**
   * Create a folder, then add `ids` to it, or all the results of `query` when `fromSearch`. Without
   * `ids`, the dialog offers the kind (static or dynamic); `dynamic` is the kind selected at first.
   */
  | { kind: "new-folder"; ids: number[]; query: string | null; fromSearch: boolean; name: string; dynamic?: boolean }
  /** Edit the query of a dynamic folder (live count). */
  | { kind: "edit-query"; folderId: string }
  | { kind: "confirm-delete"; target: AnnotationKind; id: string };

/** Tag picker (popover) opened on `ids`, at window position (x, y). */
export interface TagPickerRequest {
  ids: number[];
  x: number;
  y: number;
}

export type SearchStatus = "idle" | "loading" | "ready" | "error";
/** Answer to the startup proposal of the local model (`close`: dismissed for this start only). */
export type ModelPromptAnswer = "later" | "never" | "close";
/** Answer to the update dialog (both store the version as `settings.updates.skipped`). */
export type UpdatePromptAnswer = "see" | "later";
/** A newer version announced by the startup check: its number, release page, and the running version. */
export interface UpdateAnnouncement {
  version: string;
  url: string;
  current: string;
}
/** Tab of the settings panel. */
export type SettingsSection = "general" | "ai" | "mcp" | "updates";
export type DetailStatus = "idle" | "loading" | "ready" | "error";

/** People directory of one mailbox, loaded page by page by `loadPeople`. */
export interface PeopleState {
  mailboxId: string;
  /** `loading` until the last page arrived; rows already loaded are shown meanwhile. */
  status: "loading" | "ready" | "error";
  /** Every person, most messages first (the order of the backend). */
  items: Person[];
  total: number;
  /** Last `people-progress` event of the computation, null before the first one. */
  progress: PeopleProgress | null;
  error: string | null;
}

export interface AppState {
  initialized: boolean;
  mailboxes: MailboxInfo[];
  activeMailboxId: string | null;

  query: string;
  /** Query matching the displayed results. */
  activeQuery: string;
  /** Identifier of the last search started (changes on every runSearch, even for the same query). */
  searchGen: number;
  sort: SortOrder;
  pageSize: number;
  results: MessageSummary[];
  total: number;
  highlightTerms: string[];
  /** Query warnings of the displayed results (translated by code when shown). */
  warnings: Warning[];
  tookMs: number;
  searchStatus: SearchStatus;
  searchError: string | null;
  loadingMore: boolean;

  selectedId: number | null;
  /** Multiple selection (contains `selectedId` when it is set). */
  selectedIds: number[];
  /** Anchor of a range selection (Shift+click). */
  anchorId: number | null;
  openId: number | null;
  detail: MessageDetail | null;
  detailStatus: DetailStatus;
  detailError: string | null;

  readerVisible: boolean;
  showRemoteImages: boolean;
  facetsOpen: boolean;
  toasts: Toast[];
  history: string[];
  recentPaths: string[];
  helpOpen: boolean;

  /** Persisted user settings (`get_settings` / `set_settings`). */
  settings: Settings;
  /** Language the UI is rendered in (`settings.language` resolved); components re-render when it changes. */
  lang: Lang;
  settingsOpen: boolean;
  /** Tab the settings panel shows: the last one of the session, General the first time. */
  settingsSection: SettingsSection;
  /** True when a caller opened the panel on `settingsSection`: its first control takes the focus, not the tab. */
  settingsSectionRequested: boolean;
  /** Version of the running app (`get_app_version`), loaded when the settings panel first opens. */
  appVersion: string | null;
  /** Last update check of the session: its result, "failed", or null before any check. */
  updateCheck: UpdateCheck | "failed" | null;
  /** A "Check now" request is running. */
  updateChecking: boolean;
  /** Update dialog shown: the newer version found by the startup check. */
  updatePrompt: UpdateAnnouncement | null;
  /** Announcement waiting for another modal to close (a single modal at a time). */
  pendingUpdate: UpdateAnnouncement | null;

  /** Tags and folders of the active mailbox (null until they are loaded). */
  annotations: AnnotationsView | null;
  dialog: DialogRequest | null;
  tagPicker: TagPickerRequest | null;
  /** Dynamic folders whose manual refresh is running. */
  refreshingFolderIds: string[];
  /** A `sync_dynamic_folders` call is running (a stale folder is about to be refreshed). */
  foldersSyncing: boolean;
  /** An export is being written (busy state). */
  exporting: boolean;

  /** Local model for meaning search (local model); null until loaded, or when the backend cannot tell. */
  modelStatus: ModelStatus | null;
  /** Last failure of a model command (install refused...), shown by the dialog and the settings. */
  modelError: AppError | null;
  /**
   * Dialog of the local model shown: the startup proposal, or the same dialog opened by the Meaning
   * button of the search bar while the model is not installed.
   */
  modelPromptOpen: boolean;
  /** Meaning toggle of the search bar: searches run in `hybrid` mode while the model is installed. */
  semantic: boolean;
  /**
   * Sort in use before the Meaning toggle switched to relevance: restored when it is turned off and
   * saved in the prefs instead of the forced relevance; null once the user picks a sort.
   */
  sortBeforeSemantic: SortOrder | null;
  /** Live preparation counts of the mailboxes being embedded (`embedding-progress`), by mailbox id. */
  embedding: Record<string, EmbeddingProgress>;

  /** People view shown instead of the message list and the reading pane. */
  peopleOpen: boolean;
  /** The message open is the source of a summary of the People view: a button goes back to it. */
  fromPeople: boolean;
  /** The notebook is shown in place of the list and the reading pane; `notebookStore.ts` has the notes. */
  notebookOpen: boolean;
  /** The message open is the source of a note: a button goes back to the notebook. */
  fromNotebook: boolean;
  /** Address of the person shown in the card. */
  peopleSelected: string | null;
  /** Filter typed above the table (applied on the client). */
  peopleFilter: string;
  peopleSort: PeopleSort;
  peopleOrder: PeopleOrder;
  people: PeopleState | null;
  /** Number of people of each mailbox whose directory was loaded in this session (sidebar). */
  peopleCounts: Record<string, number>;

  init(): Promise<void>;
  applyProgress(p: IndexingProgress): void;
  applyMailboxUpdate(m: MailboxInfo): void;
  /**
   * Opens what was picked, dropped or received through `open-files`: mbox files, .eml / .emlx
   * files, folders, .mbox.gz files and zip archives (the backend decides); several message files
   * together become one mailbox, several zip archives together one `open_archives` call.
   */
  openPaths(paths: readonly string[]): Promise<void>;
  openMailbox(path: string): Promise<void>;
  /** Several .eml / .emlx files opened at once: ONE mailbox (`open_messages`). */
  openMessages(paths: string[]): Promise<void>;
  /** One zip archive: its mbox entries are listed, then each one opens in turn as a mailbox (v0.8). */
  openArchive(path: string): Promise<void>;
  /** Several zip archives opened at once (`open_archives`): the parts of a split export are joined (v0.8). */
  openArchives(paths: string[]): Promise<void>;
  pickAndOpen(): Promise<void>;
  /** Folder picker, then the folder is imported as a mailbox. */
  pickFolderAndOpen(): Promise<void>;
  selectMailbox(id: string): void;
  removeMailbox(id: string): Promise<void>;
  /** Mailbox being made out of the zip archives, and those it replaces once it is ready. */
  join: { id: string; replaces: string[] } | null;
  /** Makes one mailbox out of every ready mailbox that comes from a zip archive or an mbox file. */
  joinArchives(): Promise<void>;
  reindexMailbox(id: string): Promise<void>;
  cancelIndexing(id: string): Promise<void>;

  setQuery(q: string): void;
  runSearch(query?: string): Promise<void>;
  loadMore(): Promise<void>;
  setSort(sort: SortOrder): void;
  addHistory(q: string): void;

  select(id: number | null): void;
  moveSelection(delta: number): Promise<void>;
  openMessage(id: number): Promise<void>;
  /** Opens the email behind a source of a summary of the People view. */
  openPersonSource(key: string): Promise<void>;
  openSelected(): void;
  closeMessage(): void;

  /** Click on a row: plain, with Cmd/Ctrl (`toggle`) or Shift (`range`). */
  clickRow(id: number, mods?: { toggle?: boolean; range?: boolean }): void;
  selectAll(): void;
  /** Reduces a multiple selection to the current message. */
  clearSelection(): void;
  /** Messages targeted by an action: the selection if `id` belongs to it (or is not given), otherwise `id`. */
  targetIds(id?: number | null): number[];

  loadAnnotations(): Promise<void>;
  /**
   * Picks up the annotation changes written outside the app (MCP server, contracts: "MCP server
   * (v0.4)"): reloads the tags and folders and, only if they changed, the displayed rows and the
   * open message. Silent: run on window focus, when the page becomes visible again, when a search
   * returns an unknown tag or folder id, and after a refused mutation.
   */
  syncAnnotations(): Promise<void>;
  // Annotation mutations: reject with an AppError (to be displayed by the caller, see `guard`).
  createTag(name: string, color: number): Promise<TagInfo>;
  updateTag(tagId: string, patch: { name?: string; color?: number }): Promise<void>;
  deleteTag(tagId: string): Promise<void>;
  createFolder(name: string, query?: string | null): Promise<FolderInfo>;
  renameFolder(folderId: string, name: string): Promise<void>;
  deleteFolder(folderId: string): Promise<void>;
  setTags(ids: readonly number[], add: readonly string[], remove: readonly string[]): Promise<void>;
  addToFolder(folderId: string, ids: readonly number[]): Promise<void>;
  removeFromFolder(folderId: string, ids: readonly number[]): Promise<void>;
  addSearchToFolder(folderId: string, query: string): Promise<void>;
  /** Creates a dynamic folder (saved search), filled with the results of `query`. */
  createDynamicFolder(name: string, query: string): Promise<FolderInfo>;
  /** Replaces the query of a dynamic folder (refreshed at once). */
  setFolderQuery(folderId: string, query: string): Promise<FolderInfo>;
  /**
   * Manual refresh of a dynamic folder: "folder refreshed" toast, or the refresh failure (returned
   * in `refresh_error`) as an error toast. Rejects with an AppError when the command fails.
   */
  refreshFolder(folderId: string): Promise<FolderInfo>;
  /**
   * Refreshes the stale dynamic folders of the active mailbox (`sync_dynamic_folders`), then the
   * rows and the open message when their messages changed. Requested after every annotation
   * change, every load of the annotations and every index refresh; requests made while a call runs
   * are coalesced into one more call. Silent (background).
   */
  syncDynamicFolders(): Promise<void>;
  /** Number of messages matching `query` in the active mailbox (live count of the query dialog). */
  previewQueryCount(query: string): Promise<QueryCount>;
  /**
   * Asks for a destination (save dialog proposing `baseName` with the format's extension), writes
   * the export, then shows a toast with the count, the path and a "Show in folder" action. Errors
   * are reported as a toast; null when cancelled or failed.
   */
  exportMessages(selection: ExportSelection, format: ExportFormat, baseName: string): Promise<ExportResult | null>;
  /** Shows an exported file in Finder / Explorer (errors reported). */
  revealExportedFile(path: string): Promise<void>;
  /** Runs `p` and shows its error, if any, as a toast; undefined on failure. */
  guard<T>(p: Promise<T>): Promise<T | undefined>;

  openDialog(d: DialogRequest): void;
  closeDialog(): void;
  openTagPicker(req: TagPickerRequest): void;
  closeTagPicker(): void;

  /** Copies an address to the clipboard ("Address copied" toast). */
  copyAddress(address: string, title?: string): Promise<void>;
  /** Copies the full summary of a person, without its marks. */
  copySummary(text: string): Promise<void>;
  /** Copies a note as it is, with its sources written out. */
  copyNote(text: string): Promise<void>;
  /** Link in an email: http(s) → browser, mailto: → address copied, other scheme → toast. */
  openLink(href: string | null | undefined): Promise<void>;

  toggleReader(): void;
  setShowRemoteImages(v: boolean): void;
  toggleFacets(): void;
  /** Adds the facet to the displayed query (AND), or removes it when the query has it; runs the search. */
  toggleFacet(f: Facet): Promise<void>;
  /** Removes the facet from the displayed query and runs the search (chip of an active filter). */
  removeFacet(f: Facet): Promise<void>;
  /** Replaces the month or year filter of the displayed query (null: every date). */
  setPeriod(f: Facet | null): Promise<void>;
  /** Removes every facet from the displayed query. */
  clearFacets(): Promise<void>;
  setHelpOpen(open: boolean): void;
  /** Loads the settings through the API and applies the language (startup, before the UI renders). */
  loadSettings(): Promise<void>;
  /** Applies the language at once, then stores it through the API (restored on failure). */
  setLanguage(language: Language): Promise<void>;
  /**
   * Applies an MCP policy change at once, then stores it through `set_settings` (the backend keeps
   * or generates the token). On failure the stored settings are restored and the error is returned
   * (not reported: the caller shows it where it belongs); null on success.
   */
  updateMcp(patch: McpPatch): Promise<AppError | null>;
  /** Asks the backend for a new MCP token; false (error reported) on failure. */
  regenerateMcpToken(): Promise<boolean>;
  /** Opens or closes the settings panel; `section` opens it on that tab, its first control focused. */
  setSettingsOpen(open: boolean, section?: SettingsSection): void;
  /** Shows another tab of the open settings panel (chosen by the user). */
  selectSettingsSection(section: SettingsSection): void;
  /** Turns the update check on or off through `set_settings` (error reported). */
  setUpdateCheck(on: boolean): Promise<void>;
  /** Checks for an update now; a failure is stored as "failed" (shown by the Updates tab), never reported. */
  checkForUpdate(): Promise<void>;
  /** Reads the last successful check of the session and the app version (when the settings panel opens). */
  loadUpdateStatus(): Promise<void>;
  /** Closes the update dialog and stores its version as skipped; `see` also opens the release page. */
  answerUpdatePrompt(action: UpdatePromptAnswer): Promise<void>;
  pushToast(kind: ToastKind, message: string, title?: string | null, action?: ToastAction): number;
  dismissToast(id: number): void;
  reportError(e: unknown): void;

  /** Reads the model status (silent: null when the backend cannot answer). */
  loadModelStatus(): Promise<void>;
  /** A new model status (command answer or `model-status` event): toasts on the end of an install. */
  applyModelStatus(status: ModelStatus): void;
  /** An `embedding-progress` event: kept while the job runs, dropped when it ends. */
  applyEmbeddingProgress(p: EmbeddingProgress): void;
  /**
   * Starts the download of the model; false when refused (the error is kept in `modelError`).
   * `fallback`: the user confirmed the larger download of the original model.
   */
  installModel(fallback?: boolean): Promise<boolean>;
  /** "Download again" after `model_unreadable`: the installed files are replaced. */
  reinstallModel(): Promise<boolean>;
  cancelModelInstall(): Promise<void>;
  /** Removes the model (and turns the Meaning toggle off). */
  uninstallModel(): Promise<void>;
  /** Stores whether the installation is proposed at startup, and the "Not now" delay (errors reported). */
  setModelPrompt(prompt: ModelPrompt, snoozedUntil?: number | null): Promise<void>;
  /** Closes the startup proposal: `later` postpones it by 7 days, `never` stores `never`. */
  answerModelPrompt(answer: ModelPromptAnswer): Promise<void>;
  /** Opens the dialog of the local model on request (Meaning button while the model is not installed). */
  showModelDialog(): void;
  /** Meaning toggle: on, the search runs in `hybrid` mode sorted by relevance. */
  setSemantic(on: boolean): void;

  /** Shows the People view of the active mailbox, loading its directory when needed. */
  openPeople(): void;
  closePeople(): void;
  openNotebook(): void;
  closeNotebook(): void;
  /**
   * Loads the whole directory of `mailboxId`, in pages of `PEOPLE_PAGE` until `total` is reached;
   * the rows are shown as they arrive. Filtering and sorting then happen on the client.
   */
  loadPeople(mailboxId: string): Promise<void>;
  selectPerson(address: string | null): void;
  setPeopleFilter(q: string): void;
  /** Sorts on `sort` (its default order); the same sort again flips the order. */
  setPeopleSort(sort: PeopleSort): void;
  /** Runs a search of the card on the selected person (history, search) and closes the view. */
  runPersonQuery(kind: "all" | "from" | "to" | "attachments"): void;
}

let searchSeq = 0;
let detailSeq = 0;
let toastSeq = 0;
let annotationsSeq = 0;
let settingsSeq = 0;
/** Update checks: a newer check (or a reset) makes the answers of older calls stale. */
let updateSeq = 0;
/** syncAnnotations in progress (focus and visibilitychange fire together). */
let syncing: Promise<void> | null = null;
/** syncDynamicFolders in progress, and whether another call was requested meanwhile. */
let folderSync: Promise<void> | null = null;
let folderSyncAgain = false;
/** The dialog of the model was shown during this start (the proposal comes at most once per start). */
let modelPromptShown = false;
let modelSeq = 0;
/** A newer `loadPeople` makes the pages of an older one stale. */
let peopleSeq = 0;
/** Delay between the end of `init()` and the startup update check (spec 6.3: about 5 s after load). */
const STARTUP_UPDATE_DELAY_MS = 5_000;
/** Timer of the scheduled startup update check, if any. */
let startupUpdateTimer: ReturnType<typeof setTimeout> | null = null;
/** The startup update check was sent during this start (it runs at most once). */
let startupUpdateSent = false;
/** A reset makes the answer of a startup check sent before it stale. */
let startupUpdateSeq = 0;

const LANGUAGES: readonly Language[] = ["system", "en", "fr"];
const DEFAULT_SETTINGS: Settings = { language: "system", mcp: DEFAULT_MCP, updates: DEFAULT_UPDATES };

function defaultSettings(): Settings {
  return { language: DEFAULT_SETTINGS.language, mcp: { ...DEFAULT_MCP, allowed_mailboxes: [] }, updates: { ...DEFAULT_UPDATES } };
}

/** Settings received from the backend, with any unknown value replaced by its default. */
function normalizeSettings(v: unknown): Settings {
  if (typeof v !== "object" || v === null) return defaultSettings();
  const o = v as { language?: unknown; mcp?: unknown; updates?: unknown };
  const language = LANGUAGES.find((l) => l === o.language) ?? DEFAULT_SETTINGS.language;
  return { language, mcp: normalizeMcp(o.mcp), updates: normalizeUpdates(o.updates) };
}

/** Switches `t`, the Intl locale and `<html lang>` to the language of `settings`; returns it. */
function applyLanguage(settings: Settings): Lang {
  const lang = resolveLanguage(settings.language);
  setLang(lang, localeFor(lang));
  return lang;
}
function loadSemantic(): boolean {
  try {
    return window.sessionStorage.getItem(KEY_SEMANTIC) === "1";
  } catch {
    return false;
  }
}

function saveSemantic(on: boolean): void {
  try {
    if (on) window.sessionStorage.setItem(KEY_SEMANTIC, "1");
    else window.sessionStorage.removeItem(KEY_SEMANTIC);
  } catch {
    // storage unavailable: the toggle lasts until the page is reloaded
  }
}

const MODEL_STATES: ReadonlySet<string> = new Set(["not_installed", "downloading", "verifying", "installed", "failed"]);

/** A model status from the backend, or null when it does not have the expected shape. */
function normalizeModelStatus(v: unknown): ModelStatus | null {
  if (typeof v !== "object" || v === null) return null;
  const o = v as Partial<Record<keyof ModelStatus, unknown>>;
  if (typeof o.state !== "string" || !MODEL_STATES.has(o.state)) return null;
  const num = (x: unknown) => (typeof x === "number" && Number.isFinite(x) && x >= 0 ? x : 0);
  return {
    state: o.state as ModelStatus["state"],
    model_id: typeof o.model_id === "string" ? o.model_id : "",
    download_bytes: num(o.download_bytes),
    bytes_done: num(o.bytes_done),
    installed_at: typeof o.installed_at === "number" ? o.installed_at : null,
    error: o.error ? toAppError(o.error) : null,
    fallback_available: o.fallback_available === true,
    prompt: o.prompt === "never" ? "never" : "ask",
    snoozed_until: typeof o.snoozed_until === "number" ? o.snoozed_until : null,
    model_dir: typeof o.model_dir === "string" && o.model_dir ? o.model_dir : null,
  };
}

const busyModel = (s: ModelStatus | null) => s?.state === "downloading" || s?.state === "verifying";

/** Search mode of the store: `hybrid` while the Meaning toggle is on and the model is installed. */
function searchMode(s: Pick<AppState, "semantic" | "modelStatus">): SearchMode | undefined {
  return s.semantic && s.modelStatus?.state === "installed" ? "hybrid" : undefined;
}

/** `search` call with the mode only when it is not the default (keyword). */
function callSearch(
  api: Awaited<ReturnType<typeof getApi>>,
  mailboxId: string,
  query: string,
  offset: number,
  limit: number,
  sort: SortOrder,
  mode: SearchMode | undefined,
): Promise<SearchResponse> {
  return mode ? api.search(mailboxId, query, offset, limit, sort, mode) : api.search(mailboxId, query, offset, limit, sort);
}

/** Mailboxes whose automatic rebuild was requested and has not answered yet. */
const autoRebuilding = new Set<string>();

function savePrefs(
  s: Pick<AppState, "readerVisible" | "sort" | "sortBeforeSemantic" | "showRemoteImages" | "activeMailboxId" | "facetsOpen">,
) {
  const prefs: Prefs = {
    readerVisible: s.readerVisible,
    // the relevance sort forced by the Meaning toggle is not a preference of the user
    sort: s.sortBeforeSemantic ?? s.sort,
    showRemoteImages: s.showRemoteImages,
    lastMailboxId: s.activeMailboxId,
    facetsOpen: s.facetsOpen,
  };
  saveJson(KEY_PREFS, prefs);
}

function upsert(list: MailboxInfo[], m: MailboxInfo): MailboxInfo[] {
  const i = list.findIndex((x) => x.id === m.id);
  if (i === -1) return [...list, m];
  const next = list.slice();
  next[i] = m;
  return next;
}

/**
 * Adds the answer of an opening or a reindexing. A small mailbox may be indexed before this answer
 * arrives: its `mailbox-updated` event, received since `before`, is then newer than the answer.
 */
function upsertOpened(before: MailboxInfo[], list: MailboxInfo[], info: MailboxInfo): MailboxInfo[] {
  const known = list.find((m) => m.id === info.id);
  const updated = known !== undefined && known !== before.find((m) => m.id === info.id);
  if (updated && info.status === "indexing" && known.status !== "indexing") return list;
  return upsert(list, info);
}

const emptyResults = {
  results: [] as MessageSummary[],
  total: 0,
  highlightTerms: [] as string[],
  warnings: [] as Warning[],
  tookMs: 0,
  searchStatus: "idle" as SearchStatus,
  searchError: null as string | null,
  loadingMore: false,
  selectedId: null as number | null,
  selectedIds: [] as number[],
  anchorId: null as number | null,
  openId: null as number | null,
  detail: null as MessageDetail | null,
  detailStatus: "idle" as DetailStatus,
  detailError: null as string | null,
};

function initialData() {
  const prefs = loadPrefs();
  return {
    initialized: false,
    mailboxes: [] as MailboxInfo[],
    join: null as { id: string; replaces: string[] } | null,
    activeMailboxId: null as string | null,
    query: "",
    activeQuery: "",
    searchGen: 0,
    sort: prefs.sort,
    pageSize: PAGE_SIZE,
    ...emptyResults,
    readerVisible: prefs.readerVisible,
    showRemoteImages: prefs.showRemoteImages,
    facetsOpen: prefs.facetsOpen,
    toasts: [] as Toast[],
    history: loadJson<string[]>(KEY_HISTORY, [], isStringArray).slice(0, 10),
    recentPaths: loadJson<string[]>(KEY_RECENT, [], isStringArray).slice(0, RECENT_MAX),
    helpOpen: false,
    settings: defaultSettings(),
    lang: getLang(),
    settingsOpen: false,
    settingsSection: "general" as SettingsSection,
    settingsSectionRequested: false,
    appVersion: null as string | null,
    updateCheck: null as UpdateCheck | "failed" | null,
    updateChecking: false,
    updatePrompt: null as UpdateAnnouncement | null,
    pendingUpdate: null as UpdateAnnouncement | null,
    annotations: null as AnnotationsView | null,
    dialog: null as DialogRequest | null,
    tagPicker: null as TagPickerRequest | null,
    refreshingFolderIds: [] as string[],
    foldersSyncing: false,
    exporting: false,
    modelStatus: null as ModelStatus | null,
    modelError: null as AppError | null,
    modelPromptOpen: false,
    semantic: loadSemantic(),
    sortBeforeSemantic: null as SortOrder | null,
    embedding: {} as Record<string, EmbeddingProgress>,
    peopleOpen: false,
    fromPeople: false,
    notebookOpen: false,
    fromNotebook: false,
    peopleSelected: null as string | null,
    peopleFilter: "",
    peopleSort: "messages" as PeopleSort,
    peopleOrder: "desc" as PeopleOrder,
    people: null as PeopleState | null,
    peopleCounts: {} as Record<string, number>,
  };
}

/** Applies `fn` to the loaded summaries (list, open message and its thread). */
function patchSummaries(s: AppState, fn: (m: MessageSummary) => MessageSummary) {
  const results = s.results.map(fn);
  const detail = s.detail ? { ...s.detail, summary: fn(s.detail.summary), thread: s.detail.thread.map(fn) } : null;
  return { results, detail };
}

function withIds(list: readonly string[], add: readonly string[], remove: readonly string[]): string[] {
  const out = list.filter((x) => !remove.includes(x));
  for (const a of add) if (!out.includes(a) && !remove.includes(a)) out.push(a);
  return out;
}

export const useStore = create<AppState>()((set, get) => ({
  ...initialData(),

  async init() {
    try {
      const api = await getApi();
      // the model status decides the search mode of the first search; it never fails
      const [mailboxes] = await Promise.all([api.listMailboxes(), get().loadModelStatus()]);
      const last = loadPrefs().lastMailboxId;
      // A mailbox already being indexed at load time was opened when the app was launched
      // (double-click on an .mbox file, command-line argument): that is the one the user wants to
      // see, not the last one viewed. Mailboxes restored from the registry are never being indexed
      // (they are ready, stale or missing).
      const active =
        mailboxes.find((m) => m.status === "indexing") ??
        mailboxes.find((m) => m.id === last) ??
        mailboxes.find((m) => m.status === "ready") ??
        mailboxes[0] ??
        null;
      // An opening (`open-files` released by this first list_mailboxes) may have completed
      // meanwhile: do not overwrite the added mailbox or the selection it made.
      const opened = get();
      const merged = opened.mailboxes.reduce(upsert, mailboxes);
      if (opened.activeMailboxId !== null) {
        set({ mailboxes: merged, initialized: true });
        maybeProposeModel(merged.length > 0);
        return;
      }
      set({ mailboxes: merged, activeMailboxId: active?.id ?? null, initialized: true });
      maybeProposeModel(merged.length > 0);
      if (active?.status === "ready") await get().runSearch();
      else if (active) autoRebuild(active);
    } catch (e) {
      set({ initialized: true });
      get().reportError(e);
    } finally {
      scheduleStartupUpdateCheck();
    }
  },

  applyProgress(p) {
    set((s) => ({
      mailboxes: s.mailboxes.map((m) =>
        m.id === p.mailbox_id ? { ...m, progress: p, status: m.status === "ready" ? m.status : "indexing" } : m,
      ),
    }));
  },

  applyMailboxUpdate(m) {
    const prev = get().mailboxes.find((x) => x.id === m.id);
    set((s) => ({ mailboxes: upsert(s.mailboxes, m) }));
    followNewIndex(prev, m);
    if (get().join?.id === m.id) {
      if (m.status === "ready") void finishJoin();
      // failed or cancelled: the separate mailboxes stay
      else if (m.status !== "indexing") set({ join: null });
    }
    if (prev?.status === "indexing" && m.status === "ready") {
      get().pushToast("success", t("toast.indexed", { name: m.name, count: m.message_count }));
    }
    // a user who had no mailbox at start (or none ready) gets the proposal once one is ready
    if (m.status === "ready" && prev?.status !== "ready") maybeProposeModel(true);
    const s = get();
    if (!s.activeMailboxId) {
      s.selectMailbox(m.id);
      return;
    }
    if (m.id === s.activeMailboxId && m.status === "ready" && prev?.status !== "ready") {
      // new index: annotation keys are resolved again (messages added or removed), and so are
      // the sidebar counters (the load then syncs the dynamic folders)
      void s.loadAnnotations();
      void s.runSearch();
    } else if (m.id === s.activeMailboxId && m.status === "ready" && prev && prev.indexed_at !== m.indexed_at) {
      // a ready mailbox reindexed in place: new index generation, the dynamic folders are stale
      void s.syncDynamicFolders();
    }
  },

  async openPaths(paths) {
    // one request at a time, in order: the opening queue of the dialog, a drop or `open-files`
    for (const request of planOpen(paths)) {
      if (request.type === "path") await get().openMailbox(request.path);
      else if (request.type === "messages") await get().openMessages(request.paths);
      else if (request.type === "archive") await get().openArchive(request.path);
      else await get().openArchives(request.paths);
    }
  },

  async openMailbox(path) {
    // a .mbox.gz file is extracted inside the indexing job (phase `extracting` of the panel)
    try {
      const api = await getApi();
      const before = get().mailboxes;
      const info = await api.openMailbox(path);
      addRecent(info.path);
      set((s) => ({ mailboxes: upsertOpened(before, s.mailboxes, info) }));
      get().selectMailbox(info.id);
    } catch (e) {
      get().reportError(e);
    }
  },

  async openArchive(path) {
    let entries: (string | undefined)[];
    try {
      const listing = await (await getApi()).listArchive(path);
      // two parts of one split export in this archive: joined like archives opened together
      const keys = listing.entries.flatMap((e) => splitPart(path, e.name)?.key ?? []);
      if (new Set(keys).size < keys.length) {
        if (await openArchivesWith([path])) addRecent(path);
        return;
      }
      // no mbox entry: opening the archive itself gets the backend's own refusal
      entries = listing.entries.length > 0 ? listing.entries.map((e) => e.name) : [undefined];
    } catch (e) {
      get().reportError(e);
      return;
    }
    let opened = false;
    for (const entry of entries) {
      try {
        const api = await getApi();
        const before = get().mailboxes;
        const info = entry === undefined ? await api.openMailbox(path) : await api.openMailbox(path, entry);
        set((s) => ({ mailboxes: upsertOpened(before, s.mailboxes, info) }));
        get().selectMailbox(info.id);
        opened = true;
      } catch (e) {
        // a failed entry does not stop the next ones
        get().reportError(e);
      }
    }
    // a recent entry reopens the whole archive (every entry), whatever the mailbox paths
    if (opened) addRecent(path);
  },

  async openArchives(paths) {
    // not a recent entry: one of these archives reopened alone would be one part of an export
    await openArchivesWith(paths);
  },

  async openMessages(paths) {
    try {
      const api = await getApi();
      const before = get().mailboxes;
      const info = await api.openMessages(paths);
      // not a recent entry: its path is the common folder, whose opening would import the whole
      // folder instead of the files picked together
      set((s) => ({ mailboxes: upsertOpened(before, s.mailboxes, info) }));
      get().selectMailbox(info.id);
    } catch (e) {
      get().reportError(e);
    }
  },

  async pickAndOpen() {
    try {
      const api = await getApi();
      await get().openPaths(await api.pickMailFiles());
    } catch (e) {
      get().reportError(e);
    }
  },

  async pickFolderAndOpen() {
    try {
      const api = await getApi();
      const folder = await api.pickFolder();
      if (folder) await get().openMailbox(folder);
    } catch (e) {
      get().reportError(e);
    }
  },

  selectMailbox(id) {
    searchSeq++;
    detailSeq++;
    annotationsSeq++;
    // A search belongs to the mailbox it was typed for: kept, it would show the next one as empty.
    const cleared = id === get().activeMailboxId ? {} : { query: "", activeQuery: "" };
    set({ activeMailboxId: id, notebookOpen: false, ...cleared, ...emptyResults, annotations: null, dialog: null, tagPicker: null });
    savePrefs(get());
    const mb = get().mailboxes.find((m) => m.id === id);
    if (mb?.status === "ready") void get().runSearch();
    else if (mb) autoRebuild(mb);
    // the People view stays open on the new mailbox
    if (get().peopleOpen && get().people?.mailboxId !== id) {
      if (mb?.status === "ready") void get().loadPeople(id);
      else dropPeople();
    }
  },

  async joinArchives() {
    const ids = joinableArchives(get().mailboxes).map((m) => m.id);
    if (ids.length < 2 || get().join) return;
    try {
      const info = await (await getApi()).joinArchives(ids, t("join.name"));
      // a small mailbox may be ready before this answer
      const known = get().mailboxes.find((m) => m.id === info.id);
      if (known?.status !== "ready") set((s) => ({ mailboxes: upsert(s.mailboxes, info) }));
      set({ join: { id: info.id, replaces: ids.filter((id) => id !== info.id) } });
      get().selectMailbox(info.id);
      if ((known ?? info).status === "ready") await finishJoin();
    } catch (e) {
      get().reportError(e);
    }
  },

  async removeMailbox(id) {
    const mb = get().mailboxes.find((m) => m.id === id);
    try {
      const api = await getApi();
      await api.removeMailbox(id);
    } catch (e) {
      get().reportError(e);
      return;
    }
    const mailboxes = get().mailboxes.filter((m) => m.id !== id);
    set({ mailboxes });
    // The backend unshares the removed mailbox from the MCP server: reload the settings so a
    // stale allowed_mailboxes list is never sent back on the next change.
    await get().loadSettings();
    if (mb) get().pushToast("info", t("toast.removed", { name: mb.name }));
    if (get().activeMailboxId === id) {
      const next = mailboxes.find((m) => m.status === "ready") ?? mailboxes[0];
      if (next) get().selectMailbox(next.id);
      else {
        searchSeq++;
        annotationsSeq++;
        set({ activeMailboxId: null, ...emptyResults, annotations: null, dialog: null, tagPicker: null });
        savePrefs(get());
      }
    }
  },

  async reindexMailbox(id) {
    try {
      const api = await getApi();
      const before = get().mailboxes;
      const answer = await api.reindexMailbox(id);
      const prev = get().mailboxes.find((x) => x.id === id);
      set((s) => ({ mailboxes: upsertOpened(before, s.mailboxes, answer) }));
      const info = get().mailboxes.find((x) => x.id === id) ?? answer;
      followNewIndex(prev, info);
      if (get().activeMailboxId === id) {
        searchSeq++;
        detailSeq++;
        set({ ...emptyResults });
        if (info.status === "ready") void get().runSearch();
      }
    } catch (e) {
      get().reportError(e);
    }
  },

  async cancelIndexing(id) {
    const mb = get().mailboxes.find((m) => m.id === id);
    try {
      const api = await getApi();
      await api.cancelIndexing(id);
      if (mb) get().pushToast("info", t("toast.cancelled", { name: mb.name }));
    } catch (e) {
      get().reportError(e);
    }
  },

  setQuery(q) {
    set({ query: q });
  },

  async runSearch(query) {
    // a search typed (or picked) by the user shows its results: the People view closes
    if (query !== undefined) set({ query, peopleOpen: false, notebookOpen: false });
    const s = get();
    const mailboxId = s.activeMailboxId;
    if (!mailboxId) return;
    const q = (query ?? s.query).trim();
    const seq = ++searchSeq;
    set({ searchStatus: "loading", searchError: null, activeQuery: q, loadingMore: false, searchGen: seq });
    if (get().annotations?.mailbox_id !== mailboxId) void get().loadAnnotations();
    try {
      const api = await getApi();
      const r = await callSearch(api, mailboxId, q, 0, get().pageSize, get().sort, searchMode(get()));
      if (seq !== searchSeq) return;
      const openId = get().openId;
      const selectedId = openId !== null && r.items.some((m) => m.id === openId) ? openId : null;
      set({
        results: r.items,
        total: r.total,
        highlightTerms: r.highlight_terms,
        warnings: r.warnings,
        tookMs: r.took_ms,
        searchStatus: "ready",
        selectedId,
        selectedIds: selectedId !== null ? [selectedId] : [],
        anchorId: selectedId,
      });
      syncIfUnknown(r.items);
    } catch (e) {
      if (seq !== searchSeq) return;
      set({ searchStatus: "error", searchError: errorMessage(e), results: [], total: 0, warnings: [] });
    }
  },

  async loadMore() {
    const s = get();
    if (!s.activeMailboxId || s.loadingMore || s.searchStatus !== "ready" || s.results.length >= s.total) return;
    const seq = searchSeq;
    const mailboxId = s.activeMailboxId;
    set({ loadingMore: true });
    try {
      const api = await getApi();
      const r = await callSearch(api, mailboxId, s.activeQuery, s.results.length, s.pageSize, s.sort, searchMode(s));
      if (seq !== searchSeq) return;
      set((cur) => {
        const seen = new Set(cur.results.map((m) => m.id));
        return {
          results: [...cur.results, ...r.items.filter((m) => !seen.has(m.id))],
          total: r.total,
          loadingMore: false,
        };
      });
      syncIfUnknown(r.items);
    } catch (e) {
      if (seq !== searchSeq) return;
      set({ loadingMore: false });
      get().reportError(e);
    }
  },

  setSort(sort) {
    set({ sort, sortBeforeSemantic: null });
    savePrefs(get());
    void get().runSearch();
  },

  addHistory(q) {
    const history = pushHistory(get().history, q);
    if (history === get().history) return;
    saveJson(KEY_HISTORY, history);
    set({ history });
  },

  select(id) {
    const s = get();
    set({ selectedId: id, selectedIds: id === null ? [] : [id], anchorId: id });
    if (id !== null && (s.readerVisible || s.openId !== null)) void s.openMessage(id);
  },

  async moveSelection(delta) {
    const s = get();
    if (s.results.length === 0) return;
    const current = s.selectedId === null ? -1 : s.results.findIndex((m) => m.id === s.selectedId);
    let index = current === -1 ? (delta > 0 ? 0 : s.results.length - 1) : current + delta;
    if (index >= s.results.length) {
      if (s.results.length < s.total) {
        await s.loadMore();
      }
      index = Math.min(index, get().results.length - 1);
    }
    index = Math.max(0, index);
    const next = get().results[index];
    if (next && next.id !== get().selectedId) get().select(next.id);
    // prefetch the next page when approaching the end
    if (index >= get().results.length - 5) void get().loadMore();
  },

  async openMessage(id) {
    const mailboxId = get().activeMailboxId;
    if (!mailboxId) return;
    const seq = ++detailSeq;
    const cur = get();
    const inResults = cur.results.some((m) => m.id === id);
    set({
      openId: id,
      fromPeople: false,
      notebookOpen: false,
      fromNotebook: false,
      selectedId: inResults ? id : cur.selectedId,
      // opening a message outside the multiple selection replaces it
      ...(inResults && !cur.selectedIds.includes(id) ? { selectedIds: [id], anchorId: id } : {}),
      detailStatus: "loading",
      detailError: null,
    });
    try {
      const api = await getApi();
      const detail = await api.getMessage(mailboxId, id);
      if (seq !== detailSeq) return;
      set({ detail, detailStatus: "ready" });
    } catch (e) {
      if (seq !== detailSeq) return;
      set({ detail: null, detailStatus: "error", detailError: errorMessage(e) });
    }
  },

  async openPersonSource(key) {
    const mailboxId = get().activeMailboxId;
    if (!mailboxId) return;
    try {
      const id = await (await getApi()).personSource(mailboxId, key);
      if (get().activeMailboxId !== mailboxId) return;
      if (id === null) {
        get().pushToast("info", t("source.gone"));
        return;
      }
      get().closePeople();
      void get().openMessage(id);
      set({ fromPeople: true });
    } catch (e) {
      get().reportError(e);
    }
  },

  openSelected() {
    const id = get().selectedId;
    if (id !== null) void get().openMessage(id);
  },

  closeMessage() {
    detailSeq++;
    set({ openId: null, fromPeople: false, fromNotebook: false, detail: null, detailStatus: "idle", detailError: null });
  },

  clickRow(id, mods = {}) {
    const s = get();
    const ids = s.results.map((m) => m.id);
    if (mods.range && s.anchorId !== null) {
      const a = ids.indexOf(s.anchorId);
      const b = ids.indexOf(id);
      if (a >= 0 && b >= 0) {
        const [lo, hi] = a < b ? [a, b] : [b, a];
        set({ selectedIds: ids.slice(lo, hi + 1), selectedId: id });
        return;
      }
    }
    if (mods.toggle || mods.range) {
      const base = s.selectedIds.length > 0 ? s.selectedIds : s.selectedId !== null ? [s.selectedId] : [];
      const has = base.includes(id);
      const next = has ? base.filter((x) => x !== id) : [...base, id];
      set({ selectedIds: next, anchorId: id, selectedId: has ? (next[next.length - 1] ?? null) : id });
      return;
    }
    s.select(id);
  },

  selectAll() {
    const s = get();
    if (s.results.length === 0) return;
    set({ selectedIds: s.results.map((m) => m.id), selectedId: s.selectedId ?? s.results[0]?.id ?? null });
  },

  clearSelection() {
    const id = get().selectedId;
    set({ selectedIds: id !== null ? [id] : [], anchorId: id });
  },

  targetIds(id) {
    const s = get();
    if (id !== undefined && id !== null) return s.selectedIds.includes(id) ? [...s.selectedIds] : [id];
    if (s.selectedIds.length > 0) return [...s.selectedIds];
    return s.selectedId !== null ? [s.selectedId] : [];
  },

  async loadAnnotations() {
    const mailboxId = get().activeMailboxId;
    if (!mailboxId) return;
    const seq = ++annotationsSeq;
    try {
      const view = await (await getApi()).getAnnotations(mailboxId);
      if (seq !== annotationsSeq || get().activeMailboxId !== mailboxId) return;
      set({ annotations: view });
    } catch (e) {
      if (seq !== annotationsSeq) return;
      get().reportError(e);
      return;
    }
    void get().syncDynamicFolders();
  },

  async syncAnnotations() {
    if (syncing) return syncing;
    const run = async () => {
      const mailboxId = get().activeMailboxId;
      // not loaded yet: the running search loads them
      if (!mailboxId || get().annotations?.mailbox_id !== mailboxId) return;
      const seq = ++annotationsSeq;
      let view: AnnotationsView;
      try {
        view = await (await getApi()).getAnnotations(mailboxId);
      } catch {
        // background refresh: the next user action reports a backend that does not answer
        return;
      }
      if (seq !== annotationsSeq || get().activeMailboxId !== mailboxId) return;
      // an outside change (MCP server) may make dynamic folders stale
      void get().syncDynamicFolders();
      if (sameView(view, get().annotations)) return;
      set({ annotations: view });
      // assignments changed: the tag dots, the reader chips and a `tag:`/`folder:` view follow
      await Promise.all([refreshActiveSearch(), refreshOpenMessage()]);
    };
    syncing = run().finally(() => {
      syncing = null;
    });
    return syncing;
  },

  async createTag(name, color) {
    const before = new Set(get().annotations?.tags.map((x) => x.id) ?? []);
    const view = await mutateAnnotations((api, id) => api.createTag(id, name, color));
    const tag = view?.tags.find((x) => !before.has(x.id)) ?? view?.tags.find((x) => x.name === name.trim());
    if (!tag) throw toAppError(t("error.annotationsChanged"));
    return tag;
  },

  async updateTag(tagId, patch) {
    const old = get().annotations?.tags.find((x) => x.id === tagId);
    const view = await mutateAnnotations((api, id) => api.updateTag(id, tagId, patch));
    const renamed = view?.tags.find((x) => x.id === tagId);
    if (old && renamed && renamed.name !== old.name) followRename("tag", old.name, renamed.name);
  },

  async deleteTag(tagId) {
    const old = get().annotations?.tags.find((x) => x.id === tagId);
    const view = await mutateAnnotations((api, id) => api.deleteTag(id, tagId));
    if (!view) return;
    set((s) => patchSummaries(s, (m) => (m.tag_ids.includes(tagId) ? { ...m, tag_ids: m.tag_ids.filter((x) => x !== tagId) } : m)));
    if (old) followDelete("tag", old.name);
  },

  async createFolder(name, query = null) {
    const before = new Set(get().annotations?.folders.map((x) => x.id) ?? []);
    const view = await mutateAnnotations((api, id) => api.createFolder(id, name, query));
    const folder = view?.folders.find((x) => !before.has(x.id)) ?? view?.folders.find((x) => x.name === name.trim());
    if (!folder) throw toAppError(t("error.annotationsChanged"));
    return folder;
  },

  async renameFolder(folderId, name) {
    const old = get().annotations?.folders.find((x) => x.id === folderId);
    const view = await mutateAnnotations((api, id) => api.renameFolder(id, folderId, name));
    const renamed = view?.folders.find((x) => x.id === folderId);
    if (old && renamed && renamed.name !== old.name) followRename("folder", old.name, renamed.name);
  },

  async deleteFolder(folderId) {
    const old = get().annotations?.folders.find((x) => x.id === folderId);
    const view = await mutateAnnotations((api, id) => api.deleteFolder(id, folderId));
    if (!view) return;
    set((s) =>
      patchSummaries(s, (m) => (m.folder_ids.includes(folderId) ? { ...m, folder_ids: m.folder_ids.filter((x) => x !== folderId) } : m)),
    );
    if (old) followDelete("folder", old.name);
  },

  async setTags(ids, add, remove) {
    if (ids.length === 0) return;
    const view = await mutateAnnotations((api, id) => api.setMessageTags(id, [...ids], [...add], [...remove]));
    if (!view) return;
    const wanted = new Set(ids);
    set((s) => patchSummaries(s, (m) => (wanted.has(m.id) ? { ...m, tag_ids: withIds(m.tag_ids, add, remove) } : m)));
    if (queryMentions(get().activeQuery, "tag")) await refreshActiveSearch();
  },

  async addToFolder(folderId, ids) {
    if (ids.length === 0) return;
    const view = await mutateAnnotations((api, id) => api.addToFolder(id, folderId, [...ids]));
    if (!view) return;
    const wanted = new Set(ids);
    set((s) => patchSummaries(s, (m) => (wanted.has(m.id) ? { ...m, folder_ids: withIds(m.folder_ids, [folderId], []) } : m)));
    if (queryMentions(get().activeQuery, "folder")) await refreshActiveSearch();
  },

  async removeFromFolder(folderId, ids) {
    if (ids.length === 0) return;
    const view = await mutateAnnotations((api, id) => api.removeFromFolder(id, folderId, [...ids]));
    if (!view) return;
    const wanted = new Set(ids);
    set((s) => patchSummaries(s, (m) => (wanted.has(m.id) ? { ...m, folder_ids: withIds(m.folder_ids, [], [folderId]) } : m)));
    // `folder:` view (alone or combined): removed messages may no longer match it
    if (queryMentions(get().activeQuery, "folder")) await refreshActiveSearch();
  },

  async addSearchToFolder(folderId, query) {
    const view = await mutateAnnotations((api, id) => api.addSearchToFolder(id, folderId, query));
    if (!view) return;
    // the displayed results are those of this query: all of them are now in the folder
    if (query.trim() === get().activeQuery) {
      set((s) => patchSummaries(s, (m) => ({ ...m, folder_ids: withIds(m.folder_ids, [folderId], []) })));
    }
    if (queryMentions(get().activeQuery, "folder")) await refreshActiveSearch();
  },

  async createDynamicFolder(name, query) {
    const folder = await folderCommand((api, id) => api.createDynamicFolder(id, name, query));
    // a `folder:` term naming it now resolves
    if (folder && queryMentions(get().activeQuery, "folder")) await refreshActiveSearch();
    if (!folder) throw toAppError(t("error.annotationsChanged"));
    return folder;
  },

  async setFolderQuery(folderId, query) {
    const folder = await folderCommand((api, id) => api.setFolderQuery(id, folderId, query));
    if (!folder) throw toAppError(t("error.annotationsChanged"));
    await followFolderRefresh();
    return folder;
  },

  async refreshFolder(folderId) {
    set((s) => ({ refreshingFolderIds: [...s.refreshingFolderIds.filter((x) => x !== folderId), folderId] }));
    try {
      const folder = await folderCommand((api, id) => api.refreshDynamicFolder(id, folderId));
      if (!folder) throw toAppError(t("error.annotationsChanged"));
      // a failed refresh is not an error of the command: it comes back in `refresh_error`
      if (folder.refresh_error) get().reportError({ kind: "other", ...folder.refresh_error });
      else get().pushToast("success", tn("toast.folderRefreshed", folder.count, { name: folder.name }));
      await followFolderRefresh();
      return folder;
    } finally {
      set((s) => ({ refreshingFolderIds: s.refreshingFolderIds.filter((x) => x !== folderId) }));
    }
  },

  syncDynamicFolders() {
    if (folderSync) {
      folderSyncAgain = true;
      return folderSync;
    }
    const loop = async () => {
      do {
        folderSyncAgain = false;
        await runFolderSync();
      } while (folderSyncAgain);
    };
    set({ foldersSyncing: true });
    folderSync = loop().finally(() => {
      folderSync = null;
      set({ foldersSyncing: false });
    });
    return folderSync;
  },

  async previewQueryCount(query) {
    const mailboxId = get().activeMailboxId;
    if (!mailboxId) return { total: 0, warnings: [] };
    return (await getApi()).previewQueryCount(mailboxId, query);
  },

  async exportMessages(selection, format, baseName) {
    const mailboxId = get().activeMailboxId;
    if (!mailboxId || get().exporting) return null;
    try {
      const api = await getApi();
      const path = await api.pickExportPath(exportFileName(baseName, format), format);
      if (!path) return null;
      set({ exporting: true });
      const r = await api.exportMessagesToFile(mailboxId, selection, format, path);
      get().pushToast("success", t("toast.exportedPath", { path: r.path }), tn("toast.exported", r.messages), {
        label: t("toast.reveal"),
        run: () => void get().revealExportedFile(r.path),
      });
      return r;
    } catch (e) {
      get().reportError(e);
      return null;
    } finally {
      set({ exporting: false });
    }
  },

  async revealExportedFile(path) {
    try {
      await (await getApi()).revealExportedFile(path);
    } catch (e) {
      get().reportError(e);
    }
  },

  async guard(p) {
    try {
      return await p;
    } catch (e) {
      get().reportError(e);
      return undefined;
    }
  },

  openDialog(d) {
    set({ dialog: d, tagPicker: null });
  },

  closeDialog() {
    set({ dialog: null });
  },

  openTagPicker(req) {
    if (req.ids.length === 0) return;
    set({ tagPicker: req });
  },

  closeTagPicker() {
    set({ tagPicker: null });
  },

  async copyAddress(address, title = t("toast.copied")) {
    // whatever the source (headers, body, mailto-requested): no CR/LF or invisible character copied
    const value = cleanAddress(address);
    if (!value) return;
    try {
      await (await getApi()).copyText(value);
      get().pushToast("success", value, title);
    } catch (e) {
      get().reportError(e);
    }
  },

  async copySummary(text) {
    try {
      await (await getApi()).copyText(text.replace(/\n## /g, "\n\n").replace(/^## /, "").trim());
      get().pushToast("success", t("people.full.copied"));
    } catch (e) {
      get().reportError(e);
    }
  },

  async copyNote(text) {
    try {
      await (await getApi()).copyText(text);
      get().pushToast("success", t("notebook.copied"));
    } catch (e) {
      get().reportError(e);
    }
  },

  async openLink(href) {
    const mail = mailtoAddress(href);
    if (mail) {
      await get().copyAddress(mail);
      return;
    }
    const url = httpUrl(href);
    if (url) {
      try {
        await (await getApi()).openExternal(url);
      } catch (e) {
        get().reportError(e);
      }
      return;
    }
    // anchor or relative link: silently ignored; unsupported explicit scheme: reported
    if (href && hasExplicitScheme(href)) get().pushToast("info", t("toast.unsupportedLink"));
  },

  openPeople() {
    const s = get();
    const id = s.activeMailboxId;
    if (!id) return;
    set({ peopleOpen: true, fromPeople: false, notebookOpen: false, fromNotebook: false });
    const ready = s.mailboxes.find((m) => m.id === id)?.status === "ready";
    if (ready && (s.people?.mailboxId !== id || s.people.status === "error")) void s.loadPeople(id);
  },

  closePeople() {
    set({ peopleOpen: false });
  },

  openNotebook() {
    set({ notebookOpen: true, peopleOpen: false, fromPeople: false, fromNotebook: false });
  },

  closeNotebook() {
    set({ notebookOpen: false });
  },

  async loadPeople(mailboxId) {
    const seq = ++peopleSeq;
    const changed = get().people?.mailboxId !== mailboxId;
    set({
      people: { mailboxId, status: "loading", items: [], total: 0, progress: null, error: null },
      ...(changed ? { peopleSelected: null } : {}),
    });
    try {
      const api = await getApi();
      const items: Person[] = [];
      let total = 0;
      for (;;) {
        const page = await api.getPeople(mailboxId, { sort: "messages", order: "desc", offset: items.length, limit: PEOPLE_PAGE });
        if (seq !== peopleSeq) return;
        items.push(...page.people);
        total = page.total;
        const done = page.people.length === 0 || items.length >= total;
        set((cur) => ({
          people: { mailboxId, status: done ? "ready" : "loading", items: [...items], total, progress: cur.people?.progress ?? null, error: null },
          peopleCounts: { ...cur.peopleCounts, [mailboxId]: total },
        }));
        if (done) break;
      }
    } catch (e) {
      if (seq !== peopleSeq) return;
      set((cur) => ({
        people: { mailboxId, status: "error", items: cur.people?.items ?? [], total: cur.people?.total ?? 0, progress: null, error: errorMessage(e) },
      }));
    }
  },

  selectPerson(address) {
    set({ peopleSelected: address });
  },

  setPeopleFilter(q) {
    set({ peopleFilter: q });
  },

  setPeopleSort(sort) {
    const s = get();
    if (s.peopleSort === sort) set({ peopleOrder: s.peopleOrder === "asc" ? "desc" : "asc" });
    else set({ peopleSort: sort, peopleOrder: defaultOrder(sort) });
  },

  runPersonQuery(kind) {
    const s = get();
    if (s.peopleSelected === null) return;
    const q = personQueries(s.peopleSelected)[kind];
    s.addHistory(q);
    set({ peopleOpen: false });
    void s.runSearch(q);
  },

  toggleReader() {
    set((s) => ({ readerVisible: !s.readerVisible }));
    savePrefs(get());
  },

  setShowRemoteImages(v) {
    set({ showRemoteImages: v });
    savePrefs(get());
  },

  toggleFacets() {
    set((s) => ({ facetsOpen: !s.facetsOpen }));
    savePrefs(get());
  },

  async toggleFacet(f) {
    const q = toggleFacetInQuery(get().activeQuery, f);
    get().addHistory(q);
    await get().runSearch(q);
  },

  async removeFacet(f) {
    const q = removeFacetFromQuery(get().activeQuery, f);
    if (q === get().activeQuery) return;
    get().addHistory(q);
    await get().runSearch(q);
  },

  async setPeriod(f) {
    const q = setPeriodInQuery(get().activeQuery, f);
    if (q === get().activeQuery) return;
    get().addHistory(q);
    await get().runSearch(q);
  },

  async clearFacets() {
    const q = facetChips(get().activeQuery).reduce(removeFacetFromQuery, get().activeQuery);
    get().addHistory(q);
    await get().runSearch(q);
  },

  setHelpOpen(open) {
    set({ helpOpen: open });
  },

  async loadSettings() {
    try {
      const api = await getApi();
      const settings = normalizeSettings(await api.getSettings());
      set({ settings, lang: applyLanguage(settings) });
    } catch (e) {
      set({ lang: applyLanguage(get().settings) });
      get().reportError(e);
    }
  },

  async setLanguage(language) {
    const current = get().settings;
    if (current.language === language) return;
    const err = await persistSettings({ ...current, language });
    if (err) get().reportError(err);
  },

  async updateMcp(patch) {
    const current = get().settings;
    return persistSettings({ ...current, mcp: { ...current.mcp, ...patch } });
  },

  async regenerateMcpToken() {
    // answers of earlier `set_settings` calls would carry the old token: they are ignored
    const seq = ++settingsSeq;
    try {
      const stored = normalizeSettings(await (await getApi()).regenerateMcpToken());
      if (seq === settingsSeq) set({ settings: stored, lang: applyLanguage(stored) });
      return true;
    } catch (e) {
      get().reportError(e);
      return false;
    }
  },

  setSettingsOpen(open, section) {
    // a single modal at a time: the panel replaces the help, the tag picker or another dialog
    // without a section, the panel shows the last tab of the session
    if (open) {
      const wasOpen = get().settingsOpen;
      set({
        settingsOpen: true,
        ...(section ? { settingsSection: section } : {}),
        settingsSectionRequested: section !== undefined,
        helpOpen: false,
        tagPicker: null,
        dialog: null,
        modelPromptOpen: false,
      });
      if (!wasOpen) void get().loadUpdateStatus();
    } else set({ settingsOpen: false });
  },

  selectSettingsSection(section) {
    set({ settingsSection: section, settingsSectionRequested: false });
  },

  async setUpdateCheck(on) {
    const current = get().settings;
    if (current.updates.check === on) return;
    // turning the check off drops an announcement not answered yet (skipped stays as it is)
    if (!on) set({ pendingUpdate: null, updatePrompt: null });
    const err = await persistSettings({ ...current, updates: { ...current.updates, check: on } });
    if (err) get().reportError(err);
  },

  async checkForUpdate() {
    const seq = ++updateSeq;
    set({ updateChecking: true });
    try {
      const result = await (await getApi()).checkForUpdate();
      if (seq === updateSeq) set({ updateCheck: result });
    } catch {
      if (seq === updateSeq) set({ updateCheck: "failed" });
    } finally {
      if (seq === updateSeq) set({ updateChecking: false });
    }
  },

  async loadUpdateStatus() {
    const seq = updateSeq;
    try {
      const api = await getApi();
      const [status, version] = await Promise.all([
        api.getUpdateStatus(),
        get().appVersion === null ? api.getAppVersion() : Promise.resolve(null),
      ]);
      if (version !== null) set({ appVersion: version });
      // a check started meanwhile is more recent; so is a failure after the last success
      if (status && seq === updateSeq && get().updateCheck !== "failed") set({ updateCheck: status });
    } catch (e) {
      get().reportError(e);
    }
  },

  async answerUpdatePrompt(action) {
    const prompt = get().updatePrompt;
    if (!prompt) return;
    set({ updatePrompt: null });
    if (action === "see") {
      try {
        await (await getApi()).openExternal(prompt.url);
      } catch (e) {
        get().reportError(e);
      }
    }
    // announced once, whatever the answer: the Updates tab keeps showing the version
    const current = get().settings;
    const err = await persistSettings({ ...current, updates: { ...current.updates, skipped: prompt.version } });
    if (err) get().reportError(err);
  },

  pushToast(kind, message, title = null, action) {
    const id = ++toastSeq;
    set((s) => ({ toasts: [...s.toasts.slice(-4), { id, kind, title, message, ...(action ? { action } : {}) }] }));
    return id;
  },

  dismissToast(id) {
    set((s) => ({ toasts: s.toasts.filter((x) => x.id !== id) }));
  },

  reportError(e) {
    const err = toAppError(e);
    get().pushToast("error", errorMessage(err), t(`errorKind.${err.kind}`));
  },

  async loadModelStatus() {
    const seq = ++modelSeq;
    try {
      const status = normalizeModelStatus(await (await getApi()).getModelStatus());
      if (seq === modelSeq) set({ modelStatus: status });
    } catch {
      // a backend without the local model: no proposal, no toggle, the app works as before
      if (seq === modelSeq) set({ modelStatus: null });
    }
  },

  applyModelStatus(status) {
    const next = normalizeModelStatus(status);
    if (!next) return;
    modelSeq++;
    const prev = get().modelStatus;
    const wasSemantic = searchMode(get()) !== undefined;
    set({ modelStatus: next, ...(busyModel(next) ? { modelError: null } : {}) });
    if (busyModel(prev) && next.state === "installed") {
      set({ modelPromptOpen: false });
      get().pushToast("success", t("toast.modelInstalled"));
    } else if (busyModel(prev) && next.state === "failed" && next.error && !get().modelPromptOpen) {
      // the dialog shows the failure itself; otherwise the user would not hear of it
      get().reportError(next.error);
    }
    // the model went away: the results of a meaning search are no longer reachable
    if (wasSemantic && next.state !== "installed") void get().runSearch();
  },

  applyEmbeddingProgress(p) {
    set((s) => {
      const { [p.mailbox_id]: _ended, ...rest } = s.embedding;
      return { embedding: p.phase === "queued" || p.phase === "embedding" ? { ...rest, [p.mailbox_id]: p } : rest };
    });
  },

  async installModel(fallback = false) {
    return runInstall((api) => (fallback ? api.installModel(true) : api.installModel()));
  },

  async reinstallModel() {
    return runInstall((api) => api.reinstallModel());
  },

  async cancelModelInstall() {
    try {
      get().applyModelStatus(await (await getApi()).cancelModelInstall());
      get().pushToast("info", t("toast.modelCancelled"));
    } catch (e) {
      get().reportError(e);
    }
  },

  async uninstallModel() {
    try {
      const status = await (await getApi()).uninstallModel();
      // applied first: a meaning search on display runs again by keywords
      get().applyModelStatus(status);
      set((s) => ({ semantic: false, modelError: null, sort: s.sortBeforeSemantic ?? s.sort, sortBeforeSemantic: null }));
      saveSemantic(false);
      get().pushToast("info", t("toast.modelRemoved"));
    } catch (e) {
      get().reportError(e);
    }
  },

  async setModelPrompt(prompt, snoozedUntil = null) {
    try {
      const api = await getApi();
      get().applyModelStatus(await (snoozedUntil === null ? api.setModelPrompt(prompt) : api.setModelPrompt(prompt, snoozedUntil)));
    } catch (e) {
      get().reportError(e);
    }
  },

  showModelDialog() {
    if (!get().modelStatus) return;
    modelPromptShown = true;
    // a single modal at a time
    set({ modelPromptOpen: true, settingsOpen: false, helpOpen: false, tagPicker: null, dialog: null });
  },

  async answerModelPrompt(answer) {
    set({ modelPromptOpen: false });
    if (answer === "later") await get().setModelPrompt("ask", Math.floor(Date.now() / 1000) + MODEL_PROMPT_SNOOZE_SECONDS);
    else if (answer === "never") await get().setModelPrompt("never");
  },

  setSemantic(on) {
    if (get().semantic === on) return;
    saveSemantic(on);
    // meaning results are ranked by relevance; the user can still pick a date sort afterwards, and
    // turning the toggle off brings back the sort that was in use before
    set((s) =>
      on
        ? { semantic: true, sort: "relevance", sortBeforeSemantic: s.sort }
        : { semantic: false, sort: s.sortBeforeSemantic ?? s.sort, sortBeforeSemantic: null },
    );
    void get().runSearch();
  },
}));

/**
 * Startup proposal of the local model (design section 10.1): shown at most once per start, when a
 * mailbox is there, the model is not installed and no install runs, the proposal is wanted
 * (`prompt` = `ask`) and "Not now" was not chosen in the last 7 days. Evaluated after the first
 * `list_mailboxes` (`hasMailboxes`: a mailbox is registered) and again each time a mailbox becomes
 * ready, so a user who starts on the Welcome screen gets it once the first mailbox is open. It
 * never covers another dialog: it waits for the next mailbox instead.
 */
function maybeProposeModel(hasMailboxes: boolean) {
  if (modelPromptShown || !hasMailboxes) return;
  const s = useStore.getState();
  const status = s.modelStatus;
  if (!status || status.state !== "not_installed" || status.prompt === "never") return;
  if (status.snoozed_until !== null && status.snoozed_until > Date.now() / 1000) return;
  if (otherModalOpen(s) || s.updatePrompt !== null) return;
  modelPromptShown = true;
  useStore.setState({ modelPromptOpen: true });
}

/** A modal other than the update dialog is open (settings, help, model dialog, annotation dialog, tag picker). */
function otherModalOpen(s: AppState): boolean {
  return s.settingsOpen || s.modelPromptOpen || s.helpOpen || s.dialog !== null || s.tagPicker !== null;
}

/**
 * Schedules the startup update check once per start, about 5 s after `init()` (spec 6.3). A second
 * `init()` (React StrictMode) replaces the pending timer; once sent, the check is not sent again.
 */
function scheduleStartupUpdateCheck() {
  if (startupUpdateSent) return;
  if (startupUpdateTimer !== null) clearTimeout(startupUpdateTimer);
  startupUpdateTimer = setTimeout(() => {
    startupUpdateTimer = null;
    startupUpdateSent = true;
    void runStartupUpdateCheck();
  }, STARTUP_UPDATE_DELAY_MS);
}

/**
 * `startup_update_check`: null (off, checked less than 24 h ago, or failed) does nothing, silently.
 * A result feeds the Updates tab; a newer version that was not skipped is announced (spec 7.2).
 */
async function runStartupUpdateCheck() {
  const seq = startupUpdateSeq;
  const statusSeq = updateSeq;
  let result: UpdateCheck | null;
  try {
    result = await (await getApi()).startupUpdateCheck();
  } catch (e) {
    console.warn("startup update check failed", e);
    return;
  }
  if (!result || seq !== startupUpdateSeq) return;
  // a "Check now" started meanwhile is more recent
  if (statusSeq === updateSeq) useStore.setState({ updateCheck: result });
  const updates = useStore.getState().settings.updates;
  // the user may have turned the check off while the request was in flight
  if (!updates.check || !result.newer || result.latest === updates.skipped) return;
  useStore.setState({ pendingUpdate: { version: result.latest, url: result.url, current: result.current } });
}

/**
 * A single modal at a time (spec 7.2): the announcement waits in `pendingUpdate` while another
 * modal is open and shows as soon as the last one closes; a modal opened over the dialog (the
 * Settings through the app menu) hides it the same way, without writing `skipped`. Run on every
 * store change, so every way a modal closes is covered.
 */
function maybeShowUpdatePrompt() {
  const s = useStore.getState();
  if (otherModalOpen(s)) {
    if (s.updatePrompt) useStore.setState({ updatePrompt: null, pendingUpdate: s.updatePrompt });
  } else if (s.pendingUpdate) {
    useStore.setState({ updatePrompt: s.pendingUpdate, pendingUpdate: null });
  }
}

useStore.subscribe(maybeShowUpdatePrompt);

/** `install_model` or `reinstall_model`: false when refused, the error kept in `modelError`. */
async function runInstall(call: (api: Awaited<ReturnType<typeof getApi>>) => Promise<ModelStatus>): Promise<boolean> {
  const store = useStore.getState();
  useStore.setState({ modelError: null });
  try {
    store.applyModelStatus(await call(await getApi()));
    return true;
  } catch (e) {
    useStore.setState({ modelError: toAppError(e) });
    void store.loadModelStatus();
    return false;
  }
}

/**
 * Applies `next` at once (optimistic), then stores it through `set_settings` and keeps what the
 * backend answers (it owns the MCP token). Answers that arrive after a newer change are ignored.
 * On failure the settings are read back from the backend (previous ones if that fails too) and the
 * error is returned; null on success.
 */
async function persistSettings(next: Settings): Promise<AppError | null> {
  const previous = useStore.getState().settings;
  const seq = ++settingsSeq;
  const apply = (settings: Settings) => useStore.setState({ settings, lang: applyLanguage(settings) });
  apply(next);
  let api: Awaited<ReturnType<typeof getApi>> | null = null;
  try {
    api = await getApi();
    const stored = normalizeSettings(await api.setSettings(next));
    if (seq === settingsSeq) apply(stored);
    return null;
  } catch (e) {
    const err = toAppError(e);
    if (seq !== settingsSeq) return err;
    let restored = previous;
    try {
      if (api) restored = normalizeSettings(await api.getSettings());
    } catch {
      // backend unreachable: the settings shown before the change are the best guess
    }
    if (seq === settingsSeq) apply(restored);
    return err;
  }
}

/** Current interface language; a component calling it re-renders when the language changes. */
export function useLang(): Lang {
  return useStore((s) => s.lang);
}

/** Connects the backend events to the store. Returns the unsubscribe function. */
export async function connectBackendEvents(): Promise<() => void> {
  const api = await getApi();
  const store = useStore.getState();
  const offs = await Promise.all([
    api.onIndexingProgress((p) => store.applyProgress(p)),
    api.onMailboxUpdated((m) => useStore.getState().applyMailboxUpdate(m)),
    api.onOpenFiles((paths) => void useStore.getState().openPaths(paths)),
    api.onDropFiles((paths) => void useStore.getState().openPaths(paths)),
    api.onMailtoRequested((address) => void useStore.getState().copyAddress(address)),
    api.onOpenSettings(() => useStore.getState().setSettingsOpen(true)),
    api.onModelStatus((m) => useStore.getState().applyModelStatus(m)),
    api.onEmbeddingProgress((p) => useStore.getState().applyEmbeddingProgress(p)),
    api.onPeopleProgress(applyPeopleProgress),
  ]);
  // The MCP server runs in another process and writes the annotations file directly: the user
  // usually comes back from the AI client, so its changes are picked up when the window regains
  // the focus or the page becomes visible again.
  const sync = () => void useStore.getState().syncAnnotations();
  const onVisible = () => {
    if (document.visibilityState === "visible") sync();
  };
  window.addEventListener("focus", sync);
  document.addEventListener("visibilitychange", onVisible);
  return () => {
    for (const off of offs) off();
    window.removeEventListener("focus", sync);
    document.removeEventListener("visibilitychange", onVisible);
  };
}

/** The mailboxes that `joinArchives` puts together: ready, from a zip archive or an mbox file. */
export function joinableArchives(mailboxes: readonly MailboxInfo[]): MailboxInfo[] {
  return mailboxes.filter((m) => (m.kind === "archive_zip" || m.kind === "mbox") && m.status === "ready");
}

/** The joined mailbox is ready: the separate ones, whose messages it all has, leave the list. */
async function finishJoin() {
  const { join } = useStore.getState();
  if (!join) return;
  useStore.setState({ join: null });
  const api = await getApi();
  for (const id of join.replaces) {
    try {
      await api.removeMailbox(id);
      useStore.setState((s) => ({ mailboxes: s.mailboxes.filter((m) => m.id !== id) }));
    } catch (e) {
      useStore.getState().reportError(e);
    }
  }
  await useStore.getState().loadSettings();
  // the user may have looked at one of them meanwhile
  const s = useStore.getState();
  if (s.activeMailboxId !== null && join.replaces.includes(s.activeMailboxId)) s.selectMailbox(join.id);
}

/** A `people-progress` event: kept on the directory being loaded for that mailbox. */
function applyPeopleProgress(p: PeopleProgress) {
  useStore.setState((s) =>
    s.people?.mailboxId === p.mailbox_id && s.people.status === "loading" ? { people: { ...s.people, progress: p } } : {},
  );
}

/**
 * A new index for mailbox `m`, active or not (it became ready, or its `indexed_at` changed): its
 * directory and sidebar count are outdated. Reloaded when the People view shows it, else dropped.
 */
function followNewIndex(prev: MailboxInfo | undefined, m: MailboxInfo) {
  if (m.status !== "ready" || (prev?.status === "ready" && prev.indexed_at === m.indexed_at)) return;
  const s = useStore.getState();
  if (m.id in s.peopleCounts) {
    const peopleCounts = { ...s.peopleCounts };
    delete peopleCounts[m.id];
    useStore.setState({ peopleCounts });
  }
  if (s.peopleOpen && s.activeMailboxId === m.id) void s.loadPeople(m.id);
  else if (s.people?.mailboxId === m.id) dropPeople();
}

/** Forgets the loaded directory (another mailbox, or a new index generation). */
function dropPeople() {
  peopleSeq++;
  useStore.setState({ people: null, peopleSelected: null });
}

/**
  * Index unusable although the file has not changed (format of an earlier version, interrupted
  * indexing): the rebuild starts when the mailbox is opened, without waiting for a click.
  * A file that really changed waits for "Reindex".
 */
function autoRebuild(m: MailboxInfo) {
  if (!needsAutoRebuild(m) || autoRebuilding.has(m.id)) return;
  autoRebuilding.add(m.id);
  void useStore
    .getState()
    .reindexMailbox(m.id)
    .finally(() => autoRebuilding.delete(m.id));
}

/**
  * Runs an annotation mutation on the active mailbox and stores the returned view.
  * Returns null if the active mailbox changed in the meantime (result ignored). Rejects with an AppError.
 */
async function mutateAnnotations(
  fn: (api: Awaited<ReturnType<typeof getApi>>, mailboxId: string) => Promise<AnnotationsView>,
): Promise<AnnotationsView | null> {
  const mailboxId = useStore.getState().activeMailboxId;
  if (!mailboxId) return null;
  let view: AnnotationsView;
  try {
    view = await fn(await getApi(), mailboxId);
  } catch (e) {
    // refused (name taken, unknown id…) possibly because the MCP server changed the annotations:
    // the user then sees what the error is about
    void useStore.getState().syncAnnotations();
    throw toAppError(e);
  }
  if (useStore.getState().activeMailboxId !== mailboxId) return null;
  annotationsSeq++;
  useStore.setState({ annotations: view });
  // the annotations revision changed: dynamic folders may be stale
  void useStore.getState().syncDynamicFolders();
  return view;
}

/**
 * Runs a dynamic folder command on the active mailbox and puts the returned folder into the loaded
 * view, then syncs the other dynamic folders (the command changed the annotations revision).
 * Returns null if the active mailbox changed in the meantime. Rejects with an AppError, after a
 * sync of the folders (a failed refresh is recorded in `refresh_error`).
 */
async function folderCommand(
  fn: (api: Awaited<ReturnType<typeof getApi>>, mailboxId: string) => Promise<FolderInfo>,
): Promise<FolderInfo | null> {
  const store = useStore.getState();
  const mailboxId = store.activeMailboxId;
  if (!mailboxId) return null;
  let folder: FolderInfo;
  try {
    folder = await fn(await getApi(), mailboxId);
  } catch (e) {
    void store.syncAnnotations();
    throw toAppError(e);
  }
  const cur = useStore.getState().annotations;
  if (useStore.getState().activeMailboxId !== mailboxId || cur?.mailbox_id !== mailboxId) return null;
  annotationsSeq++;
  const others = cur.folders.filter((f) => f.id !== folder.id);
  useStore.setState({ annotations: { ...cur, folders: [...others, folder] } });
  await useStore.getState().syncDynamicFolders();
  return folder;
}

/** Messages of a folder changed: a `folder:` view and the folder chips of the open message follow. */
async function followFolderRefresh(): Promise<void> {
  const s = useStore.getState();
  await Promise.all([queryMentions(s.activeQuery, "folder") ? refreshActiveSearch() : undefined, refreshOpenMessage()]);
}

/** Dynamic folders whose messages differ between two folder lists (new refresh or new count). */
function refreshedFolders(next: readonly FolderInfo[], prev: readonly FolderInfo[]): boolean {
  const before = new Map(prev.map((f) => [f.id, f] as const));
  return next.some((f) => {
    const old = before.get(f.id);
    return f.kind === "dynamic" && (!old || old.count !== f.count || old.refreshed_at !== f.refreshed_at);
  });
}

/** One `sync_dynamic_folders` call for the active mailbox (see `syncDynamicFolders`). */
async function runFolderSync(): Promise<void> {
  const s = useStore.getState();
  const mailboxId = s.activeMailboxId;
  // not loaded yet: the load syncs them; no index: nothing can be refreshed
  if (!mailboxId || s.annotations?.mailbox_id !== mailboxId) return;
  if (s.mailboxes.find((m) => m.id === mailboxId)?.status !== "ready") return;
  let folders: FolderInfo[];
  try {
    folders = await (await getApi()).syncDynamicFolders(mailboxId);
  } catch {
    // background refresh: the folder keeps its last messages and the next change retries
    return;
  }
  const cur = useStore.getState().annotations;
  if (useStore.getState().activeMailboxId !== mailboxId || cur?.mailbox_id !== mailboxId) return;
  if (JSON.stringify(folders) === JSON.stringify(cur.folders)) return;
  annotationsSeq++;
  useStore.setState({ annotations: { ...cur, folders } });
  if (refreshedFolders(folders, cur.folders)) await followFolderRefresh();
}

/**
  * Re-runs the active query in place after a mutation that may move messages in or out of it
  * (tag removed in a `tag:` view, added to a folder in a `-folder:` view…). Otherwise the next
  * page, requested at offset `results.length` of a set that has changed, would skip messages,
  * and the rows that no longer match would stay displayed. Reloads at least as many rows as are
  * displayed, without going through the "loading" state (no flicker, no loss of scroll
  * position); the selection is kept for the messages that are still present. `searchSeq`
  * invalidates an in-flight `loadMore`.
 */
async function refreshActiveSearch(): Promise<void> {
  const s = useStore.getState();
  const mailboxId = s.activeMailboxId;
  if (!mailboxId || s.searchStatus !== "ready") return;
  const { activeQuery: query, sort } = s;
  const mode = searchMode(s);
  const want = Math.max(s.pageSize, s.results.length);
  const seq = ++searchSeq;
  // the invalidated loadMore will not reset this flag to false itself
  useStore.setState({ loadingMore: false });
  try {
    const api = await getApi();
    let r = await callSearch(api, mailboxId, query, 0, Math.min(want, MAX_SEARCH_LIMIT), sort, mode);
    const items = [...r.items];
    while (items.length < want && items.length < r.total && r.items.length > 0) {
      if (seq !== searchSeq) return;
      r = await callSearch(api, mailboxId, query, items.length, Math.min(want - items.length, MAX_SEARCH_LIMIT), sort, mode);
      items.push(...r.items);
    }
    if (seq !== searchSeq) return;
    const present = new Set<number>();
    const results = items.filter((m) => !present.has(m.id) && present.add(m.id));
    const keep = (id: number | null) => (id !== null && present.has(id) ? id : null);
    useStore.setState((cur) => ({
      results,
      total: r.total,
      highlightTerms: r.highlight_terms,
      warnings: r.warnings,
      selectedId: keep(cur.selectedId),
      selectedIds: cur.selectedIds.filter((id) => present.has(id)),
      anchorId: keep(cur.anchorId),
    }));
  } catch (e) {
    if (seq !== searchSeq) return;
    useStore.getState().reportError(e);
  }
}

/**
 * Reloads the open message without the "loading" state (its tag and folder chips, and its thread,
 * after an outside change). Dropped if another message was opened meanwhile.
 */
async function refreshOpenMessage(): Promise<void> {
  const s = useStore.getState();
  const { activeMailboxId: mailboxId, openId } = s;
  if (!mailboxId || openId === null || s.detailStatus !== "ready") return;
  const seq = detailSeq;
  try {
    const detail = await (await getApi()).getMessage(mailboxId, openId);
    if (seq !== detailSeq || useStore.getState().openId !== openId) return;
    useStore.setState({ detail });
  } catch {
    // the displayed message stays as it was; opening it again reports the error
  }
}

function sameView(a: AnnotationsView, b: AnnotationsView | null): boolean {
  return b !== null && JSON.stringify(a) === JSON.stringify(b);
}

/** Rows carrying a tag or folder id the loaded view does not know: it is out of date. */
function syncIfUnknown(items: readonly MessageSummary[]) {
  const s = useStore.getState();
  const view = s.annotations;
  if (!view || view.mailbox_id !== s.activeMailboxId) return;
  const tags = new Set(view.tags.map((x) => x.id));
  const folders = new Set(view.folders.map((x) => x.id));
  if (items.some((m) => m.tag_ids.some((id) => !tags.has(id)) || m.folder_ids.some((id) => !folders.has(id)))) {
    void s.syncAnnotations();
  }
}

/** A renamed tag or folder: the current query that mentions it is rewritten and re-run. */
function followRename(kind: AnnotationKind, oldName: string, newName: string) {
  const s = useStore.getState();
  const next = renameTermInQuery(s.activeQuery, kind, oldName, newName);
  if (next !== null) void s.runSearch(next);
}

/** A deleted tag or folder: its term is removed from the current query. */
function followDelete(kind: AnnotationKind, name: string) {
  const s = useStore.getState();
  if (queryUses(s.activeQuery, kind, name)) void s.runSearch(removeTermFromQuery(s.activeQuery, kind, name));
}

/** Puts `path` first in the recently opened sources (persisted). */
function addRecent(path: string) {
  const recentPaths = [path, ...useStore.getState().recentPaths.filter((p) => p !== path)].slice(0, RECENT_MAX);
  saveJson(KEY_RECENT, recentPaths);
  useStore.setState({ recentPaths });
}

/**
 * `open_archives(paths)`: the mailboxes are added and the last one selected. True when the call
 * succeeded (the extraction happens inside each indexing job, phase `extracting`).
 */
async function openArchivesWith(paths: string[]): Promise<boolean> {
  try {
    const api = await getApi();
    const before = useStore.getState().mailboxes;
    const infos = await api.openArchives(paths);
    useStore.setState((s) => ({ mailboxes: infos.reduce((list, info) => upsertOpened(before, list, info), s.mailboxes) }));
    const last = infos[infos.length - 1];
    if (last) useStore.getState().selectMailbox(last.id);
    return true;
  } catch (e) {
    useStore.getState().reportError(e);
    return false;
  }
}

/** Resets the store (tests). */
export function resetStore() {
  autoRebuilding.clear();
  modelPromptShown = false;
  modelSeq++;
  syncing = null;
  folderSync = null;
  folderSyncAgain = false;
  searchSeq++;
  detailSeq++;
  annotationsSeq++;
  updateSeq++;
  peopleSeq++;
  if (startupUpdateTimer !== null) clearTimeout(startupUpdateTimer);
  startupUpdateTimer = null;
  startupUpdateSent = false;
  startupUpdateSeq++;
  useStore.setState(initialData());
}
