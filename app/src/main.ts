// Starting point of the app. It draws the frame (sidebar + page), picks
// the screen for the current route, and listens for clicks.
import { actions, refreshStartup } from './actions.js';
import { backend, connect, onEvent, onEventData } from './backend.js';
import { direction, languageFor, languageReady, t, setLanguage } from './i18n/index.js';
import type { TextKey } from './i18n/en.js';
import { icon, IconName } from './icons.js';
import { initialState, LIVE_POINTS, nextLive } from './mock.js';
import { refreshGpuChoices, watchGames } from './profiles.js';
import { isBusy } from './busy.js';
import { CONFIRM_FROM } from './applySafety.js';
import { applyBanner, applyConfirm } from './components/applySafety.js';
import { guide } from './components/guide.js';
import { gameModeNews, shownFixes, shownScore } from './format.js';
import { isQuiet, OWN_EVERY, ownText } from './quiet.js';
import { applyScales, holdLift, once, popSteps, popToggles, readBefore, revealOpened, slideTab } from './motion.js';
import { SHARE_MAX_CHARS } from './share.js';
import { getState, loadFixResults, loadFpsRuns, loadHistory, saveSettings, subscribe, update } from './store.js';
import { AUTO_CHECK_DELAY_MS, dueForCheck, readProgress, splashHighlights, updateSplashDue, updatedSince } from './updates.js';
import { changelog } from './changelog.js';
import { applyWidths, html, SafeHtml } from './ui.js';
import { fixesThatDoSomething, renderFixes } from './views/fixes.js';
import { renderHome, tickHome } from './views/home.js';
import { renderPorts, usbChanges } from './views/ports.js';
import { renderApps } from './views/apps.js';
import { renderLook } from './views/look.js';
import { renderStorage } from './views/storage.js';
import { renderStatus, tickStatusPage } from './views/status.js';
import { readStatus } from './storageActions.js';
import { renderPresets } from './views/presets.js';
import { renderResults } from './views/results.js';
import { renderSettings } from './views/settings.js';
import type { AppState, Notice, Route, SettingsArea } from './types.js';
import { APP_VERSION } from './version.js';

/** The app's name. It's also in src-tauri/tauri.conf.json. */
const APP_NAME = 'TweakHawk';

interface Screen {
  label: TextKey;
  icon: IconName;
  render: (s: AppState) => SafeHtml;
}

// Each screen puts its own big title at the top.
const screens: Record<Route, Screen> = {
  home: { label: 'nav.home', icon: 'home', render: renderHome },
  fixes: { label: 'nav.fixes', icon: 'fixes', render: renderFixes },
  presets: { label: 'nav.presets', icon: 'gpu', render: renderPresets },
  look: { label: 'nav.look', icon: 'sparkle', render: renderLook },
  ports: { label: 'nav.ports', icon: 'usb', render: renderPorts },
  apps: { label: 'nav.apps', icon: 'apps', render: renderApps },
  storage: { label: 'nav.storage', icon: 'storage', render: renderStorage },
  status: { label: 'nav.status', icon: 'pulse', render: renderStatus },
  results: { label: 'nav.results', icon: 'benchmark', render: renderResults },
  settings: { label: 'nav.settings', icon: 'settings', render: renderSettings },
};

/** The screens in the sidebar, in order. */
const NAV: Route[] = ['home', 'fixes', 'presets', 'look', 'results', 'ports', 'apps', 'storage', 'status', 'settings'];

/** Parts of Settings people come back to often enough to want in plain
 *  sight. They also stay in Settings' own list. */
const SIDE_AREAS: { area: SettingsArea; label: TextKey; icon: IconName }[] = [
  { area: 'history', label: 'settings.history', icon: 'history' },
  { area: 'pc', label: 'settings.thisPc', icon: 'cpu' },
];

/** The result of Apply, Undo or Game mode, shown above the screen until dismissed. */
function notice(n: Notice | null): SafeHtml {
  if (!n) return html``;
  return html`
    <div class="notice notice-${n.tone}" tabindex="-1">
      <div class="notice-text">
        <p class="notice-title">${n.title}</p>
        ${n.lines.length > 0 ? html`<ul>${n.lines.map((l) => html`<li>${l}</li>`)}</ul>` : ''}
      </div>
      ${n.undo ? html`<button class="btn btn-small" data-action="${n.undo.action}" data-key="notice-undo">${n.undo.label}</button>` : ''}
      <button class="link" data-action="dismissNotice" data-key="notice-close">${t('notice.dismiss')}</button>
    </div>`;
}

/**
 * The frame, the same on every screen:
 *   sidebar    = the name at the top, the screens and the most used parts
 *                of Settings as labeled tabs, and
 *                Guide, Check again and Undo everything at the bottom
 *   page       = the screen itself
 *   status bar = Game mode, what TweakHawk itself uses, and the version
 * On a narrow window the sidebar turns into a bar across the top (CSS only).
 */
