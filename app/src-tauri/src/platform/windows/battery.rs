//! The Battery health card's Windows side: what the battery holds new and
//! now, its charge cycles, and the active power plan's screen and sleep
//! timeouts. Only reads: nothing is written, no temp files, no
//! `powercfg /batteryreport`. What the numbers mean is in core/src/battery.rs.
//!
//! The battery is asked through its own driver, the documented way
//! (IOCTL_BATTERY_QUERY_TAG, then IOCTL_BATTERY_QUERY_INFORMATION with
//! BatteryInformation), because that works on a standard account, while
//! WMI's BatteryStaticData (DesignedCapacity) needs administrator on many
//! laptops. WMI's root\wmi classes fill in anything the driver didn't give.
//! - https://learn.microsoft.com/en-us/windows/win32/power/battery-information
//! - https://learn.microsoft.com/en-us/windows/win32/power/ioctl-battery-query-information
//! - https://learn.microsoft.com/en-us/windows/win32/api/poclass/ns-poclass-battery_information
//! - BATTERY_WMI_STATIC_DATA: https://learn.microsoft.com/en-us/windows/win32/api/batclass/ns-batclass-battery_wmi_static_data
//! - BATTERY_WMI_FULL_CHARGED_CAPACITY: https://learn.microsoft.com/en-us/windows/win32/api/batclass/ns-batclass-battery_wmi_full_charged_capacity
//! - BATTERY_WMI_CYCLE_COUNT: https://learn.microsoft.com/en-us/windows/win32/api/batclass/ns-batclass-battery_wmi_cycle_count

use std::ffi::c_void;

use frameforge_core::battery::{self, BatteryCard, BatteryReading, Timeouts};
use serde::Deserialize;

use super::devnode::{split_multi, wide, Guid};
use frameforge_core::paths::{SLEEP_IDLE, SLEEP_SUBGROUP, VIDEO_IDLE, VIDEO_SUBGROUP};
use super::{power, wmi_reads};

/// GUID_DEVCLASS_BATTERY: every battery Windows has, as a device interface.
const BATTERY_CLASS: Guid = Guid {
    a: 0x7263_1e54,
    b: 0x78a4,
    c: 0x11d0,
    d: [0xbc, 0xf7, 0x00, 0xaa, 0x00, 0xb7, 0xb3, 0x2a],
};

const GENERIC_READ: u32 = 0x8000_0000;
const FILE_SHARE_READ_WRITE: u32 = 0x1 | 0x2;
const OPEN_EXISTING: u32 = 3;
const FILE_ATTRIBUTE_NORMAL: u32 = 0x80;
/// IOCTL_BATTERY_QUERY_TAG and IOCTL_BATTERY_QUERY_INFORMATION: questions
/// to the battery's driver. They change nothing.
const QUERY_TAG: u32 = 0x0029_4040;
const QUERY_INFORMATION: u32 = 0x0029_4044;
/// BATTERY_IS_SHORT_TERM: a UPS, not a laptop battery.
const SHORT_TERM: u32 = 0x2000_0000;

#[link(name = "cfgmgr32")]
extern "system" {
    fn CM_Get_Device_Interface_List_SizeW(len: *mut u32, class: *const Guid, id: *const u16, flags: u32) -> u32;
    fn CM_Get_Device_Interface_ListW(class: *const Guid, id: *const u16, buffer: *mut u16, len: u32, flags: u32) -> u32;
}

#[link(name = "kernel32")]
extern "system" {
    fn CreateFileW(name: *const u16, access: u32, share: u32, security: *const c_void, disposition: u32, flags: u32, template: *mut c_void) -> *mut c_void;
    fn DeviceIoControl(
        handle: *mut c_void,
        code: u32,
        input: *mut c_void,
        in_len: u32,
        output: *mut c_void,
        out_len: u32,
        returned: *mut u32,
        overlapped: *mut c_void,
    ) -> i32;
    fn CloseHandle(handle: *mut c_void) -> i32;
}

struct Handle(*mut c_void);

impl Drop for Handle {
    fn drop(&mut self) {
        // Safe: closes a handle we opened and nobody else holds.
        unsafe { CloseHandle(self.0) };
    }
}

/// The interface path of each battery Windows lists now. Empty on a desktop.
fn battery_paths() -> Result<Vec<String>, String> {
    let mut len = 0u32;
    // Safe: asks for the size of the list into `len`. 0 = present devices only.
    if unsafe { CM_Get_Device_Interface_List_SizeW(&mut len, &BATTERY_CLASS, std::ptr::null(), 0) } != 0 {
        return Err("Windows wouldn't list its batteries".into());
    }
    if len <= 1 {
        return Ok(Vec::new());
    }
    let mut buf = vec![0u16; len as usize];
    // Safe: `buf` holds `len` characters, as Windows asked for.
    if unsafe { CM_Get_Device_Interface_ListW(&BATTERY_CLASS, std::ptr::null(), buf.as_mut_ptr(), len, 0) } != 0 {
        return Err("Windows wouldn't list its batteries".into());
    }
    Ok(split_multi(&buf))
}

