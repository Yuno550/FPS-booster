//! Everything that talks to Windows. Only built on Windows (see platform/mod.rs).

mod adlx;
mod apply_now;
mod look;
mod battery;
mod bgapps;
mod calm;
mod cpu_heat;
mod crashes;
mod devnode;
mod display;
mod dxgi;
mod events;
mod files;
mod fixes;
mod footprint;
mod fps_test;
mod game_health;
mod games;
mod history;
mod hub_power;
mod installers;
mod instance;
mod live;
#[cfg(test)]
mod live_test;
mod nvapi;
mod overlays;
mod packages;
mod panel;
mod pcie;
mod power;
mod presets;
mod processes;
mod recovery;
mod recycle;
mod registry;
mod restore;
mod reveal;
mod scan;
mod sched;
mod ssd_health;
mod startup;
mod storage_scan;
mod storage_sense;
mod sys;
mod temp_clean;
mod usb;
mod vitals;
mod wake;
mod wlan;
mod wmi_reads;

use frameforge_core::runs::TestRun;
use frameforge_core::model::{ApplyReport, CompatChoice, GameModeReport, GpuChoice, LiveStats, ScanReport, UndoReport};

pub use fps_test::PresentMonStatus;
pub use frameforge_core::startup::StartupStatus;

pub const SUPPORTED: bool = true;

pub fn scan() -> Result<ScanReport, String> {
    let r = scan::read_all();
    let mut report = frameforge_core::build_report(&r);
    // "What will this change?": each registry value as it is now, read
    // fresh, from the same list the fixes apply.
    // Same X3D answer as the fixes, which read the CPU name from the registry.
    let x3d = scan::is_x3d();
    frameforge_core::preview::fill_registry(&mut report.fixes, x3d, r.gpu_scheduling, r.is_admin, registry::read);
    // Drift Guard: compare with "My Known-Good Setup". Only reads.
    if let Some(known) = files::load_known_good() {
        report.drift = frameforge_core::drift::diff(&known, &report);
        report.known_good = Some(known.info());
    }
    Ok(report)
}

/// Saves what a fresh scan finds as "My Known-Good Setup". Changes nothing
/// in Windows: the scan only reads, and the copy is TweakHawk's own file.
pub fn save_known_good() -> Result<frameforge_core::drift::KnownGoodInfo, String> {
    let _lock = files::lock_backup()?;
    let r = scan::read_all();
    let report = frameforge_core::build_report(&r);
    let known = frameforge_core::drift::snapshot(&report, files::now());
    files::save_known_good(&known)?;
    Ok(known.info())
}

pub fn forget_known_good() -> Result<(), String> {
    let _lock = files::lock_backup()?;
    files::clear_known_good()
}

/// TweakHawk's own RAM and CPU, with its WebView2 processes. Only reads.
pub fn own_usage() -> Option<frameforge_core::footprint::Usage> {
    footprint::usage()
}

// Every action below that saves one of TweakHawk's files holds the files
// lock for the whole action, from the first load to the last save, so
// another copy of the app or the script can't change a file in between.
// The scan and the other reads don't take it.

pub fn apply(ids: &[String], startup: &[String], tasks: &[String], recycle: Option<u64>, shader: Option<u64>) -> Result<ApplyReport, String> {
    let _lock = files::lock_backup()?;
    let before = files::backup_or_empty();
    let mut report = fixes::apply(ids, startup, tasks, recycle, shader)?;
    history::after_fixes(&before, &mut report);
    Ok(report)
}

/// A Windows restore point, made before fixes when the setting is on.
pub fn restore_point() -> Result<String, String> {
    restore::make()
}

pub fn undo() -> Result<UndoReport, String> {
    let _lock = files::lock_backup()?;
    let mut report = fixes::undo_all()?;
    // Discord's setting lives in its own backup (apps-backup.json). Chrome's
    // and Edge's policies are in backup.json, so undo_all already did them.
    match bgapps::undo_all_apps() {
        Ok(apps) => {
            report.restored += apps.restored;
            report.left.extend(apps.left);
            report.nothing_to_undo = report.nothing_to_undo && apps.nothing_to_undo;
        }
        Err(e) => {
            report.left.push(format!("Discord: {e}"));
            report.nothing_to_undo = false;
        }
    }
    history::after_undo_all(&mut report);
    Ok(report)
}

/// Game mode without the Wallpaper Engine switch, for the live tests.
#[cfg(test)]
pub fn game_mode(on: bool, power_plan: bool, calm_apps: bool, game: Option<&str>) -> Result<GameModeReport, String> {
    game_mode_with(on, power_plan, calm_apps, false, game)
}

