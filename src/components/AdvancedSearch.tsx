import { useEffect, useId, useRef } from "react";
import { t } from "../i18n";
import { buildAdvancedQuery, emptyCriteria, type AdvancedCriteria, type SizeOp, type SizeUnit } from "../lib/query";
import { CloseIcon } from "./Icons";
import "./AdvancedSearch.css";

interface Props {
  criteria: AdvancedCriteria;
  onChange(c: AdvancedCriteria): void;
  onSubmit(query: string): void;
  onClose(): void;
}

export function AdvancedSearch({ criteria, onChange, onSubmit, onClose }: Props) {
  const id = useId();
  const rootRef = useRef<HTMLFormElement>(null);
  const firstRef = useRef<HTMLInputElement>(null);
  const query = buildAdvancedQuery(criteria);

  useEffect(() => {
    firstRef.current?.focus();
    const onDown = (e: MouseEvent) => {
      const root = rootRef.current;
      if (root && e.target instanceof Node && !root.contains(e.target)) {
        const toggle = (e.target as Element).closest?.("[data-advanced-toggle]");
        if (!toggle) onClose();
      }
    };
    document.addEventListener("mousedown", onDown);
    return () => document.removeEventListener("mousedown", onDown);
  }, [onClose]);

  const field = (key: "from" | "to" | "subject" | "hasWords" | "notWords", label: string, first = false) => (
    <div className="adv-row">
      <label htmlFor={`${id}-${key}`}>{label}</label>
      <input
        ref={first ? firstRef : undefined}
        id={`${id}-${key}`}
        type="text"
        value={criteria[key]}
        onChange={(e) => onChange({ ...criteria, [key]: e.target.value })}
        autoComplete="off"
        spellCheck={false}
      />
    </div>
  );

  return (
    <form
      ref={rootRef}
      className="adv"
      role="dialog"
      aria-label={t("adv.title")}
      data-testid="advanced-search"
      onSubmit={(e) => {
        e.preventDefault();
        onSubmit(query);
      }}
      onKeyDown={(e) => {
        if (e.key === "Escape") {
          e.stopPropagation();
          onClose();
        }
      }}
    >
      <div className="adv-head">
        <h2>{t("adv.title")}</h2>
        <button type="button" className="icon-btn" onClick={onClose} aria-label={t("adv.close")} title={t("adv.close")}>
          <CloseIcon />
        </button>
      </div>
      {field("from", t("adv.from"), true)}
      {field("to", t("adv.to"))}
      {field("subject", t("adv.subject"))}
      {field("hasWords", t("adv.hasWords"))}
      {field("notWords", t("adv.notWords"))}
      <div className="adv-row">
        <label htmlFor={`${id}-size`}>{t("adv.size")}</label>
        <div className="adv-inline">
          <select
            aria-label={t("adv.size")}
            value={criteria.sizeOp}
            onChange={(e) => onChange({ ...criteria, sizeOp: e.target.value as SizeOp })}
          >
            <option value="larger">{t("adv.larger")}</option>
            <option value="smaller">{t("adv.smaller")}</option>
          </select>
          <input
            id={`${id}-size`}
            type="number"
            min={0}
            step="any"
            inputMode="decimal"
            value={criteria.size}
            onChange={(e) => onChange({ ...criteria, size: e.target.value })}
          />
          <select
            aria-label={t("adv.size")}
            value={criteria.sizeUnit}
            onChange={(e) => onChange({ ...criteria, sizeUnit: e.target.value as SizeUnit })}
          >
            <option value="M">{t("adv.unitM")}</option>
            <option value="K">{t("adv.unitK")}</option>
            <option value="">{t("adv.unitB")}</option>
          </select>
        </div>
      </div>
      <div className="adv-row">
        <label htmlFor={`${id}-after`}>{t("adv.after")}</label>
        <div className="adv-inline">
          <input
            id={`${id}-after`}
            type="date"
            value={criteria.after}
            onChange={(e) => onChange({ ...criteria, after: e.target.value })}
          />
          <label htmlFor={`${id}-before`} className="adv-sublabel">
            {t("adv.before")}
          </label>
          <input
            id={`${id}-before`}
            type="date"
            value={criteria.before}
            onChange={(e) => onChange({ ...criteria, before: e.target.value })}
          />
        </div>
      </div>
      <div className="adv-row adv-check">
        <span />
        <label>
          <input
            type="checkbox"
            checked={criteria.hasAttachment}
            onChange={(e) => onChange({ ...criteria, hasAttachment: e.target.checked })}
          />
          {t("adv.hasAttachment")}
        </label>
      </div>
      <div className="adv-foot">
        <code className="adv-preview" data-testid="advanced-query" aria-live="polite">
          {query}
        </code>
        <button type="button" className="btn btn-quiet" onClick={() => onChange(emptyCriteria())}>
          {t("adv.reset")}
        </button>
        <button type="submit" className="btn btn-primary" disabled={!query}>
          {t("adv.search")}
        </button>
      </div>
    </form>
  );
}
