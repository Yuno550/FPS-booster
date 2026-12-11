// Nov 30: release trust and "Other optimizers found". The checksum file
// ships with every build, Settings > Safety says how to check it, and a
// read-only row names other optimizers without ever touching them.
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
const { initialState, sampleChecks } = await import(`${dist}/js/mock.js`);
const { renderSettings } = await import(`${dist}/js/views/settings.js`);
const { plainTitle } = await import(`${dist}/js/format.js`);

const root = resolve('..');
const read = (...p) => readFileSync(resolve(root, ...p), 'utf8').replace(/\r\n/g, '\n');
const release = read('.github', 'workflows', 'release.yml');
const build = read('.github', 'workflows', 'windows-build.yml');
const readme = read('README.md');
const optimizers = read('app', 'src-tauri', 'core', 'src', 'optimizers.rs');
const state = read('app', 'src-tauri', 'core', 'src', 'state.rs');
const rules = read('app', 'src-tauri', 'core', 'src', 'rules.rs');
const scan = read('app', 'src-tauri', 'src', 'platform', 'windows', 'scan.rs');
const ps = read('fps-booster.ps1');

// --- 1. The checksum file ships with releases and test builds ----------------
{
  for (const [name, yml] of [['release', release], ['windows-build', build]]) {
    assert.ok(yml.includes('Get-FileHash $_.FullName -Algorithm SHA256'), `${name} makes SHA256SUMS.txt`);
    assert.ok(yml.includes('bundle/nsis/SHA256SUMS.txt'), `${name} keeps it with the installer`);
  }
  // Making the file needs no new permission.
  assert.ok(build.includes('permissions:\n  contents: read'), 'the test build still only reads');
  assert.ok(!/contents: write/.test(build));
  assert.match(readme, /Get-FileHash \.\\TweakHawk_[^\s]+_x64-setup\.exe -Algorithm SHA256/);
  assert.ok(readme.includes('SHA256SUMS.txt') && readme.includes('More info') && readme.includes('Run anyway'), 'the SmartScreen steps, honestly');
  assert.ok(readme.includes('Settings > Safety'));
}

// --- 2. Settings > Safety says how to check a download --------------------
{
  const s = initialState();
  s.settingsArea = 'safety';
  const out = renderSettings(s).value;
  assert.ok(out.includes('Check your download'));
  assert.ok(out.includes('SHA256SUMS.txt'));
  assert.ok(out.includes('Get-FileHash .\\TweakHawk_*_x64-setup.exe -Algorithm SHA256'), 'the line to copy, backslash kept');
}

// --- 3. Other optimizers: one Info row, no points, no fix ------------------
{
  const c = sampleChecks.find((x) => x.area === 'Other optimizers');
  assert.ok(c, 'in the preview');
  assert.equal(c.status, 'info');
  assert.equal(c.penalty, 0);
  assert.equal(c.source, 'Read from your installed apps and the apps running now');
  assert.ok(state.includes(`"Other optimizers" => "${c.source}"`), 'same words as the app');
  assert.ok(optimizers.includes(`pub const TIP: &str = "${c.tip}";`), 'same tip as the app');
  assert.equal(plainTitle('Other optimizers'), undefined, 'an info row keeps its name');
  assert.ok(rules.includes('checks.push(Check::new("Other optimizers", Status::Info, format!("Found: {}", others.join(", ")), 0, crate::optimizers::TIP));'));
  // Reading only: the Uninstall lists and the running apps.
  const fn = scan.slice(scan.indexOf('fn installed_apps()'), scan.indexOf('/// Whether the Xbox Game Bar app is installed.'));
  assert.ok(fn.includes('reg::subkey_names(list)') && fn.includes('reg::read_text('));
  assert.ok(!/reg::(set|delete|restore|write)/.test(fn), 'nothing written');
}

// --- 4. The script names the same tools, the same way ---------------------
{
  const rsNames = [...optimizers.matchAll(/Known \{ name: "([^"]+)", installed: &\[([^\]]*)\], exes: &\[([^\]]*)\] \}/g)];
  // Only the optimizer list: the FACEIT row's PawnIO apps use the same shape.
  const psList = ps.slice(ps.indexOf('$script:OtherOptimizers = @('), ps.indexOf('$script:OtherOptimizersTip'));
  const psNames = [...psList.matchAll(/@\{ Name = '([^']+)'; Installed = @\(([^)]*)\); Exes = @\(([^)]*)\) \}/g)];
  assert.equal(rsNames.length, 16);
  assert.equal(psNames.length, rsNames.length, 'same list length');
  const words = (x) => [...x.matchAll(/["']([^"']+)["']/g)].map((m) => m[1]);
  rsNames.forEach((r, i) => {
    assert.equal(psNames[i][1], r[1], 'same name');
    assert.deepEqual(words(psNames[i][2]), words(r[2]), `${r[1]}: same installed names`);
    assert.deepEqual(words(psNames[i][3]), words(r[3]), `${r[1]}: same programs`);
  });
  assert.ok(ps.includes("'^Other optimizers$' { return 'Read from your installed apps and the apps running now' }"));
  assert.ok(ps.includes("'Copilot', 'Recall', 'Other optimizers'"), '-Ignore knows the row');
  const fn = ps.slice(ps.indexOf('function Get-InstalledAppNames'), ps.indexOf('$script:OverlayApps = @('));
  assert.ok(!/Set-ItemProperty|Remove-Item|New-Item|Stop-Process/.test(fn), 'the script only reads them');
}

console.log('trust-and-optimizers-test: ok');
