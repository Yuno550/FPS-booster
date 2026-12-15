// Dec 11: the midnight and gold look (first built as red-tail) and the hawk-eye score. This checks that every
// text color still reads on every surface (WCAG AA), that no old cyan is
// left behind, and that the eye draws right in each state.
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
const { scoreRing, eyeParts } = await import(`${dist}/js/components/scoreRing.js`);
const { initialState } = await import(`${dist}/js/mock.js`);
const { renderHome } = await import(`${dist}/js/views/home.js`);

const css = readFileSync(resolve('public/styles.css'), 'utf8');
const charts = readFileSync(resolve('src/components/charts.ts'), 'utf8');
const tauri = readFileSync(resolve('src-tauri/tauri.conf.json'), 'utf8');
const logo = readFileSync(resolve('public/assets/logo.svg'), 'utf8');

// ---------- Colors ----------
const root = css.slice(css.indexOf(':root {'), css.indexOf('}', css.indexOf(':root {')));
const token = (name) => {
  const m = root.match(new RegExp(`--${name}:\\s*(#[0-9a-fA-F]{6})`));
  assert.ok(m, `--${name} is a plain hex color`);
  return m[1];
};
const lum = (hex) => {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255)
    .map((c) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};
const ratio = (a, b) => {
  const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p);
  return (x + 0.05) / (y + 0.05);
};

const surfaces = ['bg', 'sidebar', 'card-solid', 'inset', 'surface-hover'];
for (const text of ['text', 'text-2', 'text-3', 'blue', 'blue-hover', 'pink', 'green', 'orange']) {
  for (const surface of surfaces) {
    const r = ratio(token(text), token(surface));
    assert.ok(r >= 4.5, `--${text} on --${surface} is ${r.toFixed(2)}:1, needs 4.5:1`);
  }
}
for (const fill of ['blue', 'blue-strong', 'blue-hover']) {
  const r = ratio(token('blue-ink'), token(fill));
  assert.ok(r >= 4.5, `button text on --${fill} is ${r.toFixed(2)}:1, needs 4.5:1`);
}

// The canvas is carbon graphite, and the accent is Hawk Amber. The eye keeps its amber iris.
assert.equal(token('bg').toLowerCase(), '#0d1016', 'carbon graphite canvas');
assert.equal(token('blue').toLowerCase(), '#f5a623', 'Hawk Amber accent');
assert.ok(tauri.includes('"backgroundColor": "#090B0F"'), 'the window opens on the same obsidian canvas, with no flash of another color');

