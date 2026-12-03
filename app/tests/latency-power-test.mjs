// Nov 30, Phase 3: latency and power. A read-only GPU MSI mode row, per-game
// Compatibility switches (fullscreen optimizations off, high DPI override)
// under Presets with Put back, and a desktop-only Ultimate Performance fix
// with Undo. The preview first, then the Rust and script sources for the
// rules that keep it safe. Which rows and fixes a scan builds is tested in
// frameforge-core.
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
const { initialState, sampleFixes } = await import(`${dist}/js/mock.js`);
const { samplePcs } = await import(`${dist}/js/samplePcs.js`);
const { renderPresets } = await import(`${dist}/js/views/presets.js`);
const { withPreview } = await import(`${dist}/js/samplePreview.js`);
const { FIX_AREAS } = await import(`${dist}/js/format.js`);
const { LISTED_FIXES, SETTLES_AT_ONCE } = await import(`${dist}/js/fixResults.js`);
const { update, getState } = await import(`${dist}/js/store.js`);
const { actions } = await import(`${dist}/js/actions.js`);

const win = (f) => readFileSync(resolve('src-tauri', 'src', 'platform', 'windows', f), 'utf8').replace(/\r\n/g, '\n');
const core = (f) => readFileSync(resolve('src-tauri', 'core', 'src', f), 'utf8').replace(/\r\n/g, '\n');
const ps = readFileSync(resolve('..', 'fps-booster.ps1'), 'utf8').replace(/\r\n/g, '\n');
const between = (text, from, to) => text.slice(text.indexOf(from), text.indexOf(to, text.indexOf(from)));

// --- 1. GPU MSI mode: read only, a tri-state, no points, no fix -------------
{
  const s = initialState();
  const c = s.scan.found.find((x) => x.area === 'GPU MSI mode');
  assert.equal(c?.state?.kind, 'on');
  assert.equal(c.penalty, 0);
  assert.ok(/MSISupported/.test(c.source ?? ''), 'How we checked names the value');
  const off = Object.values(samplePcs).flatMap((p) => p.checks).find((x) => x.area === 'GPU MSI mode' && x.state?.kind === 'off');
  assert.ok(off && off.penalty === 0 && /clean reinstall of your graphics driver/.test(off.tip) && /never changes device settings/.test(off.tip));
  assert.ok(!sampleFixes.some((f) => /msi/i.test(f.id)), 'never a fix');
  const pcie = win('pcie.rs');
  assert.ok(pcie.includes('registry::read_u32(k, "MSISupported")') && pcie.includes('INTERRUPT_SUPPORT: u32 = 14'));
  assert.ok(!/set_with_backup|write_checked|reg::restore|registry::restore/.test(pcie), 'the bus reader never writes');
  assert.ok(/part != "\.\."/.test(pcie), "a device id can't climb out of the Enum key");
}

// --- 2. Compatibility switches under Presets --------------------------------
{
  update((s) => {
    s.view = 'presets';
    s.settings.profiles = [{ exe: 'oldgame.exe', preset: 'maxfps', gameMode: false, fullscreenOff: true }];
  });
  let out = renderPresets(getState()).value.replaceAll('&#39;', "'");
  assert.ok(out.includes('data-key="profile-fso-oldgame.exe"') && out.includes('data-key="profile-dpi-oldgame.exe"'), 'both switches on the row');
  assert.ok(out.includes('fullscreen optimizations off'), 'the row says what it does');
  assert.ok(out.includes('older DirectX 11 games') && !/\d+\s*%|more fps|fps boost/i.test(out.match(/The last two switches[^<]*/)[0]), 'no fps claim');
  assert.ok(out.includes('Compatibility settings TweakHawk added') && out.includes('data-action="removeCompatChoice"'), 'the list with Put back');
  actions.toggleProfileDpi('oldgame.exe');
  assert.equal(getState().settings.profiles[0].dpiOverride, true);
  actions.toggleProfileFullscreen('oldgame.exe');
  assert.equal(getState().settings.profiles[0].fullscreenOff, false);
  const path = getState().compatChoices[0].path;
  actions.removeCompatChoice(path);
  assert.equal(getState().compatChoices.length, 0, 'Put back in the preview');
  assert.ok(getState().notice.title.includes('(preview)'));
  out = renderPresets(getState()).value;
  assert.ok(!out.includes('removeCompatChoice'));
  // Shared profiles carry no compatibility switches: you pick them yourself.
  const share = await import(`${dist}/js/share.js`);
  const mine = [{ exe: 'oldgame.exe', preset: 'maxfps', gameMode: false, fullscreenOff: true, dpiOverride: true, graphicsCard: true }];
  const text = share.exportProfiles(mine);
  assert.ok(!text.includes('fullscreenOff') && !text.includes('dpiOverride'), 'not in a shared profile');
  // Pasting a shared profile for the same game keeps your own switches.
  const merged = share.mergeProfiles(mine, [{ exe: 'oldgame.exe', preset: 'quality', gameMode: true }]);
  assert.deepEqual(merged, [{ exe: 'oldgame.exe', preset: 'quality', gameMode: true, graphicsCard: true, fullscreenOff: true, dpiOverride: true }]);
}

