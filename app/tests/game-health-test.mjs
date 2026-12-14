// Tests for the read-only per-game health line on Game Profiles.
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
const { initialState } = await import(`${dist}/js/mock.js`);
const { gameHealthLine, shownGameHealth } = await import(`${dist}/js/views/presets.js`);

const line = (s, g) => gameHealthLine(s, g).value;
const check = (state, reason = null) => ({ state, reason });

// 1. Preview shows a sample line: Game Mode on, Not running, no flags; the
//    fullscreen switch shows its flag, and a running game reads Normal.
{
  const s = initialState();
  const g = { exe: 'cs2.exe', preset: 'balanced', gameMode: false };
  assert.equal(s.gameHealth, null, 'starts null so the app reads Windows');
  const html = line(s, g);
  assert.ok(html.includes('class="row-note game-health"'));
  assert.ok(html.includes('Game Mode') && html.includes('tag-good'), 'Game Mode On is good');
  assert.ok(html.includes('Not running') && html.includes('tag-neutral'), 'closed game is neutral');
  assert.ok(html.includes('None'), 'no flags');
  s.activeProfile = 'cs2.exe';
  const fso = { ...g, fullscreenOff: true };
  const h = shownGameHealth(s, fso);
  assert.equal(h.efficiency.state, 'normal');
  assert.equal(h.compat.state, 'flags');
  assert.ok(line(s, fso).includes('DISABLEDXMAXIMIZEDWINDOWEDMODE'));
}

// 2. In the app: Checking… until read, then the backend's answer, never sample data.
{
  const s = initialState();
  s.real = true;
  const g = { exe: 'cs2.exe', preset: 'balanced', gameMode: false };
  assert.equal(shownGameHealth(s, g), null);
  assert.ok(line(s, g).includes('Checking Game Mode'));
  s.gameHealthError = 'Windows said no';
  assert.ok(line(s, g).includes('Couldn&#39;t check this game: Windows said no'));
  s.gameHealthError = '';
  s.gameHealth = [{ exe: 'cs2.exe', gameMode: check('off'), efficiency: check('eco'), compat: check('none'), flags: [] }];
  const html = line(s, g);
  assert.ok(html.includes('Off') && html.includes('On (slowed down)'));
  assert.equal((html.match(/tag-attention/g) ?? []).length, 2, 'Game Mode off and Efficiency Mode on need attention');
}

// 3. Anti-cheat: Efficiency Mode unknown doesn't hide the other two checks,
//    and the reason shows as a tooltip.
{
  const s = initialState();
  s.real = true;
  const g = { exe: 'valorant.exe', preset: 'balanced', gameMode: false };
  s.gameHealth = [{ exe: 'valorant.exe', gameMode: check('on'), efficiency: check('unknown', 'Windows wouldn\'t let TweakHawk look'), compat: check('none'), flags: [] }];
  const html = line(s, g);
  assert.ok(html.includes('Couldn&#39;t verify'));
  assert.ok(html.includes('title="Windows wouldn&#39;t let TweakHawk look"'));
  assert.equal((html.match(/tag-good/g) ?? []).length, 2);
  // An unexpected state code is shown as Couldn't verify, not trusted.
  s.gameHealth[0].compat = check('<b>weird</b>');
  assert.ok(!line(s, g).includes('<b>weird'));
  s.gameHealth[0].compat = check('constructor');
  assert.ok(line(s, g).includes('Couldn&#39;t verify'), 'prototype names are not states');
}

// 4. Every dynamic text is escaped.
{
  const s = initialState();
  s.real = true;
  const g = { exe: 'x.exe', preset: 'balanced', gameMode: false };
  s.gameHealth = [{
    exe: 'x.exe',
    gameMode: check('unknown', '"><script>alert(1)</script>'),
    efficiency: check('notRunning'),
    compat: check('flags'),
    flags: ['<img src=x onerror=alert(1)>', 'HIGHDPIAWARE'],
  }];
  const html = line(s, g);
  assert.ok(!html.includes('<script>') && !html.includes('<img src=x'), 'no raw tags');
  assert.ok(html.includes('&lt;img src=x onerror=alert(1)&gt;, HIGHDPIAWARE'));
  s.gameHealthError = '<svg onload=alert(1)>';
  s.gameHealth = null;
  assert.ok(!line(s, g).includes('<svg'));
}

// 5. The health line is read-only: no buttons or actions in it.
{
  const s = initialState();
  const html = line(s, { exe: 'cs2.exe', preset: 'balanced', gameMode: true, fullscreenOff: true });
  assert.ok(!/<button|data-action/.test(html), 'no Apply or Fix on the health line');
}

// 6. Read-only contract on the Rust reader, and the strip window can't call it.
{
  const rs = readFileSync(resolve('src-tauri/src/platform/windows/game_health.rs'), 'utf8');
  assert.ok(rs.includes('open_subkey('), 'opens keys with KEY_READ');
  assert.ok(rs.includes('HKEY_LOCAL_MACHINE') && rs.includes('HKEY_CURRENT_USER'), 'reads all-users and this-account compatibility flags');
  for (const bad of ['create_subkey', 'set_value', 'delete_', 'open_subkey_with_flags', 'KEY_WRITE', 'KEY_ALL_ACCESS', 'SetProcessInformation', 'PROCESS_SET_INFORMATION', 'PROCESS_ALL_ACCESS', 'PROCESS_QUERY_INFORMATION,', 'Command::new', 'TerminateProcess']) {
    assert.ok(!rs.includes(bad), `the reader never uses ${bad}`);
  }
  const opens = [...rs.matchAll(/OpenProcess\(([^,]+),/g)].map((m) => m[1].trim());
  assert.deepEqual(opens, ['sys::PROCESS_QUERY_LIMITED_INFORMATION'], 'only query-limited process handles');
  const strip = JSON.parse(readFileSync(resolve('src-tauri/capabilities/strip.json'), 'utf8'));
  assert.ok(!strip.permissions.includes('allow-game-health-check'));
  const main = JSON.parse(readFileSync(resolve('src-tauri/capabilities/default.json'), 'utf8'));
  assert.ok(main.permissions.includes('allow-game-health-check'));
}

console.log('game-health-test: ok');
