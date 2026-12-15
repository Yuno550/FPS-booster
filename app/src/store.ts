// The "store" holds the one copy of the app's data (the state).
// Views read from it. Actions change it through update(), which then tells
// everyone listening to draw again. Keeping data in one place makes bugs
// easier to find than having little copies spread around the page.
import { normalizeExe } from './exe.js';
import { initialState } from './mock.js';
import { isStripCorner } from './stripText.js';
import type { AppState, AutopsyFinding, Diagnosis, FixResult, FpsRun, GameProfile, HistoryEntry, Settings } from './types.js';

const SETTINGS_KEY = 'frameforge.settings';
const WELCOME_KEY = 'frameforge.welcomed';
const HISTORY_KEY = 'frameforge.history';
const FPS_KEY = 'frameforge.fpsRuns';
const FIX_RESULTS_KEY = 'frameforge.fixResults';
const APPS_DONE_KEY = 'frameforge.appsDone';
const state: AppState = initialState();
loadSettings();
state.apps.done = loadAppsDone();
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
      if (key === 'profiles' || key === 'ignoredChecks' || key === 'skippedSteps' || !Object.prototype.hasOwnProperty.call(from, key)) continue;
      const value = from[key];
      if (typeof value !== typeof into[key]) continue;
      if (key === 'tempUnit' && value !== 'C' && value !== 'F') continue;
      if (key === 'gameStripCorner' && !isStripCorner(value)) continue;
      into[key] = value;
    }
    state.settings.profiles = loadProfiles(from.profiles);
    state.settings.ignoredChecks = loadIgnored(from.ignoredChecks);
    state.settings.skippedSteps = loadIgnored(from.skippedSteps);
  } catch {
    /* keep the defaults */
  }
}

/** Keeps only short check names, once each. */
function loadIgnored(list: unknown): string[] {
  if (!Array.isArray(list)) return [];
  const names = list.filter((a): a is string => typeof a === 'string' && a.trim() !== '' && a.length <= 80);
  return [...new Set(names)].slice(0, 60);
}

/** Keeps only profiles with the right shape and a clean file name. */
function loadProfiles(profiles: unknown): GameProfile[] {
  if (!Array.isArray(profiles)) return [];
  return profiles
    .filter(
      (p): p is GameProfile =>
        typeof p === 'object' && p !== null && typeof p.exe === 'string' && normalizeExe(p.exe) === p.exe &&
        ['maxfps', 'balanced', 'quality'].includes(p.preset) && typeof p.gameMode === 'boolean' &&
        (p.graphicsCard === undefined || typeof p.graphicsCard === 'boolean') &&
        (p.fullscreenOff === undefined || typeof p.fullscreenOff === 'boolean') &&
        (p.dpiOverride === undefined || typeof p.dpiOverride === 'boolean'),
    )
    .map((p) => ({
      exe: p.exe,
      preset: p.preset,
      gameMode: p.gameMode,
      ...(p.graphicsCard === undefined ? {} : { graphicsCard: p.graphicsCard }),
      ...(p.fullscreenOff === undefined ? {} : { fullscreenOff: p.fullscreenOff }),
      ...(p.dpiOverride === undefined ? {} : { dpiOverride: p.dpiOverride }),
    }))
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
    const out: FpsRun[] = [];
    saved.forEach((r: unknown, i) => {
      const run = cleanRun(r, i);
      if (run) out.push(run);
    });
    return out;
  } catch {
    return [];
  }
}

const KINDS = ['gpu', 'cpu', 'vsync', 'cap', 'mixed', 'unknown'] as const;
/** The frame generation names the Windows side can send (core/src/fps.rs FRAME_GEN_NAMES). */
const FRAME_GEN_NAMES = ['AMD AFMF', 'Intel XeFG', 'NVIDIA DLSS Frame Generation'] as const;
const FINDINGS = ['heat', 'power', 'vramFull', 'vramJump', 'cpu', 'disk', 'gpu', 'started', 'cpuLimit'] as const;
/** "26100.7623" or "19045": the only Windows versions a saved test keeps. */
const WINDOWS_VERSION = /^\d{5}(\.\d{1,6})?$/;
/** "KB5074109": the only update ids a saved test keeps. */
const KB_ID = /^KB\d{6,8}$/i;
const num = (n: unknown): n is number => typeof n === 'number' && Number.isFinite(n);
const str = (s: unknown): s is string => typeof s === 'string';

