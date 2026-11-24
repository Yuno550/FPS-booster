// The big round PC score. It's two circles: a faint track and a colored arc.
// The arc length comes from stroke-dasharray: "how much line, then how much gap".
import { html, SafeHtml } from '../ui.js';

let ringCount = 0;

export function scoreRing(score: number, size = 200, caption = 'out of 100'): SafeHtml {
  const id = `ring-grad-${ringCount++}`; // each SVG gradient needs its own id
  const stroke = 14;
  const r = (size - stroke) / 2;
  const circumference = 2 * Math.PI * r;
  const filled = (Math.max(0, Math.min(100, score)) / 100) * circumference;
  return html`
    <div class="score-ring" role="img" aria-label="${`PC score ${score} out of 100`}">
      <svg width="${size}" height="${size}" viewBox="0 0 ${size} ${size}" aria-hidden="true">
        <defs>
          <linearGradient id="${id}" x1="0" y1="0" x2="1" y2="1">
            <stop offset="0" stop-color="#0297DE"/>
            <stop offset="0.6" stop-color="#D83995"/>
            <stop offset="1" stop-color="#FC734D"/>
          </linearGradient>
        </defs>
        <circle class="ring-track" cx="${size / 2}" cy="${size / 2}" r="${r}" stroke-width="${stroke}" fill="none"/>
        <circle class="ring-arc" cx="${size / 2}" cy="${size / 2}" r="${r}" stroke-width="${stroke}" fill="none"
          stroke="url(#${id})" stroke-linecap="round"
          stroke-dasharray="${filled} ${circumference}"
          transform="rotate(-90 ${size / 2} ${size / 2})"/>
      </svg>
      <div class="score-center">
        <span class="score-number">${score}</span>
        <span class="score-caption">${caption}</span>
      </div>
    </div>`;
}
