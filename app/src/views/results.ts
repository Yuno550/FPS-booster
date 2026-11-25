// Results: did the fixes help? Two answers on one screen.
//   1. Before and after fps for a game you pick.
//   2. Your score over time.
// Two numbers matter for fps:
//   Average fps = how smooth it is most of the time.
//   1% low      = the worst moments. Higher means less stutter.
import { isBusy } from '../busy.js';
import { frameTimeChart, trendChart } from '../components/charts.js';
import { dateTime, percentChange, shortDate } from '../format.js';
import { frameTimes } from '../mock.js';
import { CLOSE_PCT, compareRuns, pickedPair, PRESET_NAMES } from '../compare.js';
import type { Verdict } from '../compare.js';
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
        <p class="group-note">In the Windows app, this records your own game with Intel's free PresentMon tool and saves the average, 1% and 0.1% lows and stutter spikes here, so you can compare two tests side by side.</p>
      </section>
      ${fpsRuns(s)}`;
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
      </section>
      ${fpsRuns(s)}`;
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
        <input class="field" type="text" placeholder="Name (optional), like After Max FPS" aria-label="Name this test"
          value="${s.drafts.fpsName}" data-model="fpsName" data-enter="runFpsTest" data-key="fps-name" maxlength="40" autocomplete="off">
        <button class="btn btn-primary" data-action="runFpsTest" data-key="fps-run" ${isBusy(s) ? html`aria-disabled="true"` : ''}>
          ${running ? 'Recording…' : 'Run test'}</button>
      </div>
      ${running ? html`<p class="group-note">Recording ${s.drafts.fpsSeconds} seconds. Keep the game in front.</p>` : ''}
      <p class="group-note">Using ${pm.found}. It needs FrameForge to run as administrator, or your account in the Performance Log Users group.</p>
    </section>
    ${fpsRuns(s)}`;
}

const VERDICT_TEXT: Record<Verdict, string> = { better: 'Better', worse: 'Worse', close: 'Too close to call', none: 'No number' };

function runOption(r: FpsRun, picked: FpsRun): SafeHtml {
  return html`<option value="${r.id}" ${r.id === picked.id ? html`selected` : ''}>${r.name} · ${r.game} · ${shortDate(r.date)}</option>`;
}

/** "Compare two tests": pick A and B, see the four numbers side by side. */
function comparePanel(s: AppState): SafeHtml {
  const pair = pickedPair(s.fpsRuns, s.compare);
  if (!pair) return html``;
  const [a, b] = pair;
  const c = compareRuns(a, b);
  const newestFirst = [...s.fpsRuns].reverse();
  return html`
    <section class="group" aria-labelledby="ab-title">
      <h2 class="group-title" id="ab-title">Compare two tests</h2>
      <div class="panel">
        <div class="ab-picks">
          <label class="ab-pick"><span class="stat-label">A</span>
            <select class="field" data-change="pickRunA" data-key="ab-a" aria-label="Test A">${newestFirst.map((r) => runOption(r, a))}</select></label>
          <label class="ab-pick"><span class="stat-label">B</span>
            <select class="field" data-change="pickRunB" data-key="ab-b" aria-label="Test B">${newestFirst.map((r) => runOption(r, b))}</select></label>
        </div>
        <p class="ab-summary">${c.summary}</p>
        ${c.lines.length ? html`
          <table class="ab-table">
            <caption class="sr-only">${a.name} (A) and ${b.name} (B)</caption>
            <thead><tr><th scope="col"></th><th scope="col">A</th><th scope="col">B</th><th scope="col">Change</th></tr></thead>
            <tbody>
              ${c.lines.map((l) => html`
                <tr>
                  <th scope="row">${l.label}</th>
                  <td>${l.a}</td>
                  <td>${l.b}</td>
                  <td><span class="ab-verdict ab-${l.verdict}">${l.change ? `${l.change} · ` : ''}${VERDICT_TEXT[l.verdict]}</span></td>
                </tr>`)}
            </tbody>
          </table>` : ''}
        ${c.settings.length ? html`<ul class="ab-notes">${c.settings.map((x) => html`<li>${x}</li>`)}</ul>` : ''}
        ${c.warnings.length ? html`<ul class="ab-notes ab-warn">${c.warnings.map((x) => html`<li>${x}</li>`)}</ul>` : ''}
        <p class="group-note">Under ${CLOSE_PCT}% is too close to call: two runs on the same settings differ about that much. A stutter spike is a frame that took over twice as long as usual.</p>
      </div>
    </section>`;
}

/** What a test found: the likely limit, heat and power notes, and its settings. */
function runDetails(r: FpsRun): SafeHtml {
  const bits: string[] = [];
  if (r.tags) {
    bits.push(`Preset: ${r.tags.preset ? PRESET_NAMES[r.tags.preset] ?? r.tags.preset : 'none'}`);
    bits.push(`${r.tags.fixes.length} ${r.tags.fixes.length === 1 ? 'fix' : 'fixes'} on`);
    if (r.tags.driver) bits.push(`driver ${r.tags.driver}`);
  }
  if (!r.diagnosis && !r.throttleNotes?.length && bits.length === 0) return html``;
  return html`
    <div class="run-details">
      ${r.diagnosis ? html`<p class="run-diag run-${r.diagnosis.kind}"><strong>${r.diagnosis.title}${r.diagnosis.rough ? ' (rough guess)' : ''}.</strong> ${r.diagnosis.detail}</p>` : ''}
      ${r.throttleNotes?.length ? html`<ul class="run-notes">${r.throttleNotes.map((n) => html`<li class="run-note-${n.level}">${n.level === 'bad' ? html`<span class="sr-only">Warning: </span>` : ''}${n.text}</li>`)}</ul>` : ''}
      ${bits.length ? html`<p class="row-sub">${bits.join(' · ')}</p>` : ''}
    </div>`;
}

function fpsRuns(s: AppState): SafeHtml {
  const runs = s.fpsRuns;
  if (runs.length === 0) return html``;
  return html`
    ${comparePanel(s)}
    <section class="group" aria-labelledby="fps-runs-title">
      <h2 class="group-title" id="fps-runs-title">Your tests</h2>
      <ul class="list">
        ${[...runs].reverse().map((r) => html`
          <li class="row run-row">
            <div class="row-text">
              <p class="row-title">${r.name} <span class="muted">· ${r.game}</span></p>
              <p class="row-sub">${dateTime(r.date)} · ${Math.round(r.seconds)} s · 1% low ${Math.round(r.low1Fps)} · 0.1% low ${Math.round(r.low01Fps)}${r.stutterSpikes !== undefined ? ` · ${r.stutterSpikes} stutter ${r.stutterSpikes === 1 ? 'spike' : 'spikes'}` : ''}</p>
              ${runDetails(r)}
            </div>
            <p class="row-value">${Math.round(r.avgFps)} fps</p>
            <button class="btn btn-small" data-action="deleteFpsRun" data-arg="${r.id}" data-key="del-${r.id}" aria-label="Remove ${r.name}, ${r.game}">Remove</button>
          </li>`)}
      </ul>
      ${s.real ? '' : html`<p class="group-note">Sample tests, to show how they look.</p>`}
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
            <div class="bench-running">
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
