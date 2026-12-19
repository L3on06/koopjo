// Modified from Cooper (https://github.com/TouchMyBar/cooper) by Koopjo contributors.
import { relaunch } from "@tauri-apps/plugin-process";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { api } from "./store";
import type { AppState } from "./types";

/** Local calendar date as YYYY-MM-DD, for the once-per-day gate. */
export function todayLocal(): string {
  const d = new Date();
  const m = `${d.getMonth() + 1}`.padStart(2, "0");
  const day = `${d.getDate()}`.padStart(2, "0");
  return `${d.getFullYear()}-${m}-${day}`;
}

/** Ask the configured update endpoint whether a newer release exists.
 *  Throws on network/endpoint errors; callers decide how to surface them. */
export async function checkForUpdate(): Promise<Update | null> {
  return check();
}

/** Once per calendar day (when enabled), check for an update and report it.
 *  The check date is recorded BEFORE the network call so an offline failure
 *  still counts and we never hammer the endpoint. */
export async function runUpdateCheck(
  state: AppState,
  onFound: (u: Update) => void,
): Promise<void> {
  if (!state.updateCheckEnabled) return;
  const today = todayLocal();
  if (state.lastUpdateCheck === today) return;
  try {
    await api.setUpdateLastCheck(today);
  } catch {
    /* ignore persistence failure */
  }
  try {
    const update = await checkForUpdate();
    if (update) onFound(update);
  } catch (e) {
    /* offline or endpoint not published yet: silent */
    console.warn("Update check failed", e);
  }
}

export interface InstallProgress {
  phase: "downloading" | "installing";
  /** 0–100 while downloading, when the server sent a content length. */
  percent?: number;
}

/** Download and install an update in place, then relaunch into the new build.
 *  Release notes are saved first so the new build can show a "What's new" sheet. */
export async function installUpdate(
  update: Update,
  onProgress: (p: InstallProgress) => void,
): Promise<void> {
  await api.setPendingUpdate(update.version, update.body ?? "");
  let total = 0;
  let downloaded = 0;
  onProgress({ phase: "downloading" });
  await update.downloadAndInstall((event) => {
    if (event.event === "Started") {
      total = event.data.contentLength ?? 0;
    } else if (event.event === "Progress") {
      downloaded += event.data.chunkLength;
      onProgress({
        phase: "downloading",
        percent: total > 0 ? Math.min(100, Math.round((downloaded / total) * 100)) : undefined,
      });
    } else if (event.event === "Finished") {
      onProgress({ phase: "installing" });
    }
  });
  onProgress({ phase: "installing" });
  await relaunch();
}
