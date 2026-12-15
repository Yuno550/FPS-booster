// Hides the extra black console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! TweakHawk's Rust side.
//!
//! How it fits together:
//! - `frameforge-core` (the `core` folder) holds the rules: what counts as a
//!   problem, the score, the fix list, and how Undo works. Plain Rust, tested.
//! - `platform` reads the PC and makes changes. Real code on Windows, a
//!   stand-in elsewhere.
//! - This file turns those into "commands" the screens can call with
//!   `invoke("run_scan")`. Commands only run what's written here, so the web
//!   page can't run any program it wants. That limit is a big part of what
//!   keeps Tauri apps safe.

mod platform;
mod updates;

use std::sync::atomic::{AtomicBool, Ordering};

use frameforge_core::busy::BusyCount;
use frameforge_core::model::{ApplyReport, GameModeReport, LiveStats, ScanReport, UndoReport};
use frameforge_core::runs::TestRun;
use frameforge_core::startup::StartupStatus;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WindowEvent};

/// "Keep running in the tray when closed", from Settings. Off at start.
static CLOSE_TO_TRAY: AtomicBool = AtomicBool::new(false);
/// Started by Windows at sign-in (`--tray`): the window starts hidden.
static STARTED_IN_TRAY: AtomicBool = AtomicBool::new(false);
/// The tray icon is there, so a hidden window can be opened again.
static TRAY_OK: AtomicBool = AtomicBool::new(false);

/// Changes (and fps tests) running right now. Quit and closing the window
/// wait for these instead of stopping one halfway.
static CHANGING: BusyCount = BusyCount::new();
/// One fps test at a time: two PresentMon runs would fight over the game.
static FPS_TEST: frameforge_core::busy::OneAtATime = frameforge_core::busy::OneAtATime::new();

/// Runs slow work on a background thread, so the window never freezes.
/// `async` lets the screen keep animating while we wait.
async fn in_background<T: Send + 'static>(work: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|e| format!("The check stopped unexpectedly: {e}"))?
}

/// Asks GitHub whether a newer TweakHawk is out. Only reads; sends nothing
/// about this PC. See updates.rs.
#[tauri::command]
async fn check_for_update(app: AppHandle) -> Result<updates::UpdateCheck, String> {
    updates::check(app).await
}

/// Downloads the version Check now found, checks its signature, and runs
/// its installer, which closes TweakHawk. `version` must be the one shown.
#[tauri::command]
async fn install_update(app: AppHandle, version: String) -> Result<(), String> {
    if version.len() > 40 {
        return Err("That version isn't one TweakHawk offered.".into());
    }
    // Asked before this update counts itself, so only other work blocks it.
    let busy = CHANGING.busy();
    let _changing = CHANGING.enter();
    updates::install(app, version, busy).await
}

/// "windows" when the real scan works here, "preview" otherwise.
/// The screens use sample data in preview.
#[tauri::command]
fn app_mode() -> &'static str {
    if platform::SUPPORTED {
        "windows"
    } else {
        "preview"
    }
}

/// Reads the PC and returns checks, score and fixes. Changes nothing.
#[tauri::command]
async fn run_scan() -> Result<ScanReport, String> {
    in_background(platform::scan).await
}

/// Applies the fixes the person switched on. `ids` are fix ids like "power";
/// `startup` holds the ids of the startup apps they picked (where each
/// starts from plus its name, see `rules::startup_id`); `tasks` the full
/// names of the scheduled tasks they picked (see `tasks::task_id`). An older
/// screen that sends no `tasks` turns none off. `recycle` is the Recycle Bin
/// size they ticked a box to say yes to: without it, it's never emptied.
/// `shader` is the same for the shader cache reset: the size of the old
/// shader cache files they said yes to, or nothing is deleted.
#[tauri::command]
async fn apply_fixes(ids: Vec<String>, startup: Vec<String>, tasks: Option<Vec<String>>, recycle: Option<u64>, shader: Option<u64>) -> Result<ApplyReport, String> {
    let ids = frameforge_core::parse::capped(ids, 64, 64);
    let startup = frameforge_core::parse::capped(startup, 256, 1024);
    let tasks = frameforge_core::parse::capped(tasks.unwrap_or_default(), frameforge_core::tasks::MAX_OFFER, 512);
    let _changing = CHANGING.enter();
    in_background(move || platform::apply(&ids, &startup, &tasks, recycle, shader)).await
}

