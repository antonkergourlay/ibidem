// Small elements of the annotations layer: tag dots, "Copy" button, drag ghost.

import type { MouseEvent } from "react";
import type { TagInfo } from "../api";
import { useDnd } from "../dnd";
import { t, tn } from "../i18n";
import { tagColor } from "../lib/annotations";
import { useStore } from "../store";
import { CopyIcon, MailboxIcon } from "./Icons";
import "./Annotations.css";

/** Color dots of a row's tags (3 at most, then "+n"); names in the tooltip. */
export function TagDots({ tagIds, tags, max = 3 }: { tagIds: readonly string[]; tags: ReadonlyMap<string, TagInfo>; max?: number }) {
  const list = tagIds.map((id) => tags.get(id)).filter((x): x is TagInfo => x !== undefined);
  if (list.length === 0) return null;
  const names = list.map((x) => x.name).join(", ");
  const extra = list.length - max;
  return (
    <span className="tag-dots" title={t("list.tagsTitle", { names })} data-testid="row-tags">
      {list.slice(0, max).map((tag) => (
        <span key={tag.id} className="tag-dot" style={{ background: tagColor(tag.color).bg }} />
      ))}
      {extra > 0 && <span className="tag-more">+{extra}</span>}
      <span className="visually-hidden">{t("list.tagsTitle", { names })}</span>
    </span>
  );
}

/** "Copy" button of an address, revealed when hovering its container (`.copy-host`). */
export function CopyButton({ address, className = "" }: { address: string; className?: string }) {
  const copyAddress = useStore((s) => s.copyAddress);
  return (
    <button
      type="button"
      className={`copy-btn ${className}`}
      aria-label={t("reader.copy", { address })}
      title={t("reader.copyShort")}
      data-testid="copy-address"
      onClick={(e: MouseEvent) => {
        e.preventDefault();
        e.stopPropagation();
        void copyAddress(address);
      }}
    >
      <CopyIcon size={13} />
    </button>
  );
}

/** Ghost following the pointer while dragging messages. */
export function DragGhost() {
  const drag = useDnd((s) => s.drag);
  if (!drag) return null;
  return (
    <div className={`drag-ghost${drag.over ? " is-over" : ""}`} style={{ left: drag.x + 14, top: drag.y + 10 }} data-testid="drag-ghost" aria-hidden="true">
      <MailboxIcon size={14} />
      {tn("dnd.count", drag.ids.length)}
    </div>
  );
}
