import assert from 'node:assert/strict';
globalThis.localStorage = { getItem: () => null, setItem() {}, removeItem() {} };
const dist = process.argv[2];
const { initialState } = await import(`${dist}/js/mock.js`);
const { renderResults } = await import(`${dist}/js/views/results.js`);
const { renderPresets } = await import(`${dist}/js/views/presets.js`);
const { renderSettings } = await import(`${dist}/js/views/settings.js`);
const { renderHome } = await import(`${dist}/js/views/home.js`);
const { renderPorts, usbChanges } = await import(`${dist}/js/views/ports.js`);
const { renderFixes } = await import(`${dist}/js/views/fixes.js`);
const { sampleUsb } = await import(`${dist}/js/sampleUsb.js`);

const s = initialState();
let out = renderResults(s).value;
assert.ok(out.includes('Real fps test') && out.includes('Before and after'));
s.real = true;
out = renderResults(s).value;
assert.ok(out.includes('Open tools folder') && !out.includes('Before and after'));
s.presentMon = { found: 'PresentMon-2.6.0-x64.exe', folder: 'C:\\x' };
s.fpsRuns = [
  { id: 'r1', name: 'Baseline', date: '2026-11-24T10:00:00Z', game: 'cs2.exe', frames: 6000, seconds: 60, avgFps: 140.4, low1Fps: 80.2, low01Fps: 60 },
  { id: 'r2', name: 'After Most fps', date: '2026-11-24T11:00:00Z', game: 'cs2.exe', frames: 7000, seconds: 60, avgFps: 160.6, low1Fps: 95.1, low01Fps: 70 },
];
s.drafts.fpsGame = '<script>x</script>';
out = renderResults(s).value;
assert.ok(out.includes('Run test') && out.includes('Compare two tests') && out.includes('161 fps'));
assert.ok(!out.includes('<script>x'), 'typed text is escaped');

s.real = false;
s.settings.profiles = [{ exe: 'cs2.exe', preset: 'maxfps', gameMode: true }];
s.activeProfile = 'cs2.exe';
out = renderPresets(s).value;
assert.ok(out.includes('Game profiles') && out.includes('cs2.exe') && out.includes('Running') && out.includes('and Game mode'));
assert.ok(!out.includes('profile-gpu-'), 'no graphics card switch on a one-GPU PC');
s.twoGpus = true;
s.settings.profiles[0].graphicsCard = true;
out = renderPresets(s).value;
assert.ok(out.includes('data-key="profile-gpu-cs2.exe"') && out.includes('Most fps, Game mode and the graphics card'), 'two GPUs: the switch shows');
// A card TweakHawk can't set driver presets on (Intel Arc): profiles still
// show for the graphics card switch, without preset buttons.
s.real = true;
const canApplyWas = s.presets.canApply;
s.presets.canApply = false;
out = renderPresets(s).value;
assert.ok(out.includes('Game profiles') && out.includes('data-key="profile-gpu-cs2.exe"'), 'profiles show without driver presets');
assert.ok(!out.includes('profile-preset-') && out.includes('Game mode and the graphics card'), 'no preset buttons or preset name');
s.twoGpus = false;
out = renderPresets(s).value;
// One GPU and no driver presets: a profile can still turn on Game mode and
// the Compatibility settings, so the group stays, without the card switch.
assert.ok(out.includes('Game profiles') && out.includes('data-key="profile-fso-cs2.exe"') && !out.includes('profile-gpu-'), 'profiles still show for Game mode and compatibility settings');
s.presets.canApply = canApplyWas;
s.real = false;
out = renderSettings(s).value;
assert.ok(out.includes('Check my PC when the app opens'), 'Settings opens on General');
assert.ok(out.includes('data-key="area-sample"'), 'sample PCs listed in the preview');
s.settingsArea = 'pc';
out = renderSettings(s).value;
assert.ok(out.includes('Copy my report') && out.includes('TweakHawk 0.1.0-beta.5.2 preview') && !out.includes('Language'));
s.real = true;
s.settingsArea = 'sample';
out = renderSettings(s).value;
assert.ok(!out.includes('data-key="area-sample"') && out.includes('id="set-general"'), 'no sample PCs in the real app');
s.settingsArea = 'gameMode';
out = renderSettings(s).value;
const calmRow = out.slice(out.indexOf('Calm background apps'));
assert.ok(calmRow.includes('efficiency mode') && !out.includes('Not built yet'), 'calming is a real switch now');
assert.ok(!/data-key="set-gameModeCalmApps"[^>]*disabled/.test(out), 'and it can be switched');
// Undo all greys out during a check (the action ignores it then).
s.settingsArea = 'safety';
s.busy = null;
s.scan.phase = 'done';
const undoBtn = () => renderSettings(s).value.match(/<button[^>]*data-key="undo"[^>]*>/)[0];
assert.ok(!undoBtn().includes('aria-disabled'), 'Undo all can be pressed');
s.scan.phase = 'running';
assert.ok(undoBtn().includes('aria-disabled="true"'), 'but not during a check');
s.scan.phase = 'done';
s.settingsArea = 'general';
s.real = false;