/// Makes a Windows restore point. Returns a note to show.
#[tauri::command]
async fn make_restore_point() -> Result<String, String> {
    let _changing = CHANGING.enter();
    in_background(platform::restore_point).await
}

/// Puts back every setting from the backup file.
#[tauri::command]
async fn undo_all() -> Result<UndoReport, String> {
    let _changing = CHANGING.enter();
    in_background(platform::undo).await
}

#[tauri::command]
async fn set_game_mode(on: bool, power_plan: bool, calm_apps: bool, stop_wallpaper: Option<bool>, game: Option<String>) -> Result<GameModeReport, String> {
    let game = match game {
        Some(g) => Some(frameforge_core::profiles::normalize_exe(&g).ok_or("That game's file name isn't one TweakHawk can use, so Game mode wasn't changed.")?),
        None => None,
    };
    let _changing = CHANGING.enter();
    let stop_wallpaper = stop_wallpaper.unwrap_or(false);
    in_background(move || platform::game_mode_with(on, power_plan, calm_apps, stop_wallpaper, game.as_deref())).await
}

/// The Background apps tab: Chrome, Edge, Discord and Wallpaper Engine. Only reads.
#[tauri::command]
async fn bg_apps_read() -> Result<frameforge_core::bgapps::BgAppsReport, String> {
    in_background(|| Ok(platform::bg_apps_read())).await
}

/// One Background apps change. Only the cards and choices core knows are taken.
#[tauri::command]
async fn bg_apps_set(card: String, choice: String) -> Result<frameforge_core::bgapps::BgAppsResult, String> {
    if !frameforge_core::bgapps::CARD_IDS.contains(&card.as_str()) || !frameforge_core::bgapps::choices(&card).contains(&choice.as_str()) {
        return Err("That isn't a setting the Background apps tab changes, so nothing changed.".into());
    }
    let _changing = CHANGING.enter();
    in_background(move || platform::bg_apps_set(&card, &choice)).await
}

/// Puts one Background apps setting back to how it was before TweakHawk.
#[tauri::command]
async fn bg_apps_undo(card: String) -> Result<frameforge_core::bgapps::BgAppsResult, String> {
    if !frameforge_core::bgapps::CARD_IDS.contains(&card.as_str()) {
        return Err("That isn't a setting the Background apps tab changes, so nothing changed.".into());
    }
    let _changing = CHANGING.enter();
    in_background(move || platform::bg_apps_undo(&card)).await
}

/// The Look page: Windows appearance settings. Only reads.
#[tauri::command]
async fn look_read() -> Result<frameforge_core::look::LookReport, String> {
    in_background(|| Ok(platform::look_read())).await
}

/// Turns one Look setting on. Only the cards core knows are taken.
#[tauri::command]
async fn look_set(card: String) -> Result<frameforge_core::look::LookResult, String> {
    if !frameforge_core::look::CARD_IDS.contains(&card.as_str()) {
        return Err("That isn't a setting the Look page changes, so nothing changed.".into());
    }
    let _changing = CHANGING.enter();
    in_background(move || platform::look_set(&card)).await
}

/// Puts one Look setting back to how it was before TweakHawk.
#[tauri::command]
async fn look_undo(card: String) -> Result<frameforge_core::look::LookResult, String> {
    if !frameforge_core::look::CARD_IDS.contains(&card.as_str()) {
        return Err("That isn't a setting the Look page changes, so nothing changed.".into());
    }
    let _changing = CHANGING.enter();
    in_background(move || platform::look_undo(&card)).await
}

