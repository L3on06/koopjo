// Modified from Cooper (https://github.com/TouchMyBar/cooper) by Koopjo contributors.
import { useEffect, useRef, useState } from "react";
import type { Update } from "@tauri-apps/plugin-updater";
import { api } from "../store";
import { BUILTIN_CHOICES, preview, reloadSoundPrefs, resolveUrl } from "../sounds";
import type { InstallProgress } from "../update";
import type { AppState, MacSetup, SoundPrefs } from "../types";
import MacSetupSheet from "./MacSetupSheet";
import Sheet from "./Sheet";

const MAX_CUSTOM_BYTES = 1_500_000;
const MIN_ENTRIES = 50;
const MAX_ENTRIES = 2000;
const STEP = 50;

interface SettingsSheetProps {
  onClose: () => void;
  update: Update | null;
  installing: InstallProgress | null;
  checkingUpdate: boolean;
  checkResult: "up-to-date" | "error" | null;
  onCheckUpdate: () => void;
  onInstallUpdate: () => void;
}

export default function SettingsSheet({
  onClose,
  update,
  installing,
  checkingUpdate,
  checkResult,
  onCheckUpdate,
  onInstallUpdate,
}: SettingsSheetProps) {
  const [prefs, setPrefs] = useState<SoundPrefs | null>(null);
  const [state, setState] = useState<AppState | null>(null);
  const [note, setNote] = useState<string | null>(null);
  const [macSetup, setMacSetup] = useState<MacSetup | null>(null);
  const [showMacSetup, setShowMacSetup] = useState(false);
  const [maxDraft, setMaxDraft] = useState<string | null>(null);
  const fileInput = useRef<HTMLInputElement>(null);

  useEffect(() => {
    api.getSoundPrefs().then(setPrefs).catch(() => setPrefs(null));
    api.getState().then(setState).catch(() => {});
    api.macSetupState().then(setMacSetup).catch(() => {});
  }, []);

  const refreshSounds = async () => {
    setPrefs(await api.getSoundPrefs());
    reloadSoundPrefs();
  };

  const setChoice = async (choice: string) => {
    if (choice === "custom") {
      fileInput.current?.click();
      return;
    }
    await api.setSoundPref("capture", choice);
    await refreshSounds();
  };

  const onFile = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    e.target.value = "";
    if (!file) return;
    if (file.size > MAX_CUSTOM_BYTES) {
      setNote("That sound file is too large (max ~1.5 MB).");
      return;
    }
    const reader = new FileReader();
    reader.onload = async () => {
      await api.setSoundPref("capture", "custom", String(reader.result));
      setNote(null);
      await refreshSounds();
    };
    reader.onerror = () => setNote("Couldn't read that file.");
    reader.readAsDataURL(file);
  };

  const watching = state?.clipboardWatchEnabled ?? true;
  const updatesOn = state?.updateCheckEnabled !== false;
  const max = state?.clipboardMax ?? 500;

  const setMax = async (next: number) => {
    const clamped = Math.max(MIN_ENTRIES, Math.min(MAX_ENTRIES, next));
    await api.setClipboardMax(clamped);
    setState(await api.getState());
  };

  const commitMax = async (draft: string | null) => {
    if (draft === null) return;
    setMaxDraft(null);
    const next = Number(draft);
    if (!Number.isFinite(next)) return;
    await setMax(next);
  };

  if (showMacSetup && macSetup) {
    return <MacSetupSheet setup={macSetup} onClose={() => setShowMacSetup(false)} />;
  }

  return (
    <Sheet title="Settings" onClose={onClose}>
      {/* Clipboard */}
      <div className="settings-section-title">Clipboard</div>
      <div className="settings-card">
        <div className="settings-row">
          <label className="settings-label" htmlFor="watch-clipboard">
            Watch the clipboard
          </label>
          <span className="settings-value">
            <input
              id="watch-clipboard"
              type="checkbox"
              checked={watching}
              onChange={async (e) => {
                await api.setClipboardWatch(e.target.checked);
                setState(await api.getState());
              }}
            />
          </span>
        </div>
        <div className="settings-div" />
        <div className="settings-row">
          <label className="settings-label" htmlFor="keep-entries">
            Keep entries
          </label>
          <span className="settings-value">
            <input
              id="keep-entries"
              className="entries-input"
              type="number"
              min={MIN_ENTRIES}
              max={MAX_ENTRIES}
              step={STEP}
              value={maxDraft ?? String(max)}
              onChange={(e) => setMaxDraft(e.target.value)}
              onBlur={() => commitMax(maxDraft)}
              onKeyDown={(e) => {
                if (e.key === "Enter") e.currentTarget.blur();
              }}
            />
          </span>
        </div>
        <div className="settings-div" />
        <div className="settings-row">
          <label className="settings-label" htmlFor="retention">
            Auto-delete old copies
          </label>
          <span className="settings-value">
            <select
              id="retention"
              value={state?.clipboardRetention ?? "week"}
              onChange={async (e) => {
                await api.setClipboardRetention(e.target.value);
                setState(await api.getState());
              }}
            >
              <option value="never">Never</option>
              <option value="day">After 1 day</option>
              <option value="week">After 1 week (default)</option>
              <option value="month">After 1 month</option>
            </select>
          </span>
        </div>
      </div>
      <div className="settings-note">Saved copies are kept until you delete them.</div>

      {/* Sound */}
      <div className="settings-section-title">Sound</div>
      {!prefs && <div className="settings-note">Loading…</div>}
      {prefs && (
        <div className="settings-card">
          <div className="settings-row">
            <label className="settings-label" htmlFor="sound-choice">
              New copy
            </label>
            <span className="settings-value">
              {prefs.capture.choice === "custom" && (
                <button
                  className="settings-btn"
                  onClick={() => fileInput.current?.click()}
                  title="Choose a sound file"
                >
                  File…
                </button>
              )}
              <select
                id="sound-choice"
                value={prefs.capture.choice ?? "none"}
                onChange={(e) => setChoice(e.target.value)}
              >
                {BUILTIN_CHOICES.map((c) => (
                  <option key={c.id} value={c.id}>
                    {c.label}
                  </option>
                ))}
              </select>
              <button
                className="settings-btn settings-preview"
                title="Preview"
                onClick={() => preview(resolveUrl(prefs.capture), prefs.volume)}
              >
                ▶
              </button>
            </span>
          </div>
        </div>
      )}

      {/* History */}
      <div className="settings-section-title">History</div>
      <div className="settings-card">
        <div className="settings-row">
          <span className="settings-label">Export to Markdown</span>
          <span className="settings-value">
            <button
              className="settings-btn"
              onClick={async () => {
                const path = await api.exportClipboard();
                setNote(`Exported → ${path}`);
              }}
            >
              Export…
            </button>
          </span>
        </div>
        <div className="settings-div" />
        <div className="settings-row">
          <span className="settings-label">Clear history</span>
          <span className="settings-value">
            <button
              className="settings-btn"
              onClick={async () => {
                await api.clearClipboard();
                setState(await api.getState());
                setNote("History cleared.");
              }}
            >
              Clear…
            </button>
          </span>
        </div>
      </div>

      {/* Updates */}
      <div className="settings-section-title">Updates</div>
      <div className="settings-card">
        <div className="settings-row">
          <label className="settings-label" htmlFor="check-updates">
            Check for updates
          </label>
          <span className="settings-value">
            <input
              id="check-updates"
              type="checkbox"
              checked={updatesOn}
              onChange={async (e) => {
                await api.setUpdateCheckEnabled(e.target.checked);
                setState(await api.getState());
              }}
            />
          </span>
        </div>
        <div className="settings-div" />
        <div className="settings-row">
          <span className="settings-label">Check now</span>
          <span className="settings-value">
            <span className="settings-update-status">
              {checkingUpdate
                ? "Checking…"
                : update
                  ? `v${update.version} available`
                  : checkResult === "up-to-date"
                    ? "Up to date"
                    : checkResult === "error"
                      ? "Couldn't check"
                      : ""}
            </span>
            <button
              className="settings-btn"
              disabled={checkingUpdate || !!installing}
              onClick={() => onCheckUpdate()}
            >
              Check now
            </button>
          </span>
        </div>
        {update && (
          <>
            <div className="settings-div" />
            <div className="settings-row">
              <span className="settings-label">Install update</span>
              <span className="settings-value">
                {installing ? (
                  <span className="settings-update-status">
                    {installing.phase === "installing"
                      ? "Installing…"
                      : installing.percent != null
                        ? `${installing.percent}%`
                        : "Downloading…"}
                  </span>
                ) : (
                  <button className="settings-btn primary" onClick={onInstallUpdate}>
                    Install v{update.version}
                  </button>
                )}
              </span>
            </div>
          </>
        )}
      </div>

      {/* Keyboard */}
      <div className="settings-section-title">Keyboard</div>
      <div className="settings-card">
        <div className="settings-row">
          <span className="settings-label">Show Koopjo</span>
          <span className="settings-value">
            <span className="settings-path">Right Shift ×2</span>
          </span>
        </div>
        <div className="settings-div" />
        <div className="settings-row">
          <span className="settings-label">Copy the selection</span>
          <span className="settings-value">
            <span className="settings-path">Left Shift ×2</span>
          </span>
        </div>
        <div className="settings-div" />
        <div className="settings-row">
          <span className="settings-label">Search / copy / delete</span>
          <span className="settings-value">
            <span className="settings-path">/ · ↵ · Del</span>
          </span>
        </div>
        {macSetup?.applicable && (
          <>
            <div className="settings-div" />
            <div className="settings-row">
              <span className="settings-label">Double-shift setup</span>
              <span className="settings-value">
                <button className="settings-btn" onClick={() => setShowMacSetup(true)}>
                  {macSetup.tapRunning ? "Working" : "Set up…"}
                </button>
              </span>
            </div>
          </>
        )}
      </div>

      {/* About */}
      <div className="settings-section-title">About</div>
      <div className="settings-card">
        <div className="settings-row">
          <span className="settings-label">Version</span>
          <span className="settings-value">
            <span className="settings-path">{state?.appVersion ?? ""}</span>
          </span>
        </div>
        <div className="settings-div" />
        <div className="settings-row about-row">
          <p className="settings-about">
            Koopjo watches your clipboard and keeps a local history of everything you copy. Click
            an entry to put it back on the clipboard, or use its checkbox to select several copies
            and edit or delete them. The star saves a copy to the Saved tab; saved copies are kept
            until you delete them and are never auto-deleted. Unsaved copies older than your
            auto-delete setting are removed automatically. Everything stays on this Mac.
          </p>
        </div>
      </div>

      {/* Open Source Licenses */}
      <div className="settings-section-title">Open Source Licenses</div>
      <div className="settings-card">
        <div className="settings-row">
          <span className="settings-label">Original project</span>
          <span className="settings-value">
            <button
              className="settings-btn"
              title="Open the original Cooper repository"
              onClick={() => api.openUrl("https://github.com/TouchMyBar/cooper")}
            >
              Cooper on GitHub
            </button>
          </span>
        </div>
        <div className="settings-div" />
        <div className="settings-row">
          <span className="settings-label">License</span>
          <span className="settings-value">
            <button
              className="settings-btn"
              title="Open the Apache License 2.0"
              onClick={() => api.openUrl("https://www.apache.org/licenses/LICENSE-2.0")}
            >
              Apache 2.0
            </button>
          </span>
        </div>
        <div className="settings-div" />
        <div className="settings-row about-row">
          <p className="settings-about">
            Koopjo is a derivative work based on Cooper (TouchMyBar/cooper), licensed under the
            Apache License, Version 2.0. The LICENSE and NOTICE files included with Koopjo contain
            the full license and attribution details.
          </p>
        </div>
      </div>

      {note && <div className="settings-note">{note}</div>}

      <input
        ref={fileInput}
        type="file"
        accept="audio/*,.mp3,.wav,.ogg,.m4a,.flac,.aac"
        style={{ display: "none" }}
        onChange={onFile}
      />
    </Sheet>
  );
}
