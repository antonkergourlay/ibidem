// Dialogs of the annotations layer: new tag, new folder (static or dynamic), query of a dynamic
// folder, delete confirmation.

import { useState, type FormEvent } from "react";
import { t, tn } from "../i18n";
import { nextTagColor } from "../lib/annotations";
import { errorMessage } from "../lib/errors";
import { useStore, type DialogRequest } from "../store";
import { ColorGrid } from "./ColorGrid";
import { Modal } from "./Modal";
import { QueryField, selfReferences } from "./QueryField";
import "./Annotations.css";

function NameDialog({ request }: { request: Extract<DialogRequest, { kind: "new-tag" | "new-folder" }> }) {
  const close = useStore((s) => s.closeDialog);
  const annotations = useStore((s) => s.annotations);
  const total = useStore((s) => s.total);
  const activeQuery = useStore((s) => s.activeQuery);
  const isTag = request.kind === "new-tag";
  // a folder created without a selection can be dynamic (saved search)
  const offersKind = request.kind === "new-folder" && request.ids.length === 0;
  const [dynamic, setDynamic] = useState(request.kind === "new-folder" && request.dynamic === true);
  const [query, setQuery] = useState(request.kind === "new-folder" ? (request.query ?? activeQuery) : "");
  const [name, setName] = useState(request.kind === "new-folder" ? request.name : "");
  const [color, setColor] = useState(() => nextTagColor(annotations));
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  // Tag or folder already created while applying it failed (mailbox no longer available,
  // cap exceeded…): a retry only redoes the assignment, without creating it again ("already exists").
  const [created, setCreated] = useState<{ id: string; name: string } | null>(null);

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (!name.trim() || busy) return;
    setBusy(true);
    setError(null);
    const s = useStore.getState();
    if (offersKind && dynamic) {
      try {
        const folder = await s.createDynamicFolder(name, query);
        s.pushToast("success", tn("toast.dynamicCreated", folder.count, { name: folder.name }));
        close();
      } catch (err) {
        setError(errorMessage(err));
        setBusy(false);
      }
      return;
    }
    let target = created;
    try {
      if (!target) {
        const item = request.kind === "new-tag" ? await s.createTag(name, color) : await s.createFolder(name, request.fromSearch ? request.query : null);
        target = { id: item.id, name: item.name };
        setCreated(target);
      }
      if (request.kind === "new-tag") {
        if (request.ids.length) await s.setTags(request.ids, [target.id], []);
      } else if (request.fromSearch && request.query !== null) {
        await s.addSearchToFolder(target.id, request.query);
        s.pushToast("success", t("toast.searchSaved", { name: target.name }));
      } else if (request.ids.length) {
        await s.addToFolder(target.id, request.ids);
        s.pushToast("success", tn("toast.addedToFolder", request.ids.length, { name: target.name }));
      }
      close();
    } catch (err) {
      const message = errorMessage(err);
      setError(target ? t("dialog.createdNotApplied", { name: target.name, message }) : message);
      setBusy(false);
    }
  };

  let hint: string | null = null;
  if (offersKind && dynamic) {
    hint = t("dialog.kindDynamicHint");
  } else if (request.kind === "new-folder" && request.fromSearch && request.query !== null) {
    hint = tn("dialog.searchHint", total, { query: request.query });
  } else if (request.ids.length) {
    hint = isTag ? tn("dialog.tagSelection", request.ids.length) : tn("dialog.folderSelection", request.ids.length);
  } else if (offersKind) {
    hint = t("dialog.kindStaticHint");
  }

  return (
    <Modal title={isTag ? t("dialog.newTag") : t("dialog.newFolder")} onClose={close} testId="name-dialog">
      <form className="dlg-form" onSubmit={(e) => void submit(e)}>
        <label className="dlg-field">
          <span>{t("dialog.name")}</span>
          <input
            type="text"
            value={name}
            maxLength={60}
            autoComplete="off"
            spellCheck={false}
            readOnly={created !== null}
            onChange={(e) => {
              setName(e.target.value);
              setError(null);
            }}
            aria-invalid={error ? true : undefined}
            aria-describedby={error ? "dlg-error" : undefined}
            data-testid="name-input"
          />
        </label>
        {offersKind && !created && (
          <fieldset className="dlg-kind" role="radiogroup" aria-labelledby="dlg-kind-legend">
            <legend id="dlg-kind-legend">{t("dialog.kind")}</legend>
            <label className="dlg-kind-option">
              <input type="radio" name="folder-kind" checked={!dynamic} onChange={() => setDynamic(false)} data-testid="folder-kind-static" />
              <span>{t("dialog.kindStatic")}</span>
            </label>
            <label className="dlg-kind-option">
              <input type="radio" name="folder-kind" checked={dynamic} onChange={() => setDynamic(true)} data-testid="folder-kind-dynamic" />
              <span>{t("dialog.kindDynamic")}</span>
            </label>
          </fieldset>
        )}
        {offersKind && dynamic && <QueryField value={query} onChange={setQuery} owner={{ id: "", name }} />}
        {isTag && !created && (
          <div className="dlg-field">
            <span>{t("dialog.color")}</span>
            <ColorGrid value={color} onChange={setColor} label={t("dialog.color")} />
          </div>
        )}
        {hint && <p className="dlg-hint">{hint}</p>}
        {error && (
          <p id="dlg-error" className="dlg-error" role="alert">
            {error}
          </p>
        )}
        <div className="dlg-actions">
          <button type="button" className="btn" onClick={close}>
            {t("dialog.cancel")}
          </button>
          <button
            type="submit"
            className="btn btn-primary"
            disabled={!name.trim() || busy || (offersKind && dynamic && (!query.trim() || selfReferences(query, { id: "", name })))}
            data-testid="name-submit"
          >
            {created ? t("dialog.retry") : t("dialog.create")}
          </button>
        </div>
      </form>
    </Modal>
  );
}

