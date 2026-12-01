// Phase 4: "Start with Windows" (asks first, Windows' list is the truth),
// "Keep running in the tray when closed", the tray's "Revert all now" event,
// and shareable game profiles. Runs on the sample data and a pretend Windows side.
import assert from 'node:assert/strict';

const kept = new Map();
globalThis.localStorage = {
  getItem: (k) => (kept.has(k) ? kept.get(k) : null),
  setItem: (k, v) => kept.set(k, String(v)),
  removeItem: (k) => kept.delete(k),
};
globalThis.window = { setInterval() { return 1; }, clearInterval() {}, setTimeout };

const win = { calls: [], startup: { on: false, otherCopy: false, offInTaskManager: false }, failSet: null, listeners: new Map() };
globalThis.__TAURI__ = {
  core: {
    invoke: async (cmd, args = {}) => {
      if (cmd === 'app_mode') return 'windows';
      win.calls.push(cmd === 'set_start_with_windows' || cmd === 'set_close_to_tray' ? `${cmd} ${args.on}` : cmd);
      await new Promise((r) => setTimeout(r, 2));
      switch (cmd) {
        case 'start_with_windows_status': return { ...win.startup };
        case 'set_start_with_windows':
          if (win.failSet) throw win.failSet;
          win.startup = { ...win.startup, on: args.on, otherCopy: false };
          return { ...win.startup };
        case 'set_close_to_tray': return null;
        case 'started_in_tray': return false;
        default: throw `unexpected ${cmd}`;
      }
    },
  },
  event: {
    listen: async (name, handler) => {
      win.listeners.set(name, handler);
      return () => win.listeners.delete(name);
    },
  },
};

const dist = process.argv[2];
const { exportProfiles, readSharedProfiles, mergeProfiles, SHARE_MAX } = await import(`${dist}/js/share.js`);
const { initialState } = await import(`${dist}/js/mock.js`);
const { renderSettings } = await import(`${dist}/js/views/settings.js`);
const { renderPresets } = await import(`${dist}/js/views/presets.js`);
const { actions } = await import(`${dist}/js/actions.js`);
const { getState, update } = await import(`${dist}/js/store.js`);
const { connect, onEvent } = await import(`${dist}/js/backend.js`);
const settle = () => new Promise((r) => setTimeout(r, 30));
const calls = () => win.calls.splice(0);
const settingsPage = (s) => { s.route = 'settings'; s.settingsArea = 'general'; return renderSettings(s).value; };

// --- Shared profiles: what goes out ----------------------------------------
{
  const mine = [
    { exe: 'cs2.exe', preset: 'maxfps', gameMode: true },
    { exe: 'valorant.exe', preset: 'balanced', gameMode: false, graphicsCard: true },
  ];
  const text = exportProfiles(mine);
  const data = JSON.parse(text);
  assert.equal(data.tweakhawk, 'profiles');
  assert.equal(data.version, 1);
  assert.deepEqual(data.profiles, mine, 'only the file name, preset and switches');
  assert.deepEqual(Object.keys(data), ['tweakhawk', 'version', 'profiles']);
  assert.ok(data.profiles.every((p) => !/[\\/:]/.test(p.exe)), 'no paths in the shared text');
  // It reads back the same.
  assert.deepEqual(readSharedProfiles(text), { profiles: mine, skipped: [] });
}

