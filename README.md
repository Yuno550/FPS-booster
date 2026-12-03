# TweakHawk (FPS-booster)

A free, open-source FPS booster for Windows. It checks your PC for the settings that cost fps, explains each one in plain words, and fixes them only with your OK. Every change is backed up first, and **Undo** puts it all back.

> **Early days.** The app builds and passes its tests on Windows in GitHub Actions, but it hasn't been tried on many real PCs yet. Run a check first and read it before you apply anything. Bug reports are very welcome.

## What it does

- **Checks your PC** (read only): power plan, Game Mode, Game Bar capture, GPU driver age, RAM speed and channels, startup apps, temp files, disk space and SSD TRIM, screen refresh rate, Windows 11's optimizations for windowed games and more. You get a score out of 100.
- **Checks the hardware too** (read only): whether your screen is plugged into the graphics card, how many PCIe lanes the card gets, Resizable BAR, RAM left at its default speed, your screen's own top refresh rate and variable refresh, and Memory Integrity (shown, never changed). On Ryzen 9 X3D chips with two core groups (like the 7950X3D) it keeps Windows' Balanced plan and Game Bar on, because AMD's driver needs them to put games on the cache cores.
- **Knows what kind of PC it is:** desktop, laptop or gaming laptop, and whether there's a graphics card at all. Laptops get battery, power mode and cooling advice. Gaming laptops get "make games use the graphics card". PCs with only built-in graphics get their own advice and in-game settings.
- **Fixes with your OK:** pick the fixes you want. Old values are saved first, and Undo restores them. You can also make a Windows restore point first.
- **See it before it changes:** every fix and GPU preset has **What will this change?**, which lists each registry value, power plan, power setting or driver setting it touches, as it is now and as it will be, and says when a fix needs a restart or sign-out. Opening it only reads.
- **Mouse and USB:** opt-in, undoable fixes to turn off Enhance pointer precision (mouse acceleration) and USB selective suspend. The USB screen also warns when a 4000 or 8000 Hz mouse runs on a CPU with 12 threads or fewer. TweakHawk can't change the mouse's own rate.
- **Try it and test:** settings that help some PCs and hurt others, like hardware-accelerated GPU scheduling, are never picked for you. Turn one on, restart, run the fps test, and Undo if it's worse.
- **GPU shader cache cleanup:** removes only cache files older than a day from DirectX's, NVIDIA's and AMD's own folders. Games rebuild them, and like temp files this can't be undone, so it's never picked for you.
- **Checked, not assumed:** after each change, TweakHawk reads the setting back from Windows (or the NVIDIA or AMD driver). A fix only counts as applied when Windows shows the new value. If it didn't take, the app says so. Undo is checked the same way.
- **Graphics mode (GPU presets):** Most fps, Balanced and Best looks for NVIDIA and AMD cards, applied for you and undoable.
- **Game mode:** one switch before you play. It uses the fastest power plan and runs launchers and cloud sync apps in Windows' efficiency mode (browsers too when a game profile turns it on, so a browser game is never slowed), so the game gets the CPU first (Microsoft measured 14% to 76% faster response for the app in front on a busy PC). If RAM is tight, it also trims those apps' memory once. Chat, voice and music apps are left alone, and everything goes back when you turn it off.
- **Game profiles:** turn a preset on when a game starts and back off when it closes. On laptops with built-in graphics and a graphics card, a profile can also make Windows run that game on the card. The Presets screen lists each game TweakHawk set this way, with **Put back** for each one.
- **Crash-safe Game mode:** if TweakHawk closes without turning Game mode off (a crash or a power cut), it offers to put the power plan and background apps back next time it opens.
- **Real fps test:** average fps, 1% and 0.1% lows and stutter spikes (frames that took over twice as long as usual), measured with Intel's free PresentMon tool.
- **Compare two tests:** name your tests (Baseline, After Most fps) and see them side by side. Changes under 3% are marked too close to call, and it warns when the game, test length or graphics driver differ.
- **What held fps back:** with PresentMon 2, each test says whether the graphics card or the CPU was the likely limit, or vsync or a frame cap. During the test it also reads NVIDIA's heat and power slowdown reasons and the AMD card's hottest spot. Each test saves the preset, the fixes that were on and the driver version, never the PC's name.
- **Start with Windows (optional):** off by default. Turning it on asks first, adds TweakHawk to your own account's startup list (backed up, so Undo all takes it off) and starts it hidden in the tray.
- **Tray icon:** open TweakHawk, revert every change in one click, or quit. Turn on **Keep running in the tray when closed** so game profiles keep working with the window closed. Opening TweakHawk a second time brings the open window forward.
- **Share game profiles:** **Copy to share** puts your profiles on the clipboard as short text with only game file names, presets and switches. **Add shared profiles** reads a friend's text, shows what it would add, and adds nothing until you press Add.
- **Game guides** from the community, each with sources.

