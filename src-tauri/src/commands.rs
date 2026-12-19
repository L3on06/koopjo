// Modified from Cooper (https://github.com/TouchMyBar/cooper) by Koopjo contributors.
use tauri::{AppHandle, Emitter, Manager, State};

use crate::{clipwatch, db, fullscreen, glass, panel};

type CmdResult<T> = Result<T, String>;

fn err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

fn refresh(app: &AppHandle) {
    let _ = app.emit("refresh", ());
}

#[tauri::command]
pub fn get_state(db: State<db::Db>) -> CmdResult<db::AppState> {
    let conn = db.0.lock().map_err(err)?;
    db::get_state(&conn).map_err(err)
}

/// Return a data: URL for an image entry so the webview can display it without
/// needing filesystem/asset-protocol scope.
#[tauri::command]
pub fn image_data(path: String) -> CmdResult<String> {
    use base64::Engine;
    let bytes = std::fs::read(&path).map_err(err)?;
    let mime = match path.rsplit('.').next().unwrap_or("").to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        _ => "image/png",
    };
    let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
    Ok(format!("data:{mime};base64,{b64}"))
}

/// Put text back on the system clipboard (used to copy a history entry out).
/// The watcher is told about this write so it is not recorded again.
#[tauri::command]
pub fn copy_text(text: String) -> CmdResult<()> {
    let mut clip = arboard::Clipboard::new().map_err(err)?;
    clipwatch::begin_own_write();
    let res = clip.set_text(text.clone());
    clipwatch::note_own_write(Some(&text));
    res.map_err(err)
}

/// Put an image back on the system clipboard, as a real image.
#[tauri::command]
pub fn copy_image(path: String) -> CmdResult<()> {
    let img = image::open(&path)
        .map_err(|_| "This image format can't be copied to the clipboard".to_string())?
        .to_rgba8();
    let (w, h) = img.dimensions();
    let data = arboard::ImageData {
        width: w as usize,
        height: h as usize,
        bytes: std::borrow::Cow::Owned(img.into_raw()),
    };
    clipwatch::begin_own_write();
    let res = arboard::Clipboard::new()
        .map_err(err)?
        .set_image(data);
    clipwatch::note_own_write(None);
    res.map_err(err)
}

/// Remove one entry from the history (and its image file, if it had one).
#[tauri::command]
pub fn delete_clip(app: AppHandle, db: State<db::Db>, id: i64) -> CmdResult<()> {
    let path = {
        let conn = db.0.lock().map_err(err)?;
        db::delete_clip(&conn, id).map_err(err)?
    };
    if let Some(p) = path {
        let _ = std::fs::remove_file(p);
    }
    refresh(&app);
    Ok(())
}

/// Remove several entries at once (and their image files).
#[tauri::command]
pub fn delete_clips(app: AppHandle, db: State<db::Db>, ids: Vec<i64>) -> CmdResult<()> {
    let files = {
        let conn = db.0.lock().map_err(err)?;
        db::delete_clips(&conn, &ids).map_err(err)?
    };
    for p in files {
        let _ = std::fs::remove_file(p);
    }
    refresh(&app);
    Ok(())
}

/// Save or unsave an entry so it stays in the Saved tab and out of cleanup.
#[tauri::command]
pub fn set_clip_saved(app: AppHandle, db: State<db::Db>, id: i64, saved: bool) -> CmdResult<()> {
    {
        let conn = db.0.lock().map_err(err)?;
        db::set_clip_saved(&conn, id, saved).map_err(err)?;
    }
    refresh(&app);
    Ok(())
}

/// Edit the text of a text entry.
#[tauri::command]
pub fn update_clip(app: AppHandle, db: State<db::Db>, id: i64, content: String) -> CmdResult<()> {
    if content.trim().is_empty() {
        return Err("A copy can't be empty".into());
    }
    let updated = {
        let conn = db.0.lock().map_err(err)?;
        db::update_clip_text(&conn, id, &content).map_err(err)?
    };
    if !updated {
        return Err("Only text copies can be edited".into());
    }
    refresh(&app);
    Ok(())
}

/// Empty the history.
#[tauri::command]
pub fn clear_clipboard(app: AppHandle, db: State<db::Db>) -> CmdResult<()> {
    let files = {
        let conn = db.0.lock().map_err(err)?;
        db::clear_clipboard(&conn).map_err(err)?
    };
    for f in files {
        let _ = std::fs::remove_file(f);
    }
    refresh(&app);
    Ok(())
}

/// Turn the passive clipboard watcher on or off.
#[tauri::command]
pub fn set_clipboard_watch(app: AppHandle, db: State<db::Db>, enabled: bool) -> CmdResult<()> {
    {
        let conn = db.0.lock().map_err(err)?;
        db::set_setting(
            &conn,
            "clipboard_watch_enabled",
            if enabled { "1" } else { "0" },
        )
        .map_err(err)?;
    }
    clipwatch::set_enabled(enabled);
    refresh(&app);
    Ok(())
}

