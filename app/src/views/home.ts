// Home: the one screen most people will ever need.
// Top to bottom it answers: How is my PC? What should I do? Is it working?
// Rule we follow (from Apple's design guide): one main button per screen,
// show the problems first, hide the rest until asked.
import { LOCALE, t } from '../i18n/index.js';
import { isBusy } from '../busy.js';
import type { Tone } from '../components/charts.js';
import { statusMark, toggle } from '../components/controls.js';
import { scoreRing } from '../components/scoreRing.js';
import { isIgnored, percentChange, scoreLabel, shownFixes, shownScore, temp, timeAgo } from '../format.js';
import { sampleChecks } from '../mock.js';
import { icon } from '../icons.js';
import { html, SafeHtml } from '../ui.js';
import type { TextKey } from '../i18n/en.js';
import type { AppState, Check, NoiseSource, NoiseSourceId } from '../types.js';
import { fixesThatDoSomething } from './fixes.js';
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

/** A live number with a small bar, in the strip under the title. */
function meter(c: Stat): SafeHtml {
  const v = c.series.length ? c.series[c.series.length - 1] : 0;
  const pct = Math.round(Math.max(0, Math.min(100, ((v - c.min) / ((c.max - c.min) || 1)) * 100)));
  return html`
    <span class="meter">
      <span class="meter-label">${c.label}</span>
      <span class="meter-bar" aria-hidden="true"><span class="meter-fill tone-${c.tone}" data-bar="${c.key}" data-w="${pct}"></span></span>
      <span class="meter-value"><span data-live="${c.key}">${c.value}</span><span class="meter-unit">${c.unit}</span></span>
    </span>`;
}

/** One check: what it found, how it was read and, on rows worth a look,
 *  a reversible Ignore. */
function checkRow(c: Check, ignored = false): SafeHtml {
  const canIgnore = ignored || c.status === 'bad' || c.status === 'warn' || c.status === 'unknown';
  return html`
    <li class="row ${ignored ? 'row-ignored' : ''}">
      <div class="row-text">
        <p class="row-title">${c.area}</p>
        <p class="row-sub">${(c.tip ?? c.detail).replace(FIX_AVAILABLE, '')}</p>
        ${c.source ? html`<p class="row-note">${t('home.howChecked', { source: c.source })}</p>` : ''}
      </div>
      ${statusMark(c.status)}
      ${canIgnore
        ? html`<button class="link row-ignore" data-action="toggleIgnoreCheck" data-arg="${c.area}" data-key="ignore-${c.area}"
            aria-label="${ignored ? t('home.stopIgnoringLabel', { area: c.area }) : t('home.ignoreLabel', { area: c.area })}">${ignored ? t('home.stopIgnoring') : t('home.ignore')}</button>`
        : ''}
    </li>`;
}

// The check text comes from the Rust side in English, and ends like this when
// the Fixes screen has a fix for it. A match pattern, not shown text.
const FIX_AVAILABLE = ' (fix available)';

/** Title, one line under it, and the buttons on the right. Changes with the check. */
function head(s: AppState): SafeHtml {
  const { phase, found } = s.scan;
  const score = shownScore(s);

  if (phase === 'idle') {
    return html`
      <header class="page-head">
        <div class="head-text">
          <h1>${t('home.idle.title')}</h1>
          <p class="lead">${t('home.idle.lead')}</p>
        </div>
        <div class="head-actions">
          <button class="btn btn-primary" data-action="startScan" data-key="home-scan" ${isBusy(s) ? html`aria-disabled="true"` : ''}>${t('home.scan')}</button>
        </div>
      </header>`;
  }

  if (phase === 'running') {
    // The real check runs in one go on the Rust side, so there's no "4 of 14" to show.
    const total = sampleChecks.length;
    const current = sampleChecks[Math.min(found.length, total - 1)];
    const pct = Math.round((found.length / total) * 100);
    return html`
      <header class="page-head">
        <div class="head-text">
          <h1>${t('home.running.title')}</h1>
          <p class="lead">${s.real
            ? t('home.running.real')
            : t('home.running.sample', { area: current.area, done: found.length, total })}</p>
          ${s.real
            ? html`<div class="progress progress-busy" role="progressbar" aria-label="${t('home.running.label')}"><span></span></div>`
            : html`<div class="progress" role="progressbar" aria-label="${t('home.running.progress')}" aria-valuemin="0" aria-valuemax="100" aria-valuenow="${pct}"><span data-w="${pct}"></span></div>`}
        </div>
      </header>`;
  }

  // The safe fixes the Fixes screen picks for you, by its own rule (so
  // "Startup apps" with no app ticked isn't counted), so the two screens agree.
  const recommended = fixesThatDoSomething(shownFixes(s)).filter((f) => f.risk === 'safe' && !f.trial);
  const gain = Math.min(100 - score, recommended.reduce((sum, f) => sum + f.gain, 0));
  return html`
    <header class="page-head">
      <div class="head-text">
        <h1>${scoreLabel(score)}</h1>
        <p class="lead">${recommended.length > 0
          ? recommended.length === 1 ? t('home.done.oneFix', { gain }) : t('home.done.manyFixes', { n: recommended.length, gain })
          : t('home.done.nothing')}</p>
      </div>
      <div class="head-actions">
        <button class="btn" data-action="startScan" data-key="home-scan" ${isBusy(s) ? html`aria-disabled="true"` : ''}>${t('home.scanAgain')}</button>
        ${recommended.length > 0 ? html`<button class="btn btn-primary" data-action="go" data-arg="fixes" data-key="home-fixes">${t('home.seeFixes')}</button>` : ''}
      </div>
    </header>`;
}

