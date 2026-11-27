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

/**
 * A smooth line through a few points, for the Before & After card. Each point
 * is one real test, so the line only bends between them, it adds no data.
 * The curve is a Catmull-Rom spline turned into Bezier segments, with flat
 * ends so two points make a soft S instead of a straight ramp.
 */
export function smoothLine(values: number[], id: string): SafeHtml {
  const w = 240;
  const h = 64;
  const pad = 6;
  if (values.length < 2) return html``;
  const lo = Math.min(...values);
  const hi = Math.max(...values);
  // The band covers at least a quarter of the top value, so a 6% gain looks
  // like a gentle rise, not a wall. The line shows the change honestly.
  const span = Math.max(hi - lo, hi * 0.25) || 1;
  const pts = values.map((v, i) => ({
    x: (i / (values.length - 1)) * w,
    // Equal values sit in the middle instead of on the floor.
    y: hi === lo ? h / 2 : h - pad - ((v - lo) / span) * (h - pad * 2),
  }));
  let d = `M${pts[0].x.toFixed(1)},${pts[0].y.toFixed(1)}`;
  for (let i = 0; i < pts.length - 1; i++) {
    const p0 = pts[Math.max(0, i - 1)];
    const p1 = pts[i];
    const p2 = pts[i + 1];
    const p3 = pts[Math.min(pts.length - 1, i + 2)];
    // Flat at both ends.
    const c1y = i === 0 ? p1.y : p1.y + (p2.y - p0.y) / 6;
    const c2y = i + 1 === pts.length - 1 ? p2.y : p2.y - (p3.y - p1.y) / 6;
    const c1x = p1.x + (p2.x - p0.x) / 6 + (i === 0 ? (p2.x - p1.x) / 6 : 0);
    const c2x = p2.x - (p3.x - p1.x) / 6 - (i + 1 === pts.length - 1 ? (p2.x - p1.x) / 6 : 0);
    d += ` C${c1x.toFixed(1)},${c1y.toFixed(1)} ${c2x.toFixed(1)},${c2y.toFixed(1)} ${p2.x.toFixed(1)},${p2.y.toFixed(1)}`;
  }
  return html`
    <svg class="smooth-line" viewBox="0 0 ${w} ${h}" preserveAspectRatio="none" aria-hidden="true">
      <defs>
        <linearGradient id="${id}-fill" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stop-color="#3FB8F2" stop-opacity="0.32"/>
          <stop offset="1" stop-color="#3FB8F2" stop-opacity="0"/>
        </linearGradient>
        <linearGradient id="${id}-stroke" x1="0" y1="0" x2="1" y2="0">
          <stop offset="0" stop-color="#3FB8F2" stop-opacity="0.55"/>
          <stop offset="1" stop-color="#8FDBFF"/>
        </linearGradient>
      </defs>
      <path d="${`${d} L${w},${h} L0,${h} Z`}" fill="url(#${id}-fill)"/>
      <path class="smooth-line-glow" d="${d}" fill="none" stroke="#3FB8F2" stroke-width="6" stroke-opacity="0.18" vector-effect="non-scaling-stroke" stroke-linecap="round"/>
      <path d="${d}" fill="none" stroke="url(#${id}-stroke)" stroke-width="2.25" vector-effect="non-scaling-stroke" stroke-linecap="round" stroke-linejoin="round"/>
    </svg>`;
}
