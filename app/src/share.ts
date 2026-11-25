// Shareable game profiles: "Copy to share" turns your profiles into a short
// piece of text, and "Add shared profiles" reads one back. Pure logic with no
// screen code, so it's tested the same in the preview and the app.
//
// The text holds only the game's file name (like cs2.exe), the preset and the
// two switches. Never a folder path, a PC name or anything that points to a
// person or a PC. Reading it back checks every line and drops anything else.
import { normalizeExe } from './exe.js';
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
  return JSON.stringify({ frameforge: SHARE_KIND, version: SHARE_VERSION, profiles: out }, null, 2);
}

/** Reads pasted text. Returns what it would add and what it left out, or a
 *  plain error when the text isn't shared profiles at all. Adds nothing. */
export function readSharedProfiles(text: string): SharePreview | { error: string } {
  const notShared = { error: "That isn't shared FrameForge profiles. Paste the whole text someone copied with Copy to share." };
  const trimmed = text.trim();
  if (!trimmed) return { error: 'Paste the shared profiles in the box first.' };
  if (trimmed.length > SHARE_MAX_CHARS) return { error: 'That text is too long to be shared profiles.' };
  let data: unknown;
  try {
    data = JSON.parse(trimmed);
  } catch {
    return notShared;
  }
  if (typeof data !== 'object' || data === null || Array.isArray(data)) return notShared;
  const d = data as Record<string, unknown>;
  if (d.frameforge !== SHARE_KIND || !Array.isArray(d.profiles)) return notShared;
  if (d.version !== SHARE_VERSION) return { error: 'These profiles are from a newer FrameForge. Update FrameForge, then paste them again.' };

  const profiles: GameProfile[] = [];
  const skipped: string[] = [];
  const list = d.profiles as unknown[];
  if (list.length > SHARE_MAX) skipped.push(`Only the first ${SHARE_MAX} were read.`);
  for (const [i, raw] of list.slice(0, SHARE_MAX).entries()) {
    const n = i + 1;
    if (typeof raw !== 'object' || raw === null || Array.isArray(raw)) {
      skipped.push(`Profile ${n} isn't a profile.`);
      continue;
    }
    const p = raw as Record<string, unknown>;
    const exe = typeof p.exe === 'string' ? p.exe.trim() : '';
    // A folder path or drive letter is refused, not cut down to its file name,
    // so a shared profile never carries where someone keeps their games.
    if (/[\\/:]/.test(exe)) {
      skipped.push(`Profile ${n} has a folder path, not just a file name.`);
      continue;
    }
    const clean = normalizeExe(exe);
    if (!clean) {
      skipped.push(`Profile ${n} doesn't name a game's .exe file.`);
      continue;
    }
    if (typeof p.preset !== 'string' || !PRESETS.includes(p.preset)) {
      skipped.push(`${clean} has a preset FrameForge doesn't know.`);
      continue;
    }
    if (profiles.some((x) => x.exe === clean)) {
      skipped.push(`${clean} is in the paste twice, so the first one was kept.`);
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
 *  you already have replaces yours. Null when that makes more than `max`. */
export function mergeProfiles(mine: GameProfile[], shared: GameProfile[], max = 30): GameProfile[] | null {
  const names = new Set(shared.map((p) => p.exe));
  const merged = [...mine.filter((p) => !names.has(p.exe)), ...shared.map((p) => ({ ...p }))];
  return merged.length > max ? null : merged;
}