/// RAM, CPU and graphics card use per app family, for the tab's meter. Only reads.
#[tauri::command]
async fn bg_apps_cost() -> Result<Vec<frameforge_core::bgapps::CostRow>, String> {
    in_background(|| Ok(platform::bg_apps_cost())).await
}

/// So the switch shows "on" if the app was closed while Game mode was on.
#[tauri::command]
fn game_mode_is_on() -> bool {
    platform::game_mode_is_on()
}

/// Applies a GPU preset: "maxfps", "balanced" or "quality".
#[tauri::command]
async fn apply_preset(id: String) -> Result<ApplyReport, String> {
    let _changing = CHANGING.enter();
    in_background(move || platform::apply_preset(&id)).await
}

/// Keep or Revert: puts back only the fixes (and the GPU preset) that were
/// changed between two fps tests. Only fix ids TweakHawk knows are taken.
#[tauri::command]
async fn revert_changes(fixes: Vec<String>, preset: bool) -> Result<UndoReport, String> {
    let fixes: Vec<String> = fixes.into_iter().filter(|f| frameforge_core::runs::REVERTABLE_FIXES.contains(&f.as_str())).take(frameforge_core::runs::REVERTABLE_FIXES.len()).collect();
    let _changing = CHANGING.enter();
    in_background(move || platform::revert_changes(&fixes, preset)).await
}

/// Saves what a fresh, read-only scan finds as "My Known-Good Setup".
#[tauri::command]
async fn save_known_good() -> Result<frameforge_core::drift::KnownGoodInfo, String> {
    let _changing = CHANGING.enter();
    in_background(platform::save_known_good).await
}

/// TweakHawk's own RAM and CPU, for the status bar. Only reads.
#[tauri::command]
async fn own_usage() -> Result<Option<frameforge_core::footprint::Usage>, String> {
    in_background(|| Ok(platform::own_usage())).await
}

/// Deletes "My Known-Good Setup". Changes nothing in Windows.
#[tauri::command]
async fn forget_known_good() -> Result<(), String> {
    let _changing = CHANGING.enter();
    in_background(platform::forget_known_good).await
}

/// Puts back the GPU settings and refresh rate from before any preset.
#[tauri::command]
async fn undo_preset() -> Result<UndoReport, String> {
    let _changing = CHANGING.enter();
    in_background(platform::undo_preset).await
}

/// The driver panel: NVIDIA Control Panel or AMD Software settings, as they are now.
#[tauri::command]
async fn driver_panel(laptop: bool, low_end: bool) -> Result<frameforge_core::driver_panel::DriverPanel, String> {
    in_background(move || platform::driver_panel(laptop, low_end)).await
}

/// Changes one driver panel setting. The old value is saved first.
#[tauri::command]
async fn driver_set(key: String, choice: String, laptop: bool, low_end: bool) -> Result<ApplyReport, String> {
    let _changing = CHANGING.enter();
    in_background(move || platform::driver_set(&key, &choice, laptop, low_end)).await
}

/// Puts one driver panel setting back to how it was before TweakHawk.
#[tauri::command]
async fn driver_put_back(key: String, laptop: bool, low_end: bool) -> Result<ApplyReport, String> {
    let _changing = CHANGING.enter();
    in_background(move || platform::driver_put_back(&key, laptop, low_end)).await
}

/// Settings > History: every change TweakHawk or the script applied or
/// put back, newest first. Only reads TweakHawk's own files.
#[tauri::command]
async fn change_history() -> Result<Vec<frameforge_core::history::HistoryRow>, String> {
    in_background(|| Ok(platform::change_history())).await
}

/// Settings > Safety > Export recovery kit. Writes a folder in Documents
/// and opens it; changes nothing in Windows.
#[tauri::command]
async fn export_recovery() -> Result<frameforge_core::recovery::RecoveryReport, String> {
    in_background(platform::export_recovery).await
}

/// CPU, memory and graphics card right now, asked for every second.
/// On a background thread: a sync command would run on the main thread and
/// the GPU counters and HWiNFO's shared memory can be slow to answer.
#[tauri::command]
async fn live_stats() -> Result<LiveStats, String> {
    in_background(|| Ok(platform::live())).await
}

