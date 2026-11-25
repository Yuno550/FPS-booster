// Compares two saved fps tests ("A" and "B"). Pure logic, no screen code, so
// it runs the same in the browser preview and the Windows app.
//
// Only measured numbers go in. A change under 3% is "too close to call",
// because two runs of the same game on the same settings differ by about
// that much anyway.
import type { FpsRun, FpsTestResult } from './types.js';

export const PRESET_NAMES: Record<string, string> = { maxfps: 'Max FPS', balanced: 'Balanced', quality: 'Best Quality' };

export const FIX_NAMES: Record<string, string> = {
  power: 'High performance power plan',
  gamemode: 'Game Mode',
  dvr: 'Xbox Game Bar capture off',
  windowed: 'Windowed game optimizations',
  vfx: 'Visual effects for speed',
  transparency: 'Transparency off',
  hags: 'GPU scheduling',
  bgapps: 'Background Store apps off',
  mouse: 'Pointer precision off',
  'usb-suspend': 'USB selective suspend off',
};

/** Changes smaller than this (percent) are within normal run-to-run noise. */
export const CLOSE_PCT = 3;
/** Fewer frames than this leaves the 0.1% low resting on one or two frames. */
export const FEW_FRAMES = 2000;

export type Verdict = 'better' | 'worse' | 'close' | 'none';

export interface CompareLine {
  label: string;
  a: string;
  b: string;
  /** "+6%", "-45%", or '' when one side has no number. */
  change: string;
  verdict: Verdict;
}

export interface Comparison {
  /** One plain sentence: what B did next to A. */
  summary: string;
  lines: CompareLine[];
  /** What was set differently, like "GPU preset: none → Max FPS". */
  settings: string[];
  /** Reasons the numbers may not compare fairly. */
  warnings: string[];
}

const fixName = (id: string) => FIX_NAMES[id] ?? id;
const presetName = (id: string | null | undefined) => (id ? PRESET_NAMES[id] ?? id : 'none');

/** Stutter spikes per minute, so tests of different lengths compare. */
export function spikesPerMinute(r: FpsRun): number | undefined {
  if (r.stutterSpikes === undefined || !(r.seconds > 0)) return undefined;
  return (r.stutterSpikes / r.seconds) * 60;
}

function pct(a: number, b: number): number {
  return ((b - a) / a) * 100;
}

function signed(p: number): string {
  return `${p >= 0 ? '+' : ''}${Math.round(p)}%`;
}

/** A line where a higher number is better (fps). */
function fpsLine(label: string, a: number, b: number): CompareLine {
  if (!(a > 0) || !(b > 0)) return { label, a: `${Math.round(a)}`, b: `${Math.round(b)}`, change: '', verdict: 'none' };
  const p = pct(a, b);
  const verdict: Verdict = Math.abs(p) < CLOSE_PCT ? 'close' : p > 0 ? 'better' : 'worse';
  return { label, a: `${Math.round(a)}`, b: `${Math.round(b)}`, change: signed(p), verdict };
}

/** The stutter line: fewer spikes is better. Under one spike a minute apart is noise. */
function spikeLine(a: FpsRun, b: FpsRun): CompareLine {
  const label = 'Stutter spikes per minute';
  const ra = spikesPerMinute(a);
  const rb = spikesPerMinute(b);
  if (ra === undefined || rb === undefined) {
    return { label, a: ra === undefined ? 'not counted' : ra.toFixed(1), b: rb === undefined ? 'not counted' : rb.toFixed(1), change: '', verdict: 'none' };
  }
  const diff = rb - ra;
  const close = Math.abs(diff) < 1 || (ra > 0 && Math.abs(pct(ra, rb)) < CLOSE_PCT);
  const verdict: Verdict = close ? 'close' : diff < 0 ? 'better' : 'worse';
  const change = ra > 0 ? signed(pct(ra, rb)) : `+${rb.toFixed(1)}`;
  return { label, a: ra.toFixed(1), b: rb.toFixed(1), change, verdict };
}

function settingsDiff(a: FpsRun, b: FpsRun): string[] {
  if (!a.tags || !b.tags) return [];
  const out: string[] = [];
  if ((a.tags.preset ?? null) !== (b.tags.preset ?? null)) {
    out.push(`GPU preset: ${presetName(a.tags.preset)} → ${presetName(b.tags.preset)}`);
  }
  const added = b.tags.fixes.filter((f) => !a.tags!.fixes.includes(f));
  const removed = a.tags.fixes.filter((f) => !b.tags!.fixes.includes(f));
  if (added.length) out.push(`Fixes on in B only: ${added.map(fixName).join(', ')}`);
  if (removed.length) out.push(`Fixes on in A only: ${removed.map(fixName).join(', ')}`);
  if (out.length === 0) out.push('Same preset and fixes in both tests.');
  return out;
}

