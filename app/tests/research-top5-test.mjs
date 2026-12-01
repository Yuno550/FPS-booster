// Nov 27: the research Top 5. Game drives, CPU slowdowns, what fought your
// game (graphics card users, programs that started, a held-back CPU), the
// cable and Wi-Fi link, and scheduled updaters. The rules and their numbers
// are tested in app/src-tauri/core; this checks the screens and saved tests.
import assert from 'node:assert/strict';

const kept = new Map();
globalThis.localStorage = {
  getItem: (k) => (kept.has(k) ? kept.get(k) : null),
  setItem: (k, v) => kept.set(k, String(v)),
  removeItem: (k) => kept.delete(k),
};
globalThis.window = { setInterval() { return 1; }, clearInterval() {} };

const dist = process.argv[2];
const { initialState, sampleChecks } = await import(`${dist}/js/mock.js`);
const { sampleFpsRuns } = await import(`${dist}/js/sampleRuns.js`);
const { plainTitle } = await import(`${dist}/js/format.js`);
const { t } = await import(`${dist}/js/i18n/index.js`);
const { renderHome } = await import(`${dist}/js/views/home.js`);
const { renderResults } = await import(`${dist}/js/views/results.js`);
const { loadFpsRuns } = await import(`${dist}/js/store.js`);

const KEY = 'frameforge.fpsRuns';

// --- 1. The new rows are in the preview, each with how it was checked --------
{
  for (const area of ['Game drives', 'Game drive space', 'Wi-Fi signal', 'Wi-Fi band', 'CPU slowdowns', 'Scheduled updaters']) {
    const c = initialState().scan.found.find((x) => x.area === area);
    assert.ok(c, `${area} is in the preview`);
    assert.ok(c.source, `${area} says how it was checked`);
  }
  const upd = sampleChecks.find((c) => c.area === 'Scheduled updaters');
  assert.equal(upd.status, 'info');
  assert.equal(upd.penalty, 0, 'updaters are only listed, they cost nothing');
  // Nov 30: the row points at the optional, pick-each scheduled tasks fix.
  assert.ok(upd.tip.includes('in Fixes (optional)') && upd.tip.includes('Undo turns it back on'));
}

// --- 2. Problems get plain names on Home ----------------------------------------
{
  const names = {
    'Game drives': 'Some of your games are on a hard drive',
    'Game drive space': 'A game drive is nearly full',
    'Cable speed': 'Your network cable runs slower than it should',
    'Wi-Fi signal': 'Your Wi-Fi signal is weak',
    'Wi-Fi band': 'Your Wi-Fi is on the busier 2.4 GHz band',
  };
  for (const [area, words] of Object.entries(names)) assert.equal(t(plainTitle(area)), words, area);
  assert.equal(plainTitle('Scheduled updaters'), undefined, 'an info row keeps its own name');
  const s = initialState();
  s.showAllProblems = true;
  const o = renderHome(s).value;
  assert.ok(o.includes('Some of your games are on a hard drive'), 'the hard drive warning is listed on Home');
  assert.ok(!o.includes('Your Wi-Fi signal is weak'), 'a good signal is not a problem');
}

// --- 3. Saved tests keep the new findings and the CPU limit --------------------
{
  const runs = sampleFpsRuns();
  const raw = JSON.parse(JSON.stringify(runs[0]));
  raw.autopsy.findings.push({ kind: 'cpuLimit', title: 'Windows held the CPU below full speed', detail: 'x', hitches: 1 });
  raw.autopsy.findings.push({ kind: 'nope', title: 'x', detail: 'x', hitches: 1 });
  raw.throttle.cpuLimitSamples = 60;
  raw.throttle.cpuLimited = 12;
  raw.throttle.cpuLimitMin = 61;
  const old = JSON.parse(JSON.stringify(runs[1]));
  delete old.throttle.cpuLimitSamples;
  delete old.throttle.cpuLimited;
  delete old.throttle.cpuLimitMin;
  old.throttle.cpuLimited = 'lots';
  localStorage.setItem(KEY, JSON.stringify([raw, old]));
  const [a, b] = loadFpsRuns();
  const kinds = a.autopsy.findings.map((f) => f.kind);
  assert.ok(kinds.includes('gpu') && kinds.includes('started'), 'graphics card users and new programs kept');
  assert.ok(!kinds.includes('nope'), 'unknown kinds dropped');
  assert.ok(a.autopsy.findings.length <= 5, 'still five at most');
  assert.deepEqual([a.throttle.cpuLimitSamples, a.throttle.cpuLimited, a.throttle.cpuLimitMin], [60, 12, 61]);
  assert.equal(b.throttle.cpuLimitSamples, undefined, 'an older test gets no made-up CPU numbers');
  assert.equal(b.throttle.cpuLimited, undefined, 'a broken number is dropped');
}

// --- 4. Results shows them, escaped --------------------------------------------
{
  const s = initialState();
  s.fpsRuns = sampleFpsRuns();
  const run = s.fpsRuns[0];
  run.autopsy.findings = [
    { kind: 'gpu', title: '<b>evil</b> used the graphics card', detail: 'It used up to 18% of the graphics card near 6 of 38 hitches.', hitches: 6 },
    { kind: 'started', title: 'GoogleUpdate started', detail: 'It started near 2 of 38 hitches.', hitches: 2 },
  ];
  s.fpsRuns = [run];
  const o = renderResults(s).value;
  assert.ok(o.includes('class="autopsy-gpu"') && o.includes('class="autopsy-started"'));
  assert.ok(o.includes('&lt;b&gt;evil&lt;/b&gt;') && !o.includes('<b>evil</b>'), 'program names are escaped');
  assert.ok(o.includes("Windows didn&#39;t hold the CPU below full speed") || o.includes("Windows didn't hold the CPU below full speed"), 'the CPU note shows');
}

console.log('research top 5: ok');