/// How many history entries to keep before the oldest are pruned.
#[tauri::command]
pub fn set_clipboard_max(app: AppHandle, db: State<db::Db>, max: i64) -> CmdResult<()> {
    let max = max.clamp(10, 5000);
    let stale = {
        let conn = db.0.lock().map_err(err)?;
        db::set_setting(&conn, "clipboard_max", &max.to_string()).map_err(err)?;
        db::prune_clipboard(&conn, max).map_err(err)?
    };
    for p in stale {
        let _ = std::fs::remove_file(p);
    }
    refresh(&app);
    Ok(())
}

/// How old unsaved entries may get before auto-cleanup removes them.
#[tauri::command]
pub fn set_clipboard_retention(
    app: AppHandle,
    db: State<db::Db>,
    retention: String,
) -> CmdResult<()> {
    if !matches!(retention.as_str(), "never" | "day" | "week" | "month") {
        return Err("unknown retention".into());
    }
    let stale = {
        let conn = db.0.lock().map_err(err)?;
        db::set_setting(&conn, "clipboard_retention", &retention).map_err(err)?;
        match db::retention_max_age_ms(&conn) {
            Some(age) => db::prune_by_age(&conn, age).map_err(err)?,
            None => Vec::new(),
        }
    };
    for p in stale {
        let _ = std::fs::remove_file(p);
    }
    refresh(&app);
    Ok(())
}

#[tauri::command]
pub fn set_theme(app: AppHandle, db: State<db::Db>, theme: String) -> CmdResult<()> {
    {
        let conn = db.0.lock().map_err(err)?;
        db::set_setting(&conn, "theme", &theme).map_err(err)?;
    }
    glass::apply_all(&app, theme == "glass");
    Ok(())
}

/// Write the history to a Markdown file in Documents and return its path.
#[tauri::command]
pub fn export_clipboard(app: AppHandle, db: State<db::Db>) -> CmdResult<String> {
    use tauri::path::BaseDirectory;
    let entries = {
        let conn = db.0.lock().map_err(err)?;
        db::list_clipboard(&conn).map_err(err)?
    };
    let mut md = String::from("# Koopjo clipboard history\n\n");
    for e in &entries {
        if e.kind == "image" {
            let name = e.content.replace('\\', "/");
            let name = name.rsplit('/').next().unwrap_or(&name);
            md.push_str(&format!("- ![image](images/{name})\n"));
        } else {
            md.push_str(&format!("- {}\n", e.content.replace('\n', "\n  ")));
        }
    }
    let dir = app.path().resolve("", BaseDirectory::Document).map_err(err)?;
    let path = dir.join("koopjo-clipboard.md");
    std::fs::write(&path, md).map_err(err)?;
    Ok(path.to_string_lossy().into_owned())
}

#[tauri::command]
pub fn capture_now(app: AppHandle) {
    crate::capture::capture_selection(&app);
}

#[tauri::command]
pub fn hide_panel(app: AppHandle) {
    panel::hide(&app);
}

/// Quit Koopjo (the red traffic-light button).
#[tauri::command]
pub fn quit_app(app: AppHandle) {
    app.exit(0);
}

/// Minimise the window (the yellow button). On macOS this is the real
/// `miniaturize:` — the window goes to the Dock, the app keeps running.
#[tauri::command]
pub fn minimize_panel(app: AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.minimize();
    }
}

/// Grow the panel to a roomier size, or shrink it back (the yellow button).
#[tauri::command]
pub fn toggle_panel_size(app: AppHandle) {
    panel::toggle_size(&app);
}

/// Enter or leave full screen (the green button). On macOS the window gets
/// its own desktop, like any other app.
#[tauri::command]
pub fn toggle_fullscreen(app: AppHandle) -> CmdResult<bool> {
    let win = app.get_webview_window("main").ok_or("no window")?;
    let next = !win.is_fullscreen().unwrap_or(false);
    if next {
        fullscreen::enter(&app, &win);
    } else {
        fullscreen::leave(&app, &win);
    }
    Ok(next)
}

/// Whether the window is currently full screen.
#[tauri::command]
pub fn is_fullscreen(app: AppHandle) -> CmdResult<bool> {
    let win = app.get_webview_window("main").ok_or("no window")?;
    Ok(win.is_fullscreen().unwrap_or(false))
}

/// Whether `url` is a plain https URL safe to hand to an OS opener as argv.
/// Requires the https scheme, bounded length, and only ordinary URL characters —
/// no whitespace, control chars, quotes, or shell metacharacters (`< > | ^ \``,
/// backslash, quotes) that could break out of a command line or argv. The https
/// prefix also rules out a leading `-` being read as a flag by the opener.
fn is_safe_url(url: &str) -> bool {
    url.starts_with("https://")
        && url.len() <= 2048
        && url
            .chars()
            .all(|c| c.is_ascii_graphic() && !matches!(c, '"' | '\'' | '`' | '<' | '>' | '|' | '^' | '\\'))
}

