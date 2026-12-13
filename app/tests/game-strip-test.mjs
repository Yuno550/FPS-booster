// Dec 13: the game strip, a small see-through CPU/GPU/RAM bar. Off until
// turned on; Settings has its switch and a corner choice; a failed switch
// goes back; the strip page only reads live_stats; and nothing in it hooks a
// game, loads a driver or downloads anything.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

const dist = process.argv[2];
const read = (p) => readFileSync(resolve(p), 'utf8');

// Saved settings: a bad corner is dropped, a good one is kept.
const kept = new Map([['frameforge.settings', JSON.stringify({ gameStrip: 'yes', gameStripCorner: 'middle' })]]);
globalThis.localStorage = {
  getItem: (k) => (kept.has(k) ? kept.get(k) : null),
  setItem: (k, v) => kept.set(k, String(v)),
  removeItem: (k) => kept.delete(k),
};
globalThis.window = { setInterval() { return 1; }, clearInterval() {} };

const win = { calls: [], fail: false, failNext: 0 };
globalThis.__TAURI__ = {
  core: {
    invoke: async (cmd, args = {}) => {
      if (cmd === 'app_mode') return 'windows';
      if (cmd === 'gpu_choices') return [];
      win.calls.push({ cmd, args });
      const fails = cmd === 'set_game_strip' && (win.fail || (win.failNext > 0 && win.failNext-- > 0));
      await new Promise((r) => setTimeout(r, 5));
      if (fails) throw 'The window could not open.';
      return null;
    },
  },
};

const { initialState } = await import(`${dist}/js/mock.js`);
const { stripText, isStripCorner, STRIP_CORNERS } = await import(`${dist}/js/stripText.js`);
const { connect } = await import(`${dist}/js/backend.js`);
const { getState, update } = await import(`${dist}/js/store.js`);
const { actions } = await import(`${dist}/js/actions.js`);
const { renderSettings } = await import(`${dist}/js/views/settings.js`);
const settle = () => new Promise((r) => setTimeout(r, 80));
const stripCalls = () => win.calls.filter((c) => c.cmd === 'set_game_strip').map((c) => c.args);

// Off by default, top right.
{
  const d = initialState().settings;
  assert.equal(d.gameStrip, false, 'off until turned on');
  assert.equal(d.gameStripCorner, 'topRight');
  const s = getState().settings;
  assert.equal(s.gameStrip, false, 'a string for the switch is not taken');
  assert.equal(s.gameStripCorner, 'topRight', 'an unknown corner is not taken');
}

// The corner names match the Rust side exactly.
{
  assert.deepEqual([...STRIP_CORNERS], ['topLeft', 'topRight', 'bottomLeft', 'bottomRight']);
  const rust = read('src-tauri/core/src/strip.rs');
  for (const c of STRIP_CORNERS) assert.ok(rust.includes(`"${c}" =>`), `strip.rs reads ${c}`);
  for (const bad of ['', 'center', 'TopLeft', 1, null, undefined]) assert.equal(isStripCorner(bad), false, String(bad));
}

// The words on the strip.
{
  assert.equal(stripText({ cpu: 23.4, gpu: 87.6, ramUsedGb: 9.44, ramTotalGb: 16, gpuTemp: null, cpuTemp: null, cpuTempFrom: null }),
    'CPU 23% · GPU 88% · RAM 9.4/16.0 GB');
  assert.equal(stripText({ cpu: 140, gpu: null, ramUsedGb: 3, ramTotalGb: 0, gpuTemp: null, cpuTemp: null, cpuTempFrom: null }),
    'CPU 100% · GPU – · RAM –', 'no made-up GPU or RAM numbers');
  assert.equal(stripText({ cpu: NaN, gpu: -5, ramUsedGb: NaN, ramTotalGb: 8, gpuTemp: null, cpuTemp: null, cpuTempFrom: null }),
    'CPU – · GPU 0% · RAM –/8.0 GB');
  assert.equal(stripText(null), 'CPU – · GPU – · RAM –');
}

// Settings > Display: the switch (off), the note, the four corners.
assert.equal(await connect(), true);
update((s) => { s.real = true; s.welcome = false; s.busy = null; });
await settle();
win.calls.length = 0;
{
  const page = renderSettings({ ...getState(), settingsArea: 'display' }).value;
  assert.match(page, /Game strip/);
  assert.match(page, /windowed or borderless fullscreen only/);
  assert.match(page, /data-action="toggleSetting" data-arg="gameStrip"/);
  assert.match(page, /role="switch"[^>]*aria-checked="false"[^>]*data-arg="gameStrip"|data-arg="gameStrip"[^>]*aria-checked="false"|aria-checked="false"[^>]*data-arg="gameStrip"/);
  for (const c of STRIP_CORNERS) assert.match(page, new RegExp(`data-action="setStripCorner" data-arg="${c}"`));
  assert.match(page, /aria-pressed="true"\s+data-action="setStripCorner" data-arg="topRight"/);
}

// Turning it on asks the Windows side for the strip in the chosen corner.
actions.toggleSetting('gameStrip');
await settle();
assert.equal(getState().settings.gameStrip, true);
assert.deepEqual(stripCalls(), [{ on: true, corner: 'topRight' }]);
assert.equal(JSON.parse(kept.get('frameforge.settings')).gameStrip, true, 'saved');

// A new corner moves it while it's on; a bad corner does nothing.
win.calls.length = 0;
actions.setStripCorner('bottomLeft');
actions.setStripCorner('middle');
await settle();
assert.equal(getState().settings.gameStripCorner, 'bottomLeft');
assert.deepEqual(stripCalls(), [{ on: true, corner: 'bottomLeft' }]);
assert.equal(JSON.parse(kept.get('frameforge.settings')).gameStripCorner, 'bottomLeft');

