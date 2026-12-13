// Nov 30, Phase 2: storage recovery. A Hibernation check with a desktop-only
// "Turn off Hibernation (Free N GB)" fix, Windows Temp and launcher web
// caches on the Clean up card with an "up to" total, and a read-only SSD
// headroom row. The preview first, then the Rust and script sources for the
// rules that keep it safe. Which rows and fixes a check builds is tested in
// frameforge-core.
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
const { initialState, sampleFixes } = await import(`${dist}/js/mock.js`);
const { samplePcs } = await import(`${dist}/js/samplePcs.js`);
const { renderFixes, CLEANUP_FIXES } = await import(`${dist}/js/views/fixes.js`);
const { withPreview } = await import(`${dist}/js/samplePreview.js`);
const { FIX_AREAS, sizeWords } = await import(`${dist}/js/format.js`);
const { LISTED_FIXES, SETTLES_AT_ONCE } = await import(`${dist}/js/fixResults.js`);

const page = (s) => renderFixes(s).value.replaceAll('&#39;', "'");
const win = (f) => readFileSync(resolve('src-tauri', 'src', 'platform', 'windows', f), 'utf8').replace(/\r\n/g, '\n');
const core = (f) => readFileSync(resolve('src-tauri', 'core', 'src', f), 'utf8').replace(/\r\n/g, '\n');
const ps = readFileSync(resolve('..', 'fps-booster.ps1'), 'utf8').replace(/\r\n/g, '\n');

// --- 1. Hibernation: optional, not picked, Needs admin, What will this change? ---
{
  const h = sampleFixes.find((f) => f.id === 'hibernate-off');
  assert.ok(h, 'the desktop sample offers it');
  assert.match(h.title, /^Turn off Hibernation \(Free \d+(\.\d)? (GB|MB)\)$/);
  assert.equal(h.selected, false, 'never picked for you');
  assert.equal(h.needsAdmin, true);
  assert.equal(h.undoable, true);
  assert.equal(h.gain, 0, 'frees space, no fps points');
  assert.ok(/Fast Startup/.test(h.why) && /Undo turns hibernation back on/.test(h.why));
  const [withLines] = withPreview([h]);
  const settings = withLines.changes.map((c) => c.setting);
  assert.deepEqual(settings, ['Hibernation', 'Hibernation file', 'Fast Startup'], 'the preview says Fast Startup goes too');
  assert.equal(FIX_AREAS['hibernate-off'], 'Hibernation');
  assert.ok(LISTED_FIXES.includes('hibernate-off') && SETTLES_AT_ONCE.has('hibernate-off'));
  // Laptops never get it.
  for (const pc of Object.values(samplePcs)) {
    if (pc.device !== 'desktop') assert.ok(!pc.fixes.some((f) => f.id === 'hibernate-off'), `${pc.label} has no hibernation fix`);
  }
  const s = initialState();
  const out = page(s);
  assert.ok(out.includes('Turn off Hibernation (Free 13 GB)'));
  const check = s.scan.found.find((c) => c.area === 'Hibernation');
  assert.equal(check?.state?.kind, 'on', 'the check has a tri-state');
}

// --- 2. Clean up card: the new rows, their sizes and the totals -------------
{
  assert.deepEqual(CLEANUP_FIXES, ['temp', 'windows-temp', 'launcher-cache', 'crash-dumps', 'recycle-bin']);
  for (const id of ['windows-temp', 'launcher-cache']) {
    const f = sampleFixes.find((x) => x.id === id);
    assert.ok(f && f.bytes > 0, `${id} has a size`);
    assert.equal(f.selected, false);
    assert.equal(f.undoable, false, 'deleted files stay deleted');
  }
  assert.equal(sampleFixes.find((x) => x.id === 'windows-temp').needsAdmin, true);
  assert.ok(/is open, so its cache is skipped/.test(sampleFixes.find((x) => x.id === 'launcher-cache').why), 'an open launcher is named and skipped');

  const s = initialState();
  // The cleanups alone: no old installers (their own test is
  // storage-vitals-test.mjs), and the checklist open.
  s.sweep.list = [];
  s.cleanupOpen = true;
  const rows = s.fixes.filter((f) => CLEANUP_FIXES.includes(f.id));
  const all = rows.reduce((n, f) => n + (f.bytes ?? 0), 0);
  let out = page(s);
  assert.ok(out.includes('Nothing picked yet'));
  assert.ok(out.includes(`Up to ${sizeWords(all)} if you tick them all`), 'the whole card has a total before a pick');
  for (const f of rows) assert.ok(out.includes(`<span class="tag tag-size">${sizeWords(f.bytes)}</span>`), `${f.id} shows its size`);
  // Tick one: "Free" counts it, "Up to" still shows the rest.
  s.fixes.find((f) => f.id === 'windows-temp').selected = true;
  out = page(s);
  assert.ok(out.includes(`Free ${sizeWords(sampleFixes.find((x) => x.id === 'windows-temp').bytes)}`));
  assert.ok(out.includes('Up to'));
  // Tick all, and the Recycle Bin's second box: the "up to" line goes.
  for (const f of s.fixes) if (CLEANUP_FIXES.includes(f.id)) f.selected = true;
  s.recycleOk = s.fixes.find((f) => f.id === 'recycle-bin').bytes;
  out = page(s);
  assert.ok(out.includes(`Free ${sizeWords(all)}`) && !out.includes('Up to'));
}

