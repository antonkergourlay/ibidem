// Mock of the chat (browser, vitest, Playwright): no model, scripted answers over the mock search.
// `?chat=off` (nothing installed), `?chat=unsupported` (and Ibidem cannot install Ollama),
// `?chat=closed` (installed, not running), `?chat=nomodel`.

import type { Api, Unsubscribe } from "./index";
import { codedError } from "./mockMessages";
import type { ChatAnswer, ChatModel, ChatProgress, ChatProposal, ChatPull, ChatQuestion, ChatSource, MessageSummary, PersonFullSummary, PersonSummary, SearchResponse, UnreadFile } from "./types";

type Preset = "ready" | "off" | "unsupported" | "closed" | "nomodel";

type ChatApi = Pick<
  Api,
  "chatStatus" | "chatAsk" | "chatStop" | "chatReset" | "chatPull" | "chatCancelPull" | "chatOpenOllama" | "personSummaries" | "personSummary" | "personFullSummary" | "personSource" | "personSummaryStop" | "onChatProgress" | "onChatPull"
>;

const PROPOSALS: ChatProposal[] = [
  { name: "gemma4:12b-it-qat", size: 7.2e9, min_ram_gib: 16 },
  { name: "qwen3.5:9b", size: 6.6e9, min_ram_gib: 16 },
  { name: "qwen3.5:4b", size: 3.4e9, min_ram_gib: 8 },
  { name: "qwen3.5:2b", size: 2.7e9, min_ram_gib: 0 },
  { name: "ministral-3:8b", size: 6e9, min_ram_gib: 16 },
  { name: "ministral-3:3b", size: 3e9, min_ram_gib: 8 },
];

const progress = new Set<(p: ChatProgress) => void>();
const pulls = new Set<(p: ChatPull) => void>();
let running = true;
let installed = true;
let engineSize: number | null = 38e6;
let models: ChatModel[] = [];
let stopped = new Set<string>();
let pullCancelled = false;
let delay = 0;
let summaries: Record<string, Record<string, PersonSummary>> = {};
let summarySeq = 0;
/** Emails in one part of a full summary. */
const MOCK_PART = 4;

function presetFromUrl(): Preset {
  const v = typeof window === "undefined" ? null : new URLSearchParams(window.location.search).get("chat");
  return v === "off" || v === "unsupported" || v === "closed" || v === "nomodel" ? v : "ready";
}

/** `?chatDelay=100`: milliseconds per step, to see what shows while the model works. */
function delayFromUrl(): number {
  const v = typeof window === "undefined" ? null : new URLSearchParams(window.location.search).get("chatDelay");
  return Number(v) || 0;
}

export function resetMockChat(preset: Preset = presetFromUrl(), stepDelay = delayFromUrl()) {
  running = preset === "ready" || preset === "nomodel";
  installed = preset !== "off" && preset !== "unsupported";
  engineSize = preset === "unsupported" ? null : 38e6;
  models = preset === "ready" || preset === "closed" ? [{ name: "gemma4:12b-it-qat", size: 7.2e9 }] : [];
  stopped = new Set();
  pullCancelled = false;
  delay = stepDelay;
  summaries = {};
  summarySeq++;
}
resetMockChat();

const UNREADABLE = /\.(jpe?g|png|fig|zip)$/i;

const readFiles = (mail: MessageSummary) => mail.attachment_names.filter((name) => !UNREADABLE.test(name));

/** Files that the app cannot read either, told by their names. */
function unreadFiles(mails: MessageSummary[]): UnreadFile[] {
  return mails
    .flatMap((m) => m.attachment_names)
    .filter((name) => UNREADABLE.test(name))
    .map((name) => ({ name, reason: /\.(jpe?g|png)$/i.test(name) ? "picture" : "format" }));
}

const wait = () => new Promise<void>((r) => setTimeout(r, delay));

function subscribe<T>(set: Set<(p: T) => void>, cb: (p: T) => void): Promise<Unsubscribe> {
  set.add(cb);
  return Promise.resolve(() => void set.delete(cb));
}

