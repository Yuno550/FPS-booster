// Game profiles: "when cs2.exe starts, turn on Max FPS. When it closes, put
// things back." Every few seconds, while FrameForge is open, we ask Windows
// which of the listed games are running.
import { reloadDriverIfShown } from './actions.js';
import { backend, errorText } from './backend.js';
import { getState, update } from './store.js';
import type { ApplyReport, GameModeOptions, GameProfile } from './types.js';

const ACTIVE_KEY = 'frameforge.activeProfile';
const EVERY_MS = 5000;

/** What we changed when a game started, so we can put it back when it closes. */
export interface ActiveProfile {
  exe: string;
  /** The preset that was on before the game started, or null for none. */
  presetBefore: string | null;
  /** The preset this profile turned on, or null if it changed none. */
  presetSet: string | null;
  /** True when the profile's preset changed at least one GPU setting, even
   *  if not all of them took (then presetSet stays null). Those are put back
   *  when the game closes too. */
  gpuTouched: boolean;
  /** True when the profile turned Game mode on (so it also turns it off). */
  turnedOnGameMode: boolean;
}

export type Step = { kind: 'start'; profile: GameProfile } | { kind: 'stop' } | null;

import { normalizeExe } from './exe.js';

export { normalizeExe };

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

/** The profile whose game is running, kept here first. Storage only holds
 *  the copy that survives a restart, so blocked storage can't make a profile
 *  start again every 5 seconds or never put things back. `undefined` means
 *  not read from storage yet. */
let current: ActiveProfile | null | undefined;

function readStored(): ActiveProfile | null {
  try {
    const a = JSON.parse(localStorage.getItem(ACTIVE_KEY) ?? 'null') as ActiveProfile | null;
    if (!a || typeof a.exe !== 'string' || normalizeExe(a.exe) !== a.exe) return null;
    // Older saves had no presetSet: treat it as "this profile set nothing".
    // Nor gpuTouched: a preset it set did touch the GPU.
    const presetSet = a.presetSet ?? null;
    return { exe: a.exe, presetBefore: a.presetBefore ?? null, presetSet, gpuTouched: a.gpuTouched === true || presetSet !== null, turnedOnGameMode: a.turnedOnGameMode === true };
  } catch {
    return null;
  }
}

/** A copy, so changing it does nothing until saveActive. */
export function loadActive(): ActiveProfile | null {
  if (current === undefined) current = readStored();
  return current ? { ...current } : null;
}

function saveActive(a: ActiveProfile | null): void {
  current = a ? { ...a } : null;
  try {
    if (a) localStorage.setItem(ACTIVE_KEY, JSON.stringify(a));
    else localStorage.removeItem(ACTIVE_KEY);
  } catch {
    /* not fatal: the copy above still works while FrameForge stays open */
  }
}

let checking = false;

/**
 * Whether the Rust side marked the preset as on after Apply. It marks it only
 * when every driver setting took (see presets.rs). When some didn't, it says
 * so in a note and leaves no preset marked, so FrameForge mustn't show one.
 */
export function presetMarkedOn(r: ApplyReport): boolean {
  if (r.markedOn !== undefined) return r.markedOn;
  return r.applied.length > 0 && !r.notes.some((n) => n.includes("isn't marked as on"));
}

/** Game mode was switched by hand while a game runs: the profile mustn't
 *  turn it off when the game closes, so it forgets that it turned it on. */
export function gameModeSwitchedByHand(): void {
  const active = loadActive();
  if (!active?.turnedOnGameMode) return;
  active.turnedOnGameMode = false;
  saveActive(active);
}

/** GPU settings were changed by hand while a game runs (a preset, Undo, or
 *  a preset's setting in the driver panel): that choice stays when the game
 *  closes, so the profile forgets what it changed there. */
/** Reads which games FrameForge set to use the graphics card. Only reads. */
export function refreshGpuChoices(): void {
  if (!getState().real) return;
  backend.gpuChoices().then((list) => update((s) => { s.gpuChoices = list; })).catch(() => { /* keep the last list */ });
}

export function gpuChangedByHand(): void {
  const active = loadActive();
  if (!active || (!active.gpuTouched && active.presetSet === null)) return;
  active.gpuTouched = false;
  active.presetSet = null;
  saveActive(active);
}

