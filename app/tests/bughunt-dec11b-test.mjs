// Dec 11 bug hunt, second pass: the screen side. Runs the real actions
// against a pretend Windows side, renders the screens, and reads the sources
// where a screen can't show it (CSS, the core's fix ids).
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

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

const win = { calls: [], applyArgs: [], drift: null, revert: null, usbReads: 0 };
const report = () => ({
  checks: sample.scan.found,
  score: 60,
  fixes: sample.fixes.map((f) => structuredClone(f)),
  pc: { ...sample.pc },
  isAdmin: true,
  presets: structuredClone(sample.presets),
  twoGpus: false,
  looksLowEnd: false,
  ...(win.drift ? { drift: win.drift, knownGood: { savedAt: 1_700_000_000, score: 70, checks: 10 } } : {}),
});
globalThis.__TAURI__ = {
  core: {
    invoke: async (cmd, args = {}) => {
      if (cmd === 'app_mode') return 'windows';
      win.calls.push(cmd);
      await new Promise((r) => setTimeout(r, 2));
      switch (cmd) {
        case 'run_scan': return report();
        case 'make_restore_point': return 'Made a restore point.';
        case 'apply_fixes':
          win.applyArgs.push(args);
          return { applied: args.ids.map((id) => `Fix ${id}`), problems: [], notes: [], appliedIds: args.ids, unchangedIds: [], failedIds: [] };
        case 'apply_preset': return { applied: ['Low Latency Mode: On', 'Power: Max', 'Vsync: Off'], problems: [], notes: [], markedOn: true };
        case 'revert_changes': return win.revert;
        case 'usb_ports': win.usbReads += 1; return structuredClone(sample.usb.report);
        case 'driver_panel': return { app: 'NVIDIA Control Panel', rows: [] };
        case 'gpu_choices': return [];
        case 'compat_choices': return [];
        case 'change_history': return [];
        default: throw new Error(`unexpected ${cmd}`);
      }
    },
  },
};

const { connect } = await import(`${dist}/js/backend.js`);
const { getState, update } = await import(`${dist}/js/store.js`);
const { actions } = await import(`${dist}/js/actions.js`);
const { shownScore, FIX_AREAS } = await import(`${dist}/js/format.js`);
const { renderFixes } = await import(`${dist}/js/views/fixes.js`);
const { renderSettings } = await import(`${dist}/js/views/settings.js`);
const { SHADER_RESET } = await import(`${dist}/js/fixResults.js`);
const settle = () => new Promise((r) => setTimeout(r, 60));
const src = (f) => readFileSync(resolve('src', f), 'utf8').replace(/\r\n/g, '\n');
const rules = readFileSync(resolve('src-tauri', 'core', 'src', 'rules.rs'), 'utf8').replace(/\r\n/g, '\n');
const tasksRs = readFileSync(resolve('src-tauri', 'core', 'src', 'tasks.rs'), 'utf8')
  // Dec 13: the battery row's name is battery.rs's AREA.
  + readFileSync(resolve('src-tauri', 'core', 'src', 'battery.rs'), 'utf8');
const css = readFileSync(resolve('public', 'styles.css'), 'utf8').replace(/\r\n/g, '\n');

assert.equal(await connect(), true);
update((s) => {
  s.real = true; s.welcome = false; s.busy = null; s.route = 'home';
  s.driver = { phase: 'idle', panel: null, error: '', busyKey: '' };
  s.settings.restorePoint = false; s.settings.applyReminder = false;
});
const scan = async () => { actions.startScan(''); await settle(); };

// --- U7: the newest Results point is the score Home shows ------------------
{
  const area = sample.scan.found.find((c) => c.penalty > 0).area;
  update((s) => { s.settings.ignoredChecks = [area]; });
  await scan();
  const s = getState();
  assert.notEqual(s.lastScan.score, shownScore(s), 'the ignored check changes the score');
  assert.equal(s.history.at(-1).score, shownScore(s), 'history keeps the ring score');
  update((x) => { x.settings.ignoredChecks = []; });
}

