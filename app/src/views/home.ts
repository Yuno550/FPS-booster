// Home: the one screen most people will ever need.
// Top to bottom it answers: How is my PC? What should I do? Is it working?
// Rule we follow (from Apple's design guide): one main button per screen,
// show the problems first, hide the rest until asked.
import { LOCALE, t } from '../i18n/index.js';
import { isBusy } from '../busy.js';
import type { Tone } from '../components/charts.js';
import { statusMark, toggle } from '../components/controls.js';
import { scoreRing } from '../components/scoreRing.js';
import { isIgnored, isOneDrive, percentChange, plainTitle, scoreLabel, shownFixes, shownScore, temp, timeAgo } from '../format.js';
import { sampleChecks } from '../mock.js';
import { samplePcs } from '../samplePcs.js';
import { icon } from '../icons.js';
import { oneDriveTip } from '../components/oneDriveTip.js';
import { overlayList } from '../components/overlayList.js';
import { bloatRadar } from '../components/bloatRadar.js';
import { html, SafeHtml } from '../ui.js';
import { CLOSE_PCT, presetName, windowsDiffers } from '../compare.js';
import { windowsChangedSinceLastTest } from '../winUpdates.js';
import { smoothLine } from '../components/charts.js';
import type { TextKey } from '../i18n/en.js';
import { fixIdForCheck } from '../seeFix.js';
import type { AppState, BackgroundNoise, Check, Fix, FpsRun, NoiseSource, NoiseSourceId } from '../types.js';
import { fixesThatDoSomething } from './fixes.js';
import { tierOf } from '../fixResults.js';
import { driftBanner, knownGoodPanel } from '../components/drift.js';

interface Stat {
  key: string;
  label: string;
  value: string;
  unit: string;
  series: number[];
  min: number;
  max: number;
  tone: Tone;
}

const last = (arr: number[]) => arr[arr.length - 1];

function stats(s: AppState): Stat[] {
  const { live, settings } = s;
  if (s.real) {
    // The real app reads CPU, memory and, where Windows has them, graphics
    // card use and heat. CPU heat has no safe source in Windows, so it only
    // shows while HWiNFO or LibreHardwareMonitor is open, named after it.
    const total = live.ramTotal || 1;
    return [
      { key: 'cpu', label: t('home.stat.cpu'), value: live.cpu.length ? `${Math.round(last(live.cpu))}` : '–', unit: '%', series: live.cpu, min: 0, max: 100, tone: 'blue' },
      ...(live.gpu.length
        ? [{ key: 'gpu', label: t('home.stat.gpu'), value: `${Math.round(last(live.gpu))}`, unit: '%', series: live.gpu, min: 0, max: 100, tone: 'blue' } as Stat]
        : []),
      { key: 'ram', label: t('home.stat.ram'), value: live.ramUsed.length ? last(live.ramUsed).toFixed(1) : '–', unit: live.ramTotal ? t('home.stat.ramOf', { total: live.ramTotal }) : '', series: live.ramUsed, min: 0, max: total, tone: 'blue' },
      ...(live.gpuTemp.length
        ? [{ key: 'gputemp', label: t('home.stat.gpuTemp'), value: temp(last(live.gpuTemp), settings.tempUnit), unit: '', series: live.gpuTemp, min: 30, max: 95, tone: 'orange' } as Stat]
        : []),
      ...(live.cpuTemp.length
        ? [{ key: 'temp', label: t('home.stat.cpuTemp'), value: temp(last(live.cpuTemp), settings.tempUnit), unit: live.cpuTempFrom ? t('home.stat.from', { source: live.cpuTempFrom }) : '', series: live.cpuTemp, min: 30, max: 95, tone: 'orange' } as Stat]
        : []),
    ];
  }
  return [
    { key: 'cpu', label: t('home.stat.cpu'), value: `${Math.round(last(live.cpu))}`, unit: '%', series: live.cpu, min: 0, max: 100, tone: 'blue' },
    { key: 'gpu', label: t('home.stat.gpu'), value: `${Math.round(last(live.gpu))}`, unit: '%', series: live.gpu, min: 0, max: 100, tone: 'blue' },
    { key: 'ram', label: t('home.stat.ram'), value: last(live.ramUsed).toFixed(1), unit: t('home.stat.ramOf', { total: live.ramTotal }), series: live.ramUsed, min: 0, max: live.ramTotal, tone: 'blue' },
    { key: 'temp', label: t('home.stat.cpuTemp'), value: temp(last(live.cpuTemp), settings.tempUnit), unit: '', series: live.cpuTemp, min: 30, max: 95, tone: 'orange' },
  ];
}