// --- Shared profiles: what comes in ----------------------------------------
{
  const wrap = (profiles, extra = {}) => JSON.stringify({ tweakhawk: 'profiles', version: 1, profiles, ...extra });
  // Profiles copied before the rename (key "frameforge") still paste in.
  assert.ok(!('error' in readSharedProfiles(JSON.stringify({ frameforge: 'profiles', version: 1, profiles: [{ exe: 'cs2.exe', preset: 'maxfps', gameMode: true }] }))));
  assert.match(readSharedProfiles('').error, /Paste/);
  assert.match(readSharedProfiles('not json').error, /isn't shared TweakHawk profiles/);
  assert.match(readSharedProfiles('[1,2]').error, /isn't shared/);
  assert.match(readSharedProfiles(JSON.stringify({ tweakhawk: 'report', profiles: [] })).error, /isn't shared/);
  assert.match(readSharedProfiles(wrap([], { version: 2 })).error, /newer TweakHawk/);
  assert.match(readSharedProfiles('x'.repeat(20001)).error, /too long/);

  const r = readSharedProfiles(wrap([
    { exe: 'C:\\Games\\CS2\\cs2.exe', preset: 'maxfps', gameMode: true },
    { exe: 'games/apex.exe', preset: 'maxfps', gameMode: true },
    { exe: 'D:fortnite.exe', preset: 'maxfps', gameMode: true },
    { exe: 'notepad.txt', preset: 'maxfps', gameMode: false },
    { exe: 'Overwatch.EXE', preset: 'turbo', gameMode: false },
    { exe: 'Overwatch.EXE', preset: 'quality', gameMode: 'yes', pcName: 'DESKTOP-SAM', path: 'C:\\Users\\Sam' },
    { exe: 'overwatch.exe', preset: 'balanced', gameMode: true },
    'cs2.exe',
  ], { from: 'DESKTOP-SAM' }));
  assert.deepEqual(r.profiles, [{ exe: 'overwatch.exe', preset: 'quality', gameMode: false }],
    'cleaned name, unknown keys dropped, a non-true switch is off');
  assert.equal(r.skipped.length, 7);
  assert.equal(r.skipped.filter((x) => /folder path/.test(x)).length, 3, 'paths and drive letters are refused, not cut down');
  assert.ok(r.skipped.some((x) => /doesn't name a game's .exe/.test(x)));
  assert.ok(r.skipped.some((x) => /preset TweakHawk doesn't know/.test(x)));
  assert.ok(r.skipped.some((x) => /twice/.test(x)));
  assert.ok(r.skipped.some((x) => /isn't a profile/.test(x)));
  assert.ok(!JSON.stringify(r).includes('DESKTOP-SAM'), 'nothing from unknown keys is kept');

  const many = Array.from({ length: SHARE_MAX + 5 }, (_, i) => ({ exe: `game${i}.exe`, preset: 'maxfps', gameMode: false }));
  const big = readSharedProfiles(wrap(many));
  assert.equal(big.profiles.length, SHARE_MAX);
  assert.match(big.skipped[0], /Only the first 50/);

  // Adding: a shared profile replaces yours for the same game, and 30 is the most.
  const mine = [{ exe: 'cs2.exe', preset: 'balanced', gameMode: false }, { exe: 'apex.exe', preset: 'maxfps', gameMode: false }];
  assert.deepEqual(mergeProfiles(mine, [{ exe: 'cs2.exe', preset: 'maxfps', gameMode: true }]),
    [{ exe: 'apex.exe', preset: 'maxfps', gameMode: false }, { exe: 'cs2.exe', preset: 'maxfps', gameMode: true }]);
  assert.equal(mergeProfiles(mine, many.slice(0, 29)), null, 'more than 30 is refused');
  assert.equal(mergeProfiles(mine, many.slice(0, 28)).length, 30);
}

// --- Preview: Start with Windows asks first --------------------------------
{
  assert.equal(getState().real, false);
  assert.equal(getState().settings.closeToTray, false, 'off by default');
  let out = settingsPage(getState());
  assert.ok(out.includes('Start with Windows'));
  assert.ok(!out.includes('Not built yet'), 'the row is built now');
  assert.ok(out.includes('Keep running in the tray when closed'));

  actions.toggleSetting('startWithWindows');
  assert.equal(getState().startupAsk, true, 'turning it on asks first');
  assert.equal(getState().settings.startWithWindows, false, 'nothing changed yet');
  out = settingsPage(getState());
  assert.ok(out.includes('your Windows startup list, for your account only'));
  assert.ok(out.includes('data-action="setStartup" data-arg="on"'));
  actions.cancelStartup('');
  assert.equal(getState().startupAsk, false);
  assert.equal(getState().settings.startWithWindows, false, 'Cancel leaves it off');

  actions.toggleSetting('startWithWindows');
  actions.setStartup('on');
  assert.equal(getState().settings.startWithWindows, true);
  assert.equal(getState().startupAsk, false);
  assert.match(getState().notice.lines[0], /preview nothing on this PC was changed/);
  actions.toggleSetting('startWithWindows');
  assert.equal(getState().settings.startWithWindows, false, 'turning it off needs no ask');
  assert.equal(getState().startupAsk, false);
  assert.deepEqual(win.calls, [], 'the preview never calls Windows');
}

// --- Preview: shared profiles ----------------------------------------------
{
  update((s) => { s.settings.profiles = [{ exe: 'cs2.exe', preset: 'balanced', gameMode: false }]; s.notice = null; });
  let copied = '';
  Object.defineProperty(globalThis, 'navigator', { value: { clipboard: { writeText: async (t) => { copied = t; } } }, configurable: true });
  actions.copyShare('');
  await settle();
  assert.deepEqual(JSON.parse(copied).profiles, [{ exe: 'cs2.exe', preset: 'balanced', gameMode: false }]);
  assert.equal(getState().notice.title, '1 game profile copied');
  // A clipboard that fails shows the text to copy by hand.
  Object.defineProperty(globalThis, 'navigator', { value: {}, configurable: true });
  actions.copyShare('');
  assert.equal(getState().share.text, copied);
  let out = renderPresets(getState()).value;
  assert.ok(out.includes('The clipboard didn&#39;t take it'));

  actions.toggleSharePaste('');
  assert.equal(getState().share.open, true);
  getState().drafts.sharePaste = JSON.stringify({ frameforge: 'profiles', version: 1, profiles: [
    { exe: 'cs2.exe', preset: 'maxfps', gameMode: true }, { exe: 'apex.exe', preset: 'quality', gameMode: false },
  ] });
  actions.previewShare('');
  assert.equal(getState().share.preview.profiles.length, 2);
  assert.equal(getState().settings.profiles.length, 1, 'reading adds nothing');
  out = renderPresets(getState()).value;
  assert.ok(out.includes('2 shared profiles to add'));
  assert.ok(out.includes('Replaces your profile for this game'), 'says which one replaces yours');
  assert.ok(out.includes('Add these 2'));
  actions.addShared('');
  assert.deepEqual(getState().settings.profiles.map((p) => `${p.exe} ${p.preset}`), ['cs2.exe maxfps', 'apex.exe quality']);
  assert.equal(getState().share.preview, null);
  assert.equal(getState().share.open, false);
  assert.equal(getState().drafts.sharePaste, '');
  assert.equal(JSON.parse(kept.get('frameforge.settings')).profiles.length, 2, 'saved');
  actions.addShared('');
  assert.equal(getState().settings.profiles.length, 2, 'Add without a preview does nothing');

  // A bad paste says why and adds nothing.
  actions.toggleSharePaste('');
  getState().drafts.sharePaste = 'hello';
  actions.previewShare('');
  assert.equal(getState().notice.tone, 'bad');
  assert.equal(getState().share.preview, null);
  getState().drafts.sharePaste = JSON.stringify({ frameforge: 'profiles', version: 1, profiles: [{ exe: 'C:\\x\\a.exe', preset: 'maxfps', gameMode: false }] });
  actions.previewShare('');
  assert.equal(getState().notice.title, 'No profiles to add');
  assert.match(getState().notice.lines[0], /folder path/);
  actions.toggleSharePaste('');
}

// --- The real app: Start with Windows goes through Windows -----------------
assert.equal(await connect(), true);
update((s) => { s.real = true; s.scan.phase = 'done'; s.busy = null; s.notice = null; s.startup = { ...win.startup }; s.settings.startWithWindows = true; });
calls();
{
  // The switch shows Windows' list, not the saved preview setting.
  let out = settingsPage(getState());
  assert.ok(/aria-checked="false"[^>]*data-arg="startWithWindows"/.test(out), 'off, as Windows has it');

  actions.toggleSetting('startWithWindows');
  assert.equal(getState().startupAsk, true);
  await settle();
  assert.deepEqual(calls(), [], 'asking changes nothing');

  actions.setStartup('on');
  actions.setStartup('on'); // a double click
  assert.equal(getState().busy, 'startup');
  await settle();
  assert.deepEqual(calls(), ['set_start_with_windows true'], 'one change');
  assert.equal(getState().busy, null);
  assert.equal(getState().startup.on, true);
  assert.equal(getState().notice.title, 'TweakHawk starts with Windows');
  assert.match(getState().notice.lines[0], /Undo all changes takes it off/);
  out = settingsPage(getState());
  assert.ok(/aria-checked="true"[^>]*data-arg="startWithWindows"/.test(out));

  // Turning it off goes straight through.
  actions.toggleSetting('startWithWindows');
  assert.equal(getState().startupAsk, false);
  await settle();
  assert.deepEqual(calls(), ['set_start_with_windows false']);
  assert.equal(getState().startup.on, false);

  // Task Manager has it switched off: said once it's on, nothing changed there.
  win.startup.offInTaskManager = true;
  actions.toggleSetting('startWithWindows');
  actions.setStartup('on');
  await settle();
  calls();
  assert.ok(getState().notice.lines.some((l) => /Task Manager's Startup tab has TweakHawk switched off/.test(l)));
  assert.ok(settingsPage(getState()).includes('Startup tab has TweakHawk switched off'));
  win.startup.offInTaskManager = false;

  // Another copy in the list is named.
  update((s) => { s.startup = { on: false, otherCopy: true, offInTaskManager: false }; });
  assert.ok(settingsPage(getState()).includes('starts another copy of TweakHawk'));

  // A failed change says why and reads the list again.
  win.failSet = "Windows didn't keep TweakHawk in its startup list.";
  actions.toggleSetting('startWithWindows');
  actions.setStartup('on');
  await settle();
  assert.deepEqual(calls(), ['set_start_with_windows true', 'start_with_windows_status']);
  assert.equal(getState().notice.tone, 'bad');
  assert.deepEqual(getState().notice.lines, [win.failSet]);
  win.failSet = null;

  // Busy: the switch waits.
  update((s) => { s.busy = 'apply'; s.startup = { on: false, otherCopy: false, offInTaskManager: false }; });
  actions.setStartup('on');
  await settle();
  assert.deepEqual(calls(), [], 'no change while something else runs');
  assert.ok(/aria-checked="false"[^>]*data-arg="startWithWindows"[^>]*aria-disabled="true"/.test(settingsPage(getState())));
  update((s) => { s.busy = null; s.startupAsk = false; });
}

// --- The real app: Keep running in the tray --------------------------------
{
  actions.toggleSetting('closeToTray');
  await settle();
  assert.deepEqual(calls(), ['set_close_to_tray true']);
  assert.equal(JSON.parse(kept.get('frameforge.settings')).closeToTray, true, 'saved');
  actions.toggleSetting('closeToTray');
  await settle();
  assert.deepEqual(calls(), ['set_close_to_tray false']);
}

// --- Events from the tray ---------------------------------------------------
{
  let heard = 0;
  onEvent('tray-revert-all', () => { heard++; });
  await settle();
  win.listeners.get('tray-revert-all')();
  assert.equal(heard, 1, 'the Rust side can reach the screens');
}

console.log('phase 4 screens: ok');
