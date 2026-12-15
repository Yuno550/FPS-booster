// "Back up before applying?" and the "Keep or Undo" banner: the rules, kept
// apart from the screens so the tests can check them on their own. Nothing
// here changes Windows; the banner's Undo uses the same revert as Keep or
// Revert (backup first, read back from Windows).
import { fixesThatDoSomething } from './views/fixes.js';
import { deletesFiles } from './fixResults.js';
import { shownFixes } from './format.js';
import { pickedPair, proofFor } from './compare.js';
import type { ApplyBanner, ApplyConfirm, AppState, Fix, FpsRun } from './types.js';

/** The button each kind of Apply starts from, so focus goes back to it when
 *  the dialog closes. */
export const CONFIRM_FROM: Record<ApplyConfirm['kind'], string> = {
  fixes: 'apply',
  preset: 'preset-apply',
  restore: 'drift-restore-now',
};

/** "fixes", "restore" or "preset:<id>" from a button, or null for anything
 *  else (a preset id must be one on the screen). */
export function readConfirmArg(s: AppState, arg: string): Omit<ApplyConfirm, 'hide'> | null {
  if (arg === 'fixes' || arg === 'restore') return { kind: arg, arg: '' };
  const id = arg.startsWith('preset:') ? arg.slice('preset:'.length) : '';
  if (id && s.presets?.presets.some((p) => p.id === id)) return { kind: 'preset', arg: id };
  return null;
}

/** True when the picked fixes include clean-up, which deletes files and
 *  can't be undone, so the dialog says so. */
export function picksCleanup(s: AppState): boolean {
  // Only clean-up that will really run: shown (not under an ignored check),
  // and the Recycle Bin only with its size box ticked.
  return fixesThatDoSomething(shownFixes(s), s.recycleOk, s.shaderOk).some((f) => f.selected && deletesFiles(f.id));
}

/** The fixes "Undo changes" (Keep or Revert, the banner, History's Put
 *  back) can put back one by one: the same list as REVERTABLE_FIXES in
 *  core/src/runs.rs (a test keeps the two the same). Others come back with
 *  Undo all. */
export const REVERTABLE_FIXES = [
  'gamemode', 'dvr', 'vfx', 'transparency', 'bgapps', 'widgets', 'tips', 'mouse', 'hags', 'windowed', 'power', 'usb-suspend', 'wifi-power',
  'pcie-aspm', 'ssd-trim', 'fast-startup', 'delivery-opt', 'access-hotkeys', 'copilot-off', 'recall-off', 'hibernate-off', 'ultimate-plan',
  'usb-hub-power', 'store-bg-deny', 'browser-bg', 'restart-apps', 'screen-off-battery', 'x3d-balanced',
];

/** The banner after Fixes ran: only fixes Windows changed (from Apply's
 *  read-back) and that Undo can put back. Clean-up and fixes with no Undo
 *  stay out; a clean-up only adds the "can't come back" line. Adds to a
 *  banner that's still showing. */
export function bannerAfterFixes(prev: ApplyBanner | null, applied: string[] | undefined, fixes: Fix[]): ApplyBanner | null {
  const ids = applied ?? [];
  // Only fixes the banner's Undo (revert_changes) can really put back. The
  // refresh rate, startup apps and scheduled tasks come back with Undo all.
  const undoable = ids.filter((id) => REVERTABLE_FIXES.includes(id) && !deletesFiles(id) && fixes.find((f) => f.id === id)?.undoable === true);
  const cleaned = ids.some((id) => deletesFiles(id));
  // Only clean-up ran: nothing to undo, so no new banner.
  if (undoable.length === 0) return prev && cleaned ? { ...prev, cleaned: true } : prev;
  return {
    fixes: [...new Set([...(prev?.fixes ?? []), ...undoable])],
    preset: prev?.preset ?? false,
    cleaned: (prev?.cleaned ?? false) || cleaned,
  };
}

/** The banner after a GPU preset changed something. */
export function bannerAfterPreset(prev: ApplyBanner | null): ApplyBanner {
  return { fixes: prev?.fixes ?? [], preset: true, cleaned: prev?.cleaned ?? false };
}

/** Undo can put something back (not only cleaned-up files). */
export function bannerCanUndo(b: ApplyBanner): boolean {
  return b.fixes.length > 0 || b.preset;
}

/** A new fps test shows Keep or Revert when it's the newest test, compared
 *  fairly or not, with fixes or a preset that changed. Then that card is the
 *  way back and the banner closes, so there's never two. */
export function keepOrRevertShows(runs: FpsRun[], newest: FpsRun): boolean {
  const pair = pickedPair(runs, { a: '', b: '' });
  if (!pair || pair[1].id !== newest.id) return false;
  const p = proofFor(pair[0], pair[1]);
  return !!p && (p.verdict === 'keep' || p.verdict === 'revert') && (p.fixes.length > 0 || p.preset);
}
