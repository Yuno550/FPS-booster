//! The judging part of the scan. Same checks, penalties and wording as
//! `Invoke-Scan` and `Get-FixList` in fps-booster.ps1, so the app and the
//! script always agree.
//!
//! Nothing here touches Windows. It gets `Readings` and returns a report,
//! which is why every rule can be tested on any computer.
//!
//! One difference from the script: the script has a `-LowEnd` switch. The app
//! decides by itself, from RAM, CPU cores and graphics card, and you still
//! switch every fix on yourself.

use crate::device::{self, DeviceKind};
use crate::model::*;
use crate::hw;
use crate::noise;
use crate::paths::{
    DIRECTX_GLOBAL, DIRECTX_USER, FILE_SYSTEM, PCIE_ASPM, PCIE_SUBGROUP, USB_SELECTIVE_SUSPEND, USB_SUBGROUP, VIDEO_IDLE, VIDEO_SUBGROUP,
    WIFI_POWER_SAVING, WIFI_SUBGROUP,
};
use crate::backup::RegData;
use crate::preview;
use crate::state;
use crate::parse::{self, gb, mb, thousands, BALANCED_GUID, HIGH_PERF_GUID, POWER_SAVER_GUID, ULTIMATE_GUID};

/// The fastest plan this PC has that isn't active yet: Ultimate Performance
/// first, then High performance. None unless Windows' own Balanced or Power
/// saver plan is on (any other plan, a translated or OEM one too, is left
/// alone), or if there's none (many laptops only have Balanced). Same as
/// `power_target_for(power, false)`: use that one when the PC is a laptop or
/// has a battery, where Ultimate is never picked.
pub fn power_target(power: &PowerReading) -> Option<PowerPlan> {
    power_target_for(power, false)
}

/// `portable`: a laptop or a PC with a battery. Ultimate keeps everything
/// awake, so there it picks High performance only.
pub fn power_target_for(power: &PowerReading, portable: bool) -> Option<PowerPlan> {
    if !is_slow_plan(power) {
        return None;
    }
    let lower = |p: &PowerPlan| p.name.to_lowercase();
    // Copies of Ultimate get a new GUID, so we match by name too.
    let ultimate = power
        .plans
        .iter()
        .find(|p| !portable && (p.guid.eq_ignore_ascii_case(ULTIMATE_GUID) || lower(p).contains("ultimate")));
    let high = power
        .plans
        .iter()
        .find(|p| p.guid.eq_ignore_ascii_case(HIGH_PERF_GUID) || lower(p) == "high performance");
    ultimate.or(high).cloned()
}

/// The plan TweakHawk would switch to on this CPU. None on a dual-CCD
/// Ryzen X3D chip: AMD's driver parks its cores without 3D V-Cache in games
/// only with Balanced, so the power fix and Game mode leave the plan alone.
pub fn plan_target(power: &PowerReading, cpu_name: &str) -> Option<PowerPlan> {
    if hw::is_dual_ccd_x3d(cpu_name) {
        return None;
    }
    power_target(power)
}

/// Windows' own Balanced plan, when Windows lists it. Found by its fixed
/// id only, never by name, so a vendor plan called "Balanced" isn't picked.
pub fn balanced_plan(power: &PowerReading) -> Option<PowerPlan> {
    power.plans.iter().find(|p| p.guid.eq_ignore_ascii_case(BALANCED_GUID)).cloned()
}

/// Windows 11's "Best performance" Power mode, as saved in
/// ActiveOverlayAcPowerScheme.
pub const BEST_PERFORMANCE_MODE: &str = "ded574b5-45a0-4f42-8737-46345c09c238";

/// Power mode is worth a look: Windows 11, plugged in, no plan fix on
/// offer, a plan that shows the Power mode list (Windows hides it on High
/// performance, Ultimate and Power saver), and a mode we read that isn't
/// Best performance. A mode we couldn't read says nothing.
fn power_mode_low(r: &Readings, plan_fix: bool, on_battery: bool) -> bool {
    let Ok(power) = &r.power else { return false };
    let plan = active_plan(power);
    let hides_list = [HIGH_PERF_GUID, ULTIMATE_GUID, POWER_SAVER_GUID].iter().any(|g| plan.guid.eq_ignore_ascii_case(g));
    r.windows_build >= 22000
        && !on_battery
        && !plan_fix
        && !hides_list
        && r.power_mode_ac.as_deref().is_some_and(|m| !m.trim().eq_ignore_ascii_case(BEST_PERFORMANCE_MODE))
}

pub fn active_plan(power: &PowerReading) -> PowerPlan {
    power
        .plans
        .iter()
        .find(|p| p.guid == power.active_guid)
        .cloned()
        .unwrap_or(PowerPlan {
            guid: power.active_guid.clone(),
            name: power.active_guid.clone(),
        })
}

/// High performance or Ultimate (or an English-named copy of either).
fn is_fast_plan(power: &PowerReading) -> bool {
    let name = active_plan(power).name.to_lowercase();
    power.active_guid.eq_ignore_ascii_case(HIGH_PERF_GUID)
        || power.active_guid.eq_ignore_ascii_case(ULTIMATE_GUID)
        || name.contains("high performance")
        || name.contains("ultimate")
}

/// Windows' own Balanced or Power saver plan, by GUID: the only plans judged
/// slow. Any other plan (a translated Ultimate copy, Bitsum Highest
/// Performance, an OEM plan) can't be judged from its name, so it's left as
/// it is, with no points off.
fn is_slow_plan(power: &PowerReading) -> bool {
    power.active_guid.eq_ignore_ascii_case(BALANCED_GUID) || power.active_guid.eq_ignore_ascii_case(POWER_SAVER_GUID)
}

/// Startup apps that are on and not protected (security, audio, drivers).
/// One startup app's id: the key that holds its on/off switch, then its name.
/// The same name can start from more than one place (your Run key, the
/// all-users one, the 32-bit one, a Startup folder), and each place has its
/// own switch key, so together they name exactly one app. The key never holds
/// a "|", so the name is everything after the first one.
pub fn startup_id(approved_key: &str, name: &str) -> String {
    format!("{approved_key}|{name}")
}

/// The name part of a startup app's id, for messages.
pub fn startup_id_name(id: &str) -> &str {
    id.split_once('|').map_or(id, |(_, name)| name)
}

pub fn startup_offer(items: &[StartupItem]) -> Vec<&StartupItem> {
    items
        .iter()
        .filter(|i| parse::startup_enabled(i.approved_bytes.as_deref()))
        .filter(|i| !parse::is_protected_startup(&i.name, &i.command))
        // TweakHawk's own line: its switch is in Settings.
        .filter(|i| !crate::startup::is_frameforge(i))
        .collect()
}

/// A graphics card made for games, not one built into the CPU.
/// Picks the main GPU: a separate graphics card if there is one, else the first.
/// Virtual adapters (a VM's or a streaming app's) only count when there's
/// nothing else.
pub fn main_gpu(gpus: &[GpuReading]) -> Option<&GpuReading> {
    device::dedicated_gpu(gpus)
        .or_else(|| gpus.iter().find(|g| !device::is_virtual(&g.name)))
        .or(gpus.first())
}

fn ram_total_gb(ram: &RamReading) -> u64 {
    let from_sticks = gb(ram.sticks.iter().map(|s| s.capacity_bytes).sum());
    if from_sticks == 0 {
        gb(ram.total_bytes_fallback)
    } else {
        from_sticks
    }
}

/// Facts the fix list needs, worked out once during the checks.
struct Facts {
    power_target: Option<PowerPlan>,
    is_laptop: bool,
    device: DeviceKind,
    built_in: bool,
    on_battery: bool,
    saver_on: bool,
    /// Desktop with a graphics card, but the main screen is plugged into
    /// the motherboard: the built-in graphics chip's name.
    screen_on_built_in: Option<String>,
    game_mode_off: bool,
    dvr_on: bool,
    anim_on: bool,
    transparency_on: bool,
    bg_apps_on: bool,
    /// Windows 11 Widgets or web results in Start search are on.
    widgets_on: bool,
    /// Some Windows tips, suggestions or ads switch is on.
    tips_on: bool,
    /// Windows 11 "Optimizations for windowed games" is off. Some(true)
    /// when someone turned it off on purpose (the value says 0).
    windowed_off: Option<bool>,
    is_win11: bool,
    startup: Vec<StartupChoice>,
    /// Other companies' scheduled tasks the person may turn off.
    sched_tasks: Vec<crate::model::TaskChoice>,
    temp_bytes: u64,
    low_end: bool,
    /// Penalties by area, so a fix can say how many points it should add.
    penalties: Vec<(String, u32)>,
    driver_old_days: Option<i64>,
    gpu_name: String,
    ram_slow: bool,
    /// (now, top) refresh rate, when the screen runs below its top rate.
    refresh_low: Option<(u32, u32)>,
    /// Dual-CCD Ryzen X3D on a plan other than Balanced.
    /// A Ryzen chip with 3D V-Cache on one of two core groups.
    x3d: bool,
    x3d_plan_wrong: bool,
    x3d_driver_missing: bool,
    /// Windows 11's Power mode, plugged in, isn't Best performance, on a
    /// plan that shows the Power mode list.
    power_mode_low: bool,
    /// (lanes now, lanes the card can use) on a desktop.
    pcie_narrow: Option<(u32, u32)>,
    /// Resizable BAR is off on a card that supports it.
    rebar_off: Option<hw::RebarCard>,
    /// The power plan in use, for the preview.
    active_plan: Option<PowerPlan>,
    /// DirectX's saved settings text now, for the windowed games preview.
    directx_now: Option<String>,
    /// "Enhance pointer precision" is on.
    mouse_accel_on: bool,
    /// USB selective suspend is on for the plan in use, plugged in.
    usb_suspend_on: bool,
    /// Desktop only: the hubs a mouse, keyboard or receiver is on whose
    /// "Allow the computer to turn off this device" box is ticked.
    usb_hub_offer: Vec<crate::usb::HubPower>,
    /// Wi-Fi Power Saving Mode, plugged in, when it isn't Maximum
    /// Performance and the PC is online over Wi-Fi.
    wifi_power_now: Option<u32>,
    /// PCIe Link State Power Management, plugged in, when power saving is on
    /// (1 = Moderate, 2 = Maximum). Battery (DC) is never changed.
    pcie_aspm_now: Option<u32>,
    /// NTFS TRIM is off on an SSD (fsutil DisableDeleteNotify = 1).
    trim_off: bool,
    /// Main screen supports VRR and Windows' VRR switch is off (optional
    /// Settings shortcut; Dynamic refresh rate is never auto-toggled).
    vrr_step: bool,
    /// "Turn off display after" on battery, when it's never or over 5
    /// minutes on a PC with a battery.
    screen_off_now: Option<u32>,
    /// HwSchMode as read: 1 = supported but off, 2 = on.
    hags_now: Option<u32>,
    /// Fast Startup is on (HiberbootEnabled = 1, hibernation not off) and no
    /// policy requires it, so the local switch is what counts.
    fast_startup_on: bool,
    /// Delivery Optimization shares updates with other PCs and no policy
    /// decides it, so the optional fix can turn sharing off.
    delivery_sharing_on: bool,
    /// The Accessibility shortcuts' switches, when at least one can pop up
    /// mid-game, and the saved texts for the preview.
    access_flags: Option<[Option<u32>; 3]>,
    access_saved: [Option<String>; 3],
    /// The older Copilot sidebar is allowed and no PC policy decides it.
    copilot_on: bool,
    /// Recall may save snapshots, no PC policy decides it, and the policy
    /// works on this Windows (24H2 26100.3915+, not Home).
    recall_fix: bool,
    /// The Store background fix: what it writes and the preview lines, and
    /// the apps it adds, by name. None = not offered.
    store_fix: Option<(Vec<FixChange>, Vec<&'static str>)>,
    /// The browser background fix: the preview lines and the browsers it
    /// covers. None = not offered.
    browser_fix: Option<(Vec<FixChange>, Vec<&'static str>)>,
    /// "Restart apps after signing in" is on.
    restart_apps_on: bool,
    /// Bytes in shader caches older than a day (0 = none or not checked).
    shader_bytes: u64,
    /// Bytes of your own crash dumps older than a day (0 = none or not checked).
    crash_bytes: u64,
    /// The Recycle Bin, when Windows said what's in it.
    recycle_bin: Option<crate::model::RecycleBin>,
    /// Bytes of files older than a week in Windows' own Temp folder.
    windows_temp_bytes: u64,
    /// The launchers' web caches, open ones included (they're skipped).
    launcher_caches: Vec<crate::model::LauncherCache>,
    /// The desktop-only hibernation fix: hiberfil.sys's size, where it is,
    /// and whether Fast Startup is on now (it goes off with hibernation).
    hiber_offer: Option<(u64, String, bool)>,
    /// The desktop-only Ultimate Performance offer: the plan in use now,
    /// when this PC has no Ultimate plan yet.
    ultimate_offer: Option<PowerPlan>,
}

/// "A", "A and B", "A, B and C".
pub fn join_and<S: AsRef<str>>(items: &[S]) -> String {
    match items {
        [] => String::new(),
        [one] => one.as_ref().to_string(),
        [rest @ .., last] => {
            let rest: Vec<&str> = rest.iter().map(AsRef::as_ref).collect();
            format!("{} and {}", rest.join(", "), last.as_ref())
        }
    }
}

impl Facts {
    fn penalty(&self, area: &str) -> u32 {
        self.penalties.iter().filter(|(a, _)| a == area).map(|(_, p)| *p).sum()
    }
}

/// Shader caches under this size aren't worth a fix.
const SHADER_CACHE_MIN: u64 = 256 * 1_048_576;

/// Windows' own names for the Wi-Fi Power Saving Mode values.
fn wifi_power_label(v: u32) -> &'static str {
    match v {
        0 => "Maximum Performance",
        1 => "Low Power Saving",
        2 => "Medium Power Saving",
        3 => "Maximum Power Saving",
        _ => "an unknown mode",
    }
}

fn pcie_aspm_label(v: u32) -> &'static str {
    match v {
        0 => "Off",
        1 => "Moderate power savings",
        2 => "Maximum power savings",
        _ => "an unknown mode",
    }
}

fn plan_text(p: &PowerPlan) -> String {
    format!("{} ({})", p.name, p.guid)
}

