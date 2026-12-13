// The words on the game strip, kept apart from the strip page so tests can
// check them without a window. No DOM and no calls to Windows here.
import type { LiveReading, StripCorner } from './types.js';

/** The four corners, in the order Settings shows them. */
export const STRIP_CORNERS: readonly StripCorner[] = ['topLeft', 'topRight', 'bottomLeft', 'bottomRight'];

export function isStripCorner(value: unknown): value is StripCorner {
  return typeof value === 'string' && (STRIP_CORNERS as readonly string[]).includes(value);
}

/** A percent from 0 to 100, or a dash when Windows hasn't counted it yet. */
function percent(n: number | null | undefined): string {
  if (typeof n !== 'number' || !Number.isFinite(n)) return '–';
  return `${Math.round(Math.min(100, Math.max(0, n)))}%`;
}

function gb(n: number): string {
  return Number.isFinite(n) && n >= 0 ? n.toFixed(1) : '–';
}

/** One line for the strip, like "CPU 23% · GPU 87% · RAM 9.4/16.0 GB".
 *  `null` (no reading yet) shows dashes instead of made-up numbers. */
export function stripText(r: LiveReading | null): string {
  if (!r) return 'CPU – · GPU – · RAM –';
  const ram = Number.isFinite(r.ramTotalGb) && r.ramTotalGb > 0 ? `${gb(r.ramUsedGb)}/${gb(r.ramTotalGb)} GB` : '–';
  return `CPU ${percent(r.cpu)} · GPU ${percent(r.gpu)} · RAM ${ram}`;
}
