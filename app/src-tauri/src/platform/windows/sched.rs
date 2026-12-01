//! Other companies' scheduled tasks, read with Windows PowerShell's
//! Get-ScheduledTask. Only reads: nothing is paused, changed or removed.
//! Windows' own tasks (under \Microsoft\) are left out here, and
//! core/src/tasks.rs keeps only updaters it knows by name.

use std::io::Read;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use frameforge_core::tasks::{self, ScheduledTask, MAX_LIST_BYTES};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// Get-ScheduledTask takes a few seconds on a PC with many tasks.
const TIMEOUT: Duration = Duration::from_secs(20);

/// One line per task: path, name, state, the first action's program, and
/// what starts it, split by tabs.
const LIST: &str = r#"$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
Get-ScheduledTask | Where-Object { $_.TaskPath -notlike '\Microsoft\*' } | ForEach-Object {
  $a = @($_.Actions | Where-Object { $_.Execute }) | Select-Object -First 1
  $t = (@($_.Triggers) | Where-Object { $_ } | ForEach-Object { $_.CimClass.CimClassName -replace '^MSFT_Task', '' -replace 'Trigger$', '' }) -join ','
  $exe = if ($a) { [string]$a.Execute } else { '' }
  "{0}`t{1}`t{2}`t{3}`t{4}" -f $_.TaskPath, $_.TaskName, $_.State, $exe, $t
}"#;

/// The tasks, or why they couldn't be read.
pub fn read() -> Result<Vec<ScheduledTask>, String> {
    let mut child = super::sys::plain_env(&mut Command::new(super::restore::powershell()))
        .args(["-NoProfile", "-NonInteractive", "-Command", LIST])
        // PowerShell 7 points this at its own modules, which Windows
        // PowerShell can't load.
        .env_remove("PSModulePath")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("Windows PowerShell didn't start: {e}"))?;
    let mut out = child.stdout.take().ok_or("no output from Windows PowerShell")?;
    // Read on another thread, so a long list can't fill the pipe and stall.
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = (&mut out).take(MAX_LIST_BYTES as u64 + 1).read_to_end(&mut bytes);
        bytes
    });
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) if started.elapsed() < TIMEOUT => std::thread::sleep(Duration::from_millis(100)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Task Scheduler took too long to answer".into());
            }
            Err(e) => return Err(format!("Windows PowerShell stopped: {e}")),
        }
    };
    let bytes = reader.join().map_err(|_| "couldn't read Task Scheduler's list".to_string())?;
    if !status.success() {
        return Err("Task Scheduler didn't give its list".into());
    }
    if bytes.len() > MAX_LIST_BYTES {
        return Err("Task Scheduler's list was too long to read".into());
    }
    let text = String::from_utf8_lossy(&bytes);
    Ok(tasks::parse(text.trim_start_matches('\u{feff}')))
}
