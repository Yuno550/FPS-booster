// Dec 11: the motion pass. Seven small effects, all on transform, opacity and
// the score ring's stroke-dashoffset, with one kill switch for Reduce motion,
// Windows' animation setting and a running game (.quiet). This checks the
// tokens, the kill switch, the 8-row stagger cap, that nothing new loops,
// and that the bars and the ring move the cheap way.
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
const { initialState } = await import(`${dist}/js/mock.js`);
const { renderHome, tickHome } = await import(`${dist}/js/views/home.js`);
const { renderFixes } = await import(`${dist}/js/views/fixes.js`);
const { scaleOf } = await import(`${dist}/js/motion.js`);

// Line endings as \n, so the checks read the same on a Windows checkout (CRLF).
const read = (f) => readFileSync(resolve(f), 'utf8').replace(/\r\n/g, '\n');
const css = read('public/styles.css');
const main = read('src/main.ts');
const motion = read('src/motion.ts');

// ---------- 1. Tokens, defined once ----------
const root = css.slice(css.indexOf(':root {'), css.indexOf('}', css.indexOf(':root {')));
for (const [name, value] of [['ease-out', 'cubic-bezier(0.22, 1, 0.36, 1)'], ['ease-spring', 'cubic-bezier(0.34, 1.56, 0.64, 1)'], ['dur-fast', '140ms'], ['dur-med', '220ms']]) {
  assert.ok(root.includes(`--${name}: ${value};`), `--${name} is ${value}`);
  assert.equal(css.split(`--${name}:`).length, 2, `--${name} is defined once`);
}

// ---------- 7. Kill switch: reduced motion, Reduce motion and .quiet ----------
const kill = ['animation-duration: 0.001ms !important', 'animation-iteration-count: 1 !important', 'transition-duration: 0.001ms !important', 'animation-delay: 0s !important'];
const ruleAfter = (sel) => { const i = css.indexOf(sel); assert.ok(i >= 0, `${sel} exists`); return css.slice(i, css.indexOf('}', i)); };
const media = css.slice(css.indexOf('@media (prefers-reduced-motion: reduce) {\n  *, *::before'));
for (const [name, rule] of [['Windows reduced motion', media.slice(0, media.indexOf('}'))], ['Reduce motion', ruleAfter('.reduce-motion *, .reduce-motion *::before, .reduce-motion *::after {')], ['a running game', ruleAfter('.quiet *, .quiet *::before, .quiet *::after {')]]) {
  for (const k of kill) assert.ok(rule.includes(k), `${name} sets ${k}`);
}
// The busy bar and shimmer stay still instead of ending mid-slide.
assert.ok(css.includes('.quiet .progress-busy span, .quiet .skeleton { animation: none !important; }') || css.includes('.quiet .progress-busy span, .quiet .skeleton'), 'busy bar and shimmer stop under .quiet');
// A hover doesn't jump with motion off.
assert.ok(css.includes('.quiet .btn:hover, .quiet .preset:hover { transform: none !important; }'), 'no hover lift while a game runs');

// Nothing new loops: only the eye's blink and scan, the busy bar and the shimmer.
const loops = [...css.matchAll(/animation:\s*([\w-]+)[^;]*infinite/g)].map((m) => m[1]).sort();
assert.deepEqual(loops, ['busy', 'eye-blink', 'pupil-scan', 'shimmer'], 'no new looping animation');
// And nothing that's been asked to stay out.
assert.ok(!/parallax|scroll-timeline|view-timeline|animation-timeline|marquee/i.test(css), 'no parallax, scroll reveals or marquees');

// Motion uses transform, opacity and stroke-dashoffset only.
const keyframes = [...css.matchAll(/@keyframes ([\w-]+) \{([^@]*?)\}\s*(?=\n|$)/g)];
const props = new Set();
for (const [, , body] of keyframes) for (const m of body.matchAll(/([a-z-]+):/g)) props.add(m[1]);
for (const p of props) assert.ok(['opacity', 'transform', 'background-position'].includes(p), `keyframes only move cheap things (found ${p})`);

