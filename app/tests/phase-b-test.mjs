// Phase B in the browser preview: Stutter Autopsy and "What to try next" on
// each test, Keep or Revert in "Compare two tests", and the saved-test loader.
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
const { renderResults } = await import(`${dist}/js/views/results.js`);
const { proofFor, FEW_FRAMES } = await import(`${dist}/js/compare.js`);
const { actions } = await import(`${dist}/js/actions.js`);
const { getState, update, loadFpsRuns } = await import(`${dist}/js/store.js`);

const run = (over) => ({
  id: 'x', name: 'Test', date: '2026-11-24T10:00:00Z', game: 'cs2.exe', frames: 6000, seconds: 60,
  avgFps: 100, low1Fps: 60, low01Fps: 40, stutterSpikes: 30,
  tags: { preset: null, driver: '1.0', fixes: [] },
  ...over,
});

// --- 1. Stutter Autopsy and advice show on the sample tests, escaped -------
{
  const s = initialState();
  let o = renderResults(s).value;
  assert.ok(o.includes('Stutter autopsy'));
  assert.ok(o.includes('21 of 38 hitches lined up with something else going on'));
  assert.ok(o.includes('<strong>OneDrive was busy.</strong>'));
  assert.ok(o.includes('don&#39;t need it'), 'apostrophes are escaped');
  assert.ok(o.includes('21 hitches, and nothing odd was going on near them.'));
  assert.ok(o.includes('it doesn&#39;t prove the cause'), 'it never claims a cause');
  assert.ok(o.includes('What to try next') && o.includes('a second matching stick'));
  assert.ok(o.includes('turn on DLSS, FSR or XeSS'));

  s.fpsRuns[0] = {
    ...s.fpsRuns[0],
    advice: ['<script>alert(1)</script>'],
    autopsy: { hitches: 2, linedUp: 1, samples: 10, findings: [{ kind: 'cpu', title: '<b>x</b>', detail: '<img src=x onerror=alert(1)>', hitches: 1 }] },
  };
  o = renderResults(s).value;
  assert.ok(!o.includes('<script>alert') && o.includes('&lt;script&gt;alert(1)&lt;/script&gt;'));
  assert.ok(!o.includes('<img src=x') && o.includes('&lt;b&gt;x&lt;/b&gt;'));

  // No hitches at all, and a single hitch, read as plain sentences.
  s.fpsRuns[0].autopsy = { hitches: 0, linedUp: 0, samples: 60, findings: [] };
  assert.ok(renderResults(s).value.includes('No hitches: no frame took more than twice the usual time.'));
  s.fpsRuns[0].autopsy = { hitches: 1, linedUp: 0, samples: 60, findings: [] };
  assert.ok(renderResults(s).value.includes('1 hitch, and nothing odd was going on near it.'));
}

// --- 2. Keep or Revert: the verdict only follows measured numbers ----------
{
  const a = run({ id: 'a' });
  const fixes = { preset: 'maxfps', driver: '1.0', fixes: ['gamemode', 'power'] };
  assert.equal(proofFor(a, run({ id: 'b', avgFps: 104, tags: fixes })).verdict, 'keep', '+4% average');
  assert.equal(proofFor(a, run({ id: 'b', low1Fps: 62, tags: fixes })).verdict, 'keep', '+3.3% 1% lows');
  assert.equal(proofFor(a, run({ id: 'b', avgFps: 102, tags: fixes })).verdict, 'revert', '+2% is within the noise');
  assert.equal(proofFor(a, run({ id: 'b', avgFps: 110, low1Fps: 50, tags: fixes })).verdict, 'revert', 'a lower 1% low cancels a gain');
  assert.equal(proofFor(a, run({ id: 'b', avgFps: 120, game: 'other.exe', tags: fixes })).verdict, 'unfair', 'another game');
  assert.equal(proofFor(a, run({ id: 'b', avgFps: 120, tags: { ...fixes, driver: '2.0' } })).verdict, 'unfair', 'another driver');
  assert.equal(proofFor(a, run({ id: 'b', avgFps: 120, frames: FEW_FRAMES - 1, tags: fixes })).verdict, 'unfair', 'too few frames');
  assert.equal(proofFor(a, run({ id: 'b', avgFps: 120, tags: undefined })), null, 'old tests without tags');

  const p = proofFor(run({ id: 'a', tags: { preset: 'balanced', driver: '1.0', fixes: ['dvr'] } }),
    run({ id: 'b', tags: { preset: 'maxfps', driver: '1.0', fixes: ['dvr', 'gamemode'] } }));
  assert.deepEqual(p.fixes, ['gamemode'], 'only fixes added between the tests');
  assert.equal(p.preset, false, 'A already had a preset, so there is no clean undo for it');
  assert.equal(p.presetBackTo, 'balanced');
}

