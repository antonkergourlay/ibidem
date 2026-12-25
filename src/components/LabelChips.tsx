import type { CSSProperties } from "react";
import { chipLabels, labelHue } from "../lib/labels";

export function LabelChips({ labels, max = 3 }: { labels: readonly string[]; max?: number }) {
  const shown = chipLabels(labels);
  if (shown.length === 0) return null;
  const extra = shown.length - max;
  return (
    <span className="chips">
      {shown.slice(0, max).map((l) => (
        <span key={l} className="chip" title={l} style={{ "--chip-h": labelHue(l) } as CSSProperties}>
          {l}
        </span>
      ))}
      {extra > 0 && <span className="chip chip-more">+{extra}</span>}
    </span>
  );
}
