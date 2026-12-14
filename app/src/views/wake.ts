// The Wake-cause explainer card on This PC: what last woke the PC from sleep
// (powercfg /lastwake) and which devices are allowed to wake it
// (powercfg /devicequery wake_armed). Strictly read only: nothing here turns
// off devices or changes Windows sleep settings.
import { t } from '../i18n/index.js';
import type { TextKey } from '../i18n/en.js';
import { icon } from '../icons.js';
import { html, SafeHtml } from '../ui.js';
import type { AppState, WakeCard, WakeKind, WakeSource } from '../types.js';

const KIND_TAG: Record<WakeKind, TextKey> = {
  powerButton: 'wake.kind.powerButton',
  device: 'wake.kind.device',
  timer: 'wake.kind.timer',
  other: 'wake.kind.other',
};

function kindTag(kind: WakeKind): SafeHtml {
  const key = Object.prototype.hasOwnProperty.call(KIND_TAG, kind) ? KIND_TAG[kind] : 'wake.kind.other';
  const tone = kind === 'powerButton' ? 'tag-good' : kind === 'other' ? 'tag-neutral' : 'tag-attention';
  return html`<span class="tag tag-result ${tone}">${t(key)}</span>`;
}

function sourceRow(src: WakeSource): SafeHtml {
  return html`
    <li class="row">
      <div class="row-text">
        <p class="row-title">${src.label} ${kindTag(src.kind)}</p>
        ${src.detail ? html`<p class="row-note">${src.detail}</p>` : ''}
        <p class="row-note">${src.explain}</p>
      </div>
    </li>`;
}

/** Sample wake cards for browser preview: the gaming laptop shows a Wi-Fi
 *  wake; the other sample PCs show a normal power-button wake. */
export function sampleWake(samplePc: string): WakeCard {
  if (samplePc === 'gaming') {
    return {
      status: 'found',
      sources: [
        {
          kind: 'device',
          label: 'Intel(R) Wi-Fi 6E AX211 160MHz',
          detail: null,
          explain: t('wake.sample.wifiExplain'),
        },
      ],
      armed: ['Intel(R) Wi-Fi 6E AX211 160MHz', 'HID-compliant mouse'],
      armedError: null,
      error: null,
      source: t('wake.sample.source'),
    };
  }
  return {
    status: 'found',
    sources: [
      {
        kind: 'powerButton',
        label: t('wake.kind.powerButton'),
        detail: null,
        explain: t('wake.sample.powerExplain'),
      },
    ],
    armed: ['HID Keyboard Device', 'HID-compliant mouse'],
    armedError: null,
    error: null,
    source: t('wake.sample.source'),
  };
}

/** The card on show: the real one in the app, the sample PC's in the preview. */
export function shownWake(s: AppState): WakeCard | null {
  return s.real ? s.wake : sampleWake(s.samplePc);
}

/** The Wake-cause explainer group for This PC. */
export function wakeGroup(s: AppState): SafeHtml {
  const card = shownWake(s);
  if (!card) {
    return html`
      <section class="group" aria-labelledby="set-wake">
        <div class="group-head">
          <h2 class="group-title" id="set-wake">${t('wake.group')}</h2>
          ${s.real && s.wakeError ? html`<button class="btn btn-small" data-action="loadWake" data-key="wake-refresh">${t('wake.refresh')}</button>` : ''}
        </div>
        ${s.wakeError
          ? html`<p class="callout" role="status">${icon('warn')}<span>${t('wake.error', { error: s.wakeError })}</span></p>`
          : html`<p class="group-note" role="status">${t('wake.loading')}</p>`}
      </section>`;
  }

  let body: SafeHtml;
  if (card.status === 'found' && card.sources.length > 0) {
    body = html`<ul class="list" aria-label="${t('wake.sourcesLabel')}">${card.sources.map(sourceRow)}</ul>`;
  } else if (card.status === 'noHistory') {
    body = html`<p class="group-note">${t('wake.noHistory')}</p>`;
  } else if (card.status === 'noSource') {
    body = html`<p class="group-note">${t('wake.noSource')}</p>`;
  } else {
    body = html`<p class="callout" role="status">${icon('warn')}<span>${t('wake.unknown', { error: card.error || t('wake.unknownFallback') })}</span></p>`;
  }

  const armedBlock = card.armedError
    ? html`<p class="callout" role="status">${icon('warn')}<span>${t('wake.armedError', { error: card.armedError })}</span></p>`
    : card.armed.length > 0
      ? html`
        <ul class="list" aria-label="${t('wake.armedLabel')}">
          ${card.armed.map((name) => html`<li class="row"><div class="row-text"><p class="row-title">${name}</p></div></li>`)}
        </ul>`
      : html`<p class="group-note">${t('wake.armedNone')}</p>`;

  return html`
    <section class="group" aria-labelledby="set-wake">
      <div class="group-head">
        <h2 class="group-title" id="set-wake">${t('wake.group')}</h2>
        ${s.real ? html`<button class="btn btn-small" data-action="loadWake" data-key="wake-refresh">${t('wake.refresh')}</button>` : ''}
      </div>
      <p class="group-note">${t('wake.note')}</p>
      ${body}
      <h3 class="group-sub" id="set-wake-armed">${t('wake.armedTitle')}</h3>
      <p class="group-note">${t('wake.armedNote')}</p>
      ${armedBlock}
      <p class="group-note">${t('wake.readOnly')}${card.source ? html` · ${card.source}` : ''}</p>
    </section>`;
}
