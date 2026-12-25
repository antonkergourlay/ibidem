// "MCP server" section of the settings panel (spec: docs/superpowers/specs/2026-12-02-mcp-server-design.md, §5).
// The token belongs to the backend: it is never edited, logged or displayed here (first 4
// characters only) and reaches the clipboard only through the copy buttons ("Copy token" and the
// snippets of "Other ways to connect").

import { useEffect, useId, useRef, useState, type KeyboardEvent } from "react";
import { getApi, type McpConfigSnippets, type McpExecutableWarning, type MailboxInfo } from "../api";
import { t, tn, type MessageKey } from "../i18n";
import { errorMessage } from "../lib/errors";
import { isTemporaryLocation, maskToken } from "../lib/mcp";
import { useStore, type McpPatch } from "../store";

type SnippetKind = "claude_desktop_json" | "claude_code_command" | "generic_command";

const COPY_BUTTONS: ReadonlyArray<{ kind: SnippetKind; label: MessageKey; hint: MessageKey; testId: string }> = [
  { kind: "claude_desktop_json", label: "settings.mcp.copyDesktop", hint: "settings.mcp.copyDesktopHint", testId: "mcp-copy-desktop" },
  { kind: "claude_code_command", label: "settings.mcp.copyCode", hint: "settings.mcp.copyCodeHint", testId: "mcp-copy-code" },
  { kind: "generic_command", label: "settings.mcp.copyGeneric", hint: "settings.mcp.copyGenericHint", testId: "mcp-copy-generic" },
];

/**
 * Locations the bundle is not exported from: a temporary copy of the app (translocated, disk image
 * or external disk), as the backend refuses them (`bundle_temporary_location`). An unquotable path
 * is fine: the bundle carries its own copy of the executable.
 */
const EXPORT_BLOCKED: ReadonlySet<McpExecutableWarning> = new Set(["translocated", "removable_volume"]);

