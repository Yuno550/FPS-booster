// Game profiles: "when cs2.exe starts, turn on Max FPS. When it closes, put
// things back." Every few seconds, while FrameForge is open, we ask Windows
// which of the listed games are running.
import { backend, errorText } from './backend.js';
import { getState, update } from './store.js';
import type { GameProfile } from './types.js';

const ACTIVE_KEY = 'frameforge.activeProfile';
const EVERY_MS = 5000;

/** What we changed when a game started, so we can put it back when it closes. */
export interface ActiveProfile {
  exe: string;
  /** The preset that was on before the game started, or null for none. */
  presetBefore: string | null;
  /** True when the profile turned Game mode on (so it also turns it off). */
  turnedOnGameMode: boolean;
}

export type Step = { kind: 'start'; profile: GameProfile } | { kind: 'stop' } | null;

/** Same cleanup as the Rust side: "C:\Games\CS2.EXE" becomes "cs2.exe". */
export function normalizeExe(input: string): string | null {
  const name = (input.trim().replace(/^"+|"+$/g, '').split(/[\\/]/).pop() ?? '').trim().toLowerCase();
  if (!name.endsWith('.exe') || name.length <= 4 || name.length > 100) return null;
  return /^[\p{L}\p{N} ._\-+()[\]]+$/u.test(name) ? name : null;
}

/** Pure decision, tested on its own: start a profile, stop one, or wait. */
export function decide(active: ActiveProfile | null, running: string[], profiles: GameProfile[]): Step {
  const on = new Set(running.map((r) => r.toLowerCase()));
  if (active) return on.has(active.exe) ? null : { kind: 'stop' };
  const profile = profiles.find((p) => on.has(p.exe));
  return profile ? { kind: 'start', profile } : null;
}

export function loadActive(): ActiveProfile | null {
  try {
    const a = JSON.parse(localStorage.getItem(ACTIVE_KEY) ?? 'null') as ActiveProfile | null;
    return a && typeof a.exe === 'string' && normalizeExe(a.exe) === a.exe ? a : null;
  } catch {
    return null;
  }
}

function saveActive(a: ActiveProfile | null): void {
  try {
    if (a) localStorage.setItem(ACTIVE_KEY, JSON.stringify(a));
    else localStorage.removeItem(ACTIVE_KEY);
  } catch {
    /* not fatal: only matters if FrameForge closes mid-game */
  }
}

let checking = false;

async function start(profile: GameProfile): Promise<void> {
  const s0 = getState();
  const card = s0.presets?.presets.find((p) => p.id === profile.preset);
  const active: ActiveProfile = { exe: profile.exe, presetBefore: s0.presets?.applied ?? null, turnedOnGameMode: false };
  const lines: string[] = [];
  if (card && s0.presets?.canApply && s0.presets.applied !== profile.preset) {
    const r = await backend.applyPreset(profile.preset);
    if (r.applied.length > 0) update((s) => { if (s.presets) s.presets.applied = profile.preset; });
    lines.push(r.problems.length === 0 ? `${card.name} is on.` : `${card.name} is partly on: ${r.problems.join(' ')}`);
  }
  if (profile.gameMode && !getState().gameMode && s0.settings.gameModePowerPlan) {
    const r = await backend.gameMode(true);
    active.turnedOnGameMode = r.on;
    update((s) => { s.gameMode = r.on; s.gameModeNote = r.note; });
    if (r.on) lines.push('Game mode is on.');
  }
  saveActive(active);
  update((s) => {
    s.activeProfile = active.exe;
    if (lines.length > 0) s.notice = { tone: 'good', title: `${profile.exe} started`, lines: [...lines, 'FrameForge puts things back when the game closes.'] };
  });
}

async function stop(active: ActiveProfile): Promise<void> {
  const lines: string[] = [];
  const now = getState().presets?.applied ?? null;
  if (now !== active.presetBefore) {
    if (active.presetBefore) {
      const r = await backend.applyPreset(active.presetBefore);
      if (r.applied.length > 0) update((s) => { if (s.presets) s.presets.applied = active.presetBefore ?? undefined; });
      lines.push('Your earlier preset is back on.');
    } else {
      const r = await backend.undoPreset();
      update((s) => { if (s.presets) delete s.presets.applied; });
      lines.push(r.left.length === 0 ? 'Graphics settings are back how they were.' : `Some settings still need Undo: ${r.left.join(', ')}`);
    }
  }
  if (active.turnedOnGameMode && getState().gameMode) {
    const r = await backend.gameMode(false);
    update((s) => { s.gameMode = r.on; s.gameModeNote = r.note; });
    lines.push('Game mode is off.');
  }
  saveActive(null);
  update((s) => {
    s.activeProfile = '';
    if (lines.length > 0) s.notice = { tone: 'good', title: `${active.exe} closed`, lines };
  });
}

async function tick(): Promise<void> {
  const s = getState();
  const active = loadActive();
  // Wait while a check, fix or preset is running, and until the first check
  // has read the presets.
  if (checking || !s.real || s.busy || s.scan.phase === 'running' || !s.presets) return;
  if (s.settings.profiles.length === 0 && !active) return;
  checking = true;
  try {
    const exes = [...new Set([...s.settings.profiles.map((p) => p.exe), ...(active ? [active.exe] : [])])];
    const step = decide(active, await backend.runningGames(exes), s.settings.profiles);
    if (step?.kind === 'start') await start(step.profile);
    else if (step?.kind === 'stop' && active) await stop(active);
  } catch (e) {
    update((s2) => { s2.notice = { tone: 'bad', title: "A game profile didn't switch", lines: [errorText(e)] }; });
  } finally {
    checking = false;
  }
}

/** Starts the watcher. Only called inside the Windows app. */
export function watchGames(): void {
  update((s) => { s.activeProfile = loadActive()?.exe ?? ''; });
  window.setInterval(() => void tick(), EVERY_MS);
}
