// Tests for the standalone read-only Storage Sense status card on This PC.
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
const { renderSettings } = await import(`${dist}/js/views/settings.js`);
const { storageSenseGroup, shownStorageSense } = await import(`${dist}/js/views/storageSense.js`);

// 1. Preview mode shows Storage Sense below Battery health on This PC.
{
  const s = initialState();
  s.settingsArea = 'pc';
  s.samplePc = 'gaming';
  assert.equal(s.storageSense, null, 'starts null so real mode fetches live registry values');
  const card = shownStorageSense(s);
  assert.ok(card && card.state === 'on', 'gaming sample has Storage Sense on');

  const html = renderSettings(s).value;
  assert.ok(html.includes('id="set-storage-sense"'), 'This PC renders Storage Sense section');
  assert.ok(html.indexOf('id="set-battery"') < html.indexOf('id="set-storage-sense"'), 'Storage Sense sits below Battery health');
  assert.ok(html.includes('On (every week)'), 'shows plain-word schedule summary');
  assert.ok(html.includes('After 30 days'), 'shows Recycle Bin threshold');
  assert.ok(html.includes('Never'), 'shows Downloads threshold');
}

// 2. Desktop sample shows Storage Sense off cleanly (without schedule/threshold rows).
{
  const s = initialState();
  s.settingsArea = 'pc';
  s.samplePc = 'desktop';
  const html = storageSenseGroup(s).value;
  assert.ok(html.includes('Off'), 'shows Off status');
  assert.ok(!html.includes('Recycle Bin cleanup'), 'hides threshold rows when off');
}

// 3. Real mode shows loading state until backend returns, never sample data.
{
  const s = initialState();
  s.real = true;
  assert.equal(shownStorageSense(s), null);
  const html = storageSenseGroup(s).value;
  assert.ok(html.includes('Reading Storage Sense settings'));
}

// 4. Error state and HTML escaping (XSS safety).
{
  const s = initialState();
  s.real = true;
  s.storageSense = {
    state: 'unknown',
    managedByPolicy: false,
    summary: '<script>alert(1)</script>',
    schedule: null,
    recycleBin: null,
    downloads: null,
    tempFiles: null,
    tip: 'Tip <b>safe</b>',
    error: '<img src=x onerror=alert(1)>',
  };
  const html = storageSenseGroup(s).value;
  assert.ok(!html.includes('<script>'), 'script tags must be escaped');
  assert.ok(!html.includes('<img src=x'), 'img tags must be escaped');
  assert.ok(html.includes('&lt;script&gt;alert(1)&lt;/script&gt;'));
  assert.ok(html.includes('<p class="callout" role="status">'), 'error uses standardized callout');

  const topErr = initialState();
  topErr.real = true;
  topErr.storageSenseError = 'registry read failed';
  assert.ok(storageSenseGroup(topErr).value.includes('<p class="callout" role="status">'), '!card error uses standardized callout');
}

// 5. Read-only contract check on Rust platform reader.
{
  const rs = readFileSync(resolve('src-tauri/src/platform/windows/storage_sense.rs'), 'utf8');
  assert.ok(rs.includes('open_subkey'), 'uses KEY_READ open_subkey');
  assert.ok(!rs.includes('create_subkey'), 'never creates registry keys');
  assert.ok(!rs.includes('set_value'), 'never writes registry values');
  assert.ok(!rs.includes('delete_'), 'never deletes registry values');
  assert.ok(!rs.includes('Command::new'), 'never spawns subprocesses');
}

console.log('storage-sense-test: ok');
