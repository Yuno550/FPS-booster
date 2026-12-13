// Runs the real game profile watcher against a pretend Windows side, tick by
// tick, and checks what it asks Windows to do.
import assert from 'node:assert/strict';

const store = new Map();
globalThis.localStorage = {
  getItem: (k) => (store.has(k) ? store.get(k) : null),
  setItem: (k, v) => store.set(k, String(v)),
  removeItem: (k) => store.delete(k),
};
let tickFn = null;
globalThis.window = { setInterval(fn) { tickFn = fn; return 1; }, clearInterval() {} };

// Pretend Windows.
const win = { running: [], preset: null, gameMode: false, calls: [], failApply: false, failList: false, gpuSet: false, failGpu: false, gameModeArgs: [], panelReads: 0 };
globalThis.__TAURI__ = {
  core: {
    invoke: async (cmd, args = {}) => {
      if (cmd === 'app_mode') return 'windows';
      if (cmd === 'running_games') {
        if (win.failList) throw new Error('process list failed');
        if (win.onList) { win.onList(); win.onList = null; }
        return args.exes.filter((e) => win.running.includes(e));
      }
      // Reading the driver panel only reads, so it's counted on its own.
      if (cmd === 'driver_panel') { win.panelReads += 1; return { app: 'NVIDIA Control Panel', rows: [] }; }
      // So is the list of games set to use the graphics card.
      if (cmd === 'gpu_choices') return win.gpuSet ? ['C:\\Games\\cs2.exe'] : [];
      // And the games with Compatibility flags TweakHawk added.
      if (cmd === 'compat_choices') return win.compat ? [{ path: 'C:\\Games\\cs2.exe', flags: win.compat }] : [];
      win.calls.push(cmd === 'apply_preset' ? `apply ${args.id}` : cmd === 'set_game_mode' ? `gameMode ${args.on}` : cmd === 'use_graphics_card' ? `gpu ${args.exe}` : cmd === 'set_compat_flags' ? `compat ${args.exe} ${args.fullscreenOff} ${args.dpi}` : cmd);
      if (cmd === 'set_compat_flags') {
        if (win.failCompat) throw new Error('not running');
        const want = [args.fullscreenOff ? 'DISABLEDXMAXIMIZEDWINDOWEDMODE' : '', args.dpi ? 'HIGHDPIAWARE' : ''].filter(Boolean);
        const added = want.filter((f) => !(win.compat ?? []).includes(f));
        win.compat = [...(win.compat ?? []), ...added];
        return { path: `C:\\Games\\${args.exe}`, flags: added };
      }
      if (cmd === 'use_graphics_card') {
        if (win.failGpu) throw new Error('not running');
        const changed = !win.gpuSet;
        win.gpuSet = true;
        return { path: `C:\\Games\\${args.exe}`, changed };
      }
      if (cmd === 'apply_preset') {
        if (win.failApply) throw new Error('driver said no');
        if (win.partial) {
          win.preset = null;
          return { applied: ['Low Latency Mode: On'], problems: ["Shader Cache Size: the NVIDIA driver didn't keep this setting."], notes: ["Some settings didn't take, so Most fps isn't marked as on. Apply it again to retry, or use Undo to put everything back."] };
        }
        win.preset = args.id;
        return { applied: ['GPU settings'], problems: [], notes: [] };
      }
      if (cmd === 'undo_preset') { win.preset = null; return { restored: 2, left: [], nothingToUndo: false }; }
      if (cmd === 'set_game_mode') { if (win.failGameMode) throw new Error('power plan is locked'); win.gameMode = args.on; win.gameModeArgs.push(args); return { on: args.on, note: '' }; }
      throw new Error(`unexpected ${cmd}`);
    },
  },
};

const dist = process.argv[2];
const { connect } = await import(`${dist}/js/backend.js`);
const { getState, update } = await import(`${dist}/js/store.js`);
const { watchGames } = await import(`${dist}/js/profiles.js`);
const { actions } = await import(`${dist}/js/actions.js`);

assert.equal(await connect(), true);
update((s) => {
  s.real = true;
  s.presets.canApply = true;
  delete s.presets.applied;
  s.gameMode = false;
  s.settings.gameModePowerPlan = true;
  s.settings.profiles = [{ exe: 'cs2.exe', preset: 'maxfps', gameMode: true }];
  s.busy = null;
  s.scan.phase = 'done';
});
watchGames();
const tick = async () => { tickFn(); await new Promise((r) => setTimeout(r, 20)); };
const calls = () => win.calls.splice(0);