// Home counts the same safe fixes as the Fixes plan: not "Startup apps" with
// no app ticked, and one fix is "1 safe fix".
{
  const f = initialState();
  const lead = () => renderHome(f).value.match(/data-key="home-fixes">([^<]*)</)[1];
  const startup = { id: 'startup', title: 'Turn off startup apps', why: 'w', risk: 'safe', undoable: true, needsAdmin: false, infoOnly: false, gain: 4, selected: true,
    apps: [{ id: 'HKCU:\\Run|A', name: 'A', command: '', needsAdmin: false, usuallySafe: true, selected: false }] };
  const power = { id: 'power', title: 'Power plan', why: 'w', risk: 'safe', undoable: true, needsAdmin: false, infoOnly: false, gain: 5, selected: true };
  f.fixes = [power, startup];
  f.lastScan.score = 50;
  assert.equal(lead(), 'Review 1 safe fix', 'no app ticked: Startup apps not counted');
  const plan = renderFixes(f).value;
  assert.ok(plan.includes('>1 fix<'), 'the Fixes plan says the same');
  startup.apps[0].selected = true;
  assert.equal(lead(), 'Review 2 safe fixes');
}

// Home in the real app: the graphics card box shows only once Windows counts it.
{
  const h = initialState();
  h.real = true;
  h.showHomeMore = true; // the live numbers sit under More details
  h.live.cpu = [12]; h.live.ramUsed = [6.1]; h.live.ramTotal = 16; h.live.gpu = []; h.live.gpuTemp = []; h.live.cpuTemp = [];
  let home = renderHome(h).value;
  assert.ok(home.includes('data-live="cpu"') && !home.includes('data-live="gpu"'), 'no GPU box before a reading');
  h.live.gpu = [57.6];
  home = renderHome(h).value;
  assert.ok(home.includes('data-live="gpu"') && home.includes('>58<'), 'real GPU use on Home');
  assert.ok(!home.includes('data-live="temp"'), 'no made-up CPU heat in the real app');
  assert.ok(!home.includes('data-live="gputemp"'), 'no GPU heat before the driver reports it');
  h.live.gpuTemp = [64.6];
  home = renderHome(h).value;
  assert.ok(home.includes('data-live="gputemp"') && home.includes('Graphics card heat'), 'real GPU heat on Home');
  // CPU heat only while a monitor app shares it, named after that app.
  h.live.cpuTemp = [61.2]; h.live.cpuTempFrom = 'HWiNFO';
  home = renderHome(h).value;
  assert.ok(home.includes('data-live="temp"') && home.includes('CPU heat') && home.includes('from HWiNFO'), 'CPU heat says where it came from');
  // Before and after: never the sample fps in the real app, only real tests.
  h.fpsRuns = [];
  home = renderHome(h).value;
  assert.ok(home.includes('Before &amp; After FPS') && home.includes('No tests yet') && !home.includes('sample numbers') && !home.includes('fps-badge'), 'an empty fps card before a real test');
  h.fpsRuns = [{ date: '2026-11-24T10:00:00Z', game: 'cs2.exe', frames: 6000, seconds: 60, avgFps: 140.4, low1Fps: 80, low01Fps: 60 }];
  home = renderHome(h).value;
  assert.ok(home.includes('<span class="fps-after">140</span> <span class="card-unit">fps') && home.includes('cs2.exe, one test so far'), 'one real test');
  assert.ok(!home.includes('fps-badge') && !home.includes('smooth-line'), 'one test: nothing to compare');
  h.fpsRuns.push({ date: '2026-11-24T11:00:00Z', game: 'valorant.exe', frames: 6000, seconds: 60, avgFps: 200, low1Fps: 90, low01Fps: 70 },
    { date: '2026-11-24T12:00:00Z', game: 'cs2.exe', frames: 7000, seconds: 60, avgFps: 161, low1Fps: 95, low01Fps: 70 });
  home = renderHome(h).value;
  assert.ok(home.includes('cs2.exe, your first test and your latest') && home.includes('fps-badge fps-up') && home.includes('+15%') && home.includes('smooth-line'), 'first and latest of the same game');
  assert.ok(!home.includes('sample numbers'), 'real tests are never called samples');
  h.fpsRuns.push({ date: '2026-11-24T13:00:00Z', game: 'cs2.exe', frames: 7000, seconds: 60, avgFps: 143, low1Fps: 95, low01Fps: 70 });
  home = renderHome(h).value;
  assert.ok(home.includes('fps-badge fps-same') && home.includes('+2%'), 'under 3% is about the same, not green');
  h.fpsRuns.push({ date: '2026-11-24T14:00:00Z', game: 'cs2.exe', frames: 7000, seconds: 60, avgFps: 120, low1Fps: 70, low01Fps: 50 });
  home = renderHome(h).value;
  assert.ok(home.includes('fps-badge fps-down') && home.includes('-15%') && home.includes('Fewer fps than your first test'), 'a drop is said plainly, from 140.4 not 140, as Results says it');

  // Game mode switch while busy: aria-disabled, so it keeps focus.
  h.busy = 'gameMode';
  home = renderHome(h).value;
  const gm = home.slice(home.indexOf('data-key="gm"'), home.indexOf('>', home.indexOf('data-key="gm"')));
  assert.ok(gm.includes('aria-disabled="true"') && !/\sdisabled/.test(gm), 'busy switch keeps focus');
  h.busy = null;
  home = renderHome(h).value;
  assert.ok(!home.slice(home.indexOf('data-key="gm"'), home.indexOf('>', home.indexOf('data-key="gm"'))).includes('disabled'), 'not busy: a normal switch');
}
// Driver panel: each setting with its value now, choices, the suggestion,
// Put back on changed rows, escaping, and nothing for a card it can't set.
{
  const { sampleDriverPanel } = await import(`${dist}/js/sampleDriver.js`);
  const d = initialState();
  let o = renderPresets(d).value;
  assert.ok(o.includes('NVIDIA Control Panel, one by one') && o.includes('Power management mode') && o.includes('Shader Cache Size'), 'the NVIDIA panel shows');
  assert.ok(o.includes('Now: Normal (driver default)') && o.includes('141 fps') && o.includes('Suggested'), 'value now, the cap and the suggestion');
  assert.ok(o.includes('data-arg="nv-power:max"') && !o.includes('putBackDriver'), 'choices, and no Put back before a change');
  assert.ok(o.includes('Preview only. Picking a choice'), 'the preview says nothing changes');
  d.driver.panel.rows[0].changed = true;
  d.driver.panel.rows[0].why = '<img src=x onerror=alert(1)>';
  o = renderPresets(d).value;
  assert.ok(o.includes('data-action="putBackDriver" data-arg="nv-power"') && o.includes('Changed'), 'a changed row can be put back');
  assert.ok(!o.includes('<img src=x'), 'driver text is escaped');
  d.driver.panel = sampleDriverPanel('amd', 165);
  o = renderPresets(d).value;
  assert.ok(o.includes('AMD Software, one by one') && o.includes('Radeon Enhanced Sync') && o.includes('162 fps'), 'the AMD panel shows');
  d.driver.panel.rows[2].supported = false;
  o = renderPresets(d).value;
  assert.ok(!o.includes('data-arg="amd-boost:on"'), 'no choices for a setting the card lacks');
  d.real = true;
  d.presets.canApply = false;
  assert.ok(!renderPresets(d).value.includes('one by one'), 'no panel on a card TweakHawk cannot set');
  d.presets.canApply = true;
  d.driver = { phase: 'running', panel: null, error: '', busyKey: '' };
  assert.ok(renderPresets(d).value.includes('Reading your driver settings'), 'reading shows');
  d.driver = { phase: 'done', panel: null, error: 'NVAPI_ERROR', busyKey: '' };
  assert.ok(renderPresets(d).value.includes('read them: NVAPI_ERROR'), 'a failed read says so');
  {
    const failed = sampleDriverPanel('nvidia', 144);
    failed.problem = "TweakHawk couldn't read NVIDIA Control Panel: NVAPI_ERROR.";
    for (const r of failed.rows) { r.now = undefined; r.nowText = "Couldn't read it"; }
    d.driver = { phase: 'done', panel: failed, error: '', busyKey: '' };
    const f = renderPresets(d).value;
    assert.ok(!f.includes('match what TweakHawk suggests'), 'no match count when nothing could be read');
    assert.ok(f.includes('NVAPI_ERROR'), 'the read problem shows');
  }
  const intel = sampleDriverPanel('intel', 60);
  assert.equal(intel.rows.length, 0);
  assert.ok(intel.problem.includes('NVIDIA and AMD'));
}

