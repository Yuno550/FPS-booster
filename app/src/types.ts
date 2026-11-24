// All the shapes of data the app uses, in one place.
// "type" and "interface" only exist while coding. TypeScript checks them,
// then removes them, so they cost nothing when the app runs.

/** The four screens. Fewer places to look means the app is easier to learn. */
export type Route = 'home' | 'fixes' | 'results' | 'settings';

/** How risky a fix is. Risky fixes are shown as info only and never applied by the app. */
export type Risk = 'safe' | 'moderate' | 'risky';

/** Same four results the PowerShell script uses: Good, Warn, Bad, Info. */
export type CheckStatus = 'good' | 'warn' | 'bad' | 'info';

export interface Check {
  area: string;
  status: CheckStatus;
  detail: string;
  /** Points taken off the score of 100. */
  penalty: number;
  tip?: string;
}

/** One startup app the person can switch off (only on the startup fix). */
export interface StartupApp {
  name: string;
  /** The program it runs, shown small so people can tell apps apart. */
  command: string;
  /** Installed for all users, so turning it off needs admin. */
  needsAdmin: boolean;
  /** On our list of apps you can easily open yourself (Steam, Discord...). */
  usuallySafe: boolean;
  selected: boolean;
}

export interface Fix {
  id: string;
  title: string;
  why: string;
  risk: Risk;
  undoable: boolean;
  needsAdmin: boolean;
  /** True when the app only explains it and you do it yourself (BIOS, drivers). */
  infoOnly: boolean;
  /** Rough score points this fix should add. */
  gain: number;
  howTo?: string;
  selected: boolean;
  /** Only the startup fix has these: one switch per app. */
  apps?: StartupApp[];
}

export interface PcInfo {
  name: string;
  os: string;
  cpu: string;
  gpu: string;
  ram: string;
  storage: string;
}

export interface LiveStats {
  cpu: number[];       // percent used
  gpu: number[];       // percent used
  ramUsed: number[];   // GB in use
  ramTotal: number;    // GB installed
  cpuTemp: number[];   // degrees C
  gpuTemp: number[];   // degrees C
}

export interface HistoryEntry {
  date: string;        // ISO date text, like 2026-11-20T14:10:00
  score: number;
  fixesApplied: number;
  note: string;
}

export interface FpsNumbers {
  avg: number;         // average fps
  low1: number;        // "1% low": the fps of the worst 1% of frames, shows stutter
}

export interface GameResult {
  game: string;
  before: FpsNumbers;
  after: FpsNumbers;
}

export interface Settings {
  startWithWindows: boolean;
  scanOnLaunch: boolean;
  restorePoint: boolean;
  gameModePausesApps: boolean;
  gameModePowerPlan: boolean;
  tempUnit: 'C' | 'F';
  reduceMotion: boolean;
}

export type Phase = 'idle' | 'running' | 'done';

/** A short message after something finishes, like "3 fixes applied". */
export interface Notice {
  tone: 'good' | 'bad';
  title: string;
  lines: string[];
}

/** What the Rust side sends back after a scan (see core/src/model.rs). */
export interface ScanReport {
  checks: Check[];
  score: number;
  fixes: Fix[];
  pc: PcInfo;
  looksLowEnd: boolean;
  isAdmin: boolean;
}

export interface ApplyReport {
  applied: string[];
  problems: string[];
  notes: string[];
}

export interface UndoReport {
  restored: number;
  left: string[];
  nothingToUndo: boolean;
}

export interface GameModeReport {
  on: boolean;
  note: string;
}

export interface LiveReading {
  cpu: number;
  ramUsedGb: number;
  ramTotalGb: number;
}

export interface AppState {
  route: Route;
  /** True when the real Rust side is connected (the Windows app). False = sample data. */
  real: boolean;
  /** Running as administrator. Some startup apps need it. */
  isAdmin: boolean;
  /** Applying fixes or undoing, so buttons can say "Applying...". */
  busy: 'apply' | 'undo' | 'gameMode' | null;
  notice: Notice | null;
  /** One sentence under the Game mode switch, from the Rust side. */
  gameModeNote: string;
  /** True until the person closes the first-run welcome. */
  welcome: boolean;
  gameMode: boolean;
  pc: PcInfo;
  lastScan: { date: string; score: number };
  scan: { phase: Phase; found: Check[] };
  /** Home shows the problems first. This opens the checks that passed too. */
  showAllChecks: boolean;
  fixes: Fix[];
  bench: { phase: Phase; progress: number; game: number };
  games: GameResult[];
  history: HistoryEntry[];
  settings: Settings;
  live: LiveStats;
}
