// The "store" holds the one copy of the app's data (the state).
// Views read from it. Actions change it through update(), which then tells
// everyone listening to draw again. Keeping data in one place makes bugs
// easier to find than having little copies spread around the page.
import { normalizeExe } from './exe.js';
import { initialState } from './mock.js';
import type { AppState, FpsRun, GameProfile, HistoryEntry, Settings } from './types.js';

const SETTINGS_KEY = 'frameforge.settings';
const WELCOME_KEY = 'frameforge.welcomed';
const HISTORY_KEY = 'frameforge.history';
const FPS_KEY = 'frameforge.fpsRuns';
const state: AppState = initialState();
loadSettings();
try {
  if (localStorage.getItem(WELCOME_KEY) === '1') state.welcome = false;
} catch {
  /* storage blocked: show the welcome again, no harm done */
}

const listeners = new Set<() => void>();

export function getState(): AppState {
  return state;
}

/** Change the state, then redraw. Example: update(s => { s.gameMode = true }) */
export function update(change: (s: AppState) => void): void {
  change(state);
  listeners.forEach((fn) => fn());
}

export function subscribe(fn: () => void): void {
  listeners.add(fn);
}

// Settings are saved in the WebView's local storage so they survive a restart.
// Storage can be blocked or full, so every read and write is inside try/catch.
// The saved file can be edited by hand, so each field is only taken when it
// has the same type as its default (and a known value where there's a list).
function loadSettings(): void {
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(SETTINGS_KEY) ?? 'null');
    if (typeof saved !== 'object' || saved === null || Array.isArray(saved)) return;
    const from = saved as Record<string, unknown>;
    const into = state.settings as unknown as Record<string, unknown>;
    for (const key of Object.keys(state.settings) as (keyof Settings)[]) {
      if (key === 'profiles' || !Object.prototype.hasOwnProperty.call(from, key)) continue;
      const value = from[key];
      if (typeof value !== typeof into[key]) continue;
      if (key === 'tempUnit' && value !== 'C' && value !== 'F') continue;
      into[key] = value;
    }
    state.settings.profiles = loadProfiles(from.profiles);
  } catch {
    /* keep the defaults */
  }
}

/** Keeps only profiles with the right shape and a clean file name. */
function loadProfiles(profiles: unknown): GameProfile[] {
  if (!Array.isArray(profiles)) return [];
  return profiles
    .filter(
      (p): p is GameProfile =>
        typeof p === 'object' && p !== null && typeof p.exe === 'string' && normalizeExe(p.exe) === p.exe &&
        ['maxfps', 'balanced', 'quality'].includes(p.preset) && typeof p.gameMode === 'boolean' &&
        (p.graphicsCard === undefined || typeof p.graphicsCard === 'boolean'),
    )
    .map((p) => ({ exe: p.exe, preset: p.preset, gameMode: p.gameMode, ...(p.graphicsCard === undefined ? {} : { graphicsCard: p.graphicsCard }) }))
    .slice(0, 30);
}

export function saveSettings(): void {
  try {
    localStorage.setItem(SETTINGS_KEY, JSON.stringify(state.settings));
  } catch {
    /* not fatal: settings just won't be remembered */
  }
}

export function saveWelcomed(): void {
  try {
    localStorage.setItem(WELCOME_KEY, '1');
  } catch {
    /* not fatal */
  }
}

// Score history from real checks. The sample history is never saved.
export function saveHistory(): void {
  try {
    localStorage.setItem(HISTORY_KEY, JSON.stringify(state.history.slice(-50)));
  } catch {
    /* not fatal */
  }
}

export function loadHistory(): HistoryEntry[] {
  try {
    const saved = JSON.parse(localStorage.getItem(HISTORY_KEY) ?? '[]') as unknown;
    if (!Array.isArray(saved)) return [];
    // Keep only entries with the right shape, in case the file was edited.
    return saved.filter(
      (h): h is HistoryEntry =>
        typeof h === 'object' && h !== null && typeof h.date === 'string' && typeof h.score === 'number' && Number.isFinite(h.score),
    );
  } catch {
    return [];
  }
}

// Real fps test results, newest last.
export function saveFpsRuns(): void {
  try {
    localStorage.setItem(FPS_KEY, JSON.stringify(state.fpsRuns.slice(-40)));
  } catch {
    /* not fatal */
  }
}

export function loadFpsRuns(): FpsRun[] {
  try {
    const saved = JSON.parse(localStorage.getItem(FPS_KEY) ?? '[]') as unknown;
    if (!Array.isArray(saved)) return [];
    return saved.filter(
      (r): r is FpsRun =>
        typeof r === 'object' && r !== null && typeof r.date === 'string' && typeof r.game === 'string' &&
        [r.avgFps, r.low1Fps, r.low01Fps, r.seconds, r.frames].every((n) => typeof n === 'number' && Number.isFinite(n)),
    );
  } catch {
    return [];
  }
}
