// Nov 30, Phase 1 trust upgrade: Safe / Optional / Advanced tiers on Fixes,
// Settings > History with Put back, and Export recovery kit. The screens in
// the preview first, then pressed against a pretend Windows side, then the
// Rust and script sources for the rules that keep them safe.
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
const { initialState, sampleChanges } = await import(`${dist}/js/mock.js`);
const sample = initialState();

const ROWS = [
  { at: '2026-11-30T10:05:00Z', kind: 'driver', key: 'nv-latency', name: 'Low Latency Mode', before: 'Off', after: 'On', status: 'applied', source: 'app', canPutBack: true },
  { at: '2026-11-30T10:04:00Z', kind: 'preset', key: 'balanced', name: 'Balanced preset', before: 'Your own driver settings', after: 'Balanced preset', status: 'applied', source: 'app', canPutBack: true },
  { at: '2026-11-30T10:00:00Z', kind: 'fix', key: 'gamemode', name: 'Turn on Windows Game Mode', before: 'AutoGameModeEnabled: 0', after: '1', status: 'applied', source: 'app', canPutBack: true },
  { at: '2026-11-30T09:00:00Z', kind: 'fix', key: 'dvr', name: 'Turn off Xbox Game Bar capture', before: '1', after: '0', status: 'applied', source: 'script', canPutBack: false },
  { at: '2026-11-30T08:00:00Z', kind: 'fix', key: 'all', name: 'Undo all', before: '3 setting(s)', after: 'Everything is back', status: 'put-back', source: 'app', canPutBack: true },
];
const win = { calls: [], args: {} };
globalThis.__TAURI__ = {
  core: {
    invoke: async (cmd, args = {}) => {
      if (cmd === 'app_mode') return 'windows';
      if (cmd === 'gpu_choices') return [];
      win.calls.push(cmd);
      win.args[cmd] = args;
      await new Promise((r) => setTimeout(r, 5));
      switch (cmd) {
        case 'run_scan':
          return { checks: sample.scan.found, score: 70, fixes: sample.fixes.map((f) => ({ ...f })), pc: sample.pc, isAdmin: true,
            presets: structuredClone(sample.presets), device: 'desktop', builtInGraphics: false, twoGpus: false, looksLowEnd: false };
        case 'change_history': return structuredClone(ROWS);
        case 'revert_changes': return { restored: 1, left: [], nothingToUndo: false };
        case 'undo_preset': return { restored: 1, left: [], nothingToUndo: false };
        case 'driver_put_back': return { applied: ['Low Latency Mode: Off'], problems: [], notes: [] };
        case 'export_recovery': return { folder: 'Documents\\TweakHawk recovery', kept: 4, skipped: 1, gpuSaved: true };
        case 'game_mode_is_on': return false;
        case 'driver_panel': return { app: 'NVIDIA Control Panel', rows: [] };
        case 'start_with_windows_status': return { on: false, otherCopy: false, offInTaskManager: false };
        default: throw new Error(`unexpected ${cmd}`);
      }
    },
  },
};

