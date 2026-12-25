// State of the chat panel: Ollama and its models, the conversation of the active mailbox, the
// download of a model. Kept apart from `store.ts`, which it only reads (active mailbox, open email).

import { create } from "zustand";
import { getApi, type ChatProgress, type ChatPull, type ChatSource, type ChatStatus, type ChatStep } from "./api";
import { getLocale } from "./i18n";
import { errorMessage } from "./lib/errors";
import { loadJson, saveJson } from "./lib/storage";
import { useStore } from "./store";

const KEY_CHAT = "mbox-viewer.chat";

interface ChatPrefs {
  open?: boolean;
  model?: string | null;
}

function loadPrefs(): ChatPrefs {
  return loadJson<ChatPrefs>(KEY_CHAT, {}, (v): v is ChatPrefs => typeof v === "object" && v !== null && !Array.isArray(v));
}

export interface ChatMessage {
  id: number;
  role: "user" | "assistant";
  text: string;
  steps: ChatStep[];
  sources: ChatSource[];
  state: "working" | "done" | "stopped" | "error";
  cut: boolean;
  error: string | null;
}

export interface ChatState {
  open: boolean;
  /** Null until the first check. */
  status: ChatStatus | null;
  /** Model chosen by the user (may no longer be installed: see `activeModel`). */
  model: string | null;
  /** The list of models is shown instead of the conversation. */
  picking: boolean;
  pull: ChatPull | null;
  /** Failure of the last action outside a question (download, start of Ollama). */
  error: string | null;
  session: string;
  mailboxId: string | null;
  messages: ChatMessage[];
  busy: boolean;

  setOpen(open: boolean): void;
  refresh(): Promise<void>;
  setPicking(picking: boolean): void;
  chooseModel(name: string): void;
  downloadModel(name: string): Promise<void>;
  cancelDownload(): Promise<void>;
  openOllama(): Promise<void>;
  /** The conversation belongs to one mailbox: another one starts a new conversation. */
  followMailbox(id: string | null): void;
  newConversation(): void;
  ask(text: string): Promise<void>;
  retry(): Promise<void>;
  stop(): Promise<void>;
  applyProgress(p: ChatProgress): void;
  applyPull(p: ChatPull): void;
}

let counter = 0;
const nextId = () => ++counter;
const newSession = () => `${Date.now().toString(36)}-${nextId()}`;

/** The model that answers: the chosen one, else the recommended one, else any; null without a model. */
export function activeModel(s: Pick<ChatState, "status" | "model">): string | null {
  const names = s.status?.models.map((m) => m.name) ?? [];
  if (s.model && names.includes(s.model)) return s.model;
  if (s.status && names.includes(s.status.recommended)) return s.status.recommended;
  return names[0] ?? null;
}

function initial() {
  const prefs = loadPrefs();
  return {
    open: prefs.open === true,
    status: null,
    model: typeof prefs.model === "string" ? prefs.model : null,
    picking: false,
    pull: null,
    error: null,
    session: newSession(),
    mailboxId: null,
    messages: [] as ChatMessage[],
    busy: false,
  };
}

export const useChat = create<ChatState>((set, get) => {
  const save = () => saveJson(KEY_CHAT, { open: get().open, model: get().model });
  /** Changes the answer being written (the last message). */
  const patchLast = (f: (m: ChatMessage) => Partial<ChatMessage>) =>
    set((s) => {
      const last = s.messages[s.messages.length - 1];
      if (!last || last.role !== "assistant") return {};
      return { messages: [...s.messages.slice(0, -1), { ...last, ...f(last) }] };
    });
  const fail = (e: unknown) => set({ error: errorMessage(e) });

  return {
    ...initial(),

    setOpen(open) {
      set({ open });
      save();
      if (open) void get().refresh();
    },

    async refresh() {
      try {
        const status = await (await getApi()).chatStatus();
        set(status.running ? { status, error: null } : { status });
      } catch (e) {
        fail(e);
      }
    },

    setPicking(picking) {
      set({ picking, error: null });
    },

    chooseModel(name) {
      set({ model: name, picking: false, error: null });
      save();
    },

    async downloadModel(name) {
      if (get().pull) return;
      set({ pull: { model: name, done: 0, total: 0 }, error: null });
      try {
        const done = await (await getApi()).chatPull(name);
        await get().refresh();
        if (done) get().chooseModel(name);
      } catch (e) {
        fail(e);
      } finally {
        set({ pull: null });
      }
    },

    async cancelDownload() {
      await (await getApi()).chatCancelPull();
    },

    async openOllama() {
      try {
        await (await getApi()).chatOpenOllama();
        await get().refresh();
      } catch (e) {
        fail(e);
      }
    },

    followMailbox(id) {
      if (get().mailboxId === id) return;
      if (get().messages.length > 0) get().newConversation();
      set({ mailboxId: id });
    },

    newConversation() {
      const { session } = get();
      set({ session: newSession(), messages: [], busy: false });
      void getApi().then((api) => api.chatReset(session));
    },

    async ask(raw) {
      const text = raw.trim();
      const s = get();
      const model = activeModel(s);
      const main = useStore.getState();
      const mailbox = main.mailboxes.find((m) => m.id === main.activeMailboxId);
      if (!text || s.busy || !model || mailbox?.status !== "ready") return;
      get().followMailbox(mailbox.id);
      const { session } = get();
      const blank = { steps: [], sources: [], cut: false, error: null };
      set((c) => ({
        busy: true,
        messages: [
          ...c.messages,
          { ...blank, id: nextId(), role: "user", text, state: "done" },
          { ...blank, id: nextId(), role: "assistant", text: "", state: "working" },
        ],
      }));
      const openMail = main.detailStatus === "ready" && !main.peopleOpen ? main.openId : null;
      const current = () => get().session === session;
      try {
        const french = getLocale().startsWith("fr");
        const answer = await (await getApi()).chatAsk({ session, mailboxId: mailbox.id, model, text, openMail, french });
        if (!current()) return;
        patchLast(() => ({ text: answer.text, sources: answer.sources, cut: answer.cut, state: answer.stopped ? "stopped" : "done" }));
      } catch (e) {
        if (!current()) return;
        patchLast(() => ({ text: "", state: "error", error: errorMessage(e) }));
        void get().refresh();
      } finally {
        if (current()) set({ busy: false });
      }
    },

    async retry() {
      const { messages, busy } = get();
      const question = messages[messages.length - 2];
      if (busy || question?.role !== "user") return;
      set({ messages: messages.slice(0, -2) });
      await get().ask(question.text);
    },

    async stop() {
      await (await getApi()).chatStop(get().session);
    },

    applyProgress(p) {
      if (p.session !== get().session || !get().busy) return;
      if (p.kind === "delta") patchLast((m) => ({ text: m.text + p.text }));
      else if (p.kind === "reset") patchLast(() => ({ text: "" }));
      else patchLast((m) => ({ steps: [...m.steps, { tool: p.tool, detail: p.detail, count: p.count }] }));
    },

    applyPull(p) {
      if (get().pull?.model === p.model) set({ pull: p });
    },
  };
});

/** Subscribes the panel to the backend; returns the unsubscribe function. */
export async function connectChatEvents(): Promise<() => void> {
  const api = await getApi();
  const offs = await Promise.all([
    api.onChatProgress((p) => useChat.getState().applyProgress(p)),
    api.onChatPull((p) => useChat.getState().applyPull(p)),
  ]);
  return () => offs.forEach((off) => off());
}

/** Tests: back to the first start. */
export function resetChat() {
  useChat.setState(initial());
}
