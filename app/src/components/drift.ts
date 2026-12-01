// Drift Guard on Home: "My Known-Good Setup" and the Drift Banner.
// Saving the copy and comparing with it only read Windows. "Restore my setup"
// first shows what it will change, then uses the normal fixes and preset,
// which save a backup first and read every value back.
import { t } from '../i18n/index.js';
import { isBusy } from '../busy.js';
import { restorableFixes, savedDate } from '../format.js';
import { icon } from '../icons.js';
import { html, SafeHtml } from '../ui.js';
import type { AppState } from '../types.js';
import { previewList } from './preview.js';

/** What "Restore my setup" will change, before anything runs. */
function restorePreview(s: AppState): SafeHtml {
  const d = s.drift!;
  const fixes = restorableFixes(s);
  const card = d.preset ? s.presets?.presets.find((p) => p.id === d.preset) : undefined;
  const busy = isBusy(s);
  return html`
    <div class="drift-preview" id="drift-preview">
      <p class="row-sub">${t('drift.previewIntro')}</p>
      <ul class="list">
        ${fixes.map((f) => html`
          <li class="row"><div class="row-text">
            <p class="row-title">${f.title}</p>
            ${f.changes?.length ? previewList(`drift-${f.id}`, f.changes, f.restart) : html`<p class="row-sub">${f.why}</p>`}
          </div></li>`)}
        ${card ? html`<li class="row"><div class="row-text"><p class="row-title">${t('proof.thePreset', { name: card.name })}</p><p class="row-sub">${t('drift.presetNote')}</p></div></li>` : ''}
      </ul>
      <p class="hint">${t('drift.backupNote')}</p>
      <div class="callout-actions">
        <button class="btn btn-primary" data-action="askApply" data-arg="restore" data-key="drift-restore-now" ${busy ? html`aria-disabled="true"` : ''}>${s.busy === 'restore' ? t('drift.restoring') : t('drift.restoreNow')}</button>
        <button class="btn" data-action="toggleDriftRestore" data-key="drift-cancel">${t('drift.cancel')}</button>
      </div>
    </div>`;
}

/** The banner: what changed since the known-good copy, and the way back. */
export function driftBanner(s: AppState): SafeHtml {
  const d = s.drift;
  if (!d || s.scan.phase !== 'done') return html``;
  const canRestore = restorableFixes(s).length > 0 || (!!d.preset && !!s.presets?.presets.some((p) => p.id === d.preset));
  const n = d.items.length;
  const title = n === 0
    ? t('drift.titleSettings', { date: savedDate(d.savedAt) })
    : n === 1 ? t('drift.titleOne', { date: savedDate(d.savedAt) }) : t('drift.titleMany', { n, date: savedDate(d.savedAt) });
  return html`
    <section class="callout callout-wrap drift" role="region" aria-labelledby="drift-title">
      ${icon('info')}
      <div class="drift-body">
        <h2 class="drift-title" id="drift-title">${title}</h2>
        ${n ? html`<ul class="drift-list">${d.items.map((i) => html`<li><strong>${i.area}:</strong> ${t('drift.wasNow', { was: i.was, now: i.now })}</li>`)}</ul>` : ''}
        ${d.explainOnly > 0 ? html`<p class="row-sub">${d.explainOnly === 1 ? t('drift.explainOne') : t('drift.explainMany', { n: d.explainOnly })}</p>` : ''}
        ${canRestore && !s.driftOpen
          ? html`<div class="callout-actions"><button class="btn btn-primary" data-action="toggleDriftRestore" data-key="drift-open" aria-expanded="false" aria-controls="drift-preview" ${isBusy(s) ? html`aria-disabled="true"` : ''}>${t('drift.restore')}</button></div>`
          : ''}
        ${canRestore && s.driftOpen ? restorePreview(s) : ''}
      </div>
    </section>`;
}

/** "My Known-Good Setup": save it, see when, or forget it. */
export function knownGoodPanel(s: AppState): SafeHtml {
  if (s.scan.phase !== 'done') return html``;
  const k = s.knownGood;
  // aria-disabled, not disabled: a disabled button drops keyboard focus.
  const busy = isBusy(s) ? html`aria-disabled="true"` : '';
  return html`
    <section class="group" aria-labelledby="known-good-title">
      <h2 class="group-title" id="known-good-title">${t('drift.knownGood')}</h2>
      <div class="panel known-good">
        ${k
          ? html`<p class="row-sub">${s.drift ? t('drift.savedChanged', { date: savedDate(k.savedAt), score: k.score }) : t('drift.savedSame', { date: savedDate(k.savedAt), score: k.score })}</p>
              <div class="callout-actions">
                <button class="btn" data-action="saveKnownGood" data-key="kg-save" ${busy}>${s.busy === 'knownGood' ? t('drift.saving') : t('drift.saveAgain')}</button>
                <button class="btn" data-action="forgetKnownGood" data-key="kg-forget" ${busy}>${t('drift.forget')}</button>
              </div>`
          : html`<p class="row-sub">${t('drift.intro')}</p>
              <div class="callout-actions">
                <button class="btn" data-action="saveKnownGood" data-key="kg-save" ${busy}>${s.busy === 'knownGood' ? t('drift.saving') : t('drift.save')}</button>
              </div>`}
        <p class="group-note">${t('drift.note')}</p>
      </div>
    </section>`;
}
