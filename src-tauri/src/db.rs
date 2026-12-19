// Modified from Cooper (https://github.com/TouchMyBar/cooper) by Koopjo contributors.
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

pub struct Db(pub Mutex<Connection>);

/// One entry of the clipboard history.
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ClipEntry {
    pub id: i64,
    /// The copied text, or — for images — the absolute path of the stored file.
    pub content: String,
    /// "text" or "image".
    pub kind: String,
    pub created_at: i64,
    /// Saved entries are exempt from automatic pruning.
    pub saved: bool,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct AppState {
    /// The history, newest first.
    pub clipboard: Vec<ClipEntry>,
    pub theme: String,
    pub app_version: String,
    pub update_check_enabled: bool,
    pub last_update_check: String,
    /// Whether the passive watcher records new copies.
    pub clipboard_watch_enabled: bool,
    /// How many entries the history keeps before the oldest are pruned.
    pub clipboard_max: i64,
    /// Auto-delete age for unsaved entries: "never", "day", "week" or "month".
    pub clipboard_retention: String,
    /// The last app version the user has seen — used to show an "updated" notice.
    pub last_seen_version: String,
    /// Version and release notes saved by the in-app updater before relaunching,
    /// so the "What's new" sheet can show them after the update.
    pub pending_update_version: String,
    pub pending_update_notes: String,
}

/// Default number of entries the history keeps.
pub const DEFAULT_CLIPBOARD_MAX: i64 = 500;

const DAY_MS: i64 = 24 * 60 * 60 * 1000;

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn init(path: &Path) -> rusqlite::Result<Connection> {
    let conn = Connection::open(path)?;
    conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA foreign_keys = ON;
         CREATE TABLE IF NOT EXISTS clipboard(
           id INTEGER PRIMARY KEY AUTOINCREMENT,
           content TEXT NOT NULL,
           kind TEXT NOT NULL DEFAULT 'text',
           created_at INTEGER NOT NULL,
           saved INTEGER NOT NULL DEFAULT 0,
           dedupe_key TEXT NOT NULL DEFAULT ''
         );
         CREATE INDEX IF NOT EXISTS idx_clipboard_created ON clipboard(created_at);
         CREATE TABLE IF NOT EXISTS settings(
           key TEXT PRIMARY KEY,
           value TEXT NOT NULL
         );",
    )?;
    // Older databases predate `saved` and `dedupe_key`; add them in place.
    let columns: Vec<String> = conn
        .prepare("PRAGMA table_info(clipboard)")?
        .query_map([], |r| r.get::<_, String>(1))?
        .filter_map(Result::ok)
        .collect();
    if !columns.iter().any(|name| name == "saved") {
        conn.execute(
            "ALTER TABLE clipboard ADD COLUMN saved INTEGER NOT NULL DEFAULT 0",
            [],
        )?;
    }
    if !columns.iter().any(|name| name == "dedupe_key") {
        conn.execute(
            "ALTER TABLE clipboard ADD COLUMN dedupe_key TEXT NOT NULL DEFAULT ''",
            [],
        )?;
    }
    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_clipboard_dedupe ON clipboard(kind, dedupe_key)",
        [],
    )?;
    import_legacy_items(&conn);
    backfill_dedupe_keys(&conn)?;
    for path in dedupe_clipboard(&conn)? {
        let _ = std::fs::remove_file(path);
    }
    Ok(conn)
}

/// A stable key for an image's bytes, so copying the same picture twice does
/// not add a second history entry.
pub fn image_dedupe_key(bytes: &[u8]) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("i:{hash:016x}")
}

/// Fill in `dedupe_key` for rows created before the column existed.
fn backfill_dedupe_keys(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE clipboard SET dedupe_key = content WHERE kind = 'text' AND dedupe_key <> content",
        [],
    )?;
    let images: Vec<(i64, String)> = {
        let mut stmt = conn.prepare(
            "SELECT id, content FROM clipboard WHERE kind = 'image' AND dedupe_key = ''",
        )?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        rows.flatten().collect()
    };
    for (id, path) in images {
        let key = std::fs::read(&path)
            .map(|bytes| image_dedupe_key(&bytes))
            .unwrap_or_else(|_| format!("missing:{path}"));
        conn.execute(
            "UPDATE clipboard SET dedupe_key = ?1 WHERE id = ?2",
            params![key, id],
        )?;
    }
    Ok(())
}

