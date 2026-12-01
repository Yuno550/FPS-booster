// Audit fixes, Nov 26: one check for each UI-side security, logic and UI fix,
// plus text checks on fps-booster.ps1 and the workflows for the fixes there.
// The Rust fixes have their own tests in app/src-tauri/core.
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
const { normalizeExe } = await import(`${dist}/js/exe.js`);
const { buildReport } = await import(`${dist}/js/report.js`);
const { labelEvery } = await import(`${dist}/js/components/charts.js`);
const { renderFixes } = await import(`${dist}/js/views/fixes.js`);
const { renderPresets } = await import(`${dist}/js/views/presets.js`);
const { renderResults } = await import(`${dist}/js/views/results.js`);
const { fixName, presetName } = await import(`${dist}/js/compare.js`);
const { getState, update } = await import(`${dist}/js/store.js`);
const { actions } = await import(`${dist}/js/actions.js`);

// --- S15: exe names count letters, not UTF-16 units or bytes ---------------
{
  const cyr = 'и'.repeat(96) + '.exe';
  assert.equal(normalizeExe(cyr), cyr, '96 Cyrillic letters plus .exe is fine');
  const wide = '\u{1D49C}'.repeat(96) + '.exe';
  assert.equal(normalizeExe(wide), wide, 'a letter outside the basic plane counts once');
  assert.equal(normalizeExe('\u{1D49C}'.repeat(97) + '.exe'), null, 'and 101 is too long');
}

// --- S17: report hides the PC name in any case, and the user folder --------
{
  const s = initialState();
  s.pc.name = 'Rig';
  s.pc.storage = 'Samsung 980 at C:\\Users\\Alex\\Games, rig and RIG';
  const r = buildReport(s);
  assert.ok(!/\bAlex\b/.test(r), 'user name gone');
  assert.ok(r.includes('C:\\Users\\[user]\\Games'), 'path kept, name swapped');
  assert.ok(!/\brig\b/i.test(r), 'PC name gone in any case');
  s.pc.name = 'Zx';
  s.pc.storage = 'zx drive';
  assert.ok(buildReport(s).includes('[PC name] drive'), 'two-letter names are hidden too');
}

// --- U5: chart labels thin out on a long history ---------------------------
{
  assert.equal(labelEvery(1), 1);
  assert.equal(labelEvery(10), 1, 'few points: all labelled');
  assert.ok(labelEvery(50) >= 4, 'fifty points: every 4th or fewer');
}

// --- U3: Fixes after a finished check with nothing to fix ------------------
{
  const s = initialState();
  s.fixes = [];
  s.scan = { phase: 'done', found: [] };
  const o = renderFixes(s).value;
  assert.ok(!o.includes('Check your PC first'), 'no "check first" after a check');
}

// --- U4: each profile switch has a visible caption -------------------------
{
  const s = initialState();
  s.settings.profiles = [{ exe: 'cs2.exe', preset: 'balanced', gameMode: false }];
  const o = renderPresets(s).value;
  assert.ok(o.includes('class="switch-cap"'), 'caption wrapper there');
}

// --- U6: Remove on a saved fps test can be undone --------------------------
{
  const before = getState().fpsRuns.map((r) => r.id);
  assert.ok(before.length >= 2, 'sample has tests');
  const gone = before[0];
  actions.deleteFpsRun(gone);
  assert.ok(!getState().fpsRuns.some((r) => r.id === gone));
  assert.equal(getState().notice.undo.action, 'undoRemoveRun', 'notice offers Undo');
  actions.undoRemoveRun();
  assert.deepEqual(getState().fpsRuns.map((r) => r.id), before, 'back in its place');
  actions.undoRemoveRun();
  assert.equal(getState().fpsRuns.length, before.length, 'a second Undo adds nothing');
}

// --- U13, U18: hidden "to", and names come from en.ts -----------------------
{
  const s = getState();
  const o = renderResults(s).value;
  assert.ok(!o.includes('<ul class="list"></ul>'), 'U15: no empty list');
  assert.equal(presetName('maxfps'), 'Most fps');
  assert.equal(presetName('nope'), 'nope', 'unknown ids shown as they are');
  assert.equal(fixName('usb-suspend'), 'USB selective suspend off');
  assert.equal(fixName('constructor'), 'constructor', 'no object built-ins');
}

// --- Script: S2, S9, L2, L3, L5 --------------------------------------------
{
  const ps = readFileSync(resolve('..', 'fps-booster.ps1'), 'utf8').replace(/\r\n/g, '\n');
  assert.ok(/function Assert-NoLink/.test(ps), 'S2: link check');
  assert.ok(/FileMode\]::CreateNew/.test(ps), 'S2: temp file made new');
  assert.ok(/\$script:PowerCfg = Join-Path/.test(ps), 'S9: full powercfg path');
  const bare = ps.split('\n').filter((l) => /^\s*[^#]*\bpowercfg(\.exe)?\s+\//i.test(l) && !/\$script:PowerCfg/.test(l));
  assert.deepEqual(bare, [], 'S9: no bare powercfg calls');
  assert.ok(/function Merge-DirectXUndo/.test(ps), 'L2: DirectX merge');
  assert.ok(/function Show-AppOnlyUndo/.test(ps), 'L3: says what it cannot undo');
  // Hunt Nov 27: policy keys, startup switches only back on, folder from Windows.
  assert.ok(/UserPolicyRoots = @\('Software\\Policies', 'Software\\Microsoft\\Windows\\CurrentVersion\\Policies'\)/.test(ps), 'policy keys listed');
  assert.ok(/UndoUserPolicyValues[\s\S]*DisableSearchBoxSuggestions/.test(ps), 'only the policy value TweakHawk sets');
  assert.ok(/\$bytes\[0\] -band 1\) -eq 0/.test(ps), 'startup switch only back to on');
  assert.ok(/GetFolderPath\('LocalApplicationData'\)/.test(ps), 'folder asked of Windows');
  assert.ok(!/Join-Path \$env:LOCALAPPDATA/.test(ps), 'no file path from the LOCALAPPDATA setting');
}

// --- Workflows: S4, S5, S18 -------------------------------------------------
{
  for (const f of ['windows-build.yml', 'release.yml']) {
    const y = readFileSync(resolve('..', '.github', 'workflows', f), 'utf8').replace(/\r\n/g, '\n');
    const uses = [...y.matchAll(/uses:\s*([^\s#]+)/g)].map((m) => m[1]);
    for (const u of uses) assert.match(u, /@[0-9a-f]{40}$/, `${f}: ${u} pinned to a commit`);
    assert.ok(/tauri build[^\n]*--locked/.test(y), `${f}: locked build`);
  }
  const w = readFileSync(resolve('..', '.github', 'workflows', 'windows-build.yml'), 'utf8').replace(/\r\n/g, '\n');
  assert.ok(w.indexOf('upload-artifact') < w.indexOf('PresentMon'), 'S4: installer uploaded before PresentMon runs');
  assert.ok(/Intel Corporation/.test(w), 'S4: signer checked');
  assert.ok(/--ignore-scripts/.test(w), 'S18: no install scripts');
  const r = readFileSync(resolve('..', '.github', 'workflows', 'release.yml'), 'utf8').replace(/\r\n/g, '\n');
  assert.ok(/merge-base --is-ancestor/.test(r), 'S18: tag must be on main');
}

console.log('audit nov 26: ok');
