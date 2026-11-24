//! The two small files FrameForge keeps, both in %LOCALAPPDATA%\FpsBooster:
//! - backup.json   : every original value, for Undo. Same file the script uses.
//! - gamemode.json : which power plan to go back to when Game mode turns off.

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use frameforge_core::backup::Backup;
use frameforge_core::model::PowerPlan;
use frameforge_core::parse;

fn folder() -> Result<PathBuf, String> {
    let local = std::env::var("LOCALAPPDATA").map_err(|_| "Windows didn't say where your app data folder is.".to_string())?;
    Ok(PathBuf::from(local).join("FpsBooster"))
}

pub fn backup_path() -> Result<PathBuf, String> {
    Ok(folder()?.join("backup.json"))
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Loads the backup. No file yet = an empty backup.
/// A damaged file is an error, so we never write over someone's originals.
pub fn load_backup() -> Result<Backup, String> {
    let path = backup_path()?;
    if !path.exists() {
        return Ok(Backup::new(&std::env::var("COMPUTERNAME").unwrap_or_default()));
    }
    let text = fs::read_to_string(&path).map_err(|e| format!("Could not open the backup file: {e}"))?;
    // PowerShell's Set-Content -Encoding UTF8 adds an invisible "BOM" mark at the start.
    let text = text.trim_start_matches('\u{feff}');
    serde_json::from_str(text).map_err(|_| {
        format!(
            "The backup file at {} can't be read, so nothing was changed. Move or rename it to start fresh.",
            path.display()
        )
    })
}

/// Saves the backup. Writes a new file next to it first, then swaps it in,
/// so a crash halfway can't leave a half-written backup.
pub fn save_backup(backup: &mut Backup) -> Result<(), String> {
    let path = backup_path()?;
    fs::create_dir_all(path.parent().expect("has a folder")).map_err(|e| format!("Could not make the backup folder: {e}"))?;
    backup.tool = "FpsBooster".into();
    backup.saved = parse::iso_utc(now_secs());
    let json = serde_json::to_string_pretty(backup).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, json).map_err(|e| format!("Could not save the backup: {e}"))?;
    fs::rename(&tmp, &path).map_err(|e| format!("Could not save the backup: {e}"))
}

/// After a full Undo, keep the old file with a time stamp instead of deleting it.
pub fn retire_backup() -> Result<(), String> {
    let path = backup_path()?;
    let done = path.with_file_name(format!("backup.json.restored-{}", parse::file_stamp(now_secs())));
    fs::rename(&path, done).map_err(|e| format!("Everything was restored, but the backup file couldn't be renamed: {e}"))
}

fn game_mode_path() -> Result<PathBuf, String> {
    Ok(folder()?.join("gamemode.json"))
}

/// Remembers the plan to go back to. If Game mode is already on, the first
/// saved plan is kept.
pub fn save_game_mode_plan(plan: &PowerPlan) -> Result<(), String> {
    let path = game_mode_path()?;
    if path.exists() {
        return Ok(());
    }
    fs::create_dir_all(path.parent().expect("has a folder")).map_err(|e| e.to_string())?;
    fs::write(&path, serde_json::to_string(plan).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

/// The saved plan, and removes the file. None if Game mode never switched plans.
pub fn take_game_mode_plan() -> Result<Option<PowerPlan>, String> {
    let path = game_mode_path()?;
    if !path.exists() {
        return Ok(None);
    }
    let text = fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let plan: PowerPlan =
        serde_json::from_str(&text).map_err(|_| format!("The Game mode file at {} can't be read. Delete it to reset.", path.display()))?;
    // Only remove the file after we've read it, so a failed read can be retried.
    fs::remove_file(&path).map_err(|e| e.to_string())?;
    Ok(Some(plan))
}

pub fn game_mode_saved() -> bool {
    game_mode_path().map(|p| p.exists()).unwrap_or(false)
}
