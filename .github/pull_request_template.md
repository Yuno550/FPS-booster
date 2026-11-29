## What changes

Before:

After:

## Checklist

- [ ] Every new change to the PC saves the old value first and Undo puts it back
- [ ] New fixes and presets link to a source in the code
- [ ] Nothing touches BIOS, Windows Defender or services, nothing turns off or blocks Windows Update, and nothing is downloaded. Any Windows Update setting is optional, backed up, read back and undoable
- [ ] `cargo test` passes in `app/src-tauri/core` and `app/src-tauri`
- [ ] `npm run build` passes in `app`
- [ ] New text the app shows is in `app/src/i18n/en.ts`
