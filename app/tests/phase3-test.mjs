// Phase 3: named fps tests, "Compare two tests", the likely limit and the
// heat and power notes. Runs on the sample data and a pretend Windows side.
import assert from 'node:assert/strict';

const kept = new Map();
globalThis.localStorage = {
  getItem: (k) => (kept.has(k) ? kept.get(k) : null),
  setItem: (k, v) => kept.set(k, String(v)),
  removeItem: (k) => kept.delete(k),
};
globalThis.window = { setInterval() { return 1; }, clearInterval() {} };

// What the Windows side sends back after a test (core/src/runs.rs TestRun).
const nextResult = {
  game: 'cs2.exe', frames: 9000, seconds: 60, avgFps: 150.2, low1Fps: 96, low01Fps: 63,
  medianMs: 6.6, stutterSpikes: 20, spread: 0.28, gpuBusyShare: 0.7, vsyncShare: 0,
  diagnosis: { kind: 'cpu', title: 'The CPU or the game is likely the limit', detail: 'The graphics card was busy only 70% of each frame.', rough: false },
  throttle: { nvSamples: 60, nvThermal: 0, nvPowerCap: 0, nvBattery: 0, nvPowerCable: 0, amdHotspotMax: null, gpuTempMax: 66, gpuUseAvg: 63 },
  throttleNotes: [{ level: 'note', text: 'The NVIDIA driver reported no heat or power slowdown during the test.' }],
  tags: { preset: 'maxfps', driver: '32.0.15.6094', fixes: ['gamemode', 'power'] },
};
const win = { calls: [] };
globalThis.__TAURI__ = {
  core: {
    invoke: async (cmd, args = {}) => {
      if (cmd === 'app_mode') return 'windows';
      win.calls.push(cmd === 'fps_test' ? `fps ${args.game} ${args.seconds}` : cmd);
      await new Promise((r) => setTimeout(r, 2));
      if (cmd === 'fps_test') return structuredClone(nextResult);
      throw `unexpected ${cmd}`;
    },
  },
};

const dist = process.argv[2];
const { compareRuns, defaultPair, pickedPair, nameForRun, newRunId, spikesPerMinute, CLOSE_PCT } = await import(`${dist}/js/compare.js`);
const { sampleFpsRuns } = await import(`${dist}/js/sampleRuns.js`);
const { initialState } = await import(`${dist}/js/mock.js`);
const { renderResults } = await import(`${dist}/js/views/results.js`);
const { actions } = await import(`${dist}/js/actions.js`);
const { getState, update, loadFpsRuns } = await import(`${dist}/js/store.js`);
const { connect } = await import(`${dist}/js/backend.js`);
const settle = () => new Promise((r) => setTimeout(r, 30));

const run = (over) => ({
  id: 'x', name: 'Test', date: '2026-11-24T10:00:00Z', game: 'cs2.exe', frames: 6000, seconds: 60,
  avgFps: 100, low1Fps: 60, low01Fps: 40, stutterSpikes: 30,
  tags: { preset: null, driver: '1.0', fixes: [] },
  ...over,
});