/// Game mode, and on the way on, Wallpaper Engine stopped when asked. Off
/// starts it again only if Game mode stopped it, whatever is asked.
pub fn game_mode_with(on: bool, power_plan: bool, calm_apps: bool, stop_wallpaper: bool, game: Option<&str>) -> Result<GameModeReport, String> {
    let _lock = files::lock_backup()?;
    let mut report = fixes::game_mode(on, power_plan, calm_apps, game)?;
    if on && stop_wallpaper {
        let note = bgapps::wallpaper_stop();
        if !note.is_empty() {
            let was = if power_plan || calm_apps { report.note.as_str() } else { "" };
            report.note = frameforge_core::calm::join_notes(was, &note);
        }
    }
    Ok(report)
}

/// The Background apps tab: Chrome, Edge, Discord and Wallpaper Engine. Only reads.
pub fn bg_apps_read() -> frameforge_core::bgapps::BgAppsReport {
    bgapps::read()
}

/// Changes one Background apps setting, backing it up first.
pub fn bg_apps_set(card: &str, choice: &str) -> Result<frameforge_core::bgapps::BgAppsResult, String> {
    bgapps::set(card, choice)
}

/// Puts one Background apps setting back.
pub fn bg_apps_undo(card: &str) -> Result<frameforge_core::bgapps::BgAppsResult, String> {
    bgapps::undo(card)
}

/// RAM, CPU and graphics card use per app family. Only reads.
pub fn bg_apps_cost() -> Vec<frameforge_core::bgapps::CostRow> {
    bgapps::cost()
}

pub fn game_mode_is_on() -> bool {
    fixes::game_mode_is_on()
}

pub fn live() -> LiveStats {
    live::read()
}

/// The USB port finder: where each mouse and keyboard is plugged in. Only reads.
pub fn usb_ports() -> Result<frameforge_core::usb::UsbReport, String> {
    let mut report = usb::read()?;
    let threads = std::thread::available_parallelism().map(|n| n.get() as u32).unwrap_or(0);
    frameforge_core::usb::note_fast_polling(&mut report, threads);
    Ok(report)
}

/// Applies Most fps, Balanced or Best looks ("maxfps", "balanced", "quality").
pub fn apply_preset(id: &str) -> Result<ApplyReport, String> {
    let _lock = files::lock_backup()?;
    let was = files::applied_preset();
    let mut report = presets::apply(id)?;
    history::after_preset(id, was, &mut report);
    Ok(report)
}

/// Keep or Revert: undoes only the fixes (and the preset) changed between
/// two fps tests.
pub fn revert_changes(fixes: &[String], preset: bool) -> Result<UndoReport, String> {
    let _lock = files::lock_backup()?;
    let was = history::before_revert(fixes, preset);
    let mut report = fixes::revert_fixes(fixes, preset)?;
    history::after_revert(was, &mut report);
    Ok(report)
}

/// Puts back the GPU settings and refresh rate from before any preset.
pub fn undo_preset() -> Result<UndoReport, String> {
    let _lock = files::lock_backup()?;
    let was = files::applied_preset();
    let mut report = presets::undo_preset()?;
    history::after_undo_preset(was, &mut report);
    Ok(report)
}

/// The driver panel: each NVIDIA or AMD setting and its value now. Only reads.
pub fn driver_panel(laptop: bool, low_end: bool) -> Result<frameforge_core::driver_panel::DriverPanel, String> {
    panel::read(laptop, low_end)
}

/// Changes one driver panel setting, after saving the old value.
pub fn driver_set(key: &str, choice: &str, laptop: bool, low_end: bool) -> Result<ApplyReport, String> {
    let _lock = files::lock_backup()?;
    let was = history::driver_now(key, laptop, low_end);
    let mut report = panel::set(key, choice, laptop, low_end)?;
    history::after_driver(key, was, false, laptop, low_end, &mut report);
    Ok(report)
}

/// Puts one driver panel setting back to how it was before TweakHawk.
pub fn driver_put_back(key: &str, laptop: bool, low_end: bool) -> Result<ApplyReport, String> {
    let _lock = files::lock_backup()?;
    let was = history::driver_now(key, laptop, low_end);
    let mut report = panel::put_back(key, laptop, low_end)?;
    history::after_driver(key, was, true, laptop, low_end, &mut report);
    Ok(report)
}

/// Settings > Safety > Export recovery kit. Changes nothing in Windows.
pub fn export_recovery() -> Result<frameforge_core::recovery::RecoveryReport, String> {
    recovery::export()
}

/// Settings > History: every change applied or put back, newest first.
/// Only reads TweakHawk's own files.
pub fn change_history() -> Vec<frameforge_core::history::HistoryRow> {
    // Under the lock when it can be had, so a damaged file is only set aside
    // while nothing else writes it. If a change is running, it still reads.
    let _lock = files::try_lock_backup();
    history::rows()
}

