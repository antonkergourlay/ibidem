// Meaning search of the mock mode (local model): a small table of French and English topic words over
// the English mock messages stands in for the embedding model, so that "facture" or "vacances"
// finds the invoices or the weekend trip. Same shape as the backend (design section 9.1): the text
// of meaning is the positive free words of the query, the rest (operators, negations) keeps
// filtering; `hybrid` fuses the keyword list and the meaning list by reciprocal rank fusion, and a
// message found only by meaning has `semantic_match: true` and no snippet.

import { fold } from "../lib/fold";
import type { AnnotationResolver } from "./mockAnnotations";
import type { MockMessage } from "./mockData";
import { pushUnique, warning } from "./mockMessages";
import { mockSearch, mockSearchIds } from "./mockSearch";
import type { MessageSummary, SearchMode, SearchResponse, SortOrder } from "./types";

/** `words`: query words (folded) that evoke the topic; `matches`: words of the messages about it. */
const TOPICS: ReadonlyArray<{ words: readonly string[]; matches: readonly string[] }> = [
  {
    words: ["facture", "factures", "invoice", "invoices", "bill", "bills", "paiement", "payment", "payer", "pay", "argent", "money", "banque", "bank", "releve", "salaire", "salary", "paie", "devis", "comptabilite"],
    matches: ["invoice", "statement", "payslip", "quote", "budget"],
  },
  {
    words: ["vacances", "voyage", "voyages", "holiday", "holidays", "vacation", "trip", "travel", "train", "billet", "billets", "sejour"],
    matches: ["weekend", "cornwall", "booking", "tickets"],
  },
  {
    words: ["reunion", "reunions", "rendez", "meeting", "meetings", "rencontre", "agenda", "entretien"],
    matches: ["meeting", "kickoff", "appointment", "minutes", "lunch"],
  },
  {
    words: ["logement", "appartement", "maison", "home", "house", "housing", "demenagement", "move", "bail", "loyer", "rent", "assurance"],
    matches: ["lease", "moving", "deposit", "broadband", "insurance", "renovation"],
  },
  {
    words: ["emploi", "travail", "job", "jobs", "candidature", "recrutement", "hiring", "recruitment", "poste", "embauche"],
    matches: ["application", "developer"],
  },
  {
    words: ["programmation", "logiciel", "software", "programming", "developpement", "development", "bug", "bogue", "langage"],
    matches: ["rust", "tantivy", "pull", "ci"],
  },
  {
    words: ["famille", "family", "noel", "fetes", "souvenirs"],
    matches: ["christmas", "photos"],
  },
  {
    words: ["achats", "achat", "commande", "colis", "livraison", "shopping", "delivery", "parcel", "soldes", "promotion"],
    matches: ["order", "shipped", "shipping", "collection"],
  },
];

/** RRF constant of the backend (`1 / (60 + rank)`). */
const RRF_K = 60;
/** Cap of each list before the fusion (backend: `SEMANTIC_MAX_RESULTS`). */
const MAX_LIST = 1000;

function words(s: string): string[] {
  return fold(s)
    .split(/[^\p{L}\p{N}]+/u)
    .filter((w) => w.length > 0);
}

/**
 * The text of meaning (positive free words and phrases) and the filter (the query without them:
 * operators, negations, OR / AND). Simplified version of the backend parser.
 */
export function splitMeaning(query: string): { meaning: string[]; filter: string } {
  const tokens = query.match(/-?[\p{L}\p{N}_]+:"[^"]*"|-?"[^"]*"?|\S+/gu) ?? [];
  const meaning: string[] = [];
  const filter: string[] = [];
  for (const token of tokens) {
    const bare = token.replace(/^[({]+|[)}]+$/g, "");
    if (bare === "" || token.startsWith("-") || bare.includes(":") || bare === "OR" || bare === "AND") filter.push(token);
    else meaning.push(...words(bare));
  }
  return { meaning, filter: filter.join(" ") };
}

