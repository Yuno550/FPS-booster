// Saved settings that were edited by hand: each field is only taken when it
// has the right type, and game profiles need a clean file name.
import assert from 'node:assert/strict';
const saved = {
  scanOnLaunch: false,
  restorePoint: 'yes',
  gameModeCalmApps: 0,
  reduceMotion: true,
  tempUnit: 'K',
  language: 42,
  unknownThing: true,
  ['__proto__']: { polluted: true },
  profiles: [
    { exe: 'cs2.exe', preset: 'maxfps', gameMode: true, extra: 'x' },
    { exe: 'C:\\Games\\cs2.exe', preset: 'maxfps', gameMode: true },
    { exe: ' valorant.exe', preset: 'balanced', gameMode: false },
    { exe: 'a<b.exe', preset: 'maxfps', gameMode: false },
    { exe: 'game.exe', preset: 'ultra', gameMode: false },
    { exe: 'apex.exe', preset: 'quality', gameMode: false, graphicsCard: 'on' },
    { exe: 'apex.exe', preset: 'quality', gameMode: false, graphicsCard: true },
  ],
};
// A computed key makes "__proto__" a plain field, as JSON.parse would.
const json = JSON.stringify(saved);
assert.ok(json.includes('"__proto__"'));
globalThis.localStorage = { getItem: (k) => (k === 'frameforge.settings' ? json : null), setItem() {}, removeItem() {} };
const dist = process.argv[2];
const { getState } = await import(`${dist}/js/store.js`);
const s = getState().settings;
assert.equal(s.scanOnLaunch, false, 'a boolean is taken');
assert.equal(s.reduceMotion, true);
assert.equal(s.restorePoint, false, 'a string for a switch is not');
assert.equal(s.gameModeCalmApps, true, 'a number for a switch is not');
assert.equal(s.tempUnit, 'C', 'only C or F');
assert.equal(s.language, 'en');
assert.ok(!('unknownThing' in s), 'unknown fields are dropped');
assert.equal(Object.getPrototypeOf(s), Object.prototype, 'no prototype swap');
assert.equal({}.polluted, undefined);
assert.deepEqual(s.profiles, [
  { exe: 'cs2.exe', preset: 'maxfps', gameMode: true },
  { exe: 'apex.exe', preset: 'quality', gameMode: false, graphicsCard: true },
]);
console.log('saved settings tests pass');
