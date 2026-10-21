# Cooper — your Mac clipboard, as a history you can copy from

[![Release](https://img.shields.io/github/v/release/TouchMyBar/cooper)](https://github.com/TouchMyBar/cooper/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/TouchMyBar/cooper/total)](https://github.com/TouchMyBar/cooper/releases)
[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue)](LICENSE)
[![Build](https://img.shields.io/github/actions/workflows/build.yml/badge.svg)](https://github.com/TouchMyBar/cooper/actions)

**Cooper** is a free, open-source clipboard history for **Windows, macOS & Linux**.

It sits quietly in the background and watches the system clipboard. Everything
you copy — a snippet of code, a URL, an address, a screenshot — is recorded the
moment it happens. When you need it again, summon Cooper with a double-tap of
Right Shift, pick the entry, and it is back on your clipboard.

**Local and private.** No sync, no telemetry, no account. Everything lives in a
single SQLite file on your machine.

## How it works

- Copy anything, anywhere → it lands in Cooper's history by itself.
- **Double-tap Right Shift** → Cooper appears with your history.
- Click an entry (or press `Enter`) → it is copied back to your clipboard.
- **Double-tap Left Shift** → copies the current selection of the app you are
  working in, which the history then records like any other copy.

## Shortcuts

| Action | Shortcut |
| --- | --- |
| Show / hide Cooper (any app) | `Right Shift` + `Right Shift` |
| Copy the current selection | `Left Shift` + `Left Shift` |
| Show / hide (fallback) | `Ctrl/Cmd` + `Shift` + `Space` |
| Copy selection (fallback) | `Ctrl/Cmd` + `Shift` + `C` |
| Search the history | `/` or just start typing |
| Copy the highlighted entry | `Enter` or `Ctrl/Cmd` + `C` |
| Delete the highlighted entry | `Del` |
| Dismiss | `Esc` |

## Features

- **Clipboard history** — a passive watcher records every copy, so nothing is
  lost between "I copied that" and "where did I put it?". The history keeps the
  last 500 entries by default (configurable in Settings); the oldest fall off
  the end.
- **Text and images** — text entries are stored as they were copied. PNG images
  (screenshots, copied pictures) are stored as files and shown as thumbnails;
  clicking one puts the image back on your clipboard, ready to paste.
- **Search** — the panel is a search box first: type to filter the history,
  `Enter` to copy the top hit.
- **Focus hand-back** — hiding Cooper with `Esc` returns focus to the app you
  were working in.
- **Themes** — System / Light / Dark / **Glass**. Glass is a translucent
  liquid-glass look built on each OS's cheapest compositor effect: Windows DWM
  acrylic, macOS `NSVisualEffectView` vibrancy (GPU-composited, effectively
  free). Linux gets plain translucency; KWin or picom can blur it.
- **Tray app** — closes to the tray, optional start-at-login, single-instance.
- **Your data stays yours** — one SQLite file, plus one-click *Export to
  Markdown* so nothing is ever locked in.

## Building from source

Prerequisites: [Rust](https://rustup.rs), Node 18+, and the
[Tauri 2 platform prerequisites](https://tauri.app/start/prerequisites/)
(WebView2 on Windows — preinstalled on Win 11; `libwebkit2gtk-4.1` etc. on
Linux).

```sh
npm install
npm run tauri dev      # run in development
npm run tauri build    # produce installers/bundles for your OS
```

If you plan to **publish** a binary you built yourself, strip your own paths out
of it first. Rust bakes dependency source paths into panic messages, and
`strip` does not remove them, so an ordinary build embeds your home directory
several hundred times over:

```sh
RUSTFLAGS="--remap-path-prefix=$HOME=/build" npm run tauri build
```

CI already does this. (Cargo's own `trim-paths` would be tidier, but it is still
nightly-only.)

One Tauri 2 codebase (Rust core + web UI in the OS webview) compiles to a
~10 MB native binary on every platform. No Electron.

## Platform notes

- **macOS** — the clipboard watcher reads `NSPasteboard` directly and needs no
  permission at all. The double-shift shortcuts use a low-level event tap, which
  needs the Accessibility permission (one checkbox: it covers both watching for
  the Shift taps and sending the copy chord). Without it the fallback hotkeys
  still work. Ticking the box takes effect immediately — no relaunch. Cooper
  shows a short setup guide whenever it detects the shortcuts are inert.
  Because the released builds are unsigned, macOS treats **every Cooper update
  as a different app** and silently drops the permission while leaving the
  checkbox visibly ticked. If double-shift stops after an update, remove Cooper
  from the Accessibility list with **−** and add it back. Cooper notices this
  and reopens the guide by itself.
- **Linux** — the raw keyboard hook works on X11; on Wayland use the fallback
  hotkeys.
- **Windows** — the watcher polls the clipboard; the double-shift shortcuts need
  no special permission there.

## Data

- Database: `cooper.db` in the app data directory
  (`%APPDATA%/app.cooper.desktop` on Windows,
  `~/Library/Application Support/app.cooper.desktop` on macOS,
  `~/.local/share/app.cooper.desktop` on Linux).
- `⋯ → Export history…` writes the whole history to `cooper-clipboard.md` in
  your Documents folder.

## License

[Apache-2.0](LICENSE) — fork it, ship it, build on it.
