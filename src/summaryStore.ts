// What the local model writes about the people of a mailbox: a sentence then a full summary for the
// person open in the People view, first, and a sentence for everyone when asked. One is written at a time, with the model of the chat, and a
// question of the chat goes before them.

import { create } from "zustand";
import { getApi, type PersonFullSummary, type PersonSummary } from "./api";
import { activeModel, useChat } from "./chatStore";
import { getLocale, t } from "./i18n";
import { errorMessage, toAppError } from "./lib/errors";

/** Person to sum up: the fields of `Person` that count. */
export interface SummaryPerson {
  address: string;
  messages: number;
}

interface Job extends SummaryPerson {
  mailboxId: string;
}

/** Person whose card asks for the sentence, then for the full summary. */
interface Wanted extends Job {
  /** Not written again yet, although it is there. */
  again: { sentence: boolean; full: boolean };
}

export interface SummaryBatch {
  mailboxId: string;
  done: number;
  total: number;
  /** Seconds left; null while unknown. */
  left: number | null;
  /** Why it stopped before the end; null while it runs. */
  error: string | null;
}

export interface SummaryState {
  /** Sentences by mailbox, then by address; a mailbox is missing until `load`. */
  kept: Record<string, Record<string, PersonSummary>>;
  /** Person asked for by a card, until the sentence and the full summary are there. */
  wanted: Wanted | null;
  /** Person whose summary was stopped: it waits for a click to go on. */
  held: { mailboxId: string; address: string } | null;
  /** Failure of the last person asked for. */
  failed: { mailboxId: string; address: string; error: string } | null;
  batch: SummaryBatch | null;

  load(mailboxId: string): Promise<void>;
  /**
   * Writes what is missing for a person now, or everything `again`. It goes on when the card
   * closes, until someone else is asked for.
   */
  want(mailboxId: string, person: SummaryPerson, again?: boolean): void;
  /** Stops the summary of the person asked for; the parts already written stay. */
  stopWanted(): void;
  /** Writes the missing sentences, in the order given. */
  startAll(mailboxId: string, people: readonly SummaryPerson[]): void;
  /** Stops the sentences of everyone; those already written stay. */
  stopAll(): void;
}

/** Failures in a row that stop the sentences of everyone. */
const MAX_FAILURES = 3;
/** Sentences timed before the time left is told. */
const MIN_TIMED = 3;
/** Failures that the next person would meet too. */
const HOPELESS = new Set(["ollama_unreachable", "chat_model_missing", "mailbox_not_ready"]);

/** The sentence kept for a person, unless emails were added or removed since. */
export function currentSummary(s: Pick<SummaryState, "kept">, mailboxId: string, person: SummaryPerson): PersonSummary | null {
  const known = s.kept[mailboxId]?.[person.address];
  return known && known.messages === person.messages ? known : null;
}

/** The full summary kept for a person, complete or not, unless emails were added or removed since. */
export function currentFull(s: Pick<SummaryState, "kept">, mailboxId: string, person: SummaryPerson): PersonFullSummary | null {
  const known = s.kept[mailboxId]?.[person.address]?.full;
  return known && known.messages === person.messages ? known : null;
}

/** Nothing left to write for a person. */
export function isComplete(s: Pick<SummaryState, "kept">, mailboxId: string, person: SummaryPerson): boolean {
  const full = currentFull(s, mailboxId, person);
  return currentSummary(s, mailboxId, person) !== null && full !== null && full.done >= full.total;
}

const initial = () => ({ kept: {}, wanted: null, held: null, failed: null, batch: null });

/** People left of the batch, the next one first. */
let queue: Job[] = [];
let working = false;
/** Changes when the tests start again: a loop of before stops. */
let run = 0;

const same = (a: Job | null | undefined, b: Job) => a?.address === b.address && a.mailboxId === b.mailboxId;

function chatFree(): Promise<void> {
  if (!useChat.getState().busy) return Promise.resolve();
  return new Promise((resolve) => {
    const off = useChat.subscribe((s) => {
      if (s.busy) return;
      off();
      resolve();
    });
  });
}

/** The model of the chat, once Ollama runs; null without one. */
async function readyModel(): Promise<string | null> {
  const chat = useChat.getState();
  if (!chat.status?.running) await chat.refresh();
  if (useChat.getState().status?.running === false && useChat.getState().status?.installed) await chat.openOllama();
  return activeModel(useChat.getState());
}

