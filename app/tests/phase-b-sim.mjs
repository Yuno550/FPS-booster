// Phase B against a pretend Windows side: an fps test brings back its Stutter
// Autopsy and advice, and Revert sends only the changes made between A and B,
// then checks Windows again.
import assert from 'node:assert/strict';

const kept = new Map();
globalThis.localStorage = {
  getItem: (k) => (kept.has(k) ? kept.get(k) : null),
  setItem: (k, v) => kept.set(k, String(v)),
  removeItem: (k) => kept.delete(k),
};
globalThis.window = { setInterval() { return 1; }, clearInterval() {} };

const dist = process.argv[2];
const { initialState } = await import(`${dist}/js/mock.js`);
const sample = initialState();

// What core/src/runs.rs TestRun sends back, with the new fields.
const nextResult = {
  game: 'cs2.exe', frames: 9000, seconds: 60, avgFps: 101, low1Fps: 60.5, low01Fps: 40,
  medianMs: 9.9, stutterSpikes: 12, spread: 0.28, gpuBusyShare: 0.7, vsyncShare: 0,
  diagnosis: { kind: 'cpu', title: 'The CPU or the game is likely the limit', detail: 'The graphics card was busy only 70% of each frame.', rough: false },
  throttle: { nvSamples: 60, nvThermal: 0, nvPowerCap: 0, nvBattery: 0, nvPowerCable: 0, amdHotspotMax: null, gpuTempMax: 66, gpuUseAvg: 63 },
  throttleNotes: [],
  tags: { preset: 'maxfps', driver: '1.0', fixes: ['gamemode', 'power'] },
  advice: ['You have one RAM stick. CPU-limited games often gain from a second matching stick (dual channel).'],
  autopsy: {
    hitches: 12, linedUp: 5, samples: 60,
    findings: [{ kind: 'disk', title: 'SearchIndexer was reading or writing', detail: 'It read or wrote up to 80 MB/s near 5 of 12 hitches.', hitches: 5 }],
  },
};

const win = { calls: [], revert: { restored: 3, left: [], nothingToUndo: false, notes: [] }, fail: false };
globalThis.__TAURI__ = {
  core: {
    invoke: async (cmd, args = {}) => {
      if (cmd === 'app_mode') return 'windows';
      await new Promise((r) => setTimeout(r, 2));
      switch (cmd) {
        case 'fps_test':
          win.calls.push(`fps ${args.game}`);
          return structuredClone(nextResult);
        case 'revert_changes':
          win.calls.push(`revert ${args.fixes.join(',')} preset=${args.preset}`);
          if (win.fail) throw 'The backup file is locked';
          return structuredClone(win.revert);
        case 'run_scan':
          win.calls.push('scan');
          return { checks: [], score: 90, fixes: [], pc: sample.pc, isAdmin: true,
            presets: structuredClone(sample.presets), device: 'desktop', builtInGraphics: false, twoGpus: false, looksLowEnd: false };
        case 'gpu_choices':
          win.calls.push('gpu_choices');
          return [];
        default: throw `unexpected ${cmd}`;
      }
    },
  },
};

const { connect } = await import(`${dist}/js/backend.js`);
const { getState, update } = await import(`${dist}/js/store.js`);
const { actions } = await import(`${dist}/js/actions.js`);
const { renderResults } = await import(`${dist}/js/views/results.js`);
const settle = () => new Promise((r) => setTimeout(r, 60));

const base = {
  id: 'base', name: 'Baseline', date: '2026-11-24T10:00:00Z', game: 'cs2.exe', frames: 9000, seconds: 60,
  avgFps: 100, low1Fps: 60, low01Fps: 40, stutterSpikes: 30, tags: { preset: null, driver: '1.0', fixes: [] },
};

assert.equal(await connect(), true);
update((s) => {
  s.real = true;
  s.welcome = false;
  s.busy = null;
  s.presentMon = { found: 'PresentMon-2.6.0-x64.exe', folder: 'C:\\x' };
  s.fpsRuns = [structuredClone(base)];
  s.compare = { a: '', b: '' };
  s.drafts.fpsGame = 'cs2.exe';
  s.drafts.fpsSeconds = 60;
  s.drafts.fpsName = '';
});

