//! Other companies' scheduled tasks, through Windows PowerShell's
//! ScheduledTasks module. Reading lists them. The only changes are turning
//! one task off that the person picked, and turning it back on for Undo:
//! nothing is ever deleted, created, run or stopped. Windows' own tasks
//! (under \Microsoft\) are left out here, and core/src/tasks.rs decides
//! which tasks may be offered.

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

/// Finds one task by its exact folder and name, which come in through the
/// environment and never as part of the command, so a task's name can't
/// change what runs. Then turns it off or on, or only reads it, and says
/// its state after: "Ready", "Disabled"... or "gone".
const ONE: &str = r#"$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$p = [string]$env:FF_TASK_PATH
$n = [string]$env:FF_TASK_NAME
function Find-Task { @(Get-ScheduledTask -TaskPath $p -ErrorAction SilentlyContinue | Where-Object { $_.TaskPath -eq $p -and $_.TaskName -eq $n }) }
$found = Find-Task
if ($found.Count -eq 0) { 'gone'; exit 0 }
if ($found.Count -ne 1) { exit 3 }
switch ($env:FF_TASK_ACTION) {
  'off' { $null = $found[0] | Disable-ScheduledTask }
  'on' { $null = $found[0] | Enable-ScheduledTask }
  'read' { }
  default { exit 4 }
}
$now = Find-Task
if ($now.Count -eq 0) { 'gone' } else { [string]$now[0].State }"#;

/// Runs a script in Windows PowerShell, with a time limit and a size limit
/// on what it prints.
fn run(script: &str, env: &[(&str, &str)]) -> Result<String, String> {
    let mut cmd = Command::new(super::restore::powershell());
    super::sys::plain_env(&mut cmd);
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", script])
        // PowerShell 7 points this at its own modules, which Windows
        // PowerShell can't load.
        .env_remove("PSModulePath")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW);
    for (k, v) in env {
        cmd.env(k, v);
    }
    let mut child = cmd.spawn().map_err(|e| format!("Windows PowerShell didn't start: {e}"))?;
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
    let bytes = reader.join().map_err(|_| "couldn't read Task Scheduler's answer".to_string())?;
    if !status.success() {
        return Err(match status.code() {
            Some(3) => "Task Scheduler has more than one task by that name, so it was left alone".into(),
            _ => "Task Scheduler didn't answer".into(),
        });
    }
    if bytes.len() > MAX_LIST_BYTES {
        return Err("Task Scheduler's list was too long to read".into());
    }
    Ok(String::from_utf8_lossy(&bytes).trim_start_matches('\u{feff}').to_string())
}

/// The tasks, or why they couldn't be read.
pub fn read() -> Result<Vec<ScheduledTask>, String> {
    run(LIST, &[]).map(|text| tasks::parse(&text))
}

/// What one task's state is after `action` ("off", "on" or "read"):
/// Some("Ready"), Some("Disabled")..., or None when the task is gone.
/// Only a folder and name core's `split_task_id` accepts get this far.
fn one(path: &str, name: &str, action: &str) -> Result<Option<String>, String> {
    let full = format!("{path}{name}");
    if tasks::split_task_id(&full) != Some((path, name)) {
        return Err("that isn't a task FrameForge turns off or on, so it was left alone".into());
    }
    let text = run(ONE, &[("FF_TASK_PATH", path), ("FF_TASK_NAME", name), ("FF_TASK_ACTION", action)])?;
    let state = text.lines().map(str::trim).rfind(|l| !l.is_empty()).unwrap_or("").to_string();
    match state.as_str() {
        "" => Err("Task Scheduler didn't say how the task is set".into()),
        "gone" => Ok(None),
        _ => Ok(Some(state)),
    }
}

/// The task's state now, without changing it.
pub fn state_of(path: &str, name: &str) -> Result<Option<String>, String> {
    one(path, name, "read")
}

/// Turns the task off, then reads it back: Ok only when Task Scheduler
/// shows it Disabled.
pub fn turn_off(path: &str, name: &str) -> Result<(), String> {
    match one(path, name, "off")? {
        Some(s) if s.eq_ignore_ascii_case("disabled") => Ok(()),
        Some(s) => Err(format!("Task Scheduler still shows it as {s}")),
        None => Err("the task is gone".into()),
    }
}

/// Turns the task back on, then reads it back. Ok(false) when the task
/// isn't on this PC any more (its app was removed), so there's nothing to
/// put back.
pub fn turn_on(path: &str, name: &str) -> Result<bool, String> {
    match one(path, name, "on")? {
        Some(s) if s.eq_ignore_ascii_case("disabled") => Err("Task Scheduler still shows it as off".into()),
        Some(_) => Ok(true),
        None => Ok(false),
    }
}
