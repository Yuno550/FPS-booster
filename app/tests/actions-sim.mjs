// Presses the real app's buttons (scan, apply fixes, Undo, Game mode, Copy my
// report) against a pretend Windows side and checks what happens.
import assert from 'node:assert/strict';

const store = new Map();
globalThis.localStorage = {
  getItem: (k) => (store.has(k) ? store.get(k) : null),
  setItem: (k, v) => store.set(k, String(v)),
  removeItem: (k) => store.delete(k),
};
globalThis.window = { setInterval() { return 1; }, clearInterval() {} };

const dist = process.argv[2];
const { initialState } = await import(`${dist}/js/mock.js`);
const sample = initialState();

const win = { calls: [], score: 60, failRestore: false, fixed: false, gameMode: false, partly: false, gameModeArgs: [] };
const report = () => ({
  checks: sample.scan.found,
  score: win.score,
  // After a partly failed apply, the fresh check still offers that fix.
  fixes: sample.fixes.map((f) => ({ ...f })).filter((f) => !(win.partly && win.fixed && f.id === 'power')),
  pc: { ...sample.pc, name: 'MYPC' },
  isAdmin: true,
  presets: structuredClone(sample.presets),
  device: 'desktop',
  builtInGraphics: false,
  twoGpus: false,
  looksLowEnd: false,
});
globalThis.__TAURI__ = {
  core: {
    invoke: async (cmd, args = {}) => {
      if (cmd === 'app_mode') return 'windows';
      win.calls.push(cmd === 'apply_fixes' ? `apply ${args.ids.join(',')}` : cmd);
      await new Promise((r) => setTimeout(r, 5));
      switch (cmd) {
        case 'run_scan':
          if (win.failScan) throw new Error(win.failScan);
          return report();
        case 'make_restore_point':
          if (win.failRestore) throw "This version of Windows can't make restore points.";
          return 'Made a Windows restore point first.';
        case 'apply_fixes':
          win.score = 80; win.fixed = true;
          if (win.applyResult) return win.applyResult;
          if (win.partly) return { applied: ['Power plan'], problems: ["Game Bar capture: Windows didn't keep the new value for HKCU:\\System\\GameConfigStore\\GameDVR_Enabled"], notes: [] };
          return { applied: ['Power plan', 'Game Mode'], problems: [], notes: ['Restart or sign out so every change kicks in.'] };
        case 'undo_all':
          if (win.score === 60 && !win.gameMode) return { restored: 0, left: [], nothingToUndo: true };
          win.score = 60; win.gameMode = false; return { restored: 15, left: [], nothingToUndo: false };
        case 'game_mode_is_on': return win.gameMode;
        case 'set_game_mode': win.gameMode = args.on; win.gameModeArgs.push(args); return { on: args.on, note: args.on ? 'Using High performance while you play.' : 'Back to Balanced.' };
        default: throw new Error(`unexpected ${cmd}`);
      }
    },
  },
};

const { connect } = await import(`${dist}/js/backend.js`);
const { getState, update } = await import(`${dist}/js/store.js`);
const { actions } = await import(`${dist}/js/actions.js`);
const settle = () => new Promise((r) => setTimeout(r, 80));
const calls = () => win.calls.splice(0);

assert.equal(await connect(), true);
update((s) => { s.real = true; s.welcome = false; s.busy = null; });

// 1. Scan reads the pretend PC.
actions.startScan('');
await settle();
assert.deepEqual(calls(), ['run_scan']);
assert.equal(getState().scan.phase, 'done');
assert.equal(getState().lastScan.score, 60);
assert.equal(getState().pc.name, 'MYPC');

// 2. Restore point on, and it fails: nothing is applied.
const picked = getState().fixes.filter((f) => f.selected && !f.infoOnly).map((f) => f.id);
assert.ok(picked.length > 0, 'some fixes are picked by default');
update((s) => { s.settings.restorePoint = true; });
win.failRestore = true;
actions.applyFixes('');
await settle();
assert.deepEqual(calls(), ['make_restore_point'], 'no fixes after a failed restore point');
assert.equal(getState().notice.tone, 'bad');
assert.ok(getState().notice.lines[0].startsWith('No fixes were applied.'), getState().notice.lines[0]);
assert.equal(getState().busy, null);

// 3. Restore point works: fixes, then a fresh check with the new score.
win.failRestore = false;
actions.applyFixes('');
actions.applyFixes(''); // a double click
await settle();
assert.deepEqual(calls(), ['make_restore_point', `apply ${picked.join(',')}`, 'run_scan'], 'one apply, then a check');
assert.equal(getState().notice.tone, 'good');
assert.equal(getState().notice.lines[0], 'Your score went from 60 to 80.');
assert.ok(getState().notice.lines.includes('Made a Windows restore point first.'));
assert.equal(getState().lastScan.score, 80);

// 4. Undo all puts it back and checks again.
actions.undoAll('');
await settle();
assert.deepEqual(calls(), ['undo_all', 'game_mode_is_on', 'run_scan']);
assert.equal(getState().notice.title, 'Everything is back how it was');
assert.equal(getState().lastScan.score, 60);
actions.undoAll('');
await settle();
assert.deepEqual(calls(), ['undo_all'], 'nothing to undo: no extra check');
assert.equal(getState().notice.title, 'Nothing to undo');

