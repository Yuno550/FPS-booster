// Dec 13: the Look page. Six Windows appearance settings, each one undoable
// change in the user's own account, each with a source link. The rules are
// tested in frameforge-core (look.rs); this checks the page, its wiring and
// that every card has a source and sits in the same Apply/Undo pipeline
// (backup first, read back, History) as Background apps.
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
const { renderLook, SOURCES } = await import(`${dist}/js/views/look.js`);
const { LOOK_IDS } = await import(`${dist}/js/sampleLook.js`);
const { actions } = await import(`${dist}/js/actions.js`);
const { getState, update } = await import(`${dist}/js/store.js`);

const read = (f) => readFileSync(resolve(f), 'utf8').replace(/\r\n/g, '\n');
const mainRs = read('src-tauri/src/main.rs');
const winLook = read('src-tauri/src/platform/windows/look.rs');
const coreLook = read('src-tauri/core/src/look.rs');
const fresh = () => update((s) => { Object.assign(s, initialState()); s.route = 'look'; });

// 1. Six cards, each with a source link, each named in core.
assert.equal(LOOK_IDS.length, 6);
for (const id of LOOK_IDS) {
  assert.ok(/^https:\/\/\S+$/.test(SOURCES[id] ?? ''), `${id} has a source link`);
  assert.ok(coreLook.includes(`"${id}"`), `${id} is in core/src/look.rs`);
  assert.ok(coreLook.includes(SOURCES[id]), `${id}'s source is in the Rust notes too`);
}

// 2. The page draws every card with a Turn on button and no Undo yet.
fresh();
let page = String(renderLook(getState()));
for (const id of LOOK_IDS) assert.ok(page.includes(`data-look-card="${id}"`), `${id} is drawn`);
assert.ok(!page.includes('data-action="lookUndo"'), 'nothing to undo yet');
assert.equal((page.match(/data-action="lookSet"/g) ?? []).length, 6);
assert.ok(page.includes('class="btn btn-small" data-action="loadLook"'), 'Refresh uses .btn-small, not .btn-primary');
assert.ok(!page.includes('class="btn btn-primary" data-action="loadLook"'), 'Refresh is not a primary CTA');
assert.ok(page.includes('<details class="tech"><summary>Technical details</summary><p class="mono">Source: https://'), 'source URL is tucked inside Technical details');
assert.ok(page.includes('<details class="tech"><summary>Technical details</summary><p class="mono preview-place">HKCU:\\'), 'registry path is tucked inside Technical details');

// 3. In the preview a switch changes only the sample, and Undo puts it back.
actions.lookSet('look-dark');
assert.equal(getState().look.report.cards.find((c) => c.id === 'look-dark').state, 'on');
page = String(renderLook(getState()));
assert.ok(page.includes('data-action="lookUndo" data-arg="look-dark"'));
actions.lookUndo('look-dark');
const back = getState().look.report.cards.find((c) => c.id === 'look-dark');
assert.equal(back.state, 'off');
assert.equal(back.ours, false);

// 4. Ids it doesn't know are ignored.
actions.lookSet('look-nonsense');
assert.equal(getState().look.report.cards.length, 6);

// 5. The Rust side: commands check ids, run one at a time, back up first and write History.
assert.ok(/look_set[\s\S]*CARD_IDS\.contains/.test(mainRs) && /look_undo[\s\S]*CARD_IDS\.contains/.test(mainRs));
for (const c of ['look_read', 'look_set', 'look_undo']) assert.ok(mainRs.includes(`            ${c},`), `${c} is registered`);
assert.ok(winLook.includes('set_with_backup') && winLook.includes('app_change') && winLook.includes('undo_step_for'));
assert.ok(!/HKLM/.test(winLook + coreLook.replace(/\/\/!.*$/gm, '')), 'your own account only');
console.log('look page ok');
