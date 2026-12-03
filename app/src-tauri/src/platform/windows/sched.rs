//! Other companies' scheduled tasks, read and changed through Task
//! Scheduler's own Schedule.Service object, from Windows PowerShell. Reading lists them. The only changes are turning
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
/// Reading Task Scheduler can take several seconds on a busy PC, and more
/// while Windows is starting up. The list took 19 seconds on GitHub's
/// Windows machine (Dec 1).
const TIMEOUT: Duration = Duration::from_secs(40);

/// One line per task: path, name, state, the first action's program, and
/// what starts it, split by tabs. Reads Task Scheduler itself (its
/// Schedule.Service object) and never opens Windows' own \Microsoft\
/// folder, which holds hundreds of tasks. Get-ScheduledTask read them all
/// and ran past the time limit on GitHub's Windows machine (Dec 1 test). A
/// folder or task that can't be read is skipped, not the whole list. The
/// state and trigger words match Get-ScheduledTask's.
const LIST: &str = r#"$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$states = @{ 0 = 'Unknown'; 1 = 'Disabled'; 2 = 'Queued'; 3 = 'Ready'; 4 = 'Running' }
$kinds = @{ 0 = 'Event'; 1 = 'Time'; 2 = 'Daily'; 3 = 'Weekly'; 4 = 'Monthly'; 5 = 'MonthlyDOW'; 6 = 'Idle'; 7 = 'Registration'; 8 = 'Boot'; 9 = 'Logon'; 11 = 'SessionStateChange' }
$svc = [Activator]::CreateInstance([type]::GetTypeFromProgID('Schedule.Service'))
$svc.Connect()
$todo = [System.Collections.Stack]::new()
$todo.Push($svc.GetFolder('\'))
while ($todo.Count -gt 0) {
  $f = $todo.Pop()
  $fp = if ($f.Path -eq '\') { '\' } else { [string]$f.Path + '\' }
  if ($fp -like '\Microsoft\*') { continue }
  try { foreach ($sub in @($f.GetFolders(0))) { $todo.Push($sub) } } catch { }
  try { $list = @($f.GetTasks(1)) } catch { continue }
  foreach ($t in $list) {
    try {
      $d = $t.Definition
      $exe = ''
      foreach ($a in @($d.Actions)) { if ($a.Type -eq 0 -and $a.Path) { $exe = [string]$a.Path; break } }
      $tr = (@($d.Triggers) | ForEach-Object { $k = $kinds[[int]$_.Type]; if ($k) { $k } else { 'Other' } }) -join ','
      $st = $states[[int]$t.State]
      if (-not $st) { $st = 'Unknown' }
      "{0}`t{1}`t{2}`t{3}`t{4}" -f $fp, [string]$t.Name, $st, $exe, $tr
    } catch { }
  }
}"#;

/// Finds one task by its exact folder and name, which come in through the
/// environment and never as part of the command, so a task's name can't
/// change what runs. Then turns it off or on, or only reads it, and says
/// its state after: "Ready", "Disabled"... or "gone". Asks Task Scheduler
/// for that one task by name, like the list does, so there's exactly one
/// answer. (The old Get-ScheduledTask version handed back its one-item list
/// unwrapped, so its "exactly one" count check failed on GitHub's Windows
/// machine, Dec 1, and the fix left the task alone.) Only "not
/// found" counts as gone; any other error, like access denied, stops here.
const ONE: &str = r#"$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$states = @{ 0 = 'Unknown'; 1 = 'Disabled'; 2 = 'Queued'; 3 = 'Ready'; 4 = 'Running' }
$p = [string]$env:FF_TASK_PATH
$n = [string]$env:FF_TASK_NAME
if (-not $p.StartsWith('\') -or -not $p.EndsWith('\') -or $n.Length -eq 0) { exit 4 }
$fp = if ($p -eq '\') { '\' } else { $p.TrimEnd('\') }
$svc = [Activator]::CreateInstance([type]::GetTypeFromProgID('Schedule.Service'))
$svc.Connect()
function Find-Task {
  try { return $svc.GetFolder($fp).GetTask($n) } catch {
    $e = $_.Exception
    while ($e.InnerException) { $e = $e.InnerException }
    if ($e.HResult -eq -2147024894 -or $e.HResult -eq -2147024893) { return $null }
    throw
  }
}
$t = Find-Task
if ($null -eq $t) { 'gone'; exit 0 }
switch ($env:FF_TASK_ACTION) {
  'off' { $t.Enabled = $false }
  'on' { $t.Enabled = $true }
  'read' { }
  default { exit 4 }
}
$t = Find-Task
if ($null -eq $t) { 'gone' } else {
  $st = $states[[int]$t.State]
  if ($st) { $st } else { 'Unknown' }
}"#;

/// Runs a script in Windows PowerShell, with a time limit and a size limit
/// on what it prints.
///
/// It can run as administrator, so the scripts above use no command that
/// Windows PowerShell loads from a module on disk (like New-Object): it
/// looks in your Documents\WindowsPowerShell\Modules folder first, where
/// any program running as you could plant one. .NET calls and the built-in
/// ForEach-Object need no module.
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
            Some(4) => "that isn't a task TweakHawk turns off or on, so it was left alone".into(),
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
        return Err("that isn't a task TweakHawk turns off or on, so it was left alone".into());
    }
    let text = run(ONE, &[("FF_TASK_PATH", path), ("FF_TASK_NAME", name), ("FF_TASK_ACTION", action)])?;
    let state = text.lines().map(str::trim).rfind(|l| !l.is_empty()).unwrap_or("").to_string();
    match state.as_str() {
        "" => Err("Task Scheduler didn't say how the task is set".into()),
        "gone" => Ok(None),
        _ => Ok(Some(state)),
    }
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
