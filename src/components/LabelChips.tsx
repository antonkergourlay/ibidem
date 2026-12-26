import { t } from "../i18n";
import { labelColor } from "../lib/colors";
import { chipLabels, isAutomaticLabel } from "../lib/labels";
import { useLabelColors } from "../labelColors";

/** Labels of the open message: those of the user, plus the automatic ones when `all`. */
export function LabelChips({ labels, all }: { labels: readonly string[]; all: boolean }) {
  const colors = useLabelColors();
  const shown = chipLabels(labels).filter((l) => all || !isAutomaticLabel(l));
  if (shown.length === 0) return null;
  return (
    <ul className="msg-labels" aria-label={t("sidebar.labels")} data-testid="reader-labels">
      {shown.map((l) => (
        <li key={l} className="label-chip" title={l}>
          <span className="dot" style={{ background: labelColor(l, colors) }} />
          <span className="tag-chip-name">{l}</span>
        </li>
      ))}
    </ul>
  );
}