// --- Storage Map, System Status, SSD health, Old installers --------------

/// The fixed drives and their free room, for the Storage Map's picker.
#[tauri::command]
async fn storage_drives() -> Result<Vec<frameforge_core::vitals::DriveSpace>, String> {
    in_background(|| Ok(platform::storage_drives())).await
}

/// Starts the Storage Map's read-only scan of one drive ("C:"). The scan
/// runs on a thread of its own; storage_status says how it's going.
#[tauri::command]
async fn storage_scan(drive: String) -> Result<frameforge_core::storage_walk::ScanProgress, String> {
    in_background(move || platform::storage_scan(&drive)).await
}

#[tauri::command]
async fn storage_status() -> Result<frameforge_core::storage_walk::ScanProgress, String> {
    in_background(|| Ok(platform::storage_status())).await
}

#[tauri::command]
async fn storage_cancel() -> Result<(), String> {
    in_background(|| {
        platform::storage_cancel();
        Ok(())
    })
    .await
}

/// One folder of the scan as the map shows it. The screen only sends an
/// id: paths stay on this side.
#[tauri::command]
async fn storage_view(id: usize, width: f64, height: f64) -> Result<frameforge_core::treemap::View, String> {
    in_background(move || platform::storage_view(id, width, height)).await
}

#[tauri::command]
async fn storage_closer(id: usize, width: f64, height: f64) -> Result<frameforge_core::treemap::View, String> {
    in_background(move || platform::storage_closer(id, width, height)).await
}

/// Open in Explorer for a file or folder from the scan.
#[tauri::command]
async fn storage_open(id: usize) -> Result<(), String> {
    in_background(move || platform::storage_open(id)).await
}

/// Network, drives and cores for System Status, asked for every second
/// while that tab shows (never in Gaming Mode or with the window hidden).
#[tauri::command]
async fn system_vitals() -> Result<frameforge_core::vitals::Vitals, String> {
    in_background(|| Ok(platform::system_vitals())).await
}

#[tauri::command]
async fn top_processes(sort: String) -> Result<Vec<frameforge_core::vitals::ProcessRow>, String> {
    in_background(move || Ok(platform::top_processes(&sort))).await
}

#[tauri::command]
async fn ssd_health() -> Result<Vec<frameforge_core::ssd_health::SsdHealth>, String> {
    in_background(platform::ssd_health_now).await
}

/// The Battery health card on This PC. Only reads.
#[tauri::command]
async fn battery_info() -> Result<frameforge_core::battery::BatteryCard, String> {
    in_background(|| Ok(platform::battery_now())).await
}

/// Recent Windows Application/System crash and WER events, explained in plain
/// words. Strictly read-only.
#[tauri::command]
async fn recent_crashes() -> Result<frameforge_core::crashes::CrashReport, String> {
    in_background(|| Ok(platform::recent_crashes())).await
}

/// The Wake-cause explainer card on This PC. Only reads.
#[tauri::command]
async fn wake_info() -> Result<frameforge_core::wake::WakeCard, String> {
    in_background(|| Ok(platform::wake_now())).await
}

/// Windows Storage Sense state, schedule, and cleanup thresholds on This PC.
/// Strictly read-only.
#[tauri::command]
async fn storage_sense_info() -> Result<frameforge_core::storage_sense::StorageSenseCard, String> {
    in_background(|| Ok(platform::storage_sense_now())).await
}

/// The per-game health line on Game Profiles: Game Mode, Efficiency Mode
/// on the running game, and compatibility flags, for each saved game.
/// Strictly read-only.
#[tauri::command]
async fn game_health_check(exes: Vec<String>) -> Result<Vec<frameforge_core::game_health::GameHealth>, String> {
    in_background(move || Ok(platform::game_health_check(&exes))).await
}

