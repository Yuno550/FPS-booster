# Changelog

All notable changes to TweakHawk are listed here, newest first. Versions follow [Semantic Versioning](https://semver.org/).

## [0.1.0-beta.1] - Unreleased

The first public build of TweakHawk. It's a beta: it passes its tests on Windows in GitHub Actions, but it hasn't been run on many real gaming PCs yet.

### Check your PC (read only)

- **Check my PC** looks at the power plan, Game Mode, Game Bar capture, startup apps, background apps, temp files, disk space and SSD TRIM, screen refresh rate, GPU driver age, RAM speed and channels, and more, and gives a score out of 100.
- Each setting shows **On**, **Off** or **Couldn't verify**, with a **How we checked** note. A setting Windows didn't report is never guessed as Off, and you can ignore a check you don't care about.
- Hardware checks: whether your screen is plugged into the graphics card, the card's PCIe lanes, Resizable BAR, RAM left at its default speed, your screen's top refresh rate and variable refresh, and Memory Integrity (shown, never changed).
- Knows whether it's on a desktop, a laptop or a gaming laptop, and whether there's a graphics card, and gives advice that fits.
- A background noise list shows what's running besides Windows and what can wake up while you play.
- Where it finds OneDrive, a tip says how to unlink and uninstall it yourself in Windows Settings if you don't use it. An **Open Installed Apps** button opens that Settings page, and only that page. TweakHawk never uninstalls it or touches your files.

### Fix it, only with your OK

- Every fix is labelled Safe, Optional or Advanced. Advanced fixes are never picked for you.
- **What will this change?** previews every value a fix or preset touches before anything changes.
- Every change saves the old value first, is read back from Windows, and comes back with **Undo all**. **Settings > History** lists each change, with **Put back** for one change at a time.
- Optional Windows restore point before fixes.
- Fixes include the power plan, Game Mode, Game Bar capture, startup apps, Widgets, Windows tips and ads, mouse acceleration, USB selective suspend, Wi-Fi power saving, Fast Startup, hibernation and the Ultimate Performance plan (both desktops only), Accessibility shortcut hotkeys, the older Copilot sidebar, Recall snapshots, and sharing Windows updates with other PCs.
- **Clean up** removes old temp files, GPU shader caches and game launcher caches. These can't be undone, so they're never picked for you.
- **Recovery Kit:** export a folder with a copy of your backup and a double-click Undo script.

### Graphics

- **Graphics mode** presets (Most fps, Balanced, Best looks) for NVIDIA and AMD cards, with their own backup and Undo.
- **Driver panel:** the NVIDIA and AMD driver settings that matter most for games, changed one at a time, each with **Put back**.
- **Game profiles** turn a preset on when a game starts and off when it closes. On laptops with two GPUs, a profile can make Windows run that game on the graphics card.

### Measure, don't guess

- **fps test** with Intel's free PresentMon: average fps, 1% and 0.1% lows, and stutter spikes.
- **Compare two tests:** says **Keep** only when the gain is beyond run-to-run noise, and otherwise offers **Revert** for just the changes made between the tests.
- **Stutter Autopsy** lists what was going on near each hitch, such as heat, video memory or a busy app.
- **What held fps back** says whether the graphics card or the CPU was the likely limit.

### While you play

- **Game mode:** one switch for the fastest power plan, with launchers and cloud sync apps running in Windows' efficiency mode. Everything goes back when you turn it off. If TweakHawk closed during Game mode, it offers to put things back the next time it opens.
- While a game with a profile runs, TweakHawk stops its own readings and animations so it costs next to nothing.
- **My saved good setup** (Drift Guard): tells you when Windows Update or a driver install changes a setting back, and can restore it.
- Optional start with Windows, a tray icon, and shareable game profiles.

### Safety

- Works fully offline, with no account, no ads, no telemetry and no kernel drivers.
- Never touches Windows Defender or other security features, Windows services, the BIOS, overclocking, or XMP and EXPO, and never turns off Windows Update.
- Never closes your apps and never claims an fps gain it hasn't measured.
- `fps-booster.ps1`, the PowerShell version, shares the same backup, so either one can undo the other's fixes.
- **Copy my report** makes a bug report with your PC type, parts and check results, without your PC's name.

### Fixed before release

- Undoing from the Recovery Kit no longer writes your PC's name into the kit's backup copy.
- Built-in Intel Arc graphics on laptops is no longer treated as an Arc graphics card, and the newer built-in Arc B370 and B390 are recognised.
- Exporting the Recovery Kit works when OneDrive syncs your Documents folder, and still refuses a folder that a link or junction points somewhere else.
- The Copilot and Recall fixes now say that Undo needs administrator too, and Undo tells you how to finish when it couldn't put them back.
- Clearer wording in **Settings > History**.

### Known limits

- The installer isn't code-signed yet, so Windows SmartScreen warns about it. Check the download against `SHA256SUMS.txt` before running it.
- No automatic updates yet: download the new installer to update.
- Only English for now.
