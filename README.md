<!-- Modified from Cooper (https://github.com/TouchMyBar/cooper) by Koopjo contributors. -->

# Koopjo

**Your clipboard, as a history you can copy from.**

Copy anything — a snippet of code, a link, an address, a screenshot — and Koopjo
remembers it. When you need it again, one shortcut brings the whole history up,
you click the entry, and it's back on your clipboard.

![Release](https://img.shields.io/github/v/release/L3on06/koopjo)
![License](https://img.shields.io/badge/license-Apache--2.0-blue)

## What problem it solves

You copy a command, switch to the terminal — it's gone.
You copy a link, answer three messages — it's gone.
You copy a paragraph, then think of one more thing to say about it — it's gone.

Your Mac keeps only the *last* thing you copied. Koopjo remembers all of
them, in order, searchable, until you delete them. That's the whole product.
(The last 500 by default — change that in Settings if you want more or less.)

## Install on macOS

1. **Download** the `.dmg` from [Releases](https://github.com/L3on06/koopjo/releases/latest).
2. **Open** the `.dmg` and drag **Koopjo** into **Applications**.
3. **Eject** the disk image (drag it to the trash).
4. **Open Koopjo** from Applications. The first time, right-click the icon →
   *Open* → *Open* — or run this in a terminal:
   ```sh
   xattr -dr com.apple.quarantine /Applications/Koopjo.app
   ```
5. **Look in the menu bar** (next to the clock) — that's Koopjo. There's no Dock
   icon; it lives in the menu bar.
6. Right-click the menu bar icon → **Start at login** if you want it there
   automatically.

Step 3 and 4 matter more than they look: macOS runs a freshly-downloaded app
from a temporary copy, where nothing you allow ever sticks. Moving it to
Applications and clearing that flag is what makes the permissions work.

### The double-tap shortcut (optional)

`Right Shift` twice opens the history from any app; `Left Shift` twice copies
whatever is selected in the app you're in. macOS only lets an app see a bare
Shift key with the **Accessibility** permission, so grant it once:

**System Settings → Privacy & Security → Accessibility → tick Koopjo.**

Ticking the box works immediately — no restart. If the shortcut stops working
after an update, remove Koopjo with **−** and add it back (unsigned builds look
like a brand-new app to macOS).

Without it, the fallback hotkeys still work: `Ctrl+Shift+Space` to open,
`Ctrl+Shift+C` to copy the selection.

### Windows and Linux

Grab the `.exe` installer (Windows) or the `.AppImage` (Linux) from the same
Releases page. Everything else works the same.

## Using it

- **Copy anything** → it lands in the history by itself, while the app runs.
- **`Right Shift` twice** → the history pops up.
- **Click an entry** (or press `Enter`) → it's back on your clipboard.
- **Start typing** → searches the history as you type.
- **Image entries** (screenshots, copied pictures) show as thumbnails; click one
  to put the image back on your clipboard, ready to paste.
- **Updates** — Koopjo checks once a day and offers new versions in a banner;
  click **Install** to download, install and relaunch itself, then see a short
  "What's new" note. You can also check manually under Settings → Updates.

| Key | What it does |
| --- | --- |
| `Right Shift` ×2 | Show / hide the history |
| `Left Shift` ×2 | Copy the current selection |
| `/` | Jump to the search box |
| `↑` `↓` | Move through the history |
| `Enter` | Copy the selected entry |
| `Ctrl/Cmd` + `C` | Copy the selected entry |
| `Del` | Delete the selected entry |
| `Esc` | Clear the search, then close the panel |

The three dots in the corner hold the rest: turn the watcher on or off, switch
the theme, export the history, clear it, and open Settings.

## Your data stays yours

Everything lives in one SQLite file on your machine — `koopjo.db` in the app
data folder. No account, no sync, no telemetry. Want it elsewhere? *Export
history* writes the whole thing to a Markdown file in your Documents folder.

## Build from source

Needs [Rust](https://rustup.rs), Node 18+, and the
[Tauri 2 prerequisites](https://tauri.app/start/prerequisites/).

```sh
npm install
npm run tauri dev      # run it in development
npm run tauri build    # build installers for your OS
```

The built app ends up in `src-tauri/target/release/bundle/`. To install what you
just built:

```sh
cp -R src-tauri/target/release/bundle/macos/Koopjo.app /Applications/
xattr -dr com.apple.quarantine /Applications/Koopjo.app
open -a /Applications/Koopjo.app
```

## Attribution

Koopjo is a derivative work based on [Cooper](https://github.com/TouchMyBar/cooper)
by TouchMyBar contributors, used under the [Apache License 2.0](LICENSE).
Cooper's original copyright and license notices are preserved in
[LICENSE](LICENSE), and the changes made by Koopjo are documented in
[NOTICE](NOTICE).

## License

[Apache-2.0](LICENSE) — fork it, ship it, build on it. See [NOTICE](NOTICE) for
attribution and modification details.