/** One saved test, or null when it's broken. Tests from before version 0.4
 *  get an id and a name; extra fields that look wrong are dropped, not the test. */
function cleanRun(raw: unknown, index: number): FpsRun | null {
  if (typeof raw !== 'object' || raw === null) return null;
  const r = raw as Record<string, unknown>;
  if (!str(r.date) || !str(r.game)) return null;
  if (![r.avgFps, r.low1Fps, r.low01Fps, r.seconds, r.frames].every(num)) return null;
  const run: FpsRun = {
    id: str(r.id) && r.id ? r.id : `saved-${index}-${r.date}`,
    name: str(r.name) && r.name.trim() ? r.name.slice(0, 40) : 'Test',
    date: r.date,
    game: r.game,
    frames: r.frames as number,
    seconds: r.seconds as number,
    avgFps: r.avgFps as number,
    low1Fps: r.low1Fps as number,
    low01Fps: r.low01Fps as number,
  };
  for (const k of ['medianMs', 'stutterSpikes', 'spread', 'gpuBusyShare', 'vsyncShare'] as const) {
    if (num(r[k])) run[k] = r[k] as number;
  }
  // Honest fps: only sensible numbers. A share must be 0 to 1, the rest above 0.
  for (const k of ['renderedFps', 'shownFps', 'shownLow1Fps', 'inputLagMs', 'pcLatencyMs'] as const) {
    const v = r[k];
    if (num(v) && v > 0) run[k] = v;
  }
  for (const k of ['generatedShare', 'fastPathShare'] as const) {
    const v = r[k];
    if (num(v) && v >= 0 && v <= 1) run[k] = v;
  }
  if (num(r.shownSpikes) && r.shownSpikes >= 0) run.shownSpikes = Math.round(r.shownSpikes);
  if (r.frameGen === 'seen' || r.frameGen === 'likely') run.frameGen = r.frameGen;
  if (str(r.frameGenType) && (FRAME_GEN_NAMES as readonly string[]).includes(r.frameGenType)) run.frameGenType = r.frameGenType;
  const d = r.diagnosis as Record<string, unknown> | undefined;
  if (d && str(d.kind) && str(d.title) && str(d.detail)) {
    const kind = (KINDS as readonly string[]).includes(d.kind) ? (d.kind as Diagnosis['kind']) : 'unknown';
    run.diagnosis = { kind, title: d.title, detail: d.detail, rough: d.rough === true };
  }
  const t = r.throttle as Record<string, unknown> | undefined;
  if (t && typeof t === 'object') {
    const n = (v: unknown) => (num(v) ? v : 0);
    const opt = (v: unknown) => (num(v) ? v : null);
    run.throttle = {
      nvSamples: n(t.nvSamples), nvThermal: n(t.nvThermal), nvPowerCap: n(t.nvPowerCap), nvBattery: n(t.nvBattery), nvPowerCable: n(t.nvPowerCable),
      amdHotspotMax: opt(t.amdHotspotMax), gpuTempMax: opt(t.gpuTempMax), gpuUseAvg: opt(t.gpuUseAvg),
    };
    if (num(t.cpuLimitSamples) && num(t.cpuLimited)) {
      run.throttle.cpuLimitSamples = t.cpuLimitSamples;
      run.throttle.cpuLimited = t.cpuLimited;
      run.throttle.cpuLimitMin = opt(t.cpuLimitMin);
    }
  }
  if (Array.isArray(r.throttleNotes)) {
    run.throttleNotes = r.throttleNotes
      .filter((x): x is { level: string; text: string } => typeof x === 'object' && x !== null && str(x.text) && (x.level === 'bad' || x.level === 'note'))
      .map((x) => ({ level: x.level as 'bad' | 'note', text: x.text }));
  }
  const a = r.autopsy as Record<string, unknown> | undefined;
  if (a && typeof a === 'object' && num(a.hitches) && num(a.linedUp) && num(a.samples) && Array.isArray(a.findings)) {
    run.autopsy = {
      hitches: a.hitches, linedUp: a.linedUp, samples: a.samples,
      findings: a.findings
        .filter((f): f is AutopsyFinding => typeof f === 'object' && f !== null && (FINDINGS as readonly string[]).includes(f.kind) && str(f.title) && str(f.detail) && num(f.hitches))
        .map((f) => ({ kind: f.kind, title: f.title, detail: f.detail, hitches: f.hitches }))
        .slice(0, 5),
    };
  }
  if (Array.isArray(r.advice)) run.advice = r.advice.filter(str).slice(0, 8);
  const g = r.tags as Record<string, unknown> | undefined;
  if (g && typeof g === 'object') {
    run.tags = {
      preset: str(g.preset) ? g.preset : null,
      driver: str(g.driver) ? g.driver : null,
      fixes: Array.isArray(g.fixes) ? g.fixes.filter(str) : [],
    };
    if (str(g.windows) && WINDOWS_VERSION.test(g.windows)) run.tags.windows = g.windows;
    if (str(g.windowsKb) && KB_ID.test(g.windowsKb)) run.tags.windowsKb = g.windowsKb.toUpperCase();
  }
  return run;
}

