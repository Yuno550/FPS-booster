// Dec 1: FrameForge is now TweakHawk. Every name a person sees changed. A few
// hidden names stay as they were, so saved settings, backups, Undo and the
// script keep working with anything made before the rename.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

const read = (...p) => readFileSync(resolve(...p), 'utf8').replace(/\r\n/g, '\n');
const conf = JSON.parse(read('src-tauri', 'tauri.conf.json'));
assert.equal(conf.productName, 'TweakHawk');
assert.equal(conf.mainBinaryName, 'TweakHawk', 'the installed program is TweakHawk.exe');
assert.equal(conf.app.windows[0].title, 'TweakHawk');
assert.equal(conf.identifier, 'com.frameforge.desktop', 'kept: the app data folder, so saved settings and history stay');

// Nothing a person reads says the old name.
assert.ok(!/FrameForge/.test(read('src', 'i18n', 'en.ts')), 'screen text');
assert.ok(!/FrameForge/.test(read('public', 'index.html')), 'page title');
for (const doc of [['..', 'README.md'], ['README.md']]) assert.ok(!/FrameForge/.test(read(...doc).replace(/frameforge[-_]core|"frameforge"|still named `FrameForge`, the app's old name/g, '')), doc.join('/'));

// Hidden names kept on purpose, the same on both sides.
const files = read('src-tauri', 'src', 'platform', 'windows', 'files.rs');
const ps = read('..', 'fps-booster.ps1');
assert.ok(files.includes('const LOCK_NAME: &str = r"Local\\FrameForgeBackup";') && ps.includes("$name = 'Local\\FrameForgeBackup'"), 'one backup lock for the app and the script');
const startup = read('src-tauri', 'core', 'src', 'startup.rs');
assert.ok(startup.includes('pub const RUN_NAME: &str = "FrameForge";'), 'Start with Windows keeps its Run line name for Undo');
assert.ok(startup.includes('pub const EXE_NAMES: [&str; 2] = ["tweakhawk.exe", "frameforge.exe"];'));
assert.ok(/\(tweakhawk\|frameforge\)\\\.exe/.test(ps), "the script knows the app's own startup line by either program name");
const noise = read('src-tauri', 'core', 'src', 'noise.rs');
assert.ok(noise.includes('"tweakhawk",') && noise.includes('"frameforge",'), 'the app never counts itself as background noise');
const share = read('src', 'share.ts');
assert.ok(share.includes('tweakhawk: SHARE_KIND') && share.includes('d.frameforge !== SHARE_KIND'), 'old shared profiles still paste in');
// Saved settings keep their keys, so nothing resets after the rename.
assert.ok(read('src', 'store.ts').includes("'frameforge.settings'"));

console.log('rename-test: ok');
