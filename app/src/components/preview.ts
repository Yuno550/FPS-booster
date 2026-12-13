// "What will this change?": a button that opens the exact settings a fix or
// preset changes, each as it is now and as it will be. Built from what the
// scan read, so opening it changes nothing on the PC.
import { t } from '../i18n/index.js';
import { html, SafeHtml } from '../ui.js';
import type { FixChange } from '../types.js';
import { looksTechnical, plainValue } from '../plainValues.js';

/** The value in plain words; a raw one (registry value, GUID) waits under
 *  Technical details. */
function shown(v: string, after: boolean): string {
  if (looksTechnical(v)) return after ? t('preview.newSetting') : t('preview.yourSetting');
  return plainValue(v);
}

/** The button. Its open state lives in AppState.openPreview, so a redraw
 *  (live stats, a finished check) keeps it open. */
export function previewButton(id: string, open: boolean, label = t('preview.button')): SafeHtml {
  return html`<button class="link preview-toggle" data-action="togglePreview" data-arg="${id}" data-key="pv-${id}"
    aria-expanded="${String(open)}" aria-controls="pv-list-${id}">${open ? t('preview.hide') : label}</button>`;
}

/** The list: setting, now and after, then where it lives and the raw values
 *  behind Technical details. */
export function previewList(id: string, lines: FixChange[], restart?: string): SafeHtml {
  return html`
    <div class="preview" id="pv-list-${id}">
      <ul class="preview-list" aria-label="${t('preview.list')}">
        ${lines.map((c) => html`
          <li>
            <p class="preview-setting">${c.setting}</p>
            <p class="preview-values"><span class="preview-now">${t('preview.now', { value: shown(c.now, false) })}</span>
              <span class="preview-arrow"><span aria-hidden="true">→</span> <span class="sr-only">${t('preview.after')} </span></span>
              <span class="preview-new">${shown(c.new, true)}</span></p>
            <details class="tech">
              <summary>${t('preview.technical')}</summary>
              <p class="mono preview-place">${c.place}</p>
              ${c.now !== shown(c.now, false) || c.new !== shown(c.new, true)
                ? html`<p class="mono">${c.now} → ${c.new}</p>`
                : ''}
            </details>
          </li>`)}
      </ul>
      ${restart ? html`<p class="hint">${t('preview.restart', { restart })}</p>` : ''}
    </div>`;
}