/// The games TweakHawk set to run on the graphics card. Only reads.
pub fn gpu_choices() -> Result<Vec<String>, String> {
    fixes::gpu_choices()
}

/// Puts one game's graphics choice back to Windows' own.
pub fn remove_gpu_choice(path: &str) -> Result<(), String> {
    let _lock = files::lock_backup()?;
    fixes::remove_gpu_choice(path)
}

/// The games TweakHawk added compatibility flags to. Only reads.
pub fn compat_choices() -> Result<Vec<CompatChoice>, String> {
    fixes::compat_choices()
}

/// Takes TweakHawk's compatibility flags off one game.
pub fn remove_compat_choice(path: &str) -> Result<(), String> {
    let _lock = files::lock_backup()?;
    fixes::remove_compat_choice(path)
}

/// Adds fullscreen optimizations off and/or the high DPI override to a
/// running game, from its next start.
pub fn set_compat_flags(exe: &str, fullscreen_off: bool, dpi: bool) -> Result<CompatChoice, String> {
    fixes::set_compat_flags(exe, fullscreen_off, dpi)
}

/// Once, when the window opens: true when the last run ended without
/// closing (a crash, say) while Game mode was on, so Home offers to put
/// things back. Then leaves this run's mark.
pub fn startup_check() -> bool {
    let own = std::process::id();
    let mark = files::running_mark();
    let me = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()));
    let mut still_running = false;
    if let Some(pid) = mark.filter(|p| *p != own) {
        processes::each(|name, p| {
            still_running = p == pid && me.as_deref() == Some(name.to_lowercase().as_str());
            still_running
        });
    }
    let crashed = frameforge_core::calm::needs_recovery(mark, own, still_running, fixes::game_mode_is_on());
    if !still_running {
        let _ = files::set_running_mark();
    }
    crashed
}

/// TweakHawk is closing normally.
pub fn clean_exit() {
    files::clear_running_mark();
}

/// Every program running now, by name (for the game strip's anti-cheat
/// check). None when Windows couldn't list them.
pub fn running_programs() -> Option<Vec<String>> {
    processes::running_checked()
}

#[link(name = "user32")]
extern "system" {
    fn SetWindowPos(hwnd: *mut std::ffi::c_void, after: isize, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> i32;
}

/// Shows a window on top of the others, or hides it, without making it the
/// active one, so the game strip never takes the keyboard from the game.
/// Tauri's own `show` activates the window even when it can't take focus.
/// Use this for both showing and hiding: Tauri keeps its own note of
/// whether the window is shown, and skips a `hide` it thinks isn't needed.
pub fn show_without_focus(hwnd: *mut std::ffi::c_void, show: bool) -> bool {
    const HWND_TOPMOST: isize = -1;
    const SWP_NOSIZE: u32 = 0x0001;
    const SWP_NOMOVE: u32 = 0x0002;
    const SWP_NOACTIVATE: u32 = 0x0010;
    const SWP_SHOWWINDOW: u32 = 0x0040;
    const SWP_HIDEWINDOW: u32 = 0x0080;
    let shown = if show { SWP_SHOWWINDOW } else { SWP_HIDEWINDOW };
    // Safety: a window handle from Tauri; this changes only how it's shown.
    unsafe { SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE | shown) != 0 }
}

/// Which of the given game programs are running now (for game profiles).
pub fn running_games(exes: &[String]) -> Vec<String> {
    frameforge_core::profiles::running_games(&processes::running(), exes)
}

/// Makes a running game use the graphics card from its next start.
pub fn use_graphics_card(exe: &str) -> Result<GpuChoice, String> {
    fixes::use_graphics_card(exe)
}

pub fn presentmon_status() -> Result<PresentMonStatus, String> {
    fps_test::status()
}

pub fn open_tools_folder() -> Result<(), String> {
    fps_test::open_folder()
}

/// Opens a Windows Settings page from the hardcoded list, through Windows'
/// own explorer.exe. No shell, and nothing from the screen but a page name.
pub fn open_settings_page(page: &str) -> Result<(), String> {
    let uri = frameforge_core::settings_link::settings_uri(page).ok_or(frameforge_core::settings_link::UNKNOWN_PAGE)?;
    std::process::Command::new(sys::windows_folder().join("explorer.exe"))
        .arg(uri)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Windows Settings didn't open: {e}"))
}

/// Records `seconds` of the game with PresentMon and works out the fps.
pub fn fps_test(game: &str, seconds: u32) -> Result<TestRun, String> {
    fps_test::run(game, seconds)
}

