//! The optional USB hub fix: Device Manager's "Allow the computer to turn
//! off this device to save power" box on the USB hubs a mouse, keyboard or
//! wireless receiver is on. Desktops only. Writes go through WMI's own
//! MSPower_DeviceEnable class (never the Enum registry keys), only for hubs
//! Windows lists as USB hubs right now, and each one is read back.

use std::io::Read;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use frameforge_core::model::SettingState;
use frameforge_core::usb::{self, HubPower, PowerRow};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// How long WMI gets to change the hubs before TweakHawk gives up.
const TIMEOUT: Duration = Duration::from_secs(60);

/// The fixed script. The hub names come in an environment variable and are
/// compared as text, never run. CimCmdlets is loaded by full path from
/// Windows PowerShell's own folder, so nothing in your Documents folder can
/// stand in for it while it runs as administrator. A hub that isn't listed
/// exactly once stops it before anything is written.
const SCRIPT: &str = "$ErrorActionPreference = 'Stop'; \
    Import-Module ($PSHOME + '\\Modules\\CimCmdlets\\CimCmdlets.psd1'); \
    $want = ($env:TWEAKHAWK_HUB_ENABLE -eq '1'); \
    $names = @($env:TWEAKHAWK_HUBS -split ';' | Where-Object { $_ }); \
    $all = @(CimCmdlets\\Get-CimInstance -Namespace 'root\\wmi' -ClassName 'MSPower_DeviceEnable'); \
    $rows = foreach ($n in $names) { \
      $m = @($all | Where-Object { $_.InstanceName -eq $n }); \
      if ($m.Count -ne 1) { throw ('Windows lists no power setting for ' + $n) }; \
      $m[0] \
    }; \
    foreach ($r in @($rows)) { CimCmdlets\\Set-CimInstance -InputObject $r -Property @{ Enable = $want } }; \
    'DONE'";

/// Ticks (`true`) or unticks the box on each hub, by its WMI instance name.
fn set_enable(instances: &[&str], enable: bool) -> Result<(), String> {
    if instances.is_empty() || !instances.iter().all(|i| usb::hub_instance_ok(i)) {
        return Err("that isn't a USB hub TweakHawk changes, so it was left alone".into());
    }
    let mut child = super::sys::plain_env(&mut Command::new(super::restore::powershell()))
        .args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT])
        .env("TWEAKHAWK_HUBS", instances.join(";"))
        .env("TWEAKHAWK_HUB_ENABLE", if enable { "1" } else { "0" })
        // So PowerShell 7's module folders don't stop Windows PowerShell
        // loading its own.
        .env_remove("PSModulePath")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("Windows PowerShell didn't start: {e}"))?;
    // Read both on other threads, so a full pipe can't stall the script.
    let read_all = |pipe: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            if let Some(mut p) = pipe {
                let _ = p.by_ref().take(64 * 1024).read_to_end(&mut bytes);
            }
            bytes
        })
    };
    let stdout = read_all(child.stdout.take().map(|p| Box::new(p) as Box<dyn Read + Send>));
    let stderr = read_all(child.stderr.take().map(|p| Box::new(p) as Box<dyn Read + Send>));
    // WMI can hang. Without a limit, Apply and Undo would stay busy until
    // TweakHawk restarts. The backup is already saved, so Undo still works.
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) if started.elapsed() < TIMEOUT => std::thread::sleep(Duration::from_millis(100)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Windows took too long to change the hub's power setting. Undo all can put back any hub it did change".into());
            }
            Err(e) => return Err(format!("Windows PowerShell stopped: {e}")),
        }
    };
    let out_bytes = stdout.join().unwrap_or_default();
    let err_bytes = stderr.join().unwrap_or_default();
    if status.success() && String::from_utf8_lossy(&out_bytes).contains("DONE") {
        return Ok(());
    }
    let why = String::from_utf8_lossy(&err_bytes)
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("no reason given")
        .chars()
        .take(200)
        .collect::<String>();
    Err(format!("Windows didn't change the hub's power setting ({why})"))
}