// --- The A/B diff ----------------------------------------------------------
{
  const a = run({ id: 'a', name: 'Baseline' });
  const b = run({ id: 'b', name: 'After Most fps', avgFps: 110, low1Fps: 54, low01Fps: 40.5, stutterSpikes: 15, tags: { preset: 'maxfps', driver: '1.0', fixes: ['gamemode', 'power'] } });
  const c = compareRuns(a, b);
  const by = Object.fromEntries(c.lines.map((l) => [l.label, l]));
  assert.deepEqual(by['Average fps'], { label: 'Average fps', a: '100', b: '110', change: '+10%', verdict: 'better' });
  assert.deepEqual(by['1% low fps'], { label: '1% low fps', a: '60', b: '54', change: '-10%', verdict: 'worse' });
  assert.equal(by['Worst stutters (0.1% low fps)'].verdict, 'close', 'a 1% change is too close to call');
  assert.equal(by['Stutter spikes per minute'].verdict, 'better', 'fewer spikes is better');
  assert.equal(by['Stutter spikes per minute'].change, '-50%');
  assert.equal(c.summary, 'After Most fps averaged 10% more fps than Baseline, and its 1% low was 10% lower.');
  assert.deepEqual(c.settings, ['Graphics mode: none → Most fps', 'Fixes on in B only: Windows Game Mode, High performance power plan']);
  assert.deepEqual(c.warnings, [], 'same game, length and driver: nothing to warn about');
  // B against A the other way round flips the words.
  assert.ok(compareRuns(b, a).settings.includes('Fixes on in A only: Windows Game Mode, High performance power plan'));
}
{
  // Inside 3% on both: too close to call, and the summary says so.
  const c = compareRuns(run({ id: 'a', name: 'A1' }), run({ id: 'b', name: 'B1', avgFps: 102.5, low1Fps: 61 }));
  assert.equal(CLOSE_PCT, 3);
  assert.equal(c.summary, 'Too close to call: B1 and A1 are within 3% of each other.');
  assert.deepEqual(c.settings, ['Same graphics mode and fixes in both tests.']);
}
{
  // Spikes compare per minute: 30 in 60 s and 15 in 30 s are the same rate.
  const a = run({ id: 'a' });
  const b = run({ id: 'b', seconds: 30, stutterSpikes: 15 });
  assert.equal(spikesPerMinute(b), 30);
  const c = compareRuns(a, b);
  assert.equal(c.lines[3].verdict, 'close');
  assert.ok(c.warnings.some((w) => w.includes('different lengths (60 s and 30 s)')));
  // Under one spike a minute apart is noise, even when the percent is big.
  const few = compareRuns(run({ id: 'a', stutterSpikes: 0 }), run({ id: 'b', stutterSpikes: 0.5 }));
  assert.equal(few.lines[3].verdict, 'close');
}
{
  // Things that make a comparison unfair are said, not hidden.
  const c = compareRuns(run({ id: 'a' }), run({ id: 'b', game: 'valorant.exe', frames: 1500, tags: { preset: null, driver: '2.0', fixes: [] } }));
  assert.ok(c.warnings.some((w) => w.includes('different games (cs2.exe and valorant.exe)')));
  assert.ok(c.warnings.some((w) => w.includes('driver changed between the tests (1.0 to 2.0)')));
  assert.ok(c.warnings.some((w) => w.includes('fewer than 2,000 frames')));
  // An old test (before this version) has no spikes or settings.
  const old = { id: 'o', name: 'Test', date: '2026-11-01T10:00:00Z', game: 'cs2.exe', frames: 6000, seconds: 60, avgFps: 90, low1Fps: 50, low01Fps: 30 };
  const o = compareRuns(old, run({ id: 'b' }));
  assert.equal(o.lines[3].verdict, 'none');
  assert.equal(o.lines[3].a, 'not counted');
  assert.deepEqual(o.settings, []);
  assert.ok(o.warnings.some((w) => w.includes('older TweakHawk')));
  // The same test twice.
  assert.equal(compareRuns(old, old).summary, 'Pick two different tests.');
}

// --- Which pair shows, and names for new tests ------------------------------
{
  const runs = [run({ id: '1', game: 'cs2.exe' }), run({ id: '2', game: 'valorant.exe' }), run({ id: '3', game: 'cs2.exe' })];
  assert.deepEqual(defaultPair(runs).map((r) => r.id), ['1', '3'], 'first and latest of the latest game');
  assert.deepEqual(defaultPair([runs[0], runs[1]]).map((r) => r.id), ['1', '2'], 'one test of the game: the one before it');
  assert.equal(defaultPair([runs[0]]), null, 'one test: nothing to compare');
  assert.deepEqual(pickedPair(runs, { a: '2', b: 'gone' }).map((r) => r.id), ['2', '3'], 'a removed pick falls back');

  const r = (preset, fixes = []) => ({ ...nextResult, tags: { preset, driver: null, fixes } });
  assert.equal(nameForRun([], r(null), ''), 'Baseline');
  assert.equal(nameForRun(runs, r('maxfps'), ''), 'After Most fps');
  assert.equal(nameForRun(runs, r(null, ['gamemode']), ''), 'After fixes');
  assert.equal(nameForRun(runs, r(null), ''), 'Test 3');
  assert.equal(nameForRun(runs, r('maxfps'), '  Night   run  '), 'Night run');
  const named = [run({ id: '1', name: 'After Most fps' }), run({ id: '2', name: 'After Most fps (2)' })];
  assert.equal(nameForRun(named, r('maxfps'), ''), 'After Most fps (3)', 'a repeat name gets a number');
  assert.equal(nameForRun(named, { ...r('maxfps'), game: 'valorant.exe' }, ''), 'Baseline', 'names count per game');
  assert.equal(newRunId([run({ id: 'run-d' })], 'd'), 'run-d-2');
}

