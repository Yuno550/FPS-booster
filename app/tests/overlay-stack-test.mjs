// Dec 10: the read-only game overlay check. The VDF reading, file limits and
// stacked counts are tested in frameforge-core; this checks the screens, the
// browser preview and the script say the same, escape what Windows sends,
// and offer no button that could touch an overlay.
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
const { initialState: mockState, sampleChecks, sampleNoise, scoreFrom } = await import(`${dist}/js/mock.js`);
const { samplePcs } = await import(`${dist}/js/samplePcs.js`);
const { renderHome } = await import(`${dist}/js/views/home.js`);
const { overlayList, stackedCount } = await import(`${dist}/js/components/overlayList.js`);
const { t } = await import(`${dist}/js/i18n/index.js`);
const initialState = () => ({ ...mockState(), showHomeMore: true });

const core = (f) => readFileSync(resolve('src-tauri', 'core', 'src', f), 'utf8').replace(/\r\n/g, '\n');
const overlaysRs = core('overlays.rs');
const ps = readFileSync(resolve('..', 'fps-booster.ps1'), 'utf8').replace(/\r\n/g, '\n');
const esc = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;').replace(/'/g, '&#39;');
const IDS = ['steam', 'discord', 'nvidia', 'amd', 'overwolf', 'rtss', 'medal', 'gamebar'];

// --- 1. Names and paths match the app's Rust list and the script -----------
{
  for (const id of IDS) {
    const name = t(`home.overlay.name.${id}`);
    const path = t(`home.overlay.path.${id}`);
    assert.ok(overlaysRs.includes(JSON.stringify(name)), `${id} name matches overlays.rs`);
    assert.ok(overlaysRs.includes(path), `${id} path matches overlays.rs`);
    assert.ok(ps.includes(name) && ps.includes(path), `${id} name and path match the script`);
  }
  assert.ok(overlaysRs.includes(t('home.overlay.safe')), 'same safety note as the app');
}

// --- 2. The Check my PC row: stacked is a warning with no points or fix ----
{
  const c = sampleChecks.find((x) => x.area === 'Game overlays');
  assert.ok(c, 'Game overlays row in the preview');
  assert.equal(c.status, 'warn');
  assert.equal(c.penalty, 0);
  assert.ok(c.detail.startsWith('3 stacked: Steam overlay, NVIDIA overlay, RivaTuner (RTSS)'));
  assert.ok(c.tip.includes('1% lows'));
  assert.ok(c.tip.includes(t('home.overlay.path.steam')) && c.tip.includes(t('home.overlay.path.rtss')));
  assert.ok(c.tip.endsWith(t('home.overlay.safe')), 'tip ends with the anti-cheat note');
  assert.equal(c.source, "Read from Steam's settings file and the apps running now");
  assert.ok(!c.fix, 'no fix button');
  const without = sampleChecks.filter((x) => x.area !== 'Game overlays' && x.area !== 'RGB and device apps');
  assert.equal(scoreFrom(sampleChecks), scoreFrom(without), 'never costs points');
  const rgb = sampleChecks.find((x) => x.area === 'RGB and device apps');
  assert.equal(rgb.status, 'info');
  assert.equal(rgb.penalty, 0);
  assert.ok(rgb.tip.includes('never closes'));
  assert.ok(!sampleChecks.some((x) => x.area === 'Overlays and RGB apps'), 'old row gone');

  for (const [key, pc] of Object.entries(samplePcs)) {
    const o = pc.checks.find((x) => x.area === 'Game overlays');
    assert.ok(o, `${key} has a Game overlays row`);
    assert.equal(o.status, 'good');
    assert.equal(o.penalty, 0);
    assert.ok(o.source);
  }
  assert.equal(t('home.plain.overlays'), 'Two or more game overlays are on at once');
}

// --- 3. Background noise lists each overlay with its own switch ------------
{
  const o = renderHome(initialState()).value;
  assert.ok(o.includes(esc(t('home.overlay.stacked', { n: 3 }))), 'stacked note');
  for (const id of ['steam', 'nvidia', 'rtss', 'discord']) {
    assert.ok(o.includes(esc(t('home.overlay.name.' + id))), `${id} named`);
    assert.ok(o.includes(esc(t('home.overlay.turnOff', { path: t('home.overlay.path.' + id) }))), `${id} switch path`);
  }
  assert.ok(o.includes(esc(t('home.overlay.unclear'))), 'Discord shows as couldn\'t tell');
  assert.ok(o.includes(esc(t('home.overlay.safe'))), 'safety note shown');
  assert.ok(o.includes(esc(t('home.noise.rgbCount', { n: 2 }))), 'RGB count shown with 2 running');
  const card = o.slice(o.indexOf(t('home.overlay.list')) - 200, o.indexOf(esc(t('home.overlay.safe'))));
  assert.ok(!card.includes('data-action') && !card.includes('<button'), 'no button near the overlays');
  assert.equal(stackedCount(sampleNoise().overlays), 3);
}