// Startup apps with the same name: each its own switch, with its command.
{
  const f = initialState();
  const startup = f.fixes.find((x) => x.id === 'startup');
  startup.selected = true;
  startup.apps = [
    { id: 'HKCU|Updater', name: 'Updater', command: 'C:\\Users\\a\\updater.exe', needsAdmin: false, usuallySafe: false, selected: false },
    { id: 'HKLM32|Updater', name: 'Updater', command: '<b>C:\\x86\\updater.exe</b>', needsAdmin: true, usuallySafe: false, selected: false },
  ];
  const o = renderFixes(f).value;
  assert.ok(o.includes('data-arg="HKCU|Updater"') && o.includes('data-arg="HKLM32|Updater"'), 'one switch per place');
  assert.ok(o.includes('data-key="app-HKCU|Updater"') && o.includes('data-key="app-HKLM32|Updater"'), 'focus keys differ too');
  assert.ok(o.includes('C:\\Users\\a\\updater.exe') && o.includes('&lt;b&gt;C:'), 'commands show, escaped');
}

// USB ports: badges, what changed after Refresh, empty PC, escaping.
{
  const u = initialState();
  let o = renderPorts(u).value;
  assert.ok(o.includes('Right port') && o.includes('Move it') && o.includes('1 to move'), 'sample shows both badges');
  assert.ok(o.includes('through USB2.1 Hub') && o.includes('What Windows can&#39;t tell'));
  assert.ok(o.includes('Busy: Logitech BRIO (webcam)'), 'busy controller named');
  u.usb.before = sampleUsb(false);
  u.usb.report = sampleUsb(true);
  o = renderPorts(u).value;
  assert.ok(o.includes('Moved. It was &quot;Move it&quot;, now &quot;Right port&quot;') && o.includes('All in good ports'), 'refresh says what changed');
  assert.ok(!o.includes('role="status"'), 'no live region inside the redrawn page');
  const said = usbChanges(u);
  assert.equal(said.length, 1);
  assert.ok(said[0].endsWith('Moved. It was "Move it", now "Right port".'), 'the move is given to the announcer as plain text');
  // Between two hubs with the same name, same port number: still a move.
  u.usb.before = sampleUsb(false);
  u.usb.report = sampleUsb(false);
  u.usb.report.devices[1].place = u.usb.report.devices[1].place.replace('5&HUB', '5&OTHERHUB');
  assert.ok(renderPorts(u).value.includes('Moved to another port. Same result as before.'), 'a move between same-named hubs shows');
  u.usb.report = sampleUsb(false);
  assert.ok(!renderPorts(u).value.includes('port-change'), 'no move, no message');
  assert.deepEqual(usbChanges(u), [], 'and nothing to announce');
  // Two of the same model with new ids: can't tell which is which, so say nothing.
  u.usb.report = sampleUsb(true);
  u.usb.report.devices.push({ ...u.usb.report.devices[1], id: 'USB\\VID_1532&PID_0084\\7&9&0&6', place: 'x#6' });
  assert.ok(!renderPorts(u).value.includes('port-change'), 'two of one model: no guess');
  u.usb.report = { devices: [], controllers: [] };
  o = renderPorts(u).value;
  assert.ok(o.includes('No USB mouse or keyboard found'));
  u.usb.report = sampleUsb();
  u.usb.report.devices[0].name = '<img src=x onerror=alert(1)>';
  o = renderPorts(u).value;
  assert.ok(!o.includes('<img src=x'), 'device names are escaped');
  u.usb = { phase: 'running', report: null, before: null, checkedAt: '', error: '' };
  o = renderPorts(u).value;
  assert.ok(o.includes('Looking') && o.includes('skeleton'));
  // The first look failed: the error and Refresh, no loading row forever.
  u.usb = { phase: 'idle', report: null, before: null, checkedAt: '', error: 'Windows didn\'t list its devices (code 3).' };
  o = renderPorts(u).value;
  assert.ok(o.includes('Couldn&#39;t look at the USB ports') && o.includes('Press Refresh to try again'), 'the error shows');
  assert.ok(o.includes('data-action="checkPorts"') && !o.includes('aria-disabled'), 'Refresh can be pressed');
  assert.ok(!o.includes('skeleton'), 'no loading row after a failed first look');
  // Not looked yet: the loading row, as the look starts on its own.
  u.usb = { phase: 'idle', report: null, before: null, checkedAt: '', error: '' };
  assert.ok(renderPorts(u).value.includes('skeleton'));
}

