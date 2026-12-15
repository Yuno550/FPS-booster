// Nov 30: fix result chips, "Already set or doesn't apply", and search and
// filters on Fixes. All of it only shows things: nothing changes a setting
// or what's picked.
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
const { renderFixes } = await import(`${dist}/js/views/fixes.js`);
const fr = await import(`${dist}/js/fixResults.js`);
const { FIX_AREAS } = await import(`${dist}/js/format.js`);
const { actions } = await import(`${dist}/js/actions.js`);
const { getState, update, loadFixResults, saveFixResults } = await import(`${dist}/js/store.js`);

const root = resolve('..');
const read = (...p) => readFileSync(resolve(root, ...p), 'utf8').replace(/\r\n/g, '\n');
const page = (s) => renderFixes(s).value.replaceAll('&#39;', "'");
const picks = (s) => s.fixes.map((f) => [f.id, f.selected, (f.apps ?? []).map((a) => a.selected), (f.tasks ?? []).map((x) => x.selected)]);

// --- 1. "Already set or doesn't apply": from the last check, closed at first ---
{
  const s = initialState();
  // Take two fixes out of the offer, as a check would when Windows is set.
  s.fixes = s.fixes.filter((f) => f.id !== 'gamemode' && f.id !== 'mouse');
  s.scan.found = s.scan.found.map((c) => (c.area === 'Game Mode' ? { ...c, status: 'good', detail: 'On' } : c));
  const rows = fr.notOffered(s);
  const gm = rows.find((r) => r.id === 'gamemode');
  assert.deepEqual(gm, { id: 'gamemode', area: 'Game Mode', kind: 'set', reason: 'On' });
  assert.equal(rows.find((r) => r.id === 'mouse')?.kind, 'notHere', 'an info row only explains');
  assert.ok(rows.every((r) => !s.fixes.some((f) => f.id === r.id)), 'offered fixes are never listed');
  assert.ok(rows.every((r) => !['temp', 'shader-cache', 'crash-dumps', 'recycle-bin'].includes(r.id)), 'nothing to clean is not news');
  for (const id of fr.LISTED_FIXES) assert.ok(FIX_AREAS[id], `${id} has its check`);

  // Closed: the heading and the button, no rows.
  let out = page(s);
  assert.ok(out.includes(`Already set or doesn't apply (${rows.length})`));
  assert.ok(out.includes('aria-expanded="false"') && out.includes('data-action="toggleNotOffered"'));
  assert.ok(!out.includes('id="not-list"'));
  s.notOfferedOpen = true;
  out = page(s);
  assert.ok(out.includes('id="not-list"') && out.includes('Already set') && out.includes("Doesn't apply to this PC"));

  // An ignored check hides its row, like its fix.
  s.settings.ignoredChecks = ['Game Mode'];
  assert.ok(!fr.notOffered(s).some((r) => r.id === 'gamemode'));
  s.settings.ignoredChecks = [];

  // Kinds by the row's result; no row at all.
  const kind = (status) => {
    const x = initialState();
    x.fixes = x.fixes.filter((f) => f.id !== 'power');
    x.scan.found = x.scan.found.map((c) => (c.area === 'Power plan' ? { ...c, status } : c));
    return fr.notOffered(x).find((r) => r.id === 'power').kind;
  };
  assert.equal(kind('good'), 'set');
  assert.equal(kind('unknown'), 'unknown');
  assert.equal(kind('warn'), 'yours');
  const none = initialState();
  none.fixes = none.fixes.filter((f) => f.id !== 'power');
  none.scan.found = none.scan.found.filter((c) => c.area !== 'Power plan');
  assert.deepEqual(fr.notOffered(none).find((r) => r.id === 'power'), { id: 'power', area: 'Power plan', kind: 'notHere', reason: '' });

  // Nothing before a check has finished.
  s.scan = { phase: 'running', found: [] };
  assert.deepEqual(fr.notOffered(s), []);
}

