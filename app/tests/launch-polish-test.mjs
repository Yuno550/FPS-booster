// Dec 4, v0.1.0-beta.1 launch polish: the leftovers from the Dec 3 bug hunt.
// The rules themselves are tested in frameforge-core (recovery.rs, gpu.rs,
// hw.rs, device.rs, parse.rs); this checks the screens, the script and the
// Windows code use them, and that the release versions agree.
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
const { sampleFixes } = await import(`${dist}/js/mock.js`);
const { getState, update } = await import(`${dist}/js/store.js`);
const { actions } = await import(`${dist}/js/actions.js`);
const { renderSettings } = await import(`${dist}/js/views/settings.js`);
const { renderFixes } = await import(`${dist}/js/views/fixes.js`);
const { t } = await import(`${dist}/js/i18n/index.js`);
const { APP_VERSION } = await import(`${dist}/js/version.js`);

const read = (...p) => readFileSync(resolve(...p), 'utf8').replace(/\r\n/g, '\n');
const page = (h) => h.value.replace(/&#39;/g, "'").replace(/&amp;/g, '&').replace(/&quot;/g, '"').replace(/&gt;/g, '>').replace(/&lt;/g, '<');
const ps = read('..', 'fps-booster.ps1');
const rules = read('src-tauri', 'core', 'src', 'rules.rs');
const hw = read('src-tauri', 'core', 'src', 'hw.rs');
const recoveryWin = read('src-tauri', 'src', 'platform', 'windows', 'recovery.rs');
const filesWin = read('src-tauri', 'src', 'platform', 'windows', 'files.rs');
const fixesWin = read('src-tauri', 'src', 'platform', 'windows', 'fixes.rs');

// --- 1. The recovery kit's backup copy never gets the PC's name ---------------
{
  const save = ps.slice(ps.indexOf('function Save-Backup'), ps.indexOf('function Save-Backup') + 400);
  assert.ok(save.includes("Computer = $(if ($script:OwnBackup) { $env:COMPUTERNAME } else { '' })"), 'a -BackupPath file gets no PC name');
  assert.ok(!/Computer\s*=\s*\$env:COMPUTERNAME\s*$/m.test(save), 'never the PC name unconditionally');
  assert.ok(ps.includes('$script:OwnBackup = [string]::IsNullOrEmpty($BackupPath)'), 'own backup only when no -BackupPath');
  assert.ok(ps.indexOf('$script:OwnBackup =') < ps.indexOf("$BackupPath = $ExecutionContext"), 'decided before the path is filled in');
}

// --- 2. Intel Arc: one rule for cards and built-in graphics -------------------
assert.ok(hw.includes('crate::gpu::intel_arc_card(&n)'), 'Resizable BAR advice uses the shared Arc rule');
assert.ok(!/contains\("ARC"\)/.test(hw), 'no bare "ARC" match left');

// --- 3. The recovery kit folder: real links refused, OneDrive folders fine ---
{
  const exp = recoveryWin.slice(recoveryWin.indexOf('pub fn export'));
  assert.ok(/files::is_redirect\(&docs\) \|\| files::is_redirect\(&dir\)/.test(exp), 'Documents and the kit folder checked');
  assert.ok(exp.includes('recovery::kit_folder_ok(&d, &k)'), 'the resolved kit folder must be inside Documents');
  assert.ok(exp.indexOf('kit_folder_ok') < exp.indexOf('write("fps-booster.ps1"'), 'checked before anything is written');
  assert.ok(!/files::is_link\(/.test(recoveryWin), 'no reparse-attribute check that OneDrive trips');
  assert.ok(/pub\(super\) fn is_redirect[\s\S]{0,200}is_symlink\(\)/.test(filesWin), 'only links and junctions count');
  assert.ok(/if is_link\(&local\) \|\| is_link\(&dir\)/.test(filesWin), "TweakHawk's own folder keeps the strict check");
}

// --- 4. Copilot and Recall: Undo needs administrator, and says so ------------
{
  for (const id of ['copilot-off', 'recall-off']) {
    const f = sampleFixes.find((x) => x.id === id);
    assert.ok(f.why.includes('Undo needs administrator too.'), `${id}: the row says Undo needs admin`);
    assert.ok(rules.includes(f.why), `${id}: same words as the app`);
    const line = ps.split('\n').find((l) => l.includes(`Id = '${id}'`));
    assert.ok(line.includes('Undo needs administrator too.'), `${id}: the script says it too`);
  }
  assert.ok(fixesWin.includes('parse::undo_needs_admin(path)'), 'Undo checks admin for your own policies');
  assert.ok(fixesWin.includes('parse::undo_admin_note(&report.left, admin)'), 'Undo adds the how-to-finish note');
  assert.ok(ps.includes("$path -like 'HKCU:\\Software\\Policies\\*'"), 'the script skips them with a clear message too');
  const s = structuredClone(getState());
  s.fixes = sampleFixes.map((x) => ({ ...x }));
  const out = page(renderFixes(s));
  assert.ok(out.includes('Undo needs administrator too.'), 'shown on the Fixes screen');
}

// --- 5. History wording --------------------------------------------------------
{
  assert.notEqual(t('settings.history.putBack'), t('settings.history.putBackButton'), 'the status tag is not the button');
  assert.equal(t('settings.history.putBack'), 'Undone');
  assert.equal(t('settings.history.failed'), 'Failed');
  assert.ok(t('settings.history.loading').endsWith('…'), 'one ellipsis character, like the rest');
  update((st) => { st.settingsArea = 'safety'; });
  actions.setSettingsArea('history');
  actions.putBackChange('fix:gamemode');
  const out = page(renderSettings(getState()));
  assert.ok(out.includes('tag-good">Undone<'), 'an undone line');
  assert.ok(out.includes('>Put back</button>'), 'Put back stays the button');
}

// --- 6. One version everywhere, for the v0.1.0-beta.1 tag ---------------------
{
  const conf = JSON.parse(read('src-tauri', 'tauri.conf.json'));
  const pkg = JSON.parse(read('package.json'));
  const cargo = (p) => /^version = "([^"]+)"/m.exec(read(...p))[1];
  assert.equal(conf.version, '0.1.0-beta.5.2');
  for (const v of [APP_VERSION, pkg.version, cargo(['src-tauri', 'Cargo.toml']), cargo(['src-tauri', 'core', 'Cargo.toml'])]) assert.equal(v, conf.version);
  // Both lock files must match too, or `cargo --locked` stops the Windows build.
  const locked = (p, name) => new RegExp(`name = "${name}"\\r?\\nversion = "([^"]+)"`).exec(read(...p))[1];
  assert.equal(locked(['src-tauri', 'Cargo.lock'], 'frameforge'), conf.version);
  assert.equal(locked(['src-tauri', 'Cargo.lock'], 'frameforge-core'), conf.version);
  assert.equal(locked(['src-tauri', 'core', 'Cargo.lock'], 'frameforge-core'), conf.version, 'the core crate has its own lock file');
  assert.match(conf.bundle.windows.wix.version, /^\d+\.\d+\.\d+\.\d+$/, 'the MSI gets a number-only version');
  const changelog = read('..', 'CHANGELOG.md');
  assert.ok(changelog.includes(`## [${conf.version}]`), 'the changelog has this version');
}

console.log('launch-polish-test: ok');
