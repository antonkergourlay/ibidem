// Query input of a dynamic folder with a live count of the matching messages (`preview_query_count`).
// A query that names the folder itself shows the refusal of the backend instead of a count.

import { useEffect, useId, useState } from "react";
import type { Warning } from "../api";
import { t, tn } from "../i18n";
import { errorMessage, warningMessage } from "../lib/errors";
import { MAX_QUERY_CHARS, queryReferencesFolder } from "../lib/queryTerms";
import { useStore } from "../store";

/** Pause after the last keystroke before counting (one count per pause, not per key). */
const COUNT_DELAY_MS = 250;

type CountState =
  | { status: "idle" }
  | { status: "counting" }
  | { status: "ready"; total: number; warnings: Warning[] }
  | { status: "error"; message: string };

/** The folder whose query is edited (`id` empty while it is being created). */
export interface QueryOwner {
  id: string;
  name: string;
}

/** True if `query` names `owner` itself (refused by the backend: `dynamic_folder_self_reference`). */
export function selfReferences(query: string, owner: QueryOwner | undefined): boolean {
  return owner !== undefined && owner.name.trim() !== "" && queryReferencesFolder(query, owner);
}

/**
 * `autoFocus`: the field takes the focus when the dialog opens (Modal `data-autofocus`). `owner`:
 * the folder of the query, checked for a self reference before anything is counted.
 */
export function QueryField({
  value,
  onChange,
  autoFocus = false,
  owner,
}: {
  value: string;
  onChange(query: string): void;
  autoFocus?: boolean;
  owner?: QueryOwner;
}) {
  const [count, setCount] = useState<CountState>({ status: "idle" });
  const countId = useId();
  const selfName = owner && selfReferences(value, owner) ? owner.name.trim() : null;

  useEffect(() => {
    const query = value.trim();
    if (!query) {
      setCount({ status: "idle" });
      return;
    }
    if (selfName !== null) {
      setCount({ status: "error", message: t("error.dynamic_folder_self_reference", { name: selfName }) });
      return;
    }
    let current = true;
    setCount({ status: "counting" });
    const timer = setTimeout(() => {
      useStore
        .getState()
        .previewQueryCount(query)
        .then(
          (r) => current && setCount({ status: "ready", total: r.total, warnings: r.warnings }),
          (e: unknown) => current && setCount({ status: "error", message: errorMessage(e) }),
        );
    }, COUNT_DELAY_MS);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, [value, selfName]);

  return (
    <div className="dlg-query">
      <label className="dlg-field">
        <span>{t("dialog.query")}</span>
        <input
          type="text"
          value={value}
          maxLength={MAX_QUERY_CHARS}
          autoComplete="off"
          spellCheck={false}
          data-autofocus={autoFocus ? "" : undefined}
          aria-describedby={countId}
          onChange={(e) => onChange(e.target.value)}
          data-testid="query-input"
        />
      </label>
      <p id={countId} className="dlg-hint" aria-live="polite" data-testid="query-count" data-status={count.status}>
        {count.status === "counting" && t("dialog.queryCounting")}
        {count.status === "ready" && tn("dialog.queryCount", count.total)}
        {count.status === "error" && count.message}
      </p>
      {count.status === "ready" && count.warnings.length > 0 && (
        <ul className="dlg-warnings" data-testid="query-warnings">
          {count.warnings.map((w, i) => (
            <li key={i}>{warningMessage(w)}</li>
          ))}
        </ul>
      )}
    </div>
  );
}
