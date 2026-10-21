use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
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
}

/// Default number of entries the history keeps.
pub const DEFAULT_CLIPBOARD_MAX: i64 = 500;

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
           created_at INTEGER NOT NULL
         );
         CREATE INDEX IF NOT EXISTS idx_clipboard_created ON clipboard(created_at);
         CREATE TABLE IF NOT EXISTS settings(
           key TEXT PRIMARY KEY,
           value TEXT NOT NULL
         );",
    )?;
    import_legacy_items(&conn);
    Ok(conn)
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

/// The history, newest first.
pub fn list_clipboard(conn: &Connection) -> rusqlite::Result<Vec<ClipEntry>> {
    let mut stmt = conn.prepare(
        "SELECT id, content, kind, created_at FROM clipboard ORDER BY id DESC",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(ClipEntry {
            id: r.get(0)?,
            content: r.get(1)?,
            kind: r.get(2)?,
            created_at: r.get(3)?,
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

pub fn insert_clip_text(conn: &Connection, text: &str) -> rusqlite::Result<i64> {
    let t = now_ms();
    conn.execute(
        "INSERT INTO clipboard(content, kind, created_at) VALUES(?1, 'text', ?2)",
        params![text, t],
    )?;
    Ok(conn.last_insert_rowid())
}

/// Insert an image entry; `path` is the absolute path of the stored file.
pub fn insert_clip_image(conn: &Connection, path: &str) -> rusqlite::Result<i64> {
    let t = now_ms();
    conn.execute(
        "INSERT INTO clipboard(content, kind, created_at) VALUES(?1, 'image', ?2)",
        params![path, t],
    )?;
    Ok(conn.last_insert_rowid())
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

/// Drop the oldest entries so at most `max` remain. Returns the paths of the
/// image files that were removed.
pub fn prune_clipboard(conn: &Connection, max: i64) -> rusqlite::Result<Vec<String>> {
    let mut paths: Vec<String> = Vec::new();
    let stale: Vec<i64> = {
        let mut stmt = conn.prepare(
            "SELECT id FROM clipboard WHERE id NOT IN (
               SELECT id FROM clipboard ORDER BY id DESC LIMIT ?1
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
    })
}