// --- Saved tests: old ones still load, bad fields are dropped ---------------
{
  kept.set('frameforge.fpsRuns', JSON.stringify([
    { date: '2026-11-01T10:00:00Z', game: 'cs2.exe', frames: 6000, seconds: 60, avgFps: 90, low1Fps: 50, low01Fps: 30 },
    { ...nextResult, id: 'new', name: 'After Most fps', date: '2026-11-02T10:00:00Z' },
    { ...nextResult, id: 'odd', name: 'Odd', date: '2026-11-03T10:00:00Z', stutterSpikes: 'many', diagnosis: { kind: 'weird', title: 'T', detail: 'D' }, throttleNotes: [{ level: 'loud', text: 'x' }, 7], tags: { preset: 3, fixes: ['gamemode', 4] } },
    { date: '2026-11-04T10:00:00Z', game: 'cs2.exe', frames: 'lots', seconds: 60, avgFps: 1, low1Fps: 1, low01Fps: 1 },
  ]));
  const runs = loadFpsRuns();
  assert.equal(runs.length, 3, 'only the broken test is dropped');
  assert.ok(runs[0].id.startsWith('saved-0-') && runs[0].name === 'Test', 'an old test gets an id and a name');
  assert.equal(runs[0].stutterSpikes, undefined);
  assert.deepEqual(runs[1], { ...nextResult, id: 'new', name: 'After Most fps', date: '2026-11-02T10:00:00Z' }, 'a new test comes back whole');
  assert.equal(runs[2].stutterSpikes, undefined, 'a bad number is dropped');
  assert.equal(runs[2].diagnosis.kind, 'unknown');
  assert.deepEqual(runs[2].throttleNotes, []);
  assert.deepEqual(runs[2].tags, { preset: null, driver: null, fixes: ['gamemode'] });
}

// --- The screen ------------------------------------------------------------
{
  // Browser preview: sample tests, so the compare panel shows.
  const s = initialState();
  assert.equal(s.fpsRuns.length, 4);
  for (const r of sampleFpsRuns()) assert.ok(r.id && r.name && r.tags && r.diagnosis, `${r.id} is a full sample`);
  let out = renderResults(s).value;
  assert.ok(out.includes('Compare two tests') && out.includes('Sample tests, to show how they look.'));
  // Default pair: the latest game (cyberpunk2077.exe) has one test, so the newest
  // game tested twice (cs2.exe), the same pair as Home's Before & After card.
  assert.ok(out.includes('<option value="sample-1" selected>') && out.includes('<option value="sample-2" selected>'));
  assert.ok(!out.includes('different games (cs2.exe and witcher3.exe)'));
  s.compare = { a: 'sample-2', b: 'sample-3' };
  assert.ok(renderResults(s).value.includes('different games (cs2.exe and witcher3.exe)'), 'picking two games still warns');
  s.compare = { a: 'sample-1', b: 'sample-2' };
  out = renderResults(s).value;
  assert.ok(out.includes('After Most fps averaged 6% more fps than Baseline, and its 1% low was 10% higher.'));
  assert.ok(out.includes('<caption class="sr-only">Baseline (A) and After Most fps (B)</caption>'), 'the table is named for screen readers');
  assert.ok(out.includes('<th scope="row">Stutter spikes per minute</th>') && out.includes('-45% · Better'), 'words, not only colour');
  assert.ok(out.includes('Graphics mode: none → Most fps'));
  assert.ok(out.includes('The graphics card is likely the limit.') && out.includes('at its power limit for 52 of 60 seconds'));
  assert.ok(out.includes('Graphics mode: Most fps · 3 fixes on · driver 32.0.15.6094'));
  assert.ok(out.includes('data-action="deleteFpsRun" data-arg="sample-1"') && out.includes('aria-label="Remove Baseline, cs2.exe"'));
  // A rough guess says so, and a warning note is read out as one.
  s.fpsRuns[0].diagnosis.rough = true;
  s.fpsRuns[0].throttleNotes = [{ level: 'bad', text: 'The laptop ran on battery.' }];
  out = renderResults(s).value;
  assert.ok(out.includes('(rough guess).') && out.includes('<span class="sr-only">Warning: </span>The laptop ran on battery.'));
  // Names people type are escaped.
  s.fpsRuns[0].name = '<img src=x>';
  out = renderResults(s).value;
  assert.ok(!out.includes('<img src=x>'), 'a typed name is escaped');
}

