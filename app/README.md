# FrameForge (app preview)

The desktop app for the FPS booster. **This version is the look and layout only.** Every number on screen is sample data, and nothing changes on your PC. The real scan and fixes from `../fps-booster.ps1` get wired in next.

"FrameForge" is a placeholder name. Change it in `src/main.ts` (`APP_NAME`) and in `src-tauri/tauri.conf.json`.

## Screens

| Screen | What it shows |
| --- | --- |
| Dashboard | PC score ring, one-click Game mode, live CPU/GPU/RAM/temperature cards, before-and-after summary, biggest fixes, PC specs |
| Scan | Start button, animated scan, then every check with Good / Could be better / Costing fps |
| Fixes | Each fix with a Safe / Moderate / Risky label. Safe and Moderate get a switch. Risky ones (like XMP in BIOS) are info only |
| Before & after | Average fps, 1% lows and frame time per game, before vs after |
| History | Score over time and a table of past scans |
| Settings | Scan on launch, restore point, Game mode options, °C/°F, reduce motion |

## Colors

From the two palettes you picked: Midnight Black `#02070A` background, Electric Blue `#0297DE` main color, Cantaloupe Orange `#FC734D` accent, Hot Pink `#D83995` second accent, White `#FCFFFF` text. Buttons use darker versions of the blue and pink so white text on them stays readable (4.5:1 contrast or better).

## Run it

### Quick look in a browser (needs only Node.js)

```powershell
cd app
npm install
npm run preview
```

Then open http://127.0.0.1:5173. Stop it with Ctrl+C.

### As a real Windows app

You need these once:

1. [Node.js](https://nodejs.org) (LTS)
2. Rust: install from https://rustup.rs
3. Microsoft C++ Build Tools ("Desktop development with C++")
4. WebView2 is already on Windows 10 and 11

Then:

```powershell
cd app
npm install
npm run tauri dev      # opens the app window, rebuilds when you save
npm run tauri build    # makes the installer .exe
```

The installer lands in `src-tauri\target\release\bundle\nsis\`.

## How the code is laid out

```
app/
  public/            index.html, styles.css, logo (copied as-is)
  src/               TypeScript for the UI
    main.ts          draws the sidebar + current screen, handles clicks
    actions.ts       what each button does
    store.ts         the app's data in one place
    mock.ts          SAMPLE data (checks and fixes copy fps-booster.ps1)
    ui.ts            html`` helper that escapes text (stops XSS)
    views/           one file per screen
    components/      score ring, charts, switches, badges
  src-tauri/         Rust side: opens the window, later runs the script
  scripts/           build copy step and the local preview server
```

There's no framework (React, Vue). The UI is plain TypeScript that builds HTML strings, so you can follow every step from click to screen.

## Security choices worth knowing

- **Content Security Policy.** The app only loads scripts, styles and images that ship with it. Injected code from anywhere else is blocked.
- **Escaping by default.** The `html` helper in `src/ui.ts` turns `<` into `&lt;` and so on for every value, so text from a scan can't become code.
- **Tauri commands.** The web page can only call Rust functions we list in `src-tauri/src/main.rs`. It can't run any program it wants.
- **Preview server** only listens on 127.0.0.1 and blocks path traversal (`/../../file`).

## Not tested yet

- Not run on Windows. The web UI was built and checked on Linux. The Rust/Tauri side was written but not compiled, because the build machine couldn't download Rust packages.
- No screenshot was taken, because no browser was available on the build machine.

## Next steps

1. Add a `-Json` option to `fps-booster.ps1` so it prints results the app can read.
2. Add a `run_scan` command in `src-tauri/src/main.rs` that runs the script with `-ScanOnly -Json`.
3. Swap the sample scan in `src/actions.ts` for `invoke('run_scan')`.
4. Same for fixes, Undo, Game mode and live stats.
5. Real fps capture for Before & after (for example Intel PresentMon).
