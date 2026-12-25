// State of dragging messages onto a folder or a tag of the sidebar.

import { create } from "zustand";
import { t, tn } from "./i18n";
import { isDynamic } from "./lib/folders";
import { trackPointerDrag } from "./lib/pointerDrag";
import { useStore } from "./store";

export interface DropTarget {
  kind: "folder" | "tag";
  id: string;
}

export interface DragState {
  ids: number[];
  x: number;
  y: number;
  over: DropTarget | null;
}

interface DndState {
  drag: DragState | null;
  /** A drag just ended: the following click must not change the selection. */
  suppressClick: boolean;
}

export const useDnd = create<DndState>()(() => ({ drag: null, suppressClick: false }));

/** Attributes to set on a drop target. */
export function dropTargetProps(target: DropTarget) {
  return { "data-drop-kind": target.kind, "data-drop-id": target.id };
}

export function dropTargetOf(el: Element | null): DropTarget | null {
  const host = el?.closest("[data-drop-kind][data-drop-id]");
  if (!host) return null;
  const kind = host.getAttribute("data-drop-kind");
  const id = host.getAttribute("data-drop-id");
  if ((kind !== "folder" && kind !== "tag") || !id) return null;
  return { kind, id };
}

export function sameTarget(a: DropTarget | null, b: DropTarget | null): boolean {
  return a?.kind === b?.kind && a?.id === b?.id;
}

/** To call in a row's click handler: true (and consumed) if a drag just ended. */
export function consumeSuppressedClick(): boolean {
  if (!useDnd.getState().suppressClick) return false;
  useDnd.setState({ suppressClick: false });
  return true;
}

let stop: (() => void) | null = null;

/** Starts tracking a potential drag from a row (pointerdown, main button). */
export function beginRowDrag(e: { clientX: number; clientY: number; pointerId: number }, rowId: number) {
  stop?.();
  useDnd.setState({ suppressClick: false });
  stop = trackPointerDrag({
    startX: e.clientX,
    startY: e.clientY,
    pointerId: e.pointerId,
    onStart(x, y) {
      const ids = useStore.getState().targetIds(rowId);
      useDnd.setState({ drag: { ids, x, y, over: null } });
      document.body.classList.add("is-dragging");
    },
    onMove(x, y, under) {
      const cur = useDnd.getState().drag;
      if (!cur) return;
      const over = dropTargetOf(under);
      useDnd.setState({ drag: { ...cur, x, y, over: sameTarget(over, cur.over) ? cur.over : over } });
    },
    onDrop(under) {
      const cur = useDnd.getState().drag;
      finish();
      const target = dropTargetOf(under);
      if (cur && target) void dropOn(target, cur.ids);
    },
    onCancel() {
      finish();
    },
  });
}

function finish() {
  stop = null;
  document.body.classList.remove("is-dragging");
  useDnd.setState({ drag: null, suppressClick: true });
}

/** Cancels an ongoing drag (unmount, mailbox change). */
export function cancelDrag() {
  stop?.();
  stop = null;
  document.body.classList.remove("is-dragging");
  useDnd.setState({ drag: null, suppressClick: false });
}

async function dropOn(target: DropTarget, ids: number[]) {
  const s = useStore.getState();
  const ann = s.annotations;
  if (!ann || ids.length === 0) return;
  if (target.kind === "folder") {
    const folder = ann.folders.find((f) => f.id === target.id);
    if (!folder) return;
    if (isDynamic(folder)) {
      // its messages come from its query: refused here, with the way to change them
      s.pushToast("info", t("error.dynamic_folder_not_editable", { name: folder.name }));
      return;
    }
    const ok = await s.guard(s.addToFolder(folder.id, ids).then(() => true));
    if (ok) s.pushToast("success", tn("toast.addedToFolder", ids.length, { name: folder.name }));
  } else {
    const tag = ann.tags.find((x) => x.id === target.id);
    if (!tag) return;
    const ok = await s.guard(s.setTags(ids, [tag.id], []).then(() => true));
    if (ok) s.pushToast("success", tn("toast.tagApplied", ids.length, { name: tag.name }));
  }
}

