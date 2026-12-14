// The game overlays under "Overlays" on Background noise: each one found,
// whether it's on, and where its own switch is. Read only. TweakHawk never
// blocks, renames or changes overlay files and never closes apps, so there
// is no button here, only the way to turn each one off yourself.
import { t } from '../i18n/index.js';
import type { TextKey } from '../i18n/en.js';
import type { OverlayFinding, OverlayId } from '../types.js';
import { html, SafeHtml } from '../ui.js';

const NAME: Record<OverlayId, TextKey> = {
  steam: 'home.overlay.name.steam',
  discord: 'home.overlay.name.discord',
  nvidia: 'home.overlay.name.nvidia',
  amd: 'home.overlay.name.amd',
  overwolf: 'home.overlay.name.overwolf',
  rtss: 'home.overlay.name.rtss',
  medal: 'home.overlay.name.medal',
  gamebar: 'home.overlay.name.gamebar',
};

const PATH: Record<OverlayId, TextKey> = {
  steam: 'home.overlay.path.steam',
  discord: 'home.overlay.path.discord',
  nvidia: 'home.overlay.path.nvidia',
  amd: 'home.overlay.path.amd',
  overwolf: 'home.overlay.path.overwolf',
  rtss: 'home.overlay.path.rtss',
  medal: 'home.overlay.path.medal',
  gamebar: 'home.overlay.path.gamebar',
};

function known(id: string): id is OverlayId {
  return Object.prototype.hasOwnProperty.call(NAME, id);
}

/** How many overlays are on at once. */
export function stackedCount(list: OverlayFinding[]): number {
  return list.filter((f) => f.state.kind === 'on').length;
}

function stateTag(f: OverlayFinding): SafeHtml {
  if (f.state.kind === 'on') return html`<span class="tag tag-result tag-attention">${t('home.overlay.on')}</span>`;
  if (f.state.kind === 'off') return html`<span class="tag tag-result tag-good">${t('home.overlay.off')}</span>`;
  return html`<span class="tag tag-result tag-neutral">${t('home.overlay.unclear')}</span>`;
}

/** The list, or nothing when no overlay was found. */
export function overlayList(list: OverlayFinding[] | undefined): SafeHtml {
  if (!list || !list.length) return html``;
  const on = stackedCount(list);
  return html`
    ${on >= 2 ? html`<p class="row-note" role="note">${t('home.overlay.stacked', { n: on })}</p>` : ''}
    <ul class="sublist" aria-label="${t('home.overlay.list')}">
      ${list.map((f) => {
        // Words come from en.ts; the names Rust sends are only a fallback
        // for an overlay this screen doesn't know yet.
        const name = known(f.id) ? t(NAME[f.id]) : f.name;
        const path = known(f.id) ? t(PATH[f.id]) : f.toggle;
        return html`
          <li class="row">
            <div class="row-text">
              <p class="row-sub">${name} ${stateTag(f)}</p>
              ${f.state.kind !== 'off' ? html`<p class="row-note">${t('home.overlay.turnOff', { path })}</p>` : ''}
              <p class="row-note">${t('home.overlay.how', { source: f.source })}</p>
            </div>
          </li>`;
      })}
    </ul>
    <p class="row-note">${t('home.overlay.safe')}</p>`;
}