/// Turns readings into the full report: checks, score, fixes and "This PC".
pub fn build_report(r: &Readings) -> ScanReport {
    let mut checks: Vec<Check> = Vec::new();
    let is_win11 = r.windows_build >= 22000;

    // Low-end mode is decided first, because two penalties depend on it.
    let ram_gb = r.ram.as_ref().map(ram_total_gb).unwrap_or(0);
    let gpu_name = r
        .gpus
        .as_ref()
        .ok()
        .and_then(|g| main_gpu(g))
        .map(|g| g.name.clone())
        .unwrap_or_default();
    let gpu_list: &[GpuReading] = r.gpus.as_deref().unwrap_or(&[]);
    let kind = device::kind(&r.device, gpu_list);
    let is_laptop = kind.is_portable();
    // Only "built-in" when we could read the GPUs, none is a card, and none
    // is missing its driver (that one might be a card).
    let built_in = device::only_built_in(gpu_list);
    // A GPU list Windows didn't give says nothing about the card, the same
    // as RAM we couldn't read.
    let low_end = (ram_gb > 0 && ram_gb < 12) || r.cores <= 4 || (!gpu_name.is_empty() && !device::is_dedicated(&gpu_name));

    // --- Power plan -----------------------------------------------------
    let x3d = hw::is_dual_ccd_x3d(&r.cpu_name);
    let mut target = None;
    let mut x3d_plan_wrong = false;
    match &r.power {
        Ok(power) if x3d => {
            let active = active_plan(power);
            if active.guid.eq_ignore_ascii_case(BALANCED_GUID) {
                checks.push(Check::new(
                    "Power plan",
                    Status::Good,
                    format!("{} is active, which AMD's X3D driver needs", active.name),
                    0,
                    "",
                ));
            } else {
                x3d_plan_wrong = true;
                checks.push(Check::new(
                    "Power plan",
                    Status::Warn,
                    format!("{} is active", active.name),
                    4,
                    "On your Ryzen X3D chip, AMD's driver only steers games to the cores with 3D V-Cache on Balanced (steps in Fixes)",
                ));
            }
        }
        Ok(power) => {
            let active = active_plan(power);
            target = power_target_for(power, is_laptop || r.device.has_battery);
            if is_fast_plan(power) {
                checks.push(Check::new("Power plan", Status::Good, format!("{} is active", active.name), 0, ""));
            } else if !is_slow_plan(power) {
                checks.push(Check::new(
                    "Power plan",
                    Status::Info,
                    format!("{} is active", active.name),
                    0,
                    "Not one of Windows' standard plans, so TweakHawk leaves it as it is",
                ));
            } else if let Some(t) = &target {
                checks.push(Check::new(
                    "Power plan",
                    Status::Bad,
                    format!("{} is active, CPU may clock down mid-game", active.name),
                    15,
                    format!("Switch to {} (fix available)", t.name),
                ));
            } else {
                // Many laptops only have Balanced, and speed comes from the
                // Power mode slider, which this check doesn't read. So no
                // points off for something it can't see or fix.
                let only = if power.plans.len() <= 1 { ", the only plan here" } else { "" };
                checks.push(Check::new(
                    "Power plan",
                    Status::Info,
                    format!("{} is active{only}", active.name),
                    0,
                    "No High Performance plan here. Use Settings > System > Power > Power mode > Best performance.",
                ));
            }
        }
        Err(e) => checks.push(could_not_read("Power plan", e)),
    }

    // --- Game Mode (no value = Windows default, see state.rs) ------------
    let gm = state::game_mode(r.game_mode, r.windows_build, state::failed(&r.unreadable, "gameMode"));
    let game_mode_off = gm.is_off();
    if gm.is_unknown() {
        checks.push(Check::unknown("Game Mode", &gm));
    } else if game_mode_off {
        checks.push(Check::new(
            "Game Mode",
            Status::Bad,
            "Off",
            10,
            if x3d {
                "Turn it on so Windows puts your game first. AMD's X3D driver also needs it to spot games (fix available)"
            } else {
                "Turn it on so Windows puts your game first (fix available)"
            },
        ).with(&gm));
    } else {
        checks.push(Check::new("Game Mode", Status::Good, "On", 0, "").with(&gm));
    }

    // --- Ryzen X3D with two core groups: Game Bar and AMD's driver --------
    // Read only. AMD's driver decides which cores a game gets, using Game
    // Bar to tell games from other apps.
    let game_bar_missing = x3d && r.game_bar_app == Some(false);
    if game_bar_missing {
        checks.push(Check::new(
            "Xbox Game Bar",
            Status::Warn,
            "Game Bar isn't installed",
            4,
            "AMD's X3D driver uses Game Bar to spot games. Install Xbox Game Bar from the Microsoft Store yourself. TweakHawk's capture fix leaves it on",
        ));
    }
    let x3d_driver_missing = x3d && r.x3d_driver == Some(false);
    if x3d {
        match r.x3d_driver {
            Some(true) => checks.push(Check::new("X3D driver", Status::Good, "AMD 3D V-Cache driver is installed", 0, "")),
            Some(false) => checks.push(Check::new(
                "X3D driver",
                Status::Warn,
                "AMD 3D V-Cache driver not found",
                5,
                "It comes with AMD's chipset driver, which you install yourself (steps in Fixes)",
            )),
            None => {}
        }
    }

    // --- Xbox Game Bar capture ------------------------------------------
    let cap = state::capture(r.app_capture, r.dvr_store, r.game_dvr_policy, state::failed(&r.unreadable, "capture"));
    let recording = state::background_recording(r.historical_capture, &cap);
    let dvr_on = cap.is_on();
    if cap.is_unknown() {
        checks.push(Check::unknown("Game Bar capture", &cap));
    } else if dvr_on && recording.is_on() {
        checks.push(Check::new(
            "Game Bar capture",
            Status::Bad,
            "Background recording is ON (records your games all the time)",
            10,
            "Turn off Game Bar capture (fix available)",
        ).with(&recording));
    } else if dvr_on {
        checks.push(Check::new(
            "Game Bar capture",
            Status::Warn,
            "Capture is enabled",
            4,
            "Turn off Game Bar capture if you record with something else (fix available)",
        ).with(&cap));
    } else {
        checks.push(Check::new("Game Bar capture", Status::Good, "Off", 0, "").with(&cap));
    }

    // --- GPU scheduling (changed only by the opt-in trial in Fixes) -------
    let hags = state::gpu_scheduling(r.gpu_scheduling, state::failed(&r.unreadable, "hags"));
    if hags.is_on() {
        checks.push(Check::new("GPU scheduling", Status::Good, "Hardware-accelerated GPU scheduling is on", 0, "").with(&hags));
    } else if hags.is_off() {
        checks.push(Check::new(
            "GPU scheduling",
            Status::Warn,
            "Supported but off",
            3,
            "Some games run smoother with it on and some stutter more. Try it under Try it and test in Fixes, and compare.",
        ).with(&hags));
    } else {
        checks.push(Check::unknown("GPU scheduling", &hags));
    }

    // --- GPU driver age --------------------------------------------------
    let mut driver_old_days = None;
    match &r.gpus {
        Ok(gpus) if !gpus.is_empty() => {
            let main = main_gpu(gpus).expect("list is not empty");
            if main.name.contains("Basic Display") || main.name.contains("Basic Render") {
                checks.push(Check::new(
                    "GPU driver",
                    Status::Bad,
                    "No real graphics driver installed!",
                    25,
                    "Install the driver from your GPU maker's website",
                ));
                driver_old_days = Some(i64::MAX);
            } else if device::is_virtual(&main.name) {
                checks.push(Check::new(
                    "GPU driver",
                    Status::Info,
                    format!("{}: a virtual screen, like a virtual machine's. Games need a real graphics card or built-in graphics.", main.name),
                    0,
                    "",
                ));
            } else if let Some((y, m, d)) = main.driver_date {
                let age = r.today_days - parse::days_from_civil(y, m, d);
                let (version, place) = driver_place(main);
                let detail = format!("{}, driver {} ({} days old)", main.name, version, age);
                if age > 365 {
                    checks.push(Check::new(
                        "GPU driver",
                        Status::Bad,
                        detail,
                        15,
                        format!("Update from {place} (TweakHawk does not download anything). {}", crate::shader::AFTER_UPDATE),
                    ));
                    driver_old_days = Some(age);
                } else if age > 180 {
                    checks.push(Check::new(
                        "GPU driver",
                        Status::Warn,
                        detail,
                        8,
                        format!("A newer driver is likely out. Get it from {place}. {}", crate::shader::AFTER_UPDATE),
                    ));
                    driver_old_days = Some(age);
                } else {
                    checks.push(Check::new("GPU driver", Status::Good, detail, 0, ""));
                }
            } else {
                checks.push(Check::new(
                    "GPU driver",
                    Status::Info,
                    format!("{}, driver {} (date unknown)", main.name, main.driver_version),
                    0,
                    "",
                ));
            }
            for other in gpus.iter().filter(|g| g.name != main.name) {
                checks.push(Check::new("Other GPU", Status::Info, other.name.clone(), 0, ""));
            }
        }
        Ok(_) => checks.push(Check::new("GPU driver", Status::Info, "No graphics card listed", 0, "")),
        Err(e) => checks.push(could_not_read("GPU driver", e)),
    }

    // --- RAM: size, speed and number of sticks ---------------------------
    let mut ram_slow = false;
    let mut ram_text = String::from("Unknown");
    match &r.ram {
        // Windows answered but listed no sizes: that's not "0 GB installed".
        Ok(ram) if ram_total_gb(ram) == 0 => {
            checks.push(could_not_read("RAM", "Windows didn't list how much RAM is installed"))
        }
        Ok(ram) => {
            let total = ram_total_gb(ram);
            let sticks: Vec<RamStick> = if ram.sticks.is_empty() {
                vec![RamStick::default()]
            } else {
                ram.sticks.clone()
            };
            let rated = sticks.iter().filter_map(|s| s.speed).max();
            let actual = sticks.iter().filter_map(|s| s.configured).filter(|v| *v > 0).min();
            let kind = sticks[0].smbios_type;
            let type_name = match kind {
                26 => "DDR4",
                34 => "DDR5",
                _ => "RAM",
            };
            ram_text = if type_name == "RAM" {
                format!("{total} GB")
            } else {
                format!("{total} GB {type_name}")
            };

            if total < 8 {
                checks.push(Check::new(
                    "RAM size",
                    Status::Bad,
                    format!("{total} GB installed"),
                    10,
                    "Close other apps before gaming. 16 GB is the sweet spot.",
                ));
            } else if total < 16 {
                checks.push(Check::new(
                    "RAM size",
                    Status::Warn,
                    format!("{total} GB installed"),
                    4,
                    "Close browsers and launchers while gaming.",
                ));
            } else {
                checks.push(Check::new("RAM size", Status::Good, format!("{total} GB installed"), 0, ""));
            }

            let xmp = "Turn on XMP (Intel) or EXPO (AMD) in your BIOS yourself. TweakHawk never touches the BIOS.";
            if let Some(actual) = actual {
                let below_rated = rated.is_some_and(|rated| (actual as f64) < rated as f64 * 0.9);
                // JEDEC's standard speeds, which RAM runs at until XMP or
                // EXPO is on. DDR4-2666 is both a standard speed and a real
                // rated speed for many kits, so it only gets a note.
                let default_speed = (kind == 26 && actual <= 2400) || (kind == 34 && actual <= 4800);
                let maybe_default = kind == 26 && (2401..=2666).contains(&actual);
                if below_rated && is_laptop {
                    // A laptop's CPU or BIOS sets the RAM speed and laptops
                    // rarely offer XMP, so no BIOS steps and no points off.
                    let rated = rated.unwrap_or(0);
                    checks.push(Check::new(
                        "RAM speed",
                        Status::Info,
                        format!("{type_name} at {actual} MT/s, rated {rated} MT/s (laptops usually can't change this)"),
                        0,
                        "",
                    ));
                } else if below_rated {
                    let rated = rated.unwrap_or(0);
                    checks.push(Check::new(
                        "RAM speed",
                        Status::Bad,
                        format!("{type_name} running at {actual} MT/s, rated {rated} MT/s"),
                        10,
                        xmp,
                    ));
                    ram_slow = true;
                } else if default_speed && is_laptop {
                    checks.push(Check::new(
                        "RAM speed",
                        Status::Info,
                        format!("{type_name} at {actual} MT/s (laptops usually can't change this)"),
                        0,
                        "",
                    ));
                } else if default_speed {
                    // Nothing says the sticks are rated faster (many genuine
                    // 2133, 2400 and 4800 kits have no XMP), so it's a note:
                    // no points off and no BIOS fix for what we can't see.
                    checks.push(Check::new(
                        "RAM speed",
                        Status::Info,
                        format!("{type_name} at {actual} MT/s, the default speed, so XMP or EXPO may be off"),
                        0,
                        format!("If your RAM box says a higher speed: {xmp}"),
                    ));
                } else if maybe_default && !is_laptop {
                    checks.push(Check::new(
                        "RAM speed",
                        Status::Info,
                        format!("{type_name} at {actual} MT/s, which may be the default speed"),
                        0,
                        format!("If your RAM box says a higher speed: {xmp}"),
                    ));
                } else {
                    checks.push(Check::new(
                        "RAM speed",
                        Status::Good,
                        format!("{type_name} at {actual} MT/s"),
                        0,
                        "",
                    ));
                }
            }

            if ram.sticks.len() == 1 && built_in {
                // Built-in graphics uses system RAM as video memory, so one
                // stick (half the bandwidth) hurts it most.
                checks.push(Check::new(
                    "RAM channels",
                    Status::Warn,
                    "One stick = single channel",
                    // Laptops with RAM soldered on sometimes list it as one
                    // stick, so the score counts it less there.
                    if is_laptop { 5 } else { 10 },
                    if is_laptop {
                        "Built-in graphics uses your RAM as video memory. If your laptop has a free RAM slot (check its manual, some have the RAM soldered on), a second matching stick (dual channel) adds the most fps of any upgrade."
                    } else {
                        "Built-in graphics uses your RAM as video memory, so a second matching stick (dual channel) adds the most fps of any upgrade."
                    },
                ));
            } else if ram.sticks.len() == 1 && !is_laptop {
                checks.push(Check::new(
                    "RAM channels",
                    Status::Warn,
                    "One stick = single channel",
                    5,
                    "Two matching sticks (dual channel) can add a lot of fps in CPU-heavy games.",
                ));
            }
        }
        Err(e) => checks.push(could_not_read("RAM", e)),
    }

    // --- Stability and This PC (read only, no fixes, no points) ------------
    let ram_bytes = r.ram.as_ref().map(|ram| {
        let sum: u64 = ram.sticks.iter().map(|s| s.capacity_bytes).sum();
        if sum == 0 { ram.total_bytes_fallback } else { sum }
    }).unwrap_or(0);
    if let Ok(ram) = &r.ram {
        if let Some(c) = crate::stability::ram_sticks_check(&ram.sticks) {
            checks.push(c);
        }
    }
    checks.push(crate::stability::page_file_check(r.page_files.as_deref(), ram_bytes, r.commit_limit));
    checks.push(crate::stability::driver_resets_check(r.driver_resets));
    checks.push(crate::stability::hardware_errors_check(r.whea_errors));
    checks.push(crate::stability::secure_boot_check(r.secure_boot, r.uefi));

    // --- Startup apps ----------------------------------------------------
    let mut startup = Vec::new();
    match &r.startup {
        Ok(items) => {
            let offer = startup_offer(items);
            let n = offer.len();
            let names: Vec<&str> = offer.iter().take(6).map(|i| i.name.as_str()).collect();
            // "..." says the list goes on, whenever more than six start.
            let more = if n > 6 { "..." } else { "" };
            let names = format!("{}{more}", names.join(", "));
            let tip = "Disable the ones you can open yourself (fix available)";
            if n > 8 {
                checks.push(Check::new(
                    "Startup apps",
                    Status::Bad,
                    format!("{n} apps start with Windows: {names}"),
                    8,
                    tip,
                ));
            } else if n >= 4 {
                checks.push(Check::new(
                    "Startup apps",
                    Status::Warn,
                    format!("{n} apps start with Windows: {names}"),
                    4,
                    tip,
                ));
            } else {
                checks.push(Check::new(
                    "Startup apps",
                    Status::Good,
                    format!("{n} non-essential apps start with Windows"),
                    0,
                    "",
                ));
            }
            startup = offer
                .iter()
                .map(|i| {
                    let usually_safe = parse::is_usually_safe_startup(&i.name, &i.command);
                    let noisy = crate::noise::is_noisy_startup(&i.name, &i.command);
                    let needs_admin = i.machine;
                    StartupChoice {
                        id: startup_id(&i.approved_key, &i.name),
                        name: i.name.clone(),
                        command: i.command.clone(),
                        needs_admin,
                        usually_safe,
                        noisy,
                        // Pre-pick only the easy ones, and never one we can't change.
                        selected: usually_safe && (!needs_admin || r.is_admin),
                    }
                })
                .collect();
        }
        Err(e) => checks.push(could_not_read("Startup apps", e)),
    }

    // --- Background programs ---------------------------------------------
    match &r.processes {
        Ok(rows) => {
            let grouped = group_processes(rows);
            let mut by_cpu = grouped.clone();
            by_cpu.sort_by(|a, b| b.cpu.total_cmp(&a.cpu));
            let mut by_ram = grouped;
            by_ram.sort_by(|a, b| b.ram_mb.total_cmp(&a.ram_mb));
            let cpu_text: Vec<String> = by_cpu.iter().take(3).map(|p| format!("{} {:.1}%", p.name, p.cpu)).collect();
            let ram_text_top: Vec<String> = by_ram
                .iter()
                .take(3)
                .map(|p| format!("{} {} MB", p.name, p.ram_mb.round()))
                .collect();
            // Only ever suggest closing an app. Windows' own parts (Defender,
            // the update installer, svchost...) and TweakHawk itself are
            // never named as something to close: busy Windows gets a note.
            let busy_app = by_cpu.iter().find(|p| p.cpu >= 15.0 && !noise::is_windows_own(&p.name));
            match (busy_app, by_cpu.first()) {
                (Some(app), _) => checks.push(Check::new(
                    "Background CPU",
                    Status::Warn,
                    cpu_text.join(", "),
                    5,
                    format!("Close {} before gaming if you don't need it", app.name),
                )),
                (None, Some(top)) if top.cpu >= 15.0 => checks.push(Check::new(
                    "Background CPU",
                    Status::Info,
                    format!("Windows is busy: {}", cpu_text.join(", ")),
                    0,
                    format!("{} is part of Windows. Let it finish before you play. TweakHawk never closes it", top.name),
                )),
                _ => checks.push(Check::new(
                    "Background CPU",
                    Status::Good,
                    format!("Quiet. Top: {}", cpu_text.join(", ")),
                    0,
                    "",
                )),
            }
            checks.push(Check::new("Top RAM users", Status::Info, ram_text_top.join(", "), 0, ""));
        }
        Err(e) => checks.push(could_not_read("Background", e)),
    }

    // --- Disk space and drive type ---------------------------------------
    let mut storage = String::from("Unknown");
    match &r.disk {
        Ok(disk) if disk.size_bytes > 0 => {
            let free = gb(disk.free_bytes);
            let pct = (disk.free_bytes as f64 / disk.size_bytes as f64 * 100.0).round() as u64;
            let detail = format!("{} has {free} GB free ({pct}%)", disk.drive);
            storage = format!("{} {} GB free of {} GB", disk.drive, free, gb(disk.size_bytes));
            if pct < 10 || free < 15 {
                checks.push(Check::new(
                    "Disk space",
                    Status::Bad,
                    detail,
                    10,
                    "Uninstall games you finished, empty Recycle Bin, run Disk Cleanup",
                ));
            } else if pct < 20 {
                checks.push(Check::new(
                    "Disk space",
                    Status::Warn,
                    detail,
                    4,
                    "Windows and games like some free room for updates and shader caches",
                ));
            } else {
                checks.push(Check::new("Disk space", Status::Good, detail, 0, ""));
            }
            match r.drive_media {
                MediaType::Hdd => checks.push(Check::new(
                    "Drive type",
                    Status::Warn,
                    "Windows is on a hard drive (HDD)",
                    5,
                    "An SSD is the best cheap upgrade for load times and stutter",
                )),
                MediaType::Ssd => {
                    checks.push(Check::new("Drive type", Status::Good, "Windows is on an SSD", 0, ""));
                    // TRIM tells the SSD which blocks are free, so writes stay
                    // fast as it fills. Windows has it on by default.
                    match r.trim_on {
                        Some(false) => checks.push(Check::new(
                            "SSD TRIM",
                            Status::Warn,
                            "TRIM is off, so the SSD slows down as it fills",
                            3,
                            "Unless you turned it off on purpose, turn TRIM back on (fix available), or run this in an admin terminal: fsutil behavior set DisableDeleteNotify 0",
                        )),
                        Some(true) => checks.push(Check::new("SSD TRIM", Status::Good, "TRIM is on", 0, "")),
                        None => {}
                    }
                }
                MediaType::Unknown => {} // a bonus check; skip quietly
            }
        }
        Ok(_) => checks.push(Check::new("Disk space", Status::Info, "Could not read the drive size", 0, "")),
        Err(e) => checks.push(could_not_read("Disk space", e)),
    }

    // --- Game drives: where launchers keep games --------------------------
    match &r.game_drives {
        Ok(drives) => {
            let windows_drive = r.disk.as_ref().map(|d| d.drive.clone()).unwrap_or_else(|_| "C:".into());
            let mut rows = crate::library::checks(drives, &windows_drive);
            // DirectStorage rides on the Game drives row as one line: info
            // only, no points.
            if let Some(line) = crate::library::directstorage_line(drives, is_win11) {
                if let Some(row) = rows.iter_mut().find(|c| c.area == "Game drives") {
                    row.tip = Some(match row.tip.take().filter(|t| !t.is_empty()) {
                        Some(t) => format!("{}. {line}", t.trim_end_matches('.')),
                        None => line,
                    });
                }
            }
            checks.extend(rows);
        }
        Err(e) => checks.push(could_not_read("Game drives", e)),
    }

    // --- SSD headroom: SSDs with Windows or games on them ------------------
    let windows_ssd = match (&r.disk, r.drive_media) {
        (Ok(d), MediaType::Ssd) if d.size_bytes > 0 => Some((d.drive.as_str(), d.free_bytes, d.size_bytes)),
        _ => None,
    };
    let game_drives: &[crate::library::LibraryDrive] = r.game_drives.as_deref().unwrap_or(&[]);
    if let Some(c) = crate::library::ssd_headroom(windows_ssd, game_drives) {
        checks.push(c);
    }

    // --- SSD health: heat, wear and errors (heads-up only, no points) ------
    if let Some(c) = crate::ssd_health::row(&r.ssd_health) {
        checks.push(c);
    }

    // --- Temp files --------------------------------------------------------
    let mut temp_bytes = 0;
    match &r.temp_bytes {
        Ok(Some(bytes)) => {
            temp_bytes = *bytes;
            checks.push(Check::new(
                "Temp files",
                Status::Info,
                format!("{} MB of old temp files", thousands(mb(*bytes))),
                0,
                "Cleanup frees disk space. It does not raise fps by itself.",
            ));
        }
        Ok(None) => {} // the temp folder didn't pass the safety check, so we leave it alone
        Err(e) => checks.push(could_not_read("Temp files", e)),
    }

    // --- GPU shader caches ---------------------------------------------------
    // Not junk: games keep the shaders they built here, so they don't build
    // them again mid-match. See shader.rs.
    let shader_bytes = r.shader_cache_bytes.unwrap_or(0);
    if shader_bytes > SHADER_CACHE_MIN {
        let vendor = r.gpus.as_deref().ok().and_then(main_gpu).map(|g| crate::gpu::detect(&g.name).vendor).unwrap_or(crate::gpu::Vendor::Other);
        checks.push(Check::new(
            "Shader caches",
            Status::Info,
            format!("{} MB saved by your games", thousands(mb(shader_bytes))),
            0,
            crate::shader::row_tip(vendor),
        ));
    }

    // --- Screen refresh rate ------------------------------------------------
    // NVIDIA's latency guide: running a high refresh screen at 60 Hz is one
    // of the most common misses. Windows often picks 60 Hz after a new cable,
    // driver or monitor.
    let mut refresh_low = None;
    match &r.displays {
        Ok(list) => match crate::gpu::main_display(list) {
            Some(d) if crate::gpu::refresh_is_low(d) => {
                refresh_low = Some((d.current_hz, d.max_hz));
                checks.push(Check::new(
                    "Refresh rate",
                    Status::Bad,
                    format!("Your screen runs at {} Hz but can do {} Hz", d.current_hz, d.max_hz),
                    10,
                    "Switch to the top rate (fix available)",
                ));
            }
            Some(d) if d.current_hz > 0 => checks.push(Check::new(
                "Refresh rate",
                Status::Good,
                format!("{} Hz, the top rate Windows offers for it", d.max_hz.max(d.current_hz)),
                0,
                "",
            )),
            _ => {}
        },
        Err(e) => checks.push(could_not_read("Refresh rate", e)),
    }

    // --- The screen's own top rate, from its EDID ----------------------------
    // Windows only offers rates the cable, port and driver can carry. When
    // the screen itself lists a faster one at this resolution, something on
    // the way is holding it back. Nothing to switch, so explained only.
    let main_screen = r.displays.as_ref().ok().and_then(|l| crate::gpu::main_display(l));
    if let Some(d) = main_screen {
        if let Some(edid) = d.edid_max_hz.filter(|hz| *hz >= d.max_hz + 5 && d.max_hz > 0) {
            checks.push(Check::new(
                "Screen max",
                Status::Warn,
                format!("Your screen lists {edid} Hz, but Windows only offers {} Hz", d.max_hz),
                6,
                "Usually the cable or port: use DisplayPort or an HDMI 2.0 or newer cable, in a port on the graphics card. Some screens also need a high refresh or overclock option on in their own menu",
            ));
        }
    }

    // --- Variable refresh rate (read only) -----------------------------------
    let vrr = state::variable_refresh(parse::variable_refresh(r.directx_settings.as_deref()), state::failed(&r.unreadable, "directx"));
    let vrr_windows = match vrr.state {
        crate::model::SettingState::On => Some(true),
        crate::model::SettingState::Off => Some(false),
        crate::model::SettingState::Unknown { .. } => None,
    };
    if let Some(d) = main_screen {
        let range = d.vrr_range.filter(|(lo, hi)| hi > lo).map(|(lo, hi)| format!(" Your screen's range is {lo} to {hi} Hz."));
        if d.vrr_capable == Some(true) || vrr_windows.is_some() {
            let range = range.unwrap_or_default();
            let (detail, tip) = match vrr_windows {
                Some(true) => (format!("Windows' variable refresh rate for games is on.{range}"), String::new()),
                Some(false) => (
                    format!("Windows' variable refresh rate for games is off.{range}"),
                    "To try it: Settings > System > Display > Graphics > Change default graphics settings > Variable refresh rate. G-SYNC or FreeSync also needs to be on in the NVIDIA or AMD app".to_string(),
                ),
                None => (
                    format!("Your screen supports variable refresh.{range}"),
                    "Check that G-SYNC or FreeSync is on in the NVIDIA or AMD app and in the screen's own menu".to_string(),
                ),
            };
            checks.push(Check::new("Variable refresh", Status::Info, detail.trim_end().to_string(), 0, tip).with(&vrr));
        }
    }

    // --- Memory Integrity and VBS (read only, never changed) -----------------
    let integrity = match (r.device_guard, r.memory_integrity) {
        (Some(g), _) if g.hvci_running => Some("On"),
        (Some(g), _) if g.vbs_running => Some("Off, Virtualization-based security is on"),
        (Some(_), _) => Some("Off"),
        (None, Some(1)) => Some("On"),
        (None, Some(0)) => Some("Off"),
        _ => None,
    };
    if let Some(state) = integrity {
        checks.push(Check::new(
            "Memory Integrity",
            Status::Info,
            state,
            0,
            "A Windows security feature. TweakHawk only shows it and never changes it",
        ));
    }

    // --- PC type, charger and screen cable ---------------------------------
    let card = device::dedicated_gpu(gpu_list).map(|g| g.name.clone());
    let type_detail = match (&card, built_in, gpu_name.is_empty()) {
        (Some(c), _, _) => format!("{} with {c}", kind.label()),
        (None, true, false) => format!("{} with built-in graphics ({gpu_name})", kind.label()),
        _ => kind.label().to_string(),
    };
    let type_tip = match kind {
        DeviceKind::Desktop if built_in => "No graphics card, so the fixes focus on freeing up CPU and RAM. the Graphics mode screen has game settings for built-in graphics",
        DeviceKind::Laptop => "Laptop advice is on: plug in to play, and the fixes focus on freeing up CPU and RAM",
        DeviceKind::GamingLaptop => "Gaming laptop advice is on: plug in to play, and make games use the graphics card",
        DeviceKind::Desktop => "",
    };
    checks.push(Check::new("PC type", Status::Info, type_detail, 0, type_tip));

    let power_now = r.device.power.filter(|_| is_laptop);
    let on_battery = power_now.is_some_and(|p| p.on_battery);
    let saver_on = power_now.is_some_and(|p| p.saver_on);
    if on_battery {
        let left = power_now.and_then(|p| p.percent).map(|p| format!(" ({p}% left)")).unwrap_or_default();
        let (penalty, tip) = if kind == DeviceKind::GamingLaptop {
            (15, "On battery the graphics chip gets much less power, and NVIDIA's Battery Boost can cap games at 30 fps. Plug in the charger to play")
        } else {
            (10, "Windows slows the CPU and graphics on battery to make it last. Plug in the charger to play")
        };
        checks.push(Check::new("Charger", Status::Bad, format!("Running on battery{left}"), penalty, tip));
    } else if power_now.is_some() {
        checks.push(Check::new("Charger", Status::Good, "Plugged in", 0, ""));
    }
    if saver_on {
        checks.push(Check::new(
            "Battery saver",
            Status::Warn,
            "Battery saver is on",
            8,
            "It lowers CPU speed and pauses background work. Turn it off while you play (steps in Fixes)",
        ));
    }

    // A desktop with a graphics card whose screen is plugged into the
    // motherboard: games either run on the built-in graphics or copy every
    // frame across, which costs a lot of fps.
    // Only for a built-in chip we recognise: a virtual screen from a streaming
    // app, or an all-in-one's own screen, has no cable to move.
    let screen_on_built_in = match (&card, kind, &r.displays) {
        (Some(_), DeviceKind::Desktop, Ok(displays)) if !device::is_all_in_one(&r.device) => displays
            .iter()
            .find(|d| d.primary)
            .or(displays.first())
            .filter(|d| screen_is_on_built_in(d))
            .map(|d| d.adapter.clone()),
        _ => None,
    };
    if let Some(chip) = &screen_on_built_in {
        checks.push(Check::new(
            "Screen cable",
            Status::Bad,
            format!("Your main screen runs on {chip}, not your graphics card"),
            20,
            "The cable is probably in the motherboard's port. Move it to a port on the graphics card (steps in Fixes)",
        ));
    }
    // Other screens on the built-in chip: fine for a browser or chat, but a
    // game moved there runs on the built-in chip too.
    if let (Some(_), DeviceKind::Desktop, Ok(displays)) = (&card, kind, &r.displays) {
        if !device::is_all_in_one(&r.device) {
            let main = displays.iter().find(|d| d.primary).or(displays.first()).map(|d| d.device.clone());
            let others: Vec<&DisplayReading> =
                displays.iter().filter(|d| Some(&d.device) != main.as_ref() && screen_is_on_built_in(d)).collect();
            if let Some(d) = others.first() {
                let n = others.len();
                let which = if n == 1 { "Another screen runs".to_string() } else { format!("{n} other screens run") };
                checks.push(Check::new(
                    "Other screens",
                    Status::Info,
                    format!("{which} on {}", d.adapter),
                    0,
                    "Fine for a browser or chat. A game on that screen runs on the built-in chip",
                ));
            }
        }
    }

    // --- Graphics card's PCIe lanes and Resizable BAR (read only) -----------
    let bus = r.gpu_bus.as_ref().filter(|b| device::is_dedicated(&b.gpu));
    let mut pcie_narrow = None;
    if let Some(b) = bus {
        match hw::link_verdict(&b.link) {
            hw::LinkVerdict::Narrow { width, max_width } if !is_laptop => {
                pcie_narrow = Some((width, max_width));
                checks.push(Check::new(
                    "PCIe lanes",
                    Status::Warn,
                    format!("Your graphics card runs on {} of its {max_width} lanes ({})", width, hw::link_text(&b.link)),
                    if width <= 4 { 8 } else { 4 },
                    "It may be in a smaller slot, or sharing lanes with an M.2 drive (steps in Fixes)",
                ));
            }
            hw::LinkVerdict::Narrow { max_width, .. } => checks.push(Check::new(
                "PCIe lanes",
                Status::Info,
                format!("{} of {max_width}", hw::link_text(&b.link)),
                0,
                "Laptops often give the graphics chip fewer lanes by design",
            )),
            hw::LinkVerdict::Full { .. } => {
                checks.push(Check::new("PCIe lanes", Status::Good, hw::link_text(&b.link), 0, ""));
            }
            hw::LinkVerdict::Unknown => {}
        }
    }
    // --- Graphics card's interrupt mode, MSI (read only, explain only) -----
    // TweakHawk never edits a device's settings: an Off here gets a tip.
    if let Some(b) = bus {
        let v = state::gpu_msi(b.msi, b.msi_failed.as_deref());
        let msi_capable = b.interrupt_support.map(|s| s & hw::INTERRUPT_MSI_BITS != 0);
        if v.is_on() {
            checks.push(Check::new("GPU MSI mode", Status::Good, "On: the card uses MSI interrupts", 0, "").with(&v));
        } else if v.is_off() && msi_capable == Some(false) {
            checks.push(Check::new("GPU MSI mode", Status::Info, "Off: this card only uses line-based interrupts", 0, "").with(&v));
        } else if v.is_off() {
            let tip = if msi_capable == Some(true) {
                "Your card can use MSI, the newer way it tells the CPU it needs attention. Graphics drivers normally turn it on when they install, so a clean reinstall of your graphics driver usually sets it. TweakHawk never changes device settings"
            } else {
                "MSI is the newer way a card tells the CPU it needs attention. Graphics drivers normally turn it on when they install, so a clean reinstall of your graphics driver usually sets it. TweakHawk never changes device settings"
            };
            checks.push(Check::new("GPU MSI mode", Status::Warn, "Off: the card uses older line-based interrupts", 0, tip).with(&v));
        } else {
            checks.push(Check::unknown("GPU MSI mode", &v));
        }
    }

    let mut rebar_off = None;
    if let Some(b) = bus {
        let card = hw::rebar_card(&b.gpu);
        match (hw::rebar_state(b.largest_bar), card) {
            (_, hw::RebarCard::Older) | (hw::RebarState::Unknown, _) => {}
            (hw::RebarState::On, _) => checks.push(Check::new("Resizable BAR", Status::Good, "On", 0, "")),
            (hw::RebarState::Off, hw::RebarCard::Arc) => {
                rebar_off = Some(card);
                checks.push(Check::new(
                    "Resizable BAR",
                    Status::Warn,
                    "Off",
                    8,
                    "Intel says Arc cards need it. It's a BIOS setting, and TweakHawk never changes the BIOS (steps in Fixes)",
                ));
            }
            (hw::RebarState::Off, hw::RebarCard::Supported) => {
                rebar_off = Some(card);
                checks.push(Check::new(
                    "Resizable BAR",
                    Status::Info,
                    "Off",
                    0,
                    "Your card supports it. It's a BIOS setting, and TweakHawk never changes the BIOS (steps in Fixes)",
                ));
            }
        }
    }

    // --- Network --------------------------------------------------------------
    match r.network {
        NetworkKind::WiFi => checks.push(Check::new(
            "Connection",
            Status::Info,
            "Online on Wi-Fi",
            0,
            "An Ethernet cable gives steadier ping. If lag spikes when someone streams or downloads, turn on SQM or QoS in your router",
        )),
        NetworkKind::Wired => checks.push(Check::new("Connection", Status::Good, "Online with a cable", 0, "")),
        NetworkKind::Unknown => {}
    }

    checks.extend(crate::link::checks(r.network, r.ethernet.as_ref(), r.wifi.as_ref()));

    // --- CPU slowdowns Windows logged ------------------------------------------
    // Info only: Intel says event 37 doesn't by itself mean a hardware fault.
    match r.cpu_limit_events {
        Some(0) => checks.push(Check::new("CPU slowdowns", Status::Good, "Windows logged no firmware slowdown of the CPU in the last 7 days", 0, "")),
        Some(n) => checks.push(Check::new(
            "CPU slowdowns",
            Status::Info,
            if n == 1 {
                "Windows logged 1 time in the last 7 days that firmware held the CPU below its normal speed".to_string()
            } else {
                format!("Windows logged {n} times in the last 7 days that firmware held the CPU below its normal speed")
            },
            0,
            "Usually heat or a power limit, or a laptop on battery. It isn't a fault by itself. An fps test shows whether it happens while you play",
        )),
        None => {}
    }

    // --- Scheduled updaters ------------------------------------------------------
    match &r.scheduled_tasks {
        Ok(tasks) => checks.extend(crate::tasks::checks(tasks)),
        Err(e) => checks.push(could_not_read("Scheduled updaters", e)),
    }

    // --- Visual effects, transparency, background apps ----------------------
    let anim = state::animations(r.visual_fx, r.min_animate.as_deref(), r.taskbar_animations, state::failed(&r.unreadable, "visualFx"));
    let anim_on = anim.is_on();
    if anim.is_unknown() {
        checks.push(Check::unknown("Visual effects", &anim));
    } else if anim_on {
        let (penalty, tip) = if low_end {
            (6, "Switch to best performance (fix available)")
        } else {
            (2, "Matters most on weaker PCs (fix available)")
        };
        checks.push(Check::new(
            "Visual effects",
            Status::Warn,
            "Animations and shadows are on",
            penalty,
            tip,
        ).with(&anim));
    } else {
        checks.push(Check::new("Visual effects", Status::Good, "Set for performance", 0, "").with(&anim));
    }
    let transparency = state::switch_default_on(r.transparency, 0, state::failed(&r.unreadable, "transparency"));
    let bg_apps = state::switch_default_on(r.background_apps_disabled.map(|v| u32::from(v != 1)), 0, state::failed(&r.unreadable, "bgApps"));
    let transparency_on = transparency.is_on();
    let bg_apps_on = bg_apps.is_on();
    // A setting we couldn't read still gets its row, as Couldn't verify, on
    // the same PCs where it would be judged.
    if low_end && transparency.is_unknown() {
        checks.push(Check::unknown("Transparency", &transparency));
    } else if low_end && transparency_on {
        checks.push(Check::new(
            "Transparency",
            Status::Warn,
            "See-through taskbar and menus are on",
            2,
            "Turn off (fix available)",
        ).with(&transparency));
    }
    if low_end && !is_win11 && bg_apps.is_unknown() {
        checks.push(Check::unknown("Background apps", &bg_apps));
    } else if low_end && bg_apps_on && !is_win11 {
        checks.push(Check::new(
            "Background apps",
            Status::Warn,
            "Store apps can run in the background",
            2,
            "Turn off (fix available)",
        ).with(&bg_apps));
    }

    // --- Calm Windows: Widgets, tips and ads, overlays (read only) -------
    // Only judged when the values were read, so a PC we couldn't read is
    // never flagged. Not set counts as on, because that's Windows' default.
    // A value Windows wouldn't give is Couldn't verify, never "on".
    let widgets_read = r.calm_regs.iter().any(|x| x.name == "TaskbarDa");
    let widgets_on = is_win11 && noise::still_on("widgets", &r.calm_regs);
    let widgets_blocked = noise::read_error("widgets", &r.calm_regs);
    if is_win11 && widgets_read && widgets_blocked.is_some() && !widgets_on {
        checks.push(Check::unknown("Widgets", &state::blocked(widgets_blocked.as_deref().unwrap_or_default())));
    } else if is_win11 && widgets_read {
        if widgets_on {
            checks.push(Check::new(
                "Widgets",
                Status::Warn,
                "Widgets and web results in Start search are on",
                2,
                "Turn off (fix available)",
            ));
        } else {
            checks.push(Check::new("Widgets", Status::Good, "Off", 0, ""));
        }
    }
    let tips_read = r.calm_regs.iter().any(|x| x.path == crate::paths::CONTENT_DELIVERY);
    let tips_on = noise::still_on("tips", &r.calm_regs);
    let tips_blocked = noise::read_error("tips", &r.calm_regs);
    if tips_read && tips_blocked.is_some() && !tips_on {
        checks.push(Check::unknown("Tips and ads", &state::blocked(tips_blocked.as_deref().unwrap_or_default())));
    } else if tips_read {
        if tips_on {
            checks.push(Check::new(
                "Tips and ads",
                Status::Warn,
                "Windows tips, suggested apps or the advertising ID are on",
                1,
                "Turn off (fix available)",
            ));
        } else {
            checks.push(Check::new("Tips and ads", Status::Good, "Off", 0, ""));
        }
    }
    // Game overlays: read only. Steam's switch from its settings file, the
    // rest from the apps running now. Nothing is closed, blocked or changed.
    let running: Vec<String> = r.processes.as_deref().map(|p| p.iter().map(|x| x.name.clone()).collect()).unwrap_or_default();
    let overlays_found = crate::overlays::find(&r.overlay_files, r.processes.as_ref().ok().map(|_| running.as_slice()));
    let overlays_row = crate::overlays::row(&overlays_found, r.processes.is_ok());
    let rgb_row = crate::overlays::rgb_row(&noise::rgb_running(r.processes.as_deref().ok()));
    let mut noise = noise::summary(r.processes.as_deref().ok(), &r.calm_regs, is_win11, bg_apps_on && !is_win11, overlays_found);
    // Other optimizers: read only, never changed, closed or removed.
    let others = crate::optimizers::found(r.installed_apps.as_deref().unwrap_or_default(), &running);
    if !others.is_empty() {
        checks.push(Check::new("Other optimizers", Status::Info, format!("Found: {}", others.join(", ")), 0, crate::optimizers::TIP));
    }
    // FACEIT and the PawnIO driver: read only, never changed or removed.
    let clash = crate::anticheat::faceit_clash(r.installed_apps.as_deref().unwrap_or_default(), &running);
    if !clash.is_empty() {
        checks.push(Check::new("FACEIT and PawnIO", Status::Info, format!("FACEIT with {}", clash.join(", ")), 0, crate::anticheat::TIP));
    }
    // Is the PC ready for the anti-cheats installed? Read only, never changed.
    checks.extend(crate::anticheat::ready_rows(
        r.installed_apps.as_deref().unwrap_or_default(),
        &crate::anticheat::Security::read(r),
        r.windows_build,
    ));
    checks.push(overlays_row);
    if let Some(c) = rgb_row {
        checks.push(c);
    }

    // Windows 11's "Optimizations for windowed games" moves DirectX 10 and
    // 11 games in windowed or borderless mode to a faster way of showing
    // frames, which lowers input lag. The switch is in Settings from 22H2.
    let saved_windowed = crate::parse::windowed_optimizations(r.directx_settings.as_deref());
    let windowed = state::windowed(saved_windowed, r.windows_build, state::failed(&r.unreadable, "directx"));
    let windowed_off = match &windowed {
        Some(v) if v.is_off() => {
            checks.push(Check::new(
                "Windowed games",
                Status::Warn,
                "Optimizations for windowed games are off",
                2,
                "Lowers input lag in borderless and windowed games (fix available)",
            ).with(v));
            Some(saved_windowed == Some(false))
        }
        Some(v) if v.is_on() => {
            checks.push(Check::new("Windowed games", Status::Good, "Optimizations for windowed games are on", 0, "").with(v));
            None
        }
        Some(v) => {
            checks.push(Check::unknown("Windowed games", v));
            None
        }
        None => None,
    };

    // --- Mouse: Enhance pointer precision --------------------------------
    // It speeds the pointer up when you move fast, so the same hand movement
    // turns the camera a different amount. Not an fps setting.
    let mouse = state::mouse_accel(r.mouse_accel_live, r.mouse_speed.as_deref(), state::failed(&r.unreadable, "mouse"));
    let mouse_accel_on = mouse.is_on();
    if mouse.is_off() {
        checks.push(Check::new("Mouse", Status::Good, "Enhance pointer precision is off", 0, "").with(&mouse));
    } else if mouse_accel_on {
        checks.push(Check::new(
            "Mouse",
            Status::Info,
            "Enhance pointer precision is on",
            0,
            "It changes how far the pointer moves with how fast you move. Many players aim more evenly with it off (fix available).",
        ).with(&mouse));
    } else {
        checks.push(Check::unknown("Mouse", &mouse));
    }

    // --- USB selective suspend ---------------------------------------------
    let usb = state::usb_suspend(r.usb_suspend_ac, state::failed(&r.unreadable, "usbSuspend"));
    let usb_suspend_on = usb.is_on();
    if usb_suspend_on {
        checks.push(Check::new(
            "USB power saving",
            Status::Info,
            "USB selective suspend is on",
            0,
            "Windows can put USB devices to sleep. If your mouse, headset or controller cuts out, turning this off can help (fix available).",
        ).with(&usb));
    } else if usb.is_off() {
        checks.push(Check::new("USB power saving", Status::Good, "USB selective suspend is off", 0, "").with(&usb));
    } else if r.power.is_ok() {
        // When the power plan itself couldn't be read, its row says so.
        checks.push(Check::unknown("USB power saving", &usb));
    }

    // --- USB hub power saving (Device Manager, per hub) --------------------
    // A different switch from selective suspend above: each hub's own
    // "Allow the computer to turn off this device to save power" box. It
    // belongs to the hub, not the power plan, so Game mode never changes it.
    // Only the hubs a mouse, keyboard or receiver is on count. The fix is
    // optional and only for a case that says desktop with no battery, so a
    // laptop's Modern Standby and battery life are never touched.
    let hub_desktop = !is_laptop && !r.device.has_battery && device::is_known_desktop(&r.device);
    let mut usb_hub_offer: Vec<crate::usb::HubPower> = Vec::new();
    if let Some(hubs) = r.usb_hubs.as_deref() {
        if let Some(v) = state::usb_hub_power(hubs) {
            let on: Vec<&crate::usb::HubPower> = hubs.iter().filter(|h| h.is_on()).collect();
            if v.is_on() {
                let names: Vec<&str> = on.iter().map(|h| h.name.as_str()).collect();
                let detail = if on.len() == 1 {
                    format!("Windows may turn off the hub your mouse or keyboard is on: {}", names[0])
                } else {
                    format!("Windows may turn off {} hubs your mouse or keyboard is on: {}", on.len(), join_and(&names))
                };
                let targets = crate::usb::hub_fix_targets(hubs);
                let (status, tip) = if hub_desktop && !targets.is_empty() {
                    (
                        Status::Warn,
                        "Device Manager's \"Allow the computer to turn off this device to save power\" box is ticked on it. If your mouse or keyboard cuts out or is slow to wake, unticking it can help (fix available, optional, needs admin).",
                    )
                } else if hub_desktop {
                    // A desktop, but the hub's power row didn't have the shape
                    // the fix may change, so there's nothing to offer.
                    (
                        Status::Info,
                        "Device Manager's \"Allow the computer to turn off this device to save power\" box is ticked on it. TweakHawk couldn't match this hub to the setting it changes, so it leaves it as it is. You can untick it in Device Manager > the hub > Power Management.",
                    )
                } else if is_laptop || r.device.has_battery {
                    (
                        Status::Info,
                        "Device Manager's \"Allow the computer to turn off this device to save power\" box is ticked on it. On a laptop TweakHawk leaves it as it is, so sleep (Modern Standby) and battery life aren't affected.",
                    )
                } else {
                    (
                        Status::Info,
                        "Device Manager's \"Allow the computer to turn off this device to save power\" box is ticked on it. TweakHawk only offers to change it when Windows says this PC is a desktop.",
                    )
                };
                checks.push(Check::new("USB hub power saving", status, detail, 0, tip).with(&v));
                if hub_desktop {
                    usb_hub_offer = targets;
                }
            } else if v.is_off() {
                checks.push(
                    Check::new("USB hub power saving", Status::Good, "Windows keeps the hubs your mouse and keyboard use awake", 0, "").with(&v),
                );
            } else {
                checks.push(Check::unknown("USB hub power saving", &v));
            }
        }
    }

    // --- Wi-Fi power saving (plugged in), only when online over Wi-Fi ------
    // The adapter can doze between packets to save power, which can make
    // ping jumpy. Only the plugged-in value is read or changed: on battery
    // Windows still saves power.
    let mut wifi_power_now = None;
    if r.network == NetworkKind::WiFi && r.power.is_ok() {
        let wifi = state::wifi_power_saving(r.wifi_power_ac, state::failed(&r.unreadable, "wifiPower"));
        if wifi.is_on() {
            wifi_power_now = r.wifi_power_ac;
            checks.push(Check::new(
                "Wi-Fi power saving",
                Status::Info,
                format!("Wi-Fi power saving is on while plugged in ({})", wifi_power_label(r.wifi_power_ac.unwrap_or(0))),
                0,
                "Your Wi-Fi adapter can doze between packets to save power, which can make ping jumpy in online games. It doesn't change fps (fix available).",
            ).with(&wifi));
        } else if wifi.is_off() {
            checks.push(Check::new("Wi-Fi power saving", Status::Good, "Maximum Performance while plugged in", 0, "").with(&wifi));
        } else {
            checks.push(Check::unknown("Wi-Fi power saving", &wifi));
        }
    }

    // --- PCIe Link State Power Management (plugged in only) ----------------
    // Only the plugged-in (AC) value is read or changed; battery (DC) is
    // left untouched so laptops keep their battery life.
    let mut pcie_aspm_now = None;
    if r.power.is_ok() && (r.pcie_aspm_ac.is_some() || state::failed(&r.unreadable, "pcieAspm").is_some()) {
        let pcie = state::pcie_aspm(r.pcie_aspm_ac, state::failed(&r.unreadable, "pcieAspm"));
        if pcie.is_on() {
            pcie_aspm_now = r.pcie_aspm_ac;
            checks.push(Check::new(
                "PCIe power saving",
                Status::Info,
                format!("PCIe Link State Power Management is on while plugged in ({})", pcie_aspm_label(r.pcie_aspm_ac.unwrap_or(0))),
                0,
                "Windows can lower PCIe link power while plugged in. Turning it off on AC is optional and leaves battery power saving alone (fix available).",
            ).with(&pcie));
        } else if pcie.is_off() {
            checks.push(Check::new("PCIe power saving", Status::Good, "Off while plugged in", 0, "").with(&pcie));
        } else {
            checks.push(Check::unknown("PCIe power saving", &pcie));
        }
    }

    // --- Screen off on battery, only on a PC with a battery -----------------
    // A lit screen drains a laptop battery fastest. Only the on-battery
    // value is read for the row; plugged in and sleep are left alone.
    let mut screen_off_now = None;
    // The battery driver's answer, UPS left out, decides: the same as This
    // PC's card, so a desktop with a UPS isn't offered this. Win32_Battery
    // (`has_battery`) lists a UPS too, so it isn't used. If the driver
    // couldn't be read, only a laptop or tablet counts.
    let on_battery_pc = r.system_battery.unwrap_or(is_laptop);
    if let Some(c) = crate::battery::row(on_battery_pc, r.screen_off_battery) {
        if crate::battery::screen_off(on_battery_pc, r.screen_off_battery) == crate::battery::ScreenOff::Offer {
            screen_off_now = r.screen_off_battery;
        }
        checks.push(c);
    }

    // --- Do Not Disturb while gaming (Windows 11 22H2 and later) ----------
    // Microsoft doesn't document where Windows keeps this switch, so we never
    // guess: the row says so and gives the steps.
    if r.windows_build >= state::WIN11_22H2 {
        let dnd = state::Verdict::unknown(
            "Couldn't verify: Windows doesn't say where it keeps this switch",
            "Not read: Microsoft doesn't document where this setting is stored, so TweakHawk doesn't guess",
        );
        checks.push(Check::new(
            "Do Not Disturb",
            Status::Unknown,
            "Couldn't verify: Windows doesn't say where it keeps this switch",
            0,
            "To stop pop-ups while you play: Settings > System > Notifications > Turn on do not disturb automatically > When playing a game.",
        ).with(&dnd));
    }

    // --- Fast Startup and uptime (read only; the fix is optional) ----------
    let fast = state::fast_startup(
        r.hiberboot,
        r.hiberboot_policy,
        r.hibernate_enabled,
        r.hibernate_default,
        r.hiber_file,
        state::failed(&r.unreadable, "fastStartup"),
    );
    let fast_startup_on = fast.is_on();
    // A policy that requires Fast Startup wins over the local switch, so
    // turning that off would change nothing: no fix is offered then.
    let fast_required = state::fast_startup_required(&fast);
    if fast_required {
        checks.push(Check::new(
            "Fast Startup",
            Status::Info,
            "On, required by a policy on this PC",
            0,
            "A policy on this PC (Require use of fast startup) keeps Fast Startup on, so TweakHawk leaves it alone. Whoever manages this PC can change it. Restart always does a full, clean start.",
        ).with(&fast));
    } else if fast_startup_on {
        checks.push(Check::new(
            "Fast Startup",
            Status::Info,
            "Fast Startup is on",
            0,
            "Shut down saves Windows' core and drivers to disk so your PC starts faster. Restart always does a full, clean start. You can turn it off in Fixes (optional).",
        ).with(&fast));
    } else if fast.is_off() {
        let hibernation_off = fast.source.to_lowercase().contains("hibernation");
        let detail = if hibernation_off { "Off, because hibernation is off" } else { "Fast Startup is off" };
        checks.push(Check::new("Fast Startup", Status::Info, detail, 0, "").with(&fast));
    } else {
        checks.push(Check::unknown("Fast Startup", &fast));
    }
    // --- Ultimate Performance (desktop only, optional) ------------------
    // Windows hides this plan on most PCs. Never on a laptop or a PC with a
    // battery (it keeps everything awake), never on a dual-CCD X3D chip
    // (AMD's driver needs Balanced), and only when there's no copy yet.
    let ultimate_offer = match &r.power {
        Ok(power) if !is_laptop && !r.device.has_battery && device::is_known_desktop(&r.device) && !x3d => {
            let has_ultimate = power.plans.iter().any(|p| p.guid.eq_ignore_ascii_case(ULTIMATE_GUID) || p.name.to_lowercase().contains("ultimate"));
            // A custom plan in use (a translated Ultimate copy, Bitsum's,
            // an OEM one) is left alone: no second copy on top of it.
            let custom = !is_slow_plan(power) && !power.active_guid.eq_ignore_ascii_case(HIGH_PERF_GUID);
            (!has_ultimate && !custom).then(|| active_plan(power))
        }
        _ => None,
    };
    // --- Hibernation (read only; the fix is desktop-only and optional) -----
    // Laptops use it to save your work when the battery runs low, so they
    // never get the fix. Only a case that says desktop counts.
    let hib = state::hibernation(r.hibernate_enabled, r.hibernate_default, r.hiber_file, state::failed(&r.unreadable, "fastStartup"));
    // A battery (laptop, or a UPS on a desktop) means Windows may hibernate
    // to save work when it runs low, so the fix needs none.
    let known_desktop = !is_laptop && !r.device.has_battery && device::is_known_desktop(&r.device);
    let hiber_size = r.hiber_bytes.filter(|b| *b > 0);
    let windows_drive = r.disk.as_ref().map(|d| d.drive.clone()).unwrap_or_else(|_| "C:".into());
    let hiber_place = format!("{windows_drive}\\hiberfil.sys");
    let mut hiber_offer = None;
    if hib.is_on() {
        let detail = match hiber_size {
            Some(b) => format!("On. Its file, hiberfil.sys, takes {}", crate::cleanup::size_words(b)),
            None => "Hibernation is on".to_string(),
        };
        let tip = if is_laptop {
            "Laptops use hibernation to save your work when the battery runs low, so TweakHawk leaves it on."
        } else if known_desktop && hiber_size.is_some() && !fast_required {
            "Hibernation saves what's open to disk so the PC can power off and pick up where it was. Fast Startup uses the same file. If you never hibernate this desktop, turning it off frees that space (fix available, optional)."
        } else {
            "Hibernation saves what's open to disk so the PC can power off and pick up where it was. Fast Startup uses the same file."
        };
        checks.push(Check::new("Hibernation", Status::Info, detail, 0, tip).with(&hib));
        if known_desktop && !fast_required {
            hiber_offer = hiber_size.map(|b| (b, hiber_place.clone(), fast_startup_on));
        }
    } else if hib.is_off() {
        checks.push(Check::new("Hibernation", Status::Info, "Hibernation is off", 0, "").with(&hib));
    } else {
        checks.push(Check::unknown("Hibernation", &hib));
    }

    if let Some(ms) = r.uptime_ms {
        let long = ms / 86_400_000 >= state::LONG_UPTIME_DAYS;
        let tip = match (long, fast_startup_on) {
            (true, true) if fast_required => {
                "With Fast Startup on, Shut down doesn't fully restart Windows: it saves Windows' core and drivers and loads them back, so this keeps counting. Restart gives a clean start."
            }
            (true, true) => {
                "With Fast Startup on, Shut down doesn't fully restart Windows: it saves Windows' core and drivers and loads them back, so this keeps counting. Restart gives a clean start, or turn off Fast Startup in Fixes."
            }
            (true, false) => "A Restart now and then gives Windows and your drivers a clean start.",
            _ => "",
        };
        checks.push(Check::new("Uptime", Status::Info, format!("Running for {}, as Windows counts it", state::uptime_text(ms)), 0, tip));
    }

    // --- Delivery Optimization: sharing updates with other PCs -------------
    // Read only. Turning sharing off never stops Windows Update: updates
    // still come straight from Microsoft. A policy that decides it is left alone.
    let dlv = state::delivery_sharing(r.do_policy, r.do_settings, r.do_config, state::failed(&r.unreadable, "deliveryOptimization"));
    let dlv_managed = state::delivery_policy_managed(&dlv);
    let delivery_sharing_on = dlv.is_on() && !dlv_managed;
    if dlv.is_unknown() {
        checks.push(Check::unknown("Delivery Optimization", &dlv));
    } else if dlv_managed {
        let detail = if dlv.is_on() { "Sharing updates with other PCs, set by a policy" } else { "Not sharing updates with other PCs, set by a policy" };
        checks.push(Check::new(
            "Delivery Optimization",
            Status::Info,
            detail,
            0,
            "A policy on this PC decides how Windows shares updates, so TweakHawk leaves it alone. Whoever manages this PC can change it.",
        ).with(&dlv));
    } else if dlv.is_on() {
        let detail = match state::delivery_mode(r.do_policy, r.do_settings, r.do_config) {
            Some(2) => "Sharing updates with a group of PCs",
            Some(3) => "Sharing updates with PCs on your network and the internet",
            Some(_) => "Sharing updates with PCs on your local network",
            None => "Sharing updates with PCs on your local network (Windows' default)",
        };
        checks.push(Check::new(
            "Delivery Optimization",
            Status::Info,
            detail,
            0,
            "Windows can upload parts of updates and Store apps it downloaded to other PCs. Turning sharing off stops those uploads, and Windows Update keeps working, downloading straight from Microsoft. You can turn it off in Fixes (optional).",
        ).with(&dlv));
    } else {
        checks.push(Check::new("Delivery Optimization", Status::Info, "Not sharing updates with other PCs", 0, "").with(&dlv));
    }

    // --- Accessibility shortcuts: Sticky, Filter and Toggle Keys -----------
    // Read only. Only the shortcut can be turned off; a feature you have
    // running is left alone, shortcut and all.
    let (acc_flags, acc_live) = state::access_flags(&r.access_live, &r.access_saved);
    let acc = state::access_hotkeys(acc_flags, acc_live, state::failed(&r.unreadable, "accessHotkeys"));
    if acc.is_unknown() {
        checks.push(Check::unknown("Accessibility shortcuts", &acc));
    } else if acc.is_on() {
        let names: Vec<&str> = ["Sticky Keys", "Filter Keys", "Toggle Keys"]
            .iter()
            .zip(acc_flags)
            .filter(|(_, f)| f.is_some_and(crate::parse::hotkey_armed))
            .map(|(n, _)| *n)
            .collect();
        checks.push(Check::new(
            "Accessibility shortcuts",
            Status::Info,
            format!("{} can switch on from the keyboard mid-game", join_and(&names)),
            0,
            "Pressing Shift five times, or holding right Shift or Num Lock, can open an Accessibility box mid-game. You can turn off just the shortcuts in Fixes (optional). The features stay in Settings > Accessibility > Keyboard.",
        ).with(&acc));
    } else {
        checks.push(Check::new("Accessibility shortcuts", Status::Info, "No Accessibility shortcut can pop up mid-game", 0, "").with(&acc));
    }
    let access_armed = acc.is_on().then_some(acc_flags);

    // --- Copilot: the older sidebar's policy (Windows 11 only) -------------
    // Read only. The PC's policy wins and is left alone. The new Copilot
    // app ignores this policy, so the row says how to remove that app.
    let mut copilot_on = false;
    if r.windows_build >= state::WIN11 {
        let cop = state::copilot(r.copilot_policy_machine, r.copilot_policy_user, state::failed(&r.unreadable, "copilot"));
        let managed = cop.source == state::COPILOT_FROM_POLICY;
        let new_app = "The new Copilot app doesn't follow this setting. To remove it, go to Settings > Apps > Installed apps.";
        if cop.is_unknown() {
            checks.push(Check::unknown("Copilot", &cop));
        } else if managed {
            let detail = if cop.is_on() { "The older Copilot sidebar is allowed by a policy" } else { "The older Copilot sidebar is turned off by a policy" };
            checks.push(Check::new(
                "Copilot",
                Status::Info,
                detail,
                0,
                format!("A policy on this PC decides this, so TweakHawk leaves it alone. {new_app}"),
            ).with(&cop));
        } else if cop.is_on() {
            copilot_on = true;
            checks.push(Check::new(
                "Copilot",
                Status::Info,
                "The older Copilot sidebar is allowed",
                0,
                format!("You can turn the older sidebar off in Fixes (optional). {new_app}"),
            ).with(&cop));
        } else {
            checks.push(Check::new("Copilot", Status::Info, "The older Copilot sidebar is turned off", 0, new_app).with(&cop));
        }
    }

    // --- Recall: snapshots (only where Recall is switched on) ---------------
    // Read only. Recall only saves snapshots if you turned it on in
    // Settings. The PC's policies win and are left alone.
    let mut recall_fix = false;
    let recall = state::recall_snapshots(
        r.recall_feature,
        r.recall_allow_machine,
        r.recall_policy_machine,
        r.recall_policy_user,
        state::failed(&r.unreadable, "recall"),
    );
    if let Some(rec) = recall {
        let settings = "Settings > Privacy & security > Recall & snapshots";
        if rec.is_unknown() {
            checks.push(Check::unknown("Recall", &rec));
        } else if rec.source == state::RECALL_FROM_POLICY {
            let detail = if rec.is_on() { "Recall is allowed to save snapshots, set by a policy" } else { "Recall can't save snapshots, set by a policy" };
            checks.push(Check::new(
                "Recall",
                Status::Info,
                detail,
                0,
                "A policy on this PC decides this, so TweakHawk leaves it alone. Whoever manages this PC can change it.",
            ).with(&rec));
        } else if rec.is_on() {
            let supported = state::recall_policy_supported(r.windows_build, r.windows_ubr, r.edition_id.as_deref());
            recall_fix = supported;
            let tip = if supported {
                format!("Recall only saves snapshots if you turned it on in {settings}. You can stop it saving them in Fixes (optional). Windows then deletes the snapshots it has, and Undo can't bring those back.")
            } else {
                format!("Recall only saves snapshots if you turned it on. To stop it, use {settings}. The policy TweakHawk would use needs Windows 11 24H2 (26100.3915 or later) on Pro, Enterprise or Education.")
            };
            checks.push(Check::new("Recall", Status::Info, "Recall is installed and allowed to save snapshots", 0, tip).with(&rec));
        } else {
            checks.push(Check::new("Recall", Status::Info, "Recall is set not to save snapshots", 0, "").with(&rec));
        }
    }

    // --- RAM bloat: Store apps, browsers and apps that come back -----------
    // The Store and browser fixes only add policy values; a policy someone
    // else set is left alone. The radar only reads: nothing is removed.
    let packages = r.app_packages.as_deref();
    let deny_now = crate::bloat::deny_entries(r.app_privacy_deny.as_ref()).unwrap_or_default();
    if let Some(installed) = packages {
        noise.bloat = crate::bloat::radar(installed, r.package_processes.as_deref(), &deny_now);
        let names: Vec<&str> = noise.bloat.iter().map(|b| b.name.as_str()).collect();
        if names.is_empty() {
            checks.push(Check::new("Preinstalled apps", Status::Info, "None of the usual preinstalled apps found", 0, ""));
        } else {
            let shown = if names.len() > 4 { format!("{} and {} more", names[..4].join(", "), names.len() - 4) } else { join_and(&names) };
            checks.push(Check::new(
                "Preinstalled apps",
                Status::Info,
                format!("Found: {shown}"),
                0,
                "See what each one does under Background noise. If you don't use one, remove it yourself in Settings > Apps > Installed apps. TweakHawk never removes apps.",
            ));
        }
    }
    let mut store_fix = None;
    if is_win11 {
        let store = crate::bloat::store_background(r.app_privacy_mode, r.app_privacy_deny.as_ref(), packages, state::failed(&r.unreadable, "appPrivacy"));
        if let Some(v) = store {
            let installed = packages.unwrap_or_default();
            let adds: Vec<&'static str> = crate::bloat::pending(installed, &deny_now).into_iter().map(|(_, label)| label).collect();
            let per_app = "Settings > Apps > Installed apps > the app > Advanced options > Background apps permissions";
            if v.is_unknown() {
                checks.push(Check::unknown("Store apps in background", &v));
            } else if v.source == crate::bloat::STORE_FROM_POLICY {
                let detail = if v.is_on() { "A policy lets every app run in the background" } else { "A policy keeps every app from running in the background" };
                checks.push(Check::new("Store apps in background", Status::Info, detail, 0, "A policy on this PC decides this, so TweakHawk leaves it alone.").with(&v));
            } else if v.is_on() {
                let detail = format!("{} can run in the background", join_and(&adds));
                if !crate::bloat::policy_edition(r.edition_id.as_deref()) {
                    checks.push(Check::new(
                        "Store apps in background",
                        Status::Info,
                        detail,
                        0,
                        format!("Windows Home doesn't follow the background apps policy, so turn each one off yourself in {per_app}: Never."),
                    ).with(&v));
                } else {
                    match crate::bloat::store_targets(r.app_privacy_mode, r.app_privacy_deny.as_ref(), installed) {
                        Ok(targets) if !targets.is_empty() => {
                            let changes = preview::registry_changes(&targets, |_, name| {
                                if name == crate::bloat::MODE_VALUE {
                                    r.app_privacy_mode.map(RegData::Dword)
                                } else {
                                    r.app_privacy_deny.clone()
                                }
                            });
                            store_fix = Some((changes, adds.clone()));
                            checks.push(Check::new(
                                "Store apps in background",
                                Status::Info,
                                detail,
                                0,
                                "They use RAM even when you never open them. You can keep them from running in the background in Fixes (optional).",
                            ).with(&v));
                        }
                        Ok(_) => checks.push(Check::new("Store apps in background", Status::Info, detail, 0, "").with(&v)),
                        Err(why) => checks.push(Check::new("Store apps in background", Status::Info, detail, 0, format!("{why} You can still turn each one off in {per_app}.")).with(&v)),
                    }
                }
            } else {
                checks.push(Check::new("Store apps in background", Status::Info, "Noisy preinstalled apps can't run in the background", 0, "").with(&v));
            }
        }
    }
    if let Some((_, adds)) = &store_fix {
        noise.sources.retain(|x| x.id != "storeApps");
        noise.sources.push(NoiseSource {
            id: "storeApps".into(),
            // Only the ones running now: the card says "Running".
            apps: noise.bloat.iter().filter(|b| b.running && adds.contains(&b.name.as_str())).map(|b| b.name.clone()).collect(),
            fix: Some("store-bg-deny".into()),
        });
    }

    let mut browser_fix = None;
    if let Some(v) = crate::bloat::browser_background(&r.browsers, state::failed(&r.unreadable, "browserPolicy")) {
        let names = crate::bloat::browser_names(&r.browsers);
        let targets = crate::bloat::browser_targets(&r.browsers);
        if v.is_unknown() {
            checks.push(Check::unknown("Browsers in background", &v));
        } else if !targets.is_empty() {
            let changes = preview::registry_changes(&targets, |_, _| None);
            // Only the browsers the fix would change: one a policy already
            // set is left alone, so it isn't named.
            let open = crate::bloat::browser_target_names(&r.browsers);
            browser_fix = Some((changes, open.clone()));
            checks.push(Check::new(
                "Browsers in background",
                Status::Info,
                format!("{} can keep running after you close {}", join_and(&open), crate::bloat::it_or_them(&open)),
                0,
                "It stays in memory to open faster. You can turn that off in Fixes (optional).",
            ).with(&v));
        } else if v.is_on() {
            checks.push(Check::new(
                "Browsers in background",
                Status::Info,
                format!("A policy lets {} keep running after you close {}", join_and(&names), crate::bloat::it_or_them(&names)),
                0,
                "A policy on this PC decides this, so TweakHawk leaves it alone.",
            ).with(&v));
        } else {
            checks.push(Check::new("Browsers in background", Status::Info, format!("{} {} when you close it", join_and(&names), crate::bloat::closes(&names)), 0, "").with(&v));
        }
    }

    let restart = state::restart_apps(r.restart_apps, state::failed(&r.unreadable, "restartApps"));
    let restart_apps_on = restart.is_on();
    if restart.is_unknown() {
        checks.push(Check::unknown("Restart apps", &restart));
    } else if restart_apps_on {
        checks.push(Check::new(
            "Restart apps",
            Status::Info,
            "Apps you left open come back after you sign in",
            0,
            "They start before your game and use RAM. You can turn this off in Fixes (optional), or in Settings > Accounts > Sign-in options.",
        ).with(&restart));
    } else {
        checks.push(Check::new("Restart apps", Status::Info, "Apps you left open don't come back after you sign in", 0, "").with(&restart));
    }

    // --- Xbox mode: read only, from the Windows version --------------------
    // Windows keeps no switch TweakHawk can read, and TweakHawk never turns
    // hidden Windows features on or off.
    if let Some(v) = state::xbox_mode(r.windows_build, r.windows_ubr) {
        let place = "Settings > Gaming > Xbox mode";
        let no_xbox_app = packages.is_some_and(|p| !p.iter().any(|f| crate::bloat::package_name(f).is_some_and(|n| n.eq_ignore_ascii_case("Microsoft.GamingApp"))));
        let app_note = if no_xbox_app { " It opens the Xbox app, which isn't installed." } else { "" };
        if v.is_off() {
            checks.push(Check::new(
                "Xbox mode",
                Status::Info,
                "Not on this Windows version yet",
                0,
                format!("Xbox mode, a full screen view for playing with a controller, comes with Windows 11 24H2 and 25H2 updates from April 2026. Microsoft turns it on a few PCs at a time.{app_note}"),
            ).with(&v));
        } else {
            checks.push(Check::new(
                "Xbox mode",
                Status::Info,
                "Windows doesn't say whether Xbox mode is on",
                0,
                format!("To check it yourself, go to {place}. Microsoft turns it on a few PCs at a time, so it may not show yet. TweakHawk never turns hidden Windows features on or off.{app_note}"),
            ).with(&v));
        }
    }

    // Every row says how it was checked.
    for c in checks.iter_mut() {
        if c.source.is_none() {
            c.source = state::source_for(&c.area).map(str::to_string);
        }
    }

    // --- Score: start at 100, take off each penalty -----------------------
    let lost: u32 = checks.iter().map(|c| c.penalty).sum();
    let score = 100u32.saturating_sub(lost);

    let mode_low = power_mode_low(r, target.is_some(), on_battery);
    let facts = Facts {
        power_target: target,
        is_laptop,
        device: kind,
        built_in,
        on_battery,
        saver_on,
        screen_on_built_in,
        game_mode_off,
        dvr_on,
        anim_on,
        transparency_on,
        bg_apps_on,
        widgets_on,
        tips_on,
        windowed_off,
        is_win11,
        startup,
        sched_tasks: r.scheduled_tasks.as_ref().map(|t| crate::tasks::task_choices(t)).unwrap_or_default(),
        temp_bytes,
        low_end,
        penalties: checks.iter().map(|c| (c.area.clone(), c.penalty)).collect(),
        driver_old_days,
        gpu_name: gpu_name.clone(),
        ram_slow,
        refresh_low,
        x3d,
        x3d_plan_wrong,
        x3d_driver_missing,
        power_mode_low: mode_low,
        pcie_narrow,
        rebar_off,
        active_plan: r.power.as_ref().ok().map(active_plan),
        directx_now: r.directx_settings.clone(),
        mouse_accel_on,
        usb_suspend_on,
        usb_hub_offer,
        wifi_power_now,
        pcie_aspm_now,
        trim_off: r.drive_media == MediaType::Ssd && r.trim_on == Some(false),
        vrr_step: main_screen.is_some_and(|d| d.vrr_capable == Some(true)) && vrr_windows == Some(false),
        screen_off_now,
        hags_now: r.gpu_scheduling.filter(|v| *v == preview::HAGS_ON || *v == preview::HAGS_OFF),
        fast_startup_on: fast_startup_on && !fast_required,
        delivery_sharing_on,
        access_flags: access_armed,
        access_saved: r.access_saved.clone(),
        copilot_on,
        recall_fix,
        store_fix,
        browser_fix,
        restart_apps_on,
        shader_bytes,
        crash_bytes: r.crash_dump_bytes.unwrap_or(0),
        recycle_bin: r.recycle_bin,
        windows_temp_bytes: r.windows_temp_bytes.unwrap_or(0),
        launcher_caches: r.launcher_caches.clone(),
        hiber_offer,
        ultimate_offer,
    };
    let presets = crate::gpu::presets_info(r, &gpu_name, low_end);

    let windows = if is_win11 { "Windows 11" } else { "Windows 10" };
    let pc = PcInfo {
        name: r.computer_name.clone(),
        kind: kind.label().into(),
        os: format!("{windows} (build {})", r.windows_build),
        cpu: format!("{} ({} threads)", r.cpu_name, r.cores),
        gpu: if gpu_name.is_empty() { "Unknown".into() } else { gpu_name },
        ram: ram_text,
        storage,
        windows: crate::winver::version_text(r.windows_build, r.windows_ubr),
    };

    ScanReport {
        fixes: fix_list(&facts),
        checks,
        score,
        pc,
        looks_low_end: low_end,
        is_admin: r.is_admin,
        presets,
        device: kind,
        built_in_graphics: built_in,
        two_gpus: device::has_two_gpus(gpu_list),
        noise,
        known_good: None,
        drift: None,
    }
}

