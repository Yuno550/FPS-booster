//! The names of the programs running right now, for game profiles. One quick
//! Windows call (a "snapshot" of the process list), cheap enough to repeat
//! every few seconds.

use super::sys::{self, ProcessEntry, PROCESS_QUERY_LIMITED_INFORMATION, TH32CS_SNAPPROCESS};

pub fn running() -> Vec<String> {
    let mut names = Vec::new();
    each(|name, _| {
        names.push(name);
        false
    });
    names
}

/// Where a running program is installed, like "C:\Games\cs2.exe", read
/// from Windows. None when it isn't running or Windows won't say.
pub fn full_path(exe: &str) -> Option<String> {
    let mut found = None;
    each(|name, pid| {
        // Full case folding, like normalize_exe, so "Игра.exe" matches "игра.exe".
        if name.to_lowercase() != exe.to_lowercase() {
            return false;
        }
        found = image_path(pid);
        found.is_some()
    });
    found
}

pub fn image_path(pid: u32) -> Option<String> {
    // Safety: a handle (or null) that we close below.
    let handle = unsafe { sys::OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null() {
        return None;
    }
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    // Safety: `len` is the size of `buf` in characters, as the docs require.
    let ok = unsafe { sys::QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len) } != 0;
    unsafe {
        sys::CloseHandle(handle);
    }
    (ok && len > 0).then(|| String::from_utf16_lossy(&buf[..len as usize]))
}

/// Walks the process list, giving each program's name and id, until `stop`
/// returns true.
pub fn each(mut stop: impl FnMut(String, u32) -> bool) {
    // Safety: Windows gives back a handle (or -1 on failure) that we close below.
    let snap = unsafe { sys::CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snap.is_null() || snap as isize == -1 {
        return;
    }
    let mut entry = ProcessEntry::new();
    // Safety: `entry.size` says how big our box is, as the docs require.
    let mut ok = unsafe { sys::Process32FirstW(snap, &mut entry) } != 0;
    while ok {
        if stop(sys::from_wide(&entry.exe_file), entry.process_id) {
            break;
        }
        ok = unsafe { sys::Process32NextW(snap, &mut entry) } != 0;
    }
    unsafe {
        sys::CloseHandle(snap);
    }
}
