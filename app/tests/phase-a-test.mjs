// Phase A, scan accuracy, in the browser preview: the "Couldn't verify" badge,
// the "How we checked" line, Ignore and Stop ignoring, the score without
// ignored checks, and Copy my report.
import assert from 'node:assert/strict';

const kept = new Map();
globalThis.localStorage = {
  getItem: (k) => (kept.has(k) ? kept.get(k) : null),
  setItem: (k, v) => kept.set(k, String(v)),
  removeItem: (k) => kept.delete(k),
};
globalThis.window = { setInterval() { return 1; }, clearInterval() {} };

const dist = process.argv[2];
const { initialState, scoreFrom, withSources } = await import(`${dist}/js/mock.js`);
const { renderHome } = await import(`${dist}/js/views/home.js`);
const { shownScore, isIgnored, statusText } = await import(`${dist}/js/format.js`);
const { buildReport } = await import(`${dist}/js/report.js`);

// --- 1. Couldn't verify is neutral: its own badge, no points, not a problem --
{
  const s = initialState();
  const vrr = s.scan.found.find((c) => c.area === 'Variable refresh');
  assert.equal(vrr.status, 'unknown');
  assert.equal(vrr.penalty, 0);
  assert.equal(vrr.state.kind, 'unknown');
  assert.equal(statusText('unknown'), "Couldn't verify");
  s.showAllProblems = true;
  const o = renderHome(s).value;
  assert.ok(o.includes('status status-unknown'), 'the neutral badge');
  assert.ok(o.includes('Couldn&#39;t verify'), 'shown without "Show checks that passed"');
  const problems = s.scan.found.filter((c) => c.status === 'bad' || c.status === 'warn').length;
  assert.equal((o.match(/class="tag impact /g) ?? []).length, problems, 'a Big, Some or Small tag on problems only');
  assert.ok(!o.slice(o.indexOf('Variable refresh'), o.indexOf('Variable refresh') + 600).includes('See fix'), 'no fix offered');
}

// --- 2. Every sample row says how it was checked, and the note is escaped ---
{
  const s = initialState();
  assert.ok(s.scan.found.every((c) => c.source), 'every sample check has a source note');
  s.showAllChecks = true;
  s.showHomeMore = true;
  s.scan.found[1] = { ...s.scan.found[1], source: '<img src=x onerror=alert(1)>' };
  const o = renderHome(s).value;
  assert.ok(o.includes('How we checked: Read live from Windows&#39; mouse settings'));
  assert.ok(!o.includes('<img src=x') && o.includes('&lt;img src=x onerror=alert(1)&gt;'), 'notes never run as HTML');
  // withSources keeps a note the Windows side already gave.
  assert.equal(withSources([{ area: 'Mouse', status: 'info', detail: '', penalty: 0, source: 'given' }])[0].source, 'given');
}

// --- 3. Ignore: its own list, no points, and Stop ignoring puts it back -----
{
  const s = initialState();
  const before = shownScore(s);
  assert.equal(before, scoreFrom(s.scan.found));
  let o = renderHome(s).value;
  assert.ok(o.includes('data-action="toggleIgnoreCheck" data-arg="Game Mode"'));
  assert.ok(o.includes('aria-label="Ignore the Game Mode check"'));
  assert.ok(!o.includes('Ignored ('), 'no ignored list yet');

  s.settings.ignoredChecks = ['Game Mode'];
  s.showHomeMore = true; // the ignored list sits under More details
  assert.ok(isIgnored(s, s.scan.found.find((c) => c.area === 'Game Mode')));
  assert.equal(shownScore(s), before + 10, 'Game Mode stops costing its 10 points');
  o = renderHome(s).value;
  assert.ok(o.includes('Ignored (1)') && o.includes('The choice is saved on this PC only.'));
  const ignoredList = o.slice(o.indexOf('Ignored (1)'));
  assert.ok(ignoredList.includes('Game Mode') && ignoredList.includes('Stop ignoring'));
  assert.ok(o.includes('aria-label="Stop ignoring the Game Mode check"'));
  const main = o.slice(o.indexOf('What we found'), o.indexOf('Ignored (1)'));
  assert.ok(!main.includes('>Game Mode<'), 'not in the main list any more');

  // The score never goes past 100.
  s.settings.ignoredChecks = s.scan.found.map((c) => c.area);
  assert.equal(shownScore(s), 100);

  // A good check gets no Ignore button.
  s.settings.ignoredChecks = [];
  s.showAllChecks = true;
  o = renderHome(s).value;
  assert.ok(!o.includes('data-arg="RAM size"'), 'passed checks have nothing to ignore');
}

// --- 4. Copy my report: state, source and ignored, never the PC name -------
{
  const s = initialState();
  s.pc.name = 'IFTI-RIG';
  s.scan.found.push({ area: 'GPU driver', status: 'info', detail: 'Driver from IFTI-RIG', penalty: 0, source: 'Read on IFTI-RIG' });
  s.settings.ignoredChecks = ['Game Mode'];
  s.showHomeMore = true; // the ignored list sits under More details
  const r = buildReport(s);
  assert.ok(r.includes("- Variable refresh: Couldn't verify. Couldn't verify: not set, so Windows uses its own default [state: not verified; checked: Not set]"));
  assert.ok(r.includes('- Game Mode: Problem. Off (-10) [state: off; checked: Read from Windows\' settings; ignored]'));
  assert.ok(r.includes(`(${shownScore(s)} without ignored checks)`));
  assert.ok(!r.includes('IFTI-RIG') && r.includes('Read on [PC name]'), 'the PC name stays out');
}

// The scan clamps its score at 0, so ignoring one check on a PC that lost
// more than 100 points still shows 0 until the rest add up to less than 100.
{
  const s = initialState();
  s.scan = { phase: 'done', found: [
    { area: 'A', status: 'bad', detail: '', penalty: 60 },
    { area: 'B', status: 'bad', detail: '', penalty: 50 },
    { area: 'C', status: 'warn', detail: '', penalty: 10 },
  ] };
  s.lastScan = { ...s.lastScan, score: 0 };
  s.settings.ignoredChecks = [];
  assert.equal(shownScore(s), 0);
  s.settings.ignoredChecks = ['C'];
  assert.equal(shownScore(s), 0, '110 points still count');
  s.settings.ignoredChecks = ['C', 'B'];
  assert.equal(shownScore(s), 40);
}

console.log('phase A screens: ok');