/// The screen is plugged into a built-in chip. The name decides when we know
/// it. DirectX's video memory breaks the tie for a name we don't know:
/// built-in chips have almost none of their own (a streaming app's virtual
/// screen has none either, so those are left out by name).
fn screen_is_on_built_in(d: &DisplayReading) -> bool {
    if device::is_built_in(&d.adapter) {
        return true;
    }
    let unknown = !device::is_dedicated(&d.adapter) && !device::is_virtual(&d.adapter) && !d.adapter.is_empty();
    unknown && d.adapter_vram.is_some_and(|v| v > 0 && v < 1 << 30)
}

fn could_not_read(area: &str, error: &str) -> Check {
    Check::unknown(area, &state::Verdict::unknown(format!("Couldn't verify: {error}"), "Windows didn't answer"))
}

/// Where to get a new driver, and the version in the maker's own style.
fn driver_place(gpu: &GpuReading) -> (String, &'static str) {
    let name = &gpu.name;
    if name.contains("NVIDIA") {
        let version = parse::nvidia_version(&gpu.driver_version).unwrap_or_else(|| gpu.driver_version.clone());
        (version, "nvidia.com/drivers or the NVIDIA app")
    } else if name.contains("AMD") || name.contains("Radeon") {
        (gpu.driver_version.clone(), "amd.com/en/support or AMD Software")
    } else if name.contains("Intel") {
        (gpu.driver_version.clone(), "intel.com driver support or Windows Update")
    } else {
        (gpu.driver_version.clone(), "your GPU maker's website")
    }
}

/// Adds up apps that run as many processes (Chrome, Discord...) and drops
/// Windows' own bookkeeping entries.
fn group_processes(rows: &[ProcessSample]) -> Vec<ProcessSample> {
    let skip = ["idle", "system", "registry", "memory compression", "system idle process"];
    noise::group(rows).into_iter().filter(|p| !skip.contains(&p.name.to_lowercase().as_str())).collect()
}

/// Builds the fix list from what the scan found. Each fix is off unless it's
/// safe, and the person still turns on the ones they want.
/// Where a launcher's cache lives, for "What will this change?".
fn launcher_place(name: &str) -> String {
    match name {
        "Steam" => r"AppData\Local\Steam\htmlcache".into(),
        "Discord" => r"AppData\Roaming\discord: Cache, Code Cache, GPUCache".into(),
        "Epic Games" => r"AppData\Local\EpicGamesLauncher\Saved\webcache".into(),
        other => other.into(),
    }
}

