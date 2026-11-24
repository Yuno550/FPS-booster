// Home: the one screen most people will ever need.
// Top to bottom it answers: How is my PC? What should I do? Is it working?
// Rule we follow (from Apple's design guide): one main button per screen,
// show the problems first, hide the rest until asked.
import { sparkline, Tone } from '../components/charts.js';
import { statusMark, toggle } from '../components/controls.js';
import { scoreRing } from '../components/scoreRing.js';
import { percentChange, scoreLabel, temp, timeAgo } from '../format.js';
import { icon } from '../icons.js';
import { sampleChecks } from '../mock.js';
import { html, SafeHtml } from '../ui.js';
import type { AppState, Check } from '../types.js';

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
    // The real app reads CPU and memory. Graphics card use and heat aren't built yet.
    const total = live.ramTotal || 1;
    return [
      { key: 'cpu', label: 'CPU', value: live.cpu.length ? `${Math.round(last(live.cpu))}` : '–', unit: '%', series: live.cpu, min: 0, max: 100, tone: 'blue' },
      { key: 'ram', label: 'Memory', value: live.ramUsed.length ? last(live.ramUsed).toFixed(1) : '–', unit: live.ramTotal ? ` of ${live.ramTotal} GB` : '', series: live.ramUsed, min: 0, max: total, tone: 'blue' },
    ];
  }
  return [
    { key: 'cpu', label: 'CPU', value: `${Math.round(last(live.cpu))}`, unit: '%', series: live.cpu, min: 0, max: 100, tone: 'blue' },
    { key: 'gpu', label: 'Graphics card', value: `${Math.round(last(live.gpu))}`, unit: '%', series: live.gpu, min: 0, max: 100, tone: 'blue' },
    { key: 'ram', label: 'Memory', value: last(live.ramUsed).toFixed(1), unit: ` of ${live.ramTotal} GB`, series: live.ramUsed, min: 0, max: live.ramTotal, tone: 'blue' },
    { key: 'temp', label: 'CPU heat', value: temp(last(live.cpuTemp), settings.tempUnit), unit: '', series: live.cpuTemp, min: 30, max: 95, tone: 'orange' },
  ];
}