/// Remove existing duplicate rows, keeping the newest one. If any duplicate was
/// saved, the kept row stays saved. Returns image files that are no longer used.
fn dedupe_clipboard(conn: &Connection) -> rusqlite::Result<Vec<String>> {
    let rows: Vec<(i64, String, String, i64)> = {
        let mut stmt = conn.prepare(
            "SELECT id, kind, dedupe_key, saved FROM clipboard ORDER BY id DESC",
        )?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
        rows.flatten().collect()
    };
    let mut kept: HashMap<(String, String), i64> = HashMap::new();
    let mut removed_paths = Vec::new();
    for (id, kind, key, saved) in rows {
        let group = (kind, key);
        if let Some(&keep) = kept.get(&group) {
            if saved != 0 {
                conn.execute(
                    "UPDATE clipboard SET saved = 1 WHERE id = ?1",
                    params![keep],
                )?;
            }
            if let Some(path) = delete_clip(conn, id)? {
                removed_paths.push(path);
            }
        } else {
            kept.insert(group, id);
        }
    }
    Ok(removed_paths)
}

/// The highest saved flag among rows matching a dedupe key, so moving an entry
/// to the top never loses its saved state.
fn saved_for(conn: &Connection, kind: &str, key: &str) -> rusqlite::Result<i64> {
    conn.query_row(
        "SELECT MAX(saved) FROM clipboard WHERE kind = ?1 AND dedupe_key = ?2",
        params![kind, key],
        |r| r.get::<_, Option<i64>>(0),
    )
    .map(|v| v.unwrap_or(0))
}

/// Older builds stored captures as notes in an `items` table. Those captures
/// are, in effect, clipboard history, so bring them into the new table once
/// instead of stranding them. The old table is left untouched — nothing is
/// deleted — and the import only runs while the history is still empty.
fn import_legacy_items(conn: &Connection) {
    let has_legacy: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='items')",
            [],
            |r| r.get(0),
        )
        .unwrap_or(false);
    if !has_legacy {
        return;
    }
    let existing: i64 = conn
        .query_row("SELECT COUNT(*) FROM clipboard", [], |r| r.get(0))
        .unwrap_or(0);
    if existing > 0 {
        return;
    }
    let rows: Vec<(String, String, i64)> = match conn.prepare(
        "SELECT content, kind, created_at FROM items ORDER BY id",
    ) {
        Ok(mut stmt) => stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .map(|it| it.filter_map(Result::ok).collect())
            .unwrap_or_default(),
        Err(_) => return,
    };
    for (content, kind, created_at) in rows {
        let kind = if kind == "image" { "image" } else { "text" };
        let _ = conn.execute(
            "INSERT INTO clipboard(content, kind, created_at) VALUES(?1, ?2, ?3)",
            params![content, kind, created_at],
        );
    }
}

pub fn get_setting(conn: &Connection, key: &str) -> Option<String> {
    conn.query_row(
        "SELECT value FROM settings WHERE key = ?1",
        params![key],
        |r| r.get(0),
    )
    .optional()
    .ok()
    .flatten()
}

pub fn set_setting(conn: &Connection, key: &str, value: &str) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO settings(key, value) VALUES(?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}

/// Whether the passive watcher records new copies (default: on).
pub fn clipboard_watch_enabled(conn: &Connection) -> bool {
    get_setting(conn, "clipboard_watch_enabled")
        .map(|v| v != "0")
        .unwrap_or(true)
}

/// How many history entries to keep (default: 500).
pub fn clipboard_max(conn: &Connection) -> i64 {
    get_setting(conn, "clipboard_max")
        .and_then(|v| v.parse().ok())
        .unwrap_or(DEFAULT_CLIPBOARD_MAX)
}

/// How long unsaved entries survive: "never", "day", "week" (default) or "month".
pub fn clipboard_retention(conn: &Connection) -> String {
    match get_setting(conn, "clipboard_retention").as_deref() {
        Some("never") => "never".into(),
        Some("day") => "day".into(),
        Some("month") => "month".into(),
        _ => "week".into(),
    }
}

