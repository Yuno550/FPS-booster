# TweakHawk

**A free, open-source FPS booster and PC check-up for Windows.** TweakHawk finds the Windows and driver settings that cost games performance, explains each one in plain words, and changes them only with your OK. MIT licensed, built with Rust and Tauri 2.

> **Beta.** `v0.1.0-beta.5.1` is the latest public build. It passes its tests on Windows in GitHub Actions, but it hasn't been run on many real gaming PCs yet. Start with **Check my PC**, read the results, and apply one or two fixes at a time. Bug reports are very welcome (see [the 10-minute beta test](#10-minute-beta-test)).

## What makes it different

- **Offline except for updates.** No account, no ads, no telemetry. The only time it goes online is to ask GitHub if there's a newer TweakHawk (once a day, or when you press **Check now**; you can turn it off in **Settings > Updates and what's new**). Nothing about your PC is sent, and nothing downloads until you press **Update now**.
- **No kernel drivers.** It uses Windows' own settings and the official NVIDIA and AMD driver interfaces.
- **Hands off the risky stuff.** It never touches Windows Defender or other security features, Windows services, the BIOS, overclocking, or XMP and EXPO. It never turns off Windows Update.
- **Every change is backed up, checked and undoable.** The old value is saved before anything changes. After the change, TweakHawk reads the setting back from Windows, so a fix only counts as applied when Windows shows it. **Undo all** puts everything back in one click.
- **A Recovery Kit you can keep.** Export a folder with your backup and a double-click Undo script that works even if the app is gone.
- **No promises it can't prove.** TweakHawk never claims an fps gain it hasn't measured on your PC. Run the fps test before and after to see the real difference.

## Main features

- **Check my PC:** a read-only check of power plan, Game Mode, Game Bar capture, startup apps, refresh rate, driver age, RAM, PCIe lanes, Resizable BAR and more. Each setting shows **On**, **Off** or **Couldn't verify**, plus a **How we checked** note. A setting Windows didn't report is never guessed as Off.
- **What will this change?** A preview of every registry value, power setting and driver setting a fix or preset would touch, as it is now and as it would be. Opening it changes nothing.
- **NVIDIA and AMD driver panel:** the driver settings that matter most for games, read from your driver, changed one at a time, each with **Put back**.
- **PresentMon A/B proof and Stutter Autopsy:** a real fps test with average fps, 1% and 0.1% lows, using Intel's free PresentMon (you download it yourself). Compare two tests, and TweakHawk says **Keep** only when the gain is beyond run-to-run noise. Otherwise it offers **Revert** for just the changes made between the tests. Stutter Autopsy lists what was going on near each hitch, such as heat, video memory or a busy app. It shows what lined up in time, not a proven cause. With frame generation on, the test shows the fps the game made itself beside the fps on screen, plus input lag, and Compare won't count made-up frames as a gain.
- **Did a Windows update slow my game?** Each fps test saves the Windows build. When Windows changed between two tests of a game and your settings didn't, Compare says so, names updates players reported slowdowns with, and points to a newer graphics driver and Microsoft's release health page. TweakHawk never pauses or removes updates.
- **Cool and quiet cap:** from your own tests, the lowest fps cap that kept a game as smooth as uncapped, and how much cooler the graphics card ran. You set the cap yourself in the game or the graphics app.
- **Anti-cheat ready check:** for FACEIT, Riot Vanguard, Battlefield 6 and Call of Duty, a read-only row says whether TPM 2.0, Secure Boot, VBS, Memory Integrity and IOMMU are ready. TweakHawk never changes them and never tells you to turn one off.
- **Drift Guard** (*My saved good setup* in the app): save a check while games run well. If Windows Update or a driver install changes a setting back later, TweakHawk tells you and can restore it.
- **Calm Windows:** a read-only list of the background apps running on your PC, plus optional, undoable fixes for Widgets and Windows tips and ads. It never closes your apps.
- **Storage Map:** a read-only map of what fills a drive, by games, caches, media and Windows, with **Open in File Explorer**. It never deletes anything.
- **System Status:** live CPU, graphics card, memory, drive and network cards with 60 second lines, plus the top 15 programs. Pauses while you play.
- **SSD health:** temperature, wear and media errors from Windows' own counters, no driver needed.
- **Old installers:** setup files over 14 days old in Downloads, none ticked to begin with, moved to the Recycle Bin only when you say yes.
- **Game mode with zero overhead:** one switch before you play. It picks the fastest power plan and runs launchers and cloud sync in Windows' efficiency mode, then puts both back when you turn it off. While a game with a profile runs, TweakHawk stops its own once-a-second readings and animations.

## Install and verify

1. Open [Releases](../../releases) and download `TweakHawk_0.1.0-beta.5.1_x64-setup.exe` and `SHA256SUMS.txt`.
2. **Check the download.** In PowerShell, in the folder with the installer:

   ```powershell
   Get-FileHash .\TweakHawk_0.1.0-beta.5.1_x64-setup.exe -Algorithm SHA256
   ```

   The hash must match the line for that file in `SHA256SUMS.txt`. If it doesn't, delete the file and don't run it.
