// Dec 12: the Background apps tab. Chrome and Edge get browser policies
// (Memory Saver, sleeping tabs, graphics acceleration), Discord gets its
// hardware acceleration switch only while it's closed, Wallpaper Engine can
// stop while Game mode is on, and a meter shows what these apps cost right
// now. The rules themselves are tested in frameforge-core (bgapps.rs); this
// checks the tab, its asks and the Undo wiring on both sides.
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
const { renderApps, ASKS_TWICE, STEP_IDS, useText, ramText } = await import(`${dist}/js/views/apps.js`);
const { sampleCost } = await import(`${dist}/js/sampleApps.js`);
const { actions } = await import(`${dist}/js/actions.js`);
const { getState, update } = await import(`${dist}/js/store.js`);
const { gameModeDoesSomething } = await import(`${dist}/js/profiles.js`);

const read = (f) => readFileSync(resolve(f), 'utf8').replace(/\r\n/g, '\n');
const main = read('src/main.ts');
const mainRs = read('src-tauri/src/main.rs');
const winBg = read('src-tauri/src/platform/windows/bgapps.rs');
const winMod = read('src-tauri/src/platform/windows/mod.rs');
const fixesRs = read('src-tauri/src/platform/windows/fixes.rs');
const parse = read('src-tauri/core/src/parse.rs');
const coreBg = read('src-tauri/core/src/bgapps.rs');
const ps = read('../fps-booster.ps1');
const readme = read('README.md');

const fresh = () => update((s) => { Object.assign(s, initialState()); s.route = 'apps'; });

// --- 1. The tab is in the sidebar and draws ----------------------------------
{
  assert.ok(main.includes("'ports', 'apps', 'storage', 'status', 'settings'"), 'Background apps sits after USB ports');
  assert.ok(main.includes("apps: { label: 'nav.apps', icon: 'apps', render: renderApps }"));
  fresh();
  const out = renderApps(getState()).value;
  for (const id of ['chrome-memsaver', 'chrome-hwaccel', 'edge-sleeping-tabs', 'edge-hwaccel', 'discord-hwaccel']) {
    assert.ok(out.includes(`data-apps-card="${id}"`), `${id} has a row`);
  }
  for (const name of ['Chrome', 'Discord', 'Wallpaper Engine', 'Edge', 'Steam', 'Spotify']) assert.ok(out.includes(name), `${name} shows`);
  assert.ok(out.includes('What this tab never does'));
  assert.ok(out.includes('data-apps="cost"'), 'the cost meter shows');
}

// --- 2. Graphics switches ask twice; the rest change at once ----------------
{
  assert.deepEqual([...ASKS_TWICE].sort(), ['chrome-hwaccel', 'discord-hwaccel', 'edge-hwaccel']);
  fresh();
  actions.appsSet('chrome-hwaccel:off');
  assert.equal(getState().apps.confirm, 'chrome-hwaccel', 'asks first');
  assert.equal(getState().apps.report.cards.find((c) => c.id === 'chrome-hwaccel').state, 'default', 'nothing changed yet');
  let out = renderApps(getState()).value;
  assert.ok(out.includes('Yes, turn it off') && out.includes('costs CPU'), 'says what it costs');
  actions.appsCancel();
  assert.equal(getState().apps.confirm, null);
  actions.appsConfirm('chrome-hwaccel');
  assert.equal(getState().apps.report.cards.find((c) => c.id === 'chrome-hwaccel').state, 'default', 'Yes only works while asked');

  actions.appsSet('discord-hwaccel:off');
  out = renderApps(getState()).value;
  assert.ok(out.includes('screen sharing may look worse'), 'Discord says its own catch');
  actions.appsConfirm('discord-hwaccel');
  const d = getState().apps.report.cards.find((c) => c.id === 'discord-hwaccel');
  assert.ok(d.state === 'off' && d.ours, 'changed after Yes');
  assert.equal(getState().apps.confirm, null);

  actions.appsSet('chrome-memsaver:on');
  const m = getState().apps.report.cards.find((c) => c.id === 'chrome-memsaver');
  assert.ok(m.state === 'on' && m.ours, 'Memory Saver needs no second ask');
}

// --- 3. Undo ------------------------------------------------------------------
{
  actions.appsUndo('chrome-memsaver');
  const m = getState().apps.report.cards.find((c) => c.id === 'chrome-memsaver');
  assert.ok(m.state === 'default' && !m.ours, 'Undo puts it back');
  actions.appsUndo('edge-hwaccel');
  assert.equal(getState().apps.note?.card, 'chrome-memsaver', 'Undo on a card TweakHawk never set does nothing');
  fresh();
  actions.appsSet('edge-sleeping-tabs:on');
  const out = renderApps(getState()).value;
  assert.ok(out.includes('data-action="appsUndo" data-arg="edge-sleeping-tabs"'), 'a set card shows Undo');
  assert.ok(!out.includes('data-action="appsUndo" data-arg="chrome-memsaver"'), 'an untouched card shows none');
}

