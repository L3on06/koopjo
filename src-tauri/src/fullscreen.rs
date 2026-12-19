use tauri::{AppHandle, WebviewWindow};

/// Put the panel into full screen.
///
/// On macOS this is the real thing: the window gets its own desktop (a Space),
/// exactly like any other app's green button. Two details make that work:
/// the window has to ask for it (`NSWindowCollectionBehaviorFullScreenPrimary`,
/// without which `toggleFullScreen:` silently does nothing), and the call has
/// to happen on the main thread. If the system refuses, we fall back to
/// Tauri's borderless full screen, which at least fills the display.
pub fn enter(app: &AppHandle, win: &WebviewWindow) {
    #[cfg(target_os = "macos")]
    {
        if native_toggle(app, win) {
            return;
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = app;
    let _ = win.set_fullscreen(true);
}

/// Leave full screen and go back to the compact panel.
pub fn leave(app: &AppHandle, win: &WebviewWindow) {
    #[cfg(target_os = "macos")]
    {
        if native_toggle(app, win) {
            return;
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = app;
    let _ = win.set_fullscreen(false);
    let _ = win.set_size(tauri::LogicalSize::new(380.0, 600.0));
    crate::panel::position(win);
}

/// Toggle the native macOS full screen. Returns false when the call could not
/// be made, so the caller can fall back.
#[cfg(target_os = "macos")]
fn native_toggle(app: &AppHandle, win: &WebviewWindow) -> bool {
    use objc2_app_kit::{NSWindow, NSWindowCollectionBehavior};
    use std::time::Duration;

    let Ok(ptr) = win.ns_window() else {
        return false;
    };
    if ptr.is_null() {
        return false;
    }
    // The pointer is only valid on the main thread, so it travels as a number.
    let raw = ptr as usize;
    let (tx, rx) = std::sync::mpsc::channel();
    let sent = app
        .run_on_main_thread(move || {
            // macOS raises an Objective-C exception if the window cannot go
            // full screen, so the call is wrapped: an exception must not take
            // the whole app down, it just means we fall back.
            let outcome = objc2::exception::catch(move || {
                // SAFETY: `raw` is the app's own NSWindow, alive for the
                // lifetime of the process, and we are on the main thread.
                let ns = unsafe { &*(raw as *const NSWindow) };
                let mut behavior = ns.collectionBehavior();
                behavior.insert(NSWindowCollectionBehavior::FullScreenPrimary);
                ns.setCollectionBehavior(behavior);
                ns.toggleFullScreen(None);
            });
            let _ = tx.send(outcome.is_ok());
        })
        .is_ok();
    if !sent {
        return false;
    }
    // The transition is animated; we only need to know the call went through.
    matches!(rx.recv_timeout(Duration::from_secs(2)), Ok(true))
}

#[cfg(not(target_os = "macos"))]
fn native_toggle(_app: &AppHandle, _win: &WebviewWindow) -> bool {
    false
}
