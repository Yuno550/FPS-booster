// Pre-release bug hunt: one regression check for each UI bug fixed on
// fix/prerelease-bug-hunt-and-polish. Runs against a pretend Windows side.
import assert from 'node:assert/strict';

const kept = new Map();
globalThis.localStorage = {
  getItem: (k) => (kept.has(k) ? kept.get(k) : null),
  setItem: (k, v) => kept.set(k, String(v)),
  removeItem: (k) => kept.delete(k),
};
globalThis.window = { setInterval() { return 1; }, clearInterval() {} };

// The fps test stays "recording" until the test lets it finish.
let finishTest = null;
const calls = [];
globalThis.__TAURI__ = {
  core: {
    invoke: async (cmd) => {
      if (cmd === 'app_mode') return 'windows';
      calls.push(cmd);
      if (cmd === 'fps_test') {
        await new Promise((r) => { finishTest = r; });
        throw 'stopped by the test';
      }
      await new Promise((r) => setTimeout(r, 2));
      throw `not part of this test: ${cmd}`;
    },
  },
};

const dist = process.argv[2];
const { actions } = await import(`${dist}/js/actions.js`);
const { getState, update } = await import(`${dist}/js/store.js`);
const { isBusy } = await import(`${dist}/js/busy.js`);
const { connect } = await import(`${dist}/js/backend.js`);
const { samplePresets } = await import(`${dist}/js/samplePresets.js`);
const { renderResults } = await import(`${dist}/js/views/results.js`);
const { renderPresets } = await import(`${dist}/js/views/presets.js`);
const settle = () => new Promise((r) => setTimeout(r, 20));

assert.equal(await connect(), true);
update((s) => {
  s.real = true;
  s.scan = { phase: 'done', found: [] };
  s.presets = structuredClone(samplePresets);
  s.presets.canApply = true;
  s.presentMon = { found: 'PresentMon-2.3.1-x64.exe', folder: 'C:\\tools' };
});

// --- 1. An fps test and a change never overlap ---------------------------
{
  const s = getState();
  assert.equal(isBusy(s), false);
  assert.equal(isBusy({ ...s, busy: 'apply' }), true);
  assert.equal(isBusy({ ...s, scan: { phase: 'running', found: [] } }), true);
  assert.equal(isBusy({ ...s, fpsTest: 'running' }), true);
}
{
  update((s) => { s.drafts.fpsGame = 'cs2.exe'; });
  actions.runFpsTest('');
  assert.equal(getState().fpsTest, 'running');
  assert.deepEqual(calls, ['fps_test']);
  // While it records, nothing that changes settings starts.
  const preset = samplePresets.presets[0].id;
  actions.applyPreset(preset);
  actions.undoPreset('');
  actions.undoAll('');
  actions.applyFixes('');
  actions.setStartup('on');
  actions.startScan('');
  actions.toggleGameMode('');
  await settle();
  assert.deepEqual(calls, ['fps_test'], 'no change or check ran during the fps test');
  assert.equal(getState().busy, null);
  // The buttons show it.
  const presetsView = renderPresets(getState()).value;
  assert.match(presetsView, /data-action="askApply" data-arg="preset:[^"]+"[^>]*aria-disabled="true"/);
  finishTest();
  await settle();
  assert.equal(getState().fpsTest, 'idle');
}
{
  // And the other way round: no fps test starts during a change.
  update((s) => { s.busy = 'preset'; });
  calls.length = 0;
  actions.runFpsTest('');
  await settle();
  assert.deepEqual(calls, [], 'no fps test during a change');
  assert.match(renderResults(getState()).value, /data-action="runFpsTest"[^>]*aria-disabled="true"/);
  update((s) => { s.busy = null; s.scan = { phase: 'running', found: [] }; });
  actions.runFpsTest('');
  await settle();
  assert.deepEqual(calls, [], 'no fps test during a check, which would slow the game');
  update((s) => { s.scan = { phase: 'done', found: [] }; });
}

// --- 7. A blank is only filled from the caller's own values ---------------
{
  const { fillBlanks } = await import(`${dist}/js/i18n/index.js`);
  assert.equal(fillBlanks('{constructor} and {toString}', {}), '{constructor} and {toString}');
  assert.equal(fillBlanks('{n} of {total}', { n: 2, total: 5 }), '2 of 5');
  assert.equal(fillBlanks('{n} left', {}), '{n} left', 'a missing value leaves the blank, so a test can find it');
}

console.log('pre-release fixes: ok');
