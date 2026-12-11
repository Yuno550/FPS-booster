// Nov 30: the Accessibility shortcuts, older Copilot sidebar and Recall
// toggles. The bit rules, policies, backup and Undo plan are tested in
// frameforge-core; this checks the screens, the browser preview and the
// script say and do the same.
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

const core = (f) => readFileSync(resolve('src-tauri', 'core', 'src', f), 'utf8').replace(/\r\n/g, '\n');
const rules = core('rules.rs');
const state = core('state.rs');
const preview = core('preview.rs');
const parse = core('parse.rs');
const fixesRs = readFileSync(resolve('src-tauri', 'src', 'platform', 'windows', 'fixes.rs'), 'utf8').replace(/\r\n/g, '\n');
const ps = readFileSync(resolve('..', 'fps-booster.ps1'), 'utf8').replace(/\r\n/g, '\n');

const AREAS = ['Accessibility shortcuts', 'Copilot', 'Recall'];
const IDS = ['access-hotkeys', 'copilot-off', 'recall-off'];

// --- 1. The rows: read only, no points, words and how: match the app ---------
{
  for (const area of AREAS) {
    const c = sampleChecks.find((x) => x.area === area);
    assert.ok(c, `${area} row in the preview`);
    assert.equal(c.status, 'info');
    assert.equal(c.penalty, 0);
    assert.deepEqual(c.state, { kind: 'on' });
    assert.ok(c.source && (state.includes(c.source)), `${area} says how it was checked, as the app does`);
    assert.ok(rules.includes(c.detail), `${area} detail matches the app`);
    assert.ok(!/fps/i.test(c.tip), 'no fps claim');
  }
  const acc = sampleChecks.find((x) => x.area === 'Accessibility shortcuts');
  assert.ok(rules.includes(acc.tip));
  const cop = sampleChecks.find((x) => x.area === 'Copilot');
  assert.ok(cop.tip.includes('Settings > Apps > Installed apps'), 'says how to remove the new app');
  const rec = sampleChecks.find((x) => x.area === 'Recall');
  assert.ok(rec.tip.includes("Undo can't bring those back"), 'warns about deleted snapshots');
  const without = sampleChecks.filter((c) => !AREAS.includes(c.area));
  assert.equal(scoreFrom(sampleChecks), scoreFrom(without), 'never costs points');

  // X3D desktop: shortcuts off, Copilot set by a policy, no fixes for either.
  const x = samplePcs.x3d;
  const xa = x.checks.find((c) => c.area === 'Accessibility shortcuts');
  assert.deepEqual(xa.state, { kind: 'off' });
  assert.ok(rules.includes(xa.detail) && state.includes(xa.source));
  const xc = x.checks.find((c) => c.area === 'Copilot');
  assert.ok(rules.includes(xc.detail) && state.includes(xc.source));
  assert.ok(xc.tip.startsWith('A policy on this PC decides this, so TweakHawk leaves it alone.'));
  for (const id of IDS) assert.ok(!x.fixes.some((f) => f.id === id), `no ${id} on the X3D sample`);
  // Laptop: Windows wouldn't say, so Couldn't verify, no points, no fix.
  const b = samplePcs.builtin.checks.find((c) => c.area === 'Accessibility shortcuts');
  assert.equal(b.status, 'unknown');
  assert.equal(b.penalty, 0);
  assert.ok(state.includes(b.detail.replace("Couldn't verify: ", '')), 'same Unknown words as state.rs');
  assert.ok(!samplePcs.builtin.fixes.some((f) => f.id === 'access-hotkeys'));
}