/** `initial`: the panel opens on this section, scrolled into view, its Enable checkbox focused. */
export function McpSection({ initial = false }: { initial?: boolean }) {
  const mcp = useStore((s) => s.settings.mcp);
  const mailboxes = useStore((s) => s.mailboxes);
  const updateMcp = useStore((s) => s.updateMcp);
  const pushToast = useStore((s) => s.pushToast);
  const reportError = useStore((s) => s.reportError);
  const ids = useId();
  const ref = useRef<HTMLFieldSetElement>(null);
  const initialRef = useRef(initial);

  // runs before the focus of the Modal (a parent), which then focuses the data-autofocus checkbox
  // without scrolling further: the section starts at the top of the panel (once, on mount)
  useEffect(() => {
    if (initialRef.current) ref.current?.scrollIntoView?.({ block: "start" });
  }, []);

  const [snippets, setSnippets] = useState<McpConfigSnippets | null>(null);
  const [exportError, setExportError] = useState<string | null>(null);
  const [exporting, setExporting] = useState(false);

  // the snippets carry the token: fetched again whenever it changes, dropped while disabled
  const token = mcp.enabled ? mcp.token : null;
  useEffect(() => {
    setSnippets(null);
    if (!token) return;
    let live = true;
    void (async () => {
      try {
        const next = await (await getApi()).mcpConfigSnippets();
        if (live) setSnippets(next);
      } catch (e) {
        if (live) reportError(e);
      }
    })();
    return () => {
      live = false;
    };
  }, [token, reportError]);

  // Routine saves raise no toast: the control itself shows the new state, and toasts would pile
  // up over the panel (they sit above the dialog and outside its focus trap). Errors are reported.
  async function save(patch: McpPatch): Promise<void> {
    const err = await updateMcp(patch);
    if (err) reportError(err);
  }

  function toggleMailbox(id: string, on: boolean) {
    const current = useStore.getState().settings.mcp.allowed_mailboxes;
    const next = on ? [...current.filter((x) => x !== id), id] : current.filter((x) => x !== id);
    void save({ allowed_mailboxes: next });
  }

  async function chooseExportDir() {
    let dir: string | null;
    try {
      dir = await (await getApi()).pickDirectory();
    } catch (e) {
      reportError(e);
      return;
    }
    if (dir === null) return;
    const err = await updateMcp({ export_dir: dir });
    setExportError(err ? errorMessage(err) : null);
  }

  async function clearExportDir() {
    setExportError(null);
    await save({ export_dir: null });
  }

  async function copy(kind: SnippetKind, hint: MessageKey) {
    if (!snippets) return;
    try {
      await (await getApi()).copyText(snippets[kind]);
      pushToast("success", t(hint), t("toast.mcpCopied"));
    } catch (e) {
      reportError(e);
    }
  }

  async function copyToken() {
    if (!token) return;
    try {
      await (await getApi()).copyText(token);
      pushToast("success", t("toast.mcpTokenCopied"));
    } catch (e) {
      reportError(e);
    }
  }

  async function exportBundle() {
    setExporting(true);
    try {
      const path = await (await getApi()).exportMcpBundle();
      if (path !== null) pushToast("success", t("toast.mcpBundleExportedPath", { path }), t("toast.mcpBundleExported"));
    } catch (e) {
      // reportError translates a coded error (mcp_disabled…) through errorMessage()
      reportError(e);
    } finally {
      setExporting(false);
    }
  }

  async function revealAuditLog() {
    try {
      await (await getApi()).revealMcpAuditLog();
    } catch (e) {
      reportError(e);
    }
  }

  const known = new Set(mailboxes.map((m) => m.id));
  const removed = mcp.allowed_mailboxes.filter((id) => !known.has(id));
  const visible = mailboxes.filter((m) => mcp.allowed_mailboxes.includes(m.id));
  const copyReady = mcp.enabled && snippets !== null;
  const exportReady = copyReady && !(snippets.executable_warning && EXPORT_BLOCKED.has(snippets.executable_warning));
  const temporary = snippets !== null && !snippets.executable_warning && isTemporaryLocation(snippets.executable);

  return (
    <fieldset ref={ref} className="settings-group mcp" data-testid="mcp-section">
      <legend className="settings-legend">{t("settings.mcp")}</legend>
      <p className="dlg-hint">{t("settings.mcp.intro")}</p>

      <div className="mcp-block" data-testid="mcp-enable">
        <label className="settings-option">
          <input
            type="checkbox"
            checked={mcp.enabled}
            onChange={(e) => void save({ enabled: e.currentTarget.checked })}
            aria-describedby={`${ids}-enable`}
            data-autofocus={initial ? "" : undefined}
          />
          <span>{t("settings.mcp.enable")}</span>
        </label>
        <p id={`${ids}-enable`} className="dlg-hint">
          {t("settings.mcp.enableHint")}
        </p>
      </div>

      <div className="mcp-block" role="group" aria-labelledby={`${ids}-mailboxes`} data-testid="mcp-mailboxes">
        <h3 id={`${ids}-mailboxes`} className="mcp-heading">
          {t("settings.mcp.mailboxes")}
        </h3>
        {mailboxes.length === 0 && removed.length === 0 && <p className="dlg-hint">{t("settings.mcp.noMailboxOpen")}</p>}
        {mailboxes.map((m) => (
          <MailboxOption
            key={m.id}
            mailbox={m}
            checked={mcp.allowed_mailboxes.includes(m.id)}
            onChange={(on) => toggleMailbox(m.id, on)}
          />
        ))}
        {removed.map((id) => (
          <label key={id} className="settings-option mcp-mailbox" data-testid="mcp-mailbox" data-removed="true">
            <input type="checkbox" checked onChange={() => toggleMailbox(id, false)} aria-describedby={`${ids}-removed`} />
            <span className="mcp-mailbox-text">
              <span>{t("settings.mcp.removed", { id })}</span>
            </span>
          </label>
        ))}
        {removed.length > 0 && (
          <p id={`${ids}-removed`} className="dlg-hint">
            {t("settings.mcp.removedHint")}
          </p>
        )}
        {mailboxes.length > 0 && visible.length === 0 && (
          <p className="mcp-warning" data-testid="mcp-no-mailbox">
            {t("settings.mcp.noMailbox")}
          </p>
        )}
      </div>

      <div className="mcp-block" data-testid="mcp-writes">
        <label className="settings-option">
          <input
            type="checkbox"
            checked={mcp.allow_writes}
            onChange={(e) => void save({ allow_writes: e.currentTarget.checked })}
            aria-describedby={`${ids}-writes`}
          />
          <span>{t("settings.mcp.writes")}</span>
        </label>
        <p id={`${ids}-writes`} className="mcp-warning">
          {t("settings.mcp.writesWarning")}
        </p>
      </div>

      <div className="mcp-block" role="group" aria-labelledby={`${ids}-export`} data-testid="mcp-export">
        <h3 id={`${ids}-export`} className="mcp-heading">
          {t("settings.mcp.exportDir")}
        </h3>
        <div className="mcp-row">
          <span className={mcp.export_dir ? "mcp-path" : "mcp-path mcp-path-none"} data-testid="mcp-export-path">
            {mcp.export_dir ?? t("settings.mcp.exportDirNone")}
          </span>
          <button type="button" className="btn" onClick={() => void chooseExportDir()} aria-describedby={`${ids}-export-warning`}>
            {t("settings.mcp.exportDirChoose")}
          </button>
          <button
            type="button"
            className="btn btn-quiet"
            onClick={() => void clearExportDir()}
            disabled={mcp.export_dir === null}
            aria-label={t("settings.mcp.exportDirClearLabel")}
          >
            {t("settings.mcp.exportDirClear")}
          </button>
        </div>
        {exportError && (
          <p className="dlg-error" role="alert">
            {exportError}
          </p>
        )}
        <p id={`${ids}-export-warning`} className="mcp-warning">
          {t("settings.mcp.exportDirWarning")}
        </p>
      </div>

      <div className="mcp-block" role="group" aria-labelledby={`${ids}-config`} data-testid="mcp-config">
        <h3 id={`${ids}-config`} className="mcp-heading">
          {t("settings.mcp.config")}
        </h3>
        {!mcp.enabled && <p className="dlg-hint">{t("settings.mcp.configOff")}</p>}
        {copyReady && snippets?.executable_warning && (
          <p className="mcp-warning" role="note" data-testid="mcp-executable-warning">
            {t(`settings.mcp.exeWarning.${snippets.executable_warning}`)}
          </p>
        )}
        <ol className="mcp-steps" data-testid="mcp-steps">
          <li>
            <div className="mcp-copy">
              <button
                type="button"
                className="btn btn-primary"
                disabled={!exportReady || exporting}
                onClick={() => void exportBundle()}
                aria-describedby={`${ids}-bundle`}
                data-testid="mcp-export-bundle"
              >
                {t("settings.mcp.exportBundle")}
              </button>
              <span id={`${ids}-bundle`} className="dlg-hint">
                {t("settings.mcp.exportBundleHint")}
              </span>
            </div>
          </li>
          <li>
            <div className="mcp-copy">
              <button
                type="button"
                className="btn"
                disabled={!token}
                onClick={() => void copyToken()}
                aria-describedby={`${ids}-copy-token`}
                data-testid="mcp-copy-token"
              >
                {t("settings.mcp.copyToken")}
              </button>
              <span id={`${ids}-copy-token`} className="dlg-hint">
                {t("settings.mcp.copyTokenHint")}
              </span>
            </div>
          </li>
          <li className="dlg-hint" data-testid="mcp-manual-config">
            {t("settings.mcp.manualConfig")}
          </li>
        </ol>
        <details className="mcp-more" data-testid="mcp-other-ways">
          <summary>{t("settings.mcp.otherWays")}</summary>
          {COPY_BUTTONS.map((b) => (
            <div key={b.kind} className="mcp-copy">
              <button
                type="button"
                className="btn"
                // unquotable_path: the backend leaves the command strings empty, only the JSON is copyable
                disabled={!copyReady || !snippets?.[b.kind]}
                onClick={() => void copy(b.kind, b.hint)}
                aria-describedby={`${ids}-${b.kind}`}
                data-testid={b.testId}
              >
                {t(b.label)}
              </button>
              <span id={`${ids}-${b.kind}`} className="dlg-hint">
                {t(b.hint)}
              </span>
            </div>
          ))}
        </details>
        {copyReady && snippets && (
          // the backend warning (above) wins; the local heuristic only covers what it does not flag
          // (a Windows temporary directory), so a location is never warned about twice
          <p className={temporary ? "mcp-warning" : "dlg-hint"} data-testid="mcp-executable">
            {temporary
              ? `${t("settings.mcp.executableTemporary")} (${snippets.executable})`
              : t("settings.mcp.executable", { path: snippets.executable })}
          </p>
        )}
        <p className="dlg-hint">{t("settings.mcp.policyHint")}</p>
      </div>

      {token && <TokenRow token={token} />}

      <div className="mcp-block" data-testid="mcp-audit">
        <div className="mcp-row">
          <button type="button" className="btn" onClick={() => void revealAuditLog()} aria-describedby={`${ids}-audit`}>
            {t("settings.mcp.auditLog")}
          </button>
        </div>
        <p id={`${ids}-audit`} className="dlg-hint">
          {t("settings.mcp.auditLogHint")}
        </p>
      </div>
    </fieldset>
  );
}

