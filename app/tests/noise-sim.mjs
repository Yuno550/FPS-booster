// Calm Windows against a pretend Windows side: the scan's background noise
// reaches the screen, and Game mode's calmed and restored counts come back.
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
const noise = { count: 9, top: [{ name: 'OneDrive', ramMb: 120, cpu: 0.2 }], sources: [{ id: 'cloud', apps: ['OneDrive'], fix: null }] };
const win = { gameMode: false, noise };
globalThis.__TAURI__ = {
  core: {
    invoke: async (cmd, args = {}) => {
      if (cmd === 'app_mode') return 'windows';
      await new Promise((r) => setTimeout(r, 5));
      switch (cmd) {
        case 'run_scan':
          return { checks: sample.scan.found, score: 60, fixes: sample.fixes.map((f) => ({ ...f })), pc: sample.pc, isAdmin: false,
            presets: structuredClone(sample.presets), device: 'desktop', builtInGraphics: false, twoGpus: false, looksLowEnd: false, noise: win.noise };
        case 'set_game_mode':
          win.gameMode = args.on;
          return args.on
            ? { on: true, note: 'Using High performance while you play.', calmed: 14, restored: 0 }
            : { on: false, note: 'Back to Balanced. 14 background apps are back to normal.', calmed: 0, restored: 14 };
        case 'game_mode_is_on': return win.gameMode;
        default: throw new Error(`unexpected ${cmd}`);
      }
    },
  },
};

const { connect } = await import(`${dist}/js/backend.js`);
const { getState, update } = await import(`${dist}/js/store.js`);
const { actions } = await import(`${dist}/js/actions.js`);
const { renderHome } = await import(`${dist}/js/views/home.js`);
const { gameModeNews } = await import(`${dist}/js/format.js`);
const settle = () => new Promise((r) => setTimeout(r, 80));

assert.equal(await connect(), true);
update((s) => { s.real = true; s.welcome = false; s.busy = null; s.noise = null; s.gameModeCounts = null; s.scan = { phase: 'idle', found: [] }; });
assert.ok(!renderHome(getState()).value.includes('Background noise'), 'no sample card in the real app before a check');

// 1. The scan's noise reaches the card.
actions.startScan('');
await settle();
assert.deepEqual(getState().noise, noise);
update((s) => { s.showHomeMore = true; }); // the card sits under More details
const o = renderHome(getState()).value;
assert.ok(o.includes('9 programs are running besides Windows.') && o.includes('Running: OneDrive'));

// 2. An older Windows side with no noise in its report shows no card.
win.noise = undefined;
actions.startScan('');
await settle();
assert.equal(getState().noise, null);
assert.ok(!renderHome(getState()).value.includes('Background noise'));

// 3. Game mode's counts, for the screen reader.
actions.toggleGameMode('');
await settle();
assert.deepEqual(getState().gameModeCounts, { calmed: 14, restored: 0 });
assert.equal(gameModeNews(getState().gameModeCounts), '14 background apps calmed.');
actions.toggleGameMode('');
await settle();
assert.deepEqual(getState().gameModeCounts, { calmed: 0, restored: 14 });
assert.ok(renderHome(getState()).value.includes('14 background apps are back to normal.'), 'the note says they were put back');

console.log('calm windows simulation: ok');
