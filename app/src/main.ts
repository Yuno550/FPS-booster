// Starting point of the app. It draws the frame (sidebar + page), picks
// the screen for the current route, and listens for clicks.
import { actions } from './actions.js';
import { icon, IconName } from './icons.js';
import { nextLive } from './mock.js';
import { getState, subscribe } from './store.js';
import { applyWidths, html, SafeHtml } from './ui.js';
import { renderFixes } from './views/fixes.js';
import { renderHome, tickHome } from './views/home.js';
import { renderResults } from './views/results.js';
import { renderSettings } from './views/settings.js';
import type { AppState, Route } from './types.js';

/** Placeholder name. Change it here and in src-tauri/tauri.conf.json. */
export const APP_NAME = 'FrameForge';

interface Screen {
  label: string;
  icon: IconName;
  render: (s: AppState) => SafeHtml;
}

// Four places only. Each screen puts its own big title at the top.
const screens: Record<Route, Screen> = {
  home: { label: 'Home', icon: 'home', render: renderHome },
  fixes: { label: 'Fixes', icon: 'fixes', render: renderFixes },
  results: { label: 'Results', icon: 'benchmark', render: renderResults },
  settings: { label: 'Settings', icon: 'settings', render: renderSettings },
};

function shell(s: AppState): SafeHtml {
  const picked = s.fixes.filter((f) => f.selected && !f.infoOnly).length;
  return html`
    <a class="skip-link" href="#content">Skip to content</a>
    <aside class="sidebar">
      <div class="brand">
        <img src="assets/logo.svg" alt="" width="24" height="24"/>
        <span>${APP_NAME}</span>
      </div>
      <nav aria-label="Main">
        <ul class="nav">
          ${(Object.keys(screens) as Route[]).map((r) => html`
            <li>
              <button class="nav-item ${r === s.route ? 'is-active' : ''}" data-action="go" data-arg="${r}" data-key="nav-${r}"
                ${r === s.route ? html`aria-current="page"` : ''}>
                ${icon(screens[r].icon)}<span>${screens[r].label}</span>
                ${r === 'fixes' && picked > 0 ? html`<span class="nav-count" aria-label="${`${picked} selected`}">${picked}</span>` : ''}
              </button>
            </li>`)}
        </ul>
      </nav>
      <p class="sidebar-foot">Sample data · v0.1.0</p>
    </aside>
    <main class="main" id="content" tabindex="-1">
      <div class="page">${screens[s.route].render(s)}</div>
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
  document.title = `${screens[s.route].label} · ${APP_NAME}`;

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

// Fake live sensors: new numbers every second. Only the Home numbers update.
window.setInterval(() => {
  const s = getState();
  nextLive(s.live, s.gameMode);
  if (s.route === 'home') tickHome(app, s);
}, 1000);

