import { useEffect, useRef } from "react";
import { isMac, t, type MessageKey } from "../i18n";
import { useStore } from "../store";
import { CloseIcon } from "./Icons";
import "./HelpDialog.css";

const OPERATORS: Array<{ op: string | MessageKey; example: string | MessageKey; meaning: MessageKey; i18n?: true }> = [
  { op: "help.textOp", example: "help.ex.text", meaning: "help.op.text", i18n: true },
  { op: '"…"', example: "help.ex.phrase", meaning: "help.op.phrase", i18n: true },
  { op: "from:", example: "from:liam", meaning: "help.op.from" },
  { op: "to:", example: "to:emma.carter@gmail.com", meaning: "help.op.to" },
  { op: "cc: bcc:", example: "cc:olivia", meaning: "help.op.cc" },
  { op: "subject:", example: "subject:résumé", meaning: "help.op.subject" },
  { op: "body:", example: "body:budget", meaning: "help.op.body" },
  { op: "filename:", example: "filename:pdf", meaning: "help.op.filename" },
  { op: "attachment:", example: "attachment:percentile", meaning: "help.op.attachment" },
  { op: "has:attachment", example: "has:attachment from:sophie", meaning: "help.op.has" },
  { op: "label:", example: 'label:"Category Promotions"', meaning: "help.op.label" },
  { op: "tag:", example: 'tag:"Client Atlas"', meaning: "help.op.tag" },
  { op: "folder:", example: "folder:Trips", meaning: "help.op.folder" },
  { op: "is:", example: "is:unread", meaning: "help.op.is" },
  { op: "in:", example: "in:sent", meaning: "help.op.in" },
  { op: "after: before:", example: "after:2026/03/01 before:2026/04/01", meaning: "help.op.dates" },
  { op: "newer_than: older_than:", example: "newer_than:7d", meaning: "help.op.age" },
  { op: "larger: smaller:", example: "larger:2M", meaning: "help.op.size" },
  { op: "-", example: "atlas -budget", meaning: "help.op.not" },
  { op: "OR  { }", example: "from:sophie OR from:jack", meaning: "help.op.or" },
  { op: "( )", example: "subject:(atlas budget)", meaning: "help.op.group" },
  { op: "*", example: "invoic*", meaning: "help.op.prefix" },
];

export function HelpDialog() {
  const open = useStore((s) => s.helpOpen);
  const setHelpOpen = useStore((s) => s.setHelpOpen);
  const runSearch = useStore((s) => s.runSearch);
  const addHistory = useStore((s) => s.addHistory);
  const ready = useStore((s) => s.mailboxes.find((m) => m.id === s.activeMailboxId)?.status === "ready");
  const closeRef = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    if (!open) return;
    const previous = document.activeElement;
    closeRef.current?.focus();
    return () => {
      if (previous instanceof HTMLElement) previous.focus();
    };
  }, [open]);

  if (!open) return null;
  const close = () => setHelpOpen(false);
  const mod = isMac() ? "⌘" : "Ctrl";

  return (
    <div className="help-backdrop" onMouseDown={(e) => e.target === e.currentTarget && close()}>
      <div
        className="help"
        role="dialog"
        aria-modal="true"
        aria-labelledby="help-title"
        data-testid="help-dialog"
        onKeyDown={(e) => {
          if (e.key === "Escape") {
            e.stopPropagation();
            close();
          }
        }}
      >
        <div className="help-head">
          <h2 id="help-title">{t("help.title")}</h2>
          <button ref={closeRef} type="button" className="icon-btn" onClick={close} aria-label={t("help.close")} title={t("help.close")}>
            <CloseIcon />
          </button>
        </div>
        <div className="help-body">
          <p className="help-intro">{t("help.intro")}</p>
          <table className="help-table">
            <thead>
              <tr>
                <th scope="col">{t("help.operator")}</th>
                <th scope="col">{t("help.example")}</th>
                <th scope="col">{t("help.meaning")}</th>
              </tr>
            </thead>
            <tbody>
              {OPERATORS.map((entry) => {
                const row = entry.i18n
                  ? {
                      op: entry.op.startsWith("help.") ? t(entry.op as MessageKey) : entry.op,
                      example: t(entry.example as MessageKey),
                    }
                  : { op: entry.op, example: entry.example };
                return (
                <tr key={row.example}>
                  <td>
                    <code>{row.op}</code>
                  </td>
                  <td>
                    <button
                      type="button"
                      className="help-example"
                      disabled={!ready}
                      title={t("help.useExample")}
                      onClick={() => {
                        close();
                        addHistory(row.example);
                        void runSearch(row.example);
                      }}
                    >
                      {row.example}
                    </button>
                  </td>
                  <td>{t(entry.meaning)}</td>
                </tr>
                );
              })}
            </tbody>
          </table>
          <p className="help-dates">{t("help.dates")}</p>
          <p className="help-dates" data-testid="help-sidebar">{t("help.sidebar", { mod })}</p>
          <h3>{t("help.shortcuts")}</h3>
          <dl className="help-keys">
            <dt>
              <kbd>/</kbd>
            </dt>
            <dd>{t("help.sc.search")}</dd>
            <dt>
              <kbd>↑</kbd> <kbd>↓</kbd> <kbd>j</kbd> <kbd>k</kbd>
            </dt>
            <dd>{t("help.sc.move")}</dd>
            <dt>
              <kbd>{t("units.enter")}</kbd>
            </dt>
            <dd>{t("help.sc.open")}</dd>
            <dt>
              <kbd>{t("units.escape")}</kbd>
            </dt>
            <dd>{t("help.sc.close")}</dd>
            <dt>
              <kbd>{mod}</kbd> <kbd>O</kbd>
            </dt>
            <dd>{t("help.sc.file")}</dd>
            <dt>
              <kbd>{mod}</kbd> <kbd>⇧</kbd> + {t("help.click")}
            </dt>
            <dd>{t("help.sc.multi")}</dd>
            <dt>
              <kbd>{mod}</kbd> <kbd>A</kbd>
            </dt>
            <dd>{t("help.sc.selectAll")}</dd>
            <dt>
              <kbd>t</kbd>
            </dt>
            <dd>{t("help.sc.tags")}</dd>
            <dt>
              <kbd>⇧</kbd> <kbd>F10</kbd>
            </dt>
            <dd>{t("help.sc.menu")}</dd>
          </dl>
        </div>
      </div>
    </div>
  );
}
