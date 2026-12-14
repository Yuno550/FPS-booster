// Wake-cause explainer on This PC: checks preview cards, all real-mode states
// (found, noHistory, noSource, unknown, loading, errors), HTML escaping of
// Windows strings, read-only guarantees, and no em dashes in copy.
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
const { sampleWake, wakeGroup } = await import(`${dist}/js/views/wake.js`);
const { en } = await import(`${dist}/js/i18n/en.js`);
const { t } = await import(`${dist}/js/i18n/index.js`);

const decode = (h) => h.value.replace(/&#39;/g, "'").replace(/&amp;/g, '&');
const pcPage = (state) => decode(renderSettings({ ...state, settingsArea: 'pc' }));
const real = (wake, wakeError = '') => ({ ...initialState(), real: true, wake, wakeError });

// --- 1. Preview mode shows sample wake card on This PC ---------------------
{
  const laptop = pcPage({ ...initialState(), samplePc: 'gaming' });
  assert.ok(laptop.includes(t('wake.group')), 'Wake card renders on This PC');
  assert.ok(laptop.includes('Intel(R) Wi-Fi 6E AX211 160MHz'), 'gaming laptop sample shows Wi-Fi wake');
  assert.ok(laptop.includes('HID-compliant mouse'), 'gaming laptop sample shows armed mouse');
  assert.ok(!laptop.includes('Can wake'), 'no redundant Can wake label on armed rows');
  assert.ok(laptop.includes(t('wake.readOnly')), 'read-only note shown');
  assert.ok(laptop.includes(t('wake.sample.source')), 'card.source shown in footer');

  const desktop = pcPage({ ...initialState(), samplePc: 'desktop' });
  assert.ok(desktop.includes(t('wake.kind.powerButton')), 'desktop sample shows Power button wake');
  assert.ok(desktop.includes('HID Keyboard Device'), 'desktop sample shows armed keyboard');
  assert.equal(sampleWake('gaming').status, 'found');
  assert.equal(sampleWake('desktop').status, 'found');
}

// --- 2. Real mode states: found, noHistory, noSource, unknown, loading -----
{
  const foundCard = {
    status: 'found',
    sources: [
      {
        kind: 'timer',
        label: 'Scheduled task: Universal Orchestrator Start',
        detail: 'Windows Update scheduled task',
        explain: 'A scheduled task or app timer woke your PC from sleep.',
      },
    ],
    armed: ['HID-compliant mouse'],
    armedError: null,
    error: null,
    source: 'Read from Windows (powercfg /lastwake and wake_armed)',
  };
  const p = pcPage(real(foundCard));
  assert.ok(p.includes('Scheduled task: Universal Orchestrator Start'), 'timer label shown');
  assert.ok(p.includes('Windows Update scheduled task'), 'timer detail shown');
  assert.ok(p.includes(t('wake.kind.timer')), 'timer tag shown');
  assert.ok(p.includes('data-action="loadWake"'), 'Read again button in real mode');

  const noHist = wakeGroup(real({ ...foundCard, status: 'noHistory', sources: [], armed: [] })).value;
  assert.ok(noHist.includes('No wake recorded since this PC started'), 'noHistory message');
  assert.ok(noHist.includes(t('wake.armedNone')), 'empty armed list message');

  const noSrc = decode(wakeGroup(real({ ...foundCard, status: 'noSource', sources: [] })));
  assert.ok(noSrc.includes('Modern Standby'), 'noSource Modern Standby note');

  const unk = decode(wakeGroup(real({ ...foundCard, status: 'unknown', sources: [], error: 'powercfg failed', armedError: 'denied' })));
  assert.ok(unk.includes("Couldn't verify: powercfg failed"), 'unknown error shown');
  assert.ok(unk.includes("Couldn't verify which devices can wake this PC: denied"), 'armedError shown');
  assert.equal((unk.match(/<p class="callout" role="status">/g) ?? []).length, 2, 'unknown and armedError use standardized callout');

  const loading = decode(wakeGroup(real(null, '')));
  assert.ok(loading.includes(t('wake.loading')), 'loading message before first read');

  const errOnly = decode(wakeGroup(real(null, 'backend timeout')));
  assert.ok(errOnly.includes('backend timeout'), 'top-level error shown');
  assert.ok(errOnly.includes('<p class="callout" role="status">'), 'top-level error uses standardized callout');
  assert.ok(errOnly.includes('data-action="loadWake"'), 'Read again stays visible in !card error state');
}

// --- 3. Anything from Windows is escaped (XSS protection) ------------------
{
  const bad = '<img src=x onerror=alert(1)>';
  const htmlOut = wakeGroup(real({
    status: 'found',
    sources: [{ kind: 'device', label: bad, detail: bad, explain: bad }],
    armed: [bad],
    armedError: null,
    error: null,
    source: bad,
  })).value;
  assert.ok(!htmlOut.includes('<img'), 'no raw HTML from Windows wake fields');
  assert.ok(htmlOut.includes('&lt;img src=x onerror=alert(1)&gt;'), 'escaped HTML present');
}

// --- 4. Strictly read-only in UI and Windows runner ------------------------
{
  const previewOut = wakeGroup(initialState()).value;
  assert.ok(!previewOut.includes('<button'), 'no buttons in preview mode');

  const realOut = wakeGroup(real(sampleWake('gaming'))).value;
  const actions = [...realOut.matchAll(/data-action="([^"]+)"/g)].map((m) => m[1]);
  assert.deepEqual(actions, ['loadWake'], 'only read-only refresh action exists');

  const winWakeRs = readFileSync(resolve('src-tauri', 'src', 'platform', 'windows', 'wake.rs'), 'utf8');
  assert.ok(winWakeRs.includes('"/lastwake"') && winWakeRs.includes('"wake_armed"'), 'uses read-only powercfg flags');
  for (const forbidden of ['/devicedisablewake', '/deviceenablewake', '/setactive', '/change', '/hibernate', '/waketimers']) {
    assert.ok(!winWakeRs.includes(forbidden), `windows/wake.rs never runs ${forbidden}`);
  }
}

// --- 5. No em dashes in any wake.* copy ------------------------------------
{
  for (const [k, v] of Object.entries(en)) {
    if (k.startsWith('wake.')) {
      assert.ok(!v.includes('—'), `no em dash in ${k}`);
    }
  }
}

console.log('wake-cause-test: ok');
