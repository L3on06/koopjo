use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

use crate::db;

/// How often the system clipboard is polled for changes. The poll itself only
/// reads a revision counter; the clipboard contents are read (and the pasteboard
/// touched) only when that counter moved.
const POLL: Duration = Duration::from_millis(250);

/// Whether the watcher records what it sees.
static ENABLED: AtomicBool = AtomicBool::new(true);

/// On macOS the general pasteboard's revision counter is exact, so a change
/// we caused ourselves is identified by "revision <= this". Everything up to
/// and including this revision came from Koopjo.
#[cfg(target_os = "macos")]
static IGNORE_UNTIL: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);

/// Off macOS there is no revision counter, so remember the text we wrote and
/// skip it the next time it is seen.
#[cfg(not(target_os = "macos"))]
static OWN_HASH: AtomicU64 = AtomicU64::new(0);

/// Off macOS: a write we could not identify by content (an image) — skip the
/// next observed change instead.
#[cfg(not(target_os = "macos"))]
static OWN_SKIP_NEXT: AtomicBool = AtomicBool::new(false);

/// Set while Koopjo is writing to the clipboard, so the change we cause is
/// never recorded as a new history entry.
static PENDING_WRITE: AtomicBool = AtomicBool::new(false);

pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::SeqCst);
}

pub fn enabled() -> bool {
    ENABLED.load(Ordering::SeqCst)
}

/// Call before Koopjo writes to the clipboard. The watcher skips a change it
/// sees while this is set, which closes the window between the write and
/// `note_own_write` (where the exact revision is not yet known).
pub fn begin_own_write() {
    PENDING_WRITE.store(true, Ordering::SeqCst);
}

/// Called right after Koopjo itself wrote to the clipboard, so the change we
/// caused is not recorded as a new history entry.
pub fn note_own_write(text: Option<&str>) {
    #[cfg(target_os = "macos")]
    {
        let _ = text; // the revision counter is exact; the text is not needed
        IGNORE_UNTIL.store(source::Source::count() as i64, Ordering::SeqCst);
    }
    #[cfg(not(target_os = "macos"))]
    {
        match text {
            Some(t) => {
                OWN_HASH.store(content_key(t), Ordering::SeqCst);
                OWN_SKIP_NEXT.store(false, Ordering::SeqCst);
            }
            None => {
                OWN_HASH.store(0, Ordering::SeqCst);
                OWN_SKIP_NEXT.store(true, Ordering::SeqCst);
            }
        }
    }
    PENDING_WRITE.store(false, Ordering::SeqCst);
}

/// True while Koopjo is in the middle of writing to the clipboard.
pub(crate) fn write_in_progress() -> bool {
    PENDING_WRITE.load(Ordering::SeqCst)
}

/// A cheap, stable hash of some text (FNV-1a). Only used to recognise a
/// clipboard write we made ourselves.
#[cfg(not(target_os = "macos"))]
fn content_key(text: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in text.as_bytes() {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    if hash == 0 {
        1 // 0 means "unset"
    } else {
        hash
    }
}

/// The platform clipboard, reduced to what the history cares about.
#[cfg(target_os = "macos")]
mod source {
    use objc2::rc::Retained;
    use objc2_app_kit::{
        NSPasteboard, NSPasteboardTypePNG, NSPasteboardTypeString, NSPasteboardTypeTIFF,
    };

    pub enum Clip {
        Text(String),
        Image(Vec<u8>),
    }

    pub struct Source {
        pb: Retained<NSPasteboard>,
        last: isize,
    }

    impl Source {
        pub fn new() -> Self {
            let pb = NSPasteboard::generalPasteboard();
            let last = pb.changeCount();
            Self { pb, last }
        }

        /// The pasteboard's current revision. It changes whenever anything
        /// writes to the clipboard, which is how a copy is detected.
        pub fn count() -> isize {
            NSPasteboard::generalPasteboard().changeCount()
        }

        /// The contents of the clipboard, if it changed since the last call.
        pub fn poll(&mut self) -> Option<Clip> {
            let count = self.pb.changeCount();
            if count == self.last {
                return None;
            }
            self.last = count;
            // A revision we caused ourselves (copying a history entry back
            // out) is not something the user copied — skip it.
            if crate::clipwatch::write_in_progress() || count as i64 <= crate::clipwatch::ignore_until()
            {
                return None;
            }
            if let Some(s) = self.pb.stringForType(unsafe { NSPasteboardTypeString }) {
                let text = s.to_string();
                if text.trim().is_empty() {
                    return None;
                }
                return Some(Clip::Text(text));
            }
            if let Some(data) = self.pb.dataForType(unsafe { NSPasteboardTypePNG }) {
                let bytes = data.to_vec();
                if bytes.is_empty() {
                    return None;
                }
                return Some(Clip::Image(bytes));
            }
            // Screenshots are sometimes handed over as TIFF; the webview cannot
            // show that, so convert it to PNG on the way in.
            if let Some(data) = self.pb.dataForType(unsafe { NSPasteboardTypeTIFF }) {
                let bytes = data.to_vec();
                if let Some(png) = tiff_to_png(&bytes) {
                    return Some(Clip::Image(png));
                }
            }
            None
        }
    }

    /// Re-encode a TIFF image as PNG bytes.
    fn tiff_to_png(bytes: &[u8]) -> Option<Vec<u8>> {
        let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Tiff).ok()?;
        let mut out = Vec::new();
        let encoder = image::codecs::png::PngEncoder::new(&mut out);
        img.write_with_encoder(encoder).ok()?;
        Some(out)
    }
}

