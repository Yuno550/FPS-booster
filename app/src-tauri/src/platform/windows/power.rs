//! Power plans, through Windows' own `powercfg` tool, like the script.
//! There's no simple registry switch for this, and powercfg is the
//! supported way to change plans.

use std::ffi::c_void;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use frameforge_core::model::{PowerPlan, PowerReading};
use frameforge_core::parse;

use super::sys::Guid;

/// Stops a black console window from flashing up each time we run powercfg.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// powercfg by full path, so a planted powercfg.exe elsewhere on PATH or in
/// the app's folder is never run.
fn powercfg_exe() -> PathBuf {
    super::sys::system32().join("powercfg.exe")
}

fn powercfg(args: &[&str]) -> Result<String, String> {
    // powercfg /hibernate can take a while to delete or make hiberfil.sys.
    let out = super::sys::output_within(
        super::sys::plain_env(&mut Command::new(powercfg_exe()))
            .args(args)
            .creation_flags(CREATE_NO_WINDOW),
        Duration::from_secs(30),
    )
    .map_err(|e| format!("powercfg didn't start: {e}"))?
    .ok_or_else(|| format!("powercfg {} took too long to answer", args.join(" ")))?;
    if !out.status.success() {
        return Err(format!("powercfg {} failed", args.join(" ")));
    }
    // powercfg prints in the OEM code page, so plan names with letters
    // like é or ö read right.
    Ok(super::sys::from_oem(&out.stdout))
}

pub fn read() -> Result<PowerReading, String> {
    let plans = parse::parse_power_list(&powercfg(&["/list"])?);
    let active_guid = parse::parse_active_scheme(&powercfg(&["/getactivescheme"])?).ok_or("no active power plan found")?;
    Ok(PowerReading { plans, active_guid })
}

/// Switches plans, then asks Windows which plan is on, so a switch that
/// didn't take is never reported as done. Only takes a GUID we parsed
/// ourselves, never free text.
pub fn set_active(plan: &PowerPlan) -> Result<(), String> {
    let guid = parse::find_guid(&plan.guid).ok_or("not a power plan id")?;
    powercfg(&["/setactive", &guid])?;
    let now = read()?.active_guid;
    if now.eq_ignore_ascii_case(&guid) {
        Ok(())
    } else {
        Err(format!("Windows didn't switch to the {} power plan", plan.name))
    }
}

/// Turns hibernation on or off with `powercfg /hibernate on|off` (needs
/// administrator). Off makes Windows delete hiberfil.sys; on makes it again
/// with the file type and size settings Windows kept. The caller reads it
/// back from Windows; powercfg's own text is never trusted for that.
pub fn set_hibernate(on: bool) -> Result<(), String> {
    powercfg(&["/hibernate", if on { "on" } else { "off" }]).map(|_| ())
}

/// Windows' own plans, which TweakHawk never deletes (Power saver,
/// Balanced, High performance and the Ultimate Performance template).
const BUILT_IN_PLANS: [&str; 4] = [
    "a1841308-3541-4fab-bc81-f71556f20b4a",
    parse::BALANCED_GUID,
    parse::HIGH_PERF_GUID,
    parse::ULTIMATE_GUID,
];

