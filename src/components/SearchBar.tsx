import { useCallback, useEffect, useId, useMemo, useRef, useState } from "react";
import { getApi, type Suggestion } from "../api";
import { t } from "../i18n";
import { warningMessage } from "../lib/errors";
import { isClickedFilter } from "../lib/facets";
import { fold } from "../lib/fold";
import { SEARCH_INPUT_ID } from "../lib/focus";
import { emptyCriteria, type AdvancedCriteria } from "../lib/query";
import { useStore } from "../store";
import { AdvancedSearch } from "./AdvancedSearch";
import { ChevronDownIcon, CloseIcon, MeaningIcon, SearchIcon } from "./Icons";
import { isModelBusy, modelProgressPercent, modelSize } from "./ModelBits";
import { Notices } from "./Notices";
import "./Model.css";
import "./SearchBar.css";

export const SEARCH_DEBOUNCE_MS = 250;

type Item = { kind: "sender"; value: string; count: number } | { kind: "history"; value: string };

const FROM_TOKEN = /(^|\s)(-?from:)([^\s"]+)$/i;

export function SearchBar() {
  const query = useStore((s) => s.query);
  const setQuery = useStore((s) => s.setQuery);
  const runSearch = useStore((s) => s.runSearch);
  const addHistory = useStore((s) => s.addHistory);
  const history = useStore((s) => s.history);
  const mailboxId = useStore((s) => s.activeMailboxId);
  const ready = useStore((s) => s.mailboxes.find((m) => m.id === s.activeMailboxId)?.status === "ready");

  const listId = useId();
  const inputRef = useRef<HTMLInputElement>(null);
  const debounce = useRef<ReturnType<typeof setTimeout> | null>(null);
  const [open, setOpen] = useState(false);
  const [activeIdx, setActiveIdx] = useState(-1);
  const [advOpen, setAdvOpen] = useState(false);
  const [criteria, setCriteria] = useState<AdvancedCriteria>(emptyCriteria);
  const [senders, setSenders] = useState<Suggestion[]>([]);

  const cancelDebounce = () => {
    if (debounce.current) clearTimeout(debounce.current);
    debounce.current = null;
  };
  useEffect(() => cancelDebounce, []);

  // Sender suggestions while typing "from:…"
  const fromMatch = FROM_TOKEN.exec(query);
  const fromPrefix = fromMatch?.[3] ?? "";
  useEffect(() => {
    if (!mailboxId || !ready || !fromPrefix) {
      setSenders([]);
      return;
    }
    let cancelled = false;
    const timer = setTimeout(() => {
      void (async () => {
        try {
          const api = await getApi();
          const list = await api.suggestSenders(mailboxId, fromPrefix);
          if (!cancelled) setSenders(list);
        } catch {
          if (!cancelled) setSenders([]);
        }
      })();
    }, 150);
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, [mailboxId, ready, fromPrefix]);

  const items: Item[] = useMemo(() => {
    const q = fold(query.trim());
    const hist = history
      .filter((h) => h !== query.trim() && (!q || fold(h).includes(q)))
      .map((value): Item => ({ kind: "history", value }));
    const snd = fromPrefix ? senders.map((s): Item => ({ kind: "sender", value: s.value, count: s.count })) : [];
    return [...snd, ...hist];
  }, [history, query, senders, fromPrefix]);

  const showList = open && items.length > 0 && !advOpen;

  const submit = useCallback(
    (q: string) => {
      cancelDebounce();
      setOpen(false);
      setActiveIdx(-1);
      void runSearch(q);
      addHistory(q);
    },
    [runSearch, addHistory],
  );

  const applyItem = (item: Item) => {
    if (item.kind === "history") {
      submit(item.value);
      return;
    }
    const m = FROM_TOKEN.exec(query);
    const base = m ? query.slice(0, m.index + (m[1]?.length ?? 0)) + (m[2] ?? "from:") : `${query} from:`;
    submit(`${base}${item.value}`);
  };

  const onChange = (value: string) => {
    setQuery(value);
    setOpen(true);
    setActiveIdx(-1);
    cancelDebounce();
    debounce.current = setTimeout(() => {
      debounce.current = null;
      void runSearch(value);
    }, SEARCH_DEBOUNCE_MS);
  };

  const onKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.key === "ArrowDown" && items.length) {
      e.preventDefault();
      setOpen(true);
      setActiveIdx((i) => Math.min(items.length - 1, i + 1));
    } else if (e.key === "ArrowUp" && showList) {
      e.preventDefault();
      setActiveIdx((i) => Math.max(-1, i - 1));
    } else if (e.key === "Enter" && showList && activeIdx >= 0) {
      e.preventDefault();
      const item = items[activeIdx];
      if (item) applyItem(item);
    } else if (e.key === "Escape") {
      e.preventDefault();
      if (showList) setOpen(false);
      else inputRef.current?.blur();
    }
  };

  const clear = () => {
    setCriteria(emptyCriteria());
    submit("");
    setQuery("");
    inputRef.current?.focus();
  };

  const closeAdvanced = useCallback(() => setAdvOpen(false), []);

  return (
    <div className="searchbar">
      <form
        role="search"
        className={`search-pill${advOpen ? " is-raised" : ""}`}
        onSubmit={(e) => {
          e.preventDefault();
          submit(query);
        }}
      >
        <button type="submit" className="icon-btn search-go" aria-label={t("search.label")} title={t("search.label")} disabled={!ready}>
          <SearchIcon size={18} />
        </button>
        <input
          ref={inputRef}
          id={SEARCH_INPUT_ID}
          data-testid="search-input"
          className="search-input"
          type="text"
          role="combobox"
          aria-label={t("search.label")}
          aria-expanded={showList}
          aria-controls={listId}
          aria-autocomplete="list"
          aria-activedescendant={showList && activeIdx >= 0 ? `${listId}-${activeIdx}` : undefined}
          placeholder={t("search.placeholder")}
          title={t("search.shortcut")}
          value={query}
          disabled={!ready}
          autoComplete="off"
          autoCorrect="off"
          autoCapitalize="off"
          spellCheck={false}
          onChange={(e) => onChange(e.target.value)}
          onKeyDown={onKeyDown}
          onFocus={() => setOpen(true)}
          onBlur={() => setOpen(false)}
        />
        {query && (
          <button type="button" className="icon-btn" onClick={clear} aria-label={t("search.clear")} title={t("search.clear")}>
            <CloseIcon />
          </button>
        )}
        <MeaningButton ready={ready} beforeToggle={cancelDebounce} />
        <button
          type="button"
          className="icon-btn"
          data-advanced-toggle=""
          aria-label={t("search.advanced")}
          title={t("search.advanced")}
          aria-expanded={advOpen}
          aria-pressed={advOpen}
          disabled={!ready}
          onClick={() => setAdvOpen((v) => !v)}
        >
          <ChevronDownIcon />
        </button>
      </form>

      {showList && (
        <ul className="search-suggest" id={listId} role="listbox" aria-label={t("search.history")}>
          {items.map((item, i) => {
            const first = i === 0 || items[i - 1]?.kind !== item.kind;
            return (
              <li
                key={`${item.kind}-${item.value}`}
                id={`${listId}-${i}`}
                role="option"
                aria-selected={i === activeIdx}
                className={`search-suggest-item${i === activeIdx ? " is-active" : ""}`}
                data-group={first ? (item.kind === "sender" ? t("search.senders") : t("search.history")) : undefined}
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => applyItem(item)}
              >
                {item.kind === "sender" ? (
                  <>
                    <span className="search-suggest-value">{item.value}</span>
                    <span className="search-suggest-count">{item.count}</span>
                  </>
                ) : (
                  <span className="search-suggest-value">{item.value}</span>
                )}
              </li>
            );
          })}
        </ul>
      )}

      {advOpen && (
        <AdvancedSearch
          criteria={criteria}
          onChange={setCriteria}
          onClose={closeAdvanced}
          onSubmit={(q) => {
            setAdvOpen(false);
            setQuery(q);
            submit(q);
          }}
        />
      )}
    </div>
  );
}

