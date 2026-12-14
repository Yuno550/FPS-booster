// Tests for the standalone read-only Crash explainer feature on System Status.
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
const { renderStatus } = await import(`${dist}/js/views/status.js`);
const { crashesSection, formatCrashTime, sampleCrashes, shownCrashes } = await import(`${dist}/js/views/crashes.js`);
const { dateTime } = await import(`${dist}/js/format.js`);
const { getState, update } = await import(`${dist}/js/store.js`);
const { actions } = await import(`${dist}/js/actions.js`);

// 1. Preview mode shows sample crashes on System Status without needing real backend.
{
  const s = initialState();
  assert.equal(s.real, false);
  assert.equal(s.status.crashes, null, 'starts null so real mode fetches live events without touching main.ts');
  const shown = shownCrashes(s);
  assert.ok(shown && shown.crashes.length === 2, 'preview falls back to sample crashes');

  const html = renderStatus(s).value;
  assert.ok(html.includes('id="crashes-title"'), 'Status page renders the Recent crashes section');
  assert.ok(html.includes('data-action="refreshCrashes"'), 'has Read again button');
  assert.ok(html.includes('cs2.exe crashed in the graphics driver'), 'shows plain-word GPU crash title');
  assert.ok(html.includes('<details class="tech"><summary>Technical details</summary><p class="mono">nvwgf2umx.dll · 0xc0000005</p></details>'), 'tucks module and code inside Technical details');
  assert.ok(html.includes('2 times'), 'shows grouped repeat count');
  assert.ok(html.includes('eldenring.exe stopped responding'), 'shows app hang sample');
}

// 2. Real mode shows loading state until backend returns, never sample crashes.
{
  const s = initialState();
  s.real = true;
  assert.equal(shownCrashes(s), null, 'real mode never falls back to sample crashes');
  const html = crashesSection(s).value;
  assert.ok(html.includes('Reading recent crashes'), 'shows loading message while waiting');
  assert.ok(!html.includes('cs2.exe'), 'does not show sample crash in real mode');
}

// 3. Empty report state (no crashes in last 14 days).
{
  const s = initialState();
  s.real = true;
  s.status.crashes = { windowDays: 14, totalEvents: 0, crashes: [], logError: null };
  const html = crashesSection(s).value;
  assert.ok(html.includes('No recent game, app, or driver crashes found in the last 14 days.'));
}

// 4. Error state and HTML escaping (XSS safety on untrusted event log text).
{
  const s = initialState();
  s.real = true;
  s.status.crashes = {
    windowDays: 14,
    totalEvents: 1,
    logError: null,
    crashes: [
      {
        id: 'xss-1',
        time: '2026-12-13T12:00:00Z',
        app: '<img src=x onerror=alert(1)>',
        module: '<script>evil()</script>',
        code: '0xc0000005',
        kind: 'memory',
        severity: 'warn',
        title: '<script>alert(1)</script> crashed',
        cause: 'Cause <b>bold</b>',
        tip: 'Tip <i>italic</i>',
        count: 1,
      },
    ],
  };
  const html = crashesSection(s).value;
  assert.ok(!html.includes('<script>'), 'script tags must be escaped');
  assert.ok(!html.includes('<img src=x'), 'img tags must be escaped');
  assert.ok(html.includes('&lt;script&gt;alert(1)&lt;/script&gt; crashed'));

  const errState = initialState();
  errState.real = true;
  errState.status.crashesError = 'Event Log unavailable';
  const errHtml = crashesSection(errState).value;
  assert.ok(errHtml.includes('<p class="callout" role="status">'), 'error uses standardized callout with role=status');
  assert.ok(errHtml.includes('Event Log unavailable'));
}

// 5. Timestamp formatting helper (local time for valid ISO, slice fallback for invalid).
{
  assert.equal(formatCrashTime('2026-12-13T18:40:12.345Z'), dateTime('2026-12-13T18:40:12.345Z'));
  assert.equal(formatCrashTime('not-a-valid-timestamp-extra'), 'not-a-valid-timesta');
  assert.equal(formatCrashTime(''), '');
}

// 6. Action wiring: refreshCrashes works in preview mode.
{
  update((s) => { s.real = false; s.status.crashes = null; s.status.crashesError = ''; });
  assert.equal(getState().status.crashes, null);
  actions.refreshCrashes('');
  assert.deepEqual(getState().status.crashes, sampleCrashes());
}

// 7. Read-only contract check on Rust platform reader.
{
  const rs = readFileSync(resolve('src-tauri/src/platform/windows/crashes.rs'), 'utf8');
  assert.ok(rs.includes('EvtQuery'), 'uses Windows Event Log EvtQuery');
  assert.ok(!rs.includes('EvtClearLog'), 'never clears event logs');
  assert.ok(!rs.includes('Command::new'), 'never spawns shell/subprocess');
}

console.log('crash-explainer-test: ok');
