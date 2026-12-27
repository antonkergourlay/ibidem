// State of the chat panel: Ollama and its models, the conversation of the active mailbox, the
// download of a model. Kept apart from `store.ts`, which it only reads (active mailbox, open email).

import { create } from "zustand";
import { getApi, type ChatProgress, type ChatPull, type ChatSource, type ChatStatus, type ChatStep, type UnreadFile } from "./api";
import { getLocale, t } from "./i18n";
import { displaySubject } from "./lib/backendText";
import { errorMessage } from "./lib/errors";
import { loadJson, saveJson } from "./lib/storage";
import { useStore } from "./store";

const KEY_CHAT = "mbox-viewer.chat";

interface ChatPrefs {
  open?: boolean;
  model?: string | null;
  /** Model whose download was not finished: it goes on at the next start. */
  pending?: string | null;
}

function loadPrefs(): ChatPrefs {
  return loadJson<ChatPrefs>(KEY_CHAT, {}, (v): v is ChatPrefs => typeof v === "object" && v !== null && !Array.isArray(v));
}

/** The open email, or its whole conversation. */
export interface SummaryOf {
  id: number;
  thread: boolean;
}

export interface ChatMessage {
  id: number;
  role: "user" | "assistant";
  text: string;
  steps: ChatStep[];
  sources: ChatSource[];
  state: "working" | "done" | "stopped" | "error";
  cut: boolean;
  /** Summary of an email too long to be read whole. */
  partial: boolean;
  older?: boolean;
  /** Attached files of that email that could not be read. */
  unread: UnreadFile[];
  error: string | null;
  /** The model that answers. */
  model: string;
  /** Question: what it asks the summary of. */
  summaryOf: SummaryOf | null;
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
  /** Seconds left of the download; null while unknown. */
  left: number | null;
  /** Bytes of the speech model that follows a first installation; null when it is there. */
  voice: number | null;
  /** Ollama is being started. */
  starting: boolean;
  /** Failure of the last action outside a question (download, start of Ollama). */
  error: string | null;
  session: string;
  mailboxId: string | null;
  messages: ChatMessage[];
  busy: boolean;
  /** Summary to write as soon as the model can answer. */
  wanted: SummaryOf | null;

  setOpen(open: boolean): void;
  refresh(): Promise<void>;
  setPicking(picking: boolean): void;
  chooseModel(name: string): void;
  downloadModel(name: string): Promise<void>;
  cancelDownload(): Promise<void>;
  openOllama(): Promise<void>;
  /** Goes on with a download that the end of the app interrupted. */
  resumeDownload(): Promise<void>;
  /** The conversation belongs to one mailbox: another one starts a new conversation. */
  followMailbox(id: string | null): void;
  newConversation(): void;
  /** `summaryOf`: the answer is a full summary of it. */
  ask(text: string, summaryOf?: SummaryOf | null): Promise<void>;
  /** Summarises the open email, or its whole conversation (`thread`), in the panel, which opens and starts the AI when needed. */
  summariseOpenMail(thread?: boolean): Promise<void>;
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
    left: null,
    voice: null,
    starting: false,
    error: null,
    session: newSession(),
    mailboxId: null,
    messages: [] as ChatMessage[],
    busy: false,
    wanted: null as SummaryOf | null,
  };
}

/** The email shown in the reading pane, once it is there. */
function openMailId(): number | null {
  const main = useStore.getState();
  return main.detailStatus === "ready" && !main.peopleOpen && !main.notebookOpen ? main.openId : null;
}

