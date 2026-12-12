//! TweakHawk's own RAM and CPU, with its WebView2 processes (the math is in
//! core's footprint.rs). Only reads. Called by the status bar every few
//! seconds while the window shows, and by the tray icon when the pointer
//! rests on it, never on a timer of its own.

use std::sync::Mutex;
use std::time::Instant;

use frameforge_core::footprint::{self, Usage};

use super::sys::{self, MemoryCounters, ProcessEntry, PROCESS_QUERY_LIMITED_INFORMATION, TH32CS_SNAPPROCESS};

/// The last reading: when, the summed process time, and which processes.
static LAST: Mutex<Option<(Instant, u64, Vec<u32>)>> = Mutex::new(None);

/// (process id, parent id, name) for every running process.
pub(super) fn list() -> Vec<(u32, u32, String)> {
    let mut out = Vec::new();
    // Safety: Windows gives back a handle (or -1 on failure) that we close below.
    let snap = unsafe { sys::CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snap.is_null() || snap as isize == -1 {
        return out;
    }
    let mut entry = ProcessEntry::new();
    // Safety: `entry.size` says how big our box is, as the docs require.
    let mut ok = unsafe { sys::Process32FirstW(snap, &mut entry) } != 0;
    while ok {
        out.push((entry.process_id, entry.parent_process_id, sys::from_wide(&entry.exe_file)));
        ok = unsafe { sys::Process32NextW(snap, &mut entry) } != 0;
    }
    unsafe {
        sys::CloseHandle(snap);
    }
    out
}

/// One process's CPU time (100 ns units) and private memory (bytes).
pub(super) fn read(pid: u32) -> Option<(u64, u64)> {
    // Safety: a handle (or null) that we close below.
    let handle = unsafe { sys::OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null() {
        return None;
    }
    let (mut created, mut exit, mut kernel, mut user) = (0u64, 0u64, 0u64, 0u64);
    // Safety: four u64 boxes, the size of FILETIME.
    let times = unsafe { sys::GetProcessTimes(handle, &mut created, &mut exit, &mut kernel, &mut user) } != 0;
    let mut mem = MemoryCounters::new();
    // Safety: `mem.cb` says how big our box is, as the docs require.
    let memory = unsafe { sys::K32GetProcessMemoryInfo(handle, &mut mem, mem.cb) } != 0;
    unsafe {
        sys::CloseHandle(handle);
    }
    (times && memory).then(|| (kernel + user, mem.private_usage as u64))
}

pub fn usage() -> Option<Usage> {
    let family = footprint::family(std::process::id(), &list());
    let (mut time, mut ram, mut counted) = (0u64, 0u64, 0u32);
    for pid in &family {
        if let Some((t, r)) = read(*pid) {
            time += t;
            ram += r;
            counted += 1;
        }
    }
    if counted == 0 {
        return None;
    }
    let now = Instant::now();
    let cores = std::thread::available_parallelism().map(|n| n.get() as u32).unwrap_or(1);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    // Only the same processes as last time give a fair difference.
    let cpu = match &*last {
        Some((at, before, was)) if *was == family => {
            footprint::cpu_percent(*before, time, now.duration_since(*at).as_millis() as u64, cores)
        }
        _ => None,
    };
    *last = Some((now, time, family));
    Some(Usage { ram_mb: (ram / 1_048_576) as u32, cpu, processes: counted })
}
