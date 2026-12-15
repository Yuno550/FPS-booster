// All the shapes of data the app uses, in one place.
// "type" and "interface" only exist while coding. TypeScript checks them,
// then removes them, so they cost nothing when the app runs.

/** The six screens. Few places to look means the app is easier to learn. */
export type Route = 'home' | 'fixes' | 'presets' | 'look' | 'ports' | 'apps' | 'storage' | 'status' | 'results' | 'settings';

/** How risky a fix is. Risky fixes are shown as info only and never applied by the app. */
export type Risk = 'safe' | 'moderate' | 'risky';

/** The four results the PowerShell script uses (Good, Warn, Bad, Info), plus
 *  Unknown: Windows wouldn't say, so the row shows "Couldn't verify". */
export type CheckStatus = 'good' | 'warn' | 'bad' | 'info' | 'unknown';

/** What a switch-like setting is, as Windows reported it. Unknown is never
 *  read as Off: it costs no points and offers no fix. */
export type SettingState = { kind: 'on' } | { kind: 'off' } | { kind: 'unknown'; reason: string };

export interface Check {
  area: string;
  status: CheckStatus;
  detail: string;
  /** Points taken off the score of 100. */
  penalty: number;
  tip?: string;
  /** Set on checks of a setting that is on or off. */
  state?: SettingState;
  /** How the check was read, for the "How we checked" line. */
  source?: string;
}

/** One startup app the person can switch off (only on the startup fix). */
export interface StartupApp {
  /** Where it starts from plus its name, from the Rust side. Two places can
   *  each hold an app with the same name, so this is what picks one. */
  id: string;
  name: string;
  /** The program it runs, shown small so people can tell apps apart. */
  command: string;
  /** Installed for all users, so turning it off needs admin. */
  needsAdmin: boolean;
  /** On our list of apps you can easily open yourself (Steam, Discord...). */
  usuallySafe: boolean;
  /** Keeps running in the background after sign-in (cloud sync, launchers, RGB suites). */
  noisy: boolean;
  selected: boolean;
}

/** One of another company's scheduled tasks the person can switch off
 *  (only on the sched-tasks fix, see core/src/tasks.rs). Never picked for them. */
export interface TaskChoice {
  /** Its full name in Task Scheduler: folder, then name. */
  id: string;
  name: string;
  /** Its Task Scheduler folder, like "\\". */
  folder: string;
  /** The program it starts, shown small. */
  program: string;
  /** What starts it, in words. */
  when: string;
  /** The updater's name, when TweakHawk knows it. */
  updater?: string;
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
  /** Only the scheduled tasks fix has these: one switch per task. */
  tasks?: TaskChoice[];
  /** Only the Clean up fixes have this: how much space it frees, from the scan. */
  bytes?: number;
  /** "What will this change?": each setting, now and after. */
  changes?: FixChange[];
  /** What it takes to see it, like "Restart your PC". Missing = right away. */
  restart?: string;
  /** Shown under "Advanced" (it was "Try it and test"): never picked for you. */
  trial?: boolean;
  /** Safe, Optional or Advanced, from the Rust side (model::tier_for).
   *  Missing in older data: tierOf works it out the same way. */
  tier?: Tier;
}

/** How careful to be with a fix. Safe: can be undone and is picked for
 *  you. Optional: read first. Advanced: helps some PCs and hurts others,
 *  never picked for you and closed until you open it. */
export type Tier = 'safe' | 'optional' | 'advanced';

/** One line of "What will this change?" (see core/src/model.rs). */
export interface FixChange {
  /** In words, like "Game Mode". */
  setting: string;
  /** Where it lives: a registry value, a power plan, a folder. */
  place: string;
  now: string;
  new: string;
}

export interface PcInfo {
  name: string;
  /** Desktop PC, Laptop or Gaming laptop. */
  kind: string;
  os: string;
  cpu: string;
  gpu: string;
  ram: string;
  storage: string;
  /** Windows' build and update number now, like "26100.7623". */
  windows?: string;
}