/** A live number with a small bar, in the live card on the right of the hero. */
function meter(c: Stat): SafeHtml {
  const v = c.series.length ? c.series[c.series.length - 1] : 0;
  const pct = Math.round(Math.max(0, Math.min(100, ((v - c.min) / ((c.max - c.min) || 1)) * 100)));
  return html`
    <span class="meter">
      <span class="meter-label">${c.label}</span>
      <span class="meter-bar" aria-hidden="true"><span class="meter-fill tone-${c.tone}" data-bar="${c.key}" data-x="${pct}" data-xk="meter-${c.key}"></span></span>
      <span class="meter-value"><span data-live="${c.key}">${c.value}</span><span class="meter-unit">${c.unit}</span></span>
    </span>`;
}

/** One check: what it found, how it was read and, on rows worth a look,
 *  a reversible Ignore. */
function checkRow(c: Check, fixes: Fix[], ignored = false): SafeHtml {
  const canIgnore = ignored || c.status === 'bad' || c.status === 'warn' || c.status === 'unknown';
  const problem = !ignored && (c.status === 'bad' || c.status === 'warn');
  const plainKey = problem ? plainTitle(c.area) : undefined;
  const plain = plainKey ? t(plainKey) : '';
  const fixId = ignored ? null : fixIdForCheck(c.area, c.tip, fixes);
  return html`
    <li class="row ${ignored ? 'row-ignored' : ''}">
      <div class="row-text">
        <p class="row-title">${plain || c.area}</p>
        <p class="row-sub">${(c.tip ?? c.detail).replace(FIX_AVAILABLE, '')}</p>
      </div>
      ${c.source ? howChecked(c.source) : ''}
      ${problem ? impactTag(c.penalty) : statusMark(c.status)}
      ${fixId
        ? html`<button class="link row-seefix" data-action="seeFix" data-arg="${fixId}" data-key="seefix-${c.area}"
            aria-label="${t('home.seeFixLabel', { area: plain || c.area })}">${t('home.seeFix')}</button>`
        : ''}
      ${canIgnore
        ? html`<button class="link row-ignore" data-action="toggleIgnoreCheck" data-arg="${c.area}" data-key="ignore-${c.area}"
            aria-label="${ignored ? t('home.stopIgnoringLabel', { area: c.area }) : t('home.ignoreLabel', { area: c.area })}">${ignored ? t('home.stopIgnoring') : t('home.ignore')}</button>`
        : ''}
    </li>`;
}

/** "How we checked" folded behind a small (i) button, so the rows stay calm.
 *  The text is always in the page, so screen readers and Find still reach it. */
function howChecked(source: string): SafeHtml {
  return html`
    <details class="how-check">
      <summary class="info-btn" title="${t('home.howCheckedShow')}">${icon('info')}<span class="sr-only">${t('home.howCheckedShow')}</span></summary>
      <p class="row-note">${t('home.howChecked', { source })}</p>
    </details>`;
}

/** Big, some or small difference, from the points the check takes off the
 *  score, so nobody has to read a number. */
export function impactLevel(penalty: number): 'big' | 'some' | 'small' {
  return penalty >= 8 ? 'big' : penalty >= 4 ? 'some' : 'small';
}

function impactTag(penalty: number): SafeHtml {
  const level = impactLevel(penalty);
  const key: TextKey = level === 'big' ? 'home.impact.big' : level === 'some' ? 'home.impact.some' : 'home.impact.small';
  return html`<span class="tag impact impact-${level}">${t(key)}</span>`;
}

// The check text comes from the Rust side in English, and ends like this when
// the Fixes screen has a fix for it. A match pattern, not shown text.
const FIX_AVAILABLE = ' (fix available)';

/** The problems Home lists: bad or warn, ignored ones left out, worst first. */
function problemsOf(s: AppState) {
  return s.scan.found
    .filter((c) => !isIgnored(s, c) && (c.status === 'bad' || c.status === 'warn'))
    .sort((a, b) => b.penalty - a.penalty);
}

