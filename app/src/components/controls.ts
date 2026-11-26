// Reusable little pieces: on/off switches, risk badges, status icons.
import { riskText, statusText } from '../format.js';
import { html, SafeHtml } from '../ui.js';
import type { CheckStatus, Risk } from '../types.js';

/**
 * An on/off switch. role="switch" and aria-checked tell screen readers what
 * it is and whether it's on, which a plain <div> could never do.
 */
/**
 * `disabled` is for a switch that can never be used here. `busy` is for one
 * that's only waiting: it keeps keyboard focus (a real disabled would drop it)
 * and main.ts ignores its clicks, like the other aria-disabled buttons.
 */
export function toggle(opts: { on: boolean; label: string; action: string; arg?: string; key: string; disabled?: boolean; busy?: boolean }): SafeHtml {
  return html`
    <button class="switch" role="switch" aria-checked="${String(opts.on)}" aria-label="${opts.label}"
      data-action="${opts.action}" data-arg="${opts.arg ?? ''}" data-key="${opts.key}"
      ${opts.disabled ? html`disabled` : ''} ${opts.busy && !opts.disabled ? html`aria-disabled="true"` : ''}>
      <span class="switch-thumb"></span>
    </button>`;
}

export function riskBadge(risk: Risk): SafeHtml {
  return html`<span class="badge badge-${risk}">${riskText(risk)}</span>`;
}

/**
 * A small colored dot plus words. The words carry the meaning, so people who
 * can't tell the colors apart still get it.
 */
export function statusMark(status: CheckStatus): SafeHtml {
  return html`<span class="status status-${status}"><span class="dot" aria-hidden="true"></span>${statusText(status)}</span>`;
}
