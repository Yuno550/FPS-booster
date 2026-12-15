// Dec 13: Storage Map, System Status, SSD health and the old installer
// sweeper. The math lives in frameforge-core (treemap.rs, vitals.rs,
// ssd_health.rs, installers.rs, storage_walk.rs) with its own tests; this
// checks the preview's mirror of the layout, the two new tabs, the Clean up
// hero and the safety lines on both sides.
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
const { squarify, share, sampleView, flatten, MAP_W, MAP_H, MAP_KEEP } = await import(`${dist}/js/treemap.js`);
const { sampleDrive, sampleSsd, sampleProcesses, sampleInstallers } = await import(`${dist}/js/sampleStorage.js`);
const { renderStorage, ssdBadge } = await import(`${dist}/js/views/storage.js`);
const { renderStatus, tickStatusPage, rateWords } = await import(`${dist}/js/views/status.js`);
const { renderFixes } = await import(`${dist}/js/views/fixes.js`);
const { actions } = await import(`${dist}/js/actions.js`);
const { getState, update } = await import(`${dist}/js/store.js`);

const read = (f) => readFileSync(resolve(f), 'utf8').replace(/\r\n/g, '\n');
const main = read('src/main.ts');
const mainRs = read('src-tauri/src/main.rs');
const winScan = read('src-tauri/src/platform/windows/storage_scan.rs');
const winReveal = read('src-tauri/src/platform/windows/reveal.rs');
const winInst = read('src-tauri/src/platform/windows/installers.rs');
const winSsd = read('src-tauri/src/platform/windows/ssd_health.rs');
const coreInst = read('src-tauri/core/src/installers.rs');
const coreTree = read('src-tauri/core/src/treemap.rs');
const styles = read('public/styles.css');

const fresh = (route) => update((s) => { Object.assign(s, initialState()); s.route = route; });

// --- 1. The layout fills the box, in order, with no gaps --------------------
{
  const sizes = [500, 300, 120, 50, 20, 10];
  const tiles = squarify(sizes, MAP_W, MAP_H);
  assert.equal(tiles.length, sizes.length);
  const area = tiles.reduce((a, t) => a + t.w * t.h, 0);
  assert.ok(Math.abs(area - 1) < 1e-9, `tiles cover the box (${area})`);
  for (const t of tiles) {
    assert.ok(t.x >= 0 && t.y >= 0 && t.x + t.w <= 1 + 1e-9 && t.y + t.h <= 1 + 1e-9, 'tile stays inside');
    const want = sizes[t.index] / 1000;
    assert.ok(Math.abs(t.w * t.h - want) < 1e-9, 'area matches its share');
  }
  assert.deepEqual(squarify([], MAP_W, MAP_H), []);
  assert.deepEqual(squarify([0, 0], MAP_W, MAP_H), []);
  assert.equal(share(1, 0), 0);
  assert.equal(share(25, 100), 25);
}

// --- 2. The preview view: ranked, capped, Look closer ------------------------
{
  const root = sampleDrive();
  const v = sampleView(root, 0);
  assert.ok(v && v.entries.length > 0);
  assert.equal(v.crumbs.length, 1);
  for (let i = 1; i < v.entries.length; i += 1) {
    if (v.entries[i].id !== null) assert.ok(v.entries[i - 1].bytes >= v.entries[i].bytes, 'biggest first');
  }
  assert.ok(v.entries.length <= MAP_KEEP + 1);
  assert.ok(v.entries.every((e) => e.tile), 'every entry has a tile');
  const all = flatten(root);
  const unreadId = all.findIndex((n) => n.unread);
  assert.ok(unreadId > 0, 'the sample has a folder past the scan depth');
  const u = sampleView(root, unreadId);
  assert.equal(u.needsScan, true);
  assert.ok(u.crumbs.length > 1);
  const fileId = all.findIndex((n) => !n.children && !n.unread);
  assert.equal(sampleView(root, fileId), null, 'files have no view');
  const usersFolder = all.find((n) => n.name === 'Users');
  assert.deepEqual(usersFolder.children.map((c) => c.name), ['Player'], 'the only sample user folder is the made-up Player');
}

