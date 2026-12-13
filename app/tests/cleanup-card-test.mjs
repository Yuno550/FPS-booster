// Nov 30: the Clean up card. Temp files, shader caches, crash dumps and the
// Recycle Bin, each with its size and a "Free" total of what's ticked. None
// is picked for you, none can be undone, and the Recycle Bin needs a second
// box that names its size. Which fixes show, and the size check before the
// Recycle Bin is emptied, are tested in frameforge-core.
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
const { renderFixes, fixesThatDoSomething, CLEANUP_FIXES } = await import(`${dist}/js/views/fixes.js`);
const { sizeWords } = await import(`${dist}/js/format.js`);
const { recycleConfirmed, stillNeeded } = await import(`${dist}/js/actions.js`);

const core = (f) => readFileSync(resolve('src-tauri', 'core', 'src', f), 'utf8').replace(/\r\n/g, '\n');
const rules = core('rules.rs');
const cleanupRs = core('cleanup.rs');
const recycleRs = readFileSync(resolve('src-tauri', 'src', 'platform', 'windows', 'recycle.rs'), 'utf8').replace(/\r\n/g, '\n');
const fixesRs = readFileSync(resolve('src-tauri', 'src', 'platform', 'windows', 'fixes.rs'), 'utf8').replace(/\r\n/g, '\n');
const ps = readFileSync(resolve('..', 'fps-booster.ps1'), 'utf8').replace(/\r\n/g, '\n');

// --- 1. Sizes read the same as the Rust side ------------------------------
{
  assert.equal(sizeWords(0), '1 MB');
  assert.equal(sizeWords(840 * 1_048_576), '840 MB');
  assert.equal(sizeWords(1_000 * 1_048_576), '1,000 MB');
  assert.equal(sizeWords(1_500 * 1_048_576), '1.5 GB');
  assert.equal(sizeWords(2 * 1_073_741_824), '2 GB');
  assert.equal(sizeWords(2_576_980_378), '2.4 GB');
  for (const [b, w] of [['0', '1 MB'], ['840 * 1_048_576', '840 MB'], ['1_500 * 1_048_576', '1.5 GB'], ['2 * 1_073_741_824', '2 GB']]) {
    assert.ok(cleanupRs.includes(`assert_eq!(size_words(${b}), "${w}"`), `Rust says ${w} too`);
  }
  // Nov 30, Phase 2: Windows Temp and launcher web caches joined the card.
  // Dec 11: shader caches left it. Games need them, so it's an Advanced reset.
  const ids = ['temp', 'windows-temp', 'launcher-cache', 'crash-dumps', 'recycle-bin'];
  assert.ok(cleanupRs.includes(`pub const CLEANUP_FIXES: [&str; ${ids.length}] = [${ids.map((i) => `"${i}"`).join(', ')}];`), 'the Rust list matches');
  assert.deepEqual(CLEANUP_FIXES, ids);
}

// --- 2. The samples match the app's words, and none is picked -------------
{
  for (const id of CLEANUP_FIXES) {
    const f = sampleFixes.find((x) => x.id === id);
    assert.ok(f, `${id} in the preview`);
    assert.ok(!f.selected && !f.undoable && f.gain === 0 && f.bytes > 0, id);
    assert.ok(!/faster|more fps|boost/i.test(f.why), `${id} claims no fps`);
  }
  for (const id of ['crash-dumps', 'recycle-bin']) {
    assert.ok(rules.includes(sampleFixes.find((x) => x.id === id).why), `${id}: same words as the app`);
  }
  assert.ok(rules.includes('format!("Delete {size} of old crash dumps")'));
  assert.ok(rules.includes('format!("Empty the Recycle Bin ({size})")'));
  const bin = sampleFixes.find((x) => x.id === 'recycle-bin');
  assert.equal(bin.title, `Empty the Recycle Bin (${sizeWords(bin.bytes)})`);
  assert.ok(bin.changes.some((c) => c.setting === 'Recycle Bin' && c.new === "Emptied (can't be undone)"));
  const crash = sampleFixes.find((x) => x.id === 'crash-dumps');
  assert.ok(crash.changes.some((c) => c.place === 'AppData\\Local\\CrashDumps' && c.now === '410 MB'));
  // Cleaning isn't a setting a fresh scan reads as "still needed".
  assert.deepEqual(stillNeeded(sampleFixes.filter((x) => CLEANUP_FIXES.includes(x.id)), sampleFixes), []);
}

