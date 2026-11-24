//! Live CPU and memory numbers for Home's "Right now" boxes, once a second.
//!
//! CPU and memory come straight from Windows (kernel32.dll), no WMI, so
//! they're cheap to ask for every second. Graphics card use comes from the
//! "GPU Engine" counters Task Manager reads (pdh.dll), for any maker; see
//! core/src/live.rs. Temperatures need maker-specific tools, so they aren't
//! read yet.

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

#[link(name = "pdh")]
extern "system" {
    fn PdhOpenQueryW(source: *const u16, user: usize, query: *mut isize) -> u32;
    fn PdhAddEnglishCounterW(query: isize, path: *const u16, user: usize, counter: *mut isize) -> u32;
    fn PdhCollectQueryData(query: isize) -> u32;
    fn PdhGetFormattedCounterArrayW(counter: isize, format: u32, size: *mut u32, count: *mut u32, items: *mut CounterItem) -> u32;
}

/// PDH_FMT_COUNTERVALUE_ITEM_W with a double: the name, then the status and
/// the value (the value is 8-byte aligned, so 24 bytes on 64-bit Windows).
#[repr(C)]
struct CounterItem {
    name: *const u16,
    status: u32,
    value: f64,
}

const PDH_FMT_DOUBLE: u32 = 0x0000_0200;
const PDH_FMT_NOCAP100: u32 = 0x0000_8000;
const PDH_MORE_DATA: u32 = 0x8000_07D2;
/// PDH_CSTATUS_VALID_DATA and PDH_CSTATUS_NEW_DATA.
const GOOD_STATUS: [u32; 2] = [0, 1];

/// The open counter query, kept between calls: use is a rate, so each
/// reading compares with the one a second before. None inside means
/// Windows refused to count, so it isn't asked again.
struct GpuQuery {
    query: isize,
    counter: isize,
}

static GPU: Mutex<Option<Option<GpuQuery>>> = Mutex::new(None);

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn open_gpu_query() -> Option<GpuQuery> {
    let (mut query, mut counter) = (0isize, 0isize);
    // Safety: places for Windows to write the two handles into.
    if unsafe { PdhOpenQueryW(std::ptr::null(), 0, &mut query) } != 0 {
        return None;
    }
    let path = wide(r"\GPU Engine(*)\Utilization Percentage");
    // Safety: a valid query and a null-ended path that outlives the call.
    if unsafe { PdhAddEnglishCounterW(query, path.as_ptr(), 0, &mut counter) } != 0 {
        return None;
    }
    // The first sample: a rate needs two.
    unsafe { PdhCollectQueryData(query) };
    Some(GpuQuery { query, counter })
}

/// Every engine's (instance name, percent) right now.
fn engine_readings(q: &GpuQuery) -> Option<Vec<(String, f64)>> {
    // Safety: the query handle stays open for the app's life.
    if unsafe { PdhCollectQueryData(q.query) } != 0 {
        return None;
    }
    let format = PDH_FMT_DOUBLE | PDH_FMT_NOCAP100;
    let (mut size, mut count) = (0u32, 0u32);
    // Safety: asking for the size only, with no buffer.
    let first = unsafe { PdhGetFormattedCounterArrayW(q.counter, format, &mut size, &mut count, std::ptr::null_mut()) };
    if first != PDH_MORE_DATA || size == 0 {
        return None;
    }
    // u64s, so the items inside are 8-byte aligned.
    let mut buf = vec![0u64; (size as usize).div_ceil(8)];
    let items = buf.as_mut_ptr().cast::<CounterItem>();
    // Safety: a buffer of at least `size` bytes, as Windows asked for.
    if unsafe { PdhGetFormattedCounterArrayW(q.counter, format, &mut size, &mut count, items) } != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(count as usize);
    for i in 0..count as usize {
        // Safety: Windows wrote `count` items, and each name points into `buf`.
        let item = unsafe { &*items.add(i) };
        if !GOOD_STATUS.contains(&item.status) || item.name.is_null() {
            continue;
        }
        let mut len = 0;
        while unsafe { *item.name.add(len) } != 0 {
            len += 1;
        }
        let name = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(item.name, len) });
        out.push((name, item.value));
    }
    Some(out)
}

fn gpu_percent() -> Option<f64> {
    let mut gpu = GPU.lock().unwrap_or_else(|e| e.into_inner());
    match &*gpu {
        None => {
            // First call: open it. The first number comes a second later.
            *gpu = Some(open_gpu_query());
            None
        }
        Some(None) => None,
        Some(Some(q)) => frameforge_core::live::gpu_busy(&engine_readings(q)?),
    }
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
        gpu: gpu_percent(),
    }
}
