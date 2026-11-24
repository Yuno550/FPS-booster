# FPS-booster

Making the best fps booster for your PC.

`fps-booster.ps1` is a PowerShell script for Windows. It scans your PC for settings that cost fps, gives it a score out of 100, and then offers safe fixes one at a time.

> **Not tested on Windows yet.** The script was written and syntax-checked on Linux. Run `-ScanOnly` first and read the report before letting it change anything.

## Desktop app (preview)

The `app/` folder holds the desktop app UI (FrameForge, placeholder name). It uses sample data for now. See [app/README.md](app/README.md).

## What it does

1. **Scan (read-only).** Checks things like your power plan, Game Mode, Xbox Game Bar capture, GPU driver age, startup apps, visual effects and temp files. Prints a score out of 100. Nothing is changed.
2. **Fixes (you approve each one).** Lists each fix and asks `y/n`. Before any change, the original value is saved to a backup file at `%LOCALAPPDATA%\FpsBooster\backup.json`, so `-Undo` can put it back.

## How to run it

Open PowerShell in the folder with the script, then:

```powershell
Set-ExecutionPolicy -Scope Process Bypass
.\fps-booster.ps1 -ScanOnly
```

The first line only allows scripts for this one PowerShell window. It resets when you close it.

## Options

| Option | What it does |
| --- | --- |
| `-ScanOnly` | Scan and show the report. No questions, no changes. |
| (none) | Scan, then offer fixes with a `y/n` for each one. |
| `-LowEnd` | Also offers visual effects, transparency and background app fixes, and prints in-game tips for weaker hardware. |
| `-Undo` | Restores every setting saved in the backup file. |
| `-BackupPath <file>` | Use a different backup file. |

## What it never touches

- BIOS or overclocking
- Windows Defender or any other security feature
- Windows Update
- Windows services
- "Debloat" registry scripts
- The internet (it downloads nothing)

The temp file cleanup is the one fix that can't be undone. It only removes files older than one day from your own temp folder, and it asks first.
