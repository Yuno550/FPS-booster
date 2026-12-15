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

const win = { latency: 'off', calls: [], score: 60, failRestore: false, fixed: false, gameMode: false, partly: false, gameModeArgs: [] };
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
      // Reading which games use the graphics card only reads: counted on its own.
      if (cmd === 'gpu_choices') { win.choiceReads = (win.choiceReads ?? 0) + 1; return []; }
      if (cmd === 'compat_choices') { win.compatReads = (win.compatReads ?? 0) + 1; return []; }
      if (cmd === 'apply_fixes') { win.startupArgs = args.startup; win.taskArgs = args.tasks; win.recycleArgs = args.recycle; }
      win.calls.push(cmd === 'apply_fixes' ? `apply ${args.ids.join(',')}` : cmd);
      await new Promise((r) => setTimeout(r, 5));
      switch (cmd) {
        case 'run_scan':
          if (win.duringScan) { win.duringScan(); win.duringScan = null; }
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
          win.score = 60; win.gameMode = false; return { restored: 15, left: [], nothingToUndo: false, ...(win.undoNotes ? { notes: win.undoNotes } : {}) };
        case 'game_mode_is_on': win.busyAtGameModeRead = getState().busy; return win.gameMode;
        case 'driver_panel': {
          win.panelArgs = args;
          const latency = win.latency; // what the driver held when asked
          if (win.slowPanel) await new Promise((r) => setTimeout(r, 40));
          return { app: 'NVIDIA Control Panel', rows: [
            { key: 'nv-latency', label: 'Low Latency Mode', why: 'w', source: 's', choices: [{ id: 'off', label: 'Off' }, { id: 'on', label: 'On' }],
              suggested: 'on', now: latency, nowText: latency === 'on' ? 'On' : 'Off (driver default)', changed: latency === 'on', supported: true, presetManaged: true },
            { key: 'nv-shader', label: 'Shader Cache Size', why: 'w', source: 's', choices: [{ id: '100gb', label: '100 GB' }],
              suggested: '100gb', nowText: 'Driver default', changed: false, supported: true, presetManaged: false },
          ] };
        }
        case 'driver_set':
          win.setArgs = args;
          if (win.throwSet) throw win.throwSet;
          if (win.failSet) return { applied: [], problems: ["Low Latency Mode: the NVIDIA driver didn't keep this setting."], notes: [] };
          win.latency = args.choice;
          return { applied: ['Low Latency Mode: On'], problems: [], notes: ["Balanced isn't marked as on any more, since you changed one of its settings by hand."] };
        case 'apply_preset':
          if (win.failPreset) throw win.failPreset;
          return { applied: ['Low Latency Mode: On'], problems: [], notes: [], markedOn: true };
        case 'driver_put_back': win.latency = 'off'; return { applied: ['Low Latency Mode: put back'], problems: [], notes: [] };
        case 'set_game_mode': win.gameMode = args.on; win.gameModeArgs.push(args); return { on: args.on, note: args.on ? 'Using High performance while you play.' : 'Back to Balanced.' };
        default: throw new Error(`unexpected ${cmd}`);
      }
    },
  },
};

const { backend, connect } = await import(`${dist}/js/backend.js`);
const { getState, update } = await import(`${dist}/js/store.js`);
const { actions } = await import(`${dist}/js/actions.js`);
const settle = () => new Promise((r) => setTimeout(r, 80));
const calls = () => win.calls.splice(0);

// A call made before connect() has its answer waits for it, instead of
// failing with "Not connected" (a click in the first moment after start-up).
assert.equal(await backend.gameModeIsOn(), false, 'an early call reaches the Windows side');
assert.deepEqual(calls(), ['game_mode_is_on']);
assert.equal(await connect(), true);
// Like main.ts's blankState: nothing read yet.
update((s) => { s.real = true; s.welcome = false; s.busy = null; s.driver = { phase: 'idle', panel: null, error: '', busyKey: '' }; });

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
assert.deepEqual(calls(), ['undo_all', 'game_mode_is_on', 'run_scan', 'start_with_windows_status']);
assert.equal(win.choiceReads, 1, 'Undo all reads the graphics card list again');
assert.equal(win.busyAtGameModeRead, 'undo', 'Undo all stays busy until its check starts');
assert.equal(getState().busy, null);
assert.equal(getState().notice.title, 'Everything is back how it was');
assert.equal(getState().lastScan.score, 60);
actions.undoAll('');
await settle();
assert.deepEqual(calls(), ['undo_all'], 'nothing to undo: no extra check');
assert.equal(getState().notice.title, 'Nothing to undo');

