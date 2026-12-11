// Dec 11: Honest fps. With frame generation on, PresentMon's own count
// includes frames the game never made. The fps test now splits the game's
// own (rendered) fps from what reached the screen, reads input lag, and
// Compare and Keep or Revert won't score a frame generation test against
// one without it. The numbers come from frameforge-core (fps.rs, runs.rs),
// tested there; this checks the screens, the saved tests and that the two
// sides keep the same rules.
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
// What the Windows side sends back after a test with frame generation on
// (core/src/runs.rs TestRun, camelCase as serde writes it).
const fgResult = {
  game: 'cyberpunk2077.exe', frames: 7080, seconds: 60, avgFps: 118, low1Fps: 70, low01Fps: 50,
  medianMs: 8.4, stutterSpikes: 4, spread: 0.9,
  renderedFps: 59, shownFps: 118, frameGen: 'seen', frameGenType: 'NVIDIA DLSS Frame Generation', generatedShare: 0.5,
  shownLow1Fps: 81, shownSpikes: 2, inputLagMs: 52.4, pcLatencyMs: 38.2, fastPathShare: 1,
  diagnosis: { kind: 'gpu', title: 'The graphics card is likely the limit', detail: 'Busy nearly all of each frame.', rough: false },
  throttle: { nvSamples: 0, nvThermal: 0, nvPowerCap: 0, nvBattery: 0, nvPowerCable: 0, amdHotspotMax: null, gpuTempMax: null },
  throttleNotes: [],
  tags: { preset: null, driver: '1', fixes: [] },
  advice: ['Frame generation was on, but the game made only 59 fps itself.'],
};
const win = { calls: [] };
globalThis.__TAURI__ = {
  core: {
    invoke: async (cmd, args = {}) => {
      if (cmd === 'app_mode') return 'windows';
      win.calls.push(cmd === 'fps_test' ? `fps ${args.game}` : cmd);
      await new Promise((r) => setTimeout(r, 2));
      if (cmd === 'fps_test') return structuredClone(fgResult);
      throw `unexpected ${cmd}`;
    },
  },
};

const dist = process.argv[2];
const { initialState } = await import(`${dist}/js/mock.js`);
const { renderResults } = await import(`${dist}/js/views/results.js`);
const { renderHome } = await import(`${dist}/js/views/home.js`);
const { compareRuns, proofFor, frameGenMismatch, LAG_CLOSE_PCT, LAG_CLOSE_MS, CLOSE_PCT } = await import(`${dist}/js/compare.js`);
const { sampleFpsRuns } = await import(`${dist}/js/sampleRuns.js`);
const { loadFpsRuns, getState, update } = await import(`${dist}/js/store.js`);
const { actions } = await import(`${dist}/js/actions.js`);
const { connect } = await import(`${dist}/js/backend.js`);
const settle = () => new Promise((r) => setTimeout(r, 30));

const core = (f) => readFileSync(resolve('src-tauri', 'core', 'src', f), 'utf8').replace(/\r\n/g, '\n');
const fpsRs = core('fps.rs');
const runsRs = core('runs.rs');
const testRs = readFileSync(resolve('src-tauri', 'src', 'platform', 'windows', 'fps_test.rs'), 'utf8').replace(/\r\n/g, '\n');
const storeTs = readFileSync(resolve('src', 'store.ts'), 'utf8');

/** A cs2 test, with whatever changes. */
function run(over = {}) {
  return {
    id: 'r', name: 'Test', date: '2026-12-11T05:00:00Z', game: 'cs2.exe', frames: 6000, seconds: 60,
    avgFps: 100, low1Fps: 60, low01Fps: 40, stutterSpikes: 5,
    tags: { preset: null, driver: '1', fixes: [] },
    ...over,
  };
}
const fg = (over = {}) => run({ frameGen: 'seen', renderedFps: 59, shownFps: 118, avgFps: 118, generatedShare: 0.5, shownLow1Fps: 80, shownSpikes: 2, ...over });

