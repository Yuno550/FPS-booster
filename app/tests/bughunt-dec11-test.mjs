// Dec 11 bug hunt, after the Obsidian redesign: the screen fixes run here,
// the Rust and script fixes are checked in their sources (the Windows side
// only builds on Windows, and the rules are tested in frameforge-core).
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
const { getState } = await import(`${dist}/js/store.js`);
const { actions } = await import(`${dist}/js/actions.js`);
const { renderSettings } = await import(`${dist}/js/views/settings.js`);

const src = (f) => readFileSync(resolve('src', f), 'utf8').replace(/\r\n/g, '\n');
const win = (f) => readFileSync(resolve('src-tauri', 'src', 'platform', 'windows', f), 'utf8').replace(/\r\n/g, '\n');
const tauri = (f) => readFileSync(resolve('src-tauri', 'src', f), 'utf8').replace(/\r\n/g, '\n');
const ps = readFileSync(resolve('..', 'fps-booster.ps1'), 'utf8').replace(/\r\n/g, '\n');
const changelog = readFileSync(resolve('..', 'CHANGELOG.md'), 'utf8');
const between = (text, from, to) => text.slice(text.indexOf(from), text.indexOf(to, text.indexOf(from) + from.length));

// 1. The Settings tab opens Settings after the History or This PC tab.
for (const area of ['history', 'pc']) {
  actions.openSettingsArea(area);
  assert.equal(getState().settingsArea, area);
  actions.go('settings');
  assert.equal(getState().route, 'settings');
  assert.equal(getState().settingsArea, 'general', `Settings after ${area} shows General`);
  assert.ok(renderSettings(getState()).value.includes('id="set-general"'));
}
// A part of Settings without its own tab stays where it was.
actions.setSettingsArea('safety');
actions.go('settings');
assert.equal(getState().settingsArea, 'safety');
actions.setSettingsArea('general');

// 2. History and This PC tabs start at the top and get their own title.
const main = src('main.ts');
assert.ok(main.includes("const view = s.route === 'settings' ? `settings:${s.settingsArea}` : s.route;"));
assert.ok(main.includes('if (lastView === view)') && main.includes('lastView = view;'));
assert.ok(main.includes('sideArea ? sideArea.label : screens[s.route].label'));

// 3. Words that still pointed at the old top bar or Settings > USB ports.
const en = src('i18n/en.ts');
assert.ok(en.includes('Undo everything at the bottom of the sidebar') && !en.includes('Undo everything at the top'));
assert.ok(!changelog.includes('Settings > USB ports') && !changelog.includes('button in the top bar'));

// 4. Windows side.
assert.ok(tauri('main.rs').includes('.take(frameforge_core::runs::REVERTABLE_FIXES.len())'), 'Undo sends every changed fix, not just 20');
const failed = between(win('history.rs'), 'for id in &report.failed_ids', '\n    }');
assert.ok(failed.includes('Partly applied, use Undo'), 'a fix that stopped partway says so');
assert.ok(win('registry.rs').includes('create_subkey_with_flags(sub, winreg::enums::KEY_QUERY_VALUE | winreg::enums::KEY_SET_VALUE)'));
assert.ok(!/create_subkey\(sub\)/.test(win('registry.rs')), 'no full-access opens for writes');
const gq = between(win('live.rs'), 'fn open_gpu_query', '\n}\n');
assert.ok(gq.indexOf('PdhCloseQuery(query)') > gq.indexOf('PdhAddEnglishCounterW'), 'the query is closed when the counter is missing');
const hp = win('hub_power.rs');
const set = between(hp, 'fn set_enable', '\n}\n');
assert.ok(hp.includes('const TIMEOUT: Duration = Duration::from_secs(60);'));
assert.ok(set.includes('child.kill()') && set.includes('try_wait()') && !set.includes('.output()'), 'a hung WMI call is stopped');

// 5. fps-booster.ps1.
assert.ok(ps.includes("$value = if ($kind -eq 'MultiString') { , ([string[]]$merged) }"), 'the Store list stays a string[]');
assert.ok(ps.includes('$stickCount = $sticks.Count') && ps.includes('if ($stickCount -eq 1 -and -not $scan.IsLaptop)'), 'no single-channel warning from a stand-in stick');
assert.ok(ps.indexOf("-and $scan.IsLaptop) {\n            # Same as the app: a laptop") > 0, 'laptops below rated RAM speed get Info, like the app');
assert.ok(!ps.includes('$env:firmware_type') && ps.includes('GetFirmwareType([ref]$fw)'), 'firmware type from Windows, not a cmd-only variable');
assert.ok(ps.includes("'Widgets and web results in Start search are on'") && ps.includes("'Windows tips, suggested apps or the advertising ID are on'"));
assert.ok(ps.includes("if ($n -gt 6) { $names += '...' }"), 'the startup list says when it goes on');
// %SystemDrive%\Windows\ still counts as Windows' folder (now in a list
// checked ordinally, ignoring case, so a Turkish Windows sees it too).
const winProg = between(ps, 'function Test-WindowsProgram', '\n}\n');
assert.ok(winProg.includes("@('%windir%\\', '%systemroot%\\', '%systemdrive%\\windows\\')") && winProg.includes('$lower.StartsWith($start, [StringComparison]::OrdinalIgnoreCase)) { return $true }'), '%systemdrive%\\windows\\ is Windows\' folder');
const gpu = between(ps, 'function Test-DedicatedGpuName', '\n}\n');
assert.ok(gpu.includes("$u -match 'VEGA\\s*(\\d+)'") && gpu.includes("' (R9|R7|R5|HD) '"), 'AMD cards by the same rule as the app');
assert.ok(/[^\x00-\x7F]/.test(ps) === false, 'the script stays ASCII');

console.log('bughunt-dec11-test: all passed');
