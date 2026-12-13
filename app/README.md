# TweakHawk

The desktop app for the FPS booster. The scan and fixes from `../fps-booster.ps1` now live in Rust, inside the app. The screens stay in TypeScript and call the Rust side.

In a normal browser (`npm run preview`) there's no Rust side, so the app shows sample data and never changes anything. Inside the Windows app it reads and fixes the real PC.

**Read "What was tested" below before trusting it on your PC.** The Windows part runs and passes live tests on GitHub's Windows machines, but it has never been run on a real gaming PC.

## Screens

Nine screens, so there's never much to hunt for. The first time the app opens, a welcome card explains it in one sentence with a single **Check my PC** button.

| Screen | What it shows |
| --- | --- |
| Home | Your score with one plain sentence about it, a **See fixes** button, Game mode switch, live CPU and memory, the problems found (passed checks hidden until you ask) |
| Fixes | Three groups: **Recommended** (safe, picked for you), **Optional** (read first), **Do it yourself** (BIOS, drivers and laptop settings, explained but never applied by the app) |
| Graphics mode (GPU presets) | Most fps, Balanced and Best looks for NVIDIA and AMD, the **driver panel** (each NVIDIA Control Panel or AMD Software setting, one by one), in-game settings (with extra advice for built-in graphics), **Game profiles**, and community **Game guides** |
| USB ports | Every mouse and keyboard, where it's plugged in, and a badge: **Right port**, **Good** or **Move it**, with a **Refresh** button |
| Background apps | What Chrome, Discord, Edge, Steam, Spotify and Wallpaper Engine cost right now, the browser and Discord settings TweakHawk can change for you with Undo, and the steps for the ones only the app itself can change |
| Storage Map | A drive's folders as a ranked list and a map of tiles by games, caches, media and Windows, with drill-down, a trail back, **Look closer** and **Open in File Explorer**. Read only |
| System Status | Live health, CPU, graphics card, memory, drives and network cards with 60 second lines, the top 15 programs, and SSD health |
| Results | The real fps test (Intel PresentMon), your past tests, and your score over time |
| Settings | Switches, **Undo all changes**, restore point, this PC's specs and **Copy my report** |

## Desktop, laptop or gaming laptop

The scan reads the case type Windows reports (SMBIOS chassis type), whether there's a battery, and the graphics chips. That gives three kinds of PC, and the advice changes with each:

