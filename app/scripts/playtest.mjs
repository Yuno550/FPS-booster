// A play test of the preview build in a real browser: it clicks through the
// app the way a person would and checks the motion behaves. Used by CI on
// Windows (Edge). Needs `npm run build` first and playwright-core:
//
//   npm install --no-save playwright-core
//   node scripts/playtest.mjs playtest
//
// It checks, among other things:
//   - no script errors and no blocked styles (the page's CSP) anywhere;
//   - rows come in one after another only when a check finishes or the
//     screen changes, never on the live once-a-second and 5-second updates;
//   - every animation moves only transform or opacity (and the score ring's
//     stroke-dashoffset), and none runs long;
//   - dialogs and the Keep or Undo banner scale in once, not again on a click
//     inside them;
//   - switches, the Fixes count and opened sections get their small motion;
//   - a lifted button or Graphics mode card doesn't bob when the pointer is
//     near its bottom edge, and a How we checked note isn't covered by the
//     next row;
//   - focus is where it should be right after a tab change;
//   - with Reduce motion (Windows' setting), nothing moves at all.
// It uses a browser that's already installed (Edge on Windows by default; set
// FF_BROWSER_CHANNEL=chrome for Chrome). It downloads nothing. It writes
// report.json and a few pictures to the folder given, prints the results,
// and exits with 1 when any check fails.
import { spawn } from 'node:child_process';
import { mkdir, writeFile } from 'node:fs/promises';
import { join } from 'node:path';

const out = process.argv[2] ?? 'playtest';
const port = 5198;
const { chromium } = await import('playwright-core');

const server = spawn(process.execPath, ['scripts/serve.mjs'], { env: { ...process.env, PORT: String(port) }, stdio: 'ignore' });
const stop = () => server.kill();
process.on('exit', stop);

async function waitForServer() {
  for (let i = 0; i < 50; i++) {
    try {
      const r = await fetch(`http://127.0.0.1:${port}/`);
      if (r.ok) return;
    } catch { /* not up yet */ }
    await new Promise((r) => setTimeout(r, 200));
  }
  throw new Error('the preview server did not start');
}