function sidebar(s: AppState): SafeHtml {
  // The same count as the plan card on Fixes: a Startup apps or Scheduled
  // tasks row with nothing ticked, or the Recycle Bin without its size box,
  // does nothing, so it isn't counted.
  const picked = fixesThatDoSomething(shownFixes(s), s.recycleOk, s.shaderOk).filter((f) => f.selected).length;
  const checking = isBusy(s);
  // History and This PC are parts of Settings with their own tab, so when
  // one is open its tab is lit, not Settings.
  const sideArea = s.route === 'settings' ? SIDE_AREAS.find((a) => a.area === s.settingsArea) : undefined;
  const here: Route | null = sideArea ? null : s.route;
  const navTab = (r: Route) => html`
            <li>
              <button class="tab ${r === here ? 'is-active' : ''}" data-action="go" data-arg="${r}" data-key="nav-${r}"
                ${r === here ? html`aria-current="page"` : ''}>
                ${icon(screens[r].icon)}<span class="tab-label">${t(screens[r].label)}</span>
                ${r === 'fixes' && picked > 0 ? html`<span class="nav-count">${picked}<span class="sr-only">${t('nav.selected')}</span></span>` : ''}
              </button>
            </li>`;
  const areaTab = (a: (typeof SIDE_AREAS)[number]) => html`
            <li>
              <button class="tab ${a === sideArea ? 'is-active' : ''}" data-action="openSettingsArea" data-arg="${a.area}" data-key="nav-${a.area}"
                ${a === sideArea ? html`aria-current="page"` : ''}>
                ${icon(a.icon)}<span class="tab-label">${t(a.label)}</span>
              </button>
            </li>`;
  const optimizeRoutes = NAV.slice(0, 5);
  const inspectRoutes = NAV.slice(5, 9);
  return html`
    <header class="sidebar ${s.navOpen ? 'is-open' : ''}">
      <div class="brand">
        <img src="assets/logo.svg" alt="" width="32" height="32"/>
        <span>${APP_NAME}</span>
      </div>
      <button class="menu-btn" data-action="toggleNav" data-key="nav-menu" aria-expanded="${String(s.navOpen)}" aria-controls="sidenav"
        aria-label="${t('nav.menuLabel')}">${icon('menu')}<span>${t('nav.menu')}</span></button>
      <nav class="sidenav" id="sidenav" aria-label="${t('nav.label')}">
        <div class="nav-group">
          <p class="nav-group-label" aria-hidden="true">${t('nav.group.optimize')}</p>
          <ul>${optimizeRoutes.map(navTab)}</ul>
        </div>
        <div class="nav-group">
          <p class="nav-group-label" aria-hidden="true">${t('nav.group.inspect')}</p>
          <ul>${inspectRoutes.map(navTab)}</ul>
        </div>
        <div class="nav-group">
          <p class="nav-group-label" aria-hidden="true">${t('nav.group.system')}</p>
          <ul>
            ${SIDE_AREAS.map(areaTab)}
            ${navTab('settings')}
          </ul>
        </div>
      </nav>
      <div class="side-tools">
        <div class="side-tools-pair">
          <button class="side-tool" data-action="openHowTo" data-key="top-howto" title="${t('shell.guideTitle')}">${icon('info')}<span>${t('shell.guide')}</span></button>
          <button class="side-tool" data-action="startScan" data-key="top-scan" title="${t('shell.checkAgain')}"
            ${checking ? html`aria-disabled="true"` : ''}>${icon('scan')}<span>${t('shell.checkAgain')}</span></button>
        </div>
        <button class="btn side-undo" data-action="askUndoAll" data-key="top-undo" title="${t('shell.undoAllTitle')}"
          ${checking ? html`aria-disabled="true"` : ''}>${icon('undo')}<span>${t('shell.undoAll')}</span></button>
      </div>
    </header>`;
}

/** The slim bar along the bottom of the page. In the preview (sample data)
 *  it also says so, docked here so it never covers a card. */
function statusbar(s: AppState): SafeHtml {
  return html`
    <footer class="statusbar">
      <span class="status-gm ${s.gameMode ? 'is-on' : ''}"><span class="dot" aria-hidden="true"></span>${s.gameMode ? t('shell.gameModeOn') : t('shell.gameModeOff')}</span>
      <span class="sep" aria-hidden="true"></span>
      <span title="${t('shell.ownTitle')}">${t('shell.own')} <b data-status="own">${ownText(s.own)}</b></span>
      <span class="sep" aria-hidden="true"></span>
      <span>v${APP_VERSION}</span>
      ${s.activeProfile ? html`<span class="status-paused">${t('shell.paused', { game: s.activeProfile })}</span>` : ''}
      ${s.real ? '' : html`<span class="statusbar-end status-preview">${t('shell.previewNote')}</span>`}
    </footer>`;
}

function shell(s: AppState): SafeHtml {
  return html`
    <a class="skip-link" href="#content">${t('shell.skip')}</a>
    ${sidebar(s)}
    <div class="workspace">
      <main class="main" id="content" tabindex="-1">
        <div class="page page-${s.route}">${applyBanner(s)}${notice(s.notice)}${screens[s.route].render(s)}</div>
      </main>
      ${statusbar(s)}
    </div>`;
}

/** Swaps the status bar numbers without redrawing. */
function tickStatus(root: HTMLElement, s: AppState): void {
  const own = root.querySelector('[data-status="own"]');
  if (own) own.textContent = ownText(s.own);
}

/** Keeps the page still (no animations or transitions) while quiet. */
function setQuietClass(): void {
  document.documentElement.classList.toggle('quiet', isQuiet(getState(), document.hidden));
}
document.addEventListener('visibilitychange', setQuietClass);

/**
 * First-run screen: one sentence about what the app does and one button.
 * The rest of the app is "inert" behind it, so Tab can't wander off.
 */
function welcome(): SafeHtml {
  return html`
    <div class="welcome" role="dialog" aria-modal="true" aria-labelledby="welcome-title" aria-describedby="welcome-text">
      <div class="welcome-card">
        <img src="assets/logo.svg" alt="" width="56" height="56"/>
        <h1 id="welcome-title">${t('welcome.title', { name: APP_NAME })}</h1>
        <p class="lead" id="welcome-text">${t('welcome.lead')}</p>
        <ul class="welcome-points">
          <li>${icon('scan')}<span>${t('welcome.reads')}</span></li>
          <li>${icon('undo')}<span>${t('welcome.undo')}</span></li>
          <li>${icon('shield')}<span>${t('welcome.safe')}</span></li>
        </ul>
        <button class="btn btn-primary btn-large" data-action="dismissWelcome" data-arg="scan" data-key="welcome-start">${t('welcome.start')}</button>
        <button class="btn btn-large welcome-guide" data-action="openHowTo" data-arg="start" data-key="welcome-howto">${t('welcome.guide')}</button>
        <button class="link" data-action="dismissWelcome" data-key="welcome-skip">${t('welcome.skip')}</button>
      </div>
    </div>`;
}

function frame(s: AppState): SafeHtml {
  if (s.welcome) return html`<div class="frame-behind" inert>${shell(s)}</div>${welcome()}`;
  if (s.applyConfirm) return html`<div class="frame-behind" inert>${shell(s)}</div>${applyConfirm(s)}`;
  if (s.howToOpen) return html`<div class="frame-behind" inert>${shell(s)}</div>${guide(s)}`;
  return shell(s);
}

// No animations while a profiled game runs or the window is hidden either.
const reducedMotion = () =>
  getState().settings.reduceMotion || isQuiet(getState(), document.hidden) || window.matchMedia('(prefers-reduced-motion: reduce)').matches;

/**
 * Eases the score ring from `from` to its new score and counts the number
 * along with it, about 0.8 seconds. From 0 when Home appears or a check
 * finishes; from the old score when it changed some other way (after Apply).
 * The arc moves by stroke-dashoffset, which the graphics card handles.
 */