const { connect } = await import(`${dist}/js/backend.js`);
const { getState, update } = await import(`${dist}/js/store.js`);
const { actions } = await import(`${dist}/js/actions.js`);
const { tierOf } = await import(`${dist}/js/fixResults.js`);
const { renderSettings } = await import(`${dist}/js/views/settings.js`);
const { renderFixes } = await import(`${dist}/js/views/fixes.js`);
const { renderHome } = await import(`${dist}/js/views/home.js`);
const { samplePcs } = await import(`${dist}/js/samplePcs.js`);
const settle = () => new Promise((r) => setTimeout(r, 80));
const calls = () => win.calls.splice(0);
const page = (h) => h.value.replace(/&#39;/g, "'").replace(/&amp;/g, '&').replace(/&quot;/g, '"').replace(/&gt;/g, '>').replace(/&lt;/g, '<');
const src = (f) => readFileSync(resolve(f), 'utf8').replace(/\r\n/g, '\n');

// --- 1. Tiers ---------------------------------------------------------------
{
  const f = (o) => ({ risk: 'safe', undoable: true, infoOnly: false, trial: false, ...o });
  assert.equal(tierOf(f({})), 'safe');
  assert.equal(tierOf(f({ risk: 'moderate' })), 'optional');
  assert.equal(tierOf(f({ undoable: false })), 'optional', "can't be undone: never Safe");
  assert.equal(tierOf(f({ trial: true })), 'advanced');
  assert.equal(tierOf(f({ risk: 'risky' })), 'advanced');
  assert.equal(tierOf(f({ tier: 'advanced' })), 'advanced', "the Rust side's tier wins");
  assert.equal(tierOf(f({ tier: 'nonsense', trial: true })), 'advanced', 'an unknown tier is worked out again');
  for (const pc of Object.values(samplePcs)) {
    for (const fix of pc.fixes) if (tierOf(fix) === 'advanced') assert.ok(!fix.selected, `${fix.id} is Advanced and picked`);
  }

  const s = initialState();
  s.advancedOpen = true; // the shader cache reset is under Advanced
  s.cleanupOpen = true; // and the cleanups under the Clean up hero
  let out = page(renderFixes(s));
  s.advancedOpen = false;
  assert.ok(out.includes('tag-tier-safe">Safe') && out.includes('tag-tier-optional">Optional'), 'every row has its tier tag');
  const tags = (out.match(/class="tag tag-tier /g) ?? []).length;
  assert.equal(tags, s.fixes.length, 'one tag per fix');
  const safeGroup = out.slice(out.indexOf('id="g-rec"'), out.indexOf('id="g-opt"'));
  assert.ok(!safeGroup.includes('tag-tier-optional') && !safeGroup.includes('tag-tier-advanced'), 'only Safe under Safe');

  s.fixes = structuredClone(samplePcs.gaming.fixes);
  out = page(renderFixes(s));
  const adv = out.slice(out.indexOf('id="g-try"'));
  assert.ok(adv.includes('aria-expanded="false"') && adv.includes('Show 1 advanced fix'), 'Advanced starts closed');
  assert.ok(!adv.includes('Try hardware-accelerated GPU scheduling'), 'no rows while closed');
  assert.ok(!out.includes('Read this first.'), 'the warning shows with the rows');
  s.advancedOpen = true;
  out = page(renderFixes(s));
  assert.ok(out.includes('aria-expanded="true"') && out.includes('aria-controls="adv-list"') && out.includes('id="adv-list"'));
  assert.ok(out.includes('Read this first.') && out.includes('can make some games run worse'), 'plain warning');
  assert.ok(out.includes('Turn on "Make a restore point first" in Settings > Safety'), 'restore point reminder');
  s.settings.restorePoint = true;
  assert.ok(page(renderFixes(s)).includes('A restore point is made before your fixes'), 'says when it is on');
  s.advancedOpen = false;
  s.fixes.find((x) => x.id === 'hags').selected = true;
  out = page(renderFixes(s));
  assert.ok(out.includes('1 advanced fix is picked.'), 'a pick inside stays visible while closed');
  s.fixQuery = 'scheduling';
  out = page(renderFixes(s));
  assert.ok(out.includes('id="adv-list"') && !out.includes('data-action="toggleAdvanced"'), 'a search opens it');
  // Home counts only Safe-tier fixes.
  s.fixQuery = '';
  s.fixes.find((x) => x.id === 'hags').risk = 'safe';
  const home = page(renderHome(s));
  const n = s.fixes.filter((x) => tierOf(x) === 'safe' && !x.infoOnly).length;
  assert.ok(home.includes(`Review ${n} safe fixes`), 'Home never counts an Advanced fix');
  actions.toggleAdvanced('');
  assert.equal(getState().advancedOpen, true);
  actions.toggleAdvanced('');
  assert.equal(getState().advancedOpen, false);
}

// --- 2. History and the recovery kit in the preview ------------------------
{
  assert.equal(getState().real, false);
  assert.equal(getState().changes, null, 'not read until it opens');
  let out = page(renderSettings(getState()));
  assert.ok(!out.includes('data-action="setSettingsArea" data-arg="history"'), 'History has its own sidebar tab, so the Settings list does not light a second one');
  actions.setSettingsArea('history');
  assert.deepEqual(getState().changes, sampleChanges);
  out = page(renderSettings(getState()));
  assert.ok(out.includes('id="set-history"') && out.includes('Sample lines.'));
  assert.ok(out.includes('AutoGameModeEnabled: 0') && out.includes('→') && out.includes('AutoGameModeEnabled: 1'), 'Before -> After');
  assert.ok(out.includes('by fps-booster.ps1'), 'the script source');
  assert.ok(out.includes('tag-bad">Failed<'), 'a failed line');
  const buttons = (out.match(/data-action="putBackChange"/g) ?? []).length;
  assert.equal(buttons, sampleChanges.filter((c) => c.canPutBack).length, 'Put back only where offered');
  assert.ok(out.includes('aria-label="Put back Turn on Windows Game Mode"'));
  // First is newest.
  assert.ok(out.indexOf('Low Latency Mode') < out.indexOf('Turn on Windows Game Mode'));

  actions.putBackChange('fix:gamemode');
  const rows = getState().changes;
  assert.equal(rows[0].status, 'put-back');
  assert.equal(rows[0].after, 'AutoGameModeEnabled: 0', 'the preview line swaps before and after');
  assert.ok(!rows.find((r) => r.key === 'gamemode' && r.canPutBack), 'offered once');
  assert.ok(getState().notice.lines[0].includes('Nothing changed on this computer'));
  actions.putBackChange('fix:usb-suspend');
  assert.equal(getState().changes.length, rows.length, 'nothing for a line without Put back');

  update((s) => { s.settingsArea = 'safety'; });
  out = page(renderSettings(getState()));
  assert.ok(out.includes('Export recovery kit') && out.includes('data-action="exportRecovery"'));
  actions.exportRecovery('');
  assert.equal(getState().notice.title, 'Recovery kit (sample)');
  assert.deepEqual(calls(), [], 'the preview calls nothing');
}

// --- 3. Against a pretend Windows side --------------------------------------
assert.equal(await connect(), true);
update((s) => { s.real = true; s.welcome = false; s.busy = null; s.notice = null; s.changes = null; s.driver = { phase: 'idle', panel: null, error: '', busyKey: '' }; });
actions.startScan('');
await settle();
calls();
{
  actions.setSettingsArea('history');
  await settle();
  assert.deepEqual(calls(), ['change_history'], 'opening History only reads');
  assert.equal(getState().changes.length, ROWS.length);
  const out = page(renderSettings(getState()));
  assert.ok(out.includes('Every change TweakHawk or fps-booster.ps1 made or undid'));

  // Refused: no button for it, Undo all's own line, a made-up key, while busy.
  for (const arg of ['fix:dvr', 'fix:all', 'fix:Bad Key', 'fix:nope', 'preset:quality', 'gamemode', '']) actions.putBackChange(arg);
  update((s) => { s.busy = 'undo'; });
  actions.putBackChange('fix:gamemode');
  update((s) => { s.busy = null; });
  await settle();
  assert.deepEqual(calls(), [], 'nothing ran');

  // A fix: the same checked revert as Keep or Revert, then a check, then History again.
  update((s) => { s.applyBanner = { fixes: ['gamemode', 'dvr'], preset: false, cleaned: false }; });
  actions.putBackChange('fix:gamemode');
  assert.equal(getState().busy, 'revert');
  await settle();
  await settle();
  assert.deepEqual(win.args.revert_changes, { fixes: ['gamemode'], preset: false }, 'only that fix, never the preset');
  const c = calls();
  assert.equal(c[0], 'revert_changes');
  assert.ok(c.includes('run_scan') && c.indexOf('change_history') > c.indexOf('run_scan'), 'checks again, then reads History');
  assert.equal(getState().notice.title, 'Turn on Windows Game Mode is back how it was');
  assert.deepEqual(getState().applyBanner.fixes, ['dvr'], 'the banner no longer offers it');

  // A preset: Undo preset.
  actions.putBackChange('preset:balanced');
  await settle();
  await settle();
  assert.equal(calls()[0], 'undo_preset');

  // A driver row: the driver panel's own Put back.
  actions.putBackChange('driver:nv-latency');
  await settle();
  await settle();
  assert.equal(calls()[0], 'driver_put_back');
  assert.equal(win.args.driver_put_back.key, 'nv-latency');
  assert.equal(getState().notice.title, 'Low Latency Mode is back how it was');

  // Export recovery kit.
  actions.exportRecovery('');
  assert.equal(getState().busy, 'recovery');
  await settle();
  assert.deepEqual(calls(), ['export_recovery']);
  const n = getState().notice;
  assert.equal(n.title, 'Recovery kit saved');
  assert.ok(n.lines[0].includes('Documents\\TweakHawk recovery') && n.lines[0].includes('Undo-TweakHawk.cmd'));
  assert.ok(n.lines.includes('It holds 4 saved settings.') && n.lines.some((l) => l.includes("1 backup entry didn't pass")));
  assert.ok(n.lines.some((l) => l.includes("can't put those back")), 'says what it cannot do');
}

// --- 4. The rules in the sources -------------------------------------------
{
  const core = src('src-tauri/core/src/history.rs');
  assert.ok(core.includes('fn key_ok') && core.includes('fn time_ok') && core.includes('MAX_ENTRIES'), 'entries are checked on save and load');
  assert.ok(core.includes('%USERPROFILE%'), 'no user name in the history');
  const files = src('src-tauri/src/platform/windows/files.rs');
  const append = files.slice(files.indexOf('fn append_history'));
  assert.ok(append.slice(0, 1500).includes('is_link'), 'history.json is link-checked');
  const kit = src('src-tauri/core/src/recovery.rs');
  assert.ok(kit.includes('pub const UNDO_CMD') && kit.includes('undo_may_write_value') && kit.includes('known_place'), 'the kit copies only checked entries');
  const win32 = src('src-tauri/src/platform/windows/recovery.rs');
  assert.ok(win32.includes('lock_backup') && win32.includes('is_redirect') && win32.includes('kit_folder_ok'), 'the kit is written under the lock, link-checked');
  assert.ok(!/Command::new\("(cmd|powershell)/i.test(win32), 'exporting runs no script');
  const script = src('../fps-booster.ps1');
  const save = script.slice(script.indexOf('function Save-History'));
  assert.ok(save.slice(0, 600).includes('Assert-NoLink'), 'the script link-checks history.json too');
  assert.ok(/finally \{\r?\n    Save-History\r?\n    Exit-FilesLock/.test(script), 'the script saves its history before the lock is let go');
  for (const field of ['At', 'Kind', 'Key', 'Name', 'Before', 'After', 'Status', 'Source']) {
    assert.ok(new RegExp(`\\n        ${field} +=`).test(script), `the script writes ${field} like the app`);
  }
  assert.ok(script.includes("Add-HistoryEntry 'all' 'Undo all'"), "-Undo writes Undo all's line");
  const actionsSrc = src('src/actions.ts');
  const put = actionsSrc.slice(actionsSrc.indexOf('  putBackChange(arg)'), actionsSrc.indexOf('  exportRecovery()'));
  assert.ok(!put.includes('.before') || put.indexOf('.before') > put.indexOf('if (!s0.real)'), 'the app never writes a value from a History line');
  assert.ok(put.includes('r.canPutBack') && put.includes("key === 'all'"));
}

console.log('trust-history-test: ok');