/** Message ids about the text of meaning, best first (number of topic words, then newest). */
function meaningIds(messages: readonly MockMessage[], meaning: readonly string[], allowed: ReadonlySet<number>): number[] {
  const query = new Set(meaning);
  const wanted = new Set<string>();
  for (const topic of TOPICS) if (topic.words.some((w) => query.has(w))) for (const m of topic.matches) wanted.add(m);
  if (wanted.size === 0) return [];
  const scored: { id: number; score: number; date: number }[] = [];
  for (const m of messages) {
    if (!allowed.has(m.summary.id)) continue;
    const present = new Set(words(`${m.summary.subject} ${m.text_body ?? ""}`));
    let score = 0;
    for (const w of wanted) if (present.has(w)) score++;
    if (score > 0) scored.push({ id: m.summary.id, score, date: m.summary.date ?? 0 });
  }
  scored.sort((x, y) => y.score - x.score || y.date - x.date || y.id - x.id);
  return scored.slice(0, MAX_LIST).map((x) => x.id);
}

/** `semantic` or `hybrid` search over the mock messages (the caller checks that the model is installed). */
export function mockSemanticSearch(
  messages: readonly MockMessage[],
  query: string,
  offset: number,
  limit: number,
  sort: SortOrder,
  mode: Exclude<SearchMode, "keyword">,
  now: number = Date.now(),
  ann: AnnotationResolver | null = null,
): SearchResponse {
  const started = performance.now();
  const { meaning, filter } = splitMeaning(query);
  if (meaning.length === 0) {
    const r = mockSearch(messages, query, offset, limit, sort, now, ann);
    const warnings = [...r.warnings];
    pushUnique(warnings, warning("semantic_query_empty"));
    return { ...r, warnings };
  }

  const all = messages.length;
  // the keyword list, ranked like a relevance search (every match, the page cap does not apply)
  const keyword = mode === "hybrid" ? mockSearch(messages, query, 0, Math.max(all, 1), "relevance", now, ann) : null;
  const keywordIds = keyword ? (keyword.total > keyword.items.length ? mockSearchIds(messages, query, now, ann) : keyword.items.map((m) => m.id)) : [];
  const allowed = new Set(filter.trim() ? mockSearchIds(messages, filter, now, ann) : messages.map((m) => m.summary.id));
  const byMeaning = meaningIds(messages, meaning, allowed);

  const score = new Map<number, number>();
  const add = (ids: readonly number[]) =>
    ids.slice(0, MAX_LIST).forEach((id, i) => score.set(id, (score.get(id) ?? 0) + 1 / (RRF_K + i + 1)));
  add(keywordIds);
  add(byMeaning);

  const byId = new Map(messages.map((m) => [m.summary.id, m] as const));
  const date = (id: number) => byId.get(id)?.summary.date ?? 0;
  const ids = [...score.keys()];
  if (sort === "relevance") ids.sort((x, y) => (score.get(y) ?? 0) - (score.get(x) ?? 0) || date(y) - date(x) || y - x);
  else if (sort === "date_asc") ids.sort((x, y) => date(x) - date(y) || x - y);
  else ids.sort((x, y) => date(y) - date(x) || y - x);

  const inKeyword = new Set(keywordIds);
  const keywordItems = new Map((keyword?.items ?? []).map((m) => [m.id, m] as const));
  const safeOffset = Math.max(0, Math.floor(offset));
  const safeLimit = Math.min(200, Math.max(0, Math.floor(limit)));
  const items: MessageSummary[] = [];
  for (const id of ids.slice(safeOffset, safeOffset + safeLimit)) {
    const fromKeyword = keywordItems.get(id);
    if (fromKeyword) {
      items.push({ ...fromKeyword, semantic_match: false });
      continue;
    }
    const m = byId.get(id);
    if (!m) continue;
    items.push({
      ...m.summary,
      snippet: null,
      ...(ann ? ann.decorate(id) : { tag_ids: [], folder_ids: [] }),
      semantic_match: !inKeyword.has(id),
    });
  }
  return {
    total: ids.length,
    items,
    highlight_terms: keyword?.highlight_terms ?? [],
    warnings: keyword?.warnings ?? mockSearch(messages, filter, 0, 0, sort, now, ann).warnings,
    took_ms: Math.max(1, Math.round(performance.now() - started)),
  };
}
