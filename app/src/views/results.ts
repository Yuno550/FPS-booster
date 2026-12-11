// Results: did the fixes help? Two answers on one screen.
//   1. Before and after fps for a game you pick.
//   2. Your score over time.
// Two numbers matter for fps:
//   Average fps = how smooth it is most of the time.
//   1% low      = the worst moments. Higher means less stutter.
import { LOCALE, t } from '../i18n/index.js';
import { isBusy } from '../busy.js';
import { frameTimeChart, trendChart } from '../components/charts.js';
import { dateTime, percentChange, shortDate } from '../format.js';
import { frameTimes } from '../mock.js';
import { CLOSE_PCT, compareRuns, FEW_FRAMES, fixName, frameGenMismatch, MOSTLY_COMPOSED, newDriverSince, pickedPair, presetName, proofFor, windowsDiffers } from '../compare.js';
import type { Verdict } from '../compare.js';
import { coolCapFor, smoothLow } from '../coolCap.js';
import { isWindowsVersion, windowsChangedSinceLastTest, windowsChangeSince, windowsChangeText } from '../winUpdates.js';
import type { WindowsChange } from '../winUpdates.js';
import type { TextKey } from '../i18n/en.js';
import { html, SafeHtml } from '../ui.js';
import type { AppState, FpsRun } from '../types.js';

function bigCompare(label: string, before: number, after: number): SafeHtml {
  return html`
    <div class="compare">
      <p class="stat-label">${label}</p>
      <p class="compare-nums"><span class="before">${before}</span><span class="arrow" aria-hidden="true">→</span><span class="sr-only">${t('home.results.to')}</span><span>${after}</span><span class="stat-unit">${t('results.fps')}</span></p>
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
        <h2 class="group-title" id="fps-title">${t('results.fpsTitle')}</h2>
        <p class="group-note">${t('results.sampleNote')}</p>
      </section>
      ${fpsRuns(s)}`;
  }
  if (!pm?.found) {
    return html`
      <section class="group" aria-labelledby="fps-title">
        <h2 class="group-title" id="fps-title">${t('results.fpsTitle')}</h2>
        <div class="panel">
          <p>${t('results.setup.intro')}</p>
          <ol class="steps">
            <li>${t('results.setup.step1')} <span class="mono">${PRESENTMON_PAGE}</span></li>
            <li>${t('results.setup.step2')}</li>
            <li>${t('results.setup.step3')}</li>
          </ol>
          <div class="field-row">
            <button class="btn" data-action="openToolsFolder" data-key="fps-folder">${t('results.setup.folder')}</button>
            <button class="btn" data-action="checkPresentMon" data-arg="manual" data-key="fps-recheck">${t('results.setup.recheck')}</button>
          </div>
        </div>
      </section>
      ${fpsRuns(s)}`;
  }
  return html`
    <section class="group" aria-labelledby="fps-title">
      <h2 class="group-title" id="fps-title">${t('results.fpsTitle')}</h2>
      <p class="group-note">${t('results.howTo')}</p>
      <div class="pills" role="group" aria-label="${t('results.howLong')}">
        ${[30, 60, 120].map((n) => html`
          <button class="pill ${s.drafts.fpsSeconds === n ? 'is-active' : ''}" aria-pressed="${String(s.drafts.fpsSeconds === n)}"
            data-action="setFpsSeconds" data-arg="${n}" data-key="fps-secs-${n}">${t('results.seconds', { n })}</button>`)}
      </div>
      <div class="field-row">
        <input class="field" type="text" placeholder="${t('results.gamePlaceholder')}" aria-label="${t('results.gameLabel')}"
          value="${s.drafts.fpsGame}" data-model="fpsGame" data-enter="runFpsTest" data-key="fps-game" spellcheck="false" autocomplete="off">
        <input class="field" type="text" placeholder="${t('results.namePlaceholder')}" aria-label="${t('results.nameLabel')}"
          value="${s.drafts.fpsName}" data-model="fpsName" data-enter="runFpsTest" data-key="fps-name" maxlength="40" autocomplete="off">
        <button class="btn btn-primary" data-action="runFpsTest" data-key="fps-run" ${isBusy(s) ? html`aria-disabled="true"` : ''}>
          ${running ? t('results.recording') : t('results.run')}</button>
      </div>
      ${running ? html`<p class="group-note">${t('results.recordingNote', { n: s.drafts.fpsSeconds })}</p>` : ''}
      <p class="group-note">${t('results.using', { tool: pm.found })}</p>
    </section>
    ${fpsRuns(s)}`;
}

