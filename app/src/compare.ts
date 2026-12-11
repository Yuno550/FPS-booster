// Compares two saved fps tests ("A" and "B"). Pure logic, no screen code, so
// it runs the same in the browser preview and the Windows app.
//
// Only measured numbers go in. A change under 3% is "too close to call",
// because two runs of the same game on the same settings differ by about
// that much anyway.
import { LOCALE, t } from './i18n/index.js';
import type { TextKey } from './i18n/en.js';
import type { FpsRun, FpsTestResult } from './types.js';

// The preset and fix names are in en.ts, so a new language changes them too.
const PRESET_KEYS: Record<string, TextKey> = { maxfps: 'name.preset.maxfps', balanced: 'name.preset.balanced', quality: 'name.preset.quality' };

const FIX_KEYS: Record<string, TextKey> = {
  power: 'name.fix.power',
  gamemode: 'name.fix.gamemode',
  dvr: 'name.fix.dvr',
  windowed: 'name.fix.windowed',
  vfx: 'name.fix.vfx',
  transparency: 'name.fix.transparency',
  hags: 'name.fix.hags',
  bgapps: 'name.fix.bgapps',
  mouse: 'name.fix.mouse',
  'usb-suspend': 'name.fix.usbSuspend',
  'wifi-power': 'name.fix.wifiPower',
  widgets: 'name.fix.widgets',
  tips: 'name.fix.tips',
  'fast-startup': 'name.fix.fastStartup',
  'hibernate-off': 'name.fix.hibernateOff',
  'ultimate-plan': 'name.fix.ultimatePlan',
  'delivery-opt': 'name.fix.deliveryOpt',
  'access-hotkeys': 'name.fix.accessHotkeys',
  'copilot-off': 'name.fix.copilotOff',
  'recall-off': 'name.fix.recallOff',
  'usb-hub-power': 'name.fix.usbHubPower',
  'store-bg-deny': 'name.fix.storeBgDeny',
  'browser-bg': 'name.fix.browserBg',
  'restart-apps': 'name.fix.restartApps',
  'sched-tasks': 'name.fix.schedTasks',
  refresh: 'name.fix.refresh',
  startup: 'name.fix.startup',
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
  /** What was set differently, like "GPU preset: none → Most fps". */
  settings: string[];
  /** Reasons the numbers may not compare fairly. */
  warnings: string[];
}

export const fixName = (id: string) => (Object.prototype.hasOwnProperty.call(FIX_KEYS, id) ? t(FIX_KEYS[id]) : id);
export const presetName = (id: string | null | undefined) => (id ? (Object.prototype.hasOwnProperty.call(PRESET_KEYS, id) ? t(PRESET_KEYS[id]) : id) : t('compare.noPreset'));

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
  const label = t('compare.spikes');
  const ra = spikesPerMinute(a);
  const rb = spikesPerMinute(b);
  if (ra === undefined || rb === undefined) {
    return { label, a: ra === undefined ? t('compare.notCounted') : ra.toFixed(1), b: rb === undefined ? t('compare.notCounted') : rb.toFixed(1), change: '', verdict: 'none' };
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
    out.push(t('compare.presetChanged', { a: presetName(a.tags.preset), b: presetName(b.tags.preset) }));
  }
  const added = b.tags.fixes.filter((f) => !a.tags!.fixes.includes(f));
  const removed = a.tags.fixes.filter((f) => !b.tags!.fixes.includes(f));
  if (added.length) out.push(t('compare.onlyB', { list: added.map(fixName).join(', ') }));
  if (removed.length) out.push(t('compare.onlyA', { list: removed.map(fixName).join(', ') }));
  if (out.length === 0) out.push(t('compare.sameSettings'));
  return out;
}

function warningsFor(a: FpsRun, b: FpsRun): string[] {
  const out: string[] = [];
  if (a.game !== b.game) out.push(t('compare.differentGames', { a: a.game, b: b.game }));
  const longer = Math.max(a.seconds, b.seconds);
  if (longer > 0 && Math.abs(a.seconds - b.seconds) / longer > 0.2) {
    out.push(t('compare.differentLengths', { a: Math.round(a.seconds), b: Math.round(b.seconds) }));
  }
  const da = a.tags?.driver;
  const db = b.tags?.driver;
  if (da && db && da !== db) out.push(t('compare.driverChanged', { a: da, b: db }));
  if (Math.min(a.frames, b.frames) < FEW_FRAMES) {
    out.push(t('compare.fewFrames', { n: FEW_FRAMES.toLocaleString(LOCALE) }));
  }
  if (!a.tags || !b.tags || a.stutterSpikes === undefined || b.stutterSpikes === undefined) {
    out.push(t('compare.olderTest'));
  }
  return out;
}