export const useChat = create<ChatState>((set, get) => {
  const save = (pending = loadPrefs().pending ?? null) => saveJson(KEY_CHAT, { open: get().open, model: get().model, pending });
  /** Start of the download, or of the part left of it: gives its speed. */
  let since: { at: number; done: number } | null = null;
  /** Changes the answer being written (the last message). */
  const patchLast = (f: (m: ChatMessage) => Partial<ChatMessage>) =>
    set((s) => {
      const last = s.messages[s.messages.length - 1];
      if (!last || last.role !== "assistant") return {};
      return { messages: [...s.messages.slice(0, -1), { ...last, ...f(last) }] };
    });
  const fail = (e: unknown) => set({ error: errorMessage(e) });
  /** The summary that waited for the AI, unless another email was opened meanwhile. */
  const summariseWanted = async () => {
    const { wanted, status, busy, open } = get();
    if (wanted === null || busy) return;
    const detail = useStore.getState().detail;
    if (!open || openMailId() !== wanted.id || detail?.summary.id !== wanted.id) return set({ wanted: null });
    if (!status?.running || !activeModel(get())) return;
    set({ wanted: null, picking: false });
    await get().ask(t(wanted.thread ? "chat.summarise.threadQuestion" : "chat.summarise.question", { subject: displaySubject(detail.summary.subject) }), wanted);
  };

  return {
    ...initial(),

    setOpen(open) {
      set({ open });
      save();
      if (open) void get().refresh();
    },

    async refresh() {
      try {
        const api = await getApi();
        const [status, voice] = await Promise.all([api.chatStatus(), api.dictationStatus()]);
        set({ voice: voice.installed ? null : voice.download_bytes });
        set(status.running ? { status, error: null } : { status });
        void summariseWanted();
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
      since = null;
      const first = activeModel(get()) === null;
      // Without any model yet, the progress shows on the screen of the installation.
      set((s) => ({ pull: { model: name, done: 0, total: 0 }, left: null, error: null, picking: s.picking && activeModel(s) !== null }));
      save(name);
      try {
        const api = await getApi();
        const done = await api.chatPull(name);
        if (!done || !first) save(null);
        await get().refresh();
        if (done) get().chooseModel(name);
        // The speech model comes last and in silence: the chat already works, and the microphone
        // offers the download again if this one fails.
        if (done && first) {
          void api
            .dictationInstall()
            .catch(() => false)
            .finally(() => save(null));
        }
      } catch (e) {
        fail(e);
      } finally {
        set({ pull: null, left: null });
      }
    },

    async cancelDownload() {
      await (await getApi()).chatCancelPull();
    },

    async openOllama() {
      if (get().starting) return;
      set({ starting: true, error: null });
      try {
        await (await getApi()).chatOpenOllama();
        await get().refresh();
      } catch (e) {
        fail(e);
      } finally {
        set({ starting: false });
      }
    },

    async resumeDownload() {
      const { pending } = loadPrefs();
      if (pending) await get().downloadModel(pending);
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

    async summariseOpenMail(thread = false) {
      const id = openMailId();
      if (id === null || get().busy) return;
      set({ wanted: { id, thread } });
      if (!get().open) get().setOpen(true);
      else if (get().status?.running && activeModel(get())) await summariseWanted();
      else await get().refresh();
    },

    async ask(raw, summaryOf = null) {
      const text = raw.trim();
      const s = get();
      const model = activeModel(s);
      const main = useStore.getState();
      const mailbox = main.mailboxes.find((m) => m.id === main.activeMailboxId);
      if (!text || s.busy || !model || mailbox?.status !== "ready") return;
      get().followMailbox(mailbox.id);
      const { session } = get();
      const blank = { steps: [], sources: [], cut: false, partial: false, unread: [], error: null, model, summaryOf };
      set((c) => ({
        busy: true,
        messages: [
          ...c.messages,
          { ...blank, id: nextId(), role: "user", text, state: "done" },
          { ...blank, id: nextId(), role: "assistant", text: "", state: "working" },
        ],
      }));
      const openMail = summaryOf?.id ?? openMailId();
      const current = () => get().session === session;
      try {
        const french = getLocale().startsWith("fr");
        const answer = await (await getApi()).chatAsk({ session, mailboxId: mailbox.id, model, text, openMail, summary: summaryOf !== null, thread: summaryOf?.thread === true, french });
        if (!current()) return;
        patchLast(() => ({ text: answer.text, sources: answer.sources, cut: answer.cut, partial: answer.partial, older: answer.older ?? false, unread: answer.unread, state: answer.stopped ? "stopped" : "done" }));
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
      await get().ask(question.text, question.summaryOf);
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
      if (get().pull?.model !== p.model) return;
      const now = Date.now();
      if (!since || p.done < since.done) since = { at: now, done: p.done };
      const seconds = (now - since.at) / 1000;
      const speed = (p.done - since.done) / seconds;
      // The first seconds say little about the speed.
      set({ pull: p, left: seconds >= 5 && speed > 0 ? (p.total - p.done) / speed : null });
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
  void useChat.getState().resumeDownload();
  return () => offs.forEach((off) => off());
}

/** Tests: back to the first start. */
export function resetChat() {
  useChat.setState(initial());
}