function MailboxOption({ mailbox, checked, onChange }: { mailbox: MailboxInfo; checked: boolean; onChange(on: boolean): void }) {
  const id = useId();
  const missing = mailbox.status === "missing";
  return (
    <label className="settings-option mcp-mailbox" data-testid="mcp-mailbox" data-id={mailbox.id} data-missing={missing ? "true" : undefined}>
      <input
        type="checkbox"
        checked={checked}
        onChange={(e) => onChange(e.currentTarget.checked)}
        aria-labelledby={`${id}-name`}
        aria-describedby={`${id}-meta`}
      />
      <span className="mcp-mailbox-text">
        <span id={`${id}-name`}>{mailbox.name}</span>
        <span id={`${id}-meta`} className="mcp-mailbox-meta">
          {missing ? `${mailbox.path} (${t("settings.mcp.mailboxMissing")})` : `${mailbox.path} · ${tn("settings.mcp.messages", mailbox.message_count)}`}
        </span>
      </span>
    </label>
  );
}

/** Masked token, "Regenerate token…" and its inline confirmation (the panel stays the only modal). */
function TokenRow({ token }: { token: string }) {
  const regenerate = useStore((s) => s.regenerateMcpToken);
  const pushToast = useStore((s) => s.pushToast);
  const [confirming, setConfirming] = useState(false);
  const [busy, setBusy] = useState(false);
  const cancelRef = useRef<HTMLButtonElement>(null);
  const openRef = useRef<HTMLButtonElement>(null);
  const ids = useId();

  useEffect(() => {
    if (confirming) cancelRef.current?.focus();
  }, [confirming]);

  // Escape backs out of the confirmation only (the Modal leaves `data-escape-local` areas alone)
  function onConfirmKey(e: KeyboardEvent<HTMLDivElement>) {
    if (e.key !== "Escape") return;
    e.preventDefault();
    e.stopPropagation();
    if (!busy) close();
  }

  function close() {
    setConfirming(false);
    // the confirmation disappears: the focus goes back to the button that opened it
    requestAnimationFrame(() => openRef.current?.focus());
  }

  async function confirm() {
    setBusy(true);
    const ok = await regenerate();
    setBusy(false);
    if (ok) pushToast("success", t("toast.mcpRegenerated"));
    close();
  }

  return (
    <div className="mcp-block" role="group" aria-labelledby={`${ids}-token`} data-testid="mcp-token-row">
      <h3 id={`${ids}-token`} className="mcp-heading">
        {t("settings.mcp.token")}
      </h3>
      <div className="mcp-row">
        {/* a <code> element cannot be named: the bullets are hidden, the label is read instead */}
        <code className="mcp-token" data-testid="mcp-token" aria-hidden="true">
          {maskToken(token)}
        </code>
        <span className="visually-hidden">{t("settings.mcp.tokenLabel", { start: token.slice(0, 4) })}</span>
        {!confirming && (
          <button ref={openRef} type="button" className="btn" onClick={() => setConfirming(true)}>
            {t("settings.mcp.regenerate")}
          </button>
        )}
      </div>
      {confirming && (
        <div
          className="mcp-confirm"
          role="group"
          aria-labelledby={`${ids}-confirm`}
          data-testid="mcp-regenerate-confirm"
          data-escape-local=""
          onKeyDown={onConfirmKey}
        >
          <p id={`${ids}-confirm`} className="mcp-warning">
            {t("settings.mcp.regenerateConfirm")}
          </p>
          <div className="dlg-actions">
            <button ref={cancelRef} type="button" className="btn" onClick={close} disabled={busy}>
              {t("dialog.cancel")}
            </button>
            <button type="button" className="btn btn-danger" onClick={() => void confirm()} disabled={busy}>
              {t("settings.mcp.regenerateYes")}
            </button>
          </div>
        </div>
      )}
    </div>
  );
}