// --- 1. The two sides keep the same rules -------------------------------------
{
  assert.ok(runsRs.includes(`pub const LAG_WORSE_PCT: f64 = ${LAG_CLOSE_PCT}.0;`), 'input lag rule matches runs::proof');
  assert.ok(runsRs.includes(`pub const LAG_WORSE_MS: f64 = ${LAG_CLOSE_MS}.0;`));
  assert.ok(runsRs.includes(`pub const PROOF_GAIN_PCT: f64 = ${CLOSE_PCT}.0;`));
  // The frame generation names the app shows are the ones the core sends.
  const names = fpsRs.match(/pub const FRAME_GEN_NAMES: \[&str; 4\] = \[([^\]]+)\]/)[1].split(',').map((x) => x.trim().replace(/"/g, ''));
  assert.deepEqual(names.slice(0, 3), ['AMD AFMF', 'Intel XeFG', 'NVIDIA DLSS Frame Generation']);
  for (const n of names.slice(0, 3)) assert.ok(storeTs.includes(`'${n}'`), `${n} is kept when a test loads`);
  // The beta options, with a second try without them; input is never turned off.
  assert.ok(testRs.includes('const BETA_ARGS: [&str; 2] = ["--track_frame_type", "--track_pc_latency"];'));
  assert.ok(testRs.includes('Recorded::Rejected => match job.run(false)?'), 'an older PresentMon gets a second try');
  assert.ok(!/"--no_track_input"/.test(testRs), 'input lag stays recorded');
}

// --- 2. Saved tests: only sensible honest numbers load ------------------------
{
  kept.set('frameforge.fpsRuns', JSON.stringify([
    fg({ id: 'a', frameGenType: 'AMD AFMF', inputLagMs: 40, pcLatencyMs: 22, fastPathShare: 1 }),
    run({ id: 'b', renderedFps: -5, shownFps: 'x', frameGen: 'maybe', frameGenType: '<b>evil</b>', generatedShare: 3, fastPathShare: -1, inputLagMs: 0, shownSpikes: 2.6 }),
    run({ id: 'c' }),
  ]));
  const [a, b, c] = loadFpsRuns();
  assert.equal(a.frameGen, 'seen');
  assert.equal(a.frameGenType, 'AMD AFMF');
  assert.deepEqual([a.renderedFps, a.shownFps, a.inputLagMs, a.pcLatencyMs, a.fastPathShare, a.shownLow1Fps, a.shownSpikes], [59, 118, 40, 22, 1, 80, 2]);
  for (const k of ['renderedFps', 'shownFps', 'frameGen', 'frameGenType', 'generatedShare', 'fastPathShare', 'inputLagMs']) {
    assert.equal(b[k], undefined, `a wrong ${k} is dropped, not the test`);
  }
  assert.equal(b.shownSpikes, 3, 'a count is a whole number');
  assert.equal(c.frameGen, undefined, 'an older test has none of them');
  kept.delete('frameforge.fpsRuns');
}

// --- 3. Compare: frame generation in one test only ----------------------------
{
  const a = run({ id: 'a', name: 'Off' });
  const b = fg({ id: 'b', name: 'On' });
  assert.ok(frameGenMismatch(a, b) && frameGenMismatch(b, a) && !frameGenMismatch(a, a));
  const c = compareRuns(a, b);
  assert.equal(c.summary, 'Not a fair match: frame generation was on in only one test, so its made-up frames would look like a gain.');
  assert.ok(c.lines.every((l) => l.verdict === 'unfair' && l.change === ''), 'no line says Better for made-up frames');
  assert.ok(c.warnings.includes('Frame generation was on in On only. Test both with it on or both with it off.'));
  assert.equal(proofFor(a, b).verdict, 'unfair');
  assert.equal(proofFor(b, a).verdict, 'unfair');
  // "likely" is only a guess: a warning, and the usual rules.
  const likely = run({ id: 'l', avgFps: 104, frameGen: 'likely' });
  const cl = compareRuns(a, likely);
  assert.ok(cl.warnings.some((w) => w.startsWith('A test looks like it had frame generation on')));
  assert.ok(!cl.lines.some((l) => l.verdict === 'unfair'));
  assert.equal(proofFor(a, likely).verdict, 'keep');
}

// --- 4. Both with frame generation: the game's own fps decides ----------------
{
  const a = fg({ id: 'a', name: 'A', inputLagMs: 40 });
  // More made-up frames only: the game made the same.
  const more = fg({ id: 'b', name: 'B', avgFps: 130, renderedFps: 59.5, inputLagMs: 40 });
  assert.equal(proofFor(a, more).verdict, 'revert');
  assert.equal(compareRuns(a, more).summary, 'The game made about the same fps itself in B as in A (within 3%), with frame generation on in both.');
  // A real gain.
  const real = fg({ id: 'c', name: 'C', avgFps: 124, renderedFps: 62, inputLagMs: 41 });
  assert.equal(proofFor(a, real).verdict, 'keep');
  assert.equal(compareRuns(a, real).summary, 'The game made 5% more fps itself in C than in A, with frame generation on in both.');
  // The same gain with input lag clearly worse.
  const laggy = fg({ id: 'd', name: 'D', avgFps: 124, renderedFps: 62, inputLagMs: 46 });
  assert.equal(proofFor(a, laggy).verdict, 'revert');
  const lag = compareRuns(a, laggy).lines.find((l) => l.label === 'Input lag');
  assert.deepEqual([lag.a, lag.b, lag.change, lag.verdict], ['40 ms', '46 ms', '+15%', 'worse']);
  // A lag change under 2 ms or 10% is too close to call.
  assert.equal(compareRuns(a, real).lines.find((l) => l.label === 'Input lag').verdict, 'close');
  const labels = compareRuns(a, real).lines.map((l) => l.label);
  for (const l of ['Fps the game made', 'Fps on screen', '1% low on screen', 'Input lag']) assert.ok(labels.includes(l), l);
}

// --- 5. Tests without frame generation keep their old lines ------------------
{
  const [s1, s2] = sampleFpsRuns();
  const c = compareRuns(s1, s2);
  assert.equal(c.summary, 'After Most fps averaged 6% more fps than Baseline, and its 1% low was 10% higher.');
  const labels = c.lines.map((l) => l.label);
  assert.deepEqual(labels, ['Average fps', '1% low fps', 'Worst stutters (0.1% low fps)', 'Stutter spikes per minute', 'Fps on screen', 'Input lag', 'Straight to the screen']);
  assert.ok(!labels.includes('1% low on screen'), 'the on-screen low only matters with frame generation');
  assert.equal(proofFor(s1, s2).verdict, 'keep');
  // Older tests: exactly the four lines they always had.
  assert.equal(compareRuns(run({ id: 'x' }), run({ id: 'y', avgFps: 110 })).lines.length, 4);
}

// --- 6. The Results screen ----------------------------------------------------
{
  const s = initialState();
  let out = renderResults(s).value;
  // The frame generation sample.
  assert.ok(out.includes('<span class="run-honest-label">Honest fps:</span> game made 52 fps · 104 fps on screen · input lag 58 ms'));
  assert.ok(out.includes('Frame generation was on: 50% of the frames were made up by it, so the game itself made 52 fps. On screen: 1% low 77 fps, 3 hitches you could see.'));
  assert.ok(out.includes('It works best from about 60 real fps'), 'the base fps tip');
  assert.ok(out.includes('Frame generation was on, so these hitches are in the frames handed to the screen.'), 'the autopsy says so');
  // A test without frame generation: the screen and input lag only.
  assert.ok(out.includes('Honest fps:</span> 141 fps on screen · input lag 21 ms'));
  // Named by PresentMon.
  s.fpsRuns = [fg({ id: 'n', frameGenType: 'AMD AFMF', shownSpikes: 1 })];
  out = renderResults(s).value;
  assert.ok(out.includes('Frame generation (AMD AFMF) was on: 50% of the frames were made up by it, so the game itself made 59 fps. On screen: 1% low 80 fps, 1 hitch you could see.'));
  assert.ok(out.includes('input lag not measured (no mouse or key input seen)'), 'never "0 ms"');
  // A saved test without the share: worked out from the two fps.
  s.fpsRuns = [fg({ id: 'g', generatedShare: undefined })];
  assert.ok(renderResults(s).value.includes('50% of the frames were made up by it'));
  // Likely only.
  s.fpsRuns = [run({ id: 'l', frameGen: 'likely', shownFps: 120 })];
  out = renderResults(s).value;
  assert.ok(out.includes('run-fg-likely') && out.includes('Frame generation was likely on'));
  assert.ok(!out.includes('game made'), 'no made-up rendered number');
  // An older test: nothing new shows.
  s.fpsRuns = [run({ id: 'o' })];
  out = renderResults(s).value;
  assert.ok(!out.includes('Honest fps') && !out.includes('run-fg'));
  // Keep or Revert says why it can't judge.
  s.fpsRuns = [run({ id: 'a', name: 'Off' }), fg({ id: 'b', name: 'On' })];
  s.compare = { a: 'a', b: 'b' };
  out = renderResults(s).value;
  assert.ok(out.includes('Frame generation was on in only one of these tests. Its made-up frames would count as a gain'));
  assert.ok(out.includes('Not a fair match'), 'the verdict column says so in words');
  // Names people type are still escaped in the warning.
  s.fpsRuns[1].name = '<img src=x>';
  assert.ok(!renderResults(s).value.includes('<img src=x>'));
}

// --- 7. Home's Before & After card --------------------------------------------
{
  const s = initialState();
  s.fpsRuns = [run({ id: 'a', avgFps: 60 }), fg({ id: 'b', avgFps: 118 })];
  let out = renderHome(s).value;
  assert.ok(out.includes('cs2.exe: frame generation was on in only one of these tests'), 'no +97% for made-up frames');
  assert.ok(!out.includes('fps-badge'));
  // On in both: the game's own fps, not the made-up frames.
  s.fpsRuns = [fg({ id: 'a', avgFps: 118, renderedFps: 59 }), fg({ id: 'b', avgFps: 140, renderedFps: 62 })];
  out = renderHome(s).value;
  assert.ok(out.includes('fps the game made itself, with frame generation on in both tests'));
  assert.ok(out.includes('<span class="fps-before">59</span>') && out.includes('<span class="fps-after">62</span>'), 'not 118 to 140');
  assert.ok(out.includes('+5%'));
  s.fpsRuns = [run({ id: 'a', avgFps: 60 }), run({ id: 'b', avgFps: 66 })];
  out = renderHome(s).value;
  assert.ok(out.includes('fps-badge') && !out.includes('frame generation was on'));
}

// --- 8. A real test, against a pretend Windows side -------------------------
{
  assert.equal(await connect(), true);
  kept.delete('frameforge.fpsRuns');
  update((st) => {
    st.real = true;
    st.presentMon = { found: 'PresentMon-2.4.1-x64.exe', folder: 'C:\\x' };
    st.fpsRuns = [];
    st.drafts.fpsGame = 'Cyberpunk2077.exe';
    st.drafts.fpsName = '';
  });
  actions.runFpsTest('');
  await settle();
  assert.deepEqual(win.calls.splice(0), ['fps cyberpunk2077.exe']);
  const s = getState();
  assert.ok(s.notice.title.endsWith('cyberpunk2077.exe: 118 fps average'), s.notice.title);
  assert.ok(s.notice.lines.includes('Frame generation was on: the game made 59 fps itself.'), JSON.stringify(s.notice.lines));
  // Saved and loaded back with every honest number.
  const back = loadFpsRuns()[0];
  for (const k of ['renderedFps', 'shownFps', 'frameGen', 'frameGenType', 'generatedShare', 'shownLow1Fps', 'shownSpikes', 'inputLagMs', 'pcLatencyMs', 'fastPathShare']) {
    assert.deepEqual(back[k], fgResult[k], k);
  }
  const out = renderResults(s).value;
  assert.ok(out.includes('game made 59 fps · 118 fps on screen · input lag 52 ms · PC latency 38 ms'), 'the screen rounds');
  assert.ok(out.includes('Frame generation (NVIDIA DLSS Frame Generation) was on'));
}

console.log('honest-fps-test: all passed');