function animateScore(root: HTMLElement, from = 0): void {
  if (reducedMotion()) return;
  const ring = root.querySelector<HTMLElement>('.hero-ring .score-ring');
  const arc = ring?.querySelector<SVGCircleElement>('.ring-arc');
  const num = ring?.querySelector<HTMLElement>('.score-number');
  if (!ring || !arc || !num) return;
  const target = Number(num.textContent);
  if (!Number.isFinite(target) || target === from) return; // "–" before the first check: nothing to count
  const offset = arc.getAttribute('stroke-dashoffset') ?? '0';
  const total = Number((arc.getAttribute('stroke-dasharray') ?? '0').split(' ')[0]);
  arc.style.transition = 'none';
  arc.setAttribute('stroke-dashoffset', String(total * (1 - Math.max(0, Math.min(100, from)) / 100)));
  arc.getBoundingClientRect(); // make the browser draw the starting arc first
  arc.style.transition = '';
  arc.setAttribute('stroke-dashoffset', offset);
  const start = performance.now();
  num.textContent = String(from);
  const step = (now: number) => {
    const t = Math.min(1, (now - start) / 800);
    const eased = 1 - Math.pow(1 - t, 3); // fast at first, gentle at the end, like --ease-out
    num.textContent = String(Math.round(from + (target - from) * eased));
    if (t < 1) requestAnimationFrame(step);
  };
  requestAnimationFrame(step);
}

const app = document.getElementById('app') as HTMLElement;

/**
 * One live region, outside #app. A live region that's redrawn with the page
 * is a new element every time, and screen readers only announce changes to
 * one that was already there. So news goes here as plain text instead.
 */
function liveRegion(): HTMLElement {
  let el = document.getElementById('announce');
  if (!el) {
    el = document.createElement('div');
    el.id = 'announce';
    el.className = 'sr-only';
    el.setAttribute('role', 'status');
    el.setAttribute('aria-live', 'polite');
    el.setAttribute('aria-atomic', 'true');
    document.body.appendChild(el);
  }
  return el;
}
const announcer = liveRegion();

/** One piece of news. `key` tells two pieces with the same words apart (the
 *  same notice twice in a row), so the second is announced too. */
interface News {
  text: string;
  key: unknown;
}
let lastNews: News = { text: '', key: null };
/** Toggles a trailing space, so the same words count as a change. */
let pad = false;
/** One-off news (a check finished, a USB device moved). It stays until other
 *  news replaces it, and is never said twice. */
let oneOff: News | null = null;
let lastUsbCheckedAt = '';
let lastRecovery = false;
let lastUsbError = '';
let lastDriverError = '';
let lastCounts: AppState['gameModeCounts'] = null;
let lastIgnore: AppState['ignoreNews'] = null;
/** The live message one-off news was said over, so it isn't read again. */
let saidOver: News | null = null;

/** What screen readers should hear while it lasts: a notice or something running. */
function liveMessage(s: AppState): News | null {
  if (s.notice) return { text: [s.notice.title, ...s.notice.lines].map((p) => (/[.!?:]$/.test(p) ? p : `${p}.`)).join(' '), key: s.notice };
  if (s.startupAsk) return { text: `${t('settings.startWithWindows.ask')} ${t('settings.startWithWindows.askNext')}`, key: 'startupAsk' };
  if (s.busy === 'startup') return { text: t('settings.startWithWindows.busy'), key: 'startup' };
  if (s.share.preview) {
    const n = s.share.preview.profiles.length;
    return { text: n === 1 ? t('live.shareOne') : t('live.shareMany', { n }), key: s.share.preview };
  }
  if (s.scan.phase === 'running') return { text: t('live.scan'), key: 'scan' };
  if (s.fpsTest === 'running') return { text: t('live.fps', { n: s.drafts.fpsSeconds }), key: 'fps' };
  if (s.bench.phase === 'running') return { text: t('live.bench'), key: 'bench' };
  return null;
}

/** Updates the live region, only when the news changes, so a redraw doesn't repeat it. */
function announce(s: AppState, scanFinished: boolean): void {
  // News that happened in this redraw is said even while an older notice is
  // still on screen: that notice was already read out.
  const before = oneOff;
  const noticeIsNew = !!s.notice && lastNews.key !== s.notice;
  if (scanFinished && !noticeIsNew) {
    const d = s.drift;
    oneOff = { text: d ? `${t('live.scanDone', { score: shownScore(s) })} ${t('live.drift', { n: Math.max(d.items.length, d.fixes.length) })}` : t('live.scanDone', { score: shownScore(s) }), key: {} };
  }
  if (s.usb.checkedAt !== lastUsbCheckedAt) {
    lastUsbCheckedAt = s.usb.checkedAt;
    const moved = usbChanges(s);
    if (moved.length > 0) oneOff = { text: moved.join(' '), key: {} };
  }
  // Said once after each Game mode switch that calmed or put back apps.
  if (s.gameModeCounts !== lastCounts) {
    lastCounts = s.gameModeCounts;
    const said = gameModeNews(s.gameModeCounts);
    if (said) oneOff = { text: said, key: s.gameModeCounts };
  }
  // Said once after each Ignore or Stop ignoring.
  if (s.ignoreNews !== lastIgnore) {
    lastIgnore = s.ignoreNews;
    if (s.ignoreNews) {
      const { area, ignored } = s.ignoreNews;
      oneOff = { text: ignored ? t('live.ignored', { area }) : t('live.unignored', { area }), key: s.ignoreNews };
    }
  }
  // A failed USB or driver read shows only as a line on its card, so it is said too.
  if (s.usb.error !== lastUsbError) {
    lastUsbError = s.usb.error;
    if (s.usb.error) oneOff = { text: t('live.usbError', { why: s.usb.error }), key: {} };
  }
  if (s.driver.error !== lastDriverError) {
    lastDriverError = s.driver.error;
    if (s.driver.error) oneOff = { text: t('live.driverError', { why: s.driver.error }), key: {} };
  }
  // Said once when the start-up check finds Game mode left on by a crash.
  if (s.needsRecovery && !lastRecovery) oneOff = { text: t('live.recovery'), key: {} };
  lastRecovery = s.needsRecovery;
  const fresh = oneOff !== before && oneOff !== null;
  const live = liveMessage(s);
  let news: News;
  if (fresh && live && !noticeIsNew) {
    // Said over the notice that was already read; the notice isn't repeated.
    news = oneOff as News;
    saidOver = live;
  } else if (live && saidOver && live.key === saidOver.key && live.text === saidOver.text) {
    return;
  } else {
    saidOver = null;
    news = live ?? oneOff ?? { text: '', key: null };
    if (live) oneOff = null;
  }
  if (news.text === lastNews.text && news.key === lastNews.key) return;
  if (news.text && news.text === lastNews.text) pad = !pad;
  announcer.textContent = news.text && pad ? `${news.text}\u00a0` : news.text;
  lastNews = news;
}

