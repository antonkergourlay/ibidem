// Modal dialog shared by the annotation dialogs and the settings panel: focus trap, Esc closes
// (except inside a `data-escape-local` element, which handles Escape itself), no global shortcut
// behind it, focus given back on close.

import { useEffect, useId, useRef, type ReactNode } from "react";
import "./Annotations.css";

/**
 * Keyboard-reachable elements in `root`, in document order. A radio group is a single Tab stop
 * (its checked radio, or its first one when none is checked), like the browser does.
 */
function tabbables(root: HTMLElement): HTMLElement[] {
  const all = Array.from(root.querySelectorAll<HTMLElement>("button, input, select, textarea, a[href], [tabindex]")).filter(
    (el) => el.tabIndex >= 0 && !el.hasAttribute("disabled"),
  );
  return all.filter((el) => {
    if (!(el instanceof HTMLInputElement) || el.type !== "radio" || !el.name) return true;
    const group = all.filter((x): x is HTMLInputElement => x instanceof HTMLInputElement && x.type === "radio" && x.name === el.name);
    const checked = group.find((x) => x.checked);
    return checked ? el === checked : el === group[0];
  });
}

export function Modal({
  title,
  onClose,
  children,
  testId,
  className,
  headerExtra,
}: {
  title: string;
  onClose(): void;
  children: ReactNode;
  testId: string;
  /** Extra class on the dialog box (size, layout). */
  className?: string;
  /** Content placed next to the title (e.g. a close button). */
  headerExtra?: ReactNode;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const titleId = useId();
  const onCloseRef = useRef(onClose);
  onCloseRef.current = onClose;
  useEffect(() => {
    const previous = document.activeElement;
    const root = ref.current;
    const first = root?.querySelector<HTMLElement>("[data-autofocus]") ?? root?.querySelector<HTMLElement>("input");
    first?.focus();
    // Modal: listened to at the document level (capture phase), so that the keyboard stays in the
    // dialog even if the focus left it (click on a non-focusable area): Tab cycles through its
    // elements, Esc closes it, and no global shortcut runs behind it.
    const onKey = (e: KeyboardEvent) => {
      const dlg = ref.current;
      if (!dlg) return;
      if (e.key === "Escape") {
        // an inline step inside the dialog (e.g. a confirmation) backs out of itself first
        if (e.target instanceof Element && dlg.contains(e.target) && e.target.closest("[data-escape-local]")) return;
        e.preventDefault();
        e.stopPropagation();
        onCloseRef.current();
        return;
      }
      const active = document.activeElement;
      const inside = active instanceof Node && dlg.contains(active);
      if (e.key === "Tab") {
        const items = tabbables(dlg);
        const head = items[0];
        const tail = items[items.length - 1];
        if (!head || !tail) {
          e.preventDefault();
          return;
        }
        if (!inside) {
          e.preventDefault();
          (e.shiftKey ? tail : head).focus();
        } else if (e.shiftKey && active === head) {
          e.preventDefault();
          tail.focus();
        } else if (!e.shiftKey && active === tail) {
          e.preventDefault();
          head.focus();
        }
        return;
      }
      if (!inside) e.stopPropagation();
    };
    document.addEventListener("keydown", onKey, true);
    return () => {
      document.removeEventListener("keydown", onKey, true);
      if (previous instanceof HTMLElement && previous.isConnected) previous.focus({ preventScroll: true });
    };
  }, []);
  return (
    <div className="dlg-backdrop" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div
        ref={ref}
        className={className ? `dlg ${className}` : "dlg"}
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
        data-testid={testId}
        // the dialog captures the keyboard: no global shortcut while typing
        onKeyDown={(e) => e.stopPropagation()}
      >
        {headerExtra ? (
          <div className="dlg-head">
            <h2 id={titleId} className="dlg-title">
              {title}
            </h2>
            {headerExtra}
          </div>
        ) : (
          <h2 id={titleId} className="dlg-title">
            {title}
          </h2>
        )}
        {children}
      </div>
    </div>
  );
}