function EditQueryDialog({ request }: { request: Extract<DialogRequest, { kind: "edit-query" }> }) {
  const close = useStore((s) => s.closeDialog);
  const folder = useStore((s) => s.annotations?.folders.find((f) => f.id === request.folderId));
  const [query, setQuery] = useState(folder?.query ?? "");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  if (!folder) return null;

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (!query.trim() || busy) return;
    setBusy(true);
    setError(null);
    const s = useStore.getState();
    try {
      const updated = await s.setFolderQuery(folder.id, query);
      s.pushToast("success", tn("toast.queryUpdated", updated.count, { name: updated.name }));
      close();
    } catch (err) {
      setError(errorMessage(err));
      setBusy(false);
    }
  };

  return (
    <Modal title={t("dialog.editQuery", { name: folder.name })} onClose={close} testId="query-dialog">
      <form className="dlg-form" onSubmit={(e) => void submit(e)}>
        <QueryField
          value={query}
          autoFocus
          owner={folder}
          onChange={(q) => {
            setQuery(q);
            setError(null);
          }}
        />
        {error && (
          <p className="dlg-error" role="alert">
            {error}
          </p>
        )}
        <div className="dlg-actions">
          <button type="button" className="btn" onClick={close}>
            {t("dialog.cancel")}
          </button>
          <button type="submit" className="btn btn-primary" disabled={!query.trim() || busy || selfReferences(query, folder)} data-testid="query-save">
            {t("dialog.save")}
          </button>
        </div>
      </form>
    </Modal>
  );
}

function ConfirmDelete({ request }: { request: Extract<DialogRequest, { kind: "confirm-delete" }> }) {
  const close = useStore((s) => s.closeDialog);
  const annotations = useStore((s) => s.annotations);
  const [busy, setBusy] = useState(false);
  const item =
    request.target === "tag"
      ? annotations?.tags.find((x) => x.id === request.id)
      : annotations?.folders.find((x) => x.id === request.id);
  if (!item) return null;
  const isTag = request.target === "tag";

  const confirm = async () => {
    setBusy(true);
    const s = useStore.getState();
    const ok = await s.guard((isTag ? s.deleteTag(item.id) : s.deleteFolder(item.id)).then(() => true));
    if (ok) s.pushToast("info", t(isTag ? "toast.tagDeleted" : "toast.folderDeleted", { name: item.name }));
    close();
  };

  return (
    <Modal
      title={t(isTag ? "dialog.deleteTag" : "dialog.deleteFolder", { name: item.name })}
      onClose={close}
      testId="confirm-dialog"
    >
      <p className="dlg-hint">{tn(isTag ? "dialog.deleteTagBody" : "dialog.deleteFolderBody", item.count)}</p>
      <div className="dlg-actions">
        <button type="button" className="btn" onClick={close} data-autofocus="">
          {t("dialog.cancel")}
        </button>
        <button type="button" className="btn btn-danger" disabled={busy} onClick={() => void confirm()} data-testid="confirm-delete">
          {t("dialog.delete")}
        </button>
      </div>
    </Modal>
  );
}

export function AnnotationDialogs() {
  const dialog = useStore((s) => s.dialog);
  if (!dialog) return null;
  if (dialog.kind === "confirm-delete") return <ConfirmDelete key={`${dialog.target}-${dialog.id}`} request={dialog} />;
  if (dialog.kind === "edit-query") return <EditQueryDialog key={dialog.folderId} request={dialog} />;
  return <NameDialog key={dialog.kind} request={dialog} />;
}
