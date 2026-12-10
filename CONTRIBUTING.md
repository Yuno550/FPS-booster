# Contributing to TweakHawk

Thanks for helping. TweakHawk changes real settings on people's PCs, so the rules below matter more than code style.

## The safety rules

Every pull request has to keep these true:

1. **The scan only reads.** Nothing changes until the person presses a button.
2. **Every change is backed up first.** The old value goes into `%LOCALAPPDATA%\FpsBooster\backup.json` (fixes) or `gpu-backup.json` (GPU presets) before the new one is written, and Undo puts it back.
3. **Every fix and preset has a source.** Link the page that shows it helps (NVIDIA, AMD, Intel, Microsoft, Blur Busters, a published benchmark) in the code next to it. "Everyone says so" isn't a source.
4. **Hands off:** BIOS, overclocking, Windows Defender and other security features, Windows services, anything that turns off or blocks Windows Update, and "debloat" registry lists. Memory Integrity, XMP/EXPO and driver updates are explained only. A safe Windows Update setting that leaves updates working (like turning off Delivery Optimization upload sharing) is allowed only as an optional fix with a backup, a read-back and Undo.
5. **Nothing is downloaded** by the app.
6. **Plain words.** The app talks to people who aren't PC experts. Say what a fix does and what it costs, in one or two short sentences.

## Set up

You need [Node.js](https://nodejs.org) (LTS), [Rust](https://rustup.rs) and, for the Windows app, the Microsoft C++ Build Tools.

```powershell
cd app
npm ci   # installs exactly what package-lock.json lists
npm run preview        # screens with sample data, in a browser
npm run tauri dev      # the real app (Windows only)
```

## Tests

Run these before you open a pull request. GitHub runs them too, on Windows, for every push to `main` and whenever a maintainer starts the build by hand.

```powershell
cd app
npm run build                                          # TypeScript
npm test                                               # screens, buttons, game profiles, report
cargo test --manifest-path src-tauri/core/Cargo.toml   # rules, score, presets, backup
cargo test --manifest-path src-tauri/Cargo.toml        # Windows code against fake drivers
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets
```

These tests never change the PC they run on.

GitHub's Windows build also runs live tests that do: they scan the machine, apply every safe fix, check each change landed, run Undo all and check everything is back, then install, start and uninstall the app. They're skipped by a normal `cargo test`. Only run them yourself on a spare or virtual PC:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml live_ -- --ignored --test-threads=1 --nocapture
```

## Where things go

| You want to | Look in |
| --- | --- |
| Add or change a check, its score or its fix | `app/src-tauri/core/src/rules.rs` (rules) and `app/src-tauri/src/platform/windows/fixes.rs` (the change itself) |
| Change GPU presets | `app/src-tauri/core/src/gpu.rs` |
| Add a community preset | `presets/community/` (see the README there) |
| Change advice for desktops, laptops or PCs with no graphics card | `app/src-tauri/core/src/device.rs` |
| Change a screen | `app/src/views/` |
| Translate the app | `app/src/i18n/` (see below) |

Rules live in `frameforge-core`, which never touches Windows, so they can be tested on any computer. Put the logic there and keep the Windows layer thin.

## Translating

The app's text lives in `app/src/i18n/en.ts`. To add a language:

1. Copy `en.ts` to a new file named with the language code, for example `es.ts`, and rename `en` inside it to `es`.
2. Translate the text on the right of each line. Keep the `{name}` parts as they are.
3. Add the language to the list in `app/src/i18n/index.ts`. A language picker then shows in Settings.

Anything you leave out falls back to English.

So far the top bar, the status bar, the welcome card and Settings read their text from `en.ts`. The other screens (`app/src/views/`) still have English written in them, and the scan's check text comes from the Rust rules in English. Moving one screen's text into `en.ts` with `t()` is a good first pull request.

## Community game guides

In-game settings for a single game go in `presets/community/` as a small JSON file, with sources. The README there has the format. `npm run build` checks every guide and bundles them into the app, so the app still downloads nothing.

## Pull requests

- Keep each pull request to one change.
- Fill in the checklist in the template.
- Say what you tested and on what hardware. If you couldn't test on a real PC, say so.

## Reporting bugs

Use the bug form. Paste the report from **Settings → Copy my report**, since it has the details needed to reproduce the problem. Report security problems privately (see `SECURITY.md`).

By contributing you agree your work is shared under the MIT license in `LICENSE`.
