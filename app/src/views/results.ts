// Results: did the fixes help? Two answers on one screen.
//   1. Before and after fps for a game you pick.
//   2. Your score over time.
// Two numbers matter for fps:
//   Average fps = how smooth it is most of the time.
//   1% low      = the worst moments. Higher means less stutter.
import { frameTimeChart, trendChart } from '../components/charts.js';
import { dateTime, percentChange, shortDate } from '../format.js';
import { frameTimes } from '../mock.js';
import { html, SafeHtml } from '../ui.js';
import type { AppState } from '../types.js';

function bigCompare(label: string, before: number, after: number): SafeHtml {
  return html`
    <div class="compare">
      <p class="stat-label">${label}</p>
      <p class="compare-nums"><span class="before">${before}</span><span class="arrow" aria-hidden="true">→</span><span>${after}</span><span class="stat-unit"> fps</span></p>
      <span class="delta">${percentChange(before, after)}</span>
    </div>`;
}

export function renderResults(s: AppState): SafeHtml {
  const game = s.games[s.bench.game];
  const running = s.bench.phase === 'running';
  const scans = [...s.history].reverse(); // newest first

  return html`
    <header class="page-head">
      <h1>Results</h1>
      <p class="lead">What the fixes did to your games, and how your score changed.</p>
    </header>

    <section class="group" aria-labelledby="ba-title">
      <div class="group-head">
        <h2 class="group-title" id="ba-title">Before and after</h2>
        <button class="btn btn-small" data-action="runBench" data-key="bench-run" ${running ? html`aria-disabled="true"` : ''}>
          ${running ? 'Testing…' : 'Test again'}
        </button>
      </div>
      <div class="pills" role="group" aria-label="Pick a game">
        ${s.games.map((g, i) => html`
          <button class="pill ${i === s.bench.game ? 'is-active' : ''}" aria-pressed="${String(i === s.bench.game)}"
            data-action="pickGame" data-arg="${i}" data-key="game-${i}">${g.game}</button>`)}
      </div>
      <div class="panel">
        ${running
          ? html`
            <div class="bench-running" aria-live="polite">
              <p>Recording ${game.game}. The sample takes 5 seconds, a real test about a minute.</p>
              <div class="progress"><span data-w="${s.bench.progress}"></span></div>
            </div>`
          : ''}
        <div class="compare-row">
          ${bigCompare('Average', game.before.avg, game.after.avg)}
          ${bigCompare('Worst moments (1% low)', game.before.low1, game.after.low1)}
        </div>
        <div class="chart-head">
          <p class="row-sub">Time per frame in ${game.game}. Lower and flatter is smoother.</p>
          <div class="legend">
            <span><span class="swatch swatch-before"></span>Before</span>
            <span><span class="swatch swatch-after"></span>After</span>
          </div>
        </div>
        ${frameTimeChart(frameTimes(game, 'before'), frameTimes(game, 'after'))}
      </div>
      <p class="group-note">Sample numbers. Real fps tests aren't built yet.</p>
    </section>

    <section class="group" aria-labelledby="games-title">
      <h2 class="group-title" id="games-title">All games</h2>
      <ul class="list">
        ${s.games.map((g) => html`
          <li class="row">
            <div class="row-text"><p class="row-title">${g.game}</p></div>
            <p class="row-value"><span class="muted">${g.before.avg} →</span> ${g.after.avg} fps</p>
            <span class="delta">${percentChange(g.before.avg, g.after.avg)}</span>
          </li>`)}
      </ul>
    </section>

    <section class="group" aria-labelledby="trend-title">
      <h2 class="group-title" id="trend-title">Score over time</h2>
      ${scans.length === 0
        ? html`<p class="group-note">No checks yet. Your score shows here after the first one.</p>`
        : html`<div class="panel">${trendChart(s.history.map((h) => h.score), s.history.map((h) => shortDate(h.date)))}</div>`}
      <ul class="list">
        ${scans.map((h, i) => {
          const prev = scans[i + 1];
          const diff = prev ? h.score - prev.score : 0;
          return html`
            <li class="row">
              <div class="row-text">
                <p class="row-title">${h.note}</p>
                <p class="row-sub">${dateTime(h.date)}${h.fixesApplied > 0 ? ` · ${h.fixesApplied} ${h.fixesApplied === 1 ? 'fix' : 'fixes'} applied` : ''}</p>
              </div>
              <p class="row-value">${h.score}</p>
              ${prev
                ? html`<span class="delta ${diff < 0 ? 'delta-down' : ''}">${diff >= 0 ? `+${diff}` : `${diff}`}</span>`
                : html`<span class="delta delta-none">First</span>`}
            </li>`;
        })}
      </ul>
    </section>`;
}