/// Adds a copy of Windows' hidden Ultimate Performance plan with
/// `powercfg /duplicatescheme` and gives back the new plan. The new id is
/// the one that wasn't in the list before and is in it after, so powercfg's
/// own text is never the only word on it.
pub fn duplicate_ultimate() -> Result<PowerPlan, String> {
    let before = read()?.plans;
    let out = powercfg(&["/duplicatescheme", parse::ULTIMATE_GUID])
        .map_err(|_| "Windows doesn't offer the Ultimate Performance plan on this PC".to_string())?;
    let after = read()?.plans;
    let new = parse::find_guid(&out).ok_or("Windows didn't say which plan it added")?;
    let is_new = !before.iter().any(|p| p.guid.eq_ignore_ascii_case(&new));
    let plan = after.into_iter().find(|p| p.guid.eq_ignore_ascii_case(&new)).filter(|_| is_new);
    let mut plan = plan.ok_or_else(|| "Windows didn't list the added plan".to_string())?;
    // On non-English Windows the copy gets a translated name ("Ultimative
    // Leistung"). The scan, the power fix, Game mode and the script all know
    // an Ultimate copy by "Ultimate" in its name, so without this the copy
    // TweakHawk just switched on reads as a slow plan next scan and the power
    // fix offers to switch away from it. Renaming is best effort and only
    // ever touches the copy this fix just made; Undo finds it by its GUID.
    if !plan.name.to_lowercase().contains("ultimate") {
        const NAME: &str = "Ultimate Performance - TweakHawk";
        let renamed = powercfg(&["/changename", &new, NAME]).is_ok()
            && read().is_ok_and(|now| now.plans.iter().any(|p| p.guid.eq_ignore_ascii_case(&new) && p.name == NAME));
        if renamed {
            plan.name = NAME.into();
        }
    }
    Ok(plan)
}

/// Deletes one plan TweakHawk added, then reads the list back. Never one of
/// Windows' own plans, and never the plan in use (Windows refuses that too).
pub fn delete_plan(guid: &str) -> Result<(), String> {
    let guid = parse::find_guid(guid).ok_or("not a power plan id")?;
    if BUILT_IN_PLANS.iter().any(|b| b.eq_ignore_ascii_case(&guid)) {
        return Err("that's one of Windows' own power plans, so TweakHawk leaves it".into());
    }
    if read()?.active_guid.eq_ignore_ascii_case(&guid) {
        return Err("that power plan is in use, so it wasn't deleted".into());
    }
    powercfg(&["/delete", &guid])?;
    if read()?.plans.iter().any(|p| p.guid.eq_ignore_ascii_case(&guid)) {
        return Err("Windows still lists the added power plan".into());
    }
    Ok(())
}

// --- One setting inside a plan (USB selective suspend, Wi-Fi, screen off) --
// Windows' own power API, so nothing depends on powercfg's translated text.
// AC is plugged in, DC is on battery: the same settings powercfg's
// /setacvalueindex and /setdcvalueindex change.
// https://learn.microsoft.com/en-us/windows/win32/api/powersetting/nf-powersetting-powerreaddcvalueindex
// https://learn.microsoft.com/en-us/windows/win32/api/powersetting/nf-powersetting-powerwritedcvalueindex
// https://learn.microsoft.com/en-us/windows-hardware/design/device-experiences/powercfg-command-line-options

#[link(name = "powrprof")]
extern "system" {
    fn PowerReadACValueIndex(root: *mut c_void, scheme: *const Guid, sub: *const Guid, setting: *const Guid, value: *mut u32) -> u32;
    fn PowerWriteACValueIndex(root: *mut c_void, scheme: *const Guid, sub: *const Guid, setting: *const Guid, value: u32) -> u32;
    fn PowerReadDCValueIndex(root: *mut c_void, scheme: *const Guid, sub: *const Guid, setting: *const Guid, value: *mut u32) -> u32;
    fn PowerWriteDCValueIndex(root: *mut c_void, scheme: *const Guid, sub: *const Guid, setting: *const Guid, value: u32) -> u32;
    fn PowerSetActiveScheme(root: *mut c_void, scheme: *const Guid) -> u32;
}

// --- Hibernation and uptime (read only) -------------------------------------

#[link(name = "powrprof")]
extern "system" {
    /// Fills SYSTEM_POWER_CAPABILITIES. Returns non-zero when it worked.
    fn GetPwrCapabilities(caps: *mut c_void) -> u8;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetTickCount64() -> u64;
}