async function start(profile: GameProfile): Promise<void> {
  const s0 = getState();
  const card = s0.presets?.presets.find((p) => p.id === profile.preset);
  const active: ActiveProfile = { exe: profile.exe, presetBefore: s0.presets?.applied ?? null, presetSet: null, gpuTouched: false, turnedOnGameMode: false };
  // Saved first, so a failed step below isn't retried every 5 seconds while
  // the game runs, and whatever did change is still put back when it closes.
  saveActive(active);
  update((s) => { s.activeProfile = active.exe; });
  const lines: string[] = [];
  let ok = true;
  try {
    if (card && s0.presets?.canApply && s0.presets.applied !== profile.preset) {
      const r = await backend.applyPreset(profile.preset);
      const marked = presetMarkedOn(r);
      const touched = r.applied.length > 0;
      if (marked || touched) {
        // Even a preset that only partly took is put back when the game closes.
        if (marked) active.presetSet = profile.preset;
        active.gpuTouched = touched || marked;
        saveActive(active);
      }
      // Shown the way the Rust side now has it. A preset that didn't fully
      // take isn't marked as on there, and the one before it isn't either.
      update((s) => {
        if (!s.presets) return;
        s.presets.applied = marked ? profile.preset : undefined;
        // The old values are saved now, so Undo preset has something to do.
        if (touched) s.presets.hasBackup = true;
      });
      // The driver panel shows the values from before otherwise.
      if (touched) reloadDriverIfShown();
      ok = r.problems.length === 0;
      lines.push(ok ? `${card.name} is on.` : `${card.name} is ${r.applied.length > 0 ? 'partly on' : 'not on'}: ${r.problems.join(' ')}`);
      if (r.applied.length > 0 && !marked) lines.push('Use Undo on the Presets screen to put those graphics settings back.');
    }
    if (profile.graphicsCard && getState().twoGpus) {
      // Its own try, so a game Windows won't say the path of still gets
      // its preset and Game mode.
      try {
        const r = await backend.useGraphicsCard(profile.exe);
        if (r.changed) {
          lines.push(`From its next start, ${profile.exe} runs on your graphics card. Restart it now to switch.`);
          refreshGpuChoices();
        }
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

/** Whether closing the game should put the GPU settings back. */
export function shouldPutBackGpu(active: ActiveProfile, now: string | null): boolean {
  // Only when it's still the preset this profile turned on. If you picked
  // another one while playing, that choice stays.
  if (active.presetSet !== null) return now === active.presetSet;
  // A preset that only partly took: nothing is marked as on, and stays so
  // unless you picked one since (a choice by hand also clears gpuTouched).
  return active.gpuTouched && now === null;
}

async function putBack(active: ActiveProfile, lines: string[]): Promise<void> {
  const now = getState().presets?.applied ?? null;
  if (shouldPutBackGpu(active, now)) {
    if (active.presetBefore) {
      const r = await backend.applyPreset(active.presetBefore);
      const marked = presetMarkedOn(r);
      update((s) => { if (s.presets) s.presets.applied = marked ? active.presetBefore ?? undefined : undefined; });
      lines.push(marked ? 'Your earlier preset is back on.' : `Your earlier preset didn't fully go back on. ${r.problems.join(' ')}`.trim());
    } else {
      const r = await backend.undoPreset();
      update((s) => { if (s.presets) delete s.presets.applied; });
      if (!r.nothingToUndo) {
        lines.push(r.left.length === 0 ? 'Graphics settings are back how they were.' : `Some settings still need Undo: ${r.left.join(', ')}`);
      }
      lines.push(...(r.notes ?? []));
    }
    reloadDriverIfShown();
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
    const running = await backend.runningGames(exes);
    // Things may have moved on while Windows listed the games: a check or a
    // change started, or Game mode was switched by hand. Then wait for the
    // next tick, so this one doesn't act on an old picture.
    const now = getState();
    if (now.busy || now.scan.phase === 'running' || JSON.stringify(loadActive()) !== JSON.stringify(active)) return;
    step = decide(active, running, now.settings.profiles);
    if (!step) return;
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
