// Reusable little pieces: on/off switches, risk badges, status icons.
import { icon } from '../icons.js';
import { riskText, statusText } from '../format.js';
import { html, SafeHtml } from '../ui.js';
import type { CheckStatus, Risk } from '../types.js';

/**
 * An on/off switch. role="switch" and aria-checked tell screen readers what
 * it is and whether it's on, which a plain <div> could never do.
 */
export function toggle(opts: { on: boolean; label: string; action: string; arg?: string; key: string; disabled?: boolean }): SafeHtml {
  return html`
    <button class="switch" role="switch" aria-checked="${String(opts.on)}" aria-label="${opts.label}"
      data-action="${opts.action}" data-arg="${opts.arg ?? ''}" data-key="${opts.key}"
      ${opts.disabled ? html`disabled` : ''}>
      <span class="switch-thumb"></span>
    </button>`;
}

export function riskBadge(risk: Risk): SafeHtml {
  return html`<span class="badge badge-${risk}">${riskText[risk]}</span>`;
}

const statusIcon = { good: 'check', warn: 'warn', bad: 'bad', info: 'info' } as const;

export function statusMark(status: CheckStatus): SafeHtml {
  // The icon has a text label next to it, so color is never the only signal.
  return html`<span class="status status-${status}">${icon(statusIcon[status])}<span>${statusText[status]}</span></span>`;
}
