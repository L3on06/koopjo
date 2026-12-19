// Modified from Cooper (https://github.com/TouchMyBar/cooper) by Koopjo contributors.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useState } from "react";
import type { AppState, MacSetup, SoundPrefs } from "./types";

export const api = {
  getState: () => invoke<AppState>("get_state"),
  macSetupState: () => invoke<MacSetup>("mac_setup_state"),
  macOpenAccessibility: () => invoke("mac_open_accessibility"),
  macRemoveQuarantine: (path: string) => invoke("mac_remove_quarantine", { path }),
  copyText: (text: string) => invoke("copy_text", { text }),
  copyImage: (path: string) => invoke("copy_image", { path }),
  deleteClip: (id: number) => invoke("delete_clip", { id }),
  deleteClips: (ids: number[]) => invoke("delete_clips", { ids }),
  setClipSaved: (id: number, saved: boolean) => invoke("set_clip_saved", { id, saved }),
  updateClip: (id: number, content: string) => invoke("update_clip", { id, content }),
  clearClipboard: () => invoke("clear_clipboard"),
  setClipboardWatch: (enabled: boolean) => invoke("set_clipboard_watch", { enabled }),
  setClipboardMax: (max: number) => invoke("set_clipboard_max", { max }),
  setClipboardRetention: (retention: string) =>
    invoke("set_clipboard_retention", { retention }),
  setTheme: (theme: string) => invoke("set_theme", { theme }),
  exportClipboard: () => invoke<string>("export_clipboard"),
  captureNow: () => invoke("capture_now"),
  hidePanel: () => invoke("hide_panel"),
  minimizePanel: () => invoke("minimize_panel"),
  quitApp: () => invoke("quit_app"),
  togglePanelSize: () => invoke("toggle_panel_size"),
  toggleFullscreen: () => invoke<boolean>("toggle_fullscreen"),
  isFullscreen: () => invoke<boolean>("is_fullscreen"),
  openUrl: (url: string) => invoke("open_url", { url }),
  setUpdateCheckEnabled: (enabled: boolean) =>
    invoke("set_update_check_enabled", { enabled }),
  setUpdateLastCheck: (date: string) => invoke("set_update_last_check", { date }),
  setPendingUpdate: (version: string, notes: string) =>
    invoke("set_pending_update", { version, notes }),
  ackUpdateSeen: (version: string) => invoke("ack_update_seen", { version }),
  imageData: (path: string) => invoke<string>("image_data", { path }),
  getSoundPrefs: () => invoke<SoundPrefs>("get_sound_prefs"),
  setSoundPref: (event: string, choice: string, custom?: string) =>
    invoke("set_sound_pref", { event, choice, custom: custom ?? null }),
};

// Image entries store a stable file path; the data URL for a given path never
// changes, so cache it to avoid re-reading the file on every state refresh.
const imageCache = new Map<string, Promise<string>>();
export function imageDataCached(path: string): Promise<string> {
  let p = imageCache.get(path);
  if (!p) {
    p = api.imageData(path).catch((e) => {
      imageCache.delete(path); // let a later render retry
      throw e;
    });
    imageCache.set(path, p);
  }
  return p;
}

export function applyTheme(theme: string) {
  const dark = window.matchMedia("(prefers-color-scheme: dark)").matches;
  const root = document.documentElement;
  // "glass" follows the system light/dark preference for text colors and adds
  // a translucent backdrop (native acrylic/vibrancy where the OS provides it).
  root.dataset.theme =
    theme === "light" || theme === "dark" ? theme : dark ? "dark" : "light";
  if (theme === "glass") root.dataset.glass = "1";
  else delete root.dataset.glass;
}

export function useAppState() {
  const [state, setState] = useState<AppState | null>(null);

  const refresh = useCallback(() => {
    api.getState().then(setState).catch(console.error);
  }, []);

  useEffect(() => {
    refresh();
    let unlisten: (() => void) | undefined;
    listen("refresh", refresh).then((f) => (unlisten = f));
    return () => unlisten?.();
  }, [refresh]);

  useEffect(() => {
    if (!state) return;
    applyTheme(state.theme);
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    const onChange = () => applyTheme(state.theme);
    mq.addEventListener("change", onChange);
    return () => mq.removeEventListener("change", onChange);
  }, [state?.theme]);

  return { state, refresh };
}

// Poll the macOS setup state so the guide reacts the instant the user ticks the
// Accessibility box — macOS grants that live, with no relaunch. Polls slowly
// once everything works, which also catches a permission being revoked later.
export function useMacSetup() {
  const [setup, setSetup] = useState<MacSetup | null>(null);
  const healthy = !setup || !setup.applicable || setup.tapRunning;

  useEffect(() => {
    let alive = true;
    const tick = () =>
      api
        .macSetupState()
        .then((s) => alive && setSetup(s))
        .catch(() => {});
    tick();
    const id = setInterval(tick, healthy ? 15000 : 2000);
    return () => {
      alive = false;
      clearInterval(id);
    };
  }, [healthy]);

  return setup;
}