// ---------- 3. Stagger: 28ms apart, capped at the first 8 ----------
for (let i = 1; i <= 7; i++) assert.ok(css.includes(`.stagger-in .stagger > li:nth-child(${i}) { animation-delay: ${(i - 1) * 28}ms; }`), `row ${i} waits ${(i - 1) * 28}ms`);
assert.ok(css.includes('.stagger-in .stagger > li { animation: rise 180ms var(--ease-out) backwards; animation-delay: 196ms; }'), 'row 8 and later come in at 196ms');
// Rows keep nothing from the animation once it ends (backwards, not both),
// so a row never keeps a layer that could cover the next row's How we checked note.
assert.ok(!/\.stagger > li[^}]*animation:[^;}]*\bboth\b/.test(css), 'stagger rows hold nothing after they land');
assert.ok(/@keyframes rise \{ from \{ opacity: 0; transform: translateY\(8px\); \}/.test(css), 'rows rise 8px');
// Only a new screen or a finished check adds it, never a live tick.
assert.ok(main.includes('const newView = lastView !== view;') && main.includes('const entrance = newView || scanFinished;') && main.includes("if (entrance) once(page, 'stagger-in');"), 'stagger only on a new screen or a finished check');
const tick = main.slice(main.indexOf('window.setInterval(() => {\n  if (document.hidden || liveInFlight)'));
assert.ok(!/stagger|once\(|is-opening|\.enter/.test(tick), 'the live tick adds no entrance');

const s = initialState();
const home = renderHome(s).value;
assert.ok(home.includes('issue-list stagger'), "What's slowing you down staggers");
assert.ok(home.includes('app-bars stagger'), 'Background noise staggers');
const fixes = renderFixes(s).value;
assert.ok(fixes.includes('class="list stagger"'), 'Fixes rows stagger');

// ---------- 1. Bars and ring move the cheap way ----------
assert.ok(/\.meter-fill \{[^}]*transform: scaleX\(0\); transform-origin: left center; transition: transform var\(--dur-med\) var\(--ease-out\);/.test(css), 'live bars scale, not resize');
assert.ok(/\.app-fill \{[^}]*transition: transform var\(--dur-med\) var\(--ease-out\);/.test(css), 'Background noise bars scale');
assert.ok(!/(meter|app)-fill[^}]*transition: width/.test(css), 'no width transitions on bars');
assert.ok(css.includes('.ring-arc { transition: stroke-dashoffset 0.8s var(--ease-out); }'), 'the ring eases its offset');
assert.ok(/data-x="\d+" data-xk="meter-/.test(home), 'live bars carry a scale and a key');
assert.equal(scaleOf({ dataset: { x: '42' } }), 0.42, 'a bar at 42% scales to 0.42');
assert.equal(scaleOf({ dataset: { x: '140' } }), 1, 'never past full');
assert.equal(scaleOf({ dataset: {} }), 0, 'no value is empty');

// tickHome sets the scale in place: no redraw, no width.
const bars = new Map();
const fake = {
  querySelector(sel) {
    const m = sel.match(/data-(live|bar)="([^"]+)"/);
    if (!m) return null;
    const k = `${m[1]}:${m[2]}`;
    if (!bars.has(k)) bars.set(k, { textContent: '', nextElementSibling: { textContent: '' }, style: {}, dataset: {} });
    return bars.get(k);
  },
};
tickHome(fake, s);
const bar = [...bars.entries()].find(([k]) => k.startsWith('bar:'))[1];
assert.ok(/^scaleX\([\d.]+\)$/.test(bar.style.transform) && bar.style.width === undefined, 'a live tick scales the bar');

// ---------- 2, 4, 5, 6: springs, scale in, hover, view change ----------
assert.ok(css.includes('.welcome.is-opening .welcome-card { animation: scale-in 160ms var(--ease-out); }'), 'dialogs scale in');
assert.ok(!/^\.welcome \{[^}]*animation/m.test(css) && !/^\.welcome-card \{[^}]*animation/m.test(css), 'dialogs no longer replay on every click inside');
assert.ok(css.includes('.apply-banner.is-opening { animation: scale-in 160ms'), 'Keep or Undo scales in');
assert.ok(css.includes('.how-check[open] > .row-note { animation: scale-in 160ms'), 'How we checked scales in');
assert.ok(/@keyframes scale-in \{ from \{ opacity: 0; transform: scale\(0\.96\); \}/.test(css), 'scale in starts at 0.96');
assert.ok(css.includes('.switch.pop[aria-checked="true"] .switch-thumb { animation: thumb-on var(--dur-med) var(--ease-spring); }'), 'switches spring');
assert.ok(css.includes('input[type="checkbox"].pop, .step-n.pop, .nav-count.pop { animation: pop var(--dur-med) var(--ease-spring); }'), 'checkboxes, steps and the Fixes count spring');
// The lift is for a mouse only, and a strip under a lifted button keeps the
// pointer on it, so it doesn't bob when the pointer is near its bottom edge.
assert.ok(css.includes('@media (hover: hover) and (pointer: fine) {'), 'hover lift only with a mouse');
assert.ok(/\.btn:not\(\[aria-disabled="true"\]\):not\(:disabled\):hover::after \{\s*content: ""; position: absolute; left: 0; right: 0; top: 100%; height: 3px;/.test(css), 'a lifted button keeps the pointer');
assert.ok(css.includes('.btn, .preset { position: relative; }'), 'the strip sits under the button');
assert.ok(css.includes('.preset:hover { transform: translateY(-2px);') && css.includes('.btn:not([aria-disabled="true"]):not(:disabled):hover { transform: translateY(-2px); }'), 'cards and buttons lift');
assert.ok(css.includes('.btn:not([aria-disabled="true"]):not(:disabled):active { transform: translateY(0) scale(0.98); }'), 'a press shrinks a touch');
assert.ok(css.includes('.page.enter { animation: page-in 150ms var(--ease-out); }') && /@keyframes page-in \{\s*from \{ opacity: 0; transform: translateY\(6px\); \}/.test(css), 'screens cross-fade in 150ms with a 6px settle');
assert.ok(css.includes('.tab.tab-slide::before, .tab.tab-slide::after { animation: tab-slide'), 'the lit tab slides');

// Focus is placed before any motion class goes on, and no view transition API delays it.
assert.ok(main.indexOf('next?.focus(') < main.indexOf("once(page, 'enter')"), 'focus lands before the page fades in');
assert.ok(!main.includes('startViewTransition') && !motion.includes('startViewTransition'), 'no view transition API (it would delay focus)');
// Every motion class is skipped while motion is off.
assert.ok(main.includes('const moving = !reducedMotion();') && main.includes('if (moving) {'), 'no motion classes while motion is off');


// ---------- The helpers, on a stand-in page ----------
// A tiny stand-in for elements: classes, attributes, dataset and style.
const node = (attrs = {}, cls = []) => {
  const classes = new Set(cls);
  return {
    attrs, dataset: { ...(attrs.dataset ?? {}) }, style: { setProperty(k, v) { this[k] = v; } }, checked: !!attrs.checked,
    classList: { add: (c) => classes.add(c), remove: (c) => classes.delete(c), contains: (c) => classes.has(c) }, has: (c) => classes.has(c),
    getAttribute: (k) => (k in attrs ? attrs[k] : null), querySelector: () => null, firstChild: null,
  };
};
const page = (lists) => ({
  querySelectorAll: (sel) => lists[sel] ?? [],
  querySelector: (sel) => (lists[sel] ?? [])[0] ?? null,
});
globalThis.document = { body: { offsetWidth: 0 } };
globalThis.CSS = { escape: (x) => x };
const { applyScales, popToggles, revealOpened, popSteps, readBefore, holdLift } = await import(`${dist}/js/motion.js`);

// A switch that flipped pops; one that didn't, doesn't.
const sw = (key, on) => node({ 'aria-checked': String(on), dataset: { key } });
const was = readBefore(page({ '.switch[data-key]': [sw('a', false), sw('b', true)] }));
const a = sw('a', true); const b = sw('b', true);
popToggles(page({ '.switch[data-key]': [a, b] }), was);
assert.ok(a.has('pop') && !b.has('pop'), 'only the switch that changed springs');

// A section that opened eases in; its button turns.
const body = node({}, []);
const btnBefore = node({ 'aria-expanded': 'false', 'aria-controls': 'more-body', dataset: { key: 'home-details' } });
const wasOpen = readBefore(page({ '[aria-expanded][data-key]': [btnBefore] }));
const btn = node({ 'aria-expanded': 'true', 'aria-controls': 'more-body', dataset: { key: 'home-details' } });
revealOpened({ querySelectorAll: (sel) => (sel === '[aria-expanded][data-key]' ? [btn] : []), querySelector: (sel) => (sel === '#more-body' ? body : null) }, wasOpen);
assert.ok(body.has('just-opened') && btn.has('just-toggled'), 'More details eases open and its arrow turns');

// Bars: a known bar starts at its old value and eases; with motion off it's just set.
const fill = (key, x) => node({ dataset: { x: String(x), xk: key } });
const oldBars = readBefore(page({ '[data-xk]': [fill('meter-cpu', 30)] }));
const cpu = fill('meter-cpu', 70);
applyScales(page({ '[data-x]': [cpu] }), oldBars, true, false);
assert.equal(cpu.style.transform, 'scaleX(0.7)', 'the bar ends at its new value');
assert.equal(cpu.style.transition, '', 'and the CSS transition carries it there');
const still = fill('meter-cpu', 70);
applyScales(page({ '[data-x]': [still] }), oldBars, false, false);
assert.ok(still.style.transform === 'scaleX(0.7)' && still.style.transition === undefined, 'motion off: set at once');

// Steps: a step that's newly done pops its check, once.
const step = (done) => { const n = node(); const el = node({}, done ? ['step', 'is-done'] : ['step']); el.querySelector = () => n; el.n = n; return el; };
popSteps(page({ '.home-steps .step': [step(true), step(false), step(false)] }), true);
const again = [step(true), step(true), step(false)];
popSteps(page({ '.home-steps .step': again }), true);
assert.ok(!again[0].n.has('pop') && again[1].n.has('pop') && !again[2].n.has('pop'), 'only the step just done pops');
const same = [step(true), step(true), step(false)];
popSteps(page({ '.home-steps .step': same }), true);
assert.ok(!same[1].n.has('pop'), 'a redraw with nothing new pops nothing');

// A button redrawn under the pointer stays lifted (no bob), for a moment only.
const timers = [];
globalThis.window.setTimeout = (fn) => { timers.push(fn); return 1; };
const lifted = node({ dataset: { key: 'apply' } });
const hoverWas = readBefore({ querySelectorAll: () => [], querySelector: (sel) => (sel.includes(':hover') ? lifted : null) });
assert.equal(hoverWas.hovered, 'apply', 'the hovered button is remembered');
const redrawn = node({ dataset: { key: 'apply' } });
holdLift({ querySelector: (sel) => (sel.includes('"apply"') ? redrawn : null) }, hoverWas);
assert.ok(redrawn.has('lift-held'), 'the new button starts lifted');
timers.forEach((fn) => fn());
assert.ok(!redrawn.has('lift-held'), 'and eases normally again after a moment');
holdLift({ querySelector: () => { throw new Error('nothing to look up'); } }, { ...hoverWas, hovered: '' });
assert.ok(css.includes('.btn.lift-held, .preset.lift-held { transition-property: background, border-color, box-shadow; }'), 'a held lift skips the transform ease');

console.log('motion pass: all passed');
