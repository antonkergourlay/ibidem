// Mock of the notebook (browser, vitest, Playwright): in memory, over the messages of the mock.

import type { Api } from "./index";
import { plainError } from "./mockMessages";
import type { MessageSummary, Note } from "./types";

type NotebookApi = Pick<Api, "getNotebook" | "addNote" | "removeNote" | "restoreNote" | "findNoteSource">;

/** Oldest first. */
let notes: Note[] = [];
let last = 0;

export function resetMockNotebook() {
  notes = [];
}

const keyOf = (id: number) => `mid:${id}@mock`;
const idOf = (key: string) => Number(/^mid:(\d+)@mock$/.exec(key)?.[1] ?? Number.NaN);

/** `find`: a message of a mailbox, null when the mailbox or the message is not there. */
export function mockNotebookApi(find: (mailboxId: string, id: number) => MessageSummary | null): NotebookApi {
  return {
    async getNotebook() {
      return structuredClone(notes).reverse();
    },
    async addNote({ mailbox_id, sources, ...rest }) {
      const text = rest.text.trim();
      const kept = sources.flatMap(({ reference, file, ...source }) => {
        const id = "id" in source ? source.id : idOf(source.key);
        const m = find(mailbox_id, id);
        const sender = m?.from[0];
        return m
          ? [{ reference, mailbox_id, key: keyOf(id), from: sender?.name || sender?.address || "", date: m.date, subject: m.subject, ...(file && { file }) }]
          : [];
      });
      if (text === "" || (rest.kind === "passage" && kept.length === 0)) throw plainError("other", "empty note");
      const known = notes.find((n) => n.text === text && JSON.stringify(n.sources) === JSON.stringify(kept));
      if (known) return structuredClone(known);
      last = Math.max(last + 1, Date.now());
      const note: Note = { ...rest, id: last.toString(16), text, sources: kept, created_at: last };
      notes.push(note);
      return structuredClone(note);
    },
    async removeNote(id) {
      notes = notes.filter((n) => n.id !== id);
    },
    async restoreNote(note) {
      if (!notes.some((n) => n.id === note.id)) notes = [...notes, note].sort((a, b) => a.created_at - b.created_at);
    },
    async findNoteSource(mailboxId, key) {
      const id = idOf(key);
      return find(mailboxId, id) ? { mailbox_id: mailboxId, id } : null;
    },
  };
}
