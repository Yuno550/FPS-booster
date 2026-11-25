//! Everything that talks to Windows. Only built on Windows (see platform/mod.rs).

mod adlx;
mod apply_now;
mod calm;
mod cpu_heat;
mod devnode;
mod display;
mod dxgi;
mod files;
mod fixes;
mod fps_test;
mod live;
#[cfg(test)]
mod live_test;
mod nvapi;
mod panel;
mod pcie;
mod power;
mod presets;
mod processes;
mod registry;
mod restore;
mod scan;
mod sys;
mod temp_clean;
mod usb;
mod wmi_reads;

use frameforge_core::fps::FpsResult;
use frameforge_core::model::{ApplyReport, GameModeReport, GpuChoice, LiveStats, ScanReport, UndoReport};

pub use fps_test::PresentMonStatus;

pub const SUPPORTED: bool = true;

pub fn scan() -> Result<ScanReport, String> {
    Ok(frameforge_core::build_report(&scan::read_all()))
}

// Every action below that saves one of FrameForge's files holds the files
// lock for the whole action, from the first load to the last save, so
// another copy of the app or the script can't change a file in between.
// The scan and the other reads don't take it.

pub fn apply(ids: &[String], startup: &[String]) -> Result<ApplyReport, String> {
    let _lock = files::lock_backup()?;
    fixes::apply(ids, startup)
}

/// A Windows restore point, made before fixes when the setting is on.
pub fn restore_point() -> Result<String, String> {
    restore::make()
}

pub fn undo() -> Result<UndoReport, String> {
    let _lock = files::lock_backup()?;
    fixes::undo_all()
}

pub fn game_mode(on: bool, power_plan: bool, calm_apps: bool, game: Option<&str>) -> Result<GameModeReport, String> {
    let _lock = files::lock_backup()?;
    fixes::game_mode(on, power_plan, calm_apps, game)
}

pub fn game_mode_is_on() -> bool {
    fixes::game_mode_is_on()
}

pub fn live() -> LiveStats {
    live::read()
}

/// The USB port finder: where each mouse and keyboard is plugged in. Only reads.
pub fn usb_ports() -> Result<frameforge_core::usb::UsbReport, String> {
    usb::read()
}

/// Applies Max FPS, Balanced or Best Quality ("maxfps", "balanced", "quality").
pub fn apply_preset(id: &str) -> Result<ApplyReport, String> {
    let _lock = files::lock_backup()?;
    presets::apply(id)
}

/// Puts back the GPU settings and refresh rate from before any preset.
pub fn undo_preset() -> Result<UndoReport, String> {
    let _lock = files::lock_backup()?;
    presets::undo_preset()
}

/// The driver panel: each NVIDIA or AMD setting and its value now. Only reads.
pub fn driver_panel(laptop: bool, low_end: bool) -> Result<frameforge_core::driver_panel::DriverPanel, String> {
    panel::read(laptop, low_end)
}

/// Changes one driver panel setting, after saving the old value.
pub fn driver_set(key: &str, choice: &str, laptop: bool, low_end: bool) -> Result<ApplyReport, String> {
    let _lock = files::lock_backup()?;
    panel::set(key, choice, laptop, low_end)
}

/// Puts one driver panel setting back to how it was before FrameForge.
pub fn driver_put_back(key: &str, laptop: bool, low_end: bool) -> Result<ApplyReport, String> {
    let _lock = files::lock_backup()?;
    panel::put_back(key, laptop, low_end)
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

/// Records `seconds` of the game with PresentMon and works out the fps.
pub fn fps_test(game: &str, seconds: u32) -> Result<FpsResult, String> {
    fps_test::run(game, seconds)
}