## How it's different from other FPS boosters

- **It never closes your apps.** Some boosters end processes to "free up RAM", which can kill OBS, Discord or your game launcher mid-session. TweakHawk only lowers background apps' priority while Game mode is on, then puts it back.
- **No RAM cleaner on a timer.** Emptying memory every few seconds makes Windows load it all back and causes stutter. TweakHawk trims once, only when RAM is actually tight.
- **It measures instead of promising.** Run the fps test before and after, and you see the real change, even when it's small.
- **Everything comes back.** Each change is backed up first and Undo restores the exact old values.
- **Only settings Windows documents.** No registry "debloat" packs, no network tweaks that do nothing, no disabled services.
- **No account, no ads, no internet.** The code is open, so anyone can check what it does.

## What it never touches

- BIOS, overclocking, XMP or EXPO, Resizable BAR (explained only)
- Windows Defender, Memory Integrity or any other security feature (explained only)
- Windows services, and nothing that turns off Windows Update. Its one Windows Update setting is optional and can be undone: stop sharing updates with other PCs
- "Debloat" registry tweaks
- The internet: the app downloads nothing

## Install

1. Open [Releases](../../releases) and download `TweakHawk_x.y.z_x64-setup.exe`.
2. Check the file against `SHA256SUMS.txt` on the same page if you like. In PowerShell, in the folder with the installer: `Get-FileHash .\TweakHawk_x.y.z_x64-setup.exe -Algorithm SHA256` (or `certutil -hashfile file.exe SHA256` in Command Prompt). The code must match the one listed for that file. TweakHawk's Settings > Safety shows the same steps.
3. Run it. The installer isn't code-signed yet, so Windows SmartScreen may say "Windows protected your PC". Click **More info**, then **Run anyway**.

Some fixes and the fps test need administrator: right-click TweakHawk and pick **Run as administrator**. Do this only if your own Windows account is an administrator. If Windows asks for a different account's password, TweakHawk runs as that account and changes its settings, not yours.

The original PowerShell script, `fps-booster.ps1`, is still here and does the check and fixes without the app. See [the script section](#the-powershell-script).

## Help make it better

- **Found a bug?** Open an issue with the bug form and paste the text from **Settings → Copy my report**. It has your PC type, parts and check results, not your PC's name.
- **Want to code, translate or add a game guide?** Read [CONTRIBUTING.md](CONTRIBUTING.md).
- **Found a security problem?** Report it privately, see [SECURITY.md](SECURITY.md).

How the app is built (Tauri 2, a Rust core and TypeScript screens) is in [app/README.md](app/README.md).

## For maintainers: releases

1. Set the same version in `app/package.json`, `app/src-tauri/tauri.conf.json`, both `Cargo.toml` files and `app/src/version.ts`.
2. Push a tag like `v0.2.0`. The release workflow checks the version, runs the tests, builds the installer and makes a **draft** release with `SHA256SUMS.txt`.
3. Read the draft, then publish it on GitHub.

### Signing and auto-update (not set up yet)

Both need secrets only the project owner should hold, so they aren't in the code:

- **Code signing** stops the SmartScreen warning. It needs a code-signing certificate. Some services sign open-source projects for free. Once you have one, add it as repository secrets and set `bundle.windows` signing in `tauri.conf.json` as the Tauri docs describe.
- **Auto-update** uses Tauri's updater plugin. Make a key pair with `npx tauri signer generate`, keep the private key as a repository secret, put the public key in `tauri.conf.json`, and have the release workflow upload the update files. The app then checks GitHub Releases for updates. Until then, people update by downloading the new installer.

## The PowerShell script

`fps-booster.ps1` does the check and fixes from the command line, with the same backup file as the app, so either one can undo the other's fixes. GPU presets, driver panel changes and Game mode's background apps are put back only by the app's Undo; the script's `-Undo` says so when any are waiting.

```powershell
Set-ExecutionPolicy -Scope Process Bypass
.\fps-booster.ps1 -ScanOnly
```

| Option | What it does |
| --- | --- |
| `-ScanOnly` | Check and show the report. No questions, no changes. |
| (none) | Check, then offer fixes with a `y/n` for each one. |
| `-LowEnd` | Also offers visual effects, transparency and background app fixes, and prints in-game tips for weaker hardware. |
| `-Undo` | Restores every setting saved in the backup file (not GPU presets or Game mode's background apps: use the app's Undo for those). |
| `-BackupPath <file>` | Use a different backup file. |

Temp file cleanup is the one fix that can't be undone. It only removes files older than a day from your own temp folder, and it asks first.

## License

MIT. See [LICENSE](LICENSE).