// --- 2. The fixes: Optional, not picked, previews match preview.rs -----------
{
  const want = {
    'access-hotkeys': { admin: false, restart: undefined, name: 'Accessibility shortcuts off', places: ['StickyKeys\\Flags', 'Keyboard Response\\Flags', 'ToggleKeys\\Flags'] },
    'copilot-off': { admin: true, restart: 'Sign out and back in', name: 'Older Copilot sidebar off', places: ['WindowsCopilot\\TurnOffWindowsCopilot'] },
    'recall-off': { admin: true, restart: 'Sign out and back in', name: 'Recall snapshots off', places: ['WindowsAI\\DisableAIDataAnalysis'] },
  };
  for (const id of IDS) {
    const f = sampleFixes.find((x) => x.id === id);
    const w = want[id];
    assert.ok(f, `${id} in the preview`);
    assert.ok(rules.includes(f.title) && rules.includes(f.why), `${id}: same words as the app`);
    assert.equal(f.risk, 'moderate');
    assert.equal(f.selected, false, 'never picked for you');
    assert.equal(f.needsAdmin, w.admin);
    assert.equal(f.gain, 0);
    assert.ok(!f.trial && !f.infoOnly && f.undoable);
    assert.equal(f.restart, w.restart);
    if (w.restart) assert.equal(restartBadge(f.restart), restartBadge('Sign out and back in'));
    assert.equal(fixName(id), w.name);
    assert.deepEqual(f.changes.map((c) => c.place.split('\\').slice(-2).join('\\')), w.places);
    for (const c of f.changes) {
      assert.ok(preview.includes(`"${c.setting}"`), `same setting name as preview.rs: ${c.setting}`);
      assert.ok(c.place.startsWith('HKCU:\\'), 'your own account only, never the PC policy');
    }
    assert.ok(!/fps/i.test(f.why), 'no fps claim');
    assert.deepEqual(stillNeeded([f], [f]), [f.title]);
  }
  // Only the shortcut bit changes: 510 -> 506, 126 -> 122, 62 -> 58.
  const a = sampleFixes.find((x) => x.id === 'access-hotkeys');
  for (const c of a.changes) {
    const now = Number(c.now.replaceAll('"', ''));
    const next = Number(c.new.replaceAll('"', ''));
    assert.equal(now ^ next, 4, 'only bit 0x4');
    assert.equal(now & 1, 0, 'never a feature that is on');
  }

  const s = initialState();
  s.openPreview = IDS.map((id) => `fix-${id}`);
  const out = renderFixes(s).value;
  const end = out.indexOf('id="g-try"') > 0 ? out.indexOf('id="g-try"') : undefined;
  const opt = out.slice(out.indexOf('id="g-opt"'), end);
  for (const id of IDS) {
    const f = sampleFixes.find((x) => x.id === id);
    assert.ok(opt.includes(f.title), `${id} under Optional`);
  }
  const copRow = out.slice(out.indexOf('Turn off the older Copilot sidebar'));
  assert.ok(copRow.includes('Needs admin'));
  assert.ok(out.includes('TurnOffWindowsCopilot') && out.includes('DisableAIDataAnalysis') && out.includes('StickyKeys'), 'What will this change? lists them');
  const plan = out.slice(out.indexOf('id="plan-title"'));
  for (const id of IDS) assert.ok(!plan.includes(sampleFixes.find((x) => x.id === id).title), 'not in the plan until picked');

  const t2 = initialState();
  t2.fixes = t2.fixes.map((x) => (x.id === 'recall-off' ? { ...x, title: '<b>x</b>', why: '"&<' } : x));
  const esc = renderFixes(t2).value;
  assert.ok(!esc.includes('<b>x</b>') && esc.includes('&lt;b&gt;x&lt;/b&gt;'), 'title escaped');
}

