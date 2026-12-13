//! Live CPU and memory numbers for Home's "Right now" boxes, once a second.
//!
//! CPU and memory come straight from Windows (kernel32.dll), no WMI, so
//! they're cheap to ask for every second. Graphics card use comes from the
//! "GPU Engine" counters Task Manager reads (pdh.dll), for any maker; see
//! core/src/live.rs. Graphics card heat comes from the adapter performance
//! data the driver gives Windows (gdi32.dll), as Task Manager shows it.
//!
//! CPU heat: Windows has no safe way to ask for it. The apps that read it
//! load a kernel driver (often WinRing0, which Microsoft Defender now flags
//! as CVE-2020-14979), and TweakHawk installs no drivers. So it is only
//! shown while HWiNFO or LibreHardwareMonitor is open, borrowed read-only
//! from what they share (cpu_heat.rs). Windows' ACPI thermal zone
//! (MSAcpi_ThermalZoneTemperature) is not used: it is usually a motherboard
//! sensor, often missing or stuck at one value.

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
    fn PdhCloseQuery(query: isize) -> u32;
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
        // No GPU Engine counter on this PC: close the query, or each retry leaks one.
        unsafe { PdhCloseQuery(query) };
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
    counter_array(q.counter)
}

/// A counter query of its own, closed when dropped: for the fps test's
/// once-a-second snapshots (see fps_test.rs). Only reads.
pub(super) struct Counters {
    query: isize,
    counters: Vec<Option<isize>>,
}

impl Counters {
    /// Opens a query with these counter paths. A path Windows doesn't know
    /// is skipped (its values are None). None if no query could be opened.
    pub(super) fn open(paths: &[&str]) -> Option<Counters> {
        let mut query = 0isize;
        // Safety: a place for Windows to write the handle into.
        if unsafe { PdhOpenQueryW(std::ptr::null(), 0, &mut query) } != 0 {
            return None;
        }
        let counters = paths
            .iter()
            .map(|p| {
                let path = wide(p);
                let mut counter = 0isize;
                // Safety: a valid query and a null-ended path that outlives the call.
                (unsafe { PdhAddEnglishCounterW(query, path.as_ptr(), 0, &mut counter) } == 0).then_some(counter)
            })
            .collect();
        let c = Counters { query, counters };
        // The first sample: a rate needs two.
        c.collect();
        Some(c)
    }

    /// Takes a new sample of every counter.
    pub(super) fn collect(&self) -> bool {
        // Safety: the query stays open until drop.
        unsafe { PdhCollectQueryData(self.query) == 0 }
    }

    /// Counter `i`'s (instance name, value) list from the last sample.
    pub(super) fn values(&self, i: usize) -> Option<Vec<(String, f64)>> {
        counter_array((*self.counters.get(i)?)?)
    }
}

impl Drop for Counters {
    fn drop(&mut self) {
        // Safety: closed once; the counters go with it.
        unsafe { PdhCloseQuery(self.query) };
    }
}