/// "Start with Windows" as the Run list has it now. Only reads.
pub fn startup_status() -> Result<StartupStatus, String> {
    startup::status()
}

/// Turns "Start with Windows" on (after saving the old value) or off, then reads it back.
pub fn set_startup(on: bool) -> Result<StartupStatus, String> {
    startup::set(on)
}

/// Run first thing: later DLL loads skip the current folder and PATH.
pub fn safe_dll_search() {
    sys::safe_dll_search();
}

/// True when no other TweakHawk runs. Otherwise shows that one's window.
pub fn claim_single_instance() -> bool {
    instance::claim()
}

// --- Storage Map, System Status, SSD health and Old installers -----------
// All of these only read, except recycle_installers, which moves the files
// you ticked to the Recycle Bin (never a permanent delete).

/// The fixed drives and their free room, for the Storage Map's picker.
pub fn storage_drives() -> Vec<frameforge_core::vitals::DriveSpace> {
    storage_scan::drives()
}

/// Starts the Storage Map's scan of one drive, like "C:". Only reads.
pub fn storage_scan(drive: &str) -> Result<frameforge_core::storage_walk::ScanProgress, String> {
    storage_scan::start(drive)
}

pub fn storage_status() -> frameforge_core::storage_walk::ScanProgress {
    storage_scan::status()
}

pub fn storage_cancel() {
    storage_scan::cancel()
}

pub fn storage_view(id: usize, width: f64, height: f64) -> Result<frameforge_core::treemap::View, String> {
    storage_scan::view(id, width, height)
}

/// "Look closer" at a folder past the first scan's depth. Only reads.
pub fn storage_closer(id: usize, width: f64, height: f64) -> Result<frameforge_core::treemap::View, String> {
    storage_scan::closer(id, width, height)
}

/// Open in Explorer for a file or folder from the scan.
pub fn storage_open(id: usize) -> Result<(), String> {
    storage_scan::open(id)
}

/// Network, drives and cores for System Status. Only reads.
pub fn system_vitals() -> frameforge_core::vitals::Vitals {
    vitals::read()
}

/// The busiest programs for System Status. Only reads.
pub fn top_processes(sort: &str) -> Vec<frameforge_core::vitals::ProcessRow> {
    vitals::top_processes(sort)
}

/// Each SSD's heat, wear and errors. Only reads.
pub fn ssd_health_now() -> Result<Vec<frameforge_core::ssd_health::SsdHealth>, String> {
    ssd_health::health()
}

/// The battery's health and the power plan's screen and sleep timeouts.
/// Only reads.
pub fn battery_now() -> frameforge_core::battery::BatteryCard {
    battery::card()
}

/// Recent Windows Application/System crash and WER events explained in plain
/// words. Strictly read-only.
pub fn recent_crashes() -> frameforge_core::crashes::CrashReport {
    crashes::recent_crashes()
}

/// What last woke the PC from sleep and which devices are allowed to wake it.
/// Only reads.
pub fn wake_now() -> frameforge_core::wake::WakeCard {
    wake::card()
}

/// Windows Storage Sense state, schedule, and cleanup thresholds. Strictly
/// read-only.
pub fn storage_sense_now() -> frameforge_core::storage_sense::StorageSenseCard {
    storage_sense::card()
}

/// The per-game health line for each saved game (Game Mode, Efficiency
/// Mode on the running game, compatibility flags). Strictly read-only.
pub fn game_health_check(exes: &[String]) -> Vec<frameforge_core::game_health::GameHealth> {
    game_health::check(exes)
}

/// Old .exe, .msi and .iso files in Downloads. Only reads.
pub fn old_installers() -> Result<Vec<frameforge_core::installers::OldInstaller>, String> {
    installers::list()
}

/// Moves the ticked old installers to the Recycle Bin, then writes one
/// History line (how many and how big).
pub fn recycle_installers(names: &[String]) -> Result<frameforge_core::installers::SweepReport, String> {
    let _lock = files::lock_backup()?;
    let mut report = installers::recycle(names);
    history::after_sweep(&mut report);
    Ok(report)
}

/// Open in Explorer for one listed old installer, or Downloads itself.
pub fn open_installer(name: Option<&str>) -> Result<(), String> {
    installers::open(name)
}

/// The Look page. Only reads.
pub fn look_read() -> frameforge_core::look::LookReport {
    look::read()
}

/// Turns one Look setting on, backed up first.
pub fn look_set(card: &str) -> Result<frameforge_core::look::LookResult, String> {
    look::set(card)
}

/// Puts one Look setting back to how it was before TweakHawk.
pub fn look_undo(card: &str) -> Result<frameforge_core::look::LookResult, String> {
    look::undo(card)
}
