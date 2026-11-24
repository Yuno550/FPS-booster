# FrameForge

The desktop app for the FPS booster. The scan and fixes from `../fps-booster.ps1` now live in Rust, inside the app. The screens stay in TypeScript and call the Rust side.

In a normal browser (`npm run preview`) there's no Rust side, so the app shows sample data and never changes anything. Inside the Windows app it reads and fixes the real PC.

**Read "What was tested" below before trusting it on your PC.** The Windows part has never been compiled or run.

"FrameForge" is a placeholder name. Change it in `src/main.ts` (`APP_NAME`) and in `src-tauri/tauri.conf.json`.

## Screens

Four screens, so there's never much to hunt for. The first time the app opens, a welcome card explains it in one sentence with a single **Check my PC** button.

| Screen | What it shows |
| --- | --- |
| Home | Your score with one plain sentence about it, a **See fixes** button, Game mode switch, live CPU and memory (the preview also shows sample GPU and heat), the problems found (passed checks hidden until you ask), and a before-and-after line |
| Fixes | Three groups: **Recommended** (safe, picked for you), **Optional** (read first), **Do it yourself** (BIOS and drivers, explained but never applied by the app) |
| Results | Before and after fps for each game, a frame time chart, and your score over time |
| Settings | Grouped switches like Windows and macOS settings, **Undo all changes**, and the specs of this PC |

## Look

Based on three references:

- **Apple System Settings and Apple's design guide:** big page titles, grouped lists with the label on the left and the control on the right, one main button per screen, plain words.
- **Linear and Raycast:** near-black neutral background, thin hairline borders, gray secondary text, no glow or gradients.

Your colors only appear where they mean something: blue (`#3FB8F2`, a lighter shade of Electric Blue `#0297DE` so it's readable on dark) for the main button, switches and good news; Cantaloupe Orange `#FC734D` for "could be better"; Hot Pink for "slowing games". The score ring turns blue, orange or pink depending on the score.

Spacing uses a 4px grid and text uses six sizes (12, 13, 15, 20, 30, 48), all set as variables at the top of `public/styles.css`. Motion is small and quick: the score counts up, screens fade in, buttons and switches react to presses. All of it turns off with **Reduce motion** or the Windows animation setting.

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

## Why Rust for the logic, TypeScript for the screens

Rust now does everything that touches your PC: reading settings, scoring, applying fixes, saving the backup, Undo, Game mode and live CPU and memory. That's where Rust's checks pay off, since a mistake there changes real settings.

The screens stay in TypeScript and HTML. Tauri draws them with the WebView that's already in Windows. Rewriting them in a Rust UI library would mean redoing the whole look from scratch, for no speed gain you'd notice. The screens only draw what Rust sends back.

### What the Rust side does

| Command (called from the screens) | What it does |
| --- | --- |
| `run_scan` | Reads the PC and returns checks, score and fixes. Changes nothing. |
| `apply_fixes` | Applies only the fixes you switched on, and only the startup apps you picked. Saves the old value of every setting first. |
| `undo_all` | Puts every saved setting back from the backup. |
| `set_game_mode` | Switches to the fastest power plan, and back when you turn it off. |
| `live_stats` | CPU and memory use right now. |

Same safety rules as the script:

- Scanning only reads. Each fix asks first (you switch it on).
- The backup goes in `%LOCALAPPDATA%\FpsBooster\backup.json` before anything changes. It's the same file the script uses, so the script's `-Undo` and the app's Undo can each undo the other's changes.
- If the backup file is damaged, no fix runs.
- Driver updates and XMP are explained only. The app never applies them.
- Never touches BIOS, Windows Defender, Windows Update or services, and downloads nothing.
- Temp cleanup only deletes files older than a day, only inside your own temp folder, and never follows links out of it.

### Not built yet

- Making a restore point first (the switch in Settings is locked off).
- Game mode pausing background apps (it only switches the power plan).
- Real GPU use and temperatures on Home.
- Real fps tests on Results (still sample numbers).

## How the code is laid out

```
app/
  public/            index.html, styles.css, logo (copied as-is)
  src/               TypeScript for the UI
    main.ts          draws the sidebar + current screen, handles clicks
    actions.ts       what each button does (real path and sample path)
    backend.ts       the bridge to the Rust commands
    store.ts         the app's data in one place
    mock.ts          SAMPLE data for the browser preview
    ui.ts            html`` helper that escapes text (stops XSS)
    views/           one file per screen
    components/      score ring, charts, switches, badges
  src-tauri/
    core/            frameforge-core: the rules (checks, score, fixes, backup
                     format, Undo plan, safe temp cleanup). Plain Rust, tested.
    src/main.rs      the commands the screens can call
    src/platform/
      windows/       reads the registry, WMI and powercfg, and makes the changes
      other.rs       stand-in for Mac and Linux (the app shows sample data)
  scripts/           build copy step and the local preview server
```

There's no framework (React, Vue). The UI is plain TypeScript that builds HTML strings, so you can follow every step from click to screen.

## Security choices worth knowing

- **Content Security Policy.** The app only loads scripts, styles and images that ship with it. Injected code from anywhere else is blocked.
- **Escaping by default.** The `html` helper in `src/ui.ts` turns `<` into `&lt;` and so on for every value, so text from a scan can't become code.
- **Tauri commands.** The web page can only call Rust functions we list in `src-tauri/src/main.rs`. It can't run any program it wants.
- **Preview server** only listens on 127.0.0.1 and blocks path traversal (`/../../file`).

## What was tested

The build machine is Linux and couldn't download Rust packages (crates.io was blocked), so:

| Part | Status |
| --- | --- |
| `core` (rules, score, backup, Undo plan, temp safety) | Compiled and tested: 25 tests pass |
| Screens (TypeScript) | Built. Scripted checks pass for the preview and for the app path, using a fake Rust side |
| `src/platform/windows` (registry, WMI, powercfg, fixes) | **Never compiled against the real libraries and never run.** It was only type-checked against small stand-ins written to match the `winreg`, `wmi` and `tauri` APIs |
| The full Tauri app | Never built |

So expect a few compile errors on the first Windows build, and test on a PC you don't mind fixing by hand. Before your first real Apply, run the script's scan and compare the results.

To run the core tests on your PC:

```powershell
cd app\src-tauri\core
cargo test
```

## Next steps

1. Build on Windows (`npm run tauri dev`) and fix whatever the compiler finds.
2. Compare the app's scan with `fps-booster.ps1 -ScanOnly` on the same PC.
3. Restore point before fixes, and pausing apps in Game mode.
4. Real GPU use, temperatures and fps tests.