// 4a. Undo all shows its parts' notes.
win.score = 80;
win.undoNotes = ['Your screen stayed at 144 Hz, as you set it.'];
actions.undoAll('');
await settle();
win.undoNotes = null;
calls();
assert.equal(getState().notice.title, 'Everything is back how it was');
assert.ok(getState().notice.lines.includes('Your screen stayed at 144 Hz, as you set it.'), 'the note is shown');

// 4b. Undo all while Game mode is on turns it off on Home too.
actions.toggleGameMode('');
await settle();
assert.equal(getState().gameMode, true);
assert.ok(getState().gameModeNote);
calls(); win.gameModeArgs.splice(0);
actions.undoAll('');
await settle();
assert.deepEqual(calls(), ['undo_all', 'game_mode_is_on', 'run_scan', 'start_with_windows_status']);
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
  { on: true, powerPlan: true, calmApps: true, stopWallpaper: false, game: null },
  { on: false, powerPlan: true, calmApps: true, stopWallpaper: false, game: null },
]);
// Only calming on: the power plan stays, background apps still calm.
update((s) => { s.settings.gameModePowerPlan = false; });
actions.toggleGameMode('');
await settle();
assert.deepEqual(win.gameModeArgs.splice(0), [{ on: true, powerPlan: false, calmApps: true, stopWallpaper: false, game: null }]);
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
assert.ok(copied.startsWith('TweakHawk 0.1.0-beta.5.2\n'), copied.split('\n')[0]);
assert.ok(!copied.includes('MYPC'), 'PC name hidden');
assert.ok(copied.includes('Score: 60/100'));
Object.defineProperty(globalThis, 'navigator', { value: {}, configurable: true });
actions.copyReport('');
await settle();
assert.equal(getState().reportText, copied, 'shown in a box to copy by hand');
actions.startScan('');
await settle();
calls();
assert.equal(getState().reportText, '', 'a new check clears the old report box');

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

// 8b. Two startup apps with the same name (your Run key and the all-users
// one): each has its own switch, and Apply sends only the one you picked.
update((s) => {
  s.busy = null;
  const startup = s.fixes.find((f) => f.id === 'startup');
  startup.selected = true;
  startup.apps = [
    { id: 'HKCU:\\Run|Updater', name: 'Updater', command: 'C:\\Users\\a\\updater.exe', needsAdmin: false, usuallySafe: false, selected: false },
    { id: 'HKLM:\\Run32|Updater', name: 'Updater', command: 'C:\\Program Files (x86)\\updater.exe', needsAdmin: true, usuallySafe: false, selected: false },
  ];
  s.fixes.forEach((f) => { if (f.id !== 'startup') f.selected = false; });
});
actions.toggleStartupApp('HKLM:\\Run32|Updater');
{
  const apps = getState().fixes.find((f) => f.id === 'startup').apps;
  assert.deepEqual(apps.map((a) => a.selected), [false, true], 'only that one is switched');
}
win.applyResult = { applied: ['Startup apps'], problems: [], notes: [] };
actions.applyFixes('');
await settle();
assert.deepEqual(win.startupArgs, ['HKLM:\\Run32|Updater'], 'the id goes to Windows, not the name');
calls();

