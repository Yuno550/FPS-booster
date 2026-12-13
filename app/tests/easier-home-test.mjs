// Nov 27: the easier Home (one big Fix button, Check / Fix / Test steps,
// plain problem names with Big / Some / Small tags, More details, Undo
// everything in the top bar, USB ports inside Settings) and the brighter
// Before & After FPS card.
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
const { renderHome, impactLevel, beforeAfterRuns, linePoints } = await import(`${dist}/js/views/home.js`);
const { renderSettings } = await import(`${dist}/js/views/settings.js`);
const { renderPorts } = await import(`${dist}/js/views/ports.js`);
const { smoothLine } = await import(`${dist}/js/components/charts.js`);
const { presetName, defaultPair } = await import(`${dist}/js/compare.js`);
const { getState, update } = await import(`${dist}/js/store.js`);
const { actions } = await import(`${dist}/js/actions.js`);

// --- 1. One big button: Review N safe fixes, or Test a game when nothing is left
{
  const s = initialState();
  const o = renderHome(s).value;
  const big = o.match(/<button class="btn btn-primary btn-big" data-action="go" data-arg="(\w+)" data-key="home-fixes">([^<]*)</);
  assert.ok(big, 'the big button is on Home after a check');
  assert.equal(big[1], 'fixes', 'it opens the Fixes screen, where Apply still asks first');
  assert.match(big[2], /^Review \d+ safe fix(es)?$/);
  assert.equal((o.match(/btn-primary/g) ?? []).length, 1, 'one main button on the screen');

  s.fixes = [];
  const none = renderHome(s).value;
  assert.ok(none.includes('data-key="home-test"') && !none.includes('data-key="home-fixes"'), 'nothing to fix: the button is Test a game');
  // Hunt Nov 27 (M3): no safe fix left isn't "set up well" while problems remain.
  const left = s.scan.found.filter((c) => c.status === 'bad' || c.status === 'warn').length;
  assert.ok(left > 1, 'the sample has problems the safe fixes do not cover');
  assert.ok(!none.includes('Your PC is set up well for games'), 'not "set up well" with problems left');
  assert.ok(none.includes('The safe fixes are done') && none.includes(`${left} problems are left`), 'says the safe part is done and how many are left');
  const one = { ...s, scan: { ...s.scan, found: s.scan.found.filter((c, i, all) => !(c.status === 'bad' || c.status === 'warn') || i === all.findIndex((x) => x.status === 'bad' || x.status === 'warn')) } };
  assert.ok(renderHome(one).value.includes('1 problem is left'), 'one left, said as one');
  const clean = { ...s, scan: { ...s.scan, found: s.scan.found.map((c) => (c.status === 'bad' || c.status === 'warn' ? { ...c, status: 'good' } : c)) } };
  const good = renderHome(clean).value;
  assert.ok(good.includes('Your PC is set up well for games') && good.includes('Nothing safe is left to fix'), 'only with no problem left is it "set up well"');
  const hidden = { ...s, settings: { ...s.settings, ignoredChecks: s.scan.found.filter((c) => c.status === 'bad' || c.status === 'warn').map((c) => c.area) } };
  assert.ok(renderHome(hidden).value.includes('Your PC is set up well for games'), 'problems you chose to ignore don\'t count');

  s.scan = { phase: 'idle', found: [] };
  const idle = renderHome(s).value;
  assert.ok(idle.includes('data-action="startScan"') && idle.includes('btn-big'), 'before a check the big button checks');
}