#[tauri::command]
async fn old_installers() -> Result<Vec<frameforge_core::installers::OldInstaller>, String> {
    in_background(platform::old_installers).await
}

/// Moves the ticked old installers to the Recycle Bin (never a permanent
/// delete). Only names from the last list are moved.
#[tauri::command]
async fn recycle_installers(names: Vec<String>) -> Result<frameforge_core::installers::SweepReport, String> {
    let _changing = CHANGING.enter();
    let names = frameforge_core::parse::capped(names, frameforge_core::installers::MAX_LISTED, 255);
    in_background(move || platform::recycle_installers(&names)).await
}

#[tauri::command]
async fn open_installer(name: Option<String>) -> Result<(), String> {
    in_background(move || platform::open_installer(name.as_deref())).await
}

/// The USB port finder. On a background thread: it asks every hub in turn.
#[tauri::command]
async fn usb_ports() -> Result<frameforge_core::usb::UsbReport, String> {
    in_background(platform::usb_ports).await
}

/// Game profiles: which of these game programs are running now.
/// On a background thread like the others, so the window never waits on it.
#[tauri::command]
async fn running_games(exes: Vec<String>) -> Result<Vec<String>, String> {
    let exes = frameforge_core::parse::capped(exes, 64, 260);
    in_background(move || Ok(platform::running_games(&exes))).await
}

/// "Use the graphics card" for a game profile's game, while it runs.
#[tauri::command]
async fn use_graphics_card(exe: String) -> Result<frameforge_core::model::GpuChoice, String> {
    let _changing = CHANGING.enter();
    in_background(move || platform::use_graphics_card(&exe)).await
}

/// Fullscreen optimizations off and/or the high DPI override for a game
/// profile's game, while it runs.
#[tauri::command]
async fn set_compat_flags(exe: String, fullscreen_off: bool, dpi: bool) -> Result<frameforge_core::model::CompatChoice, String> {
    let _changing = CHANGING.enter();
    in_background(move || platform::set_compat_flags(&exe, fullscreen_off, dpi)).await
}

/// The games TweakHawk added compatibility flags to. Only reads.
#[tauri::command]
async fn compat_choices() -> Result<Vec<frameforge_core::model::CompatChoice>, String> {
    in_background(platform::compat_choices).await
}

/// Takes TweakHawk's compatibility flags off one game.
#[tauri::command]
async fn remove_compat_choice(path: String) -> Result<(), String> {
    let _changing = CHANGING.enter();
    in_background(move || platform::remove_compat_choice(&path)).await
}

/// Is PresentMon in the tools folder, and where is that folder?
#[tauri::command]
fn presentmon_status() -> Result<platform::PresentMonStatus, String> {
    platform::presentmon_status()
}

#[tauri::command]
fn open_tools_folder() -> Result<(), String> {
    platform::open_tools_folder()
}

/// Opens one Windows Settings page by its name, like "installedApps". Only
/// names on frameforge_core::settings_link's list open anything.
#[tauri::command]
fn open_settings_page(page: String) -> Result<(), String> {
    platform::open_settings_page(&page)
}

/// The real fps test: records `seconds` of `game` (like "cs2.exe") with PresentMon.
#[tauri::command]
async fn fps_test(game: String, seconds: u32) -> Result<TestRun, String> {
    let _one = FPS_TEST.try_take().ok_or("An fps test is already running. Wait for it to finish, then try again.")?;
    let _changing = CHANGING.enter();
    in_background(move || platform::fps_test(&game, seconds)).await
}

/// The games TweakHawk set to run on the graphics card. Only reads.
#[tauri::command]
async fn gpu_choices() -> Result<Vec<String>, String> {
    in_background(platform::gpu_choices).await
}

/// Puts one game's graphics choice back to Windows' own.
#[tauri::command]
async fn remove_gpu_choice(path: String) -> Result<(), String> {
    let _changing = CHANGING.enter();
    in_background(move || platform::remove_gpu_choice(&path)).await
}

/// True when the last run ended without closing while Game mode was on.
#[tauri::command]
fn startup_check() -> bool {
    platform::startup_check()
}