// --- 3. Storage tab: drives, scan, drill down, Explorer, escaping -------------
{
  assert.ok(main.includes("'ports', 'apps', 'storage', 'status', 'settings'"));
  fresh('storage');
  let out = renderStorage(getState()).value;
  assert.ok(out.includes('data-action="scanStorage"'));
  assert.ok(out.includes('C:') && out.includes('D:'));
  actions.scanStorage('');
  assert.ok(getState().storage.progress?.running);
  out = renderStorage(getState()).value;
  assert.ok(out.includes('data-action="stopStorage"'), 'a running scan can be stopped');
  actions.stopStorage('');
  assert.equal(getState().storage.progress.cancelled, true);
  actions.storageGo('0');
  out = renderStorage(getState()).value;
  assert.ok(out.includes('<svg') && out.includes('<title>'), 'treemap with hover text');
  assert.ok(out.includes('data-action="storageOpen"'), 'Open in File Explorer');
  assert.ok(!/data-action="[^"]*(delete|remove|recycle)/i.test(out), 'the map offers no delete');
  // Go into the folder that needs a closer look and read it.
  const unreadId = flatten(sampleDrive()).findIndex((n) => n.unread);
  actions.storageGo(String(unreadId));
  assert.equal(getState().storage.view.needsScan, true);
  assert.ok(renderStorage(getState()).value.includes('data-action="storageCloser"'));
  actions.storageCloser('');
  assert.equal(getState().storage.view.needsScan, false);
  assert.ok(getState().storage.view.entries.length > 0);
  actions.storageGo('-1');
  actions.storageGo('abc');
  assert.ok(getState().storage.view, 'bad ids are ignored');
  // Names from disk are escaped.
  update((s) => { s.storage.view.entries[0].name = '<img src=x onerror=alert(1)>'; s.storage.view.crumbs[0].name = '"><b>'; });
  out = renderStorage(getState()).value;
  assert.ok(!out.includes('<img src=x') && !out.includes('"><b>'), 'folder names are escaped');
  actions.storageOpen('0');
  assert.ok(getState().notice, 'the preview says Explorer opens in the app');
}