- **Desktop PC:** warns when the screen cable is in the motherboard instead of the graphics card.
- **Laptop:** warns when it's on battery or battery saver, and gives cooling and power mode tips.
- **Gaming laptop:** the same, plus making sure games use the graphics card (Windows Graphics settings, and the maker's MUX or "dGPU only" mode).
- **No graphics card (built-in graphics):** treats one RAM stick as a big problem, since built-in graphics uses system RAM, and gives in-game advice: 720p or 900p, XeSS or FSR, low presets, a frame cap.

Settings has **Preview another PC** in the browser preview, to see each one with sample data.

## Look

Dark glass, written from scratch for TweakHawk:

- **The stage:** your near-black `#02070A`, with a soft blue light from the top, a faint pink one from the bottom corner and a little film grain so the dark doesn't band.
- **Panels:** frosted glass, a see-through fill with a thin rim that's brighter on top.
- **Screen tabs:** the active one is a raised glass pill under a small beam of light.
- **Main button:** lit blue glass with a light that runs round its edge every 5 seconds, in white, orange and pink.
- **Live numbers:** the score ring, meters, chart lines and status dots glow softly in their color.
- **Layout:** still the Apple System Settings pattern, big page titles, grouped lists with the label on the left and the control on the right, one main button per screen, plain words.

The ideas came from looking at free dark glass dashboard designs. No code, prompts or files from anywhere else are in the app.

It stays light next to games: no blur on panels (the stage behind them is still, so a see-through fill looks the same), and only the button light and page fades move.

Your colors only appear where they mean something: blue (`#3FB8F2`, a lighter shade of Electric Blue `#0297DE` so it's readable on dark) for the main button, switches and good news; Cantaloupe Orange `#FC734D` for "could be better"; Hot Pink for "slowing games". The score ring turns blue, orange or pink depending on the score.

Spacing uses a 4px grid and text uses six sizes (12, 13, 15, 20, 30, 48), all set as variables at the top of `public/styles.css`. Motion is small and quick: the score counts up, screens fade in, buttons and switches react to presses, and the main button's light runs round. All of it turns off with **Reduce motion** or the Windows animation setting.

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
| `make_restore_point` | Makes a Windows restore point before fixes, when that setting is on. Needs administrator. |
| `apply_preset`, `undo_preset` | GPU presets, with the old driver settings saved first. |
| `driver_panel`, `driver_set`, `driver_put_back` | The driver panel: reads each setting, changes one (old value saved first, then read back), puts one back. |
| `running_games` | Which of your game profile programs are running (for game profiles). |
| `presentmon_status`, `open_tools_folder`, `fps_test` | The real fps test with Intel PresentMon. |
| `start_with_windows_status`, `set_start_with_windows` | Start with Windows: reads your startup list, or adds or removes TweakHawk's own line (old value saved first, then read back). |
| `set_close_to_tray`, `started_in_tray` | The tray: closing hides the window when that setting is on; started from Windows, the window stays hidden. |

Same safety rules as the script:

- Scanning only reads. Each fix asks first (you switch it on).
- The backup goes in `%LOCALAPPDATA%\FpsBooster\backup.json` before anything changes. It's the same file the script uses, so the script's `-Undo` and the app's Undo can each undo the other's changes.
- If the backup file is damaged, no fix runs.
- Driver updates and XMP are explained only. The app never applies them.
- Never touches BIOS, Windows Defender or services, never turns off Windows Update, and downloads nothing. Its one Windows Update setting, stop sharing updates with other PCs, is optional and has Undo.
- Temp cleanup only deletes files older than a day, only inside your own temp folder, and never follows links out of it.
- GPU shader caches aren't cleanup: games need them to run without stutter. Resetting them is an Advanced fix that waits for a second box, for a cache that went bad.

### CPU heat

Windows has no safe way to read CPU heat by itself. The apps that show it load a kernel driver: WinRing0, which Microsoft Defender flags as a known vulnerability (CVE-2020-14979), or newer ones like PawnIO, a general purpose hardware driver. TweakHawk installs no drivers, so it borrows the number instead. While one of these is open, Home shows CPU heat and names the app it came from:

- **HWiNFO**, with Shared Memory Support on in its settings.
- **LibreHardwareMonitor** or **Open Hardware Monitor**, which list their sensors in WMI.

TweakHawk only reads what those apps already share. It doesn't start, install or change them, and the CPU heat box goes away when they close.

**FACEIT players:** LibreHardwareMonitor and FanControl now read sensors through the PawnIO driver, and FACEIT's anti-cheat has blocked PawnIO. With either app on your PC, FACEIT may not start. Check FACEIT's list of blocked drivers before you install a monitor app. When the scan finds FACEIT and one of those apps, it shows a "FACEIT and PawnIO" row that only says so. TweakHawk never changes or removes any of them, and still installs no drivers. Windows' own thermal zone reading (MSAcpi_ThermalZoneTemperature) isn't used: it is usually a motherboard sensor, often missing or stuck at one value. Graphics card heat needs none of this: it shows when the card's driver reports it to Windows, the same as Task Manager.

**Anti-cheat ready check:** when FACEIT, Riot Vanguard (VALORANT, League of Legends), Battlefield 6 or Call of Duty is installed, the scan shows one "Anti-cheat: <name>" row each. Each line says Ready, Not ready or Couldn't verify for what that anti-cheat asks for: TPM 2.0 (Win32_Tpm, which Windows lets only admins read), Secure Boot, VBS and Memory Integrity (Win32_DeviceGuard), and IOMMU (DMA protection in Win32_DeviceGuard's AvailableSecurityProperties). Riot asks for TPM 2.0 and Secure Boot only on Windows 11. The rows cost no points and have no fix: TweakHawk only reads these, gives the steps to turn each one back on, and never tells anyone to turn them off. The makers' lists were checked in Dec 2026 and change often, so each tip says who says so. The PowerShell script doesn't have these rows.

### USB ports

The USB ports screen lists each mouse, keyboard and wireless receiver and says whether it's in a good port. It only reads, the same way Device Manager's "Devices by connection" view does, and asks each USB hub what speed its devices run at and how often they ask to be read.

- **Right port:** straight into a port run by the Intel or AMD controller on the motherboard, with nothing busy beside it.
- **Good:** fine, with one small thing: the port is on an extra chip (like ASMedia), or a webcam, capture card or USB drive shares the controller.
- **Move it:** it goes through a hub (a monitor's ports, a desk hub, a keyboard's own port), which adds a step and shares bandwidth.

Windows knows the controller and port number, not which hole on the case that is. So the screen shows where each device is now: move it, press **Refresh**, and the badge updates and says what changed. It can't measure the real delay from a click to the screen; that needs a camera or a special tester. The rules are in `core/src/usb.rs`.

### Background apps

The Background apps screen is for the apps you leave open while you play. A meter adds up each app's memory, CPU and graphics card use every 2 seconds while the screen is open, and only reads.

- **Chrome and Edge:** Memory Saver and sleeping tabs (idle tabs go to sleep), and graphics acceleration off. These are browser policies under `HKLM\SOFTWARE\Policies`, so they need admin, and Chrome and Edge show "Managed by your organization" while one is set. Each one is backed up first, read back after, and has its own Undo; **Undo all changes** puts them back too. Turning graphics acceleration off asks first, because it moves the work to the CPU.
- **Discord:** hardware acceleration off, written to Discord's own `settings.json`, only while Discord is closed (quit it from the tray first). The file is backed up first and read back after, and Undo puts the old value back.
- **Wallpaper Engine:** a Settings switch has Game mode pause it while you play and start it again after, only if TweakHawk was the one that paused it.
- **Steam, Spotify and the rest of Discord:** a short list of steps to do in the app itself, which you can tick off.

What this screen never does: it never closes or pauses Chrome, Discord or Spotify, never changes Discord's app files or your Discord account, and never changes Chrome's own settings files. Discord stays off Game mode's efficiency list, so voice stays smooth. The rules are in `core/src/bgapps.rs`. The PowerShell script doesn't have this screen, but its `-Undo` puts back the browser policies the app set.

### Driver panel

Under the presets, the Presets screen lists the NVIDIA Control Panel or AMD Software settings that matter most for fps, each with the value your driver has now, a few choices and the one TweakHawk suggests for your PC. Pick a choice and only that setting changes.

- **NVIDIA:** Power management mode, Low Latency Mode, Max Frame Rate, Vertical sync, Texture filtering quality, Preferred refresh rate, Shader Cache Size, Threaded optimization.
- **AMD:** Radeon Chill, Anti-Lag, Boost, Frame Rate Target Control, Wait for Vertical Refresh, Enhanced Sync, Image Sharpening.

Same rules as the presets: the old value goes in `gpu-backup.json` first, the new one is read back from the driver before it counts as done, **Put back** restores one setting, and Undo restores them all. Changing a preset's setting by hand means that preset isn't shown as on any more. Shader Cache Size, Threaded optimization and Enhanced Sync are panel only, so switching presets never touches them. Every id and value comes from NVIDIA's `NvApiDriverSettings.h` and AMD's ADLX `I3DSettings.h`; settings without a documented value, like Low Latency Mode "Ultra", are left out. The rules are in `core/src/driver_panel.rs`.

### Start with Windows and the tray

**Start with Windows** is off by default. Turning it on asks first, then writes one line to your own account's startup list (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, no administrator needed). The line is still named `FrameForge`, the app's old name, so Undo and older copies keep finding it. The old value is saved to `backup.json` first, so **Undo all changes** and the script's `-Undo` both take it off again, and the line is read back before it counts as done. Turning it off in Settings puts back what was there before. TweakHawk never changes Task Manager's own on/off switch for it; when that's off, Settings says so. The scan never offers to turn TweakHawk's own line off: that's this switch's job.

Started from that line (`--tray`), the window stays hidden in the tray and the startup check waits until you open it. With game profiles, the check runs a minute later anyway, because profiles need the presets it reads. The tray menu has **Open TweakHawk**, **Revert all now** (the same Undo all as Settings) and **Quit TweakHawk**. **Keep running in the tray when closed** is off by default. A second copy of TweakHawk brings the open window forward and closes.

### Shared game profiles

**Copy to share** puts JSON like `{"tweakhawk":"profiles","version":1,"profiles":[{"exe":"cs2.exe","preset":"maxfps","gameMode":true}]}` on the clipboard. Only the game file name, the preset and the two switches go in: no folder paths, PC names or hardware IDs. **Add shared profiles** reads pasted text, refuses any name with a folder path or drive letter, drops keys it doesn't know, reads 50 at most, and shows a preview. Nothing is added until you press Add. The rules are in `src/share.ts`.

### Not built yet

- Translations beyond English. The setup is in `src/i18n/`; the frame, welcome card and Settings use it so far, and the other screens still need moving over.
- Signed installer and auto-update. These need the project's own code-signing certificate and update key. See the root README.

### What will this change?

Each fix and GPU preset can open a list of the exact settings it touches: the registry value, power plan GUID, power setting or driver setting, its value now and after, and whether it needs a restart. The registry lines come from one list in `core/src/preview.rs` that the Windows code also applies from, so the preview can't drift from what really changes. Building it only reads. Preset lines take their value now from the driver panel read.

### Try it and test

Some settings help one PC and hurt another. Hardware-accelerated GPU scheduling is the first one. It's offered only when Windows says the driver supports it and it's off, it's never picked for you, it needs admin and a restart, and Undo puts the old value back. TweakHawk's Undo may only write that one machine-wide value (`HwSchMode`, 1 or 2), and the script follows the same list.

### Game mode after a crash

While TweakHawk runs, `%LOCALAPPDATA%\FpsBooster\running.txt` holds its process id, and a normal close removes it. If the next start finds the file from a process that's gone and Game mode still on, Home offers **Put it all back**, which turns Game mode off the usual way.

### Game profiles

On the Graphics mode screen, add a game's program name (like `cs2.exe`) and pick a preset. While TweakHawk is open it checks every 5 seconds. When the game starts it turns the preset on (and Game mode, if you switched that on for the game). When the game closes it puts back the preset you had before, or undoes it if you had none.

### Real fps test

TweakHawk doesn't download anything, so the test uses [Intel PresentMon](https://github.com/GameTechDev/PresentMon/releases) (MIT license) that you put in the tools folder yourself (`%LOCALAPPDATA%\FpsBooster\tools`, Results has a button that opens it). It records the game for 30, 60 or 120 seconds and shows the average fps and the worst 1%. PresentMon needs TweakHawk to run as administrator, or your account in the Performance Log Users group.

**Straight to the screen:** each test counts the frames whose PresentMode was a hardware flip (straight to the screen) against those Windows' compositor passed on, which adds lag (`fps.rs` `fast_path`). Compare shows the change in points, under 5 points is too close to call.

**Windows update tracker:** each test saves the Windows build (`CurrentBuildNumber.UBR`) and, read on its own thread before recording, the newest update Win32_QuickFixEngineering lists (`winver.rs`). That can be a .NET update, so it's only named; Compare goes by the build. When the build changed between two tests of a game with the same preset, fixes and driver, and the newer one was slower, Compare says Windows changed and points to a newer driver and Microsoft's release health page. A short list of updates players reported trouble with ships in `src/winUpdates.ts`, each with who said so. Keep or Revert is unfair across a Windows change, on both sides (`runs::proof` and `compare.ts proofFor`). Nothing here pauses, removes or installs updates.

**Cool and quiet:** `src/coolCap.ts` takes the most recently tested game with something to say, finds its capped tests (the cap or vsync diagnosis, or very even frames while the card had room) and holds each against its newest uncapped test of the same game, driver and frame generation. A cap is smooth when its 1% low is within 3% and input lag isn't clearly worse. It shows the lowest smooth cap with the graphics card's peak temperature and use, or a cap to try 10% above the 1% low. With frame generation on, it suggests no cap that would take the fps the game makes itself under 60. TweakHawk sets no cap itself.

### Storage Map, System Status and SSD health

- **Storage Map:** `core/src/storage_walk.rs` walks a drive through a small `Lister` trait, so the walk is tested without Windows. It keeps the tree in memory, sizes each folder, and stops at a set depth; **Look closer** reads one deeper folder later and grafts it in. `core/src/treemap.rs` lays the tiles out with the squarified method (Bruls, Huizing and van Wijk), in a 0 to 1 box, written for TweakHawk. The Windows side (`platform/windows/storage_scan.rs`) runs on its own thread, can be stopped, skips reparse points (junctions and links) and counts OneDrive's online-only files as zero. The screen only gets folder numbers, never paths, and **Open in File Explorer** (`reveal.rs`) checks the path again before it opens Explorer. Nothing here deletes.
- **System Status:** `core/src/vitals.rs` works out network speed and sorts and tags the top 15 programs; `platform/windows/vitals.rs` reads them. The screen reads network every second and programs every 2 seconds, only while it's open, and stops in Gaming Mode and while the window is hidden. Reduce motion keeps the numbers but turns off the movement.
- **SSD health:** `core/src/ssd_health.rs` judges temperature, wear and media errors from `MSFT_StorageReliabilityCounter` through WMI. Some values need admin, and a value Windows doesn't give stays Unknown, never zero.
- **Old installers:** `core/src/installers.rs` picks .exe, .msi and .iso files older than 14 days in the top of Downloads; `platform/windows/installers.rs` moves only the ticked ones with `SHFileOperationW` and `FOF_ALLOWUNDO`, so they go to the Recycle Bin, and Windows warns first if one is too big for it.

## How the code is laid out

```
app/
  public/            index.html, styles.css, logo (copied as-is)
  src/               TypeScript for the UI
    main.ts          draws the sidebar, current screen and status bar, handles clicks
    actions.ts       what each button does (real path and sample path)
    backend.ts       the bridge to the Rust commands
    store.ts         the app's data in one place
    mock.ts          SAMPLE data for the browser preview
    ui.ts            html`` helper that escapes text (stops XSS)
    samplePreview.ts SAMPLE "What will this change?" lines for the preview
    profiles.ts      game profiles (watches for a game, turns a preset on and back)
    report.ts        Copy my report (no PC name in it)
    i18n/            the app's text, per language
    communityGuides.ts  made at build time from ../presets/community/
    views/           one file per screen
    components/      score ring, charts, switches, badges
  src-tauri/
    core/            frameforge-core: the rules (checks, score, fixes, backup
                     format, Undo plan, safe temp cleanup). Plain Rust, tested.
    src/main.rs      the commands the screens can call
    src/platform/
      windows/       reads the registry, WMI and powercfg, and makes the changes
      other.rs       stand-in for Mac and Linux (the app shows sample data)
  scripts/           build steps (community guide check, copy) and the local preview server
```

There's no framework (React, Vue). The UI is plain TypeScript that builds HTML strings, so you can follow every step from click to screen.

## Security choices worth knowing

- **Content Security Policy.** The app only loads scripts, styles and images that ship with it. Injected code from anywhere else is blocked.
- **Escaping by default.** The `html` helper in `src/ui.ts` turns `<` into `&lt;` and so on for every value, so text from a scan can't become code.
- **Tauri commands.** The web page can only call Rust functions we list in `src-tauri/src/main.rs`. It can't run any program it wants.
- **Preview server** only listens on 127.0.0.1 and blocks path traversal (`/../../file`).

## What was tested

| Part | Status |
| --- | --- |
| `core` (rules, score, backup, Undo plan, temp and shader cache safety, device type, presets, previews, PresentMon reader, stutter spikes, CPU or GPU limit, heat and power notes, run tags, game profile matching, USB, startup line) | Compiled and tested: 166 tests pass |
| Windows structs (display, power status, process list, NVIDIA and AMD) | Size and layout tested against Microsoft's and the vendors' headers |
| Screens (TypeScript) | Built. `npm test` checks the screens, the report, Compare two tests, shared profiles, Start with Windows, and simulates the buttons and game profiles against a pretend Windows side |
| The full Windows app | Compiled, linted and packaged into an installer by GitHub Actions on Windows (`.github/workflows`) |
| Live on a Windows machine (GitHub's, on pushes to `main` and builds started by hand) | Scan, every safe fix, Undo all (every value back exactly), Game mode, game profile process check, install, start and uninstall all pass |
| USB ports | Rules tested with sample device trees. Live test reads the device list on GitHub's machine, which has no USB mouse or keyboard |
| Driver panel | Choices, suggestions and reading values tested with sample readings; the AMD side against a fake ADLX. Live test reads the panel on GitHub's machine, which has no NVIDIA or AMD card |
| Heat and power readings during an fps test | NVIDIA's and AMD's call numbers checked against their own headers and tested on fake drivers. The live test checks the readings change nothing on Windows. GitHub's machine has no graphics card, so real NVIDIA and AMD readings are **not tested yet** |
| Start with Windows | Live test on GitHub's machine: on, read back, the scan leaves it alone, off, then Undo all and the script's `-Undo` each take it off |
| The tray icon and its menu, starting from Windows after a real sign-in | **Not tested yet.** These need a real desktop session |
| NVIDIA and AMD settings, a real fps test, restore points, the USB ports screen with real devices | **Not tested yet.** GitHub's machine has no graphics card and no System Restore |
| Running it on a real gaming PC | **Not done yet** |

So test on a PC you don't mind fixing by hand, and run the scan before your first Apply.

To run the core tests on your PC:

```powershell
cd app\src-tauri\core
cargo test
```

## Next steps

1. Run the installer from a pull request's build on a real PC and compare the scan with `fps-booster.ps1 -ScanOnly`.
2. Try game profiles and the fps test with a real game: run a Baseline, apply Most fps, run again, and check Compare two tests and the likely limit make sense.
3. Open USB ports with a real mouse and keyboard, move one through a hub and back, and press Refresh.
4. Open Background apps with Chrome, Edge and Discord installed, try each setting and its Undo, and check the meter against Task Manager.
5. Scan C: on Storage Map and compare a few folders with File Explorer's Properties; check System Status against Task Manager and SSD health against CrystalDiskInfo.
6. Open the driver panel on NVIDIA and AMD cards, change a few settings, check the vendor's own app shows the same values, then Put back. Shader Cache Size especially: check 100 GB shows as 100 GB in the NVIDIA Control Panel.
7. Check graphics card heat on real NVIDIA, AMD and Intel cards, and CPU heat with HWiNFO and LibreHardwareMonitor open.
8. Move the other screens to `src/i18n/` and add languages.
