// Dec 10 bug hunt: the fixes on the screens run here, the Rust and script
// fixes are checked in their sources (the Windows side only builds on
// Windows, and the rules are tested in frameforge-core).
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

const kept = new Map();
globalThis.localStorage = {
  getItem: (k) => (kept.has(k) ? kept.get(k) : null),
  setItem: (k, v) => kept.set(k, String(v)),
  removeItem: (k) => kept.delete(k),
};
globalThis.window = { setInterval() { return 1; }, clearInterval() {} };

const dist = process.argv[2];
const { loadFixResults } = await import(`${dist}/js/store.js`);

const src = (f) => readFileSync(resolve('src', f), 'utf8').replace(/\r\n/g, '\n');
const win = (f) => readFileSync(resolve('src-tauri', 'src', 'platform', 'windows', f), 'utf8').replace(/\r\n/g, '\n');
const core = (f) => readFileSync(resolve('src-tauri', 'core', 'src', f), 'utf8').replace(/\r\n/g, '\n');
const ps = readFileSync(resolve('..', 'fps-booster.ps1'), 'utf8').replace(/\r\n/g, '\n');
const between = (text, from, to) => text.slice(text.indexOf(from), text.indexOf(to, text.indexOf(from) + from.length));

// 1. A saved fix time past the last date JavaScript can show is dropped,
// so the Fixes screen can't throw on it. A real time stays.
kept.set('frameforge.fixResults', JSON.stringify({
  power: { result: 'applied', at: 1.7e12 },
  gamemode: { result: 'applied', at: 9e15 },
}));
const loaded = loadFixResults();
assert.equal(loaded.power?.result, 'applied');
assert.equal(loaded.gamemode, undefined, 'a time past year 275760 is dropped');

// 2. PresentMon: the quiet look at start sets no notice, only Check again does.
const pm = between(src('actions.ts'), 'checkPresentMon(arg)', '\n  },');
assert.match(pm, /const manual = arg === 'manual'/);
assert.match(pm, /if \(!manual\) return;/);
assert.match(pm, /if \(manual\) update/);
assert.match(src('views/results.ts'), /data-action="checkPresentMon" data-arg="manual" data-key="fps-recheck"/);

// 3. The guide: Back moves focus to Next, closing it goes back to what
// opened it, and the not-admin note waits for a finished check.
const main = src('main.ts');
assert.match(main, /'howto-back': 'howto-next'/);
assert.match(main, /guideOpener \?\? 'top-howto'/);
assert.match(src('components/guide.ts'), /s\.real && s\.scan\.phase === 'done' && !s\.isAdmin/);

// 4. The preview's progress walks the chosen sample PC's list.
assert.match(src('views/home.ts'), /samplePcs\[s\.samplePc\]\?\.checks \?\? sampleChecks/);

// 5. Rust: case-blind names, the Game mode plan is covered too.
assert.match(win('processes.rs'), /name\.to_lowercase\(\) != exe\.to_lowercase\(\)/);
assert.match(win('fixes.rs'), /fn plans_for_setting/);
assert.match(between(win('fixes.rs'), 'fn fix_usb_suspend', '\n}\n'), /set_ac_off\(/);
assert.match(core('backup.rs'), /eq_ignore_ascii_case\(id\)/);

// 6. The script matches the app's rules.
const own = between(core('noise.rs'), 'pub const WINDOWS_OWN', '];').match(/"([^"]+)"/g).map((q) => q.slice(1, -1));
const psOwn = between(ps, '$windowsOwn = @(', ')\n').match(/'([^']+)'/g).map((q) => q.slice(1, -1));
assert.deepEqual([...psOwn].sort(), [...own].sort(), "the script's Windows parts list matches noise.rs");
const rgb = [...between(core('noise.rs'), 'const RGB_SUITE', '];').matchAll(/\("([^"]+)", "([^"]+)"\)/g)].map((m) => `${m[1]}=${m[2]}`);
const psRgb = [...between(ps, '$script:RgbApps = [ordered]@{', '\n}').matchAll(/'([^']+)' = '([^']+)'/g)].map((m) => `${m[1]}=${m[2]}`);
assert.deepEqual(psRgb.sort(), rgb.sort(), "the script's RGB suites match noise.rs");
assert.match(ps, /Select-Object -Unique\)/, 'RGB apps are counted by suite');
assert.match(ps, /function Test-DedicatedGpuName/);
assert.ok(ps.indexOf('function Test-DedicatedGpuName') < ps.indexOf('function Test-OverlayLink'), 'defined before first use');
assert.match(ps, /\$UsuallySafeStartup = '\\b\(/);
assert.match(ps, /Set-RegValue \$script:SearchKey 'BackgroundAppGlobalToggle' 0/);
assert.match(ps, /if \(\$fix\.Admin -and -not \$isAdmin\) \{[^\n]*Skipped\.[^\n]*continue \}/);
assert.match(ps, /if \(\$script:FixNoChange\) \{[^\n]*Nothing changed\.[^\n]*continue \}/);
assert.ok(!/[^\x00-\x7f]/.test(ps), 'the script stays ASCII');

console.log('bughunt-dec10-test: all passed');
