// Phase 2 screens: "What will this change?", restart badges, Try it and
// test, the preset preview, the crash banner, the game GPU list and the
// fast mouse note. Runs on the sample data and a pretend Windows side.
import assert from 'node:assert/strict';

const kept = new Map();
globalThis.localStorage = {
  getItem: (k) => (kept.has(k) ? kept.get(k) : null),
  setItem: (k, v) => kept.set(k, String(v)),
  removeItem: (k) => kept.delete(k),
};
globalThis.window = { setInterval() { return 1; }, clearInterval() {} };

const win = { calls: [], gameModeOn: true, failRemove: false, choices: ['C:\\Games\\a.exe', 'C:\\Games\\b.exe'] };
globalThis.__TAURI__ = {
  core: {
    invoke: async (cmd, args = {}) => {
      if (cmd === 'app_mode') return 'windows';
      win.calls.push(cmd === 'remove_gpu_choice' ? `remove ${args.path}` : cmd === 'set_game_mode' ? `gameMode ${args.on}` : cmd);
      await new Promise((r) => setTimeout(r, 2));
      switch (cmd) {
        case 'set_game_mode':
          win.gameModeOn = args.on;
          return { on: args.on, note: args.on ? '' : 'Power plan and apps are back.' };
        case 'gpu_choices':
          return [...win.choices];
        case 'remove_gpu_choice':
          if (win.failRemove) throw 'The backup is busy.';
          win.choices = win.choices.filter((p) => p !== args.path);
          return null;
        default:
          throw `unexpected ${cmd}`;
      }
    },
  },
};

const dist = process.argv[2];
const { initialState, sampleFixes } = await import(`${dist}/js/mock.js`);
const { samplePcs } = await import(`${dist}/js/samplePcs.js`);
const { samplePresets } = await import(`${dist}/js/samplePresets.js`);
const { sampleDriverPanel } = await import(`${dist}/js/sampleDriver.js`);
const { renderFixes, restartBadge } = await import(`${dist}/js/views/fixes.js`);
const { renderHome } = await import(`${dist}/js/views/home.js`);
const { renderPresets, presetChanges } = await import(`${dist}/js/views/presets.js`);
const { renderPorts } = await import(`${dist}/js/views/ports.js`);
const { actions, stillNeeded } = await import(`${dist}/js/actions.js`);
const { getState, update } = await import(`${dist}/js/store.js`);
const { connect } = await import(`${dist}/js/backend.js`);
const settle = () => new Promise((r) => setTimeout(r, 30));

// --- Sample data: every fix the app applies has its preview lines ---------
const applied = (fixes) => fixes.filter((f) => !f.infoOnly);
for (const f of [...applied(sampleFixes), ...Object.values(samplePcs).flatMap((p) => applied(p.fixes))]) {
  assert.ok(f.changes?.length > 0, `${f.id} has preview lines`);
  for (const c of f.changes) assert.ok(c.setting && c.place && c.now && c.new, `${f.id}: every line is filled in`);
}
assert.ok(sampleFixes.find((f) => f.id === 'gamemode').changes.some((c) => c.place.endsWith('GameBar\\AutoGameModeEnabled')));
assert.equal(samplePcs.x3d.fixes.find((f) => f.id === 'dvr').changes.length, 2, 'X3D keeps Game DVR on');
assert.ok(sampleFixes.find((f) => f.id === 'mouse' && f.risk === 'moderate' && !f.selected), 'mouse is Optional and not picked');
assert.ok(sampleFixes.find((f) => f.id === 'usb-suspend' && f.risk === 'moderate' && !f.selected), 'USB is Optional and not picked');
assert.ok(sampleFixes.find((f) => f.id === 'shader-cache' && f.risk === 'risky' && !f.undoable && !f.selected), 'the shader reset is Advanced and not picked');
const hags = samplePcs.gaming.fixes.find((f) => f.id === 'hags');
assert.ok(hags?.trial && !hags.selected && hags.restart === 'Restart your PC' && hags.needsAdmin, 'the HAGS trial');