function warningsFor(a: FpsRun, b: FpsRun): string[] {
  const out: string[] = [];
  if (a.game !== b.game) out.push(`These are tests of different games (${a.game} and ${b.game}), so the numbers don't compare.`);
  const longer = Math.max(a.seconds, b.seconds);
  if (longer > 0 && Math.abs(a.seconds - b.seconds) / longer > 0.2) {
    out.push(`The tests ran for different lengths (${Math.round(a.seconds)} s and ${Math.round(b.seconds)} s). The same length compares best.`);
  }
  const da = a.tags?.driver;
  const db = b.tags?.driver;
  if (da && db && da !== db) out.push(`The graphics driver changed between the tests (${da} to ${db}), which can change fps by itself.`);
  if (Math.min(a.frames, b.frames) < FEW_FRAMES) {
    out.push(`A test has fewer than ${FEW_FRAMES.toLocaleString('en-US')} frames, so its 0.1% low rests on one or two frames and jumps around.`);
  }
  if (!a.tags || !b.tags || a.stutterSpikes === undefined || b.stutterSpikes === undefined) {
    out.push('A test is from an older FrameForge, so it has no stutter count or settings saved.');
  }
  return out;
}

function summaryFor(a: FpsRun, b: FpsRun, avg: CompareLine, low1: CompareLine): string {
  if (avg.verdict === 'none') return 'One of these tests has no fps to compare.';
  if (avg.verdict === 'close' && low1.verdict === 'close') {
    return `Too close to call: ${b.name} and ${a.name} are within ${CLOSE_PCT}% of each other.`;
  }
  const word = (l: CompareLine, up: string, down: string) => `${l.change.replace(/^[+-]/, '')} ${l.verdict === 'better' ? up : down}`;
  const first = avg.verdict === 'close'
    ? `${b.name} averaged about the same fps as ${a.name}`
    : `${b.name} averaged ${word(avg, 'more', 'less')} fps than ${a.name}`;
  if (low1.verdict === 'close' || low1.verdict === 'none') return `${first}.`;
  return `${first}, and its 1% low was ${word(low1, 'higher', 'lower')}.`;
}

/** Everything the "Compare two tests" panel shows. */
export function compareRuns(a: FpsRun, b: FpsRun): Comparison {
  if (a.id === b.id) return { summary: 'Pick two different tests.', lines: [], settings: [], warnings: [] };
  const avg = fpsLine('Average fps', a.avgFps, b.avgFps);
  const low1 = fpsLine('1% low fps', a.low1Fps, b.low1Fps);
  return {
    summary: summaryFor(a, b, avg, low1),
    lines: [avg, low1, fpsLine('0.1% low fps', a.low01Fps, b.low01Fps), spikeLine(a, b)],
    settings: settingsDiff(a, b),
    warnings: warningsFor(a, b),
  };
}

/** The pair to show when none is picked: the first and latest test of the
 *  latest game. Null with fewer than two tests. */
export function defaultPair(runs: FpsRun[]): [FpsRun, FpsRun] | null {
  if (runs.length < 2) return null;
  const latest = runs[runs.length - 1];
  const first = runs.find((r) => r.game === latest.game && r.id !== latest.id) ?? runs[runs.length - 2];
  return [first, latest];
}

/** The picked pair, falling back to the default for a pick that's gone. */
export function pickedPair(runs: FpsRun[], pick: { a: string; b: string }): [FpsRun, FpsRun] | null {
  const pair = defaultPair(runs);
  if (!pair) return null;
  const a = runs.find((r) => r.id === pick.a) ?? pair[0];
  const b = runs.find((r) => r.id === pick.b) ?? pair[1];
  return [a, b];
}

/** A name for a new test: what the person typed, else "Baseline" for a
 *  game's first test, else "After <preset>", "After fixes" or "Test N".
 *  A number is added when the game already has a test of that name. */
export function nameForRun(runs: FpsRun[], r: FpsTestResult, typed: string): string {
  const same = runs.filter((x) => x.game === r.game);
  const clean = typed.replace(/\s+/g, ' ').trim().slice(0, 40);
  let base = clean;
  if (!base) {
    if (same.length === 0) base = 'Baseline';
    else if (r.tags?.preset) base = `After ${presetName(r.tags.preset)}`;
    else if (r.tags?.fixes.length) base = 'After fixes';
    else base = `Test ${same.length + 1}`;
  }
  const taken = new Set(same.map((x) => x.name));
  if (!taken.has(base)) return base;
  for (let n = 2; ; n++) if (!taken.has(`${base} (${n})`)) return `${base} (${n})`;
}

/** A new id that no saved test has. */
export function newRunId(runs: FpsRun[], date: string): string {
  const ids = new Set(runs.map((r) => r.id));
  let id = `run-${date}`;
  for (let n = 2; ids.has(id); n++) id = `run-${date}-${n}`;
  return id;
}
