// Fix result chips, the "Already set or doesn't apply" list, and search and
// filters on Fixes. All of it only shows things: nothing here changes a
// setting or what's picked.
//
// - Chips come from what Apply reported for each fix (its own read-back from
//   Windows), kept on this PC so the date survives a restart. The backup file
//   only has one time for the whole file, so it can't say when each fix ran.
// - The list comes from the last check: every fix TweakHawk knows, that this
//   check didn't offer, with its row's own result and words.
import { t } from './i18n/index.js';
import { FIX_AREAS, shortDate } from './format.js';
import type { AppState, Check, Fix, FixFilter, FixResult, Tier } from './types.js';

/** The fixes on the Clean up card, in the order the Rust side lists them
 *  (cleanup::CLEANUP_FIXES). */
export const CLEANUP_FIXES = ['temp', 'windows-temp', 'launcher-cache', 'crash-dumps', 'recycle-bin'];

/** The Advanced fix that deletes the GPU shader caches (cleanup::SHADER_RESET).
 *  Not a cleanup: it waits for a second box, like the Recycle Bin. */
export const SHADER_RESET = 'shader-cache';

/** Fixes that delete files and can't be undone (cleanup::deletes_files). */
export const deletesFiles = (id: string): boolean => CLEANUP_FIXES.includes(id) || id === SHADER_RESET;

/** Fixes whose change a new check sees at once, so a check that still offers
 *  one means it was changed back. Apply's "still needed" line uses the same
 *  list. GPU scheduling needs a restart first, and the Clean up fixes come
 *  back as files pile up again. */
export const SETTLES_AT_ONCE = new Set(['power', 'refresh', 'gamemode', 'dvr', 'windowed', 'vfx', 'transparency', 'bgapps', 'mouse', 'usb-suspend', 'wifi-power', 'screen-off-battery', 'usb-hub-power', 'fast-startup', 'hibernate-off', 'ultimate-plan', 'delivery-opt', 'access-hotkeys', 'copilot-off', 'recall-off', 'restart-apps']);

/** The fixes the "Already set or doesn't apply" list can show, in the order
 *  of the Fixes page. Clean up fixes aren't here: nothing to clean isn't news. */
export const LISTED_FIXES = ['power', 'refresh', 'gamemode', 'dvr', 'windowed', 'vfx', 'transparency', 'startup', 'bgapps', 'widgets', 'tips', 'mouse', 'usb-suspend', 'wifi-power', 'screen-off-battery', 'usb-hub-power', 'hags', 'fast-startup', 'hibernate-off', 'delivery-opt', 'access-hotkeys', 'copilot-off', 'recall-off', 'store-bg-deny', 'browser-bg', 'restart-apps'];

/** Why a fix isn't offered. `set`: the check found Windows already set that
 *  way. `notHere`: this PC doesn't have it, or the check only explains it.
 *  `unknown`: Windows didn't say. `yours`: the row has a problem TweakHawk
 *  leaves to you (a policy, a Windows version it doesn't change). */
export type NotOfferedKind = 'set' | 'notHere' | 'unknown' | 'yours';

export interface NotOffered {
  id: string;
  area: string;
  kind: NotOfferedKind;
  /** The check's own words, or none when there's no row. */
  reason: string;
}

/** The known fixes the last check didn't offer, with why. Ignored checks are
 *  left out, like their fixes. Empty before a check has finished. */
export function notOffered(s: AppState): NotOffered[] {
  if (s.scan.phase !== 'done') return [];
  const ignored = s.settings.ignoredChecks;
  const out: NotOffered[] = [];
  for (const id of LISTED_FIXES) {
    const area = FIX_AREAS[id];
    if (!area || ignored.includes(area) || s.fixes.some((f) => f.id === id)) continue;
    const c: Check | undefined = s.scan.found.find((x) => x.area === area);
    out.push({ id, area, kind: kindOf(c), reason: c?.detail ?? '' });
  }
  return out;
}

function kindOf(c: Check | undefined): NotOfferedKind {
  if (!c) return 'notHere';
  if (c.status === 'good') return 'set';
  if (c.status === 'unknown') return 'unknown';
  if (c.status === 'info') return 'notHere';
  return 'yours';
}

