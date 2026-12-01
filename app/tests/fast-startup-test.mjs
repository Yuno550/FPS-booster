// Nov 29: Fast Startup and uptime. The rules, the backup and the Undo plan
// are tested in app/src-tauri/core; this checks the preview, the Fixes
// screen, the names, and that the script and the app stay in step.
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

// --- 1. Both rows are in the preview, read only, at no cost ---------------------
{
  const fs = sampleChecks.find((c) => c.area === 'Fast Startup');
  const up = sampleChecks.find((c) => c.area === 'Uptime');
  assert.ok(fs && up, 'both rows in the preview');
  for (const c of [fs, up]) {
    assert.equal(c.status, 'info');
    assert.equal(c.penalty, 0, `${c.area} never costs points`);
    assert.ok(c.source, `${c.area} says how it was checked`);
  }
  assert.deepEqual(fs.state, { kind: 'on' });
  assert.equal(up.source, "Read live from Windows' uptime counter");
  assert.ok(up.detail.includes('9 days'), 'a long uptime in the sample');
  assert.ok(up.tip.includes("Shut down doesn't fully restart Windows") && up.tip.includes('Restart gives a clean start'));
  assert.ok(!/fps/i.test(fs.tip + up.tip), 'no fps claim');
  const withoutThem = sampleChecks.filter((c) => c.area !== 'Fast Startup' && c.area !== 'Uptime');
  assert.equal(scoreFrom(sampleChecks), scoreFrom(withoutThem), 'the score is the same with or without them');

  // Hibernation off reads as Off, never On.
  const laptop = samplePcs.builtin.checks.find((c) => c.area === 'Fast Startup');
  assert.deepEqual(laptop.state, { kind: 'off' });
  assert.ok(laptop.source.includes('Hibernation is off'));
  assert.ok(samplePcs.builtin.checks.find((c) => c.area === 'Uptime').source);
}

// --- 2. The fix: Optional, not picked, needs admin, its preview line ------------
{
  const f = sampleFixes.find((x) => x.id === 'fast-startup');
  assert.ok(f, 'fix in the preview');
  assert.equal(f.risk, 'moderate');
  assert.equal(f.selected, false, 'never picked for you');
  assert.equal(f.needsAdmin, true);
  assert.equal(f.gain, 0);
  assert.ok(!f.trial && !f.infoOnly && f.undoable);
  assert.equal(f.restart, 'Next time you shut down');
  assert.deepEqual(f.changes, [{
    setting: 'Fast Startup',
    place: 'HKLM:\\SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Power\\HiberbootEnabled',
    now: '1',
    new: '0',
  }]);
  assert.equal(restartBadge(f.restart), 'Next shut down');
  assert.equal(restartBadge('Restart your PC'), t('fixes.badge.reboot'), 'the other badges stay as they were');
  assert.equal(restartBadge('Next time Windows starts'), t('fixes.badge.nextStart'));
  assert.equal(fixName('fast-startup'), 'Fast Startup off');

  const s = initialState();
  s.openPreview = ['fix-fast-startup'];
  const out = renderFixes(s).value;
  const opt = out.slice(out.indexOf('id="g-opt"'), out.indexOf('id="g-try"') > 0 ? out.indexOf('id="g-try"') : undefined);
  assert.ok(opt.includes('Turn off Fast Startup'), 'under Optional');
  const row = out.slice(out.indexOf('Turn off Fast Startup'));
  assert.ok(row.includes('Needs admin') && row.includes('Next shut down'), 'Needs admin and Next shut down badges');
  assert.ok(row.includes('HiberbootEnabled'), 'What will this change? shows the one value');
  const plan = out.slice(out.indexOf('id="plan-title"'));
  assert.ok(!plan.includes('Turn off Fast Startup'), 'not in the plan until you pick it');

  // Text from Windows is escaped like everything else.
  const t2 = initialState();
  t2.fixes = t2.fixes.map((x) => (x.id === 'fast-startup' ? { ...x, title: '<b>x</b>', why: '"&<' } : x));
  const esc = renderFixes(t2).value;
  assert.ok(!esc.includes('<b>x</b>') && esc.includes('&lt;b&gt;x&lt;/b&gt;'), 'title escaped');

  // After Apply, a fresh check that still offers it is reported.
  assert.deepEqual(stillNeeded([f], [f]), ['Turn off Fast Startup']);
  assert.deepEqual(stillNeeded([f], []), []);
}

// --- 3. The script has the same check, fix and Undo rule --------------------------
{
  const ps = readFileSync(resolve('..', 'fps-booster.ps1'), 'utf8').replace(/\r\n/g, '\n');
  assert.ok(/function Get-FastStartupState/.test(ps), 'same rule in the script');
  assert.ok(/GetTickCount64/.test(ps) && /GetPwrCapabilities/.test(ps), 'uptime and hibernation file read live');
  assert.ok(/Name = 'HiberbootEnabled'; Allowed = @\(0, 1\)/.test(ps), 'Undo may put back only 0 or 1');
  assert.ok(/Set-RegValue \$script:SessionPowerKey 'HiberbootEnabled' 0 'DWord'/.test(ps), 'the fix goes through the backup');
  assert.ok(!/Set-RegValue \$script:PowerControlKey/.test(ps), 'hibernation itself is never written');
  assert.ok(/'\^Uptime\$' \{ return "Read live from Windows' uptime counter" \}/.test(ps), 'same how: line');
  assert.ok(/'Fast Startup', 'Uptime'/.test(ps), '-Ignore knows both rows');
  for (const line of ['Fast Startup is on', 'Off, because hibernation is off', "Couldn't verify: Fast Startup's switch isn't set"]) {
    assert.ok(ps.includes(line), `script says: ${line}`);
  }
  const core = readFileSync(resolve('src-tauri', 'core', 'src', 'state.rs'), 'utf8').replace(/\r\n/g, '\n');
  for (const line of ["Hibernation is off in Windows' settings, so Fast Startup can't run", "Windows' power settings show no hibernation file, so Fast Startup can't run"]) {
    assert.ok(ps.includes(line) && core.includes(line), `script and app say the same: ${line}`);
  }
  // A policy that requires Fast Startup: both read it, neither writes it,
  // both show the same row and neither offers or runs the fix.
  const rules = readFileSync(resolve('src-tauri', 'core', 'src', 'rules.rs'), 'utf8').replace(/\r\n/g, '\n');
  const required = 'Required by a policy on this PC (Require use of fast startup)';
  assert.ok(ps.includes(required) && core.includes(required), 'same how: line for the policy');
  assert.ok(ps.includes('On, required by a policy on this PC') && rules.includes('On, required by a policy on this PC'), 'same row');
  assert.ok(/\$script:SystemPolicyKey = 'HKLM:\\SOFTWARE\\Policies\\Microsoft\\Windows\\System'/.test(ps), 'script reads the policy key');
  assert.ok(!/Set-RegValue \$script:SystemPolicyKey/.test(ps), 'the policy is never written');
  assert.ok(/requires Fast Startup, so this script left it alone/.test(ps), 'the script fix refuses under the policy');
  const managed = samplePcs.x3d.checks.find((c) => c.area === 'Fast Startup');
  assert.equal(managed.detail, 'On, required by a policy on this PC');
  assert.equal(managed.source, required);
  assert.ok(rules.includes(managed.tip), 'preview tip matches the app');
  assert.ok(!samplePcs.x3d.fixes.some((x) => x.id === 'fast-startup'), 'preview offers no fix a policy would override');
}

console.log('fast-startup-test: ok');