const results = [];
function record(name, ok, detail = '') {
  results.push({ name, ok, detail });
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${name}${detail ? ` (${detail})` : ''}`);
}
/** Runs one check; an exception is a failure with its message. */
async function check(name, fn) {
  try {
    const r = await fn();
    // A skip is listed too, so the notes show what wasn't reached.
    if (r === 'skip') { results.push({ name, ok: true, detail: 'skipped: not reachable in the preview' }); return console.log(`skip ${name}`); }
    if (typeof r === 'string') record(name, false, r);
    else record(name, true, r && typeof r === 'object' ? r.detail ?? '' : '');
  } catch (e) {
    record(name, false, String(e?.message ?? e).split('\n')[0]);
  }
}

// Watches every class the motion code adds, from the first paint on.
const WATCH = ['enter', 'stagger-in', 'is-opening', 'pop', 'just-opened', 'just-toggled', 'tab-slide'];
const watcher = (watch) => {
  window.__adds = [];
  const note = (el, cls) => window.__adds.push({ cls, t: performance.now(), tag: el.tagName.toLowerCase(), key: el.getAttribute('data-key') ?? '', c: el.className && el.className.baseVal === undefined ? el.className : '' });
  new MutationObserver((list) => {
    for (const m of list) {
      if (m.type !== 'attributes') continue;
      const was = new Set((m.oldValue ?? '').split(/\s+/));
      for (const cls of watch) if (m.target.classList?.contains(cls) && !was.has(cls)) note(m.target, cls);
    }
  }).observe(document, { attributes: true, attributeFilter: ['class'], attributeOldValue: true, subtree: true });
};

const ALLOWED_PROPS = new Set(['opacity', 'transform', 'translate', 'scale', 'rotate', 'strokeDashoffset', 'backgroundPosition', 'backgroundPositionX', 'backgroundPositionY', 'offset', 'easing', 'composite', 'computedOffset']);
const LOOPS = new Set(['busy', 'eye-blink', 'pupil-scan', 'shimmer']);

/** Every running animation on the page: its name, what it moves, how long. */
const animationsNow = () => document.getAnimations().map((a) => {
  const t = a.effect?.getTiming?.() ?? {};
  const props = [...new Set((a.effect?.getKeyframes?.() ?? []).flatMap((k) => Object.keys(k)))];
  return {
    kind: a.constructor.name,
    name: a.animationName ?? a.transitionProperty ?? '',
    props,
    duration: typeof t.duration === 'number' ? t.duration : 0,
    delay: t.delay ?? 0,
    iterations: t.iterations ?? 1,
    target: a.effect?.target ? `${a.effect.target.tagName?.toLowerCase()}.${String(a.effect.target.className?.baseVal ?? a.effect.target.className ?? '').split(' ').slice(0, 3).join('.')}` : '',
  };
});

function badAnimations(list) {
  const bad = [];
  for (const a of list) {
    if (a.kind !== 'CSSAnimation') continue;
    const extra = a.props.filter((p) => !ALLOWED_PROPS.has(p));
    if (extra.length) bad.push(`${a.name} moves ${extra.join(',')}`);
    if (a.iterations === Infinity && !LOOPS.has(a.name)) bad.push(`${a.name} loops`);
    if (a.iterations !== Infinity && a.duration > 1000) bad.push(`${a.name} runs ${a.duration}ms`);
  }
  return bad;
}

await waitForServer();
await mkdir(out, { recursive: true });
const browser = await chromium.launch({ channel: process.env.FF_BROWSER_CHANNEL ?? 'msedge' });

async function openApp(opts = {}) {
  const context = await browser.newContext({ viewport: { width: 1280, height: 800 }, ...opts });
  const page = await context.newPage();
  const problems = [];
  page.on('pageerror', (e) => problems.push(`script error: ${e.message}`));
  page.on('console', (m) => { if (m.type() === 'error') problems.push(`console: ${m.text()}`); });
  await page.addInitScript(watcher, WATCH);
  await page.goto(`http://127.0.0.1:${port}/`);
  await page.waitForSelector('#app .sidebar, #app .welcome');
  return { context, page, problems };
}
const adds = (page) => page.evaluate(() => window.__adds.slice());
/** Waits until fn (run in the page) is true. page.waitForFunction can't be
 *  used: the app's CSP blocks the eval it needs, which is as it should be. */
async function waitUntil(page, fn, arg, timeout) {
  const end = Date.now() + timeout;
  while (Date.now() < end) {
    if (await page.evaluate(fn, arg)) return;
    await page.waitForTimeout(25);
  }
  throw new Error(`waited ${timeout / 1000} s`);
}
const clearAdds = (page) => page.evaluate(() => { window.__adds.length = 0; });
const has = async (page, sel) => (await page.locator(sel).count()) > 0;
const visible = async (page, sel) => (await page.locator(sel).count()) > 0 && page.locator(sel).first().isVisible();
async function go(page, route) {
  await page.click(`[data-key="nav-${route}"]`);
  await page.waitForTimeout(400);
}