/// One counter's (instance name, value) list from the last sample.
fn counter_array(counter: isize) -> Option<Vec<(String, f64)>> {
    let format = PDH_FMT_DOUBLE | PDH_FMT_NOCAP100;
    let (mut size, mut count) = (0u32, 0u32);
    // Safety: asking for the size only, with no buffer.
    let first = unsafe { PdhGetFormattedCounterArrayW(counter, format, &mut size, &mut count, std::ptr::null_mut()) };
    if first != PDH_MORE_DATA || size == 0 {
        return None;
    }
    // u64s, so the items inside are 8-byte aligned.
    let mut buf = vec![0u64; (size as usize).div_ceil(8)];
    let items = buf.as_mut_ptr().cast::<CounterItem>();
    // Safety: a buffer of at least `size` bytes, as Windows asked for.
    if unsafe { PdhGetFormattedCounterArrayW(counter, format, &mut size, &mut count, items) } != 0 {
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

pub(super) fn gpu_percent() -> Option<f64> {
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

// Graphics card heat: D3DKMT calls in gdi32.dll, the same ones Task Manager
// uses. They only read.
#[link(name = "gdi32")]
extern "system" {
    fn D3DKMTEnumAdapters2(args: *mut EnumAdapters2) -> i32;
    fn D3DKMTQueryAdapterInfo(args: *mut QueryAdapterInfo) -> i32;
    fn D3DKMTCloseAdapter(args: *const CloseAdapter) -> i32;
}

/// D3DKMT_ENUMADAPTERS2.
#[repr(C)]
struct EnumAdapters2 {
    count: u32,
    adapters: *mut AdapterInfo,
}

/// D3DKMT_ADAPTERINFO: handle, LUID (two halves), sources, a BOOL.
// Mirrors a Windows structure: some fields are only there for the layout.
#[allow(dead_code)]
#[repr(C)]
#[derive(Default, Clone, Copy)]
struct AdapterInfo {
    handle: u32,
    luid_low: u32,
    luid_high: i32,
    sources: u32,
    precise_present: i32,
}

/// D3DKMT_QUERYADAPTERINFO.
// Mirrors a Windows structure: some fields are only there for the layout.
#[allow(dead_code)]
#[repr(C)]
struct QueryAdapterInfo {
    handle: u32,
    kind: u32,
    data: *mut std::ffi::c_void,
    size: u32,
}

/// D3DKMT_CLOSEADAPTER.
// Mirrors a Windows structure: some fields are only there for the layout.
#[allow(dead_code)]
#[repr(C)]
struct CloseAdapter {
    handle: u32,
}

/// D3DKMT_ADAPTER_PERFDATA (the u64s are 8-byte aligned, 64 bytes in all).
// Mirrors a Windows structure: some fields are only there for the layout.
#[allow(dead_code)]
#[repr(C)]
#[derive(Default)]
struct AdapterPerfData {
    physical_adapter_index: u32,
    memory_frequency: u64,
    max_memory_frequency: u64,
    max_memory_frequency_oc: u64,
    memory_bandwidth: u64,
    pcie_bandwidth: u64,
    fan_rpm: u32,
    power: u32,
    /// Tenths of a degree Celsius.
    temperature: u32,
    power_state_override: u8,
}

/// KMTQAITYPE_ADAPTERPERFDATA, 62 in the Windows SDK's d3dkmthk.h
/// (checked on the Windows test machine's SDK 10.0.26100).
const ADAPTER_PERF_DATA: u32 = 62;

/// The hottest graphics card's heat, if any driver reports one.
pub(super) fn gpu_temp() -> Option<f64> {
    let mut e = EnumAdapters2 { count: 0, adapters: std::ptr::null_mut() };
    // Safety: asking for the count only, with no array.
    if unsafe { D3DKMTEnumAdapters2(&mut e) } != 0 || e.count == 0 {
        return None;
    }
    let mut list = vec![AdapterInfo::default(); e.count as usize];
    e.adapters = list.as_mut_ptr();
    // Safety: an array of `count` entries, as Windows just asked for.
    if unsafe { D3DKMTEnumAdapters2(&mut e) } != 0 {
        return None;
    }
    let mut hottest: Option<f64> = None;
    for a in list.iter().take(e.count as usize) {
        let mut perf = AdapterPerfData::default();
        let mut q = QueryAdapterInfo {
            handle: a.handle,
            kind: ADAPTER_PERF_DATA,
            data: (&mut perf as *mut AdapterPerfData).cast(),
            size: std::mem::size_of::<AdapterPerfData>() as u32,
        };
        // Safety: `perf` is a local of exactly the size passed.
        if unsafe { D3DKMTQueryAdapterInfo(&mut q) } == 0 {
            if let Some(c) = frameforge_core::live::gpu_celsius(perf.temperature) {
                hottest = Some(hottest.map_or(c, |h| h.max(c)));
            }
        }
        // Safety: a handle Windows gave us, closed once.
        unsafe { D3DKMTCloseAdapter(&CloseAdapter { handle: a.handle }) };
    }
    hottest
}

/// CPU use = how much of the time since the last measurement the CPU wasn't
/// idle. Home and the game strip share this meter; reads less than ~900 ms
/// apart get the same number (see core `live::CpuMeter`).
static CPU: Mutex<frameforge_core::live::CpuMeter> = Mutex::new(frameforge_core::live::CpuMeter::new());

/// Milliseconds on a clock that only goes up, counted from first use.
fn now_ms() -> u64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64
}

fn cpu_percent() -> f64 {
    let (mut idle, mut kernel, mut user) = (FileTime::default(), FileTime::default(), FileTime::default());
    // Safe: we hand Windows three valid places to write into.
    if unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } == 0 {
        return 0.0;
    }
    // "Kernel" time already includes idle time.
    let busy_total = kernel.get() + user.get();
    let now = now_ms();
    CPU.lock().unwrap_or_else(|e| e.into_inner()).read(now, busy_total, idle.get())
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

/// The commit limit in bytes: RAM plus every page file (ullTotalPageFile).
pub fn commit_limit() -> Option<u64> {
    memory_status().map(|m| m.total_page_file).filter(|v| *v > 0)
}

/// Total and available RAM in bytes.
pub fn memory() -> Option<(u64, u64)> {
    memory_status().map(|m| (m.total_phys, m.avail_phys))
}

pub fn read() -> LiveStats {
    let mem = memory_status();
    let cpu = super::cpu_heat::read();
    let gb = |b: u64| b as f64 / 1_073_741_824.0;
    LiveStats {
        cpu: cpu_percent(),
        ram_used_gb: mem.as_ref().map_or(0.0, |m| gb(m.total_phys - m.avail_phys)),
        ram_total_gb: mem.as_ref().map_or(0.0, |m| gb(m.total_phys)),
        gpu: gpu_percent(),
        gpu_temp: gpu_temp(),
        cpu_temp: cpu.map(|(c, _)| c),
        cpu_temp_from: cpu.map(|(_, from)| from.name().to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layouts_match_windows() {
        assert_eq!(std::mem::size_of::<AdapterPerfData>(), 64);
        assert_eq!(std::mem::offset_of!(AdapterPerfData, temperature), 56);
        assert_eq!(std::mem::size_of::<AdapterInfo>(), 20);
        assert_eq!(std::mem::size_of::<QueryAdapterInfo>(), 24);
        assert_eq!(std::mem::size_of::<CounterItem>(), 24);
    }
}