// 4b. Undo all while Game mode is on turns it off on Home too.
actions.toggleGameMode('');
await settle();
assert.equal(getState().gameMode, true);
assert.ok(getState().gameModeNote);
calls(); win.gameModeArgs.splice(0);
actions.undoAll('');
await settle();
assert.deepEqual(calls(), ['undo_all', 'game_mode_is_on', 'run_scan']);
assert.equal(getState().gameMode, false, 'Home shows Game mode off after Undo');
assert.equal(getState().gameModeNote, '', 'the old note is gone');

// 5. Game mode on and off.
actions.toggleGameMode('');
await settle();
assert.equal(getState().gameMode, true);
actions.toggleGameMode('');
await settle();
assert.equal(getState().gameMode, false);
assert.deepEqual(calls(), ['set_game_mode', 'set_game_mode']);
assert.deepEqual(win.gameModeArgs.splice(0), [
  { on: true, powerPlan: true, calmApps: true, game: null },
  { on: false, powerPlan: true, calmApps: true, game: null },
]);
// Only calming on: the power plan stays, background apps still calm.
update((s) => { s.settings.gameModePowerPlan = false; });
actions.toggleGameMode('');
await settle();
assert.deepEqual(win.gameModeArgs.splice(0), [{ on: true, powerPlan: false, calmApps: true, game: null }]);
actions.toggleGameMode('');
await settle();
win.gameModeArgs.splice(0);
// Both off: nothing to do, so nothing is called and the switch stays off,
// the way the PC will read it after a restart.
update((s) => { s.settings.gameModeCalmApps = false; });
actions.toggleGameMode('');
await settle();
assert.equal(getState().gameMode, false);
assert.match(getState().gameModeNote, /nothing to switch/);
assert.deepEqual(win.gameModeArgs, []);
update((s) => { s.gameMode = false; s.gameModeNote = ''; s.settings.gameModePowerPlan = true; s.settings.gameModeCalmApps = true; });
calls();

// 6. Copy my report, with and without a clipboard.
let copied = '';
Object.defineProperty(globalThis, 'navigator', { value: { clipboard: { writeText: async (t) => { copied = t; } } }, configurable: true });
actions.copyReport('');
await settle();
assert.equal(getState().notice.title, 'Report copied');
assert.ok(copied.startsWith('FrameForge 0.1.0\n'), copied.split('\n')[0]);
assert.ok(!copied.includes('MYPC'), 'PC name hidden');
assert.ok(copied.includes('Score: 60/100'));
Object.defineProperty(globalThis, 'navigator', { value: {}, configurable: true });
actions.copyReport('');
await settle();
assert.equal(getState().reportText, copied, 'shown in a box to copy by hand');

// 7. A fix Windows didn't keep is shown as not taken, never as done, and the
// fresh check pointing at it is said out loud.
const { fixTitle, stillNeeded } = await import(`${dist}/js/actions.js`);
assert.equal(fixTitle(2, 0), '2 fixes applied');
assert.equal(fixTitle(1, 1), "1 fix applied, 1 didn't take");
assert.equal(fixTitle(0, 3), 'No fixes were applied');
const dvr = sample.fixes.find((f) => f.id === 'dvr');
assert.ok(dvr, 'sample has the Game Bar fix');
assert.deepEqual(stillNeeded([dvr], [dvr]), [dvr.title]);
assert.deepEqual(stillNeeded([dvr], []), []);
win.partly = true;
win.fixed = false;
update((s) => { s.busy = null; s.fixes.forEach((f) => { f.selected = f.id === 'dvr' || f.id === 'power'; }); });
actions.applyFixes('');
await settle();
const partly = getState().notice;
assert.equal(partly.title, "1 fix applied, 1 didn't take");
assert.ok(partly.lines.some((l) => l.includes("didn't keep")), 'the reason is shown');
assert.ok(partly.lines.some((l) => l.includes('still shows') && l.includes(dvr.title)), partly.lines.join(' | '));
calls();

// 8. One fix with a line per startup app still counts as one fix applied.
win.partly = false;
win.fixed = true;
update((s) => {
  s.busy = null;
  s.fixes.forEach((f) => { f.selected = f.id === 'dvr'; });
});
win.applyResult = { applied: ['Game Bar recording'], problems: ['Steam: needs admin', 'OneDrive: not found'], notes: [] };
actions.applyFixes('');
await settle();
assert.equal(getState().notice.title, '1 fix applied');
assert.ok(getState().notice.lines.includes('Steam: needs admin'), 'the per-app lines still show');

// 9. A failed check after a change adds a line, and keeps what the change did.
win.applyResult = { applied: ['Game Bar recording'], problems: [], notes: ['Restart to finish.'] };
win.failScan = 'WMI timed out';
update((s) => { s.busy = null; s.fixes.forEach((f) => { f.selected = f.id === 'dvr'; }); });
actions.applyFixes('');
await settle();
const kept = getState().notice;
assert.equal(kept.title, '1 fix applied');
assert.ok(kept.lines.includes('Restart to finish.'), kept.lines.join(' | '));
assert.ok(kept.lines.some((l) => l.includes("check afterwards didn't finish") && l.includes('WMI timed out')), kept.lines.join(' | '));
win.applyResult = null;
win.failScan = null;

// 10. Undo waits while a check is running.
update((s) => { s.busy = null; s.scan = { phase: 'running', found: [] }; });
calls();
actions.undoAll('');
actions.undoPreset('');
await settle();
assert.deepEqual(calls(), [], 'nothing runs during a check');
update((s) => { s.scan = { phase: 'done', found: [] }; });

console.log('button simulation passes (scan, fixes, restore point, Undo, Game mode, report)');
