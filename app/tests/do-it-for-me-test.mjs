// Dec 15: "Do it for me / Show me how / Skip" on the manual steps in Fixes,
// and buttons that open the right Windows Settings page. Only two steps get
// "Do it for me" (the Balanced plan on Ryzen X3D, and the graphics card on
// game profiles), and both go through paths Undo or Put back already cover.
// Drivers, BIOS and cables stay yours.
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
const win = { calls: [], fail: false, apply: null };
globalThis.__TAURI__ = {
  core: {
    invoke: async (cmd, args = {}) => {
      if (cmd === 'app_mode') return 'windows';
      win.calls.push({ cmd, args });
      if (cmd === 'open_settings_page' && win.fail) throw 'access denied';
      if (cmd === 'apply_fixes') return win.apply;
      if (cmd === 'scan') throw 'no scan in this test';
      return null;
    },
  },
};

const dist = process.argv[2];
const { initialState: mockState } = await import(`${dist}/js/mock.js`);
const { renderFixes } = await import(`${dist}/js/views/fixes.js`);
const { t } = await import(`${dist}/js/i18n/index.js`);
const { getState, update } = await import(`${dist}/js/store.js`);
const { actions } = await import(`${dist}/js/actions.js`);
const { connect } = await import(`${dist}/js/backend.js`);
const { SETTINGS_PAGES, DO_IT_FOR_ME, STEP_PAGES, canDoItForMe } = await import(`${dist}/js/doItForMe.js`);