/// Whether Windows can hibernate and has a hibernation file, which Fast
/// Startup needs (SystemS4 and HiberFilePresent). None if Windows won't say.
pub fn hiber_file() -> Option<bool> {
    // SYSTEM_POWER_CAPABILITIES is 76 bytes. A larger buffer, aligned for
    // its numbers, is always safe, and only two of its first bytes are read:
    // SystemS4 (byte 6) and HiberFilePresent (byte 8), both BOOLEANs.
    let mut buf = [0u32; 32];
    let ok = unsafe { GetPwrCapabilities(buf.as_mut_ptr().cast()) };
    if ok == 0 {
        return None;
    }
    let bytes: Vec<u8> = buf.iter().flat_map(|w| w.to_ne_bytes()).collect();
    Some(bytes[6] != 0 && bytes[8] != 0)
}

/// Milliseconds since Windows last started. Shut down with Fast Startup on
/// doesn't reset it.
pub fn uptime_ms() -> Option<u64> {
    Some(unsafe { GetTickCount64() })
}

fn guid(text: &str) -> Option<Guid> {
    let (data1, data2, data3, data4) = parse::guid_parts(text)?;
    Some(Guid { data1, data2, data3, data4 })
}

/// One setting of a power plan, plugged in. None if Windows won't say.
pub fn read_ac(scheme: &str, sub: &str, setting: &str) -> Option<u32> {
    read_value(scheme, sub, setting, false)
}

/// One setting of a power plan, on battery. None if Windows won't say.
pub fn read_dc(scheme: &str, sub: &str, setting: &str) -> Option<u32> {
    read_value(scheme, sub, setting, true)
}

fn read_value(scheme: &str, sub: &str, setting: &str, on_battery: bool) -> Option<u32> {
    let (s, g, t) = (guid(scheme)?, guid(sub)?, guid(setting)?);
    let mut value = 0u32;
    // Safe: three GUIDs we built and one number for Windows to fill in.
    let rc = unsafe {
        if on_battery {
            PowerReadDCValueIndex(std::ptr::null_mut(), &s, &g, &t, &mut value)
        } else {
            PowerReadACValueIndex(std::ptr::null_mut(), &s, &g, &t, &mut value)
        }
    };
    (rc == 0).then_some(value)
}

/// Writes one setting of a power plan, plugged in, makes Windows use it now
/// when that plan is the one in use, and reads it back.
pub fn write_ac(scheme: &str, sub: &str, setting: &str, value: u32) -> Result<(), String> {
    write_value(scheme, sub, setting, value, false)
}

/// Writes one setting of a power plan, on battery, the same way. The
/// plugged-in value is never touched.
pub fn write_dc(scheme: &str, sub: &str, setting: &str, value: u32) -> Result<(), String> {
    write_value(scheme, sub, setting, value, true)
}

fn write_value(scheme: &str, sub: &str, setting: &str, value: u32, on_battery: bool) -> Result<(), String> {
    let (Some(s), Some(g), Some(t)) = (guid(scheme), guid(sub), guid(setting)) else {
        return Err("not a power setting id".into());
    };
    // Safe: three GUIDs we built and a plain number.
    let rc = unsafe {
        if on_battery {
            PowerWriteDCValueIndex(std::ptr::null_mut(), &s, &g, &t, value)
        } else {
            PowerWriteACValueIndex(std::ptr::null_mut(), &s, &g, &t, value)
        }
    };
    match rc {
        0 => {}
        5 => return Err("Windows said no to changing the power plan. Try running TweakHawk as administrator.".into()),
        n => return Err(format!("Windows refused the power plan change (error {n})")),
    }
    // A plan's new values are only used once the plan is switched on again.
    if read().is_ok_and(|now| now.active_guid.eq_ignore_ascii_case(scheme)) {
        let rc = unsafe { PowerSetActiveScheme(std::ptr::null_mut(), &s) };
        if rc != 0 {
            return Err(format!("the setting was saved, but Windows didn't start using it (error {rc})"));
        }
    }
    match read_value(scheme, sub, setting, on_battery) {
        Some(now) if now == value => Ok(()),
        Some(now) => Err(format!("Windows still shows {now}")),
        None => Err("Windows wouldn't say whether it took".into()),
    }
}
