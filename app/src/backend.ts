// The bridge to the Rust side (src-tauri/src/main.rs).
//
// Inside the real app, Tauri puts an `invoke` function on the page. Calling
// invoke('run_scan') runs the Rust function with the same name and gives
// back its result as a Promise (a value that arrives later).
//
// In a normal browser (the preview page) there's no Tauri, so `real` stays
// false and the app keeps using sample data. Same screens, both ways.
import { t } from './i18n/index.js';
import type { SettingsPage } from './doItForMe.js';
import type { BatteryCard, CrashReport, DriveSpace, GameHealth, MapView, OldInstaller, ProcessRow, ProcessSort, ScanProgress, SsdHealth, StorageSenseCard, StripCorner, SweepReport, Vitals, WakeCard } from './types.js';
import type { ApplyReport, LookReport, LookResult, BgAppsReport, BgAppsResult, ChangeRow, CostRow, DriverPanel, FpsTestResult, GameModeOptions, GameModeReport, GpuChoice, CompatChoice, KnownGoodInfo, LiveReading, OwnUsage, PresentMonStatus, RecoveryReport, ScanReport, StartupStatus, UndoReport, UpdateCheck, UsbReport } from './types.js';

type Invoke = <T>(command: string, args?: Record<string, unknown>) => Promise<T>;

interface TauriGlobal {
  core?: { invoke?: Invoke };
  event?: { listen?: (event: string, handler: (e: { payload?: unknown }) => void) => Promise<() => void> };
}

/** Finds Tauri's invoke, if we're inside the app. */
function findInvoke(): Invoke | null {
  const tauri = (globalThis as { __TAURI__?: TauriGlobal }).__TAURI__;
  return typeof tauri?.core?.invoke === 'function' ? tauri.core.invoke : null;
}

let invoke: Invoke | null = null;

let ready: Promise<boolean> | null = null;

/**
 * Asks once, then remembers the answer. True only inside the Windows app.
 * (On Mac or Linux the Rust side answers "preview", so we use samples there too.)
 */
export function connect(): Promise<boolean> {
  ready ??= (async () => {
    const found = findInvoke();
    if (!found) return false;
    try {
      if ((await found<string>('app_mode')) !== 'windows') return false;
    } catch {
      return false;
    }
    invoke = found;
    return true;
  })();
  return ready;
}

/** A click in the first moment after start-up, before connect() has its
 *  answer, waits for it instead of failing. */
async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  if (!invoke) await connect();
  if (!invoke) throw new Error(t('error.notConnected'));
  return invoke<T>(command, args);
}

