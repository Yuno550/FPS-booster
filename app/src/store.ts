// The "store" holds the one copy of the app's data (the state).
// Views read from it. Actions change it through update(), which then tells
// everyone listening to draw again. Keeping data in one place makes bugs
// easier to find than having little copies spread around the page.
import { initialState } from './mock.js';
import type { AppState, HistoryEntry, Settings } from './types.js';

const SETTINGS_KEY = 'frameforge.settings';
const WELCOME_KEY = 'frameforge.welcomed';
const HISTORY_KEY = 'frameforge.history';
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
function loadSettings(): void {
  try {
    const saved = localStorage.getItem(SETTINGS_KEY);
    if (saved) Object.assign(state.settings, JSON.parse(saved) as Partial<Settings>);
  } catch {
    /* keep the defaults */
  }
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