/// Maximum age in milliseconds for unsaved entries, or None when disabled.
pub fn retention_max_age_ms(conn: &Connection) -> Option<i64> {
    match clipboard_retention(conn).as_str() {
        "day" => Some(DAY_MS),
        "week" => Some(7 * DAY_MS),
        "month" => Some(30 * DAY_MS),
        _ => None,
    }
}

/// The history, newest first.
pub fn list_clipboard(conn: &Connection) -> rusqlite::Result<Vec<ClipEntry>> {
    let mut stmt = conn.prepare(
        "SELECT id, content, kind, created_at, saved FROM clipboard ORDER BY id DESC",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(ClipEntry {
            id: r.get(0)?,
            content: r.get(1)?,
            kind: r.get(2)?,
            created_at: r.get(3)?,
            saved: r.get::<_, i64>(4)? != 0,
        })
    })?;
    rows.collect()
}

/// The text of the newest entry, if any — used to skip an immediate repeat.
pub fn latest_clip_text(conn: &Connection) -> Option<String> {
    conn.query_row(
        "SELECT content FROM clipboard WHERE kind = 'text' ORDER BY id DESC LIMIT 1",
        [],
        |r| r.get(0),
    )
    .optional()
    .ok()
    .flatten()
}

/// Insert a text entry. A repeat copy replaces the existing row instead of
/// adding a duplicate, moving it to the top and keeping its saved state.
pub fn insert_clip_text(conn: &Connection, text: &str) -> rusqlite::Result<i64> {
    let t = now_ms();
    let saved = saved_for(conn, "text", text)?;
    conn.execute(
        "DELETE FROM clipboard WHERE kind = 'text' AND dedupe_key = ?1",
        params![text],
    )?;
    conn.execute(
        "INSERT INTO clipboard(content, kind, created_at, saved, dedupe_key)
         VALUES(?1, 'text', ?2, ?3, ?1)",
        params![text, t, saved],
    )?;
    Ok(conn.last_insert_rowid())
}

/// Insert an image entry; `path` is the absolute path of the stored file.
/// A repeat image replaces the existing row (returning the old file paths so
/// the caller can delete them), moving it to the top and keeping saved state.
pub fn insert_clip_image(
    conn: &Connection,
    path: &str,
    dedupe_key: &str,
) -> rusqlite::Result<(i64, Vec<String>)> {
    let t = now_ms();
    let saved = saved_for(conn, "image", dedupe_key)?;
    let ids: Vec<i64> = {
        let mut stmt = conn.prepare(
            "SELECT id FROM clipboard WHERE kind = 'image' AND dedupe_key = ?1",
        )?;
        let rows = stmt.query_map(params![dedupe_key], |r| r.get::<_, i64>(0))?;
        rows.flatten().collect()
    };
    let mut removed = Vec::new();
    for id in ids {
        if let Some(old) = delete_clip(conn, id)? {
            removed.push(old);
        }
    }
    conn.execute(
        "INSERT INTO clipboard(content, kind, created_at, saved, dedupe_key)
         VALUES(?1, 'image', ?2, ?3, ?4)",
        params![path, t, saved, dedupe_key],
    )?;
    Ok((conn.last_insert_rowid(), removed))
}

/// Delete one entry. Returns the path of its image file, if it had one, so the
/// caller can remove the file from disk.
pub fn delete_clip(conn: &Connection, id: i64) -> rusqlite::Result<Option<String>> {
    let path: Option<String> = conn
        .query_row(
            "SELECT content FROM clipboard WHERE id = ?1 AND kind = 'image'",
            params![id],
            |r| r.get(0),
        )
        .optional()?;
    conn.execute("DELETE FROM clipboard WHERE id = ?1", params![id])?;
    Ok(path)
}

/// Save or unsave one entry.
pub fn set_clip_saved(conn: &Connection, id: i64, saved: bool) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE clipboard SET saved = ?1 WHERE id = ?2",
        params![if saved { 1 } else { 0 }, id],
    )?;
    Ok(())
}