// --- Actions in the preview: Remove and the A/B picks ------------------------
{
  update((st) => Object.assign(st, initialState()));
  actions.pickRunA('sample-3');
  actions.pickRunB('nope');
  assert.deepEqual(getState().compare, { a: 'sample-3', b: '' }, 'an unknown test is ignored');
  actions.deleteFpsRun('sample-3');
  assert.deepEqual(getState().fpsRuns.map((r) => r.id), ['sample-1', 'sample-2', 'sample-4']);
  assert.equal(getState().compare.a, '', 'the pick goes with the test');
  assert.equal(getState().notice.title, 'Removed Baseline (witcher3.exe)');
  assert.equal(kept.has('frameforge.fpsRuns') && JSON.parse(kept.get('frameforge.fpsRuns')).some((r) => r.id === 'sample-1'), false, 'the preview saves nothing');
  actions.runFpsTest('');
  assert.deepEqual(win.calls, [], 'no fps test in the preview');
}

// --- The real app, against a pretend Windows side ---------------------------
assert.equal(await connect(), true);
kept.delete('frameforge.fpsRuns');
update((st) => {
  st.real = true;
  st.presentMon = { found: 'PresentMon-2.6.0-x64.exe', folder: 'C:\\x' };
  st.fpsRuns = [{ ...run({ id: 'base', name: 'Baseline' }) }];
  st.compare = { a: 'base', b: 'base' };
  st.drafts.fpsGame = 'CS2.exe';
  st.drafts.fpsSeconds = 60;
  st.drafts.fpsName = '';
});
actions.runFpsTest('');
assert.equal(getState().fpsTest, 'running');
await settle();
assert.deepEqual(win.calls.splice(0), ['fps cs2.exe 60']);
let s = getState();
assert.equal(s.fpsTest, 'idle');
assert.equal(s.fpsRuns.length, 2);
const saved = s.fpsRuns[1];
assert.equal(saved.name, 'After Most fps', 'named from the preset that was on');
assert.ok(saved.id.startsWith('run-') && saved.date);
assert.deepEqual(saved.tags, nextResult.tags);
assert.deepEqual(s.compare, { a: '', b: '' }, 'the new test shows next to the first one');
assert.equal(s.notice.title, 'After Most fps, cs2.exe: 150 fps average');
assert.deepEqual(s.notice.lines, ['Worst 1%: 96 fps, from 9000 frames.', 'The CPU or the game is likely the limit.']);
const stored = JSON.parse(kept.get('frameforge.fpsRuns'));
assert.equal(stored.length, 2);
assert.ok(!JSON.stringify(stored).match(/DESKTOP-|\\\\Users\\\\|PCI\\\\VEN/), 'nothing that names the PC is saved');
let out = renderResults(s).value;
assert.ok(out.includes('After Most fps averaged 50% more fps than Baseline'));

// A typed name wins and the box empties.
update((st) => { st.drafts.fpsName = 'Night run'; });
actions.runFpsTest('');
await settle();
win.calls.splice(0);
s = getState();
assert.equal(s.fpsRuns[2].name, 'Night run');
assert.equal(s.drafts.fpsName, '');

// Remove in the real app saves the list.
actions.deleteFpsRun(s.fpsRuns[2].id);
assert.equal(JSON.parse(kept.get('frameforge.fpsRuns')).length, 2);
assert.deepEqual(win.calls, [], 'removing a test changes nothing on Windows');

console.log('phase 3 screens: ok');