/// One battery's BATTERY_INFORMATION, or None if its driver didn't answer.
/// (capabilities, designed mWh, full mWh, cycles)
fn ask_battery(path: &str) -> Option<(u32, u32, u32, u32)> {
    let w = wide(path);
    // Safe: opens the battery by its interface path for reading; -1 = failed.
    let h = unsafe { CreateFileW(w.as_ptr(), GENERIC_READ, FILE_SHARE_READ_WRITE, std::ptr::null(), OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, std::ptr::null_mut()) };
    if h.is_null() || h as isize == -1 {
        return None;
    }
    let h = Handle(h);
    let mut wait = 0u32;
    let mut tag = 0u32;
    let mut returned = 0u32;
    // Safe: a 4-byte wait time in, a 4-byte tag out, sizes given.
    let ok = unsafe { DeviceIoControl(h.0, QUERY_TAG, (&mut wait as *mut u32).cast(), 4, (&mut tag as *mut u32).cast(), 4, &mut returned, std::ptr::null_mut()) } != 0;
    // Tag 0 means the slot is empty.
    if !ok || tag == 0 {
        return None;
    }
    // BATTERY_QUERY_INFORMATION: tag, InformationLevel 0 (BatteryInformation), AtRate.
    let mut query = [tag, 0u32, 0u32];
    // BATTERY_INFORMATION is 36 bytes: Capabilities, Technology and
    // Reserved[3], Chemistry[4], DesignedCapacity, FullChargedCapacity,
    // DefaultAlert1, DefaultAlert2, CriticalBias, CycleCount.
    let mut info = [0u32; 9];
    // Safe: the query and the answer are plain arrays with their sizes given.
    let ok = unsafe { DeviceIoControl(h.0, QUERY_INFORMATION, query.as_mut_ptr().cast(), 12, info.as_mut_ptr().cast(), 36, &mut returned, std::ptr::null_mut()) } != 0;
    (ok && returned >= 36).then_some((info[0], info[3], info[4], info[8]))
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct StaticData {
    #[serde(default, deserialize_with = "wmi_reads::flex_u64")]
    designed_capacity: Option<u64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct FullCharged {
    #[serde(default, deserialize_with = "wmi_reads::flex_u64")]
    full_charged_capacity: Option<u64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Cycles {
    #[serde(default, deserialize_with = "wmi_reads::flex_u64")]
    cycle_count: Option<u64>,
}

/// How one root\wmi number is combined over several batteries.
#[derive(Clone, Copy)]
enum Over {
    /// Capacities add up.
    Sum,
    /// Cycles don't add up: the highest count, as the driver path does.
    Max,
}

/// One number over every battery. None when there are no rows, any battery
/// leaves it blank or 0, or the total doesn't fit.
fn combine(values: &[Option<u64>], over: Over) -> Option<u32> {
    if values.is_empty() {
        return None;
    }
    let real: Vec<u64> = values.iter().map(|v| v.filter(|v| *v > 0)).collect::<Option<_>>()?;
    let n = match over {
        Over::Sum => real.iter().try_fold(0u64, |s, v| s.checked_add(*v))?,
        Over::Max => *real.iter().max()?,
    };
    u32::try_from(n).ok()
}

/// One number from root\wmi. None when the class doesn't answer
/// (BatteryStaticData needs administrator on many laptops).
fn wmi_value<T: serde::de::DeserializeOwned>(conn: &wmi::WMIConnection, wql: &str, field: fn(&T) -> Option<u64>, over: Over) -> Option<u32> {
    let rows = wmi_reads::query::<T>(conn, wql).ok()?;
    combine(&rows.iter().map(field).collect::<Vec<_>>(), over)
}

/// Reads root\wmi only when the battery driver gave none of the three
/// values, so the card never mixes a driver number with a WMI one (health %
/// would compare two sources). WMI can't tell a UPS apart, so any driver
/// answer wins.
fn fill_from_wmi(r: &mut BatteryReading) {
    if r.design_mwh.is_some() || r.full_mwh.is_some() || r.cycles.is_some() {
        return;
    }
    let Ok(conn) = wmi_reads::connect(Some("root\\wmi")) else {
        return;
    };
    r.design_mwh = wmi_value::<StaticData>(&conn, "SELECT DesignedCapacity FROM BatteryStaticData", |x| x.designed_capacity, Over::Sum);
    r.full_mwh = wmi_value::<FullCharged>(&conn, "SELECT FullChargedCapacity FROM BatteryFullChargedCapacity", |x| x.full_charged_capacity, Over::Sum);
    r.cycles = wmi_value::<Cycles>(&conn, "SELECT CycleCount FROM BatteryCycleCount", |x| x.cycle_count, Over::Max);
}

/// Adds one value over every battery: None when any battery left it out.
fn total(values: &[u32]) -> Option<u32> {
    if values.is_empty() || values.contains(&0) {
        return None;
    }
    values.iter().try_fold(0u32, |sum, v| sum.checked_add(*v))
}

/// The battery as Windows gives it. `present` is false on a desktop, and on
/// a PC whose only "battery" is a UPS.
pub fn read() -> Result<BatteryReading, String> {
    let mut r = from_driver()?;
    if r.present {
        fill_from_wmi(&mut r);
    }
    Ok(r)
}

/// Whether this PC runs on a battery, decided the same way as the card: a
/// UPS doesn't count. The scan passes it to the rules, so a desktop with a
/// UPS isn't offered "Screen off on battery". Only the driver: no WMI.
pub fn has_system_battery() -> Result<bool, String> {
    from_driver().map(|r| r.present)
}

/// The battery driver's answer alone, without the WMI fallback.
fn from_driver() -> Result<BatteryReading, String> {
    let paths = battery_paths()?;
    if paths.is_empty() {
        return Ok(BatteryReading::default());
    }
    let answers: Vec<(u32, u32, u32, u32)> = paths.iter().filter_map(|p| ask_battery(p)).collect();
    let system: Vec<&(u32, u32, u32, u32)> = answers.iter().filter(|a| a.0 & SHORT_TERM == 0).collect();
    if !answers.is_empty() && system.is_empty() {
        // Only a UPS: not a laptop battery, so no card.
        return Ok(BatteryReading::default());
    }
    let pick = |f: fn(&(u32, u32, u32, u32)) -> u32| total(&system.iter().map(|a| f(a)).collect::<Vec<_>>());
    Ok(BatteryReading {
        present: true,
        design_mwh: pick(|a| a.1),
        full_mwh: pick(|a| a.2),
        // Over several batteries, cycles don't add up: the highest count.
        cycles: system.iter().map(|a| a.3).max().filter(|c| *c > 0),
    })
}

/// The active plan's screen and sleep timeouts, on battery and plugged in.
pub fn timeouts() -> Timeouts {
    let Ok(now) = power::read() else {
        return Timeouts::default();
    };
    let plan = now.active_guid;
    Timeouts {
        screen_on_battery: power::read_dc(&plan, VIDEO_SUBGROUP, VIDEO_IDLE),
        screen_plugged_in: power::read_ac(&plan, VIDEO_SUBGROUP, VIDEO_IDLE),
        sleep_on_battery: power::read_dc(&plan, SLEEP_SUBGROUP, SLEEP_IDLE),
        sleep_plugged_in: power::read_ac(&plan, SLEEP_SUBGROUP, SLEEP_IDLE),
    }
}

/// The card on This PC.
pub fn card() -> BatteryCard {
    battery::card(read(), timeouts())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn several_batteries_add_up_and_a_missing_one_is_unknown() {
        assert_eq!(total(&[40_000, 20_000]), Some(60_000));
        assert_eq!(total(&[40_000, 0]), None);
        assert_eq!(total(&[]), None);
        assert_eq!(total(&[u32::MAX, 1]), None, "never wraps around");
    }

    #[test]
    fn wmi_capacities_add_up_but_cycles_take_the_highest() {
        assert_eq!(combine(&[Some(300), Some(300)], Over::Max), Some(300), "two batteries at 300 cycles aren't 600");
        assert_eq!(combine(&[Some(120), Some(300)], Over::Max), Some(300));
        assert_eq!(combine(&[Some(40_000), Some(20_000)], Over::Sum), Some(60_000));
        assert_eq!(combine(&[Some(40_000), None], Over::Sum), None, "one battery blank: Couldn't verify");
        assert_eq!(combine(&[Some(5), Some(0)], Over::Max), None, "0 is not reported");
        assert_eq!(combine(&[], Over::Max), None);
        assert_eq!(combine(&[Some(u64::from(u32::MAX)), Some(1)], Over::Sum), None, "never wraps around");
    }

    /// Reads this PC's battery. Only reads, so it's safe to run, but it
    /// needs a real PC: `cargo test -- --ignored battery_reads_this_pc`.
    #[test]
    #[ignore]
    fn battery_reads_this_pc() {
        let c = card();
        println!("{c:#?}");
    }
}
