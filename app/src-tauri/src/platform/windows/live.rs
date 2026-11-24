//! Live CPU and memory numbers for Home's "Right now" boxes, once a second.
//!
//! These two come straight from Windows (kernel32.dll), no WMI, so they're
//! cheap to ask for every second. Graphics card use and temperatures need
//! maker-specific tools, so they aren't read yet.

use std::sync::Mutex;

use frameforge_core::model::LiveStats;

/// Windows' FILETIME: one 64-bit number split into two halves.
#[repr(C)]
#[derive(Default, Clone, Copy)]
struct FileTime {
    low: u32,
    high: u32,
}

impl FileTime {
    fn get(self) -> u64 {
        ((self.high as u64) << 32) | self.low as u64
    }
}

/// The layout Windows expects for GlobalMemoryStatusEx. `#[repr(C)]` keeps the
/// fields in exactly this order in memory, like the C version.
#[repr(C)]
struct MemoryStatus {
    length: u32,
    memory_load: u32,
    total_phys: u64,
    avail_phys: u64,
    total_page_file: u64,
    avail_page_file: u64,
    total_virtual: u64,
    avail_virtual: u64,
    avail_extended_virtual: u64,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetSystemTimes(idle: *mut FileTime, kernel: *mut FileTime, user: *mut FileTime) -> i32;
    fn GlobalMemoryStatusEx(status: *mut MemoryStatus) -> i32;
}

/// CPU use = how much of the time since the last call the CPU wasn't idle.
/// So we remember the last reading between calls.
static LAST: Mutex<Option<(u64, u64)>> = Mutex::new(None);

fn cpu_percent() -> f64 {
    let (mut idle, mut kernel, mut user) = (FileTime::default(), FileTime::default(), FileTime::default());
    // Safe: we hand Windows three valid places to write into.
    if unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } == 0 {
        return 0.0;
    }
    // "Kernel" time already includes idle time.
    let busy_total = kernel.get() + user.get();
    let idle = idle.get();
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    let percent = match *last {
        Some((last_total, last_idle)) if busy_total > last_total => {
            let total = (busy_total - last_total) as f64;
            let idle = idle.saturating_sub(last_idle) as f64;
            ((total - idle) / total * 100.0).clamp(0.0, 100.0)
        }
        _ => 0.0,
    };
    *last = Some((busy_total, idle));
    percent
}

fn memory_status() -> Option<MemoryStatus> {
    let mut mem = MemoryStatus {
        length: std::mem::size_of::<MemoryStatus>() as u32,
        memory_load: 0,
        total_phys: 0,
        avail_phys: 0,
        total_page_file: 0,
        avail_page_file: 0,
        total_virtual: 0,
        avail_virtual: 0,
        avail_extended_virtual: 0,
    };
    // Safe: `length` tells Windows how big our box is, as the docs require.
    let ok = unsafe { GlobalMemoryStatusEx(&mut mem) } != 0;
    ok.then_some(mem)
}

/// Total and available RAM in bytes.
pub fn memory() -> Option<(u64, u64)> {
    memory_status().map(|m| (m.total_phys, m.avail_phys))
}

pub fn read() -> LiveStats {
    let mem = memory_status();
    let gb = |b: u64| b as f64 / 1_073_741_824.0;
    LiveStats {
        cpu: cpu_percent(),
        ram_used_gb: mem.as_ref().map_or(0.0, |m| gb(m.total_phys - m.avail_phys)),
        ram_total_gb: mem.as_ref().map_or(0.0, |m| gb(m.total_phys)),
    }
}