fn fix_list(f: &Facts) -> Vec<Fix> {
    let mut fixes = Vec::new();
    let fix = |id: &str, title: String, why: &str, risk: Risk, gain: u32| Fix {
        id: id.into(),
        title,
        why: why.into(),
        risk,
        undoable: true,
        needs_admin: false,
        info_only: false,
        gain,
        how_to: None,
        selected: risk == Risk::Safe,
        apps: None,
        tasks: None,
        bytes: None,
        changes: vec![],
        restart: preview::restart_for(id).map(Into::into),
        trial: false,
        tier: crate::model::Tier::Safe,
    };

    if let Some(target) = &f.power_target {
        let why = if f.is_laptop {
            "Keeps your CPU at full speed instead of saving power. On a laptop this drains the battery faster."
        } else {
            "Keeps your CPU at full speed instead of slowing down mid-game."
        };
        let mut p = fix(
            "power",
            format!("Switch power plan to {}", target.name),
            why,
            Risk::Safe,
            f.penalty("Power plan"),
        );
        let now = f.active_plan.as_ref().map(plan_text).unwrap_or_else(|| "Unknown".into());
        p.changes.push(preview::line("Power plan in use", "Power Options (powercfg /setactive)", now, plan_text(target)));
        fixes.push(p);
    }
    if let Some((now, top)) = f.refresh_low {
        let mut r = fix(
            "refresh",
            format!("Set your screen to {top} Hz"),
            &format!("It runs at {now} Hz now, so you only see {now} frames a second however many your PC makes."),
            Risk::Safe,
            f.penalty("Refresh rate"),
        );
        r.changes.push(preview::line("Refresh rate", "Main screen (Settings > Display > Advanced display)", format!("{now} Hz"), format!("{top} Hz")));
        fixes.push(r);
    }
    if f.game_mode_off {
        fixes.push(fix(
            "gamemode",
            "Turn on Windows Game Mode".into(),
            "Windows gives your game priority and pauses update installs while you play.",
            Risk::Safe,
            f.penalty("Game Mode"),
        ));
    }
    if f.dvr_on {
        fixes.push(fix(
            "dvr",
            "Turn off Xbox Game Bar capture".into(),
            if f.x3d {
                "Stops background recording. Game Bar itself stays on, because AMD's X3D driver uses it to spot games."
            } else {
                "Stops background recording. Win+Alt+R recording stops working until you undo."
            },
            Risk::Safe,
            f.penalty("Game Bar capture"),
        ));
    }
    if f.anim_on {
        fixes.push(fix(
            "vfx",
            "Visual effects: best performance".into(),
            "Turns off window animations, taskbar animations and shadows. Sign out and back in to see it.",
            Risk::Safe,
            f.penalty("Visual effects"),
        ));
    }
    if let Some(turned_off) = f.windowed_off {
        let mut w = fix(
            "windowed",
            "Turn on optimizations for windowed games".into(),
            "Borderless and windowed games get lower input lag, like fullscreen. Restart the game to see it.",
            Risk::Safe,
            f.penalty("Windowed games"),
        );
        // Someone switched it off in Settings, so leave the choice with them.
        w.selected = !turned_off;
        let now = f.directx_now.as_deref().filter(|t| !t.trim().is_empty());
        w.changes.push(preview::line(
            "Optimizations for windowed games",
            format!("{DIRECTX_USER}\\{DIRECTX_GLOBAL}"),
            now.map(|t| format!("\"{t}\"")).unwrap_or_else(|| "Not set (Windows default)".into()),
            format!("\"{}\"", crate::parse::with_directx_setting(now, "SwapEffectUpgradeEnable", "1")),
        ));
        fixes.push(w);
    }
    if f.transparency_on {
        let mut t = fix(
            "transparency",
            "Turn off transparency effects".into(),
            "Makes the taskbar and menus solid. Saves a little GPU work.",
            Risk::Safe,
            f.penalty("Transparency"),
        );
        // On a strong PC this barely matters, so we don't pick it for you.
        t.selected = f.low_end;
        fixes.push(t);
    }
    if !f.startup.is_empty() {
        let mut s = fix(
            "startup",
            format!("Choose startup apps to disable ({} found)", f.startup.len()),
            "Fewer apps in the background means more CPU and RAM for games. You pick each one.",
            Risk::Moderate,
            f.penalty("Startup apps"),
        );
        s.apps = Some(f.startup.clone());
        s.needs_admin = f.startup.iter().all(|a| a.needs_admin);
        s.changes.push(preview::line(
            "Each app you tick",
            "Settings > Apps > Startup (Windows' StartupApproved list)",
            "Starts with Windows",
            "Doesn't start with Windows",
        ));
        fixes.push(s);
    }
    if !f.sched_tasks.is_empty() {
        let n = f.sched_tasks.len();
        let mut s = fix(
            "sched-tasks",
            format!("Choose scheduled tasks to turn off ({n} found)"),
            "Other apps' tasks that start on their own (when you sign in, every day, every hour) can begin in the middle of a game. You pick each one, and none is picked for you. An updater keeps its app safe, so only turn one off if you'll update that app yourself. Undo turns them back on.",
            Risk::Moderate,
            0,
        );
        s.tasks = Some(f.sched_tasks.clone());
        // Most of these tasks belong to the whole PC.
        s.needs_admin = true;
        s.selected = false;
        s.changes.push(preview::line(
            "Each task you tick",
            "Task Scheduler (its Enabled switch)",
            "On",
            "Off (nothing is deleted)",
        ));
        fixes.push(s);
    }
    if f.bg_apps_on && !f.is_win11 {
        fixes.push(fix(
            "bgapps",
            "Stop Store apps running in the background".into(),
            "Saves RAM and CPU. Some Store apps (Mail, Phone Link) may stop sending notifications.",
            Risk::Moderate,
            f.penalty("Background apps"),
        ));
    }
    if f.widgets_on {
        fixes.push(fix(
            "widgets",
            "Turn off Widgets and web results in Start search".into(),
            "Widgets and its web views stop waking up in the background. Start search still finds your apps, files and settings.",
            Risk::Safe,
            f.penalty("Widgets"),
        ));
    }
    if f.tips_on {
        fixes.push(fix(
            "tips",
            "Turn off Windows tips, suggestions and ads".into(),
            "Stops tips pop-ups, suggested apps in Start and the advertising ID. Your own switches only. Windows services and updates aren't touched.",
            Risk::Safe,
            f.penalty("Tips and ads"),
        ));
    }
    if f.temp_bytes > 50 * 1_048_576 {
        let mut t = fix(
            "temp",
            format!("Clean {} MB of old temp files", thousands(mb(f.temp_bytes))),
            "Only files older than 1 day in your own temp folder. Frees space, but this one can't be undone.",
            Risk::Moderate,
            0,
        );
        t.undoable = false;
        t.bytes = Some(f.temp_bytes);
        t.changes.push(preview::line(
            "Temp files older than 1 day",
            "Your own temp folder (%TEMP%)",
            format!("{} MB", thousands(mb(f.temp_bytes))),
            "Deleted (can't be undone)",
        ));
        fixes.push(t);
    }
    if f.shader_bytes > SHADER_CACHE_MIN {
        // Advanced, behind a second confirm in the app: a reset for a cache
        // that went bad, never a cleanup.
        let mut c = fix(
            crate::cleanup::SHADER_RESET,
            crate::shader::reset_title(&format!("{} MB", thousands(mb(f.shader_bytes)))),
            crate::shader::RESET_WHY,
            Risk::Risky,
            0,
        );
        c.undoable = false;
        c.selected = false;
        c.bytes = Some(f.shader_bytes);
        c.changes.push(preview::line(
            "Shader cache files older than 1 day",
            crate::temp::shader_cache_places(),
            format!("{} MB", thousands(mb(f.shader_bytes))),
            "Deleted (can't be undone)",
        ));
        fixes.push(c);
    }
    if f.windows_temp_bytes > crate::cleanup::WINDOWS_TEMP_MIN {
        let size = crate::cleanup::size_words(f.windows_temp_bytes);
        let mut w = fix(
            "windows-temp",
            format!("Clean {size} of old Windows temp files"),
            "Only files older than 7 days in Windows' own Temp folder, the same rule Disk Cleanup uses. Installers and updates leave these behind. Frees space, not fps, and this one can't be undone.",
            Risk::Moderate,
            0,
        );
        w.undoable = false;
        w.selected = false;
        w.needs_admin = true;
        w.bytes = Some(f.windows_temp_bytes);
        w.changes.push(preview::line("Windows temp files older than 7 days", "Windows\\Temp", size, "Deleted (can't be undone)"));
        fixes.push(w);
    }
    let launcher_bytes: u64 = f.launcher_caches.iter().filter(|c| !c.running).map(|c| c.bytes).sum();
    let (closed, open) = crate::cleanup::launcher_names(&f.launcher_caches);
    if launcher_bytes > crate::cleanup::LAUNCHER_CACHE_MIN && !closed.is_empty() {
        let size = crate::cleanup::size_words(launcher_bytes);
        let names: Vec<&str> = closed.iter().map(String::as_str).collect();
        let mut why = format!(
            "Only files older than 1 day in {}'s built-in browser cache (store pages, news, chat images). Each launcher rebuilds it, so its pages may load a little slower once. Your games, logins and settings aren't touched. Frees space, not fps, and this one can't be undone.",
            join_and(&names)
        );
        if !open.is_empty() {
            let open: Vec<&str> = open.iter().map(String::as_str).collect();
            why.push_str(&format!(" {} is open, so its cache is skipped.", join_and(&open)));
        }
        let mut l = fix("launcher-cache", format!("Clear {size} of launcher web caches"), &why, Risk::Moderate, 0);
        l.undoable = false;
        l.selected = false;
        l.bytes = Some(launcher_bytes);
        for c in f.launcher_caches.iter().filter(|c| !c.running && c.bytes > 0) {
            l.changes.push(preview::line(
                format!("{} web cache, files older than 1 day", c.name),
                launcher_place(&c.name),
                crate::cleanup::size_words(c.bytes),
                "Deleted (can't be undone)",
            ));
        }
        fixes.push(l);
    }
    if f.crash_bytes > crate::cleanup::CRASH_DUMPS_MIN {
        let size = crate::cleanup::size_words(f.crash_bytes);
        let mut d = fix(
            "crash-dumps",
            format!("Delete {size} of old crash dumps"),
            "Copies of an app's memory that Windows saved when one of your apps crashed, for its makers to debug. Only files older than 1 day in your own CrashDumps folder. Frees space, not fps, and this one can't be undone.",
            Risk::Moderate,
            0,
        );
        d.undoable = false;
        d.selected = false;
        d.bytes = Some(f.crash_bytes);
        d.changes.push(preview::line(
            "Crash dumps older than 1 day",
            "AppData\\Local\\CrashDumps",
            size,
            "Deleted (can't be undone)",
        ));
        fixes.push(d);
    }
    if let Some(bin) = f.recycle_bin.filter(|b| b.bytes > crate::cleanup::RECYCLE_BIN_MIN) {
        let size = crate::cleanup::size_words(bin.bytes);
        let mut b = fix(
            "recycle-bin",
            format!("Empty the Recycle Bin ({size})"),
            "Deletes everything in the Recycle Bin on every drive, for good. Look inside it first: you can't get these files back afterwards. You tick a second box with the size to say yes, and it's left as it is if more goes in before Apply. Frees space, not fps.",
            Risk::Moderate,
            0,
        );
        b.undoable = false;
        b.selected = false;
        b.bytes = Some(bin.bytes);
        b.changes.push(preview::line(
            "Recycle Bin",
            "Every drive's Recycle Bin",
            format!("{size} in {} {}", thousands(bin.items), if bin.items == 1 { "item" } else { "items" }),
            "Emptied (can't be undone)",
        ));
        fixes.push(b);
    }
    if f.mouse_accel_on {
        let mut m = fix(
            "mouse",
            "Turn off Enhance pointer precision".into(),
            "The pointer then moves the same distance however fast you move the mouse, so your aim stays even. It changes how the mouse feels on the desktop too.",
            Risk::Moderate,
            0,
        );
        // How the mouse feels is personal, so we never pick it for you.
        m.selected = false;
        fixes.push(m);
    }
    if f.usb_suspend_on {
        let why = if f.is_laptop {
            "Stops Windows putting USB devices to sleep while plugged in, which can stop a mouse or headset cutting out. Uses a little more power."
        } else {
            "Stops Windows putting USB devices to sleep, which can stop a mouse, headset or controller cutting out."
        };
        let mut u = fix("usb-suspend", "Turn off USB selective suspend".into(), why, Risk::Moderate, 0);
        u.selected = false;
        // The plan in use when the fix runs: the power fix may switch it first.
        u.changes.push(preview::line(
            "USB selective suspend (plugged in)",
            format!("Power plan in use > USB settings ({USB_SUBGROUP} / {USB_SELECTIVE_SUSPEND})"),
            "On (1)",
            "Off (0)",
        ));
        fixes.push(u);
    }
    if !f.usb_hub_offer.is_empty() {
        // Optional and desktop-only. Never picked for you, no points and no
        // fps claim. Only the hubs a mouse, keyboard or receiver is on.
        let mut h = fix(
            "usb-hub-power",
            "Stop Windows turning off your mouse/keyboard USB hub".into(),
            "Unticks \"Allow the computer to turn off this device to save power\" in Device Manager, only on the USB hubs your mouse, keyboard or receiver is on. That can stop them cutting out or waking up slowly. The hubs use a little more power. It's a separate switch from USB selective suspend and stays the same in every power plan. Undo ticks it again.",
            Risk::Moderate,
            0,
        );
        h.selected = false;
        h.needs_admin = true;
        h.changes = preview::usb_hub_lines(&f.usb_hub_offer);
        fixes.push(h);
    }
    if let Some(now) = f.wifi_power_now {
        let why = if f.is_laptop {
            "Keeps your Wi-Fi adapter awake while plugged in, which can steady ping in online games. On battery Windows still saves power. It doesn't change fps."
        } else {
            "Keeps your Wi-Fi adapter awake, which can steady ping in online games. Uses a little more power. It doesn't change fps."
        };
        let mut w = fix("wifi-power", "Set Wi-Fi to Maximum Performance when plugged in".into(), why, Risk::Moderate, 0);
        w.selected = false;
        // The plan in use when the fix runs: the power fix may switch it first.
        w.changes.push(preview::line(
            "Wi-Fi power saving (plugged in)",
            format!("Power plan in use > Wireless Adapter Settings ({WIFI_SUBGROUP} / {WIFI_POWER_SAVING})"),
            format!("{} ({now})", wifi_power_label(now)),
            "Maximum Performance (0)",
        ));
        fixes.push(w);
    }
    if let Some(now) = f.pcie_aspm_now {
        let why = if f.is_laptop {
            "Turns off PCIe Link State Power Management while plugged in only. Battery power saving is left untouched. Optional; no guaranteed fps gain."
        } else {
            "Turns off PCIe Link State Power Management while plugged in. Uses a little more idle power. Optional; no guaranteed fps gain."
        };
        let mut p = fix("pcie-aspm", "Turn off PCIe power saving when plugged in".into(), why, Risk::Moderate, 0);
        p.selected = false;
        p.changes.push(preview::line(
            "PCIe Link State Power Management (plugged in)",
            format!("Power plan in use > PCI Express ({PCIE_SUBGROUP} / {PCIE_ASPM})"),
            format!("{} ({now})", pcie_aspm_label(now)),
            "Off (0)",
        ));
        fixes.push(p);
    }
    if f.trim_off {
        let mut tr = fix(
            "ssd-trim",
            "Turn on SSD TRIM".into(),
            "Lets Windows tell your SSD which blocks are free so writes stay fast as the drive fills. Runs as administrator; Undo puts the original value back, and that may only take effect after a restart.",
            Risk::Moderate,
            f.penalty("SSD TRIM"),
        );
        tr.selected = false;
        tr.needs_admin = true;
        tr.changes.push(preview::line(
            "SSD TRIM (NTFS)",
            format!(r"{FILE_SYSTEM}\NtfsDisableDeleteNotify"),
            "Off (1)",
            "On (0)",
        ));
        fixes.push(tr);
    }
    if let Some(now) = f.screen_off_now {
        let mut s = fix(
            "screen-off-battery",
            "Turn off the screen after 5 minutes on battery".into(),
            "Makes a charge last longer: the screen turns off after 5 minutes of no use on battery. Plugged in, and when the PC sleeps, stay as they are. It doesn't change fps.",
            Risk::Moderate,
            0,
        );
        s.selected = false;
        let now_text = crate::battery::timeout_text(now);
        s.changes.push(preview::line(
            "Turn off the screen after (on battery)",
            format!("Power plan in use > Display > Turn off display after, on battery ({VIDEO_SUBGROUP} / {VIDEO_IDLE})"),
            format!("{now_text} ({now})"),
            format!("{} ({})", crate::battery::timeout_text(crate::battery::SCREEN_OFF_TARGET), crate::battery::SCREEN_OFF_TARGET),
        ));
        fixes.push(s);
    }
    if f.hags_now == Some(preview::HAGS_OFF) {
        let mut h = fix(
            "hags",
            "Try hardware-accelerated GPU scheduling".into(),
            "Your graphics card hands its own work queue to the GPU. Some games run smoother and some stutter more: it depends on your card, its driver and the game. Restart your PC, play the same game as before, and Undo if it feels worse.",
            Risk::Moderate,
            f.penalty("GPU scheduling"),
        );
        h.selected = false;
        h.trial = true;
        h.needs_admin = true;
        fixes.push(h);
    }
    if f.fast_startup_on {
        // Optional: it trades a few seconds at start-up for a full start on
        // every Shut down. No points, and no FPS claim.
        let mut s = fix(
            "fast-startup",
            "Turn off Fast Startup".into(),
            "Shut down will then fully restart Windows and your drivers, the same as Restart does. Your PC may take a few seconds longer to start. Hibernation itself stays as it is.",
            Risk::Moderate,
            0,
        );
        s.selected = false;
        s.needs_admin = true;
        fixes.push(s);
    }
    if let Some((bytes, place, fast_on)) = &f.hiber_offer {
        // Optional and desktop-only. Frees disk space, never fps, so no
        // points. Undo turns hibernation back on.
        let size = crate::cleanup::size_words(*bytes);
        let mut h = fix(
            "hibernate-off",
            format!("Turn off Hibernation (Free {size})"),
            "Windows deletes hiberfil.sys and the Hibernate option goes away. Fast Startup needs that file, so it goes off too, and Shut down then fully restarts Windows. Sleep still works. Undo turns hibernation back on, and Windows makes the file again.",
            Risk::Moderate,
            0,
        );
        h.selected = false;
        h.needs_admin = true;
        h.changes = vec![
            preview::line("Hibernation", "powercfg /hibernate", "On", "Off"),
            preview::line("Hibernation file", place.clone(), size, "Deleted by Windows (Undo makes it again)"),
            preview::line("Fast Startup", "Needs the hibernation file", if *fast_on { "On" } else { "Off" }, "Off"),
        ];
        fixes.push(h);
    }
    if let Some(now) = &f.ultimate_offer {
        // Optional. Adds Windows' own hidden plan and turns it on. No points
        // and no fps claim: on most desktops it runs like High performance.
        let mut u = fix(
            "ultimate-plan",
            "Add and use the Ultimate Performance plan".into(),
            "Windows has a hidden power plan that keeps the CPU and other parts from napping between frames. It uses more power at idle and makes the PC run warmer. Undo switches back to your plan and removes the added one.",
            Risk::Moderate,
            0,
        );
        u.selected = false;
        u.changes = vec![
            preview::line("Power plans", "Power Options (powercfg /duplicatescheme)", "No Ultimate Performance plan", "Ultimate Performance (added)"),
            preview::line("Power plan in use", "Power Options (powercfg /setactive)", plan_text(now), "Ultimate Performance (added)"),
        ];
        fixes.push(u);
    }
    if f.delivery_sharing_on {
        // Optional: stops uploads to other PCs. Never Windows Update itself,
        // never a service, never the policy. No points, and no FPS claim.
        let mut d = fix(
            "delivery-opt",
            "Stop sharing Windows updates with other PCs".into(),
            "Windows stops uploading parts of updates and Store apps to other PCs. Windows Update keeps working and downloads straight from Microsoft. No Windows service is changed.",
            Risk::Moderate,
            0,
        );
        d.selected = false;
        d.needs_admin = true;
        fixes.push(d);
    }
    if let Some(flags) = f.access_flags {
        // Optional: only the shortcut bit of each feature that's off. Your
        // own account, no admin, changes right away. No FPS claim.
        let mut a = fix(
            "access-hotkeys",
            "Turn off the Sticky, Filter and Toggle Keys shortcuts".into(),
            "Stops Shift five times, or holding right Shift or Num Lock, from opening an Accessibility box mid-game. Only the shortcuts change: the features stay in Settings > Accessibility > Keyboard, and any you have on are left alone.",
            Risk::Moderate,
            0,
        );
        a.selected = false;
        let saved = &f.access_saved;
        a.changes = preview::registry_changes(&preview::hotkey_targets(flags), |path, _| {
            preview::ACCESS_SHORTCUTS.iter().position(|(_, p)| *p == path).and_then(|i| saved[i].clone()).map(RegData::Str)
        });
        fixes.push(a);
    }
    if f.copilot_on {
        let mut c = fix(
            "copilot-off",
            "Turn off the older Copilot sidebar".into(),
            "Sets your own Turn off Windows Copilot policy. The new Copilot app ignores it: to remove that app, go to Settings > Apps > Installed apps. Undo needs administrator too.",
            Risk::Moderate,
            0,
        );
        c.selected = false;
        c.needs_admin = true;
        fixes.push(c);
    }
    if f.recall_fix {
        let mut c = fix(
            "recall-off",
            "Stop Recall saving snapshots".into(),
            "Sets your own policy so Recall stops saving snapshots. Windows also deletes the snapshots it already saved, and Undo can't bring those back. Recall itself stays installed. Undo needs administrator too.",
            Risk::Moderate,
            0,
        );
        c.selected = false;
        c.needs_admin = true;
        fixes.push(c);
    }
    if let Some((changes, apps)) = &f.store_fix {
        let mut c = fix(
            "store-bg-deny",
            "Keep preinstalled Store apps from running in the background".into(),
            &format!(
                "Adds {} to the PC's list of apps that may never run in the background. Apps already on the list stay, and the apps stay installed and open as normal. Windows Settings will say some settings are managed by your organization. Phone Link stops showing phone notifications until you open it. Undo needs administrator too.",
                join_and(apps)
            ),
            Risk::Moderate,
            0,
        );
        c.selected = false;
        c.needs_admin = true;
        c.changes = changes.clone();
        fixes.push(c);
    }
    if let Some((changes, names)) = &f.browser_fix {
        let mut c = fix(
            "browser-bg",
            format!("Stop {} running after you close {}", join_and(names), crate::bloat::it_or_them(names)),
            "Sets the browser's own policies so it closes fully and doesn't start early with Windows. It may open a moment slower. The browser will say it's managed by your organization. A value a policy already set is left alone. Undo needs administrator too.",
            Risk::Moderate,
            0,
        );
        c.selected = false;
        c.needs_admin = true;
        c.changes = changes.clone();
        fixes.push(c);
    }
    if f.restart_apps_on {
        let mut c = fix(
            "restart-apps",
            "Don't reopen apps after you sign in".into(),
            "Apps you left open won't start again by themselves after a restart, so they don't take RAM before your game. Same as Settings > Accounts > Sign-in options.",
            Risk::Moderate,
            0,
        );
        c.selected = false;
        fixes.push(c);
    }

    // "Do it yourself" fixes: the app explains, you make the change.
    if let Some(days) = f.driver_old_days {
        let why = if days == i64::MAX {
            "Windows is using a basic driver, so games can't use your graphics card properly.".to_string()
        } else {
            format!(
                "Your driver is about {} months old. New drivers often fix stutter in new games.",
                days / 30
            )
        };
        fixes.push(Fix {
            id: "driver".into(),
            title: "Update your GPU driver".into(),
            why,
            risk: Risk::Moderate,
            undoable: true,
            needs_admin: true,
            info_only: true,
            gain: f.penalty("GPU driver"),
            how_to: Some(format!(
                "Download it from your GPU maker ({}). TweakHawk never downloads drivers for you.",
                if f.gpu_name.contains("NVIDIA") {
                    "the NVIDIA app"
                } else if f.gpu_name.contains("AMD") || f.gpu_name.contains("Radeon") {
                    "AMD Software: Adrenalin"
                } else if f.gpu_name.contains("Intel") {
                    "Intel's driver support page"
                } else {
                    "their website"
                }
            )),
            selected: false,
            apps: None,
            tasks: None,
            bytes: None,
            changes: vec![],
            restart: None,
            trial: false,
            tier: crate::model::Tier::Safe,
        });
    }
    let diy = |id: &str, title: String, why: String, gain: u32, how_to: &str| Fix {
        id: id.into(),
        title,
        why,
        risk: Risk::Safe,
        undoable: true,
        needs_admin: false,
        info_only: true,
        gain,
        how_to: Some(how_to.into()),
        selected: false,
        apps: None,
        tasks: None,
        bytes: None,
        changes: vec![],
        restart: None,
        trial: false,
        tier: crate::model::Tier::Safe,
    };
    if let Some(chip) = &f.screen_on_built_in {
        fixes.push(diy(
            "screen-cable",
            "Plug your screen into the graphics card".into(),
            format!("Your main screen runs on {chip}, so games can't use your graphics card properly."),
            f.penalty("Screen cable"),
            "Turn the PC off. Move the screen's cable (HDMI or DisplayPort) from the ports near the USB ports to the ports lower down, on the graphics card. Turn the PC on.",
        ));
    }
    if f.on_battery {
        fixes.push(diy(
            "charger",
            "Plug in the charger to play".into(),
            "Laptops slow down on battery to make it last, so games run worse until you plug in.".into(),
            f.penalty("Charger"),
            "Plug in the charger, then check again. If fps is still low, look for a power mode in your laptop's own app and pick Performance.",
        ));
    }
    if f.saver_on {
        fixes.push(diy(
            "battery-saver",
            "Turn off battery saver while you play".into(),
            "It lowers CPU speed and pauses background work.".into(),
            f.penalty("Battery saver"),
            "Click the battery icon on the taskbar and turn off Battery saver (Energy saver on Windows 11). Or open Settings > System > Power & battery.",
        ));
    }
    if f.device == DeviceKind::GamingLaptop {
        fixes.push(diy(
            "laptop-gpu",
            "Make games use your graphics card".into(),
            "Gaming laptops have two graphics chips. Windows sometimes runs a game on the slower built-in one.".into(),
            0,
            "Open Settings > System > Display > Graphics, pick your game (or add it with Browse), choose Options > High performance, then Save. If your laptop's own app (like Armoury Crate, Legion Space, OMEN Gaming Hub or Alienware Command Center) has a dGPU, Ultimate or Discrete mode, turning it on sends every frame straight to the screen for a few more fps and less lag. It needs a restart and uses more battery.",
        ));
        fixes.push(diy(
            "laptop-mode",
            "Turn on your laptop's performance mode".into(),
            "Most gaming laptops ship in a quiet mode that holds the CPU and graphics back.".into(),
            0,
            "Open your laptop's own app (like Armoury Crate, Legion Space, OMEN Gaming Hub, MSI Center or Alienware Command Center), plug in, and pick Performance or Turbo. Keep the vents clear: a hot laptop slows itself down.",
        ));
    } else if f.device == DeviceKind::Laptop {
        fixes.push(diy(
            "laptop-cool",
            "Keep your laptop cool and plugged in".into(),
            "Laptops slow themselves down when they get hot, and most of all with built-in graphics.".into(),
            0,
            "Play on a hard, flat surface (not a bed or lap) so the vents can breathe, and keep the charger in. If your laptop has its own app with a power mode, pick Performance.",
        ));
    }
    if f.built_in {
        fixes.push(diy(
            "built-in-games",
            "Game settings for built-in graphics".into(),
            "With no graphics card, the biggest fps gains come from the game's own settings.".into(),
            0,
            "In each game: set the resolution to 1280x720 or turn on FSR or XeSS upscaling, pick the Low preset, and turn off shadows and anti-aliasing first. Close the browser and launchers while you play. The full list is on the Graphics mode screen.",
        ));
    }
    if f.power_mode_low {
        fixes.push(diy(
            "power-mode",
            "Set Power mode to Best performance".into(),
            "Windows 11's Power mode is on a setting that saves energy over speed when plugged in.".into(),
            0,
            "Open Settings > System > Power & battery (Power on a desktop), find Power mode, and pick Best performance. It only changes how Windows uses power when plugged in, and you can pick Balanced again any time.",
        ));
    }
    if f.vrr_step {
        fixes.push(diy(
            "vrr-check",
            "Check variable and dynamic refresh rate".into(),
            "Your screen supports variable refresh rate, and Windows' switch for games is off. Dynamic refresh rate (DRR) stays optional because it can cap fps in some non-VRR games.".into(),
            0,
            "Open Settings > System > Display, click Advanced display to check your refresh rate (leave Dynamic refresh rate off unless you want it), and check Settings > System > Display > Graphics > Change default graphics settings > Variable refresh rate.",
        ));
    }
    if f.x3d_plan_wrong {
        fixes.push(diy(
            "x3d-balanced",
            "Use the Balanced power plan".into(),
            "Your Ryzen X3D chip has 3D V-Cache on one of its two core groups. AMD's driver moves games onto those cores only with Balanced.".into(),
            f.penalty("Power plan"),
            "Open Control Panel > Hardware and Sound > Power Options and pick Balanced. Keep Game Mode and Xbox Game Bar on too, since AMD's driver uses them to spot games.",
        ));
    }
    if f.x3d_driver_missing {
        fixes.push(diy(
            "x3d-driver",
            "Install AMD's chipset driver".into(),
            "It includes the 3D V-Cache driver that steers games to the right cores on your Ryzen X3D chip.".into(),
            f.penalty("X3D driver"),
            "Go to AMD's driver page yourself, pick Chipsets and your motherboard's socket and chipset (like AM5 X670), then install it and restart. TweakHawk never downloads or installs drivers.",
        ));
    }
    if let Some((now, max)) = f.pcie_narrow {
        fixes.push(diy(
            "pcie-slot",
            "Check your graphics card's slot".into(),
            format!("Your card can use {max} lanes but runs on {now}."),
            f.penalty("PCIe lanes"),
            "Turn the PC off and unplug it. Check the card is in the top long slot, the one nearest the CPU, and pushed fully in. Your motherboard manual says if an M.2 drive or a second card shares that slot's lanes. TweakHawk can't change this.",
        ));
    }
    if let Some(card) = f.rebar_off {
        let why = if card == hw::RebarCard::Arc {
            "It lets the CPU reach all of the card's memory at once. Intel says Arc cards need it to run well."
        } else {
            "It lets the CPU reach all of the card's memory at once. How much it helps depends on the game."
        };
        fixes.push(Fix {
            id: "rebar".into(),
            title: "Turn on Resizable BAR in BIOS".into(),
            why: why.into(),
            risk: Risk::Risky,
            undoable: true,
            needs_admin: true,
            info_only: true,
            gain: f.penalty("Resizable BAR"),
            how_to: Some(
                "Update your BIOS and graphics driver first. Restart, open BIOS (often the Del or F2 key), turn on Above 4G Decoding and Re-Size BAR Support (some AMD boards call it Smart Access Memory), save and exit. Windows has to start in UEFI mode, with CSM off. TweakHawk never changes the BIOS."
                    .into(),
            ),
            selected: false,
            apps: None,
            tasks: None,
            bytes: None,
            changes: vec![],
            restart: None,
            trial: false,
            tier: crate::model::Tier::Safe,
        });
    }
    if f.ram_slow {
        fixes.push(Fix {
            id: "xmp".into(),
            title: "Turn on XMP in BIOS".into(),
            why: "Your RAM runs at its slow default speed. XMP (or EXPO on AMD) runs it at the speed on the box.".into(),
            risk: Risk::Risky,
            undoable: true,
            needs_admin: true,
            info_only: true,
            gain: f.penalty("RAM speed"),
            how_to: Some(
                "Restart, open BIOS (often the Del or F2 key), find XMP or EXPO, pick Profile 1, save and exit. If the PC won't start, clearing CMOS puts it back."
                    .into(),
            ),
            selected: false,
            apps: None,
            tasks: None,
            bytes: None,
            changes: vec![],
            restart: None,
            trial: false,
            tier: crate::model::Tier::Safe,
        });
    }
    // Every fix gets its tier, and an Advanced one is never picked for you.
    for fix in &mut fixes {
        fix.tier = crate::model::tier_for(fix);
        if fix.tier == crate::model::Tier::Advanced {
            fix.selected = false;
        }
    }
    fixes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn balanced_plan_is_found_by_its_id_only() {
        let plan = |guid: &str, name: &str| PowerPlan { guid: guid.into(), name: name.into() };
        let with = PowerReading {
            plans: vec![plan("aaaaaaaa-1111-2222-3333-444444444444", "Balanced"), plan(&BALANCED_GUID.to_uppercase(), "Ausbalanciert")],
            active_guid: "aaaaaaaa-1111-2222-3333-444444444444".into(),
        };
        assert_eq!(balanced_plan(&with).map(|p| p.name), Some("Ausbalanciert".to_string()));
        let without = PowerReading { plans: vec![plan("aaaaaaaa-1111-2222-3333-444444444444", "Balanced")], active_guid: String::new() };
        assert!(balanced_plan(&without).is_none(), "a vendor plan named Balanced isn't Windows' own");
    }

    /// A typical mid-range gaming PC with a few problems, like the sample data.
    fn gaming_pc() -> Readings {
        let mut r = Readings::blank();
        r.computer_name = "DESKTOP-TEST".into();
        r.today_days = parse::days_from_civil(2026, 11, 24);
        r.is_admin = true;
        r.power = Ok(PowerReading {
            plans: vec![
                PowerPlan {
                    guid: "381b4222-f694-41f0-9685-ff5bb260df2e".into(),
                    name: "Balanced".into(),
                },
                PowerPlan {
                    guid: HIGH_PERF_GUID.into(),
                    name: "High performance".into(),
                },
            ],
            active_guid: "381b4222-f694-41f0-9685-ff5bb260df2e".into(),
        });
        r.game_mode = Some(0);
        r.gpu_scheduling = Some(2);
        r.gpus = Ok(vec![
            GpuReading {
                name: "Intel(R) UHD Graphics 770".into(),
                driver_version: "31.0.101.4502".into(),
                driver_date: Some((2026, 6, 1)),
            },
            GpuReading {
                name: "NVIDIA GeForce RTX 3060".into(),
                driver_version: "32.0.15.6094".into(),
                driver_date: Some((2026, 4, 1)),
            },
        ]);
        let stick = RamStick {
            capacity_bytes: 8 << 30,
            speed: Some(3200),
            configured: Some(2133),
            smbios_type: 26,
            slot: String::new(),
        };
        r.ram = Ok(RamReading {
            sticks: vec![stick.clone(), stick],
            total_bytes_fallback: 0,
        });
        r.cores = 12;
        r.cpu_name = "AMD Ryzen 5 5600X 6-Core Processor".into();
        r.startup = Ok(vec![
            item("Discord", "C:\\Users\\a\\AppData\\Local\\Discord\\Update.exe", false, None),
            item("Steam", "C:\\Program Files (x86)\\Steam\\steam.exe -silent", false, None),
            item("RtkAudUService", "C:\\Windows\\System32\\RtkAudUService64.exe", true, None),
            item("OldThing", "C:\\old.exe", false, Some(vec![3, 0, 0, 0])),
            item("MyTool", "C:\\tools\\mytool.exe", true, None),
        ]);
        r.processes = Ok(vec![
            ProcessSample {
                name: "chrome.exe".into(),
                cpu: 1.0,
                ram_mb: 400.0,
            },
            ProcessSample {
                name: "chrome.exe".into(),
                cpu: 2.0,
                ram_mb: 300.0,
            },
            ProcessSample {
                name: "System".into(),
                cpu: 50.0,
                ram_mb: 1.0,
            },
            ProcessSample {
                name: "Discord.exe".into(),
                cpu: 0.5,
                ram_mb: 250.0,
            },
        ]);
        r.disk = Ok(DiskReading {
            drive: "C:".into(),
            free_bytes: 212 << 30,
            size_bytes: 931 << 30,
        });
        r.drive_media = MediaType::Ssd;
        r.temp_bytes = Ok(Some(1840 * 1_048_576));
        r
    }

    fn find<'a>(rep: &'a ScanReport, id: &str) -> Option<&'a Fix> {
        rep.fixes.iter().find(|f| f.id == id)
    }

    #[test]
    fn every_fix_has_a_tier_and_advanced_is_never_picked() {
        use crate::model::Tier;
        let mut r = gaming_pc();
        r.mouse_speed = Some("1".into());
        r.usb_suspend_ac = Some(1);
        r.gpu_scheduling = Some(1);
        r.shader_cache_bytes = Some(900 * 1_048_576);
        let rep = build_report(&r);
        assert!(!rep.fixes.is_empty());
        for f in &rep.fixes {
            assert_eq!(f.tier, crate::model::tier_for(f), "{}", f.id);
            if f.tier == Tier::Advanced {
                assert!(!f.selected, "{} is Advanced and picked", f.id);
            }
            if f.trial || f.risk == Risk::Risky {
                assert_eq!(f.tier, Tier::Advanced, "{}", f.id);
            }
        }
        assert_eq!(find(&rep, "hags").unwrap().tier, Tier::Advanced);
        assert_eq!(find(&rep, "gamemode").map(|f| f.tier), Some(Tier::Safe));
        assert_eq!(find(&rep, "usb-suspend").map(|f| f.tier), Some(Tier::Optional));
        assert_eq!(find(&rep, "shader-cache").map(|f| f.tier), Some(Tier::Advanced), "a reset, never a cleanup");
        // Even a fix that would be picked loses its pick once it's Advanced.
        let mut picked = find(&rep, "gamemode").unwrap().clone();
        picked.trial = true;
        assert_eq!(crate::model::tier_for(&picked), Tier::Advanced);
    }

    #[test]
    fn phase_two_fixes_are_opt_in() {
        let mut r = gaming_pc();
        r.mouse_speed = Some("1".into());
        r.usb_suspend_ac = Some(1);
        r.gpu_scheduling = Some(1);
        r.shader_cache_bytes = Some(900 * 1_048_576);
        let rep = build_report(&r);

        let m = find(&rep, "mouse").expect("mouse fix");
        assert!(!m.selected && m.undoable && m.restart.is_none());
        assert_eq!(check(&rep, "Mouse").status, Status::Info);

        let u = find(&rep, "usb-suspend").expect("usb fix");
        assert!(!u.selected && u.undoable);
        assert!(u.changes[0].place.starts_with("Power plan in use"));
        assert!(u.changes[0].place.contains(USB_SELECTIVE_SUSPEND));

        let h = find(&rep, "hags").expect("hags trial");
        assert!(h.trial && !h.selected && h.needs_admin);
        assert_eq!(h.restart.as_deref(), Some("Restart your PC"));

        let c = find(&rep, "shader-cache").expect("shader fix");
        assert!(!c.undoable && !c.selected && c.risk == Risk::Risky);
        assert_eq!(c.title, "Reset GPU shader caches (900 MB)");
        assert!(!crate::cleanup::CLEANUP_FIXES.contains(&"shader-cache"), "not on the Clean up card");
        assert!(crate::cleanup::deletes_files("shader-cache"), "History still says the files were deleted");
        let row = check(&rep, "Shader caches");
        assert_eq!(row.detail, "900 MB saved by your games");
        let tip = row.tip.as_deref().unwrap_or_default();
        assert!(tip.contains("isn't junk") && tip.contains("Shader Cache Size"), "{tip}");
        assert_eq!(rep.score, build_report(&{
            let mut q = r.clone();
            q.mouse_speed = Some("0".into());
            q.usb_suspend_ac = Some(0);
            q.shader_cache_bytes = None;
            q
        }).score, "mouse, USB and caches cost no points");
    }

    #[test]
    fn other_optimizers_are_only_named() {
        let mut r = gaming_pc();
        let before = build_report(&r);
        assert!(before.checks.iter().all(|c| c.area != "Other optimizers"), "none found, no row");
        r.installed_apps = Some(vec!["Razer Cortex".into(), "Steam".into()]);
        let rep = build_report(&r);
        let c = check(&rep, "Other optimizers");
        assert_eq!(c.status, Status::Info);
        assert_eq!(c.penalty, 0);
        assert_eq!(c.detail, "Found: Razer Cortex");
        assert_eq!(c.source.as_deref(), Some("Read from your installed apps and the apps running now"));
        assert_eq!(rep.score, before.score, "costs no points");
        assert_eq!(rep.fixes.len(), before.fixes.len(), "no fix: TweakHawk never changes them");
    }

    #[test]
    fn faceit_and_pawnio_are_only_named() {
        let mut r = gaming_pc();
        let before = build_report(&r);
        r.installed_apps = Some(vec!["FACEIT".into(), "Steam".into()]);
        assert!(build_report(&r).checks.iter().all(|c| c.area != "FACEIT and PawnIO"), "FACEIT alone, no row");
        r.installed_apps = Some(vec!["FACEIT".into(), "LibreHardwareMonitor".into()]);
        let rep = build_report(&r);
        let c = check(&rep, "FACEIT and PawnIO");
        assert_eq!(c.status, Status::Info);
        assert_eq!(c.penalty, 0);
        assert_eq!(c.detail, "FACEIT with LibreHardwareMonitor");
        assert_eq!(c.tip.as_deref(), Some(crate::anticheat::TIP));
        assert_eq!(c.source.as_deref(), Some("Read from your installed apps and the apps running now"));
        assert_eq!(rep.score, before.score, "costs no points");
        assert_eq!(rep.fixes.len(), before.fixes.len(), "no fix: TweakHawk never changes them");
    }

    #[test]
    fn the_report_names_the_windows_build() {
        let mut r = gaming_pc();
        r.windows_build = 26100;
        r.windows_ubr = Some(7623);
        assert_eq!(build_report(&r).pc.windows.as_deref(), Some("26100.7623"));
        r.windows_build = 0;
        assert_eq!(build_report(&r).pc.windows, None);
    }

    #[test]
    fn anti_cheat_rows_only_read_and_cost_nothing() {
        let mut r = gaming_pc();
        let before = build_report(&r);
        assert!(before.checks.iter().all(|c| !c.area.starts_with("Anti-cheat:")), "no anti-cheat, no row");
        r.installed_apps = Some(vec!["VALORANT".into(), "Battlefield\u{2122} 6".into(), "Steam".into()]);
        r.secure_boot = Some(0);
        r.uefi = Some(true);
        let rep = build_report(&r);
        let riot = check(&rep, "Anti-cheat: Riot Vanguard");
        let bf = check(&rep, "Anti-cheat: Battlefield 6");
        assert_eq!(bf.status, Status::Warn);
        assert!(bf.detail.starts_with("Not ready: Secure Boot (off)."), "{}", bf.detail);
        assert!(bf.detail.contains("Couldn't verify: TPM 2.0."), "{}", bf.detail);
        assert_eq!(riot.penalty + bf.penalty, 0);
        assert_eq!(rep.score, before.score, "costs no points");
        assert_eq!(rep.fixes.len(), before.fixes.len(), "no fix: TweakHawk never changes them");
        assert!(rep.fixes.iter().all(|f| !f.id.contains("secure") && !f.id.contains("vbs") && !f.id.contains("tpm")));
    }

    #[test]
    fn clean_up_fixes_wait_for_your_pick_and_show_their_size() {
        let mut r = gaming_pc();
        r.crash_dump_bytes = Some(300 * 1_048_576);
        r.recycle_bin = Some(crate::model::RecycleBin { bytes: 2_576_980_378, items: 41 });
        r.shader_cache_bytes = Some(900 * 1_048_576);
        let rep = build_report(&r);
        for id in crate::cleanup::CLEANUP_FIXES {
            if let Some(f) = find(&rep, id) {
                assert!(!f.undoable && !f.selected && f.bytes.is_some() && f.gain == 0, "{id}");
                assert!(!f.why.to_lowercase().contains("faster"), "{id} never claims fps");
            }
        }
        let d = find(&rep, "crash-dumps").expect("crash dumps fix");
        assert_eq!(d.title, "Delete 300 MB of old crash dumps");
        assert!(!d.needs_admin && d.risk == Risk::Moderate);
        assert_eq!(d.changes[0].now, "300 MB");
        let b = find(&rep, "recycle-bin").expect("recycle bin fix");
        assert_eq!(b.title, "Empty the Recycle Bin (2.4 GB)");
        assert_eq!(b.bytes, Some(2_576_980_378));
        assert_eq!(b.changes[0].now, "2.4 GB in 41 items");
        assert!(b.why.contains("for good") && b.why.contains("second box"));
        assert_eq!(find(&rep, "shader-cache").unwrap().bytes, Some(900 * 1_048_576));

        // Small amounts get no fix, and a bin Windows didn't read gets none.
        r.crash_dump_bytes = Some(5 * 1_048_576);
        r.recycle_bin = Some(crate::model::RecycleBin { bytes: 50 * 1_048_576, items: 3 });
        let rep = build_report(&r);
        assert!(find(&rep, "crash-dumps").is_none() && find(&rep, "recycle-bin").is_none());
        r.recycle_bin = None;
        assert!(find(&build_report(&r), "recycle-bin").is_none());
    }

    #[test]
    fn phase_two_fixes_stay_away_when_not_needed() {
        let mut r = gaming_pc();
        r.mouse_speed = Some("0".into());
        r.usb_suspend_ac = Some(0);
        r.gpu_scheduling = Some(2);
        r.shader_cache_bytes = Some(10 * 1_048_576);
        let rep = build_report(&r);
        for id in ["mouse", "usb-suspend", "hags", "shader-cache"] {
            assert!(find(&rep, id).is_none(), "{id} shouldn't show");
        }
        assert_eq!(check(&rep, "Mouse").status, Status::Good);
        r.gpu_scheduling = None;
        assert!(find(&build_report(&r), "hags").is_none(), "unsupported GPUs get no trial");
    }

    #[test]
    fn previews_say_now_and_new() {
        let rep = build_report(&gaming_pc());
        let p = find(&rep, "power").expect("power fix");
        assert!(p.changes[0].now.starts_with("Balanced (381b4222"));
        assert!(p.changes[0].new.contains(HIGH_PERF_GUID));
        let t = find(&rep, "temp").expect("temp fix");
        assert_eq!(t.changes[0].now, "1,840 MB");
        let s = find(&rep, "startup").expect("startup fix");
        assert_eq!(s.changes.len(), 1);
        assert!(find(&rep, "gamemode").unwrap().changes.is_empty(), "registry lines come from the scan");
    }

    fn item(name: &str, command: &str, machine: bool, approved: Option<Vec<u8>>) -> StartupItem {
        StartupItem {
            name: name.into(),
            command: command.into(),
            machine,
            approved_key: "HKCU:\\x".into(),
            approved_bytes: approved,
        }
    }

    fn check<'a>(rep: &'a ScanReport, area: &str) -> &'a Check {
        rep.checks
            .iter()
            .find(|c| c.area == area)
            .unwrap_or_else(|| panic!("no check for {area}"))
    }

    #[test]
    fn score_is_100_minus_penalties() {
        let rep = build_report(&gaming_pc());
        let lost: u32 = rep.checks.iter().map(|c| c.penalty).sum();
        assert_eq!(rep.score, 100 - lost);
        // Power 15 + Game Mode 10 + capture 4 + driver 8 + RAM below rated speed 10 + visual effects 2
        // + windowed games 2
        assert_eq!(lost, 51);
        assert!(!rep.looks_low_end);
    }

    #[test]
    fn power_plan_rules() {
        let rep = build_report(&gaming_pc());
        let c = check(&rep, "Power plan");
        assert_eq!(c.status, Status::Bad);
        assert_eq!(c.tip.as_deref(), Some("Switch to High performance (fix available)"));

        let mut r = gaming_pc();
        if let Ok(p) = &mut r.power {
            p.active_guid = HIGH_PERF_GUID.into();
        }
        let rep = build_report(&r);
        assert_eq!(check(&rep, "Power plan").status, Status::Good);
        assert!(rep.fixes.iter().all(|f| f.id != "power"));

        // A laptop with only Balanced: a warning, and no fix to offer.
        let mut r = gaming_pc();
        r.power = Ok(PowerReading {
            plans: vec![PowerPlan {
                guid: "381b4222-f694-41f0-9685-ff5bb260df2e".into(),
                name: "Balanced".into(),
            }],
            active_guid: "381b4222-f694-41f0-9685-ff5bb260df2e".into(),
        });
        let rep = build_report(&r);
        // Only Balanced: the Power mode slider decides, which isn't read, so
        // no points off and no fix.
        assert_eq!(check(&rep, "Power plan").penalty, 0);
        assert_eq!(check(&rep, "Power plan").status, Status::Info);
        assert!(rep.fixes.iter().all(|f| f.id != "power"));

        // Ultimate wins over High performance, even as a renamed copy.
        let power = PowerReading {
            plans: vec![
                PowerPlan {
                    guid: HIGH_PERF_GUID.into(),
                    name: "High performance".into(),
                },
                PowerPlan {
                    guid: "11111111-2222-3333-4444-555555555555".into(),
                    name: "Ultimate Performance".into(),
                },
                PowerPlan {
                    guid: "381b4222-f694-41f0-9685-ff5bb260df2e".into(),
                    name: "Balanced".into(),
                },
            ],
            active_guid: "381b4222-f694-41f0-9685-ff5bb260df2e".into(),
        };
        assert_eq!(power_target(&power).unwrap().name, "Ultimate Performance");
    }

    #[test]
    fn only_balanced_or_power_saver_counts_as_slow() {
        // A translated Ultimate copy, Bitsum's plan or an OEM plan: no points,
        // no fix that switches down to High performance, no second Ultimate.
        for name in ["Ultimative Leistung", "Bitsum Highest Performance", "OEM Turbo"] {
            let mut r = gaming_pc();
            r.device.chassis_types = vec![3];
            r.device.has_battery = false;
            if let Ok(p) = &mut r.power {
                p.plans.push(PowerPlan { guid: "aaaaaaaa-1111-2222-3333-444444444444".into(), name: name.into() });
                p.active_guid = "AAAAAAAA-1111-2222-3333-444444444444".into();
            }
            let rep = build_report(&r);
            let c = check(&rep, "Power plan");
            assert_eq!((c.status, c.penalty), (Status::Info, 0), "{name}");
            assert!(find(&rep, "power").is_none(), "{name}");
            assert!(find(&rep, "ultimate-plan").is_none(), "{name}");
            assert!(power_target(r.power.as_ref().unwrap()).is_none(), "{name}");
        }
        // Power saver by its GUID is slow.
        let mut r = gaming_pc();
        if let Ok(p) = &mut r.power {
            p.plans.push(PowerPlan { guid: POWER_SAVER_GUID.into(), name: "Energiesparmodus".into() });
            p.active_guid = POWER_SAVER_GUID.into();
        }
        let rep = build_report(&r);
        assert_eq!(check(&rep, "Power plan").status, Status::Bad);
        assert!(find(&rep, "power").is_some());
    }

    #[test]
    fn laptops_never_get_switched_to_ultimate() {
        let mut r = gaming_pc();
        if let Ok(p) = &mut r.power {
            p.plans.push(PowerPlan { guid: "11111111-2222-3333-4444-555555555555".into(), name: "Ultimate Performance".into() });
        }
        let desktop = build_report(&r);
        assert_eq!(find(&desktop, "power").unwrap().title, "Switch power plan to Ultimate Performance");
        for (what, change) in [
            ("laptop", (|r: &mut Readings| r.device.chassis_types = vec![10]) as fn(&mut Readings)),
            ("battery", |r: &mut Readings| r.device.has_battery = true),
        ] {
            let mut x = r.clone();
            change(&mut x);
            let rep = build_report(&x);
            assert_eq!(find(&rep, "power").unwrap().title, "Switch power plan to High performance", "{what}");
            assert_eq!(check(&rep, "Power plan").tip.as_deref(), Some("Switch to High performance (fix available)"), "{what}");
        }
        assert_eq!(power_target_for(r.power.as_ref().unwrap(), true).unwrap().guid, HIGH_PERF_GUID);
    }

    #[test]
    fn driver_age_uses_main_gpu() {
        let rep = build_report(&gaming_pc());
        let c = check(&rep, "GPU driver");
        assert_eq!(c.status, Status::Warn);
        assert!(c.detail.starts_with("NVIDIA GeForce RTX 3060, driver 560.94 ("), "{}", c.detail);
        assert_eq!(check(&rep, "Other GPU").detail, "Intel(R) UHD Graphics 770");
        let driver = rep.fixes.iter().find(|f| f.id == "driver").unwrap();
        assert!(driver.info_only && !driver.selected);
        assert_eq!(driver.gain, 8);

        let mut r = gaming_pc();
        r.gpus = Ok(vec![GpuReading {
            name: "Microsoft Basic Display Adapter".into(),
            driver_version: String::new(),
            driver_date: None,
        }]);
        let rep = build_report(&r);
        assert_eq!(check(&rep, "GPU driver").penalty, 25);
        assert!(rep.looks_low_end, "no gaming card");

        // A GPU list Windows didn't give: not low-end on that alone.
        let mut r = gaming_pc();
        r.gpus = Err("WMI didn't answer".into());
        let rep = build_report(&r);
        assert!(!rep.looks_low_end, "an unread GPU list isn't a weak GPU");
        assert!(!has(&rep, "Transparency"), "no low-end-only rows");

        // A virtual machine's adapter, with Windows' 2006 date: not "20 years old".
        let vm = |name: &str| GpuReading { name: name.into(), driver_version: "10.0.26100.1150".into(), driver_date: Some((2006, 6, 21)) };
        r.gpus = Ok(vec![vm("Microsoft Hyper-V Video")]);
        let rep = build_report(&r);
        let c = check(&rep, "GPU driver");
        assert_eq!((c.status, c.penalty), (Status::Info, 0), "{}", c.detail);
        assert!(c.detail.contains("virtual"));
        assert!(!rep.fixes.iter().any(|f| f.id == "driver" && f.selected));

        // A remote desktop's adapter listed first doesn't hide the real one.
        r.gpus = Ok(vec![
            vm("Microsoft Remote Display Adapter"),
            GpuReading { name: "Intel(R) UHD Graphics 620".into(), driver_version: "31.0.101.2111".into(), driver_date: Some((2026, 6, 1)) },
        ]);
        let rep = build_report(&r);
        assert!(check(&rep, "GPU driver").detail.starts_with("Intel(R) UHD Graphics 620"));
        assert_eq!(rep.pc.gpu, "Intel(R) UHD Graphics 620");
    }

    #[test]
    fn ram_rules() {
        let rep = build_report(&gaming_pc());
        assert_eq!(check(&rep, "RAM size").detail, "16 GB installed");
        let speed = check(&rep, "RAM speed");
        assert_eq!(speed.status, Status::Bad, "2133 is under 90% of 3200");
        assert!(rep.checks.iter().all(|c| c.area != "RAM channels"));
        assert_eq!(rep.pc.ram, "16 GB DDR4");
        assert!(rep.fixes.iter().any(|f| f.id == "xmp" && f.risk == Risk::Risky && f.info_only));

        let mut r = gaming_pc();
        r.ram = Ok(RamReading {
            sticks: vec![RamStick {
                capacity_bytes: 8 << 30,
                speed: Some(2400),
                configured: Some(2400),
                smbios_type: 26,
                slot: String::new(),
            }],
            total_bytes_fallback: 0,
        });
        let rep = build_report(&r);
        assert_eq!(check(&rep, "RAM size").status, Status::Warn);
        // Nothing confirms the sticks are rated faster: a note, no points, no BIOS fix.
        assert_eq!((check(&rep, "RAM speed").status, check(&rep, "RAM speed").penalty), (Status::Info, 0));
        assert!(check(&rep, "RAM speed").detail.contains("XMP or EXPO may be off"));
        assert!(check(&rep, "RAM speed").tip.as_deref().unwrap().contains("never touches the BIOS"));
        assert!(find(&rep, "xmp").is_none());
        assert_eq!(check(&rep, "RAM channels").penalty, 5);
        assert!(rep.looks_low_end, "8 GB counts as low-end");

        r.device.chassis_types = vec![10];
        let rep = build_report(&r);
        assert_eq!(check(&rep, "RAM speed").status, Status::Info);
        assert!(rep.checks.iter().all(|c| c.area != "RAM channels"));

        // No sticks listed: fall back to the total Windows reports.
        r.ram = Ok(RamReading {
            sticks: vec![],
            total_bytes_fallback: 32 << 30,
        });
        let rep = build_report(&r);
        assert_eq!(check(&rep, "RAM size").detail, "32 GB installed");
    }

    #[test]
    fn startup_apps() {
        let rep = build_report(&gaming_pc());
        // Realtek is protected and OldThing is already off.
        assert_eq!(check(&rep, "Startup apps").detail, "3 non-essential apps start with Windows");
        let fix = rep.fixes.iter().find(|f| f.id == "startup").unwrap();
        let apps = fix.apps.as_ref().unwrap();
        let names: Vec<&str> = apps.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["Discord", "Steam", "MyTool"]);
        assert!(apps[0].selected && apps[0].usually_safe);
        assert!(!apps[2].selected, "unknown apps are never pre-picked");
        assert!(apps[2].needs_admin);
        assert_eq!(fix.risk, Risk::Moderate);
        assert!(!fix.selected);
    }

    #[test]
    fn same_name_startup_apps_get_their_own_ids() {
        let mut r = gaming_pc();
        let at = |key: &str, command: &str, machine: bool| StartupItem {
            name: "Updater".into(),
            command: command.into(),
            machine,
            approved_key: key.into(),
            approved_bytes: None,
        };
        r.startup = Ok(vec![
            at("HKCU:\\Approved\\Run", "C:\\Users\\a\\updater.exe", false),
            at("HKLM:\\Approved\\Run", "C:\\Program Files\\Updater\\updater.exe", true),
            at("HKLM:\\Approved\\Run32", "C:\\Program Files (x86)\\Updater\\updater.exe", true),
        ]);
        let rep = build_report(&r);
        let apps = rep.fixes.iter().find(|f| f.id == "startup").unwrap().apps.as_ref().unwrap();
        let ids: Vec<&str> = apps.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "HKCU:\\Approved\\Run|Updater",
                "HKLM:\\Approved\\Run|Updater",
                "HKLM:\\Approved\\Run32|Updater"
            ]
        );
        assert!(apps[2].command.contains("(x86)"), "the command tells them apart");
        assert_eq!(startup_id_name(ids[1]), "Updater");
        assert_eq!(startup_id_name(&startup_id("HKCU:\\x", "a|b")), "a|b", "a | in the name is kept");
        assert_eq!(startup_id_name("Updater"), "Updater");
    }

    #[test]
    fn background_cpu_groups_and_skips_system() {
        let rep = build_report(&gaming_pc());
        assert_eq!(check(&rep, "Background CPU").detail, "Quiet. Top: chrome 3.0%, Discord 0.5%");
        assert_eq!(check(&rep, "Top RAM users").detail, "chrome 700 MB, Discord 250 MB");

        let mut r = gaming_pc();
        r.processes = Ok(vec![ProcessSample {
            name: "miner.exe".into(),
            cpu: 40.0,
            ram_mb: 10.0,
        }]);
        let rep = build_report(&r);
        assert_eq!(
            check(&rep, "Background CPU").tip.as_deref(),
            Some("Close miner before gaming if you don't need it")
        );
    }

    #[test]
    fn ssd_trim_is_shown_only_when_read() {
        let find = |rep: &ScanReport| rep.checks.iter().find(|c| c.area == "SSD TRIM").cloned();
        let mut r = gaming_pc();
        assert!(find(&build_report(&r)).is_none(), "not read: no check");
        r.trim_on = Some(true);
        assert_eq!(find(&build_report(&r)).unwrap().status, Status::Good);
        r.trim_on = Some(false);
        let off = find(&build_report(&r)).unwrap();
        assert_eq!((off.status, off.penalty), (Status::Warn, 3));
        assert!(off.tip.unwrap().contains("fsutil behavior set DisableDeleteNotify 0"));
        // Optional, admin-required, undoable fix offered when TRIM is off on an SSD.
        let trim_fix = build_report(&r).fixes.into_iter().find(|f| f.id == "ssd-trim").expect("ssd-trim fix");
        assert!(!trim_fix.selected && trim_fix.needs_admin && trim_fix.undoable);
        r.drive_media = MediaType::Hdd;
        assert!(find(&build_report(&r)).is_none(), "hard drives have no TRIM");
        assert!(!build_report(&r).fixes.iter().any(|f| f.id == "ssd-trim"), "no TRIM fix on HDD");
    }

    #[test]
    fn disk_and_temp() {
        let rep = build_report(&gaming_pc());
        assert_eq!(check(&rep, "Disk space").detail, "C: has 212 GB free (23%)");
        assert_eq!(check(&rep, "Drive type").status, Status::Good);
        assert_eq!(check(&rep, "Temp files").detail, "1,840 MB of old temp files");
        let temp = rep.fixes.iter().find(|f| f.id == "temp").unwrap();
        assert!(!temp.undoable && !temp.selected);

        let mut r = gaming_pc();
        r.disk = Ok(DiskReading {
            drive: "C:".into(),
            free_bytes: 10 << 30,
            size_bytes: 500 << 30,
        });
        r.drive_media = MediaType::Hdd;
        r.temp_bytes = Ok(Some(10));
        let rep = build_report(&r);
        assert_eq!(check(&rep, "Disk space").penalty, 10);
        assert_eq!(check(&rep, "Drive type").penalty, 5);
        assert!(rep.fixes.iter().all(|f| f.id != "temp"), "under 50 MB isn't worth it");
    }

    #[test]
    fn windowed_games_optimizations() {
        let fix_of = |rep: &ScanReport| rep.fixes.iter().find(|f| f.id == "windowed").cloned();
        // Never saved: off, and picked for you.
        let mut r = gaming_pc();
        let rep = build_report(&r);
        assert_eq!(check(&rep, "Windowed games").status, Status::Warn);
        assert!(fix_of(&rep).unwrap().selected);
        assert!(rep.two_gpus, "Intel UHD 770 and an RTX 3060");
        // Switched off on purpose: offered, not picked.
        r.directx_settings = Some("AutoHDREnable=0;SwapEffectUpgradeEnable=0;".into());
        assert!(!fix_of(&build_report(&r)).unwrap().selected);
        // On: nothing to fix.
        r.directx_settings = Some("SwapEffectUpgradeEnable=1;".into());
        let rep = build_report(&r);
        assert_eq!(check(&rep, "Windowed games").status, Status::Good);
        assert!(fix_of(&rep).is_none());
        // Windows 10 and early Windows 11 don't have it.
        r.directx_settings = None;
        r.windows_build = 22000;
        let rep = build_report(&r);
        assert!(rep.checks.iter().all(|c| c.area != "Windowed games"));
        assert!(fix_of(&rep).is_none());
    }

    #[test]
    fn game_bar_and_visuals() {
        let mut r = gaming_pc();
        r.historical_capture = Some(1);
        let rep = build_report(&r);
        assert_eq!(check(&rep, "Game Bar capture").penalty, 10);

        r.app_capture = Some(0);
        r.visual_fx = Some(2);
        r.transparency = Some(0);
        let rep = build_report(&r);
        assert_eq!(check(&rep, "Game Bar capture").status, Status::Good);
        assert_eq!(check(&rep, "Visual effects").status, Status::Good);
        let ids: Vec<&str> = rep.fixes.iter().map(|f| f.id.as_str()).collect();
        assert!(!ids.contains(&"dvr") && !ids.contains(&"vfx") && !ids.contains(&"transparency"));
    }

    #[test]
    fn low_end_pc_gets_extra_checks() {
        let mut r = gaming_pc();
        r.cores = 4;
        r.windows_build = 19045; // Windows 10
        let rep = build_report(&r);
        assert!(rep.looks_low_end);
        assert_eq!(check(&rep, "Visual effects").penalty, 6);
        assert_eq!(check(&rep, "Transparency").penalty, 2);
        assert_eq!(check(&rep, "Background apps").penalty, 2);
        let t = rep.fixes.iter().find(|f| f.id == "transparency").unwrap();
        assert!(t.selected);
        assert!(rep.fixes.iter().any(|f| f.id == "bgapps"));
        assert!(rep.pc.os.starts_with("Windows 10"));
    }

    #[test]
    fn failed_reads_become_couldnt_verify() {
        let mut r = Readings::blank();
        r.startup = Err("access denied".into());
        let rep = build_report(&r);
        let c = check(&rep, "Startup apps");
        assert_eq!(c.status, Status::Unknown);
        assert_eq!(c.detail, "Couldn't verify: access denied");
        assert_eq!(c.penalty, 0);
        assert!(matches!(c.state, Some(SettingState::Unknown { .. })));
        assert!(rep.score <= 100);
    }

    #[test]
    fn no_false_off_from_a_missing_value() {
        // Windows 11 24H2 with nothing saved: windowed games and the mouse
        // are on by default, so neither is Off and no windowed fix is offered.
        let mut r = gaming_pc();
        r.windows_build = 26100;
        r.directx_settings = None;
        r.mouse_speed = None;
        r.mouse_accel_live = None;
        r.game_mode = None;
        let rep = build_report(&r);
        let w = check(&rep, "Windowed games");
        assert_eq!(w.status, Status::Good);
        assert_eq!(w.state, Some(SettingState::On));
        assert!(w.source.as_deref().unwrap().contains("24H2"));
        assert!(!rep.fixes.iter().any(|f| f.id == "windowed"));
        assert_eq!(check(&rep, "Mouse").state, Some(SettingState::On));
        assert_eq!(check(&rep, "Game Mode").state, Some(SettingState::On));
        // 23H2 with nothing saved really is off.
        r.windows_build = 22631;
        let rep = build_report(&r);
        assert_eq!(check(&rep, "Windowed games").state, Some(SettingState::Off));
    }

    #[test]
    fn a_blocked_read_costs_nothing_and_offers_no_fix() {
        let mut r = gaming_pc();
        r.game_mode = None;
        r.unreadable = vec![("gameMode".into(), "access denied".into()), ("capture".into(), "access denied".into())];
        let before = build_report(&gaming_pc()).score;
        let rep = build_report(&r);
        let gm = check(&rep, "Game Mode");
        assert_eq!(gm.status, Status::Unknown);
        assert_eq!(gm.penalty, 0);
        assert!(gm.tip.is_none());
        assert_eq!(check(&rep, "Game Bar capture").status, Status::Unknown);
        assert!(!rep.fixes.iter().any(|f| f.id == "gamemode" || f.id == "dvr"));
        assert!(rep.score >= before, "unknown never lowers the score");
    }

    #[test]
    fn live_mouse_and_capture_policy_win() {
        let mut r = gaming_pc();
        r.mouse_speed = Some("1".into());
        r.mouse_accel_live = Some(false);
        r.app_capture = Some(1);
        r.dvr_store = Some(1);
        r.historical_capture = Some(1);
        r.game_dvr_policy = Some(0);
        let rep = build_report(&r);
        let m = check(&rep, "Mouse");
        assert_eq!(m.state, Some(SettingState::Off));
        assert!(m.source.as_deref().unwrap().contains("live"));
        let c = check(&rep, "Game Bar capture");
        assert_eq!(c.status, Status::Good);
        assert!(c.source.as_deref().unwrap().contains("policy"));
        assert!(!rep.fixes.iter().any(|f| f.id == "dvr" || f.id == "mouse"));
    }

    #[test]
    fn gpu_scheduling_not_set_is_couldnt_verify() {
        let mut r = gaming_pc();
        r.gpu_scheduling = None;
        let rep = build_report(&r);
        let c = check(&rep, "GPU scheduling");
        assert_eq!(c.status, Status::Unknown);
        assert_eq!(c.penalty, 0);
    }

    #[test]
    fn unreadable_transparency_and_background_apps_still_get_a_row() {
        let mut r = gaming_pc();
        r.cores = 4;
        r.windows_build = 19045;
        r.transparency = None;
        r.background_apps_disabled = None;
        r.unreadable = vec![("transparency".into(), "access denied".into()), ("bgApps".into(), "access denied".into())];
        let rep = build_report(&r);
        assert!(rep.looks_low_end);
        for area in ["Transparency", "Background apps"] {
            let c = check(&rep, area);
            assert_eq!(c.status, Status::Unknown, "{area}");
            assert_eq!(c.penalty, 0, "{area}");
            assert!(c.source.as_deref().is_some_and(|s| !s.is_empty()), "{area} has no source");
        }
        assert!(!rep.fixes.iter().any(|f| f.id == "transparency" || f.id == "bgapps"));

        // A gaming PC isn't judged on these, read or not.
        let mut g = gaming_pc();
        g.unreadable = r.unreadable.clone();
        let rep = build_report(&g);
        assert!(!rep.checks.iter().any(|c| c.area == "Transparency" || c.area == "Background apps"));
    }

    #[test]
    fn every_area_the_rules_can_emit_has_a_source() {
        // Rows built from a setting's verdict carry their own source with
        // `.with`; every other row needs an entry in `state::source_for`.
        const FROM_A_VERDICT: [&str; 23] = [
            "Accessibility shortcuts", "Background apps", "Browsers in background", "Copilot", "Restart apps", "Store apps in background", "Xbox mode", "Delivery Optimization", "Do Not Disturb", "Fast Startup", "GPU scheduling", "GPU MSI mode", "Hibernation",
            "Game Bar capture", "Game Mode", "Mouse", "Recall", "Transparency", "USB hub power saving", "USB power saving", "Visual effects", "Wi-Fi power saving", "Windowed games",
        ];
        let mut found = 0;
        for src in [include_str!("rules.rs"), include_str!("library.rs"), include_str!("link.rs"), include_str!("tasks.rs")] {
        let body = &src[..src.find("#[cfg(test)]").unwrap()];
        for kind in ["Check::new(", "Check::unknown("] {
            for (at, _) in body.match_indices(kind) {
                let rest = body[at + kind.len()..].trim_start();
                let Some(rest) = rest.strip_prefix('"') else { continue };
                let area = &rest[..rest.find('"').unwrap()];
                found += 1;
                assert!(
                    FROM_A_VERDICT.contains(&area) || state::source_for(area).is_some(),
                    "{area} has no source"
                );
            }
        }
        }
        assert!(found > 30, "the scan of rules.rs found only {found} rows");
        for area in ["Shader caches", "Screen max", "Screen cable", "Other screens", "Uptime", "Game overlays", "RGB and device apps"] {
            assert!(state::source_for(area).is_some(), "{area}");
        }
    }

    #[test]
    fn accessibility_shortcuts_row_and_the_optional_fix() {
        let mut r = gaming_pc();
        let base = build_report(&gaming_pc()).score;
        // Windows' usual values: all three armed.
        r.access_live = [Some(510), Some(126), Some(62)];
        r.access_saved = [Some("510".into()), Some("126".into()), Some("62".into())];
        let rep = build_report(&r);
        let a = check(&rep, "Accessibility shortcuts");
        assert_eq!((a.status, a.penalty, a.state.clone()), (Status::Info, 0, Some(SettingState::On)));
        assert_eq!(a.detail, "Sticky Keys, Filter Keys and Toggle Keys can switch on from the keyboard mid-game");
        assert_eq!(a.source.as_deref(), Some(state::ACCESS_LIVE));
        assert!(a.tip.as_deref().unwrap().contains("Fixes (optional)"));
        let f = find(&rep, "access-hotkeys").expect("fix offered");
        assert_eq!(f.title, "Turn off the Sticky, Filter and Toggle Keys shortcuts");
        assert_eq!((f.risk, f.selected, f.needs_admin, f.gain, f.trial, f.info_only), (Risk::Moderate, false, false, 0, false, false));
        assert!(f.undoable && f.restart.is_none());
        assert!(!f.why.to_lowercase().contains("fps"));
        let changes: Vec<(&str, &str)> = f.changes.iter().map(|c| (c.now.as_str(), c.new.as_str())).collect();
        assert_eq!(changes, [("\"510\"", "\"506\""), ("\"126\"", "\"122\""), ("\"62\"", "\"58\"")]);
        assert_eq!(rep.score, base, "it never costs points");

        // Sticky Keys in use and Toggle Keys' shortcut already off: only Filter.
        r.access_live = [Some(511), Some(126), Some(58)];
        let rep = build_report(&r);
        assert_eq!(check(&rep, "Accessibility shortcuts").detail, "Filter Keys can switch on from the keyboard mid-game");
        let f = find(&rep, "access-hotkeys").unwrap();
        assert_eq!(f.changes.len(), 1);
        assert!(f.changes[0].place.ends_with(r"Keyboard Response\Flags"));

        // Nothing armed: Off, no fix.
        r.access_live = [Some(506), Some(122), Some(58)];
        let rep = build_report(&r);
        let a = check(&rep, "Accessibility shortcuts");
        assert_eq!((a.detail.as_str(), a.state.clone()), ("No Accessibility shortcut can pop up mid-game", Some(SettingState::Off)));
        assert!(find(&rep, "access-hotkeys").is_none());

        // Can't tell: Unknown, no tip, no fix.
        r.access_live = [Some(506), None, Some(58)];
        r.access_saved = [None, Some("junk".into()), None];
        let rep = build_report(&r);
        let a = check(&rep, "Accessibility shortcuts");
        assert_eq!((a.status, a.tip.clone()), (Status::Unknown, None));
        assert!(find(&rep, "access-hotkeys").is_none());
    }

    #[test]
    fn ram_bloat_rows_and_their_optional_fixes() {
        use crate::bloat::PackageProcess;
        let news = "Microsoft.BingNews_4.55.1.0_x64__8wekyb3d8bbwe".to_string();
        let phone = "Microsoft.YourPhone_1.2.3.0_x64__8wekyb3d8bbwe".to_string();
        let store = "Microsoft.WindowsStore_1.0.0.0_x64__8wekyb3d8bbwe".to_string();
        let mut r = gaming_pc();
        r.windows_build = 26100;
        r.windows_ubr = Some(8400);
        r.edition_id = Some("Professional".into());
        r.app_packages = Some(vec![news.clone(), phone.clone(), store]);
        r.package_processes = Some(vec![PackageProcess { package: phone.clone(), ram_mb: 210.0 }]);
        r.browsers = crate::bloat::BrowserReads { edge: Some(true), chrome: Some(true), ..Default::default() };
        let mut plain = gaming_pc();
        plain.windows_build = 26100;
        plain.windows_ubr = Some(8400);
        plain.edition_id = Some("Professional".into());
        let base = build_report(&plain).score;
        r.restart_apps = Some(1);
        let rep = build_report(&r);
        assert_eq!(rep.score, base, "these rows take no points");

        // Radar: read only, never the Store.
        let ids: Vec<&str> = rep.noise.bloat.iter().map(|b| b.id.as_str()).collect();
        assert_eq!(ids, ["Microsoft.YourPhone", "Microsoft.BingNews"]);
        assert_eq!(rep.noise.bloat[0].ram_mb, Some(210));
        assert_eq!(check(&rep, "Preinstalled apps").detail, "Found: Phone Link and Microsoft News");
        assert!(check(&rep, "Preinstalled apps").tip.as_deref().unwrap().contains("never removes"));

        // Store apps: optional, as administrator, adds both.
        let c = check(&rep, "Store apps in background");
        assert_eq!((c.status, c.penalty, c.state.clone()), (Status::Info, 0, Some(SettingState::On)));
        let f = find(&rep, "store-bg-deny").expect("fix offered");
        assert_eq!((f.risk, f.selected, f.needs_admin, f.gain), (Risk::Moderate, false, true, 0));
        assert!(f.why.contains("Phone Link and Microsoft News") && f.why.contains("managed by your organization"));
        assert_eq!(f.changes.len(), 2);
        assert!(f.changes[0].new.contains("Microsoft.YourPhone_8wekyb3d8bbwe"));
        assert!(!f.changes[0].new.contains("WindowsStore"));
        assert!(rep.noise.sources.iter().any(|s| s.id == "storeApps" && s.fix.as_deref() == Some("store-bg-deny")));

        // Home: no fix, the per-app path instead.
        r.edition_id = Some("Core".into());
        let home = build_report(&r);
        assert!(find(&home, "store-bg-deny").is_none());
        assert!(check(&home, "Store apps in background").tip.as_deref().unwrap().contains("Background apps permissions"));
        r.edition_id = Some("Professional".into());

        // A policy that allows every app is left alone.
        r.app_privacy_mode = Some(1);
        let managed = build_report(&r);
        assert!(find(&managed, "store-bg-deny").is_none());
        assert!(check(&managed, "Store apps in background").tip.as_deref().unwrap().contains("leaves it alone"));
        r.app_privacy_mode = None;

        // Browsers.
        let b = find(&rep, "browser-bg").expect("fix offered");
        assert_eq!(b.title, "Stop Edge and Chrome running after you close them");
        assert_eq!(check(&rep, "Browsers in background").detail, "Edge and Chrome can keep running after you close them");
        // Chrome's own policy is set: only Edge is named, as one.
        let mut set = r.clone();
        set.browsers.chrome_background = Some(1);
        let one = build_report(&set);
        assert_eq!(find(&one, "browser-bg").unwrap().title, "Stop Edge running after you close it");
        assert_eq!(check(&one, "Browsers in background").detail, "Edge can keep running after you close it");
        assert_eq!((b.selected, b.needs_admin, b.changes.len()), (false, true, 3));
        assert!(b.why.contains("managed by your organization"));
        r.browsers.chrome = Some(false);
        r.browsers.edge_startup_boost = Some(1);
        r.browsers.edge_background = Some(1);
        let pol = build_report(&r);
        assert!(find(&pol, "browser-bg").is_none(), "a policy's values are left alone");
        assert!(check(&pol, "Browsers in background").detail.starts_with("A policy lets Edge"));

        // Restart apps.
        let ra = find(&rep, "restart-apps").expect("fix offered");
        assert_eq!((ra.selected, ra.needs_admin), (false, false));
        r.restart_apps = None;
        let off = build_report(&r);
        assert!(find(&off, "restart-apps").is_none());
        assert_eq!(check(&off, "Restart apps").state, Some(SettingState::Off));

        // Xbox mode: read only, never a fix.
        let x = check(&rep, "Xbox mode");
        assert!(matches!(x.state, Some(SettingState::Unknown { .. })));
        assert!(x.tip.as_deref().unwrap().contains("Settings > Gaming > Xbox mode"));
        assert!(x.tip.as_deref().unwrap().contains("isn't installed"), "no Xbox app in the list");
        assert!(rep.fixes.iter().all(|f| !f.id.contains("xbox")));
        r.windows_ubr = Some(4000);
        assert_eq!(check(&build_report(&r), "Xbox mode").detail, "Not on this Windows version yet");
        r.windows_build = 19045;
        let ten = build_report(&r);
        assert!(ten.checks.iter().all(|c| c.area != "Xbox mode" && c.area != "Store apps in background"));
        assert!(!ten.noise.bloat.is_empty(), "the radar works on Windows 10 too");
    }

    #[test]
    fn copilot_row_only_on_windows_11_and_a_pc_policy_wins() {
        let mut r = gaming_pc();
        r.windows_build = 19045;
        assert!(build_report(&r).checks.iter().all(|c| c.area != "Copilot"), "Windows 10 has no row");
        r.windows_build = 22631;
        let rep = build_report(&r);
        let c = check(&rep, "Copilot");
        assert_eq!((c.status, c.penalty, c.detail.as_str()), (Status::Info, 0, "The older Copilot sidebar is allowed"));
        assert!(c.tip.as_deref().unwrap().contains("Settings > Apps > Installed apps"));
        let f = find(&rep, "copilot-off").expect("fix offered");
        assert_eq!(f.title, "Turn off the older Copilot sidebar");
        assert_eq!((f.risk, f.selected, f.needs_admin, f.gain), (Risk::Moderate, false, true, 0));
        assert!(f.why.contains("new Copilot app ignores it"));
        assert_eq!(f.restart.as_deref(), Some("Sign out and back in"));

        r.copilot_policy_user = Some(1);
        let rep = build_report(&r);
        assert_eq!(check(&rep, "Copilot").detail, "The older Copilot sidebar is turned off");
        assert!(find(&rep, "copilot-off").is_none());

        for (machine, words) in [(1, "The older Copilot sidebar is turned off by a policy"), (0, "The older Copilot sidebar is allowed by a policy")] {
            r.copilot_policy_machine = Some(machine);
            r.copilot_policy_user = None;
            let rep = build_report(&r);
            let c = check(&rep, "Copilot");
            assert_eq!(c.detail, words);
            assert_eq!(c.source.as_deref(), Some(state::COPILOT_FROM_POLICY));
            assert!(find(&rep, "copilot-off").is_none(), "no fix over a policy");
        }
        r.copilot_policy_machine = None;
        r.unreadable = vec![("copilot".into(), "access denied".into())];
        let rep = build_report(&r);
        assert_eq!(check(&rep, "Copilot").status, Status::Unknown);
        assert!(find(&rep, "copilot-off").is_none());
    }

    #[test]
    fn recall_row_only_where_recall_is_on_and_the_fix_only_where_the_policy_works() {
        let mut r = gaming_pc();
        assert!(build_report(&r).checks.iter().all(|c| c.area != "Recall"), "no Recall here: no row");
        r.recall_feature = Some(2);
        assert!(build_report(&r).checks.iter().all(|c| c.area != "Recall"), "Recall switched off as a feature: no row");

        r.recall_feature = Some(1);
        r.windows_build = 26100;
        r.windows_ubr = Some(4061);
        r.edition_id = Some("Professional".into());
        let rep = build_report(&r);
        let c = check(&rep, "Recall");
        assert_eq!((c.status, c.penalty, c.detail.as_str()), (Status::Info, 0, "Recall is installed and allowed to save snapshots"));
        assert!(c.tip.as_deref().unwrap().contains("Undo can't bring those back"));
        let f = find(&rep, "recall-off").expect("fix offered");
        assert_eq!(f.title, "Stop Recall saving snapshots");
        assert_eq!((f.risk, f.selected, f.needs_admin, f.gain), (Risk::Moderate, false, true, 0));
        assert!(f.why.contains("deletes the snapshots") && f.why.contains("Undo can't bring those back"));

        // Home, or too old: the row stays, the fix doesn't, and the tip says why.
        for (build, ubr, edition) in [(26100, Some(4061), "Core"), (26100, Some(3000), "Professional"), (26100, None, "Professional")] {
            r.windows_build = build;
            r.windows_ubr = ubr;
            r.edition_id = Some(edition.into());
            let rep = build_report(&r);
            assert!(check(&rep, "Recall").tip.as_deref().unwrap().contains("26100.3915"), "{edition} {ubr:?}");
            assert!(find(&rep, "recall-off").is_none(), "{edition} {ubr:?}");
        }
        r.windows_ubr = Some(4061);
        r.edition_id = Some("Professional".into());

        r.recall_policy_user = Some(1);
        let rep = build_report(&r);
        assert_eq!(check(&rep, "Recall").detail, "Recall is set not to save snapshots");
        assert!(find(&rep, "recall-off").is_none());

        for (allow, machine, words) in [
            (Some(0), None, "Recall can't save snapshots, set by a policy"),
            (None, Some(1), "Recall can't save snapshots, set by a policy"),
            (None, Some(0), "Recall is allowed to save snapshots, set by a policy"),
        ] {
            r.recall_allow_machine = allow;
            r.recall_policy_machine = machine;
            r.recall_policy_user = None;
            let rep = build_report(&r);
            let c = check(&rep, "Recall");
            assert_eq!(c.detail, words);
            assert_eq!(c.source.as_deref(), Some(state::RECALL_FROM_POLICY));
            assert!(find(&rep, "recall-off").is_none(), "no fix over a policy");
        }
        r.recall_allow_machine = None;
        r.recall_policy_machine = None;
        r.recall_feature = None;
        r.unreadable = vec![("recall".into(), "WMI said no".into())];
        let rep = build_report(&r);
        assert_eq!(check(&rep, "Recall").status, Status::Unknown);
        assert!(find(&rep, "recall-off").is_none());
    }

    #[test]
    fn hibernation_row_and_the_desktop_only_fix() {
        let mut r = gaming_pc();
        r.device.chassis_types = vec![3];
        r.hibernate_enabled = Some(1);
        r.hiber_file = Some(true);
        r.hiber_bytes = Some(13 << 30);
        r.hiberboot = Some(1);
        let rep = build_report(&r);
        let c = check(&rep, "Hibernation");
        assert_eq!((c.status, c.penalty, c.state.clone()), (Status::Info, 0, Some(SettingState::On)));
        assert_eq!(c.detail, "On. Its file, hiberfil.sys, takes 13 GB");
        let f = find(&rep, "hibernate-off").expect("offered on a desktop");
        assert_eq!(f.title, "Turn off Hibernation (Free 13 GB)");
        assert_eq!((f.risk, f.selected, f.needs_admin, f.gain, f.undoable, f.tier), (Risk::Moderate, false, true, 0, true, Tier::Optional));
        assert!(f.bytes.is_none(), "not a Clean up card item");
        assert!(f.why.contains("Fast Startup") && f.why.contains("Undo") && !f.why.to_lowercase().contains("fps"));
        let places: Vec<&str> = f.changes.iter().map(|l| l.place.as_str()).collect();
        assert_eq!(places, ["powercfg /hibernate", r"C:\hiberfil.sys", "Needs the hibernation file"]);
        assert_eq!(f.changes[2].now, "On");
        assert_eq!(rep.score, build_report(&gaming_pc()).score, "it never costs points");

        // Never on a laptop, a PC whose case type isn't known, or with no file size.
        for chassis in [vec![10], vec![3, 10], vec![]] {
            let mut l = r.clone();
            l.device.chassis_types = chassis.clone();
            assert!(find(&build_report(&l), "hibernate-off").is_none(), "{chassis:?}");
        }
        let mut laptop = r.clone();
        laptop.device.chassis_types = vec![10];
        assert!(check(&build_report(&laptop), "Hibernation").tip.as_deref().unwrap().contains("Laptops use hibernation"));
        let mut no_size = r.clone();
        no_size.hiber_bytes = None;
        assert!(find(&build_report(&no_size), "hibernate-off").is_none());
        // A policy that requires Fast Startup: left alone.
        let mut policy = r.clone();
        policy.hiberboot_policy = Some(1);
        assert!(find(&build_report(&policy), "hibernate-off").is_none());
        // Already off, or can't tell: no fix.
        let mut off = r.clone();
        off.hibernate_enabled = Some(0);
        let rep = build_report(&off);
        assert_eq!(check(&rep, "Hibernation").detail, "Hibernation is off");
        assert!(find(&rep, "hibernate-off").is_none());
        let mut blocked = r.clone();
        blocked.unreadable = vec![("fastStartup".into(), "access denied".into())];
        let rep = build_report(&blocked);
        assert_eq!(check(&rep, "Hibernation").status, Status::Unknown);
        assert!(find(&rep, "hibernate-off").is_none());
    }

    #[test]
    fn hibernation_fix_is_not_offered_on_a_desktop_with_a_ups() {
        // A USB UPS shows up as a battery, and Windows can hibernate to save
        // work when it runs low, the same reason laptops are left out.
        let mut r = gaming_pc();
        r.device.chassis_types = vec![3];
        r.hibernate_enabled = Some(1);
        r.hiber_file = Some(true);
        r.hiber_bytes = Some(13 << 30);
        assert!(find(&build_report(&r), "hibernate-off").is_some());
        r.device.has_battery = true;
        let rep = build_report(&r);
        assert!(find(&rep, "hibernate-off").is_none());
        assert!(!check(&rep, "Hibernation").tip.as_deref().unwrap_or("").contains("fix available"));
    }

    #[test]
    fn laptop_ram_below_its_rated_speed_gets_no_bios_steps() {
        let desktop = build_report(&gaming_pc());
        assert_eq!(check(&desktop, "RAM speed").status, Status::Bad);
        assert!(find(&desktop, "xmp").is_some());
        let mut r = gaming_pc();
        r.device.chassis_types = vec![10];
        let rep = build_report(&r);
        let c = check(&rep, "RAM speed");
        assert_eq!((c.status, c.penalty), (Status::Info, 0));
        assert!(c.detail.contains("laptops usually can't change this"), "{}", c.detail);
        assert!(find(&rep, "xmp").is_none());
    }

    #[test]
    fn windows_temp_and_launcher_caches_join_the_clean_up_card() {
        let mut r = gaming_pc();
        r.windows_temp_bytes = Some(300 * 1_048_576);
        r.launcher_caches = vec![
            LauncherCache { name: "Steam".into(), bytes: 400 * 1_048_576, running: true },
            LauncherCache { name: "Discord".into(), bytes: 200 * 1_048_576, running: false },
            LauncherCache { name: "Epic Games".into(), bytes: 100 * 1_048_576, running: false },
        ];
        let rep = build_report(&r);
        let w = find(&rep, "windows-temp").expect("Windows temp");
        assert_eq!(w.title, "Clean 300 MB of old Windows temp files");
        assert_eq!((w.undoable, w.selected, w.needs_admin, w.bytes), (false, false, true, Some(300 * 1_048_576)));
        let l = find(&rep, "launcher-cache").expect("launcher caches");
        assert_eq!(l.title, "Clear 300 MB of launcher web caches", "the open launcher isn't counted");
        assert_eq!((l.undoable, l.selected, l.needs_admin), (false, false, false));
        assert!(l.why.contains("Discord and Epic Games") && l.why.contains("Steam is open, so its cache is skipped"), "{}", l.why);
        assert_eq!(l.changes.len(), 2);
        assert!(crate::cleanup::CLEANUP_FIXES.contains(&"windows-temp") && crate::cleanup::CLEANUP_FIXES.contains(&"launcher-cache"));

        // Small, or only an open launcher: no fix.
        r.windows_temp_bytes = Some(10 * 1_048_576);
        r.launcher_caches = vec![LauncherCache { name: "Steam".into(), bytes: 900 * 1_048_576, running: true }];
        let rep = build_report(&r);
        assert!(find(&rep, "windows-temp").is_none() && find(&rep, "launcher-cache").is_none());
    }

    #[test]
    fn ssd_health_is_a_free_heads_up() {
        let mut r = gaming_pc();
        assert!(build_report(&r).checks.iter().all(|c| c.area != "SSD health"), "no SSD read, no row");
        r.ssd_health = Ok(vec![crate::ssd_health::SsdReading {
            name: "Fast SSD".into(),
            drives: vec!["C:".into()],
            nvme: true,
            temperature: Some(78),
            wear: Some(10),
            read_errors_uncorrected: Some(0),
            write_errors_uncorrected: Some(0),
        }]);
        let hot = build_report(&r);
        let c = check(&hot, "SSD health");
        assert_eq!((c.status, c.penalty), (Status::Warn, 0));
        assert_eq!(hot.score, build_report(&gaming_pc()).score, "costs no points");
        r.ssd_health = Err("needs administrator".into());
        assert_eq!(check(&build_report(&r), "SSD health").status, Status::Unknown);
    }

    #[test]
    fn ssd_headroom_covers_windows_and_game_drives() {
        let mut r = gaming_pc();
        r.disk = Ok(DiskReading { drive: "C:".into(), free_bytes: 50 << 30, size_bytes: 500 << 30 });
        let rep = build_report(&r);
        let c = check(&rep, "SSD headroom");
        assert_eq!((c.status, c.penalty), (Status::Warn, 0));
        assert_eq!(c.detail, "Nearly full: C: has 10% free (50 GB)");
        r.drive_media = MediaType::Hdd;
        assert!(build_report(&r).checks.iter().all(|c| c.area != "SSD headroom"), "no SSD measured, no row");
        assert_eq!(check(&build_report(&gaming_pc()), "SSD headroom").status, Status::Good);
    }

    #[test]
    fn delivery_optimization_row_and_the_optional_fix() {
        // Not set anywhere: Windows' default, sharing on the local network.
        let mut r = gaming_pc();
        let rep = build_report(&r);
        let d = check(&rep, "Delivery Optimization");
        assert_eq!((d.status, d.penalty, d.state.clone()), (Status::Info, 0, Some(SettingState::On)));
        assert_eq!(d.detail, "Sharing updates with PCs on your local network (Windows' default)");
        assert!(d.source.as_deref().unwrap().contains("Windows default"));
        let tip = d.tip.as_deref().unwrap();
        assert!(tip.contains("Windows Update keeps working") && tip.contains("Fixes (optional)"), "{tip}");
        let f = find(&rep, "delivery-opt").expect("fix offered while sharing is on");
        assert_eq!(f.title, "Stop sharing Windows updates with other PCs");
        assert_eq!((f.risk, f.selected, f.needs_admin, f.gain, f.trial, f.info_only), (Risk::Moderate, false, true, 0, false, false));
        assert!(f.undoable);
        assert_eq!(f.restart.as_deref(), Some("Restart your PC"));
        assert!(!f.why.to_lowercase().contains("fps") && f.why.contains("Windows Update keeps working"));
        assert_eq!(rep.score, build_report(&gaming_pc()).score, "it never costs points");

        // Each saved mode: 1, 2, 3 share (with their own words), 0, 99, 100 don't.
        for (mode, words) in [
            (1, "Sharing updates with PCs on your local network"),
            (2, "Sharing updates with a group of PCs"),
            (3, "Sharing updates with PCs on your network and the internet"),
        ] {
            r.do_config = Some(mode);
            let rep = build_report(&r);
            assert_eq!(check(&rep, "Delivery Optimization").detail, words);
            assert!(find(&rep, "delivery-opt").is_some(), "{mode}");
        }
        for mode in [0, 99, 100] {
            r.do_config = Some(mode);
            let rep = build_report(&r);
            let d = check(&rep, "Delivery Optimization");
            assert_eq!((d.detail.as_str(), d.state.clone()), ("Not sharing updates with other PCs", Some(SettingState::Off)));
            assert!(find(&rep, "delivery-opt").is_none(), "nothing to turn off at {mode}");
        }
        // Settings' copy comes before the machine-wide one.
        r.do_settings = Some(3);
        r.do_config = Some(0);
        assert_eq!(check(&build_report(&r), "Delivery Optimization").detail, "Sharing updates with PCs on your network and the internet");

        // A policy decides: shown as managed either way, and no fix.
        for (mode, words) in [(1, "Sharing updates with other PCs, set by a policy"), (0, "Not sharing updates with other PCs, set by a policy")] {
            r.do_policy = Some(mode);
            let rep = build_report(&r);
            let d = check(&rep, "Delivery Optimization");
            assert_eq!(d.detail, words);
            assert_eq!(d.source.as_deref(), Some(state::DO_FROM_POLICY));
            assert!(d.tip.as_deref().unwrap().contains("leaves it alone"));
            assert!(find(&rep, "delivery-opt").is_none(), "no fix over a policy");
        }
        r.do_policy = None;

        // An odd value or a blocked read: Unknown, no tip, no fix, never Off.
        r.do_settings = None;
        r.do_config = Some(7);
        let rep = build_report(&r);
        assert_eq!(check(&rep, "Delivery Optimization").status, Status::Unknown);
        assert!(find(&rep, "delivery-opt").is_none());
        r.do_config = None;
        r.unreadable = vec![("deliveryOptimization".into(), "access denied".into())];
        let rep = build_report(&r);
        let d = check(&rep, "Delivery Optimization");
        assert_eq!((d.status, d.penalty, d.tip.clone()), (Status::Unknown, 0, None));
        assert!(d.detail.contains("access denied"));
        assert!(find(&rep, "delivery-opt").is_none());
    }

    #[test]
    fn fast_startup_and_uptime_rows_and_the_optional_fix() {
        let day = 86_400_000;
        let mut r = gaming_pc();
        r.hiberboot = Some(1);
        r.hibernate_enabled = Some(1);
        r.hiber_file = Some(true);
        r.uptime_ms = Some(9 * day + 4 * 3_600_000);
        let rep = build_report(&r);
        let fs = check(&rep, "Fast Startup");
        assert_eq!((fs.status, fs.penalty, fs.state.clone()), (Status::Info, 0, Some(SettingState::On)));
        assert!(fs.source.is_some());
        let up = check(&rep, "Uptime");
        assert_eq!((up.status, up.penalty), (Status::Info, 0));
        assert!(up.detail.contains("9 days, 4 hours"), "{}", up.detail);
        let tip = up.tip.as_deref().unwrap();
        assert!(tip.contains("Shut down doesn't fully restart") && tip.contains("Restart gives a clean start"), "{tip}");
        assert_eq!(up.source.as_deref(), state::source_for("Uptime"));

        // The fix: Optional group, not picked, needs admin, no points, no FPS claim.
        let f = find(&rep, "fast-startup").expect("fix offered when Fast Startup is on");
        assert_eq!((f.risk, f.selected, f.needs_admin, f.gain, f.trial, f.info_only), (Risk::Moderate, false, true, 0, false, false));
        assert!(f.undoable);
        assert_eq!(f.restart.as_deref(), Some("Next time you shut down"));
        assert!(!f.why.to_lowercase().contains("fps"));
        assert_eq!(rep.score, build_report(&gaming_pc()).score, "Fast Startup and uptime never cost points");

        // A short uptime has no tip; a long one with Fast Startup off gets the plain one.
        r.uptime_ms = Some(2 * day);
        assert!(check(&build_report(&r), "Uptime").tip.is_none());
        r.uptime_ms = Some(8 * day);
        r.hiberboot = Some(0);
        let rep = build_report(&r);
        assert_eq!(check(&rep, "Fast Startup").detail, "Fast Startup is off");
        assert!(check(&rep, "Uptime").tip.as_deref().unwrap().starts_with("A Restart now and then"));
        assert!(find(&rep, "fast-startup").is_none(), "nothing to turn off");

        // Hibernation off: Fast Startup is Off, never reported On, and no fix.
        r.hiberboot = Some(1);
        r.hibernate_enabled = Some(0);
        let rep = build_report(&r);
        let fs = check(&rep, "Fast Startup");
        assert_eq!((fs.state.clone(), fs.detail.as_str()), (Some(SettingState::Off), "Off, because hibernation is off"));
        assert!(find(&rep, "fast-startup").is_none());

        // A blocked read is Unknown: no points, no tip, no fix, never Off.
        r.hibernate_enabled = Some(1);
        r.unreadable = vec![("fastStartup".into(), "access denied".into())];
        let rep = build_report(&r);
        let fs = check(&rep, "Fast Startup");
        assert_eq!((fs.status, fs.penalty, fs.tip.clone()), (Status::Unknown, 0, None));
        assert!(fs.detail.contains("access denied"));
        assert!(find(&rep, "fast-startup").is_none());

        // A policy that requires Fast Startup: On, says why, and no fix,
        // because turning off the local switch would change nothing.
        r.unreadable.clear();
        r.hiberboot = Some(0);
        r.hiberboot_policy = Some(1);
        r.uptime_ms = Some(8 * day);
        let rep = build_report(&r);
        let fs = check(&rep, "Fast Startup");
        assert_eq!((fs.status, fs.penalty, fs.state.clone()), (Status::Info, 0, Some(SettingState::On)));
        assert_eq!(fs.detail, "On, required by a policy on this PC");
        assert_eq!(fs.source.as_deref(), Some(state::FAST_STARTUP_REQUIRED));
        assert!(find(&rep, "fast-startup").is_none(), "no fix that a policy would override");
        let tip = check(&rep, "Uptime").tip.clone().unwrap();
        assert!(!tip.contains("Fixes"), "{tip}");
        // A policy at 0 leaves the local switch in charge, fix and all.
        r.hiberboot = Some(1);
        r.hiberboot_policy = Some(0);
        assert!(find(&build_report(&r), "fast-startup").is_some());
        r.hiberboot_policy = None;

        // No uptime reading: no row, rather than a guess.
        r.uptime_ms = None;
        assert!(build_report(&r).checks.iter().all(|c| c.area != "Uptime"));
    }

    #[test]
    fn every_row_says_how_it_was_checked() {
        let rep = build_report(&gaming_pc());
        for c in &rep.checks {
            assert!(c.source.as_deref().is_some_and(|s| !s.is_empty()), "{} has no source", c.area);
        }
    }

    #[test]
    fn refresh_rate_memory_integrity_and_network() {
        let mut r = gaming_pc();
        r.displays = Ok(vec![
            DisplayReading { device: "D2".into(), name: "Side".into(), current_hz: 60, max_hz: 75, primary: false, adapter: String::new(), ..Default::default() },
            DisplayReading { device: "D1".into(), name: "Main".into(), current_hz: 60, max_hz: 144, primary: true, adapter: String::new(), ..Default::default() },
        ]);
        r.memory_integrity = Some(1);
        r.network = NetworkKind::WiFi;
        let rep = build_report(&r);
        assert_eq!(check(&rep, "Refresh rate").penalty, 10);
        assert!(check(&rep, "Refresh rate").detail.contains("144"), "uses the main screen");
        let fix = rep.fixes.iter().find(|f| f.id == "refresh").expect("refresh fix");
        assert!(fix.selected && !fix.info_only);
        let mi = check(&rep, "Memory Integrity");
        assert_eq!((mi.status, mi.penalty, mi.detail.as_str()), (Status::Info, 0, "On"));
        assert!(mi.tip.as_deref().unwrap().contains("never changes it"));
        // Info only: no steps to turn it off, anywhere.
        assert!(!rep.fixes.iter().any(|f| f.id == "vbs"));
        assert!(!rep.fixes.iter().any(|f| f.how_to.as_deref().unwrap_or("").contains("Core isolation")));
        assert_eq!(check(&rep, "Connection").status, Status::Info);
        assert_eq!(rep.presets.max_refresh_hz, 144);

        r.displays = Ok(vec![DisplayReading { device: "D1".into(), name: "Main".into(), current_hz: 144, max_hz: 144, primary: true, adapter: String::new(), ..Default::default() }]);
        r.memory_integrity = Some(0);
        let rep = build_report(&r);
        assert_eq!(check(&rep, "Refresh rate").status, Status::Good);
        assert!(!rep.fixes.iter().any(|f| f.id == "refresh" || f.id == "vbs"));
        assert_eq!(check(&rep, "Memory Integrity").detail, "Off");

        // Win32_DeviceGuard wins over the registry switch.
        r.device_guard = Some(DeviceGuardReading { vbs_running: true, hvci_running: false, dma_protection: None });
        r.memory_integrity = Some(1);
        let rep = build_report(&r);
        assert_eq!(check(&rep, "Memory Integrity").detail, "Off, Virtualization-based security is on");
        r.device_guard = Some(DeviceGuardReading { vbs_running: true, hvci_running: true, dma_protection: None });
        assert_eq!(check(&build_report(&r), "Memory Integrity").detail, "On");
        r.device_guard = None;
        r.memory_integrity = None;
        assert!(build_report(&r).checks.iter().all(|c| c.area != "Memory Integrity"));
    }

    #[test]
    fn score_never_below_zero() {
        let mut r = gaming_pc();
        r.gpus = Ok(vec![GpuReading {
            name: "Microsoft Basic Display Adapter".into(),
            driver_version: String::new(),
            driver_date: None,
        }]);
        r.ram = Ok(RamReading {
            sticks: vec![RamStick {
                capacity_bytes: 4 << 30,
                speed: Some(3200),
                configured: Some(2133),
                smbios_type: 26,
                slot: String::new(),
            }],
            total_bytes_fallback: 0,
        });
        r.disk = Ok(DiskReading {
            drive: "C:".into(),
            free_bytes: 1 << 30,
            size_bytes: 100 << 30,
        });
        r.drive_media = MediaType::Hdd;
        r.historical_capture = Some(1);
        r.gpu_scheduling = Some(1);
        r.processes = Ok(vec![ProcessSample {
            name: "x".into(),
            cpu: 90.0,
            ram_mb: 1.0,
        }]);
        r.cores = 2;
        r.windows_build = 19045;
        let rep = build_report(&r);
        assert_eq!(rep.score, 0);
    }

    fn has_fix(rep: &ScanReport, id: &str) -> bool {
        rep.fixes.iter().any(|f| f.id == id)
    }

    #[test]
    fn desktop_screen_on_motherboard() {
        let mut r = gaming_pc();
        r.device.chassis_types = vec![3];
        let screen = |adapter: &str| DisplayReading {
            device: "D1".into(),
            name: "Main".into(),
            current_hz: 144,
            max_hz: 144,
            primary: true,
            adapter: adapter.into(),
            ..Default::default()
        };
        r.displays = Ok(vec![screen("Intel(R) UHD Graphics 770")]);
        let rep = build_report(&r);
        assert_eq!(rep.device, DeviceKind::Desktop);
        assert_eq!(check(&rep, "PC type").detail, "Desktop PC with NVIDIA GeForce RTX 3060");
        assert_eq!(check(&rep, "Screen cable").penalty, 20);
        assert!(has_fix(&rep, "screen-cable"));

        r.displays = Ok(vec![screen("NVIDIA GeForce RTX 3060")]);
        let rep = build_report(&r);
        assert!(rep.checks.iter().all(|c| c.area != "Screen cable"));

        // A streaming app's virtual screen and an all-in-one: no cable to move.
        r.displays = Ok(vec![screen("Parsec Virtual Display Adapter")]);
        assert!(build_report(&r).checks.iter().all(|c| c.area != "Screen cable"));
        r.device.chassis_types = vec![13];
        r.displays = Ok(vec![screen("Intel(R) UHD Graphics 770")]);
        assert!(build_report(&r).checks.iter().all(|c| c.area != "Screen cable"));

        // Laptops always route the screen through the built-in chip: no warning.
        r.device.chassis_types = vec![10];
        r.displays = Ok(vec![screen("Intel(R) UHD Graphics 770")]);
        let rep = build_report(&r);
        assert!(rep.checks.iter().all(|c| c.area != "Screen cable"));
    }

    #[test]
    fn gaming_laptop_on_battery() {
        let mut r = gaming_pc();
        r.device = device::DeviceReading {
            chassis_types: vec![10],
            has_battery: true,
            power: Some(device::PowerSource {
                on_battery: true,
                percent: Some(62),
                saver_on: true,
            }),
        };
        let rep = build_report(&r);
        assert_eq!(rep.device, DeviceKind::GamingLaptop);
        let charger = check(&rep, "Charger");
        assert_eq!((charger.status, charger.penalty), (Status::Bad, 15));
        assert_eq!(charger.detail, "Running on battery (62% left)");
        assert_eq!(check(&rep, "Battery saver").penalty, 8);
        for id in ["charger", "battery-saver", "laptop-gpu", "laptop-mode"] {
            assert!(has_fix(&rep, id), "{id}");
        }
        assert!(rep.fixes.iter().filter(|f| f.id.starts_with("laptop")).all(|f| f.info_only && !f.selected));

        r.device.power = Some(device::PowerSource::default());
        let rep = build_report(&r);
        assert_eq!(check(&rep, "Charger").status, Status::Good);
        assert!(!has_fix(&rep, "charger"));
    }

    #[test]
    fn laptop_with_built_in_graphics() {
        let mut r = gaming_pc();
        r.device.chassis_types = vec![9];
        r.gpus = Ok(vec![GpuReading {
            name: "Intel(R) Iris(R) Xe Graphics".into(),
            driver_version: "31.0.101.4502".into(),
            driver_date: Some((2026, 6, 1)),
        }]);
        r.ram = Ok(RamReading {
            sticks: vec![RamStick {
                capacity_bytes: 8 << 30,
                speed: Some(3200),
                configured: Some(3200),
                smbios_type: 26,
                slot: String::new(),
            }],
            total_bytes_fallback: 0,
        });
        let rep = build_report(&r);
        assert_eq!(rep.device, DeviceKind::Laptop);
        assert!(rep.built_in_graphics);
        assert!(!rep.two_gpus, "built-in graphics alone is one GPU");
        assert!(rep.looks_low_end);
        assert_eq!(check(&rep, "PC type").detail, "Laptop with built-in graphics (Intel(R) Iris(R) Xe Graphics)");
        assert_eq!(check(&rep, "RAM channels").penalty, 5, "laptops may list soldered RAM as one stick");
        r.device.chassis_types = vec![3];
        assert_eq!(check(&build_report(&r), "RAM channels").penalty, 10, "one stick hurts built-in graphics most");
        r.device.chassis_types = vec![9];
        assert!(has_fix(&rep, "built-in-games"));
        assert!(has_fix(&rep, "laptop-cool"));
        assert!(!has_fix(&rep, "laptop-gpu"));
    }

    #[test]
    fn unread_gpus_are_not_built_in() {
        let mut r = gaming_pc();
        r.gpus = Err("WMI failed".into());
        let rep = build_report(&r);
        assert!(!rep.built_in_graphics);
        assert!(!has_fix(&rep, "built-in-games"));

        // No driver: it might be a graphics card, so no built-in advice.
        r.gpus = Ok(vec![GpuReading {
            name: "Microsoft Basic Display Adapter".into(),
            driver_version: String::new(),
            driver_date: None,
        }]);
        let rep = build_report(&r);
        assert!(!rep.built_in_graphics);
        assert!(!rep.presets.built_in);
        assert_eq!(check(&rep, "GPU driver").status, Status::Bad);
    }

    // 2b and 2c from the battery scope: the fix is offered only on a PC with
    // a battery when the screen stays on over 5 minutes or never turns off,
    // and it only ever names the on-battery display value.
    #[test]
    fn screen_off_on_battery_only_with_a_battery_and_over_five_minutes() {
        let mut r = gaming_pc();
        r.device.has_battery = false;
        r.device.chassis_types = vec![3];
        r.screen_off_battery = Some(0);
        let rep = build_report(&r);
        assert!(rep.checks.iter().all(|c| c.area != crate::battery::AREA), "no row on a desktop");
        assert!(find(&rep, "screen-off-battery").is_none());

        // A desktop whose only battery is a UPS: Win32_Battery lists it, the
        // battery driver (UPS left out) says no battery, as the card does.
        r.device.has_battery = true;
        r.system_battery = Some(false);
        let rep = build_report(&r);
        assert!(rep.checks.iter().all(|c| c.area != crate::battery::AREA), "no row on a desktop with a UPS");
        assert!(find(&rep, "screen-off-battery").is_none(), "no fix on a desktop with a UPS");
        // The driver couldn't be read: only a laptop counts, never has_battery.
        r.system_battery = None;
        assert!(find(&build_report(&r), "screen-off-battery").is_none(), "a desktop isn't trusted on has_battery alone");
        r.device.chassis_types = vec![10];
        assert!(find(&build_report(&r), "screen-off-battery").is_some(), "a laptop is, when the driver didn't answer");
        r.device.chassis_types = vec![3];

        r.system_battery = Some(true);
        for (now, text) in [(900u32, "15 minutes (900)"), (0, "Never (0)")] {
            r.screen_off_battery = Some(now);
            let rep = build_report(&r);
            let c = check(&rep, crate::battery::AREA);
            assert_eq!((c.status, c.penalty), (Status::Info, 0));
            let f = find(&rep, "screen-off-battery").expect("fix offered");
            assert_eq!(f.risk, Risk::Moderate, "optional fix lives in Moderate group");
            assert!(!f.selected, "never picked for you");
            assert_eq!(f.gain, 0);
            assert!(!f.needs_admin, "a standard account can change its own plan's display timeout");
            assert_eq!(f.changes.len(), 1, "one change only: plugged in and sleep stay");
            let line = &f.changes[0];
            assert!(line.place.contains(VIDEO_IDLE) && line.place.contains("on battery"));
            assert!(!line.place.contains(crate::paths::SLEEP_IDLE));
            assert_eq!((line.now.as_str(), line.new.as_str()), (text, "5 minutes (300)"));
        }
        for good in [180, 300] {
            r.screen_off_battery = Some(good);
            let rep = build_report(&r);
            assert_eq!(check(&rep, crate::battery::AREA).status, Status::Good);
            assert!(find(&rep, "screen-off-battery").is_none(), "nothing to do at {good}");
        }
        r.screen_off_battery = None;
        let rep = build_report(&r);
        assert!(rep.checks.iter().all(|c| c.area != crate::battery::AREA), "no row when the plan didn't answer");
        assert!(find(&rep, "screen-off-battery").is_none());
    }

    #[test]
    fn wifi_power_saving_only_on_wifi_with_an_optional_fix() {
        let mut r = gaming_pc();
        r.wifi_power_ac = Some(2);
        let rep = build_report(&r);
        assert!(rep.checks.iter().all(|c| c.area != "Wi-Fi power saving"), "no row when the PC isn't on Wi-Fi");
        assert!(find(&rep, "wifi-power").is_none());

        r.network = NetworkKind::WiFi;
        let rep = build_report(&r);
        let c = check(&rep, "Wi-Fi power saving");
        assert_eq!(c.status, Status::Info);
        assert_eq!(c.penalty, 0);
        assert_eq!(c.state, Some(SettingState::On));
        assert!(c.detail.contains("Medium Power Saving"));
        let f = find(&rep, "wifi-power").expect("fix offered");
        assert!(!f.selected, "never picked for you");
        assert_eq!(f.gain, 0);
        assert_eq!(f.risk, Risk::Moderate);
        assert!(f.why.contains("doesn't change fps"));
        assert_eq!(f.changes.len(), 1);
        assert!(f.changes[0].place.contains(WIFI_POWER_SAVING) && f.changes[0].now.contains("(2)") && f.changes[0].new.contains("(0)"));

        r.wifi_power_ac = Some(0);
        let rep = build_report(&r);
        assert_eq!(check(&rep, "Wi-Fi power saving").status, Status::Good);
        assert!(find(&rep, "wifi-power").is_none());

        r.wifi_power_ac = None;
        r.unreadable.push(("wifiPower".into(), "access denied".into()));
        let rep = build_report(&r);
        assert_eq!(check(&rep, "Wi-Fi power saving").status, Status::Unknown);
        assert!(find(&rep, "wifi-power").is_none(), "no fix over a value we couldn't read");

        r.unreadable.clear();
        r.wifi_power_ac = Some(9);
        assert_eq!(check(&build_report(&r), "Wi-Fi power saving").status, Status::Unknown, "a value Windows doesn't have");
    }

    #[test]
    fn power_mode_step_only_when_it_can_help() {
        let has = |r: &Readings| build_report(r).fixes.iter().any(|f| f.id == "power-mode" && f.info_only);
        let mut r = gaming_pc();
        r.windows_build = 22631;
        let balanced = PowerPlan { guid: BALANCED_GUID.into(), name: "Balanced".into() };
        r.power = Ok(PowerReading { active_guid: BALANCED_GUID.into(), plans: vec![balanced.clone()] });
        assert!(power_target(r.power.as_ref().unwrap()).is_none(), "no plan fix on offer here");

        r.power_mode_ac = None;
        assert!(!has(&r), "a mode we couldn't read says nothing");
        r.power_mode_ac = Some(BEST_PERFORMANCE_MODE.to_uppercase());
        assert!(!has(&r), "already Best performance");
        r.power_mode_ac = Some(String::new());
        assert!(has(&r), "Balanced mode");
        r.power_mode_ac = Some("961cc777-2547-4f9d-8174-7d86181b8a7a".into());
        assert!(has(&r), "Best power efficiency");
        let desk = r.device.clone();
        r.device = device::DeviceReading { chassis_types: vec![10], has_battery: true, power: Some(device::PowerSource { on_battery: true, percent: Some(80), saver_on: false }) };
        assert!(!has(&r), "on battery, Power mode works differently");
        r.device = desk;

        r.windows_build = 19045;
        assert!(!has(&r), "Windows 10 has no such list");
        r.windows_build = 22631;
        r.power = Ok(PowerReading { active_guid: HIGH_PERF_GUID.into(), plans: vec![balanced, PowerPlan { guid: HIGH_PERF_GUID.into(), name: "High performance".into() }] });
        assert!(!has(&r), "High performance hides the Power mode list");
    }

    #[test]
    fn do_not_disturb_is_unknown_with_steps_never_a_guess() {
        let mut r = gaming_pc();
        r.windows_build = state::WIN11_22H2 - 1;
        assert!(build_report(&r).checks.iter().all(|c| c.area != "Do Not Disturb"), "only on Windows 11 22H2 and later");
        r.windows_build = state::WIN11_22H2;
        let rep = build_report(&r);
        let c = check(&rep, "Do Not Disturb");
        assert_eq!(c.status, Status::Unknown);
        assert_eq!(c.penalty, 0);
        assert!(matches!(c.state, Some(SettingState::Unknown { .. })));
        assert!(c.source.as_deref().unwrap().contains("doesn't guess"));
        assert!(c.tip.as_deref().unwrap().contains("When playing a game"));
        assert!(rep.fixes.iter().all(|f| !f.id.contains("dnd")), "no fix until the setting is known");
    }

    #[test]
    fn directstorage_rides_on_the_game_drives_row() {
        let mut r = gaming_pc();
        r.windows_build = 22631;
        let drive = |nvme| crate::library::LibraryDrive {
            drive: "D:".into(),
            stores: vec!["Steam".into()],
            games: 3,
            media: MediaType::Ssd,
            free_bytes: Some(500 << 30),
            size_bytes: Some(1000 << 30),
            nvme,
        };
        r.game_drives = Ok(vec![drive(Some(true))]);
        let rep = build_report(&r);
        let before = build_report(&{
            let mut q = r.clone();
            q.game_drives = Ok(vec![drive(None)]);
            q
        });
        let c = check(&rep, "Game drives");
        assert_eq!(c.status, Status::Good);
        assert!(c.tip.as_deref().unwrap().contains("ready on D:"));
        assert_eq!(rep.score, before.score, "no points either way");
        assert!(check(&before, "Game drives").tip.is_none());
        assert!(rep.checks.iter().all(|c| c.area != "DirectStorage"), "a line, not a row");
    }

    #[test]
    fn ultimate_plan_is_desktop_only_and_optional() {
        let mut r = gaming_pc();
        r.device.chassis_types = vec![3];
        r.device.has_battery = false;
        let rep = build_report(&r);
        let f = find(&rep, "ultimate-plan").expect("offered on a known desktop");
        assert_eq!((f.risk, f.selected, f.gain, f.undoable, f.tier), (Risk::Moderate, false, 0, true, Tier::Optional));
        assert!(!f.why.to_lowercase().contains("fps") && f.why.contains("Undo switches back"));
        let places: Vec<&str> = f.changes.iter().map(|l| l.place.as_str()).collect();
        assert_eq!(places, ["Power Options (powercfg /duplicatescheme)", "Power Options (powercfg /setactive)"]);
        assert!(f.changes[1].now.contains(BALANCED_GUID), "names the plan you use now: {}", f.changes[1].now);
        let mut no_offer = r.clone();
        no_offer.device.chassis_types = vec![];
        assert_eq!(rep.score, build_report(&no_offer).score, "the offer never costs points");

        // Never on a laptop, a PC with a battery, a case type TweakHawk
        // can't tell, or a dual-CCD X3D chip.
        for (what, change) in [
            ("laptop", (|r: &mut Readings| r.device.chassis_types = vec![10]) as fn(&mut Readings)),
            ("battery", |r: &mut Readings| r.device.has_battery = true),
            ("unknown case", |r: &mut Readings| r.device.chassis_types = vec![]),
            ("x3d", |r: &mut Readings| r.cpu_name = "AMD Ryzen 9 7950X3D 16-Core Processor".into()),
            ("power unread", |r: &mut Readings| r.power = Err("powercfg failed".into())),
        ] {
            let mut x = r.clone();
            change(&mut x);
            assert!(find(&build_report(&x), "ultimate-plan").is_none(), "{what}");
        }
        // Already there, by its own id or as a copy with a new one.
        for plan in [
            PowerPlan { guid: ULTIMATE_GUID.into(), name: "Ultimate Performance".into() },
            PowerPlan { guid: "11111111-2222-3333-4444-555555555555".into(), name: "Ultimate Performance".into() },
        ] {
            let mut x = r.clone();
            if let Ok(p) = &mut x.power {
                p.plans.push(plan);
            }
            assert!(find(&build_report(&x), "ultimate-plan").is_none());
        }
    }

    fn has(rep: &ScanReport, area: &str) -> bool {
        rep.checks.iter().any(|c| c.area == area)
    }

    #[test]
    fn dual_ccd_x3d_keeps_balanced() {
        let mut r = gaming_pc();
        r.cpu_name = "AMD Ryzen 9 7950X3D 16-Core Processor".into();
        let rep = build_report(&r);
        let plan = check(&rep, "Power plan");
        assert_eq!(plan.status, Status::Good, "Balanced is right here");
        assert!(plan.detail.contains("X3D"));
        assert!(!rep.fixes.iter().any(|f| f.id == "power"), "no High performance push");
        assert!(plan_target(r.power.as_ref().unwrap(), &r.cpu_name).is_none());
        assert!(check(&rep, "Game Mode").tip.as_deref().unwrap().contains("X3D"));
        r.app_capture = Some(1);
        r.dvr_store = Some(1);
        let dvr = build_report(&r).fixes.into_iter().find(|f| f.id == "dvr").expect("capture fix");
        assert!(dvr.why.contains("Game Bar itself stays on"), "{}", dvr.why);

        // High performance on: explain, never switch.
        if let Ok(p) = &mut r.power {
            p.active_guid = HIGH_PERF_GUID.into();
        }
        r.game_bar_app = Some(false);
        r.x3d_driver = Some(false);
        let rep = build_report(&r);
        assert_eq!(check(&rep, "Power plan").status, Status::Warn);
        let fix = rep.fixes.iter().find(|f| f.id == "x3d-balanced").expect("steps to Balanced");
        assert!(fix.info_only);
        assert_eq!(check(&rep, "Xbox Game Bar").status, Status::Warn);
        assert_eq!(check(&rep, "X3D driver").status, Status::Warn);
        let driver = rep.fixes.iter().find(|f| f.id == "x3d-driver").expect("driver steps");
        assert!(driver.info_only && driver.how_to.as_deref().unwrap().contains("never downloads"));

        r.x3d_driver = Some(true);
        r.game_bar_app = Some(true);
        let rep = build_report(&r);
        assert_eq!(check(&rep, "X3D driver").status, Status::Good);
        assert!(!has(&rep, "Xbox Game Bar"));

        // A one-CCD X3D chip still gets the usual advice.
        r.cpu_name = "AMD Ryzen 7 7800X3D 8-Core Processor".into();
        if let Ok(p) = &mut r.power {
            p.active_guid = BALANCED_GUID.into();
        }
        r.game_bar_app = Some(false);
        let rep = build_report(&r);
        assert!(rep.fixes.iter().any(|f| f.id == "power"));
        assert!(!has(&rep, "Xbox Game Bar") && !has(&rep, "X3D driver"));
        assert!(plan_target(r.power.as_ref().unwrap(), &r.cpu_name).is_some());
    }

    #[test]
    fn ram_2666_is_only_a_note() {
        let mut r = gaming_pc();
        let stick = RamStick {
            capacity_bytes: 8 << 30,
            speed: Some(2666),
            configured: Some(2666),
            smbios_type: 26,
            slot: String::new(),
        };
        r.ram = Ok(RamReading {
            sticks: vec![stick.clone(), stick],
            total_bytes_fallback: 0,
        });
        let rep = build_report(&r);
        let c = check(&rep, "RAM speed");
        assert_eq!((c.status, c.penalty), (Status::Info, 0));
        assert!(!rep.fixes.iter().any(|f| f.id == "xmp"));
        // DDR5 at 4800 is the JEDEC default, but many kits are rated 4800:
        // a note with the XMP steps in its tip, no points and no BIOS fix.
        let stick = RamStick {
            capacity_bytes: 16 << 30,
            speed: Some(4800),
            configured: Some(4800),
            smbios_type: 34,
            slot: String::new(),
        };
        r.ram = Ok(RamReading {
            sticks: vec![stick.clone(), stick],
            total_bytes_fallback: 0,
        });
        let rep = build_report(&r);
        let c = check(&rep, "RAM speed");
        assert_eq!((c.status, c.penalty), (Status::Info, 0));
        assert!(c.tip.as_deref().unwrap().contains("XMP"));
        assert!(!rep.fixes.iter().any(|f| f.id == "xmp"));
    }

    fn bus(gpu: &str, width: u32, max_width: u32, bar: Option<u64>) -> crate::hw::GpuBusReading {
        crate::hw::GpuBusReading {
            gpu: gpu.into(),
            link: crate::hw::PcieLink {
                width: Some(width),
                max_width: Some(max_width),
                generation: Some(1),
                max_generation: Some(4),
            },
            largest_bar: bar,
            ..Default::default()
        }
    }

    #[test]
    fn pcie_lanes() {
        let mut r = gaming_pc();
        r.device.chassis_types = vec![3];
        r.gpu_bus = Some(bus("NVIDIA GeForce RTX 3060", 16, 16, None));
        let rep = build_report(&r);
        let c = check(&rep, "PCIe lanes");
        assert_eq!(c.status, Status::Good);
        assert!(c.detail.contains("slows down when idle"), "a slow idle link is not a problem");
        assert!(!has(&rep, "Resizable BAR"), "unknown BAR says nothing");

        r.gpu_bus = Some(bus("NVIDIA GeForce RTX 3060", 4, 16, None));
        let rep = build_report(&r);
        let c = check(&rep, "PCIe lanes");
        assert_eq!((c.status, c.penalty), (Status::Warn, 8));
        let fix = rep.fixes.iter().find(|f| f.id == "pcie-slot").expect("slot steps");
        assert!(fix.info_only && fix.why.contains("16 lanes but runs on 4"));

        r.gpu_bus = Some(bus("NVIDIA GeForce RTX 3060", 8, 16, None));
        assert_eq!(check(&build_report(&r), "PCIe lanes").penalty, 4);

        // Laptops are often wired with fewer lanes.
        r.device.chassis_types = vec![10];
        let rep = build_report(&r);
        assert_eq!(check(&rep, "PCIe lanes").status, Status::Info);
        assert!(!rep.fixes.iter().any(|f| f.id == "pcie-slot"));

        // Built-in graphics has no slot to check.
        r.gpu_bus = Some(bus("Intel(R) UHD Graphics 770", 1, 16, None));
        assert!(!has(&build_report(&r), "PCIe lanes"));
    }

    #[test]
    fn gpu_msi_mode_is_read_only_with_a_tip() {
        let mut r = gaming_pc();
        let card = |msi: Option<u32>, support: Option<u32>, failed: Option<&str>| {
            let mut b = bus("NVIDIA GeForce RTX 3060", 16, 16, None);
            b.msi = msi;
            b.interrupt_support = support;
            b.msi_failed = failed.map(str::to_string);
            b
        };
        r.gpu_bus = Some(card(Some(1), Some(7), None));
        let rep = build_report(&r);
        let c = check(&rep, "GPU MSI mode");
        assert_eq!((c.status, c.penalty), (Status::Good, 0));
        assert_eq!(c.state, Some(SettingState::On));

        r.gpu_bus = Some(card(Some(0), Some(7), None));
        let rep = build_report(&r);
        let c = check(&rep, "GPU MSI mode");
        assert_eq!((c.status, c.penalty), (Status::Warn, 0), "no points: no fps claim");
        let tip = c.tip.clone().unwrap_or_default();
        assert!(tip.contains("clean reinstall of your graphics driver") && tip.contains("never changes device settings"), "{tip}");
        assert!(!rep.fixes.iter().any(|f| f.id.contains("msi")), "explain only, never a fix");

        r.gpu_bus = Some(card(Some(0), Some(1), None));
        assert_eq!(check(&build_report(&r), "GPU MSI mode").status, Status::Info, "a card without MSI");
        r.gpu_bus = Some(card(None, Some(7), None));
        assert_eq!(check(&build_report(&r), "GPU MSI mode").status, Status::Unknown);
        r.gpu_bus = Some(card(Some(1), None, Some("access denied")));
        assert_eq!(check(&build_report(&r), "GPU MSI mode").status, Status::Unknown);
        // Built-in graphics: no row.
        r.gpu_bus = Some({
            let mut b = card(Some(0), None, None);
            b.gpu = "Intel(R) UHD Graphics 770".into();
            b
        });
        assert!(!has(&build_report(&r), "GPU MSI mode"));
    }

    #[test]
    fn resizable_bar() {
        let mut r = gaming_pc();
        r.device.chassis_types = vec![3];
        r.gpu_bus = Some(bus("NVIDIA GeForce RTX 3060", 16, 16, Some(12 << 30)));
        let rep = build_report(&r);
        assert_eq!(check(&rep, "Resizable BAR").status, Status::Good);
        assert!(!rep.fixes.iter().any(|f| f.id == "rebar"));

        r.gpu_bus = Some(bus("NVIDIA GeForce RTX 3060", 16, 16, Some(256 << 20)));
        let rep = build_report(&r);
        let c = check(&rep, "Resizable BAR");
        assert_eq!((c.status, c.penalty), (Status::Info, 0));
        let fix = rep.fixes.iter().find(|f| f.id == "rebar").expect("BIOS steps");
        assert!(fix.info_only && fix.risk == Risk::Risky && !fix.selected);
        assert!(fix.how_to.as_deref().unwrap().contains("never changes the BIOS"));

        r.gpu_bus = Some(bus("Intel(R) Arc(TM) A770 Graphics", 16, 16, Some(256 << 20)));
        r.gpus = Ok(vec![GpuReading {
            name: "Intel(R) Arc(TM) A770 Graphics".into(),
            driver_version: "32.0.101.6083".into(),
            driver_date: Some((2026, 10, 1)),
        }]);
        let rep = build_report(&r);
        let c = check(&rep, "Resizable BAR");
        assert_eq!((c.status, c.penalty), (Status::Warn, 8));

        // Cards without support get nothing.
        r.gpu_bus = Some(bus("NVIDIA GeForce GTX 1660", 16, 16, Some(256 << 20)));
        assert!(!has(&build_report(&r), "Resizable BAR"));
    }

    fn screen(device: &str, primary: bool, adapter: &str) -> DisplayReading {
        DisplayReading {
            device: device.into(),
            name: "Screen".into(),
            current_hz: 144,
            max_hz: 144,
            primary,
            adapter: adapter.into(),
            ..Default::default()
        }
    }

    #[test]
    fn screen_max_from_edid() {
        let mut r = gaming_pc();
        let mut d = screen("D1", true, "NVIDIA GeForce RTX 3060");
        d.current_hz = 60;
        d.max_hz = 60;
        d.edid_max_hz = Some(165);
        r.displays = Ok(vec![d.clone()]);
        let rep = build_report(&r);
        let c = check(&rep, "Screen max");
        assert_eq!(c.status, Status::Warn);
        assert!(c.detail.contains("165 Hz") && c.detail.contains("60 Hz"));
        assert!(!rep.fixes.iter().any(|f| f.id == "refresh"), "Windows has nothing faster to switch to");

        // Windows already offers the screen's top rate.
        d.max_hz = 165;
        r.displays = Ok(vec![d.clone()]);
        assert!(!has(&build_report(&r), "Screen max"));
        d.edid_max_hz = None;
        r.displays = Ok(vec![d]);
        assert!(!has(&build_report(&r), "Screen max"));
    }

    #[test]
    fn variable_refresh_is_info_only() {
        let mut r = gaming_pc();
        let mut d = screen("D1", true, "NVIDIA GeForce RTX 3060");
        r.displays = Ok(vec![d.clone()]);
        assert!(!has(&build_report(&r), "Variable refresh"), "nothing known, nothing said");

        d.vrr_capable = Some(true);
        d.vrr_range = Some((48, 144));
        r.displays = Ok(vec![d]);
        r.directx_settings = Some("SwapEffectUpgradeEnable=1;VRROptimizeEnable=0;".into());
        let rep = build_report(&r);
        let c = check(&rep, "Variable refresh");
        assert_eq!((c.status, c.penalty), (Status::Info, 0));
        assert!(c.detail.contains("off") && c.detail.contains("48 to 144 Hz"));
        assert!(c.tip.as_deref().unwrap().contains("Variable refresh rate"));

        r.directx_settings = Some("VRROptimizeEnable=1;".into());
        let c = build_report(&r).checks.into_iter().find(|c| c.area == "Variable refresh").unwrap();
        assert!(c.detail.contains("is on") && c.tip.is_none());
    }

    #[test]
    fn every_screen_on_the_built_in_chip() {
        let mut r = gaming_pc();
        r.device.chassis_types = vec![3];
        r.displays = Ok(vec![
            screen("D1", true, "NVIDIA GeForce RTX 3060"),
            screen("D2", false, "Intel(R) UHD Graphics 770"),
        ]);
        let rep = build_report(&r);
        assert!(!has(&rep, "Screen cable"), "the main screen is on the card");
        let c = check(&rep, "Other screens");
        assert_eq!((c.status, c.penalty), (Status::Info, 0));
        assert!(c.detail.contains("Intel(R) UHD Graphics 770"));

        // A chip name we don't know, with almost no video memory of its own.
        let mut odd = screen("D1", true, "Some Future iGPU");
        odd.adapter_vram = Some(128 << 20);
        r.displays = Ok(vec![odd.clone()]);
        assert_eq!(check(&build_report(&r), "Screen cable").status, Status::Bad);
        odd.adapter_vram = Some(8 << 30);
        r.displays = Ok(vec![odd]);
        assert!(!has(&build_report(&r), "Screen cable"));
        // A streaming app's virtual screen is never a cable to move.
        let mut virt = screen("D1", true, "Parsec Virtual Display Adapter");
        virt.adapter_vram = Some(0);
        r.displays = Ok(vec![virt]);
        assert!(!has(&build_report(&r), "Screen cable"));
    }

    fn calm_regs(value: Option<u32>) -> Vec<RegReading> {
        crate::noise::calm_reads()
            .iter()
            .map(|tg| RegReading { path: tg.path.into(), name: tg.name.into(), value, error: None })
            .collect()
    }

    #[test]
    fn a_fix_promises_points_only_where_a_check_took_them() {
        // A strong PC with transparency on: no Transparency row, so the
        // fix is offered with no points promised.
        let mut r = gaming_pc();
        r.transparency = Some(1);
        let rep = build_report(&r);
        assert!(!rep.looks_low_end && !has(&rep, "Transparency"));
        let t = rep.fixes.iter().find(|f| f.id == "transparency").expect("still offered");
        assert_eq!(t.gain, 0);
        assert!(!t.selected);
    }

    #[test]
    fn calm_windows_values_windows_wont_give_are_couldnt_verify() {
        let mut r = gaming_pc();
        r.windows_build = 22631;
        // Everything off, but Windows refused every read: not "on", no fix.
        r.calm_regs = calm_regs(Some(0)).into_iter().map(|mut x| {
            x.value = None;
            x.error = Some("Windows said access denied".into());
            x
        }).collect();
        let rep = build_report(&r);
        for area in ["Widgets", "Tips and ads"] {
            let c = check(&rep, area);
            assert_eq!(c.status, Status::Unknown, "{area}");
            assert_eq!(c.penalty, 0, "{area}");
            assert!(c.detail.contains("access denied"), "{}", c.detail);
        }
        assert!(rep.fixes.iter().all(|f| f.id != "widgets" && f.id != "tips"));
        // One value refused, another plainly on: still on, the fix is offered.
        let mut regs = calm_regs(Some(0));
        regs[0].value = None;
        regs[0].error = Some("Windows said access denied".into());
        regs[1].value = Some(1);
        r.calm_regs = regs;
        let rep = build_report(&r);
        assert_eq!(check(&rep, "Widgets").status, Status::Warn);
    }

    #[test]
    fn calm_windows_checks_and_fixes() {
        // Not read: nothing flagged, nothing offered.
        let rep = build_report(&gaming_pc());
        assert!(!has(&rep, "Widgets") && !has(&rep, "Tips and ads"));
        assert!(rep.fixes.iter().all(|f| f.id != "widgets" && f.id != "tips"));

        // Windows' defaults: both on.
        let mut r = gaming_pc();
        r.windows_build = 22631;
        r.calm_regs = calm_regs(None);
        let rep = build_report(&r);
        assert_eq!(check(&rep, "Widgets").status, Status::Warn);
        assert_eq!(check(&rep, "Widgets").penalty, 2);
        assert_eq!(check(&rep, "Tips and ads").status, Status::Warn);
        let w = rep.fixes.iter().find(|f| f.id == "widgets").expect("widgets fix");
        assert!(w.undoable && !w.needs_admin && w.risk == Risk::Safe && w.gain >= 1);
        let tips = rep.fixes.iter().find(|f| f.id == "tips").expect("tips fix");
        assert!(tips.undoable && !tips.needs_admin);
        // No claim of fps anywhere in their words.
        for f in [w, tips] {
            assert!(!format!("{} {}", f.title, f.why).to_lowercase().contains("fps"));
        }
        assert!(rep.noise.sources.iter().any(|s| s.id == "widgets" && s.fix.as_deref() == Some("widgets")));

        // All off: good, no fix.
        r.calm_regs = calm_regs(Some(0));
        let rep = build_report(&r);
        assert_eq!(check(&rep, "Widgets").status, Status::Good);
        assert_eq!(check(&rep, "Tips and ads").status, Status::Good);
        assert!(rep.fixes.iter().all(|f| f.id != "widgets" && f.id != "tips"));

        // Windows 10: no Widgets check, tips still judged.
        r.windows_build = 19045;
        r.calm_regs = calm_regs(None);
        let rep = build_report(&r);
        assert!(!has(&rep, "Widgets"));
        assert!(rep.fixes.iter().all(|f| f.id != "widgets"));
        assert!(rep.fixes.iter().any(|f| f.id == "tips"));
    }

    #[test]
    fn overlays_and_rgb_are_info_only() {
        let mut r = gaming_pc();
        r.processes = Ok(vec![
            ProcessSample { name: "Discord.exe".into(), cpu: 0.4, ram_mb: 300.0 },
            ProcessSample { name: "iCUE.exe".into(), cpu: 0.2, ram_mb: 150.0 },
            ProcessSample { name: "svchost.exe".into(), cpu: 2.0, ram_mb: 900.0 },
        ]);
        let rep = build_report(&r);
        assert!(!rep.checks.iter().any(|c| c.area == "Overlays and RGB apps"), "the old row is gone");
        let c = check(&rep, "Game overlays");
        assert_eq!((c.status, c.penalty), (Status::Good, 0));
        assert_eq!(c.detail, "None on. Couldn't tell for: Discord overlay");
        assert!(!rep.checks.iter().any(|c| c.area == "RGB and device apps"), "only one RGB suite");
        assert_eq!(rep.noise.count, Some(2));
        assert_eq!(rep.noise.top[0].name, "Discord");
        assert!(rep.noise.sources.iter().filter(|s| s.id == "overlays" || s.id == "rgb").all(|s| s.fix.is_none()));
        assert!(rep.fixes.iter().all(|f| !f.title.contains("Discord") && !f.title.contains("iCUE")));
    }

    #[test]
    fn stacked_overlays_warn_without_points_or_a_fix() {
        let mut r = gaming_pc();
        let base = build_report(&r).score;
        r.overlay_files = crate::model::OverlayFiles {
            steam_installed: true,
            steam_configs: vec![Ok("\"UserLocalConfigStore\" { \"EnableGameOverlay\" \"1\" }".into())],
            ..Default::default()
        };
        r.processes = Ok(vec![
            ProcessSample { name: "NVIDIA Overlay.exe".into(), cpu: 0.3, ram_mb: 120.0 },
            ProcessSample { name: "RTSS.exe".into(), cpu: 0.1, ram_mb: 20.0 },
            ProcessSample { name: "iCUE.exe".into(), cpu: 0.2, ram_mb: 150.0 },
            ProcessSample { name: "lghub.exe".into(), cpu: 0.1, ram_mb: 90.0 },
        ]);
        let rep = build_report(&r);
        let c = check(&rep, "Game overlays");
        assert_eq!((c.status, c.penalty), (Status::Warn, 0));
        assert_eq!(c.detail, "3 stacked: Steam overlay, NVIDIA overlay, RivaTuner (RTSS)");
        assert_eq!(c.source.as_deref(), Some(crate::overlays::SOURCE));
        assert!(c.tip.as_deref().unwrap().contains("anti-cheat stays safe"));
        let rgb = check(&rep, "RGB and device apps");
        assert_eq!((rgb.status, rgb.penalty), (Status::Info, 0));
        assert_eq!(rgb.detail, "2 running at once: Corsair iCUE, Logitech G HUB");
        assert_eq!(rgb.source.as_deref(), Some("Measured over 2 seconds"));
        assert_eq!(rep.score, base, "no points off");
        assert_eq!(rep.noise.overlays.len(), 3);
        assert!(rep.noise.sources.iter().any(|s| s.id == "overlays" && s.fix.is_none()));
        assert!(rep.fixes.iter().all(|f| !f.id.contains("overlay")), "nothing to apply");
    }

    #[test]
    fn steam_overlay_on_from_its_file_alone_still_reaches_the_card() {
        let mut r = gaming_pc();
        r.processes = Err("access denied".into());
        r.overlay_files = crate::model::OverlayFiles {
            steam_installed: true,
            steam_configs: vec![Ok("\"UserLocalConfigStore\" { \"EnableGameOverlay\" \"1\" }".into())],
            ..Default::default()
        };
        let rep = build_report(&r);
        assert!(check(&rep, "Game overlays").detail.starts_with("One on: Steam overlay. The running apps couldn't be read"));
        assert!(rep.noise.sources.iter().any(|s| s.id == "overlays" && s.apps.is_empty()));
        r.overlay_files = Default::default();
        let c = check(&build_report(&r), "Game overlays").clone();
        assert_eq!((c.status, c.penalty), (Status::Unknown, 0));
    }

    #[test]
    fn noisy_startup_apps_are_tagged_not_picked() {
        let mut r = gaming_pc();
        r.startup = Ok(vec![
            item("OneDrive", r#"C:\Users\a\OneDrive.exe /background"#, false, None),
            item("MyTool", r#"C:\Tools\mytool.exe"#, false, None),
            item("Corsair iCUE5 Software", r#"C:\Program Files\Corsair\iCUE.exe --autorun"#, false, None),
        ]);
        let rep = build_report(&r);
        let apps = rep.fixes.iter().find(|f| f.id == "startup").and_then(|f| f.apps.clone()).expect("startup fix");
        let by = |n: &str| apps.iter().find(|a| a.name == n).unwrap();
        assert!(by("OneDrive").noisy);
        assert!(by("Corsair iCUE5 Software").noisy);
        assert!(!by("Corsair iCUE5 Software").selected, "noisy alone never picks an app");
        assert!(!by("MyTool").noisy);
    }

    #[test]
    fn the_research_rows_show_up_with_their_sources() {
        let mut r = gaming_pc();
        r.network = NetworkKind::WiFi;
        r.wifi = Some(crate::link::WifiReading { rssi_dbm: Some(-75), freq_khz: Some(2_437_000), also_on_5ghz: true, ..Default::default() });
        r.game_drives = Ok(vec![crate::library::LibraryDrive {
            drive: "D:".into(),
            stores: vec!["Steam".into()],
            games: 4,
            media: MediaType::Hdd,
            free_bytes: Some(5 << 30),
            size_bytes: Some(1000 << 30),
            nvme: None,
        }]);
        r.cpu_limit_events = Some(12);
        r.scheduled_tasks = Ok(crate::tasks::parse("\\\tx\tReady\tC:\\a\\GoogleUpdate.exe\tLogon"));
        let before = build_report(&gaming_pc()).score;
        let rep = build_report(&r);
        for area in ["Game drives", "Game drive space", "Wi-Fi signal", "Wi-Fi band", "CPU slowdowns", "Scheduled updaters"] {
            let c = rep.checks.iter().find(|c| c.area == area).unwrap_or_else(|| panic!("{area} missing"));
            assert!(c.source.is_some(), "{area} says how it was checked");
        }
        let lost = crate::library::HDD_PENALTY + crate::library::SPACE_PENALTY + crate::link::WEAK_PENALTY + crate::link::BAND_PENALTY;
        assert_eq!(before.saturating_sub(rep.score), lost, "CPU slowdowns and updaters cost nothing");
        let cpu = rep.checks.iter().find(|c| c.area == "CPU slowdowns").unwrap();
        assert_eq!(cpu.status, Status::Info);
        assert!(cpu.detail.contains("12 times"));

        let mut r = gaming_pc();
        r.game_drives = Err("access denied".into());
        r.scheduled_tasks = Err("timed out".into());
        r.cpu_limit_events = Some(0);
        let rep = build_report(&r);
        assert_eq!(rep.checks.iter().find(|c| c.area == "Game drives").unwrap().status, Status::Unknown);
        assert_eq!(rep.checks.iter().find(|c| c.area == "Scheduled updaters").unwrap().status, Status::Unknown);
        assert_eq!(rep.checks.iter().find(|c| c.area == "CPU slowdowns").unwrap().status, Status::Good);
    }

    #[test]
    fn scheduled_tasks_fix_waits_for_your_picks() {
        let mut r = gaming_pc();
        r.scheduled_tasks = Ok(crate::tasks::parse(
            "\\\tGoogleUpdateTaskMachineUA\tReady\tC:\\Program Files (x86)\\Google\\Update\\GoogleUpdate.exe\tTime\n\
\\Vendor\\\tHelper\tReady\tC:\\Program Files\\Vendor\\helper.exe\tLogon\n\
\\\tAV Update\tReady\tC:\\Program Files\\Acme Antivirus\\up.exe\tDaily\n",
        ));
        let rep = build_report(&r);
        let f = rep.fixes.iter().find(|f| f.id == "sched-tasks").expect("offered");
        assert_eq!(f.title, "Choose scheduled tasks to turn off (2 found)");
        assert!(!f.selected && f.needs_admin && f.undoable && !f.info_only);
        assert_eq!((f.risk, f.gain), (Risk::Moderate, 0));
        assert!(f.restart.is_none(), "takes effect at once");
        let tasks = f.tasks.as_ref().unwrap();
        assert_eq!(tasks.len(), 2);
        assert!(tasks.iter().all(|t| !t.selected), "none picked for you");
        assert!(!f.why.to_lowercase().contains("fps"));
        assert_eq!(f.changes.len(), 1);
        assert_eq!(rep.score, build_report(&{
            let mut q = gaming_pc();
            q.scheduled_tasks = Ok(Vec::new());
            q
        }).score, "never costs points");

        r.scheduled_tasks = Ok(crate::tasks::parse("\\Microsoft\\Windows\\Defrag\\\tScheduledDefrag\tReady\tC:\\Windows\\system32\\defrag.exe\tWeekly"));
        assert!(!build_report(&r).fixes.iter().any(|f| f.id == "sched-tasks"));
        r.scheduled_tasks = Err("timed out".into());
        assert!(!build_report(&r).fixes.iter().any(|f| f.id == "sched-tasks"));
    }

    #[test]
    fn busy_windows_parts_are_never_named_to_close() {
        let mut r = gaming_pc();
        let p = |n: &str, cpu: f64| ProcessSample { name: n.into(), cpu, ram_mb: 100.0 };
        for name in [
            "MsMpEng.exe",
            "TiWorker.exe",
            "svchost.exe",
            "TweakHawk.exe",
            "MoUsoCoreWorker.exe",
            "usoclient.exe",
            "wuauclt.exe",
            "WaaSMedicAgent.exe",
            "SIHClient.exe",
            "MpCmdRun.exe",
            "MsSense.exe",
            "NisSrv.exe",
            "msiexec.exe",
            "DismHost.exe",
            "TrustedInstaller.exe",
        ] {
            r.processes = Ok(vec![p(name, 35.0), p("chrome.exe", 2.0)]);
            let rep = build_report(&r);
            let c = check(&rep, "Background CPU");
            assert_eq!((c.status, c.penalty), (Status::Info, 0), "{name}");
            let tip = c.tip.as_deref().unwrap_or_default();
            assert!(!tip.contains("Close"), "{name}: {tip}");
            assert!(tip.contains("part of Windows"), "{tip}");
        }
        // A busy app is still named, even when Windows is busier.
        r.processes = Ok(vec![p("MsMpEng.exe", 40.0), p("chrome.exe", 20.0)]);
        let rep = build_report(&r);
        let c = check(&rep, "Background CPU");
        assert_eq!((c.status, c.penalty), (Status::Warn, 5));
        assert_eq!(c.tip.as_deref(), Some("Close chrome before gaming if you don't need it"));
    }

    #[test]
    fn ram_with_no_sizes_is_couldnt_verify_not_zero_gb() {
        let mut r = gaming_pc();
        r.ram = Ok(RamReading { sticks: vec![RamStick::default()], total_bytes_fallback: 0 });
        let rep = build_report(&r);
        assert!(rep.checks.iter().all(|c| !c.detail.contains("0 GB installed")));
        let c = check(&rep, "RAM");
        assert_eq!((c.status, c.penalty), (Status::Unknown, 0));
    }

    fn hub(id: &str, name: &str, state: SettingState) -> crate::usb::HubPower {
        crate::usb::HubPower {
            id: id.into(),
            name: name.into(),
            controller: Some("Controller 1".into()),
            root: id.contains("ROOT_HUB"),
            holds: vec!["G502 HERO Gaming Mouse".into()],
            device_ids: vec![r"USB\VID_046D&PID_C08B\0001".into()],
            instance: Some(format!("{id}_0")),
            state,
            source: crate::usb::HUB_POWER_SOURCE.into(),
        }
    }

    #[test]
    fn usb_hub_power_row_and_the_desktop_only_fix() {
        use crate::model::Tier;
        let mut r = gaming_pc();
        r.device.chassis_types = vec![3];
        r.usb_hubs = Some(vec![
            hub(r"USB\ROOT_HUB30\4&1", "USB Root Hub (USB 3.0) on Controller 1", SettingState::On),
            hub(r"USB\VID_05E3&PID_0610\HUB", "Generic USB Hub on Controller 1", SettingState::On),
            hub(r"USB\VID_2109&PID_2817\5&2", "Generic USB Hub on Controller 2", SettingState::Off),
        ]);
        let rep = build_report(&r);
        let c = check(&rep, "USB hub power saving");
        assert_eq!((c.status, c.penalty, c.state.clone()), (Status::Warn, 0, Some(SettingState::On)));
        assert_eq!(c.detail, "Windows may turn off 2 hubs your mouse or keyboard is on: USB Root Hub (USB 3.0) on Controller 1 and Generic USB Hub on Controller 1");
        assert_eq!(c.source.as_deref(), Some(crate::usb::HUB_POWER_SOURCE));
        assert!(c.tip.as_deref().unwrap().contains("fix available, optional"));
        // Its own row: the selective suspend row is untouched.
        assert!(rep.checks.iter().all(|c| c.area != "USB power saving" || !c.detail.contains("hub")));
        let f = find(&rep, "usb-hub-power").expect("offered on a desktop");
        assert_eq!(f.title, "Stop Windows turning off your mouse/keyboard USB hub");
        assert_eq!((f.risk, f.selected, f.needs_admin, f.gain, f.undoable, f.tier), (Risk::Moderate, false, true, 0, true, Tier::Optional));
        assert!(!f.why.to_lowercase().contains("fps") && f.why.contains("Undo"));
        // Each hub by its exact name, only the ones that are on.
        let names: Vec<&str> = f.changes.iter().map(|l| l.setting.as_str()).collect();
        assert_eq!(names, ["USB Root Hub (USB 3.0) on Controller 1", "Generic USB Hub on Controller 1"]);
        assert!(f.changes[0].place.contains(r"USB\ROOT_HUB30\4&1") && f.changes[0].place.contains(preview::HUB_POWER_BOX));
        assert_eq!((f.changes[0].now.as_str(), f.changes[0].new.as_str()), ("Ticked (Windows may turn it off)", "Unticked"));
        let mut none = r.clone();
        none.usb_hubs = None;
        assert_eq!(rep.score, build_report(&none).score, "it never costs points");

        // One hub reads as one.
        let mut one = r.clone();
        one.usb_hubs = Some(vec![hub(r"USB\ROOT_HUB30\4&1", "USB Root Hub (USB 3.0) on Controller 1", SettingState::On)]);
        assert_eq!(check(&build_report(&one), "USB hub power saving").detail, "Windows may turn off the hub your mouse or keyboard is on: USB Root Hub (USB 3.0) on Controller 1");
    }

    #[test]
    fn usb_hub_power_laptop_gate() {
        let mut r = gaming_pc();
        r.usb_hubs = Some(vec![hub(r"USB\ROOT_HUB30\4&1", "USB Root Hub (USB 3.0) on Controller 1", SettingState::On)]);
        // A laptop, a case type that isn't known, a desktop with a battery
        // (a UPS): read only, never the fix.
        for (chassis, battery) in [(vec![10], false), (vec![3, 10], false), (vec![], false), (vec![3], true)] {
            let mut l = r.clone();
            l.device.chassis_types = chassis.clone();
            l.device.has_battery = battery;
            let rep = build_report(&l);
            let c = check(&rep, "USB hub power saving");
            assert_eq!((c.status, c.penalty), (Status::Info, 0), "{chassis:?} {battery}");
            assert!(find(&rep, "usb-hub-power").is_none(), "{chassis:?} {battery}");
        }
        let mut laptop = r.clone();
        laptop.device.chassis_types = vec![10];
        assert!(check(&build_report(&laptop), "USB hub power saving").tip.as_deref().unwrap().contains("Modern Standby"));
        // A hub whose row didn't match is never changed, even on a desktop.
        let mut desk = r.clone();
        desk.device.chassis_types = vec![3];
        let mut h = hub(r"USB\ROOT_HUB30\4&1", "Root", SettingState::On);
        h.instance = None;
        desk.usb_hubs = Some(vec![h]);
        let rep = build_report(&desk);
        assert!(find(&rep, "usb-hub-power").is_none());
        // On a desktop the tip says why, not that it's only for desktops.
        let tip = check(&rep, "USB hub power saving").tip.clone().unwrap();
        assert!(tip.contains("couldn't match") && !tip.contains("only offers"), "{tip}");
    }

    #[test]
    fn usb_hub_power_off_unknown_and_missing() {
        let mut r = gaming_pc();
        r.device.chassis_types = vec![3];
        r.usb_hubs = Some(vec![hub(r"USB\ROOT_HUB30\4&1", "Root", SettingState::Off)]);
        let rep = build_report(&r);
        let c = check(&rep, "USB hub power saving");
        assert_eq!((c.status, c.state.clone()), (Status::Good, Some(SettingState::Off)));
        assert!(find(&rep, "usb-hub-power").is_none());
        // One unreadable hub and none on: Couldn't verify, no fix.
        r.usb_hubs = Some(vec![
            hub(r"USB\ROOT_HUB30\4&1", "Root", SettingState::Off),
            hub(r"USB\VID_05E3&PID_0610\HUB", "Hub", SettingState::Unknown { reason: "Couldn't verify: access denied".into() }),
        ]);
        let rep = build_report(&r);
        let c = check(&rep, "USB hub power saving");
        assert_eq!((c.status, c.penalty), (Status::Unknown, 0));
        assert!(c.detail.contains("access denied"));
        assert!(find(&rep, "usb-hub-power").is_none());
        // No USB mouse or keyboard, or the list wasn't read: no row at all.
        for hubs in [Some(vec![]), None] {
            r.usb_hubs = hubs;
            assert!(build_report(&r).checks.iter().all(|c| c.area != "USB hub power saving"));
        }
    }

    #[test]
    fn pcie_aspm_ssd_trim_and_vrr_step() {
        // 1. PCIe Link State Power Management (AC only, optional, never pre-selected).
        let mut r = gaming_pc();
        r.pcie_aspm_ac = Some(2);
        let rep = build_report(&r);
        let c = check(&rep, "PCIe power saving");
        assert_eq!((c.status, c.penalty), (Status::Info, 0));
        assert!(c.detail.contains("Maximum power savings"));
        let p = find(&rep, "pcie-aspm").expect("pcie-aspm fix offered");
        assert!(!p.selected && p.undoable && !p.info_only);
        assert!(p.changes[0].place.contains(PCIE_ASPM) && p.changes[0].now.contains("(2)") && p.changes[0].new.contains("(0)"));
        r.pcie_aspm_ac = Some(0);
        let rep = build_report(&r);
        assert_eq!(check(&rep, "PCIe power saving").status, Status::Good);
        assert!(find(&rep, "pcie-aspm").is_none());
        r.pcie_aspm_ac = Some(9);
        let rep = build_report(&r);
        assert_eq!(check(&rep, "PCIe power saving").status, Status::Unknown);
        assert!(find(&rep, "pcie-aspm").is_none(), "no fix over an unknown value");

        // 2. SSD TRIM: fix offered only on SSD when trim_on == Some(false), needs admin, optional.
        let mut r = gaming_pc();
        r.drive_media = MediaType::Ssd;
        r.trim_on = Some(false);
        let rep = build_report(&r);
        let t = find(&rep, "ssd-trim").expect("ssd-trim fix offered");
        assert!(!t.selected && t.needs_admin && t.undoable && !t.info_only);
        assert!(t.changes[0].place.contains("NtfsDisableDeleteNotify"));
        assert!(t.why.contains("after a restart"), "Undo may need a restart to take effect");
        r.trim_on = Some(true);
        assert!(find(&build_report(&r), "ssd-trim").is_none());
        r.trim_on = Some(false);
        r.drive_media = MediaType::Hdd;
        assert!(find(&build_report(&r), "ssd-trim").is_none(), "never offered on HDD");

        // 3. Variable / Dynamic refresh rate: info-only step only when VRR-capable and Windows VRR is off.
        let mut r = gaming_pc();
        let mut d = screen("D1", true, "NVIDIA GeForce RTX 3060");
        d.vrr_capable = Some(true);
        r.displays = Ok(vec![d]);
        r.directx_settings = Some("VRROptimizeEnable=0;".into());
        let rep = build_report(&r);
        let v = find(&rep, "vrr-check").expect("vrr-check step offered");
        assert!(v.info_only && !v.selected);
        assert!(v.why.contains("Dynamic refresh rate"));
        r.directx_settings = Some("VRROptimizeEnable=1;".into());
        assert!(find(&build_report(&r), "vrr-check").is_none());
    }
}