/** The Safe-tier fixes the Fixes screen picks for you, by its own rule (so
 *  "Startup apps" with no app ticked isn't counted), so the two screens agree.
 *  Never an Optional or Advanced one. */
function safeFixes(s: AppState) {
  return fixesThatDoSomething(shownFixes(s)).filter((f) => tierOf(f) === 'safe');
}

/** The top of Home: the score, one line, and one big button. Changes with the check. */
function hero(s: AppState): SafeHtml {
  const { phase, found } = s.scan;
  const score = phase === 'idle' ? null : shownScore(s);
  // The score is drawn as the hawk's eye, big enough for the eye to read.
  const ring = html`<div class="hero-ring ${phase === 'running' ? 'is-dim' : ''}">${scoreRing(score, 152, phase === 'running')}</div>`;

  if (phase === 'idle') {
    return html`
      <header class="page-head hero">
        ${ring}
        <div class="head-text">
          <h1>${t('home.idle.title')}</h1>
          <p class="lead">${t('home.idle.lead')}</p>
          <div class="hero-actions">
            <button class="btn btn-primary btn-big" data-action="startScan" data-key="home-scan" ${isBusy(s) ? html`aria-disabled="true"` : ''}>${t('home.scan')}</button>
          </div>
        </div>
        ${liveCard(s)}
      </header>`;
  }

  if (phase === 'running') {
    // The real check runs in one go on the Rust side, so there's no "4 of 14" to show.
    // The list the preview walks: the chosen sample PC's, or the desktop's.
    const list = samplePcs[s.samplePc]?.checks ?? sampleChecks;
    const total = list.length;
    const current = list[Math.min(found.length, total - 1)];
    const pct = Math.round((found.length / total) * 100);
    return html`
      <header class="page-head hero">
        ${ring}
        <div class="head-text">
          <h1>${t('home.running.title')}</h1>
          <p class="lead">${s.real
            ? t('home.running.real')
            : t('home.running.sample', { area: current.area, done: found.length, total })}</p>
          ${s.real
            ? html`<div class="progress progress-busy" role="progressbar" aria-label="${t('home.running.label')}"><span></span></div>`
            : html`<div class="progress" role="progressbar" aria-label="${t('home.running.progress')}" aria-valuemin="0" aria-valuemax="100" aria-valuenow="${pct}"><span data-w="${pct}"></span></div>`}
        </div>
        ${liveCard(s)}
      </header>`;
  }

  const n = safeFixes(s).length;
  // With no safe fix left, "set up well" only when no problem is left either.
  const left = problemsOf(s).length;
  const title = n > 0 ? t('home.hero.title') : left > 0 ? t('home.hero.safeDone') : t('home.hero.good');
  const lead = n === 1 ? t('home.hero.leadOne')
    : n > 1 ? t('home.hero.leadMany', { n })
    : left === 1 ? t('home.hero.leftOne')
    : left > 1 ? t('home.hero.leftMany', { n: left })
    : t('home.hero.leadNone');
  return html`
    <header class="page-head hero">
      ${ring}
      <div class="head-text">
        <h1>${title}</h1>
        <p class="lead">${lead}</p>
        <div class="hero-actions">
          ${n > 0
            ? html`<button class="btn btn-primary btn-big" data-action="go" data-arg="fixes" data-key="home-fixes">${n === 1 ? t('home.hero.fixOne') : t('home.hero.fixMany', { n })}</button>`
            : html`<button class="btn btn-primary btn-big" data-action="go" data-arg="results" data-key="home-test">${t('home.step.testGo')}</button>`}
          <button class="btn" data-action="startScan" data-key="home-scan" ${isBusy(s) ? html`aria-disabled="true"` : ''}>${t('home.scanAgain')}</button>
        </div>
        <p class="hint">${scoreLabel(score ?? 0)} · ${s.lastScan.date ? t('home.score.last', { when: timeAgo(s.lastScan.date) }) : t('home.score.never')}</p>
      </div>
      ${liveCard(s)}
    </header>`;
}

