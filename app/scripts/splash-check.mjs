// A browser check of the update splash (option B) in the preview build:
// TweakHawk "was updated", so the boosted splash plays, then the What's new
// beat with the version, the top changelog lines and Continue. Needs
// `npm run build` first and playwright-core:
//
//   npm install --no-save playwright-core
//   node scripts/splash-check.mjs splash-check
//
// It checks:
//   - normal motion: the strike, then the beat (logo moves up, card shows),
//     focus on Continue, Tab stays there, it closes by itself at about 2.8 s,
//     waits while the pointer is on the card, and Esc, a click or Continue
//     skip it; focus goes back to the page;
//   - a restart doesn't play it again (once per version), and a first run
//     or the same version never plays it;
//   - Reduce motion: one 0.45 s cross-fade, nothing slides or scales;
//   - all 21 languages, at the smallest window size: nothing in the card
//     spills out or off screen, Arabic and Urdu run right to left, and
//     Continue has focus.
// It uses Edge (FF_BROWSER_CHANNEL=chrome for Chrome), downloads nothing,
// writes report.json and a few pictures to the folder given, and exits with
// 1 when any check fails.
import { spawn } from 'node:child_process';
import { mkdir, writeFile } from 'node:fs/promises';
import { join } from 'node:path';

const out = process.argv[2] ?? 'splash-check';
const port = 5199;
const LANGS = ['en', 'es', 'fr', 'de', 'pt', 'it', 'nl', 'pl', 'ru', 'uk', 'tr', 'ar', 'ur', 'hi', 'bn', 'id', 'vi', 'th', 'ja', 'ko', 'zh'];
const OLD = '0.0.1';
const { chromium } = await import('playwright-core');

const server = spawn(process.execPath, ['scripts/serve.mjs'], { env: { ...process.env, PORT: String(port) }, stdio: 'ignore' });
process.on('exit', () => server.kill());
for (let i = 0; ; i++) {
  try { if ((await fetch(`http://127.0.0.1:${port}/`)).ok) break; } catch { /* not up yet */ }
  if (i > 50) throw new Error('the preview server did not start');
  await new Promise((r) => setTimeout(r, 200));
}

const results = [];
async function check(name, fn) {
  try {
    const r = await fn();
    const ok = typeof r !== 'string';
    results.push({ name, ok, detail: ok ? '' : r });
    console.log(`${ok ? 'ok  ' : 'FAIL'} ${name}${ok ? '' : ` (${r})`}`);
  } catch (e) {
    const detail = String(e?.message ?? e).split('\n')[0];
    results.push({ name, ok: false, detail });
    console.log(`FAIL ${name} (${detail})`);
  }
}

await mkdir(out, { recursive: true });
const browser = await chromium.launch({ channel: process.env.FF_BROWSER_CHANNEL ?? 'msedge' });

/** Opens the preview as if TweakHawk was just updated from `seen`. The saved
 *  settings are written once per tab, so a reload is a real restart. */
async function openUpdated({ lang = 'en', seen = OLD, reduced = false, size = { width: 1280, height: 800 } } = {}) {
  const context = await browser.newContext({ viewport: size, reducedMotion: reduced ? 'reduce' : 'no-preference' });
  const page = await context.newPage();
  const problems = [];
  page.on('pageerror', (e) => problems.push(`script error: ${e.message}`));
  page.on('console', (m) => { if (m.type() === 'error') problems.push(`console: ${m.text()}`); });
  await page.addInitScript(({ lang, seen }) => {
    if (sessionStorage.getItem('splash-check')) return;
    sessionStorage.setItem('splash-check', '1');
    localStorage.setItem('frameforge.welcomed', '1');
    localStorage.setItem('frameforge.settings', JSON.stringify({ language: lang, seenVersion: seen, splashVersion: '' }));
  }, { lang, seen });
  await page.goto(`http://127.0.0.1:${port}/`);
  return { context, page, problems };
}
async function waitUntil(page, fn, arg, timeout) {
  const end = Date.now() + timeout;
  while (Date.now() < end) {
    if (await page.evaluate(fn, arg)) return;
    await page.waitForTimeout(25);
  }
  throw new Error(`waited ${timeout / 1000} s`);
}
const hasSplash = () => !!document.querySelector('.splash-overlay.is-updated');
const noSplash = () => !document.querySelector('.splash-overlay');
const isBeat = () => !!document.querySelector('.splash-overlay.is-beat');
const focusOnContinue = () => document.activeElement?.classList.contains('splash-continue') ?? false;

