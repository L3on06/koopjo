export interface ClipEntry {
  id: number;
  /** The copied text, or — for images — the absolute file path. */
  content: string;
  /** "text" or "image". */
  kind: string;
  createdAt: number;
  /** Saved entries appear in the Saved tab and are exempt from auto-cleanup. */
  saved: boolean;
}

export interface SoundPref {
  choice: string;
  custom: string | null;
}

export interface SoundPrefs {
  capture: SoundPref;
  volume: number;
}

export interface UpdateInfo {
  tag: string;
  url: string;
}

export interface AppState {
  /** The clipboard history, newest first. */
  clipboard: ClipEntry[];
  theme: string;
  appVersion: string;
  updateCheckEnabled: boolean;
  lastUpdateCheck: string;
  /** Whether the passive watcher records new copies. */
  clipboardWatchEnabled: boolean;
  /** How many entries the history keeps before the oldest are pruned. */
  clipboardMax: number;
  /** Auto-delete age for unsaved entries: "never", "day", "week" or "month". */
  clipboardRetention: string;
}

export interface MacSetup {
  applicable: boolean;
  tapRunning: boolean;
  trusted: boolean;
  translocated: boolean;
  realPath: string;
  onReadOnlyVolume: boolean;
  willTranslocate: boolean;
}
