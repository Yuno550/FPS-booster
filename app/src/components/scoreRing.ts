// The round PC score. Two circles: a faint track and a solid arc on top.
// The arc length comes from stroke-dasharray: "how much line, then how much gap".
// One flat color, picked by how good the score is (see scoreTone).
import { t } from '../i18n/index.js';
import { scoreTone } from '../format.js';
import { html, SafeHtml } from '../ui.js';

/** `score` null = not checked yet: an empty ring with a dash. */
export function scoreRing(score: number | null, size = 168): SafeHtml {
  const stroke = 10;
  const r = (size - stroke) / 2;
  const circumference = 2 * Math.PI * r;
  const filled = (Math.max(0, Math.min(100, score ?? 0)) / 100) * circumference;
  const c = size / 2;
  return html`
    <div class="score-ring tone-${score === null ? 'none' : scoreTone(score)}" role="img"
      aria-label="${score === null ? t('score.notChecked') : t('score.label', { score })}">
      <svg width="${size}" height="${size}" viewBox="0 0 ${size} ${size}" aria-hidden="true">
        <circle class="ring-track" cx="${c}" cy="${c}" r="${r}" stroke-width="${stroke}" fill="none"/>
        <circle class="ring-arc" cx="${c}" cy="${c}" r="${r}" stroke-width="${stroke}" fill="none"
          stroke-linecap="round" stroke-dasharray="${filled} ${circumference}" transform="rotate(-90 ${c} ${c})"/>
      </svg>
      <div class="score-center">
        <span class="score-number">${score ?? '–'}</span>
        <span class="score-caption">${score === null ? t('score.captionNone') : t('score.caption')}</span>
      </div>
    </div>`;
}