/// Open an https URL in the user's default browser. Never routes through a shell
/// (`cmd.exe`), so URL characters are never re-interpreted as shell syntax.
#[tauri::command]
pub fn open_url(url: String) -> CmdResult<()> {
    if !is_safe_url(&url) {
        return Err("refused unsafe url".into());
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // rundll32 is not a shell; the URL is passed as a single argv to the
        // system protocol handler via CreateProcess (no metacharacter parsing).
        std::process::Command::new("rundll32.exe")
            .arg("url.dll,FileProtocolHandler")
            .arg(&url)
            .creation_flags(0x08000000) // CREATE_NO_WINDOW — no console flash
            .spawn()
            .map_err(err)?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg("--")
            .arg(&url)
            .spawn()
            .map_err(err)?;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open")
            .arg(&url)
            .spawn()
            .map_err(err)?;
    }
    Ok(())
}

#[tauri::command]
pub fn set_update_check_enabled(app: AppHandle, db: State<db::Db>, enabled: bool) -> CmdResult<()> {
    {
        let conn = db.0.lock().map_err(err)?;
        db::set_setting(&conn, "update_check_enabled", if enabled { "1" } else { "0" })
            .map_err(err)?;
    }
    refresh(&app);
    Ok(())
}

#[tauri::command]
pub fn set_update_last_check(db: State<db::Db>, date: String) -> CmdResult<()> {
    let conn = db.0.lock().map_err(err)?;
    db::set_setting(&conn, "update_last_check", date.trim()).map_err(err)
}

/// Remember the release notes of an update that is about to be installed, so
/// the new build can show a "What's new" sheet on first launch.
#[tauri::command]
pub fn set_pending_update(db: State<db::Db>, version: String, notes: String) -> CmdResult<()> {
    let conn = db.0.lock().map_err(err)?;
    db::set_setting(&conn, "pending_update_version", version.trim()).map_err(err)?;
    db::set_setting(&conn, "pending_update_notes", &notes).map_err(err)
}

/// Mark the running version as seen and clear the pending-update notes.
#[tauri::command]
pub fn ack_update_seen(app: AppHandle, db: State<db::Db>, version: String) -> CmdResult<()> {
    {
        let conn = db.0.lock().map_err(err)?;
        db::set_setting(&conn, "last_seen_version", version.trim()).map_err(err)?;
        db::set_setting(&conn, "pending_update_version", "").map_err(err)?;
        db::set_setting(&conn, "pending_update_notes", "").map_err(err)?;
    }
    refresh(&app);
    Ok(())
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SoundPref {
    pub choice: String,
    pub custom: Option<String>,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SoundPrefs {
    pub capture: SoundPref,
    pub volume: f64,
}

#[tauri::command]
pub fn get_sound_prefs(db: State<db::Db>) -> CmdResult<SoundPrefs> {
    let conn = db.0.lock().map_err(err)?;
    let pref = |prefix: &str, default_choice: &str| SoundPref {
        choice: db::get_setting(&conn, &format!("sound_{prefix}_choice"))
            .unwrap_or_else(|| default_choice.to_string()),
        custom: db::get_setting(&conn, &format!("sound_{prefix}_custom")).filter(|s| !s.is_empty()),
    };
    let volume = db::get_setting(&conn, "sound_volume")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.6);
    Ok(SoundPrefs {
        capture: pref("capture", "pop"),
        volume,
    })
}

#[tauri::command]
pub fn set_sound_pref(
    db: State<db::Db>,
    event: String,
    choice: String,
    custom: Option<String>,
) -> CmdResult<()> {
    let conn = db.0.lock().map_err(err)?;
    if event == "volume" {
        return db::set_setting(&conn, "sound_volume", choice.trim()).map_err(err);
    }
    if event != "capture" {
        return Err("unknown sound event".into());
    }
    db::set_setting(&conn, "sound_capture_choice", choice.trim())
        .map_err(err)?;
    let custom = if choice == "custom" {
        custom.unwrap_or_default()
    } else {
        String::new()
    };
    db::set_setting(&conn, "sound_capture_custom", &custom)
        .map_err(err)?;
    Ok(())
}

/// Why the macOS double-shift listener isn't running yet, so the UI can show
/// the single step that applies. Every field is inert off macOS.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MacSetup {
    pub applicable: bool,
    pub tap_running: bool,
    pub trusted: bool,
    pub translocated: bool,
    pub real_path: String,
    pub on_read_only_volume: bool,
    pub will_translocate: bool,
}

#[tauri::command]
pub fn mac_setup_state() -> MacSetup {
    #[cfg(target_os = "macos")]
    {
        crate::mac_setup::state()
    }
    #[cfg(not(target_os = "macos"))]
    {
        MacSetup {
            applicable: false,
            tap_running: true,
            trusted: true,
            translocated: false,
            real_path: String::new(),
            on_read_only_volume: false,
            will_translocate: false,
        }
    }
}

#[tauri::command]
pub fn mac_open_accessibility() {
    #[cfg(target_os = "macos")]
    crate::mac_setup::open_accessibility_settings();
}

#[tauri::command]
pub fn mac_remove_quarantine(path: String) -> CmdResult<()> {
    #[cfg(target_os = "macos")]
    {
        crate::mac_setup::remove_quarantine(&path)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = path;
        Ok(())
    }
}