/// Replace the text of a text entry. Returns false if the entry is missing or
/// is an image (images have no editable text). Editing a copy to match another
/// existing copy merges them instead of creating a duplicate.
pub fn update_clip_text(conn: &Connection, id: i64, content: &str) -> rusqlite::Result<bool> {
    let current_saved: Option<i64> = conn
        .query_row(
            "SELECT saved FROM clipboard WHERE id = ?1 AND kind = 'text'",
            params![id],
            |r| r.get(0),
        )
        .optional()?;
    let Some(current_saved) = current_saved else {
        return Ok(false);
    };
    let saved = current_saved.max(saved_for(conn, "text", content)?);
    conn.execute(
        "DELETE FROM clipboard WHERE kind = 'text' AND dedupe_key = ?1 AND id <> ?2",
        params![content, id],
    )?;
    conn.execute(
        "UPDATE clipboard SET content = ?1, dedupe_key = ?1, saved = ?3
         WHERE id = ?2 AND kind = 'text'",
        params![content, id, saved],
    )?;
    Ok(true)
}

/// Delete several entries. Returns the paths of the image files that were removed.
pub fn delete_clips(conn: &Connection, ids: &[i64]) -> rusqlite::Result<Vec<String>> {
    let mut paths = Vec::new();
    for &id in ids {
        if let Some(p) = delete_clip(conn, id)? {
            paths.push(p);
        }
    }
    Ok(paths)
}

/// Delete every entry. Returns the paths of the image files that were removed.
pub fn clear_clipboard(conn: &Connection) -> rusqlite::Result<Vec<String>> {
    let mut paths: Vec<String> = Vec::new();
    let mut stmt = conn.prepare("SELECT content FROM clipboard WHERE kind = 'image'")?;
    let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
    for p in rows.flatten() {
        paths.push(p);
    }
    conn.execute("DELETE FROM clipboard", [])?;
    Ok(paths)
}

/// Drop the oldest unsaved entries so at most `max` unsaved ones remain.
/// Saved entries never count toward the cap. Returns the paths of the image
/// files that were removed.
pub fn prune_clipboard(conn: &Connection, max: i64) -> rusqlite::Result<Vec<String>> {
    let mut paths: Vec<String> = Vec::new();
    let stale: Vec<i64> = {
        let mut stmt = conn.prepare(
            "SELECT id FROM clipboard WHERE saved = 0 AND id NOT IN (
               SELECT id FROM clipboard WHERE saved = 0 ORDER BY id DESC LIMIT ?1
             )",
        )?;
        let rows = stmt.query_map(params![max], |r| r.get::<_, i64>(0))?;
        rows.flatten().collect()
    };
    for id in stale {
        if let Some(p) = delete_clip(conn, id)? {
            paths.push(p);
        }
    }
    Ok(paths)
}

/// Delete unsaved entries older than `max_age_ms`. Returns the paths of the
/// image files that were removed.
pub fn prune_by_age(conn: &Connection, max_age_ms: i64) -> rusqlite::Result<Vec<String>> {
    let cutoff = now_ms() - max_age_ms;
    let mut paths: Vec<String> = Vec::new();
    let stale: Vec<i64> = {
        let mut stmt = conn.prepare(
            "SELECT id FROM clipboard WHERE saved = 0 AND created_at < ?1",
        )?;
        let rows = stmt.query_map(params![cutoff], |r| r.get::<_, i64>(0))?;
        rows.flatten().collect()
    };
    for id in stale {
        if let Some(p) = delete_clip(conn, id)? {
            paths.push(p);
        }
    }
    Ok(paths)
}

pub fn get_state(conn: &Connection) -> rusqlite::Result<AppState> {
    Ok(AppState {
        clipboard: list_clipboard(conn)?,
        theme: get_setting(conn, "theme").unwrap_or_else(|| "system".into()),
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        update_check_enabled: get_setting(conn, "update_check_enabled")
            .map(|v| v != "0")
            .unwrap_or(true),
        last_update_check: get_setting(conn, "update_last_check").unwrap_or_default(),
        clipboard_watch_enabled: clipboard_watch_enabled(conn),
        clipboard_max: clipboard_max(conn),
        clipboard_retention: clipboard_retention(conn),
        last_seen_version: get_setting(conn, "last_seen_version").unwrap_or_default(),
        pending_update_version: get_setting(conn, "pending_update_version").unwrap_or_default(),
        pending_update_notes: get_setting(conn, "pending_update_notes").unwrap_or_default(),
    })
}
