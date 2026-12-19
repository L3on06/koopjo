<!-- Modified from Cooper (https://github.com/TouchMyBar/cooper) by Koopjo contributors. -->

# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Commands

```sh
npm install
npm run tauri dev      # dev (Vite on :1420 + Rust core)
npm run tauri build    # installers/bundles for the host OS
npm run build          # tsc && vite build — the only typecheck gate
node scripts/gen-sounds.mjs   # regenerate src/sounds-builtin.ts
```

Prerequisites: Rust, Node 18+, Tauri 2 platform prerequisites.

**There are no tests, linters, or formatters** — no ESLint/Prettier/Biome/rustfmt config,
no `#[cfg(test)]`, no test runner. The only automated quality gate is `tsc --strict`
with `noUnusedLocals`/`noUnusedParameters` (an unused import fails the build).
CI (`.github/workflows/build.yml`) runs `tauri-action` on macOS/Ubuntu 22.04/Windows;
it typechecks only implicitly via `beforeBuildCommand`. Verify changes by running the app.
Style is convention-only: 2-space, double quotes, trailing commas, ~95 col.

## Architecture

Tauri 2: Rust core + React 18/TS/Vite webview. No router, no state library, no CSS
framework. Runtime deps are only `react`, `react-dom`, `@tauri-apps/api`,
`@tauri-apps/plugin-dialog`.

**Koopjo is a clipboard history.** It watches the system clipboard passively and
records everything the user copies. The panel is that history: search it, click an
entry to put it back on the clipboard. There are no notes, sections, or branches.

### The data flow, which everything else follows from

**SQLite is the single source of truth and there is no optimistic UI.** Every mutation is
a fire-and-forget `invoke` → Rust writes the DB → Rust emits `"refresh"` → `useAppState`
re-fetches the *entire* `AppState` and the whole tree re-renders. There is no client-side
item cache. Don't add local mirrors of item state; add a command and let `refresh` carry it.

- `src/store.ts` — the whole Rust bridge and the only state hook. A flat `api` object of
  `invoke` wrappers (one per `#[tauri::command]`), plus `imageDataCached`, `applyTheme`.
- Rust events consumed by the UI: `refresh`, `panel-shown`, `clip-added`.

### Window routing

There is one window. `src/App.tsx` renders `<Panel />` unconditionally; the tray icon
and the double-tap shortcut show and hide it. **Any new window label must also be added
to `src-tauri/capabilities/default.json`** (currently `["main"]`) or every Tauri API call
from it is denied.

### Rust core (`src-tauri/src/`)

| File | Role |
| --- | --- |
| `main.rs` | Builder, plugin + command registration, setup |
| `commands.rs` | Every `#[tauri::command]`; each mutator ends by emitting `refresh` |
| `db.rs` | Schema (`clipboard` table), `AppState`, settings helpers |
| `clipwatch.rs` | The passive clipboard watcher: detect a change, record it |
| `capture.rs` | Double-shift listener, fallback hotkeys, copy-chord injection |
| `panel.rs` | Show/hide/toggle/position; Windows focus hand-back |
| `tray.rs`, `glass.rs` | Tray menu; per-OS backdrop (acrylic / vibrancy / none) |

## The clipboard watcher (`clipwatch.rs`)

This is the heart of the app, and the part with the sharpest edges.

- **macOS reads `NSPasteboard` directly** (`objc2-app-kit`, already in the tree via
  `arboard`, so no extra build). `changeCount` is the pasteboard's revision counter:
  it bumps whenever *anything* writes to the clipboard. The watcher polls that counter
  every 250 ms and only touches the pasteboard contents when the counter moved.
- **Every other platform** polls the text with `arboard` and compares it with the last
  text seen.
- **Koopjo's own writes must not be recorded.** Copying a history entry back onto the
  clipboard is not something the user copied. On macOS the pasteboard's exact revision
  makes this precise (`note_own_write` records the revision after the write; the watcher
  skips anything at or below it). `begin_own_write` closes the few-microsecond window
  between the write and that read.
- **A copy of the same text twice in a row adds nothing** to a history, so the newest
  text entry is compared before a new row is inserted.
- The history is bounded (`clipboard_max`, default 500); pruning removes the oldest
  entries *and* their image files.
- Reading the clipboard needs no permission on macOS. The Accessibility permission is
  only for the double-shift shortcuts.

## Invariants that bite

1. **`src/types.ts` is a hand-written mirror of the Rust structs.** Rust uses
   `#[serde(rename_all = "camelCase")]`, so JS sees camelCase over a snake_case DB.
   Changing a Rust struct breaks the frontend **with no compile error** — update
   `types.ts` in the same change.
2. **`kind === "image"` means `content` is an absolute file path, not text.** Check `kind`
   before touching `content`.
3. **Old databases still carry the pre-clipboard `items` / `sections` tables.** They are
   left untouched on purpose; `db::import_legacy_items` copies their rows into the
   `clipboard` table once, so old captures are not stranded. Nothing deletes them.
4. **Overlays own Escape via capture-phase listeners** *and* Panel defensively early-returns
   when an overlay flag is set. A new overlay needs both halves or Esc hides the whole panel.
5. **The panel is a search box first.** It takes focus when shown; `Enter` or `Down` moves
   into the results, where the arrow keys navigate and `Enter` copies.
6. **`src/sounds-builtin.ts` is generated** — edits are lost on the next `gen-sounds.mjs`.
   `loadSoundPrefs()` must run before `play()` or playback is a silent no-op.
7. `keybinds.ts` used to hold the in-app accelerators; there is no longer a rebindable
   shortcut system — the panel's shortcuts are fixed and listed in `SettingsSheet`.

## Global capture: platform reality

Left-Shift×2 (copy the selection) and Right-Shift×2 (toggle the panel) live entirely in
Rust. There are **two implementations behind a `cfg`**, and they share `TAP_WINDOW`,
`HOLD_LIMIT`, and `Side` from `capture.rs`:

- Non-macOS: `capture.rs`, on an `rdev` listener thread.
- macOS: `mac_tap.rs`, a listen-only `CGEventTap`. rdev is *not* a macOS dependency — its
  listener dies with SIGTRAP in HIToolbox because it decodes characters off the main
  thread via the keyboard-layout APIs. The tap only reads modifier bits, never decodes.

Non-obvious things that are load-bearing in `mac_tap.rs`:

1. **Sides come from device-dependent flag bits** (`0x2` left, `0x4` right); the
   device-independent Shift bit can't tell them apart.
2. **`COMPANION_BITS` must be masked out** of the "another modifier moved" check. A live
   tap reports `0x20020002` for Left Shift, not `0x2` — macOS also sets the
   device-independent Shift bit and NonCoalesced. Without the mask every tap reads as a
   chord and nothing ever fires. Tests use flag words captured from a real tap.
3. **A created tap is not a working tap.** With `ListenOnly`, an unauthorised
   `CGEventTapCreate` returns a non-null port with `KeyDown` stripped, permanently
   disabled; `CGEventTapEnable` won't revive it. Viability is judged by
   `CGEventTapIsEnabled`, rechecked on a timer so a revoked grant is noticed.

`mac_setup.rs` diagnoses *why* it isn't working, via `statfs` (translocation, the real
bundle path, read-only volume) plus the quarantine xattr. `commands::mac_setup_state`
exposes that; `MacSetupSheet.tsx` renders one instruction at a time. **Order matters:
relocation before permission** — a grant to a translocated copy can never persist.

The UI keeps advertising double-shift on every platform (Panel empty state, Settings);
when the tap is inert it *adds* a setup affordance rather than removing the copy.

Copying the selection is now just the platform copy chord, injected with `enigo`. The
watcher records the result, so there is nothing to parse and no sentinel to restore —
if nothing was selected, the clipboard never changes and nothing is recorded.

Because releases are unsigned, TCC stores a bare cdhash, so **every rebuild invalidates
the grant** while the checkbox still looks ticked. Signing with a stable self-signed
certificate would fix that; ad-hoc signing would not.
