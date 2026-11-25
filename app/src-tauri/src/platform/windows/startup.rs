//! "Start with Windows": adds FrameForge to the current user's Run list, or
//! takes it off. The line's text and what counts as ours are in
//! `frameforge_core::startup`.
//!
//! Turning it on goes through the same backup as every fix: the old value
//! (usually none) is saved to backup.json first, under the files lock, then
//! the line is written and read back. So Undo all, and `fps-booster.ps1
//! -Undo`, take it off again too.

use frameforge_core::backup::{registry_id, UndoStep};
use frameforge_core::startup::{self, StartupStatus, APPROVED_KEY, RUN_KEY, RUN_NAME};

use super::{files, registry as reg};

fn this_exe() -> Result<String, String> {
    std::env::current_exe()
        .map(|p| p.display().to_string())
        .map_err(|e| format!("FrameForge couldn't find its own program file: {e}"))
}

/// What the Run list says now. Only reads.
pub fn status() -> Result<StartupStatus, String> {
    let exe = this_exe()?;
    let command = reg::read_text(RUN_KEY, RUN_NAME);
    let approved = reg::read_bytes(APPROVED_KEY, RUN_NAME);
    Ok(startup::status(command.as_deref(), approved.as_deref(), &exe))
}

/// Turns "Start with Windows" on or off, then reads it back.
pub fn set(on: bool) -> Result<StartupStatus, String> {
    let _lock = files::lock_backup()?;
    let exe = this_exe()?;
    if on {
        let mut backup = files::load_backup()?;
        reg::set_with_backup(&mut backup, RUN_KEY, RUN_NAME, frameforge_core::backup::RegData::Str(startup::run_command(&exe)))?;
    } else {
        turn_off(&exe)?;
    }
    let now = status()?;
    if now.on != on {
        return Err(if on {
            "Windows didn't keep FrameForge in its startup list.".into()
        } else {
            "Windows still has FrameForge in its startup list.".into()
        });
    }
    Ok(now)
}

/// Puts back what was there before FrameForge (from the backup), or, with
/// nothing saved, removes the line if it starts this copy. Never touches a
/// line that starts another program.
fn turn_off(exe: &str) -> Result<(), String> {
    let mut backup = files::load_backup()?;
    let id = registry_id(RUN_KEY, RUN_NAME);
    match backup.undo_steps().into_iter().find(|s| s.id() == id) {
        Some(UndoStep::SetRegistry { path, name, data, .. }) => reg::restore(&path, &name, &data)?,
        Some(UndoStep::DeleteRegistry { path, name, .. }) => reg::delete(&path, &name)?,
        Some(UndoStep::Broken { reason, .. }) => return Err(reason),
        Some(_) => return Err("The saved startup value can't be read, so it was left alone.".into()),
        None => {
            if reg::read_text(RUN_KEY, RUN_NAME).is_some_and(|c| startup::is_ours(&c, exe)) {
                reg::delete(RUN_KEY, RUN_NAME)?;
            }
            return Ok(());
        }
    }
    backup.remove(&id);
    if backup.entries.is_empty() {
        files::retire_backup()
    } else {
        files::save_backup(&mut backup)
    }
}