/**
 * Where focus goes when the pressed button is gone after the redraw. Any
 * other button that goes away hands focus to a new notice (it says what
 * happened), then to the screen's heading, never to nothing.
 */
const FOCUS_AFTER: Record<string, string> = {
  'drift-open': 'drift-restore-now',
  'share-cancel': 'share-open',
  'share-close': 'share-open',
  // Back on the guide's second step: step 1 has no Back button.
  'howto-back': 'howto-next',
  // The Background noise link opens More details and goes away.
  'home-noise-more': 'home-details',
};

/** The last notice the page was scrolled to, so it happens once per notice. */
let shownNotice: AppState['notice'] = null;
/** The button that opened the current notice, so Esc can return focus there. */
let noticeOpener: string | null = null;

let lastRoute: Route | null = null;
/** The route plus the Settings part, so the History and This PC tabs (which
 *  share the Settings route) each start at the top and get their own title. */
let lastView: string | null = null;
let lastPhase = '';
let lastWelcome = true;
let lastGuide = false;
/** The button that opened the guide, so closing it goes back there. */
let guideOpener: string | null = null;
let lastConfirm: AppState['applyConfirm'] = null;

function render(): void {
  const s = getState();
  // A saved code the app doesn't know (an old or hand-edited setting) shows English.
  const lang = languageFor(s.settings.language);
  setLanguage(lang.code, render);
  document.documentElement.lang = lang.code;
  document.documentElement.dir = direction(lang.code);
  // Remember which control had keyboard focus, so it keeps focus after redraw,
  // and where the caret was in a text box, so typing isn't thrown to the end.
  const focused = document.activeElement as HTMLElement | null;
  const focusedKey = focused?.dataset?.key;
  const caret = focused instanceof HTMLInputElement || focused instanceof HTMLTextAreaElement
    ? { start: focused.selectionStart, end: focused.selectionEnd }
    : null;
  // Redrawing replaces the scroll area too, so remember how far down you were.
  const scrollTop = app.querySelector<HTMLElement>('.main')?.scrollTop ?? 0;
  // What moves needs to know how things looked before (see motion.ts).
  const before = readBefore(app);
  app.innerHTML = frame(s).value;
  const view = s.route === 'settings' ? `settings:${s.settingsArea}` : s.route;
  if (lastView === view) app.querySelector<HTMLElement>('.main')?.scrollTo(0, scrollTop);
  applyWidths(app);
  document.documentElement.classList.toggle('reduce-motion', s.settings.reduceMotion);
  setQuietClass();
  const moving = !reducedMotion();
  const sideArea = s.route === 'settings' ? SIDE_AREAS.find((a) => a.area === s.settingsArea) : undefined;
  document.title = `${t(sideArea ? sideArea.label : screens[s.route].label)} · ${APP_NAME}`;
  const scanFinished = lastPhase === 'running' && s.scan.phase === 'done';
  announce(s, scanFinished);

  // A new notice comes into view: it's at the top of the page, and the
  // button that made it may be far below.
  const noticeIsNew = !!s.notice && s.notice !== shownNotice;
  shownNotice = s.notice;
  if (noticeIsNew) noticeOpener = focusedKey && !focusedKey.startsWith('notice-') ? focusedKey : null;
  if (!s.notice) noticeOpener = null;
  const noticeBox = app.querySelector<HTMLElement>('.notice');
  if (noticeIsNew && noticeBox && lastRoute === s.route) noticeBox.scrollIntoView({ block: 'nearest', behavior: reducedMotion() ? 'auto' : 'smooth' });

  if (focusedKey) {
    // A button that removed itself (Restore my setup, Dismiss) hands focus to
    // what replaced it, the new notice, or the heading, never to nothing.
    const same = app.querySelector<HTMLElement>(`[data-key="${CSS.escape(focusedKey)}"]`);
    const heading = app.querySelector<HTMLElement>('.page h1');
    if (heading && !heading.hasAttribute('tabindex')) heading.setAttribute('tabindex', '-1');
    const next = same
      ?? app.querySelector<HTMLElement>(`[data-key="${CSS.escape(FOCUS_AFTER[focusedKey] ?? '')}"]`)
      ?? (noticeIsNew ? noticeBox : null)
      ?? heading
      ?? app.querySelector<HTMLElement>('#content');
    // The same button, redrawn where it was: don't scroll to it. A redraw
    // can come from a timer (the Storage scan's progress, a meter) while
    // the button is scrolled out of view, and the page shouldn't jump back.
    next?.focus({ preventScroll: noticeIsNew || next === same });
    if (same && caret && (same instanceof HTMLInputElement || same instanceof HTMLTextAreaElement) && caret.start !== null) {
      try { same.setSelectionRange(caret.start, caret.end ?? caret.start); } catch { /* a box type with no caret */ }
    }
  }
  const newScreen = lastRoute !== s.route;
  if (lastRoute !== null && newScreen) {
    // New screen: scroll to top and move focus to the content for screen readers.
    app.querySelector<HTMLElement>('.main')?.scrollTo(0, 0);
    if (!focusedKey?.startsWith('nav-')) app.querySelector<HTMLElement>('#content')?.focus();
  } else if (lastView !== null && lastView !== view) {
    // Another part of Settings (or the History or This PC tab): start at the top.
    app.querySelector<HTMLElement>('.main')?.scrollTo(0, 0);
  }
  // Motion. These classes only start CSS animations, so focus (set above and
  // just below) is never held up by them. Each entrance is a one-time class for this redraw only (see motion.ts):
  // the next redraw, or a live tick, never plays it again.
  const page = app.querySelector('.page');
  // A new view is a new screen or another tab inside Settings (History, This
  // PC and the parts of Settings), since each has its own tab.
  const newView = lastView !== view;
  const entrance = newView || scanFinished;
  applyScales(app, newView ? null : before, moving, entrance);
  if (moving) {
    // A new view fades in; its rows, and a finished check's rows, come in one after another.
    if (newView) once(page, 'enter');
    if (entrance) once(page, 'stagger-in');
    // Dialogs and the Keep or Undo banner scale in when they open, not on
    // every click inside them.
    const opened = (s.welcome && (!lastWelcome || lastRoute === null)) || (!!s.applyConfirm && !lastConfirm) || (s.howToOpen && !lastGuide);
    if (opened) once(app.querySelector('.welcome'), 'is-opening');
    if (!before.banner) once(app.querySelector('.apply-banner'), 'is-opening');
    // The Fixes count springs when it changes.
    const badge = app.querySelector('.nav-count');
    if (badge && badge.firstChild?.textContent !== before.badge) once(badge, 'pop');
    slideTab(app, before);
    holdLift(app, before);
    if (!newView) {
      popToggles(app, before);
      revealOpened(app, before);
    }
  }
  popSteps(app, moving);
  if (s.welcome && !focusedKey?.startsWith('welcome')) app.querySelector<HTMLElement>('[data-key="welcome-start"]')?.focus();
  // "Back up before applying?": focus goes in when it opens, and back to the
  // button that opened it when it closes.
  if (s.applyConfirm && !focusedKey?.startsWith('confirm-')) app.querySelector<HTMLElement>('[data-key="confirm-go"]')?.focus();
  // The guide: focus goes to Next when it opens, and back to what opened it
  // (or the screen "Take me there" opened) when it closes.
  if (s.howToOpen && !focusedKey?.startsWith('howto-')) app.querySelector<HTMLElement>('[data-key="howto-next"]')?.focus();
  if (s.howToOpen && !lastGuide) guideOpener = focusedKey && !focusedKey.startsWith('howto-') ? focusedKey : null;
  if (lastGuide && !s.howToOpen && !newScreen) {
    (app.querySelector<HTMLElement>(`[data-key="${CSS.escape(guideOpener ?? 'top-howto')}"]`)
      ?? app.querySelector<HTMLElement>('[data-key="top-howto"]'))?.focus();
  }
  lastGuide = s.howToOpen;
  if (lastConfirm && !s.applyConfirm) {
    app.querySelector<HTMLElement>(`[data-key="${CONFIRM_FROM[lastConfirm.kind]}"]`)?.focus({ preventScroll: !!s.notice });
  }
  lastConfirm = s.applyConfirm;

  // Count the score up when Home appears, the welcome closes, or a check finishes.
  if (s.route === 'home' && !s.welcome && s.scan.phase !== 'running' && (newScreen || scanFinished || lastWelcome)) animateScore(app);
  // Or eases from the old score when it changed on Home (after Apply or Undo).
  else if (s.route === 'home' && s.scan.phase !== 'running' && before.score !== null) animateScore(app, before.score);
  lastRoute = s.route;
  lastView = view;
  lastPhase = s.scan.phase;
  lastWelcome = s.welcome;
}

