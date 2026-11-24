// Home screen: PC score, Game mode, live stats, before/after and top fixes.
import { scoreRing } from '../components/scoreRing.js';
import { sparkline, Tone } from '../components/charts.js';
import { riskBadge } from '../components/controls.js';
import { percentChange, scoreLabel, temp, timeAgo } from '../format.js';
import { icon, IconName } from '../icons.js';
import { html, SafeHtml } from '../ui.js';
import type { AppState } from '../types.js';

interface StatCard {
  key: string;
  label: string;
  icon: IconName;
  value: string;
  unit: string;
  sub: string;
  series: number[];
  min: number;
  max: number;
  tone: Tone;
}

const last = (arr: number[]) => arr[arr.length - 1];

/** Builds the numbers for the four live cards from the current state. */
function statCards(s: AppState): StatCard[] {
  const { live, settings } = s;
  const ram = last(live.ramUsed);
  return [
    { key: 'cpu', label: 'CPU usage', icon: 'cpu', value: `${Math.round(last(live.cpu))}`, unit: '%', sub: s.pc.cpu, series: live.cpu, min: 0, max: 100, tone: 'blue' },
    { key: 'gpu', label: 'GPU usage', icon: 'gpu', value: `${Math.round(last(live.gpu))}`, unit: '%', sub: s.pc.gpu, series: live.gpu, min: 0, max: 100, tone: 'pink' },
    { key: 'ram', label: 'RAM in use', icon: 'ram', value: ram.toFixed(1), unit: ` / ${live.ramTotal} GB`, sub: `${Math.round((ram / live.ramTotal) * 100)}% used`, series: live.ramUsed, min: 0, max: live.ramTotal, tone: 'blue' },
    { key: 'temp', label: 'Temperatures', icon: 'temp', value: temp(last(live.cpuTemp), settings.tempUnit), unit: ' CPU', sub: `GPU ${temp(last(live.gpuTemp), settings.tempUnit)}`, series: live.cpuTemp, min: 30, max: 95, tone: 'orange' },
  ];
}

function statCard(c: StatCard): SafeHtml {
  return html`
    <article class="card stat" aria-label="${c.label}">
      <div class="stat-head"><span class="stat-icon stat-icon-${c.tone}">${icon(c.icon)}</span>${c.label}</div>
      <p class="stat-value"><span data-live="${c.key}">${c.value}</span><span class="unit" data-live="${c.key}-unit">${c.unit}</span></p>
      <div class="spark" data-spark="${c.key}">${sparkline(c.series, c.min, c.max, c.tone, `spark-${c.key}`)}</div>
      <p class="small muted truncate" data-live="${c.key}-sub">${c.sub}</p>
    </article>`;
}