3. **Run the installer.** It isn't code-signed yet, so Windows SmartScreen will probably say "Windows protected your PC". That warning means the file has no signature, not that it was scanned and found harmful. If the hash matched, click **More info**, then **Run anyway**.

Some fixes, the restore point and the fps test need administrator. Right-click TweakHawk and pick **Run as administrator**, but only if your own Windows account is an administrator. If Windows asks for a different account's password, TweakHawk runs as that account and changes its settings, not yours.

## 10-minute beta test

1. **Make a restore point.** Run TweakHawk as administrator and turn on **Settings > Safety > Make a restore point first**. Or make one yourself: search Start for "Create a restore point".
2. **Run as administrator** (right-click TweakHawk > **Run as administrator**).
3. **Check my PC.** Read the results, and look at **How we checked** on anything that seems wrong.
4. **Try 1 or 2 safe fixes.** Open **What will this change?** first, then apply. Then go to **Settings > Safety > Undo all** and check that everything comes back.
5. **Report it.** Go to **Settings > This PC > Copy my report** and paste it into a [new issue](../../issues/new/choose) with what you saw. The report has your PC type, parts and check results, not your PC's name.

## What it never touches

- BIOS, overclocking, XMP or EXPO, Resizable BAR (explained only)
- Windows Defender, Memory Integrity or any other security feature (explained only). TweakHawk will never tell you to turn off Memory Integrity, VBS or Secure Boot. When FACEIT, Riot Vanguard, Battlefield 6 or Call of Duty is installed, the scan checks whether the PC has what its anti-cheat asks for and says how to turn each one back on.
- Windows services, and nothing that turns off Windows Update. Its one Windows Update setting is optional and undoable: stop sharing updates with other PCs.
- "Debloat" registry packs, RAM cleaners on a timer, or closing your apps
- The internet, except the update check above

## Help make it better

- **Found a bug?** Open an issue with the bug form and paste the text from **Settings > This PC > Copy my report**.
- **Want to code, translate or add a game guide?** Read [CONTRIBUTING.md](CONTRIBUTING.md). How the app is built is in [app/README.md](app/README.md).
- **Found a security problem?** Report it privately, see [SECURITY.md](SECURITY.md).

What changed in each release is in [CHANGELOG.md](CHANGELOG.md).

## For maintainers: releases

1. Set the same version in `app/package.json`, `app/src-tauri/tauri.conf.json`, both `Cargo.toml` files (and `app/src-tauri/Cargo.lock`) and `app/src/version.ts`. For a pre-release like `0.1.0-beta.1`, also set `bundle.windows.wix.version` in `tauri.conf.json` to a numbers-only version (like `0.1.0.1`), because the MSI installer can't take letters.
2. Add the release to `CHANGELOG.md`.
3. Push a tag like `v0.1.0-beta.1`. The release workflow checks the version in `tauri.conf.json`, `package.json`, both `Cargo.toml` files and `version.ts`, runs the tests, builds the installer and makes a **draft** release with `SHA256SUMS.txt`.
4. Read the draft, then publish it on GitHub.

The `CHANGELOG.md` heading for the version must carry its date (`## [0.1.0-beta.1] - 2026-12-10`), not `Unreleased`: the app shows it in **What's new**, and the release workflow stops if it's missing.

### Auto-update (one-time setup)

The app and the release workflow are ready. Until the steps below are done, the app says updates aren't set up and never goes online.

1. Make the key pair once: `npx tauri signer generate -w tweakhawk-updater.key` (inside `app`). Pick a password.
2. Add two repository secrets: `TAURI_SIGNING_PRIVATE_KEY` (the whole contents of `tweakhawk-updater.key`) and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. Never commit the private key.
3. Paste the one-line contents of `tweakhawk-updater.key.pub` into `app/src-tauri/updater.pub`, under its comments.
4. The app reads `https://github.com/<owner>/<repo>/releases/latest/download/latest.json`, which only works when releases can be downloaded without signing in. So either make this repository public, or upload each release's files to a separate public repository too and set the repository variable `TWEAKHAWK_UPDATE_URL` to its `https://github.com/<owner>/<repo>/releases/latest/download/latest.json`. The release workflow builds the app with it and points `latest.json` at that repository's copy of the installer, so upload the installer, its `.sig` and `latest.json` there under the same tag.
5. Publish each release as a normal release (not a pre-release), or the app won't see it.

Each release then signs the installer and uploads `latest.json` with the CHANGELOG section as its notes.

### Code signing (not set up yet)

Code signing stops the SmartScreen warning. It needs a code-signing certificate. Some services sign open-source projects for free. Once you have one, add it as repository secrets and set `bundle.windows` signing in `tauri.conf.json` as the Tauri docs describe.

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
| `-BackupPath <file>` | Use a different backup file. The PC's name is never written into it. |

The three cleanup fixes are the only ones that can't be undone: old temp files and old crash dumps (only files older than a day, in your own folders) and emptying the Recycle Bin, which asks a second time with its size. Each one asks first.

## License

MIT. See [LICENSE](LICENSE).
