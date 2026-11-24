//! Everything that talks to Windows. Only built on Windows (see platform/mod.rs).

mod adlx;
mod display;
mod files;
mod fixes;
mod live;
mod nvapi;
mod power;
mod presets;
mod registry;
mod scan;
mod sys;
mod wmi_reads;

use frameforge_core::model::{ApplyReport, GameModeReport, LiveStats, ScanReport, UndoReport};

pub const SUPPORTED: bool = true;

pub fn scan() -> Result<ScanReport, String> {
    Ok(frameforge_core::build_report(&scan::read_all()))
}

pub fn apply(ids: &[String], startup: &[String]) -> Result<ApplyReport, String> {
    fixes::apply(ids, startup)
}

pub fn undo() -> Result<UndoReport, String> {
    fixes::undo_all()
}

pub fn game_mode(on: bool) -> Result<GameModeReport, String> {
    fixes::game_mode(on)
}

pub fn game_mode_is_on() -> bool {
    fixes::game_mode_is_on()
}

pub fn live() -> LiveStats {
    live::read()
}

/// Applies Max FPS, Balanced or Best Quality ("maxfps", "balanced", "quality").
pub fn apply_preset(id: &str) -> Result<ApplyReport, String> {
    presets::apply(id)
}

/// Puts back the GPU settings and refresh rate from before any preset.
pub fn undo_preset() -> Result<UndoReport, String> {
    presets::undo()
}
