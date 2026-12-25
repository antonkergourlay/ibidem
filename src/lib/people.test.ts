import { describe, expect, test, vi } from "vitest";
import type { Address, Person } from "../api/types";
import { fold as foldImpl } from "./fold";
import { formatDate, formatMonth } from "./format";
import { aggregatePeople, defaultOrder, filterPeople, fold, personInitials, personQueries, sortPeople } from "./people";

// the real folding, counted: the per-person folded texts must be computed once
vi.mock("./fold", async (importOriginal) => {
  const actual = await importOriginal<typeof import("./fold")>();
  return { ...actual, fold: vi.fn(actual.fold) };
});

function person(p: Partial<Person> & { address: string }): Person {
  return {
    name: null,
    names: [],
    domain: p.address.split("@")[1] ?? null,
    messages: 1,
    from_count: 1,
    to_count: 0,
    first_date: null,
    last_date: null,
    threads: 1,
    attachments: 0,
    ...p,
  };
}

const addr = (name: string | null, address: string | null): Address => ({ name, address });

function message(
  from: Address[],
  to: Address[],
  cc: Address[],
  date: number | null,
  thread_id: string,
  attachment_count = 0,
) {
  return { from, to, cc, date, thread_id, attachment_count };
}

describe("people", () => {
  test("fold lowercases and strips accents", () => {
    expect(fold("Émile ÇA García")).toBe("emile ca garcia");
  });

  test("filter_folds_accents", () => {
    const emma = person({ name: "Emma García", names: ["Emma García"], address: "emma.garcia@example.es" });
    expect(filterPeople([emma], "garcia")).toHaveLength(1);
    expect(filterPeople([emma], "GARCÍA example.es")).toHaveLength(1);
    expect(filterPeople([emma], "garcia github")).toHaveLength(0);
    expect(filterPeople([emma], "   ")).toHaveLength(1);
  });

  test("sortPeople orders and breaks ties", () => {
    const zoe = person({ name: "Zoé", address: "zoe@x.org", messages: 2 });
    const anna = person({ name: "anna", address: "anna@x.org", messages: 2 });
    const nameless = person({ address: "aaa@x.org", messages: 9 });
    const byName = sortPeople([nameless, zoe, anna], "name", "asc").map((p) => p.address);
    expect(byName).toEqual(["anna@x.org", "zoe@x.org", "aaa@x.org"]);
    // a missing name stays last in both orders
    expect(sortPeople([nameless, zoe, anna], "name", "desc").map((p) => p.address)).toEqual([
      "zoe@x.org",
      "anna@x.org",
      "aaa@x.org",
    ]);
    // equal counts: address ascending
    const b = person({ address: "b@x.org", messages: 5 });
    const a = person({ address: "a@x.org", messages: 5 });
    const c = person({ address: "c@x.org", messages: 7 });
    expect(sortPeople([b, a, c], "messages", "desc").map((p) => p.address)).toEqual(["c@x.org", "a@x.org", "b@x.org"]);
    expect(sortPeople([b, a, c], "messages", "asc").map((p) => p.address)).toEqual(["a@x.org", "b@x.org", "c@x.org"]);
    // missing dates last, ties on messages desc then address
    const dated = person({ address: "d@x.org", first_date: 100, messages: 1 });
    const undated = person({ address: "e@x.org", messages: 50 });
    expect(sortPeople([undated, dated], "first", "desc").map((p) => p.address)).toEqual(["d@x.org", "e@x.org"]);
    expect(sortPeople([undated, dated], "first", "asc").map((p) => p.address)).toEqual(["d@x.org", "e@x.org"]);
    // the input is not modified
    const input = [b, a];
    sortPeople(input, "address", "asc");
    expect(input).toEqual([b, a]);
  });

  test("the folded texts of a person are computed once and reused", () => {
    const folds = vi.mocked(foldImpl);
    const people = [
      person({ name: "Émile Zola", address: "emile@x.org" }),
      person({ name: "Anna", address: "anna@x.org" }),
    ];
    folds.mockClear();
    filterPeople(people, "zola");
    // the query, then one haystack per person
    expect(folds).toHaveBeenCalledTimes(3);
    folds.mockClear();
    expect(filterPeople(people, "emile")).toHaveLength(1);
    expect(folds).toHaveBeenCalledTimes(1);
    folds.mockClear();
    sortPeople(people, "name", "asc");
    sortPeople(people, "name", "desc");
    sortPeople(people, "address", "asc");
    sortPeople(people, "address", "asc");
    // two name keys, then two address keys, each computed once
    expect(folds).toHaveBeenCalledTimes(4);
    // a new Person object (a new load) is folded again
    folds.mockClear();
    filterPeople([{ ...people[0]! }], "zola");
    expect(folds).toHaveBeenCalledTimes(2);
  });

  test("defaultOrder is ascending for name and address only", () => {
    expect(defaultOrder("name")).toBe("asc");
    expect(defaultOrder("address")).toBe("asc");
    expect(defaultOrder("messages")).toBe("desc");
    expect(defaultOrder("last")).toBe("desc");
  });

  test("personQueries quotes the address", () => {
    const q = personQueries("a@b.c");
    expect(q.from).toBe('from:"a@b.c"');
    expect(q.to).toBe('{to:"a@b.c" cc:"a@b.c"} -from:"a@b.c"');
    expect(q.all).toBe('{from:"a@b.c" to:"a@b.c" cc:"a@b.c"}');
    expect(q.attachments).toBe(`${q.all} has:attachment`);
  });

  test("aggregatePeople counts like the backend", () => {
    const alice = addr("Alice Example", "a@example.com");
    const bob = addr(null, "b@example.com");
    const carol = addr(null, "c@example.com");
    const day = (n: number) => Date.UTC(2024, 0, n, 10) / 1000;
    const people = aggregatePeople([
      message([alice], [bob], [carol], day(1), "t1"),
      message([alice], [bob], [], day(2), "t2"),
      message([alice], [bob], [], day(3), "t3"),
    ]);
    expect(people.map((p) => p.address)).toEqual(["a@example.com", "b@example.com", "c@example.com"]);
    const [a, b, c] = people;
    expect(a).toMatchObject({
      name: "Alice Example",
      names: ["Alice Example"],
      domain: "example.com",
      messages: 3,
      from_count: 3,
      to_count: 0,
      threads: 3,
      attachments: 0,
      first_date: day(1),
      last_date: day(3),
    });
    expect(b).toMatchObject({ name: null, names: [], messages: 3, from_count: 0, to_count: 3 });
    expect(c).toMatchObject({ messages: 1, from_count: 0, to_count: 1 });

    // same address in From and Cc: once, as from; addresses lowercased and trimmed; unknown dates ignored
    const self = aggregatePeople([
      message([addr("Dan", " Dan@Example.com ")], [], [addr("Daniel", "dan@example.com")], 0, "t", 2),
      message([], [addr("Dan", "dan@example.com")], [], null, "t", 1),
      message([addr("Nobody", null), addr("Name only", "")], [], [], day(4), "u"),
    ]);
    expect(self).toHaveLength(1);
    expect(self[0]).toMatchObject({
      address: "dan@example.com",
      name: "Dan",
      names: ["Dan", "Daniel"],
      messages: 2,
      from_count: 1,
      to_count: 1,
      first_date: null,
      last_date: null,
      threads: 1,
      attachments: 3,
    });
  });

  test("personInitials", () => {
    expect(personInitials({ name: "Olivia Bennett", address: "o@x.org" })).toBe("OB");
    expect(personInitials({ name: "Jean-Luc de la Tour", address: "j@x.org" })).toBe("JT");
    expect(personInitials({ name: "Forge", address: "n@x.org" })).toBe("F");
    expect(personInitials({ name: null, address: "émile@x.org" })).toBe("É");
  });

  test("formatDate has no time", () => {
    const ts = new Date(2026, 0, 8, 13, 25).getTime() / 1000;
    expect(formatDate(ts, "en")).toBe("Jan 8, 2026");
    expect(formatDate(ts, "fr")).toBe("8 janv. 2026");
    expect(formatDate(null, "en")).toBe("");
  });

  test("formatMonth", () => {
    expect(formatMonth(1552000000, "en")).toBe("Mar 2019");
    expect(formatMonth(1552000000, "fr")).toBe("mars 2019");
    expect(formatMonth(null, "en")).toBe("");
  });
});