// Turning it off closes it.
win.calls.length = 0;
actions.toggleSetting('gameStrip');
await settle();
assert.equal(getState().settings.gameStrip, false);
assert.deepEqual(stripCalls(), [{ on: false, corner: 'bottomLeft' }]);

// While off, picking a corner only saves it.
win.calls.length = 0;
actions.setStripCorner('topLeft');
await settle();
assert.equal(getState().settings.gameStripCorner, 'topLeft');
assert.deepEqual(stripCalls(), []);

// If the window won't open, the switch goes back off and says so.
win.fail = true;
actions.toggleSetting('gameStrip');
await settle();
assert.equal(getState().settings.gameStrip, false, 'back off');
assert.equal(getState().notice?.title, "The game strip didn't change");
assert.equal(JSON.parse(kept.get('frameforge.settings')).gameStrip, false);

// A failed move goes back to the old corner.
win.fail = false;
actions.toggleSetting('gameStrip');
await settle();
win.fail = true;
actions.setStripCorner('bottomRight');
await settle();
assert.equal(getState().settings.gameStripCorner, 'topLeft', 'back to the old corner');
win.fail = false;
update((s) => { s.notice = null; });

// An old failure that comes back after newer clicks never undoes them.
win.failNext = 1;
actions.setStripCorner('bottomRight');
actions.setStripCorner('topRight');
await settle();
assert.equal(getState().settings.gameStripCorner, 'topRight', 'the newer corner stays');
assert.equal(getState().notice, null, 'no notice for an old failure');
assert.equal(getState().settings.gameStrip, true);
win.failNext = 1;
actions.toggleSetting('gameStrip'); // off: fails late
actions.toggleSetting('gameStrip'); // on
actions.toggleSetting('gameStrip'); // off: the newest click
await settle();
assert.equal(getState().settings.gameStrip, false, 'the newest click wins');
assert.equal(getState().notice, null);
assert.equal(JSON.parse(kept.get('frameforge.settings')).gameStrip, false);
actions.toggleSetting('gameStrip');
actions.setStripCorner('topLeft');
await settle();
assert.equal(getState().settings.gameStrip, true);

// The preview (no Windows side) never calls it.
update((s) => { s.real = false; });
win.calls.length = 0;
actions.toggleSetting('gameStrip');
actions.setStripCorner('topRight');
await settle();
assert.deepEqual(stripCalls(), []);

// The strip page: reads live_stats once a second and writes one line.
{
  const line = { textContent: '' };
  const asked = [];
  let every = 0;
  globalThis.document = { getElementById: (id) => (id === 'strip' ? line : null) };
  globalThis.window = { __TAURI__: { core: { invoke: async (cmd) => {
    asked.push(cmd);
    return { cpu: 50, gpu: 75, ramUsedGb: 8, ramTotalGb: 32, gpuTemp: 60, cpuTemp: null, cpuTempFrom: null };
  } } }, setInterval(_f, ms) { every = ms; return 1; } };
  await import(`${dist}/js/strip.js`);
  await settle();
  assert.equal(every, 1000);
  assert.deepEqual([...new Set(asked)], ['live_stats'], 'the strip only reads live_stats');
  assert.equal(line.textContent, 'CPU 50% · GPU 75% · RAM 8.0/32.0 GB');
}

// No hooks, no drivers, no downloads, no inline code, click-through window.
{
  const page = read('public/strip.html');
  assert.match(page, /Content-Security-Policy/);
  assert.match(page, /<script type="module" src="js\/strip.js"><\/script>/);
  assert.doesNotMatch(page, /<script>|<style|style="|https?:\/\/(?!ipc\.localhost)/, 'no inline code or outside files');
  const css = read('public/strip.css');
  assert.match(css, /background: transparent/);
  const ts = read('src/strip.ts') + read('src/stripText.ts');
  assert.deepEqual([...ts.matchAll(/invoke<[^>]*>\('([a-z_]+)'/g)].map((m) => m[1]), ['live_stats']);
  assert.doesNotMatch(ts, /fetch\(|XMLHttpRequest|WebSocket/, 'downloads nothing');
  const rs = read('src-tauri/src/main.rs');
  const cmd = rs.slice(rs.indexOf('async fn set_game_strip'), rs.indexOf('const STRIP: &str'));
  assert.ok(cmd.length > 100, 'set_game_strip found');
  for (const must of ['.transparent(true)', '.always_on_top(true)', '.skip_taskbar(true)', '.focusable(false)', 'set_ignore_cursor_events(true)', 'strip::parse_corner']) {
    assert.ok(cmd.includes(must), must);
  }
  for (const never of ['Command::new', 'LoadLibrary', 'SetWindowsHookEx', 'OpenProcess', 'CreateRemoteThread', 'download', 'reqwest', 'PresentMon']) {
    assert.ok(!cmd.includes(never), `no ${never}`);
  }
  assert.match(rs, /set_close_to_tray,\s+set_game_strip,/, 'registered');
  assert.ok(cmd.includes('STRIP_LOCK.lock().await'), 'one strip call at a time');
  assert.ok(cmd.indexOf('STRIP_LOCK.lock().await') < cmd.indexOf('if !on'), 'locked before it looks for the window');
  const live = read('src-tauri/src/platform/windows/live.rs');
  assert.match(live, /CpuMeter/, 'Home and the strip share one CPU meter that reuses close reads');
  assert.match(rs, /if window\.label\(\) == STRIP \{\s+return;/, 'closing the strip never hides the main window');
}

console.log('game strip tests pass');