// One click listener for the whole app ("event delegation").
// Any element with data-action="name" runs actions.name(data-arg).
app.addEventListener('click', (event) => {
  const target = (event.target as HTMLElement).closest<HTMLElement>('[data-action]');
  if (!target || target.getAttribute('aria-disabled') === 'true') return;
  const fn = actions[target.dataset.action ?? ''];
  if (fn) fn(target.dataset.arg ?? '');
});

// Text boxes with data-model="fpsGame" keep what you type in the state,
// without a redraw, so a redraw later doesn't wipe it.
app.addEventListener('input', (event) => {
  const box = event.target as HTMLInputElement;
  const key = box.dataset?.model;
  if (key === 'fpsGame' || key === 'profileExe') getState().drafts[key] = box.value.slice(0, 120);
  if (key === 'fpsName') getState().drafts.fpsName = box.value.slice(0, 40);
  // One past the limit, so a paste that's too long says so instead of being
  // cut into something that isn't shared profiles.
  if (key === 'sharePaste') getState().drafts.sharePaste = box.value.slice(0, SHARE_MAX_CHARS + 1);
  // The search on Fixes shows fewer rows as you type, so it redraws. Focus
  // and the caret stay where they were (see render).
  if (key === 'fixQuery') update((st) => { st.fixQuery = box.value.slice(0, 60); });
});

// Drop-down lists with data-change="name" run actions.name(the picked value).
app.addEventListener('change', (event) => {
  const box = event.target as HTMLSelectElement;
  const fn = actions[box.dataset?.change ?? ''];
  if (fn) fn(box.value);
});

// Enter in a text box presses its button.
app.addEventListener('keydown', (event) => {
  const box = event.target as HTMLInputElement;
  if (event.key !== 'Enter' || !box.dataset?.enter) return;
  event.preventDefault();
  actions[box.dataset.enter]?.('');
});

// Esc closes the welcome, the guide and "Back up before applying?", like most dialogs,
// the open Menu on a narrow window (focus goes back to the Menu button), and
// an open notice banner such as "Undo everything?" (focus goes back to what opened it).
document.addEventListener('keydown', (event) => {
  if (event.key !== 'Escape') return;
  if (getState().welcome) actions.dismissWelcome('');
  else if (getState().howToOpen) actions.closeHowTo('');
  else if (getState().applyConfirm) actions.cancelApply('');
  else if (getState().navOpen) {
    actions.toggleNav('');
    document.querySelector<HTMLElement>('.menu-btn')?.focus();
  } else if (getState().notice) {
    const current = getState().notice;
    const opener = noticeOpener ?? (current?.title === t('notice.undoAllAsk') ? 'top-undo' : null);
    actions.dismissNotice('');
    const target = (opener ? app.querySelector<HTMLElement>(`[data-key="${CSS.escape(opener)}"]`) : null)
      ?? app.querySelector<HTMLElement>('.page h1')
      ?? app.querySelector<HTMLElement>('#content');
    if (target && target.matches('.page h1') && !target.hasAttribute('tabindex')) target.setAttribute('tabindex', '-1');
    target?.focus();
  }
});

subscribe(render);