// --- 4. Step ticks are kept ---------------------------------------------------
{
  fresh();
  const id = STEP_IDS[0];
  actions.appsStepDone(id);
  assert.ok(getState().apps.done.includes(id));
  assert.ok(JSON.parse(kept.get('frameforge.appsDone')).includes(id), 'kept across restarts');
  actions.appsStepDone('not-a-step');
  assert.ok(!getState().apps.done.includes('not-a-step'), 'only known steps');
  actions.appsStepDone(id);
  assert.ok(!getState().apps.done.includes(id), 'ticks off again');
}

// --- 5. The cost meter --------------------------------------------------------
{
  const rows = sampleCost(0);
  assert.equal(ramText(2.1 * 1024 ** 3), '2.1 GB');
  assert.equal(ramText(610 * 1024 ** 2), '610 MB');
  assert.ok(useText(rows[0]).startsWith('2.1 GB memory · ') && useText(rows[0]).endsWith(' graphics card'));
  assert.equal(useText({ family: 'X', count: 1, ram: 1024 ** 2, cpu: null, gpu: null }), '1 MB memory · – CPU · – graphics card', 'a dash, not 0, before Windows answers');
  update((s) => { s.apps.cost = []; });
  assert.ok(renderApps(getState()).value.includes('None of these apps are running right now.'));
}

// --- 6. Game mode with only Wallpaper Engine on -------------------------------
{
  const base = { ...initialState().settings, gameModePowerPlan: false, gameModeCalmApps: false, gameModeStopWallpaper: false };
  assert.equal(gameModeDoesSomething(base), false);
  assert.equal(gameModeDoesSomething({ ...base, gameModeStopWallpaper: true }), true, 'Wallpaper Engine alone is enough');
  assert.equal(initialState().settings.gameModeStopWallpaper, false, 'off until they turn it on');
}

// --- 7. Rust side -------------------------------------------------------------
{
  for (const c of ['bg_apps_read', 'bg_apps_set', 'bg_apps_undo', 'bg_apps_cost']) {
    assert.ok(mainRs.includes(`async fn ${c}(`) && mainRs.includes(`            ${c},`), `${c} is a registered command`);
  }
  assert.ok(winBg.includes('if let Some(open) = builds.iter().find(|b| b.running)'), 'Discord is refused while open');
  assert.ok(!/taskkill|TerminateProcess|\.kill\(\)\s*;?\s*\/\/ discord/i.test(winBg.replace(/let _ = child\.kill\(\);/g, '')), 'never closes an app');
  assert.ok(winBg.includes('files::set_wallpaper_mark') && winBg.includes('files::clear_wallpaper_mark'), 'remembers that it stopped Wallpaper Engine');
  assert.ok(fixesRs.includes('bgapps::wallpaper_play()'), 'Game mode off starts it again');
  assert.ok(winMod.includes('bgapps::undo_all_apps()'), 'Undo everything covers Discord');
  assert.ok(!/Preferences|Secure Preferences/.test(winBg), "never edits Chrome's own files");
  assert.ok(coreBg.includes('POLICY_PLACES'));
}

// --- 8. Undo knows the policies, in the app and in the script ---------------
{
  const values = [
    ['Google\\Chrome', 'HighEfficiencyModeEnabled', '0, 1'],
    ['Google\\Chrome', 'MemorySaverModeSavings', '0, 1, 2'],
    ['Google\\Chrome', 'HardwareAccelerationModeEnabled', '0, 1'],
    ['Microsoft\\Edge', 'HardwareAccelerationModeEnabled', '0, 1'],
    ['Microsoft\\Edge', 'SleepingTabsEnabled', '0, 1'],
    ['Microsoft\\Edge', 'SleepingTabsTimeout', '30, 300, 900, 1800, 3600, 7200, 10800, 21600, 43200'],
  ];
  for (const [key, name, allowed] of values) {
    assert.ok(ps.includes(`@{ Key = 'SOFTWARE\\Policies\\${key}'; Name = '${name}'; Allowed = @(${allowed}) }`), `script Undo knows ${key} ${name}`);
    assert.ok(parse.includes(`(r"SOFTWARE\\Policies\\${key}", "${name}",`), `app Undo knows ${key} ${name}`);
  }
  const rsCount = Number(/UNDO_MACHINE_VALUES: \[\(&str, &str, &\[u32\]\); (\d+)\]/.exec(parse)[1]);
  const psList = ps.slice(ps.indexOf('$script:UndoMachineValues'), ps.indexOf('\n)', ps.indexOf('$script:UndoMachineValues')));
  assert.equal((psList.match(/@\{ Key = /g) ?? []).length, rsCount, 'the script and the app know the same values');
}

// --- 9. Fixes from the first Windows build ---------------------------------
{
  const actionsTs = read('src/actions.ts');
  const reload = actionsTs.slice(actionsTs.indexOf('function reloadAppsIfLoaded'), actionsTs.indexOf('}', actionsTs.indexOf('function reloadAppsIfLoaded')));
  assert.ok(reload.includes('!st.real') && !reload.includes('update('), "a check's end doesn't redraw for this tab (it cut the rows' entrance short)");
  assert.ok(winMod.includes('#[cfg(test)]\npub fn game_mode('), 'the old Game mode call is only for the live tests');
  assert.ok(winBg.includes('type CpuTimes = Vec<(u32, u64)>;'), 'no overly complex type for clippy');
}

// --- 10. README ----------------------------------------------------------------
assert.ok(readme.includes('Background apps'), 'README names the tab');

console.log('background apps checks: ok');