// --- 4. System Status: cards, table, sort, SSD, pause, tick in place ----------
{
  fresh('status');
  let out = renderStatus(getState()).value;
  for (const key of ['data-tick="status-cards"', 'data-tick="proc-body"', 'aria-sort', 'data-action="sortProcesses"']) assert.ok(out.includes(key), key);
  assert.ok(!out.includes('callout'), 'no paused note while nothing runs');
  assert.ok(out.includes('class="vitals-grid"') && !out.includes('class="bento"'), "Status keeps off Home's bento layout class");
  assert.equal((styles.match(/^\.bento \{/gm) ?? []).length, 1, 'only Home defines .bento');
  actions.sortProcesses('name');
  const names = getState().status.processes.map((p) => p.name.toLowerCase());
  assert.deepEqual(names, [...names].sort((a, b) => a.localeCompare(b)));
  actions.sortProcesses('cpu');
  const cpus = getState().status.processes.map((p) => p.cpu);
  assert.deepEqual(cpus, [...cpus].sort((a, b) => b - a));
  actions.sortProcesses('evil');
  assert.equal(getState().status.sort, 'cpu');
  assert.ok(sampleProcesses(0, 'ram').length <= 15, 'top 15 at most');
  update((s) => { s.status.processes[0].name = '<script>x</script>'; });
  out = renderStatus(getState()).value;
  assert.ok(!out.includes('<script>x'), 'program names are escaped');
  update((s) => { s.activeProfile = 'Valorant'; });
  out = renderStatus(getState()).value;
  assert.ok(out.includes('Valorant'), 'Gaming Mode shows the paused note');
  assert.ok(main.includes("if (s.route === 'status') readStatus("), 'the live loop reads status');
  assert.ok(main.includes('preventScroll: noticeIsNew || next === same'), 'a timed redraw keeps the scroll, focus or not');
  // tickStatusPage swaps only the two ticking parts.
  const parts = {};
  const root = { querySelector: (sel) => (parts[sel] ??= { innerHTML: '', querySelectorAll: () => [] }) };
  tickStatusPage(root, getState());
  assert.ok(parts['[data-tick="status-cards"]'].innerHTML.length > 0);
  assert.ok(parts['[data-tick="proc-body"]'].innerHTML.includes('<tr'));
  assert.equal(rateWords(null), '–');
  // SSD badges.
  const ssd = sampleSsd();
  assert.ok(ssd.some((d) => d.status === 'warn'));
  assert.ok(ssdBadge(ssd, 'C:').value.includes('tag-'));
  assert.equal(ssdBadge(null, 'Z:').value, '');
}

// --- 5. Clean up hero and old installers: none ticked, ask, Recycle Bin ------
{
  fresh('fixes');
  let out = renderFixes(getState()).value;
  assert.ok(out.includes('clean-hero'));
  assert.ok(out.includes('ready to review'));
  assert.ok(out.includes('aria-expanded="false"'), 'checklist starts closed');
  actions.toggleCleanup('');
  out = renderFixes(getState()).value;
  assert.ok(out.includes('aria-expanded="true"'));
  const list = sampleInstallers();
  assert.ok(list.length > 0);
  assert.deepEqual(getState().sweep.picked, [], 'none ticked to begin with');
  for (const x of list) assert.ok(out.includes(x.name), `${x.name} listed`);
  actions.recycleInstallers('');
  assert.equal(getState().sweep.list.length, list.length, 'nothing moves without a tick and a yes');
  actions.toggleInstaller(list[0].name);
  actions.toggleInstaller('not-in-list.exe');
  assert.deepEqual(getState().sweep.picked, [list[0].name]);
  actions.recycleInstallers('');
  assert.equal(getState().sweep.list.length, list.length, 'still asks first');
  actions.askRecycleInstallers('');
  assert.equal(getState().sweep.confirm, true);
  out = renderFixes(getState()).value;
  assert.ok(out.includes('Recycle Bin'));
  actions.recycleInstallers('');
  assert.equal(getState().sweep.list.length, list.length - 1);
  assert.deepEqual(getState().sweep.picked, []);
  assert.equal(getState().sweep.note.tone, 'good');
}

// --- 6. Safety lines on the Rust side -----------------------------------------
{
  for (const cmd of ['storage_scan', 'storage_cancel', 'storage_view', 'storage_open', 'system_vitals', 'top_processes', 'ssd_health', 'old_installers', 'recycle_installers']) {
    assert.ok(mainRs.includes(cmd), `${cmd} is wired`);
  }
  assert.ok(/REPARSE/i.test(winScan), 'the scan skips reparse points');
  assert.ok(!/remove_file|remove_dir|DeleteFile/i.test(winScan + winReveal), 'scan and Explorer never delete');
  assert.ok(winInst.includes('FOF_ALLOWUNDO'), 'installers go to the Recycle Bin');
  assert.ok(!/remove_file|DeleteFileW/.test(winInst), 'no permanent delete');
  assert.ok(winSsd.includes('MSFT_StorageReliabilityCounter'));
  assert.ok(coreInst.includes('14'), 'older than 14 days');
  assert.ok(!/GPL|Mole/i.test(coreTree), 'original code');
  const all = [winScan, winReveal, winInst, winSsd].join('\n');
  assert.ok(!/reqwest|http:\/\/|https:\/\//.test(all), 'no internet calls');
  assert.ok(/\.quiet[^{]*\{[^}]*transition:\s*none/.test(styles) || styles.includes('.quiet .bar'), 'motion stops in Gaming Mode');
}

console.log('storage map, status, ssd and sweeper: all passed');