// 1. The test's autopsy and advice are kept, saved and shown.
actions.runFpsTest('');
await settle();
assert.deepEqual(win.calls.splice(0), ['fps cs2.exe']);
let s = getState();
const b = s.fpsRuns[1];
assert.equal(b.autopsy.hitches, 12);
assert.equal(b.advice.length, 1);
assert.ok(JSON.parse(kept.get('frameforge.fpsRuns'))[1].autopsy.findings[0].kind === 'disk');
let o = renderResults(s).value;
assert.ok(o.includes('5 of 12 hitches lined up with something else going on'));
assert.ok(o.includes('SearchIndexer was reading or writing'));

// 2. +1% is within the noise: Revert offered for the fixes and the preset.
assert.ok(o.includes('No measurable gain.'));
assert.ok(o.includes(`data-action="revertChanges" data-arg="${b.id}"`));

// 3. Revert sends only what changed between the tests, then checks Windows again.
update((st) => { if (st.presets) st.presets.applied = 'maxfps'; });
actions.revertChanges(b.id);
assert.equal(getState().busy, 'revert');
actions.revertChanges(b.id);
await settle();
assert.deepEqual(win.calls.splice(0), ['revert gamemode,power preset=true', 'gpu_choices', 'scan'], 'one revert, even after two presses');
s = getState();
assert.equal(s.busy, null);
assert.equal(s.notice.title, 'Reverted');
assert.ok(s.notice.lines[0].startsWith('Put back: ') && s.notice.lines[0].endsWith('Your other fixes stay on.'));
assert.equal(s.history[s.history.length - 1].note, 'Reverted after an fps test');

// 4. Already undone: says so and doesn't scan.
win.revert = { restored: 0, left: [], nothingToUndo: true, notes: [] };
update((st) => { if (st.presets) st.presets.applied = 'maxfps'; });
actions.revertChanges(b.id);
await settle();
assert.deepEqual(win.calls.splice(0), ['revert gamemode,power preset=true']);
assert.equal(getState().notice.title, 'Nothing to revert');

// 5. Something couldn't be put back: the notice lists it.
win.revert = { restored: 1, left: ['Game Mode: access denied'], nothingToUndo: false, notes: [] };
update((st) => { if (st.presets) st.presets.applied = 'maxfps'; });
actions.revertChanges(b.id);
await settle();
win.calls.splice(0);
assert.equal(getState().notice.tone, 'bad');
assert.ok(getState().notice.lines.includes('Game Mode: access denied'));

// 6. A failure is said plainly, and the app isn't left busy.
win.fail = true;
update((st) => { if (st.presets) st.presets.applied = 'maxfps'; });
actions.revertChanges(b.id);
await settle();
assert.deepEqual(win.calls.splice(0), ['revert gamemode,power preset=true']);
assert.equal(getState().notice.title, "Revert didn't run");
assert.deepEqual(getState().notice.lines, ['The backup file is locked']);
assert.equal(getState().busy, null);

// 6b. The preset changed after test B: Revert puts back only the fixes and
// says why the preset stayed.
win.fail = false;
win.revert = { restored: 2, left: [], nothingToUndo: false, notes: [] };
update((st) => { if (st.presets) st.presets.applied = 'balanced'; });
actions.revertChanges(b.id);
await settle();
assert.deepEqual(win.calls.splice(0), ['revert gamemode,power preset=false', 'scan'], 'the preset picked after B stays');
assert.ok(getState().notice.lines.some((l) => l.startsWith('The graphics preset changed after test B')));

// 7. A test that helped is never reverted.
win.fail = false;
update((st) => { st.fpsRuns[1].avgFps = 108; });
actions.revertChanges(b.id);
await settle();
assert.deepEqual(win.calls, []);

console.log('phase-b-sim: all passed');