// --- 3. The core and Windows code keep the safety lines -----------------------
{
  // HKLM policies are only read: no write target for them anywhere.
  assert.ok(!/COPILOT_POLICY_MACHINE, "TurnOffWindowsCopilot", Dword/.test(preview));
  assert.ok(!/WINDOWS_AI_POLICY_MACHINE, "/.test(preview), 'the PC policies are never a target');
  assert.ok(!/AllowRecallEnablement/.test(preview), 'Recall is never removed or installed');
  assert.ok(parse.includes('"TurnOffWindowsCopilot", &[0, 1]') && parse.includes('"DisableAIDataAnalysis", &[0, 1]'), 'Undo may put back only 0 or 1');
  assert.ok(fixesRs.includes('fn sync_access_shortcuts'), 'Undo switches the shortcuts back live');
  assert.ok(/a policy on this PC decides Copilot, so TweakHawk left it alone/.test(fixesRs));
  assert.ok(/a policy on this PC decides Recall, so TweakHawk left it alone/.test(fixesRs));
}

// --- 4. The script has the same checks, fixes and Undo rules ----------------
{
  for (const fn of ['Get-AccessNow', 'Get-CopilotState', 'Get-RecallState', 'Test-RecallPolicySupported', 'Sync-AccessShortcuts']) {
    assert.ok(ps.includes(`function ${fn}`), fn);
  }
  for (const key of [
    "Path = 'HKCU:\\Control Panel\\Accessibility\\StickyKeys'; Get = 0x003A; Set = 0x003B; Size = 8",
    "Path = 'HKCU:\\Control Panel\\Accessibility\\Keyboard Response'; Get = 0x0032; Set = 0x0033; Size = 24",
    "Path = 'HKCU:\\Control Panel\\Accessibility\\ToggleKeys'; Get = 0x0034; Set = 0x0035; Size = 8",
    "$script:CopilotPolicyMachine = 'HKLM:\\SOFTWARE\\Policies\\Microsoft\\Windows\\WindowsCopilot'",
    "$script:CopilotPolicyUser = 'HKCU:\\Software\\Policies\\Microsoft\\Windows\\WindowsCopilot'",
    "$script:WindowsAiPolicyMachine = 'HKLM:\\SOFTWARE\\Policies\\Microsoft\\Windows\\WindowsAI'",
    "$script:WindowsAiPolicyUser = 'HKCU:\\Software\\Policies\\Microsoft\\Windows\\WindowsAI'",
    "Name = 'TurnOffWindowsCopilot'; Allowed = @(0, 1)",
    "Name = 'DisableAIDataAnalysis'; Allowed = @(0, 1)",
  ]) {
    assert.ok(ps.includes(key), key);
  }
  assert.ok(!/Set-RegValue \$script:(CopilotPolicyMachine|WindowsAiPolicyMachine)/.test(ps), 'the PC policies are never written');
  assert.ok(/Set-RegValue \$script:CopilotPolicyUser 'TurnOffWindowsCopilot' 1 'DWord'/.test(ps));
  assert.ok(/Set-RegValue \$script:WindowsAiPolicyUser 'DisableAIDataAnalysis' 1 'DWord'/.test(ps));
  assert.ok(/Set-RegValue \$a\.Path 'Flags' \(\[string\]\$new\) 'String'/.test(ps), 'shortcuts go through the backup');
  assert.ok(ps.includes("Get-CimInstance -ClassName Win32_OptionalFeature -Filter \"Name='Recall'\""), 'Recall feature read the same way');
  // \b: the never-close list names DISM's helper process (dismhost), which runs nothing.
  assert.ok(!/Enable-WindowsOptionalFeature|Disable-WindowsOptionalFeature|\bDISM\b/i.test(ps), 'no Windows feature is turned on or off');
  for (const line of [
    'can switch on from the keyboard mid-game',
    'No Accessibility shortcut can pop up mid-game',
    'The older Copilot sidebar is allowed',
    'The older Copilot sidebar is turned off',
    'The older Copilot sidebar is turned off by a policy',
    'The older Copilot sidebar is allowed by a policy',
    'Recall is installed and allowed to save snapshots',
    'Recall is set not to save snapshots',
    "Recall can't save snapshots, set by a policy",
    'Recall is allowed to save snapshots, set by a policy',
  ]) {
    assert.ok(ps.includes(line) && rules.includes(line), `script and app say the same: ${line}`);
  }
  for (const line of [
    'Set by a policy on this PC (Turn off Windows Copilot)',
    'Set by a policy on this PC (Recall)',
    'Read live from Windows (SystemParametersInfo)',
    "Read from Windows' saved Accessibility settings",
    'Windows default: allowed (no policy set)',
  ]) {
    assert.ok(ps.includes(line) && state.includes(line), `same how: line: ${line}`);
  }
  for (const area of AREAS) {
    assert.ok(new RegExp(`\\$script:CheckAreas = @\\([^)]*'${area}'`).test(ps), `-Ignore knows ${area}`);
  }
}

console.log('access-ai-toggles-test: ok');
