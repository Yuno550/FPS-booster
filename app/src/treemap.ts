// The preview's copy of the Storage Map layout. The real app gets its boxes
// from core/src/treemap.rs; this is the same squarified layout (Bruls,
// Huizing and van Wijk, 2000), written again in TypeScript so the preview
// page can drill into the sample folders without the Rust side.
//
// Squarified means: lay boxes in rows, and keep adding the next box to the
// row while that makes the row's worst box closer to a square.
import type { MapCategory, MapEntry, MapTile, MapView } from './types.js';

/** The map's shape. The UI asks for this size and draws it as an SVG viewBox. */
export const MAP_W = 1000;
export const MAP_H = 625;
/** Boxes shown before the rest are added up as "Everything else". */
export const MAP_KEEP = 30;

/** How far from square the worst box in a row is, laid along `side`. */
function worst(row: number[], side: number): number {
  const sum = row.reduce((a, b) => a + b, 0);
  if (sum <= 0 || side <= 0) return Infinity;
  const max = Math.max(...row);
  const min = Math.min(...row);
  const s2 = side * side;
  const sum2 = sum * sum;
  return Math.max((s2 * max) / sum2, sum2 / (s2 * min));
}

const clamp01 = (v: number) => (Number.isFinite(v) ? Math.max(0, Math.min(1, v)) : 0);

/** `part` as a percent of `total`, to one decimal. */
export function share(part: number, total: number): number {
  return total > 0 ? Math.round((part * 1000) / total) / 10 : 0;
}

/** One box per size above zero, biggest first, in parts of the space (0 to 1). */
export function squarify(sizes: number[], width: number, height: number): MapTile[] {
  if (!(width > 0 && height > 0)) return [];
  const total = sizes.reduce((a, b) => a + Math.max(0, b), 0);
  if (total <= 0) return [];
  const order = sizes.map((_, i) => i).filter((i) => sizes[i] > 0).sort((a, b) => sizes[b] - sizes[a] || a - b);
  const scale = (width * height) / total;
  const areas = order.map((i) => sizes[i] * scale);
  const out: MapTile[] = [];
  const space = { x: 0, y: 0, w: width, h: height };
  let start = 0;
  while (start < areas.length) {
    const side = Math.min(space.w, space.h);
    let end = start + 1;
    while (end < areas.length && worst(areas.slice(start, end + 1), side) <= worst(areas.slice(start, end), side)) end += 1;
    const row = areas.slice(start, end);
    const rowSum = row.reduce((a, b) => a + b, 0);
    const lastRow = end === areas.length;
    const push = (k: number, x: number, y: number, w: number, h: number) => {
      const index = order[start + k];
      out.push({ index, x: clamp01(x / width), y: clamp01(y / height), w: clamp01(w / width), h: clamp01(h / height), share: share(sizes[index], total) });
    };
    if (space.w >= space.h) {
      const colW = lastRow ? space.w : Math.min(rowSum / space.h, space.w);
      let y = space.y;
      row.forEach((a, k) => {
        const h = k + 1 === row.length ? space.y + space.h - y : a / colW;
        push(k, space.x, y, colW, h);
        y += h;
      });
      space.x += colW;
      space.w -= colW;
    } else {
      const rowH = lastRow ? space.h : Math.min(rowSum / space.w, space.h);
      let x = space.x;
      row.forEach((a, k) => {
        const w = k + 1 === row.length ? space.x + space.w - x : a / rowH;
        push(k, x, space.y, w, rowH);
        x += w;
      });
      space.y += rowH;
      space.h -= rowH;
    }
    start = end;
  }
  return out;
}

/** A folder or file in the preview's sample drive. */
export interface SampleNode {
  name: string;
  bytes: number;
  category: MapCategory;
  children?: SampleNode[];
  /** Past the scan's depth until Look closer. */
  unread?: boolean;
}

/** Numbers each node, the way the Rust side keeps its folders. */
export function flatten(root: SampleNode): SampleNode[] {
  const all: SampleNode[] = [];
  const walk = (n: SampleNode) => {
    all.push(n);
    n.children?.forEach(walk);
  };
  walk(root);
  return all;
}

/** Folder `id`'s view, like core's treemap::view, for the preview. */
export function sampleView(root: SampleNode, id: number): MapView | null {
  const all = flatten(root);
  const node = all[id];
  if (!node?.children && !node?.unread) return null;
  const trail: SampleNode[] = [];
  const find = (n: SampleNode, path: SampleNode[]): boolean => {
    if (n === node) {
      trail.push(...path, n);
      return true;
    }
    return (n.children ?? []).some((c) => find(c, [...path, n]));
  };
  find(root, []);
  const parts = [...(node.children ?? [])].filter((c) => c.bytes > 0).sort((a, b) => b.bytes - a.bytes);
  const kept = parts.slice(0, MAP_KEEP);
  const keptSum = kept.reduce((a, c) => a + c.bytes, 0);
  const total = Math.max(node.bytes, keptSum);
  const rest = node.unread ? 0 : total - keptSum;
  const entries: MapEntry[] = kept.map((c) => ({
    id: all.indexOf(c),
    name: c.name,
    bytes: c.bytes,
    share: share(c.bytes, total),
    category: c.category,
    isDir: !!c.children || !!c.unread,
    restCount: 0,
    tile: null,
  }));
  if (rest > 0) {
    entries.push({ id: null, name: '', bytes: rest, share: share(rest, total), category: node.category, isDir: false, restCount: Math.max(1, parts.length - kept.length), tile: null });
  }
  for (const tile of squarify(entries.map((e) => e.bytes), MAP_W, MAP_H)) entries[tile.index].tile = tile;
  return { id, crumbs: trail.map((n) => ({ id: all.indexOf(n), name: n.name })), bytes: node.bytes, entries, needsScan: !!node.unread };
}
