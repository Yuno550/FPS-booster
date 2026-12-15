// Phase C in the browser preview: Drift Guard ("My known-good setup", the
// Drift Banner and Restore my setup) and the zero-overhead Gaming Mode helpers.
import assert from 'node:assert/strict';

const kept = new Map();
globalThis.localStorage = {
  getItem: (k) => (kept.has(k) ? kept.get(k) : null),
  setItem: (k, v) => kept.set(k, String(v)),
  removeItem: (k) => kept.delete(k),
};
globalThis.window = { setInterval() { return 1; }, clearInterval() {} };

const dist = process.argv[2];
const { initialState: mockState, sampleDrift } = await import(`${dist}/js/mock.js`);
// Home keeps these under More details, so open it.
const initialState = () => ({ ...mockState(), showHomeMore: true });
const { renderHome } = await import(`${dist}/js/views/home.js`);
const { restorableFixes, savedDate } = await import(`${dist}/js/format.js`);
const { isQuiet, ownText, OWN_EVERY } = await import(`${dist}/js/quiet.js`);
const { actions } = await import(`${dist}/js/actions.js`);
const { getState, update } = await import(`${dist}/js/store.js`);

const SAVED = Date.UTC(2026, 10, 20, 12) / 1000;

// --- 1. The panel: only after a check, with Save, then Save again and Forget
{
  const s = initialState();
  let o = renderHome(s).value;
  assert.ok(o.includes('My saved good setup'));
  assert.ok(o.includes('data-action="saveKnownGood"') && o.includes('Save as my good setup'));
  assert.ok(o.includes('Saving and comparing only read Windows.'));
  assert.ok(!o.includes('data-action="forgetKnownGood"'));
  s.scan = { phase: 'running', found: [] };
  assert.ok(!renderHome(s).value.includes('My saved good setup'), 'not halfway through a check');

  const d = initialState();
  d.knownGood = { savedAt: SAVED, score: 91, checks: 24 };
  o = renderHome(d).value;
  assert.ok(o.includes(`Saved ${savedDate(SAVED)}, with a score of 91. Nothing has changed since.`));
  assert.ok(o.includes('Save this check instead') && o.includes('data-action="forgetKnownGood"'));
  assert.equal(savedDate(SAVED), 'Nov 20');
}

// --- 2. The Drift Banner: what changed, escaped, and the way back ----------
{
  const s = initialState();
  s.knownGood = { savedAt: SAVED, score: 91, checks: 24 };
  s.drift = sampleDrift(SAVED);
  let o = renderHome(s).value;
  assert.ok(o.includes('3 things changed since your good setup from Nov 20'));
  assert.ok(o.includes('<strong>Game Mode:</strong> was On, now Off (after a Windows update)'));
  assert.ok(o.includes('TweakHawk doesn&#39;t change 1 of these itself.'), 'the driver row is explain-only');
  assert.ok(o.includes('role="region" aria-labelledby="drift-title"'));
  assert.ok(o.includes('data-action="toggleDriftRestore"') && o.includes('Restore my setup'));
  assert.ok(o.includes('Some things changed since: see the top of this screen.'));
  assert.ok(o.indexOf('drift-title') < o.indexOf('found-title'), 'the banner comes before the checks');

  s.drift = { ...s.drift, items: [{ area: '<img src=x onerror=alert(1)>', was: '<b>', now: '"x"' }] };
  o = renderHome(s).value;
  assert.ok(!o.includes('<img src=x') && o.includes('&lt;img src=x onerror=alert(1)&gt;'));
  assert.ok(o.includes('1 thing changed since'));

  // Only fixes TweakHawk makes and can undo are restored.
  s.drift = { ...sampleDrift(SAVED), fixes: ['gamemode', 'startup', 'temp', 'driver', 'not-offered'] };
  assert.deepEqual(restorableFixes(s).map((f) => f.id), ['gamemode']);

  // Nothing TweakHawk can put back: the banner shows, with no button.
  s.drift = { savedAt: SAVED, items: [{ area: 'GPU driver', was: 'A', now: 'B' }], fixes: [], explainOnly: 1 };
  o = renderHome(s).value;
  assert.ok(o.includes('1 thing changed since') && !o.includes('Restore my setup'));

  // No banner before a check has finished.
  s.drift = sampleDrift(SAVED);
  s.scan = { phase: 'running', found: [] };
  assert.ok(!renderHome(s).value.includes('drift-title'));
}

