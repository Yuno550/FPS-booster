//! The Store apps installed for you and the ones running now, for the
//! Bloatware Radar and the Store background fix. Only reads: nothing here
//! starts, stops, changes or removes an app.

use frameforge_core::bloat::{package_from_path, PackageProcess};

use super::registry as reg;
use super::sys::{self, MemoryCounters, PROCESS_QUERY_LIMITED_INFORMATION};
use frameforge_core::paths::{APP_PATHS_MACHINE, APP_PATHS_USER, APP_PACKAGES};

/// A PC has a few hundred packages; this stops a broken list running long.
const MOST_PACKAGES: usize = 4_000;

/// The package full names installed for you. None when Windows' list
/// couldn't be opened.
pub fn installed() -> Option<Vec<String>> {
    let names = reg::subkey_names(APP_PACKAGES)?;
    Some(names.into_iter().take(MOST_PACKAGES).filter(|n| !n.trim().is_empty() && n.len() <= 256).collect())
}

/// Store app processes running now, with their working set in MB. A
/// process Windows won't open is left out. None when the list couldn't
/// be walked at all.
pub fn running() -> Option<Vec<PackageProcess>> {
    let mut out = Vec::new();
    let mut walked = false;
    super::processes::each(|_, pid| {
        walked = true;
        if let Some(package) = super::processes::image_path(pid).as_deref().and_then(package_from_path) {
            if let Some(bytes) = working_set(pid) {
                out.push(PackageProcess { package, ram_mb: bytes as f64 / (1024.0 * 1024.0) });
            }
        }
        false
    });
    walked.then_some(out)
}

/// One process's working set in bytes, the RAM it holds now.
fn working_set(pid: u32) -> Option<u64> {
    // Safety: a handle (or null) that we close below.
    let handle = unsafe { sys::OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null() {
        return None;
    }
    let mut mem = MemoryCounters::new();
    // Safety: `mem.cb` says how big our box is, as the docs require.
    let ok = unsafe { sys::K32GetProcessMemoryInfo(handle, &mut mem, mem.cb) } != 0;
    unsafe {
        sys::CloseHandle(handle);
    }
    ok.then_some(mem.working_set_size as u64)
}

/// Whether a program is installed, from Windows' App Paths list (for every
/// user, then yours). None when neither list could be opened.
pub fn has_app_path(exe: &str) -> Option<bool> {
    let mut opened = false;
    for list in [APP_PATHS_MACHINE, APP_PATHS_USER] {
        if let Some(keys) = reg::subkey_names(list) {
            opened = true;
            if keys.iter().any(|k| k.eq_ignore_ascii_case(exe)) {
                return Some(true);
            }
        }
    }
    opened.then_some(false)
}
