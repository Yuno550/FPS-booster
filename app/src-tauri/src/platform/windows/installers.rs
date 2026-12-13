//! The Old installers list on the Clean up card: `.exe`, `.msi` and `.iso`
//! files at the top of your Downloads folder, older than 14 days. Listing
//! only reads. A file you tick goes to the Recycle Bin through Windows'
//! own shell call, with undo on, one file at a time, after it is checked
//! again (core/src/installers.rs `still_same`). Nothing is ever deleted
//! for good: if Windows can't recycle a file it asks you first in its own
//! box, and No leaves the file where it is.

use std::os::windows::fs::MetadataExt;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::UNIX_EPOCH;

use frameforge_core::installers::{self, FileFacts, OldInstaller, SweepReport};

use super::{files, reveal, sys};

/// FOLDERID_Downloads, {374DE290-123F-4565-9164-39C4925E467B}.
const FOLDERID_DOWNLOADS: sys::Guid = sys::Guid {
    data1: 0x374D_E290,
    data2: 0x123F,
    data3: 0x4565,
    data4: [0x91, 0x64, 0x39, 0xC4, 0x92, 0x5E, 0x46, 0x7B],
};

/// SHFILEOPSTRUCTW. shellapi.h packs it to 1 only on 32-bit Windows, so
/// on 64-bit it's the plain C layout: 56 bytes.
#[repr(C)]
struct FileOp {
    hwnd: *mut core::ffi::c_void,
    func: u32,
    from: *const u16,
    to: *const u16,
    flags: u16,
    aborted: i32,
    name_mappings: *mut core::ffi::c_void,
    title: *const u16,
}

const FO_DELETE: u32 = 0x3;
/// Recycle Bin, not a permanent delete.
const FOF_ALLOWUNDO: u16 = 0x40;
/// No "are you sure" box for a move to the Recycle Bin: you already said
/// yes in TweakHawk, to these files.
const FOF_NOCONFIRMATION: u16 = 0x10;
const FOF_SILENT: u16 = 0x4;
const FOF_NOERRORUI: u16 = 0x400;
/// If a file can't go to the Recycle Bin (too big for it, say), Windows
/// asks before deleting it for good, even with FOF_NOCONFIRMATION.
const FOF_WANTNUKEWARNING: u16 = 0x4000;

const COINIT_APARTMENTTHREADED: u32 = 0x2;

#[link(name = "shell32")]
extern "system" {
    fn SHFileOperationW(op: *mut FileOp) -> i32;
}

#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(reserved: *mut core::ffi::c_void, flags: u32) -> i32;
    fn CoUninitialize();
}

/// What the last list showed, so only those files can be moved.
static LAST: Mutex<Vec<OldInstaller>> = Mutex::new(Vec::new());

/// Your Downloads folder, checked like Open in Explorer's paths: a real
/// folder on a fixed local drive, not a link.
fn downloads() -> Result<PathBuf, String> {
    let folder = sys::known_folder(&FOLDERID_DOWNLOADS).ok_or("Windows didn't say where your Downloads folder is")?;
    match reveal::check(&folder) {
        Ok(true) => Ok(folder),
        Ok(false) => Err("Your Downloads folder isn't a folder".into()),
        Err(e) => Err(format!("Your Downloads folder was left alone: {e}")),
    }
}

fn facts(name: String, md: &std::fs::Metadata) -> FileFacts {
    let modified_secs = md.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
    FileFacts { name, bytes: md.len(), modified_secs, attributes: md.file_attributes() }
}

/// The old installers in Downloads, biggest first. Only reads.
pub fn list() -> Result<Vec<OldInstaller>, String> {
    let folder = downloads()?;
    let entries = std::fs::read_dir(&folder).map_err(|e| format!("Your Downloads folder couldn't be read: {e}"))?;
    let found: Vec<FileFacts> = entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_str()?.to_string();
            // DirEntry::metadata doesn't follow links on Windows.
            let md = e.metadata().ok()?;
            Some(facts(name, &md))
        })
        .collect();
    let picked = installers::pick(&found, files::now());
    *LAST.lock().unwrap_or_else(|e| e.into_inner()) = picked.clone();
    Ok(picked)
}