// 1. Nothing running: nothing happens.
await tick();
assert.deepEqual(calls(), []);

// 2. Game starts: Most fps and Game mode on, once.
win.running = ['cs2.exe'];
await tick();
assert.deepEqual(calls(), ['apply maxfps', 'gameMode true']);
assert.deepEqual(win.gameModeArgs.splice(0), [{ on: true, powerPlan: true, calmApps: true, stopWallpaper: false, game: 'cs2.exe' }], 'the game itself is never calmed');
assert.equal(getState().presets.applied, 'maxfps');
assert.equal(getState().activeProfile, 'cs2.exe');
assert.equal(getState().notice.tone, 'good');
assert.equal(getState().busy, null, 'buttons unlocked after the switch');
await tick();
await tick();
assert.deepEqual(calls(), [], 'no repeats while the game runs');

// 3. Game closes: preset undone (there was none before) and Game mode off.
win.running = [];
await tick();
assert.deepEqual(calls(), ['undo_preset', 'gameMode false']);
assert.equal(getState().presets.applied, undefined);
assert.equal(getState().activeProfile, '');
assert.equal(localStorage.getItem('frameforge.activeProfile'), null);

// 4. Balanced was on before: it comes back after.
update((s) => { s.presets.applied = 'balanced'; });
win.running = ['cs2.exe'];
await tick();
assert.deepEqual(calls(), ['apply maxfps', 'gameMode true']);
win.running = [];
await tick();
assert.deepEqual(calls(), ['apply balanced', 'gameMode false']);
assert.equal(getState().presets.applied, 'balanced');

// 5. You pick Best looks mid-game: closing keeps it.
win.running = ['cs2.exe'];
await tick();
calls();
update((s) => { s.presets.applied = 'quality'; });
win.running = [];
await tick();
assert.deepEqual(calls(), ['gameMode false'], 'your pick stays');
assert.equal(getState().presets.applied, 'quality');

// 6. The driver refuses: one red notice, no retry loop, nothing to put back.
update((s) => { delete s.presets.applied; s.notice = null; });
win.failApply = true;
win.running = ['cs2.exe'];
await tick();
assert.deepEqual(calls(), ['apply maxfps']);
assert.equal(getState().notice.tone, 'bad');
update((s) => { s.notice = null; });
await tick();
await tick();
assert.deepEqual(calls(), [], 'no retry every 5 seconds');
assert.equal(getState().notice, null, 'no repeat pop-ups');
win.running = [];
await tick();
assert.deepEqual(calls(), [], 'nothing changed, so nothing to put back');
win.failApply = false;

// 7. A fix is running: the watcher waits.
update((s) => { s.busy = 'apply'; });
win.running = ['cs2.exe'];
await tick();
assert.deepEqual(calls(), []);
assert.equal(getState().busy, 'apply', "doesn't unlock someone else's busy");
update((s) => { s.busy = null; });
await tick();
assert.deepEqual(calls(), ['apply maxfps', 'gameMode true']);

// 8. The process list fails: no pop-up, no change.
win.failList = true;
update((s) => { s.notice = null; });
await tick();
assert.deepEqual(calls(), []);
assert.equal(getState().notice, null);
win.failList = false;

// 9. TweakHawk restarts mid-game, then the game closes: still put back.
const saved = localStorage.getItem('frameforge.activeProfile');
assert.ok(saved, 'active profile saved to disk');
update((s) => { s.activeProfile = ''; });
watchGames();
assert.equal(getState().activeProfile, 'cs2.exe', 'remembered after restart');
win.running = [];
await tick();
assert.deepEqual(calls(), ['undo_preset', 'gameMode false']);

// 10. Profile removed while its game runs: still closed properly.
win.running = ['cs2.exe'];
await tick();
calls();
update((s) => { s.settings.profiles = []; });
win.running = [];
await tick();
assert.deepEqual(calls(), ['undo_preset', 'gameMode false']);