const page = (h) => h.value.replace(/&#39;/g, "'").replace(/&amp;/g, '&').replace(/&quot;/g, '"').replace(/&gt;/g, '>').replace(/&lt;/g, '<');
const tick = () => new Promise((r) => setTimeout(r, 80));
const step = (id, title) => ({ id, title, why: 'Why.', risk: 'safe', undoable: true, needsAdmin: false, infoOnly: true, gain: 0, selected: false, howTo: `Steps for ${id}.` });
const STEPS = [step('x3d-balanced', 'Use the Balanced power plan'), step('laptop-gpu', 'Make games use your graphics card'), step('battery-saver', 'Turn off battery saver while you play'), step('x3d-driver', "Install AMD's chipset driver"), { ...step('xmp', 'Turn on XMP or EXPO in BIOS'), risk: 'risky' }];
const reset = (more = {}) => update((s) => {
  Object.assign(s, mockState(), more);
  s.fixes = [...s.fixes.filter((f) => !f.infoOnly), ...STEPS.map((x) => ({ ...x }))];
  s.notice = null;
});
const row = (html, id) => {
  const at = html.indexOf(`data-fixrow="${id}"`);
  return at < 0 ? '' : html.slice(at, html.indexOf('</li>', at));
};

// --- 1. Which steps offer what ---------------------------------------------------
{
  reset({ twoGpus: true });
  const out = page(renderFixes(getState()));
  for (const id of ['x3d-balanced', 'laptop-gpu']) {
    const r = row(out, id);
    assert.ok(r.includes(`data-action="doItForMe" data-arg="${id}"`), `${id} offers Do it for me`);
    assert.ok(r.includes(t('assist.leadCan')));
  }
  for (const id of ['battery-saver', 'x3d-driver', 'xmp']) {
    const r = row(out, id);
    assert.ok(r, `${id} shows`);
    assert.ok(!r.includes('data-action="doItForMe"'), `${id} is yours to do`);
    assert.ok(r.includes(t('assist.leadYours')));
  }
  for (const f of STEPS) {
    const r = row(out, f.id);
    assert.ok(r.includes(`data-action="skipStep" data-arg="${f.id}"`), `${f.id} has Skip`);
    assert.ok(r.includes(`data-arg="fix-how-${f.id}"`) && r.includes(t('assist.showHow')), `${f.id} has Show me how`);
    assert.ok(!r.includes(f.howTo), `${f.id}'s steps stay closed until asked`);
  }
  // Never for a driver, BIOS or cable step, whatever the list says.
  for (const id of ['x3d-driver', 'driver', 'xmp', 'rebar', 'pcie-slot', 'screen-cable', 'vbs']) assert.ok(!(id in DO_IT_FOR_ME), `${id} is never done for you`);
  // Without two graphics chips the card switch means nothing, so it isn't offered.
  reset({ twoGpus: false });
  assert.ok(!row(page(renderFixes(getState())), 'laptop-gpu').includes('data-action="doItForMe"'));
  assert.equal(canDoItForMe(getState(), { ...STEPS[0], infoOnly: false }), false, 'only on manual steps');
}

// --- 2. Show me how: the steps, and the Settings page where there is one ----------
{
  reset({ twoGpus: true });
  actions.togglePreview('fix-how-laptop-gpu');
  actions.togglePreview('fix-how-x3d-balanced');
  const out = page(renderFixes(getState()));
  const gpu = row(out, 'laptop-gpu');
  assert.ok(gpu.includes('Steps for laptop-gpu.') && gpu.includes(t('assist.hideHow')));
  assert.ok(gpu.includes('aria-expanded="true"'));
  assert.ok(gpu.includes('data-action="openSettings" data-arg="graphics"') && gpu.includes(t('settingsLink.graphics')));
  const x3d = row(out, 'x3d-balanced');
  assert.ok(x3d.includes('Steps for x3d-balanced.') && !x3d.includes('data-action="openSettings"'), 'no Settings page for a Control Panel step');
  actions.togglePreview('fix-how-battery-saver');
  assert.ok(row(page(renderFixes(getState())), 'battery-saver').includes('data-arg="batterySaver"'));
}

// --- 3. Skip and Bring back: only the list changes, and it's remembered ------------
{
  reset({ twoGpus: true });
  actions.skipStep('battery-saver');
  actions.skipStep('battery-saver');
  assert.deepEqual(getState().settings.skippedSteps, ['battery-saver'], 'once');
  let out = page(renderFixes(getState()));
  assert.equal(row(out, 'battery-saver'), '', 'gone from Do it yourself');
  assert.ok(out.includes(t('assist.skippedTitle')) && out.includes('data-action="unskipStep" data-arg="battery-saver"'));
  assert.deepEqual(JSON.parse(kept.get('frameforge.settings')).skippedSteps, ['battery-saver'], 'saved');
  assert.ok(!win.calls.length, 'skipping calls nothing on the PC');
  actions.skipStep('bad id; rm');
  assert.deepEqual(getState().settings.skippedSteps, ['battery-saver'], 'a bad id is refused');
  actions.unskipStep('battery-saver');
  out = page(renderFixes(getState()));
  assert.ok(row(out, 'battery-saver') && !out.includes(t('assist.skippedTitle')));
}

// --- 4. Do it for me, graphics card: turns the switch on for every game profile ----
{
  reset({ twoGpus: true });
  update((s) => { s.settings.profiles = []; s.route = 'fixes'; });
  actions.doItForMe('laptop-gpu');
  assert.equal(getState().route, 'presets', 'no games yet: go where you add them');
  assert.equal(getState().notice.title, t('notice.gpuAddGames'));
  update((s) => { s.route = 'fixes'; s.settings.profiles = [{ exe: 'game.exe', preset: 'balanced', gameMode: false }, { exe: 'other.exe', preset: 'balanced', gameMode: true, graphicsCard: true }, { exe: 'off.exe', preset: 'balanced', gameMode: true, graphicsCard: false }]; });
  actions.doItForMe('laptop-gpu');
  assert.deepEqual(getState().settings.profiles.map((p) => p.graphicsCard), [true, true, false], 'a game you turned off stays off');
  assert.equal(getState().notice.title, t('notice.gpuProfilesOn'));
  assert.ok(getState().notice.lines[0].includes('game.exe') && !getState().notice.lines[0].includes('other.exe') && !getState().notice.lines[0].includes('off.exe'), 'names the ones it changed');
  assert.deepEqual(JSON.parse(kept.get('frameforge.settings')).profiles.map((p) => p.graphicsCard), [true, true, false], 'saved');
  actions.doItForMe('laptop-gpu');
  assert.equal(getState().notice.title, t('notice.gpuAllChosen'), 'every game has a choice: nothing to do');
  assert.deepEqual(getState().settings.profiles.map((p) => p.graphicsCard), [true, true, false]);
  assert.ok(!win.calls.some((c) => c.cmd === 'apply_fixes' || c.cmd === 'use_graphics_card'), 'nothing changes in Windows until a game starts');
  reset({ twoGpus: false });
  update((s) => { s.settings.profiles = [{ exe: 'game.exe', preset: 'balanced', gameMode: false }]; });
  actions.doItForMe('laptop-gpu');
  assert.equal(getState().settings.profiles[0].graphicsCard, undefined, 'one graphics chip: refused');
}

// --- 5. Do it for me, Balanced plan ------------------------------------------------
{
  // The preview changes nothing.
  reset();
  actions.doItForMe('x3d-balanced');
  assert.equal(getState().notice.title, t('notice.doItPreview'));
  assert.ok(!win.calls.length);
  // A step that isn't on the list, or isn't from this check, does nothing.
  actions.doItForMe('x3d-driver');
  actions.doItForMe('power');
  assert.equal(getState().notice.title, t('notice.doItPreview'));

  assert.equal(await connect(), true);
  reset({ real: true });
  win.calls = [];
  win.apply = { applied: ['Balanced power plan'], appliedIds: ['x3d-balanced'], unchanged: [], unchangedIds: [], failedIds: [], problems: [], notes: ['Balanced is in use now. Undo puts High performance back.'] };
  actions.doItForMe('x3d-balanced');
  await tick();
  const call = win.calls.find((c) => c.cmd === 'apply_fixes');
  assert.deepEqual(call.args.ids, ['x3d-balanced'], 'only that one id goes to Rust');
  assert.deepEqual(call.args.startup, []);
  let n = getState().notice;
  assert.equal(n.tone, 'good');
  assert.equal(n.title, t('notice.doItDone', { name: 'Use the Balanced power plan' }));
  assert.ok(n.lines.includes(t('notice.doItUndo')));
  assert.equal(getState().fixResults['x3d-balanced'].kind ?? 'applied', 'applied');

  reset({ real: true });
  win.calls = [];
  win.apply = { applied: [], appliedIds: [], unchanged: [], unchangedIds: [], failedIds: ['x3d-balanced'], problems: ["Balanced power plan: Windows doesn't list its Balanced plan on this PC, so nothing was changed"], notes: [] };
  actions.doItForMe('x3d-balanced');
  await tick();
  n = getState().notice;
  assert.equal(n.tone, 'bad');
  assert.equal(n.title, t('notice.doItFailed', { name: 'Use the Balanced power plan' }));
  assert.ok(!n.lines.includes(t('notice.doItUndo')));
}

// --- 6. Settings buttons: names only, and the two lists agree ----------------------
{
  reset({ real: true });
  win.calls = [];
  actions.openSettings('powerSleep');
  actions.openSettings('ms-settings:windowsupdate');
  actions.openSettings('graphics & calc');
  await tick();
  assert.deepEqual(win.calls, [{ cmd: 'open_settings_page', args: { page: 'powerSleep' } }], 'only a listed name goes');
  win.fail = true;
  actions.openSettings('storageSense');
  await tick();
  win.fail = false;
  assert.equal(getState().notice.title, t('notice.settingsDidntOpen'));
  reset();
  win.calls = [];
  actions.openSettings('batterySaver');
  assert.equal(getState().notice.title, t('notice.settingsPreview'));
  assert.ok(!win.calls.length, 'the preview opens nothing');

  const core = readFileSync(resolve('src-tauri', 'core', 'src', 'settings_link.rs'), 'utf8');
  const rust = [...core.matchAll(/\("([A-Za-z]+)", "ms-settings:[a-z-]+"\)/g)].map((m) => m[1]);
  assert.deepEqual([...SETTINGS_PAGES], rust, 'SETTINGS_PAGES matches settings_link.rs');
  for (const p of Object.values(STEP_PAGES)) assert.ok(SETTINGS_PAGES.includes(p));
  // Power mode and VRR/DRR check are steps with Settings shortcuts, never set by TweakHawk.
  assert.equal(STEP_PAGES['power-mode'], 'powerSleep');
  assert.ok(!('power-mode' in DO_IT_FOR_ME));
  assert.equal(STEP_PAGES['vrr-check'], 'displayAdvanced');
  assert.ok(!('vrr-check' in DO_IT_FOR_ME));
  // Battery and Storage Sense have their own buttons.
  const battery = readFileSync(resolve('src', 'views', 'battery.ts'), 'utf8');
  const sense = readFileSync(resolve('src', 'views', 'storageSense.ts'), 'utf8');
  assert.ok(battery.includes('data-action="openSettings" data-arg="powerSleep"'));
  assert.ok(sense.includes('data-action="openSettings" data-arg="storageSense"'));
}

// --- 7. The Rust side: the Balanced fix is on the apply list, driver steps never ---
{
  const fixes = readFileSync(resolve('src-tauri', 'src', 'platform', 'windows', 'fixes.rs'), 'utf8');
  const order = fixes.slice(fixes.indexOf('const ORDER'), fixes.indexOf('];', fixes.indexOf('const ORDER')));
  for (const [id, how] of Object.entries(DO_IT_FOR_ME)) {
    if (how === 'apply') assert.ok(order.includes(`"${id}"`), `${id} can be applied`);
  }
  for (const id of ['x3d-driver', 'driver', 'xmp', 'rebar', 'vbs', 'pcie-slot', 'screen-cable', 'laptop-gpu', 'power-mode', 'vrr-check']) {
    assert.ok(!order.includes(`"${id}"`), `${id} is never applied by TweakHawk`);
  }
  for (const id of ['pcie-aspm', 'ssd-trim']) {
    assert.ok(order.includes(`"${id}"`), `${id} is on the apply list`);
  }
  const fn = fixes.slice(fixes.indexOf('fn fix_x3d_balanced'), fixes.indexOf('fn fix_ultimate_plan'));
  assert.ok(fn.includes('if !is_x3d()'), 'only on Ryzen X3D');
  assert.ok(fn.indexOf('record_power') < fn.indexOf('power::set_active'), 'the old plan is saved before the switch');
  assert.ok(fn.includes('rules::balanced_plan'), "Windows' own Balanced, by its id");
}

console.log('do-it-for-me-test: ok');