/** Check, Fix, Test a game: what's done and what comes next. */
function steps(s: AppState): SafeHtml {
  const checked = s.scan.phase === 'done';
  const safeCount = safeFixes(s).length;
  const fixed = checked && safeCount === 0;
  const runs = s.fpsRuns.length;
  const tested = runs > 0;
  // Step 3 counts as done only after the fixes: a test from before them isn't
  // the "after" yet, so it stays pending while step 2 is next.
  const step =(n: number, title: string, sub: string, done: boolean, next: boolean, action: SafeHtml = html``) => html`
    <li class="step ${done ? 'is-done' : next ? 'is-next' : ''}">
      <span class="step-n" aria-hidden="true">${done ? '✓' : String(n)}</span>
      <div class="step-text">
        <p class="step-title">${title}${done || next ? html`<span class="sr-only">, ${done ? t('home.step.done') : t('home.step.next')}</span>` : ''}</p>
        <p class="step-sub">${sub}</p>
      </div>
      ${action}
    </li>`;
  return html`
    <ol class="steps home-steps" aria-label="${t('home.steps')}">
      ${step(1, t('home.step.check'), checked && s.lastScan.date ? t('home.step.checkDone', { when: timeAgo(s.lastScan.date) }) : t('home.step.checkTodo'), checked, !checked)}
      ${step(2, t('home.step.fix'), fixed ? t('home.step.fixDone') : t('home.step.fixTodo'), fixed, checked && !fixed,
        checked && !fixed
          ? html`<button class="btn btn-small" data-action="go" data-arg="fixes" data-key="home-step-fix">${safeCount === 1 ? t('home.step.fixGoOne') : t('home.step.fixGo', { n: safeCount })}</button>`
          : html``)}
      ${step(3, t('home.step.test'), tested ? (runs === 1 ? t('home.step.testDoneOne') : t('home.step.testDone', { n: runs })) : t('home.step.testTodo'), fixed && tested, fixed && !tested,
        html`<button class="btn btn-small" data-action="go" data-arg="results" data-key="home-step-test">${t('home.step.testGo')}</button>`)}
    </ol>`;
}

/** One line of live numbers, under More details. */
/** Live CPU, memory and, where Windows reports them, graphics card use and
 *  heat, in a small card on the right of the hero. Only real readings show. */
function liveCard(s: AppState): SafeHtml {
  return html`
    <section class="hero-live" aria-label="${t('home.strip')}">
      ${stats(s).map(meter)}
    </section>`;
}

function gameModeCard(s: AppState): SafeHtml {
  return html`
    <article class="card">
      <div class="card-top">
        <p class="card-title" id="gm-label">${t('home.gm.title')}</p>
        ${toggle({ on: s.gameMode, label: t('home.gm.title'), action: 'toggleGameMode', key: 'gm', busy: s.real && isBusy(s) })}
      </div>
      <p class="card-value">${s.gameMode ? t('home.gm.on') : t('home.gm.off')}</p>
      <p class="card-sub">${gameModeText(s)}</p>
    </article>`;
}

/** GPU presets, saying which one is on or which we suggest. */
function presetCard(s: AppState): SafeHtml {
  const p = s.presets;
  const name = (id: string | undefined) => (id && p?.presets.some((c) => c.id === id) ? presetName(id) : undefined);
  const on = name(p?.applied);
  const pick = name(p?.recommended);
  return html`
    <article class="card">
      <p class="card-title">${t('home.preset.title')}</p>
      <p class="card-value">${on ?? pick ?? t('home.preset.none')}</p>
      <p class="card-sub">${!p
        ? t('home.preset.scanFirst')
        : t(on ? 'home.preset.on' : pick ? 'home.preset.suggested' : 'home.preset.for', { gpu: p.gpu })}</p>
      <div class="card-actions">
        <button class="btn btn-small" data-action="go" data-arg="presets" data-key="home-presets">${t('home.preset.open')}</button>
      </div>
    </article>`;
}

/** The runs that feed the Before & After card, oldest first: every test of
 *  the most recent game tested twice or more, so one test of a new game
 *  doesn't hide a real comparison. With no game tested twice, the latest
 *  test alone. Real tests in the app, sample ones in the browser preview,
 *  which says so. */
export function beforeAfterRuns(s: AppState) {
  const runs = s.fpsRuns;
  for (let i = runs.length - 1; i >= 0; i--) {
    const same = runs.filter((r) => r.game === runs[i].game);
    if (same.length > 1) return same;
  }
  return runs.length ? [runs[runs.length - 1]] : [];
}

/** The line's points: at most 12, always starting at the first test, the
 *  one the card compares against. */
export function linePoints(runs: FpsRun[]): number[] {
  const kept = runs.length > 12 ? [runs[0], ...runs.slice(-11)] : runs;
  return kept.map((r) => r.avgFps);
}

