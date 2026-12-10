// "Back up before applying?" (before Fixes, a GPU preset or Restore my setup)
// and the "Keep or Undo" banner (after Fixes or a preset changed something).
import { t } from '../i18n/index.js';
import { isBusy } from '../busy.js';
import { icon } from '../icons.js';
import { bannerCanUndo, picksCleanup } from '../applySafety.js';
import { html, SafeHtml } from '../ui.js';
import type { AppState } from '../types.js';

/** The dialog. The rest of the app is inert behind it (see main.ts), Esc
 *  closes it, and Back up & apply waits while something else is busy. */
export function applyConfirm(s: AppState): SafeHtml {
  const c = s.applyConfirm;
  if (!c) return html``;
  const busy = isBusy(s);
  const cleanup = c.kind === 'fixes' && picksCleanup(s);
  return html`
    <div class="welcome apply-confirm" role="dialog" aria-modal="true" aria-labelledby="confirm-title" aria-describedby="confirm-text">
      <div class="welcome-card confirm-card">
        <span class="confirm-icon" aria-hidden="true">${icon('shield')}</span>
        <h1 id="confirm-title">${t('confirm.title')}</h1>
        <p class="lead" id="confirm-text">${t('confirm.body')}${cleanup ? ` ${t('confirm.cleanup')}` : ''}</p>
        <div class="confirm-boxes">
          ${c.kind === 'preset'
            // Only Fixes and Restore my setup make a restore point.
            ? html`<p class="confirm-box-sub">${t('confirm.presetNote')}</p>`
            : html`<label class="confirm-box">
              <input type="checkbox" data-action="confirmRestorePoint" data-key="confirm-restore" ${s.settings.restorePoint ? html`checked` : ''}>
              <span><span class="confirm-box-title">${t('confirm.restorePoint')} <span class="tag tag-safety">${t('guide.safetyTag')}</span></span><span class="confirm-box-sub">${t('confirm.restorePointSub')}</span></span>
            </label>`}
          <label class="confirm-box">
            <input type="checkbox" data-action="confirmHide" data-key="confirm-hide" ${c.hide ? html`checked` : ''}>
            <span><span class="confirm-box-title">${t('confirm.hide')}</span><span class="confirm-box-sub">${t('confirm.hideSub')}</span></span>
          </label>
        </div>
        <div class="confirm-actions">
          <button class="btn" data-action="cancelApply" data-key="confirm-cancel">${t('confirm.cancel')}</button>
          <button class="btn btn-primary btn-glow" data-action="confirmApply" data-key="confirm-go" ${busy ? html`aria-disabled="true"` : ''}>${t('confirm.go')}</button>
        </div>
        ${busy ? html`<p class="hint" role="status">${t('confirm.busy')}</p>` : ''}
      </div>
    </div>`;
}

/** The banner, on every screen until Keep, Undo or Undo all. */
export function applyBanner(s: AppState): SafeHtml {
  const b = s.applyBanner;
  if (!b) return html``;
  const busy = isBusy(s);
  const canUndo = bannerCanUndo(b);
  return html`
    <section class="apply-banner" aria-labelledby="banner-text">
      <span class="apply-banner-icon" aria-hidden="true">${icon('shield')}</span>
      <div class="apply-banner-text">
        <p id="banner-text">${t('banner.text')}</p>
        ${b.cleaned ? html`<p class="hint">${t('banner.cleaned')}</p>` : ''}
      </div>
      <div class="callout-actions">
        ${canUndo
          ? html`<button class="btn" data-action="bannerUndo" data-key="banner-undo" ${busy ? html`aria-disabled="true"` : ''}>${s.busy === 'revert' ? t('banner.undoing') : t('banner.undo')}</button>`
          : ''}
        <button class="btn btn-primary" data-action="bannerKeep" data-key="banner-keep" ${busy ? html`aria-disabled="true"` : ''}>${t('banner.keep')}</button>
      </div>
    </section>`;
}
