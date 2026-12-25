// Search for the mock mode: a faithful subset of the Gmail syntax (spec §5), in memory.
// Never throws: unknown or invalid operators produce a warning.

import { fold } from "../lib/fold";
import { highlightText } from "../lib/highlight";
import { systemLabel, type SystemLabel } from "../lib/labels";
import type { AnnotationResolver } from "./mockAnnotations";
import { pushUnique, warning, type WarningCode } from "./mockMessages";
import type { Address, MessageSummary, SearchResponse, SortOrder, Statistics, StatisticsGroupBy, Warning } from "./types";
import type { MockMessage } from "./mockData";

type Token =
  | { t: "lp" | "rp" | "lb" | "rb" | "or" | "neg" }
  | { t: "term"; field: string | null; value: string; phrase: boolean; raw: string };

function tokenize(input: string): Token[] {
  const out: Token[] = [];
  let i = 0;
  const n = input.length;
  const readPhrase = (): string => {
    // input[i] === '"'
    const end = input.indexOf('"', i + 1);
    const value = end === -1 ? input.slice(i + 1) : input.slice(i + 1, end);
    i = end === -1 ? n : end + 1;
    return value;
  };
  while (i < n) {
    const c = input[i] ?? "";
    if (/\s/.test(c)) {
      i++;
      continue;
    }
    if (c === "(" || c === ")" || c === "{" || c === "}") {
      out.push({ t: c === "(" ? "lp" : c === ")" ? "rp" : c === "{" ? "lb" : "rb" });
      i++;
      continue;
    }
    if (c === "|") {
      out.push({ t: "or" });
      i++;
      continue;
    }
    if (c === "-" && i + 1 < n && !/\s/.test(input[i + 1] ?? "")) {
      out.push({ t: "neg" });
      i++;
      continue;
    }
    if (c === '"') {
      const value = readPhrase();
      out.push({ t: "term", field: null, value, phrase: true, raw: `"${value}"` });
      continue;
    }
    let j = i;
    while (j < n && !/[\s(){}"]/.test(input[j] ?? "")) j++;
    const word = input.slice(i, j);
    i = j;
    const colon = word.indexOf(":");
    if (colon > 0 && /^[a-z_]+$/i.test(word.slice(0, colon))) {
      const field = word.slice(0, colon).toLowerCase();
      const rest = word.slice(colon + 1);
      if (rest === "" && input[i] === '"') {
        const value = readPhrase();
        out.push({ t: "term", field, value, phrase: true, raw: `${field}:"${value}"` });
        continue;
      }
      out.push({ t: "term", field, value: rest, phrase: false, raw: word });
      continue;
    }
    if (word === "OR") out.push({ t: "or" });
    else if (word !== "AND") out.push({ t: "term", field: null, value: word, phrase: false, raw: word });
  }
  return out;
}

type Pred = (m: Indexed) => boolean;
type Node = { k: "and" | "or"; items: Node[] } | { k: "not"; item: Node } | { k: "pred"; fn: Pred; score?: (m: Indexed) => number };

interface Indexed {
  msg: MockMessage;
  subject: string[];
  from: string[];
  fromFull: string[];
  to: string[];
  toFull: string[];
  cc: string[];
  ccFull: string[];
  body: string[];
  filename: string[];
  filenameFull: string[];
  /** Text extracted from the attachments (v0.6). */
  attachment: string[];
  labels: string[];
}

function textTokens(s: string): string[] {
  return fold(s)
    .split(/[^\p{L}\p{N}]+/u)
    .filter(Boolean);
}

function emailTokens(list: readonly Address[]): { tokens: string[]; full: string[] } {
  const tokens: string[] = [];
  const full: string[] = [];
  for (const addr of list) {
    if (addr.name) tokens.push(...textTokens(addr.name));
    if (addr.address) {
      const f = fold(addr.address);
      full.push(f);
      tokens.push(...f.split(/[^\p{L}\p{N}]+/u).filter(Boolean));
      const at = f.indexOf("@");
      if (at >= 0) full.push(f.slice(at + 1));
    }
  }
  return { tokens, full };
}

function indexMessage(msg: MockMessage): Indexed {
  const s = msg.summary;
  const from = emailTokens(s.from);
  const to = emailTokens([...s.to, ...s.cc]);
  const cc = emailTokens(s.cc);
  return {
    msg,
    subject: textTokens(s.subject),
    from: from.tokens,
    fromFull: from.full,
    to: to.tokens,
    toFull: to.full,
    cc: cc.tokens,
    ccFull: cc.full,
    body: textTokens(msg.text_body ?? ""),
    filename: s.attachment_names.flatMap(textTokens),
    filenameFull: s.attachment_names.map((n) => fold(n)),
    attachment: textTokens(msg.attachment_text ?? ""),
    labels: s.labels.map((l) => fold(l)),
  };
}

function containsSeq(hay: readonly string[], needle: readonly string[], prefixLast: boolean): boolean {
  if (needle.length === 0) return false;
  outer: for (let i = 0; i + needle.length <= hay.length; i++) {
    for (let k = 0; k < needle.length; k++) {
      const h = hay[i + k] ?? "";
      const nd = needle[k] ?? "";
      const ok = prefixLast && k === needle.length - 1 ? h.startsWith(nd) : h === nd;
      if (!ok) continue outer;
    }
    return true;
  }
  return false;
}

function matcher(value: string): { tokens: string[]; prefix: boolean; folded: string } {
  const prefix = value.endsWith("*");
  const clean = value.replace(/\*+$/, "");
  return { tokens: textTokens(clean), prefix, folded: fold(clean).trim() };
}

function countIn(hay: readonly string[], tokens: readonly string[]): number {
  return tokens.reduce((n, t) => n + hay.filter((h) => h === t).length, 0);
}

// `is:` / `in:`: system labels, English and French names (like `query/parser.rs`).
const IS_LABELS: Record<string, SystemLabel> = { unread: "unread", starred: "starred", important: "important" };
const IN_LABELS: Record<string, SystemLabel> = {
  inbox: "inbox",
  sent: "sent",
  drafts: "drafts",
  draft: "drafts",
  spam: "spam",
  trash: "trash",
};

function startOfDay(y: number, m: number, d: number): number | null {
  if (m < 1 || m > 12 || d < 1 || d > 31) return null;
  const t = new Date(y, m - 1, d).getTime();
  return Number.isNaN(t) ? null : t / 1000;
}

function parseDate(v: string): number | null {
  let m = /^(\d{4})[/-](\d{1,2})[/-](\d{1,2})$/.exec(v);
  if (m) return startOfDay(Number(m[1]), Number(m[2]), Number(m[3]));
  m = /^(\d{1,2})\/(\d{1,2})\/(\d{4})$/.exec(v);
  if (m) return startOfDay(Number(m[3]), Number(m[2]), Number(m[1]));
  m = /^(\d{4})[/-](\d{1,2})$/.exec(v);
  if (m) return startOfDay(Number(m[1]), Number(m[2]), 1);
  m = /^(\d{4})$/.exec(v);
  if (m) return startOfDay(Number(m[1]), 1, 1);
  return null;
}

function parseAge(v: string): number | null {
  const m = /^(\d+)([dwmy])$/i.exec(v);
  if (!m) return null;
  const n = Number(m[1]);
  const unit = (m[2] ?? "d").toLowerCase();
  const days = unit === "d" ? 1 : unit === "w" ? 7 : unit === "m" ? 30 : 365;
  return n * days * 86400;
}

/** Like `parse_size` (src-tauri/src/query/values.rs): integer, K/M/G unit, optional b/o suffix. */
function parseSize(v: string): number | null {
  const m = /^(\d+)([kmg]?)[bo]?$/i.exec(v.trim());
  if (!m) return null;
  const mult = { "": 1, k: 1024, m: 1024 ** 2, g: 1024 ** 3 }[(m[2] ?? "").toLowerCase()] ?? 1;
  return Number(m[1]) * mult;
}

class Parser {
  private pos = 0;
  readonly warnings: Warning[] = [];
  readonly highlight: string[] = [];
  constructor(
    private readonly tokens: Token[],
    private readonly nowSec: number,
    private readonly ann: AnnotationResolver | null = null,
  ) {}

  parse(): Node {
    const items: Node[] = [];
    while (this.pos < this.tokens.length) {
      items.push(this.parseOr());
      // stray closing parenthesis: ignored
      if (this.peek()?.t === "rp" || this.peek()?.t === "rb") this.pos++;
    }
    return { k: "and", items };
  }

  private peek(): Token | undefined {
    return this.tokens[this.pos];
  }

  private parseOr(): Node {
    const items = [this.parseAnd()];
    while (this.peek()?.t === "or") {
      this.pos++;
      items.push(this.parseAnd());
    }
    return items.length === 1 ? (items[0] as Node) : { k: "or", items };
  }

  private parseAnd(): Node {
    const items: Node[] = [];
    for (let tok = this.peek(); tok && tok.t !== "or" && tok.t !== "rp" && tok.t !== "rb"; tok = this.peek()) {
      const node = this.parseUnary(false);
      if (node) items.push(node);
    }
    return { k: "and", items };
  }

  private parseUnary(negated: boolean): Node | null {
    const tok = this.peek();
    if (!tok) return null;
    if (tok.t === "neg") {
      this.pos++;
      const inner = this.parseUnary(true);
      return inner ? { k: "not", item: inner } : null;
    }
    if (tok.t === "lp") {
      this.pos++;
      const inner = this.parseOr();
      if (this.peek()?.t === "rp") this.pos++;
      return inner;
    }
    if (tok.t === "lb") {
      this.pos++;
      const items: Node[] = [];
      for (let t = this.peek(); t && t.t !== "rb"; t = this.peek()) {
        if (t.t === "or" || t.t === "rp") {
          this.pos++;
          continue;
        }
        const node = this.parseUnary(negated);
        if (node) items.push(node);
      }
      if (this.peek()?.t === "rb") this.pos++;
      return { k: "or", items };
    }
    this.pos++;
    if (tok.t !== "term") return null;
    return this.compileTerm(tok, negated);
  }

  private free(value: string, phrase: boolean, negated: boolean): Node | null {
    const { tokens, prefix } = matcher(value);
    if (tokens.length === 0) return null;
    if (!negated) this.highlight.push(...tokens);
    const usePrefix = prefix && !phrase;
    // like the backend: free text also searches the attachment text, with a low boost
    const fields = (m: Indexed) => [m.subject, m.from, m.to, m.body, m.filename, m.attachment];
    return {
      k: "pred",
      fn: (m) => fields(m).some((f) => containsSeq(f, tokens, usePrefix)) || (tokens.length === 1 && m.fromFull.includes(fold(value))),
      score: (m) =>
        3 * countIn(m.subject, tokens) + 2 * countIn(m.from, tokens) + countIn(m.body, tokens) + 0.3 * countIn(m.attachment, tokens),
    };
  }

  private compileTerm(tok: Extract<Token, { t: "term" }>, negated: boolean): Node | null {
    const { field, value, phrase } = tok;
    if (field === null) return this.free(value, phrase, negated);
    const v = fold(value).trim();
    const warn = (code: WarningCode, params: Record<string, string>) => {
      pushUnique(this.warnings, warning(code, params));
      return null;
    };
    if (!v && field !== "has") return warn("missing_value", { op: field });

    const addrField = (get: (m: Indexed) => [string[], string[]]): Node => {
      const { tokens, prefix } = matcher(value);
      // like the backend: a quoted full address matches that address only
      const exact = phrase && v.includes("@") && !/\s/.test(v);
      return {
        k: "pred",
        fn: (m) => {
          const [toks, full] = get(m);
          return full.includes(v) || (!exact && containsSeq(toks, tokens, prefix));
        },
      };
    };
    const textField = (get: (m: Indexed) => string[], highlight: boolean): Node | null => {
      const { tokens, prefix } = matcher(value);
      if (tokens.length === 0) return null;
      if (highlight && !negated) this.highlight.push(...tokens);
      return { k: "pred", fn: (m) => containsSeq(get(m), tokens, prefix && !phrase) };
    };
    const label = (name: string): Node => ({ k: "pred", fn: (m) => m.labels.includes(name) });
    const system = (which: SystemLabel): Node => ({
      k: "pred",
      fn: (m) => m.msg.summary.labels.some((l) => systemLabel(l) === which),
    });
    const members = (set: ReadonlySet<number> | null, unknown: Warning): Node => {
      // warning of `AnnotationStore::resolve_query` (Rust), without duplicates
      if (!set) pushUnique(this.warnings, unknown);
      return { k: "pred", fn: (m) => set?.has(m.msg.summary.id) ?? false };
    };

    switch (field) {
      case "from":
        return addrField((m) => [m.from, m.fromFull]);
      case "to":
        return addrField((m) => [m.to, m.toFull]);
      case "cc":
        return addrField((m) => [m.cc, m.ccFull]);
      case "bcc":
        return { k: "pred", fn: () => false };
      case "subject":
        return textField((m) => m.subject, true);
      case "body":
        return textField((m) => m.body, true);
      case "attachment":
        return textField((m) => m.attachment, true);
      case "filename": {
        const { tokens } = matcher(value);
        return { k: "pred", fn: (m) => m.filenameFull.includes(v) || containsSeq(m.filename, tokens, false) };
      }
      case "label":
        return label(v);
      case "has":
        if (v === "attachment") return { k: "pred", fn: (m) => m.msg.summary.has_attachment };
        return warn("unsupported_value", { op: "has", value });
      case "is":
        if (v === "read") return { k: "not", item: system("unread") };
        if (IS_LABELS[v]) return system(IS_LABELS[v] ?? "unread");
        return warn("unsupported_value", { op: "is", value });
      case "in": {
        if (v === "anywhere") return { k: "and", items: [] };
        const sys = IN_LABELS[v];
        return sys ? system(sys) : label(v);
      }
      case "tag":
        return members(this.ann?.tagMembers(value.trim()) ?? null, warning("unknown_tag", { name: value.trim() }));
      case "folder":
        return members(this.ann?.folderMembers(value.trim()) ?? null, warning("unknown_folder", { name: value.trim() }));
      case "thread":
        return { k: "pred", fn: (m) => m.msg.summary.thread_id === value };
      case "before":
      case "after": {
        const ts = parseDate(value);
        if (ts === null) return warn("invalid_date", { op: field, value });
        return {
          k: "pred",
          fn: (m) => {
            const d = m.msg.summary.date;
            if (d === null) return false;
            return field === "before" ? d < ts : d >= ts;
          },
        };
      }
      case "older_than":
      case "newer_than": {
        const age = parseAge(value);
        if (age === null) return warn("invalid_duration", { op: field, value });
        const limit = this.nowSec - age;
        return {
          k: "pred",
          fn: (m) => {
            const d = m.msg.summary.date;
            if (d === null) return false;
            return field === "older_than" ? d < limit : d > limit;
          },
        };
      }
      case "larger":
      case "smaller": {
        const size = parseSize(value);
        if (size === null) return warn("invalid_size", { op: field, value });
        return { k: "pred", fn: (m) => (field === "larger" ? m.msg.summary.size > size : m.msg.summary.size < size) };
      }
      default:
        warn("unknown_operator", { op: field });
        return this.free(tok.raw, false, negated);
    }
  }
}

function evaluate(node: Node, m: Indexed): boolean {
  switch (node.k) {
    case "and":
      return node.items.every((n) => evaluate(n, m));
    case "or":
      return node.items.length === 0 || node.items.some((n) => evaluate(n, m));
    case "not":
      return !evaluate(node.item, m);
    case "pred":
      return node.fn(m);
  }
}

function score(node: Node, m: Indexed): number {
  switch (node.k) {
    case "and":
    case "or":
      return node.items.reduce((s, n) => s + score(n, m), 0);
    case "not":
      return 0;
    case "pred":
      return node.score ? node.score(m) : 0;
  }
}

function escapeHtml(s: string): string {
  return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;").replace(/'/g, "&#39;");
}

function makeSnippet(body: string, terms: string[]): string | null {
  if (terms.length === 0) return null;
  const text = body.replace(/\s+/g, " ").trim();
  const segs = highlightText(text, terms);
  let offset = 0;
  let first = -1;
  for (const s of segs) {
    if (s.hit) {
      first = offset;
      break;
    }
    offset += s.text.length;
  }
  if (first < 0) return null;
  // short window before the match, aligned on the start of a word
  let start = Math.max(0, first - 24);
  if (start > 0) {
    const space = text.indexOf(" ", start);
    start = space !== -1 && space < first ? space + 1 : start;
  }
  const slice = (start > 0 ? "…" : "") + text.slice(start, start + 180) + (start + 180 < text.length ? "…" : "");
  return highlightText(slice, terms)
    .map((s) => (s.hit ? `<b>${escapeHtml(s.text)}</b>` : escapeHtml(s.text)))
    .join("");
}

const cache = new WeakMap<MockMessage, Indexed>();

function indexed(m: MockMessage): Indexed {
  let idx = cache.get(m);
  if (!idx) {
    idx = indexMessage(m);
    cache.set(m, idx);
  }
  return idx;
}

function run(messages: readonly MockMessage[], query: string, now: number, ann: AnnotationResolver | null) {
  const parser = new Parser(tokenize(query), Math.floor(now / 1000), ann);
  const ast = parser.parse();
  const hits = messages.map(indexed).filter((m) => evaluate(ast, m));
  return { parser, ast, hits };
}

/** Ids of ALL the messages matching the query (add_search_to_folder). */
export function mockSearchIds(
  messages: readonly MockMessage[],
  query: string,
  now: number = Date.now(),
  ann: AnnotationResolver | null = null,
): number[] {
  return run(messages, query, now, ann).hits.map((h) => h.msg.summary.id);
}

export function mockSearch(
  messages: readonly MockMessage[],
  query: string,
  offset: number,
  limit: number,
  sort: SortOrder,
  now: number = Date.now(),
  ann: AnnotationResolver | null = null,
): SearchResponse {
  const started = performance.now();
  const { parser, ast, hits } = run(messages, query, now, ann);
  const terms = [...new Set(parser.highlight)];

  const byDate = (x: Indexed, y: Indexed) => (y.msg.summary.date ?? 0) - (x.msg.summary.date ?? 0) || y.msg.summary.id - x.msg.summary.id;
  // like the backend: the results found only through attachment text form a second tier
  const onlyThroughAttachments = (h: Indexed) => h.attachment.length > 0 && !evaluate(ast, { ...h, attachment: [] });
  if (sort === "relevance") {
    const scores = new Map(hits.map((h) => [h, score(ast, h)]));
    const tiers = new Map(hits.map((h) => [h, onlyThroughAttachments(h) ? 1 : 0]));
    hits.sort(
      (x, y) =>
        (tiers.get(x) ?? 0) - (tiers.get(y) ?? 0) || (scores.get(y) ?? 0) - (scores.get(x) ?? 0) || byDate(x, y),
    );
  } else if (sort === "date_asc") {
    hits.sort((x, y) => -byDate(x, y));
  } else {
    hits.sort(byDate);
  }

  const safeOffset = Math.max(0, Math.floor(offset));
  const safeLimit = Math.min(200, Math.max(0, Math.floor(limit)));
  const items: MessageSummary[] = hits.slice(safeOffset, safeOffset + safeLimit).map((h) => ({
    ...h.msg.summary,
    // the body first, the attachment text when the body has no match
    snippet: makeSnippet(h.msg.text_body ?? "", terms) ?? makeSnippet(h.msg.attachment_text ?? "", terms),
    ...(ann ? ann.decorate(h.msg.summary.id) : { tag_ids: [], folder_ids: [] }),
    // only when no searched word is found outside the attachments (`matched_in` is `["attachment"]`)
    attachment_match: onlyThroughAttachments(h) && !terms.some((t) => [h.subject, h.from, h.to, h.body, h.filename].some((f) => f.includes(t))),
  }));
  return {
    total: hits.length,
    items,
    highlight_terms: terms,
    warnings: parser.warnings,
    took_ms: Math.max(1, Math.round(performance.now() - started)),
  };
}

/** Clamps `limit` to `min..max` (an invalid number gives `min`). */
function clampLimit(limit: number, min: number, max: number): number {
  const n = Math.floor(limit);
  return Number.isFinite(n) ? Math.min(max, Math.max(min, n)) : min;
}

function bucketKeys(m: MockMessage, groupBy: StatisticsGroupBy): string[] {
  const s = m.summary;
  const address = fold(s.from.find((a) => a.address?.trim())?.address?.trim() ?? "");
  switch (groupBy) {
    case "sender":
      return address ? [address] : [];
    case "domain": {
      const at = address.lastIndexOf("@");
      return at >= 0 && at < address.length - 1 ? [address.slice(at + 1)] : [];
    }
    case "label":
      return [...new Set(s.labels)];
    // local time, like `after:` and `before:` (and the backend)
    case "month": {
      if (s.date === null) return [];
      const d = new Date(s.date * 1000);
      return [`${String(d.getFullYear()).padStart(4, "0")}-${String(d.getMonth() + 1).padStart(2, "0")}`];
    }
    case "weekday": {
      if (s.date === null) return [];
      const day = new Date(s.date * 1000).getDay();
      return [String(day === 0 ? 7 : day)];
    }
  }
}

/**
 * `get_statistics`: message counts of the results of `query` grouped by `groupBy` (contract in
 * `Statistics`), `limit` clamped to 1..100.
 */
export function mockStatistics(
  messages: readonly MockMessage[],
  query: string,
  groupBy: StatisticsGroupBy,
  limit: number,
  now: number = Date.now(),
  ann: AnnotationResolver | null = null,
): Statistics {
  const { hits } = run(messages, query, now, ann);
  const counts = new Map<string, number>();
  for (const h of hits) for (const key of bucketKeys(h.msg, groupBy)) counts.set(key, (counts.get(key) ?? 0) + 1);
  const max = clampLimit(limit, 1, 100);
  const all = [...counts].map(([key, count]) => ({ key, count }));
  const byKey = (x: { key: string }, y: { key: string }) => (x.key < y.key ? -1 : x.key > y.key ? 1 : 0);
  let buckets;
  if (groupBy === "month" || groupBy === "weekday") {
    buckets = all.sort(byKey).slice(-max);
  } else {
    buckets = all.sort((x, y) => y.count - x.count || byKey(x, y)).slice(0, max);
  }
  return { total: hits.length, group_by: groupBy, buckets };
}

/** Words too common to make two messages similar. */
const STOP_WORDS = new Set([
  "about", "after", "also", "been", "before", "could", "dear", "from", "have", "here", "hello", "just", "more",
  "please", "that", "thanks", "than", "their", "them", "then", "there", "these", "they", "this", "what", "when",
  "which", "will", "with", "would", "your", "yours",
]);

function similarityWords(m: MockMessage): Set<string> {
  const s = m.summary;
  const words = [s.subject, m.text_body ?? "", ...s.attachment_names].flatMap(textTokens);
  return new Set(words.filter((w) => w.length >= 4 && !STOP_WORDS.has(w) && !/^\d+$/.test(w)));
}

/**
 * `search_similar`: messages sharing at least two significant words (subject, body, attachment
 * names) with message `id`, most shared words first; the message itself and its copies (same
 * Message-ID) excluded, `limit` clamped to 1..50. Unknown id: [].
 */
export function mockSimilar(messages: readonly MockMessage[], id: number, limit: number): MessageSummary[] {
  const source = messages.find((m) => m.summary.id === id);
  if (!source) return [];
  const words = similarityWords(source);
  const messageId = source.summary.message_id;
  const scored = messages
    .filter((m) => m.summary.id !== id && (messageId === null || m.summary.message_id !== messageId))
    .map((m) => {
      let shared = 0;
      for (const w of similarityWords(m)) if (words.has(w)) shared++;
      return { m, shared };
    })
    .filter((x) => x.shared >= 2);
  scored.sort((x, y) => y.shared - x.shared || (y.m.summary.date ?? 0) - (x.m.summary.date ?? 0) || x.m.summary.id - y.m.summary.id);
  return scored.slice(0, clampLimit(limit, 1, 50)).map((x) => ({ ...x.m.summary, snippet: null }));
}
