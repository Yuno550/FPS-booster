// Dec 11: own shader stutter, and the FACEIT note. GPU shader caches left
// the Clean up card: games need them, so wiping them causes the very stutter
// TweakHawk is meant to fix. Resetting them is now an Advanced fix behind a
// second box. A new graphics driver gets a note on fps tests, and the
// Stutter Autopsy names shader compiling when nothing else lines up. FACEIT
// with a PawnIO app gets a read-only row. Which rows show is tested in
// frameforge-core (shader.rs, anticheat.rs, rules.rs).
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
const { initialState, sampleFixes, sampleChecks } = await import(`${dist}/js/mock.js`);
const { renderFixes, fixesThatDoSomething, CLEANUP_FIXES } = await import(`${dist}/js/views/fixes.js`);
const { SHADER_RESET, deletesFiles } = await import(`${dist}/js/fixResults.js`);
const { renderResults } = await import(`${dist}/js/views/results.js`);
const { newDriverSince } = await import(`${dist}/js/compare.js`);
const { sampleFpsRuns } = await import(`${dist}/js/sampleRuns.js`);
const { actions, shaderConfirmed } = await import(`${dist}/js/actions.js`);
const { getState, update } = await import(`${dist}/js/store.js`);
const { bannerAfterFixes } = await import(`${dist}/js/applySafety.js`);
const { sizeWords } = await import(`${dist}/js/format.js`);

const core = (f) => readFileSync(resolve('src-tauri', 'core', 'src', f), 'utf8').replace(/\r\n/g, '\n');
const cleanupRs = core('cleanup.rs');
const shaderRs = core('shader.rs');
const anticheatRs = core('anticheat.rs');
const rules = core('rules.rs');
const historyRs = readFileSync(resolve('src-tauri', 'src', 'platform', 'windows', 'history.rs'), 'utf8');
const ps = readFileSync(resolve('..', 'fps-booster.ps1'), 'utf8').replace(/\r\n/g, '\n');
const readme = readFileSync(resolve('README.md'), 'utf8');

// --- 1. Shader caches aren't cleanup -----------------------------------------
{
  assert.ok(!CLEANUP_FIXES.includes('shader-cache'), 'not on the Clean up card');
  assert.equal(SHADER_RESET, 'shader-cache', 'same id, so History and old backups still read');
  assert.ok(cleanupRs.includes('pub const SHADER_RESET: &str = "shader-cache";'), 'the Rust side agrees');
  assert.ok(deletesFiles('shader-cache') && deletesFiles('temp') && !deletesFiles('gamemode'));
  assert.ok(historyRs.includes('cleanup::deletes_files(id)'), "History still says the files were deleted");

  const f = sampleFixes.find((x) => x.id === SHADER_RESET);
  assert.equal(f.risk, 'risky');
  assert.ok(!f.selected && !f.undoable && f.gain === 0);
  assert.equal(f.title, 'Reset GPU shader caches (612 MB)');
  assert.ok(shaderRs.includes(`pub const RESET_WHY: &str = "${f.why}";`), 'same words as the app');
  assert.ok(!/faster|more fps|boost/i.test(f.why), 'claims no fps');

  const row = sampleChecks.find((x) => x.area === 'Shader caches');
  assert.equal(row.detail, '612 MB saved by your games');
  assert.ok(row.tip.startsWith("Games keep the shaders they build here") && row.tip.includes("isn't junk"));
  assert.ok(row.tip.includes('Auto Shader Compilation (beta)') && row.tip.includes('Shader Cache Size'), 'NVIDIA tips on the NVIDIA sample');
  assert.ok(rules.includes('crate::shader::row_tip(vendor)'));
}

// --- 2. Fixes: under Advanced, closed, never on the Clean up card ------------
{
  const s = initialState();
  let out = renderFixes(s).value;
  const card = out.slice(out.indexOf('id="g-clean"'), out.indexOf('</section>', out.indexOf('id="g-clean"')));
  assert.ok(!card.includes('shader'), 'not on the card');
  assert.ok(!card.includes(sizeWords(612 * 1_048_576)), 'not in its total');
  assert.ok(!out.includes('Reset GPU shader caches'), 'Advanced starts closed');
  s.advancedOpen = true;
  out = renderFixes(s).value;
  const adv = out.slice(out.indexOf('id="g-try"'));
  assert.ok(adv.includes('Reset GPU shader caches (612 MB)'), 'under Advanced');
  assert.ok(!adv.includes('Yes, delete'), 'no second box until the fix is on');
}

