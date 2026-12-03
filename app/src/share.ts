// Shareable game profiles: "Copy to share" turns your profiles into a short
// piece of text, and "Add shared profiles" reads one back. Pure logic with no
// screen code, so it's tested the same in the preview and the app.
//
// The text holds only the game's file name (like cs2.exe), the preset and the
// two switches. Never a folder path, a PC name or anything that points to a
// person or a PC. Reading it back checks every line and drops anything else.
import { normalizeExe } from './exe.js';
import { t } from './i18n/index.js';
import type { GameProfile, SharePreview } from './types.js';

export const SHARE_KIND = 'profiles';
export const SHARE_VERSION = 1;
/** The most profiles one paste can hold. Settings keep 30 in all. */
export const SHARE_MAX = 50;
/** Longer pastes aren't read at all. */
export const SHARE_MAX_CHARS = 20000;

const PRESETS = ['maxfps', 'balanced', 'quality'];

/** The text "Copy to share" puts on the clipboard. */
export function exportProfiles(profiles: GameProfile[]): string {
  const out = profiles.map((p) => ({
    exe: p.exe,
    preset: p.preset,
    gameMode: p.gameMode,
    ...(p.graphicsCard === undefined ? {} : { graphicsCard: p.graphicsCard }),
  }));
  return JSON.stringify({ tweakhawk: SHARE_KIND, version: SHARE_VERSION, profiles: out }, null, 2);
}

/** Reads pasted text. Returns what it would add and what it left out, or a
 *  plain error when the text isn't shared profiles at all. Adds nothing. */
export function readSharedProfiles(text: string): SharePreview | { error: string } {
  const notShared = { error: t('share.notShared') };
  const trimmed = text.trim();
  if (!trimmed) return { error: t('share.empty') };
  if (trimmed.length > SHARE_MAX_CHARS) return { error: t('share.tooLong') };
  let data: unknown;
  try {
    data = JSON.parse(trimmed);
  } catch {
    return notShared;
  }
  if (typeof data !== 'object' || data === null || Array.isArray(data)) return notShared;
  const d = data as Record<string, unknown>;
  // "frameforge" is the key from before the rename to TweakHawk, so profiles
  // shared then still paste in.
  if ((d.tweakhawk !== SHARE_KIND && d.frameforge !== SHARE_KIND) || !Array.isArray(d.profiles)) return notShared;
  if (d.version !== SHARE_VERSION) return { error: t('share.newer') };

  const profiles: GameProfile[] = [];
  const skipped: string[] = [];
  const list = d.profiles as unknown[];
  if (list.length > SHARE_MAX) skipped.push(t('share.firstOnly', { n: SHARE_MAX }));
  for (const [i, raw] of list.slice(0, SHARE_MAX).entries()) {
    const n = i + 1;
    if (typeof raw !== 'object' || raw === null || Array.isArray(raw)) {
      skipped.push(t('share.notProfile', { n }));
      continue;
    }
    const p = raw as Record<string, unknown>;
    const exe = typeof p.exe === 'string' ? p.exe.trim() : '';
    // A folder path or drive letter is refused, not cut down to its file name,
    // so a shared profile never carries where someone keeps their games.
    if (/[\\/:]/.test(exe)) {
      skipped.push(t('share.hasFolder', { n }));
      continue;
    }
    const clean = normalizeExe(exe);
    if (!clean) {
      skipped.push(t('share.noExe', { n }));
      continue;
    }
    if (typeof p.preset !== 'string' || !PRESETS.includes(p.preset)) {
      skipped.push(t('share.badPreset', { exe: clean }));
      continue;
    }
    if (profiles.some((x) => x.exe === clean)) {
      skipped.push(t('share.twice', { exe: clean }));
      continue;
    }
    profiles.push({
      exe: clean,
      preset: p.preset,
      gameMode: p.gameMode === true,
      ...(typeof p.graphicsCard === 'boolean' ? { graphicsCard: p.graphicsCard } : {}),
    });
  }
  return { profiles, skipped };
}

/** Your profiles after adding the shared ones. A shared profile for a game
 *  you already have replaces its preset and Game mode, but keeps your own
 *  Compatibility switches (shared profiles never carry them) and your
 *  graphics-card choice when the shared one doesn't say. Null when that
 *  makes more than `max`. */
export function mergeProfiles(mine: GameProfile[], shared: GameProfile[], max = 30): GameProfile[] | null {
  const names = new Set(shared.map((p) => p.exe));
  const own = (p: GameProfile): GameProfile => {
    const old = mine.find((m) => m.exe === p.exe);
    if (!old) return { ...p };
    return {
      ...p,
      ...(p.graphicsCard === undefined && old.graphicsCard !== undefined ? { graphicsCard: old.graphicsCard } : {}),
      ...(old.fullscreenOff !== undefined ? { fullscreenOff: old.fullscreenOff } : {}),
      ...(old.dpiOverride !== undefined ? { dpiOverride: old.dpiOverride } : {}),
    };
  };
  const merged = [...mine.filter((p) => !names.has(p.exe)), ...shared.map(own)];
  return merged.length > max ? null : merged;
}