/** Before & After FPS: the first test of a game next to the latest one, with
 *  a line through every test in between. Only measured numbers, never a guess. */
function resultsCard(s: AppState): SafeHtml {
  const runs = beforeAfterRuns(s);
  const see = html`<button class="btn btn-small" data-action="go" data-arg="results" data-key="home-results">${t('home.results.see')}</button>`;
  if (runs.length === 0) {
    return html`
      <article class="card card-fps card-fps-empty">
        <p class="card-title">${t('home.results.title')}</p>
        <p class="card-value fps-empty">${t('home.results.empty')}</p>
        <p class="card-sub">${t('home.results.emptySub')}</p>
        <div class="card-actions">
          <button class="btn btn-small" data-action="go" data-arg="results" data-key="home-results">${t('home.results.test')}</button>
        </div>
      </article>`;
  }
  const first = runs[0];
  const latest = runs[runs.length - 1];
  // Windows updated since the newest test: a quiet line, never a test by itself.
  const changed = windowsChangedSinceLastTest(s.fpsRuns, s.pc.windows);
  // Frame generation in only one of the two: its made-up frames aren't a gain.
  const unfair = runs.length > 1 && (first.frameGen === 'seen') !== (latest.frameGen === 'seen');
  // On in both: the fps the game made itself, as Compare judges it.
  const rendered = runs.length > 1 && first.frameGen === 'seen' && latest.frameGen === 'seen' &&
    first.renderedFps !== undefined && latest.renderedFps !== undefined;
  const fpsOf = (r: FpsRun) => (rendered ? r.renderedFps ?? r.avgFps : r.avgFps);
  const before = Math.round(fpsOf(first));
  const after = Math.round(fpsOf(latest));
  const compare = runs.length > 1 && fpsOf(first) > 0 && !unfair;
  // From the measured numbers, as the Results screen does; rounded only to show.
  const pct = compare ? ((fpsOf(latest) - fpsOf(first)) / fpsOf(first)) * 100 : 0;
  const tone = Math.abs(pct) < CLOSE_PCT ? 'same' : pct > 0 ? 'up' : 'down';
  const toneText = tone === 'up' ? t('home.results.up') : tone === 'down' ? t('home.results.down') : t('home.results.same');
  const caption = unfair
    ? t('home.results.frameGen', { game: latest.game })
    : !compare
    ? t('home.results.latest', { game: latest.game })
    : rendered ? t('home.results.rendered', { game: latest.game })
    : s.real ? t('home.results.compare', { game: latest.game }) : t('home.results.sample', { game: latest.game });
  return html`
    <article class="card card-fps">
      <div class="card-top">
        <p class="card-title">${t('home.results.title')}</p>
        ${compare ? html`<span class="fps-badge fps-${tone}"><span class="sr-only">${toneText}: </span>${percentChange(fpsOf(first), fpsOf(latest))}</span>` : ''}
      </div>
      <p class="card-value fps-value">${compare
        ? html`<span class="fps-before">${before}</span> <span class="card-arrow" aria-hidden="true">→</span><span class="sr-only">${t('home.results.to')}</span> <span class="fps-after">${after}</span> <span class="card-unit">${t('unit.fps')}</span>`
        : html`<span class="fps-after">${after}</span> <span class="card-unit">${t('unit.fps')}</span>`}</p>
      <p class="card-sub">${caption}</p>
      ${compare && windowsDiffers(first, latest) ? html`<p class="card-sub fps-windows-between">${t('home.results.windows', { a: first.tags!.windows!, b: latest.tags!.windows! })}</p>` : ''}
      ${changed ? html`<p class="card-sub fps-windows">${t('winup.testAgain', { game: changed.game, from: changed.from, to: changed.to })}</p>` : ''}
      ${compare ? html`<div class="fps-line">${smoothLine(linePoints(runs), 'fps-line')}</div>` : ''}
      <div class="card-actions">${see}</div>
    </article>`;
}

function gameModeText(s: AppState): string {
  if (!s.real) {
    if (s.gameMode) return t('home.gm.sampleOn');
    return s.gameModeNote || t('home.gm.sampleOff');
  }
  if (s.busy === 'gameMode') return t('home.gm.switching');
  if (s.gameModeNote) return s.gameModeNote;
  return s.gameMode
    ? t('home.gm.onReal')
    : offText(s);
}

