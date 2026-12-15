// Phase C against a pretend Windows side: the scan's known-good copy and
// drift reach the screen, Save and Forget call Windows' own file commands,
// and Restore my setup runs the normal fixes and preset, then checks again.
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
const SAVED = 1_763_640_000;
const gamemode = { ...sample.fixes.find((f) => f.id === 'gamemode'), changes: [{ setting: 'Game Mode', place: 'HKCU:\\Software\\Microsoft\\GameBar\\AutoGameModeEnabled', now: '0', new: '1' }] };
const drift = {
  savedAt: SAVED,
  items: [{ area: 'Game Mode', was: 'On', now: 'Off' }],
  fixes: ['gamemode'],
  preset: 'maxfps',
  explainOnly: 0,
};
const win = { calls: [], drift: structuredClone(drift), failApply: false };
const report = () => ({
  checks: [{ area: 'Game Mode', status: 'bad', detail: 'Off', penalty: 10, state: { kind: 'off' } }],
  score: 90, fixes: [structuredClone(gamemode)], pc: sample.pc, isAdmin: true,
  presets: { ...structuredClone(sample.presets), applied: undefined, canApply: true },
  device: 'desktop', builtInGraphics: false, twoGpus: false, looksLowEnd: false,
  knownGood: { savedAt: SAVED, score: 96, checks: 24 },
  ...(win.drift ? { drift: structuredClone(win.drift) } : {}),
});
globalThis.__TAURI__ = {
  core: {
    invoke: async (cmd, args = {}) => {
      if (cmd === 'app_mode') return 'windows';
      await new Promise((r) => setTimeout(r, 2));
      switch (cmd) {
        case 'run_scan': win.calls.push('scan'); return report();
        case 'save_known_good': win.calls.push('save'); return { savedAt: SAVED + 100, score: 96, checks: 24 };
        case 'forget_known_good': win.calls.push('forget'); return null;
        case 'make_restore_point': win.calls.push('restore point'); return 'Restore point made.';
        case 'apply_fixes':
          win.calls.push(`apply ${args.ids.join(',')} startup=${args.startup.length}`);
          if (win.failApply) throw 'The backup file is locked';
          win.drift = null;
          return { applied: args.ids, problems: [], notes: [] };
        case 'apply_preset':
          win.calls.push(`preset ${args.id}`);
          return { applied: ['Low latency'], problems: [], notes: [] };
        case 'own_usage': win.calls.push('own'); return { ramMb: 151, cpu: 0.4, processes: 5 };
        default: throw `unexpected ${cmd}`;
      }
    },
  },
};

const { connect, backend } = await import(`${dist}/js/backend.js`);
const { getState, update } = await import(`${dist}/js/store.js`);
const { actions } = await import(`${dist}/js/actions.js`);
const { renderHome } = await import(`${dist}/js/views/home.js`);
const settle = () => new Promise((r) => setTimeout(r, 60));

assert.equal(await connect(), true);
update((s) => {
  s.real = true;
  s.welcome = false;
  s.busy = null;
  s.scan = { phase: 'idle', found: [] };
  s.knownGood = null;
  s.drift = null;
  s.settings.restorePoint = false;
});

// 1. The scan's copy and drift reach Home.
actions.startScan('');
await settle();
assert.deepEqual(win.calls.splice(0), ['scan']);
let s = getState();
assert.equal(s.knownGood.score, 96);
assert.deepEqual(s.drift.fixes, ['gamemode']);
let o = renderHome(s).value;
assert.ok(o.includes('1 thing changed since your good setup'));
assert.ok(o.includes('Restore my setup'));

// 2. Restore: preview first, then the normal fix and preset, then a check.
actions.restoreSetup('');
assert.deepEqual(win.calls, [], 'nothing runs until the preview is open');
actions.toggleDriftRestore('');
o = renderHome(getState()).value;
assert.ok(o.includes('Turn on Windows Game Mode') && o.includes('the Most fps graphics mode'));
actions.restoreSetup('');
assert.equal(getState().busy, 'restore');
actions.restoreSetup('');
await settle();
assert.deepEqual(win.calls.splice(0), ['apply gamemode startup=0', 'preset maxfps', 'scan'], 'once, even after two presses');
s = getState();
assert.equal(s.busy, null);
assert.equal(s.notice.title, 'Your setup is restored');
assert.ok(s.notice.lines[0].startsWith('Put back: Turn on Windows Game Mode, the Most fps graphics mode.'));
assert.equal(s.drift, null, 'the fresh check shows nothing changed');
assert.equal(s.driftOpen, false);
assert.equal(s.history[s.history.length - 1].note, 'Restored my good setup');
assert.ok(!renderHome(s).value.includes('drift-title'));

// 3. With "Make a restore point" on, that comes first, like Apply fixes.
win.drift = structuredClone(drift);
update((st) => { st.settings.restorePoint = true; });
actions.startScan('');
await settle();
win.calls.splice(0);
actions.toggleDriftRestore('');
actions.restoreSetup('');
await settle();
assert.deepEqual(win.calls.splice(0), ['restore point', 'apply gamemode startup=0', 'preset maxfps', 'scan']);
update((st) => { st.settings.restorePoint = false; });

// 4. A failure is said plainly, and Windows is checked again.
win.drift = structuredClone(drift);
win.failApply = true;
actions.startScan('');
await settle();
win.calls.splice(0);
actions.toggleDriftRestore('');
actions.restoreSetup('');
await settle();
assert.deepEqual(win.calls.splice(0), ['apply gamemode startup=0', 'scan']);
assert.equal(getState().notice.title, "Restore didn't run");
assert.deepEqual(getState().notice.lines, ['The backup file is locked']);
assert.equal(getState().busy, null);
win.failApply = false;

// 5. Save and Forget call Windows' own file commands and change nothing else.
actions.saveKnownGood('');
await settle();
assert.deepEqual(win.calls.splice(0), ['save']);
s = getState();
assert.equal(s.knownGood.savedAt, SAVED + 100);
assert.equal(s.drift, null);
assert.ok(s.notice.lines[0].startsWith('TweakHawk saved what 24 checks found.'));
actions.forgetKnownGood('');
await settle();
assert.deepEqual(win.calls.splice(0), ['forget']);
assert.equal(getState().knownGood, null);

// 6. TweakHawk's own usage comes from its own command.
assert.deepEqual(await backend.ownUsage(), { ramMb: 151, cpu: 0.4, processes: 5 });
assert.deepEqual(win.calls.splice(0), ['own']);

console.log('phase C simulation: ok');
