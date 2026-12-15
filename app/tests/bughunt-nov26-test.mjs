// Bug hunt, Nov 26, in the browser preview: fixes for ignored checks stay
// hidden, the score holds still during a check, a fix with no points says so,
// Undo preset keeps a hand change, and Game mode follows the app's rules.
import assert from 'node:assert/strict';

const kept = new Map();
globalThis.localStorage = {
  getItem: (k) => (kept.has(k) ? kept.get(k) : null),
  setItem: (k, v) => kept.set(k, String(v)),
  removeItem: (k) => kept.delete(k),
};
globalThis.window = { setInterval() { return 1; }, clearInterval() {} };

const dist = process.argv[2];
const { initialState } = await import(`${dist}/js/mock.js`);
const { shownFixes, shownScore } = await import(`${dist}/js/format.js`);
const { renderFixes } = await import(`${dist}/js/views/fixes.js`);
const { getState, update } = await import(`${dist}/js/store.js`);
const { actions } = await import(`${dist}/js/actions.js`);

// --- 1. An ignored check's fix isn't shown or applied (as in the script) ----
{
  const s = initialState();
  assert.ok(shownFixes(s).some((f) => f.id === 'gamemode'));
  s.settings.ignoredChecks = ['Game Mode', 'Power plan'];
  const ids = shownFixes(s).map((f) => f.id);
  assert.ok(!ids.includes('gamemode') && !ids.includes('power'), 'both fixes hidden');
  assert.ok(ids.includes('dvr'), 'other fixes stay');
  const o = renderFixes(s).value;
  assert.ok(!o.includes('Turn on Windows Game Mode'), 'the Fixes screen leaves it out');
  assert.ok(o.includes('Turn off Xbox Game Bar capture'));
}

// --- 2. While a check runs, the score shows the last finished one ----------
{
  const s = initialState();
  s.lastShown = 63;
  s.scan = { phase: 'running', found: [] };
  assert.equal(shownScore(s), 63, 'not 100 from an empty list');
  delete s.lastShown;
  assert.equal(shownScore(s), s.lastScan.score);
}

// --- 3. A fix that changes the feel, not the score, says it has no points ---
{
  const s = initialState();
  const o = renderFixes(s).value;
  const at = o.indexOf('Turn off Enhance pointer precision');
  assert.ok(at > 0);
  assert.ok(o.slice(at, at + 1500).includes('Doesn&#39;t change the score'), 'mouse fix: no points');
}

// --- 4. Preview Undo preset puts back only the preset's rows ----------------
{
  actions.loadDriver('');
  actions.setDriver('nv-power:max');
  actions.setDriver('nv-shader:unlimited');
  update((s) => { s.busy = null; });
  actions.applyPreset('maxfps');
  actions.undoPreset();
  const rows = getState().driver.panel.rows;
  const power = rows.find((r) => r.key === 'nv-power');
  const shader = rows.find((r) => r.key === 'nv-shader');
  assert.equal(power.now, 'normal', 'the preset row is back');
  assert.equal(power.changed, false);
  assert.equal(shader.now, 'unlimited', 'the hand change stays');
  assert.equal(shader.changed, true, 'and keeps its own Put back');
  actions.putBackDriver('nv-shader');
  assert.equal(getState().driver.panel.rows.find((r) => r.key === 'nv-shader').changed, false, 'Put back still works');
}

// --- 5. Preview Game mode follows the app's rules -------------------------
{
  update((s) => { s.gameMode = false; s.busy = 'scan'; });
  actions.toggleGameMode();
  assert.equal(getState().gameMode, false, 'not during a check');
  update((s) => { s.busy = null; s.settings.gameModePowerPlan = false; s.settings.gameModeCalmApps = false; });
  actions.toggleGameMode();
  assert.equal(getState().gameMode, false, 'nothing to switch, so it stays off');
  update((s) => { s.settings.gameModePowerPlan = true; });
  actions.toggleGameMode();
  assert.equal(getState().gameMode, true);
  assert.equal(getState().gameModeCounts.calmed, 0, 'Calm apps off: no apps calmed');
  actions.toggleGameMode();
  update((s) => { s.settings.gameModeCalmApps = true; });
}

console.log('bug hunt nov 26: ok');
