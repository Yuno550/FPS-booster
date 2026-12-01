// Nov 30: stability and This PC. The page file, graphics driver resets,
// hardware errors, Secure Boot and the RAM in each slot are read only: no
// fix, no points, and the tips say TweakHawk never changes them. The rules
// are tested in app/src-tauri/core; this checks the preview, the names, and
// that the Windows readers and the script only read.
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
const { renderHome } = await import(`${dist}/js/views/home.js`);

const root = resolve('..');
const read = (...p) => readFileSync(resolve(root, ...p), 'utf8').replace(/\r\n/g, '\n');
const stability = read('app', 'src-tauri', 'core', 'src', 'stability.rs');
const state = read('app', 'src-tauri', 'core', 'src', 'state.rs');
const rules = read('app', 'src-tauri', 'core', 'src', 'rules.rs');
const win = (f) => read('app', 'src-tauri', 'src', 'platform', 'windows', f);
const scan = win('scan.rs');
const events = win('events.rs');
const sys = win('sys.rs');
const ps = read('fps-booster.ps1');

const AREAS = {
  'Page file': "Read from Windows' memory settings",
  'Graphics driver resets': "Read from Windows' event log",
  'Hardware errors': "Read from Windows' event log",
  'Secure Boot': "Read from Windows' boot settings",
  'RAM sticks': "Read from Windows' hardware list",
};

// --- 1. The rows are in the preview, read only, at no cost -------------------
{
  for (const [area, source] of Object.entries(AREAS)) {
    const c = sampleChecks.find((x) => x.area === area);
    assert.ok(c, `${area} in the preview`);
    assert.equal(c.penalty, 0, `${area} never costs points`);
    assert.equal(c.source, source, `${area} says how it was checked`);
    assert.ok(!sampleFixes.some((f) => f.area === area), `${area} has no fix`);
    // The app, the Rust rules and the script say the same source.
    assert.ok(state.includes(`"${area}"`) || state.includes(`"${area}" |`), `${area} in state.rs`);
    assert.ok(state.includes(source.replace(/'/g, "'")), `${source} in state.rs`);
    assert.ok(ps.includes(`'${area}'`), `${area} in the script`);
  }
  const without = sampleChecks.filter((c) => !(c.area in AREAS));
  assert.equal(scoreFrom(sampleChecks), scoreFrom(without), 'the score is the same with or without them');
  const sb = sampleChecks.find((c) => c.area === 'Secure Boot');
  assert.ok(sb.tip.includes("doesn't change it"));
  const s = initialState();
  s.showAllChecks = true;
  s.showHomeMore = true;
  const page = renderHome(s).value.replace(/&#39;/g, "'");
  assert.ok(page.includes('Secure Boot') && page.includes("so TweakHawk doesn't change it"), 'the Secure Boot row shows with its tip');
  assert.ok(page.includes("Read from Windows' boot settings"), 'with how it was checked');
  assert.ok(page.includes('RAM sticks'), 'the RAM sticks row shows');
}

// --- 2. The rules: no points, no fps claims, "never" in every changing tip ---
{
  assert.ok(!/penalty:\s*[1-9]/.test(stability), 'no row costs points');
  const strings = stability.split('#[cfg(test)]')[0].match(/"(?:[^"\\]|\\.)*"/g) ?? [];
  assert.ok(strings.length > 10 && !strings.some((x) => /\bfps\b/i.test(x)), 'no fps claim in what the rows say');
  for (const word of ['never touches the BIOS, overclocking, XMP or EXPO', 'never changes overclock settings', "TweakHawk doesn't change this setting", 'TweakHawk never changes this']) {
    assert.ok(stability.includes(word), `tip says: ${word}`);
  }
  assert.ok(!/reg::set|reg::delete|set_value|delete_value/.test(stability), 'the rules change nothing');
  assert.ok(rules.includes('stability::page_file_check') && rules.includes('stability::secure_boot_check'));
}

// --- 3. The Windows readers only read, with fixed sources ---------------------
{
  const fnBody = (src, name) => {
    const at = src.indexOf(`fn ${name}`);
    assert.ok(at >= 0, `fn ${name}`);
    const next = src.indexOf('\nfn ', at + 3);
    const next2 = src.indexOf('\npub fn ', at + 3);
    const next3 = src.indexOf('\n#[cfg(test)]', at + 3);
    const ends = [next, next2, next3].filter((n) => n > 0);
    return src.slice(at, ends.length ? Math.min(...ends) : undefined);
  };
  for (const [src, name] of [[events, 'driver_resets'], [events, 'whea_errors'], [events, 'count'], [scan, 'page_files'], [sys, 'uefi']]) {
    const body = fnBody(src, name).replace(/\/\/[^\n]*/g, "");
    assert.ok(!/set_|delete|write|create|Remove|Set-/.test(body), `${name} only reads`);
  }
  assert.ok(events.includes('"Display"') && events.includes('4101'), 'driver resets: one fixed provider and id');
  assert.ok(events.includes('Microsoft-Windows-WHEA-Logger'), 'hardware errors: one fixed provider');
  assert.ok(scan.includes('UEFISecureBootEnabled') && scan.includes('read_u32(SECURE_BOOT'), 'Secure Boot is a registry read');
}

// --- 4. The script's block only reads too --------------------------------------
{
  const start = ps.indexOf('# --- Stability and This PC');
  const end = ps.indexOf('\n    # ---', start + 10);
  assert.ok(start > 0 && end > start, 'the block is there');
  const block = ps.slice(start, end);
  assert.ok(!/\b(Set|Remove|New|Clear|Disable|Enable|Stop|Start)-[A-Z]/.test(block.replace(/New-Check/g, '')), 'no command that changes things');
  assert.ok(!/bcdedit|Confirm-SecureBootUEFI|Invoke-/.test(block), 'nothing that needs more than a read');
  assert.ok(!/\bfps\b/i.test(block), 'no fps claim');
  const calls = block.match(/New-Check /g).length;
  const free = block.match(/New-Check '[^']+' '\w+' (?:"[^"]*"|'[^']*'|\$\w+) 0 /g) ?? [];
  assert.ok(calls >= 12 && free.length === calls, `no row costs points (${free.length} of ${calls})`);
  const helper = ps.slice(ps.indexOf('function Get-SystemEventCount'), ps.indexOf('function Get-InstalledAppNames'));
  assert.ok(helper.includes("LogName = 'System'") && helper.includes('Get-WinEvent'), 'the event count reads the System log');
  assert.ok(!/Clear-EventLog|wevtutil/.test(helper));
  assert.ok(block.includes("'Display' @(4101)") && block.includes("'Microsoft-Windows-WHEA-Logger' @(18)"));
}

console.log('stability-firmware-test: ok');
