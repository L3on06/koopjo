// Modified from Cooper (https://github.com/TouchMyBar/cooper) by Koopjo contributors.
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_autostart::ManagerExt;

use crate::panel;

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "Show / Hide Koopjo", true, None::<&str>)?;
    let clear = MenuItem::with_id(app, "clear", "Clear clipboard history", true, None::<&str>)?;
    let autostart_on = app.autolaunch().is_enabled().unwrap_or(false);
    let autostart =
        CheckMenuItem::with_id(app, "autostart", "Start at login", true, autostart_on, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Koopjo", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[
            &show,
            &clear,
            &PredefinedMenuItem::separator(app)?,
            &autostart,
            &PredefinedMenuItem::separator(app)?,
            &quit,
        ],
    )?;

    let autostart_item = autostart.clone();
    TrayIconBuilder::with_id("koopjo-tray")
        .icon(
            app.default_window_icon()
                .expect("app icon missing")
                .clone(),
        )
        .tooltip("Koopjo — clipboard history")
        .menu(&menu)
        // Any click on the menu bar icon opens the dropdown, so everything is
        // reachable from there: show/hide, clear, autostart, quit.
        .show_menu_on_left_click(true)
        .on_menu_event(move |app, event| match event.id().as_ref() {
            "show" => panel::toggle(app),
            "clear" => {
                if let Some(db) = app.try_state::<crate::db::Db>() {
                    if let Ok(conn) = db.0.lock() {
                        if let Ok(files) = crate::db::clear_clipboard(&conn) {
                            for f in files {
                                let _ = std::fs::remove_file(f);
                            }
                        }
                    }
                    let _ = app.emit("refresh", ());
                }
            }
            "autostart" => {
                let enabled = app.autolaunch().is_enabled().unwrap_or(false);
                let result = if enabled {
                    app.autolaunch().disable()
                } else {
                    app.autolaunch().enable()
                };
                if let Err(e) = result {
                    eprintln!("koopjo: autostart toggle failed: {e}");
                }
                let _ = autostart_item.set_checked(app.autolaunch().is_enabled().unwrap_or(false));
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .build(app)?;
    Ok(())
}
