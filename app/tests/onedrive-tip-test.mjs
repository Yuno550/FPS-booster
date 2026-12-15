// Dec 4: a read-only OneDrive tip. Where TweakHawk names OneDrive (Background
// noise on Home, the startup apps list on Fixes), it says how to unlink and
// uninstall it yourself. TweakHawk itself never uninstalls it or touches files.
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { resolve } from 'node:path';

const kept = new Map();
globalThis.localStorage = {
  getItem: (k) => (kept.has(k) ? kept.get(k) : null),
  setItem: (k, v) => kept.set(k, String(v)),
  removeItem: (k) => kept.delete(k),
};
globalThis.window = { setInterval() { return 1; }, clearInterval() {} };
const win = { calls: [], fail: false };
globalThis.__TAURI__ = {
  core: {
    invoke: async (cmd, args = {}) => {
      if (cmd === 'app_mode') return 'windows';
      win.calls.push({ cmd, args });
      if (cmd === 'open_settings_page' && win.fail) throw 'Windows Settings didn\'t open: access denied';
      return null;
    },
  },
};

const dist = process.argv[2];
const { initialState: mockState } = await import(`${dist}/js/mock.js`);
const { renderHome } = await import(`${dist}/js/views/home.js`);
const { renderFixes } = await import(`${dist}/js/views/fixes.js`);
const { isOneDrive } = await import(`${dist}/js/format.js`);
const { t } = await import(`${dist}/js/i18n/index.js`);
const { getState, update } = await import(`${dist}/js/store.js`);
const { actions } = await import(`${dist}/js/actions.js`);
const { connect } = await import(`${dist}/js/backend.js`);

const page = (h) => h.value.replace(/&#39;/g, "'").replace(/&amp;/g, '&').replace(/&quot;/g, '"').replace(/&gt;/g, '>').replace(/&lt;/g, '<');
const tip = t('tip.oneDrive');
const state = () => ({ ...mockState(), showHomeMore: true });

// --- 1. The words: plain, where to go, and what TweakHawk never does ------------
assert.ok(tip.includes('Settings > Apps > Installed apps'), 'names where to uninstall it');
assert.ok(/unlink/i.test(tip), 'unlink first');
assert.ok(tip.includes('TweakHawk never uninstalls OneDrive or touches your files'));
assert.ok(!/fps|faster|frame/i.test(tip), 'no speed claim');

// --- 2. Home: shown under Cloud sync when OneDrive runs, and only then ---------
{
  const s = state();
  s.noise = { count: 3, top: [], sources: [{ id: 'cloud', apps: ['OneDrive', 'Dropbox'], fix: null }] };
  const o = page(renderHome(s));
  assert.ok(o.includes(tip), 'tip under Cloud sync');
  const row = o.slice(o.indexOf('>Cloud sync<'));
  assert.ok(row.indexOf(tip) < row.indexOf('</li>'), 'in the Cloud sync row');
  assert.ok(!o.includes('data-action="uninstall'), 'no uninstall button');
  s.noise = { count: 1, top: [], sources: [{ id: 'cloud', apps: ['Dropbox'], fix: null }] };
  assert.ok(!page(renderHome(s)).includes(tip), 'no tip without OneDrive');
  s.noise = { count: 1, top: [], sources: [{ id: 'overlays', apps: ['OneDrive'], fix: null }] };
  assert.ok(!page(renderHome(s)).includes(tip), 'only under Cloud sync');
}

// --- 3. Fixes: under OneDrive in the startup apps list --------------------------
{
  const s = state();
  const f = s.fixes.find((x) => x.apps && x.apps.length);
  assert.ok(f, 'the startup fix has apps');
  f.selected = true;
  f.apps = [
    { id: 'HKCU|OneDrive', name: 'OneDrive', command: 'Microsoft\\OneDrive\\OneDrive.exe /background', needsAdmin: false, usuallySafe: true, noisy: true, selected: true },
    { id: 'HKCU|Steam', name: 'Steam', command: 'Steam\\steam.exe -silent', needsAdmin: false, usuallySafe: true, noisy: true, selected: true },
  ];
  const o = page(renderFixes(s));
  assert.equal(o.split(tip).length - 1, 1, 'once, under OneDrive only');
  assert.ok(o.indexOf(tip) > o.indexOf('>OneDrive<') && o.indexOf(tip) < o.indexOf('>Steam<'));
}

assert.ok(isOneDrive('OneDrive') && isOneDrive('Microsoft OneDrive') && isOneDrive('ONEDRIVE.EXE'));
assert.ok(!isOneDrive('Dropbox') && !isOneDrive('Drive'));

// --- 4. Text only: nothing new runs an uninstall or touches OneDrive files -------
{
  const winDir = resolve('src-tauri', 'src', 'platform', 'windows');
  const win = readdirSync(winDir).filter((f) => f.endsWith('.rs')).map((f) => readFileSync(resolve(winDir, f), 'utf8')).join('\n');
  assert.ok(!/OneDriveSetup|\/uninstall|winget\s+uninstall/i.test(win), 'the Windows side never uninstalls OneDrive');
}

// --- 5. Open Installed Apps: a button under each tip -----------------------------
{
  const s = state();
  s.noise = { count: 1, top: [], sources: [{ id: 'cloud', apps: ['OneDrive'], fix: null }] };
  const o = page(renderHome(s));
  assert.ok(o.includes('data-action="openInstalledApps" data-key="onedrive-apps-home">Open Installed Apps</button>'));
  assert.ok(!/data-arg="[^"]*ms-settings/.test(o) && !o.includes('ms-settings'), 'no address on the page');
  s.noise = { count: 1, top: [], sources: [{ id: 'cloud', apps: ['Dropbox'], fix: null }] };
  assert.ok(!page(renderHome(s)).includes('openInstalledApps'), 'no button without OneDrive');
}

