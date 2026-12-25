import { useEffect, useRef, useState, type RefObject } from "react";

/**
  * Closes a popover on outside click, on wheel scrolling outside it, on window resize or when the
  * window loses focus, and returns the focus to the element that was active when it opened (unless
  * something else took it meanwhile).
 */
export function useDismiss(ref: RefObject<HTMLElement | null>, onClose: () => void) {
  const onCloseRef = useRef(onClose);
  onCloseRef.current = onClose;
  // captured on first render, before an `autoFocus` in the popover takes the focus
  const [previous] = useState(() => document.activeElement);
  useEffect(() => {
    const close = () => onCloseRef.current();
    const onDown = (e: Event) => {
      if (!(e.target instanceof Node) || !ref.current?.contains(e.target)) close();
    };
    document.addEventListener("mousedown", onDown, true);
    // wheel scrolling outside the popover (its own is ignored): it does not follow the list
    document.addEventListener("wheel", onDown, { capture: true, passive: true });
    window.addEventListener("resize", close);
    window.addEventListener("blur", close);
    return () => {
      document.removeEventListener("mousedown", onDown, true);
      document.removeEventListener("wheel", onDown, { capture: true });
      window.removeEventListener("resize", close);
      window.removeEventListener("blur", close);
      const active = document.activeElement;
      const lost = !active || active === document.body || ref.current?.contains(active);
      if (lost && previous instanceof HTMLElement && previous.isConnected) previous.focus({ preventScroll: true });
    };
  }, [ref, previous]);
}
