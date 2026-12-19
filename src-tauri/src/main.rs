// Modified from Cooper (https://github.com/TouchMyBar/cooper) by Koopjo contributors.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod appmenu;
mod capture;
mod clipwatch;
mod commands;
mod db;
mod fullscreen;
mod glass;
#[cfg(target_os = "macos")]
mod mac_setup;
#[cfg(target_os = "macos")]
mod mac_tap;
mod panel;
mod tray;

use std::sync::Mutex;
use tauri::{Emitter, Manager};

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            panel::show(app);
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .menu(|handle| appmenu::build(handle))
        .on_menu_event(|app, event| match event.id().as_ref() {
            "settings" | "how-it-works" => {
                panel::show(app);
                let _ = app.emit("open-settings", ());
            }
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::image_data,
            commands::copy_text,
            commands::copy_image,
            commands::delete_clip,
            commands::delete_clips,
            commands::set_clip_saved,
            commands::update_clip,
            commands::clear_clipboard,
            commands::set_clipboard_watch,
            commands::set_clipboard_max,
            commands::set_clipboard_retention,
            commands::set_theme,
            commands::export_clipboard,
            commands::capture_now,
            commands::hide_panel,
            commands::minimize_panel,
            commands::quit_app,
            commands::toggle_panel_size,
            commands::toggle_fullscreen,
            commands::is_fullscreen,
            commands::open_url,
            commands::set_update_check_enabled,
            commands::set_update_last_check,
            commands::set_pending_update,
            commands::ack_update_seen,
            commands::get_sound_prefs,
            commands::set_sound_pref,
            commands::mac_setup_state,
            commands::mac_open_accessibility,
            commands::mac_remove_quarantine,
        ])
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let conn = db::init(&data_dir.join("koopjo.db"))?;
            // Apply the retention window on launch as well as on new copies.
            if let Some(age) = db::retention_max_age_ms(&conn) {
                if let Ok(stale) = db::prune_by_age(&conn, age) {
                    for p in stale {
                        let _ = std::fs::remove_file(p);
                    }
                }
            }
            let glass_on = db::get_setting(&conn, "theme").as_deref() == Some("glass");
            let watch = db::clipboard_watch_enabled(&conn);
            app.manage(db::Db(Mutex::new(conn)));

            // A regular (Dock) app, not an accessory one: closing the panel
            // leaves Koopjo in the Dock, the way other Mac apps behave.
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Regular);

            tray::create(app.handle())?;
            capture::register_fallback_shortcuts(app.handle());
            // rdev everywhere except macOS, which uses its own CGEventTap.
            #[cfg(not(target_os = "macos"))]
            capture::start_double_shift_listener(app.handle().clone());
            #[cfg(target_os = "macos")]
            mac_tap::start(app.handle().clone());

            // Record everything the user copies, for as long as the app runs.
            clipwatch::set_enabled(watch);
            clipwatch::start(app.handle().clone());

            if let Some(win) = app.get_webview_window("main") {
                panel::position(&win);
                if glass_on {
                    glass::apply(&win, true);
                }
            }
            Ok(())
        })
        .on_window_event(|window, event| match event {
            // Closing the panel hides it; the app lives in the tray.
            tauri::WindowEvent::CloseRequested { api, .. } => {
                if window.label() == "main" {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
            _ => {}
        })
        .build(tauri::generate_context!())
        .expect("error while building Koopjo")
        .run(|_app, _event| {
            // Clicking the Dock icon brings the panel back.
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = _event {
                panel::show(_app);
            }
        });
}