/// Moves one file to the Recycle Bin. Ok once it's gone from Downloads.
fn recycle_one(path: &std::path::Path) -> Result<(), String> {
    let text = path.to_str().ok_or("odd characters in the name")?;
    // The list of names ends with two zeros.
    let mut from: Vec<u16> = text.encode_utf16().collect();
    from.extend([0, 0]);
    let mut op = FileOp {
        hwnd: std::ptr::null_mut(),
        func: FO_DELETE,
        from: from.as_ptr(),
        to: std::ptr::null(),
        flags: FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI | FOF_WANTNUKEWARNING,
        aborted: 0,
        name_mappings: std::ptr::null_mut(),
        title: std::ptr::null(),
    };
    // Safety: `op` is filled as the docs ask, and `from` outlives the call.
    let code = unsafe { SHFileOperationW(&mut op) };
    if code != 0 || op.aborted != 0 {
        return Err("Windows didn't move it".into());
    }
    if std::fs::symlink_metadata(path).is_ok() {
        return Err("it's still there (an app may be using it)".into());
    }
    Ok(())
}

/// Moves the ticked files (by name, from the last list) to the Recycle Bin.
pub fn recycle(names: &[String]) -> SweepReport {
    let mut report = SweepReport::default();
    let folder = match downloads() {
        Ok(f) => f,
        Err(e) => {
            report.skipped.push(e);
            return report;
        }
    };
    let listed = LAST.lock().unwrap_or_else(|e| e.into_inner()).clone();
    // Shell calls want COM in single-threaded mode on this thread.
    // Safety: plain flags; undone below only if this call started it.
    let hr = unsafe { CoInitializeEx(std::ptr::null_mut(), COINIT_APARTMENTTHREADED) };
    let started_com = hr >= 0;
    let now = files::now();
    for name in names {
        let Some(seen) = listed.iter().find(|i| i.name == *name) else {
            report.skipped.push(format!("{name} wasn't on the list, so it was left alone"));
            continue;
        };
        let path = folder.join(&seen.name);
        let fresh = std::fs::symlink_metadata(&path).ok().map(|md| facts(seen.name.clone(), &md));
        if let Err(why) = installers::still_same(seen, fresh.as_ref(), now) {
            report.skipped.push(why);
            continue;
        }
        match recycle_one(&path) {
            Ok(()) => {
                report.moved.push(seen.name.clone());
                report.moved_bytes = report.moved_bytes.saturating_add(seen.bytes);
            }
            Err(why) => report.skipped.push(format!("{}: {why}", seen.name)),
        }
    }
    if started_com {
        // Safety: pairs the successful CoInitializeEx above.
        unsafe { CoUninitialize() };
    }
    // The list no longer matches Downloads; the screen asks for a new one.
    LAST.lock().unwrap_or_else(|e| e.into_inner()).retain(|i| !report.moved.contains(&i.name));
    report
}

/// Opens Explorer with one listed file selected, or Downloads itself.
pub fn open(name: Option<&str>) -> Result<(), String> {
    let folder = downloads()?;
    match name {
        None => reveal::open(&folder),
        Some(n) => {
            let listed = LAST.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|i| i.name == n);
            if !listed || !installers::plain_name(n) {
                return Err("That file isn't on the list".into());
            }
            reveal::open(&folder.join(n))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_op_matches_windows() {
        assert_eq!(std::mem::size_of::<FileOp>(), 56);
        assert_eq!(std::mem::offset_of!(FileOp, from), 16);
        assert_eq!(std::mem::offset_of!(FileOp, flags), 32);
        assert_eq!(std::mem::offset_of!(FileOp, aborted), 36);
        assert_eq!(std::mem::offset_of!(FileOp, name_mappings), 40);
    }
}
