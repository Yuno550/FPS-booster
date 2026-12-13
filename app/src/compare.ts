// Compares two saved fps tests ("A" and "B"). Pure logic, no screen code, so
// it runs the same in the browser preview and the Windows app.
//
// Only measured numbers go in. A change under 3% is "too close to call",
// because two runs of the same game on the same settings differ by about
// that much anyway.
import { LOCALE, t } from './i18n/index.js';
import type { TextKey } from './i18n/en.js';
import type { FpsRun, FpsTestResult } from './types.js';
import { isWindowsVersion, knownUpdate } from './winUpdates.js';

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
  'screen-off-battery': 'name.fix.screenOffBattery',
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

/** 'unfair': frame generation was on in only one test, so no line is judged. */
export type Verdict = 'better' | 'worse' | 'close' | 'none' | 'unfair';

/** Input lag this much worse (percent, and at least LAG_CLOSE_MS) counts as
 *  worse. Input lag varies more run to run than fps. Same as runs::LAG_WORSE_PCT. */
export const LAG_CLOSE_PCT = 10;
export const LAG_CLOSE_MS = 2;

/** True when PresentMon marked frames as made by frame generation. */
export const frameGenSeen = (r: FpsRun) => r.frameGen === 'seen';

/** Frame generation seen in one test and not the other: the fps can't be
 *  compared fairly, since made-up frames count in one and not the other. */
export const frameGenMismatch = (a: FpsRun, b: FpsRun) => frameGenSeen(a) !== frameGenSeen(b);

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

/** A line where a lower number is better (input lag, in ms). Within
 *  LAG_CLOSE_MS or LAG_CLOSE_PCT is too close to call. */
function lagLine(label: string, a: number, b: number): CompareLine {
  const ms = (n: number) => t('compare.ms', { n: Math.round(n) });
  if (!(a > 0) || !(b > 0)) return { label, a: ms(a), b: ms(b), change: '', verdict: 'none' };
  const p = pct(a, b);
  const close = Math.abs(b - a) < LAG_CLOSE_MS || Math.abs(p) < LAG_CLOSE_PCT;
  const verdict: Verdict = close ? 'close' : p < 0 ? 'better' : 'worse';
  return { label, a: ms(a), b: ms(b), change: signed(p), verdict };
}

/** Honest fps lines, when both tests have the number. */
function honestLines(a: FpsRun, b: FpsRun): CompareLine[] {
  const out: CompareLine[] = [];
  if (a.renderedFps !== undefined && b.renderedFps !== undefined) out.push(fpsLine(t('compare.rendered'), a.renderedFps, b.renderedFps));
  if (a.shownFps !== undefined && b.shownFps !== undefined) out.push(fpsLine(t('compare.shown'), a.shownFps, b.shownFps));
  if (a.shownLow1Fps !== undefined && b.shownLow1Fps !== undefined && (frameGenSeen(a) || frameGenSeen(b))) {
    out.push(fpsLine(t('compare.shownLow1'), a.shownLow1Fps, b.shownLow1Fps));
  }
  if (a.inputLagMs !== undefined && b.inputLagMs !== undefined) out.push(lagLine(t('compare.inputLag'), a.inputLagMs, b.inputLagMs));
  if (a.pcLatencyMs !== undefined && b.pcLatencyMs !== undefined) out.push(lagLine(t('compare.pcLatency'), a.pcLatencyMs, b.pcLatencyMs));
  if (a.fastPathShare !== undefined && b.fastPathShare !== undefined) out.push(fastPathLine(a.fastPathShare, b.fastPathShare));
  return out;
}

/** Fewer points apart than this (of 100) is too close to call. */
export const FAST_PATH_CLOSE = 5;

/** The share of frames that went straight to the screen: higher is better.
 *  The change is in points, since both sides are already percents. */
function fastPathLine(a: number, b: number): CompareLine {
  const pa = Math.round(a * 100);
  const pb = Math.round(b * 100);
  const diff = pb - pa;
  const verdict: Verdict = Math.abs(diff) < FAST_PATH_CLOSE ? 'close' : diff > 0 ? 'better' : 'worse';
  return {
    label: t('compare.fastPath'),
    a: t('compare.pct', { n: pa }),
    b: t('compare.pct', { n: pb }),
    change: t('compare.points', { n: `${diff >= 0 ? '+' : ''}${diff}` }),
    verdict,
  };
}

/** Under this share, most frames went through Windows' compositor. */
export const MOSTLY_COMPOSED = 0.5;
/** At or over this share, nearly all frames went straight to the screen. */
export const MOSTLY_FAST = 0.9;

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
  if (windowsDiffers(a, b)) out.push(t('compare.windowsSetting', { a: a.tags.windows!, b: b.tags.windows! }));
  return out;
}

/** Both tests know their Windows build, and it changed between them. */
export function windowsDiffers(a: FpsRun, b: FpsRun): boolean {
  const wa = a.tags?.windows;
  const wb = b.tags?.windows;
  return isWindowsVersion(wa) && isWindowsVersion(wb) && wa !== wb;
}

/** Same GPU preset, fixes and graphics driver in both tests: only Windows
 *  (or the game) can explain a change. */
