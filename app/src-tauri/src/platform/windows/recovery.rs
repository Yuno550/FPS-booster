//! Settings > Safety > Export recovery kit: writes the kit to
//! `Documents\TweakHawk recovery` and opens it in File Explorer. Changes
//! nothing in Windows. See frameforge_core::recovery for what goes in it
//! and why no code is ever made from your settings.

use std::fs;
use std::process::Command;

use frameforge_core::parse;
use frameforge_core::recovery::{self, RecoveryReport};

use super::{files, sys};

/// The script, exactly as this copy of TweakHawk was built with it.
const SCRIPT: &str = include_str!("../../../../../fps-booster.ps1");

pub fn export() -> Result<RecoveryReport, String> {
    let docs = sys::known_folder(&sys::FOLDERID_DOCUMENTS).ok_or("Windows didn't say where your Documents folder is.")?;
    let dir = docs.join(recovery::FOLDER);
    let refused = || format!("Documents\\{} is a link to somewhere else, so nothing was written. Delete the link and try again.", recovery::FOLDER);
    // Never follow a link or junction someone put in place of the folder or
    // a file. OneDrive's own folders are fine (see files::is_redirect).
    if files::is_redirect(&docs) || files::is_redirect(&dir) {
        return Err(refused());
    }
    fs::create_dir_all(&dir).map_err(|e| format!("Couldn't make the recovery folder: {e}"))?;
    // The same check as the cleanup's safe folders: where the kit folder
    // really is on disk must be inside where Documents really is, so a link
    // anywhere on the way can't send the kit somewhere else.
    let real = |p: &std::path::Path| fs::canonicalize(p).map(|r| r.to_string_lossy().into_owned());
    match (real(&docs), real(&dir)) {
        (Ok(d), Ok(k)) if recovery::kit_folder_ok(&d, &k) => {}
        _ => return Err(refused()),
    }

    // The backup is read under the same lock as every change.
    let (copy, skipped, gpu_saved) = {
        let _lock = files::lock_backup()?;
        let live = files::backup_path()?.exists();
        let (copy, skipped) = if live { recovery::checked_backup(&files::load_backup()?) } else { (frameforge_core::backup::Backup::new(""), 0) };
        (live.then_some(copy), skipped, !files::gpu_backup_or_empty().is_empty())
    };

    let write = |name: &str, text: &str| -> Result<(), String> {
        let path = dir.join(name);
        if files::is_redirect(&path) {
            return Err(format!("{name} in the recovery folder is a link, so nothing was written. Delete it and try again."));
        }
        files::write_safely(&path, text).map_err(|e| format!("Couldn't write {name}: {e}"))
    };

    let kept = copy.as_ref().map_or(0, |c| c.entries.len());
    match &copy {
        Some(c) => write("backup.json", &serde_json::to_string_pretty(c).map_err(|e| e.to_string())?)?,
        None => {
            // No backup now: an older copy here would put back settings from
            // before, over ones you've chosen since. It's kept, renamed.
            let old = dir.join("backup.json");
            if old.exists() && !files::is_redirect(&old) {
                let aside = dir.join(format!("backup.json.old-{}", parse::file_stamp(files::now())));
                fs::rename(&old, aside).map_err(|e| format!("Couldn't set the old backup copy aside: {e}"))?;
            }
        }
    }
    write("fps-booster.ps1", SCRIPT)?;
    write("Undo-TweakHawk.cmd", recovery::UNDO_CMD)?;
    let date = parse::iso_utc(files::now()).replace('T', " ");
    write("READ ME.txt", &recovery::readme(&date, kept, skipped, gpu_saved))?;

    // Best effort: the kit is made either way.
    let _ = Command::new(sys::windows_folder().join("explorer.exe")).arg(&dir).spawn().map(|_| ());

    Ok(RecoveryReport {
        folder: format!("Documents\\{}", recovery::FOLDER),
        kept,
        skipped,
        gpu_saved,
    })
}