/// "Start with Windows" as Windows has it now. Only reads.
#[tauri::command]
async fn start_with_windows_status() -> Result<StartupStatus, String> {
    in_background(platform::startup_status).await
}

/// Turns "Start with Windows" on (old value saved first) or off, and reads it back.
#[tauri::command]
async fn set_start_with_windows(on: bool) -> Result<StartupStatus, String> {
    let _changing = CHANGING.enter();
    in_background(move || platform::set_startup(on)).await
}

/// The Settings switch "Keep running in the tray when closed".
#[tauri::command]
fn set_close_to_tray(on: bool) {
    CLOSE_TO_TRAY.store(on, Ordering::SeqCst);
}

/// The Settings switch "Game strip": a small see-through bar with CPU, GPU
/// and RAM use in a corner of the main screen. It's a plain window kept on
/// top, that clicks pass through, so it shows over games in windowed or
/// borderless fullscreen only. It never hooks into a game, loads no driver
/// and downloads nothing: its page asks `live_stats`, like Home does.
///
/// `async` on purpose: making a window inside a plain command can freeze
/// the app on Windows.
///
/// One call at a time (`STRIP_LOCK`): a quick on-then-off must not find no
/// window yet, skip the close, and then have the "on" call show it anyway.
///
/// While a game with strict anti-cheat runs (the list is
/// `frameforge_core::strip::PROTECTED`), the strip stays hidden; see
/// `start_strip_guard`.
#[tauri::command]
async fn set_game_strip(app: AppHandle, on: bool, corner: String) -> Result<(), String> {
    use frameforge_core::strip;
    let corner = strip::parse_corner(&corner).ok_or("Unknown corner")?;
    let _one_at_a_time = STRIP_LOCK.lock().await;
    if !on {
        if let Some(w) = app.get_webview_window(STRIP) {
            w.destroy().map_err(|e| e.to_string())?;
        }
        // Only now: if the close failed, the guard keeps watching the strip
        // that is still up.
        STRIP_WANTED.store(false, Ordering::SeqCst);
        return Ok(());
    }
    let w = match app.get_webview_window(STRIP) {
        Some(w) => w,
        None => tauri::WebviewWindowBuilder::new(&app, STRIP, tauri::WebviewUrl::App("strip.html".into()))
            .title("TweakHawk game strip")
            .inner_size(strip::WIDTH, strip::HEIGHT)
            .decorations(false)
            .transparent(true)
            .shadow(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .resizable(false)
            .maximizable(false)
            .minimizable(false)
            .focused(false)
            .focusable(false)
            .visible(false)
            .build()
            .map_err(|e| e.to_string())?,
    };
    // Clicks go to the game under it, never to the strip.
    w.set_ignore_cursor_events(true).map_err(|e| e.to_string())?;
    if let Some(m) = app.primary_monitor().map_err(|e| e.to_string())? {
        let r = m.work_area();
        let area = strip::Area {
            x: r.position.x,
            y: r.position.y,
            width: r.size.width,
            height: r.size.height,
        };
        let (x, y) = strip::place(corner, area, m.scale_factor());
        w.set_position(tauri::PhysicalPosition::new(x, y)).map_err(|e| e.to_string())?;
    }
    // Look now, not at the guard's next tick, so the strip never flashes
    // over a protected game that is already running.
    // Couldn't look: stay hidden until the guard gets a real answer.
    let blocked = in_background(|| Ok(strip::blocked(platform::running_programs().as_deref(), true))).await?;
    show_strip(&w, !blocked)?;
    // Stored only once the window really is shown or hidden.
    STRIP_BLOCKED.store(blocked, Ordering::SeqCst);
    STRIP_WANTED.store(true, Ordering::SeqCst);
    start_strip_guard(app);
    Ok(())
}

/// Shows or hides the strip without taking focus from the game. On Windows
/// there is no fallback to Tauri's `show`/`hide`: `show` takes focus, and
/// `hide` is skipped when Tauri thinks the strip is already hidden, so it
/// would say it worked when it didn't. A failure is an error the caller
/// tries again.
fn show_strip(w: &tauri::WebviewWindow, show: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        let hwnd = w.hwnd().map_err(|e| e.to_string())?;
        if platform::show_without_focus(hwnd.0, show) {
            Ok(())
        } else {
            Err("Windows didn't show or hide the game strip".into())
        }
    }
    #[cfg(not(windows))]
    {
        if show { w.show() } else { w.hide() }.map_err(|e| e.to_string())
    }
}

