// Storage Sense status card on This PC: shows whether Windows Storage Sense
// is on or off, its schedule, and any automatic cleanup thresholds.
// Strictly read-only: never changes Windows Storage Sense or deletes files.
import { t } from '../i18n/index.js';
import type { TextKey } from '../i18n/en.js';
import { icon } from '../icons.js';
import { html, SafeHtml } from '../ui.js';
import type { AppState, StorageSenseCard } from '../types.js';

function row(label: TextKey, value: string): SafeHtml {
  return html`<li class="row"><div class="row-text"><p class="row-title">${t(label)}</p></div><p class="row-value muted">${value}</p></li>`;
}

/** Sample cards for the preview: gaming laptop has Storage Sense on (weekly),
 *  other sample PCs show it off. */
function sampleStorageSense(samplePc: string): StorageSenseCard {
  if (samplePc === 'gaming') {
    return {
      state: 'on',
      managedByPolicy: false,
      summary: t('storageSense.sampleOn.summary'),
      schedule: t('storageSense.sampleOn.schedule'),
      recycleBin: t('storageSense.sampleOn.recycle'),
      downloads: t('storageSense.sampleOn.downloads'),
      tempFiles: true,
      tip: t('storageSense.sampleOn.tip'),
      error: null,
    };
  }
  return {
    state: 'off',
    managedByPolicy: false,
    summary: t('storageSense.sampleOff.summary'),
    schedule: null,
    recycleBin: null,
    downloads: null,
    tempFiles: null,
    tip: t('storageSense.sampleOff.tip'),
    error: null,
  };
}

/** What the card shows: the real reading in the app, the sample PC in preview. */
export function shownStorageSense(s: AppState): StorageSenseCard | null {
  return s.real ? s.storageSense : (s.storageSense ?? sampleStorageSense(s.samplePc));
}

/** The Storage Sense status group on This PC (below Battery health). */
export function storageSenseGroup(s: AppState): SafeHtml {
  const card = shownStorageSense(s);
  if (!card) {
    return html`
      <section class="group" aria-labelledby="set-storage-sense">
        <h2 class="group-title" id="set-storage-sense">${t('storageSense.group')}</h2>
        ${s.storageSenseError
          ? html`<p class="callout" role="status">${icon('warn')}<span>${t('storageSense.error', { error: s.storageSenseError })}</span></p>`
          : html`<p class="group-note" role="status">${t('storageSense.loading')}</p>`}
      </section>`;
  }

  const err = s.storageSenseError || card.error || '';
  const rows: SafeHtml[] = [row('storageSense.status', card.summary)];
  if (card.state === 'on') {
    if (card.schedule) rows.push(row('storageSense.schedule', card.schedule));
    if (card.tempFiles !== null) {
      rows.push(row('storageSense.tempFiles', card.tempFiles ? t('storageSense.yes') : t('storageSense.no')));
    }
    if (card.recycleBin) rows.push(row('storageSense.recycleBin', card.recycleBin));
    if (card.downloads) rows.push(row('storageSense.downloads', card.downloads));
  }

  return html`
    <section class="group" aria-labelledby="set-storage-sense">
      <h2 class="group-title" id="set-storage-sense">${t('storageSense.group')}</h2>
      <p class="group-note">${t('storageSense.note')}</p>
      ${err ? html`<p class="callout" role="status">${icon('warn')}<span>${t('storageSense.error', { error: err })}</span></p>` : ''}
      <ul class="list">${rows}</ul>
      <p class="hint">${card.tip}</p>
      <p class="settings-link"><button class="btn btn-small" data-action="openSettings" data-arg="storageSense" data-key="settings-storage">${t('settingsLink.storageSense')}</button></p>
    </section>`;
}