// --- Normal motion ------------------------------------------------------------
await check('normal: the update splash plays, as a labelled dialog', async () => {
  const { context, page, problems } = await openUpdated();
  try {
    await waitUntil(page, hasSplash, null, 3000);
    const a = await page.evaluate(() => {
      const o = document.querySelector('.splash-overlay');
      const title = document.getElementById(o.getAttribute('aria-labelledby'));
      return { role: o.getAttribute('role'), modal: o.getAttribute('aria-modal'), hidden: o.getAttribute('aria-hidden'), title: title?.textContent ?? '', beat: o.classList.contains('is-beat'), welcome: !!o.querySelector('.splash-welcome') };
    });
    if (a.role !== 'dialog' || a.modal !== 'true' || a.hidden !== null) return `role ${a.role}, modal ${a.modal}, hidden ${a.hidden}`;
    if (!a.title.startsWith('Updated to')) return `title "${a.title}"`;
    if (a.beat) return 'the beat came before the strike';
    if (a.welcome) return 'the Welcome line shows on an update';
    // The strike: the logo sits low (in the middle) before the beat.
    const logoTop = () => document.querySelector('.splash-logo-wrap').getBoundingClientRect().top;
    const first = await page.evaluate(logoTop);
    await page.waitForTimeout(600);
    const before = await page.evaluate(logoTop);
    if (Math.abs(before - first) > 1) return `the logo slid during the strike (${first} to ${before})`;
    await waitUntil(page, isBeat, null, 2000);
    await page.waitForTimeout(600);
    await page.screenshot({ path: join(out, 'normal-beat.png') });
    const after = await page.evaluate(() => ({
      top: document.querySelector('.splash-logo-wrap').getBoundingClientRect().top,
      card: Number(getComputedStyle(document.querySelector('.splash-card')).opacity),
      lines: document.querySelectorAll('.splash-news li').length,
    }));
    if (!(after.top < before - 20)) return `the logo didn't move up (${before} to ${after.top})`;
    if (after.card < 0.99) return `the card is at opacity ${after.card}`;
    if (after.lines < 1 || after.lines > 3) return `${after.lines} changelog lines`;
    if (!(await page.evaluate(focusOnContinue))) return 'Continue has no focus';
    await page.keyboard.press('Tab');
    if (!(await page.evaluate(focusOnContinue))) return 'Tab left Continue';
    await page.keyboard.press('Shift+Tab');
    if (!(await page.evaluate(focusOnContinue))) return 'Shift+Tab left Continue';
    // It closes by itself a little after 2.8 s from the start.
    await waitUntil(page, noSplash, null, 2500);
    if (problems.length) return problems.join('; ');
  } finally { await context.close(); }
});

await check('normal: a restart does not play it again', async () => {
  const { context, page } = await openUpdated();
  try {
    await waitUntil(page, hasSplash, null, 3000);
    const saved = await page.evaluate(() => JSON.parse(localStorage.getItem('frameforge.settings')).splashVersion);
    if (!saved) return 'splashVersion not saved while it plays';
    await page.reload();
    await page.waitForSelector('#app .sidebar');
    await page.waitForTimeout(800);
    if (await page.evaluate(hasSplash)) return 'it played again after a restart';
    // The plain launch splash still shows, as on any start.
    if (!(await page.evaluate(() => !!document.querySelector('.splash-overlay .splash-welcome')))) return 'no plain launch splash after the restart';
  } finally { await context.close(); }
});

