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
const win = { running: [], preset: null, gameMode: false, calls: [], failApply: false, failList: false, gpuSet: false, failGpu: false, gameModeArgs: [] };
globalThis.__TAURI__ = {
  core: {
    invoke: async (cmd, args = {}) => {
      if (cmd === 'app_mode') return 'windows';
      if (cmd === 'running_games') {
        if (win.failList) throw new Error('process list failed');
        return args.exes.filter((e) => win.running.includes(e));
      }
      win.calls.push(cmd === 'apply_preset' ? `apply ${args.id}` : cmd === 'set_game_mode' ? `gameMode ${args.on}` : cmd === 'use_graphics_card' ? `gpu ${args.exe}` : cmd);
      if (cmd === 'use_graphics_card') {
        if (win.failGpu) throw new Error('not running');
        const changed = !win.gpuSet;
        win.gpuSet = true;
        return { path: `C:\\Games\\${args.exe}`, changed };
      }
      if (cmd === 'apply_preset') {
        if (win.failApply) throw new Error('driver said no');
        win.preset = args.id;
        return { applied: ['GPU settings'], problems: [], notes: [] };
      }
      if (cmd === 'undo_preset') { win.preset = null; return { restored: 2, left: [], nothingToUndo: false }; }
      if (cmd === 'set_game_mode') { win.gameMode = args.on; win.gameModeArgs.push(args); return { on: args.on, note: '' }; }
      throw new Error(`unexpected ${cmd}`);
    },
  },
};

const dist = process.argv[2];
const { connect } = await import(`${dist}/js/backend.js`);
const { getState, update } = await import(`${dist}/js/store.js`);
const { watchGames } = await import(`${dist}/js/profiles.js`);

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

// 2. Game starts: Max FPS and Game mode on, once.
win.running = ['cs2.exe'];
await tick();
assert.deepEqual(calls(), ['apply maxfps', 'gameMode true']);
assert.deepEqual(win.gameModeArgs.splice(0), [{ on: true, powerPlan: true, calmApps: true, game: 'cs2.exe' }], 'the game itself is never calmed');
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

// 5. You pick Best Quality mid-game: closing keeps it.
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

// 9. FrameForge restarts mid-game, then the game closes: still put back.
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

console.log('game profile simulation passes (13 scenarios)');
