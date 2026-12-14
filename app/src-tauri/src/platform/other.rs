//! Stand-in for Mac and Linux, so the app still builds there while you work
//! on the screens. Every command says it only works on Windows, and the
//! screens fall back to sample data.

use frameforge_core::runs::TestRun;
use frameforge_core::model::{ApplyReport, CompatChoice, GameModeReport, GpuChoice, LiveStats, ScanReport, UndoReport};
use serde::Serialize;

pub use frameforge_core::startup::StartupStatus;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PresentMonStatus {
    pub found: Option<String>,
    pub folder: String,
}

pub const SUPPORTED: bool = false;
const ONLY_WINDOWS: &str = "TweakHawk can only check and fix Windows PCs.";

pub fn scan() -> Result<ScanReport, String> {
    Err(ONLY_WINDOWS.into())
}

pub fn save_known_good() -> Result<frameforge_core::drift::KnownGoodInfo, String> {
    Err(ONLY_WINDOWS.into())
}

pub fn forget_known_good() -> Result<(), String> {
    Err(ONLY_WINDOWS.into())
}

pub fn own_usage() -> Option<frameforge_core::footprint::Usage> {
    None
}

pub fn apply(_ids: &[String], _startup: &[String], _tasks: &[String], _recycle: Option<u64>, _shader: Option<u64>) -> Result<ApplyReport, String> {
    Err(ONLY_WINDOWS.into())
}

pub fn restore_point() -> Result<String, String> {
    Err(ONLY_WINDOWS.into())
}

pub fn undo() -> Result<UndoReport, String> {
    Err(ONLY_WINDOWS.into())
}

pub fn game_mode_with(_on: bool, _power_plan: bool, _calm_apps: bool, _stop_wallpaper: bool, _game: Option<&str>) -> Result<GameModeReport, String> {
    Err(ONLY_WINDOWS.into())
}

pub fn game_mode_is_on() -> bool {
    false
}

pub fn bg_apps_read() -> frameforge_core::bgapps::BgAppsReport {
    frameforge_core::bgapps::BgAppsReport::default()
}

pub fn bg_apps_set(_card: &str, _choice: &str) -> Result<frameforge_core::bgapps::BgAppsResult, String> {
    Err(ONLY_WINDOWS.into())
}

pub fn bg_apps_undo(_card: &str) -> Result<frameforge_core::bgapps::BgAppsResult, String> {
    Err(ONLY_WINDOWS.into())
}

pub fn bg_apps_cost() -> Vec<frameforge_core::bgapps::CostRow> {
    Vec::new()
}

pub fn live() -> LiveStats {
    LiveStats::default()
}

pub fn usb_ports() -> Result<frameforge_core::usb::UsbReport, String> {
    Ok(frameforge_core::usb::UsbReport::default())
}

pub fn apply_preset(_id: &str) -> Result<ApplyReport, String> {
    Err(ONLY_WINDOWS.into())
}

pub fn undo_preset() -> Result<UndoReport, String> {
    Err(ONLY_WINDOWS.into())
}

pub fn revert_changes(_fixes: &[String], _preset: bool) -> Result<UndoReport, String> {
    Err(ONLY_WINDOWS.into())
}

pub fn driver_panel(_laptop: bool, _low_end: bool) -> Result<frameforge_core::driver_panel::DriverPanel, String> {
    Err(ONLY_WINDOWS.into())
}

pub fn driver_set(_key: &str, _choice: &str, _laptop: bool, _low_end: bool) -> Result<ApplyReport, String> {
    Err(ONLY_WINDOWS.into())
}

pub fn driver_put_back(_key: &str, _laptop: bool, _low_end: bool) -> Result<ApplyReport, String> {
    Err(ONLY_WINDOWS.into())
}

pub fn change_history() -> Vec<frameforge_core::history::HistoryRow> {
    Vec::new()
}

pub fn export_recovery() -> Result<frameforge_core::recovery::RecoveryReport, String> {
    Err(ONLY_WINDOWS.into())
}

pub fn running_programs() -> Option<Vec<String>> {
    Some(Vec::new())
}

pub fn running_games(_exes: &[String]) -> Vec<String> {
    Vec::new()
}

pub fn use_graphics_card(_exe: &str) -> Result<GpuChoice, String> {
    Err(ONLY_WINDOWS.into())
}

pub fn presentmon_status() -> Result<PresentMonStatus, String> {
    Err(ONLY_WINDOWS.into())
}

pub fn open_tools_folder() -> Result<(), String> {
    Err(ONLY_WINDOWS.into())
}

pub fn open_settings_page(page: &str) -> Result<(), String> {
    frameforge_core::settings_link::settings_uri(page).ok_or(frameforge_core::settings_link::UNKNOWN_PAGE)?;
    Err(ONLY_WINDOWS.into())
}

