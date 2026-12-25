// Tag picker (popover): filter, check/uncheck for the selection, create a tag on the fly.

import { useLayoutEffect, useMemo, useRef, useState } from "react";
import type { MessageSummary, TagInfo } from "../api";
import { getLocale, t } from "../i18n";
import { nameKey, nextTagColor, sortByName, tagColor, tagState } from "../lib/annotations";
import { useLang, useStore, type TagPickerRequest } from "../store";
import { CheckIcon, DashIcon, PlusIcon } from "./Icons";
import { useDismiss } from "./useDismiss";
import "./Annotations.css";

const MARGIN = 8;

type Option = { kind: "tag"; tag: TagInfo; state: boolean | "mixed" } | { kind: "create"; name: string };

function Picker({ request }: { request: TagPickerRequest }) {
  const close = useStore((s) => s.closeTagPicker);
  const annotations = useStore((s) => s.annotations);
  const results = useStore((s) => s.results);
  const detail = useStore((s) => s.detail);
  const ref = useRef<HTMLDivElement>(null);
  const [filter, setFilter] = useState("");
  // tag order follows the language (Intl.Collator)
  const lang = useLang();
  const [active, setActive] = useState(0);
  const [pos, setPos] = useState<{ left: number; top: number } | null>(null);
  useDismiss(ref, close);

  const known = useMemo<MessageSummary[]>(() => {
    if (!detail || results.some((m) => m.id === detail.summary.id)) return results;
    return [...results, detail.summary];
  }, [results, detail]);

  const options = useMemo<Option[]>(() => {
    const f = nameKey(filter);
    const tags = sortByName(annotations?.tags ?? [], getLocale()).filter((tag) => !f || nameKey(tag.name).includes(f));
    const out: Option[] = tags.map((tag) => ({ kind: "tag", tag, state: tagState(tag.id, request.ids, known) }));
    if (f && !(annotations?.tags ?? []).some((tag) => nameKey(tag.name) === f)) out.push({ kind: "create", name: filter.trim() });
    return out;
  }, [annotations, filter, request.ids, known, lang]);

  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const r = el.getBoundingClientRect();
    const left = Math.max(MARGIN, Math.min(request.x, window.innerWidth - MARGIN - r.width));
    const top = Math.max(MARGIN, Math.min(request.y, window.innerHeight - MARGIN - r.height));
    setPos({ left, top });
  }, [request.x, request.y, options.length]);

  const choose = async (opt: Option | undefined) => {
    if (!opt) return;
    const s = useStore.getState();
    if (opt.kind === "tag") {
      const remove = opt.state === true;
      await s.guard(s.setTags(request.ids, remove ? [] : [opt.tag.id], remove ? [opt.tag.id] : []));
      return;
    }
    const tag = await s.guard(s.createTag(opt.name, nextTagColor(s.annotations)));
    if (tag) {
      await s.guard(s.setTags(request.ids, [tag.id], []));
      setFilter("");
      setActive(0);
    }
  };

  const activeIndex = Math.min(active, Math.max(0, options.length - 1));

  return (
    <div
      ref={ref}
      className="picker"
      role="dialog"
      aria-label={t("picker.label")}
      data-testid="tag-picker"
      style={{ left: pos?.left ?? request.x, top: pos?.top ?? request.y }}
      onKeyDown={(e) => {
        e.stopPropagation();
        if (e.key === "Escape") {
          e.preventDefault();
          close();
        }
      }}
    >
      <input
        className="picker-input"
        type="text"
        value={filter}
        autoFocus
        maxLength={60}
        placeholder={t("picker.filter")}
        aria-label={t("picker.filter")}
        aria-controls="picker-list"
        aria-activedescendant={options.length ? `picker-opt-${activeIndex}` : undefined}
        autoComplete="off"
        spellCheck={false}
        data-testid="tag-picker-input"
        onChange={(e) => {
          setFilter(e.target.value);
          setActive(0);
        }}
        onKeyDown={(e) => {
          if (e.key === "ArrowDown" || e.key === "ArrowUp") {
            e.preventDefault();
            const n = options.length;
            if (n) setActive((activeIndex + (e.key === "ArrowDown" ? 1 : n - 1)) % n);
          } else if (e.key === "Enter") {
            e.preventDefault();
            void choose(options[activeIndex]);
          }
        }}
      />
      <ul id="picker-list" className="picker-list" role="listbox" aria-multiselectable="true" aria-label={t("picker.label")}>
        {options.length === 0 && <li className="picker-empty">{t("picker.empty")}</li>}
        {options.map((opt, i) => {
          const isActive = i === activeIndex;
          if (opt.kind === "create") {
            return (
              <li
                key="create"
                id={`picker-opt-${i}`}
                role="option"
                aria-selected={false}
                className={`picker-opt picker-create${isActive ? " is-active" : ""}`}
                data-testid="tag-picker-create"
                onMouseEnter={() => setActive(i)}
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => void choose(opt)}
              >
                <PlusIcon size={14} />
                <span>{t("picker.create", { name: opt.name })}</span>
              </li>
            );
          }
          const color = tagColor(opt.tag.color);
          return (
            <li
              key={opt.tag.id}
              id={`picker-opt-${i}`}
              role="option"
              aria-selected={opt.state === true}
              aria-checked={opt.state === "mixed" ? "mixed" : opt.state}
              className={`picker-opt${isActive ? " is-active" : ""}`}
              data-testid="tag-picker-option"
              data-state={String(opt.state)}
              onMouseEnter={() => setActive(i)}
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => void choose(opt)}
            >
              <span className={`picker-box${opt.state !== false ? " is-on" : ""}`} style={{ background: opt.state !== false ? color.bg : undefined, borderColor: color.bg, color: color.fg }} aria-hidden="true">
                {opt.state === true ? <CheckIcon size={11} /> : opt.state === "mixed" ? <DashIcon size={11} /> : null}
              </span>
              <span className="picker-name">{opt.tag.name}</span>
              <span className="picker-count">{opt.tag.count}</span>
            </li>
          );
        })}
      </ul>
    </div>
  );
}

export function TagPicker() {
  const request = useStore((s) => s.tagPicker);
  if (!request) return null;
  return <Picker key={`${request.x}:${request.y}:${request.ids.join(",")}`} request={request} />;
}