await check('normal: a first run and the same version never play it', async () => {
  for (const seen of ['', 'SAME']) {
    const { context, page } = await openUpdated({ seen: seen === 'SAME' ? await sameVersion() : seen });
    try {
      await page.waitForSelector('#app .sidebar, #app .welcome');
      await page.waitForTimeout(800);
      if (await page.evaluate(hasSplash)) return `it played with seenVersion "${seen}"`;
    } finally { await context.close(); }
  }
});
async function sameVersion() {
  const r = await fetch(`http://127.0.0.1:${port}/js/version.js`);
  return /APP_VERSION\s*=\s*['"]([^'"]+)['"]/.exec(await r.text())[1];
}

await check('normal: Esc, a click and Continue each skip it, and focus goes back', async () => {
  for (const how of ['Escape', 'click', 'continue']) {
    const { context, page } = await openUpdated();
    try {
      await waitUntil(page, hasSplash, null, 3000);
      if (how === 'continue') {
        await waitUntil(page, isBeat, null, 2000);
        await page.click('.splash-continue');
      } else if (how === 'click') {
        await page.mouse.click(30, 30);
      } else {
        await page.keyboard.press('Escape');
      }
      await waitUntil(page, noSplash, null, 600);
      const where = await page.evaluate(() => document.activeElement?.closest?.('.splash-overlay') ? 'splash' : 'page');
      if (where !== 'page') return `${how}: focus stayed on a removed splash`;
    } finally { await context.close(); }
  }
});

await check('normal: a click on the What\'s new lines keeps it open', async () => {
  const { context, page } = await openUpdated();
  try {
    await waitUntil(page, isBeat, null, 3000);
    if (!(await page.evaluate(() => !!document.querySelector('.splash-news li')))) return 'no What\'s new lines to click';
    await page.click('.splash-news li');
    await page.waitForTimeout(400);
    if (!(await page.evaluate(hasSplash))) return 'a click on a line closed it';
    await page.click('.splash-continue');
    await waitUntil(page, noSplash, null, 1500);
  } finally { await context.close(); }
});

await check('normal: it waits while the pointer is on the card', async () => {
  const { context, page } = await openUpdated();
  try {
    await waitUntil(page, isBeat, null, 3000);
    const box = await page.evaluate(() => { const r = document.querySelector('.splash-news-label, .splash-badge').getBoundingClientRect(); return { x: r.x + r.width / 2, y: r.y + r.height / 2 }; });
    await page.mouse.move(box.x, box.y);
    await page.waitForTimeout(2600);
    if (!(await page.evaluate(hasSplash))) return 'it closed while the pointer was on the card';
    await page.mouse.move(5, 5);
    await waitUntil(page, noSplash, null, 2200);
  } finally { await context.close(); }
});