// --- U3: a new check takes back both second boxes ---------------------------
{
  actions.toggleFix(SHADER_RESET);
  actions.toggleShaderOk('');
  actions.toggleFix('recycle-bin');
  actions.toggleRecycleOk('');
  assert.ok(getState().shaderOk && getState().recycleOk);
  await scan();
  assert.equal(getState().shaderOk, undefined, 'Check again: the shader yes is gone');
  assert.equal(getState().recycleOk, undefined, 'and the Recycle Bin yes');
  // Unticking the Recycle Bin takes its yes back, like the shader reset.
  actions.toggleFix('recycle-bin');
  actions.toggleRecycleOk('');
  assert.ok(getState().recycleOk);
  actions.toggleFix('recycle-bin');
  assert.equal(getState().recycleOk, undefined);
}

// --- Backend: the shader size goes with apply_fixes, only when confirmed ----
{
  // Ticked, not confirmed: no reset and no size.
  actions.toggleFix(SHADER_RESET);
  actions.applyFixes('');
  await settle();
  let a = win.applyArgs.at(-1);
  assert.ok(!a.ids.includes(SHADER_RESET));
  assert.equal(a.shader, null);
  assert.ok('shader' in a, 'apply_fixes always gets a shader argument');

  // Ticked and confirmed: the size the person said yes to.
  actions.toggleFix(SHADER_RESET);
  actions.toggleShaderOk('');
  actions.toggleFix('recycle-bin');
  actions.toggleRecycleOk('');
  const bytes = getState().fixes.find((f) => f.id === SHADER_RESET).bytes;
  actions.applyFixes('');
  await settle();
  a = win.applyArgs.at(-1);
  assert.ok(a.ids.includes(SHADER_RESET));
  assert.equal(a.shader, bytes);
  // U3: after Apply neither yes carries over.
  assert.equal(getState().shaderOk, undefined);
  assert.equal(getState().recycleOk, undefined);
  assert.ok(src('backend.ts').includes("call<ApplyReport>('apply_fixes', { ids, startup, tasks, recycle, shader })"));
}

// --- U1: USB ports reads again after a change -------------------------------
{
  update((s) => { s.usb = { phase: 'done', report: structuredClone(sample.usb.report), before: null, checkedAt: '', error: '' }; s.route = 'home'; });
  await scan();
  assert.equal(getState().usb.phase, 'idle', 'elsewhere: the next visit reads again');
  const reads = win.usbReads;
  actions.go('ports');
  await settle();
  assert.equal(win.usbReads, reads + 1);
  assert.equal(getState().usb.phase, 'done');
  await scan();
  assert.equal(win.usbReads, reads + 2, 'on USB ports: reads again at once');
  update((s) => { s.route = 'home'; });
}

// --- U9: Undo that leaves settings keeps the banner and the chips -----------
{
  update((s) => {
    s.applyBanner = { fixes: ['gamemode', 'dvr'], preset: false, cleaned: false };
    s.fixResults = { gamemode: { result: 'applied', at: 1 }, dvr: { result: 'applied', at: 1 } };
  });
  win.revert = { restored: 1, left: ['HKCU\\System\\GameConfigStore\\GameDVR_Enabled: access denied'], nothingToUndo: false, notes: [] };
  actions.bannerUndo('');
  await settle();
  let s = getState();
  assert.ok(s.applyBanner, 'the banner stays so Undo can try again');
  assert.ok(s.fixResults.gamemode && s.fixResults.dvr, 'chips stay: the report names settings, not fixes');
  assert.equal(s.notice.tone, 'bad');
  assert.ok(s.notice.lines.some((l) => l.includes('GameDVR_Enabled')), 'says what was left');

  win.revert = { restored: 2, left: [], nothingToUndo: false, notes: [] };
  actions.bannerUndo('');
  await settle();
  s = getState();
  assert.equal(s.applyBanner, null);
  assert.ok(!s.fixResults.gamemode && !s.fixResults.dvr);
}

// --- U6: a preset's driver settings aren't counted as fixes -----------------
{
  update((s) => { s.applyBanner = null; });
  actions.applyPreset(getState().presets.presets[0].id);
  await settle();
  assert.equal(getState().history.at(-1).fixesApplied, 0);
}