/** Clears the sample numbers, for the real app. */
function blankState(s: AppState): void {
  s.real = true;
  s.scan = { phase: 'idle', found: [] };
  s.fixes = [];
  s.noise = null;
  s.gameModeCounts = null;
  s.own = null;
  s.knownGood = null;
  s.drift = null;
  s.driftOpen = false;
  s.presets = null;
  s.openPreset = '';
  s.lastScan = { date: '', score: 0 };
  s.pc = { name: '…', kind: '…', os: '…', cpu: '…', gpu: '…', ram: '…', storage: '…' };
  s.history = loadHistory();
  s.fpsRuns = loadFpsRuns();
  s.fixResults = loadFixResults();
  s.compare = { a: '', b: '' };
  const last = s.history[s.history.length - 1];
  if (last) s.lastScan = { date: last.date, score: last.score };
  s.live.cpu = [];
  s.live.gpu = [];
  s.live.gpuTemp = [];
  s.live.cpuTemp = [];
  s.live.cpuTempFrom = '';
  s.live.ramUsed = [];
  s.live.ramTotal = 0;
  s.usb = { phase: 'idle', report: null, before: null, checkedAt: '', error: '' };
  s.storage = { drives: [], drive: '', progress: null, view: null, busy: false, error: '' };
  s.status = { ...s.status, netUp: [], netDown: [], vitals: null, processes: [], ssd: null, ssdError: '' };
  s.sweep = { phase: 'idle', list: [], picked: [], confirm: false, busy: false, error: '', note: null };
  s.look = { phase: 'idle', report: null, error: '', busy: null, note: null };
  s.apps = { ...s.apps, phase: 'idle', report: null, cost: [], error: '', busy: null, confirm: null, note: null };
  s.driver = { phase: 'idle', panel: null, error: '', busyKey: '' };
  s.lowEnd = false;
  // The sample's made-up games never show as yours while Windows is asked.
  s.gpuChoices = [];
  s.compatChoices = [];
}

// Inside the app, hide the sample numbers straight away so they never flash
// up as if they were your PC. connect() then decides for sure. A click in
// between waits for it (see backend.ts), so it reaches the Windows side.
const insideApp = '__TAURI__' in globalThis;
if (insideApp) blankState(getState());
render();

/** Once per start: was TweakHawk updated since the last run? Then Home
 *  offers what's new. A first run only saves this version. */
function noteVersion(): void {
  const s = getState();
  const to = updatedSince(s.settings.seenVersion);
  if (to) {
    update((x) => { x.updatedTo = to; });
  } else if (s.settings.seenVersion !== APP_VERSION) {
    update((x) => { x.settings.seenVersion = APP_VERSION; });
    saveSettings();
  }
}

void connect().then((real) => {
  // The splash starts once settings are in, so a saved Reduce motion counts.
  // Started hidden in the tray, nobody would see it.
  if (real) void backend.startedInTray().catch(() => false).then((hidden) => { if (!hidden) showLaunchSplash(); });
  else showLaunchSplash();
  if (!real) {
    // Browser preview, or the app on Mac or Linux: put the samples back.
    if (insideApp) update((s) => Object.assign(s, { ...initialState(), welcome: s.welcome, settings: s.settings, route: s.route }));
    noteVersion();
    return;
  }
  noteVersion();
  // While Update now downloads, the bar in Settings and on Home moves.
  onEventData('update-progress', (raw) => {
    const p = readProgress(raw);
    if (p && getState().update.phase === 'installing') update((x) => { x.update.progress = p; });
  });
  // The once-a-day update check, a little after start so starting stays
  // quick. Only asks GitHub; nothing downloads until Update now.
  window.setTimeout(() => {
    if (dueForCheck(getState().settings)) actions.checkUpdates('auto');
  }, AUTO_CHECK_DELAY_MS);
  // The real app is always insideApp, so the state is already blank. It
  // isn't blanked again: that would undo what a click in between read,
  // like a USB look that failed, which then showed a loading row forever.
  backend.gameModeIsOn().then((on) => update((s) => { s.gameMode = on; })).catch(() => { /* leave it off */ });
  // Once per start: did the last run end (a crash, a power cut) with Game mode on?
  backend.startupCheck().then((r) => update((s) => { s.needsRecovery = r; })).catch(() => { /* no banner */ });
  refreshGpuChoices();
  watchGames();
  actions.checkPresentMon('');
  const s = getState();
  void backend.setCloseToTray(s.settings.closeToTray).catch(() => { /* stays off */ });
  // The game strip was on last time: open it again where it was.
  if (s.settings.gameStrip) void backend.setGameStrip(true, s.settings.gameStripCorner).catch(() => { /* no strip this time */ });
  refreshStartup();
  // The tray menu's "Revert all now" opens the window, then runs the same
  // Undo all as Settings, with its notice on screen.
  onEvent('tray-revert-all', () => {
    const now = getState();
    if (isBusy(now)) {
      update((x) => { x.notice = { tone: 'bad', title: t('tray.busyTitle'), lines: [t('tray.busy')] }; });
      return;
    }
    actions.undoAll('');
  });
  // Quit (from the tray) or closing the window waits while a change or fps
  // test runs, so nothing is left halfway. Say why it didn't close.
  onEvent('quit-while-busy', () => {
    update((x) => { x.notice = { tone: 'bad', title: t('quit.busyTitle'), lines: [t('quit.busy')] }; });
  });
  // Game profiles need the GPU presets that a check reads, so they also
  // start one (a check only reads, it never changes anything).
  if (s.welcome || !(s.settings.scanOnLaunch || s.settings.profiles.length > 0)) return;
  void backend.startedInTray().catch(() => false).then((hidden) => {
    if (!hidden) {
      actions.startScan('');
      return;
    }
    // Started with Windows, hidden in the tray: the check waits until the
    // window is opened, so signing in stays quick. With game profiles it runs
    // a minute later anyway, because profiles need what it reads.
    let started = false;
    const start = (): void => {
      if (started) return;
      started = true;
      actions.startScan('');
    };
    onEvent('tauri://focus', start);
    if (s.settings.profiles.length > 0) window.setTimeout(start, TRAY_SCAN_DELAY_MS);
  });
});

/** Short one-time launch splash using the real TweakHawk logo.svg paths
 *  animated in two beats (hawk head slides in, gold bolt strikes, eye flashes),
 *  then fades cleanly into the app. Respects reduced motion and skips in tray. */
