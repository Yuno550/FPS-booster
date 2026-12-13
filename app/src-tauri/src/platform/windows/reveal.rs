//! "Open in Explorer" for the Storage Map and the Old installers list.
//! Only opens a window: nothing is moved or deleted.
//!
//! The path comes from TweakHawk's own scan, never from the screen (the
//! screen only sends an id or a file name). It is still checked again
//! right before Explorer opens: a plain path on a fixed local drive, every
//! folder on the way a real folder, not a link or junction.

use std::os::windows::fs::MetadataExt;
use std::os::windows::process::CommandExt;
use std::path::{Component, Path, Prefix};

use super::{games, sys};

/// FILE_ATTRIBUTE_REPARSE_POINT: links, junctions and cloud placeholders.
pub(super) const REPARSE_POINT: u32 = 0x400;

/// Checks `path` the way the module comment says. Ok(true) for a folder,
/// Ok(false) for a file.
pub(super) fn check(path: &Path) -> Result<bool, String> {
    let mut parts = path.components();
    let drive = match parts.next() {
        Some(Component::Prefix(p)) => match p.kind() {
            Prefix::Disk(letter) => format!("{}:", (letter as char).to_ascii_uppercase()),
            _ => return Err("That isn't a folder on this PC's own drives".into()),
        },
        _ => return Err("That isn't a full path".into()),
    };
    if !games::fixed_drive_letters().contains(&drive) {
        return Err(format!("{drive} isn't one of this PC's fixed drives"));
    }
    if !matches!(parts.next(), Some(Component::RootDir)) {
        return Err("That isn't a full path".into());
    }
    let mut at = std::path::PathBuf::from(format!("{drive}\\"));
    let mut is_dir = true;
    for part in parts {
        let Component::Normal(name) = part else {
            return Err("That path has a step TweakHawk doesn't follow".into());
        };
        at.push(name);
        let md = std::fs::symlink_metadata(&at).map_err(|_| "It isn't there any more".to_string())?;
        if md.file_attributes() & REPARSE_POINT != 0 {
            return Err("That's a link to somewhere else, so TweakHawk leaves it alone".into());
        }
        is_dir = md.is_dir();
    }
    Ok(is_dir)
}

/// Opens Explorer at `path`: a folder opens, a file is selected in its
/// folder. Through Windows' own explorer.exe, no shell.
pub(super) fn open(path: &Path) -> Result<(), String> {
    let is_dir = check(path)?;
    let text = path.to_str().ok_or("That name has characters Explorer can't be given")?;
    // A path on Windows can't hold a quote, but never pass one on anyway.
    if text.contains('"') {
        return Err("That name has characters Explorer can't be given".into());
    }
    let arg = if is_dir { format!("\"{text}\"") } else { format!("/select,\"{text}\"") };
    std::process::Command::new(sys::windows_folder().join("explorer.exe"))
        .raw_arg(arg)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Explorer didn't open: {e}"))
}