// 8c. Scheduled tasks: none picked for you, so the fix alone sends nothing;
// a ticked task goes by its full name, and only with the tasks fix.
update((s) => {
  s.busy = null;
  s.fixes = s.fixes.filter((f) => f.id !== 'sched-tasks');
  s.fixes.push({ id: 'sched-tasks', title: 'Choose scheduled tasks to turn off (2 found)', why: 'w', risk: 'moderate', undoable: true, needsAdmin: true, infoOnly: false, gain: 0, selected: true,
    tasks: [
      { id: '\\Vendor\\Helper', name: 'Helper', folder: '\\Vendor\\', program: 'C:\\V\\h.exe', when: 'Every day', selected: false },
      { id: '\\Other\\Helper', name: 'Helper', folder: '\\Other\\', program: 'C:\\O\\h.exe', when: 'Every day', selected: false },
    ] });
  s.fixes.forEach((f) => { if (f.id !== 'sched-tasks') f.selected = false; });
});
actions.applyFixes('');
await settle();
assert.deepEqual(calls(), [], 'the tasks fix with no task ticked does nothing');
actions.toggleTask('\\Other\\Helper');
assert.deepEqual(getState().fixes.find((f) => f.id === 'sched-tasks').tasks.map((x) => x.selected), [false, true], 'only that one is switched');
update((s) => { s.isAdmin = false; });
actions.toggleTask('\\Vendor\\Helper');
assert.equal(getState().fixes.find((f) => f.id === 'sched-tasks').tasks[0].selected, false, 'without admin they stay off');
update((s) => { s.isAdmin = true; });
win.applyResult = { applied: ['Scheduled tasks'], problems: [], notes: [] };
actions.applyFixes('');
await settle();
assert.deepEqual(win.taskArgs, ['\\Other\\Helper'], 'the full name goes to Windows');
calls();
update((s) => { s.busy = null; s.fixes.forEach((f) => { f.selected = f.id === 'dvr'; }); });
actions.applyFixes('');
await settle();
assert.deepEqual(win.taskArgs, [], 'no tasks without the tasks fix');
calls();
update((s) => { s.fixes = s.fixes.filter((f) => f.id !== 'sched-tasks'); });

// 8d. The Recycle Bin: nothing without the second box ticked for the size
// shown; a new size asks again; the size goes to Windows with the fix.
update((s) => {
  s.busy = null;
  s.recycleOk = undefined;
  s.fixes = s.fixes.filter((f) => f.id !== 'recycle-bin');
  s.fixes.forEach((f) => { f.selected = false; });
  s.fixes.push({ id: 'recycle-bin', title: 'Empty the Recycle Bin (2.4 GB)', why: 'w', risk: 'moderate', undoable: false, needsAdmin: false, infoOnly: false, gain: 0, selected: true, bytes: 2_576_980_378 });
});
actions.applyFixes('');
await settle();
assert.deepEqual(calls(), [], 'no second box, nothing happens');
actions.toggleRecycleOk('');
assert.equal(getState().recycleOk, 2_576_980_378);
update((s) => { s.fixes.find((f) => f.id === 'recycle-bin').bytes = 3_000_000_000; });
actions.applyFixes('');
await settle();
assert.deepEqual(calls(), [], 'a new size needs a new yes');
actions.toggleRecycleOk('');
win.applyResult = { applied: ['Recycle Bin'], problems: [], notes: [] };
actions.applyFixes('');
await settle();
assert.equal(win.recycleArgs, 3_000_000_000, 'the size you said yes to goes along');
calls();
update((s) => { s.busy = null; s.fixes.forEach((f) => { f.selected = f.id === 'dvr'; }); });
actions.applyFixes('');
await settle();
assert.equal(win.recycleArgs, null, 'no size without the fix');
calls();
update((s) => { s.fixes = s.fixes.filter((f) => f.id !== 'recycle-bin'); s.recycleOk = undefined; });