export interface LiveStats {
  cpu: number[];       // percent used
  gpu: number[];       // percent used
  ramUsed: number[];   // GB in use
  ramTotal: number;    // GB installed
  cpuTemp: number[];   // degrees C
  /** The monitor app the CPU heat comes from, like "HWiNFO". Empty when none. */
  cpuTempFrom?: string;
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

/** "When this game runs, turn on this preset." */
export interface GameProfile {
  /** The program's file name, lower case, like "cs2.exe". */
  exe: string;
  preset: string;
  /** Also turn on Game mode while the game runs. */
  gameMode: boolean;
  /** Make Windows run this game on the graphics card (PCs with two GPUs). */
  graphicsCard?: boolean;
  /** Compatibility tab: "Disable fullscreen optimizations". */
  fullscreenOff?: boolean;
  /** Compatibility tab: high DPI override "Application". */
  dpiOverride?: boolean;
}

/** One game's Compatibility flags TweakHawk added (see core/src/model.rs). */
export interface CompatChoice {
  path: string;
  /** The flags TweakHawk added that are on it now. */
  flags: string[];
}

/** What "use the graphics card" did for one game (see core/src/model.rs). */
export interface GpuChoice {
  path: string;
  /** False when Windows already used the graphics card for it. */
  changed: boolean;
}

/** What held fps back in one test (see core/src/runs.rs). */
export interface Diagnosis {
  kind: 'gpu' | 'cpu' | 'vsync' | 'cap' | 'mixed' | 'unknown';
  title: string;
  detail: string;
  /** Guessed from Windows' GPU use, because PresentMon gave no GPU busy time. */
  rough: boolean;
}

/** Heat and power slowdowns seen during one test. NVIDIA counts are seconds. */
export interface Throttle {
  nvSamples: number;
  nvThermal: number;
  nvPowerCap: number;
  nvBattery: number;
  nvPowerCable: number;
  amdHotspotMax: number | null;
  gpuTempMax: number | null;
  gpuUseAvg: number | null;
  // Tests saved before the CPU speed limit was read have none of these.
  /** Seconds Windows' CPU speed limit was read, and how many it was below full speed. */
  cpuLimitSamples?: number;
  cpuLimited?: number;
  /** The lowest it went, in percent of the CPU's normal speed. */
  cpuLimitMin?: number | null;
}

export interface ThrottleNote {
  level: 'bad' | 'note';
  text: string;
}

/** Saved with each test, so two tests can be told apart. Nothing that names the PC. */
export interface RunTags {
  /** "maxfps", "balanced" or "quality", the GPU preset that was on. */
  preset: string | null;
  driver: string | null;
  /** Ids of the fixes that were on, like "gamemode". */
  fixes: string[];
  /** Windows' build and update number, like "26100.7623". Older tests have none. */
  windows?: string;
  /** The newest update Windows listed, like "KB5074109". Best effort. */
  windowsKb?: string;
}

/** One thing that lined up with hitches in a test (see core/src/autopsy.rs). */
export interface AutopsyFinding {
  kind: 'heat' | 'power' | 'vramFull' | 'vramJump' | 'cpu' | 'disk' | 'gpu' | 'started' | 'cpuLimit';
  title: string;
  detail: string;
  /** Hitches it lined up with. */
  hitches: number;
}

/** Stutter Autopsy: what else went on near each hitch. Lined up, not proven. */
export interface Autopsy {
  /** Frames over twice the median frame time. */
  hitches: number;
  /** Hitches with at least one finding near them. */
  linedUp: number;
  findings: AutopsyFinding[];
  /** Snapshots taken, one a second. */
  samples: number;
}

/** One real fps test, from Intel's PresentMon. */
export interface FpsRun {
  /** Made by the app when it saves the test. */
  id: string;
  /** "Baseline", "After Most fps", or what the person typed. */
  name: string;
  date: string;
  game: string;
  frames: number;
  seconds: number;
  avgFps: number;
  low1Fps: number;
  low01Fps: number;
  // Tests saved before version 0.4 have none of these.
  medianMs?: number;
  /** Frames that took over twice the median frame time. */
  stutterSpikes?: number;
  spread?: number;
  gpuBusyShare?: number;
  vsyncShare?: number;
  diagnosis?: Diagnosis;
  throttle?: Throttle;
  throttleNotes?: ThrottleNote[];
  tags?: RunTags;
  autopsy?: Autopsy;
  /** What to try next for this PC and this limit. */
  advice?: string[];
  // Honest fps (see core/src/fps.rs). Missing means PresentMon didn't record
  // it, or the test is older: "couldn't tell", never zero.
  /** Frames the game made itself per second. Only when frame generation was seen. */
  renderedFps?: number;
  /** Frames that reached the screen per second. */
  shownFps?: number;
  /** "seen": PresentMon marked made-up frames. "likely": the pattern looks like it. */
  frameGen?: 'seen' | 'likely';
  /** Which frame generation PresentMon named, like "AMD AFMF". */
  frameGenType?: string;
  /** Share of frames made by frame generation, 0 to 1. */
  generatedShare?: number;
  /** 1% low of what reached the screen. */
  shownLow1Fps?: number;
  /** Hitches that reached the screen. */
  shownSpikes?: number;
  /** Middle time from mouse or keyboard to the screen, in ms. */
  inputLagMs?: number;
  /** Middle PC latency the game reported (Reflex), in ms. */
  pcLatencyMs?: number;
  /** Share of frames on Windows' fast path, 0 to 1. */
  fastPathShare?: number;
}

/** What the Windows side sends back after a test. */
export type FpsTestResult = Omit<FpsRun, 'id' | 'name' | 'date'>;

export interface PresentMonStatus {
  found: string | null;
  folder: string;
}

/** A community game guide from presets/community/. Advice only. */
export interface GameGuide {
  game: string;
  exe: string;
  author: string;
  updated: string;
  sources: string[];
  settings: { setting: string; value: string; why: string }[];
}

/** Game strip corners. The Rust side accepts these names only. */
export type StripCorner = 'topLeft' | 'topRight' | 'bottomLeft' | 'bottomRight';

export interface Settings {
  /** Browser preview only. In the app, Windows' startup list is the truth (AppState.startup). */
  startWithWindows: boolean;
  /** Closing the window keeps TweakHawk running in the tray (game profiles keep working). */
  closeToTray: boolean;
  scanOnLaunch: boolean;
  restorePoint: boolean;
  /** "Back up before applying?" shows before Fixes, a GPU preset or Restore my setup run. */
  applyReminder: boolean;
  /** Game mode runs browsers, launchers and sync apps in efficiency mode. */
  gameModeCalmApps: boolean;
  gameModePowerPlan: boolean;
  /** Game mode stops Wallpaper Engine and starts it again after. Off until turned on. */
  gameModeStopWallpaper: boolean;
  tempUnit: 'C' | 'F';
  reduceMotion: boolean;
  /** The game strip: a small see-through CPU/GPU/RAM bar on top of the
   *  screen (windowed or borderless fullscreen games only). Off until turned on. */
  gameStrip: boolean;
  /** Which screen corner the game strip sits in. */
  gameStripCorner: StripCorner;
  profiles: GameProfile[];
  /** "en", "es"... */
  language: string;
  /** Check areas the person chose to ignore. They don't count toward the
   *  score and sit in their own list until "Stop ignoring". */
  ignoredChecks: string[];
  /** Manual steps in Fixes the person chose to skip, by fix id. They sit
   *  in a short list until "Bring back". */
  skippedSteps: string[];
  /** Asks GitHub for a newer version once a day when TweakHawk starts. */
  checkUpdates: boolean;
  /** When the last automatic update check ran (ISO time), or ''. */
  lastUpdateCheck: string;
  /** The version whose "what's new" you've been shown, or '' on a first run. */
  seenVersion: string;
}

export type Phase = 'idle' | 'running' | 'done';

/** "Start with Windows" as Windows has it, from the Rust side. */
export interface StartupStatus {
  /** Windows' startup list starts this copy of TweakHawk. */
  on: boolean;
  /** The list starts another copy (an older folder). */
  otherCopy: boolean;
  /** Task Manager's Startup tab has it switched off. */
  offInTaskManager: boolean;
}

/** Profiles pasted into "Add shared profiles", read but not added yet. */
export interface SharePreview {
  profiles: GameProfile[];
  /** Lines that were left out, and why. */
  skipped: string[];
}

/** A short message after something finishes, like "3 fixes applied". */
export interface Notice {
  tone: 'good' | 'bad';
  title: string;
  lines: string[];
  /** One button on the notice, like "Undo" after removing a test. */
  undo?: { label: string; action: string };
}

/** One line on a preset card, like "Low Latency Mode: On", with why and where it comes from. */
export interface PlanItem {
  label: string;
  value: string;
  why: string;
  source: string;
  /** The driver panel row for the same setting, to show its value now. */
  key?: string;
  /** Where the setting lives, for "What will this change?". */
  place?: string;
}

/** Most fps, Balanced or Best looks (see core/src/gpu.rs). */
export interface PresetCard {
  id: string;
  name: string;
  summary: string;
  /** What TweakHawk changes for you. */
  auto: PlanItem[];
  /** What you set yourself inside each game. */
  inGame: PlanItem[];
}

export interface PresetsInfo {
  gpu: string;
  vendor: 'nvidia' | 'amd' | 'intel' | 'other';
  /** Features this card has, like Reflex or Anti-Lag 2. */
  features: string[];
  /** Main screen right now, 0 if unknown. */
  refreshHz: number;
  maxRefreshHz: number;
  canApply: boolean;
  /** Built-in graphics, no separate card. */
  builtIn: boolean;
  cannotApply: string;
  recommended: string;
  reason: string;
  /** The preset applied last, until Undo runs. */
  applied?: string;
  /** Driver settings were changed and Undo can put them back. */
  hasBackup?: boolean;
  presets: PresetCard[];
}

/** What the Rust side sends back after a scan (see core/src/model.rs). */
export interface ScanReport {
  checks: Check[];
  score: number;
  fixes: Fix[];
  pc: PcInfo;
  looksLowEnd: boolean;
  isAdmin: boolean;
  presets: PresetsInfo;
  device: 'desktop' | 'laptop' | 'gamingLaptop';
  builtInGraphics: boolean;
  /** Built-in graphics and a graphics card, like most gaming laptops. */
  twoGpus: boolean;
  /** What runs in the background right now (see core/src/noise.rs). Read only. */
  noise: BackgroundNoise;
  /** "My Known-Good Setup", when one is saved (core/src/drift.rs). */
  knownGood?: KnownGoodInfo;
  /** What changed since then. Only read, never changed. */
  drift?: Drift;
}

/** What TweakHawk itself uses, with its WebView2 processes (core/src/footprint.rs). */
export interface OwnUsage {
  ramMb: number;
  /** Percent of the whole CPU. Missing on the first reading. */
  cpu?: number | null;
  processes: number;
}

/** The saved "My Known-Good Setup". */
export interface KnownGoodInfo {
  /** Seconds since 1970, UTC. */
  savedAt: number;
  score: number;
  checks: number;
}

/** One row of the Drift Banner. */
export interface DriftItem {
  area: string;
  was: string;
  now: string;
}

/** What changed since the known-good copy (core/src/drift.rs). */
export interface Drift {
  savedAt: number;
  items: DriftItem[];
  /** Fixes that put the changed settings back. */
  fixes: string[];
  /** The GPU preset to apply again. */
  preset?: string;
  /** Changed rows TweakHawk only explains. */
  explainOnly: number;
}

/** One program on the Background noise card. */
export interface NoisyApp {
  name: string;
  ramMb: number;
  /** Percent of the whole CPU. */
  cpu: number;
}

/** One kind of background noise. The screen words each id itself. */
export type NoiseSourceId = 'widgets' | 'cloud' | 'storeApps' | 'tips' | 'overlays' | 'rgb';

export interface NoiseSource {
  id: NoiseSourceId;
  /** The programs behind it that are running now. */
  apps: string[];
  /** The fix that turns it down. Missing: shown for information only. */
  fix?: string | null;
}

/** The game overlays TweakHawk knows how to spot (core/src/overlays.rs). */
export type OverlayId = 'steam' | 'discord' | 'nvidia' | 'amd' | 'overwolf' | 'rtss' | 'medal' | 'gamebar';

/** One game overlay, read only: on, off or unclear, and where its switch is. */
export interface OverlayFinding {
  id: OverlayId | string;
  /** Rust's English name, used only for an id this screen doesn't know. */
  name: string;
  state: SettingState;
  /** How we checked. */
  source: string;
  /** Rust's English path, used only for an id this screen doesn't know. */
  toggle: string;
}

/** The Background noise card: what runs besides Windows itself. */
export interface BackgroundNoise {
  /** Programs running besides Windows' own and TweakHawk. null: couldn't read. */
  count: number | null;
  top: NoisyApp[];
  sources: NoiseSource[];
  /** Game overlays found, shown under Overlays. Missing in older reports. */
  overlays?: OverlayFinding[];
  /** Preinstalled Store apps found, read only. Missing in older reports. */
  bloat?: BloatFinding[];
}

/** One preinstalled Store app (core/src/bloat.rs). Read only: TweakHawk
 *  never removes an app. */
export interface BloatFinding {
  /** Its package name, like Microsoft.BingNews. */
  id: string;
  /** Its name as Windows shows it. */
  name: string;
  /** What it does, in plain words. */
  what: string;
  running: boolean;
  /** RAM it uses now, in MB. null when it isn't running. */
  ramMb: number | null;
  /** On the PC's "never run in the background" list. */
  backgroundBlocked: boolean;
}

export interface ApplyReport {
  applied: string[];
  /** Fixes Windows was already set for: nothing changed. */
  unchanged?: string[];
  problems: string[];
  notes: string[];
  /** Only for a GPU preset: whether it's now marked as on. */
  markedOn?: boolean;
  /** The same results by fix id, for the chips on each fix row. */
  appliedIds?: string[];
  unchangedIds?: string[];
  failedIds?: string[];
}

/** A fix's last Apply, kept on this PC for its chip. */
export interface FixResult {
  result: 'applied' | 'unchanged' | 'failed';
  /** Milliseconds since 1970. */
  at: number;
}

/** The filter pills on Fixes. */
export type FixFilter = 'all' | 'picked' | 'safe' | 'restart';

export interface UndoReport {
  restored: number;
  left: string[];
  nothingToUndo: boolean;
  /** Plain sentences, like settings left as they are on purpose. */
  notes?: string[];
}

/** What Game mode does, from Settings. `game` (a game profile's program) is never calmed. */
export interface GameModeOptions {
  powerPlan: boolean;
  calmApps: boolean;
  stopWallpaper: boolean;
  game?: string;
}

export interface GameModeReport {
  on: boolean;
  note: string;
  /** Background apps put in efficiency mode as Game mode turned on. */
  calmed: number;
  /** Background apps put back to normal as Game mode turned off. */
  restored: number;
}

/** The last Game mode switch's counts, for the screen reader. A new object each switch. */
export interface GameModeCounts {
  calmed: number;
  restored: number;
}

export interface LiveReading {
  cpu: number;
  ramUsedGb: number;
  ramTotalGb: number;
  /** Percent of the graphics card in use. Null until Windows has counted it. */
  gpu: number | null;
  /** Graphics card heat in degrees C, when the driver reports it. */
  gpuTemp: number | null;
  /** CPU heat in degrees C, only while HWiNFO or LibreHardwareMonitor is open. */
  cpuTemp: number | null;
  /** The app it came from, like "HWiNFO". */
  cpuTempFrom: string | null;
}

/** The parts of Settings, in the list on its left. */
export type SettingsArea = 'general' | 'safety' | 'history' | 'gameMode' | 'display' | 'updates' | 'sample' | 'pc';

/** One piece of a change's text: bold for names you click or read on screen. */
export interface ChangelogPart {
  text: string;
  bold: boolean;
}

/** One version in CHANGELOG.md (made into src/changelog.ts at build time). */
export interface ChangelogVersion {
  version: string;
  /** YYYY-MM-DD, or '' while it's not released. */
  date: string;
  summary: string;
  sections: {
    kind: 'new' | 'fixed' | 'qol' | 'limits';
    /** A group title, or '' for changes that sit straight under the section. */
    groups: { title: string; items: ChangelogPart[][] }[];
  }[];
}

/** What Check now found (see src-tauri/src/updates.rs). */
export interface UpdateCheck {
  /** False when this build has no update key, so it can't update itself. */
  configured: boolean;
  current: string;
  available: UpdateOffer | null;
}

/** A newer version, with its date (YYYY-MM-DD or '') and release notes. */
export interface UpdateOffer {
  version: string;
  date: string;
  notes: string;
}

/** The "update-progress" event while an update downloads. */
export interface UpdateProgress {
  downloaded: number;
  total: number | null;
}

/** Where auto-update stands, for Settings and the Home banner. */
export interface UpdateState {
  phase: 'idle' | 'checking' | 'none' | 'available' | 'installing' | 'error' | 'notSetUp';
  offer: UpdateOffer | null;
  error: string;
  progress: UpdateProgress | null;
  /** When Check now last answered (ISO time), or ''. */
  checkedAt: string;
  /** The Home banner about this offer was closed for this run. */
  dismissed: boolean;
}

/** One line of Settings > History (see core/src/history.rs HistoryRow). */
export interface ChangeRow {
  /** UTC, like 2026-11-30T10:00:00Z. */
  at: string;
  kind: 'fix' | 'preset' | 'driver';
  /** The fix id, preset id or driver panel row key. "all" is Undo all. */
  key: string;
  name: string;
  before: string;
  after: string;
  status: 'applied' | 'put-back' | 'failed';
  /** "app" or "script" (fps-booster.ps1). */
  source: string;
  /** Put back is offered: the newest line for this setting, and its
   *  original is still in the backup. */
  canPutBack: boolean;
}

/** What Export recovery kit made (see core/src/recovery.rs). */
export interface RecoveryReport {
  folder: string;
  kept: number;
  skipped: number;
  gpuSaved: boolean;
}

/** USB port finder (core/src/usb.rs). */
export type UsbSpeed = 'low' | 'full' | 'high' | 'super';
export type UsbVerdict = 'best' | 'good' | 'move' | 'notusb';

export interface UsbController {
  label: string;
  name: string;
  maker: string;
  /** Run by the Intel or AMD chipset, not an extra chip. */
  main: boolean;
  devices: string[];
  busy: string[];
}

export interface UsbDevice {
  id: string;
  /** Maker and model ids, the same in every port. */
  model: string;
  /** Exactly where it is (hub and controller ids and the port), to spot a move. */
  place: string;
  name: string;
  mouse: boolean;
  keyboard: boolean;
  wireless: boolean;
  controller: string | null;
  port: number | null;
  hubs: string[];
  speed: UsbSpeed | null;
  pollHz: number | null;
  verdict: UsbVerdict;
  reasons: string[];
  tip: string | null;
  /** A 4000 or 8000 Hz mouse on a CPU with few threads. Advice only. */
  fastPollNote?: string;
}

/** Device Manager's "Allow the computer to turn off this device to save
 *  power" box on one USB hub a mouse, keyboard or receiver is on
 *  (core/src/usb.rs HubPower). Read only; the optional fix is in Fixes. */
export interface UsbHubPower {
  id: string;
  /** Device Manager's name and the controller, like "Generic USB Hub on Controller 1". */
  name: string;
  controller: string | null;
  root: boolean;
  /** The mice, keyboards and receivers on it, by name. */
  holds: string[];
  deviceIds: string[];
  instance?: string;
  state: SettingState;
  /** How we checked. */
  source: string;
}

export interface UsbReport {
  devices: UsbDevice[];
  controllers: UsbController[];
  /** Missing from an older app or a read that failed: no hub line. */
  hubPower?: UsbHubPower[];
}

export interface UsbState {
  phase: 'idle' | 'running' | 'done';
  report: UsbReport | null;
  /** The report before the last Refresh, to say what changed. */
  before: UsbReport | null;
  checkedAt: string;
  error: string;
}

/** Background apps tab (core/src/bgapps.rs): Chrome, Edge, Discord and
 *  Wallpaper Engine while you play. */
export type BgCardState = 'default' | 'on' | 'max' | 'off' | 'managed' | 'missing' | 'unknown' | 'closed' | 'mixed';

export interface BgCard {
  id: string;
  state: BgCardState;
  /** One line: what's set now, in words. */
  detail: string;
  /** TweakHawk set it, so the card's Undo has something to put back. */
  ours: boolean;
}

export interface DiscordInstall {
  folder: string;
  name: string;
  running: boolean;
  /** From its settings file. null: not set, Discord's default (on). */
  hwAccel: boolean | null;
  ours: boolean;
  problem: string | null;
}

export interface BgAppsReport {
  /** Running as administrator: the Chrome and Edge cards need it. */
  admin: boolean;
  cards: BgCard[];
  discord: DiscordInstall[];
  wallpaper: { running: boolean; stoppedByUs: boolean };
}

export interface BgAppsResult {
  changed: boolean;
  note: string;
  report: BgAppsReport;
}

/** One app family's use right now, for the cost meter. */
export interface CostRow {
  family: string;
  count: number;
  /** Private memory, bytes. */
  ram: number;
  /** Percent of the whole CPU. null on the first reading. */
  cpu: number | null;
  /** Percent of the graphics card. null when Windows has no GPU counters. */
  gpu: number | null;
}

export interface AppsState {
  phase: 'idle' | 'running' | 'done';
  report: BgAppsReport | null;
  cost: CostRow[];
  error: string;
  /** The card a change or Undo is running for. */
  busy: string | null;
  /** The card waiting on "Yes, turn it off" (graphics acceleration). */
  confirm: string | null;
  /** The last change's words, under its card. */
  note: { card: string; text: string; tone: 'good' | 'bad' } | null;
  /** "Do these in the app" rows ticked as done. Only kept here: TweakHawk
   *  can't read the apps' own switches. */
  done: string[];
}

/** The Look page (core/src/look.rs): a few Windows appearance settings. */
export interface LookCard {
  id: string;
  /** "on" (already set), "off" (Windows' own look), "unsupported" or "unknown". */
  state: 'on' | 'off' | 'unsupported' | 'unknown';
  /** One line: what's set now, in words. */
  detail: string;
  /** TweakHawk set it, so the card's Undo has something to put back. */
  ours: boolean;
  /** "What will this change?": each value now and after. */
  changes: { setting: string; place: string; now: string; new: string }[];
}

export interface LookReport {
  cards: LookCard[];
}

export interface LookResult {
  changed: boolean;
  note: string;
  report: LookReport;
}

export interface LookState {
  phase: 'idle' | 'running' | 'done';
  report: LookReport | null;
  error: string;
  /** The card a change or Undo is running for. */
  busy: string | null;
  /** The last change's words, under its card. */
  note: { card: string; text: string; tone: 'good' | 'bad' } | null;
}

/** Storage Map (core/src/treemap.rs and storage_walk.rs). Only reads. */
export type MapCategory = 'games' | 'caches' | 'media' | 'system';

/** One box on the map, in parts of the map (0 to 1). */
export interface MapTile {
  index: number;
  x: number;
  y: number;
  w: number;
  h: number;
  share: number;
}

export interface MapEntry {
  /** null for "Everything else". */
  id: number | null;
  name: string;
  bytes: number;
  share: number;
  category: MapCategory;
  isDir: boolean;
  /** How many items "Everything else" adds up. */
  restCount: number;
  tile: MapTile | null;
}

export interface MapView {
  id: number;
  crumbs: { id: number; name: string }[];
  bytes: number;
  entries: MapEntry[];
  /** Past the scan's depth: Look closer reads it. */
  needsScan: boolean;
}

export interface DriveSpace {
  drive: string;
  freeBytes: number;
  sizeBytes: number;
  /** Windows is on it. */
  system: boolean;
  /** A game library is on it. */
  games: boolean;
}

export interface ScanProgress {
  drive: string;
  running: boolean;
  done: boolean;
  cancelled: boolean;
  /** Stopped at the time or size limit: what was read still shows. */
  partial: boolean;
  items: number;
  seconds: number;
  denied: number;
  error: string | null;
}

export interface StorageState {
  drives: DriveSpace[];
  /** The drive picked in the list, like "C:". */
  drive: string;
  progress: ScanProgress | null;
  view: MapView | null;
  /** A Look closer or a map read is on its way. */
  busy: boolean;
  error: string;
}

/** System Status (core/src/vitals.rs). Only reads. */
export type ProcessTag = 'windows' | 'overlay' | 'background' | 'preinstalled';
export type ProcessSort = 'ram' | 'cpu' | 'name';

export interface ProcessRow {
  name: string;
  /** Copies running under this name. */
  count: number;
  /** Percent of the whole CPU. */
  cpu: number;
  ramMb: number;
  tag: ProcessTag | null;
}

export interface Vitals {
  /** Bytes a second. null before Windows has a number. */
  netUp: number | null;
  netDown: number | null;
  cores: number;
  drives: DriveSpace[];
}

/** One SSD's health (core/src/ssd_health.rs). null: Windows didn't say. */
export interface SsdHealth {
  name: string;
  drives: string[];
  temperature: number | null;
  wearUsed: number | null;
  lifeLeft: number | null;
  mediaErrors: number | null;
  status: CheckStatus;
  problems: string[];
}

/** The active plan's screen and sleep timeouts in seconds (0 = never).
 *  null: Windows wouldn't say. (core/src/battery.rs) */
export interface PowerTimeouts {
  screenOnBattery: number | null;
  screenPluggedIn: number | null;
  sleepOnBattery: number | null;
  sleepPluggedIn: number | null;
}

/** The Battery health card on This PC (core/src/battery.rs). null: Windows
 *  didn't give the value, or gave 0, so it's shown as Couldn't verify. */
export interface BatteryCard {
  /** false on a desktop: no battery, no errors. */
  present: boolean;
  designMwh: number | null;
  fullMwh: number | null;
  /** Can be over 100: shown as it is. */
  healthPercent: number | null;
  cycles: number | null;
  timeouts: PowerTimeouts;
  screenOff: 'good' | 'offer' | 'unknown' | 'noBattery';
  error: string | null;
}

/** One check on the per-game health line (core/src/game_health.rs). */
export interface HealthCheck {
  /** Game Mode: on / off / unknown. Efficiency Mode: normal / eco /
   *  notRunning / unknown. Compatibility flags: none / flags / unknown. */
  state: string;
  /** Why it's unknown, in Windows' words, or null. */
  reason: string | null;
}

/** The per-game health line on Game Profiles. Strictly read-only. */
export interface GameHealth {
  exe: string;
  gameMode: HealthCheck;
  efficiency: HealthCheck;
  compat: HealthCheck;
  /** Compatibility flag words found for this game. Untrusted text. */
  flags: string[];
}

/** Windows Storage Sense status card on This PC (core/src/storage_sense.rs). Strictly read-only. */
export interface StorageSenseCard {
  state: 'on' | 'off' | 'unknown' | string;
  managedByPolicy: boolean;
  summary: string;
  schedule: string | null;
  recycleBin: string | null;
  downloads: string | null;
  tempFiles: boolean | null;
  tip: string;
  error: string | null;
}

export interface ExplainedCrash {
  id: string;
  time: string;
  app: string;
  module: string;
  code: string;
  kind: string;
  severity: 'warn' | 'info' | string;
  title: string;
  cause: string;
  tip: string;
  count: number;
}

export interface CrashReport {
  windowDays: number;
  totalEvents: number;
  crashes: ExplainedCrash[];
  logError: string | null;
}

export type WakeStatus = 'found' | 'noHistory' | 'noSource' | 'unknown';
export type WakeKind = 'powerButton' | 'device' | 'timer' | 'other';

/** One wake source parsed from powercfg /lastwake (core/src/wake.rs). */
export interface WakeSource {
  kind: WakeKind;
  label: string;
  detail: string | null;
  explain: string;
}

/** The Wake-cause explainer card on This PC (core/src/wake.rs). Read only. */
export interface WakeCard {
  status: WakeStatus;
  sources: WakeSource[];
  armed: string[];
  armedError: string | null;
  error: string | null;
  source: string;
}

export interface StatusState {
  netUp: number[];
  netDown: number[];
  vitals: Vitals | null;
  processes: ProcessRow[];
  sort: ProcessSort;
  ssd: SsdHealth[] | null;
  /** Why SSD health couldn't be read (needs administrator, or no SSD). */
  ssdError: string;
  /** Recent Windows crash/WER events explained in plain words. Strictly read-only. */
  crashes: CrashReport | null;
  crashesError: string;
}

/** Old installers in Downloads (core/src/installers.rs). */
export interface OldInstaller {
  name: string;
  bytes: number;
  ageDays: number;
  modifiedSecs: number;
}

export interface SweepReport {
  moved: string[];
  movedBytes: number;
  skipped: string[];
  note: string | null;
}

export interface SweepState {
  phase: 'idle' | 'running' | 'done';
  list: OldInstaller[];
  /** Names ticked. None by default. */
  picked: string[];
  /** Waiting on "Move to Recycle Bin". */
  confirm: boolean;
  busy: boolean;
  error: string;
  note: { text: string; tone: 'good' | 'bad' } | null;
}

/** One choice in the driver panel, like "Prefer maximum performance". */
export interface PanelChoice {
  id: string;
  label: string;
}

/** One NVIDIA Control Panel or AMD Software setting (see core/src/driver_panel.rs). */
export interface PanelRow {
  key: string;
  label: string;
  why: string;
  source: string;
  choices: PanelChoice[];
  suggested: string;
  /** The choice the driver holds now, if it matches one. */
  now?: string;
  /** The value now in words, like "Off (driver default)" or "117 fps". */
  nowText: string;
  /** TweakHawk changed it and holds the old value. */
  changed: boolean;
  /** False when this card or driver doesn't have it. */
  supported: boolean;
  /** A preset changes this one too. */
  presetManaged: boolean;
}

export interface DriverPanel {
  /** "NVIDIA Control Panel" or "AMD Software". */
  app: string;
  rows: PanelRow[];
  problem?: string;
}

export interface DriverState {
  phase: 'idle' | 'running' | 'done';
  panel: DriverPanel | null;
  error: string;
  /** The row being changed right now, or ''. */
  busyKey: string;
}

export interface AppState {
  route: Route;
  /** True when the real Rust side is connected (the Windows app). False = sample data. */
  real: boolean;
  /** Running as administrator. Some startup apps need it. */
  isAdmin: boolean;
  /** Applying fixes or undoing, so buttons can say "Applying...". */
  busy: 'apply' | 'undo' | 'gameMode' | 'preset' | 'undoPreset' | 'revert' | 'knownGood' | 'restore' | 'profile' | 'driver' | 'startup' | 'recovery' | 'update' | null;
  /** GPU presets from the last check. Null before the first one. */
  presets: PresetsInfo | null;
  /** The last check found built-in graphics and a graphics card. */
  twoGpus: boolean;
  /** Which preset card is open, so its full list shows. */
  openPreset: string;
  /** Browser preview only: which sample PC is shown ('desktop', 'gaming', 'builtin'). */
  samplePc: string;
  /** Shown in Settings when copying the report to the clipboard failed. */
  reportText: string;
  /** Text typed into boxes, kept here so a redraw doesn't wipe it. */
  drafts: { profileExe: string; profilePreset: string; fpsGame: string; fpsSeconds: number; fpsName: string; sharePaste: string };
  /** "Start with Windows" as Windows has it. Null in the preview or before the first read. */
  startup: StartupStatus | null;
  /** True when Windows' startup list couldn't be read, so On or Off isn't known. */
  startupUnread?: boolean;
  /** The ask before turning "Start with Windows" on is showing. */
  startupAsk: boolean;
  /** Shared profiles: the copy text (shown when the clipboard failed), the
   *  paste box being open, and what a paste would add. */
  share: { text: string; open: boolean; preview: SharePreview | null };
  /** The game whose profile is on right now, or ''. */
  activeProfile: string;
  /** Which community guide is open on the Presets screen. */
  openGuide: string;
  /** Fixes and preset cards showing "What will this change?", by id. */
  openPreview: string[];
  /** The Recycle Bin size the person ticked the second box for. It only
   *  counts while it's the size the fix shows, so a new scan with another
   *  size asks again. */
  recycleOk?: number;
  /** The shader cache size the person ticked "Yes, reset them" for, under
   *  the Advanced "Reset GPU shader caches" fix. Same rule as recycleOk, and
   *  unticking the fix clears it. */
  shaderOk?: number;
  /** Each fix's last Apply, by id (see fixResults.ts). */
  fixResults: Record<string, FixResult>;
  /** What's typed in the search box on Fixes. Only changes what shows. */
  fixQuery: string;
  fixFilter: FixFilter;
  /** "Already set or doesn't apply" is open. */
  notOfferedOpen: boolean;
  /** The last run closed without turning Game mode off (a crash or power cut). */
  needsRecovery: boolean;
  /** Games Windows runs on the graphics card because TweakHawk set it (program paths). */
  gpuChoices: string[];
  /** Games TweakHawk added Compatibility flags to, with Put back. */
  compatChoices: CompatChoice[];
  /** Which part of Settings is showing ('general', 'safety', ...). */
  settingsArea: SettingsArea;
  update: UpdateState;
  /** TweakHawk was updated since you last opened it: the version it's now,
   *  for the Home note that links to what's new. '' hides the note. */
  updatedTo: string;
  /** Settings > History, newest first. null until it's opened. */
  changes: ChangeRow[] | null;
  /** Why History couldn't be read, or ''. */
  changesError: string;
  /** This PC's Battery health card. null until This PC is opened. The
   *  preview doesn't use it: it shows the sample PC's card. */
  battery: BatteryCard | null;
  /** Why the card couldn't be read at all, or ''. */
  batteryError: string;
  /** This PC's Wake-cause explainer card. null until This PC is opened. */
  wake: WakeCard | null;
  /** Why the wake card couldn't be read at all, or ''. */
  wakeError: string;
  /** This PC's Storage Sense status card (null until read). Strictly read-only. */
  storageSense: StorageSenseCard | null;
  storageSenseError: string;
  /** Game Profiles' health line, one per saved game (null until read).
   *  Strictly read-only. */
  gameHealth: GameHealth[] | null;
  /** Why the health line couldn't be read, or ''. */
  gameHealthError: string;
  /** The Advanced group on Fixes is open. Closed by default. */
  advancedOpen: boolean;
  presentMon: PresentMonStatus | null;
  fpsRuns: FpsRun[];
  /** The two tests in "Compare two tests", by id. '' picks one for you. */
  compare: { a: string; b: string };
  fpsTest: 'idle' | 'running';
  notice: Notice | null;
  /** One sentence under the Game mode switch, from the Rust side. */
  gameModeNote: string;
  /** Counts from the last Game mode switch. null before any switch. */
  gameModeCounts: GameModeCounts | null;
  /** The last Ignore or Stop ignoring, said once by the screen reader. */
  ignoreNews: { area: string; ignored: boolean } | null;
  /** Drift Guard: the saved copy, what changed since, and whether
   *  "Restore my setup" shows what it will change. */
  knownGood: KnownGoodInfo | null;
  drift: Drift | null;
  driftOpen: boolean;
  /** TweakHawk's own RAM and CPU, for the status bar. */
  own: OwnUsage | null;
  /** The Background noise card. null before a check. */
  noise: BackgroundNoise | null;
  /** True until the person closes the first-run welcome. */
  welcome: boolean;
  /** "How to use TweakHawk" is open. */
  howToOpen: boolean;
  /** The Menu in the slim top bar (narrow windows) is open. */
  navOpen: boolean;
  /** The guide's step, kept when it closes so it opens where you left off. */
  howToStep: number;
  /** "Back up before applying?", open until Cancel or Back up & apply. */
  applyConfirm: ApplyConfirm | null;
  /** "Keep or Undo" after Fixes or a GPU preset changed something. Stays on
   *  every screen until Keep, Undo, Undo all or a fair fps test's Keep or Revert. */
  applyBanner: ApplyBanner | null;
  gameMode: boolean;
  pc: PcInfo;
  lastScan: { date: string; score: number };
  /** The score the ring showed when a check started, ignored checks left out. */
  lastShown?: number;
  scan: { phase: Phase; found: Check[] };
  /** Home shows the problems first. This opens the checks that passed too. */
  showAllChecks: boolean;
  /** Home's "More details": background apps, passed checks and the saved good setup. */
  showHomeMore: boolean;
  /** Home shows the 5 biggest problems until this is on. */
  showAllProblems: boolean;
  fixes: Fix[];
  bench: { phase: Phase; progress: number; game: number };
  games: GameResult[];
  history: HistoryEntry[];
  settings: Settings;
  live: LiveStats;
  usb: UsbState;
  /** The Background apps tab. */
  apps: AppsState;
  /** The Look page. */
  look: LookState;
  /** The Storage Map tab. */
  storage: StorageState;
  /** The System Status tab. */
  status: StatusState;
  /** Old installers in Downloads, on Clean up. */
  sweep: SweepState;
  /** The Clean up checklist under its hero is open. */
  cleanupOpen: boolean;
  /** The driver panel on the Presets screen. */
  driver: DriverState;
  /** The last check said this PC looks low-end, so the panel suggests the faster choices. */
  lowEnd: boolean;
}

/** What "Back up & apply" runs: the picked fixes, one GPU preset (arg is its
 *  id) or Restore my setup. `hide` is the "Don't show this reminder again" box. */
export interface ApplyConfirm {
  kind: 'fixes' | 'preset' | 'restore';
  arg: string;
  hide: boolean;
}

/** What the banner's Undo puts back: fixes Windows changed (ids) and the GPU
 *  preset. `cleaned` is true when clean-up deleted files, which can't come back. */
export interface ApplyBanner {
  fixes: string[];
  preset: boolean;
  cleaned: boolean;
}