const VERDICT_KEYS: Record<Verdict, TextKey> = {
  better: 'results.verdict.better',
  worse: 'results.verdict.worse',
  close: 'results.verdict.close',
  none: 'results.verdict.none',
  unfair: 'results.verdict.unfair',
};

function runOption(r: FpsRun, picked: FpsRun): SafeHtml {
  return html`<option value="${r.id}" ${r.id === picked.id ? html`selected` : ''}>${r.name} · ${r.game} · ${shortDate(r.date)}</option>`;
}

/** Keep or Revert: did the changes between A and B help? Only measured
 *  numbers decide, and Revert puts back only what changed between them. */
function proofBlock(s: AppState, a: FpsRun, b: FpsRun): SafeHtml {
  const p = proofFor(a, b);
  if (!p) return html``;
  const changes = [...p.fixes.map(fixName), ...(p.preset ? [t('proof.thePreset', { name: presetName(b.tags?.preset) })] : [])];
  const latest = s.fpsRuns[s.fpsRuns.length - 1]?.id === b.id;
  const backTo = p.presetBackTo ? html`<p class="row-sub">${t('proof.presetBack', { name: presetName(p.presetBackTo) })}</p>` : '';
  if (p.verdict === 'unfair') {
    const why = frameGenMismatch(a, b)
      ? t('proof.frameGenBody')
      : windowsDiffers(a, b) && a.game.toLowerCase() === b.game.toLowerCase()
      ? t('proof.windowsBody', { a: a.tags!.windows!, b: b.tags!.windows! })
      : t('proof.unfairBody', { n: FEW_FRAMES.toLocaleString(LOCALE) });
    return html`<div class="proof proof-unfair" role="note"><p><strong>${t('proof.unfairTitle')}</strong> ${why}</p></div>`;
  }
  if (p.verdict === 'keep') {
    return html`<div class="proof proof-keep" role="note"><p><strong>${t('proof.keepTitle')}</strong> ${t('proof.keepBody', { pct: CLOSE_PCT })}</p></div>`;
  }
  if (changes.length === 0) {
    return html`<div class="proof proof-revert" role="note"><p><strong>${t('proof.revertTitle')}</strong> ${t('proof.nothingChanged')}</p>${backTo}</div>`;
  }
  return html`
    <div class="proof proof-revert" role="note">
      <p><strong>${t('proof.revertTitle')}</strong> ${t('proof.revertBody', { list: changes.join(', ') })}</p>
      ${backTo}
      ${latest
        ? html`<button class="btn" data-action="revertChanges" data-arg="${b.id}" data-key="proof-revert" ${isBusy(s) ? html`aria-disabled="true"` : ''}>${t('proof.revertButton')}</button>`
        : html`<p class="row-sub">${t('proof.notLatest')}</p>`}
    </div>`;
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
      <h2 class="group-title" id="ab-title">${t('results.compare')}</h2>
      <div class="panel">
        <div class="ab-picks">
          <label class="ab-pick"><span class="stat-label">${t('results.a')}</span>
            <select class="field" data-change="pickRunA" data-key="ab-a" aria-label="${t('results.testA')}">${newestFirst.map((r) => runOption(r, a))}</select></label>
          <label class="ab-pick"><span class="stat-label">${t('results.b')}</span>
            <select class="field" data-change="pickRunB" data-key="ab-b" aria-label="${t('results.testB')}">${newestFirst.map((r) => runOption(r, b))}</select></label>
        </div>
        <p class="ab-summary">${c.summary}</p>
        ${proofBlock(s, a, b)}
        ${c.lines.length ? html`
          <table class="ab-table">
            <caption class="sr-only">${t('results.caption', { a: a.name, b: b.name })}</caption>
            <thead><tr><th scope="col"></th><th scope="col">${t('results.a')}</th><th scope="col">${t('results.b')}</th><th scope="col">${t('results.change')}</th></tr></thead>
            <tbody>
              ${c.lines.map((l) => html`
                <tr>
                  <th scope="row">${l.label}</th>
                  <td>${l.a}</td>
                  <td>${l.b}</td>
                  <td><span class="ab-verdict ab-${l.verdict}">${l.change ? `${l.change} · ` : ''}${t(VERDICT_KEYS[l.verdict])}</span></td>
                </tr>`)}
            </tbody>
          </table>` : ''}
        ${c.settings.length ? html`<ul class="ab-notes">${c.settings.map((x) => html`<li>${x}</li>`)}</ul>` : ''}
        ${c.warnings.length ? html`<ul class="ab-notes ab-warn">${c.warnings.map((x) => html`<li>${x}</li>`)}</ul>` : ''}
        <p class="group-note">${t('results.closeNote', { pct: CLOSE_PCT })}</p>
      </div>
    </section>`;
}

/** Stutter Autopsy: what lined up with the hitches. It never says what caused one. */
function autopsyBlock(r: FpsRun, newDriver: boolean): SafeHtml {
  const a = r.autopsy;
  if (!a) return html``;
  const head = a.hitches === 0
    ? t('autopsy.none')
    : a.findings.length === 0
      ? (a.hitches === 1 ? t('autopsy.nothingOne') : t('autopsy.nothingMany', { n: a.hitches }))
      : t('autopsy.linedUp', { n: a.linedUp, total: a.hitches });
  // Hitches that nothing else lined up with, on this game's first test since
  // the driver changed: most likely the game rebuilding its shaders.
  const shader = newDriver && a.hitches > 0 && a.findings.length === 0;
  return html`
    <div class="autopsy">
      <p class="run-sub-title">${t('autopsy.title')}</p>
      <p class="row-sub">${head}</p>
      ${a.findings.length ? html`<ul class="run-notes">${a.findings.map((f) => html`<li class="autopsy-${f.kind}"><strong>${f.title}.</strong> ${f.detail}</li>`)}</ul>` : ''}
      ${shader ? html`<ul class="run-notes"><li class="autopsy-shader"><strong>${t('autopsy.shaderTitle')}.</strong> ${t('autopsy.shaderDetail')}</li></ul>` : ''}
      ${a.findings.length ? html`<p class="group-note">${t('autopsy.note')}</p>` : ''}
      ${r.frameGen && a.hitches > 0 ? html`<p class="group-note">${t('autopsy.frameGen')}</p>` : ''}
    </div>`;
}

/** Honest fps: what the game made, what reached the screen, and input lag.
 *  Only numbers PresentMon recorded; nothing shows for older tests. */
function honestBlock(r: FpsRun): SafeHtml {
  const bits: string[] = [];
  if (r.frameGen === 'seen' && r.renderedFps !== undefined) bits.push(t('results.honest.rendered', { n: Math.round(r.renderedFps) }));
  if (r.shownFps !== undefined) bits.push(t('results.honest.shown', { n: Math.round(r.shownFps) }));
  if (r.inputLagMs !== undefined) bits.push(t('results.honest.lag', { n: Math.round(r.inputLagMs) }));
  // A new test that saw the screen but no input: say so, never "0 ms".
  else if (r.shownFps !== undefined) bits.push(t('results.honest.noLag'));
  if (r.pcLatencyMs !== undefined) bits.push(t('results.honest.pcLatency', { n: Math.round(r.pcLatencyMs) }));
  let fg = '';
  if (r.frameGen === 'seen' && r.renderedFps !== undefined) {
    // An older saved test may lack the share: work it out from the two fps.
    const share = r.generatedShare ?? (r.avgFps > 0 ? Math.max(0, 1 - r.renderedFps / r.avgFps) : 0);
    const pctMade = Math.round(share * 100);
    const n = Math.round(r.renderedFps);
    fg = r.frameGenType ? t('results.fg.seenNamed', { kind: r.frameGenType, pct: pctMade, n }) : t('results.fg.seen', { pct: pctMade, n });
  } else if (r.frameGen === 'likely') {
    fg = t('results.fg.likely');
  }
  const screen = r.frameGen && r.shownLow1Fps !== undefined && r.shownSpikes !== undefined
    ? r.shownSpikes === 1
      ? t('results.fg.screenOne', { low: Math.round(r.shownLow1Fps) })
      : t('results.fg.screen', { low: Math.round(r.shownLow1Fps), spikes: r.shownSpikes })
    : '';
  const fast = fastPathText(r.fastPathShare);
  if (bits.length === 0 && !fg && !fast) return html``;
  return html`
    <div class="run-honest">
      ${bits.length ? html`<p class="row-sub"><span class="run-honest-label">${t('results.honest.label')}:</span> ${bits.join(' · ')}</p>` : ''}
      ${fg ? html`<p class="row-sub run-fg run-fg-${r.frameGen ?? ''}">${fg}${screen ? ` ${screen}` : ''}</p>` : ''}
      ${fast ? html`<p class="row-sub run-fast run-fast-${fast.level}">${fast.text}</p>` : ''}
    </div>`;
}

/** Did the frames go straight to the screen, or through Windows' compositor
 *  (which adds lag)? From PresentMon's PresentMode on each frame. */
export function fastPathText(share: number | undefined): { text: string; level: 'good' | 'some' | 'bad' } | null {
  if (share === undefined || !Number.isFinite(share)) return null;
  if (share >= 0.995) return { text: t('results.fast.all'), level: 'good' };
  if (share < 0.005) return { text: t('results.fast.none'), level: 'bad' };
  // Never round a partial share up to 100% or down to 0%.
  const pct = Math.min(99, Math.max(1, Math.round(share * 100)));
  if (share < MOSTLY_COMPOSED) return { text: t('results.fast.few', { pct }), level: 'bad' };
  return { text: t('results.fast.most', { pct }), level: 'some' };
}

/** What a test found: the likely limit, heat and power notes, and its settings. */
function runDetails(r: FpsRun, newDriver: boolean, newWindows: WindowsChange | null = null): SafeHtml {
  const bits: string[] = [];
  if (r.tags) {
    bits.push(t('results.tag.preset', { name: r.tags.preset ? presetName(r.tags.preset) : t('results.tag.noPreset') }));
    bits.push(r.tags.fixes.length === 1 ? t('results.tag.oneFix') : t('results.tag.manyFixes', { n: r.tags.fixes.length }));
    if (r.tags.driver) bits.push(t('results.tag.driver', { version: r.tags.driver }));
    if (isWindowsVersion(r.tags.windows)) bits.push(t('results.tag.windows', { version: r.tags.windows }));
  }
  const honest = honestBlock(r);
  if (!r.diagnosis && !r.throttleNotes?.length && !r.advice?.length && !r.autopsy && bits.length === 0 && !newDriver && !newWindows && !honest.toString()) return html``;
  return html`
    <div class="run-details">
      ${honest}
      ${newDriver ? html`<p class="row-sub run-new-driver">${t('results.newDriver')}</p>` : ''}
      ${newWindows ? html`<p class="row-sub run-new-windows">${windowsChangeText(newWindows)}</p>` : ''}
      ${r.diagnosis ? html`<p class="run-diag run-${r.diagnosis.kind}"><strong>${r.diagnosis.title}${r.diagnosis.rough ? t('results.rough') : ''}.</strong> ${r.diagnosis.detail}</p>` : ''}
      ${r.throttleNotes?.length ? html`<ul class="run-notes">${r.throttleNotes.map((n) => html`<li class="run-note-${n.level}">${n.level === 'bad' ? html`<span class="sr-only">${t('results.warning')}</span>` : ''}${n.text}</li>`)}</ul>` : ''}
      ${r.advice?.length ? html`<p class="run-sub-title">${t('results.tryNext')}</p><ul class="run-notes">${r.advice.map((a) => html`<li>${a}</li>`)}</ul>` : ''}
      ${autopsyBlock(r, newDriver)}
      ${bits.length ? html`<p class="row-sub">${bits.join(' · ')}</p>` : ''}
    </div>`;
}

/** "Cool and quiet": the lowest cap that kept the newest game smooth, from
 *  the person's own tests, or a cap to try. TweakHawk sets no cap here. */
export function coolCapPanel(runs: FpsRun[]): SafeHtml {
  const c = coolCapFor(runs);
  if (!c) return html``;
  const lines: string[] = [];
  if (c.kind === 'try') {
    lines.push(t('cool.try', { game: c.game, suggest: c.suggest, low: Math.round(smoothLow(c.base)) }));
    lines.push(t('cool.vrr'));
  } else {
    const k = c.check;
    const low = Math.round(smoothLow(k.capped));
    const baseLow = Math.round(smoothLow(k.base));
    if (c.kind === 'best') {
      lines.push(t('cool.best', { game: c.game, fps: k.fps, low, baseLow }));
      const cooler = k.temp && k.temp[0] - k.temp[1] >= 2;
      const calmer = k.use && k.use[0] - k.use[1] >= 5;
      if (cooler) lines.push(t('cool.temp', { a: k.temp![0], b: k.temp![1] }));
      if (calmer) lines.push(t('cool.use', { a: k.use![0], b: k.use![1] }));
      if (k.lag) lines.push(t('cool.lag', { a: k.lag[0], b: k.lag[1] }));
      lines.push(cooler || calmer ? t('cool.quieter') : t('cool.noSaving'));
    } else {
      lines.push(t('cool.tooLow', { game: c.game, fps: k.fps, low, baseLow }));
      lines.push(c.next !== null ? t('cool.tryHigher', { suggest: c.next }) : t('cool.noCap', { game: c.game }));
    }
  }
  return html`
    <section class="group" aria-labelledby="cool-title">
      <h2 class="group-title" id="cool-title">${t('cool.title')}</h2>
      <div class="panel cool-cap cool-${c.kind}">
        ${lines.map((l) => html`<p class="row-sub">${l}</p>`)}
      </div>
    </section>`;
}

function fpsRuns(s: AppState): SafeHtml {
  const runs = s.fpsRuns;
  if (runs.length === 0) return html``;
  const changed = windowsChangedSinceLastTest(runs, s.pc.windows);
  return html`
    ${comparePanel(s)}
    ${coolCapPanel(runs)}
    <section class="group" aria-labelledby="fps-runs-title">
      <h2 class="group-title" id="fps-runs-title">${t('results.yourTests')}</h2>
      ${changed ? html`<p class="row-sub run-windows-now">${t('winup.testAgain', { game: changed.game, from: changed.from, to: changed.to })}</p>` : ''}
      <ul class="list">
        ${[...runs].reverse().map((r) => html`
          <li class="row run-row">
            <div class="row-text">
              <p class="row-title">${r.name} <span class="muted">· ${r.game}</span></p>
              <p class="row-sub">${dateTime(r.date)} · ${t('results.run.seconds', { n: Math.round(r.seconds) })} · ${t('results.run.low1', { n: Math.round(r.low1Fps) })} · ${t('results.run.low01', { n: Math.round(r.low01Fps) })}${r.stutterSpikes !== undefined ? ` · ${r.stutterSpikes === 1 ? t('results.run.oneSpike') : t('results.run.spikes', { n: r.stutterSpikes })}` : ''}</p>
              ${runDetails(r, newDriverSince(runs, r), windowsChangeSince(runs, r))}
            </div>
            <p class="row-value">${t('results.run.fps', { n: Math.round(r.avgFps) })}</p>
            <button class="btn btn-small" data-action="deleteFpsRun" data-arg="${r.id}" data-key="del-${r.id}" aria-label="${t('results.run.removeLabel', { name: r.name, game: r.game })}">${t('results.run.remove')}</button>
          </li>`)}
      </ul>
      ${s.real ? '' : html`<p class="group-note">${t('results.sampleTests')}</p>`}
    </section>`;
}

export function renderResults(s: AppState): SafeHtml {
  const game = s.games[s.bench.game];
  const running = s.bench.phase === 'running';
  const scans = [...s.history].reverse(); // newest first

  return html`
    <header class="page-head">
      <div class="head-text">
        <h1>${t('results.title')}</h1>
        <p class="lead">${t('results.lead')}</p>
      </div>
    </header>

    ${fpsTest(s)}

    ${s.real ? '' : html`<section class="group" aria-labelledby="ba-title">
      <div class="group-head">
        <h2 class="group-title" id="ba-title">${t('results.ba')}</h2>
        <button class="btn btn-small" data-action="runBench" data-key="bench-run" ${running ? html`aria-disabled="true"` : ''}>
          ${running ? t('results.testing') : t('results.testAgain')}
        </button>
      </div>
      <div class="pills" role="group" aria-label="${t('results.pickGame')}">
        ${s.games.map((g, i) => html`
          <button class="pill ${i === s.bench.game ? 'is-active' : ''}" aria-pressed="${String(i === s.bench.game)}"
            data-action="pickGame" data-arg="${i}" data-key="game-${i}">${g.game}</button>`)}
      </div>
      <div class="panel">
        ${running
          ? html`
            <div class="bench-running">
              <p>${t('results.benchRunning', { game: game.game })}</p>
              <div class="progress"><span data-w="${s.bench.progress}"></span></div>
            </div>`
          : ''}
        <div class="compare-row">
          ${bigCompare(t('results.average'), game.before.avg, game.after.avg)}
          ${bigCompare(t('results.low1'), game.before.low1, game.after.low1)}
        </div>
        <div class="chart-head">
          <p class="row-sub">${t('results.frameNote', { game: game.game })}</p>
          <div class="legend">
            <span><span class="swatch swatch-before"></span>${t('results.before')}</span>
            <span><span class="swatch swatch-after"></span>${t('results.after')}</span>
          </div>
        </div>
        ${frameTimeChart(frameTimes(game, 'before'), frameTimes(game, 'after'))}
      </div>
      <p class="group-note">${t('results.sampleNumbers')}</p>
    </section>

    <section class="group" aria-labelledby="games-title">
      <h2 class="group-title" id="games-title">${t('results.allGames')}</h2>
      <ul class="list">
        ${s.games.map((g) => html`
          <li class="row">
            <div class="row-text"><p class="row-title">${g.game}</p></div>
            <p class="row-value"><span class="muted">${g.before.avg} →</span> ${t('results.run.fps', { n: g.after.avg })}</p>
            <span class="delta">${percentChange(g.before.avg, g.after.avg)}</span>
          </li>`)}
      </ul>
    </section>`}

    <section class="group" aria-labelledby="trend-title">
      <h2 class="group-title" id="trend-title">${t('results.trend')}</h2>
      ${scans.length === 0
        ? html`<p class="group-note">${t('results.noScans')}</p>`
        : html`<div class="panel">${trendChart(s.history.map((h) => h.score), s.history.map((h) => shortDate(h.date)))}</div>`}
      ${scans.length === 0 ? '' : html`<ul class="list">
        ${scans.map((h, i) => {
          const prev = scans[i + 1];
          const diff = prev ? h.score - prev.score : 0;
          return html`
            <li class="row">
              <div class="row-text">
                <p class="row-title">${h.note}</p>
                <p class="row-sub">${dateTime(h.date)}${h.fixesApplied > 0 ? ` · ${h.fixesApplied === 1 ? t('results.oneFixApplied') : t('results.fixesApplied', { n: h.fixesApplied })}` : ''}</p>
              </div>
              <p class="row-value">${h.score}</p>
              ${prev
                ? html`<span class="delta ${diff < 0 ? 'delta-down' : ''}">${diff >= 0 ? `+${diff}` : `${diff}`}</span>`
                : html`<span class="delta delta-none">${t('results.first')}</span>`}
            </li>`;
        })}
      </ul>`}
    </section>`;
}
