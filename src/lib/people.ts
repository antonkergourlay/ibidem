// People directory on the client: the filter and the sorts of the backend (`index/people.rs`),
// the quoted queries of the card, and the aggregation the mock uses as its backend.

import type { Address, PeopleOrder, PeopleSort, Person } from "../api/types";
import { fold } from "./fold";

export { fold };

/** Display names kept per person (backend `MAX_NAMES`). */
const MAX_NAMES = 5;

/** Folded words of a filter, split on whitespace. */
function queryWords(query: string): string[] {
  return fold(query).split(/\s+/).filter(Boolean);
}

// Folded texts of each person, computed once per Person object: the directory is loaded once and
// filtered on every keystroke (tens of thousands of people), so nothing is folded twice.
const haystacks = new WeakMap<Person, string>();
const nameKeys = new WeakMap<Person, string | null>();
const addressKeys = new WeakMap<Person, string>();

function cached<T>(map: WeakMap<Person, T>, p: Person, compute: (p: Person) => T): T {
  if (map.has(p)) return map.get(p) as T;
  const value = compute(p);
  map.set(p, value);
  return value;
}

/** Folded name, address and domain, one per line (words contain no line break). */
function haystack(p: Person): string {
  return cached(haystacks, p, (x) => fold(`${x.name ?? ""}\n${x.address}\n${x.domain ?? ""}`));
}

/**
 * The people whose folded name, address or domain contains every word of `query` (case- and
 * accent-insensitive substrings, like the backend). No word keeps everyone.
 */
export function filterPeople(items: readonly Person[], query: string): Person[] {
  const words = queryWords(query);
  if (words.length === 0) return [...items];
  return items.filter((p) => {
    const text = haystack(p);
    return words.every((w) => text.includes(w));
  });
}

/** Ascending for name and address, descending for the counts and the dates. */
export function defaultOrder(sort: PeopleSort): PeopleOrder {
  return sort === "name" || sort === "address" ? "asc" : "desc";
}

function cmp<T extends number | string>(a: T, b: T): number {
  return a < b ? -1 : a > b ? 1 : 0;
}

function byMessagesThenAddress(a: Person, b: Person): number {
  return b.messages - a.messages || cmp(a.address, b.address);
}

/** Compares two optional keys in `order`; a missing key comes after every value in both orders. */
function noneLast<T extends number | string>(a: T | null, b: T | null, order: PeopleOrder): number {
  if (a !== null && b !== null) return order === "asc" ? cmp(a, b) : cmp(b, a);
  if (a !== null) return -1;
  if (b !== null) return 1;
  return 0;
}

const COUNTS: Partial<Record<PeopleSort, (p: Person) => number>> = {
  messages: (p) => p.messages,
  from: (p) => p.from_count,
  to: (p) => p.to_count,
  threads: (p) => p.threads,
  attachments: (p) => p.attachments,
};

/**
 * A sorted copy, with the rules of the backend: names and addresses compare folded, a missing
 * name or date comes last in both orders, ties fall back to messages descending, then address.
 */
export function sortPeople(items: readonly Person[], sort: PeopleSort, order: PeopleOrder): Person[] {
  if (sort === "name" || sort === "address") {
    const keyed = items.map((p) => ({
      p,
      key:
        sort === "name"
          ? cached(nameKeys, p, (x) => (x.name === null ? null : fold(x.name)))
          : cached(addressKeys, p, (x) => fold(x.address)),
    }));
    keyed.sort((a, b) => noneLast(a.key, b.key, order) || byMessagesThenAddress(a.p, b.p));
    return keyed.map((k) => k.p);
  }
  const out = [...items];
  if (sort === "first" || sort === "last") {
    const date = (p: Person) => (sort === "first" ? p.first_date : p.last_date);
    return out.sort((a, b) => noneLast(date(a), date(b), order) || byMessagesThenAddress(a, b));
  }
  const count = COUNTS[sort] ?? ((p: Person) => p.messages);
  return out.sort((a, b) => (order === "asc" ? count(a) - count(b) : count(b) - count(a)) || byMessagesThenAddress(a, b));
}

