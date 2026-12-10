// Dec 10: "How to use TweakHawk", a short guide one step at a time. Its
// second step is the safety point: the restore point switch and the
// recovery kit, before any fix. The guide itself changes nothing: Take me
// there only opens a screen.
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
const { GUIDE_STEPS, guide, guideIndex } = await import(`${dist}/js/components/guide.js`);
const { applyConfirm } = await import(`${dist}/js/components/applySafety.js`);
const { renderSettings } = await import(`${dist}/js/views/settings.js`);
const { initialState } = await import(`${dist}/js/mock.js`);
const { t } = await import(`${dist}/js/i18n/index.js`);
const { en } = await import(`${dist}/js/i18n/en.js`);
const { getState, update } = await import(`${dist}/js/store.js`);
const { actions } = await import(`${dist}/js/actions.js`);

const page = (h) => h.value.replace(/&#39;/g, "'").replace(/&amp;/g, '&').replace(/&quot;/g, '"').replace(/&gt;/g, '>').replace(/&lt;/g, '<');
const tag = t('guide.safetyTag');

// --- 1. The steps: seven, safety point second, before Apply -------------------
assert.equal(GUIDE_STEPS.length, 7);
const ids = GUIDE_STEPS.map((g) => g.id);
assert.deepEqual(ids, ['check', 'safety', 'test', 'fixes', 'keep', 'extras', 'undo']);
assert.ok(ids.indexOf('safety') < ids.indexOf('fixes'), 'safety point comes before fixes');
assert.equal(GUIDE_STEPS.filter((g) => g.safety).length, 1, 'one safety point step');
for (const g of GUIDE_STEPS) {
  if (g.go) assert.ok(['home', 'fixes', 'presets', 'ports', 'results', 'settings'].includes(g.go), `${g.id} goes to a real screen`);
}
assert.equal(guideIndex(-3), 0);
assert.equal(guideIndex(99), 6);
assert.equal(guideIndex(NaN), 0);
assert.equal(guideIndex(2.5), 0);

// --- 2. The words: plain, no dashes, nothing it never does -------------------
const words = Object.entries(en).filter(([k]) => k.startsWith('guide.') || k === 'welcome.guide' || k.startsWith('shell.guide') || k.startsWith('settings.guide'));
assert.ok(words.length > 20);
for (const [k, v] of words) {
  assert.ok(!/[—–]/.test(v), `${k}: no em or en dash`);
  assert.ok(!/\bBIOS\b|overclock|\bXMP\b|\bEXPO\b|Defender/.test(v), `${k}: names nothing TweakHawk never touches`);
}
assert.ok(/restore point/i.test(en['guide.safety.how']) && /recovery kit/i.test(en['guide.safety.how']));
assert.ok(/Safety point/.test(en['guide.fixes.how']), 'the Fixes step points at the Safety point box');
assert.ok(/System Restore/.test(en['guide.undo.how']), 'how to use the restore point');

// --- 3. Each card: count, title, what, how, buttons ---------------------------
{
  const s = initialState();
  for (let i = 0; i < GUIDE_STEPS.length; i++) {
    s.howToStep = i;
    const o = page(guide(s));
    const g = GUIDE_STEPS[i];
    assert.ok(o.includes(t('guide.count', { n: String(i + 1), total: '7' })), `step ${i + 1} count`);
    assert.ok(o.includes(t(g.title)) && o.includes(t(g.what)) && o.includes(t(g.how)), `step ${g.id} text`);
    assert.ok(o.includes('role="dialog"') && o.includes('aria-modal="true"'));
    assert.equal(o.includes('data-action="howToGo"'), !!g.go, `${g.id}: Take me there only with a screen`);
    assert.equal(o.includes('data-key="howto-back"'), i > 0, 'Back from step 2 on');
    assert.ok(o.includes('data-key="howto-next"'), 'Next or Done is always there');
    assert.equal(o.includes(`>${t('guide.done')}<`), i === 6, 'Done on the last step');
    assert.equal(o.split('class="guide-dot ').length - 1, 7, 'seven dots');
    assert.ok(o.includes('aria-current="step"'));
    // Only the safety card has the switch and the kit.
    assert.equal(o.includes('data-key="howto-restore"'), !!g.safety);
    assert.equal(o.includes('data-action="exportRecovery"'), !!g.safety);
  }
}

// --- 4. The safety card: switch state, admin note, recovery news -------------
{
  const s = { ...initialState(), howToStep: 1 };
  s.settings = { ...s.settings, restorePoint: false };
  let o = page(guide(s));
  assert.ok(o.includes(tag), 'Safety point tag');
  assert.ok(o.includes(t('guide.safety.off')) && !o.includes('data-key="howto-restore" checked'));
  s.settings.restorePoint = true;
  o = page(guide(s));
  assert.ok(o.includes(t('guide.safety.on')) && o.includes('data-key="howto-restore" checked'));
  assert.ok(!o.includes(t('guide.safety.notAdmin')), 'no admin note in the preview');
  o = page(guide({ ...s, real: true, isAdmin: false }));
  assert.ok(o.includes(t('guide.safety.notAdmin')), 'admin note when not admin');
  o = page(guide({ ...s, real: true, isAdmin: true }));
  assert.ok(!o.includes(t('guide.safety.notAdmin')));
  o = page(guide({ ...s, busy: 'recovery' }));
  assert.ok(o.includes(t('settings.recovery.busy')) && o.includes('data-key="howto-kit" aria-disabled="true"'));
  // Only the recovery kit's own notice shows on the card.
  o = page(guide({ ...s, notice: { tone: 'good', title: t('notice.recoveryMade'), lines: ['Saved in Documents'] } }));
  assert.ok(o.includes('Saved in Documents'));
  o = page(guide({ ...s, notice: { tone: 'good', title: 'Applied 3 fixes', lines: ['other news'] } }));
  assert.ok(!o.includes('other news'), 'other notices stay off the card');
}

// --- 5. Safety point tags where the guide says to look -----------------------
{
  const s = initialState();
  let o = page(applyConfirm({ ...s, applyConfirm: { kind: 'fixes', arg: '', hide: false } }));
  assert.ok(o.includes(tag), 'tag on the restore point box before fixes');
  o = page(applyConfirm({ ...s, applyConfirm: { kind: 'preset', arg: '', hide: false } }));
  assert.ok(!o.includes(tag), 'presets have no restore point box');
  o = page(renderSettings({ ...s, settingsArea: 'safety' }));
  assert.ok(o.includes(`${t('settings.restorePoint')} <span class="tag tag-safety">${tag}</span>`), 'tag on the Settings switch');
  o = page(renderSettings({ ...s, settingsArea: 'general' }));
  assert.ok(o.includes('data-action="openHowTo" data-arg="start"'), 'Settings > General opens the guide');
}

// --- 6. Actions: open, step, go, close ----------------------------------------
{
  kept.clear();
  update((s) => Object.assign(s, initialState(), { welcome: true }));
  actions.openHowTo('start');
  assert.equal(getState().welcome, false, 'the welcome closes');
  assert.equal(kept.get('frameforge.welcomed'), '1', 'and stays closed');
  assert.equal(getState().howToOpen, true);
  assert.equal(getState().howToStep, 0);
  actions.howToStep('next');
  actions.howToStep('next');
  assert.equal(getState().howToStep, 2);
  actions.howToStep('back');
  assert.equal(getState().howToStep, 1);
  for (const bad of ['', 'x', '-1', '1e3', '<b>']) {
    actions.howToStep(bad);
    assert.equal(getState().howToStep, 1, `"${bad}" changes nothing`);
  }
  actions.howToStep('99');
  assert.equal(getState().howToStep, 6, 'clamped');
  actions.howToStep('next');
  assert.equal(getState().howToStep, 6);
  actions.howToStep('0');
  actions.howToStep('back');
  assert.equal(getState().howToStep, 0);

  // The switch on the card is Settings' own switch.
  actions.howToStep('1');
  const before = getState().settings.restorePoint;
  actions.toggleSetting('restorePoint');
  assert.equal(getState().settings.restorePoint, !before);
  assert.equal(getState().howToOpen, true, 'the guide stays open');
  actions.toggleSetting('restorePoint');

  // Take me there: Settings > Safety for the safety point.
  actions.howToGo('');
  assert.equal(getState().howToOpen, false);
  assert.equal(getState().route, 'settings');
  assert.equal(getState().settingsArea, 'safety');
  // It opens again where it was left, or from the start.
  actions.openHowTo('');
  assert.equal(getState().howToStep, 1);
  actions.howToStep('next');
  actions.howToGo('');
  assert.equal(getState().route, 'results');
  actions.openHowTo('start');
  assert.equal(getState().howToStep, 0);
  actions.howToStep('4'); // Keep or Undo: no screen, Take me there not shown
  actions.closeHowTo('');
  assert.equal(getState().howToOpen, false);

  // Not on top of "Back up before applying?".
  update((s) => { s.applyConfirm = { kind: 'fixes', arg: '', hide: false }; });
  actions.openHowTo('start');
  assert.equal(getState().howToOpen, false);
  update((s) => { s.applyConfirm = null; });
}

// --- 7. Wiring: welcome, top bar, Esc, and no second openGuide ---------------
{
  const main = readFileSync(resolve('src/main.ts'), 'utf8');
  assert.ok(main.includes('data-action="openHowTo" data-arg="start" data-key="welcome-howto"'), 'welcome offers the guide');
  assert.ok(main.includes('data-action="openHowTo" data-key="top-howto"'), 'top bar Guide button');
  assert.ok(main.includes("else if (getState().howToOpen) actions.closeHowTo('')"), 'Esc closes it');
  assert.ok(/if \(s\.howToOpen\) return html`<div class="frame-behind" inert>/.test(main), 'the app is inert behind it');
  const guideSrc = readFileSync(resolve('src/components/guide.ts'), 'utf8');
  assert.ok(!/backend\./.test(guideSrc), 'the guide calls nothing on the Windows side itself');
}

console.log('guide-test: ok');
