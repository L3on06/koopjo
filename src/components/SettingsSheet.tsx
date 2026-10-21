import { useEffect, useRef, useState } from "react";
import { api } from "../store";
import { BUILTIN_CHOICES, preview, reloadSoundPrefs, resolveUrl } from "../sounds";
import type { AppState, MacSetup, SoundPrefs } from "../types";
import ContextMenu from "./ContextMenu";
import MacSetupSheet from "./MacSetupSheet";

const MAX_CUSTOM_BYTES = 1_500_000;
const MIN_ENTRIES = 50;
const MAX_ENTRIES = 2000;
const STEP = 50;

export default function SettingsSheet({ onClose }: { onClose: () => void }) {
  const [prefs, setPrefs] = useState<SoundPrefs | null>(null);
  const [state, setState] = useState<AppState | null>(null);
  const [note, setNote] = useState<string | null>(null);
  const [popup, setPopup] = useState<{ x: number; y: number } | null>(null);
  const [macSetup, setMacSetup] = useState<MacSetup | null>(null);
  const [showMacSetup, setShowMacSetup] = useState(false);
  const fileInput = useRef<HTMLInputElement>(null);

  useEffect(() => {
    api.getSoundPrefs().then(setPrefs).catch(() => setPrefs(null));
    api.getState().then(setState).catch(() => {});
    api.macSetupState().then(setMacSetup).catch(() => {});
  }, []);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        onClose();
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [onClose]);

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
  const max = state?.clipboardMax ?? 500;

  const setMax = async (next: number) => {
    const clamped = Math.max(MIN_ENTRIES, Math.min(MAX_ENTRIES, next));
    await api.setClipboardMax(clamped);
    setState(await api.getState());
  };

  if (showMacSetup && macSetup) {
    return <MacSetupSheet setup={macSetup} onClose={() => setShowMacSetup(false)} />;
  }

  return (
    <div className="overlay" onMouseDown={onClose}>
      <div className="sheet" onMouseDown={(e) => e.stopPropagation()}>
        <div className="sheet-title">Settings</div>

        {/* Clipboard */}
        <div className="settings-section-title">Clipboard</div>
        <div className="settings-card">
          <div className="settings-row">
            <span className="settings-label">Watch the clipboard</span>
            <span className="settings-value">
              <button
                className="settings-btn"
                onClick={async () => {
                  await api.setClipboardWatch(!watching);
                  setState(await api.getState());
                }}
              >
                {watching ? "On" : "Off"}
              </button>
            </span>
          </div>
          <div className="settings-div" />
          <div className="settings-row">
            <span className="settings-label">Keep entries</span>
            <span className="settings-value">
              <button className="settings-btn" onClick={() => setMax(max - STEP)}>
                −
              </button>
              <span className="settings-path">{max}</span>
              <button className="settings-btn" onClick={() => setMax(max + STEP)}>
                +
              </button>
            </span>
          </div>
        </div>

        {/* Sound */}
        <div className="settings-section-title">Sound</div>
        {!prefs && <div className="settings-note">Loading…</div>}
        {prefs && (
          <div className="settings-card">
            <div className="settings-row">
              <span className="settings-label">New copy</span>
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
                <button
                  className="settings-btn settings-preview"
                  title="Preview"
                  onClick={() => preview(resolveUrl(prefs.capture), prefs.volume)}
                >
                  ▶
                </button>
                <button
                  className="popup-btn"
                  onMouseDown={(e) => e.stopPropagation()}
                  onClick={(e) => {
                    if (popup) {
                      setPopup(null);
                      return;
                    }
                    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
                    setPopup({ x: r.right - 150, y: r.bottom + 4 });
                  }}
                >
                  {BUILTIN_CHOICES.find((c) => c.id === (prefs.capture.choice ?? "none"))?.label ??
                    "None"}
                  <svg className="popup-chev" viewBox="0 0 10 6" width="9" height="6" aria-hidden>
                    <path
                      d="M1 1 L5 5 L9 1"
                      fill="none"
                      stroke="currentColor"
                      strokeWidth="1.5"
                      strokeLinecap="round"
                      strokeLinejoin="round"
                    />
                  </svg>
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
            <span className="settings-label">Check for updates</span>
            <span className="settings-value">
              <button
                className="settings-btn"
                onClick={async () => {
                  await api.setUpdateCheckEnabled(!(state?.updateCheckEnabled ?? true));
                  setState(await api.getState());
                }}
              >
                {state?.updateCheckEnabled === false ? "Off" : "On"}
              </button>
            </span>
          </div>
        </div>

        {/* Keyboard */}
        <div className="settings-section-title">Keyboard</div>
        <div className="settings-card">
          <div className="settings-row">
            <span className="settings-label">Show Cooper</span>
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

        {note && <div className="settings-note">{note}</div>}

        <input
          ref={fileInput}
          type="file"
          accept="audio/*,.mp3,.wav,.ogg,.m4a,.flac,.aac"
          style={{ display: "none" }}
          onChange={onFile}
        />
        {popup && (
          <ContextMenu
            x={popup.x}
            y={popup.y}
            entries={BUILTIN_CHOICES.map((c) => ({
              label: c.label,
              onClick: () => setChoice(c.id),
            }))}
            onClose={() => setPopup(null)}
          />
        )}
      </div>
    </div>
  );
}
