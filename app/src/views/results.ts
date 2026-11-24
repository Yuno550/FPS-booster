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
import type { AppState, FpsRun } from '../types.js';

function bigCompare(label: string, before: number, after: number): SafeHtml {
  return html`
    <div class="compare">
      <p class="stat-label">${label}</p>
      <p class="compare-nums"><span class="before">${before}</span><span class="arrow" aria-hidden="true">→</span><span>${after}</span><span class="stat-unit"> fps</span></p>
      <span class="delta">${percentChange(before, after)}</span>
    </div>`;
}

const PRESENTMON_PAGE = 'https://github.com/GameTechDev/PresentMon/releases';

/** The real fps test, with Intel's PresentMon. Only works in the Windows app. */
function fpsTest(s: AppState): SafeHtml {
  const pm = s.presentMon;
  const running = s.fpsTest === 'running';
  if (!s.real) {
    return html`
      <section class="group" aria-labelledby="fps-title">
        <h2 class="group-title" id="fps-title">Real fps test</h2>
        <p class="group-note">In the Windows app, this records your own game with Intel's free PresentMon tool and saves the average and worst 1% here, so you can compare before and after fixes.</p>
      </section>`;
  }
  if (!pm?.found) {
    return html`
      <section class="group" aria-labelledby="fps-title">
        <h2 class="group-title" id="fps-title">Real fps test</h2>
        <div class="panel">
          <p>FrameForge measures fps with Intel's free PresentMon tool. FrameForge doesn't download anything, so it's a one-time setup:</p>
          <ol class="steps">
            <li>On Intel's PresentMon releases page, download the file named like PresentMon-2.x.x-x64.exe: <span class="mono">${PRESENTMON_PAGE}</span></li>
            <li>Open FrameForge's tools folder and put that file in it.</li>
            <li>Press Check again.</li>
          </ol>
          <div class="field-row">
            <button class="btn" data-action="openToolsFolder" data-key="fps-folder">Open tools folder</button>
            <button class="btn" data-action="checkPresentMon" data-key="fps-recheck">Check again</button>
          </div>
        </div>
      </section>`;
  }
  return html`
    <section class="group" aria-labelledby="fps-title">
      <h2 class="group-title" id="fps-title">Real fps test</h2>
      <p class="group-note">Start the game and get into a match or level. Then run the test and keep playing until it's done. Run it once before fixes and once after.</p>
      <div class="pills" role="group" aria-label="How long to record">
        ${[30, 60, 120].map((n) => html`
          <button class="pill ${s.drafts.fpsSeconds === n ? 'is-active' : ''}" aria-pressed="${String(s.drafts.fpsSeconds === n)}"
            data-action="setFpsSeconds" data-arg="${n}" data-key="fps-secs-${n}">${n} seconds</button>`)}
      </div>
      <div class="field-row">
        <input class="field" type="text" placeholder="Game file name, like cs2.exe" aria-label="Game file name"
          value="${s.drafts.fpsGame}" data-model="fpsGame" data-enter="runFpsTest" data-key="fps-game" spellcheck="false" autocomplete="off">
        <button class="btn btn-primary" data-action="runFpsTest" data-key="fps-run" ${running ? html`aria-disabled="true"` : ''}>
          ${running ? 'Recording…' : 'Run test'}</button>
      </div>
      ${running ? html`<p class="group-note" aria-live="polite">Recording ${s.drafts.fpsSeconds} seconds. Keep the game in front.</p>` : ''}
      <p class="group-note">Using ${pm.found}. It needs FrameForge to run as administrator, or your account in the Performance Log Users group.</p>
    </section>
    ${fpsRuns(s.fpsRuns)}`;
}

function fpsRuns(runs: FpsRun[]): SafeHtml {
  if (runs.length === 0) return html``;
  const latest = runs[runs.length - 1];
  const sameGame = runs.filter((r) => r.game === latest.game);
  const first = sameGame[0];
  return html`
    ${sameGame.length > 1 ? html`
      <section class="group" aria-labelledby="fps-compare-title">
        <h2 class="group-title" id="fps-compare-title">${latest.game}: first test and latest</h2>
        <div class="panel"><div class="compare-row">
          ${bigCompare('Average', Math.round(first.avgFps), Math.round(latest.avgFps))}
          ${bigCompare('Worst moments (1% low)', Math.round(first.low1Fps), Math.round(latest.low1Fps))}
        </div></div>
      </section>` : ''}
    <section class="group" aria-labelledby="fps-runs-title">
      <h2 class="group-title" id="fps-runs-title">Your tests</h2>
      <ul class="list">
        ${[...runs].reverse().map((r) => html`
          <li class="row">
            <div class="row-text">
              <p class="row-title">${r.game}</p>
              <p class="row-sub">${dateTime(r.date)} · ${Math.round(r.seconds)} s · worst 1% ${Math.round(r.low1Fps)} fps</p>
            </div>
            <p class="row-value">${Math.round(r.avgFps)} fps</p>
          </li>`)}
      </ul>
    </section>`;
}

export function renderResults(s: AppState): SafeHtml {
  const game = s.games[s.bench.game];
  const running = s.bench.phase === 'running';
  const scans = [...s.history].reverse(); // newest first

  return html`
    <header class="page-head">
      <div class="head-text">
        <h1>Results</h1>
        <p class="lead">What the fixes did to your games, and how your score changed.</p>
      </div>
    </header>

    ${fpsTest(s)}

    ${s.real ? '' : html`<section class="group" aria-labelledby="ba-title">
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
      <p class="group-note">Sample numbers, to show how results look.</p>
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
    </section>`}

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
