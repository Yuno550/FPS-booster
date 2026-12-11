//! A Windows restore point before fixes, through Windows PowerShell's own
//! Checkpoint-Computer. It's the supported way to make one, and it needs admin.
//!
//! Windows makes at most one restore point a day by default. When one already
//! exists, that's fine: the fixes still have TweakHawk's own backup and Undo.

use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// How long Windows gets to make the restore point before TweakHawk stops
/// waiting, so a stuck System Restore can't keep Apply busy for good.
const TIMEOUT: Duration = Duration::from_secs(120);

/// The fixed script. Nothing from the screens or the scan goes into it.
///
/// It runs as administrator, so it must not load anything your own account
/// can plant. Left to itself, Windows PowerShell finds Checkpoint-Computer's
/// module by looking in your Documents\WindowsPowerShell\Modules folder
/// first. So the module is loaded by full path from Windows PowerShell's own
/// folder ($PSHOME), and the command is called by its module-qualified name.
const SCRIPT: &str = "$ErrorActionPreference = 'Stop'; \
    Import-Module ($PSHOME + '\\Modules\\Microsoft.PowerShell.Management\\Microsoft.PowerShell.Management.psd1'); \
    Microsoft.PowerShell.Management\\Checkpoint-Computer -Description 'TweakHawk: before fixes' -RestorePointType MODIFY_SETTINGS \
    -WarningVariable w -WarningAction SilentlyContinue; \
    if ($w) { 'SKIPPED' } else { 'MADE' }";

/// Windows PowerShell by full path, so a planted powershell.exe elsewhere on
/// PATH is never run.
pub(super) fn powershell() -> PathBuf {
    super::sys::system32().join(r"WindowsPowerShell\v1.0\powershell.exe")
}

/// Makes the restore point. Ok holds a note for the person.
pub fn make() -> Result<String, String> {
    if !super::scan::is_admin() {
        return Err("A restore point needs TweakHawk to run as administrator. Right-click TweakHawk and pick Run as administrator, or turn off \"Make a restore point first\" in Settings.".into());
    }
    let out = super::sys::output_within(
        super::sys::plain_env(&mut Command::new(powershell()))
            .args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT])
            // So PowerShell 7's module folders don't stop Windows PowerShell
            // loading its own.
            .env_remove("PSModulePath")
            .creation_flags(CREATE_NO_WINDOW),
        TIMEOUT,
    )
    .map_err(|e| format!("Windows PowerShell didn't start: {e}"))?
    .ok_or("Windows took more than 2 minutes to make a restore point, so TweakHawk stopped waiting and no restore point was made. Try again later, or turn off \"Make a restore point first\" in Settings. TweakHawk's own backup and Undo still cover every fix.")?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    if out.status.success() && stdout.contains("MADE") {
        return Ok("Made a Windows restore point first.".into());
    }
    if out.status.success() && stdout.contains("SKIPPED") {
        return Ok("Windows already made a restore point in the last day, so it didn't make another. TweakHawk's own backup still covers these fixes.".into());
    }
    let why = String::from_utf8_lossy(&out.stderr)
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("no reason given")
        .to_string();
    if why.contains("not supported") {
        return Err("This version of Windows can't make restore points (Windows Server can't, for example). Turn off \"Make a restore point first\" in Settings. TweakHawk's own backup and Undo still cover every fix.".into());
    }
    Err(format!(
        "Windows couldn't make a restore point ({why}). System Protection may be off for your Windows drive: turn it on in Control Panel > System > System Protection, or turn off \"Make a restore point first\" in Settings."
    ))
}