// --- 3. The Windows side: only TweakHawk's flags, backup, read-back ---------
{
  const parse = core('parse.rs');
  assert.ok(parse.includes('pub const LAYER_FLAGS_FRAMEFORGE_SETS: &[&str] = &[LAYER_FULLSCREEN_OFF, LAYER_DPI_APP];'));
  const fx = win('fixes.rs');
  const set = between(fx, 'pub fn set_compat_flags', 'pub fn compat_choices');
  for (const [what, needle] of [
    ['the game runs', 'processes::full_path'],
    ["never Windows' own", 'is part of Windows'],
    ['only text', "aren't plain text"],
    ['lock', 'lock_backup'],
    ['backup first', 'set_with_backup'],
    ['read back', 'read_text(APPCOMPAT_LAYERS'],
  ]) assert.ok(set.includes(needle), what);
  const rm = between(fx, 'pub fn remove_compat_choice', 'fn undo_backup_file');
  assert.ok(rm.includes('compat_choice_paths') && rm.includes('with_directx_merged'), 'Put back only for a game TweakHawk set, flag by flag');
  assert.ok(between(fx, 'fn with_directx_merged', 'pub fn remove_gpu_choice').includes('merge_layers'), 'Undo all goes flag by flag too');
  const backup = core('backup.rs');
  assert.ok(/pub fn merge_layers[\s\S]*layers_undo\(now, saved/.test(backup), 'Undo is worked out from the line as it is now');
  const main = readFileSync(resolve('src-tauri', 'src', 'main.rs'), 'utf8').replace(/\r\n/g, '\n');
  for (const cmd of ['set_compat_flags', 'compat_choices', 'remove_compat_choice']) assert.ok(main.includes(`            ${cmd},`), `${cmd} registered`);
}

// --- 4. Ultimate Performance: optional, desktop only, Undo removes the copy ---
{
  const u = sampleFixes.find((f) => f.id === 'ultimate-plan');
  assert.ok(u, 'the desktop sample offers it');
  assert.equal(u.selected, false, 'never picked for you');
  assert.equal(u.gain, 0, 'no points');
  assert.equal(u.risk, 'moderate');
  assert.ok(!/fps/i.test(u.why) && /Undo switches back/.test(u.why));
  const [withLines] = withPreview([u]);
  assert.deepEqual(withLines.changes.map((c) => c.setting), ['Power plans', 'Power plan in use']);
  assert.equal(FIX_AREAS['ultimate-plan'], 'Power plan');
  // Not on the "Already set" list: it shares the Power plan row with the
  // power fix, so it would show that row twice or wrongly.
  assert.ok(!LISTED_FIXES.includes('ultimate-plan') && SETTLES_AT_ONCE.has('ultimate-plan'));
  for (const pc of Object.values(samplePcs)) {
    if (pc.device !== 'desktop') assert.ok(!pc.fixes.some((f) => f.id === 'ultimate-plan'), `${pc.label} has none`);
  }
  const fx = win('fixes.rs');
  const body = between(fx, 'fn fix_ultimate_plan', 'fn undo_plan_copy');
  for (const [what, needle] of [
    ['x3d keeps its plan', 'is_x3d()'],
    ['desktop read again', 'is_known_desktop'],
    ['battery refuses', 'reading.has_battery ||'],
    ['only when none yet', 'has_ultimate'],
    ['backup', 'record_plan_copy'],
    ['saved', 'save_backup'],
  ]) assert.ok(body.includes(needle), what);
  assert.ok(body.indexOf('save_backup') < body.indexOf('power::set_active(&copy)'), 'saved before it is switched on');
  const undo = between(fx, 'fn undo_plan_copy', '/// Sets the registry values');
  assert.ok(undo.indexOf('set_active(&back)') < undo.indexOf('delete_plan(guid)'), 'switch away first, then delete');
  const power = win('power.rs');
  const del = between(power, 'pub fn delete_plan', '// --- One setting');
  assert.ok(del.includes('BUILT_IN_PLANS') && del.includes('is in use') && del.includes('still lists'), "never Windows' own plans or the one in use, and read back");
  assert.ok(power.includes('"/duplicatescheme", parse::ULTIMATE_GUID'), 'only ever the Ultimate template');
  const b = core('backup.rs');
  assert.ok(b.includes('pub const PLAN_COPY_ID: &str = "ultimate-copy";'));
}

// --- 5. The script's -Undo knows both new kinds -------------------------------
{
  const layers = between(ps, 'function Merge-LayersUndo', 'function Test-WholeNumber');
  assert.ok(layers.includes("$script:LayerFlagsTweakHawkSets -contains $w") && layers.includes('return $null'));
  assert.ok(/\$path -eq \$script:AppCompatLayers[\s\S]{0,400}Merge-LayersUndo/.test(ps), 'the Registry branch merges compatibility lines');
  const copy = between(ps, "elseif ($e.Type -eq 'PowerPlanCopy')", "else { throw 'unknown kind of entry' }");
  assert.ok(copy.includes("-cne 'ultimate-copy'") && copy.includes('$builtIn -contains $copy'), 'checked first');
  assert.ok(copy.indexOf('Switch-PowerPlanChecked') < copy.indexOf('& $script:PowerCfg /delete'), 'switch away first');
  assert.ok(copy.includes('Windows still lists the added plan'), 'read back');
  assert.ok(!/duplicatescheme/.test(ps.replace(/^\s*#.*$/gm, '')), 'the script never adds the plan itself');
  assert.ok(/^[\x00-\x7F]*$/.test(ps), 'ASCII');
}

console.log('latency-power-test: ok');