function sameTweaks(a: FpsRun, b: FpsRun): boolean {
  if (!a.tags || !b.tags) return false;
  const fa = [...a.tags.fixes].sort().join(',');
  const fb = [...b.tags.fixes].sort().join(',');
  return (a.tags.preset ?? null) === (b.tags.preset ?? null) && fa === fb && !!a.tags.driver && a.tags.driver === b.tags.driver;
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
  if (frameGenMismatch(a, b)) {
    out.push(t('compare.frameGenOne', { name: frameGenSeen(a) ? a.name : b.name }));
  } else if (a.frameGen === 'likely' || b.frameGen === 'likely') {
    out.push(t('compare.frameGenLikely'));
  }
  if (windowsDiffers(a, b)) out.push(t('compare.windowsWarn', { a: a.tags!.windows!, b: b.tags!.windows! }));
  const fa = a.fastPathShare;
  const fb = b.fastPathShare;
  if (fa !== undefined && fb !== undefined) {
    if (fa < MOSTLY_COMPOSED && fb >= MOSTLY_FAST) out.push(t('compare.fastPathChanged', { name: a.name }));
    else if (fb < MOSTLY_COMPOSED && fa >= MOSTLY_FAST) out.push(t('compare.fastPathChanged', { name: b.name }));
  }
  return out;
}

function summaryFor(a: FpsRun, b: FpsRun, avg: CompareLine, low1: CompareLine, rendered = false): string {
  if (frameGenMismatch(a, b)) return t('compare.frameGenUnfair');
  if (avg.verdict === 'none') return t('compare.noFps');
  // Both with frame generation: the game's own fps tells what changed.
  if (rendered) {
    if (avg.verdict === 'close') return t('compare.renderedSame', { a: a.name, b: b.name, pct: CLOSE_PCT });
    return t(avg.verdict === 'better' ? 'compare.renderedMore' : 'compare.renderedLess', { a: a.name, b: b.name, pct: avg.change.replace(/^[+-]/, '') });
  }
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
  const honest = honestLines(a, b);
  let lines = [avg, low1, fpsLine(t('compare.low01'), a.low01Fps, b.low01Fps), spikeLine(a, b), ...honest];
  // Made-up frames count in one test and not the other: no line is judged.
  if (frameGenMismatch(a, b)) lines = lines.map((l) => ({ ...l, change: '', verdict: 'unfair' as const }));
  const rendered = honest.find((l) => l.label === t('compare.rendered'));
  const both = frameGenSeen(a) && frameGenSeen(b) && rendered;
  const main = both ? rendered : avg;
  let summary = both ? summaryFor(a, b, rendered, low1, true) : summaryFor(a, b, avg, low1);
  const warnings = warningsFor(a, b);
  // Windows changed and nothing TweakHawk sets did: say so plainly, with the
  // safe next steps. Never "remove the update".
  if (windowsDiffers(a, b) && sameTweaks(a, b) && !frameGenMismatch(a, b) && a.game.toLowerCase() === b.game.toLowerCase()) {
    const slower = main.verdict === 'worse' || low1.verdict === 'worse';
    if (main.verdict === 'worse') {
      summary = t('compare.windowsSlower', { game: b.game, pct: main.change.replace(/^[+-]/, ''), a: a.tags!.windows!, b: b.tags!.windows! });
    }
    if (slower) {
      warnings.push(t('compare.windowsNext'));
      const known = knownUpdate(b.tags!.windowsKb);
      if (known && known.kind === 'slow' && b.tags!.windowsKb !== a.tags!.windowsKb) warnings.push(`${b.tags!.windowsKb}: ${t(known.text)}`);
    }
  }
  return { summary, lines, settings: settingsDiff(a, b), warnings };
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
 *  and driver and with FEW_FRAMES or more frames each. Frame generation seen
 *  in only one test, or a Windows update between two tests that both know
 *  their build, is unfair. Seen in both, the game's own fps and the
 *  on-screen 1% low decide when both tests have them, and input lag clearly
 *  worse (LAG_CLOSE_PCT and LAG_CLOSE_MS) counts against it. */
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
  const fg = frameGenSeen(a) && frameGenSeen(b);
  const pick = (x: number | undefined, y: number | undefined, fx: number, fy: number): [number, number] =>
    fg && x !== undefined && y !== undefined ? [x, y] : [fx, fy];
  const [aAvg, bAvg] = pick(a.renderedFps, b.renderedFps, a.avgFps, b.avgFps);
  const [aLow, bLow] = pick(a.shownLow1Fps, b.shownLow1Fps, a.low1Fps, b.low1Fps);
  const fair = a.game.toLowerCase() === b.game.toLowerCase() && sameDriver && Math.min(a.frames, b.frames) >= FEW_FRAMES &&
    !frameGenMismatch(a, b) && !windowsDiffers(a, b) && [aAvg, aLow, bAvg, bLow].every((n) => n > 0);
  if (!fair) return { verdict: 'unfair', ...base };
  const avg = pct(aAvg, bAvg);
  const low = pct(aLow, bLow);
  const gained = avg >= CLOSE_PCT || low >= CLOSE_PCT;
  const lagWorse = fg && a.inputLagMs !== undefined && b.inputLagMs !== undefined && a.inputLagMs > 0 &&
    b.inputLagMs - a.inputLagMs >= LAG_CLOSE_MS && pct(a.inputLagMs, b.inputLagMs) >= LAG_CLOSE_PCT;
  const lost = avg <= -CLOSE_PCT || low <= -CLOSE_PCT || lagWorse;
  return { verdict: gained && !lost ? 'keep' : 'revert', ...base };
}
