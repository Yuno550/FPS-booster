// Starting point of the app. It draws the frame (sidebar + top bar), picks
// the screen for the current route, and listens for clicks.
import { actions } from './actions.js';
import { icon, IconName } from './icons.js';
import { nextLive } from './mock.js';
import { getState, subscribe } from './store.js';
import { applyWidths, html, SafeHtml } from './ui.js';
import { renderBenchmark } from './views/benchmark.js';
import { renderDashboard, tickDashboard } from './views/dashboard.js';
import { renderFixes } from './views/fixes.js';
import { renderHistory } from './views/history.js';
import { renderScan } from './views/scan.js';
import { renderSettings } from './views/settings.js';
import type { AppState, Route } from './types.js';

/** Placeholder name. Change it here and in src-tauri/tauri.conf.json. */
export const APP_NAME = 'FrameForge';

interface Screen {
  label: string;
  icon: IconName;
  title: string;
  subtitle: string;
  render: (s: AppState) => SafeHtml;
}

const screens: Record<Route, Screen> = {
  dashboard: { label: 'Dashboard', icon: 'dashboard', title: 'Dashboard', subtitle: 'How your PC is doing right now', render: renderDashboard },
  scan: { label: 'Scan', icon: 'scan', title: 'Scan', subtitle: 'Find the settings that cost you fps', render: renderScan },
  fixes: { label: 'Fixes', icon: 'fixes', title: 'Fixes', subtitle: 'Pick what to change. Each one can be undone unless it says otherwise', render: renderFixes },
  benchmark: { label: 'Before & after', icon: 'benchmark', title: 'Before and after', subtitle: 'See what the fixes did to your fps', render: renderBenchmark },
  history: { label: 'History', icon: 'history', title: 'History', subtitle: 'Every scan and how your score changed', render: renderHistory },
  settings: { label: 'Settings', icon: 'settings', title: 'Settings', subtitle: 'How FrameForge behaves', render: renderSettings },
};

function shell(s: AppState): SafeHtml {
  const screen = screens[s.route];
  return html`
    <a class="skip-link" href="#content">Skip to content</a>
    <aside class="sidebar">
      <div class="brand">
        <img src="assets/logo.svg" alt="" width="36" height="36"/>
        <span class="brand-name">${APP_NAME}</span>
      </div>
      <nav aria-label="Main">
        <ul class="nav">
          ${(Object.keys(screens) as Route[]).map((r) => html`
            <li>
              <button class="nav-item ${r === s.route ? 'is-active' : ''}" data-action="go" data-arg="${r}" data-key="nav-${r}"
                ${r === s.route ? html`aria-current="page"` : ''}>
                ${icon(screens[r].icon)}<span>${screens[r].label}</span>
              </button>
            </li>`)}
        </ul>
      </nav>
      <div class="sidebar-foot">
        <span class="chip chip-sample">${icon('info')}Sample data</span>
        <p class="small muted">v0.1.0 preview</p>
      </div>
    </aside>
    <main class="main" id="content" tabindex="-1">
      <header class="topbar">
        <div>
          <h1>${screen.title}</h1>
          <p class="muted">${screen.subtitle}</p>
        </div>
        <div class="topbar-right">
          <span class="chip">${icon('monitor')}${s.pc.name}</span>
          <button class="chip chip-btn ${s.gameMode ? 'chip-on' : ''}" role="switch" aria-checked="${String(s.gameMode)}"
            data-action="toggleGameMode" data-key="top-gm">${icon('bolt')}Game mode ${s.gameMode ? 'on' : 'off'}</button>
        </div>
      </header>
      <div class="view">${screen.render(s)}</div>
    </main>`;
}

const app = document.getElementById('app') as HTMLElement;
let lastRoute: Route | null = null;

function render(): void {
  const s = getState();
  // Remember which control had keyboard focus, so it keeps focus after redraw.
  const focusedKey = (document.activeElement as HTMLElement | null)?.dataset?.key;
  // Redrawing replaces the scroll area too, so remember how far down you were.
  const scrollTop = app.querySelector<HTMLElement>('.main')?.scrollTop ?? 0;
  app.innerHTML = shell(s).value;
  if (lastRoute === s.route) app.querySelector<HTMLElement>('.main')?.scrollTo(0, scrollTop);
  applyWidths(app);
  document.documentElement.classList.toggle('reduce-motion', s.settings.reduceMotion);
  document.title = `${screens[s.route].title} · ${APP_NAME}`;

  if (focusedKey) {
    app.querySelector<HTMLElement>(`[data-key="${CSS.escape(focusedKey)}"]`)?.focus();
  }
  if (lastRoute !== null && lastRoute !== s.route) {
    // New screen: scroll to top and move focus to the content for screen readers.
    app.querySelector<HTMLElement>('.main')?.scrollTo(0, 0);
    if (!focusedKey?.startsWith('nav-')) app.querySelector<HTMLElement>('#content')?.focus();
  }
  lastRoute = s.route;
}

// One click listener for the whole app ("event delegation").
// Any element with data-action="name" runs actions.name(data-arg).
app.addEventListener('click', (event) => {
  const target = (event.target as HTMLElement).closest<HTMLElement>('[data-action]');
  if (!target || target.getAttribute('aria-disabled') === 'true') return;
  const fn = actions[target.dataset.action ?? ''];
  if (fn) fn(target.dataset.arg ?? '');
});

subscribe(render);
render();

// Fake live sensors: new numbers every second. Only the dashboard cards update.
window.setInterval(() => {
  const s = getState();
  nextLive(s.live, s.gameMode);
  if (s.route === 'dashboard') tickDashboard(app, s);
}, 1000);

