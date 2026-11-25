// Home: the one screen most people will ever need.
// Top to bottom it answers: How is my PC? What should I do? Is it working?
// Rule we follow (from Apple's design guide): one main button per screen,
// show the problems first, hide the rest until asked.
import { isBusy } from '../busy.js';
import type { Tone } from '../components/charts.js';
import { statusMark, toggle } from '../components/controls.js';
import { scoreRing } from '../components/scoreRing.js';
import { percentChange, scoreLabel, temp, timeAgo } from '../format.js';
import { sampleChecks } from '../mock.js';
import { icon } from '../icons.js';
import { html, SafeHtml } from '../ui.js';
import type { AppState, Check } from '../types.js';
import { fixesThatDoSomething } from './fixes.js';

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
      { key: 'cpu', label: 'CPU', value: live.cpu.length ? `${Math.round(last(live.cpu))}` : '–', unit: '%', series: live.cpu, min: 0, max: 100, tone: 'blue' },
      ...(live.gpu.length
        ? [{ key: 'gpu', label: 'Graphics card', value: `${Math.round(last(live.gpu))}`, unit: '%', series: live.gpu, min: 0, max: 100, tone: 'blue' } as Stat]
        : []),
      { key: 'ram', label: 'Memory', value: live.ramUsed.length ? last(live.ramUsed).toFixed(1) : '–', unit: live.ramTotal ? ` of ${live.ramTotal} GB` : '', series: live.ramUsed, min: 0, max: total, tone: 'blue' },
      ...(live.gpuTemp.length
        ? [{ key: 'gputemp', label: 'Graphics card heat', value: temp(last(live.gpuTemp), settings.tempUnit), unit: '', series: live.gpuTemp, min: 30, max: 95, tone: 'orange' } as Stat]
        : []),
      ...(live.cpuTemp.length
        ? [{ key: 'temp', label: 'CPU heat', value: temp(last(live.cpuTemp), settings.tempUnit), unit: live.cpuTempFrom ? ` from ${live.cpuTempFrom}` : '', series: live.cpuTemp, min: 30, max: 95, tone: 'orange' } as Stat]
        : []),
    ];
  }
  return [
    { key: 'cpu', label: 'CPU', value: `${Math.round(last(live.cpu))}`, unit: '%', series: live.cpu, min: 0, max: 100, tone: 'blue' },
    { key: 'gpu', label: 'Graphics card', value: `${Math.round(last(live.gpu))}`, unit: '%', series: live.gpu, min: 0, max: 100, tone: 'blue' },
    { key: 'ram', label: 'Memory', value: last(live.ramUsed).toFixed(1), unit: ` of ${live.ramTotal} GB`, series: live.ramUsed, min: 0, max: live.ramTotal, tone: 'blue' },
    { key: 'temp', label: 'CPU heat', value: temp(last(live.cpuTemp), settings.tempUnit), unit: '', series: live.cpuTemp, min: 30, max: 95, tone: 'orange' },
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

function checkRow(c: Check): SafeHtml {
  return html`
    <li class="row">
      <div class="row-text">
        <p class="row-title">${c.area}</p>
        <p class="row-sub">${(c.tip ?? c.detail).replace(' (fix available)', '')}</p>
      </div>
      ${statusMark(c.status)}
    </li>`;
}

/** Title, one line under it, and the buttons on the right. Changes with the check. */
function head(s: AppState): SafeHtml {
  const { phase, found } = s.scan;
  const score = s.lastScan.score;

  if (phase === 'idle') {
    return html`
      <header class="page-head">
        <div class="head-text">
          <h1>Let's check your PC</h1>
          <p class="lead">It takes a few seconds and only reads settings.</p>
        </div>
        <div class="head-actions">
          <button class="btn btn-primary" data-action="startScan" data-key="home-scan">Check my PC</button>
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
          <h1>Checking your PC</h1>
          <p class="lead">${s.real
            ? 'Reading power, graphics, memory, startup apps and storage. Nothing on your PC changes.'
            : `Looking at ${current.area.toLowerCase()}. ${found.length} of ${total} done. Nothing on your PC changes.`}</p>
          ${s.real
            ? html`<div class="progress progress-busy" role="progressbar" aria-label="Checking your PC"><span></span></div>`
            : html`<div class="progress" role="progressbar" aria-label="Check progress" aria-valuemin="0" aria-valuemax="100" aria-valuenow="${pct}"><span data-w="${pct}"></span></div>`}
        </div>
      </header>`;
  }

  // The safe fixes the Fixes screen picks for you, by its own rule (so
  // "Startup apps" with no app ticked isn't counted), so the two screens agree.
  const recommended = fixesThatDoSomething(s.fixes).filter((f) => f.risk === 'safe' && !f.trial);
  const gain = Math.min(100 - score, recommended.reduce((sum, f) => sum + f.gain, 0));
  return html`
    <header class="page-head">
      <div class="head-text">
        <h1>${scoreLabel(score)}</h1>
        <p class="lead">${recommended.length > 0
          ? `${recommended.length} safe ${recommended.length === 1 ? 'fix' : 'fixes'} could add about ${gain} points.`
          : 'Nothing left to fix right now.'}</p>
      </div>
      <div class="head-actions">
        <button class="btn" data-action="startScan" data-key="home-scan">Check again</button>
        ${recommended.length > 0 ? html`<button class="btn btn-primary" data-action="go" data-arg="fixes" data-key="home-fixes">See fixes</button>` : ''}
      </div>
    </header>`;
}

/** One line of chips and live numbers under the title. */
function strip(s: AppState, problems: Check[]): SafeHtml {
  const chip = s.scan.phase !== 'done'
    ? ''
    : problems.length === 0
      ? html`<span class="chip chip-good"><span class="dot" aria-hidden="true"></span>Nothing slowing you down</span>`
      : html`<span class="chip chip-warn"><span class="dot" aria-hidden="true"></span>${problems.length} ${problems.length === 1 ? 'thing' : 'things'} to look at</span>`;
  return html`
    <section class="strip" aria-label="Right now">
      ${chip}
      ${stats(s).map(meter)}
    </section>`;
}

function scoreCard(s: AppState): SafeHtml {
  const { phase } = s.scan;
  const score = phase === 'idle' ? null : s.lastScan.score;
  return html`
    <article class="card score-card">
      <p class="card-title">PC score</p>
      <div class="card-ring ${phase === 'running' ? 'is-dim' : ''}">${scoreRing(score, 120)}</div>
      <p class="card-foot hint">${phase === 'running'
        ? 'This only reads settings.'
        : s.lastScan.date ? `Last checked ${timeAgo(s.lastScan.date)}` : 'Not checked yet'}</p>
    </article>`;
}

function gameModeCard(s: AppState): SafeHtml {
  return html`
    <article class="card">
      <div class="card-top">
        <p class="card-title" id="gm-label">Game mode</p>
        ${toggle({ on: s.gameMode, label: 'Game mode', action: 'toggleGameMode', key: 'gm', busy: s.real && isBusy(s) })}
      </div>
      <p class="card-value">${s.gameMode ? 'On' : 'Off'}</p>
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
      <p class="card-title">GPU preset</p>
      <p class="card-value">${on ?? pick ?? 'Not picked'}</p>
      <p class="card-sub">${!p
        ? 'Check your PC first, so FrameForge knows your graphics card.'
        : on ? `On for your ${p.gpu}` : pick ? `Suggested for your ${p.gpu}` : `Settings for your ${p.gpu}`}</p>
      <div class="card-actions">
        <button class="btn btn-small" data-action="go" data-arg="presets" data-key="home-presets">Open presets</button>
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
        <p class="card-title">Before and after</p>
        <p class="card-value">${compare
          ? html`${before} <span class="card-arrow" aria-hidden="true">→</span><span class="sr-only"> to </span> ${after} <span class="card-unit">fps</span>
            <span class="delta">${percentChange(before, after)}</span>`
          : html`${after} <span class="card-unit">fps</span>`}</p>
        <p class="card-sub">${compare ? `${latest.game}, first test and latest` : `${latest.game}, your latest test`}</p>
        <div class="card-actions">
          <button class="btn btn-small" data-action="go" data-arg="results" data-key="home-results">See results</button>
        </div>
      </article>`;
  }
  const avg = (k: 'before' | 'after') => Math.round(s.games.reduce((sum, g) => sum + g[k].avg, 0) / s.games.length);
  return html`
    <article class="card">
      <p class="card-title">Before and after</p>
      <p class="card-value">${avg('before')} <span class="card-arrow" aria-hidden="true">→</span><span class="sr-only"> to </span> ${avg('after')} <span class="card-unit">fps</span>
        <span class="delta">${percentChange(avg('before'), avg('after'))}</span></p>
      <p class="card-sub">Average of ${s.games.length} games (sample numbers)</p>
      <div class="card-actions">
        <button class="btn btn-small" data-action="go" data-arg="results" data-key="home-results">See results</button>
      </div>
    </article>`;
}