// --- 3. The card: its own group, sizes on each row, a Free total ----------
{
  const s = initialState();
  // The hero starts closed: its checklist opens on Show the checklist.
  const closed = renderFixes(s).value;
  assert.ok(closed.includes('ready to review') && closed.includes('aria-expanded="false"'), 'the hero shows, closed');
  assert.ok(!closed.includes(s.fixes.find((x) => x.id === 'temp').title), 'rows wait for Show the checklist');
  s.cleanupOpen = true;
  const out = renderFixes(s).value;
  const card = out.slice(out.indexOf('id="g-clean"'), out.indexOf('</section>', out.indexOf('id="g-clean"')));
  assert.ok(card.includes('Clean up'), 'the card shows');
  assert.ok(card.includes('Frees space on your drive, not fps.'));
  assert.ok(card.includes('Nothing picked yet'));
  for (const id of CLEANUP_FIXES) {
    const f = s.fixes.find((x) => x.id === id);
    assert.ok(card.includes(f.title), `${id} is on the card`);
    assert.ok(card.includes(`<span class="tag tag-size">${sizeWords(f.bytes)}</span>`), `${id} shows its size`);
  }
  const opt = out.slice(out.indexOf('id="g-opt"'), out.indexOf('id="g-clean"'));
  assert.ok(!CLEANUP_FIXES.some((id) => opt.includes(s.fixes.find((x) => x.id === id).title)), 'not under Optional too');

  s.fixes.find((x) => x.id === 'temp').selected = true;
  s.fixes.find((x) => x.id === 'crash-dumps').selected = true;
  const two = renderFixes(s).value;
  const total = s.fixes.find((x) => x.id === 'temp').bytes + s.fixes.find((x) => x.id === 'crash-dumps').bytes;
  assert.ok(two.includes(`Free ${sizeWords(total)}`), 'the total of what is ticked');
}

// --- 4. The Recycle Bin's second box ---------------------------------------
{
  const s = initialState();
  s.cleanupOpen = true;
  const bin = s.fixes.find((x) => x.id === 'recycle-bin');
  assert.ok(!renderFixes(s).value.includes('in the Recycle Bin for good'), 'no second box until the fix is on');
  bin.selected = true;
  let out = renderFixes(s).value;
  assert.ok(out.includes(`Yes, delete ${sizeWords(bin.bytes)} in the Recycle Bin for good`), 'the box names the size');
  assert.ok(out.includes('Tick this too, or Apply leaves the Recycle Bin as it is'));
  assert.ok(!fixesThatDoSomething(s.fixes, s.recycleOk).some((x) => x.id === 'recycle-bin'), 'on alone does nothing');
  assert.ok(!out.slice(out.indexOf('id="plan-title"')).includes(bin.title), 'not in the plan yet');
  assert.ok(out.includes('Nothing picked yet'), 'not in the Free total yet');
  assert.equal(recycleConfirmed(s), null);

  s.recycleOk = bin.bytes;
  out = renderFixes(s).value;
  assert.ok(out.includes("It&#39;s emptied on Apply, unless more goes in first") || out.includes("It's emptied on Apply, unless more goes in first"));
  assert.ok(fixesThatDoSomething(s.fixes, s.recycleOk).some((x) => x.id === 'recycle-bin'));
  assert.ok(out.slice(out.indexOf('id="plan-title"')).includes(bin.title), 'now in the plan');
  assert.equal(recycleConfirmed(s), bin.bytes);

  // A new scan with another size needs a new yes.
  bin.bytes += 1;
  assert.equal(recycleConfirmed(s), null);
  assert.ok(!fixesThatDoSomething(s.fixes, s.recycleOk).some((x) => x.id === 'recycle-bin'));
}

// --- 5. The Windows side keeps the safety lines ----------------------------
{
  assert.ok(recycleRs.includes('cleanup::recycle_bin_ok(confirmed, before.bytes)?'), 'the size is checked before emptying');
  assert.ok(recycleRs.indexOf('recycle_bin_ok') < recycleRs.indexOf('SHEmptyRecycleBinW(std::ptr::null_mut()'), 'and before the call');
  assert.ok(recycleRs.includes('let after = read();'), 'read back after');
  assert.ok(cleanupRs.includes('Some(c) if now > c =>'), 'a bin that grew is left alone');
  assert.ok(fixesRs.includes('"recycle-bin" => super::recycle::empty(recycle_ok).map(Some)'));
  assert.ok(fixesRs.includes('let root = crash_dumps_root().ok_or(') && fixesRs.includes('temp_clean::clean(&root, cutoff)'), 'crash dumps use the checked deleter');
  assert.ok(!/remove_dir_all|fs::remove_file/.test(recycleRs + fixesRs.slice(fixesRs.indexOf('fn fix_crash_dumps'), fixesRs.indexOf('fn fix_crash_dumps') + 1500)), 'no delete by path');
}

// --- 6. The script: same folder check, same second yes ---------------------
{
  assert.ok(ps.includes("function Get-SafeTempRoot { return Get-SafeLocalRoot 'Temp' }"));
  assert.ok(ps.includes("$Sub -notmatch '^[A-Za-z]+$'"), 'only a plain folder name');
  const bin = ps.slice(ps.indexOf("        'recycle-bin' {"), ps.indexOf("        'temp' {"));
  assert.ok(bin.indexOf('Read-YesNo') < bin.indexOf('Clear-RecycleBin'), 'asks with the size first');
  assert.ok(bin.includes('$now.Bytes -ne $before.Bytes -or $now.Items -ne $before.Items'), 'left alone if it changed at all');
  assert.ok(ps.split('Clear-RecycleBin').length === 2, 'one place empties it');
  assert.ok(ps.includes("Id = 'crash-dumps'") && ps.includes("Id = 'recycle-bin'"));
  assert.ok(ps.includes("$Scan.CrashBytes -gt 32MB") && cleanupRs.includes('CRASH_DUMPS_MIN: u64 = 32 * 1_048_576'));
  assert.ok(ps.includes("$Scan.RecycleBin.Bytes -gt 100MB") && cleanupRs.includes('RECYCLE_BIN_MIN: u64 = 100 * 1_048_576'));
}

console.log('cleanup-card-test: ok');