/** The chip text for a row in the list. */
export function kindText(kind: NotOfferedKind): string {
  return t(kind === 'set' ? 'fixes.not.set' : kind === 'unknown' ? 'fixes.not.unknown' : kind === 'yours' ? 'fixes.not.yours' : 'fixes.not.notHere');
}

/** Nov 30: the short date for a chip. */
export function chipDate(ms: number): string {
  return shortDate(new Date(ms).toISOString());
}

/** The chip on a fix that's still offered, from its last Apply. */
/** `checkedAt` (ms) is when the check that offered this fix finished. Only
 *  a check that finished after the Apply can say a fix was changed back:
 *  while that check runs, the list on screen is still the one from before. */
export function resultChip(f: Fix, r: FixResult | undefined, cleanup: boolean, checkedAt = Number.POSITIVE_INFINITY): { text: string; tone: 'neutral' | 'attention' | 'bad' } | null {
  if (!r) return null;
  const date = chipDate(r.at);
  if (r.result === 'failed') return { text: t('fixes.chip.failed', { date }), tone: 'bad' };
  if (r.result !== 'applied') return null;
  if (cleanup) return { text: t('fixes.chip.cleaned', { date }), tone: 'neutral' };
  if (SETTLES_AT_ONCE.has(f.id) && checkedAt > r.at) return { text: t('fixes.chip.changedBack', { date }), tone: 'attention' };
  return { text: t('fixes.chip.applied', { date }), tone: 'neutral' };
}

/** Puts one Apply's results by fix id into `into`, at `at` (ms). */
export function recordResults(into: Record<string, FixResult>, ids: { applied?: string[]; unchanged?: string[]; failed?: string[] }, at: number): void {
  for (const id of ids.applied ?? []) into[id] = { result: 'applied', at };
  for (const id of ids.unchanged ?? []) into[id] = { result: 'unchanged', at };
  for (const id of ids.failed ?? []) into[id] = { result: 'failed', at };
}

const lower = (x: string): string => x.toLowerCase();

/** The startup apps and scheduled tasks under a fix that match the search. */
export function subMatches(f: Fix, q: string): string[] {
  const needle = lower(q.trim());
  if (!needle) return [];
  const names = [...(f.apps ?? []).map((a) => a.name), ...(f.tasks ?? []).map((x) => x.name)];
  return names.filter((n) => lower(n).includes(needle));
}

/** Whether a fix shows with this search and filter. Only what's shown
 *  changes: what's picked stays as it is. */
/** A fix's tier: the Rust side's, or worked out the same way as
 *  model::tier_for when it's missing (older data, the samples). A trial or a
 *  risky change is Advanced; a moderate one, or one that can't be undone,
 *  is Optional; the rest are Safe. */
export function tierOf(f: Fix): Tier {
  if (f.tier === 'safe' || f.tier === 'optional' || f.tier === 'advanced') return f.tier;
  if (f.trial || f.risk === 'risky') return 'advanced';
  if (f.risk === 'moderate' || !f.undoable) return 'optional';
  return 'safe';
}

export function fixShows(f: Fix, q: string, filter: FixFilter): boolean {
  if (filter === 'picked' && !(f.selected && !f.infoOnly)) return false;
  if (filter === 'safe' && !(tierOf(f) === 'safe' && !f.infoOnly)) return false;
  if (filter === 'restart' && !f.restart) return false;
  const needle = lower(q.trim());
  if (!needle) return true;
  return lower(f.title).includes(needle) || lower(f.why).includes(needle) || subMatches(f, q).length > 0;
}

/** Whether a row in the list shows with this search. The filters are for
 *  fixes you can pick, so the list shows only under All. */
export function notOfferedShows(n: NotOffered, q: string, filter: FixFilter): boolean {
  if (filter !== 'all') return false;
  const needle = lower(q.trim());
  return !needle || lower(n.area).includes(needle) || lower(n.reason).includes(needle);
}

export const FIX_FILTERS: FixFilter[] = ['all', 'picked', 'safe', 'restart'];