function gameModeText(s: AppState): string {
  if (!s.real) {
    return s.gameMode
      ? 'On. Using High performance while you play. 4 background apps run in efficiency mode (sample).'
      : 'Turn on before you play. Uses the fastest power plan and calms background apps. Turn off to put it all back.';
  }
  if (s.busy === 'gameMode') return 'Switching…';
  if (s.gameModeNote) return s.gameModeNote;
  return s.gameMode
    ? 'On. FrameForge puts everything back when you turn it off.'
    : offText(s);
}

function offText(s: AppState): string {
  const { gameModePowerPlan: plan, gameModeCalmApps: calm } = s.settings;
  if (plan && calm) return 'Turn on before you play. Uses the fastest power plan and calms background apps, and puts both back when you turn it off.';
  if (plan) return 'Turn on before you play. Switches to the fastest power plan, and back when you turn it off.';
  if (calm) return 'Turn on before you play. Calms background apps, and puts them back when you turn it off.';
  return 'Both Game mode switches are off in Settings.';
}

/** After a crash or power cut with Game mode on, its changes are still in
 *  place. This offers to put them back. */
function recoveryBanner(s: AppState): SafeHtml {
  if (!s.needsRecovery) return html``;
  const busy = isBusy(s);
  return html`
    <div class="callout callout-wrap" role="note" aria-labelledby="recover-text">
      ${icon('info')}
      <p id="recover-text">FrameForge closed last time without turning Game mode off, maybe after a crash or a power cut. Your power plan and background apps may still be changed.</p>
      <div class="callout-actions">
        <button class="btn btn-primary" data-action="recoverGameMode" data-key="recover" ${busy ? html`aria-disabled="true"` : ''}>${s.busy === 'gameMode' ? 'Putting back…' : 'Put it all back'}</button>
        <button class="btn" data-action="dismissRecovery" data-key="recover-keep">Keep Game mode on</button>
      </div>
    </div>`;
}

