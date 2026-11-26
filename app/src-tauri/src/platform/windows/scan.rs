//! The scan: reads everything `Invoke-Scan` read, and changes nothing.
//! Each part handles its own errors, so one failure never stops the rest.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use frameforge_core::model::{MediaType, Readings, RegReading, StartupItem};
use frameforge_core::temp;

use wmi::WMIConnection;

use super::{display, files, pcie, power, presets, registry as reg, wmi_reads};

// Registry places, written the script's way (shared with the core).
pub use frameforge_core::paths::*;

/// The apps installed for this user, one subkey per app package.
const APP_PACKAGES: &str = r"HKCU:\Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages";

/// Whether the Xbox Game Bar app is installed. Read only.
pub fn game_bar_installed() -> Option<bool> {
    let names = reg::subkey_names(APP_PACKAGES)?;
    Some(names.iter().any(|n| n.to_ascii_lowercase().starts_with("microsoft.xboxgamingoverlay_")))
}
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";

/// Are we running as administrator? Asks Windows directly.
pub fn is_admin() -> bool {
    // `extern` tells Rust about a function inside a Windows file (shell32.dll).
    // Calling it is `unsafe` because Rust can't check foreign code, but this
    // one takes nothing and returns a number, so there's nothing to get wrong.
    #[link(name = "shell32")]
    extern "system" {
        fn IsUserAnAdmin() -> i32;
    }
    unsafe { IsUserAnAdmin() != 0 }
}

pub fn windows_build() -> u32 {
    reg::read_text(r"HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion", "CurrentBuildNumber")
        .and_then(|b| b.trim().parse().ok())
        .unwrap_or(0)
}

/// Every app that starts with Windows: the three "Run" lists in the registry
/// and the two Startup folders. Same places Task Manager's Startup tab shows.
pub fn startup_items() -> Result<Vec<StartupItem>, String> {
    let mut items = Vec::new();
    let runs = [
        (
            false,
            r"HKCU:\Software\Microsoft\Windows\CurrentVersion\Run",
            format!(r"HKCU:\{APPROVED}\Run"),
        ),
        (
            true,
            r"HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Run",
            format!(r"HKLM:\{APPROVED}\Run"),
        ),
        (
            true,
            r"HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run",
            format!(r"HKLM:\{APPROVED}\Run32"),
        ),
    ];
    for (machine, run, approved) in runs {
        for (name, command) in reg::values_as_text(run) {
            items.push(StartupItem {
                name,
                command,
                machine,
                approved_key: approved.clone(),
                approved_bytes: None,
            });
        }
    }

    let folders = [
        (
            false,
            std::env::var("APPDATA")
                .ok()
                .map(|a| PathBuf::from(a).join(r"Microsoft\Windows\Start Menu\Programs\Startup")),
        ),
        (
            true,
            std::env::var("ProgramData")
                .ok()
                .map(|p| PathBuf::from(p).join(r"Microsoft\Windows\Start Menu\Programs\StartUp")),
        ),
    ];
    for (machine, folder) in folders {
        let Some(folder) = folder else { continue };
        let Ok(entries) = std::fs::read_dir(&folder) else { continue };
        let approved = format!(r"{}:\{APPROVED}\StartupFolder", if machine { "HKLM" } else { "HKCU" });
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.eq_ignore_ascii_case("desktop.ini") || !entry.path().is_file() {
                continue;
            }
            items.push(StartupItem {
                command: entry.path().display().to_string(),
                name,
                machine,
                approved_key: approved.clone(),
                approved_bytes: None,
            });
        }
    }

    // Read each app's on/off switch.
    for item in &mut items {
        item.approved_bytes = reg::read_bytes(&item.approved_key, &item.name);
    }
    Ok(items)
}

/// Your own temp folder, only if it passes every safety check.
pub fn safe_temp_root() -> Option<PathBuf> {
    safe_local_root("Temp")
}

/// The shader cache folders (see `temp::SHADER_CACHES`) that exist and pass
/// the same safety check as the temp folder.
pub fn shader_cache_roots() -> Vec<PathBuf> {
    temp::SHADER_CACHES.iter().filter_map(|sub| safe_local_root(sub)).collect()
}

