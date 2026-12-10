// Calm Windows: the Background noise card, the noisy startup tag, Game mode's
// calmed and restored counts, and the two new fixes, in the browser preview
// and against a pretend Windows side.
import assert from 'node:assert/strict';

const kept = new Map();
globalThis.localStorage = {
  getItem: (k) => (kept.has(k) ? kept.get(k) : null),
  setItem: (k, v) => kept.set(k, String(v)),
  removeItem: (k) => kept.delete(k),
};
globalThis.window = { setInterval() { return 1; }, clearInterval() {} };

const dist = process.argv[2];
const { initialState: mockState, sampleNoise, sampleFixes, SAMPLE_CALMED } = await import(`${dist}/js/mock.js`);
// Home keeps these under More details, so open it.
const initialState = () => ({ ...mockState(), showHomeMore: true });
const { renderHome } = await import(`${dist}/js/views/home.js`);
const { renderFixes } = await import(`${dist}/js/views/fixes.js`);
const { gameModeNews } = await import(`${dist}/js/format.js`);
const { sampleChanges, sampleRestart } = await import(`${dist}/js/samplePreview.js`);

// --- 1. The card shows what runs, and changes nothing ----------------------
{
  const s = initialState();
  const o = renderHome(s).value;
  assert.ok(o.includes('Background noise'));
  assert.ok(o.includes('23 programs are running besides Windows. Nothing here was changed.'));
  assert.ok(o.includes('1,480 MB RAM, 2.1% CPU'), 'top program with RAM and CPU');
  assert.ok(o.includes('Widgets and Start web search') && o.includes('Cloud sync') && o.includes('Overlays') && o.includes('RGB and device apps'));
  assert.ok(o.includes('Running: Discord'), 'overlay apps are named');
  // Overlays and RGB apps never get a fix button, only "Info only".
  const overlays = o.slice(o.indexOf('>Overlays<'), o.indexOf('>RGB and device apps<'));
  assert.ok(overlays.includes('Info only') && !overlays.includes('See fix'));
  assert.ok(o.includes('data-key="noise-widgets"') && o.includes('data-key="noise-tips"'), 'fixable sources link to Fixes');
  assert.ok(!o.includes('data-key="noise-overlays"') && !o.includes('data-key="noise-rgb"'));
  // Dec 10 (Obsidian layout): the card sits beside Before & After FPS, and its
  // sources list sits under More details, so each part is checked on its own.
  const card = o.slice(o.indexOf('Background noise'), o.indexOf('</section>', o.indexOf('Background noise')));
  const sources = o.slice(o.indexOf('id="noise-sources-title"'), o.indexOf('What we found'));
  assert.ok(card.length > 0 && sources.length > 0, 'the card and its sources show');
  assert.ok(!/fps/i.test(card) && !/fps/i.test(sources), 'no fps claim on the card');
}

// --- 2. Names from Windows are escaped ------------------------------------
{
  const s = initialState();
  s.noise = { count: 1, top: [{ name: '<img src=x onerror=alert(1)>', ramMb: 10, cpu: 0 }], sources: [{ id: 'overlays', apps: ['"><script>x</script>'], fix: null }] };
  const o = renderHome(s).value;
  assert.ok(!o.includes('<img src=x') && !o.includes('<script>x'), 'nothing from Windows runs as HTML');
  assert.ok(o.includes('&lt;img src=x onerror=alert(1)&gt;'));
}

// --- 3. One program, nothing read, a quiet PC, before a check --------------
{
  const s = initialState();
  s.noise = { count: 1, top: [], sources: [] };
  let o = renderHome(s).value;
  assert.ok(o.includes('1 program is running besides Windows.'));
  assert.ok(o.includes('No common background noise found.'));
  s.noise = { count: null, top: [], sources: [] };
  o = renderHome(s).value;
  assert.ok(o.includes("Couldn&#39;t read which programs are running."));
  s.noise = null;
  assert.ok(!renderHome(s).value.includes('Background noise'), 'no card before a check');
  s.noise = sampleNoise();
  s.scan = { phase: 'running', found: [] };
  assert.ok(!renderHome(s).value.includes('Background noise'), 'no old card while checking');
  // Widgets already off, only web views running: info, no fix.
  s.scan = { phase: 'done', found: [] };
  s.noise = { count: 3, top: [], sources: [{ id: 'widgets', apps: ['msedgewebview2'], fix: null }] };
  o = renderHome(s).value;
  assert.ok(o.includes('Other apps use them too') && !o.includes('data-key="noise-widgets"'));
}

