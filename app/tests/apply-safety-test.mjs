// Nov 30: "Back up before applying?" and the "Keep or Undo" banner, pressed
// against a pretend Windows side: Cancel changes nothing, Back up & apply
// runs Apply and shows the banner, Undo puts back only what that Apply
// changed, Keep closes it, and "Don't show this reminder again" sticks.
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
const { REVERTABLE_FIXES } = await import(`${dist}/js/applySafety.js`);

// The banner's list of fixes Undo can put back one by one is the same as the
// Rust side's (core/src/runs.rs), so the banner never offers one it can't.
{
  const rust = readFileSync(resolve('src-tauri/core/src/runs.rs'), 'utf8');
  const m = rust.match(/pub const REVERTABLE_FIXES: \[&str; \d+\] = \[([^\]]*)\]/);
  assert.ok(m, 'REVERTABLE_FIXES in runs.rs');
  const ids = [...m[1].matchAll(/"([a-z0-9-]+)"/g)].map((x) => x[1]);
  assert.deepEqual([...REVERTABLE_FIXES].sort(), ids.sort(), 'applySafety.ts and runs.rs list the same fixes');
}

const win = { calls: [], revertArgs: null, failRevert: false };
globalThis.__TAURI__ = {
  core: {
    invoke: async (cmd, args = {}) => {
      if (cmd === 'app_mode') return 'windows';
      if (cmd === 'gpu_choices') return [];
      win.calls.push(cmd === 'apply_fixes' ? `apply ${args.ids.join(',')}` : cmd);
      await new Promise((r) => setTimeout(r, 5));
      switch (cmd) {
        case 'run_scan':
          return { checks: sample.scan.found, score: 70, fixes: sample.fixes.map((f) => ({ ...f })), pc: sample.pc, isAdmin: true,
            presets: structuredClone(sample.presets), device: 'desktop', builtInGraphics: false, twoGpus: false, looksLowEnd: false };
        case 'make_restore_point': return 'Made a Windows restore point first.';
        case 'apply_fixes':
          return { applied: args.ids.map((id) => `Fix ${id}`), appliedIds: args.ids, problems: [], notes: [] };
        case 'apply_preset': return { applied: ['Low Latency Mode: On'], problems: [], notes: [], markedOn: true };
        case 'revert_changes':
          win.revertArgs = args;
          if (win.failRevert) throw 'The backup file is in use.';
          return { restored: args.fixes.length + (args.preset ? 1 : 0), left: [], nothingToUndo: false };
        case 'undo_all': return { restored: 3, left: [], nothingToUndo: false };
        case 'undo_preset': return { restored: 1, left: [], nothingToUndo: false };
        case 'game_mode_is_on': return false;
        case 'driver_panel': return { app: 'NVIDIA Control Panel', rows: [] };
        case 'startup_status': case 'start_with_windows_status': return { on: false, otherCopy: false, offInTaskManager: false };
        default: throw new Error(`unexpected ${cmd}`);
      }
    },
  },
};

