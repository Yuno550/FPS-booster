// History: every scan with its score, so you can see if fixes helped.
import { trendChart } from '../components/charts.js';
import { dateTime, shortDate } from '../format.js';
import { icon } from '../icons.js';
import { html, SafeHtml } from '../ui.js';
import type { AppState } from '../types.js';

export function renderHistory(s: AppState): SafeHtml {
  const rows = [...s.history].reverse(); // newest first
  return html`
    <div class="history">
      <article class="card">
        <div class="card-head"><h3>Score over time</h3></div>
        ${trendChart(s.history.map((h) => h.score), s.history.map((h) => shortDate(h.date)))}
      </article>

      <article class="card">
        <div class="card-head"><h3>Past scans</h3></div>
        <div class="table-wrap"><table class="table">
          <thead><tr><th scope="col">When</th><th scope="col">Score</th><th scope="col">Change</th><th scope="col">Fixes applied</th><th scope="col">Note</th></tr></thead>
          <tbody>
            ${rows.map((h, i) => {
              const prev = rows[i + 1];
              const diff = prev ? h.score - prev.score : 0;
              return html`
                <tr>
                  <td>${dateTime(h.date)}</td>
                  <td><span class="score-pill">${h.score}</span></td>
                  <td>${prev
                    ? html`<span class="delta ${diff >= 0 ? 'delta-up' : 'delta-down'}">${diff >= 0 ? icon('arrowUp') : ''}${diff >= 0 ? `+${diff}` : `${diff}`}</span>`
                    : html`<span class="muted">First</span>`}</td>
                  <td>${h.fixesApplied}</td>
                  <td class="muted">${h.note}</td>
                </tr>`;
            })}
          </tbody>
        </table></div>
      </article>
    </div>`;
}