// 8e. Each fix's own result from Apply is kept for its chip and saved on this
// PC; Undo all clears every chip, since it puts every fix back.
win.applyResult = { applied: ['Game Bar capture'], problems: ['Power plan: Windows said no'], notes: [], appliedIds: ['dvr'], failedIds: ['power'] };
update((s) => { s.busy = null; s.fixResults = {}; s.fixes.forEach((f) => { f.selected = f.id === 'dvr' || f.id === 'power'; }); });
actions.applyFixes('');
await settle();
{
  const r = getState().fixResults;
  assert.equal(r.dvr?.result, 'applied');
  assert.equal(r.power?.result, 'failed');
  assert.ok(Number.isFinite(r.dvr.at) && r.dvr.at > 0);
  assert.deepEqual(JSON.parse(store.get('frameforge.fixResults')), r, 'saved for the next start');
}
calls();
win.applyResult = null;
actions.undoAll('');
await settle();
assert.deepEqual(getState().fixResults, {}, 'Undo all clears the chips');
assert.equal(store.get('frameforge.fixResults'), '{}');
calls();
update((s) => { s.busy = null; });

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

// 9b. Another notice (an fps test) replaced Apply's during the check: the
// score line and a failed check's line don't land in it.
const fpsNotice = { tone: 'good', title: 'cs2.exe: 140 fps average', lines: ['Worst 1%: 80 fps, from 6000 frames.'] };
for (const fail of [null, 'WMI timed out']) {
  win.applyResult = { applied: ['Game Bar recording'], problems: [], notes: [] };
  win.failScan = fail;
  win.duringScan = () => update((s) => { s.notice = structuredClone(fpsNotice); });
  update((s) => { s.busy = null; s.fixes.forEach((f) => { f.selected = f.id === 'dvr'; }); });
  actions.applyFixes('');
  await settle();
  const n = getState().notice;
  if (fail) assert.equal(n.title, "The check didn't finish", 'a failed check gets its own notice');
  else assert.deepEqual(n, fpsNotice, 'the fps notice is left as it was');
  assert.ok(!n.lines.some((l) => l.includes('score went')), 'no score line in another notice');
}
win.applyResult = null;
win.failScan = null;
calls();

// 9c. A fix Windows already had changed nothing and didn't fail: no
// "didn't work" count, and the notice says it was already set.
win.applyResult = { applied: [], unchanged: ['Game Bar capture'], problems: [], notes: ['Game Bar capture was already off.'] };
update((s) => { s.busy = null; s.fixes.forEach((f) => { f.selected = f.id === 'dvr'; }); });
actions.applyFixes('');
await settle();
assert.equal(getState().notice.tone, 'good');
assert.equal(getState().notice.title, 'Windows already had these settings');
win.applyResult = { applied: ['Power plan'], unchanged: ['Game Bar capture'], problems: [], notes: [] };
update((s) => { s.busy = null; s.fixes.forEach((f) => { f.selected = f.id === 'dvr' || f.id === 'power'; }); });
actions.applyFixes('');
await settle();
assert.ok(!/didn.t work|couldn.t/i.test(getState().notice.title), 'the unchanged fix is not counted as failed');
win.applyResult = null;
calls();

// 10. Undo waits while a check is running.
update((s) => { s.busy = null; s.scan = { phase: 'running', found: [] }; });
calls();
actions.undoAll('');
actions.undoPreset('');
await settle();
assert.deepEqual(calls(), [], 'nothing runs during a check');
update((s) => { s.scan = { phase: 'done', found: [] }; });