// --- 3. SSD headroom: read only ----------------------------------------------
{
  const s = initialState();
  const c = s.scan.found.find((x) => x.area === 'SSD headroom');
  assert.equal(c?.penalty, 0, 'no points');
  assert.ok(!s.fixes.some((f) => /ssd/i.test(f.id)), 'no fix for it');
  const lib = core('library.rs');
  assert.ok(lib.includes('pub const SSD_HEADROOM_PCT: u64 = 15;') || lib.includes('SSD_HEADROOM_PCT'), '15% line');
  assert.ok(/stream textures and levels from it while you play can stutter/.test(lib), 'plain English stutter tip');
}

// --- 4. The Windows side: desktop only, full powercfg path, backup, read-back ---
{
  const fx = win('fixes.rs');
  const body = fx.slice(fx.indexOf('fn fix_hibernate_off'), fx.indexOf('fn hibernation_on'));
  for (const [what, needle] of [
    ['desktop read again', 'is_known_desktop'],
    ['battery refuses', 'reading.has_battery ||'],
    ['policy left alone', 'HiberbootEnabled'],
    ['admin', 'if !admin'],
    ['backup', 'record_hibernate'],
    ['saved', 'save_backup'],
    ['read back', 'hibernation_now()'],
  ]) assert.ok(body.includes(needle), what);
  assert.ok(body.indexOf('save_backup') < body.indexOf('set_hibernate(false)'), 'backup before the change');
  assert.ok(fx.includes('Hibernate { .. } if !admin'), 'Undo needs admin');
  const power = win('power.rs');
  assert.ok(/pub fn set_hibernate\(on: bool\)[\s\S]{0,120}powercfg\(&\["\/hibernate"/.test(power), 'through the one powercfg helper');
  assert.ok(power.includes(`system32().join("powercfg.exe")`), "powercfg by its full path");
  // Cleanup reuses the checked deleter; launchers are checked again first.
  assert.ok(/fn fix_launcher_cache[\s\S]*launcher_open[\s\S]*temp_clean::clean/.test(fx));
  assert.ok(/fn fix_windows_temp[\s\S]*windows_temp_root\(\)[\s\S]*temp_clean::clean/.test(fx));
  const scan = win('scan.rs');
  assert.ok(scan.includes('safe_windows_temp_root'), 'only Windows\\Temp itself, no link');
  // The backup can only ever say "it was on".
  const backup = core('backup.rs');
  assert.ok(backup.includes('pub const HIBERNATE_ID: &str = "hibernate";'));
}

// --- 5. The script's -Undo: back on, admin, full path, read back --------------
{
  const branch = ps.slice(ps.indexOf("elseif ($e.Type -eq 'Hibernation')"), ps.indexOf("else { throw 'unknown kind of entry' }"));
  assert.ok(branch.length > 0, 'the script knows the entry');
  assert.ok(branch.includes("-cne 'hibernate'") && branch.includes("-cne 'On'") && branch.includes('$e.Value -ne 1'), 'checked first');
  assert.ok(branch.includes('$isAdmin') && branch.includes('& $script:PowerCfg /hibernate on'));
  assert.ok(branch.includes("'HibernateEnabled'") && branch.includes('if ($now -ne 1)'), 'read back');
  assert.ok(!/hibernate off/i.test(ps.replace(/^\s*#.*$/gm, '')), 'the script never turns it off');
  assert.ok(/^[\x00-\x7F]*$/.test(ps), 'ASCII');
}

console.log('storage-hibernation-test: ok');