/// "a", "a and b", "a, b and c".
fn join_and(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// What WMI shows now for one instance: Some(true) is ticked.
fn enabled_now(rows: &[PowerRow], instance: &str) -> Option<bool> {
    let mut found = rows.iter().filter(|r| r.instance.eq_ignore_ascii_case(instance));
    let row = found.next()?;
    if found.next().is_some() {
        return None;
    }
    row.enable
}

/// The hubs each USB mouse, keyboard or receiver is on, read again now.
fn hubs_now() -> Result<(Vec<usb::Node>, Vec<HubPower>), String> {
    let nodes = super::usb::tree()?;
    let report = usb::report(&nodes);
    let hubs = super::usb::hub_power(&nodes, &report);
    Ok((nodes, hubs))
}

fn is_desktop() -> bool {
    let wmi = super::wmi_reads::connect(None).ok();
    let reading = frameforge_core::device::DeviceReading {
        chassis_types: wmi.as_ref().map(super::wmi_reads::chassis_types).unwrap_or_default(),
        has_battery: wmi.as_ref().map(super::wmi_reads::has_battery).unwrap_or(true),
        power: None,
    };
    !reading.has_battery && frameforge_core::device::is_known_desktop(&reading)
}

/// The fix. Ok(None) means nothing needed changing (Windows already keeps
/// these hubs awake); the caller words that as unchanged.
pub(super) fn fix(backup: &mut frameforge_core::backup::Backup, admin: bool) -> Result<Option<String>, String> {
    // Read again here, not taken from the scan: the same desktop rule the
    // check used to offer it. Laptops keep it, for battery and Modern Standby.
    if !is_desktop() {
        return Err("Windows doesn't say this PC is a desktop, so the USB hubs were left as they are. Laptops use this to save battery".into());
    }
    let (nodes, hubs) = hubs_now()?;
    if hubs.is_empty() {
        return Err("Windows doesn't show a USB mouse, keyboard or receiver on a hub now, so nothing changed".into());
    }
    let targets = usb::hub_fix_targets(&hubs);
    if targets.is_empty() {
        if hubs.iter().all(|h| matches!(h.state, SettingState::Off)) {
            return Ok(None);
        }
        return Err("Windows wouldn't say whether it may turn off those hubs, so nothing changed".into());
    }
    if !admin {
        return Err("needs TweakHawk running as administrator".into());
    }
    // Every hub is checked against the live device tree before anything is
    // saved or written: a USB hub, plugged in now.
    let mut instances: Vec<&str> = Vec::new();
    for t in &targets {
        let Some(instance) = t.instance.as_deref() else { continue };
        usb::live_hub(instance, &nodes).map_err(|e| format!("{}: {e}", t.name))?;
        instances.push(instance);
    }
    // Backed up first, then written, then read back.
    let mut saved = false;
    for t in &targets {
        if let Some(instance) = t.instance.as_deref() {
            saved |= backup.record_usb_hub(instance, &t.name);
        }
    }
    if saved {
        super::files::save_backup(backup)?;
    }
    set_enable(&instances, false)?;
    let rows = super::wmi_reads::device_power_rows()?;
    let still: Vec<String> = targets
        .iter()
        .filter(|t| t.instance.as_deref().map(|i| enabled_now(&rows, i)) != Some(Some(false)))
        .map(|t| t.name.clone())
        .collect();
    if !still.is_empty() {
        return Err(format!(
            "Windows still shows power saving on for {}. Undo all can put it back as it was",
            join_and(&still)
        ));
    }
    let what = if targets.len() == 1 {
        format!("Windows won't turn off {} any more", targets[0].name)
    } else {
        format!("Windows won't turn off the {} hubs your mouse and keyboard are on any more", targets.len())
    };
    Ok(Some(format!("{what}. Undo ticks the box again.")))
}

/// Undo: ticks the box again on one saved hub, only when Windows lists it
/// as a USB hub now, and reads it back.
pub(super) fn turn_on(instance: &str) -> Result<(), String> {
    let nodes = super::usb::tree()?;
    usb::live_hub(instance, &nodes)?;
    set_enable(&[instance], true)?;
    let rows = super::wmi_reads::device_power_rows()?;
    match enabled_now(&rows, instance) {
        Some(true) => Ok(()),
        Some(false) => Err("Windows still shows the box unticked".into()),
        None => Err("Windows wouldn't say whether the box is ticked again".into()),
    }
}

/// For Settings > History: the box as Windows shows it now.
pub(super) fn now_text(instance: &str) -> String {
    match super::wmi_reads::device_power_rows().ok().and_then(|rows| enabled_now(&rows, instance)) {
        Some(true) => "Ticked (Windows may turn it off)".into(),
        Some(false) => "Unticked".into(),
        None => "Couldn't read it back".into(),
    }
}
