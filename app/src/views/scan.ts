// Scan screen: start button, animated radar while scanning, then results.
import { scoreRing } from '../components/scoreRing.js';
import { statusMark } from '../components/controls.js';
import { scoreLabel } from '../format.js';
import { icon } from '../icons.js';
import { sampleChecks, scoreFrom } from '../mock.js';
import { html, SafeHtml } from '../ui.js';
import type { AppState, Check } from '../types.js';

function checkRow(c: Check): SafeHtml {
  return html`
    <li class="check-row check-${c.status}">
      <div class="check-main">
        <p class="check-area">${c.area}</p>
        <p class="small muted">${c.detail}</p>
        ${c.tip ? html`<p class="small check-tip">${c.tip}</p>` : ''}
      </div>
      ${statusMark(c.status)}
    </li>`;
}

export function renderScan(s: AppState): SafeHtml {
  const { phase, found } = s.scan;
  const total = sampleChecks.length;

  if (phase === 'idle') {
    return html`
      <div class="scan-idle">
        <button class="radar radar-idle" data-action="startScan" data-key="scan-start" aria-describedby="scan-note">
          <span class="radar-label">${icon('scan')}Start scan</span>
        </button>
        <p class="muted center" id="scan-note">The scan only reads settings. It changes nothing on your PC.</p>
        <ul class="area-chips" aria-label="What the scan checks">
          ${sampleChecks.map((c) => html`<li class="chip">${c.area}</li>`)}
        </ul>
      </div>`;
  }

  if (phase === 'running') {
    const current = sampleChecks[Math.min(found.length, total - 1)];
    const pct = Math.round((found.length / total) * 100);
    return html`
      <div class="scan-running">
        <div class="scan-left">
          <div class="radar radar-live" aria-hidden="true"><span class="radar-sweep"></span><span class="radar-pct">${pct}%</span></div>
          <p class="center" aria-live="polite">Checking ${current.area}… ${found.length} of ${total}</p>
          <div class="progress" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow="${pct}" aria-label="Scan progress">
            <span data-w="${pct}"></span>
          </div>
        </div>
        <ul class="check-list">${found.map(checkRow)}</ul>
      </div>`;
  }

  const score = scoreFrom(found);
  const count = (st: Check['status']) => found.filter((c) => c.status === st).length;
  return html`
    <div class="scan-done">
      <article class="card scan-summary">
        ${scoreRing(score, 176)}
        <div>
          <p class="eyebrow">Scan complete</p>
          <h2 class="hero-title">${scoreLabel(score)}</h2>
          <ul class="count-row">
            <li class="status status-bad">${icon('bad')}${count('bad')} costing fps</li>
            <li class="status status-warn">${icon('warn')}${count('warn')} could be better</li>
            <li class="status status-good">${icon('check')}${count('good')} good</li>
          </ul>
          <div class="row gap">
            <button class="btn btn-primary" data-action="go" data-arg="fixes" data-key="scan-fixes">Review fixes${icon('arrowRight')}</button>
            <button class="btn btn-ghost" data-action="startScan" data-key="scan-again">Scan again</button>
          </div>
        </div>
      </article>
      <ul class="check-list">${[...found].sort((a, b) => b.penalty - a.penalty).map(checkRow)}</ul>
    </div>`;
}
