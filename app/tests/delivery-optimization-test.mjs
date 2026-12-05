// Nov 29: Delivery Optimization (sharing updates with other PCs). The rules,
// the backup and the Undo plan are tested in frameforge-core; this checks the
// screens, the browser preview and the script say and do the same.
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
const { initialState, sampleChecks, sampleFixes, scoreFrom } = await import(`${dist}/js/mock.js`);
const { samplePcs } = await import(`${dist}/js/samplePcs.js`);
const { renderFixes, restartBadge } = await import(`${dist}/js/views/fixes.js`);
const { fixName } = await import(`${dist}/js/compare.js`);
const { stillNeeded } = await import(`${dist}/js/actions.js`);
const { t } = await import(`${dist}/js/i18n/index.js`);

const rules = readFileSync(resolve('src-tauri', 'core', 'src', 'rules.rs'), 'utf8').replace(/\r\n/g, '\n');
const state = readFileSync(resolve('src-tauri', 'core', 'src', 'state.rs'), 'utf8').replace(/\r\n/g, '\n');
const preview = readFileSync(resolve('src-tauri', 'core', 'src', 'preview.rs'), 'utf8').replace(/\r\n/g, '\n');
const ps = readFileSync(resolve('..', 'fps-booster.ps1'), 'utf8').replace(/\r\n/g, '\n');

// --- 1. The row: read only, no points, says Windows Update keeps working -------
{
  const d = sampleChecks.find((c) => c.area === 'Delivery Optimization');
  assert.ok(d, 'row in the preview');
  assert.equal(d.status, 'info');
  assert.equal(d.penalty, 0);
  assert.deepEqual(d.state, { kind: 'on' });
  assert.ok(d.source, 'says how it was checked');
  assert.ok(d.tip.includes('Windows Update keeps working'), 'says updates still come');
  assert.ok(rules.includes(d.tip) && rules.includes(d.detail), 'preview text matches the app');
  assert.ok(!/fps/i.test(d.tip), 'no fps claim');
  const without = sampleChecks.filter((c) => c.area !== 'Delivery Optimization');
  assert.equal(scoreFrom(sampleChecks), scoreFrom(without), 'never costs points');

  // Off on the laptop; set by a policy on the X3D desktop, with no fix there.
  const off = samplePcs.builtin.checks.find((c) => c.area === 'Delivery Optimization');
  assert.deepEqual(off.state, { kind: 'off' });
  assert.ok(rules.includes(off.detail));
  const managed = samplePcs.x3d.checks.find((c) => c.area === 'Delivery Optimization');
  assert.ok(state.includes(managed.source) && rules.includes(managed.tip) && rules.includes(managed.detail));
  assert.ok(!samplePcs.x3d.fixes.some((x) => x.id === 'delivery-opt'), 'no fix over a policy');
  assert.ok(!samplePcs.builtin.fixes.some((x) => x.id === 'delivery-opt'), 'nothing to turn off');
}

// --- 2. The fix: Optional, not picked, needs admin, its preview line ------------
{
  const f = sampleFixes.find((x) => x.id === 'delivery-opt');
  assert.ok(f, 'fix in the preview');
  assert.equal(f.title, 'Stop sharing Windows updates with other PCs');
  assert.ok(rules.includes(f.title) && rules.includes(f.why), 'same words as the app');
  assert.equal(f.risk, 'moderate');
  assert.equal(f.selected, false, 'never picked for you');
  assert.equal(f.needsAdmin, true);
  assert.equal(f.gain, 0);
  assert.ok(!f.trial && !f.infoOnly && f.undoable);
  assert.equal(f.restart, 'Restart your PC');
  assert.equal(restartBadge(f.restart), t('fixes.badge.reboot'));
  assert.deepEqual(f.changes, [{
    setting: 'Share updates with other PCs',
    place: 'HKLM:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\DeliveryOptimization\\Config\\DODownloadMode',
    now: 'Not set (Windows default)',
    new: '0',
  }]);
  assert.ok(preview.includes('"Share updates with other PCs"'), 'same setting name as preview.rs');
  assert.equal(fixName('delivery-opt'), 'Update sharing off');

  const s = initialState();
  s.openPreview = ['fix-delivery-opt'];
  const out = renderFixes(s).value;
  const opt = out.slice(out.indexOf('id="g-opt"'), out.indexOf('id="g-try"') > 0 ? out.indexOf('id="g-try"') : undefined);
  assert.ok(opt.includes('Stop sharing Windows updates with other PCs'), 'under Optional');
  const row = out.slice(out.indexOf('Stop sharing Windows updates with other PCs'));
  assert.ok(row.includes('Needs admin'), 'Needs admin badge');
  assert.ok(row.includes('DODownloadMode'), 'What will this change? shows the value');
  const plan = out.slice(out.indexOf('id="plan-title"'));
  assert.ok(!plan.includes('Stop sharing Windows updates'), 'not in the plan until you pick it');

  const t2 = initialState();
  t2.fixes = t2.fixes.map((x) => (x.id === 'delivery-opt' ? { ...x, title: '<i>x</i>', why: '"&<' } : x));
  const esc = renderFixes(t2).value;
  assert.ok(!esc.includes('<i>x</i>') && esc.includes('&lt;i&gt;x&lt;/i&gt;'), 'title escaped');

  assert.deepEqual(stillNeeded([f], [f]), ['Stop sharing Windows updates with other PCs']);
  assert.deepEqual(stillNeeded([f], []), []);
}

