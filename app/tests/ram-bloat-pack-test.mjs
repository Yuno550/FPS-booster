// Dec 10: the RAM bloat pack. The Bloatware Radar (read only), keeping noisy
// preinstalled Store apps from the background, browsers that close fully,
// apps that don't reopen after sign-in, and a read-only Xbox mode row. The
// rules, Undo plan and safety lists are tested in frameforge-core; this
// checks the screens, the browser preview and the script say and do the same.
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
const { initialState, sampleChecks, sampleFixes, sampleNoise, scoreFrom } = await import(`${dist}/js/mock.js`);
const { renderHome } = await import(`${dist}/js/views/home.js`);
const { renderFixes, restartBadge } = await import(`${dist}/js/views/fixes.js`);
const { bloatRadar } = await import(`${dist}/js/components/bloatRadar.js`);
const { fixName } = await import(`${dist}/js/compare.js`);
const { REVERTABLE_FIXES } = await import(`${dist}/js/applySafety.js`);
const { LISTED_FIXES, SETTLES_AT_ONCE } = await import(`${dist}/js/fixResults.js`);
const { FIX_AREAS } = await import(`${dist}/js/format.js`);
const { t } = await import(`${dist}/js/i18n/index.js`);

const core = (f) => readFileSync(resolve('src-tauri', 'core', 'src', f), 'utf8').replace(/\r\n/g, '\n');
const rules = core('rules.rs');
const bloat = core('bloat.rs');
const state = core('state.rs');
const parse = core('parse.rs');
const win = (f) => readFileSync(resolve('src-tauri', 'src', 'platform', 'windows', f), 'utf8').replace(/\r\n/g, '\n');
const fixesRs = win('fixes.rs');
const packagesRs = win('packages.rs');
const ps = readFileSync(resolve('..', 'fps-booster.ps1'), 'utf8').replace(/\r\n/g, '\n');
const page = (h) => h.value.replace(/&#39;/g, "'").replace(/&amp;/g, '&').replace(/&quot;/g, '"').replace(/&gt;/g, '>').replace(/&lt;/g, '<');

const IDS = ['store-bg-deny', 'browser-bg', 'restart-apps'];
const AREAS = ['Preinstalled apps', 'Store apps in background', 'Browsers in background', 'Restart apps', 'Xbox mode'];

// --- 1. The rows: info only, no points, same words and how: as the app -------
{
  for (const area of AREAS) {
    const c = sampleChecks.find((x) => x.area === area);
    assert.ok(c, `${area} row in the preview`);
    assert.equal(c.status, 'info');
    assert.equal(c.penalty, 0, `${area} costs no points`);
    assert.ok(c.source && (state.includes(c.source) || bloat.includes(c.source)), `${area} says how it was checked, as the app does`);
    assert.ok(!/fps|frame/i.test(`${c.detail} ${c.tip ?? ''}`), `${area}: no fps claim`);
    if (c.tip) assert.ok(rules.includes(c.tip) || area === 'Xbox mode', `${area} tip matches the app`);
  }
  const without = sampleChecks.filter((c) => !AREAS.includes(c.area));
  assert.equal(scoreFrom(sampleChecks), scoreFrom(without), 'never costs points');
  const radar = sampleChecks.find((c) => c.area === 'Preinstalled apps');
  assert.ok(radar.tip.includes('TweakHawk never removes apps'));
  const xbox = sampleChecks.find((c) => c.area === 'Xbox mode');
  assert.equal(xbox.state.kind, 'unknown', "Windows doesn't say, so it's never guessed");
  assert.ok(xbox.tip.includes('Settings > Gaming > Xbox mode') && xbox.tip.includes('never turns hidden Windows features on or off'));
  assert.ok(rules.includes(xbox.tip.replace('Settings > Gaming > Xbox mode', '{place}')), 'Xbox mode tip matches the app');
  assert.ok(!sampleFixes.some((f) => /xbox mode/i.test(f.title)), 'Xbox mode is never a fix');
}

// --- 2. The radar: read only, escaped, one allowlisted Settings button -------
{
  const s = { ...initialState(), showHomeMore: true };
  const o = page(renderHome(s));
  const at = o.indexOf(t('home.bloat.list'));
  assert.ok(at > 0, 'radar on the Background noise card');
  const radar = o.slice(at);
  for (const b of sampleNoise().bloat) {
    assert.ok(radar.includes(b.name) && radar.includes(b.what), `${b.name} listed with what it does`);
    if (b.running) assert.ok(radar.includes(t('home.bloat.ram', { ram: String(b.ramMb) })), 'live RAM shown');
    const entry = bloat.match(new RegExp(`k\\("${b.id.replace(/\./g, '\\.')}", "([^"]+)", "([^"]+)"`));
    assert.ok(entry && entry[1] === b.name && entry[2] === b.what.replaceAll("'", "'"), `same words as bloat.rs: ${b.id}`);
  }
  assert.ok(radar.includes(t('home.bloat.idle')), 'idle apps say so');
  assert.ok(radar.includes('data-action="openInstalledApps"'), 'opens Installed apps');
  assert.ok(!/data-action="(uninstall|remove)/i.test(o), 'no uninstall button');
  assert.ok(t('home.bloat.note').includes('TweakHawk never removes apps'));

  // Nothing found: no section.
  assert.equal(bloatRadar([]).value, '');
  assert.equal(bloatRadar(undefined).value, '');
  // Names from Windows are escaped.
  const esc = bloatRadar([{ id: 'x', name: '<img src=x onerror=alert(1)>', what: '"&<', running: true, ramMb: 5, backgroundBlocked: true }]).value;
  assert.ok(!esc.includes('<img') && esc.includes('&lt;img'), 'name escaped');
  assert.ok(esc.includes(t('home.bloat.blocked')), 'shows when it is already kept from the background');

  // The Store apps noise row points at the new fix.
  const src = sampleNoise().sources.find((x) => x.id === 'storeApps');
  assert.equal(src.fix, 'store-bg-deny');
  assert.ok(src.apps.every((a) => sampleNoise().bloat.some((b) => b.name === a && b.running)), 'only running apps under Running');
  assert.ok(rules.includes('Only the ones running now'), 'the app lists only running ones too');
}

// --- 3. The fixes: Optional, never picked, previews and Undo lists -----------
{
  const want = {
    'store-bg-deny': { admin: true, restart: 'Sign out and back in', name: 'Store apps kept from the background', hive: 'HKLM:\\SOFTWARE\\Policies\\Microsoft\\Windows\\AppPrivacy' },
    'browser-bg': { admin: true, restart: 'Close the browser', name: 'Browsers close fully', hive: 'HKLM:\\SOFTWARE\\Policies\\' },
    'restart-apps': { admin: false, restart: 'Next time you sign out', name: "Apps don't reopen after sign-in", hive: 'HKCU:\\Software\\Microsoft\\Windows NT\\CurrentVersion\\Winlogon' },
  };
  for (const id of IDS) {
    const f = sampleFixes.find((x) => x.id === id);
    const w = want[id];
    assert.ok(f, `${id} in the preview`);
    assert.equal(f.risk, 'moderate');
    assert.equal(f.selected, false, 'never picked for you');
    assert.equal(f.needsAdmin, w.admin);
    assert.equal(f.gain, 0);
    assert.ok(f.undoable && !f.infoOnly && !f.trial);
    assert.equal(f.restart, w.restart);
    assert.ok(rules.includes(`"${id}"`) && core('preview.rs').includes(`"${id}" => Some("${w.restart}")`), `${id}: same restart note as preview.rs`);
    assert.equal(fixName(id), w.name);
    assert.ok(f.changes.length > 0 && f.changes.every((c) => c.place.startsWith(w.hive)), `${id}: only its own place`);
    assert.ok(REVERTABLE_FIXES.includes(id) && LISTED_FIXES.includes(id) && FIX_AREAS[id], `${id} can be put back and listed`);
    assert.ok(!/fps/i.test(f.why), 'no fps claim');
  }
  assert.ok(rules.includes(sampleFixes.find((x) => x.id === 'restart-apps').why));
  assert.ok(rules.includes(sampleFixes.find((x) => x.id === 'browser-bg').why));
  assert.ok(SETTLES_AT_ONCE.has('restart-apps') && !SETTLES_AT_ONCE.has('store-bg-deny') && !SETTLES_AT_ONCE.has('browser-bg'), 'a new app or browser can bring those back, so no "changed back" chip');
  assert.equal(restartBadge('Close the browser'), t('fixes.badge.closeBrowser'));

  const s = initialState();
  const out = renderFixes(s).value;
  const end = out.indexOf('id="g-try"') > 0 ? out.indexOf('id="g-try"') : undefined;
  const opt = out.slice(out.indexOf('id="g-opt"'), end);
  for (const id of IDS) assert.ok(opt.includes(sampleFixes.find((x) => x.id === id).title.replaceAll("'", '&#39;')), `${id} under Optional`);
  const plan = out.slice(out.indexOf('id="plan-title"'));
  for (const id of IDS) assert.ok(!plan.includes(sampleFixes.find((x) => x.id === id).title), 'not in the plan until picked');
}

// --- 4. Safety lines in the core and Windows code ---------------------------
{
  // Never removed or uninstalled, by any code path.
  for (const [name, src] of [['bloat.rs', bloat], ['fixes.rs', fixesRs], ['packages.rs', packagesRs], ['fps-booster.ps1', ps]]) {
    assert.ok(!/Remove-AppxPackage|Remove-AppxProvisionedPackage|RemovePackageAsync|Uninstall-Package/i.test(src), `${name}: no uninstall`);
  }
  // Protected packages are never listed or blocked.
  for (const keep of ['Microsoft.SecHealthUI', 'Microsoft.WindowsStore', 'Microsoft.GamingServices', 'Microsoft.GamingApp', 'Microsoft.XboxGamingOverlay', 'NVIDIACorp.NVIDIAControlPanel', 'AdvancedMicroDevicesInc-2.AMDRadeonSoftware']) {
    assert.ok(bloat.includes(`"${keep}"`) && ps.includes(`'${keep}'`), `${keep} on both never lists`);
  }
  // Undo may only put the listed values back.
  assert.ok(parse.includes('"LetAppsRunInBackground", &[0, 1, 2]'));
  assert.ok(parse.includes('fn deny_list_value'), 'the blocked list goes back only when every entry is a family name');
  // Xbox mode: no feature flag tools anywhere.
  assert.ok(!/ViVeTool|FeatureManagement\\\\Overrides|RtlSetFeatureConfigurations/i.test(fixesRs + ps + bloat + state), 'hidden features are never toggled');
  // No internet calls in the new code.
  assert.ok(!/https?:\/\//.test(packagesRs) && !/Invoke-WebRequest|Invoke-RestMethod/.test(ps));
}

// --- 5. The script: same rows, fixes, lists and Undo rules -------------------
{
  for (const fn of ['Get-BloatRadar', 'Read-DenyList', 'Test-DenyListOk', 'Get-StorePlan', 'Get-StoreBackgroundState', 'Get-BrowserBackgroundState', 'Get-RestartAppsState', 'Get-XboxModeState', 'Test-DenyListEntry']) {
    assert.ok(ps.includes(`function ${fn}`), fn);
  }
  for (const id of IDS) {
    assert.ok(ps.includes(`Id = '${id}'`) && ps.includes(`'${id}' {`), `script offers and runs ${id}`);
  }
  for (const line of [
    'None of the usual preinstalled apps found',
    "can't run in the background",
    'can keep running after you close it',
    'closes when you close it',
    'Apps you left open come back after you sign in',
    "Apps you left open don't come back after you sign in",
    'Not on this Windows version yet',
    "Windows doesn't say whether Xbox mode is on",
    'Settings > Gaming > Xbox mode',
  ]) {
    assert.ok(ps.includes(line) && rules.includes(line), `script and app say the same: ${line}`);
  }
  for (const line of [
    'Set by a policy on this PC (Let Windows apps run in the background)',
    "Read from your Store app list and the PC's background apps policy",
    'Set by a policy on this PC (Edge or Chrome)',
    'Read from your Windows version. Windows keeps no switch TweakHawk can read for Xbox mode',
    'Windows default, off (not set)',
  ]) {
    assert.ok(ps.includes(line) && (state.includes(line) || bloat.includes(line)), `same how: line: ${line}`);
  }
  // Same catalog: every entry in bloat.rs is in the script with the same label.
  for (const m of bloat.matchAll(/k\("([^"]+)", "([^"]+)", "([^"]+)", (true|false)\)/g)) {
    assert.ok(ps.includes(`Name = '${m[1]}'; Label = '${m[2]}'`), `script catalog has ${m[1]}`);
    assert.ok(ps.includes(`Bg = $${m[4]} }`), 'same background flag');
  }
  for (const key of [
    "Name = 'LetAppsRunInBackground'; Allowed = @(0, 1, 2)",
    "Key = 'SOFTWARE\\Policies\\Microsoft\\Edge'; Name = 'StartupBoostEnabled'; Allowed = @(0, 1)",
    "Key = 'SOFTWARE\\Policies\\Microsoft\\Edge'; Name = 'BackgroundModeEnabled'; Allowed = @(0, 1)",
    "Key = 'SOFTWARE\\Policies\\Google\\Chrome'; Name = 'BackgroundModeEnabled'; Allowed = @(0, 1)",
  ]) {
    assert.ok(ps.includes(key), key);
  }
  assert.ok(/Set-RegValue \$script:AppPrivacyKey \$script:DenyValue \$plan\.Write\.Value \$plan\.Write\.Kind/.test(ps), 'the list goes through the backup');
  assert.ok(/Set-RegValue \$script:WinlogonUser 'RestartApps' 0 'DWord'/.test(ps));
  assert.ok(/foreach \(\$t in \$todo\) \{ Set-RegValue \$t\.Key \$t\.Name 0 'DWord' \}/.test(ps), 'only browser values not set yet');
  for (const area of AREAS) {
    assert.ok(new RegExp(`\\$script:CheckAreas = @\\([^)]*'${area}'`).test(ps), `-Ignore knows ${area}`);
  }
  assert.ok(!/[^\x00-\x7F]/.test(ps), 'the script stays plain ASCII for PowerShell 5.1');
}

console.log('ram-bloat-pack-test: ok');
