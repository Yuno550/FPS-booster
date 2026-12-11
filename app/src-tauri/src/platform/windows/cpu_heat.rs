//! CPU heat from a monitor app that's already open: HWiNFO's shared memory,
//! or LibreHardwareMonitor / Open Hardware Monitor in WMI. Only reads. If
//! none of them is open, Home shows no CPU heat. The rules (which reading,
//! what's sane) are in core/src/cpu_heat.rs.
//!
//! WMI is asked on its own thread, never on the window's: WMI needs COM set
//! up a certain way, and the window's thread has its own. That thread asks
//! every 2 seconds while an app answers, and every 10 seconds while none
//! does, so a PC without one pays almost nothing. It stops once nothing has
//! asked for CPU heat for a while (the live stats view is closed), and the
//! next read starts it again.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use frameforge_core::cpu_heat::{self, Source};
use serde::Deserialize;

use super::wmi_reads;

/// The name HWiNFO gives its shared memory block.
pub(super) const HWINFO_BLOCK: &str = r"Global\HWiNFO_SENS_SM2";
/// FILE_MAP_READ: look, don't touch.
const FILE_MAP_READ: u32 = 0x0004;
/// Never copy more than this, whatever the block says.
const MAX_BLOCK: usize = 4 << 20;

/// Windows' MEMORY_BASIC_INFORMATION (64-bit layout).
#[repr(C)]
struct MemoryInfo {
    base: *mut c_void,
    allocation_base: *mut c_void,
    allocation_protect: u32,
    partition_id: u16,
    region_size: usize,
    state: u32,
    protect: u32,
    kind: u32,
}

#[link(name = "kernel32")]
extern "system" {
    fn OpenFileMappingW(access: u32, inherit: i32, name: *const u16) -> *mut c_void;
    fn MapViewOfFile(mapping: *mut c_void, access: u32, high: u32, low: u32, bytes: usize) -> *mut c_void;
    fn UnmapViewOfFile(view: *const c_void) -> i32;
    fn VirtualQuery(at: *const c_void, info: *mut MemoryInfo, size: usize) -> usize;
    fn CloseHandle(handle: *mut c_void) -> i32;
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn now_unix() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// A copy of HWiNFO's shared memory block, when HWiNFO is open with shared
/// memory on. Read only, then let go at once.
fn hwinfo_block() -> Option<Vec<u8>> {
    let name = wide(HWINFO_BLOCK);
    // Safe: a plain read-only open by name; null means it isn't there.
    let mapping = unsafe { OpenFileMappingW(FILE_MAP_READ, 0, name.as_ptr()) };
    if mapping.is_null() {
        return None;
    }
    // Safe: maps the whole block read-only; null means it failed.
    let view = unsafe { MapViewOfFile(mapping, FILE_MAP_READ, 0, 0, 0) };
    let copy = if view.is_null() {
        None
    } else {
        let mut info: MemoryInfo = unsafe { std::mem::zeroed() };
        // Safe: asks Windows how big the mapped view is, into our struct.
        let got = unsafe { VirtualQuery(view, &mut info, std::mem::size_of::<MemoryInfo>()) };
        let len = if got == 0 { 0 } else { info.region_size.min(MAX_BLOCK) };
        // Safe: `len` is no more than Windows says is mapped at `view`.
        let bytes = (len > 0).then(|| unsafe { std::slice::from_raw_parts(view as *const u8, len) }.to_vec());
        unsafe { UnmapViewOfFile(view) };
        bytes
    };
    unsafe { CloseHandle(mapping) };
    copy
}

/// CPU heat from HWiNFO, if it's open and sharing.
pub(super) fn from_hwinfo() -> Option<f64> {
    cpu_heat::from_hwinfo(&hwinfo_block()?, now_unix())
}

/// One row of LibreHardwareMonitor's (or Open Hardware Monitor's) WMI list.
#[derive(Deserialize)]
#[serde(rename = "Sensor", rename_all = "PascalCase")]
struct Sensor {
    #[serde(default)]
    name: String,
    #[serde(default)]
    parent: String,
    value: Option<f32>,
}

fn namespace(source: Source) -> Option<&'static str> {
    match source {
        Source::LibreHardwareMonitor => Some(r"root\LibreHardwareMonitor"),
        Source::OpenHardwareMonitor => Some(r"root\OpenHardwareMonitor"),
        Source::HwInfo => None,
    }
}

/// CPU heat from one of the WMI apps, if it's open. Call off the window's thread.
pub(super) fn from_wmi(source: Source) -> Option<f64> {
    let conn = wmi_reads::connect(Some(namespace(source)?)).ok()?;
    let rows: Vec<Sensor> = conn
        .raw_query("SELECT Name, Parent, Value FROM Sensor WHERE SensorType = 'Temperature'")
        .ok()?;
    let cpu: Vec<(String, f64)> = rows
        .into_iter()
        .filter(|r| cpu_heat::is_cpu_parent(&r.parent))
        .filter_map(|r| Some((r.name, f64::from(r.value?))))
        .collect();
    cpu_heat::pick(&cpu)
}

/// The WMI thread's latest answer.
static FROM_WMI: Mutex<Option<(f64, Source)>> = Mutex::new(None);
/// When CPU heat was last asked for (Unix seconds).
static LAST_READ: AtomicI64 = AtomicI64::new(0);
/// The WMI thread is running.
static WATCHING: AtomicBool = AtomicBool::new(false);
/// The WMI thread stops after this many seconds with nobody asking.
const IDLE_AFTER: i64 = 10;

fn nobody_asking() -> bool {
    now_unix() - LAST_READ.load(Ordering::SeqCst) > IDLE_AFTER
}

fn watch_wmi() {
    loop {
        if nobody_asking() {
            // Forget the old answer, so a later read never shows a stale one.
            if let Ok(mut slot) = FROM_WMI.lock() {
                *slot = None;
            }
            WATCHING.store(false, Ordering::SeqCst);
            // A read that came in just before saw this thread still running
            // and started none: keep going for it, unless another thread
            // already took over.
            if nobody_asking() || WATCHING.swap(true, Ordering::SeqCst) {
                return;
            }
        }
        let found = [Source::LibreHardwareMonitor, Source::OpenHardwareMonitor]
            .into_iter()
            .find_map(|s| from_wmi(s).map(|c| (c, s)));
        let wait = if found.is_some() { 2 } else { 10 };
        if let Ok(mut slot) = FROM_WMI.lock() {
            *slot = found;
        }
        std::thread::sleep(Duration::from_secs(wait));
    }
}

/// CPU heat right now and where it came from, or None when no monitor app
/// is open. HWiNFO first (its block is read straight away), then the WMI
/// thread's latest answer.
pub fn read() -> Option<(f64, Source)> {
    if let Some(c) = from_hwinfo() {
        return Some((c, Source::HwInfo));
    }
    LAST_READ.store(now_unix(), Ordering::SeqCst);
    if WATCHING.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_ok()
        && std::thread::Builder::new().name("cpu-heat".into()).spawn(watch_wmi).is_err()
    {
        WATCHING.store(false, Ordering::SeqCst);
    }
    FROM_WMI.lock().ok().and_then(|slot| *slot)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_info_matches_windows() {
        assert_eq!(std::mem::size_of::<MemoryInfo>(), 48);
        assert_eq!(std::mem::offset_of!(MemoryInfo, region_size), 24);
    }
}
