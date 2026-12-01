// Phase 1 hardware checks in the browser preview: PCIe lanes, Resizable
// BAR, the screen's own top rate, variable refresh, Memory Integrity and
// Ryzen X3D chips. Runs the preview's own buttons, with no Windows side.
import assert from 'node:assert/strict';

const store = new Map();
globalThis.localStorage = {
  getItem: (k) => (store.has(k) ? store.get(k) : null),
  setItem: (k, v) => store.set(k, String(v)),
  removeItem: (k) => store.delete(k),
};
globalThis.window = { setInterval() { return 1; }, clearInterval() {} };

const dist = process.argv[2];
const { initialState: mockState, sampleChecks, sampleFixes } = await import(`${dist}/js/mock.js`);
// Home keeps these under More details, so open it.
const initialState = () => ({ ...mockState(), showHomeMore: true });
const { samplePcs } = await import(`${dist}/js/samplePcs.js`);
const { renderHome } = await import(`${dist}/js/views/home.js`);
const { renderFixes } = await import(`${dist}/js/views/fixes.js`);
const { renderSettings } = await import(`${dist}/js/views/settings.js`);
const { actions } = await import(`${dist}/js/actions.js`);
const { getState } = await import(`${dist}/js/store.js`);

const area = (checks, name) => checks.find((c) => c.area === name);
const allPcs = [{ checks: sampleChecks, fixes: sampleFixes }, ...Object.values(samplePcs)];

// Security is shown, never changed: no fix, no steps to turn it off, anywhere.
for (const pc of allPcs) {
  assert.ok(!pc.fixes.some((f) => f.id === 'vbs'), 'no Memory Integrity fix');
  const text = JSON.stringify(pc);
  assert.ok(!/Core isolation|Memory integrity > Off|Device security/i.test(text), 'no steps to switch security off');
  const mi = area(pc.checks, 'Memory Integrity');
  if (mi) assert.equal(mi.status, 'info', 'Memory Integrity is only a note');
  if (mi) assert.equal(mi.penalty, 0, 'and costs no points');
  // BIOS, lanes and drivers are explained only.
  for (const id of ['rebar', 'pcie-slot', 'x3d-driver', 'x3d-balanced', 'xmp']) {
    const f = pc.fixes.find((x) => x.id === id);
    if (f) assert.ok(f.infoOnly && f.howTo, `${id} is steps only`);
  }
  const rebar = pc.fixes.find((f) => f.id === 'rebar');
  if (rebar) assert.ok(rebar.howTo.includes('never changes the BIOS') && rebar.risk === 'risky');
  const driver = pc.fixes.find((f) => f.id === 'x3d-driver');
  if (driver) assert.ok(driver.howTo.includes('never downloads'));
}

// The desktop sample shows the new rows.
const s = initialState();
s.showAllChecks = true;
let out = renderHome(s).value;
for (const name of ['PCIe lanes', 'Resizable BAR', 'Memory Integrity']) assert.ok(out.includes(name), `${name} on Home`);
assert.ok(out.includes('it slows down when idle'), 'an idle PCIe generation is explained, not flagged');
assert.equal(area(sampleChecks, 'PCIe lanes').status, 'good');
assert.ok(area(sampleChecks, 'RAM speed').detail.includes('XMP or EXPO is likely off'));
out = renderFixes(s).value;
assert.ok(out.includes('Turn on Resizable BAR in BIOS'), 'BIOS steps on Fixes');

// Settings lists the X3D preview PC.
s.settingsArea = 'sample';
assert.ok(renderSettings(s).value.includes('data-arg="x3d"'), 'X3D desktop in the preview list');

// Pressing it shows the X3D advice.
actions.previewPc('x3d');
const x = getState();
assert.equal(x.samplePc, 'x3d');
assert.equal(x.pc.name, 'DESKTOP-SAMPLE');
assert.ok(x.pc.cpu.includes('7950X3D'));
const plan = area(x.scan.found, 'Power plan');
assert.equal(plan.status, 'good');
assert.ok(plan.detail.includes("X3D driver needs"), 'Balanced is right on X3D');
assert.ok(!x.fixes.some((f) => f.id === 'power'), 'no High performance push on X3D');
assert.ok(x.fixes.find((f) => f.id === 'dvr').why.includes('Game Bar itself stays on'), 'capture fix keeps Game Bar on');
assert.equal(area(x.scan.found, 'X3D driver').status, 'warn');
assert.ok(area(x.scan.found, 'Screen max').detail.includes('165 Hz'), 'EDID top rate shows');
assert.equal(area(x.scan.found, 'Variable refresh').status, 'info');
assert.equal(area(x.scan.found, 'PCIe lanes').status, 'warn');
assert.ok(x.fixes.some((f) => f.id === 'pcie-slot'));
x.showAllChecks = true;
x.showHomeMore = true;
x.showAllProblems = true;
out = renderHome(x).value;
for (const name of ['X3D driver', 'Screen max', 'Variable refresh', 'PCIe lanes']) assert.ok(out.includes(name), `${name} shows`);
assert.ok(x.lastScan.score < 100 && x.lastScan.score > 0);

// Back to the normal desktop sample.
actions.previewPc('desktop');
assert.equal(getState().samplePc, 'desktop');
assert.ok(!area(getState().scan.found, 'X3D driver'));

console.log('hardware tests pass');