// --- Reduce motion --------------------------------------------------------------
await check('reduce motion: one calm cross-fade, nothing slides or scales', async () => {
  const { context, page, problems } = await openUpdated({ reduced: true });
  try {
    await waitUntil(page, hasSplash, null, 3000);
    const a = await page.evaluate(() => {
      const o = document.querySelector('.splash-overlay');
      const cs = getComputedStyle(o);
      const inner = getComputedStyle(o.querySelector('.splash-inner'));
      const card = getComputedStyle(o.querySelector('.splash-card'));
      const moving = [...o.querySelectorAll('*')]
        .flatMap((n) => n.getAnimations ? n.getAnimations() : [])
        .map((x) => x.animationName ?? x.transitionProperty ?? 'transition')
        .filter((name) => name !== 'fade-in' && name !== 'opacity');
      return {
        beat: o.classList.contains('is-beat'), reduced: o.classList.contains('is-reduced'),
        anim: cs.animationName, dur: cs.animationDuration,
        innerT: inner.transform, innerTr: inner.transitionDuration, cardT: card.transform, cardTr: card.transitionDuration,
        moving,
      };
    });
    if (!a.reduced || !a.beat) return `reduced ${a.reduced}, beat ${a.beat}`;
    if (a.anim !== 'fade-in' || a.dur !== '0.45s') return `fade ${a.anim} ${a.dur}`;
    if (a.innerT !== 'none' || a.cardT !== 'none') return `transform inner ${a.innerT}, card ${a.cardT}`;
    // 0s, or the 0.001 ms that the app's Reduce motion rule leaves.
    if (parseFloat(a.innerTr) > 0.001 || parseFloat(a.cardTr) > 0.001) return `transition inner ${a.innerTr}, card ${a.cardTr}`;
    if (a.moving.length) return `still moving: ${a.moving.join(', ')}`;
    if (!(await page.evaluate(focusOnContinue))) return 'Continue has no focus';
    await page.screenshot({ path: join(out, 'reduced.png') });
    // Leaving: only opacity, over 0.45 s, no scale.
    await page.keyboard.press('Enter');
    const leave = await page.evaluate(() => { const cs = getComputedStyle(document.querySelector('.splash-overlay')); return { t: cs.transform, d: cs.transitionDuration }; });
    if (leave.t !== 'none') return `it scales on the way out (${leave.t})`;
    if (!leave.d.startsWith('0.45s')) return `fade out ${leave.d}`;
    await waitUntil(page, noSplash, null, 900);
    if (problems.length) return problems.join('; ');
  } finally { await context.close(); }
});

// --- Every language at the smallest window --------------------------------------
for (const lang of LANGS) {
  await check(`language ${lang}: fits, reads the right way, Continue has focus`, async () => {
    const { context, page, problems } = await openUpdated({ lang, reduced: true, size: { width: 1040, height: 680 } });
    try {
      await waitUntil(page, isBeat, null, 3000);
      await page.waitForTimeout(500);
      const a = await page.evaluate(() => {
        const vw = innerWidth;
        const vh = innerHeight;
        const spill = [];
        for (const n of document.querySelectorAll('.splash-card, .splash-card *')) {
          const r = n.getBoundingClientRect();
          if (r.left < 0 || r.right > vw || r.top < 0 || r.bottom > vh) spill.push(`${n.className || n.tagName} off screen`);
          if (n.scrollWidth > n.clientWidth + 1 && getComputedStyle(n).overflow !== 'visible') spill.push(`${n.className || n.tagName} cut`);
          if (n.scrollWidth > n.clientWidth + 1 && n.children.length === 0 && n.clientWidth > 0) spill.push(`${n.className || n.tagName} spills`);
        }
        const btn = document.querySelector('.splash-continue');
        return {
          dir: document.documentElement.dir || getComputedStyle(document.body).direction,
          spill, badge: document.querySelector('.splash-badge').textContent, btn: btn.textContent,
          btnFits: btn.scrollWidth <= btn.clientWidth + 1,
          focus: document.activeElement === btn,
        };
      });
      const rtl = lang === 'ar' || lang === 'ur';
      if ((a.dir === 'rtl') !== rtl) return `direction ${a.dir}`;
      if (a.spill.length) return a.spill.join('; ');
      if (!a.btnFits) return `Continue cut: "${a.btn}"`;
      if (!a.focus) return 'Continue has no focus';
      if (!/\d+\.\d+\.\d+/.test(a.badge)) return `no version in "${a.badge}"`;
      if (lang !== 'en' && a.btn === 'Continue') return 'Continue not translated';
      if (lang === 'en' || rtl || lang === 'ja') await page.screenshot({ path: join(out, `lang-${lang}.png`) });
      if (problems.length) return problems.join('; ');
    } finally { await context.close(); }
  });
}

await browser.close();
await writeFile(join(out, 'report.json'), JSON.stringify(results, null, 2));
const failed = results.filter((r) => !r.ok);
console.log(`\n${results.length - failed.length}/${results.length} splash checks passed`);
process.exit(failed.length ? 1 : 0);