// --- U5 + U6: Restore my setup gets chips, Keep or Undo, and counts fixes ---
{
  win.drift = { savedAt: 1_700_000_000, items: [{ area: 'Game Mode', was: 'On', now: 'Off' }], fixes: ['gamemode', 'dvr'], preset: getState().presets.presets[0].id, explainOnly: 0 };
  await scan();
  update((s) => { s.applyBanner = null; s.fixResults = {}; s.driftOpen = true; });
  actions.restoreSetup('');
  await settle();
  const s = getState();
  const a = win.applyArgs.at(-1);
  assert.deepEqual([...a.ids].sort(), ['dvr', 'gamemode']);
  assert.equal(a.shader, null, 'Restore my setup never resets shader caches');
  assert.equal(a.recycle, null);
  assert.equal(s.fixResults.gamemode?.result, 'applied', 'chips like Apply');
  assert.ok(s.applyBanner && s.applyBanner.fixes.includes('gamemode') && s.applyBanner.preset, 'Keep or Undo like Apply');
  assert.equal(s.history.at(-1).fixesApplied, 2, 'two fixes, not the three preset settings too');
  win.drift = null;
}

// --- U4: shader reset chip and the Advanced count ---------------------------
{
  const s = structuredClone(getState());
  s.advancedOpen = false;
  s.fixQuery = ''; s.fixFilter = 'all';
  for (const f of s.fixes) if (f.id === SHADER_RESET) f.selected = true;
  s.shaderOk = undefined;
  for (const f of s.fixes) if (f.id !== SHADER_RESET && (f.tier === 'advanced' || f.trial || f.risk === 'risky')) f.selected = false;
  const advPicked = (x) => {
    const out = renderFixes(x).value;
    const adv = out.slice(out.indexOf('id="g-try"'));
    return adv.slice(0, adv.indexOf('</section>'));
  };
  assert.ok(!advPicked(s).includes('advanced fix is picked'), 'an unconfirmed reset is not counted');
  s.shaderOk = s.fixes.find((f) => f.id === SHADER_RESET).bytes;
  assert.ok(advPicked(s).includes('1 advanced fix is picked.'), 'a confirmed one is');
  let out;
  s.advancedOpen = true;
  s.fixResults = { [SHADER_RESET]: { result: 'applied', at: Date.now() } };
  out = renderFixes(s).value;
  const row = out.slice(out.indexOf('Reset GPU shader caches'), out.indexOf('</li>', out.indexOf('Reset GPU shader caches')));
  assert.ok(/Last cleaned/.test(row) && !/Applied /.test(row), `the reset gets the cleanup chip: ${row.slice(0, 300)}`);
}