// --- 6. Preview: a notice, and nothing is called --------------------------------
{
  update((s) => { s.real = false; s.notice = null; });
  actions.openInstalledApps();
  assert.equal(getState().notice.title, 'In the app this opens Settings > Apps > Installed apps (preview)');
  assert.equal(getState().notice.tone, 'good');
  assert.ok(!win.calls.some((c) => c.cmd === 'open_settings_page'), 'the preview opens nothing');
}

// --- 7. The app: only the page name goes to Rust ---------------------------------
{
  assert.equal(await connect(), true);
  update((s) => { s.real = true; s.notice = null; });
  win.calls = [];
  actions.openInstalledApps();
  await new Promise((r) => setTimeout(r, 10));
  assert.deepEqual(win.calls, [{ cmd: 'open_settings_page', args: { page: 'installedApps' } }]);
  assert.equal(getState().notice, null, 'no notice when it opens');
  win.fail = true;
  actions.openInstalledApps();
  await new Promise((r) => setTimeout(r, 10));
  assert.equal(getState().notice.tone, 'bad');
  assert.equal(getState().notice.title, "Windows Settings didn't open");
}

// --- 8. The allowlist lives in Rust, and the screen can't widen it ---------------
{
  const core = readFileSync(resolve('src-tauri', 'core', 'src', 'settings_link.rs'), 'utf8');
  const listed = [...core.matchAll(/\("([A-Za-z]+)", "(ms-settings:[a-z-]+)"\)/g)].map((m) => `${m[1]}=${m[2]}`);
  assert.deepEqual(listed, [
    'installedApps=ms-settings:appsfeatures',
    'powerSleep=ms-settings:powersleep',
    'batterySaver=ms-settings:batterysaver',
    'graphics=ms-settings:display-advancedgraphics',
    'storageSense=ms-settings:storagepolicies',
    'displayAdvanced=ms-settings:display-advanced',
  ], 'only these hardcoded pages (see do-it-for-me-test for the UI side)');
  const main = readFileSync(resolve('src-tauri', 'src', 'main.rs'), 'utf8');
  assert.match(main, /fn open_settings_page\(page: String\) -> Result<\(\), String> \{\s*platform::open_settings_page\(&page\)\s*\}/);
  const winMod = readFileSync(resolve('src-tauri', 'src', 'platform', 'windows', 'mod.rs'), 'utf8');
  const fn = winMod.slice(winMod.indexOf('pub fn open_settings_page'), winMod.indexOf('pub fn fps_test'));
  assert.ok(fn.includes('settings_link::settings_uri(page)') && fn.includes('.ok_or('), 'looked up, or refused');
  assert.ok(fn.includes('windows_folder().join("explorer.exe")') && fn.includes('.arg(uri)'), 'only the listed address goes to explorer.exe');
  assert.ok(!/cmd\.exe|powershell|ShellExecute|\.arg\(page\)/i.test(fn), 'no shell, and the page name itself never runs');
  const ui = ['backend.ts', 'actions.ts', 'doItForMe.ts', 'components/oneDriveTip.ts'].map((f) => readFileSync(resolve('src', f), 'utf8')).join('\n');
  assert.ok(!ui.includes('ms-settings'), 'the UI never holds a Settings address');
}

console.log('onedrive-tip-test: ok');
