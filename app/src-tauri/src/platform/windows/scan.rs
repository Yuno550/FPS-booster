//! The scan: reads everything `Invoke-Scan` read, and changes nothing.
//! Each part handles its own errors, so one failure never stops the rest.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use frameforge_core::backup::RegData;
use frameforge_core::model::{MediaType, Readings, RegReading, StartupItem};
use frameforge_core::temp;

use wmi::WMIConnection;

use super::{apply_now, display, events, files, games, packages, pcie, power, presets, registry as reg, sched, wlan, wmi_reads};

// Registry places, written the script's way (shared with the core).
pub use frameforge_core::paths::*;

/// Reads a number and notes, under `id`, why Windows wouldn't give it.
/// Missing stays None with no note: that's Windows' default.
fn noted_u32(id: &str, path: &str, name: &str, unreadable: &mut Vec<(String, String)>) -> Option<u32> {
    if let Some(why) = reg::read_error(path, name) {
        unreadable.push((id.into(), why));
        return None;
    }
    let data = reg::read(path, name)?;
    let v = data.as_u32();
    if v.is_none() {
        unreadable.push((id.into(), format!("{name} holds an unexpected kind of value")));
    }
    v
}

/// The same for text.
fn noted_text(id: &str, path: &str, name: &str, unreadable: &mut Vec<(String, String)>) -> Option<String> {
    if let Some(why) = reg::read_error(path, name) {
        unreadable.push((id.into(), why));
        return None;
    }
    let data = reg::read(path, name)?;
    let v = data.as_text().map(str::to_string);
    if v.is_none() {
        unreadable.push((id.into(), format!("{name} holds an unexpected kind of value")));
    }
    v
}

/// Windows' installed apps lists: for every user, for 32-bit apps, and your own.
const UNINSTALL: [&str; 3] = [
    r"HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
    r"HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
    r"HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall",
];

/// The names in Windows' installed apps lists, for "Other optimizers". Read
/// only. None when none of the lists could be opened.
fn installed_apps() -> Option<Vec<String>> {
    let mut names = Vec::new();
    let mut opened = false;
    for list in UNINSTALL {
        let Some(keys) = reg::subkey_names(list) else { continue };
        opened = true;
        // A PC has a few hundred; this stops a broken list running long.
        for key in keys.iter().take(2_000) {
            if let Some(name) = reg::read_text(&format!("{list}\\{key}"), "DisplayName") {
                let name = name.trim();
                if !name.is_empty() && name.len() <= 256 {
                    names.push(name.to_string());
                }
            }
        }
    }
    opened.then_some(names)
}

/// Where Windows keeps the page file setting and the Secure Boot state.
const MEMORY_MANAGEMENT: &str = r"HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management";
const SECURE_BOOT: &str = r"HKLM:\SYSTEM\CurrentControlSet\Control\SecureBoot\State";

/// The PagingFiles lines, read only. An empty list means no page file.
fn page_files() -> Option<Vec<String>> {
    match reg::read(MEMORY_MANAGEMENT, "PagingFiles")? {
        RegData::Multi(lines) => Some(lines.into_iter().take(26).collect()),
        RegData::Str(line) => Some(vec![line]),
        _ => None,
    }
}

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
    reg::read_text(WINDOWS_VERSION, "CurrentBuildNumber")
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

/// The shader cache folders (see `temp::SHADER_CACHES` under AppData\Local
/// and `temp::SHADER_CACHES_LOCAL_LOW` under AppData\LocalLow) that exist
/// and pass the same safety check as the temp folder. Both the scan's size
/// and the fix's delete use this one list.
pub fn shader_cache_roots() -> Vec<PathBuf> {
    temp::SHADER_CACHES
        .iter()
        .filter_map(|sub| safe_local_root(sub))
        .chain(temp::SHADER_CACHES_LOCAL_LOW.iter().filter_map(|sub| safe_local_low_root(sub)))
        .collect()
}

