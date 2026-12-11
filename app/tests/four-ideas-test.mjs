// Dec 11: four ways TweakHawk stands out. The anti-cheat ready check (rows
// built in core/src/anticheat.rs, tested there), the fast path check, the
// Windows update tracker and the cool and quiet cap. This checks the
// screens, the saved tests and that the safety promises stay in the code.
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
const { renderResults, fastPathText, coolCapPanel } = await import(`${dist}/js/views/results.js`);
const { renderHome } = await import(`${dist}/js/views/home.js`);
const { compareRuns, proofFor, windowsDiffers, CLOSE_PCT } = await import(`${dist}/js/compare.js`);
const { sampleFpsRuns } = await import(`${dist}/js/sampleRuns.js`);
const { loadFpsRuns } = await import(`${dist}/js/store.js`);
const win = await import(`${dist}/js/winUpdates.js`);
const cap = await import(`${dist}/js/coolCap.js`);

const src = (...p) => readFileSync(resolve(...p), 'utf8').replace(/\r\n/g, '\n');
const core = (f) => src('src-tauri', 'core', 'src', f);
const en = src('src', 'i18n', 'en.ts');

let n = 0;
const base = (over = {}) => ({
  id: `t${++n}`, name: `Test ${n}`, date: `2026-12-0${(n % 9) + 1}T20:00:00Z`, game: 'cs2.exe',
  frames: 9000, seconds: 60, avgFps: 150, low1Fps: 100, low01Fps: 70,
  medianMs: 6.6, stutterSpikes: 10, spread: 0.3, gpuBusyShare: 0.95, vsyncShare: 0,
  diagnosis: { kind: 'gpu', title: 'x', detail: 'x', rough: false },
  throttle: { nvSamples: 60, nvThermal: 0, nvPowerCap: 0, nvBattery: 0, nvPowerCable: 0, amdHotspotMax: null, gpuTempMax: 75, gpuUseAvg: 98 },
  throttleNotes: [],
  tags: { preset: null, driver: '32.0.15.6094', fixes: [], windows: '26100.7462' },
  ...over,
});
const capped = (fps, low, over = {}) => base({
  avgFps: fps, low1Fps: low, spread: 0.05, gpuBusyShare: 0.6,
  diagnosis: { kind: 'cap', title: 'x', detail: 'x', rough: false },
  throttle: { ...base().throttle, gpuTempMax: 64, gpuUseAvg: 61 },
  ...over,
});

