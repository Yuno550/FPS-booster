// One answer to "is FrameForge in the middle of something?", shared by the
// buttons (to show they're unavailable) and the actions (to refuse a second
// start). Pure, so the views can use it without the store.
import type { AppState } from './types.js';

/** True while a change, a check or an fps test runs. None of these starts
 *  while another runs: a change in the middle of an fps test would mix two
 *  setups in one result, and a check would slow the game it measures. */
export function isBusy(s: AppState): boolean {
  return s.busy !== null || s.scan.phase === 'running' || s.fpsTest === 'running';
}
