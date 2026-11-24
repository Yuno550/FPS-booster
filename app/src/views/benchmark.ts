// Before and after: compares fps from before the fixes with after.
// Two numbers matter most:
//   Average fps = how smooth it is most of the time.
//   1% low      = the worst moments. A low 1% low means stutter you can feel.
import { frameTimeChart } from '../components/charts.js';
import { percentChange } from '../format.js';
import { icon } from '../icons.js';
import { frameTimes } from '../mock.js';
import { html, SafeHtml } from '../ui.js';
import type { AppState } from '../types.js';

function compareTile(label: string, before: number, after: number, unit: string, lowerIsBetter = false): SafeHtml {
  const better = lowerIsBetter ? after < before : after > before;
  return html`
    <article class="card compare">
      <p class="eyebrow">${label}</p>
      <div class="compare-nums">
        <span class="muted-num">${before}${unit}</span>
        <span class="ba-arrow" aria-hidden="true">${icon('arrowRight')}</span>
        <span class="compare-after">${after}${unit}</span>
      </div>
      <span class="chip ${better ? 'chip-up' : 'chip-down'}">${percentChange(before, after)}</span>
    </article>`;
}

export function renderBenchmark(s: AppState): SafeHtml {
  const game = s.games[s.bench.game];
  const maxFps = Math.max(...s.games.map((g) => g.after.avg));
  const ftBefore = frameTimes(game, 'before');
  const ftAfter = frameTimes(game, 'after');
  const avgMs = (arr: number[]) => +(arr.reduce((a, b) => a + b, 0) / arr.length).toFixed(1);

  return html`
    <div class="bench">
      <div class="bench-top">
        <div class="segmented wrap" role="group" aria-label="Pick a game">
          ${s.games.map((g, i) => html`
            <button class="seg ${i === s.bench.game ? 'is-active' : ''}" aria-pressed="${String(i === s.bench.game)}"
              data-action="pickGame" data-arg="${i}" data-key="game-${i}">${g.game}</button>`)}
        </div>
        <button class="btn btn-primary" data-action="runBench" data-key="bench-run" ${s.bench.phase === 'running' ? html`aria-disabled="true"` : ''}>
          ${icon('play')}${s.bench.phase === 'running' ? 'Testing…' : 'Run fps test'}
        </button>
      </div>

      ${s.bench.phase === 'running'
        ? html`
          <div class="card bench-running" aria-live="polite">
            <p>Recording ${game.game}… <span class="muted">(the sample test takes 5 seconds, a real one will take about 60)</span></p>
            <div class="progress"><span data-w="${s.bench.progress}"></span></div>
          </div>`
        : ''}

      <div class="compare-row">
        ${compareTile('Average fps', game.before.avg, game.after.avg, '')}
        ${compareTile('1% low fps', game.before.low1, game.after.low1, '')}
        ${compareTile('Frame time', avgMs(ftBefore), avgMs(ftAfter), ' ms', true)}
      </div>

      <article class="card">
        <div class="card-head">
          <h3>Frame time in ${game.game}</h3>
          <div class="legend">
            <span class="legend-item"><span class="swatch swatch-before"></span>Before</span>
            <span class="legend-item"><span class="swatch swatch-after"></span>After</span>
          </div>
        </div>
        <p class="small muted">How long each frame took. Lower is faster, and fewer spikes means less stutter.</p>
        ${frameTimeChart(ftBefore, ftAfter)}
      </article>

      <article class="card">
        <div class="card-head"><h3>All games: average fps</h3></div>
        <ul class="bars">
          ${s.games.map((g) => html`
            <li class="bar-row">
              <span class="bar-label">${g.game}</span>
              <div class="bar-pair">
                <div class="bar bar-before" data-w="${(g.before.avg / maxFps) * 100}"><span>${g.before.avg}</span></div>
                <div class="bar bar-after" data-w="${(g.after.avg / maxFps) * 100}"><span>${g.after.avg}</span></div>
              </div>
              <span class="chip chip-up">${percentChange(g.before.avg, g.after.avg)}</span>
            </li>`)}
        </ul>
        <p class="small muted">Sample numbers. Real fps capture gets added with the fixes.</p>
      </article>
    </div>`;
}