// --- 3. Restore my setup shows what it will change first --------------------
{
  update((s) => {
    Object.assign(s, initialState());
    s.knownGood = { savedAt: SAVED, score: 91, checks: 24 };
    s.drift = sampleDrift(SAVED);
    s.fixes.find((f) => f.id === 'gamemode').changes = [{ setting: 'Game Mode', place: 'HKCU:\\Software\\Microsoft\\GameBar\\AutoGameModeEnabled', now: '0', new: '1' }];
  });
  actions.restoreSetup('');
  assert.equal(getState().notice, null, 'nothing runs before the preview is open');
  actions.toggleDriftRestore('');
  assert.equal(getState().driftOpen, true);
  let o = renderHome(getState()).value;
  assert.ok(o.includes('This is what Restore will change. Nothing has changed yet.'));
  assert.ok(o.includes('Turn on Windows Game Mode') && o.includes('Turn off Xbox Game Bar capture'));
  assert.ok(o.includes('AutoGameModeEnabled'), "the fix's own What will this change? list");
  assert.ok(o.includes('Each change saves the old value first, is read back from Windows, and Undo puts it back.'));
  assert.ok(o.includes('data-action="askApply" data-arg="restore"') && o.includes('Restore now'));
  assert.ok(!o.includes('data-key="drift-open"'), 'the open button gives way to the preview');

  update((s) => { s.busy = 'apply'; });
  assert.ok(/data-key="drift-restore-now" aria-disabled="true"/.test(renderHome(getState()).value));
  actions.restoreSetup('');
  assert.equal(getState().notice, null, 'not while something else runs');
  update((s) => { s.busy = null; });

  actions.restoreSetup('');
  const n = getState().notice;
  assert.equal(n.title, 'Preview: nothing was changed');
  assert.equal(n.lines[0], 'In the app, this would put back: Turn on Windows Game Mode, Turn off Xbox Game Bar capture.');
  assert.equal(getState().drift, null);
  assert.equal(getState().driftOpen, false);
}

// --- 4. Save and Forget in the preview -------------------------------------
{
  update((s) => { Object.assign(s, initialState()); });
  actions.saveKnownGood('');
  let s = getState();
  assert.ok(s.knownGood && s.knownGood.checks === s.scan.found.length && s.knownGood.score === s.lastScan.score);
  assert.equal(s.notice.title, 'Saved as your good setup');
  assert.ok(s.notice.lines[0].startsWith('Preview: nothing was saved on a PC.'));
  assert.equal(kept.size, 0, 'the preview writes nothing');
  actions.forgetKnownGood('');
  s = getState();
  assert.equal(s.knownGood, null);
  assert.equal(s.notice.title, 'Your good setup was removed');
  update((st) => { st.scan = { phase: 'running', found: [] }; st.notice = null; });
  actions.saveKnownGood('');
  assert.equal(getState().knownGood, null, 'only from a finished check');
}

// --- 5. Zero-overhead Gaming Mode ------------------------------------------
{
  const s = initialState();
  assert.equal(isQuiet(s, false), false);
  assert.equal(isQuiet(s, true), true, 'hidden or minimised');
  s.activeProfile = 'cs2.exe';
  assert.equal(isQuiet(s, false), true, 'a profiled game is running');
  assert.equal(ownText(null), '–');
  assert.equal(ownText({ ramMb: 148.4, cpu: 0.25, processes: 5 }), '148 MB · 0.3%');
  assert.equal(ownText({ ramMb: 150, cpu: null, processes: 1 }), '150 MB');
  assert.ok(OWN_EVERY >= 5, 'own usage is read every few seconds, not every second');
}

console.log('phase C screens: ok');