/// One folder under your AppData\LocalLow, after the checks in
/// `temp::safe_local_low_root`: LocalLow itself must be exactly
/// `<profile>\AppData\LocalLow`, and the folder must be right under it with
/// no link on the way. None if it's missing or fails any of them.
fn safe_local_low_root(sub: &str) -> Option<PathBuf> {
    // Both asked of Windows itself, like `safe_root`.
    let low = super::sys::known_folder(&super::sys::FOLDERID_LOCAL_APP_DATA_LOW)?;
    let profile = super::sys::known_folder(&super::sys::FOLDERID_PROFILE)?;
    let folder = low.join(sub);
    // Look at the folder itself first: canonicalize follows a junction.
    // Unreadable counts as a link: refuse.
    let root_is_link = std::fs::symlink_metadata(&folder).map(|m| temp::is_link(&m)).unwrap_or(true);
    let low_resolved = std::fs::canonicalize(&low).ok()?;
    let profile_resolved = std::fs::canonicalize(&profile).ok()?;
    let resolved = std::fs::canonicalize(&folder).ok()?;
    temp::safe_local_low_root(
        &low_resolved.to_string_lossy(),
        &profile_resolved.to_string_lossy(),
        &resolved.to_string_lossy(),
        root_is_link,
        sub,
    )
    .map(PathBuf::from)
}

/// Bytes of shader cache files older than a day. None when no cache folder
/// passed the safety check.
pub fn shader_cache_bytes() -> Option<u64> {
    let roots = shader_cache_roots();
    (!roots.is_empty()).then(|| {
        roots
            .iter()
            .flat_map(|r| temp::old_files(r, temp::default_cutoff()))
            .map(|(_, size)| size)
            .sum()
    })
}

/// Your own crash dumps folder, only if it passes the same checks as the
/// temp folder.
pub fn crash_dumps_root() -> Option<PathBuf> {
    safe_local_root(frameforge_core::cleanup::CRASH_DUMPS)
}

/// Windows' own Temp folder (`<Windows>\Temp`, the Windows folder asked of
/// Windows itself), only if it passes `temp::safe_windows_temp_root`.
pub fn windows_temp_root() -> Option<PathBuf> {
    let win = super::sys::windows_folder();
    let folder = win.join("Temp");
    let root_is_link = std::fs::symlink_metadata(&folder).map(|m| temp::is_link(&m)).unwrap_or(true);
    let win_resolved = std::fs::canonicalize(&win).ok()?;
    let resolved = std::fs::canonicalize(&folder).ok()?;
    temp::safe_windows_temp_root(&win_resolved.to_string_lossy(), &resolved.to_string_lossy(), root_is_link).map(PathBuf::from)
}

/// Bytes of files older than a week in Windows' own Temp folder. Without
/// administrator Windows usually won't list it, which counts as nothing
/// found, so no fix is offered then.
fn windows_temp_bytes() -> Option<u64> {
    let root = windows_temp_root()?;
    let cutoff = temp::cutoff_days(frameforge_core::cleanup::WINDOWS_TEMP_DAYS);
    Some(temp::old_files(&root, cutoff).iter().map(|(_, size)| size).sum())
}

/// One launcher's cache folders that exist and pass the safety checks.
/// Epic's numbered `webcache_NNNN` folders are found by listing their
/// parent, and each one is checked on its own like the fixed ones.
pub fn launcher_cache_roots(spot: &frameforge_core::cleanup::LauncherCacheSpot) -> Vec<PathBuf> {
    use frameforge_core::cleanup::Base;
    let base = match spot.base {
        Base::Local => &super::sys::FOLDERID_LOCAL_APP_DATA,
        Base::Roaming => &super::sys::FOLDERID_ROAMING_APP_DATA,
    };
    let mut roots: Vec<PathBuf> = spot.folders.iter().filter_map(|f| safe_root(base, f)).collect();
    if let Some(parent) = spot.numbered_in {
        if let Some(dir) = safe_root(base, parent) {
            let names: Vec<String> = std::fs::read_dir(&dir)
                .map(|it| {
                    it.flatten()
                        .take(64)
                        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir() && !t.is_symlink()))
                        .map(|e| e.file_name().to_string_lossy().into_owned())
                        .filter(|n| frameforge_core::cleanup::numbered_cache_name(n))
                        .collect()
                })
                .unwrap_or_default();
            roots.extend(names.iter().filter_map(|n| safe_root(base, &format!("{parent}\\{n}"))));
        }
    }
    roots
}