export function mockChatApi(search: (mailboxId: string, query: string, limit: number) => Promise<SearchResponse>): ChatApi {
  /** The open email is read, then told. */
  async function tellMail(q: ChatQuestion, send: (p: ChatProgress) => void): Promise<ChatAnswer> {
    const { session, mailboxId, openMail, french } = q;
    const all = (await search(mailboxId, "", 1000)).items;
    const mail = all.find((m) => m.id === openMail);
    if (!mail) throw codedError("other", "chat_no_answer", {});
    const thread = all.filter((m) => m.thread_id === mail.thread_id).reverse();
    if (q.thread && thread.length > 1) return tellThread(q, thread, send);
    const from = mail.from[0]?.name ?? mail.from[0]?.address ?? "";
    send({ session, kind: "step", tool: "read_mail", detail: mail.subject, count: null });
    await wait();
    const files = readFiles(mail);
    if (files.length > 0) {
      const lines = files.map((name, i) => `- ${french ? "Le document dit : contenu de" : "The document says: content of"} ${name} [M${i + 2}]`);
      const text = `${from} ${french ? "écrit" : "writes"}: ${mail.preview} [M1]\n\n${lines.join("\n")}`;
      const sources = files.map((name, i) => ({ ...source(mail, i + 1, true), file: { index: i, name } }));
      return say(session, text, [mail], [source(mail, 0, true), ...sources], send);
    }
    return say(session, french ? `${from} écrit au sujet de « ${mail.subject} ».\n\n- ${mail.preview}` : `${from} writes about “${mail.subject}”.\n\n- ${mail.preview}`, [mail], [source(mail, 0, false)], send);
  }

  /** Each email of the conversation on a line, with its reference. */
  async function tellThread({ session, french }: ChatQuestion, thread: MessageSummary[], send: (p: ChatProgress) => void): Promise<ChatAnswer> {
    send({ session, kind: "step", tool: "read_thread", detail: thread[0]!.subject, count: thread.length });
    await wait();
    const lines = thread.map((m, i) => `- ${m.preview} [M${i + 1}]`);
    const text = `${french ? "## Le sujet" : "## The matter"}\n${lines.join("\n")}`;
    return say(session, text, thread, thread.map((m, i) => source(m, i, true)), send);
  }

  const source = (m: MessageSummary, i: number, cited: boolean): ChatSource => ({
    reference: `M${i + 1}`,
    id: m.id,
    subject: m.subject,
    from: m.from[0]?.name ?? m.from[0]?.address ?? "",
    date: m.date,
    cited,
  });

  async function say(session: string, text: string, mails: MessageSummary[], sources: ChatSource[], send: (p: ChatProgress) => void): Promise<ChatAnswer> {
    let said = "";
    for (const piece of text.match(/\S+\s*/g) ?? []) {
      if (stopped.has(session)) return { text: said, sources: [], stopped: true, cut: false, partial: false, unread: [] };
      said += piece;
      send({ session, kind: "delta", text: piece });
      await wait();
    }
    return { text, sources, stopped: false, cut: false, partial: false, unread: unreadFiles(mails) };
  }

  return {
    async chatStatus() {
      return {
        running,
        installed,
        engine_size: engineSize,
        version: running ? "0.0.0-mock" : null,
        ram_bytes: 16 * 1024 ** 3,
        recommended: "gemma4:12b-it-qat",
        low_memory: false,
        models: running ? structuredClone(models) : [],
        proposals: structuredClone(PROPOSALS),
      };
    },
    async chatAsk(q) {
      if (!running) throw codedError("other", "ollama_unreachable", {});
      if (!models.some((m) => m.name === q.model)) throw codedError("other", "chat_model_missing", { model: q.model });
      if (/fail/i.test(q.text)) throw codedError("other", "chat_failed", { reason: "mock" });
      stopped.delete(q.session);
      const send = (p: ChatProgress) => progress.forEach((cb) => cb(p));
      const session = q.session;
      if (q.openMail !== null && (q.summary || /this email|ce mail/i.test(q.text))) return tellMail(q, send);
      const words = /invoice|facture/i.test(q.text) ? "invoice" : "";
      const found = await search(q.mailboxId, words, 3);
      send({ session, kind: "delta", text: "Let me look." });
      await wait();
      send({ session, kind: "reset" });
      send({ session, kind: "step", tool: "search_mail", detail: words, count: found.total });
      await wait();
      const sources: ChatSource[] = found.items.slice(0, 2).map((m, i) => ({
        reference: `M${i + 1}`,
        id: m.id,
        subject: m.subject,
        from: m.from[0]?.name ?? m.from[0]?.address ?? "",
        date: m.date,
        cited: true,
      }));
      const text = sources.length > 0 ? `Here is what I found:\n${sources.map((s) => `- **${s.subject}** [${s.reference}]`).join("\n")}` : "I found nothing.";
      let said = "";
      for (const piece of text.match(/\S+\s*/g) ?? []) {
        if (stopped.has(session)) return { text: said, sources: [], stopped: true, cut: false, partial: false, unread: [] };
        said += piece;
        send({ session, kind: "delta", text: piece });
        await wait();
      }
      return { text, sources, stopped: false, cut: false, partial: false, unread: [] };
    },
    async chatStop(session) {
      stopped.add(session);
    },
    async chatReset(session) {
      stopped.add(session);
    },
    async chatPull(model) {
      const total = PROPOSALS.find((p) => p.name === model)?.size ?? 1e9;
      pullCancelled = false;
      for (let i = 1; i <= 10; i++) {
        if (pullCancelled) return false;
        pulls.forEach((cb) => cb({ model, done: (total / 10) * i, total }));
        await wait();
      }
      running = installed = true;
      models = [...models.filter((m) => m.name !== model), { name: model, size: total }];
      return true;
    },
    async chatCancelPull() {
      pullCancelled = true;
    },
    async chatOpenOllama() {
      running = true;
    },
    async personSummaries(mailboxId) {
      return structuredClone(summaries[mailboxId] ?? {});
    },
    async personSummary({ mailboxId, address, messages, model, french }) {
      const seq = ++summarySeq;
      if (!running) throw codedError("other", "ollama_unreachable", {});
      if (!models.some((m) => m.name === model)) throw codedError("other", "chat_model_missing", { model });
      const found = await search(mailboxId, `{from:"${address}" to:"${address}" cc:"${address}"}`, 2);
      for (let i = 0; i < 6; i++) await wait();
      if (seq !== summarySeq) return null;
      if (found.items.length === 0) throw codedError("other", "chat_no_answer", {});
      const subjects = [...new Set(found.items.map((m) => m.subject.replace(/^(re|fwd?)\s*:\s*/i, "")))].map((s) => `“${s}”`);
      const text = french ? `Vous parlez surtout de ${subjects.join(" et de ")}.` : `You mostly talk about ${subjects.join(" and ")}.`;
      const summary: PersonSummary = { ...summaries[mailboxId]?.[address], text, model, messages };
      summaries[mailboxId] = { ...summaries[mailboxId], [address]: summary };
      return summary;
    },
    async personFullSummary({ mailboxId, address, messages, model, french, again }) {
      const seq = ++summarySeq;
      if (!running) throw codedError("other", "ollama_unreachable", {});
      if (!models.some((m) => m.name === model)) throw codedError("other", "chat_model_missing", { model });
      const known = summaries[mailboxId]?.[address];
      if (!known) throw codedError("other", "chat_no_answer", {});
      const total = Math.ceil(messages / MOCK_PART);
      const before = known.full?.messages === messages ? known.full : null;
      if (before?.done === total && !again) return structuredClone(known);
      let full: PersonFullSummary = { text: "", model, messages, read: messages, done: 0, total };
      if (before) {
        const done = again ? 0 : before.done;
        const found = await search(mailboxId, `{from:"${address}" to:"${address}" cc:"${address}"}`, 200);
        for (let i = 0; i < 12; i++) await wait();
        const part = found.items.slice(done * MOCK_PART, (done + 1) * MOCK_PART);
        const lines = part.map((m, i) => {
          const said = m.preview.slice(0, 160);
          const ref = `[M${done * MOCK_PART + i + 1}]`;
          return french ? `## ${m.subject}\nLe mail dit : ${said} ${ref}` : `## ${m.subject}\nThe email says: ${said} ${ref}`;
        });
        const sources = part.map((m, i) => ({
          number: done * MOCK_PART + i + 1,
          key: `mock:${m.id}`,
          date: m.date,
          from: m.from[0]?.name ?? m.from[0]?.address ?? "",
          subject: m.subject,
        }));
        const unread = unreadFiles(found.items);
        const names = found.items.flatMap((m) => m.attachment_names);
        full = {
          ...full,
          files: names.length - unread.length,
          unread,
          done: done + 1,
          text: `${again ? "" : before.text}${lines.join("\n")}\n`,
          sources: [...(again ? [] : (before.sources ?? [])), ...sources],
        };
      }
      if (seq !== summarySeq) return null;
      const summary: PersonSummary = { ...known, full };
      summaries[mailboxId] = { ...summaries[mailboxId], [address]: summary };
      return structuredClone(summary);
    },
    async personSource(_mailboxId, key) {
      const id = Number(key.replace("mock:", ""));
      return key.startsWith("mock:") && Number.isInteger(id) ? id : null;
    },
    async personSummaryStop() {
      summarySeq++;
    },
    onChatProgress: (cb) => subscribe(progress, cb),
    onChatPull: (cb) => subscribe(pulls, cb),
  };
}