/// Hides the game strip while a game with strict anti-cheat runs, and shows
/// it again when that game closes. One background thread for the app's
/// life. It looks at the process list every `GUARD_EVERY_MS` only while the
/// strip is on, and only hides or shows the strip window: it never touches
/// the game, and `show_strip` never takes focus from the game.
fn start_strip_guard(app: AppHandle) {
    use frameforge_core::strip;
    if STRIP_GUARD_STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    let started = std::thread::Builder::new().name("strip-guard".into()).spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_millis(strip::GUARD_EVERY_MS));
        if !STRIP_WANTED.load(Ordering::SeqCst) {
            continue;
        }
        // Not in the middle of an on, off or corner change. Taken before the
        // look at the process list, so an older look can't land after a
        // newer one from `set_game_strip`.
        let _one_at_a_time = tauri::async_runtime::block_on(STRIP_LOCK.lock());
        if !STRIP_WANTED.load(Ordering::SeqCst) {
            continue;
        }
        // Couldn't look: keep the last answer. A failed hide or show leaves
        // the state as it was, so the next look tries again.
        let Some(w) = app.get_webview_window(STRIP) else {
            continue;
        };
        let last = STRIP_BLOCKED.load(Ordering::SeqCst);
        let running = platform::running_programs();
        let now = strip::guard_step(last, running.as_deref(), |hide| show_strip(&w, !hide).is_ok());
        STRIP_BLOCKED.store(now, Ordering::SeqCst);
    });
    if started.is_err() {
        STRIP_GUARD_STARTED.store(false, Ordering::SeqCst);
    }
}

/// The game strip window's label. Every other window is the main one.
const STRIP: &str = "strip";
/// Held for the whole of `set_game_strip`, so calls run in the order sent,
/// and for each look of `start_strip_guard`.
static STRIP_LOCK: tauri::async_runtime::Mutex<()> = tauri::async_runtime::Mutex::const_new(());
/// The Settings switch is on.
static STRIP_WANTED: AtomicBool = AtomicBool::new(false);
/// A protected game was running at the last look.
static STRIP_BLOCKED: AtomicBool = AtomicBool::new(false);
/// `start_strip_guard`'s thread is running.
static STRIP_GUARD_STARTED: AtomicBool = AtomicBool::new(false);

/// True when Windows started TweakHawk hidden in the tray, so the screens
/// wait to run the startup scan until the window is opened.
#[tauri::command]
fn started_in_tray() -> bool {
    STARTED_IN_TRAY.load(Ordering::SeqCst)
}

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