// ---------------------------------------------------------------- normal run
{
  const { context, page, problems } = await openApp();

  await check('welcome scales in when the app opens', async () => {
    if (!(await has(page, '.welcome'))) return 'skip';
    const a = await adds(page);
    return a.some((x) => x.cls === 'is-opening') ? true : 'no is-opening on the welcome';
  });
  await page.click('[data-key="welcome-skip"]');
  await page.waitForTimeout(500);

  await check('focus lands on the page after the welcome closes', async () => {
    const tag = await page.evaluate(() => document.activeElement?.tagName ?? '');
    return tag && tag !== 'BODY' ? { detail: tag } : 'focus was lost to the page body';
  });

  // ---- a check, start to finish
  await clearAdds(page);
  const scanKey = (await has(page, '[data-key="home-scan"]')) ? 'home-scan' : 'top-scan';
  await page.click(`[data-key="${scanKey}"]`);
  let scanned = false;
  await check('a check finishes and its rows come in one after another', async () => {
    await waitUntil(page, () => window.__adds.some((x) => x.cls === 'stagger-in'), null, 90_000);
    scanned = true;
    // Read the animations before waiting or taking a screenshot: row 1's rise
    // lasts 180ms with 0ms delay and fill:backwards, so screenshot latency on CI
    // would otherwise finish it before getAnimations() runs.
    const lists = await page.evaluate(() => [...document.querySelectorAll('.stagger-in .stagger')].map((ul) =>
      [...ul.children].map((li) => {
        if (getComputedStyle(li).display === 'none' || getComputedStyle(ul).display === 'none') return 'hidden';
        const t = li.getAnimations().find((a) => a.animationName === 'rise')?.effect?.getTiming();
        return t ? { d: t.duration, delay: t.delay, fill: t.fill } : null;
      })));
    await page.waitForTimeout(30);
    await page.screenshot({ path: join(out, 'scan-finished-30ms.png') });
    const rows = lists.flat().filter((r) => r !== 'hidden');
    if (rows.length === 0) return 'no rows in a stagger list';
    for (const list of lists) {
      for (let i = 0; i < list.length; i++) {
        const r = list[i];
        if (r === 'hidden') continue;
        if (!r) return `row ${i + 1} has no rise animation`;
        const want = Math.min(i, 7) * 28;
        if (Math.abs(r.delay - want) > 1) return `row ${i + 1} waits ${r.delay}ms, not ${want}ms`;
        if (Math.abs(r.d - 180) > 1) return `row ${i + 1} takes ${r.d}ms, not 180ms`;
        if (r.fill === 'both' || r.fill === 'forwards') return `row ${i + 1} keeps its animation after it ends (fill ${r.fill})`;
      }
    }
    return { detail: `${lists.length} lists, ${rows.length} rows` };
  });
  await page.waitForTimeout(1200);
  await page.screenshot({ path: join(out, 'home-after-check.png') });

  await check('the score ring and number end on the score', async () => {
    const r = await page.evaluate(() => {
      const arc = document.querySelector('.hero-ring .ring-arc');
      const num = document.querySelector('.hero-ring .score-number');
      if (!arc || !num) return null;
      const want = Number(arc.getAttribute('stroke-dashoffset'));
      const now = parseFloat(getComputedStyle(arc).strokeDashoffset);
      return { want, now, text: num.textContent };
    });
    if (!r) return 'skip';
    if (!Number.isFinite(Number(r.text))) return `score shows "${r.text}"`;
    return Math.abs(r.want - r.now) < 0.5 ? { detail: `score ${r.text}` } : `ring stopped at ${r.now}, not ${r.want}`;
  });

  await check('bars show their value', async () => {
    // A live bar may be easing to a new value when it's read, so read a few times.
    let bars = [], off = [];
    for (let i = 0; i < 5; i++) {
      bars = await page.evaluate(() => [...document.querySelectorAll('[data-x]')].map((el) => {
        const m = new DOMMatrix(getComputedStyle(el).transform);
        return { want: Number(el.dataset.x) / 100, now: m.a, key: el.dataset.xk ?? '' };
      }));
      off = bars.filter((b) => Math.abs(b.want - b.now) > 0.02);
      if (off.length === 0) break;
      await page.waitForTimeout(350);
    }
    if (bars.length === 0) return 'skip';
    return off.length ? `${off.length} of ${bars.length} bars are off, first ${off[0].key} at ${off[0].now.toFixed(2)} not ${off[0].want}` : { detail: `${bars.length} bars` };
  });

  await check('the live updates never replay an entrance (6.5 seconds)', async () => {
    await clearAdds(page);
    const before = await page.evaluate(() => document.querySelector('[data-live]')?.textContent ?? '');
    await page.waitForTimeout(6500);
    const a = (await adds(page)).filter((x) => ['enter', 'stagger-in', 'is-opening', 'just-opened', 'tab-slide'].includes(x.cls));
    const after = await page.evaluate(() => document.querySelector('[data-live]')?.textContent ?? '');
    if (a.length) return `${a.map((x) => x.cls).join(', ')} added with nothing clicked`;
    return { detail: before === after ? 'live number unchanged' : 'live number updated' };
  });

  await check('every animation on Home is cheap and short', async () => {
    const bad = badAnimations(await page.evaluate(animationsNow));
    return bad.length ? bad.join('; ') : true;
  });

  // ---- How we checked
  await check('a How we checked note scales in and nothing covers it', async () => {
    const summaries = page.locator('.how-check summary');
    const n = await summaries.count();
    if (n === 0) return 'skip';
    let picked = -1;
    for (let i = 0; i < n; i++) if (await summaries.nth(i).isVisible()) { picked = i; break; }
    if (picked < 0) return 'skip';
    await summaries.nth(picked).scrollIntoViewIfNeeded();
    await summaries.nth(picked).click();
    await page.waitForTimeout(60);
    const anim = await page.evaluate(() => document.querySelector('.how-check[open] > .row-note')?.getAnimations().map((a) => a.animationName) ?? []);
    await page.waitForTimeout(300);
    await page.screenshot({ path: join(out, 'how-we-checked.png') });
    const hit = await page.evaluate(() => {
      const note = document.querySelector('.how-check[open] > .row-note');
      if (!note) return { err: 'the note did not open' };
      const r = note.getBoundingClientRect();
      const pts = [[0.5, 0.5], [0.15, 0.85], [0.85, 0.85], [0.5, 0.95]];
      const covered = [];
      for (const [fx, fy] of pts) {
        const x = r.left + r.width * fx, y = r.top + r.height * fy;
        if (y > innerHeight - 1 || x > innerWidth - 1) continue;
        const el = document.elementFromPoint(x, y);
        if (!el || !note.contains(el)) covered.push(`${el?.tagName.toLowerCase()}.${el?.className}`);
      }
      return { covered };
    });
    await summaries.nth(picked).click();
    if (hit.err) return hit.err;
    if (!anim.includes('scale-in')) return 'the note did not scale in';
    return hit.covered.length ? `covered by ${hit.covered[0]}` : true;
  });

  // ---- hover lift
  async function hoverHolds(sel, label) {
    const el = page.locator(sel).first();
    if (!(await el.count()) || !(await el.isVisible())) return 'skip';
    await el.scrollIntoViewIfNeeded();
    await page.mouse.move(5, 5);
    await page.waitForTimeout(200);
    const box = await el.boundingBox();
    await page.mouse.move(box.x + box.width / 2, box.y + box.height - 1);
    const samples = await page.evaluate(async (s) => {
      const out = [];
      const t0 = performance.now();
      while (performance.now() - t0 < 700) {
        await new Promise((r) => requestAnimationFrame(r));
        // Looked up each frame: a redraw puts a new element in its place.
        const node = document.querySelector(s);
        out.push({ h: !!node?.matches(':hover'), y: node ? new DOMMatrix(getComputedStyle(node).transform).f : 0 });
      }
      return out;
    }, sel);
    // Count from the first frame that shows the hover.
    const first = samples.findIndex((x) => x.h);
    let flips = 0;
    for (let i = Math.max(1, first + 1); i < samples.length; i++) if (samples[i].h !== samples[i - 1].h) flips++;
    const last = samples[samples.length - 1];
    await page.mouse.move(5, 5);
    if (flips > 0) return `${label} bobs: hover went on and off ${flips} times`;
    if (!last.h) return `${label} lost the hover`;
    if (Math.abs(last.y + 2) > 0.3) return `${label} sits at ${last.y.toFixed(2)}px, not -2px`;
    return { detail: `${samples.length} frames` };
  }
  await check('a button lifts and holds with the pointer at its bottom edge', () => hoverHolds(`[data-key="${scanKey}"]`, 'the check button'));

  // ---- each screen
  const routes = await page.evaluate(() => [...document.querySelectorAll('.sidenav [data-key^="nav-"]')].map((b) => b.dataset.key.slice(4)));
  for (const route of routes) {
    await check(`${route}: the screen fades in, focus stays put, the tab slides`, async () => {
      await page.mouse.move(5, 5);
      await clearAdds(page);
      await page.click(`[data-key="nav-${route}"]`);
      const right = await page.evaluate(() => ({ focus: document.activeElement?.tagName ?? '', key: document.activeElement?.getAttribute('data-key') ?? '' }));
      await page.waitForTimeout(40);
      const anims = await page.evaluate(animationsNow);
      const a = await adds(page);
      await page.waitForTimeout(400);
      const bad = badAnimations(anims);
      if (bad.length) return bad.join('; ');
      if (right.focus === 'BODY' || !right.focus) return 'focus went to the page body';
      const pageIn = anims.find((x) => x.name === 'page-in');
      const wasHere = a.length === 0 && !(await page.evaluate(() => document.querySelector('.page.enter')));
      if (wasHere) return { detail: 'already here' };
      if (!a.some((x) => x.cls === 'enter')) return 'the page did not fade in';
      if (pageIn && Math.abs(pageIn.duration - 150) > 1) return `the page fade takes ${pageIn.duration}ms`;
      if (!a.some((x) => x.cls === 'tab-slide')) return 'the lit tab did not slide';
      if (a.some((x) => x.cls === 'is-opening')) return 'a dialog opened by itself';
      return { detail: `focus on ${right.key || right.focus}` };
    });
    await page.screenshot({ path: join(out, `screen-${route}.png`) });
    if (route === 'presets') {
      await check('a Graphics mode card lifts and holds with the pointer at its bottom edge', () => hoverHolds('.preset:not(.is-open)', 'the card'));
    }
  }

  // ---- Fixes: switches, the count, Advanced, Apply
  await go(page, 'fixes');
  await check('a switch springs when flipped, and the Fixes count springs when it changes', async () => {
    const sw = page.locator('.page .switch[data-key]:not([disabled]):not([aria-disabled="true"])').first();
    if (!(await sw.count())) return 'skip';
    const key = await sw.getAttribute('data-key');
    await sw.scrollIntoViewIfNeeded();
    const badge0 = await page.evaluate(() => document.querySelector('.nav-count')?.firstChild?.textContent ?? '');
    await clearAdds(page);
    await sw.click();
    await page.waitForTimeout(50);
    const a = await adds(page);
    const badge1 = await page.evaluate(() => document.querySelector('.nav-count')?.firstChild?.textContent ?? '');
    const thumb = await page.evaluate((k) => document.querySelector(`.switch[data-key="${k}"] .switch-thumb`)?.getAnimations().map((x) => x.animationName) ?? [], key);
    await page.waitForTimeout(300);
    await page.click(`.switch[data-key="${key}"]`); // put it back
    await page.waitForTimeout(300);
    if (!a.some((x) => x.cls === 'pop' && x.key === key)) return 'the switch did not spring';
    if (!thumb.some((n) => n === 'thumb-on' || n === 'thumb-off')) return 'the thumb did not move';
    if (badge0 !== badge1 && !a.some((x) => x.cls === 'pop' && x.c.includes('nav-count'))) return 'the count changed without its spring';
    if (a.some((x) => ['enter', 'stagger-in'].includes(x.cls))) return 'a flip replayed the rows';
    return { detail: badge0 !== badge1 ? `count ${badge0 || 0} to ${badge1 || 0}` : 'count unchanged' };
  });

  await check('a hovered button stays lifted through a redraw (no bob)', async () => {
    const sw = page.locator('.page .switch[data-key]:not([disabled]):not([aria-disabled="true"])').first();
    if (!(await sw.count())) return 'skip';
    const btnKey = await page.evaluate(() => [...document.querySelectorAll('.page .btn[data-key]:not([aria-disabled="true"]):not(:disabled)')]
      .find((b) => b.offsetParent && !b.closest('details'))?.dataset.key ?? '');
    if (!btnKey) return 'skip';
    const btn = page.locator(`[data-key="${btnKey}"]`).first();
    const key = await sw.getAttribute('data-key');
    await btn.scrollIntoViewIfNeeded();
    const box = await btn.boundingBox();
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
    await page.waitForTimeout(300);
    // Focus without scrolling: the switch can be a screen away from the
    // button (Fixes' Clean up button sits under the Recommended rows), and a
    // scroll would move the button out from under the pointer.
    await page.evaluate((k) => document.querySelector(`.switch[data-key="${k}"]`)?.focus({ preventScroll: true }), key);
    const sampling = page.evaluate(async (k) => {
      const ys = [];
      const t0 = performance.now();
      while (performance.now() - t0 < 500) {
        await new Promise((r) => requestAnimationFrame(r));
        const el = document.querySelector(`[data-key="${k}"]`);
        ys.push(el ? new DOMMatrix(getComputedStyle(el).transform).f : 0);
      }
      return ys;
    }, btnKey);
    await page.waitForTimeout(100);
    const redraws0 = await page.evaluate(() => document.querySelector('.page .switch[data-key]') !== null);
    await page.keyboard.press('Space'); // a redraw, with the pointer still on the button
    const ys = await sampling;
    await page.keyboard.press('Space'); // put it back
    await page.waitForTimeout(300);
    await page.mouse.move(5, 5);
    const worst = Math.max(...ys);
    if (!redraws0) return 'skip';
    return worst > -1.5 ? `${btnKey} dropped to ${worst.toFixed(2)}px during the redraw` : { detail: `${btnKey}, ${ys.length} frames, all lifted` };
  });

  await check('Advanced opens with a small rise and turns its arrow', async () => {
    if (!(await visible(page, '[data-key="adv-toggle"]'))) return 'skip';
    await page.locator('[data-key="adv-toggle"]').scrollIntoViewIfNeeded();
    await clearAdds(page);
    await page.click('[data-key="adv-toggle"]');
    await page.waitForTimeout(50);
    const a = await adds(page);
    await page.waitForTimeout(300);
    await page.click('[data-key="adv-toggle"]');
    await page.waitForTimeout(300);
    const exp = await page.locator('[data-key="adv-toggle"]').getAttribute('aria-expanded');
    if (exp === null) return { detail: 'no aria-expanded, so no motion here' };
    if (!a.some((x) => x.cls === 'just-opened')) return 'the section did not rise in';
    if (!a.some((x) => x.cls === 'just-toggled')) return 'the arrow did not turn';
    return true;
  });

  await check('the how-to guide scales in once, not on a click inside it', async () => {
    if (!(await visible(page, '[data-key="top-howto"]'))) return 'skip';
    await clearAdds(page);
    await page.click('[data-key="top-howto"]');
    await page.waitForSelector('.welcome.guide');
    await page.waitForTimeout(40);
    const opened = (await adds(page)).some((x) => x.cls === 'is-opening');
    const card = await page.evaluate(() => document.querySelector('.welcome.guide .welcome-card')?.getAnimations().map((x) => x.animationName) ?? []);
    await page.waitForTimeout(250);
    await page.screenshot({ path: join(out, 'guide-dialog.png') });
    await clearAdds(page);
    if (await has(page, '[data-key="howto-next"]')) await page.click('[data-key="howto-next"]');
    await page.waitForTimeout(80);
    const a = await adds(page);
    const focusIn = await page.evaluate(() => !!document.activeElement?.closest('.welcome.guide'));
    await page.click('[data-key="howto-close"]');
    await page.waitForTimeout(200);
    const back = await page.evaluate(() => document.activeElement?.getAttribute('data-key') ?? document.activeElement?.tagName ?? '');
    if (!opened) return 'the guide did not scale in';
    if (!card.includes('scale-in')) return 'the card did not scale in';
    if (a.some((x) => x.cls === 'is-opening')) return 'Next made the guide pop in again';
    if (!focusIn) return 'focus left the guide';
    if (back !== 'top-howto') return `focus went to ${back}, not back to the guide button`;
    return true;
  });

  let applied = false;
  await check('Back up before applying? scales in once, not on a click inside it', async () => {
    // Pick a fix first when nothing is picked.
    const apply = page.locator('[data-key="apply"]');
    if (!(await apply.count())) return 'skip';
    if ((await apply.getAttribute('aria-disabled')) === 'true') {
      const sw = page.locator('.page .switch[aria-checked="false"]:not([disabled]):not([aria-disabled="true"])').first();
      if (!(await sw.count())) return 'skip';
      await sw.click();
      await page.waitForTimeout(300);
    }
    if ((await apply.getAttribute('aria-disabled')) === 'true') return 'skip';
    await apply.scrollIntoViewIfNeeded();
    await clearAdds(page);
    await apply.click();
    await page.waitForSelector('.apply-confirm');
    await page.waitForTimeout(40);
    const opened = (await adds(page)).some((x) => x.cls === 'is-opening');
    const card = await page.evaluate(() => document.querySelector('.apply-confirm .welcome-card')?.getAnimations().map((x) => x.animationName) ?? []);
    await page.waitForTimeout(250);
    await page.screenshot({ path: join(out, 'backup-dialog.png') });
    await clearAdds(page);
    await page.click('[data-key="confirm-hide"]');
    await page.waitForTimeout(60);
    const a = await adds(page);
    await page.click('[data-key="confirm-hide"]');
    await page.waitForTimeout(200);
    const focusIn = await page.evaluate(() => !!document.activeElement?.closest('.apply-confirm'));
    if (!opened) return 'the dialog did not scale in';
    if (!card.includes('scale-in')) return 'the card did not scale in';
    if (a.some((x) => x.cls === 'is-opening')) return 'ticking a box made the dialog pop in again';
    if (!a.some((x) => x.cls === 'pop' && x.key === 'confirm-hide')) return 'the box did not spring';
    if (!focusIn) return 'focus left the dialog';
    // Go on and apply, to see the Keep or Undo banner.
    await clearAdds(page);
    await page.click('[data-key="confirm-go"]');
    applied = true;
    return true;
  });

  if (applied) {
    await check('the Keep or Undo banner scales in once', async () => {
      await page.waitForSelector('.apply-banner', { timeout: 60_000 });
      await page.waitForTimeout(30);
      const banner = await page.evaluate(() => document.querySelector('.apply-banner')?.getAnimations().map((x) => x.animationName) ?? []);
      const a1 = (await adds(page)).filter((x) => x.cls === 'is-opening' && x.c.includes('apply-banner')).length;
      await page.waitForTimeout(400);
      await page.screenshot({ path: join(out, 'keep-or-undo.png') });
      await go(page, 'home');
      await page.waitForTimeout(300);
      const a2 = (await adds(page)).filter((x) => x.cls === 'is-opening' && x.c.includes('apply-banner')).length;
      if (a1 !== 1 && !banner.includes('scale-in')) return 'the banner did not scale in';
      if (a2 > a1) return 'the banner scaled in again on another screen';
      return true;
    });
    await check('focus is sane after Keep', async () => {
      if (!(await has(page, '[data-key="banner-keep"]'))) return 'skip';
      await page.click('[data-key="banner-keep"]');
      await page.waitForTimeout(300);
      const tag = await page.evaluate(() => document.activeElement?.tagName ?? '');
      return tag && tag !== 'BODY' ? { detail: tag } : 'focus went to the page body';
    });
  }

  await check('More details opens with a small rise', async () => {
    await go(page, 'home');
    if (!(await visible(page, '[data-key="home-details"]'))) return 'skip';
    await clearAdds(page);
    await page.click('[data-key="home-details"]');
    await page.waitForTimeout(50);
    const a = await adds(page);
    await page.waitForTimeout(300);
    await page.screenshot({ path: join(out, 'more-details.png') });
    return a.some((x) => x.cls === 'just-opened') ? true : 'the section did not rise in';
  });

  await check('no script errors and no blocked styles', async () => (problems.length ? problems.slice(0, 3).join(' | ') : true));
  if (!scanned) record('the check never finished, so the rest is partial', false);
  await context.close();
}