// --- 2. Steps: Check, Fix, Test a game, with done and next said aloud ------
{
  const s = initialState();
  const o = renderHome(s).value;
  const steps = [...o.matchAll(/<li class="step ([^"]*)">/g)].map((m) => m[1].trim());
  assert.equal(steps.length, 3);
  // A saved test from before the fixes doesn't make step 3 done while fix is next.
  assert.deepEqual(steps, ['is-done', 'is-next', ''], 'checked, fix is next, test pending');
  assert.match(o, /data-key="home-step-fix">Review \d+ fixes?</, 'step 2 has a Review N fixes button');
  const fixedState = initialState();
  fixedState.fixes = [];
  if (fixedState.fpsRuns.length) {
    const done = [...renderHome(fixedState).value.matchAll(/<li class="step ([^"]*)">/g)].map((m) => m[1].trim());
    assert.deepEqual(done, ['is-done', 'is-done', 'is-done'], 'after the fixes, a saved test counts');
  }
  assert.ok(o.includes('<span class="sr-only">, Done</span>') && o.includes('<span class="sr-only">, Next</span>'), 'screen readers hear done and next');
  s.scan = { phase: 'idle', found: [] };
  const idle = [...renderHome(s).value.matchAll(/<li class="step ([^"]*)">/g)].map((m) => m[1].trim());
  assert.equal(idle[0], 'is-next', 'before a check, Check is next');
}

// --- 3. Problems in plain words, with Big / Some / Small -------------------
{
  assert.equal(impactLevel(15), 'big');
  assert.equal(impactLevel(8), 'big');
  assert.equal(impactLevel(7), 'some');
  assert.equal(impactLevel(4), 'some');
  assert.equal(impactLevel(3), 'small');
  assert.equal(impactLevel(0), 'small');
  const s = initialState();
  const o = renderHome(s).value;
  const power = s.scan.found.find((c) => c.area === 'Power plan');
  assert.ok(power && (power.status === 'warn' || power.status === 'bad'));
  const i = o.indexOf('data-arg="Power plan"');
  const row = o.slice(o.lastIndexOf('<li', i), i);
  assert.ok(!row.includes('<p class="row-title">Power plan</p>'), 'a plain title, not the setting name');
  assert.ok(row.includes(`impact-${impactLevel(power.penalty)}`), 'tagged by how much it matters');
  assert.ok(o.includes("What&#39;s slowing you down"));
  // A check with no plain title keeps its own name.
  s.scan.found.push({ area: 'Brand new check', status: 'warn', detail: 'd', penalty: 2 });
  s.showAllProblems = true;
  assert.ok(renderHome(s).value.includes('<p class="row-title">Brand new check</p>'));
}