/**
 * The searches of the card, the address always in double quotes (an unquoted address also
 * matches its parts): `to` excludes the messages they sent, so its count is `to_count`.
 */
export function personQueries(address: string): { all: string; from: string; to: string; attachments: string } {
  const q = `"${address}"`;
  const all = `{from:${q} to:${q} cc:${q}}`;
  return { all, from: `from:${q}`, to: `{to:${q} cc:${q}} -from:${q}`, attachments: `${all} has:attachment` };
}

/** Domain of an address: the part after the last `@`, lowercased (backend `address_domain`). */
function addressDomain(address: string): string | null {
  const at = address.trim().lastIndexOf("@");
  if (at < 0) return null;
  const domain = address
    .trim()
    .slice(at + 1)
    .replace(/^[\s<>]+|[\s<>]+$/g, "")
    .replace(/\.+$/, "");
  return domain ? domain.toLowerCase() : null;
}

interface Accumulator {
  names: Map<string, number>;
  messages: number;
  from_count: number;
  to_count: number;
  first_date: number | null;
  last_date: number | null;
  threads: Set<string>;
  attachments: number;
}

/**
 * The directory of a list of messages, with the rules of the backend scan: one entry per
 * lowercased address of From, To or Cc, each address counted once per message (as `from` when
 * it is in From), unknown dates (null or 0) ignored, sorted by messages then address.
 */
export function aggregatePeople(
  messages: readonly { from: Address[]; to: Address[]; cc: Address[]; date: number | null; thread_id: string; attachment_count: number }[],
): Person[] {
  const people = new Map<string, Accumulator>();
  for (const m of messages) {
    const inMessage = new Map<string, { from: boolean; names: string[] }>();
    for (const [list, inFrom] of [
      [m.from, true],
      [m.to, false],
      [m.cc, false],
    ] as const) {
      for (const a of list) {
        const key = a.address?.trim().toLowerCase();
        if (!key) continue;
        const entry = inMessage.get(key) ?? { from: false, names: [] };
        entry.from ||= inFrom;
        const name = a.name?.trim();
        if (name && !entry.names.includes(name)) entry.names.push(name);
        inMessage.set(key, entry);
      }
    }
    const date = m.date ? m.date : null;
    for (const [address, seen] of inMessage) {
      let acc = people.get(address);
      if (!acc) {
        acc = { names: new Map(), messages: 0, from_count: 0, to_count: 0, first_date: null, last_date: null, threads: new Set(), attachments: 0 };
        people.set(address, acc);
      }
      acc.messages++;
      if (seen.from) acc.from_count++;
      else acc.to_count++;
      if (date !== null) {
        acc.first_date = acc.first_date === null ? date : Math.min(acc.first_date, date);
        acc.last_date = acc.last_date === null ? date : Math.max(acc.last_date, date);
      }
      if (m.thread_id) acc.threads.add(m.thread_id);
      acc.attachments += m.attachment_count;
      for (const name of seen.names) acc.names.set(name, (acc.names.get(name) ?? 0) + 1);
    }
  }
  const out: Person[] = [];
  for (const [address, acc] of people) {
    // stable sort: equal counts keep the first-seen order
    const names = [...acc.names.entries()]
      .sort((x, y) => y[1] - x[1])
      .slice(0, MAX_NAMES)
      .map(([name]) => name);
    out.push({
      address,
      name: names[0] ?? null,
      names,
      domain: addressDomain(address),
      messages: acc.messages,
      from_count: acc.from_count,
      to_count: acc.to_count,
      first_date: acc.first_date,
      last_date: acc.last_date,
      threads: acc.threads.size,
      attachments: acc.attachments,
    });
  }
  return out.sort(byMessagesThenAddress);
}

/** One or two letters for the avatar of a person: first and last word of the name, else the address. */
export function personInitials(p: Pick<Person, "name" | "address">): string {
  const first = (s: string) => /[\p{L}\p{N}]/u.exec(s)?.[0] ?? "";
  const words = (p.name ?? "").split(/\s+/).map(first).filter(Boolean);
  const letters = words.length >= 2 ? `${words[0]}${words[words.length - 1]}` : (words[0] ?? first(p.address));
  return letters.toUpperCase();
}
