//! Power plans, through Windows' own `powercfg` tool, like the script.
//! There's no simple registry switch for this, and powercfg is the
//! supported way to change plans.

use std::ffi::c_void;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;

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
    let out = super::sys::plain_env(&mut Command::new(powercfg_exe()))
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("powercfg didn't start: {e}"))?;
    if !out.status.success() {
        return Err(format!("powercfg {} failed", args.join(" ")));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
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

// --- One setting inside a plan (USB selective suspend) ----------------------
// Windows' own power API, so nothing depends on powercfg's translated text.

#[link(name = "powrprof")]
extern "system" {
    fn PowerReadACValueIndex(root: *mut c_void, scheme: *const Guid, sub: *const Guid, setting: *const Guid, value: *mut u32) -> u32;
    fn PowerWriteACValueIndex(root: *mut c_void, scheme: *const Guid, sub: *const Guid, setting: *const Guid, value: u32) -> u32;
    fn PowerSetActiveScheme(root: *mut c_void, scheme: *const Guid) -> u32;
}

fn guid(text: &str) -> Option<Guid> {
    let (data1, data2, data3, data4) = parse::guid_parts(text)?;
    Some(Guid { data1, data2, data3, data4 })
}

/// One setting of a power plan, plugged in. None if Windows won't say.
pub fn read_ac(scheme: &str, sub: &str, setting: &str) -> Option<u32> {
    let (s, g, t) = (guid(scheme)?, guid(sub)?, guid(setting)?);
    let mut value = 0u32;
    let rc = unsafe { PowerReadACValueIndex(std::ptr::null_mut(), &s, &g, &t, &mut value) };
    (rc == 0).then_some(value)
}

/// Writes one setting of a power plan, plugged in, makes Windows use it now
/// when that plan is the one in use, and reads it back.
pub fn write_ac(scheme: &str, sub: &str, setting: &str, value: u32) -> Result<(), String> {
    let (Some(s), Some(g), Some(t)) = (guid(scheme), guid(sub), guid(setting)) else {
        return Err("not a power setting id".into());
    };
    match unsafe { PowerWriteACValueIndex(std::ptr::null_mut(), &s, &g, &t, value) } {
        0 => {}
        5 => return Err("Windows said no to changing the power plan. Try running FrameForge as administrator.".into()),
        n => return Err(format!("Windows refused the power plan change (error {n})")),
    }
    // A plan's new values are only used once the plan is switched on again.
    if read().is_ok_and(|now| now.active_guid.eq_ignore_ascii_case(scheme)) {
        let rc = unsafe { PowerSetActiveScheme(std::ptr::null_mut(), &s) };
        if rc != 0 {
            return Err(format!("the setting was saved, but Windows didn't start using it (error {rc})"));
        }
    }
    match read_ac(scheme, sub, setting) {
        Some(now) if now == value => Ok(()),
        Some(now) => Err(format!("Windows still shows {now}")),
        None => Err("Windows wouldn't say whether it took".into()),
    }
}
