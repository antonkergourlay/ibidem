import { useMemo } from "react";
import { assignLabelColors, type LabelColors } from "./lib/colors";
import { useStore } from "./store";

/** Label colours of the open mailbox. */
export function useLabelColors(): LabelColors {
  const labels = useStore((s) => s.mailboxes.find((m) => m.id === s.activeMailboxId)?.labels);
  const tags = useStore((s) => s.annotations?.tags);
  return useMemo(() => assignLabelColors(labels ?? [], (tags ?? []).map((x) => x.color)), [labels, tags]);
}