// --- 3b. Only the 5 biggest problems until asked ---------------------------
{
  update((x) => { Object.assign(x, initialState()); });
  const all = getState().scan.found.filter((c) => c.status === 'bad' || c.status === 'warn').length;
  assert.ok(all > 5, 'the sample has more than 5 problems');
  let o = renderHome(getState()).value;
  assert.equal((o.match(/class="tag impact /g) ?? []).length, 5);
  assert.ok(o.includes(`>Show ${all - 5} more<`) && o.includes('data-key="home-problems" aria-expanded="false"'));
  const tags = [...o.matchAll(/impact-(big|some|small)/g)].map((m) => m[1]);
  assert.equal(tags[0], 'big', 'the biggest first');
  actions.toggleAllProblems();
  o = renderHome(getState()).value;
  assert.equal((o.match(/class="tag impact /g) ?? []).length, all);
  assert.ok(o.includes('>Show fewer<'));
  actions.toggleAllProblems();
}

// --- 4. More details: folded by default, and the extras move there ---------
{
  const s = initialState();
  let o = renderHome(s).value;
  assert.ok(o.includes('data-key="home-details" aria-expanded="false"'));
  // Dec 10 (Obsidian layout): the live numbers sit in the hero and the
  // Background noise card on the right, always in view. Its longer list
  // (what can wake up, overlays, preinstalled apps) stays under More details.
  for (const shown of ['Background noise', 'data-live="cpu"', 'data-key="home-noise-more"']) assert.ok(o.includes(shown), `${shown} in view`);
  for (const hidden of ['My saved good setup', 'What can wake up in the background']) assert.ok(!o.includes(hidden), `${hidden} folded away`);
  assert.equal((o.match(/data-live="cpu"/g) ?? []).length, 1, 'one live CPU number, so the once-a-second update finds it');
  update((x) => { Object.assign(x, initialState()); });
  actions.toggleHomeMore();
  o = renderHome(getState()).value;
  assert.ok(o.includes('aria-expanded="true"') && o.includes('id="more-body"'));
  for (const shown of ['My saved good setup', 'What can wake up in the background']) assert.ok(o.includes(shown), `${shown} under More details`);
  assert.ok(!o.includes('data-key="home-noise-more"'), 'the card link goes once More details is open');
  actions.toggleHomeMore();
  assert.equal(getState().showHomeMore, false);
}

// --- 5. Undo everything in the top bar asks first ----------------------------
{
  update((x) => { Object.assign(x, initialState()); x.real = false; });
  actions.askUndoAll();
  assert.equal(getState().notice.title, 'Put back every change TweakHawk made?');
  assert.equal(getState().notice.undo, undefined, 'the preview offers nothing to run');
  update((x) => { x.real = true; x.notice = null; x.busy = null; });
  actions.askUndoAll();
  const n = getState().notice;
  assert.equal(n.undo.action, 'undoAll', 'the real app runs Undo only from the notice button');
  assert.equal(getState().busy, null, 'asking changes nothing');
  update((x) => { x.notice = null; x.busy = 'apply'; });
  actions.askUndoAll();
  assert.equal(getState().notice, null, 'not while something else runs');
  update((x) => { x.busy = null; x.real = false; });
  const main = readFileSync(resolve('src', 'main.ts'), 'utf8').replace(/\r\n/g, '\n');
  assert.ok(/const NAV: Route\[\] = \['home', 'fixes', 'presets', 'look', 'results', 'ports', 'apps', 'storage', 'status', 'settings'\];/.test(main), 'USB ports has its own tab in the sidebar');
  assert.ok(main.includes('data-action="askUndoAll"'), 'the top bar button asks, it never undoes straight away');
}

// --- 6. USB ports is its own screen, not a Settings link -------------------
{
  const s = initialState();
  assert.ok(!renderSettings(s).value.includes('data-key="area-ports"'), 'Settings no longer hides USB ports');
  assert.ok(!renderPorts(s).value.includes('data-key="ports-back"'), 'no Back to Settings on its own screen');
  assert.ok(renderPorts(s).value.includes('data-key="ports-refresh"'));
  // History and This PC get sidebar tabs that open Settings at that part.
  const main = readFileSync(resolve('src', 'main.ts'), 'utf8').replace(/\r\n/g, '\n');
  assert.ok(main.includes("area: 'history'") && main.includes("area: 'pc'"), 'History and This PC have sidebar tabs');
  assert.ok(main.includes('data-action="openSettingsArea"'));
  actions.openSettingsArea('pc');
  assert.equal(getState().route, 'settings');
  assert.equal(getState().settingsArea, 'pc');
  actions.openSettingsArea('safety');
  assert.equal(getState().settingsArea, 'pc', 'only History and This PC open from the sidebar');
  actions.setSettingsArea('general');
  actions.go('home');
}

// --- 7. Plain names ---------------------------------------------------------
{
  assert.equal(presetName('maxfps'), 'Most fps');
  assert.equal(presetName('quality'), 'Best looks');
  assert.equal(presetName('balanced'), 'Balanced');
}

// --- 8. Before & After FPS --------------------------------------------------
{
  const s = initialState();
  const runs = beforeAfterRuns(s);
  assert.ok(runs.length >= 2 && runs.every((r) => r.game === runs[0].game), 'one game, oldest first');
  const o = renderHome(s).value;
  assert.ok(o.includes('Before &amp; After FPS'));
  assert.ok(o.includes('(sample numbers)'), 'the preview says its numbers are samples');
  assert.ok(o.includes(`<span class="fps-before">${Math.round(runs[0].avgFps)}</span>`));
  assert.ok(o.includes(`<span class="fps-after">${Math.round(runs[runs.length - 1].avgFps)}</span>`));
  assert.ok(o.includes('class="smooth-line"'));
  // The badge is said in words too, not only in green.
  assert.ok(o.includes('<span class="sr-only">More fps than your first test: </span>'));
  // One test of a new game doesn't hide the last real comparison.
  s.fpsRuns.push({ id: 'n', name: 'Baseline', date: '2026-11-22T10:00:00Z', game: 'new.exe', frames: 6000, seconds: 60, avgFps: 99, low1Fps: 60, low01Fps: 40 });
  assert.equal(beforeAfterRuns(s)[0].game, runs[0].game);
  s.fpsRuns = [s.fpsRuns[s.fpsRuns.length - 1]];
  assert.deepEqual(beforeAfterRuns(s).map((r) => r.id), ['n'], 'nothing tested twice: the latest test alone');
  s.fpsRuns = [];
  assert.deepEqual(beforeAfterRuns(s), []);
  // The line: nothing for one point, a smooth path for more, flat ends.
  assert.equal(smoothLine([100], 'x').value, '');
  const two = smoothLine([100, 120], 'y').value;
  // 100 to 120 is 20 of a 30 fps band (a quarter of 120): two thirds up.
  assert.ok(/d="M0\.0,58\.0 C[\d.]+,58\.0 [\d.]+,23\.3 240\.0,23\.3"/.test(two), 'two tests make a soft S, flat at both ends, scaled to the change');
  const big = smoothLine([100, 200], 'w').value;
  assert.ok(big.includes(' 240.0,6.0"'), 'a big jump uses the full height');
  const flat = smoothLine([90, 90, 90], 'z').value;
  assert.ok(flat.includes('M0.0,32.0'), 'equal tests sit in the middle');
  // Hunt Nov 27 (L2): a long history keeps the first test as the line's start.
  const many = Array.from({ length: 20 }, (_, i) => ({ avgFps: 100 + i }));
  const pts = linePoints(many);
  assert.equal(pts.length, 12, 'at most 12 points');
  assert.equal(pts[0], 100, 'starts at the first test, the one the card compares to');
  assert.deepEqual(pts.slice(1), [109, 110, 111, 112, 113, 114, 115, 116, 117, 118, 119], 'then the latest 11');
  assert.deepEqual(linePoints(many.slice(0, 5)), [100, 101, 102, 103, 104], 'a short history is kept whole');
  // Hunt Nov 27 (L3): the percent and its colour come from the measured fps, as on Results.
  const t = initialState();
  const g = (avgFps, date) => ({ id: date, name: date, date, game: 'cs2.exe', frames: 6000, seconds: 60, avgFps, low1Fps: 60, low01Fps: 40 });
  t.fpsRuns = [g(100.4, '2026-11-20T10:00:00Z'), g(103.4, '2026-11-21T10:00:00Z')];
  const near = renderHome(t).value;
  // 100 to 103 rounded is 3% (green); 100.4 to 103.4 measured is 2.99%, about the same.
  assert.ok(near.includes('fps-badge fps-same') && near.includes('+3%'), 'tone from the measured numbers');
}

// --- 9. My games compares the same pair as the card -------------------------
{
  const r = (id, game) => ({ id, name: id, date: '2026-11-20T10:00:00Z', game, frames: 6000, seconds: 60, avgFps: 100, low1Fps: 60, low01Fps: 40 });
  assert.deepEqual(defaultPair([r('a', 'cs2.exe'), r('b', 'cs2.exe'), r('c', 'witcher3.exe')]).map((x) => x.id), ['a', 'b']);
  assert.deepEqual(defaultPair([r('a', 'cs2.exe'), r('b', 'cs2.exe'), r('c', 'cs2.exe')]).map((x) => x.id), ['a', 'c'], 'first and latest');
  assert.deepEqual(defaultPair([r('a', 'cs2.exe'), r('b', 'witcher3.exe')]).map((x) => x.id), ['a', 'b'], 'no game twice: the last two');
  assert.equal(defaultPair([r('a', 'cs2.exe')]), null);
}

console.log('easier home: ok');
