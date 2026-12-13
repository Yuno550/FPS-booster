// Esc closes the "Undo everything?" notice banner and returns focus to the button that opened it.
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
const { getState, update } = await import(`${dist}/js/store.js`);
const { actions } = await import(`${dist}/js/actions.js`);

// 1. askUndoAll opens the notice banner and dismissNotice closes it (preview and real mode).
for (const real of [false, true]) {
  update((s) => { Object.assign(s, initialState()); s.route = 'fixes'; s.real = real; s.notice = null; s.busy = null; });
  actions.askUndoAll('');
  assert.equal(getState().notice?.title, 'Put back every change TweakHawk made?', `askUndoAll opens banner (real=${real})`);
  actions.dismissNotice('');
  assert.equal(getState().notice, null, `dismissNotice clears banner (real=${real})`);
}

// 2. Esc handler in main.ts closes an open notice after dialogs and the Menu, and restores focus.
const mainTs = readFileSync(resolve('src/main.ts'), 'utf8').replace(/\r\n/g, '\n');
const esc = mainTs.slice(mainTs.indexOf("if (event.key !== 'Escape') return;"));
const escBlock = esc.slice(0, esc.indexOf("});") + 3);

assert.match(escBlock, /else if \(getState\(\)\.notice\) \{[\s\S]*actions\.dismissNotice\(''\);/, 'Esc dismisses an open notice');
assert.ok(escBlock.indexOf('navOpen') < escBlock.indexOf('getState().notice'), 'dialogs and narrow-width Menu win over notice');
assert.match(escBlock, /noticeOpener\s*\?\?\s*\(current\?\.title === t\('notice\.undoAllAsk'\) \? 'top-undo' : null\)/, 'falls back to top-undo for the Undo everything banner');
assert.match(escBlock, /\[data-key="\$\{CSS\.escape\(opener\)\}"\]/, 'restores focus to the opener button');
assert.match(escBlock, /\.page h1[\s\S]*#content[\s\S]*target\?\.focus\(\);/, 'falls back to heading or #content when opener is gone');

// 3. render() tracks noticeOpener when a notice opens and clears it when dismissed.
assert.match(mainTs, /if \(noticeIsNew\) noticeOpener = focusedKey && !focusedKey\.startsWith\('notice-'\) \? focusedKey : null;/, 'records opener when notice opens');
assert.match(mainTs, /if \(!s\.notice\) noticeOpener = null;/, 'clears opener when notice closes');

console.log('undo-banner-esc: Esc closes the Undo everything banner and restores focus');
