// "Cool and quiet": the lowest fps cap that keeps a game as smooth as it
// runs uncapped, from the person's own fps tests. Pure logic, no screen code.
//
// TweakHawk sets no cap here: the person sets it in the game or the graphics
// app, runs the fps test, and this compares that test with an uncapped one
// of the same game. A cap counts as smooth when its 1% low is within
// CLOSE_PCT of the uncapped test's and input lag isn't clearly worse.
import { CLOSE_PCT, LAG_CLOSE_MS, LAG_CLOSE_PCT, frameGenSeen } from './compare.js';
import type { FpsRun } from './types.js';

/** Frame times this even (spread under STEADY) look like a cap. Same as
 *  runs::STEADY in core/src/runs.rs. */
export const STEADY = 0.1;

/** The fps a game should make itself under frame generation: the line the
 *  fps test's frame generation tip draws for DLSS and AFMF (runs.rs). */
export const FG_REAL_MIN = 60;

/** A test that ran held at an fps limit: the cap diagnosis, vsync at the
 *  refresh rate, or very even frames while the graphics card had room. */
export function isCapped(r: FpsRun): boolean {
  const kind = r.diagnosis?.kind;
  if (kind === 'cap' || kind === 'vsync') return true;
  if (r.spread === undefined || r.spread >= STEADY) return false;
  if (kind === 'mixed') return true;
  if (kind === 'unknown' || kind === undefined) {
    const use = r.throttle?.gpuUseAvg;
    return use !== null && use !== undefined && use < 90;
  }
  return false;
}

/** The fps the cap held: what reached the screen when frame generation ran. */
export const capFps = (r: FpsRun) => Math.round(frameGenSeen(r) && r.shownFps !== undefined ? r.shownFps : r.avgFps);

/** The 1% low that counts for smoothness: on screen with frame generation. */
export const smoothLow = (r: FpsRun) => (frameGenSeen(r) && r.shownLow1Fps !== undefined ? r.shownLow1Fps : r.low1Fps);

const sameGame = (a: FpsRun, b: FpsRun) => a.game.toLowerCase() === b.game.toLowerCase();

/** Two tests that can be held side by side: same game, same frame
 *  generation, and the same graphics driver when both know it. */
function comparable(a: FpsRun, b: FpsRun): boolean {
  if (!sameGame(a, b) || frameGenSeen(a) !== frameGenSeen(b)) return false;
  const da = a.tags?.driver;
  const db = b.tags?.driver;
  return !(da && db && da !== db);
}

export interface CapCheck {
  capped: FpsRun;
  base: FpsRun;
  fps: number;
  smooth: boolean;
  /** Hottest GPU reading, uncapped and capped, when both tests have one. */
  temp?: [number, number];
  /** Average GPU use in percent, uncapped and capped. */
  use?: [number, number];
  /** Input lag in ms, uncapped and capped. */
  lag?: [number, number];
}

/** One capped test held against an uncapped one. */
export function checkCap(base: FpsRun, capped: FpsRun): CapCheck {
  const lowBase = smoothLow(base);
  const lowCap = smoothLow(capped);
  const lagWorse = base.inputLagMs !== undefined && capped.inputLagMs !== undefined && base.inputLagMs > 0 &&
    capped.inputLagMs - base.inputLagMs >= LAG_CLOSE_MS && ((capped.inputLagMs - base.inputLagMs) / base.inputLagMs) * 100 >= LAG_CLOSE_PCT;
  const smooth = lowBase > 0 && lowCap >= lowBase * (1 - CLOSE_PCT / 100) && !lagWorse;
  const out: CapCheck = { capped, base, fps: capFps(capped), smooth };
  const tb = base.throttle?.gpuTempMax;
  const tc = capped.throttle?.gpuTempMax;
  if (typeof tb === 'number' && typeof tc === 'number') out.temp = [Math.round(tb), Math.round(tc)];
  const ub = base.throttle?.gpuUseAvg;
  const uc = capped.throttle?.gpuUseAvg;
  if (typeof ub === 'number' && typeof uc === 'number') out.use = [Math.round(ub), Math.round(uc)];
  if (base.inputLagMs !== undefined && capped.inputLagMs !== undefined) out.lag = [Math.round(base.inputLagMs), Math.round(capped.inputLagMs)];
  return out;
}

export type CoolCap =
  /** A cap that kept the game smooth: the lowest one tried. */
  | { kind: 'best'; game: string; check: CapCheck }
  /** Every cap tried made it less smooth: the highest one tried, and a
   *  higher cap to try, or null when that would be no cap at all. */
  | { kind: 'tooLow'; game: string; check: CapCheck; next: number | null }
  /** No capped test yet: a cap to try. */
  | { kind: 'try'; game: string; base: FpsRun; suggest: number };

/** 10% above an fps, up to the next 5. Times 11 over 50, not 1.1 over 5:
 *  100 * 1.1 is 110.00000000000001 in floating point, which rounds up to 115. */
const tenPctUp = (fps: number) => Math.ceil(Math.round(fps * 11 * 1000) / 50_000) * 5;

/** A cap a little above the 1% low (10%, up to the next 5), so the cap
 *  rarely holds the game below where it already dips. */
export function suggestedCap(base: FpsRun): number {
  return tenPctUp(smoothLow(base));
}

/** The cool-and-quiet line for the most recently tested game that has
 *  something to say, or null when none has (no uncapped test, or a cap
 *  would save next to nothing). */
export function coolCapFor(runs: FpsRun[]): CoolCap | null {
  const seen = new Set<string>();
  for (let i = runs.length - 1; i >= 0; i--) {
    const game = runs[i].game.toLowerCase();
    if (seen.has(game)) continue;
    seen.add(game);
    const found = coolCapForGame(runs, game);
    if (found) return found;
  }
  return null;
}

function coolCapForGame(runs: FpsRun[], game: string): CoolCap | null {
  const ofGame = runs.filter((r) => r.game.toLowerCase() === game);
  const uncapped = ofGame.filter((r) => !isCapped(r) && r.avgFps > 0 && smoothLow(r) > 0);
  const base = uncapped[uncapped.length - 1];
  if (!base) return null;
  const checks = ofGame.filter((r) => isCapped(r) && comparable(base, r)).map((r) => checkCap(base, r));
  // Only caps that held the game below where it ran uncapped are caps.
  const real = checks.filter((c) => c.fps < capFps(base) * (1 - CLOSE_PCT / 100));
  const smooth = real.filter((c) => c.smooth).sort((a, b) => a.fps - b.fps);
  if (smooth.length) return { kind: 'best', game: base.game, check: smooth[0] };
  if (real.length) {
    const highest = [...real].sort((a, b) => b.fps - a.fps)[0];
    const next = tenPctUp(highest.fps);
    return { kind: 'tooLow', game: base.game, check: highest, next: next < capFps(base) * 0.9 ? next : null };
  }
  const suggest = suggestedCap(base);
  // A cap within 10% of what it already makes saves next to nothing.
  if (suggest >= capFps(base) * 0.9) return null;
  // With frame generation, a cap on screen also lowers the fps the game
  // makes itself. Under FG_REAL_MIN real fps it adds input lag you can feel,
  // so no cap is suggested that would take it there.
  if (frameGenSeen(base)) {
    const real = base.renderedFps;
    if (real === undefined || (real * suggest) / capFps(base) < FG_REAL_MIN) return null;
  }
  return { kind: 'try', game: base.game, base, suggest };
}