// --- Plain words first: raw registry values and GUIDs wait under Technical details
{
  const { plainValue, looksTechnical } = await import(`${dist}/js/plainValues.js`);
  assert.equal(plainValue('Balanced (381b4222-f694-41f0-9685-ff5bb260df2e)'), 'Balanced');
  assert.equal(plainValue('On (1)'), 'On');
  assert.equal(plainValue('60 Hz'), '60 Hz');
  assert.ok(looksTechnical('AppCaptureEnabled: 0') && looksTechnical('MouseSpeed: "1"') && looksTechnical('"SwapEffectUpgradeEnable=1;"'));
  assert.ok(!looksTechnical('Off') && !looksTechnical("Didn't work, nothing changed") && !looksTechnical('Your own driver settings'));
  const st = initialState();
  st.settingsArea = 'history';
  st.changes = (await import(`${dist}/js/mock.js`)).sampleChanges;
  const hist = renderSettings(st).value;
  assert.ok(hist.includes('Your setting') && hist.includes('Technical details'), 'History shows plain words first');
  assert.ok(hist.includes('AppCaptureEnabled: 0'), 'the raw value is still there, behind the toggle');
  // A plain label with a colon (background apps) stays in view.
  assert.ok(!looksTechnical('Discord: on') && !looksTechnical('Discord: off'), 'plain app labels are not technical');
  assert.ok(looksTechnical('GlobalUserDisabled: 1') && looksTechnical('Start_TrackDocs: 0'), 'registry names still are');
}

