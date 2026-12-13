//! Game drives: finds where Steam, Epic and the Xbox app keep games, then
//! measures each of those drives (HDD or SSD, free room). Only reads: the
//! launchers' own list files and Windows' drive details. See
//! core/src/library.rs for what the numbers mean.

use std::io::Read;
use std::path::{Path, PathBuf};

use frameforge_core::library::{self, Library, LibraryDrive, MAX_LIST_BYTES};
use wmi::WMIConnection;

use super::{registry as reg, sys, wmi_reads};

/// At most this many Epic manifests are read.
const MAX_EPIC_FILES: usize = 500;
/// GetDriveTypeW: a fixed drive (not a USB stick, card reader or network).
const DRIVE_FIXED: u32 = 3;

/// FOLDERID_ProgramData, {62AB5D82-FDC1-4DC3-A9DD-070D1D495D97}.
const FOLDERID_PROGRAM_DATA: sys::Guid = sys::Guid {
    data1: 0x62AB_5D82,
    data2: 0xFDC1,
    data3: 0x4DC3,
    data4: [0xA9, 0xDD, 0x07, 0x0D, 0x1D, 0x49, 0x5D, 0x97],
};

#[link(name = "kernel32")]
extern "system" {
    fn GetLogicalDrives() -> u32;
    fn GetDriveTypeW(root: *const u16) -> u32;
}

/// A small text file, or None when it's missing, too big or not text.
fn read_capped(path: &Path) -> Option<String> {
    let file = std::fs::File::open(path).ok()?;
    if file.metadata().ok()?.len() > MAX_LIST_BYTES as u64 {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(MAX_LIST_BYTES as u64 + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() > MAX_LIST_BYTES {
        return None;
    }
    // Epic's files may start with a byte order mark.
    let text = String::from_utf8(bytes).ok()?;
    Some(text.trim_start_matches('\u{feff}').to_string())
}

/// Steam's libraries, from the folder Steam itself saved in the registry.
fn steam() -> Vec<Library> {
    let Some(root) = reg::read_text(r"HKCU:\Software\Valve\Steam", "SteamPath") else {
        return Vec::new();
    };
    let root = root.trim().replace('/', "\\");
    if library::drive_of(&root).is_none() || root.chars().count() > library::MAX_PATH_CHARS {
        return Vec::new();
    }
    let list = PathBuf::from(root).join("steamapps").join("libraryfolders.vdf");
    read_capped(&list).map(|t| library::steam_libraries(&t)).unwrap_or_default()
}

/// Steam's library folders, like "D:\SteamLibrary".
pub(super) fn steam_library_paths() -> Vec<String> {
    steam().into_iter().map(|l| l.path).collect()
}

/// Epic's games: one manifest per installed game.
fn epic() -> Vec<Library> {
    let Some(data) = sys::known_folder(&FOLDERID_PROGRAM_DATA) else {
        return Vec::new();
    };
    let folder = data.join("Epic").join("EpicGamesLauncher").join("Data").join("Manifests");
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("item")))
        .take(MAX_EPIC_FILES)
        .filter_map(|e| read_capped(&e.path()))
        .filter_map(|t| library::epic_install(&t))
        .map(|path| Library {
            store: "Epic".into(),
            path,
            games: 1,
        })
        .collect()
}

/// Fixed drives, like "D:": not a USB stick, card reader or network drive.
/// Also the Storage Map's drive list and the check before Open in Explorer.
pub(super) fn fixed_drive_letters() -> Vec<String> {
    fixed_drives()
}

/// The drives a Steam, Epic or Xbox app library is on, like "D:". Only
/// reads the launchers' own list files: no WMI, so cheap enough for the
/// System Status tab.
pub(super) fn game_drive_letters() -> Vec<String> {
    let fixed = fixed_drives();
    let mut found = steam();
    found.extend(epic());
    found.extend(xbox(&fixed));
    let mut drives: Vec<String> = library::by_drive(&found).into_iter().map(|d| d.drive).filter(|d| fixed.contains(d)).collect();
    drives.dedup();
    drives
}

/// Fixed drives, like "D:".
fn fixed_drives() -> Vec<String> {
    // Safety: takes nothing, returns a bit per drive letter.
    let bits = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|i| bits & (1 << i) != 0)
        .map(|i| format!("{}:", (b'A' + i) as char))
        .filter(|d| {
            let root = sys::wide(&format!("{d}\\"));
            // Safety: a 0-ended path that outlives the call.
            unsafe { GetDriveTypeW(root.as_ptr()) == DRIVE_FIXED }
        })
        .collect()
}

/// The Xbox app marks each drive it keeps games on with a .GamingRoot file
/// at the top of the drive.
fn xbox(drives: &[String]) -> Vec<Library> {
    drives
        .iter()
        .filter(|d| Path::new(&format!("{d}\\.GamingRoot")).is_file())
        .map(|d| Library {
            store: "Xbox".into(),
            path: format!("{d}\\"),
            games: 0,
        })
        .collect()
}

/// Every drive that holds games, with its type and free room. Only fixed
/// drives are measured, so an empty card reader never gets asked.
pub fn read(wmi: &Result<WMIConnection, String>) -> Vec<LibraryDrive> {
    let fixed = fixed_drives();
    let mut found = steam();
    found.extend(epic());
    found.extend(xbox(&fixed));
    let mut drives = library::by_drive(&found);
    drives.retain(|d| fixed.contains(&d.drive));
    for d in &mut drives {
        (d.media, d.nvme) = wmi_reads::drive_kind(&d.drive);
        if let Ok(conn) = wmi {
            if let Ok(size) = wmi_reads::disk(conn, &d.drive) {
                d.free_bytes = Some(size.free_bytes);
                d.size_bytes = Some(size.size_bytes).filter(|s| *s > 0);
            }
        }
    }
    drives
}