const { connect } = await import(`${dist}/js/backend.js`);
const { getState, update } = await import(`${dist}/js/store.js`);
const { actions } = await import(`${dist}/js/actions.js`);
const { applyConfirm, applyBanner } = await import(`${dist}/js/components/applySafety.js`);
const safety = await import(`${dist}/js/applySafety.js`);
const { renderSettings } = await import(`${dist}/js/views/settings.js`);
const { renderFixes } = await import(`${dist}/js/views/fixes.js`);
const settle = () => new Promise((r) => setTimeout(r, 80));
const calls = () => win.calls.splice(0);
const page = (h) => h.value.replace(/&#39;/g, "'").replace(/&amp;/g, '&');

assert.equal(await connect(), true);
update((s) => { s.real = true; s.welcome = false; s.busy = null; s.driver = { phase: 'idle', panel: null, error: '', busyKey: '' }; });
actions.startScan('');
await settle();
calls();
assert.equal(getState().settings.applyReminder, true, 'the reminder is on by default');

// --- 1. The Apply buttons ask first ---------------------------------------
{
  const fixes = page(renderFixes(getState()));
  assert.ok(fixes.includes('data-action="askApply" data-arg="fixes"'), 'Apply on Fixes opens the dialog');
  assert.ok(!fixes.includes('data-action="applyFixes"'));
  const src = (f) => readFileSync(resolve('src', f), 'utf8').replace(/\r\n/g, '\n');
  assert.ok(src('views/presets.ts').includes('data-action="askApply" data-arg="preset:${c.id}"'));
  assert.ok(src('components/drift.ts').includes('data-action="askApply" data-arg="restore"'));
  const main = src('main.ts');
  assert.ok(main.includes('if (s.applyConfirm) return html`<div class="frame-behind" inert>'), 'the app is inert behind the dialog');
  assert.ok(main.includes("else if (getState().applyConfirm) actions.cancelApply('')"), 'Esc closes it');
  assert.ok(main.includes('CONFIRM_FROM[lastConfirm.kind]'), 'focus goes back to the button that opened it');
  assert.ok(main.includes('[data-key="confirm-go"]'), 'focus moves into it');
  assert.equal(safety.readConfirmArg(getState(), 'nope'), null);
  assert.equal(safety.readConfirmArg(getState(), 'preset:nope'), null, 'only a preset on the screen');
}

// --- 2. Cancel: nothing changes --------------------------------------------
{
  update((s) => { for (const f of s.fixes) if (f.id === 'temp') f.selected = true; });
  actions.askApply('fixes');
  const c = getState().applyConfirm;
  assert.deepEqual(c, { kind: 'fixes', arg: '', hide: false });
  const o = page(applyConfirm(getState()));
  for (const bit of ['role="dialog"', 'aria-modal="true"', 'aria-labelledby="confirm-title"', 'aria-describedby="confirm-text"',
    'Back up before applying?', 'Also create a Windows Restore Point first', "Don't show this reminder again",
    'data-action="cancelApply"', 'data-action="confirmApply"', 'Back up & apply', 'type="checkbox"']) {
    assert.ok(o.includes(bit), bit);
  }
  assert.ok(o.includes("Clean up deletes files, and those can't be undone."), 'says clean-up is for good when it is picked');
  actions.askApply('fixes');
  assert.equal(getState().applyConfirm, c, 'a second press opens nothing new');
  actions.confirmHide('');
  assert.equal(getState().applyConfirm.hide, true);
  actions.cancelApply('');
  await settle();
  assert.equal(getState().applyConfirm, null);
  assert.deepEqual(calls(), [], 'Cancel ran nothing');
  assert.equal(getState().settings.applyReminder, true, "Cancel doesn't save \"Don't show again\"");
  assert.equal(getState().applyBanner, null);
}

// --- 3. The restore point box is the Settings switch -----------------------
{
  actions.askApply('fixes');
  assert.equal(getState().settings.restorePoint, false);
  actions.confirmRestorePoint('');
  assert.equal(getState().settings.restorePoint, true);
  assert.equal(JSON.parse(kept.get('frameforge.settings')).restorePoint, true, 'saved like the Settings switch');
  assert.ok(page(applyConfirm(getState())).includes('data-key="confirm-restore" checked'));
  actions.confirmRestorePoint('');
  assert.equal(getState().settings.restorePoint, false);
  actions.cancelApply('');
  actions.confirmRestorePoint('');
  assert.equal(getState().settings.restorePoint, false, 'does nothing with the dialog closed');
}

// --- 4. Busy: nothing opens, and Back up & apply waits ---------------------
{
  update((s) => { s.busy = 'undo'; });
  actions.askApply('fixes');
  assert.equal(getState().applyConfirm, null, "doesn't open while busy");
  update((s) => { s.busy = null; });
  actions.askApply('fixes');
  update((s) => { s.busy = 'undo'; });
  assert.ok(page(applyConfirm(getState())).includes('data-action="confirmApply" data-key="confirm-go" aria-disabled="true"'));
  actions.confirmApply('');
  assert.ok(getState().applyConfirm, 'stays open while busy');
  update((s) => { s.busy = null; });
  actions.cancelApply('');
  await settle();
  assert.deepEqual(calls(), []);
}

// --- 5. Back up & apply runs Apply and shows the banner -----------------------
{
  const picked = getState().fixes.filter((f) => f.selected && !f.infoOnly && f.id !== 'startup' && f.id !== 'sched-tasks' && f.id !== 'recycle-bin');
  actions.askApply('fixes');
  actions.confirmApply('');
  assert.equal(getState().applyConfirm, null);
  await settle();
  const log = calls();
  assert.ok(log[0].startsWith('apply ') && log[0].includes('temp'), log.join(' | '));
  const b = getState().applyBanner;
  assert.ok(b, 'the banner shows');
  // Refresh rate, startup apps and tasks come back with Undo all, not the
  // banner's Undo, so the banner leaves them out.
  const undoable = picked.filter((f) => f.undoable && f.id !== 'temp' && REVERTABLE_FIXES.includes(f.id)).map((f) => f.id);
  assert.ok(picked.some((f) => f.id === 'refresh') && !b.fixes.includes('refresh'), 'refresh stays out of the banner');
  assert.ok(undoable.length > 0);
  assert.deepEqual([...b.fixes].sort(), [...undoable].sort(), 'only fixes Undo can put back');
  assert.ok(!b.fixes.includes('temp'), 'clean-up is left out');
  assert.equal(b.cleaned, true);
  assert.equal(b.preset, false);
  const o = page(applyBanner(getState()));
  assert.ok(o.includes("Your changes are applied and backed up. Try a game. If you don't like how it feels, you can undo right here."));
  assert.ok(o.includes("Files you cleaned up can't come back"));
  assert.ok(o.includes('Undo changes') && o.includes('Looks good, keep it'));
  // On every screen.
  for (const route of ['home', 'presets', 'settings']) {
    actions.go(route);
    assert.equal(getState().route, route);
    assert.ok(getState().applyBanner, `still there on ${route}`);
  }
  assert.ok(readFileSync(resolve('src', 'main.ts'), 'utf8').replace(/\r\n/g, '\n').includes('${applyBanner(s)}${notice(s.notice)}'), 'drawn above every screen');
}

// --- 6. Undo from the banner: only what that Apply changed --------------------
{
  const b = getState().applyBanner;
  win.failRevert = true;
  actions.bannerUndo('');
  await settle();
  assert.equal(getState().notice.title, "Revert didn't run");
  assert.ok(getState().applyBanner, 'the banner stays so Undo can be tried again');
  win.failRevert = false;
  calls();
  actions.bannerUndo('');
  await settle();
  assert.deepEqual(win.revertArgs, { fixes: b.fixes, preset: false }, 'the same revert as Keep or Revert, with these fixes only');
  assert.equal(calls()[0], 'revert_changes');
  assert.equal(getState().applyBanner, null);
  assert.equal(getState().notice.title, 'Undid the last changes');
  for (const id of b.fixes) assert.equal(getState().fixResults[id], undefined, `${id}: no "Applied" chip after Undo`);
}

// --- 7. Keep: closes the banner, the backup stays ---------------------------
{
  actions.askApply('fixes');
  actions.confirmApply('');
  await settle();
  calls();
  assert.ok(getState().applyBanner);
  actions.bannerKeep('');
  assert.equal(getState().applyBanner, null);
  assert.equal(getState().notice.title, 'Kept your changes');
  assert.ok(getState().notice.lines[0].includes('Settings > Safety > Undo all'));
  await settle();
  assert.deepEqual(calls(), [], 'Keep changes nothing in Windows');
}

// --- 8. Undo all clears the banner --------------------------------------------
{
  actions.askApply('fixes');
  actions.confirmApply('');
  await settle();
  assert.ok(getState().applyBanner);
  actions.undoAll('');
  await settle();
  assert.equal(getState().applyBanner, null);
  calls();
}

// --- 9. A GPU preset: no restore point box, the banner, Undo preset ----------
{
  const id = getState().presets.presets.find((p) => p.id !== getState().presets.applied).id;
  update((s) => { s.presets.canApply = true; });
  actions.askApply(`preset:${id}`);
  assert.deepEqual(getState().applyConfirm, { kind: 'preset', arg: id, hide: false });
  const o = page(applyConfirm(getState()));
  assert.ok(!o.includes('confirm-restore'), 'a preset makes no restore point, so the box is left out');
  assert.ok(o.includes('A GPU preset keeps its own backup'));
  actions.confirmApply('');
  await settle();
  assert.ok(calls().includes('apply_preset'));
  assert.deepEqual(getState().applyBanner, { fixes: [], preset: true, cleaned: false });
  actions.undoPreset('');
  await settle();
  assert.equal(getState().applyBanner, null, 'Undo preset leaves nothing for the banner');
  calls();
}

// --- 10. "Don't show this reminder again" -------------------------------------
{
  actions.askApply('fixes');
  actions.confirmHide('');
  actions.confirmApply('');
  await settle();
  assert.equal(getState().settings.applyReminder, false);
  assert.equal(JSON.parse(kept.get('frameforge.settings')).applyReminder, false, 'saved');
  calls();
  actions.askApply('fixes');
  assert.equal(getState().applyConfirm, null, 'no dialog now');
  await settle();
  assert.ok(calls()[0].startsWith('apply '), 'Apply runs straight away');
  const set = page(renderSettings({ ...getState(), settingsArea: 'safety' }));
  assert.ok(set.includes('Remind me to back up before applying') && set.includes('data-arg="applyReminder"'), 'turn it back on in Settings > Safety');
  actions.toggleSetting('applyReminder');
  assert.equal(getState().settings.applyReminder, true);
  actions.bannerKeep('');
}

// --- 11. The rules on their own -----------------------------------------------
{
  const fixes = [{ id: 'power', undoable: true }, { id: 'temp', undoable: false }, { id: 'odd', undoable: false }];
  assert.equal(safety.bannerAfterFixes(null, ['temp'], fixes), null, 'only clean-up: no banner');
  assert.equal(safety.bannerAfterFixes(null, undefined, fixes), null, 'no ids from Windows: no banner');
  assert.deepEqual(safety.bannerAfterFixes(null, ['power', 'odd', 'temp'], fixes), { fixes: ['power'], preset: false, cleaned: true });
  const merged = safety.bannerAfterFixes({ fixes: ['dvr'], preset: true, cleaned: false }, ['power', 'dvr'], [...fixes, { id: 'dvr', undoable: true }]);
  assert.deepEqual(merged, { fixes: ['dvr', 'power'], preset: true, cleaned: false }, 'adds to a banner still showing, once each');
  assert.deepEqual(safety.bannerAfterFixes({ fixes: ['dvr'], preset: false, cleaned: false }, ['temp'], fixes), { fixes: ['dvr'], preset: false, cleaned: true });
}

// --- 12. Preview: a preset shows the banner, and Undo puts it back -------------
{
  const p = initialState();
  update((s) => { Object.assign(s, p, { welcome: false }); });
  assert.equal(getState().real, false);
  const id = getState().presets.presets.find((x) => x.id !== getState().presets.applied).id;
  actions.askApply(`preset:${id}`);
  actions.confirmApply('');
  assert.equal(getState().presets.applied, id);
  assert.ok(getState().applyBanner?.preset);
  actions.bannerUndo('');
  assert.equal(getState().applyBanner, null);
  assert.equal(getState().presets.applied, undefined, 'the preview puts the preset back');
}

console.log('apply-safety-test: ok');
