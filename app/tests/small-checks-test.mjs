// Nov 30: three small checks. Wi-Fi power saving (read only, with an
// optional plugged-in fix and Undo), DirectStorage as one info line on the
// Game drives row, and Do Not Disturb while gaming as an honest Unknown with
// steps. The preview first, then the Rust and script sources for the rules
// that keep them safe. Which rows a scan builds is tested in frameforge-core.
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
const { initialState, sampleFixes } = await import(`${dist}/js/mock.js`);
const { samplePcs } = await import(`${dist}/js/samplePcs.js`);
const { withPreview } = await import(`${dist}/js/samplePreview.js`);
const { FIX_AREAS } = await import(`${dist}/js/format.js`);
const { LISTED_FIXES, SETTLES_AT_ONCE } = await import(`${dist}/js/fixResults.js`);

const win = (f) => readFileSync(resolve('src-tauri', 'src', 'platform', 'windows', f), 'utf8').replace(/\r\n/g, '\n');
const core = (f) => readFileSync(resolve('src-tauri', 'core', 'src', f), 'utf8').replace(/\r\n/g, '\n');
const ps = readFileSync(resolve('..', 'fps-booster.ps1'), 'utf8').replace(/\r\n/g, '\n');
const between = (text, from, to) => text.slice(text.indexOf(from), text.indexOf(to, text.indexOf(from)));
const WIFI_SUB = '19cbb8fa-5279-450e-9fac-8a3d5fedd0c1';
const WIFI_SET = '12bbebe6-58d6-4636-95bb-3217ef867c1a';

