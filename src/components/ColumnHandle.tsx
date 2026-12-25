// Line between two columns of the window: press it and slide to share the width differently. Arrow
// keys do the same, a double click gives the usual width back. The widths are kept.

import { useRef, type KeyboardEvent, type PointerEvent } from "react";
import { t, type MessageKey } from "../i18n";
import { COLUMN_LIMITS, clampColumn, useColumns, type Column } from "../columns";

const LABEL: Record<Column, MessageKey> = { sidebar: "columns.sidebar", list: "columns.list", chat: "columns.chat" };
const KEY_STEP = 16;

/** The column whose width the handle sets: the one before it, or the chat, after it. */
function columnElement(handle: HTMLElement, column: Column): HTMLElement | null {
  const sibling = column === "chat" ? handle.nextElementSibling : handle.previousElementSibling;
  return sibling instanceof HTMLElement ? sibling : null;
}

/** Width on the screen of the message list next to an open message; null when it is alone. */
function listWidth(): number | null {
  const width = document.querySelector(".main.split:not(.people) > :first-child")?.getBoundingClientRect().width;
  return width ? width : null;
}

export function ColumnHandle({ column }: { column: Column }) {
  const setWidth = useColumns((s) => s.setWidth);
  const width = useColumns((s) => s[column]);
  const drag = useRef<{ x: number; width: number; list: number | null } | null>(null);
  /** Towards the right, the column before the handle grows and the chat shrinks. */
  const sign = column === "chat" ? -1 : 1;

  const onPointerDown = (e: PointerEvent<HTMLDivElement>) => {
    if (e.button !== 0) return;
    const el = columnElement(e.currentTarget, column);
    if (!el) return;
    e.preventDefault();
    e.currentTarget.setPointerCapture?.(e.pointerId);
    drag.current = { x: e.clientX, width: el.getBoundingClientRect().width, list: column === "list" ? null : listWidth() };
    // only the two columns on each side of the line change: the list no longer takes a share of
    // the room that goes to the message
    if (drag.current.list !== null) setWidth("list", clampColumn("list", drag.current.list));
    // the frame of the message must not take the mouse on the way
    document.body.classList.add("resizing-columns");
  };
  const onPointerMove = (e: PointerEvent<HTMLDivElement>) => {
    if (!drag.current) return;
    const next = clampColumn(column, drag.current.width + sign * (e.clientX - drag.current.x));
    setWidth(column, next);
    if (column === "sidebar" && drag.current.list !== null) {
      setWidth("list", clampColumn("list", drag.current.list - (next - drag.current.width)));
    }
  };
  const stop = () => {
    if (!drag.current) return;
    drag.current = null;
    document.body.classList.remove("resizing-columns");
  };
  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    const direction = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0;
    const el = columnElement(e.currentTarget, column);
    if (!direction || !el || e.metaKey || e.ctrlKey || e.altKey) return;
    e.preventDefault();
    e.stopPropagation();
    setWidth(column, clampColumn(column, el.getBoundingClientRect().width + sign * direction * KEY_STEP));
  };

  return (
    <div
      className={`col-handle col-handle-${column}`}
      role="separator"
      aria-orientation="vertical"
      aria-label={t(LABEL[column])}
      aria-valuemin={COLUMN_LIMITS[column].min}
      aria-valuemax={COLUMN_LIMITS[column].max}
      aria-valuenow={width ?? undefined}
      tabIndex={0}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={stop}
      onPointerCancel={stop}
      onLostPointerCapture={stop}
      onDoubleClick={() => setWidth(column, null)}
      onKeyDown={onKeyDown}
      data-testid={`column-handle-${column}`}
    />
  );
}
