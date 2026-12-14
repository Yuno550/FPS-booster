// Design polish: soft Ignore link, neutral "Some difference" pill, no purple
// on Home, See fix links, the Menu in the slim top bar, one lit tab for
// History / This PC, and a space after the arrow in "What will this change?".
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
const css = readFileSync(resolve(dist.replace('file:///', ''), 'styles.css'), 'utf8');
const { initialState } = await import(`${dist}/js/mock.js`);
const { renderHome } = await import(`${dist}/js/views/home.js`);
const { renderSettings } = await import(`${dist}/js/views/settings.js`);
const { renderFixes } = await import(`${dist}/js/views/fixes.js`);
const { previewList } = await import(`${dist}/js/components/preview.js`);
const { fixIdForCheck } = await import(`${dist}/js/seeFix.js`);

// 1. Ignore is a soft grey-blue, gold stays for actions.
assert.match(css, /\.row-ignore \{[^}]*color: var\(--text-2\)/, 'Ignore is soft');
assert.match(css, /\.tag-pick \{ color: var\(--text-2\)/, 'informational tags are neutral');

// 2. Some difference is a neutral pill, and Home has no magenta or pink.
assert.match(css, /\.impact-some \{ color: var\(--text-2\)/);
for (const rule of ['.status-bad .dot', '.notice-bad', '.tag-bad', '.delta-down', '.ab-worse']) {
  const line = css.split('\n').find((l) => l.startsWith(rule + ' '));
  assert.ok(line && !/magenta|pink|216, 57, 149/.test(line), `${rule} uses coral, not magenta`);
}

// 3. Slim top bar with a Menu at 640px and below, one page scroll.
assert.match(css, /@media \(max-width: 640px\)[\s\S]*\.main \{ overflow: visible/);
assert.match(css, /@media \(max-width: 640px\)[\s\S]*min-width: 0; max-width: 100%; box-sizing: border-box/);

// 4. See fix on rows with a fix, and none on rows without.
const s = initialState();
const home = renderHome(s).value;
assert.ok(home.includes('data-action="seeFix" data-arg="gamemode"'), 'Game Mode row has See fix');
assert.equal(fixIdForCheck('Power plan', 'Switch (fix available)', s.fixes), 'power');
assert.equal(fixIdForCheck('Power plan', 'No fix here', s.fixes), null);
assert.equal(fixIdForCheck('Nope', 'x (fix available)', s.fixes), null);
assert.ok(renderFixes(s).value.includes('data-fixrow="gamemode"'), 'Fixes rows can be found by id');

// 5. History and This PC have their own tab and are not in the Settings list.
for (const a of ['history', 'pc']) {
  const o = renderSettings({ ...s, settingsArea: a }).value;
  assert.ok(!o.includes('class="subnav"'), `${a} opens without a second nav`);
}
assert.ok(renderSettings({ ...s, settingsArea: 'general' }).value.includes('class="subnav"'));

// 6. A space between the arrow and what follows.
const pv = previewList('x', [{ setting: 'A', place: 'p', now: '1', new: '2' }], false).value;
assert.match(pv, /→<\/span> <span class="sr-only">/);

// 7. Standalone This PC keeps subsequent group titles visible, and narrow rows wrap.
assert.match(css, /\.settings-body\.is-standalone > \.group:first-child > \.group-title:first-child \{/);
assert.match(css, /@media \(max-width: 600px\)[\s\S]*\.row,\s*\.row-top \{ flex-wrap: wrap; \}[\s\S]*\.row-value \{ white-space: normal; \}/);

// 8. Result chip sits in .row-meta, not .row-title.
const fixesHtml = renderFixes(s).value;
const dvrRow = fixesHtml.slice(fixesHtml.indexOf('data-fixrow="dvr"'), fixesHtml.indexOf('</li>', fixesHtml.indexOf('data-fixrow="dvr"')));
const dvrTitle = dvrRow.slice(dvrRow.indexOf('<p class="row-title">'), dvrRow.indexOf('</p>', dvrRow.indexOf('<p class="row-title">')));
const dvrMeta = dvrRow.slice(dvrRow.indexOf('<p class="row-meta">'), dvrRow.indexOf('</p>', dvrRow.indexOf('<p class="row-meta">')));
assert.ok(!dvrTitle.includes('tag-result'), 'result chip is not in .row-title');
assert.ok(dvrMeta.includes('tag-result'), 'result chip renders in .row-meta');
console.log('design polish: all passed');
