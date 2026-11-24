// Fixes screen: every fix with its risk level. Safe and Moderate fixes get a
// switch. Risky ones are info only: the app explains them, you decide.
import { riskBadge, toggle } from '../components/controls.js';
import { riskText } from '../format.js';
import { icon } from '../icons.js';
import { html, SafeHtml } from '../ui.js';
import type { AppState, Fix, Risk } from '../types.js';

function fixRow(f: Fix): SafeHtml {
  return html`
    <li class="card fix-row ${f.selected ? 'is-selected' : ''}">
      <div class="fix-main">
        <div class="fix-title-row">
          <h3 class="fix-title">${f.title}</h3>
          ${riskBadge(f.risk)}
        </div>
        <p class="muted small">${f.why}</p>
        <div class="fix-tags">
          ${f.gain > 0 ? html`<span class="tag tag-gain">${icon('arrowUp')}About +${f.gain} points</span>` : html`<span class="tag">Frees disk space</span>`}
          ${f.undoable ? html`<span class="tag">${icon('undo')}Can undo</span>` : html`<span class="tag tag-warn">${icon('warn')}Can't undo</span>`}
          ${f.needsAdmin ? html`<span class="tag">${icon('lock')}Needs admin</span>` : ''}
        </div>
        ${f.howTo ? html`<p class="how-to small">${icon('info')}<span>${f.howTo}</span></p>` : ''}
      </div>
      <div class="fix-side">
        ${f.infoOnly
          ? html`<span class="info-only">You do this one</span>`
          : toggle({ on: f.selected, label: `Select: ${f.title}`, action: 'toggleFix', arg: f.id, key: `fix-${f.id}` })}
      </div>
    </li>`;
}

export function renderFixes(s: AppState): SafeHtml {
  const filters: Array<'all' | Risk> = ['all', 'safe', 'moderate', 'risky'];
  const shown = s.fixes.filter((f) => s.fixFilter === 'all' || f.risk === s.fixFilter);
  const picked = s.fixes.filter((f) => f.selected && !f.infoOnly);
  const gain = Math.min(100 - s.lastScan.score, picked.reduce((sum, f) => sum + f.gain, 0));

  return html`
    <div class="fixes">
      <div class="notice">${icon('shield')}<p><strong>Preview mode.</strong> These switches only pick fixes. Nothing changes on your PC yet.</p></div>

      <div class="segmented" role="group" aria-label="Filter by risk">
        ${filters.map((f) => html`
          <button class="seg ${s.fixFilter === f ? 'is-active' : ''}" aria-pressed="${String(s.fixFilter === f)}"
            data-action="setFixFilter" data-arg="${f}" data-key="filter-${f}">
            ${f === 'all' ? 'All' : riskText[f]}
            <span class="seg-count">${f === 'all' ? s.fixes.length : s.fixes.filter((x) => x.risk === f).length}</span>
          </button>`)}
      </div>

      <ul class="fix-list">${shown.map(fixRow)}</ul>

      <div class="apply-bar card">
        <p><strong>${picked.length} fixes picked</strong><span class="muted"> · about +${gain} points</span></p>
        <div class="row gap">
          <p class="small muted" id="apply-note">Applying fixes comes in the next step of the build.</p>
          <button class="btn btn-primary" aria-disabled="true" aria-describedby="apply-note" data-key="apply">${icon('bolt')}Apply ${picked.length} fixes</button>
        </div>
      </div>
    </div>`;
}