function statCell(c: Stat): SafeHtml {
  return html`
    <div class="stat">
      <p class="stat-label">${c.label}</p>
      <p class="stat-value"><span data-live="${c.key}">${c.value}</span><span class="stat-unit">${c.unit}</span></p>
      <div class="spark" data-spark="${c.key}">${sparkline(c.series, c.min, c.max, c.tone, `spark-${c.key}`)}</div>
    </div>`;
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

function hero(s: AppState): SafeHtml {
  const { phase, found } = s.scan;
  const score = s.lastScan.score;

  if (phase === 'idle') {
    return html`
      <section class="hero">
        <div class="hero-ring">${scoreRing(null)}</div>
        <div class="hero-text">
          <h1>Let's check your PC</h1>
          <p class="lead">It takes a few seconds and only reads settings.</p>
          <div class="actions">
            <button class="btn btn-primary" data-action="startScan" data-key="home-scan">Check my PC</button>
          </div>
        </div>
      </section>`;
  }

  if (phase === 'running' && s.real) {
    // The real check runs in one go on the Rust side, so there's no "4 of 14" to show.
    return html`
      <section class="hero" aria-live="polite">
        <div class="hero-ring is-dim">${scoreRing(found.length ? score : null)}</div>
        <div class="hero-text">
          <h1>Checking your PC</h1>
          <p class="lead">Reading power, graphics, memory, startup apps and storage.</p>
          <div class="progress progress-busy" role="progressbar" aria-label="Checking your PC"><span></span></div>
          <p class="hint">This only reads settings. Nothing on your PC changes.</p>
        </div>
      </section>`;
  }

  if (phase === 'running') {
    const total = sampleChecks.length;
    const current = sampleChecks[Math.min(found.length, total - 1)];
    const pct = Math.round((found.length / total) * 100);
    return html`
      <section class="hero" aria-live="polite">
        <div class="hero-ring is-dim">${scoreRing(score)}</div>
        <div class="hero-text">
          <h1>Checking your PC</h1>
          <p class="lead">Looking at ${current.area.toLowerCase()}. ${found.length} of ${total} done.</p>
          <div class="progress" role="progressbar" aria-label="Check progress" aria-valuemin="0" aria-valuemax="100" aria-valuenow="${pct}">
            <span data-w="${pct}"></span>
          </div>
          <p class="hint">This only reads settings. Nothing on your PC changes.</p>
        </div>
      </section>`;
  }

  // Same list the Fixes screen picks for you, so the two screens agree.
  const recommended = s.fixes.filter((f) => f.risk === 'safe' && !f.infoOnly);
  const gain = Math.min(100 - score, recommended.reduce((sum, f) => sum + f.gain, 0));
  return html`
    <section class="hero">
      <div class="hero-ring">${scoreRing(score)}</div>
      <div class="hero-text">
        <h1>${scoreLabel(score)}</h1>
        <p class="lead">${recommended.length > 0
          ? `${recommended.length} safe fixes could add about ${gain} points.`
          : 'Nothing left to fix right now.'}</p>
        <div class="actions">
          <button class="btn btn-primary" data-action="go" data-arg="fixes" data-key="home-fixes">See fixes</button>
          <button class="btn" data-action="startScan" data-key="home-scan">Check again</button>
        </div>
        ${s.lastScan.date ? html`<p class="hint">Last checked ${timeAgo(s.lastScan.date)}</p>` : ''}
      </div>
    </section>`;
}

function gameModeText(s: AppState): string {
  if (!s.real) {
    return s.gameMode
      ? 'On. 4 background apps paused and High performance power plan in use (sample).'
      : 'Turn on before you play. Pauses background apps and uses full CPU speed. Turn off to put it all back.';
  }
  if (s.busy === 'gameMode') return 'Switching…';
  if (s.gameModeNote) return s.gameModeNote;
  return s.gameMode
    ? 'On. Your PC is using its fastest power plan.'
    : 'Turn on before you play. Switches to the fastest power plan, and back when you turn it off.';
}

/** A link to GPU presets, saying which one is on or which we suggest. */
function presetRow(s: AppState): SafeHtml {
  const p = s.presets;
  if (!p) return html``;
  const name = (id: string | undefined) => p.presets.find((c) => c.id === id)?.name;
  const on = name(p.applied);
  const pick = name(p.recommended);
  return html`
    <li>
      <button class="row row-link" data-action="go" data-arg="presets" data-key="home-presets">
        <span class="row-text">
          <span class="row-title">GPU preset</span>
          <span class="row-sub">${on ? `${on} is on for your ${p.gpu}` : pick ? `${pick} suggested for your ${p.gpu}` : `Settings for your ${p.gpu}`}</span>
        </span>
        ${icon('chevron', 'chev')}
      </button>
    </li>`;
}

export function renderHome(s: AppState): SafeHtml {
  const found = s.scan.found;
  const problems = found.filter((c) => c.status === 'bad' || c.status === 'warn').sort((a, b) => b.penalty - a.penalty);
  const passed = found.filter((c) => !problems.includes(c));
  const avg = (k: 'before' | 'after') => Math.round(s.games.reduce((sum, g) => sum + g[k].avg, 0) / s.games.length);

  return html`
    ${hero(s)}

    <section class="group" aria-labelledby="gm-label">
      <ul class="list">
        <li class="row">
          <div class="row-text">
            <p class="row-title" id="gm-label">Game mode</p>
            <p class="row-sub">${gameModeText(s)}</p>
          </div>
          ${toggle({ on: s.gameMode, label: 'Game mode', action: 'toggleGameMode', key: 'gm', disabled: s.busy === 'gameMode' })}
        </li>
        ${presetRow(s)}
      </ul>
    </section>

    <section class="group" aria-labelledby="now-title">
      <h2 class="group-title" id="now-title">Right now</h2>
      <div class="stats ${s.real ? 'stats-2' : ''}">${stats(s).map(statCell)}</div>
    </section>

    <section class="group" aria-labelledby="found-title">
      <h2 class="group-title" id="found-title">What we found</h2>
      <ul class="list">
        ${problems.map(checkRow)}
        ${s.scan.phase === 'done' && problems.length === 0
          ? html`<li class="row"><div class="row-text"><p class="row-title">Nothing is slowing your games</p><p class="row-sub">Check again after big Windows updates.</p></div></li>`
          : ''}
        ${s.scan.phase === 'running'
          ? html`<li class="row row-loading" aria-hidden="true"><span class="skeleton"></span><span class="skeleton skeleton-short"></span></li>`
          : ''}
        ${s.showAllChecks ? passed.map(checkRow) : ''}
        ${s.scan.phase === 'done' && passed.length > 0
          ? html`
            <li class="row row-more">
              <button class="link" data-action="toggleAllChecks" data-key="home-more" aria-expanded="${String(s.showAllChecks)}">
                ${s.showAllChecks ? 'Hide the checks that passed' : `Show ${passed.length} checks that passed`}
              </button>
            </li>`
          : ''}
      </ul>
    </section>

    <section class="group" aria-labelledby="ba-title">
      <h2 class="group-title" id="ba-title">Before and after</h2>
      <ul class="list">
        <li>
          <button class="row row-link" data-action="go" data-arg="results" data-key="home-results">
            <span class="row-text">
              <span class="row-title">${avg('before')} fps before, ${avg('after')} fps after</span>
              <span class="row-sub">Average of ${s.games.length} games (sample numbers)</span>
            </span>
            <span class="delta">${percentChange(avg('before'), avg('after'))}</span>
            ${icon('chevron', 'chev')}
          </button>
        </li>
      </ul>
    </section>`;
}

/**
 * Runs once a second. It only swaps the live numbers and sparklines instead
 * of redrawing the page, so focus and scroll stay put and nothing flickers.
 */
export function tickHome(root: HTMLElement, s: AppState): void {
  for (const c of stats(s)) {
    const value = root.querySelector(`[data-live="${c.key}"]`);
    if (value) value.textContent = c.value;
    const unit = value?.nextElementSibling;
    if (unit) unit.textContent = c.unit;
    const spark = root.querySelector(`[data-spark="${c.key}"]`);
    if (spark) spark.innerHTML = sparkline(c.series, c.min, c.max, c.tone, `spark-${c.key}`).value;
  }
}