// ---------------------------------------------------------- Reduce motion on
{
  const { context, page, problems } = await openApp({ reducedMotion: 'reduce' });
  if (await has(page, '[data-key="welcome-skip"]')) await page.click('[data-key="welcome-skip"]');
  await page.waitForTimeout(300);
  await clearAdds(page);
  const scanKey = (await has(page, '[data-key="home-scan"]')) ? 'home-scan' : 'top-scan';
  await page.click(`[data-key="${scanKey}"]`);
  await page.waitForTimeout(1500);
  const during = await page.evaluate(animationsNow);
  for (const route of ['fixes', 'presets', 'home']) if (await has(page, `[data-key="nav-${route}"]`)) await go(page, route);
  await check('with Reduce motion, no entrance, spring or slide is added', async () => {
    const a = await adds(page);
    return a.length ? `${[...new Set(a.map((x) => x.cls))].join(', ')} added` : true;
  });
  await check('with Reduce motion, nothing animates for real', async () => {
    const now = await page.evaluate(animationsNow);
    const moving = [...during, ...now].filter((x) => x.duration > 1 && x.kind === 'CSSAnimation');
    return moving.length ? `${moving[0].name} on ${moving[0].target} runs ${moving[0].duration}ms` : true;
  });
  await check('with Reduce motion, a hovered button stays put', async () => {
    const el = page.locator(`[data-key="${scanKey}"]`).first();
    if (!(await el.count()) || !(await el.isVisible())) return 'skip';
    const box = await el.boundingBox();
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
    await page.waitForTimeout(200);
    const y = await el.evaluate((n) => new DOMMatrix(getComputedStyle(n).transform).f);
    return Math.abs(y) < 0.01 ? true : `it moved ${y}px`;
  });
  await check('with Reduce motion, no script errors', async () => (problems.length ? problems.slice(0, 3).join(' | ') : true));
  await context.close();
}

