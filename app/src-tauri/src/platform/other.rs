//! Stand-in for Mac and Linux, so the app still builds there while you work
//! on the screens. Every command says it only works on Windows, and the
//! screens fall back to sample data.

use frameforge_core::model::{ApplyReport, GameModeReport, LiveStats, ScanReport, UndoReport};

pub const SUPPORTED: bool = false;
const ONLY_WINDOWS: &str = "FrameForge can only check and fix Windows PCs.";

pub fn scan() -> Result<ScanReport, String> {
    Err(ONLY_WINDOWS.into())
}

pub fn apply(_ids: &[String], _startup: &[String]) -> Result<ApplyReport, String> {
    Err(ONLY_WINDOWS.into())
}

pub fn undo() -> Result<UndoReport, String> {
    Err(ONLY_WINDOWS.into())
}

pub fn game_mode(_on: bool) -> Result<GameModeReport, String> {
    Err(ONLY_WINDOWS.into())
}

pub fn game_mode_is_on() -> bool {
    false
}

pub fn live() -> LiveStats {
    LiveStats::default()
}

pub fn apply_preset(_id: &str) -> Result<ApplyReport, String> {
    Err(ONLY_WINDOWS.into())
}

pub fn undo_preset() -> Result<UndoReport, String> {
    Err(ONLY_WINDOWS.into())
}
