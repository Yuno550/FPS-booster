// Look: a few Windows appearance settings, one switch each. The rules are in
// core/src/look.rs. Every card is one undoable change in your own account:
// backed up first, read back after, and put back by its Undo.
import { t } from '../i18n/index.js';
import type { TextKey } from '../i18n/en.js';
import { icon } from '../icons.js';
import { html, SafeHtml } from '../ui.js';
import type { AppState, LookCard } from '../types.js';

/** Where each setting's value is documented. Every setting has one before it ships. */
export const SOURCES: Record<string, string> = {
  'look-dark': 'https://www.elevenforum.com/t/change-to-dark-or-light-color-mode-in-windows-11.555/',
  'look-taskbar-left': 'https://pureinfotech.com/align-taskbar-icons-left-windows-11',
  'look-accent-taskbar': 'https://www.elevenforum.com/t/turn-on-or-off-show-accent-color-on-start-menu-and-taskbar-in-windows-11.1148/',
  'look-search-hide': 'https://www.elevenforum.com/t/add-or-remove-search-button-on-taskbar-in-windows-11.1197/',
  'look-taskview-hide': 'https://www.elevenforum.com/t/add-or-remove-task-view-button-on-taskbar-in-windows-11.1037/',
  'look-extensions': 'https://www.elevenforum.com/t/show-or-hide-file-name-extensions-for-known-file-types-in-windows-11.898/',
};

/** Each card's name and one-line why, by id. */
const TEXT: Record<string, { title: TextKey; why: TextKey }> = {
  'look-dark': { title: 'look.look-dark', why: 'look.look-dark.why' },
  'look-taskbar-left': { title: 'look.look-taskbar-left', why: 'look.look-taskbar-left.why' },
  'look-accent-taskbar': { title: 'look.look-accent-taskbar', why: 'look.look-accent-taskbar.why' },
  'look-search-hide': { title: 'look.look-search-hide', why: 'look.look-search-hide.why' },
  'look-taskview-hide': { title: 'look.look-taskview-hide', why: 'look.look-taskview-hide.why' },
  'look-extensions': { title: 'look.look-extensions', why: 'look.look-extensions.why' },
};

const STATE_TEXT: Record<LookCard['state'], TextKey> = {
  on: 'look.state.on',
  off: 'look.state.off',
  unsupported: 'look.state.unsupported',
  unknown: 'look.state.unknown',
};

function cardRow(s: AppState, c: LookCard): SafeHtml {
  const l = s.look;
  const busy = l.busy !== null;
  const title = t(TEXT[c.id].title);
  const canSet = c.state === 'off';
  const note = l.note?.card === c.id
    ? html`<p class="${l.note.tone === 'bad' ? 'text-orange' : 'text-good'} apps-note" role="status">${l.note.text}</p>`
    : '';
  const changes = c.state === 'off' && c.changes.length > 0
    ? html`<details class="look-changes"><summary>${t('look.changes')}</summary>
        <ul class="list">${c.changes.map((x) => html`<li class="row"><div class="row-text"><p class="row-title">${x.setting}</p><p class="row-meta">${x.now} → ${x.new}</p><details class="tech"><summary>${t('preview.technical')}</summary><p class="mono preview-place">${x.place}</p></details></div></li>`)}</ul>
      </details>`
    : '';
  const source = SOURCES[c.id]
    ? html`<details class="tech"><summary>${t('preview.technical')}</summary><p class="mono">${t('look.source')}: ${SOURCES[c.id]}</p></details>`
    : '';
  return html`
    <li class="row row-top" data-look-card="${c.id}">
      <div class="row-text">
        <p class="row-title">${title} <span class="tag ${c.ours ? 'tag-on' : 'tag-pick'}">${t(STATE_TEXT[c.state])}</span></p>
        <p class="row-sub">${t(TEXT[c.id].why)}</p>
        <p class="row-meta">${c.detail}</p>
        ${changes}
        ${source}
        ${note}
      </div>
      <div class="row-actions">
        ${c.state === 'on' && !c.ours ? '' : html`<button class="btn btn-small ${c.state === 'on' ? 'is-picked' : ''}" data-action="lookSet" data-arg="${c.id}" data-key="look-${c.id}-set"
          ${c.state === 'on' ? html`aria-pressed="true"` : ''} ${busy || !canSet ? html`aria-disabled="true"` : ''}>${l.busy === `${c.id}:set` ? t('look.working') : t('look.turnOn')}</button>`}
        ${c.ours ? html`<button class="btn btn-small" data-action="lookUndo" data-arg="${c.id}" data-key="look-${c.id}-undo" ${busy ? html`aria-disabled="true"` : ''}>${icon('undo')}${l.busy === `${c.id}:undo` ? t('look.working') : t('look.undo')}</button>` : ''}
      </div>
    </li>`;
}

export function renderLook(s: AppState): SafeHtml {
  const l = s.look;
  const running = l.phase === 'running';
  const head = html`
    <div class="page-head">
      <div class="head-text">
        <h1>${t('look.title')}</h1>
        <p class="lead">${t('look.lead')}</p>
        <p class="hint">${t('look.hint')}</p>
      </div>
      <div class="head-actions">
        <button class="btn btn-small" data-action="loadLook" data-key="look-refresh" ${running || l.busy ? html`aria-disabled="true"` : ''}>
          ${icon('refresh')}${running ? t('look.looking') : t('look.refresh')}
        </button>
      </div>
    </div>`;
  const error = l.error ? html`<p class="callout" role="status">${icon('warn')}<span>${t('look.error', { error: l.error })}</span></p>` : '';
  const r = l.report;
  if (!r) {
    const loading = running || (l.phase === 'idle' && !l.error);
    return html`${head}${error}${loading ? html`<ul class="list"><li class="row row-loading"><span class="skeleton"></span><span class="skeleton skeleton-short"></span></li></ul>` : ''}`;
  }
  return html`${head}${error}<ul class="list">${r.cards.map((c) => cardRow(s, c))}</ul>`;
}
