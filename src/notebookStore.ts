// Notebook: the passages, summaries and answers that the user chose to keep, for every mailbox.
// Whether its page shows is in `store.ts` (`notebookOpen`), with the other views.

import { create } from "zustand";
import { getApi, type NewNote, type Note, type NoteSource } from "./api";
import { t } from "./i18n";
import { errorMessage } from "./lib/errors";
import { useStore, type ToastAction, type ToastKind } from "./store";

export interface NotebookState {
  /** The last one kept first; null until `load`. */
  notes: Note[] | null;
  error: string | null;
  filter: string;

  load(): Promise<void>;
  setFilter(filter: string): void;
  /** False when it could not be kept (the user was told). */
  keep(note: NewNote): Promise<boolean>;
  /** Takes a note out, with a way back for a moment. */
  remove(note: Note): Promise<void>;
  /** Opens the email of a source, in whatever mailbox holds it now. */
  openSource(source: NoteSource): Promise<void>;
}

/** Several passages kept in a row give one message, not a pile of them. */
let said: number | null = null;
function say(kind: ToastKind, message: string, action?: ToastAction) {
  const { pushToast, dismissToast } = useStore.getState();
  if (said !== null) dismissToast(said);
  said = pushToast(kind, message, null, action);
}

const initial = () => ({ notes: null as Note[] | null, error: null as string | null, filter: "" });

export const useNotebook = create<NotebookState>((set, get) => ({
  ...initial(),

  async load() {
    try {
      set({ notes: await (await getApi()).getNotebook(), error: null });
    } catch (e) {
      set({ error: errorMessage(e) });
    }
  },

  setFilter(filter) {
    set({ filter });
  },

  async keep(note) {
    const { reportError, openNotebook, notebookOpen } = useStore.getState();
    try {
      const kept = await (await getApi()).addNote(note);
      set((s) => ({ notes: s.notes && [kept, ...s.notes.filter((n) => n.id !== kept.id)].sort((a, b) => b.created_at - a.created_at) }));
      say("success", t("notebook.done"), notebookOpen ? undefined : { label: t("notebook.see"), run: openNotebook });
      return true;
    } catch (e) {
      reportError(e);
      return false;
    }
  },

  async remove(note) {
    const { reportError } = useStore.getState();
    try {
      const api = await getApi();
      await api.removeNote(note.id);
      set((s) => ({ notes: s.notes && s.notes.filter((n) => n.id !== note.id) }));
      const undo = () =>
        void api
          .restoreNote(note)
          .then(() => get().load())
          .catch(reportError);
      say("info", t("notebook.removed"), { label: t("notebook.undo"), run: undo });
    } catch (e) {
      reportError(e);
    }
  },

  async openSource(source) {
    const main = useStore.getState();
    try {
      const found = await (await getApi()).findNoteSource(source.mailbox_id, source.key);
      if (!found) {
        main.pushToast("info", t("notebook.sourceGone"));
        return;
      }
      if (found.mailbox_id !== useStore.getState().activeMailboxId) main.selectMailbox(found.mailbox_id);
      const opened = main.openMessage(found.id);
      useStore.setState({ fromNotebook: true });
      await opened;
    } catch (e) {
      main.reportError(e);
    }
  },
}));

/** Tests: back to the first start. */
export function resetNotebook() {
  useNotebook.setState(initial());
}