function offText(s: AppState): string {
  const { gameModePowerPlan: plan, gameModeCalmApps: calm, gameModeStopWallpaper: wall } = s.settings;
  if (plan && calm) return t('home.gm.offBoth');
  if (plan) return t('home.gm.offPlan');
  if (calm) return t('home.gm.offCalm');
  if (wall) return t('home.gm.offWallpaper');
  return t('home.gm.offNone');
}

const SOURCE_TITLE: Record<NoiseSourceId, TextKey> = {
  widgets: 'home.noise.src.widgets',
  cloud: 'home.noise.src.cloud',
  storeApps: 'home.noise.src.storeApps',
  tips: 'home.noise.src.tips',
  overlays: 'home.noise.src.overlays',
  rgb: 'home.noise.src.rgb',
};

const SOURCE_WHY: Record<NoiseSourceId, TextKey> = {
  widgets: 'home.noise.why.widgets',
  cloud: 'home.noise.why.cloud',
  storeApps: 'home.noise.why.storeApps',
  tips: 'home.noise.why.tips',
  overlays: 'home.noise.why.overlays',
  rgb: 'home.noise.why.rgb',
};

/** One noise source: what it is, what's running, and a fix or "info only".
 *  Overlays also list each overlay with where to turn it off. */
function sourceRow(x: NoiseSource, n: BackgroundNoise): SafeHtml {
  // Widgets already off, but web views still running: other apps use them too.
  const why = x.id === 'widgets' && !x.fix ? t('home.noise.why.webviews') : t(SOURCE_WHY[x.id] ?? 'home.noise.why.cloud');
  return html`
    <li class="row">
      <div class="row-text">
        <p class="row-title">${t(SOURCE_TITLE[x.id] ?? 'home.noise.src.cloud')}</p>
        <p class="row-sub">${why}</p>
        ${x.apps.length ? html`<p class="row-meta">${t('home.noise.running', { apps: x.apps.join(', ') })}</p>` : ''}
        ${x.id === 'rgb' && x.apps.length >= 2 ? html`<p class="row-note">${t('home.noise.rgbCount', { n: x.apps.length })}</p>` : ''}
        ${x.id === 'cloud' && x.apps.some(isOneDrive) ? oneDriveTip('home') : ''}
        ${x.id === 'overlays' ? overlayList(n.overlays) : ''}
      </div>
      ${x.fix
        ? html`<button class="btn btn-small" data-action="go" data-arg="fixes" data-key="noise-${x.id}" aria-label="${t('home.noise.seeFixFor', { name: t(SOURCE_TITLE[x.id] ?? 'home.noise.src.cloud') })}">${t('home.noise.seeFix')}</button>`
        : html`<span class="tag">${t('home.noise.info')}</span>`}
    </li>`;
}

/** "Background noise" on the right of Home: what runs besides Windows, the
 *  programs using the most memory with a bar each, read only. Nothing on it
 *  closes or changes a program. Fixes live on the Fixes screen. */
function noiseCard(s: AppState, more: boolean): SafeHtml {
  const n = s.noise;
  if (!n || s.scan.phase !== 'done') return html``;
  const lead = n.count === null
    ? t('home.noise.unread')
    : n.count === 1 ? t('home.noise.countOne') : t('home.noise.count', { n: n.count });
  const most = Math.max(1, ...n.top.map((a) => a.ramMb));
  return html`
    <section class="card side-panel noise-card" aria-labelledby="noise-title">
      <div class="card-top">
        <h2 class="group-title" id="noise-title">${t('home.noise.title')}</h2>
      </div>
      <p class="card-sub">${lead}</p>
      ${n.top.length
        ? html`<ul class="app-bars stagger" aria-label="${t('home.noise.top')}">
            ${n.top.map((a) => html`
              <li class="app-bar">
                <span class="app-name">${a.name}</span>
                <span class="app-value">${t('home.noise.app', { ram: a.ramMb.toLocaleString(LOCALE), cpu: a.cpu.toFixed(1) })}</span>
                <span class="app-track" aria-hidden="true"><span class="app-fill" data-x="${Math.max(2, Math.round((a.ramMb / most) * 100))}" data-xk="app-${a.name}"></span></span>
              </li>`)}
          </ul>`
        : ''}
      ${more ? '' : html`<button class="link noise-more" data-action="toggleHomeMore" data-key="home-noise-more" aria-controls="more-body" aria-expanded="false">${t('home.noise.more')}</button>`}
    </section>`;
}