/// The tray icon: Open TweakHawk, Revert all now and Quit. Revert all now
/// opens the window and asks the screens to run the same Undo all as
/// Settings, so there's one way to put things back.
fn build_tray(app: &tauri::App) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open TweakHawk", true, None::<&str>)?;
    let revert = MenuItem::with_id(app, "revert", "Revert all now", true, None::<&str>)?;
    let line = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "Quit TweakHawk", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &revert, &line, &quit])?;
    let mut tray = TrayIconBuilder::with_id("frameforge")
        .tooltip("TweakHawk")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => show_main(app),
            "revert" => {
                show_main(app);
                let _ = app.emit("tray-revert-all", ());
            }
            "quit" => {
                if CHANGING.busy() {
                    // Stopping now would end a change or test halfway.
                    show_main(app);
                    let _ = app.emit("quit-while-busy", ());
                } else {
                    app.exit(0);
                }
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| match event {
            TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } => show_main(tray.app_handle()),
            // The tooltip says what TweakHawk itself uses, read only when the
            // pointer rests on the icon, so nothing polls while you play.
            TrayIconEvent::Enter { .. } => {
                let tray = tray.clone();
                tauri::async_runtime::spawn_blocking(move || {
                    let usage = platform::own_usage();
                    let _ = tray.set_tooltip(Some(frameforge_core::footprint::tooltip(usage.as_ref())));
                });
            }
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

fn main() {
    platform::safe_dll_search();
    // Already running (in the tray, say): that window comes forward instead.
    if !platform::claim_single_instance() {
        return;
    }
    let builder = tauri::Builder::default();
    // The updater only runs when the screens call check_for_update or
    // install_update. Windows only, like the installer it runs.
    #[cfg(windows)]
    let builder = builder.plugin(tauri_plugin_updater::Builder::new().build());
    builder
        .setup(|app| {
            let in_tray = frameforge_core::startup::started_in_tray(std::env::args());
            let tray_ok = build_tray(app).is_ok();
            TRAY_OK.store(tray_ok, Ordering::SeqCst);
            // Without a tray icon a hidden window could never be opened again.
            let hidden = in_tray && tray_ok;
            STARTED_IN_TRAY.store(hidden, Ordering::SeqCst);
            // Installers that earlier updates left in the temp folder, off the
            // start-up path so opening the window never waits on the disk.
            let app_name = app.package_info().name.clone();
            std::thread::spawn(move || updates::clean_leftovers(&app_name));
            if !hidden {
                if let Some(w) = app.get_webview_window("main") {
                    w.show()?;
                }
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == STRIP {
                return;
            }
            // The main window is gone for good: take the strip with it, or
            // the app would keep running with no window to quit from.
            if let WindowEvent::Destroyed = event {
                if let Some(strip) = window.app_handle().get_webview_window(STRIP) {
                    let _ = strip.destroy();
                }
            }
            if let WindowEvent::CloseRequested { api, .. } = event {
                if CLOSE_TO_TRAY.load(Ordering::SeqCst) && TRAY_OK.load(Ordering::SeqCst) {
                    api.prevent_close();
                    let _ = window.hide();
                } else if CHANGING.busy() {
                    // Closing would quit in the middle of a change or test.
                    api.prevent_close();
                    let _ = window.emit("quit-while-busy", ());
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            app_mode,
            run_scan,
            apply_fixes,
            make_restore_point,
            undo_all,
            bg_apps_read,
            bg_apps_set,
            bg_apps_undo,
            bg_apps_cost,
            look_read,
            look_set,
            look_undo,
            set_game_mode,
            game_mode_is_on,
            live_stats,
            storage_drives,
            storage_scan,
            storage_status,
            storage_cancel,
            storage_view,
            storage_closer,
            storage_open,
            system_vitals,
            top_processes,
            ssd_health,
            battery_info,
            recent_crashes,
            wake_info,
            storage_sense_info,
            game_health_check,
            old_installers,
            recycle_installers,
            open_installer,
            usb_ports,
            apply_preset,
            undo_preset,
            revert_changes,
            save_known_good,
            forget_known_good,
            own_usage,
            driver_panel,
            driver_set,
            driver_put_back,
            change_history,
            export_recovery,
            running_games,
            use_graphics_card,
            presentmon_status,
            open_tools_folder,
            open_settings_page,
            fps_test,
            gpu_choices,
            remove_gpu_choice,
            set_compat_flags,
            compat_choices,
            remove_compat_choice,
            startup_check,
            start_with_windows_status,
            set_start_with_windows,
            set_close_to_tray,
            set_game_strip,
            started_in_tray,
            check_for_update,
            install_update
        ])
        .build(tauri::generate_context!())
        .expect("TweakHawk failed to start")
        .run(|_app, event| {
            // A normal close removes the running mark (see startup_check).
            if let tauri::RunEvent::Exit = event {
                platform::clean_exit();
            }
        });
}
