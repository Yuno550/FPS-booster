// Zero-overhead Gaming Mode: while a game with a profile runs, or the window
// is hidden or minimised, FrameForge stops its once-a-second readings,
// timers and animations, so it takes as little as it can from the game.
// The game watcher keeps its light check every 5 seconds: that's how it
// knows the game closed.
import type { AppState, OwnUsage } from './types.js';

/** How often the status bar reads FrameForge's own RAM and CPU, in seconds. */
export const OWN_EVERY = 5;

/** True while FrameForge should stay still. */
export function isQuiet(s: AppState, hidden: boolean): boolean {
  return hidden || s.activeProfile !== '';
}

/** "148 MB · 0.3%", or "–" before the first reading. */
export function ownText(u: OwnUsage | null): string {
  if (!u) return '–';
  const ram = `${Math.round(u.ramMb)} MB`;
  return typeof u.cpu === 'number' ? `${ram} · ${u.cpu.toFixed(1)}%` : ram;
}