// 11. "Use the graphics card" on a two-GPU PC: asked on start, said once,
// never undone when the game closes (it's a lasting Windows choice).
update((s) => {
  s.twoGpus = true;
  s.settings.profiles = [{ exe: 'cs2.exe', preset: 'maxfps', gameMode: false, graphicsCard: true }];
});
win.running = ['cs2.exe'];
await tick();
assert.deepEqual(calls(), ['apply maxfps', 'gpu cs2.exe']);
assert.ok(getState().notice.lines.some((l) => l.includes('graphics card')), 'says it from the next start');
await tick();
assert.deepEqual(getState().gpuChoices, ['C:\\Games\\cs2.exe'], 'the game shows in the graphics card list');
win.running = [];
await tick();
assert.deepEqual(calls(), ['undo_preset'], 'the graphics card choice stays');
win.running = ['cs2.exe'];
await tick();
calls();
assert.ok(!getState().notice.lines.some((l) => l.includes('graphics card')), 'nothing new to say the second time');
win.running = [];
await tick();
calls();

// 12. Windows won't say where the game is: the preset still goes on.
win.failGpu = true;
win.gpuSet = false;
win.running = ['cs2.exe'];
await tick();
assert.deepEqual(calls(), ['apply maxfps', 'gpu cs2.exe']);
assert.equal(getState().presets.applied, 'maxfps');
assert.equal(getState().notice.tone, 'bad');
win.running = [];
await tick();
calls();

// 13. One GPU: the switch is ignored even if a saved profile has it.
win.failGpu = false;
update((s) => { s.twoGpus = false; });
win.running = ['cs2.exe'];
await tick();
assert.deepEqual(calls(), ['apply maxfps']);
win.running = [];
await tick();
calls();

// 14. Some driver settings didn't take: Rust doesn't mark the preset as on,
// so neither does TweakHawk. What did change is still put back on close,
// Undo preset shows straight away, and the driver panel is read again.
update((s) => { s.settings.profiles = [{ exe: 'cs2.exe', preset: 'maxfps', gameMode: false }]; s.presets.applied = 'balanced'; s.presets.hasBackup = false; s.notice = null; });
win.partial = true;
win.panelReads = 0;
win.running = ['cs2.exe'];
await tick();
assert.deepEqual(calls(), ['apply maxfps']);
assert.equal(getState().presets.applied, undefined, 'a part-applied preset is not shown as on');
assert.equal(getState().presets.hasBackup, true, 'Undo preset shows without waiting for a check');
assert.ok(win.panelReads > 0, 'the driver panel shows the new values');
assert.equal(getState().notice.tone, 'bad');
assert.ok(getState().notice.lines.some((l) => l.includes('Undo on the Graphics mode screen')));
win.partial = false;
win.running = [];
await tick();
assert.deepEqual(calls(), ['apply balanced'], 'the preset from before comes back on close');
assert.equal(getState().presets.applied, 'balanced');

// 14b. The same with no preset before: closing undoes the part that took.
update((s) => { delete s.presets.applied; s.notice = null; });
win.partial = true;
win.running = ['cs2.exe'];
await tick();
assert.deepEqual(calls(), ['apply maxfps']);
win.partial = false;
win.running = [];
await tick();
assert.deepEqual(calls(), ['undo_preset'], 'part-applied settings are put back on close');

// 14c. Part applied, then Undo preset by hand mid-game: nothing more on close.
win.partial = true;
win.running = ['cs2.exe'];
await tick();
calls();
win.partial = false;
update((s) => { s.busy = null; });
actions.undoPreset('');
await new Promise((r) => setTimeout(r, 20));
calls();
assert.equal(JSON.parse(localStorage.getItem('frameforge.activeProfile')).gpuTouched, false, 'your Undo is remembered');
win.running = [];
await tick();
assert.deepEqual(calls(), [], 'nothing undone twice');
update((s) => { s.scan.phase = 'done'; s.busy = null; s.notice = null; });

// 15. Game mode switched by hand mid-game: the profile leaves it alone.
update((s) => { s.settings.profiles = [{ exe: 'cs2.exe', preset: 'maxfps', gameMode: true }]; delete s.presets.applied; s.gameMode = false; });
win.running = ['cs2.exe'];
await tick();
assert.deepEqual(calls(), ['apply maxfps', 'gameMode true']);
actions.toggleGameMode(''); // off by hand
await new Promise((r) => setTimeout(r, 20));
actions.toggleGameMode(''); // and back on
await new Promise((r) => setTimeout(r, 20));
assert.equal(getState().gameMode, true);
assert.equal(JSON.parse(localStorage.getItem('frameforge.activeProfile')).turnedOnGameMode, false, 'forgotten and saved');
calls();
win.running = [];
await tick();
assert.deepEqual(calls(), ['undo_preset'], 'your Game mode stays on');
assert.equal(getState().gameMode, true);
actions.toggleGameMode('');
await new Promise((r) => setTimeout(r, 20));
calls();