// ------------------------------------------- a narrow window (tabs on top)
{
  const { context, page, problems } = await openApp({ viewport: { width: 700, height: 760 } });
  if (await has(page, '[data-key="welcome-skip"]')) await page.click('[data-key="welcome-skip"]');
  await page.waitForTimeout(300);
  await check('narrow window: the tabs on top slide and nothing breaks', async () => {
    const routes = await page.evaluate(() => [...document.querySelectorAll('.sidenav [data-key^="nav-"]')].map((b) => b.dataset.key.slice(4)));
    let slid = 0;
    for (const route of routes) {
      await clearAdds(page);
      await page.click(`[data-key="nav-${route}"]`);
      await page.waitForTimeout(250);
      if ((await adds(page)).some((x) => x.cls === 'tab-slide')) slid++;
    }
    await page.screenshot({ path: join(out, 'narrow.png') });
    if (problems.length) return problems.slice(0, 3).join(' | ');
    return slid > 0 ? { detail: `${slid} of ${routes.length} tab changes slid` } : 'the lit tab never slid';
  });
  await context.close();
}

await browser.close();
stop();
await writeFile(join(out, 'report.json'), JSON.stringify(results, null, 2));
const failed = results.filter((r) => !r.ok);
const lines = results.map((r) => `${r.ok ? 'ok' : 'FAIL'} ${r.name}${r.detail ? ` (${r.detail})` : ''}`);
// On GitHub Actions: one note with every result, and an error per failure,
// so the results can be read on the run page.
if (process.env.GITHUB_ACTIONS) {
  const esc = (s) => s.replace(/%/g, '%25').replace(/\r/g, '%0D').replace(/\n/g, '%0A');
  console.log(`::notice title=Play test (${results.length - failed.length} of ${results.length} passed)::${esc(lines.join('\n'))}`);
  for (const f of failed.slice(0, 9)) console.log(`::error title=Play test::${esc(`${f.name}: ${f.detail}`)}`);
}
console.log(`\nplay test: ${results.length - failed.length} of ${results.length} passed`);
process.exit(failed.length ? 1 : 0);
