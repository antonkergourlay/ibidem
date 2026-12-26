// First: at equal weight the styles of a component win over the base ones, here and in the build.
import "./App.css";
import { useEffect, useState } from "react";
import { DragGhost } from "./components/AnnotationBits";
import { AnnotationDialogs } from "./components/AnnotationDialogs";
import { ChatButton, ChatPanel } from "./components/ChatPanel";
import { ColumnHandle } from "./components/ColumnHandle";
import { HelpDialog } from "./components/HelpDialog";
import { GearIcon, MoonIcon, PaneIcon, SunIcon } from "./components/Icons";
import appIcon from "../assets/icon.svg";
import { MailboxState } from "./components/MailboxState";
import { MessageList } from "./components/MessageList";
import { MessageView } from "./components/MessageView";
import { ModelPrompt } from "./components/ModelPrompt";
import { NotebookView } from "./components/NotebookView";
import { OpenButton } from "./components/OpenButton";
import { PeopleView } from "./components/PeopleView";
import { SearchBar } from "./components/SearchBar";
import { SettingsDialog } from "./components/SettingsDialog";
import { SummaryProgress } from "./components/SummaryProgress";
import { Sidebar } from "./components/Sidebar";
import { TagPicker } from "./components/TagPicker";
import { Toasts } from "./components/Toasts";
import { UpdatePrompt } from "./components/UpdatePrompt";
import { Welcome } from "./components/Welcome";
import { connectChatEvents, useChat } from "./chatStore";
import { splitFits, useColumns } from "./columns";
import { t } from "./i18n";
import { focusSearchInput, isEditableTarget } from "./lib/focus";
import { connectBackendEvents, useLang, useStore, type AppState } from "./store";
import { useTheme } from "./theme";

/** Opens the tag picker on the selection, below the current row (or centered). */
function openTagPickerOnSelection(s: AppState) {
  const ids = s.targetIds();
  if (ids.length === 0) return;
  const anchor = s.selectedId !== null ? document.getElementById(`msg-${s.selectedId}`) : null;
  const r = anchor?.getBoundingClientRect();
  s.openTagPicker({
    ids,
    x: r ? r.left + 24 : window.innerWidth / 2 - 124,
    y: r ? r.bottom + 2 : window.innerHeight / 3,
  });
}