// 15b. Switching Game mode off by hand fails: it's still on, so the profile
// still turns it off when the game closes.
update((s) => { s.settings.profiles = [{ exe: 'cs2.exe', preset: 'maxfps', gameMode: true }]; delete s.presets.applied; s.gameMode = false; s.notice = null; });
win.running = ['cs2.exe'];
await tick();
assert.deepEqual(calls(), ['apply maxfps', 'gameMode true']);
win.failGameMode = true;
actions.toggleGameMode('');
await new Promise((r) => setTimeout(r, 20));
win.failGameMode = false;
assert.equal(getState().gameMode, true, 'still on after the failed switch');
assert.equal(JSON.parse(localStorage.getItem('frameforge.activeProfile')).turnedOnGameMode, true, 'the profile still owns it');
calls();
win.running = [];
await tick();
assert.deepEqual(calls(), ['undo_preset', 'gameMode false'], 'turned off when the game closes');
update((s) => { s.notice = null; });

// 16. A check starts while Windows lists the games: this tick does nothing.
win.running = ['cs2.exe'];
win.onList = () => update((s) => { s.scan.phase = 'running'; });
await tick();
assert.deepEqual(calls(), [], 'waits for the check');
update((s) => { s.scan.phase = 'done'; });
await tick();
assert.deepEqual(calls(), ['apply maxfps', 'gameMode true'], 'goes ahead on the next tick');
win.running = [];
await tick();
calls();

// 17. Storage is blocked: the profile still starts once and puts back on close.
update((s) => { s.settings.profiles = [{ exe: 'cs2.exe', preset: 'maxfps', gameMode: false }]; delete s.presets.applied; s.notice = null; });
const realStorage = globalThis.localStorage;
globalThis.localStorage = {
  getItem() { throw new Error('blocked'); },
  setItem() { throw new Error('blocked'); },
  removeItem() { throw new Error('blocked'); },
};
win.running = ['cs2.exe'];
await tick();
assert.deepEqual(calls(), ['apply maxfps']);
await tick();
await tick();
assert.deepEqual(calls(), [], 'not started again every 5 seconds');
assert.equal(getState().activeProfile, 'cs2.exe');
win.running = [];
await tick();
assert.deepEqual(calls(), ['undo_preset'], 'put back when the game closes');
assert.equal(getState().activeProfile, '');
globalThis.localStorage = realStorage;

// 18. Compatibility settings: asked on start with the switches as set,
// said once, listed with Put back, never undone when the game closes.
update((s) => { s.settings.profiles = [{ exe: 'cs2.exe', preset: 'maxfps', gameMode: false, fullscreenOff: true }]; delete s.presets.applied; s.notice = null; });
win.running = ['cs2.exe'];
await tick();
assert.deepEqual(calls(), ['apply maxfps', 'compat cs2.exe true false']);
assert.ok(getState().notice.lines.some((l) => l.includes('compatibility settings you picked')), 'says it from the next start');
await tick();
assert.deepEqual(getState().compatChoices, [{ path: 'C:\\Games\\cs2.exe', flags: ['DISABLEDXMAXIMIZEDWINDOWEDMODE'] }], 'the game shows in the list');
win.running = [];
await tick();
assert.deepEqual(calls(), ['undo_preset'], 'the compatibility settings stay when it closes');
// The high DPI switch turned on later: only it is new.
update((s) => { s.settings.profiles[0].dpiOverride = true; });
win.running = ['cs2.exe'];
await tick();
assert.deepEqual(calls(), ['apply maxfps', 'compat cs2.exe true true']);
win.running = [];
await tick();
calls();
// Windows won't say where the game is: the preset still goes on.
win.failCompat = true;
win.running = ['cs2.exe'];
await tick();
assert.deepEqual(calls(), ['apply maxfps', 'compat cs2.exe true true']);
assert.equal(getState().notice.tone, 'bad');
win.failCompat = false;
win.running = [];
await tick();
calls();

console.log('game profile simulation passes (21 scenarios)');