// Each NVIDIA preset line names the driver panel row it changes.
const panelKeys = new Set(sampleDriverPanel('nvidia', 144).rows.map((r) => r.key));
for (const c of samplePresets.presets) {
  for (const i of c.auto) {
    assert.ok(i.place, `${c.id}: ${i.label} says where it goes`);
    if (i.label !== 'Screen refresh rate') assert.ok(panelKeys.has(i.key), `${c.id}: ${i.label} has a panel row`);
  }
}

// --- Fixes screen ---------------------------------------------------------
const s = initialState();
let out = renderFixes(s).value;
assert.ok(out.includes('data-action="togglePreview" data-arg="fix-gamemode"') && out.includes('aria-expanded="false"'), 'preview starts closed');
assert.ok(!out.includes('AutoGameModeEnabled'), 'closed preview shows no lines');
assert.ok(out.includes('Needs sign-out') && out.includes('Restart the game'), 'restart badges');
assert.ok(out.includes('id="g-try"') && !out.includes('Reset GPU shader caches'), 'the desktop sample has only the shader reset under Advanced, closed');
s.openPreview = ['fix-gamemode'];
out = renderFixes(s).value;
assert.ok(out.includes('aria-expanded="true"') && out.includes('aria-controls="pv-list-fix-gamemode"') && out.includes('id="pv-list-fix-gamemode"'));
assert.ok(out.includes('HKCU:\\Software\\Microsoft\\GameBar\\AutoGameModeEnabled') && out.includes('Now: 0') && out.includes('Hide the changes'));
const optional = out.slice(out.indexOf('id="g-opt"'), out.indexOf('id="g-diy"'));
assert.ok(optional.includes('Turn off Enhance pointer precision') && optional.includes('Turn off USB selective suspend') && !optional.includes('shader caches'));
const recommended = out.slice(out.indexOf('id="g-rec"'), out.indexOf('id="g-opt"'));
assert.ok(!recommended.includes('pointer precision'), 'mouse is not under Recommended');

s.fixes = structuredClone(samplePcs.gaming.fixes);
out = renderFixes(s).value;
// Advanced (was "Try it and test") starts closed.
assert.ok(out.includes('id="g-try"') && out.includes('data-action="toggleAdvanced"') && !out.includes('fps test before and after'), 'Advanced is closed');
s.advancedOpen = true;
out = renderFixes(s).value;
const trial = out.slice(out.indexOf('id="g-try"'), out.indexOf('id="g-diy"'));
assert.ok(trial.includes('Try hardware-accelerated GPU scheduling') && trial.includes('Needs reboot') && trial.includes('fps test before and after'));
assert.ok(!out.slice(out.indexOf('id="g-opt"'), out.indexOf('id="g-try"')).includes('GPU scheduling'), 'HAGS only under Advanced');
assert.equal(restartBadge('Restart your PC'), 'Needs reboot');
assert.equal(restartBadge('Next time Windows starts'), 'Next start');

// Home counts safe fixes only, never a trial.
s.fixes.find((f) => f.id === 'hags').risk = 'safe';
out = renderHome(s).value;
const safe = s.fixes.filter((f) => f.risk === 'safe' && !f.infoOnly && !f.trial).length;
assert.ok(out.includes(`Review ${safe} safe fixes`), 'a trial never counts as a safe fix');

// --- Preset preview -------------------------------------------------------
const card = samplePresets.presets.find((c) => c.id === 'maxfps');
const panel = sampleDriverPanel('nvidia', 144);
let lines = presetChanges(card, samplePresets, panel);
const power = lines.find((l) => l.setting === 'Power management mode');
assert.equal(power.now, panel.rows.find((r) => r.key === 'nv-power').nowText);
assert.equal(power.new, 'Prefer maximum performance');
assert.ok(power.place.includes('0x1057EB71'));
const screen = lines.find((l) => l.setting === 'Screen refresh rate');
assert.equal(screen.now, '60 Hz');
assert.equal(screen.new, '144 Hz', 'the "(now 60 Hz)" part moves to Now');
// A setting already at the preset's value says so.
const vs = panel.rows.find((r) => r.key === 'nv-vsync');
vs.now = 'off';
vs.nowText = 'Off';
lines = presetChanges(card, samplePresets, panel);
assert.equal(lines.find((l) => l.setting === 'Vertical sync').new, 'Off (already)');
// Before the panel is read, Now says so rather than guessing.
assert.equal(presetChanges(card, samplePresets, null).find((l) => l.setting === 'Low Latency Mode').now, 'Not read yet');
s.presets = structuredClone(samplePresets);
s.openPreset = 'maxfps';
s.openPreview = ['preset-maxfps'];
out = renderPresets(s).value;
assert.ok(out.includes('id="pv-list-preset-maxfps"') && out.includes('NVIDIA driver, global profile (setting 0x007BA09E)'));