// --- U8: every fix the core can offer belongs to a check --------------------
{
  const start = rules.indexOf('fn fix_list(');
  const flat = rules.slice(start, rules.indexOf('\n}\n', start));
  const ids = new Set([...flat.matchAll(/(?:fix|diy)\(\s*"([a-z0-9-]+)"|id: "([a-z0-9-]+)"\.into\(\)/g)].map((m) => m[1] ?? m[2]));
  ids.add(SHADER_RESET);
  ids.delete('storeApps');
  assert.ok(ids.size >= 40, `found the core's fix ids (${ids.size})`);
  for (const id of ids) {
    assert.ok(Object.prototype.hasOwnProperty.call(FIX_AREAS, id), `${id} has a check area`);
    const area = FIX_AREAS[id];
    assert.ok(rules.includes(`"${area}"`) || tasksRs.includes(`"${area}"`), `${id}: no check called ${area}`);
  }
  // Ignoring the row hides its fix.
  const s = structuredClone(getState());
  s.fixes.push({ ...s.fixes[0], id: 'crash-dumps' }, { ...s.fixes[0], id: 'sched-tasks' });
  s.settings.ignoredChecks = ['Temp files', 'Scheduled updaters'];
  const { shownFixes } = await import(`${dist}/js/format.js`);
  assert.ok(!shownFixes(s).some((f) => f.id === 'crash-dumps' || f.id === 'sched-tasks'));
}

// --- U10: two OneDrive startup entries, two keys -----------------------------
{
  const s = structuredClone(sample);
  const st = s.fixes.find((f) => f.id === 'startup');
  st.selected = true;
  st.apps = [
    { id: 'HKCU|OneDrive', name: 'OneDrive', command: 'OneDrive.exe /background', needsAdmin: false, usuallySafe: true, noisy: true, selected: true },
    { id: 'HKLM|OneDrive', name: 'Microsoft OneDrive', command: 'OneDrive.exe', needsAdmin: false, usuallySafe: true, noisy: true, selected: true },
  ];
  const keys = [...renderFixes(s).value.matchAll(/data-key="(onedrive-apps-[^"]*)"/g)].map((m) => m[1]);
  assert.equal(keys.length, 2);
  assert.notEqual(keys[0], keys[1], 'unique keys');
}

// --- U12: Settings > History arrow is read as words, not a labelled span -----
{
  const s = structuredClone(sample);
  s.settingsArea = 'history';
  s.changes = [{ kind: 'fix', key: 'gamemode', name: 'Game Mode', at: new Date().toISOString(), before: 'Off', after: 'On', status: 'applied', canPutBack: false, source: 'app' }];
  const out = renderSettings(s).value;
  assert.ok(out.includes('<span class="change-arrow" aria-hidden="true">→</span><span class="sr-only"> changed to </span>'));
  assert.ok(!out.includes('change-arrow" aria-label'));
  assert.ok(css.includes('.sr-only {'));
}

// --- U2: a tall dialog scrolls instead of being cut off ---------------------
{
  const rule = css.slice(css.indexOf('.welcome {'), css.indexOf('}', css.indexOf('.welcome {')));
  assert.ok(rule.includes('overflow-y: auto'));
  assert.ok(rule.includes('place-items: safe center'));
}

// --- U13: the preview's other PCs don't carry a yes over --------------------
{
  update((s) => { s.real = false; s.busy = null; s.shaderOk = 5; s.recycleOk = 7; });
  actions.previewPc('desktop');
  assert.equal(getState().shaderOk, undefined);
  assert.equal(getState().recycleOk, undefined);
}

// --- The script's startup lists match parse.rs ------------------------------
{
  const ps = readFileSync(resolve('..', 'fps-booster.ps1'), 'utf8').replace(/\r\n/g, '\n');
  const parseRs = readFileSync(resolve('src-tauri', 'core', 'src', 'parse.rs'), 'utf8').replace(/\r\n/g, '\n');
  const rsList = (name) => {
    const m = parseRs.match(new RegExp(`const ${name}: &\\[&str\\] = &\\[([\\s\\S]*?)\\];`));
    return [...m[1].matchAll(/"([^"]+)"/g)].map((x) => x[1]).sort();
  };
  // A PowerShell list written as '\b(a|b|' + 'c|d)', joined back into one.
  const psList = (name, end) => {
    const at = ps.indexOf(`${name} = '\\b(`);
    assert.ok(at >= 0, name);
    const body = ps.slice(at + name.length + 7, ps.indexOf(end, at));
    return body.replace(/'\s*\+\s*'/g, '').split('|').map((w) => w.replace(/\\\./g, '.')).sort();
  };
  assert.deepEqual(psList('$ProtectedStartup', ")'\n"), rsList('PROTECTED_STARTUP'), 'protected startup apps match parse.rs');
  assert.deepEqual(psList('$UsuallySafeStartup', ")\\b'\n"), rsList('USUALLY_SAFE_STARTUP'), 'usually-safe startup apps match parse.rs');
  assert.deepEqual(psList('$NotUsuallySafeStartup', ")'\n"), rsList('NOT_USUALLY_SAFE'), 'the look-alikes match parse.rs');
  assert.ok(ps.includes('-and -not ($text -match $NotUsuallySafeStartup)'), 'the look-alikes are never usually safe');
}

console.log('bughunt-dec11b-test: all passed');