// --- 3. The Compare panel: keep, unfair, revert and "not your newest test" -
{
  const s = initialState();
  // sample-2 (cs2) vs sample-3 (witcher3): not the same game.
  s.compare = { a: 'sample-2', b: 'sample-3' };
  let o = renderResults(s).value;
  assert.ok(o.includes('Can&#39;t tell if it helped.'));
  assert.ok(!o.includes('data-action="revertChanges"'));

  s.compare = { a: 'sample-1', b: 'sample-2' };
  o = renderResults(s).value;
  assert.ok(o.includes('Helped. Keep these changes.'), 'sample 1 to 2: +6% average, +10% 1% lows');
  assert.ok(o.includes('proof proof-keep') && o.includes('role="note"'));

  s.fpsRuns = [
    run({ id: 'a', name: 'Before' }),
    run({ id: 'b', name: 'After', avgFps: 101, tags: { preset: 'maxfps', driver: '1.0', fixes: ['gamemode', 'power'] } }),
  ];
  s.compare = { a: 'a', b: 'b' };
  o = renderResults(s).value;
  assert.ok(o.includes('No measurable gain.'));
  assert.ok(o.includes('Revert in 1 click puts back only what changed between A and B: '));
  assert.ok(o.includes('data-action="revertChanges" data-arg="b"'));
  assert.ok(!o.includes('proof-revert" aria-disabled'));
  s.busy = 'scan';
  assert.ok(/data-key="proof-revert" aria-disabled="true"/.test(renderResults(s).value), 'no second change while one runs');
  s.busy = null;

  // B isn't the newest test: no button, only the note.
  s.fpsRuns.push(run({ id: 'c', name: 'Later', game: 'other.exe' }));
  o = renderResults(s).value;
  assert.ok(!o.includes('data-action="revertChanges"'));
  assert.ok(o.includes('B isn&#39;t your newest test'));

  // Nothing changed between the tests: nothing to revert.
  s.fpsRuns = [run({ id: 'a' }), run({ id: 'b', avgFps: 101 })];
  o = renderResults(s).value;
  assert.ok(o.includes('FrameForge changed nothing between these tests'));
  assert.ok(!o.includes('data-action="revertChanges"'));
}

// --- 4. The preview's Revert button changes nothing and says so ------------
{
  update((s) => {
    s.real = false;
    s.busy = null;
    s.fpsRuns = [
      run({ id: 'a' }),
      run({ id: 'b', avgFps: 101, tags: { preset: 'maxfps', driver: '1.0', fixes: ['gamemode'] } }),
    ];
    s.compare = { a: 'a', b: 'b' };
  });
  actions.revertChanges('a');
  assert.equal(getState().notice, null, 'only B, the newest test, can be reverted');
  actions.revertChanges('b');
  const n = getState().notice;
  assert.equal(n.title, 'Preview: nothing was changed');
  assert.ok(n.lines[0].startsWith('In the app, this puts back: '));
  assert.ok(n.lines[0].includes('graphics mode'));
  assert.equal(getState().busy, null);

  update((s) => { s.notice = null; s.fpsRuns[1].avgFps = 110; });
  actions.revertChanges('b');
  assert.equal(getState().notice, null, 'a test that helped is never reverted');
}

// --- 5. The loader keeps good autopsy and advice, and drops the rest -------
{
  const finding = { kind: 'disk', title: 'Disk', detail: 'Busy', hitches: 2 };
  kept.set('frameforge.fpsRuns', JSON.stringify([
    { ...run({ id: 'k' }), autopsy: { hitches: 4, linedUp: 2, samples: 60, findings: [finding, { ...finding, kind: 'virus' }, ...Array(9).fill(finding)] }, advice: ['One', 2, 'Two', ...Array(12).fill('More')] },
    { ...run({ id: 'j' }), autopsy: { hitches: 'lots' }, advice: 'not a list' },
  ]));
  const runs = loadFpsRuns();
  assert.equal(runs.length, 2);
  assert.equal(runs[0].autopsy.hitches, 4);
  assert.ok(runs[0].autopsy.findings.every((f) => f.kind === 'disk'), 'an unknown kind is dropped');
  assert.ok(runs[0].autopsy.findings.length <= 5);
  assert.ok(runs[0].advice.length <= 8 && runs[0].advice.every((x) => typeof x === 'string'));
  assert.equal(runs[1].autopsy, undefined);
  assert.equal(runs[1].advice, undefined);
}

console.log('phase-b-test: all passed');
