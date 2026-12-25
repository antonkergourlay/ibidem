// HTML context menu (not a native menu): identical on macOS and Windows, colored checkboxes,
// submenus. Keyboard: ↑/↓, Home/End, → opens a submenu, ← closes it, Enter/Space activates,
// Esc closes. Closes on outside click, on scrolling (wheel, trackpad) outside the menu, on
// window resize and when the window loses focus. Always positioned inside the window.

import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { CheckIcon, ChevronRightIcon, DashIcon } from "./Icons";
import "./ContextMenu.css";

export type MenuEntry =
  | {
      type: "item";
      key: string;
      label: string;
      onSelect(): void;
      danger?: boolean;
      disabled?: boolean;
      /** The menu stays open after activation (checkboxes). */
      keepOpen?: boolean;
      checked?: boolean | "mixed";
      /** Color dot (CSS) shown before the label. */
      swatch?: string;
      icon?: ReactNode;
      /** Secondary text under the label (why a disabled entry cannot be chosen). */
      hint?: string;
      testId?: string;
    }
  | { type: "submenu"; key: string; label: string; entries: MenuEntry[]; icon?: ReactNode; disabled?: boolean; testId?: string }
  | { type: "separator"; key: string };

interface ContextMenuProps {
  x: number;
  y: number;
  entries: MenuEntry[];
  /** Accessible name of the menu. */
  label: string;
  onClose(): void;
  testId?: string;
}

const MARGIN = 4;

export function ContextMenu({ x, y, entries, label, onClose, testId = "context-menu" }: ContextMenuProps) {
  const rootRef = useRef<HTMLDivElement>(null);
  const onCloseRef = useRef(onClose);
  onCloseRef.current = onClose;
  // captured on first render: the effect of MenuPanel (child, run before this one) has already
  // moved the focus into the menu
  const [previous] = useState(() => document.activeElement);

  useEffect(() => {
    const close = () => onCloseRef.current();
    // `wheel` rather than `scroll`: a programmatic scroll (row brought into view on opening) must
    // not close the menu; scrolling inside the panel is ignored.
    const onDown = (e: Event) => {
      if (!(e.target instanceof Node) || !rootRef.current?.contains(e.target)) close();
    };
    document.addEventListener("mousedown", onDown, true);
    document.addEventListener("wheel", onDown, { capture: true, passive: true });
    window.addEventListener("resize", close);
    window.addEventListener("blur", close);
    return () => {
      document.removeEventListener("mousedown", onDown, true);
      document.removeEventListener("wheel", onDown, { capture: true });
      window.removeEventListener("resize", close);
      window.removeEventListener("blur", close);
      // focus returned to the original element, unless another element took it meanwhile (dialog)
      const active = document.activeElement;
      const lost = !active || active === document.body || rootRef.current?.contains(active);
      if (lost && previous instanceof HTMLElement && previous.isConnected) previous.focus({ preventScroll: true });
    };
  }, [previous]);

  return createPortal(
    <div ref={rootRef} className="ctx-root" data-testid={testId}>
      <MenuPanel entries={entries} x={x} y={y} label={label} depth={0} onClose={onClose} />
    </div>,
    document.body,
  );
}

interface PanelProps {
  entries: MenuEntry[];
  x: number;
  y: number;
  label: string;
  depth: number;
  onClose(): void;
  /** Submenu: closes this panel and returns the focus to the parent item. */
  onBack?(): void;
  /** Submenu: rectangle of the parent item (positioned on the right, or on the left if there is no room). */
  anchor?: DOMRect;
  focusFirst?: boolean;
}

interface OpenSub {
  key: string;
  anchor: DOMRect;
  focus: boolean;
}

