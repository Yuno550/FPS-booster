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
use crate::parse::{self, gb, mb, thousands, HIGH_PERF_GUID, ULTIMATE_GUID};

/// The fastest plan this PC has that isn't active yet: Ultimate Performance
/// first, then High performance. None if a fast plan is already on, or if
/// there's none (many laptops only have Balanced).
pub fn power_target(power: &PowerReading) -> Option<PowerPlan> {
    if is_fast_plan(power) {
        return None;
    }
    let lower = |p: &PowerPlan| p.name.to_lowercase();
    // Copies of Ultimate get a new GUID, so we match by name too.
    let ultimate = power
        .plans
        .iter()
        .find(|p| p.guid == ULTIMATE_GUID || lower(p).contains("ultimate"));
    let high = power
        .plans
        .iter()
        .find(|p| p.guid == HIGH_PERF_GUID || lower(p) == "high performance");
    ultimate.or(high).cloned()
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

fn is_fast_plan(power: &PowerReading) -> bool {
    let name = active_plan(power).name.to_lowercase();
    power.active_guid == HIGH_PERF_GUID
        || power.active_guid == ULTIMATE_GUID
        || name.contains("high performance")
        || name.contains("ultimate")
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
    /// Windows 11 "Optimizations for windowed games" is off. Some(true)
    /// when someone turned it off on purpose (the value says 0).
    windowed_off: Option<bool>,
    is_win11: bool,
    startup: Vec<StartupChoice>,
    temp_bytes: u64,
    low_end: bool,
    /// Penalties by area, so a fix can say how many points it should add.
    penalties: Vec<(String, u32)>,
    driver_old_days: Option<i64>,
    gpu_name: String,
    ram_slow: bool,
    /// (now, top) refresh rate, when the screen runs below its top rate.
    refresh_low: Option<(u32, u32)>,
    memory_integrity_on: bool,
}

impl Facts {
    fn penalty(&self, area: &str) -> u32 {
        self.penalties.iter().filter(|(a, _)| a == area).map(|(_, p)| *p).sum()
    }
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
    let low_end = (ram_gb > 0 && ram_gb < 12) || r.cores <= 4 || !device::is_dedicated(&gpu_name);

    // --- Power plan -----------------------------------------------------
    let mut target = None;
    match &r.power {
        Ok(power) => {
            let active = active_plan(power);
            target = power_target(power);
            if is_fast_plan(power) {
                checks.push(Check::new("Power plan", Status::Good, format!("{} is active", active.name), 0, ""));
            } else if let Some(t) = &target {
                checks.push(Check::new(
                    "Power plan",
                    Status::Bad,
                    format!("{} is active, CPU may clock down mid-game", active.name),
                    15,
                    format!("Switch to {} (fix available)", t.name),
                ));
            } else {
                checks.push(Check::new(
                    "Power plan",
                    Status::Warn,
                    format!("{} is active", active.name),
                    8,
                    "No High Performance plan here. Use Settings > System > Power > Power mode > Best performance.",
                ));
            }
        }
        Err(e) => checks.push(could_not_read("Power plan", e)),
    }

    // --- Game Mode (no value = Windows default, which is on) -------------
    let game_mode_off = r.game_mode == Some(0);
    if game_mode_off {
        checks.push(Check::new(
            "Game Mode",
            Status::Bad,
            "Off",
            10,
            "Turn it on so Windows puts your game first (fix available)",
        ));
    } else {
        checks.push(Check::new("Game Mode", Status::Good, "On", 0, ""));
    }

    // --- Xbox Game Bar capture ------------------------------------------
    let dvr_on = !(r.app_capture == Some(0) || r.dvr_store == Some(0));
    if dvr_on && r.historical_capture == Some(1) {
        checks.push(Check::new(
            "Game Bar capture",
            Status::Bad,
            "Background recording is ON (records your games all the time)",
            10,
            "Turn off Game Bar capture (fix available)",
        ));
    } else if dvr_on {
        checks.push(Check::new(
            "Game Bar capture",
            Status::Warn,
            "Capture is enabled",
            4,
            "Turn off Game Bar capture if you record with something else (fix available)",
        ));
    } else {
        checks.push(Check::new("Game Bar capture", Status::Good, "Off", 0, ""));
    }

    // --- GPU scheduling (read only, we never change it) ------------------
    match r.gpu_scheduling {
        Some(2) => checks.push(Check::new(
            "GPU scheduling",
            Status::Good,
            "Hardware-accelerated GPU scheduling is on",
            0,
            "",
        )),
        Some(1) => checks.push(Check::new(
            "GPU scheduling",
            Status::Warn,
            "Supported but off",
            3,
            "Settings > System > Display > Graphics > Change default graphics settings. Test fps both ways.",
        )),
        _ => checks.push(Check::new(
            "GPU scheduling",
            Status::Info,
            "Not set (older GPU or driver may not support it)",
            0,
            "",
        )),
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
                        format!("Update from {place} (FrameForge does not download anything)"),
                    ));
                    driver_old_days = Some(age);
                } else if age > 180 {
                    checks.push(Check::new(
                        "GPU driver",
                        Status::Warn,
                        detail,
                        8,
                        format!("A newer driver is likely out. Get it from {place}"),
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

            let xmp = "Turn on XMP (Intel) or EXPO (AMD) in your BIOS yourself. FrameForge never touches the BIOS.";
            if let Some(actual) = actual {
                let below_rated = rated.is_some_and(|rated| (actual as f64) < rated as f64 * 0.9);
                let default_speed = (kind == 26 && actual <= 2666) || (kind == 34 && actual <= 4800);
                if below_rated {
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
                    checks.push(Check::new(
                        "RAM speed",
                        Status::Warn,
                        format!("{type_name} at {actual} MT/s, which is the default speed"),
                        6,
                        format!("If your RAM box says a higher speed: {xmp}"),
                    ));
                    ram_slow = true;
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

    // --- Startup apps ----------------------------------------------------
    let mut startup = Vec::new();
    match &r.startup {
        Ok(items) => {
            let offer = startup_offer(items);
            let n = offer.len();
            let names: Vec<&str> = offer.iter().take(6).map(|i| i.name.as_str()).collect();
            let names = names.join(", ");
            let tip = "Disable the ones you can open yourself (fix available)";
            if n > 8 {
                checks.push(Check::new(
                    "Startup apps",
                    Status::Bad,
                    format!("{n} apps start with Windows: {names}..."),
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
                    let needs_admin = i.machine;
                    StartupChoice {
                        id: startup_id(&i.approved_key, &i.name),
                        name: i.name.clone(),
                        command: i.command.clone(),
                        needs_admin,
                        usually_safe,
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
            match by_cpu.first() {
                Some(top) if top.cpu >= 15.0 => checks.push(Check::new(
                    "Background CPU",
                    Status::Warn,
                    cpu_text.join(", "),
                    5,
                    format!("Close {} before gaming if you don't need it", top.name),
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
                    // fast as it fills. Windows has it on by default. Shown,
                    // never changed: some drives are set this way on purpose.
                    match r.trim_on {
                        Some(false) => checks.push(Check::new(
                            "SSD TRIM",
                            Status::Warn,
                            "TRIM is off, so the SSD slows down as it fills",
                            3,
                            "Unless you turned it off on purpose, run this in an admin terminal: fsutil behavior set DisableDeleteNotify 0",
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
                format!("{} Hz, the top rate your screen offers", d.max_hz.max(d.current_hz)),
                0,
                "",
            )),
            _ => {}
        },
        Err(e) => checks.push(could_not_read("Refresh rate", e)),
    }

    // --- Memory Integrity (read only) ---------------------------------------
    let memory_integrity_on = r.memory_integrity == Some(1);
    if memory_integrity_on {
        checks.push(Check::new(
            "Memory Integrity",
            Status::Info,
            "On. Tests found it costs up to about 5% fps, more in a few games",
            0,
            "It protects Windows from attacks, so FrameForge never turns it off",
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
        DeviceKind::Desktop if built_in => "No graphics card, so the fixes focus on freeing up CPU and RAM. GPU presets has game settings for built-in graphics",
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
            .filter(|d| device::is_built_in(&d.adapter))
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

    // --- Visual effects, transparency, background apps ----------------------
    let anim_on = !(r.visual_fx == Some(2) || (r.min_animate.as_deref() == Some("0") && r.taskbar_animations == Some(0)));
    if anim_on {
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
        ));
    } else {
        checks.push(Check::new("Visual effects", Status::Good, "Set for performance", 0, ""));
    }
    let transparency_on = r.transparency != Some(0);
    let bg_apps_on = r.background_apps_disabled != Some(1);
    if low_end && transparency_on {
        checks.push(Check::new(
            "Transparency",
            Status::Warn,
            "See-through taskbar and menus are on",
            2,
            "Turn off (fix available)",
        ));
    }
    if low_end && bg_apps_on && !is_win11 {
        checks.push(Check::new(
            "Background apps",
            Status::Warn,
            "Store apps can run in the background",
            2,
            "Turn off (fix available)",
        ));
    }

    // Windows 11's "Optimizations for windowed games" moves DirectX 10 and
    // 11 games in windowed or borderless mode to a faster way of showing
    // frames, which lowers input lag. The switch is in Settings from 22H2.
    let windowed = crate::parse::windowed_optimizations(r.directx_settings.as_deref());
    let windowed_off = if r.windows_build >= 22621 && windowed != Some(true) {
        checks.push(Check::new(
            "Windowed games",
            Status::Warn,
            "Optimizations for windowed games are off",
            2,
            "Lowers input lag in borderless and windowed games (fix available)",
        ));
        Some(windowed == Some(false))
    } else {
        if r.windows_build >= 22621 {
            checks.push(Check::new("Windowed games", Status::Good, "Optimizations for windowed games are on", 0, ""));
        }
        None
    };

    // --- Score: start at 100, take off each penalty -----------------------
    let lost: u32 = checks.iter().map(|c| c.penalty).sum();
    let score = 100u32.saturating_sub(lost);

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
        windowed_off,
        is_win11,
        startup,
        temp_bytes,
        low_end,
        penalties: checks.iter().map(|c| (c.area.clone(), c.penalty)).collect(),
        driver_old_days,
        gpu_name: gpu_name.clone(),
        ram_slow,
        refresh_low,
        memory_integrity_on,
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
    }
}

fn could_not_read(area: &str, error: &str) -> Check {
    Check::new(area, Status::Info, format!("Could not read: {error}"), 0, "")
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
    let mut out: Vec<ProcessSample> = Vec::new();
    for row in rows {
        // Windows lists "chrome.exe"; the script showed "chrome".
        let name = row
            .name
            .strip_suffix(".exe")
            .or_else(|| row.name.strip_suffix(".EXE"))
            .unwrap_or(&row.name);
        if skip.contains(&name.to_lowercase().as_str()) {
            continue;
        }
        match out.iter_mut().find(|p| p.name.eq_ignore_ascii_case(name)) {
            Some(p) => {
                p.cpu += row.cpu;
                p.ram_mb += row.ram_mb;
            }
            None => out.push(ProcessSample {
                name: name.to_string(),
                cpu: row.cpu,
                ram_mb: row.ram_mb,
            }),
        }
    }
    for p in &mut out {
        p.cpu = (p.cpu * 10.0).round() / 10.0; // one decimal, like the script
    }
    out
}

/// Builds the fix list from what the scan found. Each fix is off unless it's
/// safe, and the person still turns on the ones they want.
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
    };

    if let Some(target) = &f.power_target {
        let why = if f.is_laptop {
            "Keeps your CPU at full speed instead of saving power. On a laptop this drains the battery faster."
        } else {
            "Keeps your CPU at full speed instead of slowing down mid-game."
        };
        fixes.push(fix(
            "power",
            format!("Switch power plan to {}", target.name),
            why,
            Risk::Safe,
            f.penalty("Power plan"),
        ));
    }
    if let Some((now, top)) = f.refresh_low {
        fixes.push(fix(
            "refresh",
            format!("Set your screen to {top} Hz"),
            &format!("It runs at {now} Hz now, so you only see {now} frames a second however many your PC makes."),
            Risk::Safe,
            f.penalty("Refresh rate"),
        ));
    }
    if f.game_mode_off {
        fixes.push(fix(
            "gamemode",
            "Turn on Game Mode".into(),
            "Windows gives your game priority and pauses update installs while you play.",
            Risk::Safe,
            f.penalty("Game Mode"),
        ));
    }
    if f.dvr_on {
        fixes.push(fix(
            "dvr",
            "Turn off Xbox Game Bar capture".into(),
            "Stops background recording. Win+Alt+R recording stops working until you undo.",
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
        fixes.push(w);
    }
    if f.transparency_on {
        let mut t = fix(
            "transparency",
            "Turn off transparency effects".into(),
            "Makes the taskbar and menus solid. Saves a little GPU work.",
            Risk::Safe,
            f.penalty("Transparency").max(1),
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
        fixes.push(s);
    }
    if f.bg_apps_on && !f.is_win11 {
        fixes.push(fix(
            "bgapps",
            "Stop Store apps running in the background".into(),
            "Saves RAM and CPU. Some Store apps (Mail, Phone Link) may stop sending notifications.",
            Risk::Moderate,
            f.penalty("Background apps").max(1),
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
        fixes.push(t);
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
                "Download it from your GPU maker ({}). FrameForge never downloads drivers for you.",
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
            "In each game: set the resolution to 1280x720 or turn on FSR or XeSS upscaling, pick the Low preset, and turn off shadows and anti-aliasing first. Close the browser and launchers while you play. The full list is on the GPU presets screen.",
        ));
    }
    if f.memory_integrity_on {
        fixes.push(Fix {
            id: "vbs".into(),
            title: "Memory Integrity (your choice)".into(),
            why: "Tom's Hardware measured up to about 5% fewer fps with it on, and around 10% in a few games. It also blocks some attacks, so the safest choice is to leave it on.".into(),
            risk: Risk::Risky,
            undoable: true,
            needs_admin: true,
            info_only: true,
            gain: 0,
            how_to: Some(
                "Only if you accept the risk: Windows Security > Device security > Core isolation > Memory integrity > Off, then restart. Turn it back on the same way. FrameForge never changes it."
                    .into(),
            ),
            selected: false,
            apps: None,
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
        });
    }
    fixes
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(check(&rep, "Power plan").penalty, 8);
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
                speed: Some(2666),
                configured: Some(2666),
                smbios_type: 26,
            }],
            total_bytes_fallback: 0,
        });
        let rep = build_report(&r);
        assert_eq!(check(&rep, "RAM size").status, Status::Warn);
        assert_eq!(check(&rep, "RAM speed").penalty, 6);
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
        // No fix: it's shown, never changed.
        assert!(!build_report(&r).fixes.iter().any(|f| f.id.contains("trim")));
        r.drive_media = MediaType::Hdd;
        assert!(find(&build_report(&r)).is_none(), "hard drives have no TRIM");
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
    fn failed_reads_become_info() {
        let mut r = Readings::blank();
        r.startup = Err("access denied".into());
        let rep = build_report(&r);
        let c = check(&rep, "Startup apps");
        assert_eq!(c.status, Status::Info);
        assert_eq!(c.detail, "Could not read: access denied");
        assert!(rep.score <= 100);
    }

    #[test]
    fn refresh_rate_memory_integrity_and_network() {
        let mut r = gaming_pc();
        r.displays = Ok(vec![
            DisplayReading { device: "D2".into(), name: "Side".into(), current_hz: 60, max_hz: 75, primary: false, adapter: String::new() },
            DisplayReading { device: "D1".into(), name: "Main".into(), current_hz: 60, max_hz: 144, primary: true, adapter: String::new() },
        ]);
        r.memory_integrity = Some(1);
        r.network = NetworkKind::WiFi;
        let rep = build_report(&r);
        assert_eq!(check(&rep, "Refresh rate").penalty, 10);
        assert!(check(&rep, "Refresh rate").detail.contains("144"), "uses the main screen");
        let fix = rep.fixes.iter().find(|f| f.id == "refresh").expect("refresh fix");
        assert!(fix.selected && !fix.info_only);
        assert_eq!(check(&rep, "Memory Integrity").penalty, 0);
        let vbs = rep.fixes.iter().find(|f| f.id == "vbs").expect("vbs info");
        assert!(vbs.info_only && !vbs.selected);
        assert_eq!(check(&rep, "Connection").status, Status::Info);
        assert_eq!(rep.presets.max_refresh_hz, 144);

        r.displays = Ok(vec![DisplayReading { device: "D1".into(), name: "Main".into(), current_hz: 144, max_hz: 144, primary: true, adapter: String::new() }]);
        r.memory_integrity = Some(0);
        let rep = build_report(&r);
        assert_eq!(check(&rep, "Refresh rate").status, Status::Good);
        assert!(!rep.fixes.iter().any(|f| f.id == "refresh" || f.id == "vbs"));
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
}