/// Everywhere else: poll the text and compare it with the last text seen.
#[cfg(not(target_os = "macos"))]
mod source {
    pub enum Clip {
        Text(String),
    }

    pub struct Source {
        last: Option<String>,
    }

    impl Source {
        pub fn new() -> Self {
            Self { last: None }
        }

        pub fn count() -> i64 {
            0
        }

        pub fn poll(&mut self) -> Option<Clip> {
            let text = arboard::Clipboard::new().ok()?.get_text().ok()?;
            let changed = self.last.as_deref() != Some(text.as_str());
            // Remember the text before any early return: a skipped change must
            // not look like a fresh one on the next poll.
            self.last = Some(text.clone());
            if !changed {
                return None;
            }
            if crate::clipwatch::take_skip_next() {
                return None;
            }
            if crate::clipwatch::write_in_progress() || crate::clipwatch::is_own_write(&text) {
                return None;
            }
            if text.trim().is_empty() {
                return None;
            }
            Some(Clip::Text(text))
        }
    }
}

#[cfg(target_os = "macos")]
pub(crate) fn ignore_until() -> i64 {
    IGNORE_UNTIL.load(Ordering::SeqCst)
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn ignore_until() -> i64 {
    0
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn take_skip_next() -> bool {
    OWN_SKIP_NEXT.swap(false, Ordering::SeqCst)
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn is_own_write(text: &str) -> bool {
    let want = OWN_HASH.load(Ordering::SeqCst);
    if want != 0 && want == content_key(text) {
        OWN_HASH.store(0, Ordering::SeqCst);
        return true;
    }
    false
}

/// Watch the system clipboard and record everything the user copies.
pub fn start(app: AppHandle) {
    std::thread::spawn(move || {
        let mut src = source::Source::new();
        loop {
            std::thread::sleep(POLL);
            // Poll even while disabled, so the revision counter stays current
            // and re-enabling does not record whatever happens to be on the
            // clipboard at that moment.
            let Some(clip) = src.poll() else { continue; };
            if !enabled() {
                continue;
            }
            store(&app, clip);
        }
    });
}

/// Write one clipboard change into the history.
fn store(app: &AppHandle, clip: source::Clip) {
    let db = app.state::<db::Db>();
    let conn = match db.0.lock() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("koopjo: clipboard history locked: {e}");
            return;
        }
    };
    match clip {
        source::Clip::Text(text) => {
            let text = text.trim().to_string();
            if text.is_empty() {
                return;
            }
            // Copying the same text twice in a row adds nothing to a history.
            if db::latest_clip_text(&conn).as_deref() == Some(text.as_str()) {
                return;
            }
            if db::insert_clip_text(&conn, &text).is_err() {
                return;
            }
        }
        #[cfg(target_os = "macos")]
        source::Clip::Image(bytes) => {
            let Some(path) = write_image(app, &bytes) else {
                return;
            };
            let key = db::image_dedupe_key(&bytes);
            match db::insert_clip_image(&conn, &path.to_string_lossy(), &key) {
                Ok((_, replaced)) => {
                    for old in replaced {
                        let _ = std::fs::remove_file(old);
                    }
                }
                Err(_) => {
                    let _ = std::fs::remove_file(&path);
                    return;
                }
            }
        }
    }
    // Keep the history bounded: the oldest unsaved entries fall off the end,
    // and unsaved entries older than the retention window are removed.
    let max = db::clipboard_max(&conn);
    let mut stale = db::prune_clipboard(&conn, max).unwrap_or_default();
    if let Some(age) = db::retention_max_age_ms(&conn) {
        stale.extend(db::prune_by_age(&conn, age).unwrap_or_default());
    }
    drop(conn);
    for path in stale {
        let _ = std::fs::remove_file(path);
    }
    let _ = app.emit("refresh", ());
    let _ = app.emit("clip-added", ());
}

/// Store clipboard image bytes under the app's images folder.
#[cfg(target_os = "macos")]
fn write_image(app: &AppHandle, bytes: &[u8]) -> Option<std::path::PathBuf> {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let dir = app.path().app_data_dir().ok()?.join("images");
    std::fs::create_dir_all(&dir).ok()?;
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let path = dir.join(format!("clip-{}-{}.png", db::now_ms(), n));
    std::fs::write(&path, bytes).ok()?;
    Some(path)
}