// --- Fast mouse note ------------------------------------------------------
const usb = structuredClone(s.usb.report);
usb.devices[0].fastPollNote = 'At 8000 Hz your CPU reads the mouse 8000 times a second.';
s.usb.report = usb;
out = renderPorts(s).value;
assert.ok(out.includes('At 8000 Hz your CPU reads the mouse'));

// --- Preview mode actions -------------------------------------------------
actions.togglePreview('fix-mouse');
assert.ok(getState().openPreview.includes('fix-mouse'));
actions.togglePreview('fix-mouse');
assert.ok(!getState().openPreview.includes('fix-mouse'), 'second press closes it');
actions.togglePreview('../x');
assert.equal(getState().openPreview.length, 0, 'odd ids are ignored');
assert.deepEqual(stillNeeded([{ id: 'mouse', title: 'Mouse' }, { id: 'hags', title: 'HAGS' }], [{ id: 'mouse', infoOnly: false }, { id: 'hags', infoOnly: false }]), ['Mouse'], 'HAGS waits for a restart');

actions.previewPc('gaming');
assert.equal(getState().gpuChoices.length, 1, 'the gaming laptop sample has a game set to the card');
out = renderPresets(getState()).value;
assert.ok(out.includes('cs2.exe') && out.includes('data-action="removeGpuChoice"') && out.includes('Put back'));
actions.removeGpuChoice(getState().gpuChoices[0]);
assert.equal(getState().gpuChoices.length, 0);
actions.previewPc('desktop');

update((st) => { st.needsRecovery = true; st.gameMode = true; });
out = renderHome(getState()).value;
assert.ok(out.includes('closed last time without turning Game mode off') && out.includes('data-action="recoverGameMode"') && out.includes('role="note"'));
actions.recoverGameMode('');
assert.ok(!getState().needsRecovery && !getState().gameMode);
assert.ok(!renderHome(getState()).value.includes('recoverGameMode'), 'banner gone');

// --- The real app, against a pretend Windows side --------------------------
assert.equal(await connect(), true);
update((st) => { st.real = true; st.needsRecovery = true; st.gameMode = true; st.gpuChoices = [...win.choices]; });
actions.dismissRecovery('');
assert.equal(getState().needsRecovery, false, 'Keep Game mode on hides the banner');
assert.equal(getState().gameMode, true, '...and leaves Game mode on');

update((st) => { st.needsRecovery = true; });
actions.recoverGameMode('');
await settle();
assert.deepEqual(win.calls.splice(0), ['gameMode false']);
assert.equal(getState().gameMode, false);
assert.equal(getState().needsRecovery, false);
assert.equal(getState().notice.title, 'Everything Game mode changed is back');

actions.removeGpuChoice('C:\\Games\\a.exe');
await settle();
assert.deepEqual(win.calls.splice(0), ['remove C:\\Games\\a.exe', 'gpu_choices', 'compat_choices'], 'both lists are read again');
assert.deepEqual(getState().gpuChoices, ['C:\\Games\\b.exe']);
assert.equal(getState().notice.title, "a.exe is back to Windows' choice");
actions.removeGpuChoice('C:\\Games\\not-listed.exe');
await settle();
assert.deepEqual(win.calls.splice(0), [], 'only a listed game can be put back');
win.failRemove = true;
actions.removeGpuChoice('C:\\Games\\b.exe');
await settle();
assert.equal(getState().notice.title, "b.exe wasn't put back");
assert.deepEqual(getState().gpuChoices, ['C:\\Games\\b.exe'], 'the list is read again, so it stays true');
assert.equal(getState().busy, null);

// Paths are escaped in the list.
update((st) => { st.gpuChoices = ['C:\\<img src=x>.exe']; });
assert.ok(!renderPresets(getState()).value.includes('<img src=x>'));

console.log('phase 2 screens: ok');