export function renderDashboard(s: AppState): SafeHtml {
  const score = s.lastScan.score;
  const todo = s.fixes.filter((f) => !f.infoOnly && f.gain > 0);
  const possibleGain = Math.min(100 - score, todo.reduce((sum, f) => sum + f.gain, 0));
  const topFixes = [...s.fixes].sort((a, b) => b.gain - a.gain).slice(0, 3);

  const avg = (k: 'before' | 'after') => Math.round(s.games.reduce((sum, g) => sum + g[k].avg, 0) / s.games.length);
  const beforeAvg = avg('before');
  const afterAvg = avg('after');

  return html`
    <div class="dash">
      <article class="card hero" aria-labelledby="score-title">
        <div class="hero-glow" aria-hidden="true"></div>
        ${scoreRing(score, 208)}
        <div class="hero-text">
          <p class="eyebrow" id="score-title">Your PC score</p>
          <h2 class="hero-title">${scoreLabel(score)}</h2>
          <p class="muted">${todo.length} fixes could add about <strong class="text-orange">${possibleGain} points</strong>.
            Last scan ${timeAgo(s.lastScan.date)}.</p>
          <div class="row gap">
            <button class="btn btn-primary" data-action="go" data-arg="scan" data-key="dash-scan">${icon('scan')}Scan now</button>
            <button class="btn btn-ghost" data-action="go" data-arg="fixes" data-key="dash-fixes">See fixes${icon('arrowRight')}</button>
          </div>
        </div>
      </article>

      <article class="card gamemode ${s.gameMode ? 'is-on' : ''}" aria-labelledby="gm-title">
        <p class="eyebrow" id="gm-title">One click boost</p>
        <button class="gm-button" role="switch" aria-checked="${String(s.gameMode)}" aria-describedby="gm-desc"
          data-action="toggleGameMode" data-key="gm">
          <span class="gm-orb">${icon('bolt')}</span>
          <span class="gm-text"><span class="gm-label">Game mode</span><span class="gm-state">${s.gameMode ? 'On' : 'Off'}</span></span>
        </button>
        <p class="small muted" id="gm-desc">${s.gameMode
          ? 'Sample: 4 background apps paused and High performance power plan on. Click again to put everything back.'
          : 'Pauses background apps and switches to High performance while you play. Click again to undo.'}</p>
      </article>

      <section class="stats" aria-label="Live stats">${statCards(s).map(statCard)}</section>

      <article class="card bench-mini">
        <div class="card-head">
          <h3>Before and after</h3>
          <button class="link-btn" data-action="go" data-arg="benchmark">Details${icon('arrowRight')}</button>
        </div>
        <div class="ba-row">
          <div><p class="small muted">Before</p><p class="ba-num muted-num">${beforeAvg}<span> fps</span></p></div>
          <span class="ba-arrow" aria-hidden="true">${icon('arrowRight')}</span>
          <div><p class="small muted">After</p><p class="ba-num gradient-text">${afterAvg}<span> fps</span></p></div>
          <span class="chip chip-up">${icon('arrowUp')}${percentChange(beforeAvg, afterAvg)}</span>
        </div>
        <p class="small muted">Average across ${s.games.length} games (sample numbers).</p>
      </article>

      <article class="card top-fixes">
        <div class="card-head">
          <h3>Biggest fixes</h3>
          <button class="link-btn" data-action="go" data-arg="fixes">All fixes${icon('arrowRight')}</button>
        </div>
        <ul class="plain-list">
          ${topFixes.map((f) => html`
            <li class="mini-fix">
              <span class="mini-gain">+${f.gain}</span>
              <span class="mini-title">${f.title}</span>
              ${riskBadge(f.risk)}
            </li>`)}
        </ul>
      </article>

      <article class="card specs">
        <div class="card-head"><h3>This PC</h3></div>
        <dl class="spec-list">
          <div><dt>${icon('monitor')}</dt><dd>${s.pc.os}</dd></div>
          <div><dt>${icon('cpu')}</dt><dd>${s.pc.cpu}</dd></div>
          <div><dt>${icon('gpu')}</dt><dd>${s.pc.gpu}</dd></div>
          <div><dt>${icon('ram')}</dt><dd>${s.pc.ram}</dd></div>
        </dl>
      </article>
    </div>`;
}

/**
 * Runs once a second. Instead of redrawing the whole page (which would move
 * keyboard focus and flicker), it only swaps the numbers and sparklines.
 */
export function tickDashboard(root: HTMLElement, s: AppState): void {
  for (const c of statCards(s)) {
    const set = (sel: string, text: string) => {
      const el = root.querySelector(`[data-live="${sel}"]`);
      if (el) el.textContent = text;
    };
    set(c.key, c.value);
    set(`${c.key}-unit`, c.unit);
    set(`${c.key}-sub`, c.sub);
    const spark = root.querySelector(`[data-spark="${c.key}"]`);
    if (spark) spark.innerHTML = sparkline(c.series, c.min, c.max, c.tone, `spark-${c.key}`).value;
  }
}
