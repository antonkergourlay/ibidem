import { MeaningIcon, WarningIcon } from "./Icons";
import "./Notices.css";

export interface Notice {
  key: string;
  text: string;
  /** `ai`: information about AI search, nothing is wrong. */
  tone: "warn" | "ai";
}

/** French punctuation stays with its word when a narrow column wraps the text. */
function keepPunctuation(text: string): string {
  return text.replace(/ (?=[:;?!»])/g, "\u00a0").replace(/« /g, "«\u00a0");
}

/** Notices about the search or the mailbox, one card each. */
export function Notices({ items, label, testId }: { items: readonly Notice[]; label: string; testId: string }) {
  if (items.length === 0) return null;
  return (
    <ul className="notices" aria-label={label} data-testid={testId}>
      {items.map((n) => (
        <li key={n.key} className={`notice is-${n.tone}`}>
          {n.tone === "ai" ? <MeaningIcon size={16} /> : <WarningIcon size={16} />}
          <span>{keepPunctuation(n.text)}</span>
        </li>
      ))}
    </ul>
  );
}