// --- 2. Chips from each fix's last Apply -----------------------------------
{
  const s = initialState();
  const at = Date.UTC(2026, 10, 28, 15);
  const dvr = s.fixes.find((f) => f.id === 'dvr');
  assert.equal(fr.resultChip(dvr, s.fixResults.dvr, false).text, 'Applied Nov 28, changed back since', 'the sample chip');
  assert.equal(fr.resultChip(dvr, s.fixResults.dvr, false).tone, 'attention');
  assert.ok(page(s).includes('tag-attention">Applied Nov 28, changed back since</span>'));
  const hags = { id: 'hags' };
  assert.equal(fr.resultChip(hags, { result: 'applied', at }, false).text, 'Applied Nov 28', 'needs a restart, so not "changed back"');
  assert.equal(fr.resultChip({ id: 'temp' }, { result: 'applied', at }, true).text, 'Last cleaned Nov 28');
  assert.deepEqual(fr.resultChip(dvr, { result: 'failed', at }, false), { text: "Didn't work Nov 28", tone: 'bad' });
  // While the check after Apply runs, the list on screen is from before:
  // that check can't say the fix was changed back yet.
  assert.equal(fr.resultChip(dvr, { result: 'applied', at }, false, at - 1000).text, 'Applied Nov 28');
  assert.equal(fr.resultChip(dvr, { result: 'applied', at }, false, at + 1000).text, 'Applied Nov 28, changed back since');
  assert.equal(fr.resultChip(dvr, { result: 'unchanged', at }, false), null);
  assert.equal(fr.resultChip(dvr, undefined, false), null);

  // The same "settles at once" list as Apply's "still needed" line.
  const actionsSrc = read('app', 'src', 'actions.ts');
  assert.ok(actionsSrc.includes('.filter((f) => SETTLES_AT_ONCE.has(f.id)'), 'one list, not two');

  // A fix applied earlier that this check doesn't offer says so in the list.
  s.fixes = s.fixes.filter((f) => f.id !== 'gamemode');
  s.scan.found = s.scan.found.map((c) => (c.area === 'Game Mode' ? { ...c, status: 'good', detail: 'On' } : c));
  s.fixResults.gamemode = { result: 'applied', at };
  s.notOfferedOpen = true;
  assert.ok(page(s).includes('Applied by TweakHawk Nov 28'));

  // recordResults: by id, newest wins.
  const into = {};
  fr.recordResults(into, { applied: ['dvr'], unchanged: ['vfx'], failed: ['power'] }, at);
  assert.deepEqual(into, { dvr: { result: 'applied', at }, vfx: { result: 'unchanged', at }, power: { result: 'failed', at } });
  fr.recordResults(into, { applied: ['power'] }, at + 1);
  assert.equal(into.power.result, 'applied');
  fr.recordResults(into, {}, at);
  assert.equal(Object.keys(into).length, 3, 'an older backend without ids changes nothing');
}

// --- 3. Saved on this PC, read back carefully, never for the sample --------
{
  saveFixResults();
  assert.equal(kept.get('frameforge.fixResults'), undefined, 'the sample is never saved');
  kept.set('frameforge.fixResults', JSON.stringify({
    dvr: { result: 'applied', at: 1 }, 'Bad Id': { result: 'applied', at: 1 }, power: { result: 'deleted', at: 1 },
    vfx: { result: 'failed', at: 'soon' }, mouse: { result: 'failed', at: -5 }, tips: null, __proto__x: 1,
  }));
  assert.deepEqual(loadFixResults(), { dvr: { result: 'applied', at: 1 } }, 'only well-formed entries');
  kept.set('frameforge.fixResults', '[1,2]');
  assert.deepEqual(loadFixResults(), {});
  kept.set('frameforge.fixResults', '{oops');
  assert.deepEqual(loadFixResults(), {});
}