/// Bytes of shader cache files older than a day. None when no cache folder
/// passed the safety check.
fn shader_cache_bytes() -> Option<u64> {
    let roots = shader_cache_roots();
    (!roots.is_empty()).then(|| {
        roots
            .iter()
            .flat_map(|r| temp::old_files(r, temp::default_cutoff()))
            .map(|(_, size)| size)
            .sum()
    })
}

/// One folder under your app data folder, after the safety checks in
/// `temp::safe_local_root`. None if it's missing or fails any of them.
fn safe_local_root(sub: &str) -> Option<PathBuf> {
    // Both asked of Windows itself, not read from the LOCALAPPDATA and
    // USERPROFILE settings, which any program you run can change for you.
    // Your profile folder comes from the PC's own list of profiles.
    let local = super::sys::known_folder(&super::sys::FOLDERID_LOCAL_APP_DATA)?;
    let profile = super::sys::known_folder(&super::sys::FOLDERID_PROFILE)?;
    let folder = local.join(sub);
    // canonicalize follows a junction to wherever it points, so first look
    // at the Temp folder itself. Unreadable counts as a link: refuse.
    let root_is_link = std::fs::symlink_metadata(&folder).map(|m| temp::is_link(&m)).unwrap_or(true);
    // canonicalize = the real full path on disk, with any short "NAME~1" bits expanded.
    let local_resolved = std::fs::canonicalize(&local).ok()?;
    let profile_resolved = std::fs::canonicalize(&profile).ok()?;
    let resolved = std::fs::canonicalize(&folder).ok()?;
    temp::safe_local_root(
        &local_resolved.to_string_lossy(),
        &profile_resolved.to_string_lossy(),
        &resolved.to_string_lossy(),
        root_is_link,
        sub,
    )
    .map(PathBuf::from)
}

fn temp_bytes() -> Result<Option<u64>, String> {
    Ok(safe_temp_root().map(|root| temp::old_files(&root, temp::default_cutoff()).iter().map(|(_, size)| size).sum()))
}

/// Plugged in or on battery, and whether battery saver is on.
/// None on a PC with no battery, or when Windows doesn't know.
pub fn power_source() -> Option<frameforge_core::device::PowerSource> {
    let mut st = super::sys::PowerStatus::default();
    if unsafe { super::sys::GetSystemPowerStatus(&mut st) } == 0 || st.battery_flag == 128 || st.ac_line_status == 255 {
        return None;
    }
    Some(frameforge_core::device::PowerSource {
        on_battery: st.ac_line_status == 0,
        percent: (st.battery_life_percent <= 100).then_some(st.battery_life_percent),
        saver_on: st.system_status_flag & 1 != 0,
    })
}

/// The CPU's name from the registry, without waiting for WMI. Used by the
/// fixes, which only need to know if it's a Ryzen X3D chip.
pub fn cpu_name_quick() -> String {
    reg::read_text(r"HKLM:\HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString").unwrap_or_default()
}

/// AMD's two-part X3D chips need Windows' Balanced plan and Game Bar.
pub fn is_x3d() -> bool {
    frameforge_core::hw::is_dual_ccd_x3d(&cpu_name_quick())
}

/// Runs one WMI reading, or passes on the error if WMI didn't open.
fn with_wmi<T>(wmi: &Result<WMIConnection, String>, read: impl FnOnce(&WMIConnection) -> Result<T, String>) -> Result<T, String> {
    match wmi {
        Ok(conn) => read(conn),
        Err(e) => Err(e.clone()),
    }
}

