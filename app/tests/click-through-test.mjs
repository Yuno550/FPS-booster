// Dec 13: fixes from the full click-through of the integration build.
// 1. Esc closes the Menu on a narrow window (it only closed dialogs before).
// 2. History and This PC showed their name twice (the page h1 and the
//    section h2 under it). The h2 now stays for screen readers only.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

const kept = new Map();
globalThis.localStorage = {
  getItem: (k) => (kept.has(k) ? kept.get(k) : null),
  setItem: (k, v) => kept.set(k, String(v)),
  removeItem: (k) => kept.delete(k),
};
globalThis.window = { setInterval() { return 1; }, clearInterval() {}, setTimeout() { return 1; }, clearTimeout() {} };

const dist = process.argv[2];
const { initialState } = await import(`${dist}/js/mock.js`);
const { renderSettings } = await import(`${dist}/js/views/settings.js`);

const read = (f) => readFileSync(resolve(f), 'utf8').replace(/\r\n/g, '\n');
const mainTs = read('src/main.ts');
const css = read('public/styles.css');

// 1. Esc on an open Menu closes it and gives focus back to the Menu button.
const esc = mainTs.slice(mainTs.indexOf("if (event.key !== 'Escape') return;"));
assert.match(esc.slice(0, 600), /else if \(getState\(\)\.navOpen\) \{\s*actions\.toggleNav\(''\);\s*document\.querySelector<HTMLElement>\('\.menu-btn'\)\?\.focus\(\);/);
// Dialogs still win over the Menu.
assert.ok(esc.indexOf('dismissWelcome') < esc.indexOf('navOpen'));

// 2. Standalone History and This PC render in the marked body; Settings itself doesn't.
const html = (area) => {
  const s = initialState();
  s.route = 'settings';
  s.settingsArea = area;
  return String(renderSettings(s));
};
for (const area of ['history', 'pc']) {
  const out = html(area);
  assert.ok(out.includes('settings-body is-standalone'), `${area} opens as its own page`);
  assert.equal((out.match(/<h1/g) ?? []).length, 1);
}
for (const area of ['general', 'display']) {
  assert.ok(!html(area).includes('is-standalone'), `${area} stays inside Settings`);
}
const rule = css.indexOf('.settings-body.is-standalone > .group:first-child > .group-title:first-child {');
assert.ok(rule > 0, 'only the first standalone group title is hidden visually');
assert.ok(!css.includes('.settings-body.is-standalone > .group > .group-title:first-child'), 'later This PC section headings stay visible');
assert.match(css.slice(rule, rule + 260), /clip: rect\(0 0 0 0\)/);
// Kept for screen readers: it is clipped, never display:none.
assert.doesNotMatch(css.slice(rule, rule + 260), /display:\s*none/);

console.log('click-through: Esc closes the Menu, History and This PC show their name once');