/** One line of chips and live numbers under the title. */
function strip(s: AppState, problems: Check[]): SafeHtml {
  const chip = s.scan.phase !== 'done'
    ? ''
    : problems.length === 0
      ? html`<span class="chip chip-good"><span class="dot" aria-hidden="true"></span>${t('home.chip.good')}</span>`
      : html`<span class="chip chip-warn"><span class="dot" aria-hidden="true"></span>${problems.length === 1 ? t('home.chip.one') : t('home.chip.many', { n: problems.length })}</span>`;
  return html`
    <section class="strip" aria-label="${t('home.strip')}">
      ${chip}
      ${stats(s).map(meter)}
    </section>`;
}

function scoreCard(s: AppState): SafeHtml {
  const { phase } = s.scan;
  const score = phase === 'idle' ? null : shownScore(s);
  return html`
    <article class="card score-card">
      <p class="card-title">${t('home.score.title')}</p>
      <div class="card-ring ${phase === 'running' ? 'is-dim' : ''}">${scoreRing(score, 120)}</div>
      <p class="card-foot hint">${phase === 'running'
        ? t('home.score.reading')
        : s.lastScan.date ? t('home.score.last', { when: timeAgo(s.lastScan.date) }) : t('home.score.never')}</p>
    </article>`;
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
  const name = (id: string | undefined) => p?.presets.find((c) => c.id === id)?.name;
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

/** Before and after fps. The real app only shows its own fps tests, never
 *  the sample numbers, so the card is left out until there is one. */
function resultsCard(s: AppState): SafeHtml {
  if (s.real) {
    const latest = s.fpsRuns[s.fpsRuns.length - 1];
    if (!latest) return html``;
    const first = s.fpsRuns.find((r) => r.game === latest.game) ?? latest;
    const before = Math.round(first.avgFps);
    const after = Math.round(latest.avgFps);
    const compare = first !== latest && before > 0;
    return html`
      <article class="card">
        <p class="card-title">${t('home.results.title')}</p>
        <p class="card-value">${compare
          ? html`${before} <span class="card-arrow" aria-hidden="true">→</span><span class="sr-only">${t('home.results.to')}</span> ${after} <span class="card-unit">${t('unit.fps')}</span>
            <span class="delta">${percentChange(before, after)}</span>`
          : html`${after} <span class="card-unit">${t('unit.fps')}</span>`}</p>
        <p class="card-sub">${t(compare ? 'home.results.compare' : 'home.results.latest', { game: latest.game })}</p>
        <div class="card-actions">
          <button class="btn btn-small" data-action="go" data-arg="results" data-key="home-results">${t('home.results.see')}</button>
        </div>
      </article>`;
  }
  const avg = (k: 'before' | 'after') => Math.round(s.games.reduce((sum, g) => sum + g[k].avg, 0) / s.games.length);
  return html`
    <article class="card">
      <p class="card-title">${t('home.results.title')}</p>
      <p class="card-value">${avg('before')} <span class="card-arrow" aria-hidden="true">→</span><span class="sr-only">${t('home.results.to')}</span> ${avg('after')} <span class="card-unit">${t('unit.fps')}</span>
        <span class="delta">${percentChange(avg('before'), avg('after'))}</span></p>
      <p class="card-sub">${t('home.results.sample', { n: s.games.length })}</p>
      <div class="card-actions">
        <button class="btn btn-small" data-action="go" data-arg="results" data-key="home-results">${t('home.results.see')}</button>
      </div>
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
  const { gameModePowerPlan: plan, gameModeCalmApps: calm } = s.settings;
  if (plan && calm) return t('home.gm.offBoth');
  if (plan) return t('home.gm.offPlan');
  if (calm) return t('home.gm.offCalm');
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

/** One noise source: what it is, what's running, and a fix or "info only". */
function sourceRow(x: NoiseSource): SafeHtml {
  // Widgets already off, but web views still running: other apps use them too.
  const why = x.id === 'widgets' && !x.fix ? t('home.noise.why.webviews') : t(SOURCE_WHY[x.id] ?? 'home.noise.why.cloud');
  return html`
    <li class="row">
      <div class="row-text">
        <p class="row-title">${t(SOURCE_TITLE[x.id] ?? 'home.noise.src.cloud')}</p>
        <p class="row-sub">${why}</p>
        ${x.apps.length ? html`<p class="row-meta">${t('home.noise.running', { apps: x.apps.join(', ') })}</p>` : ''}
      </div>
      ${x.fix
        ? html`<button class="btn btn-small" data-action="go" data-arg="fixes" data-key="noise-${x.id}" aria-label="${t('home.noise.seeFixFor', { name: t(SOURCE_TITLE[x.id] ?? 'home.noise.src.cloud') })}">${t('home.noise.seeFix')}</button>`
        : html`<span class="tag">${t('home.noise.info')}</span>`}
    </li>`;
}

/** "Background noise": what runs besides Windows, read only. Nothing on it
 *  closes or changes a program. Fixes live on the Fixes screen. */
function noiseCard(s: AppState): SafeHtml {
  const n = s.noise;
  if (!n || s.scan.phase !== 'done') return html``;
  const lead = n.count === null
    ? t('home.noise.unread')
    : n.count === 1 ? t('home.noise.countOne') : t('home.noise.count', { n: n.count });
  return html`
    <section class="group" aria-labelledby="noise-title">
      <div class="group-head">
        <h2 class="group-title" id="noise-title">${t('home.noise.title')}</h2>
      </div>
      <p class="group-note">${lead}</p>
      ${n.top.length
        ? html`<ul class="list" aria-label="${t('home.noise.top')}">
            ${n.top.map((a) => html`
              <li class="row">
                <div class="row-text"><p class="row-title">${a.name}</p></div>
                <span class="row-value">${t('home.noise.app', { ram: a.ramMb.toLocaleString(LOCALE), cpu: a.cpu.toFixed(1) })}</span>
              </li>`)}
          </ul>`
        : ''}
      <ul class="list" aria-label="${t('home.noise.sources')}">
        ${n.sources.length
          ? n.sources.map(sourceRow)
          : html`<li class="row"><div class="row-text"><p class="row-title">${t('home.noise.quiet')}</p></div></li>`}
      </ul>
    </section>`;
}

/** After a crash or power cut with Game mode on, its changes are still in
 *  place. This offers to put them back. */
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

export function renderHome(s: AppState): SafeHtml {
  const found = s.scan.found.filter((c) => !isIgnored(s, c));
  const ignored = s.scan.found.filter((c) => isIgnored(s, c));
  const problems = found.filter((c) => c.status === 'bad' || c.status === 'warn').sort((a, b) => b.penalty - a.penalty);
  // "Couldn't verify" isn't a problem, but it isn't a pass either, so it stays in view.
  const unsure = found.filter((c) => c.status === 'unknown');
  const passed = found.filter((c) => !problems.includes(c) && !unsure.includes(c));
  const results = resultsCard(s);

  return html`
    ${head(s)}
    ${recoveryBanner(s)}
    ${driftBanner(s)}
    ${strip(s, problems)}

    <section class="cards ${results.value ? '' : 'cards-3'}" aria-label="${t('home.glance')}">
      ${scoreCard(s)}
      ${gameModeCard(s)}
      ${presetCard(s)}
      ${results}
    </section>

    ${noiseCard(s)}

    <section class="group" aria-labelledby="found-title">
      <div class="group-head">
        <h2 class="group-title" id="found-title">${t('home.found')}</h2>
        ${s.scan.phase === 'done' && passed.length > 0
          ? html`<button class="link" data-action="toggleAllChecks" data-key="home-more" aria-expanded="${String(s.showAllChecks)}">
              ${s.showAllChecks ? t('home.hidePassed') : (passed.length === 1 ? t('home.showPassed1') : t('home.showPassed', { n: passed.length }))}
            </button>`
          : ''}
      </div>
      <ul class="list">
        ${problems.map((c) => checkRow(c))}
        ${s.scan.phase === 'done' && problems.length === 0
          ? html`<li class="row"><div class="row-text"><p class="row-title">${t('home.allGood.title')}</p><p class="row-sub">${t('home.allGood.sub')}</p></div></li>`
          : ''}
        ${s.scan.phase === 'idle'
          ? html`<li class="row"><div class="row-text"><p class="row-title">${t('home.none.title')}</p><p class="row-sub">${t('home.none.sub')}</p></div></li>`
          : ''}
        ${s.scan.phase === 'running'
          ? html`<li class="row row-loading" aria-hidden="true"><span class="skeleton"></span><span class="skeleton skeleton-short"></span></li>`
          : ''}
        ${s.scan.phase === 'done' ? unsure.map((c) => checkRow(c)) : ''}
        ${s.showAllChecks ? passed.map((c) => checkRow(c)) : ''}
      </ul>
      ${s.scan.phase === 'done' && ignored.length > 0
        ? html`<h3 class="group-sub" id="ignored-title">${t('home.ignoredTitle', { n: ignored.length })}</h3>
            <p class="group-note">${t('home.ignoredNote')}</p>
            <ul class="list" aria-labelledby="ignored-title">${ignored.map((c) => checkRow(c, true))}</ul>`
        : ''}
    </section>

    ${knownGoodPanel(s)}`;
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
    if (bar) bar.style.width = `${Math.round(Math.max(0, Math.min(100, ((v - c.min) / ((c.max - c.min) || 1)) * 100)))}%`;
  }
}
