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

const dist = process.argv[2];
const { initialState: mockState } = await import(`${dist}/js/mock.js`);
const { renderHome } = await import(`${dist}/js/views/home.js`);
const { renderFixes } = await import(`${dist}/js/views/fixes.js`);
const { isOneDrive } = await import(`${dist}/js/format.js`);
const { t } = await import(`${dist}/js/i18n/index.js`);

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

console.log('onedrive-tip-test: ok');
