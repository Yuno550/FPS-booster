//! Power plans, through Windows' own `powercfg` tool, like the script.
//! There's no simple registry switch for this, and powercfg is the
//! supported way to change plans.

use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;

use frameforge_core::model::{PowerPlan, PowerReading};
use frameforge_core::parse;

/// Stops a black console window from flashing up each time we run powercfg.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// powercfg by full path, so a planted powercfg.exe elsewhere on PATH or in
/// the app's folder is never run.
fn powercfg_exe() -> PathBuf {
    let root = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    root.join(r"System32\powercfg.exe")
}

fn powercfg(args: &[&str]) -> Result<String, String> {
    let out = Command::new(powercfg_exe())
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