/// The launchers' web caches: bytes older than a day, and whether each
/// launcher is open now (then the fix skips it).
fn launcher_caches() -> Vec<frameforge_core::model::LauncherCache> {
    let running = super::processes::running();
    let cutoff = temp::default_cutoff();
    frameforge_core::cleanup::LAUNCHER_CACHES
        .iter()
        .filter_map(|spot| {
            let roots = launcher_cache_roots(spot);
            (!roots.is_empty()).then(|| frameforge_core::model::LauncherCache {
                name: spot.name.into(),
                bytes: roots.iter().flat_map(|r| temp::old_files(r, cutoff)).map(|(_, size)| size).sum(),
                running: frameforge_core::cleanup::launcher_open(spot, &running),
            })
        })
        .collect()
}

/// The size of hiberfil.sys at the top of the Windows drive. Only its size
/// is asked: the file is never opened or read.
fn hiber_bytes() -> Option<u64> {
    let win = super::sys::windows_folder().to_string_lossy().into_owned();
    let drive = win.get(..2).filter(|d| d.ends_with(':') && d.as_bytes()[0].is_ascii_alphabetic())?.to_string();
    let meta = std::fs::symlink_metadata(format!("{drive}\\hiberfil.sys")).ok()?;
    (meta.is_file() && !temp::is_link(&meta)).then_some(meta.len())
}

/// Whether hibernation is on now, by the scan's own rule. None when
/// Windows won't say.
pub fn hibernation_now() -> Option<bool> {
    let failed = [(POWER_CONTROL, "HibernateEnabled"), (POWER_CONTROL, "HibernateEnabledDefault")]
        .iter()
        .find_map(|(path, name)| reg::read_error(path, name));
    let v = frameforge_core::state::hibernation(
        reg::read_u32(POWER_CONTROL, "HibernateEnabled"),
        reg::read_u32(POWER_CONTROL, "HibernateEnabledDefault"),
        power::hiber_file(),
        failed.as_deref(),
    );
    if v.is_on() {
        Some(true)
    } else if v.is_off() {
        Some(false)
    } else {
        None
    }
}

/// Bytes of crash dumps older than a day. None when the folder is missing
/// or didn't pass the safety check.
fn crash_dump_bytes() -> Option<u64> {
    crash_dumps_root().map(|root| temp::old_files(&root, temp::default_cutoff()).iter().map(|(_, size)| size).sum())
}

/// One folder under your app data folder, after the safety checks in
/// `temp::safe_local_root`. None if it's missing or fails any of them.
fn safe_local_root(sub: &str) -> Option<PathBuf> {
    safe_root(&super::sys::FOLDERID_LOCAL_APP_DATA, sub)
}