function showLaunchSplash(): void {
  if (typeof document === 'undefined' || !document.body) return;
  const reduced = reducedMotion();
  const overlay = document.createElement('div');
  overlay.className = `splash-overlay${reduced ? ' is-reduced' : ''}`;
  overlay.setAttribute('aria-hidden', 'true');

  const inner = document.createElement('div');
  inner.className = 'splash-inner';

  const wrap = document.createElement('div');
  wrap.className = 'splash-logo-wrap';

  const glow = document.createElement('div');
  glow.className = 'splash-glow';
  const ring = document.createElement('div');
  ring.className = 'splash-ring';

  // Exact vector paths from public/assets/logo.svg split into animated layers.
  const NS = 'http://www.w3.org/2000/svg';
  const el = (tag: string, attrs: Record<string, string>) => {
    const node = document.createElementNS(NS, tag);
    for (const [k, v] of Object.entries(attrs)) node.setAttribute(k, v);
    return node;
  };
  const svg = el('svg', { viewBox: '40 20 530 530', width: '148', height: '148', class: 'splash-svg' });
  const defs = el('defs', {});
  const headGrad = el('linearGradient', { id: 'sp-head', x1: '0.1', y1: '0', x2: '0.45', y2: '1' });
  headGrad.append(
    el('stop', { offset: '0', 'stop-color': '#F1F4F8' }),
    el('stop', { offset: '0.5', 'stop-color': '#C5CCD6' }),
    el('stop', { offset: '1', 'stop-color': '#7C8696' }),
  );
  const boltGrad = el('linearGradient', { id: 'sp-bolt', x1: '0.35', y1: '0', x2: '0.65', y2: '1' });
  boltGrad.append(
    el('stop', { offset: '0', 'stop-color': '#FFE7A3' }),
    el('stop', { offset: '0.45', 'stop-color': '#F5C542' }),
    el('stop', { offset: '1', 'stop-color': '#C9951C' }),
  );
  defs.append(headGrad, boltGrad);

  const headGroup = el('g', { class: 'splash-head' });
  headGroup.append(
    el('path', {
      fill: 'url(#sp-head)',
      d: 'M112 203 L136 186 C190 160 270 135 330 124 L410 108 L300 268 L372 300 L318 485 C292 425 250 365 196 342 C160 330 124 333 102 347 C93 354 85 365 79 380 C62 352 55 318 62 287 C72 250 92 222 112 203 Z',
    }),
    el('path', { fill: '#090B0F', d: 'M147 252 L215 212 L202 249 Z' }),
    el('path', { class: 'splash-eye-flash', fill: '#FDE047', d: 'M147 252 L215 212 L202 249 Z' }),
  );

  const boltGroup = el('g', { class: 'splash-bolt' });
  const boltPath = 'M507 40 L262 300 L368 314 L305 524 L557 244 L446 259 Z';
  boltGroup.append(
    el('path', { fill: 'none', stroke: '#090B0F', 'stroke-width': '22', 'stroke-linejoin': 'miter', d: boltPath }),
    el('path', { fill: 'url(#sp-bolt)', d: boltPath }),
  );

  svg.append(defs, headGroup, boltGroup);
  wrap.append(glow, ring, svg);

  const wordWrap = document.createElement('div');
  wordWrap.className = 'splash-wordmark-wrap';
  const word = document.createElement('div');
  word.className = 'splash-wordmark';
  word.textContent = APP_NAME;
  const bar = document.createElement('div');
  bar.className = 'splash-bar';
  wordWrap.append(word, bar);

  inner.append(wrap, wordWrap);
  overlay.append(inner);

  // Just updated, and this version's splash hasn't played: the boosted
  // strike, then a short "what's new" beat. Saved first, so a restart
  // never plays it again.
  if (updateSplashDue(getState().settings)) {
    update((x) => { x.settings.splashVersion = APP_VERSION; });
    saveSettings();
    // Its text is drawn once, so it waits (briefly) for the language file.
    void languageReady().then(() => playUpdateSplash(overlay, inner, reduced));
    return;
  }

  const welcomeLine = document.createElement('div');
  welcomeLine.className = 'splash-welcome';
  welcomeLine.textContent = t('splash.welcome');
  wordWrap.append(welcomeLine);
  document.body.appendChild(overlay);

  // Trigger animation on next frame, then fade out and remove.
  requestAnimationFrame(() => overlay.classList.add('is-playing'));
  const holdMs = reduced ? 320 : 1520;
  const fadeMs = reduced ? 120 : 340;
  window.setTimeout(() => {
    overlay.classList.add('is-leaving');
    window.setTimeout(() => overlay.remove(), fadeMs);
  }, holdMs);
}

/** Update splash timing (ms): the strike, then the "what's new" beat, then out. */
const UPDATE_BEAT_AT = 1250;
const UPDATE_LEAVE_AT = 2800;
const UPDATE_FADE = 340;
const UPDATE_FADE_REDUCED = 450;
/** After the pointer leaves the card, how long it stays before it goes. */
const UPDATE_LINGER = 1200;

/**
 * The splash after an update: the boosted strike, then the logo moves up
 * for the new version and the top lines of its changelog, with Continue.
 * A click anywhere, Esc or Continue skips it. With Reduce motion it is one
 * calm cross-fade in and out, nothing slides.
 */
