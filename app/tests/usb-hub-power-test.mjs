// Dec 10: USB hub power saving. Device Manager's "Allow the computer to turn
// off this device to save power" box on the hubs a mouse, keyboard or
// receiver is on: a line on each device in Settings > USB ports, a 0-point
// row, and an optional desktop-only fix with one preview line per hub. The
// preview first, then the Rust and script sources for the rules that keep
// it safe. Which rows a scan builds is tested in frameforge-core.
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
const { sampleUsb } = await import(`${dist}/js/sampleUsb.js`);
const { renderPorts, hubsFor, hubPowerText } = await import(`${dist}/js/views/ports.js`);
const { FIX_AREAS, plainTitle } = await import(`${dist}/js/format.js`);
const { LISTED_FIXES, SETTLES_AT_ONCE } = await import(`${dist}/js/fixResults.js`);
const { REVERTABLE_FIXES } = await import(`${dist}/js/applySafety.js`);
const { en } = await import(`${dist}/js/i18n/en.js`);

const win = (f) => readFileSync(resolve('src-tauri', 'src', 'platform', 'windows', f), 'utf8').replace(/\r\n/g, '\n');
const core = (f) => readFileSync(resolve('src-tauri', 'core', 'src', f), 'utf8').replace(/\r\n/g, '\n');
const ps = readFileSync(resolve('..', 'fps-booster.ps1'), 'utf8').replace(/\r\n/g, '\n');
const between = (text, from, to) => text.slice(text.indexOf(from), text.indexOf(to, text.indexOf(from) + from.length));
const BOX = 'Allow the computer to turn off this device to save power';

// --- 1. The row and the fix: 0 points, optional, admin, never picked -------
{
  const s = initialState();
  const c = s.scan.found.find((x) => x.area === 'USB hub power saving');
  assert.equal(c?.state?.kind, 'on');
  assert.equal(c.penalty, 0, 'never costs points');
  assert.ok(/MSPower_DeviceEnable/.test(c.source ?? ''), 'How we checked names where it was read');
  const f = sampleFixes.find((x) => x.id === 'usb-hub-power');
  assert.ok(f && !f.selected && f.gain === 0 && f.risk === 'moderate' && f.needsAdmin && f.undoable, 'optional, needs admin, never picked, no points');
  assert.ok(!/fps/i.test(f.why) && /Undo ticks it again/.test(f.why), 'no fps claim, says Undo');
  assert.equal(f.changes.length, 2, 'one line per hub');
  for (const l of f.changes) {
    assert.ok(l.place.includes(BOX) && l.place.startsWith(`Device Manager > ${l.setting} >`), 'each hub by its exact name');
    assert.equal(l.now, 'Ticked (Windows may turn it off)');
    assert.equal(l.new, 'Unticked');
  }
  assert.equal(FIX_AREAS['usb-hub-power'], 'USB hub power saving');
  assert.equal(plainTitle('USB hub power saving'), 'home.plain.usbHub');
  assert.ok(LISTED_FIXES.includes('usb-hub-power') && SETTLES_AT_ONCE.has('usb-hub-power'));
  assert.ok(REVERTABLE_FIXES.includes('usb-hub-power'), 'Keep or Revert can put it back');
}

// --- 2. Laptops: shown, never offered --------------------------------------
{
  const lap = Object.values(samplePcs).find((p) => p.checks.some((c) => c.area === 'USB hub power saving'));
  assert.ok(lap && lap.device !== 'desktop', 'the laptop sample shows the row');
  const row = lap.checks.find((c) => c.area === 'USB hub power saving');
  assert.equal(row.status, 'info');
  assert.ok(/Modern Standby/.test(row.tip));
  assert.ok(!lap.fixes.some((f) => f.id === 'usb-hub-power'), 'no fix on a laptop');
}

// --- 3. Settings > USB ports: a hub line on each device, escaped ----------
{
  const s = initialState();
  s.usb = { phase: 'done', report: sampleUsb(), before: null, checkedAt: '', error: '' };
  const [mouse, keyboard] = s.usb.report.devices;
  assert.equal(hubsFor(mouse, s.usb.report).length, 1, 'the mouse is on the root hub only');
  assert.equal(hubsFor(keyboard, s.usb.report).length, 2, 'the keyboard is on the monitor hub too');
  let out = renderPorts(s).value;
  assert.ok(out.includes(en['ports.hubPower.label']));
  assert.ok(out.includes('USB2.1 Hub on Controller 1'));
  assert.ok(out.includes('How we checked: Read from Device Manager'));
  // Off everywhere, and Couldn't verify with Windows' reason.
  const off = structuredClone(s.usb.report);
  for (const h of off.hubPower) h.state = { kind: 'off' };
  assert.equal(hubPowerText(hubsFor(off.devices[0], off)).tone, 'off');
  const unsure = structuredClone(s.usb.report);
  unsure.hubPower[0].state = { kind: 'unknown', reason: "Couldn't verify: Windows lists no power setting for this hub" };
  const u = hubPowerText(hubsFor(unsure.devices[0], unsure));
  assert.equal(u.tone, 'unknown');
  assert.ok(u.text.includes('Windows lists no power setting'));
  // A device on no hub (or an older app with no hub list) gets no line.
  const none = structuredClone(s.usb.report);
  delete none.hubPower;
  s.usb.report = none;
  assert.ok(!renderPorts(s).value.includes(en['ports.hubPower.label']));
  // Names from Windows are escaped.
  const bad = structuredClone(sampleUsb());
  bad.hubPower[0].name = '<img src=x onerror=alert(1)>';
  s.usb.report = bad;
  out = renderPorts(s).value;
  assert.ok(!out.includes('<img src=x') && out.includes('&lt;img src=x'), 'escaped');
  // After the move, the keyboard is straight on the root hub.
  s.usb.report = sampleUsb(true);
  assert.equal(hubsFor(s.usb.report.devices[1], s.usb.report).length, 1);
}

