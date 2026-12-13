//! The Wake-cause explainer's Windows side: runs `powercfg /lastwake` and
//! `powercfg /devicequery wake_armed` by full path under System32. Both
//! commands work without administrator rights and never change settings.
//! All parsing and plain-word explanations live in `core/src/wake.rs`.

use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use frameforge_core::wake::{self, WakeCard};

/// Stops a console window from flashing up when reading powercfg.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Full path to Windows' own powercfg.exe so a planted binary on PATH is never run.
fn powercfg_exe() -> PathBuf {
    super::sys::system32().join("powercfg.exe")
}

fn run_powercfg(args: &[&str]) -> Result<String, String> {
    let out = super::sys::output_within(
        super::sys::plain_env(&mut Command::new(powercfg_exe()))
            .args(args)
            .creation_flags(CREATE_NO_WINDOW),
        Duration::from_secs(10),
    )
    .map_err(|e| format!("powercfg didn't start: {e}"))?
    .ok_or_else(|| format!("powercfg {} took too long to answer", args.join(" ")))?;
    if !out.status.success() {
        return Err(format!("powercfg {} failed", args.join(" ")));
    }
    Ok(super::sys::from_oem(&out.stdout))
}

/// Reads the last wake source and wake-armed devices on this PC. Only reads.
pub fn card() -> WakeCard {
    let last_wake = run_powercfg(&["/lastwake"]);
    let wake_armed = run_powercfg(&["/devicequery", "wake_armed"]);
    wake::card(last_wake, wake_armed)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reads this PC's wake info. Strictly read-only, needs a real Windows PC:
    /// `cargo test -- --ignored wake_reads_this_pc`.
    #[test]
    #[ignore]
    fn wake_reads_this_pc() {
        let c = card();
        println!("{c:#?}");
    }
}
