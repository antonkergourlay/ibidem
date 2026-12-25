import { useRef } from "react";
import { TAG_COLORS } from "../api";
import { t, type MessageKey } from "../i18n";
import { CheckIcon } from "./Icons";

const COLUMNS = 8;

export function colorName(index: number): string {
  const key = TAG_COLORS[index]?.key ?? TAG_COLORS[0]?.key ?? "red";
  return t(`color.${key}` as MessageKey);
}

/** Grid of the 16 tag colors (radio button group, arrow keys to navigate). */
export function ColorGrid({ value, onChange, label }: { value: number; onChange(index: number): void; label: string }) {
  const ref = useRef<HTMLDivElement>(null);
  const focusAt = (i: number) => {
    const n = TAG_COLORS.length;
    const next = ((i % n) + n) % n;
    onChange(next);
    ref.current?.querySelectorAll<HTMLButtonElement>("[role=radio]")[next]?.focus();
  };
  return (
    <div
      ref={ref}
      className="color-grid"
      role="radiogroup"
      aria-label={label}
      data-testid="color-grid"
      onKeyDown={(e) => {
        const delta = { ArrowRight: 1, ArrowLeft: -1, ArrowDown: COLUMNS, ArrowUp: -COLUMNS }[e.key];
        if (delta === undefined) return;
        e.preventDefault();
        e.stopPropagation();
        focusAt(value + delta);
      }}
    >
      {TAG_COLORS.map((c, i) => (
        <button
          key={c.key}
          type="button"
          role="radio"
          aria-checked={i === value}
          aria-label={colorName(i)}
          title={colorName(i)}
          tabIndex={i === value ? 0 : -1}
          className="color-swatch"
          style={{ background: c.bg, color: c.fg }}
          data-testid={`color-${c.key}`}
          onClick={() => onChange(i)}
        >
          {i === value && <CheckIcon size={12} />}
        </button>
      ))}
    </div>
  );
}
