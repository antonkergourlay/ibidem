import { useEffect } from "react";
import { t } from "../i18n";
import { useStore, type Toast } from "../store";
import { CloseIcon } from "./Icons";
import "./Toasts.css";

const DURATION_MS: Record<Toast["kind"], number> = { info: 5000, success: 5000, error: 9000 };
/** A toast with a button stays longer: the user needs time to reach it. */
const ACTION_DURATION_MS = 10000;

function ToastItem({ toast }: { toast: Toast }) {
  const dismiss = useStore((s) => s.dismissToast);
  const hasAction = toast.action !== undefined;
  useEffect(() => {
    const timer = setTimeout(() => dismiss(toast.id), hasAction ? ACTION_DURATION_MS : DURATION_MS[toast.kind]);
    return () => clearTimeout(timer);
  }, [toast.id, toast.kind, hasAction, dismiss]);

  return (
    <li className={`toast toast-${toast.kind}`} role={toast.kind === "error" ? "alert" : "status"} data-testid="toast">
      <span className="toast-text">
        {toast.title && <strong>{toast.title}</strong>}
        <span className="toast-message">{toast.message}</span>
      </span>
      {toast.action && (
        <button
          type="button"
          className="btn btn-quiet toast-action"
          data-testid="toast-action"
          onClick={() => {
            toast.action?.run();
            dismiss(toast.id);
          }}
        >
          {toast.action.label}
        </button>
      )}
      <button type="button" className="icon-btn" onClick={() => dismiss(toast.id)} aria-label={t("toast.dismiss")} title={t("toast.dismiss")}>
        <CloseIcon size={14} />
      </button>
    </li>
  );
}

export function Toasts() {
  const toasts = useStore((s) => s.toasts);
  const exporting = useStore((s) => s.exporting);
  return (
    <ul className="toasts" aria-live="polite">
      {exporting && (
        <li className="toast toast-info toast-busy" role="status" aria-busy="true" data-testid="export-busy">
          <span className="toast-spinner" aria-hidden="true" />
          <span className="toast-text">
            <span>{t("export.busy")}</span>
          </span>
        </li>
      )}
      {toasts.map((toast) => (
        <ToastItem key={toast.id} toast={toast} />
      ))}
    </ul>
  );
}