/**
 * Meaning button of the search bar (local model). Installed: a real toggle (`aria-pressed`) of
 * meaning search. Not installed, or after a failed install: shown "off, available", its tooltip
 * gives the size of the download and a click opens the dialog of the model. While an install runs:
 * a small progress, and a click opens the dialog with the progress. Hidden when the backend has no
 * model support (`modelStatus` null).
 */
function MeaningButton({ ready, beforeToggle }: { ready: boolean; beforeToggle(): void }) {
  const status = useStore((s) => s.modelStatus);
  const semantic = useStore((s) => s.semantic);
  const setSemantic = useStore((s) => s.setSemantic);
  const showModelDialog = useStore((s) => s.showModelDialog);
  if (!status) return null;

  if (status.state === "installed") {
    return (
      <button
        type="button"
        className="semantic-toggle"
        aria-pressed={semantic}
        title={t("search.semanticTitle")}
        disabled={!ready}
        onClick={() => {
          // a query being typed is searched with the new mode at once
          beforeToggle();
          setSemantic(!semantic);
        }}
        data-testid="semantic-toggle"
        data-state="installed"
      >
        <MeaningIcon size={14} />
        <span className="semantic-toggle-label">{t("search.semantic")}</span>
      </button>
    );
  }

  const installing = isModelBusy(status);
  const percent = installing ? modelProgressPercent(status) : 0;
  return (
    <button
      type="button"
      className={`semantic-toggle ${installing ? "is-installing" : "is-available"}`}
      aria-haspopup="dialog"
      title={installing ? t("search.semanticInstalling", { percent }) : t("search.semanticInstall", { size: modelSize(status) })}
      onClick={showModelDialog}
      data-testid="semantic-toggle"
      data-state={installing ? "installing" : "available"}
    >
      <MeaningIcon size={14} />
      <span className="semantic-toggle-label">{t("search.semantic")}</span>
      {installing && (
        <span className="semantic-toggle-bar" aria-hidden="true">
          <span style={{ width: `${percent}%` }} data-testid="semantic-toggle-progress" />
        </span>
      )}
    </button>
  );
}

/** Query parser warnings (unknown operator, invalid date…) and limits of AI search. */
export function SearchWarnings() {
  const warnings = useStore((s) => s.warnings);
  const activeQuery = useStore((s) => s.activeQuery);
  // a click on a label or a filter never meant to use AI search: nothing to say
  const useful = warnings.filter((w) => w.code !== "semantic_query_empty" || !isClickedFilter(activeQuery));
  const items = useful.map((w) => ({
    key: `${w.code}:${JSON.stringify(w.params)}`,
    text: warningMessage(w),
    tone: w.code.startsWith("semantic_") ? ("ai" as const) : ("warn" as const),
  }));
  return <Notices items={items} label={t("search.warning")} testId="search-warnings" />;
}