/** What can wake up in the background, overlays and preinstalled apps: the
 *  longer part of Background noise, under More details. */
function noiseSources(s: AppState): SafeHtml {
  const n = s.noise;
  if (!n || s.scan.phase !== 'done') return html``;
  return html`
    <section class="group" aria-labelledby="noise-sources-title">
      <h3 class="group-sub" id="noise-sources-title">${t('home.noise.sources')}</h3>
      <ul class="list stagger">
        ${n.sources.length
          ? n.sources.map((x) => sourceRow(x, n))
          : html`<li class="row"><div class="row-text"><p class="row-title">${t('home.noise.quiet')}</p></div></li>`}
      </ul>
      ${bloatRadar(n.bloat)}
    </section>`;
}

/** After a crash or power cut with Game mode on, its changes are still in
 *  place. This offers to put them back. */
/** A newer TweakHawk was found (by the once-a-day check or Check now). */
function updateBanner(s: AppState): SafeHtml {
  const u = s.update;
  if (!u.offer || u.dismissed || (u.phase !== 'available' && u.phase !== 'installing')) return html``;
  return html`
    <div class="callout callout-wrap callout-blue" role="note" aria-labelledby="update-text">
      ${icon('info')}
      <p id="update-text">${t('home.update.text', { version: u.offer.version })}</p>
      <div class="callout-actions">
        <button class="btn btn-primary" data-action="showUpdates" data-key="update-see">${t('home.update.see')}</button>
        <button class="btn" data-action="dismissUpdate" data-key="update-later">${t('home.update.later')}</button>
      </div>
    </div>`;
}

/** TweakHawk was updated since the last start. */
function updatedBanner(s: AppState): SafeHtml {
  if (!s.updatedTo) return html``;
  return html`
    <div class="callout callout-wrap callout-blue" role="note" aria-labelledby="updated-text">
      ${icon('info')}
      <p id="updated-text">${t('home.updated.text', { version: s.updatedTo })}</p>
      <div class="callout-actions">
        <button class="btn btn-primary" data-action="openWhatsNew" data-key="updated-see">${t('home.updated.see')}</button>
        <button class="btn" data-action="dismissUpdated" data-key="updated-close">${t('home.updated.close')}</button>
      </div>
    </div>`;
}

function recoveryBanner(s: AppState): SafeHtml {
  if (!s.needsRecovery) return html``;
  const busy = isBusy(s);
  return html`
    <div class="callout callout-wrap" role="note" aria-labelledby="recover-text">
      ${icon('info')}
      <p id="recover-text">${t('home.recover.text')}</p>
      <div class="callout-actions">
        <button class="btn btn-primary" data-action="recoverGameMode" data-key="recover" ${busy ? html`aria-disabled="true"` : ''}>${s.busy === 'gameMode' ? t('home.recover.putting') : t('home.recover.put')}</button>
        <button class="btn" data-action="dismissRecovery" data-key="recover-keep">${t('home.recover.keep')}</button>
      </div>
    </div>`;
}

/** Home lists the biggest problems first and folds the rest, so it stays short. */
const TOP_PROBLEMS = 5;