// --- 4. The startup fix tags noisy apps, and never picks them for it ------
{
  const s = initialState();
  const f = s.fixes.find((x) => x.id === 'startup');
  f.selected = true;
  const o = renderFixes(s).value;
  assert.ok(o.includes('Runs in the background'));
  const logi = f.apps.find((a) => a.name === 'Logi Options');
  assert.equal(logi.noisy, false);
  assert.ok(f.apps.filter((a) => a.noisy).every((a) => a.usuallySafe), 'picked for being usually safe, not for the tag');
}

// --- 5. The two new fixes, with previews that match preview.rs -------------
{
  const w = sampleFixes.find((f) => f.id === 'widgets');
  const tips = sampleFixes.find((f) => f.id === 'tips');
  assert.ok(w && tips && w.undoable && tips.undoable && !w.needsAdmin && !tips.needsAdmin);
  assert.deepEqual(w.changes.map((c) => c.place.split('\\').pop()), ['TaskbarDa', 'BingSearchEnabled']);
  assert.equal(tips.changes.length, 8);
  assert.ok([...w.changes, ...tips.changes].every((c) => c.place.startsWith('HKCU:\\')), 'your own keys only');
  assert.ok(tips.changes.some((c) => c.now === 'Not set (Windows default)'), 'a missing value shows as not set');
  assert.equal(sampleRestart('widgets'), 'Sign out and back in');
  assert.equal(sampleRestart('tips'), undefined);
  assert.deepEqual(sampleChanges({ id: 'tips' }).length, 8);
  for (const f of [w, tips]) assert.ok(!/fps/i.test(`${f.title} ${f.why}`), 'no fps claim');
  const o = renderFixes(initialState()).value;
  assert.ok(o.includes('Turn off Widgets and web results in Start search') && o.includes('Turn off Windows tips, suggestions and ads'));
}

// --- 6. Game mode's counts for the screen reader --------------------------
{
  assert.equal(gameModeNews(null), '');
  assert.equal(gameModeNews({ calmed: 0, restored: 0 }), '');
  assert.equal(gameModeNews({ calmed: 14, restored: 0 }), '14 background apps calmed.');
  assert.equal(gameModeNews({ calmed: 1, restored: 0 }), '1 background app calmed.');
  assert.equal(gameModeNews({ calmed: 0, restored: 14 }), '14 background apps are back to normal.');
  assert.equal(gameModeNews({ calmed: 0, restored: 1 }), '1 background app is back to normal.');
}

// --- 7. The browser preview's Game mode says the same as the app ---------
{
  const { actions } = await import(`${dist}/js/actions.js`);
  const { getState } = await import(`${dist}/js/store.js`);
  assert.equal(getState().real, false);
  actions.toggleGameMode('');
  assert.equal(getState().gameMode, true);
  assert.deepEqual(getState().gameModeCounts, { calmed: SAMPLE_CALMED, restored: 0 });
  assert.ok(renderHome(getState()).value.includes('4 background apps run in efficiency mode (sample)'));
  actions.toggleGameMode('');
  assert.equal(getState().gameMode, false);
  assert.deepEqual(getState().gameModeCounts, { calmed: 0, restored: SAMPLE_CALMED });
  assert.ok(renderHome(getState()).value.includes('Off. 4 background apps are back to normal (sample).'));
  assert.equal(gameModeNews(getState().gameModeCounts), '4 background apps are back to normal.');
}

console.log('calm windows: ok');
