//! Reads recent crash events from Windows' Application and System event logs
//! using `wevtapi.dll` (`EvtQuery` / `EvtNext` / `EvtRender`).
//!
//! Strictly read-only: queries fixed XPath filters over the last 14 days,
//! never writes or clears any log, and bounds both event count and XML buffer
//! size so it finishes quickly on busy PCs.

use frameforge_core::crashes::{explain_crashes, parse_event_xml, CrashReport, RawCrashEvent, WINDOW_DAYS};

use super::sys::wide;

#[link(name = "wevtapi")]
extern "system" {
    fn EvtQuery(session: isize, path: *const u16, query: *const u16, flags: u32) -> isize;
    fn EvtNext(results: isize, size: u32, events: *mut isize, timeout_ms: u32, flags: u32, returned: *mut u32) -> i32;
    fn EvtRender(
        context: isize,
        fragment: isize,
        flags: u32,
        buffer_size: u32,
        buffer: *mut u16,
        buffer_used: *mut u32,
        property_count: *mut u32,
    ) -> i32;
    fn EvtClose(handle: isize) -> i32;
}

const EVT_QUERY_CHANNEL_PATH: u32 = 0x1;
const EVT_QUERY_REVERSE_DIRECTION: u32 = 0x200;
const EVT_RENDER_EVENT_XML: u32 = 0x1;
const ERROR_INSUFFICIENT_BUFFER: i32 = 122;
const ERROR_NO_MORE_ITEMS: i32 = 259;

/// Maximum raw events read per channel (newest first).
const MAX_EVENTS_PER_CHANNEL: usize = 80;
/// Maximum XML size per event (in bytes) to avoid runaway allocations.
const MAX_XML_BYTES: u32 = 64 * 1024;
const WINDOW_MS: u64 = (WINDOW_DAYS as u64) * 24 * 60 * 60 * 1000;

struct Handle(isize);

impl Drop for Handle {
    fn drop(&mut self) {
        // Safety: handle returned by EvtQuery or EvtNext, closed once.
        unsafe { EvtClose(self.0) };
    }
}

fn render_event_xml(event: isize) -> Option<String> {
    let mut used_bytes = 0u32;
    let mut prop_count = 0u32;
    // First call asks Windows for the needed buffer size in bytes.
    let ok = unsafe {
        EvtRender(0, event, EVT_RENDER_EVENT_XML, 0, std::ptr::null_mut(), &mut used_bytes, &mut prop_count)
    };
    if ok == 0 {
        let err = std::io::Error::last_os_error().raw_os_error();
        if err != Some(ERROR_INSUFFICIENT_BUFFER) {
            return None;
        }
    }
    if used_bytes == 0 || used_bytes > MAX_XML_BYTES {
        return None;
    }
    let words = (used_bytes as usize).div_ceil(2);
    let mut buf = vec![0u16; words];
    let ok = unsafe {
        EvtRender(
            0,
            event,
            EVT_RENDER_EVENT_XML,
            (buf.len() * 2) as u32,
            buf.as_mut_ptr(),
            &mut used_bytes,
            &mut prop_count,
        )
    };
    if ok == 0 {
        return None;
    }
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..end]))
}

fn read_channel(channel: &str, xpath: &str, out: &mut Vec<RawCrashEvent>) -> Result<(), String> {
    let path = wide(channel);
    let query = wide(xpath);
    let flags = EVT_QUERY_CHANNEL_PATH | EVT_QUERY_REVERSE_DIRECTION;
    // Safety: NUL-terminated UTF-16 slices live across the call; 0 = local machine.
    let results = unsafe { EvtQuery(0, path.as_ptr(), query.as_ptr(), flags) };
    if results == 0 {
        return Err(format!("Could not read Windows {channel} event log"));
    }
    let results = Handle(results);
    let mut batch = [0isize; 16];
    let mut read_count = 0usize;

    while read_count < MAX_EVENTS_PER_CHANNEL {
        let mut returned = 0u32;
        // Safety: batch has space for 16 handles; Windows reports `returned`.
        let ok = unsafe { EvtNext(results.0, batch.len() as u32, batch.as_mut_ptr(), 5_000, 0, &mut returned) };
        if ok == 0 {
            let err = std::io::Error::last_os_error().raw_os_error();
            if err == Some(ERROR_NO_MORE_ITEMS) {
                break;
            }
            return Err(format!("Stopped reading Windows {channel} event log"));
        }
        let returned = (returned as usize).min(batch.len());
        for &raw_handle in &batch[..returned] {
            let h = Handle(raw_handle);
            if read_count >= MAX_EVENTS_PER_CHANNEL {
                continue;
            }
            read_count += 1;
            if let Some(xml) = render_event_xml(h.0) {
                if let Some(parsed) = parse_event_xml(channel, &xml) {
                    out.push(parsed);
                }
            }
        }
    }
    Ok(())
}

fn join_log_errors(app_res: &Result<(), String>, sys_res: &Result<(), String>) -> Option<String> {
    let errs: Vec<&str> = [app_res.as_ref().err(), sys_res.as_ref().err()]
        .into_iter()
        .flatten()
        .map(String::as_str)
        .collect();
    if errs.is_empty() {
        None
    } else {
        Some(errs.join("; "))
    }
}

/// Reads recent Application & System crash/WER events from the last 14 days
/// and explains their likely causes in plain words. Strictly read-only.
pub fn recent_crashes() -> CrashReport {
    let app_xpath = format!(
        "*[System[((Provider[@Name='Application Error'] and EventID=1000) \
         or (Provider[@Name='Application Hang'] and EventID=1002) \
         or (Provider[@Name='Windows Error Reporting'] and EventID=1001)) \
         and TimeCreated[timediff(@SystemTime) <= {WINDOW_MS}]]]"
    );
    let sys_xpath = format!(
        "*[System[((Provider[@Name='Display'] and EventID=4101) \
         or (Provider[@Name='Microsoft-Windows-Kernel-Power'] and EventID=41) \
         or (Provider[@Name='BugCheck'] and EventID=1001) \
         or (Provider[@Name='Microsoft-Windows-WER-SystemErrorReporting'] and EventID=1001)) \
         and TimeCreated[timediff(@SystemTime) <= {WINDOW_MS}]]]"
    );

    let mut raw = Vec::new();
    let app_res = read_channel("Application", &app_xpath, &mut raw);
    let sys_res = read_channel("System", &sys_xpath, &mut raw);

    let mut report = explain_crashes(&raw);
    report.log_error = join_log_errors(&app_res, &sys_res);
    report
}

#[cfg(test)]
mod tests {
    use super::join_log_errors;

    #[test]
    fn reports_single_or_both_channel_errors() {
        assert_eq!(join_log_errors(&Ok(()), &Ok(())), None);
        assert_eq!(
            join_log_errors(&Err("app fail".into()), &Ok(())),
            Some("app fail".into())
        );
        assert_eq!(
            join_log_errors(&Ok(()), &Err("sys fail".into())),
            Some("sys fail".into())
        );
        assert_eq!(
            join_log_errors(&Err("app fail".into()), &Err("sys fail".into())),
            Some("app fail; sys fail".into())
        );
    }
}