// --- 4. The Windows side: WMI only, desktop only, backup first, read back --
{
  const hp = win('hub_power.rs');
  assert.ok(hp.includes("-ClassName 'MSPower_DeviceEnable'") && hp.includes('Set-CimInstance'), 'through WMI');
  assert.ok(!/CurrentControlSet\\\\Enum|Enum\\\\USB/i.test(hp), 'never the Enum registry keys');
  assert.ok(hp.includes('TWEAKHAWK_HUBS') && !/format!\([^)]*SCRIPT/.test(hp), 'names go in an environment variable, never into the command');
  const fix = between(hp, 'pub(super) fn fix', '\n}\n');
  assert.ok(fix.indexOf('is_desktop()') < fix.indexOf('set_enable'), 'the desktop check comes first');
  assert.ok(fix.indexOf('live_hub') < fix.indexOf('record_usb_hub'), 'every hub checked live before anything is saved');
  assert.ok(fix.indexOf('save_backup') < fix.indexOf('set_enable'), 'saved before it changes');
  assert.ok(fix.indexOf('device_power_rows') > fix.indexOf('set_enable'), 'read back after');
  const on = between(hp, 'pub(super) fn turn_on', '\n}\n');
  assert.ok(on.indexOf('live_hub') < on.indexOf('set_enable') && on.includes('Some(true) => Ok(())'), 'Undo: a live hub only, read back');
  const fx = win('fixes.rs');
  assert.ok(fx.includes('UndoStep::UsbHubPower { .. } if !admin => Err(parse::NEEDS_ADMIN.into())'));
  assert.ok(fx.includes('"usb-hub-power" => fix_usb_hub_power(&mut backup, admin)'));
  const b = core('backup.rs');
  assert.ok(between(b, '"UsbHubPower" =>', 'Broken').includes('hub_instance_ok'), 'Undo checks the saved shape');
  assert.ok(core('usb.rs').includes('pub fn live_hub'));
  assert.ok(core('runs.rs').includes('"usb-hub-power"'));
}

// --- 5. fps-booster.ps1: the same row, fix and -Undo ------------------------
{
  assert.ok(ps.includes("'usb-hub-power' = 'USB hub power saving'"), '-Ignore knows its row');
  assert.ok(ps.includes("'USB hub power saving'"), 'in the check list');
  const fix = between(ps, "        'usb-hub-power' {", "        'delivery-opt' {");
  assert.ok(fix.includes('Test-KnownDesktop') && fix.includes('needs this script running as administrator'));
  assert.ok(fix.indexOf('Assert-LiveHub') < fix.indexOf('Save-Backup') && fix.indexOf('Save-Backup') < fix.indexOf('Set-HubEnable'), 'live check, backup, then the change');
  assert.ok(fix.includes('Get-HubEnable'), 'read back');
  const undo = between(ps, "elseif ($e.Type -eq 'UsbHubPower')", "elseif ($e.Type -eq 'PowerPlanCopy')");
  assert.ok(undo.indexOf('Test-HubInstanceOk') < undo.indexOf('Set-HubEnable') && undo.indexOf('Assert-LiveHub') < undo.indexOf('Set-HubEnable'), '-Undo: allowlist and live hub first');
  assert.ok(undo.includes("-cne 'Enable'") && undo.includes('needs admin'));
  assert.ok(!/CurrentControlSet\\Enum/i.test(between(ps, '# --- USB hub power saving ---', 'function Invoke-Scan')), 'never the Enum registry keys');
  assert.ok(/^[\x00-\x7F]*$/.test(ps), 'ASCII, for Windows PowerShell 5.1');
  assert.ok(!/\?\?|\?\.|\bclean\s*\{/.test(between(ps, '# --- USB hub power saving ---', 'function Invoke-Scan')), 'no PowerShell 7 only syntax');
}

console.log('usb-hub-power-test: all passed');
