// Dec 13: the Battery health card and the four screen and sleep timeouts on
// This PC, and the optional "Screen off after 5 minutes on battery" fix.
// Acceptance tests from scope-laptop-battery-power.md: 1a-1c (health, cycles,
// Couldn't verify), 2a (four timeouts, 0 = Never), 2b (offered only over 5
// minutes or never), 2c (Undo is in the one-by-one list), plus "a desktop
// shows no battery, not errors". The Rust side's rules have their own tests
// in core/src/battery.rs.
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
const { initialState } = await import(`${dist}/js/mock.js`);
const { renderSettings } = await import(`${dist}/js/views/settings.js`);
const { timeoutText, sampleBattery } = await import(`${dist}/js/views/battery.js`);
const { REVERTABLE_FIXES } = await import(`${dist}/js/applySafety.js`);
const { FIX_AREAS } = await import(`${dist}/js/format.js`);
const { en } = await import(`${dist}/js/i18n/en.js`);
const page = (h) => h.value.replace(/&#39;/g, "'").replace(/&amp;/g, '&');
const pcPage = (state) => page(renderSettings({ ...state, settingsArea: 'pc' }));

const card = (over = {}) => ({
  present: true, designMwh: 50000, fullMwh: 40000, healthPercent: 80, cycles: 120,
  timeouts: { screenOnBattery: 300, screenPluggedIn: 600, sleepOnBattery: 900, sleepPluggedIn: 0 },
  screenOff: 'good', error: null, ...over,
});
const real = (battery, batteryError = '') => ({ ...initialState(), real: true, battery, batteryError });

// --- 1a. Health is full now against new, with cycles ---------------------
{
  const p = pcPage(real(card()));
  assert.ok(p.includes('Battery health'), 'the card shows on This PC');
  assert.ok(p.includes('80%'), 'health in percent');
  assert.ok(p.includes('40,000 mWh') && p.includes('50,000 mWh'), 'full and design in mWh');
  assert.ok(p.includes('>120<'), 'cycles');
  assert.ok(!p.includes("Couldn't verify"), 'nothing unknown');
}

// --- 1b. Missing cycles: Couldn't verify, health still shows --------------
{
  const p = pcPage(real(card({ cycles: null })));
  assert.ok(p.includes('80%'));
  assert.equal(p.split("Couldn't verify").length - 1, 1, 'only the cycles are unknown');
}

// --- 1c. Missing or 0 capacity: Couldn't verify, never NaN or Infinity ----
{
  const p = pcPage(real(card({ designMwh: null, healthPercent: null })));
  assert.equal(p.split("Couldn't verify").length - 1, 2, 'health and design');
  assert.ok(!/NaN|Infinity|undefined|null/.test(p), 'no broken numbers');
  const err = pcPage(real(card({ designMwh: null, fullMwh: null, healthPercent: null, cycles: null, error: 'Windows wouldn\'t list its batteries' })));
  assert.ok(err.includes("Couldn't read the battery: Windows wouldn't list its batteries"));
  assert.ok(err.includes('<p class="callout" role="status">'), 'battery error uses standardized callout');
  // Over 100%: shown as it is (decision b).
  assert.ok(pcPage(real(card({ healthPercent: 104, fullMwh: 52000 }))).includes('104%'));
}

// --- A desktop: "No battery", no errors, no on-battery rows ---------------
{
  const desk = { present: false, designMwh: null, fullMwh: null, healthPercent: null, cycles: null,
    timeouts: { screenOnBattery: null, screenPluggedIn: 600, sleepOnBattery: null, sleepPluggedIn: 1800 }, screenOff: 'noBattery', error: null };
  const p = pcPage(real(desk));
  assert.ok(p.includes('No battery'));
  assert.ok(!p.includes("Couldn't verify") && !p.includes("Couldn't read"), 'no fake battery errors');
  assert.ok(!p.includes('on battery'), 'no on-battery timeouts');
  assert.ok(p.includes('10 minutes') && p.includes('30 minutes'), 'plugged-in timeouts still show');
  // The preview's desktop samples are the same.
  for (const id of ['desktop', 'builtin', 'x3d']) assert.equal(sampleBattery(id).present, false, id);
  assert.ok(pcPage({ ...initialState(), samplePc: 'desktop' }).includes('No battery'));
}

// --- Not read yet / couldn't read at all ------------------------------------
{
  assert.ok(pcPage(real(null)).includes('Reading the battery'));
  const topErr = pcPage(real(null, 'The check stopped unexpectedly'));
  assert.ok(topErr.includes("Couldn't read the battery: The check stopped unexpectedly"));
  assert.ok(topErr.includes('<p class="callout" role="status">'), '!card battery error uses standardized callout');
}

// --- 2a. Four timeouts, 0 = Never -------------------------------------------
{
  assert.equal(timeoutText(0), 'Never');
  assert.equal(timeoutText(null), "Couldn't verify");
  assert.equal(timeoutText(45), '45 seconds');
  assert.equal(timeoutText(60), '1 minute');
  assert.equal(timeoutText(300), '5 minutes');
  assert.equal(timeoutText(3600), '1 hour');
  assert.equal(timeoutText(7200), '2 hours');
  assert.equal(timeoutText(5400), '1 hour 30 minutes');
  const p = pcPage(real(card()));
  for (const label of ['Screen off, on battery', 'Screen off, plugged in', 'Sleep, on battery', 'Sleep, plugged in']) assert.ok(p.includes(label), label);
  assert.ok(p.includes('5 minutes') && p.includes('10 minutes') && p.includes('15 minutes') && p.includes('Never'));
}

// --- 2b. The fix is pointed to only when it's offered ----------------------
{
  assert.ok(!pcPage(real(card())).includes('battery-to-fixes'), '5 minutes: nothing to offer');
  const offer = pcPage(real(card({ screenOff: 'offer', timeouts: { ...card().timeouts, screenOnBattery: 0 } })));
  assert.ok(offer.includes('data-action="go" data-arg="fixes"'), 'a way to Fixes');
  assert.ok(offer.includes('optional fix'));
  // The gaming laptop sample shows a worn battery with the offer.
  const lap = pcPage({ ...initialState(), samplePc: 'gaming' });
  assert.ok(lap.includes('86%') && lap.includes('212') && lap.includes('battery-to-fixes'));
  assert.ok(lap.includes('data-action="go" data-arg="fixes"'), 'no check listed yet: open Fixes');
  // When the check has listed the fix (as picking that sample PC does), the
  // button goes straight to its row.
  const { samplePcs } = await import(`${dist}/js/samplePcs.js`);
  const listed = pcPage({ ...initialState(), samplePc: 'gaming', fixes: samplePcs.gaming.fixes });
  assert.ok(listed.includes('data-action="seeFix" data-arg="screen-off-battery"'), 'See fix jumps to the row');
  assert.ok(listed.indexOf('optional fix') < listed.indexOf('battery-to-fixes'), 'the sentence comes before its button');
}

// --- 2c. The fix has a name and its own Undo -------------------------------
{
  assert.ok(REVERTABLE_FIXES.includes('screen-off-battery'), 'Undo can put it back by itself');
  assert.equal(FIX_AREAS['screen-off-battery'], 'Screen off on battery');
  assert.ok(en['name.fix.screenOffBattery']);
  const rust = readFileSync(resolve('src-tauri/core/src/rules.rs'), 'utf8');
  const fix = rust.slice(rust.indexOf('"screen-off-battery"'));
  assert.ok(/Risk::Moderate/.test(fix.slice(0, 600)), 'optional fix is in Moderate group');
  assert.ok(/\.selected = false;/.test(fix.slice(0, 600)), 'never picked by default');
  assert.ok(!/SLEEP_IDLE/.test(fix.slice(0, 1200)), 'sleep is never changed');
  const { samplePcs } = await import(`${dist}/js/samplePcs.js`);
  const sampleFix = samplePcs.gaming.fixes.find((f) => f.id === 'screen-off-battery');
  assert.equal(sampleFix?.risk, 'moderate', 'sample PC matches Rust Moderate risk');
}

// --- Microsoft sources and GUIDs, not localized text -----------------------
{
  const core = readFileSync(resolve('src-tauri/core/src/battery.rs'), 'utf8');
  const win = readFileSync(resolve('src-tauri/src/platform/windows/battery.rs'), 'utf8');
  const paths = readFileSync(resolve('src-tauri/core/src/paths.rs'), 'utf8');
  for (const doc of ['ns-batclass-battery_wmi_static_data', 'ns-batclass-battery_wmi_full_charged_capacity', 'ns-batclass-battery_wmi_cycle_count',
    'powercfg-command-line-options', 'display-settings-display-idle-timeout', 'sleep-settings-sleep-idle-timeout']) {
    assert.ok(core.includes(doc), `core cites ${doc}`);
  }
  assert.ok(win.includes('ioctl-battery-query-information'), 'the driver read cites Microsoft');
  for (const guid of ['7516b95f-f776-4464-8c53-06167f40cc99', '3c0bc021-c8a8-4e07-a973-6b14cbcb2b7e', '238c9fa8-0aad-41ed-83f4-97be242c8f20', '29f6c1db-86da-48c5-9fdb-f2b67b1f44da']) {
    assert.ok(paths.includes(guid), `power setting by GUID ${guid}`);
  }
  const code = win.split('\n').filter((l) => !l.trim().startsWith('//')).join('\n');
  assert.ok(!/batteryreport|srumutil|Command::new|std::fs|temp_dir/i.test(code), 'no battery report, no programs run, no temp files');
}

// --- 2d. Applying screen-off-battery doesn't say Restart or sign out -------
{
  const fixesRs = readFileSync(resolve('src-tauri/src/platform/windows/fixes.rs'), 'utf8');
  assert.ok(fixesRs.includes('preview::apply_restart_note(&report.applied_ids)'), 'apply uses apply_restart_note instead of an unconditional restart note');
  assert.ok(!fixesRs.includes('Restart or sign out so every change kicks in.'), 'fixes.rs no longer unconditionally pushes the restart note');
  const previewRs = readFileSync(resolve('src-tauri/core/src/preview.rs'), 'utf8');
  const fnBody = previewRs.slice(previewRs.indexOf('pub fn needs_restart_or_signout'), previewRs.indexOf('pub fn apply_restart_note'));
  assert.ok(!fnBody.includes('screen-off-battery'), 'screen-off-battery does not need a restart or sign-out');
}

console.log('battery-power-test: all good');
