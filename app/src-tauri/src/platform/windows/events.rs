//! Counts entries in Windows' System event log from the last 7 days. Only
//! reads the log, with Windows' own event log functions (wevtapi.dll):
//! - Kernel-Processor-Power event 37, "the speed of processor ... is being
//!   limited by system firmware" (see core/src/rules.rs).
//! - Display event 4101, a graphics driver reset (see core/src/stability.rs).
//! - WHEA-Logger events 17, 18 and 19, hardware errors (stability.rs).

use super::sys::wide;

#[link(name = "wevtapi")]
extern "system" {
    fn EvtQuery(session: isize, path: *const u16, query: *const u16, flags: u32) -> isize;
    fn EvtNext(results: isize, size: u32, events: *mut isize, timeout_ms: u32, flags: u32, returned: *mut u32) -> i32;
    fn EvtClose(handle: isize) -> i32;
}

/// EvtQueryChannelPath: `path` names a log, like "System".
const EVT_QUERY_CHANNEL_PATH: u32 = 0x1;
const ERROR_NO_MORE_ITEMS: i32 = 259;
/// Counting stops here: past this many, the exact number changes nothing.
const MAX_COUNT: u32 = 10_000;
const WEEK_MS: u64 = 7 * 24 * 60 * 60 * 1000;

/// Closes an event log handle once.
struct Handle(isize);

impl Drop for Handle {
    fn drop(&mut self) {
        // Safety: a handle Windows gave us, closed once.
        unsafe { EvtClose(self.0) };
    }
}

/// Times in the last 7 days that firmware held the CPU below its normal
/// speed. None when the log can't be read.
pub fn cpu_limit_events() -> Option<u32> {
    count("Microsoft-Windows-Kernel-Processor-Power", "EventID=37")
}

/// Graphics driver resets (TDR) in the last 7 days. None when the log can't
/// be read.
pub fn driver_resets() -> Option<u32> {
    count("Display", "EventID=4101")
}

/// Hardware errors in the last 7 days: (serious, corrected). Event 18 is a
/// fatal error Windows logs after the restart; 17 and 19 were corrected.
pub fn whea_errors() -> Option<(u32, u32)> {
    let provider = "Microsoft-Windows-WHEA-Logger";
    Some((count(provider, "EventID=18")?, count(provider, "(EventID=17 or EventID=19)")?))
}

/// Events from one provider in the System log in the last 7 days. `ids` is
/// a fixed XPath test from this file, never outside text.
fn count(provider: &str, ids: &str) -> Option<u32> {
    let query = format!("*[System[Provider[@Name='{provider}'] and {ids} and TimeCreated[timediff(@SystemTime) <= {WEEK_MS}]]]");
    let path = wide("System");
    let query = wide(&query);
    // Safety: 0-ended texts that outlive the call; 0 is the local computer.
    let results = unsafe { EvtQuery(0, path.as_ptr(), query.as_ptr(), EVT_QUERY_CHANNEL_PATH) };
    if results == 0 {
        return None;
    }
    let results = Handle(results);
    let mut count = 0u32;
    let mut batch = [0isize; 64];
    loop {
        let mut returned = 0u32;
        // Safety: room for 64 handles; Windows says how many it filled.
        let ok = unsafe { EvtNext(results.0, batch.len() as u32, batch.as_mut_ptr(), 5_000, 0, &mut returned) };
        if ok == 0 {
            let done = std::io::Error::last_os_error().raw_os_error() == Some(ERROR_NO_MORE_ITEMS);
            return done.then_some(count);
        }
        let returned = (returned as usize).min(batch.len());
        for h in &batch[..returned] {
            drop(Handle(*h));
        }
        count = count.saturating_add(returned as u32);
        if count >= MAX_COUNT {
            return Some(count);
        }
    }
}