// --- 3. The script has the same check, fix and Undo rule --------------------------
{
  assert.ok(/function Get-DeliveryState/.test(ps), 'same rule in the script');
  for (const key of [
    "$script:DoPolicyKey = 'HKLM:\\SOFTWARE\\Policies\\Microsoft\\Windows\\DeliveryOptimization'",
    // Dec 5: Settings' copy is in the Network Service account, not HKLM.
    "$script:DoSettingsKey = 'HKU:\\S-1-5-20\\Software\\Microsoft\\Windows\\CurrentVersion\\DeliveryOptimization\\Settings'",
    "$script:DoConfigKey = 'HKLM:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\DeliveryOptimization\\Config'",
  ]) {
    assert.ok(ps.includes(key), key);
  }
  assert.ok(/@\(0, 99, 100\) -contains/.test(ps) && /@\(1, 2, 3\) -contains/.test(ps), 'same mode mapping');
  assert.ok(ps.includes("Name = 'DODownloadMode'; Allowed = @(0, 1, 2, 3, 99, 100)"), 'Undo may put back only Microsoft modes');
  assert.ok(ps.includes("Name = 'DownloadMode'; Allowed = @(0, 1, 2, 3, 99, 100)"));
  assert.ok(ps.includes("Key = 'S-1-5-20\\Software\\Microsoft\\Windows\\CurrentVersion\\DeliveryOptimization\\Settings'; Name = 'DownloadMode'"), 'Undo may write only that value under HKU');
  assert.ok(ps.includes("if ($Path -match '^HKU:\\\\(.*)$') { return @([Microsoft.Win32.Registry]::Users"), 'the script reads HKU');
  const paths = readFileSync(resolve('src-tauri', 'core', 'src', 'paths.rs'), 'utf8');
  assert.ok(paths.includes('pub const DO_SETTINGS: &str = r"HKU:\\S-1-5-20\\Software\\Microsoft\\Windows\\CurrentVersion\\DeliveryOptimization\\Settings";'), 'the app reads the same place');
  assert.ok(/Set-RegValue \$script:DoConfigKey 'DODownloadMode' 0 'DWord'/.test(ps), 'the fix goes through the backup');
  assert.ok(!/Set-RegValue \$script:DoPolicyKey/.test(ps), 'the policy is never written');
  assert.ok(!/wuauserv|Set-Service|Stop-Service/i.test(ps), 'no service is touched');
  assert.ok(/decides update sharing, so this script left it alone/.test(ps), 'refuses under a policy');
  for (const line of [
    'Sharing updates with PCs on your local network',
    'Sharing updates with a group of PCs',
    'Sharing updates with PCs on your network and the internet',
    'Not sharing updates with other PCs',
    'Sharing updates with other PCs, set by a policy',
    'Not sharing updates with other PCs, set by a policy',
  ]) {
    assert.ok(ps.includes(line) && rules.includes(line), `script and app say the same: ${line}`);
  }
  for (const line of ['Set by a policy on this PC (Delivery Optimization download mode)', 'Windows default: sharing with PCs on your local network (not set)']) {
    assert.ok(ps.includes(line) && state.includes(line), `same how: line: ${line}`);
  }
  assert.ok(/\$script:CheckAreas = @\([^)]*'Delivery Optimization'/.test(ps), '-Ignore knows the row');
  // Regression: the backup read the old value through PowerShell's
  // registry drives, which have no HKU:, so it saved "wasn't there" and
  // Undo would have deleted Delivery Optimization's setting.
  const fn = (name) => {
    const at = ps.indexOf(`function ${name}`);
    assert.ok(at >= 0, `${name} is there`);
    return ps.slice(at, ps.indexOf('\n}', at));
  };
  for (const name of ['Backup-RegValue', 'Get-RegValue']) {
    assert.ok(!/Get-Item\b/.test(fn(name)), `${name} reads through .NET, so HKU works`);
  }
  assert.ok(/Split-RegPath/.test(fn('Backup-RegValue')), 'the backup uses the same hives as the writes');
  assert.ok(/\$path -like 'HKU:\*'/.test(ps), 'Undo says HKU needs administrator');
}

// --- 4. The safety note says what changed, and only that ------------------------
{
  const note = t('settings.safety.note');
  assert.ok(note.includes('never turns off Windows Update') && note.includes('stop sharing updates with other PCs'));
}

console.log('delivery-optimization-test: ok');