/** Global keyboard shortcuts (see HelpDialog). */
function useShortcuts() {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const s = useStore.getState();
      const mod = e.metaKey || e.ctrlKey;

      if (mod && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "o") {
        e.preventDefault();
        void s.pickAndOpen();
        return;
      }
      // Cmd/Ctrl+A: all loaded messages (outside input fields, list displayed)
      if (mod && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "a") {
        if (isEditableTarget(e.target) || s.helpOpen || s.dialog || s.peopleOpen || s.notebookOpen || s.results.length === 0) return;
        if (!document.querySelector("[data-testid=message-list]")) return;
        e.preventDefault();
        s.selectAll();
        return;
      }
      if (e.defaultPrevented || mod || e.altKey) return;

      if (e.key === "Escape") {
        if (s.helpOpen) s.setHelpOpen(false);
        else if (isEditableTarget(e.target)) return;
        else if (s.peopleOpen) {
          // a dialog open above the view (settings, tags, folders) handles Escape itself first
          if (!s.settingsOpen && !s.dialog && !s.tagPicker) s.closePeople();
        } else if (s.notebookOpen) {
          if (!s.settingsOpen && !s.dialog && !s.tagPicker) s.closeNotebook();
        } else if (s.selectedIds.length > 1) s.clearSelection();
        else if (s.openId !== null) s.closeMessage();
        return;
      }
      if (s.helpOpen || isEditableTarget(e.target)) return;
      // the message shortcuts do not reach the hidden list; the table has its own arrow keys
      const messageKey = ["j", "k", "ArrowDown", "ArrowUp", "Enter", "t"].includes(e.key);
      if ((s.peopleOpen || s.notebookOpen) && messageKey) return;

      const onControl = e.target instanceof HTMLElement && e.target.closest("button, a, [role=menu], [role=dialog]") !== null;
      switch (e.key) {
        case "/":
          e.preventDefault();
          focusSearchInput();
          break;
        case "j":
        case "ArrowDown":
          e.preventDefault();
          void s.moveSelection(1);
          break;
        case "k":
        case "ArrowUp":
          e.preventDefault();
          void s.moveSelection(-1);
          break;
        case "Enter":
          if (!onControl && s.selectedId !== null) {
            e.preventDefault();
            s.openSelected();
          }
          break;
        case "?":
          s.setHelpOpen(true);
          break;
        case "t":
          if (s.annotations && !(e.target instanceof HTMLElement && e.target.closest("[role=menu], [role=dialog]"))) {
            e.preventDefault();
            openTagPickerOnSelection(s);
          }
          break;
        default:
          break;
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
}

/** With the chat open, the list and the reading pane may not fit side by side. */
function useSplitFits(): boolean {
  const [width, setWidth] = useState(() => window.innerWidth);
  useEffect(() => {
    const onResize = () => setWidth(window.innerWidth);
    window.addEventListener("resize", onResize);
    return () => window.removeEventListener("resize", onResize);
  }, []);
  useChat((s) => s.open);
  return useColumns(() => splitFits(width));
}

function MainPane() {
  const mailbox = useStore((s) => s.mailboxes.find((m) => m.id === s.activeMailboxId) ?? null);
  const fits = useSplitFits();
  const readerVisible = useStore((s) => s.readerVisible) && fits;
  const openId = useStore((s) => s.openId);
  const peopleOpen = useStore((s) => s.peopleOpen);
  const notebookOpen = useStore((s) => s.notebookOpen);

  if (!mailbox) {
    return <section className="main" />;
  }
  if (notebookOpen) {
    return (
      <section className="main split people">
        <NotebookView />
      </section>
    );
  }
  // `stale`: the backend has no open index for a changed file (search impossible):
  // reindexing is offered instead of an empty list.
  if (mailbox.status !== "ready") {
    return (
      <section className="main">
        <MailboxState mailbox={mailbox} />
      </section>
    );
  }
  if (peopleOpen) {
    return (
      <section className="main split people">
        <PeopleView />
      </section>
    );
  }
  if (readerVisible) {
    return (
      <section className="main split">
        <MessageList />
        <ColumnHandle column="list" />
        <MessageView />
      </section>
    );
  }
  return <section className="main">{openId !== null ? <MessageView /> : <MessageList />}</section>;
}

/** Goes from the light theme to the dark one and back; the settings also follow the system. */
function ThemeButton() {
  const dark = useTheme((s) => s.theme === "dark");
  const label = dark ? t("toolbar.lightTheme") : t("toolbar.darkTheme");
  return (
    <button type="button" className="icon-btn theme-btn" onClick={useTheme.getState().toggle} aria-label={label} title={label} data-testid="theme-button">
      {dark ? <SunIcon /> : <MoonIcon />}
    </button>
  );
}

export default function App() {
  const initialized = useStore((s) => s.initialized);
  const hasMailboxes = useStore((s) => s.mailboxes.length > 0);
  const readerVisible = useStore((s) => s.readerVisible);
  const toggleReader = useStore((s) => s.toggleReader);
  const chatOpen = useChat((s) => s.open);
  const setSettingsOpen = useStore((s) => s.setSettingsOpen);

  // Subscribes the whole tree to the interface language: a change re-renders every component,
  // whose `t()` calls then read the new language.
  useLang();
  useShortcuts();

  useEffect(() => {
    let off: (() => void) | null = null;
    let disposed = false;
    void (async () => {
      try {
        const [offMail, offChat] = await Promise.all([connectBackendEvents(), connectChatEvents()]);
        const unsubscribe = () => {
          offMail();
          offChat();
        };
        if (disposed) unsubscribe();
        else off = unsubscribe;
      } catch (e) {
        useStore.getState().reportError(e);
      }
      if (!disposed) await useStore.getState().init();
    })();
    return () => {
      disposed = true;
      off?.();
    };
  }, []);

  return (
    <div className="app">
      <header className="toolbar">
        <div className="brand">
          <img className="brand-mark" src={appIcon} alt="" width={24} height={24} />
          {t("app.name")}
        </div>
        <div>{hasMailboxes && <SearchBar />}</div>
        <div className="toolbar-actions">
          {hasMailboxes && <ChatButton />}
          {hasMailboxes && (
            <button
              type="button"
              className="icon-btn"
              aria-pressed={readerVisible}
              onClick={toggleReader}
              aria-label={readerVisible ? t("toolbar.hideReader") : t("toolbar.showReader")}
              title={readerVisible ? t("toolbar.hideReader") : t("toolbar.showReader")}
              data-testid="toggle-reader"
            >
              <PaneIcon />
            </button>
          )}
          <OpenButton />
          <ThemeButton />
          <button
            type="button"
            className="icon-btn"
            onClick={() => setSettingsOpen(true)}
            aria-label={t("toolbar.settings")}
            title={t("toolbar.settings")}
            data-testid="settings-button"
          >
            <GearIcon />
          </button>
        </div>
      </header>

      {!initialized ? (
        <div className="boot" aria-busy="true" />
      ) : hasMailboxes ? (
        <div className={chatOpen ? "workspace with-chat" : "workspace"}>
          <Sidebar />
          <ColumnHandle column="sidebar" />
          <div className="main-wrap">
            <MainPane />
            <SummaryProgress />
          </div>
          {chatOpen && (
            <>
              <ColumnHandle column="chat" />
              <ChatPanel />
            </>
          )}
        </div>
      ) : (
        <Welcome />
      )}

      <Toasts />
      <HelpDialog />
      <SettingsDialog />
      <ModelPrompt />
      <UpdatePrompt />
      <AnnotationDialogs />
      <TagPicker />
      <DragGhost />
    </div>
  );
}
