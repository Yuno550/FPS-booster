// "What will this change?": a button that opens the exact settings a fix or
// preset changes, each as it is now and as it will be. Built from what the
// scan read, so opening it changes nothing on the PC.
import { t } from '../i18n/index.js';
import { html, SafeHtml } from '../ui.js';
import type { FixChange } from '../types.js';

/** The button. Its open state lives in AppState.openPreview, so a redraw
 *  (live stats, a finished check) keeps it open. */
export function previewButton(id: string, open: boolean, label = t('preview.button')): SafeHtml {
  return html`<button class="link preview-toggle" data-action="togglePreview" data-arg="${id}" data-key="pv-${id}"
    aria-expanded="${String(open)}" aria-controls="pv-list-${id}">${open ? t('preview.hide') : label}</button>`;
}

/** The list: setting, where it lives, now and after. */
export function previewList(id: string, lines: FixChange[], restart?: string): SafeHtml {
  return html`
    <div class="preview" id="pv-list-${id}">
      <ul class="preview-list" aria-label="${t('preview.list')}">
        ${lines.map((c) => html`
          <li>
            <p class="preview-setting">${c.setting}</p>
            <p class="mono preview-place">${c.place}</p>
            <p class="preview-values"><span class="preview-now">${t('preview.now', { value: c.now })}</span>
              <span class="preview-arrow" aria-hidden="true">→</span><span class="sr-only">${t('preview.after')}</span>
              <span class="preview-new">${c.new}</span></p>
          </li>`)}
      </ul>
      ${restart ? html`<p class="hint">${t('preview.restart', { restart })}</p>` : ''}
    </div>`;
}
