// Window permissions: every command needs one (build.rs lists them all), the
// main window gets every command, and the game strip window only live_stats.
// Security review Low 1: before this, the strip window could call any command.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

const read = (...p) => readFileSync(resolve('src-tauri', ...p), 'utf8');
const listed = (text, start) => {
  const m = text.match(start);
  assert.ok(m, `found ${start}`);
  return [...m[1].matchAll(/[a-z_]+/g)].map((x) => x[0]);
};

const handler = listed(read('src', 'main.rs'), /generate_handler!\[([\s\S]*?)\]/);
const built = listed(read('build.rs'), /const COMMANDS: &\[&str\] = &\[([\s\S]*?)\];/);
assert.ok(handler.length > 50, 'the handler list was read');
assert.deepEqual([...built].sort(), [...handler].sort(), 'build.rs lists exactly the commands main.rs has');

const allow = (cmd) => `allow-${cmd.replaceAll('_', '-')}`;
const main = JSON.parse(read('capabilities', 'default.json'));
assert.deepEqual(main.windows, ['main']);
const mainCmds = main.permissions.filter((p) => p.startsWith('allow-'));
assert.deepEqual([...mainCmds].sort(), handler.map(allow).sort(), 'the main window may call every command');
assert.deepEqual(main.permissions.filter((p) => !p.startsWith('allow-')).sort(), ['core:app:default', 'core:event:default']);

// Read-only commands added later, named so a missing wire shows up here.
for (const cmd of ['storage_sense_info', 'game_health_check']) {
  assert.ok(handler.includes(cmd), `main.rs registers ${cmd}`);
  assert.ok(mainCmds.includes(allow(cmd)), `the main window may call ${cmd}`);
}

const strip = JSON.parse(read('capabilities', 'strip.json'));
assert.deepEqual(strip.windows, ['strip']);
assert.ok(!strip.permissions.includes(allow('game_health_check')), 'the strip window may not read game health');
assert.deepEqual(strip.permissions, ['allow-live-stats'], 'the strip window may only read live stats');
// And that is all the strip page asks for.
const page = readFileSync(resolve('src', 'strip.ts'), 'utf8');
assert.deepEqual([...page.matchAll(/invoke<[^>]*>\('([a-z_]+)'/g)].map((m) => m[1]), ['live_stats']);

console.log('capabilities: strip window may only call live_stats; main window has all', handler.length, 'commands');