// --- 1. Anti-cheat ready check: reads only, costs nothing ---------------------
{
  const ac = core('anticheat.rs');
  assert.ok(ac.includes('never changes them') && ac.includes('never tell you to turn off Memory Integrity, VBS or Secure Boot'));
  assert.ok(!/turn (it )?off (Memory Integrity|VBS|Secure Boot)/i.test(ac.replace(/never tell you to turn off[^"]*/g, '')), 'never says to turn a protection off');
  const s = initialState();
  const row = s.scan.found.find((c) => c.area === 'Anti-cheat: FACEIT');
  assert.ok(row && row.penalty === 0 && row.status === 'warn', 'the sample row costs no points');
  assert.ok(row.tip.includes('never changes them'));
  assert.ok(src('src', 'mock.ts').includes("'Anti-cheat: FACEIT': \"Read from your installed apps and Windows' security status\""), 'the sample says where it read from');
  assert.ok(core('state.rs').includes('a if a.starts_with("Anti-cheat: ") => crate::anticheat::READY_SOURCE'));
  // The TPM is read only, from Windows' own security namespace.
  const wmi = src('src-tauri', 'src', 'platform', 'windows', 'wmi_reads.rs');
  assert.ok(wmi.includes('ROOT\\\\CIMV2\\\\Security\\\\MicrosoftTpm') && wmi.includes('Win32_Tpm'));
  const tpmFn = wmi.slice(wmi.indexOf('pub fn tpm'));
  const tpmBody = tpmFn.slice(0, tpmFn.indexOf('\n}\n'));
  assert.ok(tpmBody.includes('SELECT ') && !/exec_method|SetPhysicalPresence|ClearTpm|EnableTpm|DisableTpm/.test(tpmBody), 'the TPM is only read');
}

// --- 2. Fast path -------------------------------------------------------------
{
  assert.equal(fastPathText(undefined), null);
  assert.equal(fastPathText(NaN), null);
  assert.equal(fastPathText(1).level, 'good');
  assert.equal(fastPathText(0.996).level, 'good');
  assert.equal(fastPathText(0).level, 'bad');
  const nearAll = fastPathText(0.994);
  assert.ok(nearAll.text.includes('99%') && nearAll.level === 'some', 'never rounded up to 100%');
  const nearNone = fastPathText(0.006);
  assert.ok(nearNone.text.includes('only 1%') && nearNone.level === 'bad', 'never rounded down to 0%');
  assert.ok(fastPathText(0.3).text.includes('overlay'), 'mostly composed names the usual causes');

  const a = base({ fastPathShare: 1 });
  const b = base({ fastPathShare: 0.2 });
  const c = compareRuns(a, b);
  const line = c.lines.find((l) => l.label === 'Straight to the screen');
  assert.deepEqual([line.a, line.b, line.change, line.verdict], ['100%', '20%', '-80 points', 'worse']);
  assert.ok(c.warnings.some((w) => w.includes(`Most frames in ${b.name} went through`)));
  const close = compareRuns(base({ fastPathShare: 0.97 }), base({ fastPathShare: 1 })).lines.find((l) => l.label === 'Straight to the screen');
  assert.equal(close.verdict, 'close', 'a few points is too close to call');
  assert.ok(!compareRuns(base(), base({ fastPathShare: 1 })).lines.some((l) => l.label === 'Straight to the screen'), 'older tests have no line');

  const s = initialState();
  s.fpsRuns = [base({ fastPathShare: 0.3 })];
  const out = renderResults(s).value;
  assert.ok(out.includes('run-fast run-fast-bad'));
}

// --- 3. Windows update tracker ------------------------------------------------
{
  assert.ok(win.isWindowsVersion('26100.7623') && win.isWindowsVersion('19045'));
  assert.ok(!win.isWindowsVersion('2610.1') && !win.isWindowsVersion('26100.') && !win.isWindowsVersion(26100) && !win.isWindowsVersion('<b>'));
  assert.equal(win.knownUpdate('kb5074109').kind, 'slow');
  assert.equal(win.knownUpdate('KB5127648').kind, 'fix');
  assert.equal(win.knownUpdate('KB1'), undefined);
  for (const k of win.KNOWN_UPDATES) assert.ok(en.includes(`'${k.text}':`), `${k.kb} has words`);

  const a = base({ tags: { preset: null, driver: '1', fixes: [], windows: '26100.7462', windowsKb: 'KB5072033' } });
  const other = base({ game: 'witcher3.exe', tags: { preset: null, driver: '1', fixes: [], windows: '26100.7462' } });
  const b = base({ avgFps: 120, low1Fps: 80, tags: { preset: null, driver: '1', fixes: [], windows: '26100.7623', windowsKb: 'KB5074109' } });
  const runs = [a, other, b];
  const ch = win.windowsChangeSince(runs, b);
  assert.deepEqual([ch.before.id, ch.from, ch.to, ch.kb], [a.id, '26100.7462', '26100.7623', 'KB5074109'], 'skips other games');
  assert.ok(win.windowsChangeText(ch).includes('15 to 20 fps'), 'a known slow update says what players reported');
  assert.equal(win.windowsChangeSince(runs, a), null, 'nothing before the first test');
  assert.equal(win.windowsChangeSince([a, base({ tags: { ...a.tags } })], a), null);
  const same = base({ tags: { ...a.tags } });
  assert.equal(win.windowsChangeSince([a, same], same), null, 'same build: no line');
  const sameKb = base({ tags: { ...b.tags, windowsKb: 'KB5072033' } });
  assert.equal(win.windowsChangeSince([a, sameKb], sameKb).kb, undefined, 'an update listed on both tests is not named');

  assert.deepEqual(win.windowsChangedSinceLastTest(runs, '26100.7700'), { game: 'cs2.exe', from: '26100.7623', to: '26100.7700' });
  assert.equal(win.windowsChangedSinceLastTest(runs, '26100.7623'), null);
  assert.equal(win.windowsChangedSinceLastTest(runs, undefined), null);
  assert.equal(win.windowsChangedSinceLastTest([base({ tags: { preset: null, driver: '1', fixes: [] } })], '26100.7700'), null, 'older tests without a build');

  // Compare: same settings, new Windows, slower: Windows is named, and the
  // safe next steps. Never "remove the update".
  assert.ok(windowsDiffers(a, b));
  const c = compareRuns(a, b);
  assert.ok(c.summary.startsWith('cs2.exe ran 20% slower after Windows changed from 26100.7462 to 26100.7623'), c.summary);
  assert.ok(c.settings.includes('Windows: 26100.7462 → 26100.7623'));
  assert.ok(c.warnings.some((w) => w.includes('newer graphics driver') && w.includes('release health')));
  assert.ok(c.warnings.some((w) => w.startsWith('KB5074109: ')));
  // Faster, or the person's settings changed too: the usual summary.
  assert.ok(!compareRuns(b, a).summary.includes('slower after Windows'));
  const tweaked = { ...b, tags: { ...b.tags, preset: 'maxfps' } };
  assert.ok(!compareRuns(a, tweaked).summary.includes('slower after Windows'));
  assert.ok(compareRuns(a, tweaked).warnings.some((w) => w.includes('Windows updated between the tests')));
  // Keep or Revert can't judge across a Windows change, and says why.
  assert.equal(proofFor(a, b).verdict, 'unfair');
  const s = initialState();
  s.fpsRuns = [a, b];
  s.compare = { a: a.id, b: b.id };
  s.pc.windows = '26100.7623';
  let out = renderResults(s).value;
  assert.ok(out.includes('a change in fps may come from Windows'), 'Keep or Revert names Windows');
  assert.ok(out.includes('run-new-windows') && !out.includes('run-windows-now'));
  s.pc.windows = '26100.7700';
  out = renderResults(s).value;
  assert.ok(out.includes('run-windows-now') && out.includes('Test it again'));
  assert.ok(renderHome(s).value.includes('fps-windows'));
  // Nothing in the tracker pauses, removes or installs updates.
  const code = [src('src', 'winUpdates.ts'), core('winver.rs'), en.slice(en.indexOf("'winup.changed'"), en.indexOf("'cool.title'"))].join('\n');
  assert.ok(!/uninstall|pause updates|wusa|remove (the|this) update/i.test(code.replace(/never pauses, blocks, removes or installs/g, '').replace(/never pauses or removes/g, '')), 'never offers to remove an update');
  assert.ok(en.includes('TweakHawk never pauses or removes updates.'));
  const { buildReport } = await import(`${dist}/js/report.js`);
  const rs = initialState();
  assert.ok(buildReport(rs).includes('Windows: Windows 11 Home 24H2 (build 26100.7623)'), 'Copy my report has the build');
  rs.pc.windows = 'not a build';
  assert.ok(buildReport(rs).includes('Windows: Windows 11 Home 24H2\n'));

  // Saved tests keep a good build and update name, and drop broken ones.
  const raw = structuredClone(b);
  const bad = structuredClone(a);
  bad.id = 'bad';
  bad.tags.windows = '<img src=x>';
  bad.tags.windowsKb = 'KB12;rm';
  raw.tags.windowsKb = 'kb5074109';
  localStorage.setItem('frameforge.fpsRuns', JSON.stringify([raw, bad]));
  const [x, y] = loadFpsRuns();
  assert.deepEqual([x.tags.windows, x.tags.windowsKb], ['26100.7623', 'KB5074109']);
  assert.deepEqual([y.tags.windows, y.tags.windowsKb], [undefined, undefined]);
  localStorage.removeItem('frameforge.fpsRuns');

  // Rust side: the tag is saved and an update between tests is unfair.
  const runsRs = core('runs.rs');
  assert.ok(runsRs.includes('a_windows_update_between_tests_is_unfair'));
  const fpsTest = src('src-tauri', 'src', 'platform', 'windows', 'fps_test.rs');
  assert.ok(fpsTest.includes('recv_timeout(Duration::from_secs(3))') && fpsTest.includes('recv_timeout(Duration::from_secs(5))'), 'the update list never holds up a test for long');
}

// --- 4. Cool and quiet cap ----------------------------------------------------
{
  assert.ok(!cap.isCapped(base()), 'GPU limited is not a cap');
  assert.ok(cap.isCapped(capped(100, 95)));
  assert.ok(cap.isCapped(base({ diagnosis: { kind: 'vsync', title: 'x', detail: 'x', rough: false } })));
  assert.ok(cap.isCapped(base({ spread: 0.05, diagnosis: { kind: 'mixed', title: 'x', detail: 'x', rough: false } })));
  assert.ok(!cap.isCapped(base({ spread: 0.2, diagnosis: { kind: 'mixed', title: 'x', detail: 'x', rough: false } })));
  assert.ok(cap.isCapped(base({ spread: 0.05, diagnosis: { kind: 'unknown', title: 'x', detail: 'x', rough: false }, throttle: { ...base().throttle, gpuUseAvg: 60 } })));
  assert.ok(!cap.isCapped(base({ spread: 0.05, diagnosis: { kind: 'unknown', title: 'x', detail: 'x', rough: false }, throttle: { ...base().throttle, gpuUseAvg: null } })), 'no reading: not sure');

  // No capped test yet: a cap to try, a little above the 1% low.
  const b0 = base({ avgFps: 160, low1Fps: 100 });
  let c = cap.coolCapFor([b0]);
  assert.deepEqual([c.kind, c.suggest], ['try', 110]);
  // The 1% low is close to the average already: a cap saves next to nothing.
  assert.equal(cap.coolCapFor([base({ avgFps: 110, low1Fps: 100 })]), null);
  assert.equal(cap.coolCapFor([]), null);
  assert.equal(cap.coolCapFor([capped(100, 95)]), null, 'only capped tests: nothing to hold them to');

  // A smooth cap: the lowest smooth one wins, with heat and use.
  const smooth120 = capped(120, 99);
  const smooth110 = capped(110, 98);
  const rough90 = capped(90, 80);
  c = cap.coolCapFor([b0, smooth120, rough90, smooth110]);
  assert.equal(c.kind, 'best');
  assert.equal(c.check.fps, 110);
  assert.deepEqual([c.check.temp, c.check.use], [[75, 64], [98, 61]]);
  let out = coolCapPanel([b0, smooth120, rough90, smooth110]).value;
  assert.ok(out.includes('A 110 fps cap kept cs2.exe as smooth as uncapped') && out.includes('down from 75 °C') && out.includes('quieter fans'));
  assert.ok(out.includes('cool-best'));
  // Input lag clearly worse: not smooth.
  assert.equal(cap.checkCap(base({ inputLagMs: 20 }), capped(120, 99, { inputLagMs: 40 })).smooth, false);
  assert.equal(cap.checkCap(base({ inputLagMs: 20 }), capped(120, 99, { inputLagMs: 21 })).smooth, true);

  // Every cap made it less smooth: the highest one, and a higher one to try.
  c = cap.coolCapFor([b0, rough90]);
  assert.deepEqual([c.kind, c.check.fps, c.next], ['tooLow', 90, 100]);
  out = coolCapPanel([b0, rough90]).value;
  assert.ok(out.includes('A 90 fps cap made cs2.exe less smooth') && out.includes('around 100 fps'));
  c = cap.coolCapFor([b0, capped(140, 80)]);
  assert.deepEqual([c.kind, c.next], ['tooLow', null], 'no higher cap left to try');
  assert.ok(coolCapPanel([b0, capped(140, 80)]).value.includes('smoothest uncapped'));

  // A "cap" at the game's own fps isn't a cap; other games and drivers don't count.
  assert.equal(cap.coolCapFor([b0, capped(158, 99)]).kind, 'try');
  c = cap.coolCapFor([b0, capped(110, 98, { game: 'witcher3.exe' })]);
  assert.deepEqual([c.kind, c.game], ['try', 'cs2.exe'], 'a game with only capped tests is skipped for one with something to say');
  c = cap.coolCapFor([b0, base({ game: 'witcher3.exe', avgFps: 200, low1Fps: 100 })]);
  assert.equal(c.game, 'witcher3.exe', 'the most recently tested game comes first');
  assert.equal(cap.coolCapFor([b0, capped(110, 98, { tags: { ...base().tags, driver: '2' } })]).kind, 'try');
  assert.equal(cap.coolCapFor([b0, capped(110, 98, { frameGen: 'seen', shownFps: 110, shownLow1Fps: 98 })]).kind, 'try', 'frame generation in only one');
  // Frame generation in both: what reached the screen counts.
  const fg = base({ avgFps: 200, low1Fps: 60, frameGen: 'seen', renderedFps: 100, shownFps: 200, shownLow1Fps: 120 });
  c = cap.coolCapFor([fg]);
  assert.deepEqual([c.kind, c.suggest], ['try', 135]);
  // A cap that would take the game's own fps under 60: no suggestion.
  assert.equal(cap.coolCapFor([{ ...fg, renderedFps: 80, shownFps: 160, avgFps: 160, shownLow1Fps: 100 }]), null);
  assert.equal(cap.coolCapFor([{ ...fg, renderedFps: undefined }]), null, 'frame generation without the real fps: no guess');

  // The sample preview shows a cap to try for its newest game.
  const s = initialState();
  out = renderResults(s).value;
  // The newest sample game makes only 52 fps itself, so no cap for it: the
  // cs2 tests get the line.
  assert.ok(out.includes('Cool and quiet') && out.includes('cool-try') && out.includes('Want cs2.exe to run cooler') && out.includes('Try capping it at 110 fps'));
  assert.ok(out.includes('keep any cap at least 3 fps under your screen'));
  assert.ok(CLOSE_PCT > 0);
}

// --- 5. Plain words: no long dashes in anything new ---------------------------
{
  const keys = en.split('\n').filter((l) => /'(cool|winup|results\.fast|compare\.(fastPath|windows|pct|points)|proof\.windows|home\.results\.windows)/.test(l));
  assert.ok(keys.length >= 20);
  for (const l of keys) assert.ok(!l.includes('—') && !l.includes('–'), `no long dash: ${l}`);
  const ac = core('anticheat.rs');
  assert.ok(!ac.includes('— ') && !/"[^"]*—[^"]*"/.test(ac.replace(/plain_name[\s\S]*?\n}\n/, '')), 'no long dash in anti-cheat words');
}

console.log('four ideas: all passed');