pub fn fps_test(_game: &str, _seconds: u32) -> Result<TestRun, String> {
    Err(ONLY_WINDOWS.into())
}

pub fn gpu_choices() -> Result<Vec<String>, String> {
    Ok(vec![])
}

pub fn remove_gpu_choice(_path: &str) -> Result<(), String> {
    Err(ONLY_WINDOWS.into())
}

pub fn compat_choices() -> Result<Vec<CompatChoice>, String> {
    Ok(vec![])
}

pub fn remove_compat_choice(_path: &str) -> Result<(), String> {
    Err(ONLY_WINDOWS.into())
}

pub fn set_compat_flags(_exe: &str, _fullscreen_off: bool, _dpi: bool) -> Result<CompatChoice, String> {
    Err(ONLY_WINDOWS.into())
}

pub fn startup_check() -> bool {
    false
}

pub fn clean_exit() {}

pub fn startup_status() -> Result<StartupStatus, String> {
    Err(ONLY_WINDOWS.into())
}

pub fn set_startup(_on: bool) -> Result<StartupStatus, String> {
    Err(ONLY_WINDOWS.into())
}

pub fn safe_dll_search() {}

pub fn claim_single_instance() -> bool {
    true
}

pub fn storage_drives() -> Vec<frameforge_core::vitals::DriveSpace> {
    Vec::new()
}

pub fn storage_scan(_drive: &str) -> Result<frameforge_core::storage_walk::ScanProgress, String> {
    Err(ONLY_WINDOWS.into())
}

pub fn storage_status() -> frameforge_core::storage_walk::ScanProgress {
    frameforge_core::storage_walk::ScanProgress::default()
}

pub fn storage_cancel() {}

pub fn storage_view(_id: usize, _width: f64, _height: f64) -> Result<frameforge_core::treemap::View, String> {
    Err(ONLY_WINDOWS.into())
}

pub fn storage_closer(_id: usize, _width: f64, _height: f64) -> Result<frameforge_core::treemap::View, String> {
    Err(ONLY_WINDOWS.into())
}

pub fn storage_open(_id: usize) -> Result<(), String> {
    Err(ONLY_WINDOWS.into())
}

pub fn system_vitals() -> frameforge_core::vitals::Vitals {
    frameforge_core::vitals::Vitals::default()
}

pub fn top_processes(_sort: &str) -> Vec<frameforge_core::vitals::ProcessRow> {
    Vec::new()
}

pub fn ssd_health_now() -> Result<Vec<frameforge_core::ssd_health::SsdHealth>, String> {
    Err(ONLY_WINDOWS.into())
}

pub fn battery_now() -> frameforge_core::battery::BatteryCard {
    frameforge_core::battery::card(Err(ONLY_WINDOWS.into()), frameforge_core::battery::Timeouts::default())
}

pub fn recent_crashes() -> frameforge_core::crashes::CrashReport {
    frameforge_core::crashes::CrashReport {
        log_error: Some(ONLY_WINDOWS.into()),
        ..frameforge_core::crashes::CrashReport::default()
    }
}

pub fn wake_now() -> frameforge_core::wake::WakeCard {
    frameforge_core::wake::card(Err(ONLY_WINDOWS.into()), Err(ONLY_WINDOWS.into()))
}

pub fn storage_sense_now() -> frameforge_core::storage_sense::StorageSenseCard {
    frameforge_core::storage_sense::interpret(&frameforge_core::storage_sense::StorageSenseRaw {
        read_error: Some(ONLY_WINDOWS.into()),
        ..frameforge_core::storage_sense::StorageSenseRaw::default()
    })
}

pub fn game_health_check(_exes: &[String]) -> Vec<frameforge_core::game_health::GameHealth> {
    vec![]
}

pub fn old_installers() -> Result<Vec<frameforge_core::installers::OldInstaller>, String> {
    Err(ONLY_WINDOWS.into())
}

pub fn recycle_installers(_names: &[String]) -> Result<frameforge_core::installers::SweepReport, String> {
    Err(ONLY_WINDOWS.into())
}

pub fn open_installer(_name: Option<&str>) -> Result<(), String> {
    Err(ONLY_WINDOWS.into())
}

pub fn look_read() -> frameforge_core::look::LookReport {
    frameforge_core::look::LookReport::default()
}

pub fn look_set(_card: &str) -> Result<frameforge_core::look::LookResult, String> {
    Err(ONLY_WINDOWS.into())
}

pub fn look_undo(_card: &str) -> Result<frameforge_core::look::LookResult, String> {
    Err(ONLY_WINDOWS.into())
}