// Each fix's last Apply, for its chip. Real results only: the sample chips
// are never saved.
export function saveFixResults(): void {
  if (!state.real) return;
  try {
    localStorage.setItem(FIX_RESULTS_KEY, JSON.stringify(state.fixResults));
  } catch {
    /* not fatal: the chips just won't show after a restart */
  }
}

/** The latest time a JavaScript date can hold. A saved time past it would
 *  make the date text throw and break the Fixes screen. */
const MAX_DATE_MS = 8.64e15;

/** Keeps only entries with a short fix id, a known result and a real time,
 *  in case the file was edited. */
export function loadFixResults(): Record<string, FixResult> {
  const out: Record<string, FixResult> = {};
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(FIX_RESULTS_KEY) ?? 'null');
    if (typeof saved !== 'object' || saved === null || Array.isArray(saved)) return out;
    for (const [id, r] of Object.entries(saved as Record<string, unknown>).slice(0, 60)) {
      if (!/^[a-z0-9-]{1,40}$/.test(id) || typeof r !== 'object' || r === null) continue;
      const { result, at } = r as Record<string, unknown>;
      if ((result === 'applied' || result === 'unchanged' || result === 'failed') && typeof at === 'number' && Number.isFinite(at) && at > 0 && at <= MAX_DATE_MS) {
        out[id] = { result, at };
      }
    }
  } catch {
    /* start with no chips */
  }
  return out;
}


/** Saves the Background apps "Done" ticks. They're only kept here, because
 *  TweakHawk can't read the switches inside Discord, Steam or Spotify. */
export function saveAppsDone(): void {
  try {
    localStorage.setItem(APPS_DONE_KEY, JSON.stringify(state.apps.done.slice(0, 60)));
  } catch {
    /* storage full or blocked: the ticks last until the app closes */
  }
}

/** The saved ticks, only short ids in the "app-step" form. */
function loadAppsDone(): string[] {
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(APPS_DONE_KEY) ?? '[]');
    if (!Array.isArray(saved)) return [];
    return [...new Set(saved.filter((x): x is string => typeof x === 'string' && /^[a-z]{2,12}-[a-z0-9-]{1,30}$/.test(x)))].slice(0, 60);
  } catch {
    return [];
  }
}