export function renderHome(s: AppState): SafeHtml {
  const found = s.scan.found.filter((c) => !isIgnored(s, c));
  const ignored = s.scan.found.filter((c) => isIgnored(s, c));
  const problems = problemsOf(s);
  // "Couldn't verify" isn't a problem, but it isn't a pass either, so it stays in view.
  const unsure = found.filter((c) => c.status === 'unknown');
  const passed = found.filter((c) => !problems.includes(c) && !unsure.includes(c));
  const results = resultsCard(s);
  const done = s.scan.phase === 'done';
  const more = s.showHomeMore;

  return html`
    ${hero(s)}
    ${recoveryBanner(s)}
    ${updatedBanner(s)}
    ${updateBanner(s)}
    ${driftBanner(s)}
    ${steps(s)}

    <div class="bento">
      <section class="card bento-main" aria-labelledby="found-title">
        <div class="card-top">
          <h2 class="group-title" id="found-title">${t('home.slow')}</h2>
          ${done && problems.length > 0
            ? html`<span class="count-pill">${problems.length === 1 ? t('home.issueOne') : t('home.issueMany', { n: problems.length })}</span>`
            : ''}
        </div>
        <ul class="list issue-list stagger">
          ${(s.showAllProblems ? problems : problems.slice(0, TOP_PROBLEMS)).map((c) => checkRow(c, s.fixes))}
          ${done && problems.length === 0
            ? html`<li class="row"><div class="row-text"><p class="row-title">${t('home.allGood.title')}</p><p class="row-sub">${t('home.allGood.sub')}</p></div></li>`
            : ''}
          ${s.scan.phase === 'idle'
            ? html`<li class="row"><div class="row-text"><p class="row-title">${t('home.none.title')}</p><p class="row-sub">${t('home.none.sub')}</p></div></li>`
            : ''}
          ${s.scan.phase === 'running'
            ? html`<li class="row row-loading" aria-hidden="true"><span class="skeleton"></span><span class="skeleton skeleton-short"></span></li>`
            : ''}
          ${done ? unsure.map((c) => checkRow(c, s.fixes)) : ''}
        </ul>
        ${problems.length > TOP_PROBLEMS
          ? html`<button class="link problems-more" data-action="toggleAllProblems" data-key="home-problems" aria-expanded="${String(s.showAllProblems)}">${s.showAllProblems
              ? t('home.problemsFewer')
              : t('home.problemsMore', { n: problems.length - TOP_PROBLEMS })}</button>`
          : ''}
      </section>
      <div class="bento-side">
        ${noiseCard(s, more)}
        ${results}
      </div>
    </div>

    <section class="cards cards-2" aria-label="${t('home.quick')}">
      ${gameModeCard(s)}
      ${presetCard(s)}
    </section>

    <section class="group home-more" aria-labelledby="more-title">
      <h2 class="group-title" id="more-title">
        <button class="more-toggle" data-action="toggleHomeMore" data-key="home-details" aria-expanded="${String(more)}" aria-controls="more-body">
          ${icon('chevron', more ? 'more-icon is-open' : 'more-icon')}${more ? t('home.moreHide') : t('home.more')}
        </button>
      </h2>
      ${more ? html`
        <div id="more-body">
          ${noiseSources(s)}
          ${done && passed.length > 0
            ? html`<section class="group" aria-labelledby="passed-title">
                <div class="group-head">
                  <h3 class="group-sub" id="passed-title">${t('home.found')}</h3>
                  <button class="link" data-action="toggleAllChecks" data-key="home-more" aria-expanded="${String(s.showAllChecks)}">
                    ${s.showAllChecks ? t('home.hidePassed') : (passed.length === 1 ? t('home.showPassed1') : t('home.showPassed', { n: passed.length }))}
                  </button>
                </div>
                ${s.showAllChecks ? html`<ul class="list">${passed.map((c) => checkRow(c, s.fixes))}</ul>` : ''}
              </section>`
            : ''}
          ${done && ignored.length > 0
            ? html`<h3 class="group-sub" id="ignored-title">${t('home.ignoredTitle', { n: ignored.length })}</h3>
                <p class="group-note">${t('home.ignoredNote')}</p>
                <ul class="list" aria-labelledby="ignored-title">${ignored.map((c) => checkRow(c, s.fixes, true))}</ul>`
            : ''}
          ${knownGoodPanel(s)}
        </div>` : ''}
    </section>`;
}

/**
 * Runs once a second. It only swaps the live numbers and bars instead
 * of redrawing the page, so focus and scroll stay put and nothing flickers.
 */
export function tickHome(root: HTMLElement, s: AppState): void {
  for (const c of stats(s)) {
    const value = root.querySelector(`[data-live="${c.key}"]`);
    if (value) value.textContent = c.value;
    const unit = value?.nextElementSibling;
    if (unit) unit.textContent = c.unit;
    const bar = root.querySelector<HTMLElement>(`[data-bar="${c.key}"]`);
    const v = c.series.length ? c.series[c.series.length - 1] : 0;
    // Scaled, not resized: the graphics card eases it without a new layout.
    if (bar) {
      const pct = Math.round(Math.max(0, Math.min(100, ((v - c.min) / ((c.max - c.min) || 1)) * 100)));
      bar.dataset.x = String(pct);
      bar.style.transform = `scaleX(${pct / 100})`;
    }
  }
}