/// The same checks for a folder under one of your own app data folders
/// (Local or Roaming), asked of Windows by its id.
fn safe_root(base: &super::sys::Guid, sub: &str) -> Option<PathBuf> {
    // Both asked of Windows itself, not read from the LOCALAPPDATA and
    // USERPROFILE settings, which any program you run can change for you.
    // Your profile folder comes from the PC's own list of profiles.
    let local = super::sys::known_folder(base)?;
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
    // Task Scheduler takes a few seconds to list its tasks, so it runs while
    // the rest is read.
    let tasks = std::thread::spawn(sched::read);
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
    // WMI can fail or come back empty. The registry holds the same name, and
    // the fixes read it there, so the scan and the fixes agree on X3D.
    let quick = cpu_name_quick();
    let cpu_name = match wmi.as_ref().map(wmi_reads::cpu_name) {
        Ok(n) if n != "Unknown CPU" => n,
        _ if !quick.trim().is_empty() => quick.trim().to_string(),
        _ => "Unknown CPU".into(),
    };
    let x3d = frameforge_core::hw::is_dual_ccd_x3d(&quick);
    // Only a graphics card has a PCIe link worth judging.
    let gpu_bus = if frameforge_core::device::is_dedicated(&gpu_name) { pcie::read(&gpu_name) } else { None };

    let power_now = power::read();
    let usb_suspend_ac = power_now
        .as_ref()
        .ok()
        .and_then(|p| power::read_ac(&p.active_guid, USB_SUBGROUP, USB_SELECTIVE_SUSPEND));
    // Read only. The rules show it only when the PC is online over Wi-Fi.
    let wifi_power_ac = power_now
        .as_ref()
        .ok()
        .and_then(|p| power::read_ac(&p.active_guid, WIFI_SUBGROUP, WIFI_POWER_SAVING));
    // Read only, plugged in (AC) only. Battery (DC) is never read or changed.
    let pcie_aspm_ac = power_now
        .as_ref()
        .ok()
        .and_then(|p| power::read_ac(&p.active_guid, PCIE_SUBGROUP, PCIE_ASPM));
    // Read only. The rules show it only on a PC with a battery.
    let screen_off_battery = power_now
        .as_ref()
        .ok()
        .and_then(|p| power::read_dc(&p.active_guid, VIDEO_SUBGROUP, VIDEO_IDLE));
    // Read only, from the battery driver: a UPS doesn't count, the same as
    // This PC's Battery health card.
    let system_battery = super::battery::has_system_battery().ok();

    // Phase A: tell a missing value (Windows' default) apart from one
    // Windows wouldn't let us read.
    let mut unreadable: Vec<(String, String)> = Vec::new();
    let game_mode = noted_u32("gameMode", GAMEBAR, "AutoGameModeEnabled", &mut unreadable);
    let app_capture = noted_u32("capture", GAMEDVR, "AppCaptureEnabled", &mut unreadable);
    let historical_capture = noted_u32("capture", GAMEDVR, "HistoricalCaptureEnabled", &mut unreadable);
    let dvr_store = noted_u32("capture", GAMECONFIG, "GameDVR_Enabled", &mut unreadable);
    let gpu_scheduling = noted_u32("hags", GRAPHICS, "HwSchMode", &mut unreadable);
    // Fast Startup and hibernation, read only. Any of these blocked makes
    // Fast Startup Unknown, never Off. The policy, when set to 1, wins over
    // the local switch.
    let hiberboot = noted_u32("fastStartup", SESSION_POWER, "HiberbootEnabled", &mut unreadable);
    let hiberboot_policy = noted_u32("fastStartup", SYSTEM_POLICY, "HiberbootEnabled", &mut unreadable);
    let hibernate_enabled = noted_u32("fastStartup", POWER_CONTROL, "HibernateEnabled", &mut unreadable);
    let hibernate_default = noted_u32("fastStartup", POWER_CONTROL, "HibernateEnabledDefault", &mut unreadable);
    // Delivery Optimization's download mode, read only: the policy, Settings'
    // copy (in the Network Service account, which needs administrator to
    // read) and the machine-wide value. A blocked read makes it Unknown,
    // except when a policy is set: the policy wins whatever the others say.
    let do_policy = noted_u32("deliveryOptimization", DO_POLICY, "DODownloadMode", &mut unreadable);
    let mut do_notes = Vec::new();
    let do_settings = noted_u32("deliveryOptimization", DO_SETTINGS, "DownloadMode", &mut do_notes);
    let do_config = noted_u32("deliveryOptimization", DO_CONFIG, "DODownloadMode", &mut do_notes);
    if do_policy.is_none() {
        unreadable.extend(do_notes);
    }
    // Accessibility shortcuts: Windows' live switches, and the saved texts
    // for the preview. A blocked saved value only matters where Windows
    // wouldn't answer live either.
    let access_live = apply_now::access_flags();
    let access_saved = [ACCESS_STICKY, ACCESS_FILTER, ACCESS_TOGGLE].map(|path| {
        let mut notes = Vec::new();
        let v = noted_text("accessHotkeys", path, "Flags", &mut notes);
        (v, notes)
    });
    for (i, (_, notes)) in access_saved.iter().enumerate() {
        if access_live[i].is_none() {
            unreadable.extend(notes.iter().cloned());
        }
    }
    let access_saved = access_saved.map(|(v, _)| v);
    // Copilot and Recall policies, read only. The PC's ones win.
    let copilot_policy_machine = noted_u32("copilot", COPILOT_POLICY_MACHINE, "TurnOffWindowsCopilot", &mut unreadable);
    let copilot_policy_user = noted_u32("copilot", COPILOT_POLICY_USER, "TurnOffWindowsCopilot", &mut unreadable);
    let recall_policy_machine = noted_u32("recall", WINDOWS_AI_POLICY_MACHINE, "DisableAIDataAnalysis", &mut unreadable);
    let recall_policy_user = noted_u32("recall", WINDOWS_AI_POLICY_USER, "DisableAIDataAnalysis", &mut unreadable);
    let recall_allow_machine = noted_u32("recall", WINDOWS_AI_POLICY_MACHINE, "AllowRecallEnablement", &mut unreadable);
    // Recall's feature, only asked on Windows 11 24H2 and later, where it can exist.
    let recall_feature = if windows_build() >= frameforge_core::state::WIN11_24H2 {
        match with_wmi(&wmi, wmi_reads::recall_feature) {
            Ok(v) => v,
            Err(e) => {
                unreadable.push(("recall".into(), e));
                None
            }
        }
    } else {
        None
    };
    // RAM bloat: Store apps, the PC's background apps policy, browsers and
    // apps that come back after sign-in. Only read here.
    let app_packages = packages::installed();
    let package_processes = app_packages.as_ref().and_then(|_| packages::running());
    let app_privacy_mode = noted_u32("appPrivacy", APP_PRIVACY, frameforge_core::bloat::MODE_VALUE, &mut unreadable);
    let app_privacy_deny = match reg::read_error(APP_PRIVACY, frameforge_core::bloat::DENY_VALUE) {
        Some(why) => {
            unreadable.push(("appPrivacy".into(), why));
            None
        }
        None => reg::read(APP_PRIVACY, frameforge_core::bloat::DENY_VALUE),
    };
    let browsers = frameforge_core::bloat::BrowserReads {
        edge: packages::has_app_path("msedge.exe"),
        chrome: packages::has_app_path("chrome.exe"),
        edge_startup_boost: noted_u32("browserPolicy", EDGE_POLICY, frameforge_core::bloat::STARTUP_BOOST, &mut unreadable),
        edge_background: noted_u32("browserPolicy", EDGE_POLICY, frameforge_core::bloat::BACKGROUND_MODE, &mut unreadable),
        chrome_background: noted_u32("browserPolicy", CHROME_POLICY, frameforge_core::bloat::BACKGROUND_MODE, &mut unreadable),
    };
    let restart_apps = noted_u32("restartApps", WINLOGON_USER, "RestartApps", &mut unreadable);
    let windows_ubr = reg::read_u32(WINDOWS_VERSION, "UBR");
    let edition_id = reg::read_text(WINDOWS_VERSION, "EditionID");
    let visual_fx = noted_u32("visualFx", VISUAL_FX, "VisualFXSetting", &mut unreadable);
    let min_animate = noted_text("visualFx", WINDOW_METRICS, "MinAnimate", &mut unreadable);
    let taskbar_animations = noted_u32("visualFx", EXPLORER_ADVANCED, "TaskbarAnimations", &mut unreadable);
    let transparency = noted_u32("transparency", PERSONALIZE, "EnableTransparency", &mut unreadable);
    let background_apps_disabled = noted_u32("bgApps", BACKGROUND_APPS, "GlobalUserDisabled", &mut unreadable);
    let directx_settings = noted_text("directx", DIRECTX_USER, DIRECTX_GLOBAL, &mut unreadable);
    let mouse_speed = noted_text("mouse", MOUSE, "MouseSpeed", &mut unreadable);
    // A machine policy wins over the user's own.
    let game_dvr_policy =
        reg::read_u32(GAMEDVR_POLICY_MACHINE, "AllowGameDVR").or_else(|| reg::read_u32(GAMEDVR_POLICY_USER, "AllowGameDVR"));
    // What Windows is running now, not only what's saved.
    let mouse_accel_live = apply_now::mouse_accel().map(|v| v[2] != 0);
    let build = windows_build();
    let (network, ethernet) = wmi_reads::network();
    // From Windows 11 24H2 on, reading Wi-Fi details asks the person for
    // location access. A scan shouldn't pop that up, so Wi-Fi is only read
    // on older versions. The cable reading has no such prompt.
    let wifi = if network == frameforge_core::model::NetworkKind::WiFi && build < frameforge_core::state::WIN11_24H2 { wlan::read() } else { None };

    Readings {
        computer_name: std::env::var("COMPUTERNAME").unwrap_or_default(),
        windows_build: build,
        device: frameforge_core::device::DeviceReading {
            chassis_types: wmi.as_ref().map(wmi_reads::chassis_types).unwrap_or_default(),
            has_battery: wmi.as_ref().map(wmi_reads::has_battery).unwrap_or(false),
            power: power_source(),
        },
        is_admin: admin,
        today_days,
        power: power_now,
        game_mode,
        app_capture,
        historical_capture,
        dvr_store,
        gpu_scheduling,
        uptime_ms: power::uptime_ms(),
        hiberboot,
        hiberboot_policy,
        do_policy,
        do_settings,
        do_config,
        access_live,
        access_saved,
        copilot_policy_machine,
        copilot_policy_user,
        recall_policy_machine,
        recall_policy_user,
        recall_allow_machine,
        recall_feature,
        windows_ubr,
        edition_id,
        hibernate_enabled,
        hibernate_default,
        hiber_file: power::hiber_file(),
        gpus,
        ram: with_wmi(&wmi, wmi_reads::ram),
        cores,
        cpu_name,
        startup: startup_items(),
        processes: with_wmi(&wmi, |c| wmi_reads::processes(c, cores)),
        // Steam's overlay switch from its own settings file. Only reads.
        overlay_files: super::overlays::read(),
        disk: with_wmi(&wmi, |c| wmi_reads::disk(c, &drive)),
        drive_media: media,
        trim_on: if media == MediaType::Ssd && admin { trim_on() } else { None },
        temp_bytes: temp_bytes(),
        visual_fx,
        min_animate,
        taskbar_animations,
        transparency,
        background_apps_disabled,
        // Calm Windows: every value the widgets and tips fixes set, read only.
        calm_regs: frameforge_core::noise::calm_reads()
            .into_iter()
            .map(|t| RegReading {
                path: t.path.into(),
                name: t.name.into(),
                value: reg::read_u32(t.path, t.name),
                error: reg::read_error(t.path, t.name),
            })
            .collect(),
        directx_settings,
        mouse_speed,
        mouse_accel_live,
        game_dvr_policy,
        unreadable,
        usb_suspend_ac,
        wifi_power_ac,
        pcie_aspm_ac,
        screen_off_battery,
        system_battery,
        usb_hubs: super::usb::scan_hubs(),
        shader_cache_bytes: shader_cache_bytes(),
        crash_dump_bytes: crash_dump_bytes(),
        windows_temp_bytes: windows_temp_bytes(),
        launcher_caches: launcher_caches(),
        hiber_bytes: hiber_bytes(),
        recycle_bin: super::recycle::read(),
        installed_apps: installed_apps(),
        displays: display::read(),
        memory_integrity: reg::read_u32(MEMORY_INTEGRITY, "Enabled"),
        device_guard: wmi_reads::device_guard(),
        tpm: wmi_reads::tpm(admin),
        gpu_bus,
        game_bar_app: x3d.then(game_bar_installed).flatten(),
        // Every service key has a Type. Only asked on the chips that need it.
        x3d_driver: x3d.then(|| reg::read_u32(X3D_DRIVER, "Type").is_some()),
        network,
        ethernet,
        wifi,
        game_drives: Ok(games::read(&wmi)),
        ssd_health: super::ssd_health::read(admin),
        cpu_limit_events: events::cpu_limit_events(),
        page_files: page_files(),
        commit_limit: super::live::commit_limit(),
        driver_resets: events::driver_resets(),
        whea_errors: events::whea_errors(),
        secure_boot: reg::read_u32(SECURE_BOOT, "UEFISecureBootEnabled"),
        uefi: super::sys::uefi(),
        scheduled_tasks: tasks.join().unwrap_or_else(|_| Err("Task Scheduler's list couldn't be read".into())),
        gpu_api_found: presets::driver_found(&gpu_name),
        preset_applied: files::applied_preset(),
        gpu_backup_held: files::load_gpu_backup().is_ok_and(|b| b.preset_held()),
        app_packages,
        package_processes,
        app_privacy_mode,
        app_privacy_deny,
        browsers,
        restart_apps,
        // Power mode (Windows 11): read only, never set.
        power_mode_ac: reg::read_text(r"HKLM:\SYSTEM\CurrentControlSet\Control\Power\User\PowerSchemes", "ActiveOverlayAcPowerScheme"),
    }
}

/// Asks Windows' own fsutil whether TRIM is on (reading only; fsutil needs
/// admin even for that). Any problem reads as "not read".
pub(super) fn trim_on() -> Option<bool> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let out = super::sys::output_within(
        std::process::Command::new(super::sys::system32().join("fsutil.exe"))
            .args(["behavior", "query", "DisableDeleteNotify"])
            .creation_flags(CREATE_NO_WINDOW),
        std::time::Duration::from_secs(15),
    )
    .ok()??;
    if !out.status.success() {
        return None;
    }
    frameforge_core::calm::trim_on(&String::from_utf8_lossy(&out.stdout))
}