// No old cyan or old blue-black left anywhere the user sees.
const oldColors = /#38bdf8|#0ea5e9|#7dd3fc|#0284c7|#bae6fd|#e0f2fe|#070b10|#0b1118|56,\s*189,\s*248/i;
assert.ok(!oldColors.test(css), 'no old cyan left in styles.css');
assert.ok(!oldColors.test(charts), 'no old cyan left in the charts');
assert.ok(!/#8BE4FF|#3CB4F2|#2563EB|#0B1118/i.test(logo), 'the logo bolt is gold now');
assert.ok(/#F5C542/i.test(logo), 'the logo bolt uses the gold accent');

// ---------- The hawk eye ----------
const eye = (score, size, scanning) => scoreRing(score, size, scanning).value;

const e62 = eye(62, 152);
for (const part of ['eye-socket', 'eye-iris', 'eye-lines', 'eye-pupil', 'eye-glint', 'eye-brow', 'ring-arc', 'ring-track']) {
  assert.ok(e62.includes(`class="${part}"`), `the eye has its ${part}`);
}
assert.ok(e62.includes('tone-orange') && e62.includes('PC score 62 out of 100'), 'tone and label for 62');
assert.ok(eye(40, 152).includes('tone-pink'), 'a low score is pink');
assert.ok(eye(90, 152).includes('tone-blue'), 'a good score uses the accent tone');
assert.ok(!e62.includes('is-scanning'), 'the pupil is still when no check runs');
assert.ok(eye(62, 152, true).includes('is-scanning'), 'the pupil moves while a check runs');
assert.ok(e62.includes('aria-hidden="true"') && e62.includes('role="img"'), 'screen readers hear the score, not the drawing');

const none = eye(null, 152);
assert.ok(none.includes('tone-none') && none.includes('–'), 'not checked yet: a dim eye with a dash');

// The arc's length matches the score.
const p = eyeParts(152);
const dash = e62.match(/stroke-dasharray="([\d.]+) ([\d.]+)" stroke-dashoffset="([\d.]+)"/);
assert.ok(dash, 'the arc has a dash and an offset');
assert.ok(Math.abs(1 - Number(dash[3]) / Number(dash[1]) - 0.62) < 0.001, 'the arc fills 62%');
assert.ok(Math.abs(Number(dash[2]) - 2 * Math.PI * p.arcR) < 0.02, 'the arc goes all the way round');

// Two eyes on one page don't share gradient or lid ids.
const ids = (s) => [...s.matchAll(/id="([^"]+)"/g)].map((m) => m[1]);
const a = ids(eye(50, 152));
const b = ids(eye(50, 152));
assert.ok(a.length === 3 && a.every((id) => !b.includes(id)), 'each eye has its own gradient and lid ids');

// The parts nest: arc outside the socket, socket outside the iris, iris
// outside the pupil, and the number fits in the pupil.
assert.ok(p.arcR - p.stroke / 2 > p.socketR && p.socketR > p.irisR && p.irisR > p.pupilR, 'the parts nest');
assert.ok(p.pupilR * 2 >= 70, 'the pupil is wide enough for "100" at 34px');

// The brow never covers the pupil: sample the brow's lower curve and check
// every point sits above the pupil's top edge at that x.
{
  const v = p.brow.replace(/[MACZ]/g, ' ').trim().split(/\s+/).map(Number);
  const [x1, y1, c1x, c1y, c2x, c2y, x2, y2] = [v[7], v[8], v[9], v[10], v[11], v[12], v[13], v[14]];
  for (let i = 0; i <= 100; i++) {
    const u = i / 100;
    const bz = (q0, q1, q2, q3) => (1 - u) ** 3 * q0 + 3 * (1 - u) ** 2 * u * q1 + 3 * (1 - u) * u * u * q2 + u ** 3 * q3;
    const x = bz(x1, c1x, c2x, x2);
    const y = bz(y1, c1y, c2y, y2);
    const dx = x - p.c;
    if (Math.abs(dx) >= p.pupilR) continue;
    const pupilTop = p.c - Math.sqrt(p.pupilR ** 2 - dx ** 2);
    assert.ok(y < pupilTop, `the brow stays above the pupil (x ${x.toFixed(1)})`);
  }
}

// The eye's own animation is stopped by the same rules as every other one.
assert.ok(/\.is-scanning \.eye-pupil\s*\{\s*animation:/.test(css), 'the pupil has a scan animation');
assert.ok(css.includes('.reduce-motion *, .reduce-motion *::before') && css.includes('.quiet *, .quiet *::before'),
  'Reduce motion and a running game stop all animation, the pupil included');
assert.ok(/@media \(forced-colors: active\)\s*\{\s*\.eye-art \{ display: none; \}/.test(css), 'High Contrast keeps a plain ring');
assert.ok(!/\.ring-arc\s*\{[^}]*stroke:\s*url/.test(css), 'the arc stroke comes from each eye, not one shared id');

// ---------- Home ----------
const s = initialState();
const home = renderHome(s).value;
assert.ok(home.includes('hawk-eye'), 'Home shows the hawk eye');
assert.ok(home.includes('width="152"'), 'big enough for the eye to read');
s.scan = { ...s.scan, phase: 'running', found: [] };
assert.ok(renderHome(s).value.includes('is-scanning'), 'the pupil moves on Home while checking');

// The blink: two lids clipped to the socket, open at rest, after the brow so
// they cover it, and stopped (left open) when motion is off.
const lidEye = eye(62, 152);
assert.ok(lidEye.includes('eye-lid-top') && lidEye.includes('eye-lid-bottom'), 'the eye has an upper and a lower lid');
assert.ok(/<clipPath id="eye-\d+-lid">/.test(lidEye) && /clip-path="url\(#eye-\d+-lid\)"/.test(lidEye), 'the lids are clipped to the socket');
assert.ok(lidEye.indexOf('eye-lids') > lidEye.indexOf('eye-brow'), 'the lids are drawn over the brow');
assert.ok(lidEye.indexOf('eye-lids') < lidEye.indexOf('score-center'), 'the number stays on top of the lids');
const lidRule = css.slice(css.indexOf('.eye-lid {'), css.indexOf('}', css.indexOf('.eye-lid {')));
assert.ok(/transform:\s*scaleY\(0\)/.test(lidRule), 'lids rest open, so the eye stays open with motion off');
assert.ok(/animation:\s*eye-blink/.test(lidRule), 'lids blink');
assert.ok(/@keyframes eye-blink \{[^\n]*scaleY\(1\)/.test(css), 'the blink closes the eye');
assert.ok(/\.eye-lid-top\s*\{\s*transform-origin:\s*center top/.test(css) && /\.eye-lid-bottom\s*\{\s*transform-origin:\s*center bottom/.test(css), 'lids close from the top and bottom');
const [, w] = lidEye.match(/eye-lid-top"[^>]*width="([\d.]+)"/);
assert.equal(Number(w), eyeParts(152).socketR * 2, 'the lids span the socket');

assert.ok(css.includes('--iris-2: #ffb224'), 'the eye keeps its own amber iris');
assert.ok(!/#0d0a08|#15100c|#1c1611/i.test(css), 'no red-tail brown left');

console.log('midnight and gold look and hawk eye: all passed');
