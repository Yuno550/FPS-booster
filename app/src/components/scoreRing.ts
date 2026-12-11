// The PC score, drawn as the hawk's eye. This is TweakHawk's signature: no
// other optimizer has an eye, they all have a plain ring or gauge.
//
// From the outside in:
//   - a faint track and the score arc on top. The dash is one full circle
//     long, and stroke-dashoffset slides it back by the part that's missing,
//     so the arc can ease to a new score without redrawing it. Its color
//     from how good the score is (see scoreTone): coral to magenta while
//     there's work to do, gold to emerald once it's good.
//   - a dark socket, then the amber iris with fine lines through it.
//   - the dark pupil, which holds the number. The number is HTML on top, so
//     it stays crisp and screen readers never see the drawing.
//   - a small glint, and the brow: a shadow across the top of the iris that
//     gives the hawk its look. The brow stays above the pupil, so it never
//     covers the number.
// Every few seconds the eye blinks: two lids, clipped to the socket, close
// from the top and bottom and open again. Open is their resting state, so
// when motion is off the eye simply stays open.
// While a check runs the pupil slowly narrows and opens. Reduce motion,
// Windows' own animation setting and a running game stop that, like every
// other animation (styles.css). In Windows High Contrast the drawing is
// hidden and a plain ring is left.
// Every color comes from styles.css, so this file holds no colors.
import { t } from '../i18n/index.js';
import { scoreTone } from '../format.js';
import { html, SafeHtml } from '../ui.js';

/** Each eye gets its own gradient ids, so two eyes on one page don't share them. */
let nextId = 0;

/** A number with at most two decimals, so the SVG stays short. */
const n = (v: number) => Math.round(v * 100) / 100;

export interface EyeParts {
  c: number; stroke: number; arcR: number; socketR: number; irisR: number; pupilR: number;
  /** The brow path, and its lowest y over the pupil (tests check it clears the pupil). */
  brow: string;
}

/** The eye's geometry for one size. Exported so tests can check it. */
export function eyeParts(size: number): EyeParts {
  const stroke = size < 130 ? 8 : 9;
  const c = size / 2;
  const arcR = (size - stroke) / 2;
  const socketR = arcR - stroke / 2 - 3;
  const irisR = socketR - 4;
  const pupilR = irisR * 0.64;
  // The brow: along the top of the socket, then a curve back across that
  // dips lower on the left (toward the beak) than on the right.
  const leftY = c - socketR * 0.08;
  const rightY = c - socketR * 0.32;
  const xL = c - Math.sqrt(socketR ** 2 - (c - leftY) ** 2);
  const xR = c + Math.sqrt(socketR ** 2 - (c - rightY) ** 2);
  const top = c - pupilR - irisR * 0.12;
  const brow = `M${n(xL)} ${n(leftY)} A${n(socketR)} ${n(socketR)} 0 0 1 ${n(xR)} ${n(rightY)}`
    + ` C${n(c + socketR * 0.45)} ${n(top - irisR * 0.08)} ${n(c - socketR * 0.35)} ${n(top - irisR * 0.1)} ${n(xL)} ${n(leftY)}Z`;
  return { c, stroke, arcR, socketR, irisR, pupilR, brow };
}

/** `score` null = not checked yet: a dim eye with a dash.
 *  `scanning` = a check is running, so the pupil moves. */
export function scoreRing(score: number | null, size = 168, scanning = false): SafeHtml {
  const { c, stroke, arcR, socketR, irisR, pupilR, brow } = eyeParts(size);
  const circumference = 2 * Math.PI * arcR;
  const filled = (Math.max(0, Math.min(100, score ?? 0)) / 100) * circumference;
  const id = `eye-${nextId++}`;
  // Fine lines through the iris, from the pupil's edge out.
  let lines = '';
  for (let i = 0; i < 40; i++) {
    const a = (i / 40) * Math.PI * 2;
    const r1 = pupilR + 1.5;
    const r2 = irisR - 1.5;
    lines += `M${n(c + Math.cos(a) * r1)} ${n(c + Math.sin(a) * r1)}L${n(c + Math.cos(a) * r2)} ${n(c + Math.sin(a) * r2)}`;
  }
  return html`
    <div class="score-ring hawk-eye tone-${score === null ? 'none' : scoreTone(score)}${scanning ? ' is-scanning' : ''}" role="img"
      aria-label="${score === null ? t('score.notChecked') : t('score.label', { score })}">
      <svg width="${size}" height="${size}" viewBox="0 0 ${size} ${size}" aria-hidden="true">
        <defs>
          <linearGradient id="${id}-arc" x1="0" y1="0" x2="1" y2="1">
            <stop class="ring-stop-a" offset="0"/>
            <stop class="ring-stop-b" offset="1"/>
          </linearGradient>
          <radialGradient id="${id}-iris" cx="50%" cy="50%" r="50%">
            <stop class="iris-stop-1" offset="0.64"/>
            <stop class="iris-stop-2" offset="0.8"/>
            <stop class="iris-stop-3" offset="0.94"/>
            <stop class="iris-stop-4" offset="1"/>
          </radialGradient>
          <clipPath id="${id}-lid"><circle cx="${c}" cy="${c}" r="${n(socketR)}"/></clipPath>
        </defs>
        <circle class="ring-track" cx="${c}" cy="${c}" r="${n(arcR)}" stroke-width="${stroke}" fill="none"/>
        <circle class="ring-arc" cx="${c}" cy="${c}" r="${n(arcR)}" stroke-width="${stroke}" fill="none" stroke="url(#${id}-arc)"
          stroke-linecap="round" stroke-dasharray="${n(circumference)} ${n(circumference)}" stroke-dashoffset="${n(circumference - filled)}" transform="rotate(-90 ${c} ${c})"/>
        <g class="eye-art">
          <circle class="eye-socket" cx="${c}" cy="${c}" r="${n(socketR)}"/>
          <circle class="eye-iris" cx="${c}" cy="${c}" r="${n(irisR)}" fill="url(#${id}-iris)"/>
          <path class="eye-lines" d="${lines}"/>
          <circle class="eye-pupil" cx="${c}" cy="${c}" r="${n(pupilR)}"/>
          <ellipse class="eye-glint" cx="${n(c - pupilR * 0.82)}" cy="${n(c - pupilR * 0.6)}" rx="${n(pupilR * 0.17)}" ry="${n(pupilR * 0.1)}"
            transform="rotate(-35 ${n(c - pupilR * 0.82)} ${n(c - pupilR * 0.6)})"/>
          <path class="eye-brow" d="${brow}"/>
          <g class="eye-lids" clip-path="url(#${id}-lid)">
            <rect class="eye-lid eye-lid-top" x="${n(c - socketR)}" y="${n(c - socketR)}" width="${n(socketR * 2)}" height="${n(socketR + 1)}"/>
            <rect class="eye-lid eye-lid-bottom" x="${n(c - socketR)}" y="${n(c - 1)}" width="${n(socketR * 2)}" height="${n(socketR + 1)}"/>
          </g>
        </g>
      </svg>
      <div class="score-center">
        <span class="score-number">${score ?? '–'}</span>
        <span class="score-caption">${score === null ? t('score.captionNone') : t('score.caption')}</span>
      </div>
    </div>`;
}
