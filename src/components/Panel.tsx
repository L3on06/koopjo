// Modified from Cooper (https://github.com/TouchMyBar/cooper) by Koopjo contributors.
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { Update } from "@tauri-apps/plugin-updater";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { api, useAppState, useMacSetup } from "../store";
import type { ClipEntry } from "../types";
import ClipCard from "./ClipCard";
import ContextMenu, { MenuEntry } from "./ContextMenu";
import EditClipSheet from "./EditClipSheet";
import MacSetupSheet from "./MacSetupSheet";
import SettingsSheet from "./SettingsSheet";
import WhatsNewSheet from "./WhatsNewSheet";
import {
  checkForUpdate,
  installUpdate,
  runUpdateCheck,
  type InstallProgress,
} from "../update";
import { loadSoundPrefs, play } from "../sounds";

const IS_MAC = navigator.userAgent.includes("Mac");
const MOD = IS_MAC ? "⌘" : "Ctrl";

export default function Panel() {
  const { state, refresh } = useAppState();
  const macSetup = useMacSetup();
  // Only meaningful on macOS, where the double-shift listener needs a permission.
  const needsSetup = !!macSetup && macSetup.applicable && !macSetup.tapRunning;
  const [query, setQuery] = useState("");
  const [tab, setTab] = useState<"all" | "saved">("all");
  const [index, setIndex] = useState(-1);
  const [selectedIds, setSelectedIds] = useState<Set<number>>(new Set());
  const [editing, setEditing] = useState<ClipEntry | null>(null);
  const [appMenu, setAppMenu] = useState<{ x: number; y: number } | null>(null);
  const [itemMenu, setItemMenu] = useState<{ x: number; y: number; id: number } | null>(null);
  const [toast, setToast] = useState<string | null>(null);
  const [showSettings, setShowSettings] = useState(false);
  const [showMacSetup, setShowMacSetup] = useState(false);
  const [update, setUpdate] = useState<Update | null>(null);
  const [installing, setInstalling] = useState<InstallProgress | null>(null);
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [checkResult, setCheckResult] = useState<"up-to-date" | "error" | null>(null);
  const [whatsNew, setWhatsNew] = useState<{
    version: string;
    previous: string;
    notes: string;
  } | null>(null);

  const searchRef = useRef<HTMLInputElement>(null);
  const listRef = useRef<HTMLDivElement>(null);
  const toastTimer = useRef<number>();
  const updateCheckedRef = useRef(false);
  const updateSeenRef = useRef(false);
  const setupPromptedRef = useRef(false);

  const flashToast = useCallback((msg: string) => {
    setToast(msg);
    window.clearTimeout(toastTimer.current);
    toastTimer.current = window.setTimeout(() => setToast(null), 2200);
  }, []);

  // Put the caret in the search box whenever the panel is summoned, so typing
  // filters the history straight away.
  const focusSearch = useCallback(() => {
    requestAnimationFrame(() => {
      const el = searchRef.current;
      if (!el) return;
      el.focus();
      el.setSelectionRange(el.value.length, el.value.length);
    });
  }, []);

  // A new copy landed: the history refreshed underneath us.
  useEffect(() => {
    loadSoundPrefs();
    const unlisteners: (() => void)[] = [];
    listen("panel-shown", () => focusSearch()).then((f) => unlisteners.push(f));
    listen("clip-added", () => play()).then((f) => unlisteners.push(f));
    listen("open-settings", () => setShowSettings(true)).then((f) => unlisteners.push(f));
    return () => unlisteners.forEach((f) => f());
  }, [focusSearch]);

  useEffect(() => {
    focusSearch();
  }, [focusSearch]);

  // Once per launch, run the daily update check (the date gate lives in the DB).
  useEffect(() => {
    if (!state || updateCheckedRef.current) return;
    updateCheckedRef.current = true;
    runUpdateCheck(state, setUpdate);
  }, [state]);

  // Show a one-time "updated" notice after Koopjo starts on a new version. An
  // empty last-seen value means the first run with this feature, which still
  // announces the running version once.
  useEffect(() => {
    if (!state || updateSeenRef.current) return;
    updateSeenRef.current = true;
    const seen = state.lastSeenVersion;
    if (seen !== state.appVersion) {
      const notes =
        state.pendingUpdateVersion === state.appVersion ? state.pendingUpdateNotes : "";
      setWhatsNew({
        version: state.appVersion,
        previous: seen || "an earlier version",
        notes,
      });
    }
  }, [state]);

  const installNow = useCallback(() => {
    if (!update || installing) return;
    installUpdate(update, setInstalling).catch((e) => {
      console.error("Update failed", e);
      setInstalling(null);
      flashToast("Update failed — please try again");
    });
  }, [update, installing, flashToast]);

  const dismissUpdate = useCallback(() => {
    if (update) void update.close().catch(() => {});
    setUpdate(null);
    setInstalling(null);
    setCheckResult(null);
  }, [update]);

  const checkUpdateNow = useCallback(async () => {
    if (checkingUpdate) return;
    setCheckingUpdate(true);
    setCheckResult(null);
    try {
      const next = await checkForUpdate();
      if (next) {
        if (update && update !== next) void update.close().catch(() => {});
        setUpdate(next);
      } else {
        setCheckResult("up-to-date");
      }
    } catch (e) {
      console.warn("Update check failed", e);
      setCheckResult("error");
    } finally {
      setCheckingUpdate(false);
    }
  }, [checkingUpdate, update]);

  const dismissWhatsNew = useCallback(() => {
    if (state) api.ackUpdateSeen(state.appVersion).catch(() => {});
    setWhatsNew(null);
  }, [state]);

  // Surface the macOS guide by itself the first time we notice double-shift is
  // inert; the shortcut is advertised as working, so silence would look broken.
  useEffect(() => {
    if (!needsSetup || setupPromptedRef.current) return;
    setupPromptedRef.current = true;
    setShowMacSetup(true);
  }, [needsSetup]);

  const entries = state?.clipboard ?? [];
  const q = query.trim().toLowerCase();
  const tabEntries = useMemo(
    () => (tab === "saved" ? entries.filter((e) => e.saved) : entries),
    [entries, tab],
  );
  const shown = useMemo(
    () => (q ? tabEntries.filter((e) => e.content.toLowerCase().includes(q)) : tabEntries),
    [tabEntries, q],
  );
  const selectedEntries = entries.filter((e) => selectedIds.has(e.id));
  const canEdit = selectedEntries.length === 1 && selectedEntries[0].kind === "text";
  const watching = state?.clipboardWatchEnabled ?? true;

  // Copy a history entry back onto the system clipboard.
  const copyEntry = useCallback(
    (entry: ClipEntry) => {
      const call = entry.kind === "image" ? api.copyImage(entry.content) : api.copyText(entry.content);
      call
        .then(() => flashToast("Copied to clipboard"))
        .catch((e) => flashToast(typeof e === "string" ? e : "Couldn't copy that"));
    },
    [flashToast],
  );

  // Full screen: the window fills the display, so the panel card does too.
  const [fullscreen, setFullscreen] = useState(false);
  useEffect(() => {
    if (fullscreen) document.documentElement.dataset.fullscreen = "1";
    else delete document.documentElement.dataset.fullscreen;
  }, [fullscreen]);

  // The window can also leave full screen on its own (Esc, or the system
  // animating it back), so re-read the state whenever the window resizes.
  useEffect(() => {
    const win = getCurrentWindow();
    let timer: number | undefined;
    const unlisten = win.onResized(() => {
      window.clearTimeout(timer);
      // Resizes arrive in bursts during the transition; wait for it to settle.
      timer = window.setTimeout(() => {
        api.isFullscreen().then(setFullscreen).catch(() => {});
      }, 700);
    });
    return () => {
      window.clearTimeout(timer);
      unlisten.then((f) => f()).catch(() => {});
    };
  }, []);

  const toggleFullscreen = useCallback(async () => {
    try {
      setFullscreen(await api.toggleFullscreen());
    } catch (e) {
      flashToast(typeof e === "string" ? e : "Couldn't go full screen");
    }
  }, [flashToast]);

  const deleteEntry = useCallback(
    async (entry: ClipEntry) => {
      await api.deleteClip(entry.id);
      setIndex(-1);
      setSelectedIds((prev) => {
        if (!prev.has(entry.id)) return prev;
        const next = new Set(prev);
        next.delete(entry.id);
        return next;
      });
      refresh();
    },
    [refresh],
  );

  const toggleSelect = useCallback((id: number) => {
    setSelectedIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }, []);

  const toggleSave = useCallback(
    async (entry: ClipEntry) => {
      await api.setClipSaved(entry.id, !entry.saved);
      refresh();
      flashToast(entry.saved ? "Removed from saved" : "Saved");
    },
    [refresh, flashToast],
  );

  const deleteSelected = useCallback(async () => {
    if (selectedEntries.length === 0) return;
    await api.deleteClips(selectedEntries.map((e) => e.id));
    setSelectedIds(new Set());
    setIndex(-1);
    refresh();
    flashToast(selectedEntries.length === 1 ? "Copy deleted" : "Copies deleted");
  }, [selectedEntries, refresh, flashToast]);

  const switchTab = useCallback((next: "all" | "saved") => {
    setTab(next);
    setIndex(-1);
    setSelectedIds(new Set());
  }, []);

  const allShownSelected = shown.length > 0 && shown.every((e) => selectedIds.has(e.id));

  const toggleSelectAll = useCallback(() => {
    setSelectedIds((prev) => {
      const next = new Set(prev);
      if (allShownSelected) {
        shown.forEach((e) => next.delete(e.id));
      } else {
        shown.forEach((e) => next.add(e.id));
      }
      return next;
    });
  }, [shown, allShownSelected]);

  // Global keyboard handling: the history is navigated and copied without
  // leaving the keyboard.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement;
      const inField = target.tagName === "INPUT" || target.tagName === "TEXTAREA";
      const mod = e.metaKey || e.ctrlKey;

      if (e.key === "Escape") {
        if (showSettings || showMacSetup || editing || appMenu || itemMenu) return; // overlays close themselves
        if (query) {
          setQuery("");
          return;
        }
        // In full screen, Escape leaves full screen rather than closing it.
        if (fullscreen) {
          toggleFullscreen();
          return;
        }
        api.hidePanel();
        return;
      }
      if (inField) return; // the search box handles its own keys
      if (e.key === "/") {
        e.preventDefault();
        focusSearch();
        return;
      }
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        e.preventDefault();
        if (!shown.length) return;
        const dir = e.key === "ArrowDown" ? 1 : -1;
        setIndex((cur) => {
          const next = cur < 0 ? (dir === 1 ? 0 : shown.length - 1) : cur + dir;
          return Math.max(0, Math.min(shown.length - 1, next));
        });
        return;
      }
      const current = index >= 0 && index < shown.length ? shown[index] : null;
      if (e.key === "Enter" && current) {
        e.preventDefault();
        copyEntry(current);
        return;
      }
      if (mod && e.key.toLowerCase() === "c" && current) {
        e.preventDefault();
        copyEntry(current);
        return;
      }
      if ((e.key === "Delete" || e.key === "Backspace") && current) {
        e.preventDefault();
        deleteEntry(current);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [
    shown,
    index,
    query,
    appMenu,
    itemMenu,
    showSettings,
    showMacSetup,
    editing,
    copyEntry,
    deleteEntry,
    focusSearch,
    fullscreen,
    toggleFullscreen,
  ]);

  // Keep the keyboard selection in view.
  useEffect(() => {
    if (index < 0) return;
    const items = listRef.current?.querySelectorAll("[data-clip-id]");
    items?.[index]?.scrollIntoView({ block: "nearest" });
  }, [index]);

  const appMenuEntries = (): MenuEntry[] => {
    const theme = state?.theme ?? "system";
    const cycle: Record<string, string> = {
      system: "light",
      light: "dark",
      dark: "glass",
      glass: "system",
    };
    const nextTheme = cycle[theme] ?? "system";
    return [
      {
        label: watching ? "Stop watching the clipboard" : "Watch the clipboard",
        onClick: async () => {
          await api.setClipboardWatch(!watching);
          refresh();
        },
      },
      {
        label: "Copy the current selection",
        onClick: () => api.captureNow(),
      },
      {
        label: "Bigger / smaller panel",
        onClick: () => api.togglePanelSize(),
      },
      {
        label: fullscreen ? "Leave full screen" : "Full screen",
        onClick: () => toggleFullscreen(),
      },
      {
        label: "Export history…",
        onClick: async () => {
          const path = await api.exportClipboard();
          flashToast(`Exported → ${path}`);
        },
      },
      {
        label: `Theme: ${theme[0].toUpperCase()}${theme.slice(1)}`,
        separatorBefore: true,
        onClick: async () => {
          await api.setTheme(nextTheme);
          refresh();
        },
      },
      {
        label: "Clear history",
        danger: true,
        separatorBefore: true,
        onClick: async () => {
          await api.clearClipboard();
          setIndex(-1);
          refresh();
        },
      },
      {
        label: state?.updateCheckEnabled === false ? "Enable update check" : "Disable update check",
        separatorBefore: true,
        onClick: async () => {
          await api.setUpdateCheckEnabled(!(state?.updateCheckEnabled ?? true));
        },
      },
      { label: "Settings…", onClick: () => setShowSettings(true) },
    ];
  };

  const itemMenuEntry = (entry: ClipEntry): MenuEntry[] => [
    { label: "Copy", kbd: `${MOD} ↵`, onClick: () => copyEntry(entry) },
    {
      label: entry.saved ? "Remove from saved" : "Save",
      onClick: () => toggleSave(entry),
    },
    {
      label: "Edit…",
      disabled: entry.kind !== "text",
      onClick: () => setEditing(entry),
    },
    {
      label: "Delete",
      kbd: "Del",
      danger: true,
      separatorBefore: true,
      onClick: () => deleteEntry(entry),
    },
  ];

  const menuEntry = itemMenu ? entries.find((e) => e.id === itemMenu.id) : undefined;

  return (
    <div className="panel">
      <div className="titlebar" data-tauri-drag-region="deep">
        <div className="traffic">
          <button
            className="tl tl-close"
            title="Close the window (Koopjo stays in the Dock and menu bar)"
            onClick={() => api.hidePanel()}
          >
            <svg viewBox="0 0 10 10" width="8" height="8" aria-hidden>
              <path
                d="M2 2 L8 8 M8 2 L2 8"
                stroke="currentColor"
                strokeWidth="1.4"
                strokeLinecap="round"
              />
            </svg>
          </button>
          <button
            className="tl tl-min"
            title="Minimise Koopjo (the window goes to the Dock)"
            onClick={() => api.minimizePanel()}
          >
            <svg viewBox="0 0 10 10" width="8" height="8" aria-hidden>
              <path
                d="M2 5 H8"
                stroke="currentColor"
                strokeWidth="1.4"
                strokeLinecap="round"
              />
            </svg>
          </button>
          <button
            className="tl tl-zoom"
            title="Full screen (its own desktop on macOS)"
            onClick={() => toggleFullscreen()}
          >
            <svg viewBox="0 0 10 10" width="8" height="8" aria-hidden>
              <path
                d="M3 7 L7 3 M4.4 3 H7 V5.6"
                fill="none"
                stroke="currentColor"
                strokeWidth="1.3"
                strokeLinecap="round"
                strokeLinejoin="round"
              />
            </svg>
          </button>
        </div>
        <div className="title">Koopjo</div>
      </div>

      <div className="tabs" role="tablist" aria-label="History filter">
        <button
          role="tab"
          aria-selected={tab === "all"}
          className={`tab${tab === "all" ? " active" : ""}`}
          onClick={() => switchTab("all")}
        >
          All
        </button>
        <button
          role="tab"
          aria-selected={tab === "saved"}
          className={`tab${tab === "saved" ? " active" : ""}`}
          onClick={() => switchTab("saved")}
        >
          Saved
        </button>
      </div>

      <div className="topbar" data-tauri-drag-region>
        <div className="search">
          <svg viewBox="0 0 16 16" width="13" height="13" aria-hidden>
            <circle cx="7" cy="7" r="4.5" fill="none" stroke="currentColor" strokeWidth="1.5" />
            <path d="M10.5 10.5 L14 14" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" />
          </svg>
          <input
            ref={searchRef}
            type="search"
            placeholder="Search clipboard"
            value={query}
            onChange={(e) => {
              setQuery(e.target.value);
              setIndex(-1);
            }}
            onKeyDown={(e) => {
              if (e.key === "Escape" && query) {
                e.stopPropagation();
                setQuery("");
                return;
              }
              // Typing filters; Enter or Down moves into the results, where the
              // arrow keys navigate and Enter copies.
              if (e.key === "Enter" || e.key === "ArrowDown") {
                if (!shown.length) return;
                e.preventDefault();
                setIndex(e.key === "ArrowDown" ? 0 : index >= 0 ? index : 0);
                searchRef.current?.blur();
              }
            }}
          />
        </div>
        <button
          className="icon-btn"
          title="Menu"
          onClick={(e) => {
            const r = (e.target as HTMLElement).getBoundingClientRect();
            setAppMenu({ x: r.right - 200, y: r.bottom + 6 });
          }}
        >
          ···
        </button>
      </div>

      <div className="list" ref={listRef}>
        {shown.length === 0 ? (
          <div className="empty">
            <div className="empty-title">
              {query
                ? "No matches"
                : tab === "saved"
                  ? "Nothing saved yet"
                  : "Nothing copied yet"}
            </div>
            <div className="empty-sub">
              {query
                ? `Nothing in the history matches “${query}”.`
                : tab === "saved"
                  ? "Click the star on a copy to keep it here. Saved copies are never deleted automatically."
                  : "Copy anything on your Mac and it lands here — click an entry to copy it back."}
            </div>
            {!query && tab === "all" && (
              <div className="empty-rows">
                <div className="empty-row">
                  <span>Show Koopjo</span>
                  <span>
                    <kbd>Right Shift</kbd> <kbd>Right Shift</kbd>
                  </span>
                </div>
                <div className="empty-row">
                  <span>Copy the selection</span>
                  <span>
                    <kbd>Left Shift</kbd> <kbd>Left Shift</kbd>
                  </span>
                </div>
                {needsSetup && (
                  <button className="setup-nudge" onClick={() => setShowMacSetup(true)}>
                    Double-shift needs a one-time setup on macOS — set it up
                  </button>
                )}
              </div>
            )}
          </div>
        ) : (
          shown.map((entry, i) => (
            <ClipCard
              key={entry.id}
              entry={entry}
              selected={i === index}
              checked={selectedIds.has(entry.id)}
              onClick={() => copyEntry(entry)}
              onToggleCheck={() => toggleSelect(entry.id)}
              onToggleSave={() => toggleSave(entry)}
              onContextMenu={(e) => {
                e.preventDefault();
                setIndex(i);
                setItemMenu({ x: e.clientX, y: e.clientY, id: entry.id });
              }}
            />
          ))
        )}
      </div>

      {selectedEntries.length > 0 && (
        <div className="select-bar">
          <span className="select-count">{selectedEntries.length} selected</span>
          <button className="settings-btn" onClick={toggleSelectAll}>
            {allShownSelected ? "Deselect all" : "Select all"}
          </button>
          <button
            className="settings-btn"
            disabled={!canEdit}
            title={canEdit ? "Edit copy" : "Select one text copy to edit"}
            onClick={() => canEdit && setEditing(selectedEntries[0])}
          >
            Edit
          </button>
          <button className="settings-btn danger" onClick={deleteSelected}>
            Delete
          </button>
          <button className="settings-btn" onClick={() => setSelectedIds(new Set())}>
            Cancel
          </button>
        </div>
      )}

      <div className="statusbar">
        <span className={`watch-dot${watching ? " on" : ""}`} />
        <span>{watching ? "Watching clipboard" : "Watcher off"}</span>
        <span className="status-count">{entries.length} entries</span>
      </div>

      {toast && <div className="toast">{toast}</div>}

      {update && (
        <div className="update-banner">
          <span className="update-text">
            {installing
              ? installing.phase === "installing"
                ? "Installing update…"
                : installing.percent != null
                  ? `Downloading update… ${installing.percent}%`
                  : "Downloading update…"
              : `Koopjo ${update.version} is available`}
          </span>
          {installing ? (
            <progress
              className="update-progress"
              max={100}
              value={installing.phase === "installing" ? 100 : (installing.percent ?? 0)}
            />
          ) : (
            <button className="update-download" onClick={installNow}>
              Install
            </button>
          )}
          {!installing && (
            <button className="update-dismiss" title="Dismiss" onClick={dismissUpdate}>
              ✕
            </button>
          )}
        </div>
      )}

      {appMenu && (
        <ContextMenu
          x={appMenu.x}
          y={appMenu.y}
          entries={appMenuEntries()}
          onClose={() => setAppMenu(null)}
        />
      )}
      {itemMenu && menuEntry && (
        <ContextMenu
          x={itemMenu.x}
          y={itemMenu.y}
          entries={itemMenuEntry(menuEntry)}
          onClose={() => setItemMenu(null)}
        />
      )}
      {showSettings && (
        <SettingsSheet
          onClose={() => setShowSettings(false)}
          update={update}
          installing={installing}
          checkingUpdate={checkingUpdate}
          checkResult={checkResult}
          onCheckUpdate={checkUpdateNow}
          onInstallUpdate={installNow}
        />
      )}
      {whatsNew && (
        <WhatsNewSheet
          version={whatsNew.version}
          previous={whatsNew.previous}
          notes={whatsNew.notes}
          onClose={dismissWhatsNew}
        />
      )}
      {showMacSetup && macSetup && (
        <MacSetupSheet setup={macSetup} onClose={() => setShowMacSetup(false)} />
      )}
      {editing && (
        <EditClipSheet
          key={editing.id}
          id={editing.id}
          initial={editing.content}
          onClose={() => setEditing(null)}
          onSaved={() => {
            refresh();
            flashToast("Changes saved");
          }}
        />
      )}
    </div>
  );
}