// --- 4. State tags, an Off overlay and one RGB app -------------------------
{
  const list = [
    { id: 'steam', name: 'Steam overlay', state: { kind: 'off' }, source: 'Read from Steam\'s own settings file', toggle: 'x' },
    { id: 'nvidia', name: 'NVIDIA overlay', state: { kind: 'on' }, source: 'Seen running now', toggle: 'x' },
  ];
  const o = overlayList(list).value;
  assert.ok(o.includes('tag-good') && o.includes('tag-attention'));
  assert.ok(!o.includes(esc(t('home.overlay.path.steam'))), 'no switch path for one already off');
  assert.ok(!o.includes(esc(t('home.overlay.stacked', { n: 1 }))), 'one on is not stacked');
  assert.equal(overlayList([]).value.trim(), '');
  assert.equal(overlayList(undefined).value.trim(), '');

  const s = initialState();
  const n = sampleNoise(); s.noise = { ...n, sources: n.sources.map((x) => (x.id === 'rgb' ? { ...x, apps: ['iCUE'] } : x)) };
  assert.ok(!renderHome(s).value.includes(esc(t('home.noise.rgbCount', { n: 1 }))), 'no RGB count with one app');
}

// --- 4b. Medal and Xbox Game Bar use their own words -------------------------
{
  const ids = [...overlaysRs.matchAll(/^\s+id: "([a-z]+)",$/gm)].map((m) => m[1]);
  assert.deepEqual(ids, IDS, 'the screen knows every overlay in overlays.rs, in order');
  const list = [
    { id: 'medal', name: 'Medal overlay', state: { kind: 'unknown', reason: "Couldn't verify" }, source: 'Seen running now', toggle: 'x' },
    { id: 'gamebar', name: 'Xbox Game Bar', state: { kind: 'off' }, source: 'Read from a Windows policy', toggle: 'x' },
  ];
  const o = overlayList(list).value;
  assert.ok(o.includes(esc(t('home.overlay.name.medal'))) && o.includes(esc(t('home.overlay.name.gamebar'))));
  assert.ok(o.includes(esc(t('home.overlay.turnOff', { path: t('home.overlay.path.medal') }))), 'Medal unclear: shows its switch');
  assert.ok(!o.includes(esc(t('home.overlay.path.gamebar'))), 'Game Bar already off: no switch path');
  assert.ok(o.includes(esc(t('home.overlay.unclear'))) && o.includes('tag-good'));
  assert.ok(!o.includes('<button') && !o.includes('data-action'), 'no button for Medal or Game Bar');
}

// --- 5. Anything from Windows is escaped -----------------------------------
{
  const bad = '<img src=x onerror=alert(1)>';
  const o = overlayList([{ id: 'zzz', name: bad, state: { kind: 'unknown', reason: bad }, source: bad, toggle: bad }]).value;
  assert.ok(!o.includes('<img'), 'nothing from Windows runs as HTML');
  assert.ok(o.includes('&lt;img src=x onerror=alert(1)&gt;'));
}

// --- 6. The script only reads ----------------------------------------------
{
  const block = ps.slice(ps.indexOf('$script:OverlayKnown'), ps.indexOf('function Get-OverlayFindings'));
  const rowBlock = ps.slice(ps.indexOf('# --- Game overlays and RGB apps'), ps.indexOf("'RGB and device apps' 'Info'"));
  for (const bad of ['Stop-Process', 'Set-Acl', 'Rename-Item', 'Remove-Item', 'Move-Item', 'Set-Content', 'Set-ItemProperty', 'icacls', 'taskkill']) {
    assert.ok(!block.includes(bad) && !rowBlock.includes(bad), `script overlay check never uses ${bad}`);
  }
  assert.ok(block.includes('ReparsePoint') && block.includes('8MB') && block.includes('OverlayMaxAccounts'), 'link, size and account limits');
  assert.match(ps, /\$script:CheckAreas = @\([^)]*'Game overlays'/);
  assert.match(ps, /\$script:CheckAreas = @\([^)]*'RGB and device apps'/);
  assert.ok(!/\$script:CheckAreas = @\([^)]*'Overlays and RGB apps'/.test(ps), 'old area gone from the script');
  assert.ok(ps.includes("'^Game overlays$' { return \"Read from Steam's settings file and the apps running now\" }"));
}

// --- 7. No em dashes in any new words ---------------------------------------
{
  for (const id of IDS) assert.ok(!t(`home.overlay.path.${id}`).includes('—'));
  for (const k of ['stacked', 'safe', 'turnOff', 'how']) assert.ok(!t(`home.overlay.${k}`).includes('—'));
}

console.log('overlay-stack-test: ok');
