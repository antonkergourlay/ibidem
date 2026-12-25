// Annotations for the mock mode (tags, virtual folders), in memory, per mailbox. Reproduces the
// contract rules (docs/contracts.md, annotations layer): AppError {kind: "other"} errors with the
// codes and params of docs/messages.md.

import { MAX_QUERY_CHARS, annotationTermValues, renameAnnotationTerm } from "../lib/queryTerms";
import { codedError } from "./mockMessages";
import type { AnnotationsView, FolderInfo, FolderKind, FolderRefreshError, TagInfo } from "./types";
import { TAG_COLORS } from "./types";

export { annotationTermValues, renameAnnotationTerm };

export const MAX_NAME_LEN = 60;
export const FOLDER_ADD_CAP = 500_000;

interface StoredTag {
  id: string;
  name: string;
  color: number;
  created_at: number;
}

interface StoredFolder {
  id: string;
  name: string;
  query: string | null;
  created_at: number;
  kind: FolderKind;
  /** Dynamic folders: last refresh (successful or not), Unix milliseconds. */
  refreshedAt: number | null;
  /** Dynamic folders: (index generation, annotations revision) recorded at the last refresh. */
  recorded: { generation: number; revision: number } | null;
  refreshError: FolderRefreshError | null;
}

/** Ids of ALL the messages matching a query (`mockSearchIds` bound to a mailbox). */
export type QueryRunner = (query: string) => number[];

/** Resolution of the `tag:` / `folder:` operators and decoration of summaries (mockSearch). */
export interface AnnotationResolver {
  tagMembers(name: string): ReadonlySet<number> | null;
  folderMembers(name: string): ReadonlySet<number> | null;
  decorate(id: number): { tag_ids: string[]; folder_ids: string[] };
}

