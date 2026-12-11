// "Did that Windows update slow my games?" Each fps test saves the Windows
// build it ran on (like "26100.7623") and, best effort, the newest update
// Windows listed (like "KB5074109"). This file finds where Windows changed
// between a game's tests. Pure logic, no screen code.
//
// TweakHawk never pauses, blocks, removes or installs Windows updates, and
// never suggests removing one. It only says what changed and the safe next
// steps: a newer graphics driver, and Microsoft's own release health page.
import { t } from './i18n/index.js';
import type { TextKey } from './i18n/en.js';
import type { FpsRun } from './types.js';

/** Updates players reported gaming trouble with, or that fixed it. Shipped
 *  with each release, no internet call. Every line names who reported it.
 *  Checked Dec 2026. */
export interface KnownUpdate {
  kb: string;
  /** 'slow': players reported a slowdown. 'fix': Microsoft says it fixed one. */
  kind: 'slow' | 'fix';
  text: TextKey;
}

export const KNOWN_UPDATES: readonly KnownUpdate[] = [
  { kb: 'KB5066835', kind: 'slow', text: 'winup.known.KB5066835' },
  { kb: 'KB5074109', kind: 'slow', text: 'winup.known.KB5074109' },
  { kb: 'KB5077181', kind: 'slow', text: 'winup.known.KB5077181' },
  { kb: 'KB5127648', kind: 'fix', text: 'winup.known.KB5127648' },
];

export function knownUpdate(kb: string | undefined): KnownUpdate | undefined {
  if (!kb) return undefined;
  const id = kb.toUpperCase();
  return KNOWN_UPDATES.find((k) => k.kb === id);
}

/** "26100.7623" is a Windows build. Anything else isn't shown. */
export const isWindowsVersion = (v: unknown): v is string => typeof v === 'string' && /^\d{5}(\.\d{1,6})?$/.test(v);

export interface WindowsChange {
  /** The earlier test of the same game. */
  before: FpsRun;
  from: string;
  to: string;
  /** The newest update listed on the later test, when it changed. */
  kb?: string;
}

/** Windows changed since this game's previous test that knows its build:
 *  the two builds, and the newest update the later test listed. Null when
 *  it didn't change or either test doesn't know. */
export function windowsChangeSince(runs: FpsRun[], r: FpsRun): WindowsChange | null {
  const now = r.tags?.windows;
  if (!isWindowsVersion(now)) return null;
  const i = runs.findIndex((x) => x.id === r.id);
  for (let j = (i < 0 ? runs.length : i) - 1; j >= 0; j--) {
    const before = runs[j];
    if (before.game.toLowerCase() !== r.game.toLowerCase() || !isWindowsVersion(before.tags?.windows)) continue;
    if (before.tags!.windows === now) return null;
    const kb = r.tags?.windowsKb && r.tags.windowsKb !== before.tags?.windowsKb ? r.tags.windowsKb : undefined;
    return { before, from: before.tags!.windows!, to: now, kb };
  }
  return null;
}

/** Windows changed since the newest test that knows its build: on Home and
 *  Results, a quiet line asking to test again. Never automatic. */
export function windowsChangedSinceLastTest(runs: FpsRun[], nowWindows: string | undefined): { game: string; from: string; to: string } | null {
  if (!isWindowsVersion(nowWindows)) return null;
  for (let j = runs.length - 1; j >= 0; j--) {
    const w = runs[j].tags?.windows;
    if (!isWindowsVersion(w)) continue;
    return w === nowWindows ? null : { game: runs[j].game, from: w, to: nowWindows };
  }
  return null;
}

/** The line under a test that ran on a new Windows: what changed, and what
 *  players reported about the newest update, if it's on the list. */
export function windowsChangeText(c: WindowsChange): string {
  const known = knownUpdate(c.kb);
  const first = c.kb
    ? t('winup.changedKb', { game: c.before.game, from: c.from, to: c.to, kb: c.kb })
    : t('winup.changed', { game: c.before.game, from: c.from, to: c.to });
  return known ? `${first} ${t(known.text)}` : first;
}