function MenuPanel({ entries, x, y, label, depth, onClose, onBack, anchor, focusFirst }: PanelProps) {
  const ref = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState<{ left: number; top: number } | null>(null);
  const [sub, setSub] = useState<OpenSub | null>(null);
  const hasChecks = entries.some((e) => e.type === "item" && e.checked !== undefined);

  // Positioned before paint (layout effect): never hidden, because an element with
  // `visibility: hidden` cannot receive the initial focus.
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const r = el.getBoundingClientRect();
    const vw = window.innerWidth;
    const vh = window.innerHeight;
    let left = x;
    let top = y;
    if (anchor) {
      left = anchor.right - 2;
      top = anchor.top - 5;
      if (left + r.width > vw - MARGIN) left = anchor.left - r.width + 2;
    }
    if (left + r.width > vw - MARGIN) left = vw - MARGIN - r.width;
    if (top + r.height > vh - MARGIN) top = vh - MARGIN - r.height;
    setPos({ left: Math.max(MARGIN, left), top: Math.max(MARGIN, top) });
  }, [x, y, anchor, entries.length]);

  const items = () => Array.from(ref.current?.querySelectorAll<HTMLButtonElement>(":scope > [data-menu-item]:not(:disabled)") ?? []);

  useEffect(() => {
    if (focusFirst) items()[0]?.focus();
    else ref.current?.focus();
    // initial focus only
  }, []);

  const move = (delta: number | "first" | "last") => {
    const list = items();
    if (list.length === 0) return;
    const i = list.findIndex((b) => b === document.activeElement);
    let next: number;
    if (delta === "first") next = 0;
    else if (delta === "last") next = list.length - 1;
    else if (i === -1) next = delta > 0 ? 0 : list.length - 1;
    else next = (i + delta + list.length) % list.length;
    list[next]?.focus();
  };

  const openSub = (key: string, el: HTMLElement, focus: boolean) => setSub({ key, anchor: el.getBoundingClientRect(), focus });

  const onKeyDown = (e: React.KeyboardEvent) => {
    // the menu captures the keyboard: no global shortcut must run behind it
    e.stopPropagation();
    if (e.target !== ref.current && !(e.target instanceof HTMLElement && e.target.parentElement === ref.current)) return;
    const focused = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    switch (e.key) {
      case "ArrowDown":
        e.preventDefault();
        move(1);
        break;
      case "ArrowUp":
        e.preventDefault();
        move(-1);
        break;
      case "Home":
        e.preventDefault();
        move("first");
        break;
      case "End":
        e.preventDefault();
        move("last");
        break;
      case "ArrowRight": {
        const key = focused?.dataset.submenu;
        if (key && focused) {
          e.preventDefault();
          openSub(key, focused, true);
        }
        break;
      }
      case "ArrowLeft":
        if (onBack) {
          e.preventDefault();
          onBack();
        }
        break;
      case "Escape":
        e.preventDefault();
        if (onBack) onBack();
        else onClose();
        break;
      case "Tab":
        e.preventDefault();
        onClose();
        break;
      default:
        break;
    }
  };

  const activate = (entry: Extract<MenuEntry, { type: "item" }>) => {
    if (entry.keepOpen) {
      entry.onSelect();
      return;
    }
    onClose();
    entry.onSelect();
  };

  const openEntry = sub ? entries.find((e) => e.key === sub.key && e.type === "submenu") : undefined;

  return (
    <div
      ref={ref}
      className="ctx-menu"
      role="menu"
      aria-label={label}
      tabIndex={-1}
      data-depth={depth}
      style={{ left: pos?.left ?? x, top: pos?.top ?? y }}
      onKeyDown={onKeyDown}
      onContextMenu={(e) => e.preventDefault()}
    >
      {entries.map((entry) => {
        if (entry.type === "separator") return <div key={entry.key} className="ctx-sep" role="separator" />;
        const isSub = entry.type === "submenu";
        const checked = entry.type === "item" ? entry.checked : undefined;
        return (
          <button
            key={entry.key}
            type="button"
            data-menu-item=""
            data-submenu={isSub ? entry.key : undefined}
            data-testid={entry.testId}
            role={checked !== undefined ? "menuitemcheckbox" : "menuitem"}
            aria-checked={checked === undefined ? undefined : checked === "mixed" ? "mixed" : checked}
            aria-haspopup={isSub ? "menu" : undefined}
            aria-expanded={isSub ? sub?.key === entry.key : undefined}
            tabIndex={-1}
            disabled={entry.disabled}
            className={`ctx-item${entry.type === "item" && entry.danger ? " is-danger" : ""}${sub?.key === entry.key ? " is-open" : ""}`}
            onMouseEnter={(e) => {
              e.currentTarget.focus({ preventScroll: true });
              if (isSub) openSub(entry.key, e.currentTarget, false);
              else if (sub) setSub(null);
            }}
            onClick={(e) => {
              if (entry.type === "submenu") openSub(entry.key, e.currentTarget, true);
              else activate(entry);
            }}
          >
            {hasChecks && (
              <span className="ctx-check" aria-hidden="true">
                {checked === true ? <CheckIcon size={14} /> : checked === "mixed" ? <DashIcon size={14} /> : null}
              </span>
            )}
            {entry.type === "item" && entry.swatch && <span className="ctx-swatch" style={{ background: entry.swatch }} aria-hidden="true" />}
            {entry.icon && (
              <span className="ctx-icon" aria-hidden="true">
                {entry.icon}
              </span>
            )}
            {entry.type === "item" && entry.hint ? (
              <span className="ctx-label ctx-label-hinted">
                <span>{entry.label}</span>
                <span className="ctx-hint">{entry.hint}</span>
              </span>
            ) : (
              <span className="ctx-label">{entry.label}</span>
            )}
            {isSub && <ChevronRightIcon size={14} className="ctx-arrow" />}
          </button>
        );
      })}
      {openEntry && openEntry.type === "submenu" && sub && (
        <MenuPanel
          key={openEntry.key}
          entries={openEntry.entries}
          x={0}
          y={0}
          label={openEntry.label}
          depth={depth + 1}
          anchor={sub.anchor}
          focusFirst={sub.focus}
          onClose={onClose}
          onBack={() => {
            const key = sub.key;
            setSub(null);
            items().find((b) => b.dataset.submenu === key)?.focus();
          }}
        />
      )}
    </div>
  );
}
