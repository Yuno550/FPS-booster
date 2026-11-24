//! The names of the programs running right now, for game profiles. One quick
//! Windows call (a "snapshot" of the process list), cheap enough to repeat
//! every few seconds.

use super::sys::{self, ProcessEntry, TH32CS_SNAPPROCESS};

pub fn running() -> Vec<String> {
    let mut names = Vec::new();
    // Safety: Windows gives back a handle (or -1 on failure) that we close below.
    let snap = unsafe { sys::CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snap.is_null() || snap as isize == -1 {
        return names;
    }
    let mut entry = ProcessEntry::new();
    // Safety: `entry.size` says how big our box is, as the docs require.
    let mut ok = unsafe { sys::Process32FirstW(snap, &mut entry) } != 0;
    while ok {
        names.push(sys::from_wide(&entry.exe_file));
        ok = unsafe { sys::Process32NextW(snap, &mut entry) } != 0;
    }
    unsafe {
        sys::CloseHandle(snap);
    }
    names
}
