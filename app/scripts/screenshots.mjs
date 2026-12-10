// Takes a picture of every screen of the preview build (sample data), at a
// normal window size and a small one. Used by CI so each pull request shows
// what the screens look like. Needs `npm run build` first and playwright-core:
//
//   npm install --no-save playwright-core
//   node scripts/screenshots.mjs screenshots
//
// It uses a browser that's already installed (Edge on Windows by default; set
// FF_BROWSER_CHANNEL=chrome for Chrome). It downloads nothing.
import { spawn } from 'node:child_process';
import { mkdir } from 'node:fs/promises';
import { join } from 'node:path';

const out = process.argv[2] ?? 'screenshots';
const port = 5199;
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

await waitForServer();
await mkdir(out, { recursive: true });
const browser = await chromium.launch({ channel: process.env.FF_BROWSER_CHANNEL ?? 'msedge' });
const errors = [];
const sizes = [
  { name: 'wide', width: 1280, height: 800 },
  { name: 'small', width: 820, height: 700 },
  // Narrower than the app window can go, to check the sidebar turns into a bar on top.
  { name: 'narrow', width: 700, height: 760 },
];
// Screen, then an optional button to press on it first, then an optional
// part of the page to scroll to (with the name the picture gets for it).
const shots = [
  ['home'], ['home', 'home-details'], ['fixes'], ['fixes', 'pv-fix-gamemode'], ['presets'], ['presets', '', '#drv-title', 'driver'], ['ports'], ['results'], ['results', '', '#ab-title', 'compare'], ['history'], ['pc'], ['settings'],
];
for (const size of sizes) {
  const page = await browser.newPage({ viewport: { width: size.width, height: size.height } });
  page.on('pageerror', (e) => errors.push(`${size.name}: ${e}`));
  await page.goto(`http://127.0.0.1:${port}/`);
  await page.click('[data-key="welcome-skip"]');
  for (const [route, press, scrollTo, part] of shots) {
    await page.click(`[data-key="nav-${route}"]`);
    if (press) await page.click(`[data-key="${press}"]`);
    if (scrollTo) await page.locator(scrollTo).scrollIntoViewIfNeeded();
    await page.waitForTimeout(500); // the page fades in and the score counts up
    const extra = press ? `-${press}` : part ? `-${part}` : '';
    const file = join(out, `${size.name}-${route}${extra}.png`);
    await page.screenshot({ path: file });
    console.log(`saved ${file}`);
  }
  await page.close();
}
await browser.close();
stop();
if (errors.length) {
  console.error(errors.join('\n'));
  process.exit(1);
}