function summaryFor(a: FpsRun, b: FpsRun, avg: CompareLine, low1: CompareLine): string {
  if (avg.verdict === 'none') return t('compare.noFps');
  if (avg.verdict === 'close' && low1.verdict === 'close') {
    return t('compare.tooClose', { a: a.name, b: b.name, pct: CLOSE_PCT });
  }
  const size = (l: CompareLine) => l.change.replace(/^[+-]/, '');
  const first = avg.verdict === 'close'
    ? t('compare.aboutSame', { a: a.name, b: b.name })
    : t(avg.verdict === 'better' ? 'compare.more' : 'compare.less', { a: a.name, b: b.name, pct: size(avg) });
  if (low1.verdict === 'close' || low1.verdict === 'none') return t('compare.end', { first });
  return t(low1.verdict === 'better' ? 'compare.lowHigher' : 'compare.lowLower', { first, pct: size(low1) });
}

/** Everything the "Compare two tests" panel shows. */
/** True when this test's graphics driver differs from the newest earlier
 *  test of the same game that has one. A new driver starts the shader cache
 *  over, so the first runs on it can hitch. Words only, never a fix. */
export function newDriverSince(runs: FpsRun[], r: FpsRun): boolean {
  const now = r.tags?.driver;
  if (!now) return false;
  const i = runs.findIndex((x) => x.id === r.id);
  for (let j = (i < 0 ? runs.length : i) - 1; j >= 0; j--) {
    const before = runs[j];
    if (before.game !== r.game || !before.tags?.driver) continue;
    return before.tags.driver !== now;
  }
  return false;
}

export function compareRuns(a: FpsRun, b: FpsRun): Comparison {
  if (a.id === b.id) return { summary: t('compare.pickTwo'), lines: [], settings: [], warnings: [] };
  const avg = fpsLine(t('compare.avg'), a.avgFps, b.avgFps);
  const low1 = fpsLine(t('compare.low1'), a.low1Fps, b.low1Fps);
  return {
    summary: summaryFor(a, b, avg, low1),
    lines: [avg, low1, fpsLine(t('compare.low01'), a.low01Fps, b.low01Fps), spikeLine(a, b)],
    settings: settingsDiff(a, b),
    warnings: warningsFor(a, b),
  };
}

/** The pair to show when none is picked: the first and latest test of the
 *  most recent game tested twice or more, the same pair as Home's Before &
 *  After card, so a single test of a new game never lines up against a
 *  different game. With no game tested twice, the last two tests. Null with
 *  fewer than two tests. */
export function defaultPair(runs: FpsRun[]): [FpsRun, FpsRun] | null {
  if (runs.length < 2) return null;
  for (let i = runs.length - 1; i >= 0; i--) {
    const first = runs.find((r) => r.game === runs[i].game);
    if (first && first.id !== runs[i].id) return [first, runs[i]];
  }
  return [runs[runs.length - 2], runs[runs.length - 1]];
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
    if (same.length === 0) base = t('compare.name.baseline');
    else if (r.tags?.preset) base = t('compare.name.afterPreset', { preset: presetName(r.tags.preset) });
    else if (r.tags?.fixes.length) base = t('compare.name.afterFixes');
    else base = t('compare.name.test', { n: same.length + 1 });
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

/** Keep or Revert after a change. The same rule as runs::proof in
 *  core/src/runs.rs (keep both in step): a gain of CLOSE_PCT or more on the
 *  average or the 1% lows, with neither that much worse, on the same game
 *  and driver and with FEW_FRAMES or more frames each. */
export interface Proof {
  verdict: 'keep' | 'revert' | 'unfair';
  /** Fixes on in B and not in A: what Revert puts back. */
  fixes: string[];
  /** B has a GPU preset and A had none: Revert undoes the preset too. */
  preset: boolean;
  /** A had another preset: Revert can't pick it again, the person can. */
  presetBackTo: string | null;
}

export function proofFor(a: FpsRun, b: FpsRun): Proof | null {
  if (a.id === b.id || !a.tags || !b.tags) return null;
  const fixes = b.tags.fixes.filter((f) => !a.tags!.fixes.includes(f));
  const pa = a.tags.preset ?? null;
  const pb = b.tags.preset ?? null;
  const preset = pb !== null && pa === null;
  const presetBackTo = pa !== null && pa !== pb ? pa : null;
  const base = { fixes, preset, presetBackTo };
  const sameDriver = !!a.tags.driver && a.tags.driver === b.tags.driver;
  const fair = a.game.toLowerCase() === b.game.toLowerCase() && sameDriver && Math.min(a.frames, b.frames) >= FEW_FRAMES &&
    [a.avgFps, a.low1Fps, b.avgFps, b.low1Fps].every((n) => n > 0);
  if (!fair) return { verdict: 'unfair', ...base };
  const avg = pct(a.avgFps, b.avgFps);
  const low = pct(a.low1Fps, b.low1Fps);
  const gained = avg >= CLOSE_PCT || low >= CLOSE_PCT;
  const lost = avg <= -CLOSE_PCT || low <= -CLOSE_PCT;
  return { verdict: gained && !lost ? 'keep' : 'revert', ...base };
}
