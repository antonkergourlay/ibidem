// "Keep" on a text of the model, and on a passage selected in the open email.

import { useEffect, useRef, useState, type ReactNode } from "react";
import type { NewNote } from "../api";
import { t } from "../i18n";
import { FRAME_SELECTION } from "../lib/framePointer";
import { useNotebook } from "../notebookStore";
import { useReaderZoom } from "../readerZoom";
import { useStore } from "../store";
import { KeepIcon, KeptIcon } from "./Icons";
import "./KeepButton.css";

/** Once kept, the button opens the notebook. */
export function KeepButton({ note, className }: { note: NewNote; className: string }) {
  const kept = useNotebook((s) => s.notes?.some((n) => n.kind === note.kind && n.text === note.text.trim()) ?? false);
  const [busy, setBusy] = useState(false);
  const onClick = async () => {
    if (kept) return useStore.getState().openNotebook();
    setBusy(true);
    await useNotebook.getState().keep(note);
    setBusy(false);
  };
  const label = t(kept ? "notebook.see" : "notebook.keepTitle");
  return (
    <button type="button" className={className} disabled={busy} title={label} onClick={() => void onClick()} data-testid="keep" data-kept={kept}>
      {kept ? <KeptIcon size={13} /> : <KeepIcon size={13} />}
      {t(kept ? "notebook.kept" : "notebook.keep")}
    </button>
  );
}

interface Selected {
  text: string;
  /** Position in the host. */
  left: number;
  top: number;
}

/** Room kept for the button inside its host. */
const WIDTH = 110;
const HEIGHT = 40;

/** Text selected under `host`, in the page or in the frame of an HTML body. */
function readSelection(host: HTMLElement): Selected | null {
  const frame = host.querySelector("iframe");
  const selection = (frame?.contentDocument ?? document).getSelection();
  if (!selection || selection.isCollapsed || selection.rangeCount === 0) return null;
  const range = selection.getRangeAt(0);
  if (!frame && !host.contains(range.commonAncestorContainer)) return null;
  const text = selection.toString().trim();
  if (text === "") return null;
  const r = range.getBoundingClientRect();
  // the frame has its own coordinates, and the zoom scales it
  const f = frame?.getBoundingClientRect();
  const scale = frame && f && frame.offsetWidth > 0 ? f.width / frame.offsetWidth : 1;
  const x = (f?.left ?? 0) + (r.left + r.width / 2) * scale;
  const bottom = (f?.top ?? 0) + r.bottom * scale;
  // under the selection, or at the edge of the pane when its end is out of sight
  const pane = host.closest(".reader-scroll")?.getBoundingClientRect();
  const y = pane ? Math.max(pane.top + 8, Math.min(bottom + 6, pane.bottom - HEIGHT)) : bottom + 6;
  const h = host.getBoundingClientRect();
  return { text, left: Math.max(0, Math.min(x - h.left - WIDTH / 2, h.width - WIDTH)), top: y - h.top };
}

/** Body of the open email: a "Keep" button follows the passage selected in it. */
export function KeepSelection({ mailboxId, id, children }: { mailboxId: string; id: number; children: ReactNode }) {
  const host = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const [selected, setSelected] = useState<Selected | null>(null);
  const scale = useReaderZoom((s) => s.scale);

  useEffect(() => {
    let timer = 0;
    // a click on the selection only clears it after the event
    const update = (e: Event) => {
      if (e.target instanceof Node && button.current?.contains(e.target)) return;
      window.clearTimeout(timer);
      timer = window.setTimeout(() => setSelected(host.current && readSelection(host.current)), 0);
    };
    const events = ["mouseup", "keyup", FRAME_SELECTION];
    for (const name of events) window.addEventListener(name, update);
    return () => {
      window.clearTimeout(timer);
      for (const name of events) window.removeEventListener(name, update);
    };
  }, []);
  // the text moved
  useEffect(() => setSelected(null), [scale]);

  const keep = async (text: string) => {
    const done = await useNotebook.getState().keep({ mailbox_id: mailboxId, kind: "passage", text, title: null, model: null, sources: [{ reference: null, id }] });
    if (!done) return;
    host.current?.querySelector("iframe")?.contentDocument?.getSelection()?.removeAllRanges();
    window.getSelection()?.removeAllRanges();
    setSelected(null);
  };

  return (
    <div className="msg-body" ref={host}>
      {children}
      {selected && (
        <button
          ref={button}
          type="button"
          className="btn btn-primary keep-selection"
          style={{ left: selected.left, top: selected.top }}
          title={t("notebook.keepTitle")}
          // the selection stays while the button is pressed
          onMouseDown={(e) => e.preventDefault()}
          onClick={() => void keep(selected.text)}
          data-testid="keep-selection"
        >
          <KeepIcon />
          {t("notebook.keep")}
        </button>
      )}
    </div>
  );
}