// `char::is_control` (Rust): Unicode category Cc.
const CONTROL = /\p{Cc}/u;
const QUOTES = /["“”«»„]/;

function key(name: string): string {
  return name.trim().normalize("NFC").toLowerCase();
}

/** A name shaped like a generated id (`t_` or `f_` followed by hexadecimal digits). */
const ID_SHAPED = /^[tf]_[0-9a-f]+$/i;

/** Ordering of `String` in Rust: code points (not the UTF-16 units compared by `<` in JS). */
function compareCodePoints(x: string, y: string): number {
  const a = Array.from(x, (c) => c.codePointAt(0) ?? 0);
  const b = Array.from(y, (c) => c.codePointAt(0) ?? 0);
  for (let i = 0; i < Math.min(a.length, b.length); i++) {
    const d = (a[i] ?? 0) - (b[i] ?? 0);
    if (d !== 0) return d;
  }
  return a.length - b.length;
}

/** Sort order of `AnnotationStore::view`: lowercase name, then id. */
function byName<T extends { id: string; name: string }>(a: T, b: T): number {
  return compareCodePoints(key(a.name), key(b.name)) || compareCodePoints(a.id, b.id);
}

/** `group_thousands` (Rust): 500000 → "500 000". */
export function groupThousands(n: number): string {
  return String(n).replace(/\B(?=(\d{3})+$)/g, " ");
}

export class MockAnnotations implements AnnotationResolver {
  private readonly tags = new Map<string, StoredTag>();
  private readonly folders = new Map<string, StoredFolder>();
  private readonly tagMembersById = new Map<string, Set<number>>();
  private readonly folderMembersById = new Map<string, Set<number>>();
  private seq = 0;
  /** Annotations revision: changes with every write (contract: dynamic folder staleness). */
  private revision = 0;

  /** `generation`: index generation of the mailbox (changes with every completed (re)indexing). */
  constructor(
    private readonly messageCount: () => number,
    private readonly generation: () => number = () => 0,
  ) {}

  private touch(): void {
    this.revision++;
  }

  private nextId(prefix: "t" | "f"): string {
    this.seq++;
    return `${prefix}_${this.seq.toString(16).padStart(4, "0")}`;
  }

  private now(): number {
    return Math.floor(Date.now() / 1000);
  }

  /** Same rules and messages as `annotations::validate_name` (Rust). */
  private validName(name: string): string {
    const trimmed = name.trim();
    if (!trimmed) throw codedError("other", "name_empty");
    if (Array.from(trimmed).length > MAX_NAME_LEN) throw codedError("other", "name_too_long", { max: String(MAX_NAME_LEN) });
    if (CONTROL.test(trimmed)) throw codedError("other", "name_control_chars");
    // the name must be writable as `tag:"…"` / `folder:"…"` in a query
    if (QUOTES.test(trimmed)) throw codedError("other", "name_quotes");
    if (ID_SHAPED.test(trimmed)) throw codedError("other", "name_reserved", { name: trimmed });
    return trimmed;
  }

  /** `check_unique_tag` / `check_unique_folder` (Rust), after validating the name and the color. */
  private checkUnique(name: string, kind: "tag" | "folder", existing: Iterable<{ id: string; name: string }>, selfId?: string): void {
    for (const item of existing) {
      if (item.id !== selfId && key(item.name) === key(name)) {
        throw codedError("other", kind === "tag" ? "tag_exists" : "folder_exists", { name });
      }
    }
  }

  private validColor(color: number): number {
    if (!Number.isInteger(color) || color < 0 || color >= TAG_COLORS.length) {
      throw codedError("other", "invalid_color", { color: String(color), max: String(TAG_COLORS.length - 1) });
    }
    return color;
  }

  private tag(id: string): StoredTag {
    const t = this.tags.get(id);
    if (!t) throw codedError("other", "tag_not_found", { id });
    return t;
  }

  private folder(id: string): StoredFolder {
    const f = this.folders.get(id);
    if (!f) throw codedError("other", "folder_not_found", { id });
    return f;
  }

  /** Valid ids of the mailbox (the others are ignored, like the backend does). */
  private validIds(ids: readonly number[]): number[] {
    const n = this.messageCount();
    return ids.filter((id) => Number.isInteger(id) && id >= 0 && id < n);
  }

  view(mailboxId: string): AnnotationsView {
    const tags: TagInfo[] = [...this.tags.values()].sort(byName).map((t) => ({
      id: t.id,
      name: t.name,
      color: t.color,
      count: this.tagMembersById.get(t.id)?.size ?? 0,
    }));
    return { mailbox_id: mailboxId, tags, folders: this.folderList() };
  }

  /** Every folder, in the order of `view` (`sync_dynamic_folders`). */
  folderList(): FolderInfo[] {
    return [...this.folders.values()].sort(byName).map((f) => this.folderInfo(f));
  }

  folderInfo(f: StoredFolder | string): FolderInfo {
    const folder = typeof f === "string" ? this.folder(f) : f;
    const info: FolderInfo = {
      id: folder.id,
      name: folder.name,
      query: folder.query,
      count: this.folderMembersById.get(folder.id)?.size ?? 0,
      created_at: folder.created_at,
      kind: folder.kind,
    };
    // like the backend: the optional fields are omitted when absent (stale: when false)
    if (folder.kind !== "dynamic") return info;
    if (folder.refreshedAt !== null) info.refreshed_at = folder.refreshedAt;
    if (this.isStale(folder)) info.stale = true;
    if (folder.refreshError) info.refresh_error = { ...folder.refreshError, params: { ...folder.refreshError.params } };
    return info;
  }

  createTag(name: string, color: number): string {
    const clean = this.validName(name);
    const valid = this.validColor(color);
    this.checkUnique(clean, "tag", this.tags.values());
    const id = this.nextId("t");
    this.tags.set(id, { id, name: clean, color: valid, created_at: this.now() });
    this.tagMembersById.set(id, new Set());
    this.touch();
    return id;
  }

  updateTag(id: string, patch: { name?: string | null; color?: number | null }): void {
    const tag = this.tag(id);
    const name = patch.name == null ? tag.name : this.validName(patch.name);
    const color = patch.color == null ? tag.color : this.validColor(patch.color);
    if (patch.name != null) this.checkUnique(name, "tag", this.tags.values(), id);
    this.tags.set(id, { ...tag, name, color });
    if (patch.name != null) this.renameInFolderQueries("tag", tag.name, name);
    if (name !== tag.name || color !== tag.color) this.touch();
  }

  /** `rename_in_folder_queries` (Rust): keeps the saved folder queries accurate. */
  private renameInFolderQueries(operator: "tag" | "folder", old: string, next: string): void {
    if (old === next) return;
    for (const folder of this.folders.values()) {
      const rewritten = folder.query === null ? null : renameAnnotationTerm(folder.query, operator, old, next);
      if (rewritten !== null) folder.query = rewritten;
    }
  }

  deleteTag(id: string): void {
    this.tag(id);
    this.tags.delete(id);
    this.tagMembersById.delete(id);
    this.touch();
  }

  createFolder(name: string, query: string | null): string {
    const clean = this.validName(name);
    this.checkUnique(clean, "folder", this.folders.values());
    const id = this.nextId("f");
    // trimmed query; empty → null (like the Rust code)
    const q = query?.trim() || null;
    this.folders.set(id, { ...this.staticFolder(id, clean), query: q });
    this.folderMembersById.set(id, new Set());
    this.touch();
    return id;
  }

  private staticFolder(id: string, name: string): StoredFolder {
    return { id, name, query: null, created_at: this.now(), kind: "static", refreshedAt: null, recorded: null, refreshError: null };
  }

  renameFolder(id: string, name: string): void {
    const folder = this.folder(id);
    const clean = this.validName(name);
    this.checkUnique(clean, "folder", this.folders.values(), id);
    this.folders.set(id, { ...folder, name: clean });
    this.renameInFolderQueries("folder", folder.name, clean);
    if (clean !== folder.name) this.touch();
  }

  deleteFolder(id: string): void {
    this.folder(id);
    this.folders.delete(id);
    this.folderMembersById.delete(id);
    this.touch();
  }

  setMessageTags(ids: readonly number[], add: readonly string[], remove: readonly string[]): void {
    for (const id of [...add, ...remove]) this.tag(id);
    const valid = this.validIds(ids);
    let changed = false;
    for (const tagId of add) {
      const set = this.tagMembersById.get(tagId);
      if (!set) continue;
      for (const id of valid) {
        if (set.has(id) || remove.includes(tagId)) continue;
        set.add(id);
        changed = true;
      }
    }
    for (const tagId of remove) {
      const set = this.tagMembersById.get(tagId);
      if (set) for (const id of valid) if (set.delete(id)) changed = true;
    }
    if (changed) this.touch();
  }

  /** `add_search_to_folder`: more than FOLDER_ADD_CAP results → error, nothing is added. */
  addSearchResults(folderId: string, ids: readonly number[]): void {
    this.editableFolder(folderId);
    if (ids.length > FOLDER_ADD_CAP) {
      throw codedError(
        "other",
        "folder_cap",
        { count: String(ids.length), max: String(FOLDER_ADD_CAP) },
        { count: groupThousands(ids.length), max: groupThousands(FOLDER_ADD_CAP) },
      );
    }
    this.addToFolder(folderId, ids);
  }

  addToFolder(folderId: string, ids: readonly number[]): void {
    this.editableFolder(folderId);
    const set = this.folderMembersById.get(folderId);
    let changed = false;
    for (const id of this.validIds(ids)) {
      if (!set || set.has(id)) continue;
      set.add(id);
      changed = true;
    }
    if (changed) this.touch();
  }

  removeFromFolder(folderId: string, ids: readonly number[]): void {
    this.editableFolder(folderId);
    const set = this.folderMembersById.get(folderId);
    let changed = false;
    if (set) for (const id of ids) if (set.delete(id)) changed = true;
    if (changed) this.touch();
  }

  /** Membership edited by hand: static folders only. */
  private editableFolder(id: string): StoredFolder {
    const folder = this.folder(id);
    if (folder.kind === "dynamic") throw codedError("other", "dynamic_folder_not_editable", { name: folder.name });
    return folder;
  }

  /** Members of a folder by id (`export_messages_to_file` with `folder_id`). */
  membersOf(folderId: string): number[] {
    this.folder(folderId);
    return [...(this.folderMembersById.get(folderId) ?? [])].sort((a, b) => a - b);
  }

  // --- Dynamic folders (v0.7) ---

  private currentPair(): { generation: number; revision: number } {
    return { generation: this.generation(), revision: this.revision };
  }

  /**
   * Never refreshed, new index generation, or (for a query with a `tag:` or `folder:` term, the
   * only ones that depend on the annotations) a new annotations revision.
   */
  private isStale(folder: StoredFolder): boolean {
    const now = this.currentPair();
    if (folder.recorded === null || folder.recorded.generation !== now.generation) return true;
    const q = folder.query ?? "";
    const usesAnnotations = annotationTermValues(q, "tag").length > 0 || annotationTermValues(q, "folder").length > 0;
    return usesAnnotations && folder.recorded.revision !== now.revision;
  }

  private dynamicFolder(id: string): StoredFolder {
    const folder = this.folder(id);
    if (folder.kind !== "dynamic") throw codedError("other", "folder_not_dynamic", { name: folder.name });
    return folder;
  }

  /** Folders named (or designated by id) in the `folder:` terms of `query`. */
  private referencedFolders(query: string): StoredFolder[] {
    const out: StoredFolder[] = [];
    for (const value of annotationTermValues(query, "folder")) {
      const f = [...this.folders.values()].find((x) => key(x.name) === key(value) || x.id === value);
      if (f && !out.includes(f)) out.push(f);
    }
    return out;
  }

  /**
   * Checks the query of the dynamic folder `name` (id `selfId` when it exists): not empty, not
   * naming the folder itself, no loop through other dynamic folders. Returns the trimmed query.
   */
  private validDynamicQuery(name: string, query: string, selfId: string | null): string {
    const q = query.trim();
    if (!q) throw codedError("other", "dynamic_folder_query_empty");
    if (Array.from(q).length > MAX_QUERY_CHARS) {
      throw codedError("other", "dynamic_folder_query_too_long", { max: String(MAX_QUERY_CHARS) }, { max: groupThousands(MAX_QUERY_CHARS) });
    }
    for (const value of annotationTermValues(q, "folder")) {
      if (key(value) === key(name) || value === selfId) throw codedError("other", "dynamic_folder_self_reference", { name });
    }
    // depth-first walk of the dynamic folders reachable from the query: reaching the folder
    // itself (by name: a folder not created yet can already be referenced) is a loop
    const seen = new Set<string>();
    const walk = (folders: StoredFolder[]): void => {
      for (const f of folders) {
        if (f.kind !== "dynamic" || f.query === null || seen.has(f.id)) continue;
        seen.add(f.id);
        if (annotationTermValues(f.query, "folder").some((v) => v === selfId || key(v) === key(name))) {
          throw codedError("other", "dynamic_folder_cycle", { name: f.name });
        }
        walk(this.referencedFolders(f.query));
      }
    };
    walk(this.referencedFolders(q));
    return q;
  }

  /** Results of the query, refused beyond the cap of a folder (`folder_cap`). */
  private capped(ids: readonly number[]): number[] {
    if (ids.length > FOLDER_ADD_CAP) {
      throw codedError(
        "other",
        "folder_cap",
        { count: String(ids.length), max: String(FOLDER_ADD_CAP) },
        { count: groupThousands(ids.length), max: groupThousands(FOLDER_ADD_CAP) },
      );
    }
    return this.validIds(ids);
  }

  /** Stores the new membership; true when it changed (the annotations revision then changes too). */
  private storeMembers(folder: StoredFolder, ids: readonly number[]): boolean {
    const prev = this.folderMembersById.get(folder.id) ?? new Set<number>();
    const next = new Set(ids);
    const changed = prev.size !== next.size || [...next].some((id) => !prev.has(id));
    this.folderMembersById.set(folder.id, next);
    folder.refreshedAt = Date.now();
    folder.refreshError = null;
    if (changed) this.touch();
    return changed;
  }

  /**
   * Runs the folder query. A failure is recorded on the folder (`refresh_error`, which keeps its
   * previous messages), not thrown. True when the membership changed.
   */
  private runFolder(folder: StoredFolder, run: QueryRunner): boolean {
    try {
      return this.storeMembers(folder, this.capped(run(folder.query ?? "")));
    } catch (e) {
      const err = e as { code?: unknown; params?: unknown; message?: unknown };
      folder.refreshedAt = Date.now();
      folder.refreshError = {
        code: typeof err.code === "string" ? err.code : "other",
        params: typeof err.params === "object" && err.params !== null ? { ...(err.params as Record<string, string>) } : {},
        message: typeof err.message === "string" ? err.message : String(e),
      };
      return false;
    }
  }

  /** `create_dynamic_folder`: validates, runs the query once (nothing is created on failure). */
  createDynamicFolder(name: string, query: string, run: QueryRunner): string {
    const clean = this.validName(name);
    this.checkUnique(clean, "folder", this.folders.values());
    const q = this.validDynamicQuery(clean, query, null);
    const ids = this.capped(run(q));
    const id = this.nextId("f");
    const folder: StoredFolder = { ...this.staticFolder(id, clean), kind: "dynamic", query: q };
    this.folders.set(id, folder);
    this.folderMembersById.set(id, new Set());
    this.touch();
    this.storeMembers(folder, ids);
    folder.recorded = this.currentPair();
    return id;
  }

  /** `set_folder_query`: new query of a dynamic folder, refreshed at once (unchanged on failure). */
  setFolderQuery(id: string, query: string, run: QueryRunner): void {
    const folder = this.dynamicFolder(id);
    const q = this.validDynamicQuery(folder.name, query, id);
    const ids = this.capped(run(q));
    if (q !== folder.query) this.touch();
    folder.query = q;
    this.storeMembers(folder, ids);
    folder.recorded = this.currentPair();
  }

  /**
   * `refresh_dynamic_folder`: runs the query again, stale or not, after the stale dynamic folders
   * it depends on. A failure is returned in `refresh_error`, not thrown.
   */
  refreshDynamic(id: string, run: QueryRunner): void {
    const folder = this.dynamicFolder(id);
    const scope = new Set<string>();
    const add = (f: StoredFolder) => {
      if (scope.has(f.id)) return;
      scope.add(f.id);
      for (const dep of this.referencedFolders(f.query ?? "")) if (dep.kind === "dynamic") add(dep);
    };
    add(folder);
    this.refreshPass(run, (f) => scope.has(f.id), folder);
  }

  /** Dynamic folders, each after the folders its query depends on (cycles were refused on save). */
  private dynamicOrder(): StoredFolder[] {
    const out: StoredFolder[] = [];
    const visiting = new Set<string>();
    const visit = (f: StoredFolder) => {
      if (out.includes(f) || visiting.has(f.id)) return;
      visiting.add(f.id);
      for (const dep of this.referencedFolders(f.query ?? "")) if (dep.kind === "dynamic") visit(dep);
      out.push(f);
    };
    for (const f of [...this.folders.values()].sort(byName)) if (f.kind === "dynamic") visit(f);
    return out;
  }

  /**
   * `sync_dynamic_folders`: refreshes the stale dynamic folders and those depending on a folder
   * whose messages changed during this pass, dependencies first. A failure is recorded on its folder.
   * The pass then records the current pair on every folder it refreshed or found fresh: the changes
   * made by the pass itself do not make them stale. Returns the ids of the refreshed folders.
   */
  syncDynamic(run: QueryRunner): string[] {
    return this.refreshPass(run, () => true, null);
  }

  /**
   * One refresh pass over the dynamic folders accepted by `inScope`, in dependency order: the stale
   * ones, `force`, and those depending on a folder whose messages changed in the pass. A full pass
   * (`force` null) also records the final pair on the folders it found fresh; a forced refresh only
   * on the folders it refreshed (a folder that depends on the forced one must become stale).
   */
  private refreshPass(run: QueryRunner, inScope: (f: StoredFolder) => boolean, force: StoredFolder | null): string[] {
    const order = this.dynamicOrder().filter(inScope);
    // staleness is read before the pass: its own writes change the revision
    const stale = new Set(order.filter((f) => this.isStale(f)).map((f) => f.id));
    if (force) stale.add(force.id);
    const changed = new Set<string>();
    const refreshed: StoredFolder[] = [];
    for (const folder of order) {
      const depChanged = this.referencedFolders(folder.query ?? "").some((d) => changed.has(d.id));
      if (!stale.has(folder.id) && !depChanged) continue;
      refreshed.push(folder);
      if (this.runFolder(folder, run)) changed.add(folder.id);
    }
    const pair = this.currentPair();
    for (const folder of force ? refreshed : order) folder.recorded = pair;
    return refreshed.map((f) => f.id);
  }

  tagMembers(name: string): ReadonlySet<number> | null {
    const tag = [...this.tags.values()].find((t) => key(t.name) === key(name));
    return tag ? (this.tagMembersById.get(tag.id) ?? new Set()) : null;
  }

  folderMembers(name: string): ReadonlySet<number> | null {
    const folder = [...this.folders.values()].find((f) => key(f.name) === key(name));
    return folder ? (this.folderMembersById.get(folder.id) ?? new Set()) : null;
  }

  decorate(id: number): { tag_ids: string[]; folder_ids: string[] } {
    const tag_ids: string[] = [];
    const folder_ids: string[] = [];
    for (const [tagId, set] of this.tagMembersById) if (set.has(id)) tag_ids.push(tagId);
    for (const [folderId, set] of this.folderMembersById) if (set.has(id)) folder_ids.push(folderId);
    return { tag_ids, folder_ids };
  }
}