// --- 1. Wi-Fi power saving: a row, an optional fix, no fps claim ----------
{
  const s = initialState();
  const c = s.scan.found.find((x) => x.area === 'Wi-Fi power saving');
  assert.equal(c?.state?.kind, 'on');
  assert.equal(c.penalty, 0);
  assert.ok(/Power Saving Mode/.test(c.source ?? ''), 'How we checked names the setting');
  const f = sampleFixes.find((x) => x.id === 'wifi-power');
  assert.ok(f && !f.selected && f.gain === 0 && f.risk === 'moderate', 'optional, never picked, no points');
  assert.ok(/doesn't change fps/.test(f.why));
  const [withLines] = withPreview([f]);
  assert.equal(withLines.changes.length, 1);
  assert.ok(withLines.changes[0].place.includes(WIFI_SET) && withLines.changes[0].new.includes('(0)'));
  assert.equal(FIX_AREAS['wifi-power'], 'Wi-Fi power saving');
  assert.ok(LISTED_FIXES.includes('wifi-power') && SETTLES_AT_ONCE.has('wifi-power'));
}

// --- 2. The Windows side: plugged-in value only, backup, read-back, Undo ----
{
  const fx = win('fixes.rs');
  const wifi = between(fx, 'fn fix_wifi_power', 'fn fix_screen_off_battery');
  assert.ok(wifi.includes('set_ac_off(backup, WIFI_SUBGROUP, WIFI_POWER_SAVING'), 'the shared plan setting step');
  assert.ok(wifi.includes('WIFI_POWER_SAVING_MAX'), 'never a value Windows lacks');
  // Dec 10: the shared step sets the plan in use and, while Game mode is on,
  // the plan Game mode goes back to, each with its own backup.
  const plans = between(fx, 'fn plans_for_setting', 'fn set_ac_off');
  assert.ok(plans.includes('read_game_mode_plan'), 'the plan Game mode goes back to');
  const body = between(fx, 'fn set_ac_off', 'fn fix_usb_suspend');
  for (const [what, needle] of [
    ['read first', 'power::read_ac(scheme, sub, setting)'],
    ['never a value Windows lacks', 'now > max'],
    ['backup first', 'record_power_setting'],
    ['saved', 'save_backup'],
    ['plugged in only, read back by write_ac', 'power::write_ac(scheme, sub, setting, 0)'],
  ]) assert.ok(body.includes(needle), what);
  assert.ok(body.indexOf('save_backup') < body.indexOf('write_ac'), 'saved before it changes');
  assert.ok(!/write_dc|PowerWriteDCValueIndex/.test(body + wifi), 'the battery value is left alone');
  const power = win('power.rs');
  // Dec 13: write_ac and write_dc share write_value, which reads back the
  // same (plugged-in or on-battery) value it wrote.
  assert.ok(between(power, 'pub fn write_ac', '\n}\n').includes('write_value(scheme, sub, setting, value, false)'), 'plugged in');
  assert.ok(between(power, 'fn write_value', '\n}\n').includes('read_value(scheme, sub, setting, on_battery)'), 'read back');
  const b = core('backup.rs');
  assert.ok(/UNDO_POWER_SETTINGS[\s\S]{0,300}WIFI_POWER_SAVING, crate::paths::WIFI_POWER_SAVING_MAX/.test(b), 'Undo accepts only this setting, 0 to 3');
  const paths = core('paths.rs');
  assert.ok(paths.includes(`WIFI_SUBGROUP: &str = "${WIFI_SUB}"`) && paths.includes(`WIFI_POWER_SAVING: &str = "${WIFI_SET}"`));
  assert.ok(paths.includes('WIFI_POWER_SAVING_MAX: u32 = 3'));
  assert.ok(core('runs.rs').includes('"wifi-power"'), 'Keep or Revert knows it');
  // The script's -Undo takes the same list.
  assert.ok(ps.includes(`Subgroup = $script:WifiSubgroup; Setting = '${WIFI_SET}'; Max = 3`));
  assert.ok(ps.includes(`$script:WifiSubgroup = '${WIFI_SUB}'`));
  assert.ok(/^[\x00-\x7F]*$/.test(ps), 'ASCII');
}

// --- 3. DirectStorage: one line on Game drives, never a row or points -------
{
  const desktop = Object.values(samplePcs).find((p) => p.label === 'Ryzen X3D desktop');
  const row = desktop.checks.find((c) => c.area === 'Game drives');
  assert.ok(row && /DirectStorage: ready on D:/.test(row.tip) && /not fps/.test(row.tip));
  for (const pc of Object.values(samplePcs)) assert.ok(!pc.checks.some((c) => c.area === 'DirectStorage'), 'a line, not a row');
  const lib = core('library.rs');
  const line = between(lib, 'pub fn directstorage_line', '/// An SSD with less');
  assert.ok(line.includes('windows_11') && line.includes('needs Windows 11'));
  const wmi = win('wmi_reads.rs');
  assert.ok(wmi.includes('SELECT DeviceId, MediaType, BusType FROM MSFT_PhysicalDisk') && wmi.includes('BUS_NVME: u64 = 17'));
  assert.ok(/filter\(\|b\| \*b != 0\)/.test(wmi), "an unknown bus says nothing either way");
  assert.ok(win('games.rs').includes('wmi_reads::drive_kind(&d.drive)'));
}

// --- 4. Do Not Disturb: Unknown with steps, never a guess, no fix -----------
{
  const s = initialState();
  const c = s.scan.found.find((x) => x.area === 'Do Not Disturb');
  assert.equal(c?.status, 'unknown');
  assert.equal(c.penalty, 0);
  assert.ok(/doesn't guess/.test(c.source ?? ''));
  assert.ok(/When playing a game/.test(c.tip));
  assert.ok(!sampleFixes.some((f) => /dnd|disturb/i.test(f.id)), 'no fix until the setting is known');
  const rules = core('rules.rs');
  const dnd = between(rules, '// --- Do Not Disturb while gaming', '// --- Fast Startup and uptime');
  assert.ok(!/r\.\w+/.test(dnd.replace('r.windows_build', '')), 'reads nothing from the PC but the Windows build');
}

console.log('small-checks-test: ok');
