# Security

FrameForge changes Windows and graphics driver settings, so security reports matter.

## Reporting a problem

Please report it privately: open the repository's **Security** tab and choose **Report a vulnerability**. Don't open a public issue for it.

Say what the problem is, how to make it happen, and which version you used. You'll get an answer as soon as a maintainer can look at it.

## What counts

- A way for a web page, file or other program to make FrameForge change settings without the person pressing a button
- A change that Undo can't put back, or a backup that can be lost or overwritten
- FrameForge loading a driver library or other file from somewhere other than Windows' System32 folder
- Anything that touches BIOS, Windows Defender or services, or that stops Windows Update. The one Windows Update setting FrameForge may change is the optional "stop sharing updates with other PCs" fix, which has a backup, a read-back and Undo

## How the app protects itself

- The screens can only call the commands listed in `app/src-tauri/src/main.rs`.
- A Content Security Policy only lets the app load its own scripts and styles.
- All text from a scan is escaped before it's shown.
- NVIDIA and AMD driver libraries are loaded from System32 by full path.
