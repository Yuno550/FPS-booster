// Game profiles: "when cs2.exe starts, turn on Max FPS. When it closes, put
// things back." Every few seconds, while FrameForge is open, we ask Windows
// which of the listed games are running.
import { backend, errorText } from './backend.js';
import { getState, update } from './store.js';
import type { GameModeOptions, GameProfile } from './types.js';

const ACTIVE_KEY = 'frameforge.activeProfile';
const EVERY_MS = 5000;

/** What we changed when a game started, so we can put it back when it closes. */
export interface ActiveProfile {
  exe: string;
  /** The preset that was on before the game started, or null for none. */
  presetBefore: string | null;
  /** The preset this profile turned on, or null if it changed none. */
  presetSet: string | null;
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

/** What Game mode should do, from Settings. */
export function gameModeOptions(game?: string): GameModeOptions {
  const s = getState().settings;
  return { powerPlan: s.gameModePowerPlan, calmApps: s.gameModeCalmApps, ...(game ? { game } : {}) };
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
    if (!a || typeof a.exe !== 'string' || normalizeExe(a.exe) !== a.exe) return null;
    // Older saves had no presetSet: treat it as "this profile set nothing".
    return { exe: a.exe, presetBefore: a.presetBefore ?? null, presetSet: a.presetSet ?? null, turnedOnGameMode: a.turnedOnGameMode === true };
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
  const active: ActiveProfile = { exe: profile.exe, presetBefore: s0.presets?.applied ?? null, presetSet: null, turnedOnGameMode: false };
  // Saved first, so a failed step below isn't retried every 5 seconds while
  // the game runs, and whatever did change is still put back when it closes.
  saveActive(active);
  update((s) => { s.activeProfile = active.exe; });
  const lines: string[] = [];
  let ok = true;
  try {
    if (card && s0.presets?.canApply && s0.presets.applied !== profile.preset) {
      const r = await backend.applyPreset(profile.preset);
      if (r.applied.length > 0) {
        active.presetSet = profile.preset;
        saveActive(active);
        update((s) => { if (s.presets) s.presets.applied = profile.preset; });
      }
      ok = r.problems.length === 0;
      lines.push(ok ? `${card.name} is on.` : `${card.name} is ${r.applied.length > 0 ? 'partly on' : 'not on'}: ${r.problems.join(' ')}`);
    }
    if (profile.graphicsCard && getState().twoGpus) {
      // Its own try, so a game Windows won't say the path of still gets
      // its preset and Game mode.
      try {
        const r = await backend.useGraphicsCard(profile.exe);
        if (r.changed) lines.push(`From its next start, ${profile.exe} runs on your graphics card. Restart it now to switch.`);
      } catch (e) {
        ok = false;
        lines.push(`Graphics card: ${errorText(e)}`);
      }
    }
    if (profile.gameMode && !getState().gameMode && (s0.settings.gameModePowerPlan || s0.settings.gameModeCalmApps)) {
      const r = await backend.gameMode(true, gameModeOptions(profile.exe));
      active.turnedOnGameMode = r.on;
      saveActive(active);
      update((s) => { s.gameMode = r.on; s.gameModeNote = r.note; });
      if (r.on) lines.push('Game mode is on.');
    }
  } catch (e) {
    ok = false;
    lines.push(errorText(e));
  }
  if (lines.length > 0) {
    update((s) => {
      s.notice = { tone: ok ? 'good' : 'bad', title: `${profile.exe} started`, lines: [...lines, 'FrameForge puts things back when the game closes.'] };
    });
  }
}

async function stop(active: ActiveProfile): Promise<void> {
  const lines: string[] = [];
  let ok = true;
  // Forget the profile first, so a failed step isn't retried every 5 seconds.
  // Undo all in Settings still puts everything back.
  saveActive(null);
  try {
    await putBack(active, lines);
  } catch (e) {
    ok = false;
    lines.push(errorText(e), 'Use Undo all changes in Settings to put the rest back.');
  }
  update((s) => {
    s.activeProfile = '';
    if (lines.length > 0) s.notice = { tone: ok ? 'good' : 'bad', title: `${active.exe} closed`, lines };
  });
}

async function putBack(active: ActiveProfile, lines: string[]): Promise<void> {
  const now = getState().presets?.applied ?? null;
  // Only put the preset back when it's still the one this profile turned on.
  // If you picked another one while playing, that choice stays.
  if (active.presetSet !== null && now === active.presetSet) {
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
    const r = await backend.gameMode(false, gameModeOptions());
    update((s) => { s.gameMode = r.on; s.gameModeNote = r.note; });
    lines.push('Game mode is off.');
  }
}

async function tick(): Promise<void> {
  const s = getState();
  const active = loadActive();
  // Wait while a check, fix or preset is running, and until the first check
  // has read the presets.
  if (checking || !s.real || s.busy || s.scan.phase === 'running' || !s.presets) return;
  if (s.settings.profiles.length === 0 && !active) return;
  checking = true;
  let step: Step = null;
  try {
    const exes = [...new Set([...s.settings.profiles.map((p) => p.exe), ...(active ? [active.exe] : [])])];
    step = decide(active, await backend.runningGames(exes), s.settings.profiles);
    if (!step || getState().busy) return;
    // Lock the other buttons only while something changes.
    update((s2) => { s2.busy = 'profile'; });
    if (step.kind === 'start') await start(step.profile);
    else if (active) await stop(active);
  } catch {
    /* the process list failed this time: try again in 5 seconds */
  } finally {
    checking = false;
    if (step && getState().busy === 'profile') update((s2) => { s2.busy = null; });
  }
}

/** Starts the watcher. Only called inside the Windows app. */
export function watchGames(): void {
  update((s) => { s.activeProfile = loadActive()?.exe ?? ''; });
  window.setInterval(() => void tick(), EVERY_MS);
}