// One small function per Rust command, so the rest of the app never types
// a command name by hand.
export const backend = {
  scan: () => call<ScanReport>('run_scan'),
  /** `shader`: the shader cache size (bytes) the person said yes to, or
   *  null. The Windows side refuses the reset without it, or when the caches
   *  grew past it. */
  apply: (ids: string[], startup: string[], tasks: string[] = [], recycle: number | null = null, shader: number | null = null) =>
    call<ApplyReport>('apply_fixes', { ids, startup, tasks, recycle, shader }),
  restorePoint: () => call<string>('make_restore_point'),
  undo: () => call<UndoReport>('undo_all'),
  gameMode: (on: boolean, opts: GameModeOptions) =>
    call<GameModeReport>('set_game_mode', { on, powerPlan: opts.powerPlan, calmApps: opts.calmApps, stopWallpaper: opts.stopWallpaper, game: opts.game ?? null }),
  gameModeIsOn: () => call<boolean>('game_mode_is_on'),
  live: () => call<LiveReading>('live_stats'),
  usbPorts: () => call<UsbReport>('usb_ports'),
  /** The Background apps tab. Only reads. */
  bgApps: () => call<BgAppsReport>('bg_apps_read'),
  /** One Background apps change, backed up first ("chrome-memsaver", "on"). */
  bgAppsSet: (card: string, choice: string) => call<BgAppsResult>('bg_apps_set', { card, choice }),
  bgAppsUndo: (card: string) => call<BgAppsResult>('bg_apps_undo', { card }),
  /** RAM, CPU and graphics card use per app. Only reads. */
  bgAppsCost: () => call<CostRow[]>('bg_apps_cost'),
  /** The Look page. Only reads. */
  look: () => call<LookReport>('look_read'),
  /** Turns one Look setting on, backed up first ("look-dark"). */
  lookSet: (card: string) => call<LookResult>('look_set', { card }),
  lookUndo: (card: string) => call<LookResult>('look_undo', { card }),
  /** Storage Map. Every call only reads; the map never deletes anything. */
  storageDrives: () => call<DriveSpace[]>('storage_drives'),
  storageScan: (drive: string) => call<ScanProgress>('storage_scan', { drive }),
  storageStatus: () => call<ScanProgress>('storage_status'),
  storageCancel: () => call<void>('storage_cancel'),
  /** Only a folder's number goes over; the Rust side keeps the paths. */
  storageView: (id: number, width: number, height: number) => call<MapView>('storage_view', { id, width, height }),
  storageCloser: (id: number, width: number, height: number) => call<MapView>('storage_closer', { id, width, height }),
  storageOpen: (id: number) => call<void>('storage_open', { id }),
  /** System Status: network, cores and drive space. Only reads. */
  systemVitals: () => call<Vitals>('system_vitals'),
  topProcesses: (sort: ProcessSort) => call<ProcessRow[]>('top_processes', { sort }),
  ssdHealth: () => call<SsdHealth[]>('ssd_health'),
  /** The Battery health card and the power plan's four timeouts. Only reads. */
  batteryInfo: () => call<BatteryCard>('battery_info'),
  /** Recent Windows Application/System crash and WER events. Strictly read-only. */
  recentCrashes: () => call<CrashReport>('recent_crashes'),
  /** What last woke the PC and which devices are allowed to wake it. Only reads. */
  wakeInfo: () => call<WakeCard>('wake_info'),
  /** Windows Storage Sense state, schedule, and cleanup thresholds. Strictly read-only. */
  storageSenseInfo: () => call<StorageSenseCard>('storage_sense_info'),
  /** Game Profiles' health line for each saved game. Strictly read-only. */
  gameHealthCheck: (exes: string[]) => call<GameHealth[]>('game_health_check', { exes }),
  /** Old installers at the top of Downloads. Only reads. */
  oldInstallers: () => call<OldInstaller[]>('old_installers'),
  /** Moves the ticked ones to the Recycle Bin, never deletes them. */
  recycleInstallers: (names: string[]) => call<SweepReport>('recycle_installers', { names }),
  /** Downloads in File Explorer, with one file picked, or the folder. */
  openInstaller: (name: string | null) => call<void>('open_installer', { name }),
  applyPreset: (id: string) => call<ApplyReport>('apply_preset', { id }),
  undoPreset: () => call<UndoReport>('undo_preset'),
  ownUsage: () => call<OwnUsage | null>('own_usage'),
  saveKnownGood: () => call<KnownGoodInfo>('save_known_good'),
  forgetKnownGood: () => call<null>('forget_known_good'),
  revertChanges: (fixes: string[], preset: boolean) => call<UndoReport>('revert_changes', { fixes, preset }),
  driverPanel: (laptop: boolean, lowEnd: boolean) => call<DriverPanel>('driver_panel', { laptop, lowEnd }),
  driverSet: (key: string, choice: string, laptop: boolean, lowEnd: boolean) =>
    call<ApplyReport>('driver_set', { key, choice, laptop, lowEnd }),
  driverPutBack: (key: string, laptop: boolean, lowEnd: boolean) => call<ApplyReport>('driver_put_back', { key, laptop, lowEnd }),
  runningGames: (exes: string[]) => call<string[]>('running_games', { exes }),
  useGraphicsCard: (exe: string) => call<GpuChoice>('use_graphics_card', { exe }),
  presentMonStatus: () => call<PresentMonStatus>('presentmon_status'),
  openToolsFolder: () => call<void>('open_tools_folder'),
  /** Only a page name goes over; the Rust side keeps the list of addresses. */
  openInstalledApps: () => call<void>('open_settings_page', { page: 'installedApps' }),
  /** One of the pages in SETTINGS_PAGES, by name. */
  openSettingsPage: (page: SettingsPage) => call<void>('open_settings_page', { page }),
  fpsTest: (game: string, seconds: number) => call<FpsTestResult>('fps_test', { game, seconds }),
  /** Games TweakHawk set to use the graphics card (program paths). Only reads. */
  gpuChoices: () => call<string[]>('gpu_choices'),
  /** Puts one game's graphics choice back to how it was. */
  removeGpuChoice: (path: string) => call<void>('remove_gpu_choice', { path }),
  /** Fullscreen optimizations off and/or the high DPI override for a running game. */
  setCompatFlags: (exe: string, fullscreenOff: boolean, dpi: boolean) => call<CompatChoice>('set_compat_flags', { exe, fullscreenOff, dpi }),
  /** Games TweakHawk added Compatibility flags to. Only reads. */
  compatChoices: () => call<CompatChoice[]>('compat_choices'),
  /** Takes TweakHawk's Compatibility flags off one game. */
  removeCompatChoice: (path: string) => call<void>('remove_compat_choice', { path }),
  /** True once per start when the last run closed while Game mode was on. */
  startupCheck: () => call<boolean>('startup_check'),
  /** "Start with Windows" as Windows has it. Only reads. */
  startWithWindowsStatus: () => call<StartupStatus>('start_with_windows_status'),
  /** Adds TweakHawk to Windows' startup list (backed up first) or takes it off, then reads it back. */
  setStartWithWindows: (on: boolean) => call<StartupStatus>('set_start_with_windows', { on }),
  /** Closing the window hides it in the tray instead of quitting. */
  setCloseToTray: (on: boolean) => call<void>('set_close_to_tray', { on }),
  /** Shows the game strip in `corner`, moves it there, or hides it. */
  setGameStrip: (on: boolean, corner: StripCorner) => call<void>('set_game_strip', { on, corner }),
  /** True when Windows started TweakHawk hidden in the tray. */
  startedInTray: () => call<boolean>('started_in_tray'),
  /** Settings > History, newest first. Only reads. */
  changeHistory: () => call<ChangeRow[]>('change_history'),
  /** Writes the recovery kit to Documents\\TweakHawk recovery and opens it. Changes nothing in Windows. */
  exportRecovery: () => call<RecoveryReport>('export_recovery'),
  /** Asks GitHub for a newer version. Sends nothing about this PC. */
  checkForUpdate: () => call<UpdateCheck>('check_for_update'),
  /** Downloads the version Check now found, checks its signature and runs
   *  its installer, which closes TweakHawk. */
  installUpdate: (version: string) => call<void>('install_update', { version }),
};

/** Runs `handler` each time the Rust side sends `event`. Does nothing in the preview. */
export function onEvent(event: string, handler: () => void): void {
  const tauri = (globalThis as { __TAURI__?: TauriGlobal }).__TAURI__;
  void tauri?.event?.listen?.(event, handler).catch(() => { /* no events */ });
}

/** Like onEvent, with what the Rust side sent along (unchecked: check its shape). */
export function onEventData(event: string, handler: (payload: unknown) => void): void {
  const tauri = (globalThis as { __TAURI__?: TauriGlobal }).__TAURI__;
  void tauri?.event?.listen?.(event, (e) => handler(e?.payload)).catch(() => { /* no events */ });
}

/** Rust errors arrive as plain text. Anything else gets a general message. */
export function errorText(e: unknown): string {
  if (typeof e === 'string' && e.trim()) return e;
  if (e instanceof Error && e.message) return e.message;
  return t('error.unknown');
}
