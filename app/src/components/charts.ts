// Hand-made SVG charts. No chart library, so the app stays small and you can
// see exactly how a chart is just math that turns numbers into x,y points.
import { t } from '../i18n/index.js';
import { html, SafeHtml } from '../ui.js';

export type Tone = 'blue' | 'orange' | 'pink';
const toneColor: Record<Tone, string> = { blue: '#3FB8F2', orange: '#FC734D', pink: '#F27DBE' };

/** Maps a list of numbers to "x,y x,y ..." points inside a width x height box. */
function toPoints(values: number[], width: number, height: number, min: number, max: number): string {
  const span = max - min || 1;
  const stepX = values.length > 1 ? width / (values.length - 1) : 0;
  return values
    .map((v, i) => `${(i * stepX).toFixed(1)},${(height - ((v - min) / span) * height).toFixed(1)}`)
    .join(' ');
}

/** Small line chart for the live stat cards. */
export function sparkline(values: number[], min: number, max: number, tone: Tone, id: string): SafeHtml {
  const w = 200;
  const h = 48;
  const pts = toPoints(values, w, h, min, max);
  const color = toneColor[tone];
  return html`
    <svg class="sparkline" viewBox="0 0 ${w} ${h}" preserveAspectRatio="none" aria-hidden="true">
      <defs>
        <linearGradient id="${id}" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stop-color="${color}" stop-opacity="0.18"/>
          <stop offset="1" stop-color="${color}" stop-opacity="0"/>
        </linearGradient>
      </defs>
      <polygon points="${`0,${h} ${pts} ${w},${h}`}" fill="url(#${id})"/>
      <polyline points="${pts}" fill="none" stroke="${color}" stroke-width="1.5" vector-effect="non-scaling-stroke"
        stroke-linejoin="round" stroke-linecap="round"/>
    </svg>`;
}

/** Frame time chart: two lines, before (muted) and after (bright). Lower is better. */
export function frameTimeChart(before: number[], after: number[]): SafeHtml {
  const w = 640;
  const h = 200;
  const max = Math.ceil(Math.max(...before, ...after) / 5) * 5 + 5;
  const gridLines = [0, 0.25, 0.5, 0.75, 1].map((f) => {
    const y = h - f * h;
    return html`
      <line x1="0" x2="${w}" y1="${y}" y2="${y}" class="chart-grid"/>
      <text x="4" y="${Math.max(12, y - 4)}" class="chart-label">${t('chart.ms', { n: Math.round(f * max) })}</text>`;
  });
  return html`
    <svg class="frame-chart" viewBox="0 0 ${w} ${h}" role="img"
      aria-label="${t('chart.frameTimes')}">
      ${gridLines}
      <polyline points="${toPoints(before, w, h, 0, max)}" class="line-before" fill="none" vector-effect="non-scaling-stroke"/>
      <polyline points="${toPoints(after, w, h, 0, max)}" class="line-after" fill="none" vector-effect="non-scaling-stroke"/>
    </svg>`;
}

/**
 * Every how many points a date and score are written, so they don't run into
 * each other on a long history: about 48 px apart at the chart's own width.
 * The newest point always gets one.
 */
export function labelEvery(points: number, width = 584): number {
  if (points <= 1) return 1;
  return Math.max(1, Math.ceil(48 / (width / (points - 1))));
}

/** Score history line with a dot and number on each scan. */
export function trendChart(scores: number[], labels: string[]): SafeHtml {
  const w = 640;
  const h = 180;
  const pad = 28;
  const innerW = w - pad * 2;
  const innerH = h - pad * 2;
  const stepX = scores.length > 1 ? innerW / (scores.length - 1) : 0;
  const pt = (s: number, i: number) => ({ x: pad + i * stepX, y: pad + innerH - (s / 100) * innerH });
  const pts = scores.map(pt);
  const line = pts.map((p) => `${p.x.toFixed(1)},${p.y.toFixed(1)}`).join(' ');
  return html`
    <svg class="trend-chart" viewBox="0 0 ${w} ${h}" role="img"
      aria-label="${t('chart.scoreHistory', { scores: scores.join(', ') })}">
      ${[0, 50, 100].map((v) => {
        const y = pad + innerH - (v / 100) * innerH;
        return html`<line x1="${pad}" x2="${w - pad}" y1="${y}" y2="${y}" class="chart-grid"/>`;
      })}
      <polyline points="${line}" fill="none" stroke="#3FB8F2" stroke-width="2" stroke-linejoin="round"/>
      ${pts.map((p, i) => {
        const every = labelEvery(pts.length, innerW);
        const written = i === pts.length - 1 || ((pts.length - 1 - i) % every === 0 && pts.length - 1 - i >= every);
        return html`
        <circle cx="${p.x}" cy="${p.y}" r="4" class="trend-dot"/>
        ${written ? html`<text x="${p.x}" y="${p.y - 12}" text-anchor="middle" class="chart-value">${scores[i]}</text>
        <text x="${p.x}" y="${h - 6}" text-anchor="middle" class="chart-label">${labels[i]}</text>` : ''}`;
      })}
    </svg>`;
}