export function renderHome(s: AppState): SafeHtml {
  const found = s.scan.found;
  const problems = found.filter((c) => c.status === 'bad' || c.status === 'warn').sort((a, b) => b.penalty - a.penalty);
  const passed = found.filter((c) => !problems.includes(c));
  const results = resultsCard(s);

  return html`
    ${head(s)}
    ${recoveryBanner(s)}
    ${strip(s, problems)}

    <section class="cards ${results.value ? '' : 'cards-3'}" aria-label="At a glance">
      ${scoreCard(s)}
      ${gameModeCard(s)}
      ${presetCard(s)}
      ${results}
    </section>

    <section class="group" aria-labelledby="found-title">
      <div class="group-head">
        <h2 class="group-title" id="found-title">What we found</h2>
        ${s.scan.phase === 'done' && passed.length > 0
          ? html`<button class="link" data-action="toggleAllChecks" data-key="home-more" aria-expanded="${String(s.showAllChecks)}">
              ${s.showAllChecks ? 'Hide the checks that passed' : `Show ${passed.length} checks that passed`}
            </button>`
          : ''}
      </div>
      <ul class="list">
        ${problems.map(checkRow)}
        ${s.scan.phase === 'done' && problems.length === 0
          ? html`<li class="row"><div class="row-text"><p class="row-title">Nothing is slowing your games</p><p class="row-sub">Check again after big Windows updates.</p></div></li>`
          : ''}
        ${s.scan.phase === 'idle'
          ? html`<li class="row"><div class="row-text"><p class="row-title">Nothing checked yet</p><p class="row-sub">Press Check my PC. It only reads settings.</p></div></li>`
          : ''}
        ${s.scan.phase === 'running'
          ? html`<li class="row row-loading" aria-hidden="true"><span class="skeleton"></span><span class="skeleton skeleton-short"></span></li>`
          : ''}
        ${s.showAllChecks ? passed.map(checkRow) : ''}
      </ul>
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
    if (bar) bar.style.width = `${Math.round(Math.max(0, Math.min(100, ((v - c.min) / ((c.max - c.min) || 1)) * 100)))}%`;
  }
}
