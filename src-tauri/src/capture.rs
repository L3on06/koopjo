// Modified from Cooper (https://github.com/TouchMyBar/cooper) by Koopjo contributors.
use std::time::Duration;
#[cfg(not(target_os = "macos"))]
use std::time::Instant;
use tauri::AppHandle;

use crate::panel;

/// Shared by both listeners: the rdev one below and the macOS tap in `mac_tap`.
pub(crate) const TAP_WINDOW: Duration = Duration::from_millis(400);
pub(crate) const HOLD_LIMIT: Duration = Duration::from_millis(500);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Side {
    Left,
    Right,
}

/// Global low-level keyboard listener: Left Shift x2 copies the current
/// selection, Right Shift x2 toggles the panel. Runs on its own thread; if the
/// OS denies the hook (e.g. Wayland), the fallback shortcuts still work.
/// Disabled on macOS, where rdev's event tap crashes inside HIToolbox.
#[cfg(not(target_os = "macos"))]
pub fn start_double_shift_listener(app: AppHandle) {
    std::thread::spawn(move || {
        let mut pressed: Option<(Side, Instant)> = None;
        let mut dirty = false; // a non-shift key was pressed while shift was held
        let mut last_tap: Option<(Side, Instant)> = None;

        let result = rdev::listen(move |event| {
            use rdev::{EventType, Key};
            match event.event_type {
                EventType::KeyPress(Key::ShiftLeft) => {
                    if pressed.is_none() {
                        pressed = Some((Side::Left, Instant::now()));
                        dirty = false;
                    }
                }
                EventType::KeyPress(Key::ShiftRight) => {
                    if pressed.is_none() {
                        pressed = Some((Side::Right, Instant::now()));
                        dirty = false;
                    }
                }
                EventType::KeyPress(_) => {
                    dirty = true;
                    last_tap = None;
                }
                EventType::KeyRelease(Key::ShiftLeft) | EventType::KeyRelease(Key::ShiftRight) => {
                    let side = if matches!(event.event_type, EventType::KeyRelease(Key::ShiftLeft)) {
                        Side::Left
                    } else {
                        Side::Right
                    };
                    let tap_ok = matches!(
                        pressed,
                        Some((s, t)) if s == side && !dirty && t.elapsed() < HOLD_LIMIT
                    );
                    pressed = None;
                    if !tap_ok {
                        last_tap = None;
                        return;
                    }
                    if let Some((s, t)) = last_tap {
                        if s == side && t.elapsed() < TAP_WINDOW {
                            last_tap = None;
                            match side {
                                Side::Left => capture_selection(&app),
                                Side::Right => panel::toggle(&app),
                            }
                            return;
                        }
                    }
                    last_tap = Some((side, Instant::now()));
                }
                _ => {}
            }
        });
        if let Err(e) = result {
            eprintln!("koopjo: global keyboard listener unavailable ({e:?}); double-shift shortcuts disabled, fallback hotkeys still active");
        }
    });
}

/// Standard hotkeys for environments where the raw keyboard hook is
/// unavailable (Wayland, denied permissions) or if the user prefers them.
pub fn register_fallback_shortcuts(app: &AppHandle) {
    use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

    let gs = app.global_shortcut();
    if let Err(e) = gs.on_shortcut("CmdOrCtrl+Shift+Space", |app, _shortcut, event| {
        if event.state() == ShortcutState::Pressed {
            panel::toggle(app);
        }
    }) {
        eprintln!("koopjo: could not register CmdOrCtrl+Shift+Space: {e}");
    }
    if let Err(e) = gs.on_shortcut("CmdOrCtrl+Shift+C", |app, _shortcut, event| {
        if event.state() == ShortcutState::Pressed {
            capture_selection(app);
        }
    }) {
        eprintln!("koopjo: could not register CmdOrCtrl+Shift+C: {e}");
    }
}

/// Copy whatever the foreground app has selected.
///
/// There is nothing to parse here: the copy lands on the system clipboard, and
/// the watcher in `clipwatch` records it like any other copy. When nothing is
/// selected the clipboard does not change, so nothing is recorded.
pub fn capture_selection(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        if let Err(e) = send_copy(&app) {
            eprintln!("koopjo: copy failed: {e}");
        }
    });
}

/// Press the platform copy chord.
///
/// On macOS this must happen on the main thread. enigo builds a keyboard-layout
/// mapping through HIToolbox's Text Services APIs, which assert they are on the
/// main dispatch queue and abort the whole process with SIGILL when they aren't
/// — the same main-thread rule that makes rdev unusable here. The chord is
/// sent from a worker thread, so hop across and wait for the result.
fn send_copy(app: &AppHandle) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        // Let the user's shift release settle before injecting the chord.
        std::thread::sleep(Duration::from_millis(60));
        let (tx, rx) = std::sync::mpsc::channel();
        app.run_on_main_thread(move || {
            let _ = tx.send(press_copy_chord());
        })
        .map_err(|e| e.to_string())?;
        rx.recv_timeout(Duration::from_secs(3))
            .map_err(|_| "timed out sending the copy chord".to_string())?
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = app;
        press_copy_chord()
    }
}

fn press_copy_chord() -> Result<(), String> {
    use enigo::{Direction, Enigo, Key, Keyboard, Settings};
    let mut enigo = Enigo::new(&Settings::default()).map_err(|e| e.to_string())?;
    #[cfg(target_os = "macos")]
    let modifier = Key::Meta;
    #[cfg(not(target_os = "macos"))]
    let modifier = Key::Control;
    enigo.key(modifier, Direction::Press).map_err(|e| e.to_string())?;
    enigo
        .key(Key::Unicode('c'), Direction::Click)
        .map_err(|e| e.to_string())?;
    enigo
        .key(modifier, Direction::Release)
        .map_err(|e| e.to_string())?;
    Ok(())
}
