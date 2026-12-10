// The Bloatware Radar on Background noise: preinstalled Store apps many
// people never open, what each does and the RAM it uses now. Read only.
// TweakHawk never removes an app: the button opens Windows Settings > Apps >
// Installed apps (the same allowlisted page as the OneDrive tip), and
// removing one stays your own step.
import { LOCALE, t } from '../i18n/index.js';
import type { BloatFinding } from '../types.js';
import { html, SafeHtml } from '../ui.js';

/** The list, or nothing when none of the known apps was found. Every name
 *  and line comes through html``, which escapes it. */
export function bloatRadar(list: BloatFinding[] | undefined): SafeHtml {
  if (!list || !list.length) return html``;
  return html`
    <section class="bloat-radar" aria-labelledby="bloat-title">
      <h3 class="group-title bloat-title" id="bloat-title">${t('home.bloat.list')}</h3>
      <p class="group-note">${t('home.bloat.note')}</p>
      <ul class="list" aria-label="${t('home.bloat.list')}">
        ${list.map((b) => html`
          <li class="row">
            <div class="row-text">
              <p class="row-title">${b.name}</p>
              <p class="row-sub">${b.what}</p>
              ${b.backgroundBlocked ? html`<p class="row-note">${t('home.bloat.blocked')}</p>` : ''}
            </div>
            <span class="row-value">${b.running && b.ramMb !== null ? t('home.bloat.ram', { ram: b.ramMb.toLocaleString(LOCALE) }) : t('home.bloat.idle')}</span>
          </li>`)}
      </ul>
      <button class="btn btn-small" data-action="openInstalledApps" data-key="bloat-apps">${t('tip.openInstalledApps')}</button>
    </section>`;
}