// --- 4. Search and filters: fewer rows, never other picks -----------------
{
  const s = initialState();
  const before = picks(s);
  assert.ok(fr.fixShows(s.fixes[0], '', 'all'));
  s.fixQuery = 'discord';
  let out = page(s);
  assert.ok(out.includes('Choose startup apps to disable'), 'found through an app name');
  assert.ok(out.includes('Found in its list: Discord'));
  const mainCol = (o) => o.slice(0, o.indexOf('split-side'));
  assert.ok(!mainCol(out).includes('Turn on Windows Game Mode'), 'other rows hidden');
  // Nov 30: the launcher web caches row names Discord too.
  assert.match(out, /Showing 2 of \d+ fixes/);
  assert.ok(out.includes('role="status" aria-live="polite"'), 'a screen reader hears the count');
  // Picked fixes the search hides still apply, and the plan card says so.
  assert.match(out, /\d+ picked fixes are hidden by the search or filter\. Apply still runs them\./);
  const plan = out.slice(out.indexOf('plan-list'));
  assert.ok(plan.includes('Turn on Windows Game Mode'), 'the plan card lists every picked fix');
  assert.deepEqual(picks(s), before, 'searching changes nothing picked');

  s.fixQuery = 'GoogleUpdate';
  assert.ok(page(s).includes('Found in its list: GoogleUpdateTaskMachineUA'), 'tasks too');

  s.fixQuery = 'zzzz nothing';
  out = page(s);
  assert.ok(out.includes('No fixes match.') && out.includes('data-action="clearFixSearch"'));

  s.fixQuery = '';
  for (const [filter, ok] of [['picked', (f) => f.selected && !f.infoOnly], ['safe', (f) => f.risk === 'safe' && !f.infoOnly], ['restart', (f) => !!f.restart]]) {
    s.fixFilter = filter;
    for (const f of s.fixes) assert.equal(fr.fixShows(f, '', filter), ok(f), `${filter}: ${f.id}`);
    assert.ok(page(s).includes(`aria-pressed="true"\n            data-action="setFixFilter" data-arg="${filter}"`), `${filter} pill pressed`);
  }
  assert.deepEqual(picks(s), before, 'filters change nothing picked');

  // The list shows only under All, and a search opens it.
  const n = { id: 'gamemode', area: 'Game Mode', kind: 'set', reason: 'On' };
  assert.ok(fr.notOfferedShows(n, '', 'all'));
  assert.ok(!fr.notOfferedShows(n, '', 'picked'));
  assert.ok(fr.notOfferedShows(n, 'game', 'all') && !fr.notOfferedShows(n, 'mouse', 'all'));
}

// --- 5. The buttons -------------------------------------------------------
{
  actions.setFixFilter('safe');
  assert.equal(getState().fixFilter, 'safe');
  actions.setFixFilter('everything');
  assert.equal(getState().fixFilter, 'safe', 'an unknown pill is ignored');
  update((s) => { s.fixQuery = 'game'; });
  actions.clearFixSearch('');
  assert.equal(getState().fixQuery, '');
  assert.equal(getState().fixFilter, 'all');
  const was = getState().notOfferedOpen;
  actions.toggleNotOffered('');
  assert.equal(getState().notOfferedOpen, !was);
  const main = read('app', 'src', 'main.ts');
  assert.ok(main.includes("if (key === 'fixQuery') update((st) => { st.fixQuery = box.value.slice(0, 60); });"));
  assert.ok(main.includes('s.fixResults = loadFixResults();'), 'the real app reads its chips back');
}

// --- 6. The Windows side reports each fix by id, from its own read-back ----
{
  const model = read('app', 'src-tauri', 'core', 'src', 'model.rs');
  for (const f of ['applied_ids', 'unchanged_ids', 'failed_ids']) assert.ok(model.includes(`pub ${f}: Vec<String>,`), f);
  const fixes = read('app', 'src-tauri', 'src', 'platform', 'windows', 'fixes.rs');
  assert.ok(fixes.includes('report.unchanged_ids.push(id.to_string());'));
  assert.ok(fixes.includes('report.applied_ids.push(id.to_string());'));
  assert.ok(fixes.includes('report.failed_ids.push(id.to_string());'));
  const types = read('app', 'src', 'types.ts');
  for (const f of ['appliedIds?: string[];', 'unchangedIds?: string[];', 'failedIds?: string[];']) assert.ok(types.includes(f), f);
  // Only showing: the new module calls no backend and changes no setting.
  const mod = read('app', 'src', 'fixResults.ts');
  assert.ok(!/backend|invoke\(|localStorage/.test(mod));
}

console.log('result-chips-search-test: ok');
