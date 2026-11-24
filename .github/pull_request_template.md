## What changes

Before:

After:

## Checklist

- [ ] Every new change to the PC saves the old value first and Undo puts it back
- [ ] New fixes and presets link to a source in the code
- [ ] Nothing touches BIOS, Windows Defender, Windows Update or services, and nothing is downloaded
- [ ] `cargo test` passes in `app/src-tauri/core` and `app/src-tauri`
- [ ] `npm run build` passes in `app`
- [ ] New text the app shows is in `app/src/i18n/en.ts`
