// Phase A against a pretend Windows side: a "Couldn't verify" check and the
// state and source fields reach the screen, and Ignore is saved on this PC.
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
const checks = [
  { area: 'Game Mode', status: 'good', detail: 'On', penalty: 0, state: { kind: 'on' }, source: 'Windows default, on (not set)' },
  { area: 'GPU scheduling', status: 'unknown', detail: "Couldn't verify: Windows said access denied", penalty: 0,
    state: { kind: 'unknown', reason: "Couldn't verify: Windows said access denied" }, source: "Windows wouldn't let FrameForge read this" },
  { area: 'Power plan', status: 'warn', detail: 'Balanced is active', penalty: 8, source: "Read from Windows' power settings" },
];
globalThis.__TAURI__ = {
  core: {
    invoke: async (cmd) => {
      if (cmd === 'app_mode') return 'windows';
      await new Promise((r) => setTimeout(r, 5));
      switch (cmd) {
        case 'run_scan':
          return { checks: structuredClone(checks), score: 92, fixes: [], pc: sample.pc, isAdmin: false,
            presets: structuredClone(sample.presets), device: 'desktop', builtInGraphics: false, twoGpus: false, looksLowEnd: false };
        default: throw new Error(`unexpected ${cmd}`);
      }
    },
  },
};

const { connect } = await import(`${dist}/js/backend.js`);
const { getState, update } = await import(`${dist}/js/store.js`);
const { actions } = await import(`${dist}/js/actions.js`);
const { renderHome } = await import(`${dist}/js/views/home.js`);
const { shownScore } = await import(`${dist}/js/format.js`);
const settle = () => new Promise((r) => setTimeout(r, 80));

assert.equal(await connect(), true);
update((s) => { s.real = true; s.welcome = false; s.busy = null; s.scan = { phase: 'idle', found: [] }; s.settings.ignoredChecks = []; });

// 1. The scan's states and notes reach the screen.
actions.startScan('');
await settle();
const found = getState().scan.found;
assert.equal(found.find((c) => c.area === 'GPU scheduling').state.kind, 'unknown');
let o = renderHome(getState()).value;
assert.ok(o.includes('status-unknown') && o.includes('How we checked: Windows wouldn&#39;t let FrameForge read this'));
assert.ok(o.includes('How we checked: Windows default, on (not set)') === false, 'passed rows stay folded away');

// 2. Ignore is saved on this PC, said to screen readers, and undone by the same button.
actions.toggleIgnoreCheck('Power plan');
assert.deepEqual(getState().settings.ignoredChecks, ['Power plan']);
assert.deepEqual(getState().ignoreNews, { area: 'Power plan', ignored: true });
assert.deepEqual(JSON.parse(kept.get('frameforge.settings')).ignoredChecks, ['Power plan']);
assert.equal(shownScore(getState()), 100);
update((s) => { s.showHomeMore = true; });
o = renderHome(getState()).value;
assert.ok(o.includes('Ignored (1)'));
actions.toggleIgnoreCheck('Power plan');
assert.deepEqual(getState().settings.ignoredChecks, []);
assert.equal(getState().ignoreNews.ignored, false);
assert.equal(shownScore(getState()), 92);

// 3. A name that isn't a check on this scan does nothing.
actions.toggleIgnoreCheck('Not a check');
actions.toggleIgnoreCheck('');
assert.deepEqual(getState().settings.ignoredChecks, []);

// 4. A hand-edited settings file can't sneak in odd values.
kept.set('frameforge.settings', JSON.stringify({ ignoredChecks: ['Mouse', 'Mouse', 7, '', 'x'.repeat(200), { a: 1 }] }));
const fresh = await import(`${dist}/js/store.js?fresh`);
assert.deepEqual(fresh.getState().settings.ignoredChecks, ['Mouse']);
kept.set('frameforge.settings', JSON.stringify({ ignoredChecks: 'Mouse' }));
const fresh2 = await import(`${dist}/js/store.js?fresh2`);
assert.deepEqual(fresh2.getState().settings.ignoredChecks, []);

console.log('phase A simulation: ok');