// 11. The driver panel: read once when Presets opens, change one, put it back.
update((s) => { s.busy = null; s.presets.applied = 'balanced'; s.pc.kind = 'Gaming laptop'; s.lowEnd = true; });
calls();
actions.go('presets');
await settle();
assert.deepEqual(calls(), ['driver_panel'], 'Presets reads the panel the first time');
assert.deepEqual(win.panelArgs, { laptop: true, lowEnd: true });
assert.equal(getState().driver.panel.rows[0].now, 'off');
actions.go('home');
actions.go('presets');
await settle();
assert.deepEqual(calls(), [], 'and not every time');
actions.setDriver('nv-latency:off');
actions.setDriver('nv-latency:nope');
actions.setDriver('nv-nothing:on');
await settle();
assert.deepEqual(calls(), [], 'the value it already has, or one it doesn\'t know, changes nothing');
actions.setDriver('nv-latency:on');
actions.setDriver('nv-latency:on'); // a double click
await settle();
assert.deepEqual(calls(), ['driver_set', 'driver_panel'], 'one change, then a fresh read');
assert.equal(win.setArgs.key, 'nv-latency');
assert.equal(getState().notice.title, 'Low Latency Mode: On');
assert.equal(getState().presets.applied, undefined, 'a preset setting changed by hand: the preset is no longer on');
assert.ok(getState().driver.panel.rows[0].changed);
update((s) => { s.presets.applied = 'max'; });
actions.putBackDriver('nv-latency');
await settle();
assert.equal(getState().presets.applied, undefined, 'a preset setting put back by hand: the preset is no longer on');
assert.deepEqual(calls(), ['driver_put_back', 'driver_panel']);
assert.equal(getState().notice.title, 'Low Latency Mode is back how it was');
assert.equal(getState().driver.panel.rows[0].now, 'off');
win.failSet = true;
actions.setDriver('nv-latency:on');
await settle();
assert.equal(getState().notice.tone, 'bad');
assert.equal(getState().notice.title, "Low Latency Mode didn't change", 'a setting the driver didn\'t keep is never shown as done');
win.failSet = false;
assert.equal(getState().busy, null);
// A change made while a read is still out: the old read can't win, a fresh one follows.
win.latency = 'off';
actions.loadDriver('');
await settle();
calls();
win.slowPanel = true;
actions.loadDriver('');
await new Promise((r) => setTimeout(r, 1));
actions.setDriver('nv-latency:on');
await settle();
await settle();
win.slowPanel = false;
assert.deepEqual(calls(), ['driver_panel', 'driver_set', 'driver_panel'], 'the read asked for during the first one runs after it');
assert.equal(getState().driver.panel.rows[0].now, 'on', 'the panel ends with the value after the change');
assert.equal(getState().driver.phase, 'done');
// A new check can change the suggestions (laptop, low-end PC), so the panel is read again.
calls();
actions.startScan('');
await settle();
assert.deepEqual(calls(), ['run_scan', 'driver_panel'], 'a check reads the panel again');
assert.deepEqual(win.panelArgs, { laptop: false, lowEnd: false }, 'with what the new check found');

// 12. A driver change is a hand change: Put back undoes it, not Undo preset.
update((s) => { s.busy = null; s.presets.hasBackup = false; s.notice = null; });
win.latency = 'off';
actions.loadDriver('');
await settle();
calls();
actions.setDriver('nv-latency:on');
await settle();
assert.deepEqual(calls(), ['driver_set', 'driver_panel']);
assert.equal(getState().presets.hasBackup, false, 'Undo preset leaves hand changes alone, so it stays hidden');
// A driver change that errors may still have changed the setting (the backup
// save comes after the write): the panel is read again and nothing is claimed.
win.latency = 'on';
win.throwSet = "Couldn't save the backup file.";
actions.setDriver('nv-latency:off');
await settle();
win.throwSet = null;
assert.deepEqual(calls(), ['driver_set', 'driver_panel'], 'the panel is read again after an error');
assert.equal(getState().notice.title, 'Low Latency Mode may not have changed');
assert.ok(!/didn't change|wasn't/.test(getState().notice.title), 'no claim that nothing changed');

// 13. A preset that errors: the check runs anyway, so the screen shows the PC.
update((s) => { s.busy = null; s.notice = null; s.presets.canApply = true; delete s.presets.applied; s.presets.hasBackup = false; });
win.failPreset = "Couldn't save the backup file.";
actions.applyPreset('maxfps');
await settle();
win.failPreset = null;
assert.deepEqual(calls().filter((c) => c !== 'driver_panel'), ['apply_preset', 'run_scan'], 'a check after the error too');
assert.match(getState().notice.title, /may be partly applied, check below/);
assert.ok(getState().notice.lines.includes("Couldn't save the backup file."));
// A preset that works shows Undo straight away, even if the check after it fails.
win.failScan = 'WMI timed out';
update((s) => { s.busy = null; s.notice = null; s.presets.hasBackup = false; });
actions.applyPreset('maxfps');
await settle();
win.failScan = null;
calls();
assert.equal(getState().presets.hasBackup, true, 'Undo preset shows after Apply');