// --- 3. The second box --------------------------------------------------------
{
  update((s) => { Object.assign(s, initialState()); s.advancedOpen = true; });
  actions.toggleShaderOk('');
  assert.equal(getState().shaderOk, undefined, 'no yes while the fix is off');

  actions.toggleFix(SHADER_RESET);
  let s = getState();
  let out = renderFixes(s).value;
  assert.ok(out.includes('Yes, delete 612 MB of shader caches. Every game will stutter while it rebuilds them'), 'the box names the size and the cost');
  assert.ok(out.includes('Tick this too, or Apply leaves the shader caches as they are'));
  assert.ok(!fixesThatDoSomething(s.fixes, s.recycleOk, s.shaderOk).some((x) => x.id === SHADER_RESET), 'on alone does nothing');
  assert.equal(shaderConfirmed(s), false);
  assert.ok(!out.slice(out.indexOf('id="plan-title"')).includes('Reset GPU shader caches'), 'not in the plan yet');

  actions.toggleShaderOk('');
  s = getState();
  assert.equal(s.shaderOk, 612 * 1_048_576);
  assert.equal(shaderConfirmed(s), true);
  out = renderFixes(s).value;
  assert.ok(fixesThatDoSomething(s.fixes, s.recycleOk, s.shaderOk).some((x) => x.id === SHADER_RESET));
  assert.ok(out.slice(out.indexOf('id="plan-title"')).includes('Reset GPU shader caches'), 'now in the plan');

  // A new size asks again, and unticking the fix takes the yes back.
  update((x) => { x.fixes.find((f) => f.id === SHADER_RESET).bytes += 1; });
  assert.equal(shaderConfirmed(getState()), false);
  update((x) => { x.fixes.find((f) => f.id === SHADER_RESET).bytes -= 1; });
  assert.equal(shaderConfirmed(getState()), true);
  actions.toggleFix(SHADER_RESET);
  assert.equal(getState().shaderOk, undefined, 'unticked: the yes is gone');

  // After Apply it's a delete: no Undo banner for it.
  assert.equal(bannerAfterFixes(null, [SHADER_RESET], sampleFixes), null);
}

// --- 4. A new graphics driver on fps tests ------------------------------------
{
  const runs = sampleFpsRuns();
  assert.ok(runs.every((r) => !newDriverSince(runs, r)), 'same driver: no note');
  const newer = structuredClone(runs[1]);
  newer.id = 'new-driver';
  newer.tags.driver = '32.0.15.7000';
  const list = [...runs, newer];
  assert.ok(newDriverSince(list, newer), 'cs2 changed driver');
  assert.ok(!newDriverSince([...runs.filter((r) => r.game !== 'cs2.exe'), newer], newer), 'first test of that game: nothing to compare');
  const other = { ...structuredClone(runs[2]), id: 'w2', tags: { ...runs[2].tags, driver: '32.0.15.7000' } };
  assert.ok(newDriverSince([...runs, other], other), 'by game, not by order');

  const s = initialState();
  s.fpsRuns = list;
  const out = renderResults(s).value;
  assert.ok(out.includes('New graphics driver since this game') && out.includes('Run the test twice and judge the second.'));
  // Its hitches lined up with nothing, so the autopsy names shader compiling.
  assert.ok(out.includes('Likely shader compiling after the driver update.'));
  assert.equal((out.match(/Likely shader compiling/g) ?? []).length, 1, 'only on the test with the new driver');

  // Hitches that lined up with something else keep that answer.
  const busy = structuredClone(runs[0]);
  busy.id = 'busy-new';
  busy.tags.driver = '32.0.15.7000';
  s.fpsRuns = [...runs, busy];
  const o2 = renderResults(s).value;
  assert.ok(o2.includes('New graphics driver since this game'));
  assert.ok(!o2.includes('Likely shader compiling'), 'other things lined up, so no guess');
}

// --- 5. FACEIT and PawnIO -----------------------------------------------------
{
  assert.ok(rules.includes('crate::anticheat::faceit_clash('));
  assert.ok(rules.includes('checks.push(Check::new("FACEIT and PawnIO", Status::Info, format!("FACEIT with {}", clash.join(", ")), 0, crate::anticheat::TIP));'), 'Info, 0 points, no fix');
  assert.ok(ps.includes("$checks.Add((New-Check 'FACEIT and PawnIO' 'Info' (\"FACEIT with \" + ($pawn -join ', ')) 0 $script:FaceitTip))"), 'the script has the row too');
  assert.match(ps, /\$script:CheckAreas = @\([^)]*'FACEIT and PawnIO'/, '-Ignore knows it');
  const rsTip = /pub const TIP: &str = "([^"]+)";/.exec(anticheatRs)[1];
  const psTip = /\$script:FaceitTip = "([^"]+)"/.exec(ps)[1];
  assert.equal(psTip, rsTip.replace('TweakHawk', 'This script'), 'same tip');
  const words = (x) => [...x.matchAll(/["']([a-z][^"']*)["']/g)].map((m) => m[1]);
  assert.deepEqual(words(/\$script:FaceitNames = @\(([^)]*)\)/.exec(ps)[1]), words(/pub const FACEIT: &\[&str\] = &\[([^\]]*)\]/.exec(anticheatRs)[1]), 'same FACEIT names');
  for (const name of ['LibreHardwareMonitor', 'FanControl']) {
    assert.ok(anticheatRs.includes(`name: "${name}"`) && ps.includes(`Name = '${name}'`), name);
  }
  assert.ok(!/uninstall|remove it|close it/i.test(rsTip), 'only explains');
  assert.ok(readme.includes('**FACEIT players:**') && readme.includes('PawnIO'), 'the README says so');
}

console.log('shader-stutter-test: all passed');