/// Reads the whole PC. Takes a few seconds (the CPU check waits 2 seconds).
pub fn read_all() -> Readings {
    let today_days = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() / 86_400)
        .unwrap_or(0) as i64;
    let cores = std::thread::available_parallelism().map(|n| n.get() as u32).unwrap_or(4);
    let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
    let media = wmi_reads::drive_media(&drive);
    let admin = is_admin();

    let wmi = wmi_reads::connect(None);
    let gpus = with_wmi(&wmi, wmi_reads::gpus);
    let gpu_name = gpus
        .as_ref()
        .ok()
        .and_then(|g| frameforge_core::rules::main_gpu(g))
        .map(|g| g.name.clone())
        .unwrap_or_default();
    let cpu_name = wmi.as_ref().map(wmi_reads::cpu_name).unwrap_or_else(|_| "Unknown CPU".into());
    let x3d = frameforge_core::hw::is_dual_ccd_x3d(&cpu_name);
    // Only a graphics card has a PCIe link worth judging.
    let gpu_bus = if frameforge_core::device::is_dedicated(&gpu_name) { pcie::read(&gpu_name) } else { None };

    let power_now = power::read();
    let usb_suspend_ac = power_now
        .as_ref()
        .ok()
        .and_then(|p| power::read_ac(&p.active_guid, USB_SUBGROUP, USB_SELECTIVE_SUSPEND));

    Readings {
        computer_name: std::env::var("COMPUTERNAME").unwrap_or_default(),
        windows_build: windows_build(),
        device: frameforge_core::device::DeviceReading {
            chassis_types: wmi.as_ref().map(wmi_reads::chassis_types).unwrap_or_default(),
            has_battery: wmi.as_ref().map(wmi_reads::has_battery).unwrap_or(false),
            power: power_source(),
        },
        is_admin: admin,
        today_days,
        power: power_now,
        game_mode: reg::read_u32(GAMEBAR, "AutoGameModeEnabled"),
        app_capture: reg::read_u32(GAMEDVR, "AppCaptureEnabled"),
        historical_capture: reg::read_u32(GAMEDVR, "HistoricalCaptureEnabled"),
        dvr_store: reg::read_u32(GAMECONFIG, "GameDVR_Enabled"),
        gpu_scheduling: reg::read_u32(GRAPHICS, "HwSchMode"),
        gpus,
        ram: with_wmi(&wmi, wmi_reads::ram),
        cores,
        cpu_name,
        startup: startup_items(),
        processes: with_wmi(&wmi, |c| wmi_reads::processes(c, cores)),
        disk: with_wmi(&wmi, |c| wmi_reads::disk(c, &drive)),
        drive_media: media,
        trim_on: if media == MediaType::Ssd && admin { trim_on() } else { None },
        temp_bytes: temp_bytes(),
        visual_fx: reg::read_u32(VISUAL_FX, "VisualFXSetting"),
        min_animate: reg::read_text(WINDOW_METRICS, "MinAnimate"),
        taskbar_animations: reg::read_u32(EXPLORER_ADVANCED, "TaskbarAnimations"),
        transparency: reg::read_u32(PERSONALIZE, "EnableTransparency"),
        background_apps_disabled: reg::read_u32(BACKGROUND_APPS, "GlobalUserDisabled"),
        // Calm Windows: every value the widgets and tips fixes set, read only.
        calm_regs: frameforge_core::noise::calm_reads()
            .into_iter()
            .map(|t| RegReading { path: t.path.into(), name: t.name.into(), value: reg::read_u32(t.path, t.name) })
            .collect(),
        directx_settings: reg::read_text(DIRECTX_USER, DIRECTX_GLOBAL),
        mouse_speed: reg::read_text(MOUSE, "MouseSpeed"),
        usb_suspend_ac,
        shader_cache_bytes: shader_cache_bytes(),
        displays: display::read(),
        memory_integrity: reg::read_u32(MEMORY_INTEGRITY, "Enabled"),
        device_guard: wmi_reads::device_guard(),
        gpu_bus,
        game_bar_app: x3d.then(game_bar_installed).flatten(),
        // Every service key has a Type. Only asked on the chips that need it.
        x3d_driver: x3d.then(|| reg::read_u32(X3D_DRIVER, "Type").is_some()),
        network: wmi_reads::network(),
        gpu_api_found: presets::driver_found(&gpu_name),
        preset_applied: files::applied_preset(),
        gpu_backup_held: files::load_gpu_backup().is_ok_and(|b| b.preset_held()),
    }
}

/// Asks Windows' own fsutil whether TRIM is on (reading only; fsutil needs
/// admin even for that). Any problem reads as "not read".
pub(super) fn trim_on() -> Option<bool> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let out = std::process::Command::new(super::sys::system32().join("fsutil.exe"))
        .args(["behavior", "query", "DisableDeleteNotify"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    frameforge_core::calm::trim_on(&String::from_utf8_lossy(&out.stdout))
}