export const useSummaries = create<SummaryState>((set, get) => {
  const interrupt = () => void getApi().then((api) => api.personSummaryStop());

  const endBatch = (error: string | null) => {
    queue = [];
    set((s) => ({ batch: error !== null && s.batch ? { ...s.batch, left: null, error } : null }));
  };

  async function work() {
    if (working) return;
    working = true;
    const mine = run;
    let failures = 0;
    let timed = 0;
    let spent = 0;
    try {
      while (mine === run) {
        await chatFree();
        const wanted = get().wanted;
        const job = wanted ?? queue[0];
        if (!job || mine !== run) break;
        /** The person is dealt with, sentence or not. */
        const next = () => {
          if (same(get().wanted, job)) set({ wanted: null });
          if (!same(queue[0], job)) return;
          queue.shift();
          const left = timed >= MIN_TIMED ? (spent / timed) * queue.length : null;
          set((s) => ({ batch: s.batch && queue.length > 0 ? { ...s.batch, done: s.batch.done + 1, left } : null }));
        };
        // Written since the batch started, by a click on the person.
        if (!wanted && currentSummary(get(), job.mailboxId, job)) {
          next();
          continue;
        }
        const begin = Date.now();
        try {
          const model = await readyModel();
          if (mine !== run) break;
          if (model === null) {
            const { status, error } = useChat.getState();
            // Without any model, the card offers nothing; an Ollama that does not start is told.
            const why = status?.running === false ? (error ?? t("chat.setup.closed")) : null;
            if (why !== null && get().wanted) set({ failed: { ...job, error: why } });
            set({ wanted: null });
            endBatch(why);
            break;
          }
          // Something else came first meanwhile.
          if (useChat.getState().busy || !same(get().wanted ?? queue[0], job)) continue;
          const api = await getApi();
          const french = getLocale().startsWith("fr");
          const request = { mailboxId: job.mailboxId, address: job.address, messages: job.messages, model, french };
          const sentence = !wanted || wanted.again.sentence || !currentSummary(get(), job.mailboxId, job);
          const again = wanted?.again.full ?? false;
          const summary = sentence ? await api.personSummary(request) : await api.personFullSummary({ ...request, again });
          if (mine !== run) break;
          if (summary && wanted) {
            set((s) => ({ kept: { ...s.kept, [job.mailboxId]: { ...s.kept[job.mailboxId], [job.address]: summary } } }));
            failures = 0;
            // The counting step of an outdated summary leaves nothing of it: not `again` any more.
            const left = sentence ? { sentence: false, full: again } : { sentence: false, full: false };
            if (get().wanted === wanted) set({ wanted: { ...wanted, again: left } });
            if (!left.full && isComplete(get(), job.mailboxId, job)) next();
          } else if (summary) {
            set((s) => ({ kept: { ...s.kept, [job.mailboxId]: { ...s.kept[job.mailboxId], [job.address]: summary } } }));
            timed += 1;
            spent += (Date.now() - begin) / 1000;
            failures = 0;
            next();
          }
          // else it was stopped: asked for again if it is still needed
        } catch (e) {
          if (mine !== run) break;
          const error = errorMessage(e);
          failures += 1;
          if (same(get().wanted, job)) set({ failed: { mailboxId: job.mailboxId, address: job.address, error } });
          if (get().batch && (failures >= MAX_FAILURES || HOPELESS.has(toAppError(e).code ?? ""))) {
            if (same(get().wanted, job)) set({ wanted: null });
            endBatch(error);
            void useChat.getState().refresh();
          } else next();
        }
      }
    } finally {
      if (mine === run) working = false;
    }
  }

  const makeRoom = () => {
    if (working) interrupt();
  };

  // A question of the chat does not wait behind a sentence.
  useChat.subscribe((s, before) => {
    if (s.busy && !before.busy) makeRoom();
  });

  return {
    ...initial(),

    async load(mailboxId) {
      if (get().kept[mailboxId]) return;
      try {
        const known = await (await getApi()).personSummaries(mailboxId);
        set((s) => ({ kept: { ...s.kept, [mailboxId]: { ...known, ...s.kept[mailboxId] } } }));
      } catch {
        // without them, a sentence is written again
        set((s) => ({ kept: { ...s.kept, [mailboxId]: s.kept[mailboxId] ?? {} } }));
      }
    },

    want(mailboxId, { address, messages }, again = false) {
      const job = { mailboxId, address, messages, again: { sentence: again, full: again } };
      if (same(get().wanted, job)) return;
      const inProgress = get().wanted === null && same(queue[0], job);
      set({ wanted: job, held: null, failed: null });
      if (!inProgress) makeRoom();
      void work();
    },

    stopWanted() {
      const { wanted } = get();
      if (!wanted) return;
      set({ wanted: null, held: { mailboxId: wanted.mailboxId, address: wanted.address } });
      makeRoom();
    },

    startAll(mailboxId, people) {
      if (get().batch && get().batch?.error === null) return;
      queue = people.filter((p) => !currentSummary(get(), mailboxId, p)).map(({ address, messages }) => ({ mailboxId, address, messages }));
      if (queue.length === 0) return;
      set({ batch: { mailboxId, done: 0, total: queue.length, left: null, error: null } });
      void work();
    },

    stopAll() {
      const { batch, wanted } = get();
      const inProgress = batch?.error === null && wanted === null;
      endBatch(null);
      if (inProgress) makeRoom();
    },
  };
});

/** Tests: back to the first start. */
export function resetSummaries() {
  run += 1;
  working = false;
  queue = [];
  useSummaries.setState(initial());
}