function playUpdateSplash(overlay: HTMLElement, inner: HTMLElement, reduced: boolean): void {
  overlay.classList.add('is-updated');
  // Unlike the plain splash, this one has something to read and a button.
  overlay.removeAttribute('aria-hidden');
  overlay.setAttribute('role', 'dialog');
  overlay.setAttribute('aria-modal', 'true');
  overlay.setAttribute('aria-labelledby', 'splash-updated-title');
  overlay.setAttribute('aria-describedby', 'splash-updated-lines');
  // A second ring for the boosted strike (hidden with Reduce motion).
  const ring2 = document.createElement('div');
  ring2.className = 'splash-ring splash-ring-2';
  inner.querySelector('.splash-logo-wrap')?.append(ring2);

  const card = document.createElement('div');
  card.className = 'splash-card';
  const badge = document.createElement('div');
  badge.className = 'splash-badge';
  badge.id = 'splash-updated-title';
  // The version is isolated, so it reads the right way round in Arabic and Urdu.
  badge.textContent = t('splash.updated', { version: `⁨${APP_VERSION}⁩` });
  const label = document.createElement('div');
  label.className = 'splash-news-label';
  label.textContent = t('whatsNew.title');
  const list = document.createElement('ul');
  list.className = 'splash-news';
  list.id = 'splash-updated-lines';
  // The changelog is written in English only.
  list.lang = 'en';
  const lines = splashHighlights(changelog.find((v) => v.version === APP_VERSION));
  for (const line of lines) {
    const li = document.createElement('li');
    li.dir = 'auto';
    li.textContent = line;
    list.append(li);
  }
  const go = document.createElement('button');
  go.type = 'button';
  go.className = 'btn btn-primary splash-continue';
  go.textContent = t('splash.continue');
  if (lines.length > 0) card.append(badge, label, list, go);
  else card.append(badge, go);
  inner.append(card);

  const before = document.activeElement instanceof HTMLElement ? document.activeElement : null;
  const timers: number[] = [];
  let leaveTimer = 0;
  let closed = false;
  const fadeMs = reduced ? UPDATE_FADE_REDUCED : UPDATE_FADE;
  const close = (): void => {
    if (closed) return;
    closed = true;
    for (const id of timers) window.clearTimeout(id);
    window.clearTimeout(leaveTimer);
    document.removeEventListener('keydown', onKey, true);
    overlay.classList.add('is-leaving');
    window.setTimeout(() => {
      overlay.remove();
      if (before && before.isConnected) before.focus({ preventScroll: true });
    }, fadeMs);
  };
  const leaveIn = (ms: number): void => {
    window.clearTimeout(leaveTimer);
    leaveTimer = window.setTimeout(close, ms);
  };
  // Esc skips; Tab stays on Continue while the splash is up.
  const onKey = (e: KeyboardEvent): void => {
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      close();
    } else if (e.key === 'Tab') {
      e.preventDefault();
      go.focus({ preventScroll: true });
    }
  };
  document.addEventListener('keydown', onKey, true);
  // A click closes it, except on the What's new lines, so they can be
  // selected and copied.
  overlay.addEventListener('click', (e) => {
    if (e.target instanceof Element && e.target.closest('.splash-news')) return;
    close();
  });
  // Reading the lines: the splash waits while the pointer is on the card.
  card.addEventListener('pointerenter', () => window.clearTimeout(leaveTimer));
  card.addEventListener('pointerleave', () => { if (!closed) leaveIn(UPDATE_LINGER); });

  document.body.appendChild(overlay);
  // Keys go to the splash from the start, never to a button behind it.
  overlay.tabIndex = -1;
  overlay.focus({ preventScroll: true });
  // The logo starts in the middle: the card's height (and the gap) is
  // taken back, then given up when the beat comes, so the logo moves up.
  const gap = parseFloat(getComputedStyle(inner).rowGap) || 0;
  overlay.style.setProperty('--beat-shift', `${Math.round((card.offsetHeight + gap) / 2)}px`);

  const beat = (): void => {
    overlay.classList.add('is-beat');
    go.focus({ preventScroll: true });
  };
  if (reduced) {
    beat();
    requestAnimationFrame(() => overlay.classList.add('is-playing'));
  } else {
    requestAnimationFrame(() => overlay.classList.add('is-playing'));
    timers.push(window.setTimeout(beat, UPDATE_BEAT_AT));
  }
  leaveIn(UPDATE_LEAVE_AT);
}

/** With game profiles, how long after starting in the tray the first check runs. */
const TRAY_SCAN_DELAY_MS = 60_000;

/** Adds one reading to a series and keeps the last LIVE_POINTS. */
function push(series: number[], value: number): void {
  series.push(value);
  if (series.length > LIVE_POINTS) series.shift();
}

// Live numbers once a second. Real CPU and memory in the app, samples in the
// preview. The status bar and the Home numbers update, without redrawing the page.
// Skipped while the window is hidden or minimised, and while the last reading
// is still on its way, so slow readings never pile up.
let liveInFlight = false;
/** Readings in a row with no graphics card number, before its box goes. */
const MISSES_TO_CLEAR = 2;
let gpuMissed = 0;
let gpuTempMissed = 0;
let ticks = 0;
window.setInterval(() => {
  if (document.hidden || liveInFlight) return;
  const s = getState();
  // Zero-overhead Gaming Mode: no readings at all while a profiled game runs.
  if (isQuiet(s, false)) return;
  ticks += 1;
  if (s.real && ticks % OWN_EVERY === 1) {
    void backend.ownUsage().then((u) => { s.own = u; tickStatus(app, s); }).catch(() => { /* keep the last number */ });
  }
  // System Status adds network, drive space and the program list, only while it shows.
  if (s.route === 'status') readStatus(() => tickStatusPage(app, getState()));
  if (!s.real) {
    nextLive(s.live, s.gameMode);
    tickStatus(app, s);
    if (s.route === 'home') tickHome(app, s);
    return;
  }
  liveInFlight = true;
  backend
    .live()
    .then((r) => {
      push(s.live.cpu, r.cpu);
      push(s.live.ramUsed, r.ramUsedGb);
      s.live.ramTotal = Math.round(r.ramTotalGb);
      // The graphics card boxes show up once Windows has a number for them,
      // and go away when it stops giving one, so an old number never looks
      // live. One missed reading is let pass, so a box doesn't flicker.
      let redraw = false;
      if (typeof r.gpu === 'number') {
        redraw ||= s.live.gpu.length === 0;
        push(s.live.gpu, r.gpu);
        gpuMissed = 0;
      } else if (s.live.gpu.length > 0 && ++gpuMissed >= MISSES_TO_CLEAR) {
        s.live.gpu = [];
        redraw = true;
      }
      if (typeof r.gpuTemp === 'number') {
        redraw ||= s.live.gpuTemp.length === 0;
        push(s.live.gpuTemp, r.gpuTemp);
        gpuTempMissed = 0;
      } else if (s.live.gpuTemp.length > 0 && ++gpuTempMissed >= MISSES_TO_CLEAR) {
        s.live.gpuTemp = [];
        redraw = true;
      }
      if (redraw) update(() => {});
      // CPU heat comes and goes with the monitor app it's borrowed from,
      // so its box shows up and goes away with it.
      if (typeof r.cpuTemp === 'number') {
        const changed = s.live.cpuTemp.length === 0 || s.live.cpuTempFrom !== (r.cpuTempFrom ?? '');
        push(s.live.cpuTemp, r.cpuTemp);
        s.live.cpuTempFrom = r.cpuTempFrom ?? '';
        if (changed) update(() => {});
      } else if (s.live.cpuTemp.length > 0) {
        s.live.cpuTemp = [];
        s.live.cpuTempFrom = '';
        update(() => {});
      }
      tickStatus(app, s);
      if (s.route === 'home') tickHome(app, s);
    })
    .catch(() => { /* skip this second */ })
    .finally(() => { liveInFlight = false; });
}, 1000);