// 14. Post-change rescan (keepNotice = true) preserves prior fix selection
// instead of resetting checkboxes to backend defaults; fresh startScan resets.
{
  win.partly = false;
  win.fixed = false;
  win.applyResult = { applied: ['Game Bar recording'], problems: [], notes: [] };
  actions.startScan('');
  await settle();
  calls();
  const defaultSelected = getState().fixes.filter((f) => f.selected && !f.infoOnly).map((f) => f.id);
  assert.ok(defaultSelected.length >= 2, 'sample has multiple default-selected fixes');
  const keepId = 'dvr';
  const untickedDefault = defaultSelected.find((id) => id !== keepId);
  assert.ok(untickedDefault, 'found a default-selected fix to untick');
  update((s) => {
    s.busy = null;
    s.settings.restorePoint = false;
    s.fixes.forEach((f) => { f.selected = f.id === keepId; });
  });
  actions.applyFixes('');
  await settle();
  win.applyResult = null;
  calls();
  const afterApply = getState().fixes;
  assert.equal(afterApply.find((f) => f.id === untickedDefault)?.selected, false, 'unticked default fix stays unticked after post-Apply rescan');
  assert.equal(afterApply.find((f) => f.id === keepId)?.selected, true, 'previously selected fix keeps its selection if still present');
  // A fresh user scan (keepNotice = false) restores backend defaults.
  actions.startScan('');
  await settle();
  calls();
  assert.equal(getState().fixes.find((f) => f.id === untickedDefault)?.selected, true, 'fresh startScan restores backend default selection');
}

// 15. A rescan after a change keeps the child ticks the person had, and a
// child they never saw stays unticked (its fix is unticked too).
{
  const mk = (apps) => ({ id: 'startup', title: 'Choose startup apps', why: 'w', risk: 'moderate', undoable: true, needsAdmin: false, infoOnly: false, gain: 0, selected: true,
    apps: apps.map(([id, selected]) => ({ id, name: id, command: 'c', needsAdmin: false, usuallySafe: true, selected })) });
  const withStartup = (apps) => { sample.fixes = sample.fixes.filter((f) => f.id !== 'startup'); sample.fixes.push(mk(apps)); };
  win.partly = false; win.fixed = false;
  win.applyResult = { applied: ['Game Bar recording'], problems: [], notes: [] };
  withStartup([['A', true], ['B', false]]);
  actions.startScan('');
  await settle();
  calls();
  // The person keeps A ticked, B unticked; the fix stays ticked.
  update((s) => {
    s.busy = null; s.settings.restorePoint = false;
    s.fixes.forEach((f) => { f.selected = f.id === 'startup' || f.id === 'dvr'; });
    const st = s.fixes.find((f) => f.id === 'startup');
    st.apps.find((a) => a.id === 'A').selected = true;
    st.apps.find((a) => a.id === 'B').selected = false;
  });
  // Backend now pre-picks B too (default), same children as before.
  withStartup([['A', false], ['B', true]]);
  actions.applyFixes('');
  await settle();
  calls();
  let st = getState().fixes.find((f) => f.id === 'startup');
  assert.deepEqual(st.apps.map((a) => a.selected), [true, false], 'child ticks the person had are kept, not reset to backend defaults');
  assert.equal(st.selected, true, 'fix with only known children keeps its tick');
  // A new child appears: it stays unticked and the fix is unticked.
  update((s) => { s.busy = null; s.fixes.forEach((f) => { f.selected = f.id === 'startup' || f.id === 'dvr'; }); });
  withStartup([['A', true], ['B', true], ['C', true]]);
  actions.applyFixes('');
  await settle();
  win.applyResult = null;
  calls();
  st = getState().fixes.find((f) => f.id === 'startup');
  assert.equal(st.apps.find((a) => a.id === 'C').selected, false, 'a child the person never saw is not ticked');
  assert.equal(st.selected, false, 'a fix with an unseen child is unticked');
  sample.fixes = sample.fixes.filter((f) => f.id !== 'startup');
}

console.log('button simulation passes (scan, fixes, restore point, Undo, Game mode, report, driver panel)');