// --- Fixes: manual steps say so, and the browser preview's Apply button says where it works
{
  const st = initialState();
  const manual = st.fixes.filter((f) => f.infoOnly);
  assert.ok(manual.length > 0, 'the mock has manual steps');
  const out = renderFixes(st).value;
  const metas = [...out.matchAll(/<p class="row-meta">([\s\S]*?)<\/p>/g)].map((m) => m[1]);
  const manualMetas = metas.filter((m) => m.includes('Manual step · Done outside TweakHawk'));
  assert.equal(manualMetas.length, manual.length, 'every manual step is marked');
  for (const m of manualMetas) assert.ok(!m.includes('Can undo') && !m.includes('Needs admin'), 'no Undo or admin on a manual step');
  st.fixes.find((f) => !f.infoOnly && f.gain > 0).selected = true; // the plan card shows once a fix is picked
  assert.ok(!st.real && renderFixes(st).value.includes('Apply fixes (Windows app only)'), 'the preview Apply label');
}

// --- What will this change: raw values sit under Technical details, no stray comma
{
  const { previewList } = await import(`${dist}/js/components/preview.js`);
  const pv = previewList('x', [{ setting: 'Power plan', place: 'powercfg', now: 'Balanced (381b4222-f694-41f0-9685-ff5bb260df2e)', new: 'High performance (8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c)' }]).value;
  assert.ok(pv.includes('<details class="tech">'), 'Technical details are there');
  assert.ok(pv.includes('after:') && !pv.includes(', after:') && !/>\s*,\s*</.test(pv), 'no stray comma');
  assert.ok(pv.includes('Balanced') && pv.includes('381b4222-f694-41f0-9685-ff5bb260df2e'), 'plain word first, GUID behind the toggle');
}

console.log('view tests pass');
