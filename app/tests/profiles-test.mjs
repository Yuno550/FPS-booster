// Tests the pure parts of game profiles and the report, from the built JS.
import assert from 'node:assert/strict';
globalThis.localStorage = { getItem: () => null, setItem() {}, removeItem() {} };
globalThis.window = { setInterval() {}, clearInterval() {} };
const dist = process.argv[2];
const { decide, normalizeExe } = await import(`${dist}/js/profiles.js`);
const { buildReport } = await import(`${dist}/js/report.js`);
const { initialState } = await import(`${dist}/js/mock.js`);
const { t, setLanguage } = await import(`${dist}/js/i18n/index.js`);

assert.equal(normalizeExe('C:\\Games\\CS2.EXE'), 'cs2.exe');
assert.equal(normalizeExe('cs2'), null);
assert.equal(normalizeExe('a<b.exe'), null);
const profiles = [{ exe: 'cs2.exe', preset: 'maxfps', gameMode: true }, { exe: 'valorant.exe', preset: 'balanced', gameMode: false }];
assert.deepEqual(decide(null, ['explorer.exe', 'CS2.exe'], profiles), { kind: 'start', profile: profiles[0] });
assert.equal(decide(null, ['explorer.exe'], profiles), null);
const active = { exe: 'cs2.exe', presetBefore: null, turnedOnGameMode: true };
assert.equal(decide(active, ['cs2.exe'], profiles), null);
assert.deepEqual(decide(active, ['valorant.exe'], profiles), { kind: 'stop' });

const s = initialState();
s.pc.name = 'DESKTOP-SECRET';
s.scan.found[0].detail = 'Found on DESKTOP-SECRET today';
const r = buildReport(s);
assert.ok(!r.includes('DESKTOP-SECRET'), 'PC name hidden');
assert.ok(r.includes('[PC name]'));
assert.ok(r.startsWith('TweakHawk 0.1.0-beta.5.2 (preview, sample data)'));
assert.ok(r.includes('PC type: Desktop PC'));
// A PC name that is also a normal word only goes when it stands alone.
const g = initialState();
g.pc.kind = 'Gaming laptop';
g.pc.name = 'Gaming';
g.scan.found[0].detail = 'Seen on Gaming (wifi). GamingX stays.';
const gr = buildReport(g);
assert.ok(gr.includes('PC type: Gaming laptop'), 'whole words only');
assert.ok(gr.includes('Seen on [PC name] (wifi). GamingX stays.'));
const d = initialState();
d.pc.name = 'PC.(1)';
d.scan.found[0].detail = 'Name PC.(1) here, PCX1 not';
assert.ok(buildReport(d).includes('Name [PC name] here, PCX1 not'), 'regex characters are safe');
const short = initialState();
short.pc.name = 'A';
assert.ok(buildReport(short).includes('A'), 'very short names left alone');

setLanguage('xx');
assert.equal(t('welcome.title', { name: 'TweakHawk' }), 'Welcome to TweakHawk');
assert.equal(t('settings.version.real', { name: 'A' }), 'A {version}. Read from this PC at the last check.');
console.log('profiles, report and i18n tests pass');
