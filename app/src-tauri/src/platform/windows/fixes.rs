//! Applying fixes, Undo, and Game mode.
//!
//! The rules, same as the script:
//! - Only fixes the person switched on, one by one.
//! - The original value is saved to the backup file BEFORE each change.
//! - Never BIOS, Defender, services, or downloads, and never turns off Windows
//!   Update. Its one Windows Update setting is the optional `delivery-opt` fix.
//! - "Do it yourself" fixes (driver, XMP) are never applied here.
//!
//! Each fix reads the PC again right before changing it, instead of trusting
//! an old scan. Things can change between the scan and the click.
//!
//! Every change is read back from Windows after it's made. A fix only goes
//! in "applied" when Windows shows the new value; otherwise it goes in
//! "problems" with what didn't take. Undo checks the same way.

use frameforge_core::backup::{Backup, RegData, UndoStep};
use frameforge_core::model::{ApplyReport, GameModeReport, CompatChoice, GpuChoice, PowerPlan, PowerReading, UndoReport};
use frameforge_core::parse;
use frameforge_core::rules::join_and;
use frameforge_core::{preview, rules, temp};

use super::scan::*;
use super::{apply_now, calm, files, power, presets, processes, registry as reg, temp_clean};

/// The order fixes run in. Anything not on this list is refused.
/// USB selective suspend comes after the power plan, so it changes the plan
/// that's in use once the power fix has run.
const ORDER: &[&str] = &[
    "power",
    "ultimate-plan",
    "x3d-balanced",
    "refresh",
    "gamemode",
    "dvr",
    "windowed",
    "vfx",
    "transparency",
    "bgapps",
    "widgets",
    "tips",
    "mouse",
    "usb-suspend",
    "wifi-power",
    "pcie-aspm",
    "screen-off-battery",
    "usb-hub-power",
    "hags",
    "fast-startup",
    "ssd-trim",
    "hibernate-off",
    "delivery-opt",
    "access-hotkeys",
    "copilot-off",
    "recall-off",
    "store-bg-deny",
    "browser-bg",
    "restart-apps",
    "sched-tasks",
    "startup",
    "temp",
    "windows-temp",
    "shader-cache",
    "launcher-cache",
    "crash-dumps",
    "recycle-bin",
];

/// Runs the chosen fixes. `startup_ids` are the ids (see `rules::startup_id`)
/// of the startup apps the person switched on under "Choose startup apps to
/// disable", and `task_ids` the full names of the scheduled tasks they
/// switched on under "Choose scheduled tasks to turn off". `recycle_ok` is
/// the Recycle Bin size the person ticked a box to say yes to, if they did,
/// and `shader_ok` the same for the old shader cache files.
pub fn apply(ids: &[String], startup_ids: &[String], task_ids: &[String], recycle_ok: Option<u64>, shader_ok: Option<u64>) -> Result<ApplyReport, String> {
    // Held until every fix has saved, so an Undo can't run in between.
    let _lock = files::lock_backup()?;
    // A damaged backup file stops everything, like the script.
    let mut backup = files::load_backup()?;
    let admin = is_admin();
    let mut report = ApplyReport::default();

    for id in ids {
        if !ORDER.contains(&id.as_str()) {
            let why = match id.as_str() {
                "driver" | "xmp" | "vbs" => "is one you do yourself, so TweakHawk didn't touch it",
                _ => "isn't a fix TweakHawk knows",
            };
            report.problems.push(format!("\"{id}\" {why}."));
        }
    }

    for id in ORDER.iter().filter(|id| ids.iter().any(|x| x == *id)) {
        let result = match *id {
            "power" => fix_power(&mut backup),
            "ultimate-plan" => fix_ultimate_plan(&mut backup),
            "x3d-balanced" => fix_x3d_balanced(&mut backup),
            "refresh" => presets::fix_refresh(),
            "gamemode" => fix_game_mode(&mut backup),
            "dvr" => fix_dvr(&mut backup),
            "windowed" => fix_windowed_games(&mut backup),
            "vfx" => fix_visual_effects(&mut backup),
            "transparency" => fix_transparency(&mut backup),
            "bgapps" => fix_background_apps(&mut backup),
            "widgets" => fix_widgets(&mut backup, admin),
            "tips" => fix_tips(&mut backup),
            "mouse" => fix_mouse(&mut backup),
            "usb-suspend" => fix_usb_suspend(&mut backup),
            "wifi-power" => fix_wifi_power(&mut backup),
            "pcie-aspm" => fix_pcie_aspm(&mut backup),
            "screen-off-battery" => fix_screen_off_battery(&mut backup),
            "usb-hub-power" => fix_usb_hub_power(&mut backup, admin),
            "hags" => fix_hags(&mut backup, admin),
            "fast-startup" => fix_fast_startup(&mut backup, admin),
            "ssd-trim" => fix_ssd_trim(&mut backup, admin),
            "hibernate-off" => fix_hibernate_off(&mut backup, admin),
            "delivery-opt" => fix_delivery_sharing(&mut backup, admin),
            "access-hotkeys" => fix_access_hotkeys(&mut backup),
            "copilot-off" => fix_copilot(&mut backup, admin),
            "recall-off" => fix_recall(&mut backup, admin),
            "store-bg-deny" => fix_store_background(&mut backup, admin),
            "browser-bg" => fix_browser_background(&mut backup, admin),
            "restart-apps" => fix_restart_apps(&mut backup),
            "sched-tasks" => fix_sched_tasks(&mut backup, task_ids, admin, &mut report),
            "startup" => fix_startup(&mut backup, startup_ids, admin, &mut report),
            "temp" => fix_temp(),
            "windows-temp" => fix_windows_temp(admin),
            "shader-cache" => fix_shader_cache(shader_ok),
            "launcher-cache" => fix_launcher_cache(),
            "crash-dumps" => fix_crash_dumps(),
            "recycle-bin" => super::recycle::empty(recycle_ok).map(Some),
            _ => unreachable!("ORDER only holds known ids"),
        };
        match result {
            Ok(Some(note)) if note.starts_with(UNCHANGED) => {
                report.unchanged.push(title(id).to_string());
                report.unchanged_ids.push(id.to_string());
                report.notes.push(note[UNCHANGED.len()..].to_string());
            }
            Ok(note) => {
                report.applied.push(title(id).to_string());
                report.applied_ids.push(id.to_string());
                if let Some(note) = note {
                    report.notes.push(note);
                }
            }
            Err(e) => {
                report.problems.push(format!("{}: {e}", title(id)));
                report.failed_ids.push(id.to_string());
            }
        }
    }
    if let Some(note) = preview::apply_restart_note(&report.applied_ids) {
        report.notes.push(note.into());
    }
    Ok(report)
}

pub(super) fn title(id: &str) -> &'static str {
    match id {
        "power" => "Power plan",
        "ultimate-plan" => "Ultimate Performance plan",
        "x3d-balanced" => "Balanced power plan",
        "refresh" => "Refresh rate",
        "gamemode" => "Game Mode",
        "dvr" => "Game Bar capture",
        "windowed" => "Windowed games",
        "vfx" => "Visual effects",
        "transparency" => "Transparency",
        "bgapps" => "Background apps",
        "widgets" => "Widgets and Start web search",
        "tips" => "Windows tips, suggestions and ads",
        "mouse" => "Enhance pointer precision",
        "usb-suspend" => "USB selective suspend",
        "wifi-power" => "Wi-Fi power saving",
        "pcie-aspm" => "PCIe power saving",
        "screen-off-battery" => "Screen off on battery",
        "usb-hub-power" => "USB hub power saving",
        "hags" => "GPU scheduling",
        "fast-startup" => "Fast Startup",
        "ssd-trim" => "SSD TRIM",
        "hibernate-off" => "Hibernation",
        "delivery-opt" => "Delivery Optimization sharing",
        "access-hotkeys" => "Accessibility shortcuts",
        "copilot-off" => "Older Copilot sidebar",
        "recall-off" => "Recall snapshots",
        "store-bg-deny" => "Store apps in the background",
        "browser-bg" => "Browsers in the background",
        "restart-apps" => "Reopen apps after sign-in",
        "sched-tasks" => "Scheduled tasks",
        "startup" => "Startup apps",
        "temp" => "Temp files",
        "windows-temp" => "Windows temp files",
        "shader-cache" => "Shader caches",
        "launcher-cache" => "Launcher web caches",
        "crash-dumps" => "Crash dumps",
        "recycle-bin" => "Recycle Bin",
        _ => "Fix",
    }
}

type FixResult = Result<Option<String>, String>;

/// Starts the note of a fix that had nothing to do, so it isn't counted as
/// applied. Only this file and `presets` make these notes.
const UNCHANGED: &str = "\u{1}";

/// A fix that found Windows already set the way it wants.
pub(super) fn unchanged(note: impl Into<String>) -> FixResult {
    Ok(Some(format!("{UNCHANGED}{}", note.into())))
}

/// What Game mode and the power fix say on Ryzen X3D chips, where they keep the plan.
const X3D_KEPT: &str = "Kept your power plan: Ryzen X3D chips need Balanced to put games on the cache cores.";

/// A laptop or a PC with a battery, read the way the scan reads it (the case
/// type from WMI, then whether Windows lists a battery), so the fix picks
/// the same plan the scan showed. Ultimate is never picked there. If WMI
/// can't be reached, Windows' own power status stands in for the battery.
pub(super) fn is_portable_now() -> bool {
    let wmi = super::wmi_reads::connect(None).ok();
    let reading = frameforge_core::device::DeviceReading {
        chassis_types: wmi.as_ref().map(super::wmi_reads::chassis_types).unwrap_or_default(),
        has_battery: match wmi.as_ref() {
            Some(conn) => super::wmi_reads::has_battery(conn),
            None => power_source().is_some(),
        },
        power: None,
    };
    frameforge_core::device::is_portable(&reading) || reading.has_battery
}

fn fix_power(backup: &mut Backup) -> FixResult {
    if is_x3d() {
        return unchanged(X3D_KEPT);
    }
    let now = power::read()?;
    let portable = is_portable_now();
    // While Game mode is on, the plan it goes back to is the one to fix, or
    // turning Game mode off would undo this fix.
    if let Some(saved) = files::read_game_mode_plan()? {
        let after = PowerReading { plans: now.plans.clone(), active_guid: saved.guid.clone() };
        let Some(target) = rules::power_target_for(&after, portable) else {
            return unchanged("Power plan was already set for speed.");
        };
        if backup.record_power(&saved.guid, &saved.name) {
            files::save_backup(backup)?;
        }
        files::replace_game_mode_plan(&target)?;
        // Undo during Game mode puts your old plan back as the active one, so
        // switch now too when the plan running isn't already set for speed.
        if rules::power_target_for(&now, portable).is_some() {
            power::set_active(&target)?;
        }
        return Ok(Some(format!("Game mode is on, so {} stays on after you turn Game mode off.", target.name)));
    }
    let Some(target) = rules::power_target_for(&now, portable) else {
        return unchanged("Power plan was already set for speed.");
    };
    let active = rules::active_plan(&now);
    if backup.record_power(&active.guid, &active.name) {
        files::save_backup(backup)?;
    }
    power::set_active(&target)?;
    Ok(None)
}

/// Ryzen X3D only, and only when the person asks for it ("Do it for me" on
/// the manual step): switches to Windows' own Balanced plan, the one AMD's
/// 3D V-Cache driver needs to put games on the cache cores. The plan from
/// before is saved in the backup first, so Undo puts it back. Windows is
/// read back after the switch.
fn fix_x3d_balanced(backup: &mut Backup) -> FixResult {
    if !is_x3d() {
        return Err("this PC doesn't have a Ryzen X3D chip, so the power plan was left alone".into());
    }
    let now = power::read()?;
    let Some(balanced) = rules::balanced_plan(&now) else {
        return Err("Windows doesn't list its Balanced plan on this PC, so nothing was changed".into());
    };
    // While Game mode is on, the plan it goes back to is the one to change,
    // or turning Game mode off would undo this. That plan is the one the
    // backup holds, so it's the one Undo puts back.
    let mut game_mode_plan = None;
    if let Some(saved) = files::read_game_mode_plan()? {
        if !saved.guid.eq_ignore_ascii_case(parse::BALANCED_GUID) {
            if backup.record_power(&saved.guid, &saved.name) {
                files::save_backup(backup)?;
            }
            files::replace_game_mode_plan(&balanced)?;
            game_mode_plan = Some(saved.name);
        }
    }
    if now.active_guid.eq_ignore_ascii_case(parse::BALANCED_GUID) {
        return match game_mode_plan {
            Some(old) => Ok(Some(format!("Game mode is on, so {} stays on after you turn Game mode off. Undo puts {old} back.", balanced.name))),
            None => unchanged("Balanced was already in use."),
        };
    }
    let active = rules::active_plan(&now);
    if backup.record_power(&active.guid, &active.name) {
        files::save_backup(backup)?;
    }
    power::set_active(&balanced)?;
    let old = game_mode_plan.unwrap_or(active.name);
    Ok(Some(format!("{} is in use now. Undo puts {old} back.", balanced.name)))
}

/// Optional, desktop only: adds a copy of Windows' hidden Ultimate
/// Performance plan and turns it on. Windows is read again first with the
/// scan's rule (a case that says desktop, no battery, not a dual-CCD X3D
/// chip, no Ultimate plan yet). The copy is saved in the backup before it's
/// switched on, and Windows is read back. Undo switches to the plan from
/// before and deletes only that copy.
fn fix_ultimate_plan(backup: &mut Backup) -> FixResult {
    if is_x3d() {
        return unchanged(X3D_KEPT);
    }
    let wmi = super::wmi_reads::connect(None).ok();
    let reading = frameforge_core::device::DeviceReading {
        chassis_types: wmi.as_ref().map(super::wmi_reads::chassis_types).unwrap_or_default(),
        has_battery: wmi.as_ref().map(super::wmi_reads::has_battery).unwrap_or(true),
        power: None,
    };
    if reading.has_battery || !frameforge_core::device::is_known_desktop(&reading) {
        return Err("Windows doesn't say this PC is a desktop, so no plan was added".into());
    }
    if backup.has(frameforge_core::backup::PLAN_COPY_ID) {
        return unchanged("TweakHawk already added an Ultimate Performance plan. Undo removes it.");
    }
    let now = power::read()?;
    let has_ultimate = now.plans.iter().any(|p| p.guid.eq_ignore_ascii_case(parse::ULTIMATE_GUID) || p.name.to_lowercase().contains("ultimate"));
    if has_ultimate {
        return unchanged("This PC already has an Ultimate Performance plan, so none was added.");
    }
    // While Game mode is on, the plan it goes back to is the one Undo returns to.
    let back_to = files::read_game_mode_plan()?.unwrap_or_else(|| rules::active_plan(&now));
    let copy = power::duplicate_ultimate()?;
    if !backup.record_plan_copy(&copy.guid, &back_to.guid, &back_to.name) || files::save_backup(backup).is_err() {
        // Not in the backup, so Undo couldn't find it: take it away now.
        let _ = power::delete_plan(&copy.guid);
        return Err("the added plan couldn't be saved in the backup, so it was removed again".into());
    }
    if files::game_mode_saved() {
        files::replace_game_mode_plan(&copy)?;
    }
    power::set_active(&copy)?;
    Ok(Some(format!("{} is added and in use. Undo switches back to {} and removes it.", copy.name, back_to.name)))
}

/// Undo for the added Ultimate copy: back to the saved plan if the copy is
/// in use (Balanced if that plan is gone), then the copy is deleted and the
/// list read back. Ok(Some) is a note: the copy was already gone.
fn undo_plan_copy(guid: &str, back_to: &str, back_label: &str) -> Result<Option<String>, String> {
    let now = power::read()?;
    if !now.plans.iter().any(|p| p.guid.eq_ignore_ascii_case(guid)) {
        return Ok(Some("The Ultimate Performance plan TweakHawk added isn't on this PC any more, so there was nothing to remove.".into()));
    }
    let back = now
        .plans
        .iter()
        .find(|p| p.guid.eq_ignore_ascii_case(back_to))
        .or_else(|| now.plans.iter().find(|p| p.guid.eq_ignore_ascii_case(BALANCED)))
        .cloned()
        .unwrap_or(PowerPlan { guid: back_to.to_string(), name: back_label.to_string() });
    if now.active_guid.eq_ignore_ascii_case(guid) {
        power::set_active(&back)?;
    }
    // Game mode would otherwise switch back to a plan that's gone.
    if files::read_game_mode_plan()?.is_some_and(|p| p.guid.eq_ignore_ascii_case(guid)) {
        files::replace_game_mode_plan(&back)?;
    }
    power::delete_plan(guid)?;
    Ok(None)
}

/// Sets the registry values a fix changes, from `preview::registry_targets`:
/// the same list "What will this change?" shows, so the two can't drift
/// apart. Each one is backed up first and read back.
fn set_targets(backup: &mut Backup, id: &str) -> Result<(), String> {
    for t in preview::targets_for(id, is_x3d(), reg::read_u32(GRAPHICS, "HwSchMode"), is_admin()) {
        // A value set only where Windows already keeps it is skipped when
        // it isn't there, the same as the preview shows.
        if !preview::applies(&t, reg::read(t.path, t.name).as_ref()) {
            continue;
        }
        reg::set_with_backup(backup, t.path, t.name, t.new)?;
    }
    Ok(())
}

fn fix_game_mode(backup: &mut Backup) -> FixResult {
    set_targets(backup, "gamemode")?;
    Ok(None)
}

fn fix_dvr(backup: &mut Backup) -> FixResult {
    // On Ryzen X3D chips, AMD's driver uses Game Bar to tell when a game
    // runs, so only background recording is switched off there.
    set_targets(backup, "dvr")?;
    if is_x3d() {
        return Ok(Some("Background recording is off. Game Bar stays on, because your Ryzen X3D chip uses it to spot games.".into()));
    }
    Ok(None)
}

/// Settings > Display > Graphics > "Optimizations for windowed games".
/// Windows keeps it as one entry in a text value that can hold other
/// graphics settings (like Auto HDR), so only that entry changes.
/// https://support.microsoft.com/en-us/topic/3f006843-2c7e-4ed0-9a5e-f9389e535952
fn fix_windowed_games(backup: &mut Backup) -> FixResult {
    if windows_build() < 22621 {
        return Err("this needs Windows 11 version 22H2 or newer".into());
    }
    let now = reg::read_text(DIRECTX_USER, DIRECTX_GLOBAL);
    if parse::windowed_optimizations(now.as_deref()) == Some(true) {
        return unchanged("Optimizations for windowed games were already on.");
    }
    let new = parse::with_directx_setting(now.as_deref(), "SwapEffectUpgradeEnable", "1");
    reg::set_with_backup(backup, DIRECTX_USER, DIRECTX_GLOBAL, RegData::Str(new))?;
    Ok(Some("Windowed games: restart any game that's open to get the lower input lag.".into()))
}

fn fix_visual_effects(backup: &mut Backup) -> FixResult {
    set_targets(backup, "vfx")?;
    // Window animations can be switched off now, not only after a sign-out.
    // Then ask Windows, so it's only called done when they really are off.
    apply_now::set_animations(false);
    match apply_now::animations_on() {
        Some(true) => Err("the settings were saved, but Windows still shows window animations".into()),
        Some(false) => Ok(None),
        None => Ok(Some("Visual effects are saved and take effect after you sign out.".into())),
    }
}

fn fix_transparency(backup: &mut Backup) -> FixResult {
    set_targets(backup, "transparency")?;
    // The same message the Settings app sends, so the taskbar updates now.
    apply_now::tell_windows("ImmersiveColorSet");
    Ok(None)
}

/// Both copies of Settings' "Let apps run in the background" switch, the
/// same two values as the "turn off" file at
/// https://www.elevenforum.com/t/enable-or-disable-background-apps-in-windows-11.923/
fn fix_background_apps(backup: &mut Backup) -> FixResult {
    set_targets(backup, "bgapps")?;
    Ok(Some("Store apps stop running in the background after you sign out. Normal desktop apps aren't affected.".into()))
}

/// Calm Windows: Widgets and web results in Start search off. Newer Windows
/// 11 builds can refuse the Widgets switch. Then it's left as it was, its
/// backup line is dropped (nothing changed to undo), and the rest still runs.
fn fix_widgets(backup: &mut Backup, admin: bool) -> FixResult {
    let mut blocked = false;
    for t in preview::targets_for("widgets", false, None, admin) {
        let id = frameforge_core::backup::registry_id(t.path, t.name);
        let saved_before = backup.entries.iter().any(|e| e.id.eq_ignore_ascii_case(&id));
        let before = reg::read(t.path, t.name);
        match reg::set_with_backup(backup, t.path, t.name, t.new.clone()) {
            Ok(()) => {}
            Err(_) if t.name == "TaskbarDa" => {
                blocked = true;
                // Only forget a line this run added, and only while the
                // value really is still the one it saved.
                if !saved_before && reg::read(t.path, t.name) == before {
                    backup.remove(&id);
                    files::save_backup(backup)?;
                }
            }
            Err(e) => return Err(e),
        }
    }
    let mut note = String::from("Web results in Start search are off. Start search still finds your apps, files and settings.");
    if blocked {
        note.push_str(" Windows wouldn't let TweakHawk change the Widgets button on this PC, so it was left as it was. You can turn it off in Settings > Personalization > Taskbar.");
    } else {
        note.push_str(" Widgets are off the taskbar.");
    }
    Ok(Some(note))
}

/// Calm Windows: tips, suggested apps, the advertising ID and tailored
/// experiences off. Your own switches only, no service is touched.
fn fix_tips(backup: &mut Backup) -> FixResult {
    set_targets(backup, "tips")?;
    Ok(Some("Windows tips, suggested apps and the advertising ID are off. Turn any back on in Settings > Privacy & security.".into()))
}

/// Enhance pointer precision off: Windows' own "off" values, then the same
/// call the Mouse settings make, so it changes now, and a read back.
fn fix_mouse(backup: &mut Backup) -> FixResult {
    set_targets(backup, "mouse")?;
    sync_mouse()?;
    Ok(None)
}

/// Makes the pointer Windows is running match the registry's Mouse values.
/// An error means Windows answered and still runs the other way.
fn sync_mouse() -> Result<(), String> {
    let want = preview::mouse_values(
        reg::read_text(MOUSE, "MouseThreshold1").as_deref(),
        reg::read_text(MOUSE, "MouseThreshold2").as_deref(),
        reg::read_text(MOUSE, "MouseSpeed").as_deref(),
    );
    match apply_now::mouse_accel() {
        Some(now) if now == want => return Ok(()),
        // Windows won't say (no desktop): the registry applies at sign-in.
        None => return Ok(()),
        Some(_) => {}
    }
    apply_now::set_mouse_accel(want);
    match apply_now::mouse_accel() {
        Some(now) if now != want => Err("the setting is saved, but Windows still runs the old pointer speed-up".into()),
        _ => Ok(()),
    }
}

/// The power plans a plan setting changes on: the one in use, and while
/// Game mode is on, also the plan Game mode goes back to. Otherwise turning
/// Game mode off would bring the old setting back.
fn plans_for_setting() -> Result<Vec<String>, String> {
    let active = power::read()?.active_guid;
    let mut plans = vec![active.clone()];
    if let Some(saved) = files::read_game_mode_plan()? {
        if !saved.guid.eq_ignore_ascii_case(&active) {
            plans.push(saved.guid);
        }
    }
    Ok(plans)
}

/// Sets one plugged-in plan setting to 0 on every plan from
/// `plans_for_setting`, each with its own backup entry, so Undo puts each
/// plan back. The plan in use must be readable; a saved Game mode plan that
/// Windows no longer lists is skipped. `max` refuses values Windows doesn't
/// list. Ok(false) when it was already 0 everywhere.
fn set_ac_off(backup: &mut Backup, sub: &str, setting: &str, label: &str, max: u32, unreadable: &str) -> Result<bool, String> {
    let mut changed = false;
    for (i, scheme) in plans_for_setting()?.iter().enumerate() {
        let Some(now) = power::read_ac(scheme, sub, setting) else {
            if i == 0 {
                return Err(unreadable.into());
            }
            continue;
        };
        if now == 0 {
            continue;
        }
        if now > max {
            return Err(format!("Windows shows a {label} value it doesn't list ({now}), so nothing more was changed"));
        }
        if backup.record_power_setting(scheme, sub, setting, label, now) {
            files::save_backup(backup)?;
        }
        power::write_ac(scheme, sub, setting, 0)?;
        changed = true;
    }
    Ok(changed)
}

/// USB selective suspend off, plugged in, on the power plan in use (and the
/// one Game mode goes back to). Only that one plan setting changes; on
/// battery Windows still saves power.
fn fix_usb_suspend(backup: &mut Backup) -> FixResult {
    let unreadable = "Windows wouldn't say how USB selective suspend is set on this power plan";
    if !set_ac_off(backup, USB_SUBGROUP, USB_SELECTIVE_SUSPEND, "USB selective suspend", u32::MAX, unreadable)? {
        return unchanged("USB selective suspend was already off.");
    }
    Ok(None)
}

/// Wi-Fi Power Saving Mode to Maximum Performance, plugged in, on the power
/// plan in use (and the one Game mode goes back to). Only that one plan
/// setting changes: the battery value is left alone, so on battery Windows
/// still saves power. `write_ac` reads it back, and Undo puts the old mode
/// back.
fn fix_wifi_power(backup: &mut Backup) -> FixResult {
    let unreadable = "Windows wouldn't say how Wi-Fi power saving is set on this power plan";
    if !set_ac_off(backup, WIFI_SUBGROUP, WIFI_POWER_SAVING, "Wi-Fi power saving", WIFI_POWER_SAVING_MAX, unreadable)? {
        return unchanged("Wi-Fi was already set to Maximum Performance when plugged in.");
    }
    Ok(None)
}

/// PCIe Link State Power Management off, plugged in (AC) only, on the power
/// plan in use (and the one Game mode goes back to). Battery (DC) is never
/// touched. `write_ac` reads it back, and Undo puts the old mode back.
fn fix_pcie_aspm(backup: &mut Backup) -> FixResult {
    let unreadable = "Windows wouldn't say how PCIe power saving is set on this power plan";
    if !set_ac_off(backup, PCIE_SUBGROUP, PCIE_ASPM, "PCIe Link State Power Management", PCIE_ASPM_MAX, unreadable)? {
        return unchanged("PCIe Link State Power Management was already off when plugged in.");
    }
    Ok(None)
}

/// Turns NTFS TRIM on (`fsutil behavior set DisableDeleteNotify 0`). Needs
/// administrator. Saves the current `NtfsDisableDeleteNotify` registry value
/// first so Undo puts it back, then reads `fsutil` back to confirm.
fn fix_ssd_trim(backup: &mut Backup, admin: bool) -> FixResult {
    if !admin {
        return Err("Run TweakHawk as administrator to turn on SSD TRIM.".into());
    }
    match trim_on() {
        Some(true) => return unchanged("SSD TRIM was already on."),
        None => return Err("Windows wouldn't say whether SSD TRIM is on or off.".into()),
        Some(false) => {}
    }
    let old = reg::read(FILE_SYSTEM, "NtfsDisableDeleteNotify");
    if backup.record_registry(FILE_SYSTEM, "NtfsDisableDeleteNotify", old.as_ref()) {
        files::save_backup(backup)?;
    }
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let out = super::sys::output_within(
        std::process::Command::new(super::sys::system32().join("fsutil.exe"))
            .args(["behavior", "set", "DisableDeleteNotify", "0"])
            .creation_flags(CREATE_NO_WINDOW),
        std::time::Duration::from_secs(15),
    )
    .map_err(|e| format!("Couldn't start fsutil to turn on SSD TRIM: {e}"))?
    .ok_or("fsutil didn't answer when turning on SSD TRIM")?;
    if !out.status.success() {
        return Err("Windows refused to turn on SSD TRIM.".into());
    }
    if trim_on() != Some(true) {
        return Err("SSD TRIM still read as off after running fsutil.".into());
    }
    Ok(None)
}

/// "Turn off display after" on battery to 5 minutes, on the power plan in
/// use only. The exact old on-battery value is saved with that plan's GUID
/// before the change, so Undo puts that value back on that plan. The
/// plugged-in value and both sleep values are never touched. No admin
/// needed: Windows lets a standard account change its own plan's display
/// timeout (powercfg /setdcvalueindex, the same write).
/// https://learn.microsoft.com/en-us/windows-hardware/customize/power-settings/display-settings-display-idle-timeout
/// https://learn.microsoft.com/en-us/windows-hardware/design/device-experiences/powercfg-command-line-options
fn fix_screen_off_battery(backup: &mut Backup) -> FixResult {
    use frameforge_core::battery::{screen_off, ScreenOff, SCREEN_OFF_TARGET};
    let scheme = power::read()?.active_guid;
    let now = power::read_dc(&scheme, VIDEO_SUBGROUP, VIDEO_IDLE).ok_or("Windows wouldn't say when the screen turns off on battery on this power plan")?;
    // Read again right before the change: only never, or over 5 minutes.
    if screen_off(true, Some(now)) != ScreenOff::Offer {
        return unchanged("The screen already turns off within 5 minutes on battery.");
    }
    if backup.record_power_setting_dc(&scheme, VIDEO_SUBGROUP, VIDEO_IDLE, "Screen off on battery", now) {
        files::save_backup(backup)?;
    }
    power::write_dc(&scheme, VIDEO_SUBGROUP, VIDEO_IDLE, SCREEN_OFF_TARGET)?;
    Ok(None)
}

/// The opt-in trial: hardware-accelerated GPU scheduling on. It's one value
/// for the whole PC, so it needs administrator, and Windows only starts
/// using it after a restart. Only switched on here, never off: Undo puts
/// the old value back.
fn fix_hags(backup: &mut Backup, admin: bool) -> FixResult {
    match reg::read_u32(GRAPHICS, "HwSchMode") {
        Some(preview::HAGS_ON) => return unchanged("GPU scheduling was already on."),
        Some(preview::HAGS_OFF) => {}
        _ => return Err("your graphics card or its driver doesn't offer GPU scheduling, so nothing changed".into()),
    }
    if !admin {
        return Err("needs TweakHawk running as administrator".into());
    }
    reg::set_with_backup(backup, GRAPHICS, "HwSchMode", RegData::Dword(preview::HAGS_ON))?;
    Ok(Some(
        "GPU scheduling turns on after you restart your PC. Play the same game as before and compare, and Undo if it feels worse.".into(),
    ))
}

/// Optional: Fast Startup off, so Shut down fully restarts Windows. One
/// value for the whole PC (HiberbootEnabled 1 -> 0), so it needs
/// administrator and never asks for it. Hibernation itself is left alone.
/// Windows is read again first, with the same rule the scan uses, so a
/// switch that changed since the scan is never written blind. When a policy
/// requires Fast Startup, the local switch would change nothing, so it's
/// left alone and the policy is never touched.
fn fix_fast_startup(backup: &mut Backup, admin: bool) -> FixResult {
    let failed = [
        (SESSION_POWER, "HiberbootEnabled"),
        (SYSTEM_POLICY, "HiberbootEnabled"),
        (POWER_CONTROL, "HibernateEnabled"),
        (POWER_CONTROL, "HibernateEnabledDefault"),
    ]
    .iter()
    .find_map(|(path, name)| reg::read_error(path, name));
    let now = frameforge_core::state::fast_startup(
        reg::read_u32(SESSION_POWER, "HiberbootEnabled"),
        reg::read_u32(SYSTEM_POLICY, "HiberbootEnabled"),
        reg::read_u32(POWER_CONTROL, "HibernateEnabled"),
        reg::read_u32(POWER_CONTROL, "HibernateEnabledDefault"),
        power::hiber_file(),
        failed.as_deref(),
    );
    if frameforge_core::state::fast_startup_required(&now) {
        return Err("a policy on this PC requires Fast Startup, so TweakHawk left it alone".into());
    }
    if now.is_off() {
        return unchanged("Fast Startup was already off.");
    }
    if !now.is_on() {
        return Err("Windows wouldn't say whether Fast Startup is on, so nothing changed".into());
    }
    if !admin {
        return Err("needs TweakHawk running as administrator".into());
    }
    // Backed up first, then written and read back from Windows.
    set_targets(backup, "fast-startup")?;
    Ok(Some("Fast Startup is off. Your next Shut down fully restarts Windows and your drivers.".into()))
}

/// Optional and desktop-only: hibernation off (`powercfg /hibernate off`),
/// which makes Windows delete hiberfil.sys. Fast Startup needs that file,
/// so it goes off too; its own switch is left as it is, so Undo brings it
/// back with hibernation. Windows is read again first: the case type must
/// say desktop, hibernation must be on, and a policy that requires Fast
/// Startup is left alone. The backup is saved before powercfg runs, and
/// Windows is read back after, so a change that didn't take is never
/// reported as done.
fn fix_hibernate_off(backup: &mut Backup, admin: bool) -> FixResult {
    // Read again here, not taken from the scan: the case must say desktop
    // and no battery may show, the same rule the check used to offer it.
    let wmi = super::wmi_reads::connect(None).ok();
    let reading = frameforge_core::device::DeviceReading {
        chassis_types: wmi.as_ref().map(super::wmi_reads::chassis_types).unwrap_or_default(),
        has_battery: wmi.as_ref().map(super::wmi_reads::has_battery).unwrap_or(true),
        power: None,
    };
    if reading.has_battery || !frameforge_core::device::is_known_desktop(&reading) {
        return Err("Windows doesn't say this PC is a desktop, so hibernation was left on. Laptops use it to save your work when the battery runs low".into());
    }
    if reg::read_u32(SYSTEM_POLICY, "HiberbootEnabled") == Some(1) {
        return Err("a policy on this PC requires Fast Startup, which needs hibernation, so TweakHawk left it alone".into());
    }
    match hibernation_now() {
        Some(false) => return unchanged("Hibernation was already off."),
        None => return Err("Windows wouldn't say whether hibernation is on, so nothing changed".into()),
        Some(true) => {}
    }
    if !admin {
        return Err("needs TweakHawk running as administrator".into());
    }
    if backup.record_hibernate() {
        files::save_backup(backup)?;
    }
    power::set_hibernate(false)?;
    // Read back from Windows: its own switch and power capabilities.
    match hibernation_now() {
        Some(false) => Ok(Some(
            "Hibernation is off and Windows deleted hiberfil.sys. Fast Startup is off too, so Shut down fully restarts Windows. Undo turns hibernation back on.".into(),
        )),
        Some(true) => Err("Windows still shows hibernation on. Undo all can put it back as it was".into()),
        None => Err("Windows wouldn't say whether hibernation went off. Undo all can put it back as it was".into()),
    }
}

/// Optional and desktop-only: unticks Device Manager's "Allow the computer to
/// turn off this device to save power" on the USB hubs a mouse, keyboard or
/// receiver is on, and on no other device. See hub_power.rs.
fn fix_usb_hub_power(backup: &mut Backup, admin: bool) -> FixResult {
    match super::hub_power::fix(backup, admin)? {
        Some(note) => Ok(Some(note)),
        None => unchanged("Windows already keeps the hubs your mouse and keyboard use awake."),
    }
}

/// Undo for hibernation: on again, read back from Windows.
fn hibernation_on() -> Result<(), String> {
    power::set_hibernate(true)?;
    match hibernation_now() {
        Some(true) => Ok(()),
        Some(false) => Err("Windows still shows hibernation off".into()),
        None => Err("Windows wouldn't say whether hibernation is back on".into()),
    }
}

/// Optional: stops Delivery Optimization sharing updates with other PCs
/// (download mode 0, HTTP only). Windows Update keeps working and no service
/// is touched. Machine-wide, so it needs administrator and never asks for it.
/// Windows is read again first with the scan's rule; a policy that decides
/// this is left alone and never written.
fn fix_delivery_sharing(backup: &mut Backup, admin: bool) -> FixResult {
    // The same reads as the check: a set policy wins, so the other two only
    // count (and only their errors) when there's none.
    let policy = reg::read_u32(DO_POLICY, "DODownloadMode");
    let failed = reg::read_error(DO_POLICY, "DODownloadMode").or_else(|| {
        if policy.is_some() {
            return None;
        }
        [(DO_SETTINGS, "DownloadMode"), (DO_CONFIG, "DODownloadMode")]
            .iter()
            .find_map(|(path, name)| reg::read_error(path, name))
    });
    let now = frameforge_core::state::delivery_sharing(
        policy,
        reg::read_u32(DO_SETTINGS, "DownloadMode"),
        reg::read_u32(DO_CONFIG, "DODownloadMode"),
        failed.as_deref(),
    );
    if frameforge_core::state::delivery_policy_managed(&now) {
        return Err("a policy on this PC decides update sharing, so TweakHawk left it alone".into());
    }
    if now.is_off() {
        return unchanged("Update sharing was already off.");
    }
    // Settings' copy is in the Network Service account, which only an
    // administrator can read, so a blocked read without admin says so.
    if !admin {
        return Err("needs TweakHawk running as administrator".into());
    }
    if !now.is_on() {
        return Err("Windows wouldn't say whether update sharing is on, so nothing changed".into());
    }
    // Backed up first, then written and read back from Windows.
    set_targets(backup, "delivery-opt")?;
    Ok(Some("Update sharing is off after you restart your PC. Windows Update keeps working and downloads straight from Microsoft.".into()))
}

/// Optional: turns off only the Sticky, Filter and Toggle Keys shortcuts
/// (bit 0x4), each one that can pop up mid-game. Every other bit stays as
/// it was, and a feature you have running is left alone. Your own account,
/// so no administrator. Windows is read again first, then each saved value
/// is backed up, written, read back, and switched live with the same call
/// Settings uses, then asked again.
fn fix_access_hotkeys(backup: &mut Backup) -> FixResult {
    use frameforge_core::state;
    let live = apply_now::access_flags();
    let saved = [ACCESS_STICKY, ACCESS_FILTER, ACCESS_TOGGLE].map(|p| reg::read_text(p, "Flags"));
    let (flags, all_live) = state::access_flags(&live, &saved);
    let now = state::access_hotkeys(flags, all_live, None);
    if now.is_off() {
        return unchanged("The Accessibility shortcuts were already off.");
    }
    if !now.is_on() {
        return Err("Windows wouldn't say how its Accessibility shortcuts are set, so nothing changed".into());
    }
    let mut later = false;
    for t in preview::hotkey_targets(flags) {
        let Some(i) = preview::ACCESS_SHORTCUTS.iter().position(|(_, p)| *p == t.path) else { continue };
        let RegData::Str(text) = &t.new else { continue };
        let Ok(new) = text.parse::<u32>() else { continue };
        reg::set_with_backup(backup, t.path, t.name, t.new.clone())?;
        if live[i].is_none() {
            // Windows wouldn't answer live: the saved value applies at sign-in.
            later = true;
            continue;
        }
        apply_now::set_access_flags(i, new);
        if apply_now::access_flags()[i] != Some(new) {
            return Err(format!("{} is saved, but Windows still runs the old switch", t.setting));
        }
    }
    let mut note = String::from("The Sticky, Filter and Toggle Keys shortcuts are off. The features stay in Settings > Accessibility > Keyboard.");
    if later {
        note.push_str(" Part of it shows after you sign out and back in.");
    }
    Ok(Some(note))
}

/// Optional, Windows 11: sets your own "Turn off Windows Copilot" policy.
/// Policy keys take administrator. The PC's policy is never written; when
/// it decides, this leaves it alone. The new Copilot app ignores it.
fn fix_copilot(backup: &mut Backup, admin: bool) -> FixResult {
    use frameforge_core::state;
    if windows_build() < state::WIN11 {
        return Err("this setting is only on Windows 11".into());
    }
    let failed = [(COPILOT_POLICY_MACHINE, "TurnOffWindowsCopilot"), (COPILOT_POLICY_USER, "TurnOffWindowsCopilot")]
        .iter()
        .find_map(|(path, name)| reg::read_error(path, name));
    let now = state::copilot(
        reg::read_u32(COPILOT_POLICY_MACHINE, "TurnOffWindowsCopilot"),
        reg::read_u32(COPILOT_POLICY_USER, "TurnOffWindowsCopilot"),
        failed.as_deref(),
    );
    if now.source == state::COPILOT_FROM_POLICY {
        return Err("a policy on this PC decides Copilot, so TweakHawk left it alone".into());
    }
    if now.is_off() {
        return unchanged("The older Copilot sidebar was already off.");
    }
    if !now.is_on() {
        return Err("Windows wouldn't say how the Copilot policy is set, so nothing changed".into());
    }
    if !admin {
        return Err("needs TweakHawk running as administrator".into());
    }
    set_targets(backup, "copilot-off")?;
    Ok(Some("The older Copilot sidebar is off after you sign out and back in. The new Copilot app ignores this setting; you can remove it in Settings > Apps > Installed apps.".into()))
}

/// Optional: sets your own policy so Recall stops saving snapshots. Only
/// where Recall is switched on, the policy works (24H2 26100.3915+, not
/// Home) and no PC policy decides it. Windows also deletes the snapshots it
/// has; Undo puts the setting back but can't bring those back.
fn fix_recall(backup: &mut Backup, admin: bool) -> FixResult {
    use frameforge_core::state;
    let build = windows_build();
    if !state::recall_policy_supported(build, reg::read_u32(WINDOWS_VERSION, "UBR"), reg::read_text(WINDOWS_VERSION, "EditionID").as_deref()) {
        return Err("this needs Windows 11 24H2 (26100.3915 or later) on Pro, Enterprise or Education".into());
    }
    let feature = super::wmi_reads::connect(None).and_then(|c| super::wmi_reads::recall_feature(&c));
    let (feature, wmi_failed) = match feature {
        Ok(v) => (v, None),
        Err(e) => (None, Some(e)),
    };
    let failed = wmi_failed.or_else(|| {
        [
            (WINDOWS_AI_POLICY_MACHINE, "AllowRecallEnablement"),
            (WINDOWS_AI_POLICY_MACHINE, "DisableAIDataAnalysis"),
            (WINDOWS_AI_POLICY_USER, "DisableAIDataAnalysis"),
        ]
        .iter()
        .find_map(|(path, name)| reg::read_error(path, name))
    });
    let now = state::recall_snapshots(
        feature,
        reg::read_u32(WINDOWS_AI_POLICY_MACHINE, "AllowRecallEnablement"),
        reg::read_u32(WINDOWS_AI_POLICY_MACHINE, "DisableAIDataAnalysis"),
        reg::read_u32(WINDOWS_AI_POLICY_USER, "DisableAIDataAnalysis"),
        failed.as_deref(),
    );
    let Some(now) = now else {
        return unchanged("Recall isn't switched on in Windows here, so there was nothing to change.");
    };
    if now.source == state::RECALL_FROM_POLICY {
        return Err("a policy on this PC decides Recall, so TweakHawk left it alone".into());
    }
    if now.is_off() {
        return unchanged("Recall was already set not to save snapshots.");
    }
    if !now.is_on() {
        return Err("Windows wouldn't say how Recall is set, so nothing changed".into());
    }
    if !admin {
        return Err("needs TweakHawk running as administrator".into());
    }
    set_targets(backup, "recall-off")?;
    Ok(Some("Recall stops saving snapshots after you sign out and back in, and Windows deletes the ones it saved. Undo puts the setting back, not the deleted snapshots.".into()))
}

/// Optional: adds the noisy preinstalled Store apps installed here to the
/// PC's list of apps that may never run in the background. Only on Windows
/// 11 Pro, Enterprise or Education, only where no policy lets every app run,
/// and only when every entry already on the list is one Undo can put back.
/// Entries already there stay, in their order. Never removes an app.
fn fix_store_background(backup: &mut Backup, admin: bool) -> FixResult {
    use frameforge_core::{bloat, state};
    if windows_build() < state::WIN11 {
        return Err("this fix is only on Windows 11".into());
    }
    if !bloat::policy_edition(reg::read_text(WINDOWS_VERSION, "EditionID").as_deref()) {
        return Err("Windows Home doesn't follow this policy. Turn each app off in Settings > Apps > Installed apps > the app > Advanced options".into());
    }
    for name in [bloat::MODE_VALUE, bloat::DENY_VALUE] {
        if let Some(why) = reg::read_error(APP_PRIVACY, name) {
            return Err(format!("Windows wouldn't let TweakHawk read the background apps policy ({why}), so nothing changed"));
        }
    }
    let mode_raw = reg::read(APP_PRIVACY, bloat::MODE_VALUE);
    let mode = mode_raw.as_ref().and_then(|d| d.as_u32());
    if mode_raw.is_some() && mode.is_none() {
        return Err("the background apps policy holds an unexpected kind of value, so TweakHawk left it alone".into());
    }
    let installed = super::packages::installed().ok_or("Windows' Store app list couldn't be read, so nothing changed")?;
    let deny = reg::read(APP_PRIVACY, bloat::DENY_VALUE);
    let targets = bloat::store_targets(mode, deny.as_ref(), &installed)?;
    if targets.is_empty() {
        return unchanged("Noisy preinstalled apps were already kept from running in the background.");
    }
    if !admin {
        return Err("needs TweakHawk running as administrator".into());
    }
    let added: Vec<&str> = bloat::pending(&installed, &bloat::deny_entries(deny.as_ref()).unwrap_or_default()).into_iter().map(|(_, label)| label).collect();
    for t in targets {
        reg::set_with_backup(backup, t.path, t.name, t.new)?;
    }
    Ok(Some(format!(
        "{} can't run in the background now. Sign out and back in to see it. Windows Settings will say some settings are managed by your organization.",
        join_and(&added)
    )))
}

/// Optional: Edge startup boost off, and Edge and Chrome close fully when
/// you close them. Only writes a value that isn't set yet, for a browser
/// that's installed; a value a policy set either way is left alone.
fn fix_browser_background(backup: &mut Backup, admin: bool) -> FixResult {
    use frameforge_core::bloat;
    for (_, path, name, _) in bloat::BROWSER_PLACES {
        if let Some(why) = reg::read_error(path, name) {
            return Err(format!("Windows wouldn't let TweakHawk read the browser policies ({why}), so nothing changed"));
        }
        if reg::read(path, name).is_some_and(|d| d.as_u32().is_none()) {
            return Err(format!("{path}\\{name} holds an unexpected kind of value, so TweakHawk left it alone"));
        }
    }
    let reads = bloat::BrowserReads {
        edge: super::packages::has_app_path("msedge.exe"),
        chrome: super::packages::has_app_path("chrome.exe"),
        edge_startup_boost: reg::read_u32(EDGE_POLICY, bloat::STARTUP_BOOST),
        edge_background: reg::read_u32(EDGE_POLICY, bloat::BACKGROUND_MODE),
        chrome_background: reg::read_u32(CHROME_POLICY, bloat::BACKGROUND_MODE),
    };
    if bloat::browser_names(&reads).is_empty() {
        return Err("neither Edge nor Chrome was found, so nothing changed".into());
    }
    let targets = bloat::browser_targets(&reads);
    if targets.is_empty() {
        return unchanged("Your browsers' background policies were already set.");
    }
    if !admin {
        return Err("needs TweakHawk running as administrator".into());
    }
    // Only the browsers this changes: one a policy already set stays as it was.
    let names = bloat::browser_target_names(&reads);
    for t in targets {
        reg::set_with_backup(backup, t.path, t.name, t.new)?;
    }
    Ok(Some(format!(
        "{} {} fully the next time you close {}. It may say it's managed by your organization.",
        join_and(&names),
        bloat::closes(&names),
        bloat::it_or_them(&names)
    )))
}

/// Optional: turns off "Restart apps after signing in" (your own setting,
/// the switch in Settings > Accounts > Sign-in options).
fn fix_restart_apps(backup: &mut Backup) -> FixResult {
    use frameforge_core::state;
    let now = state::restart_apps(reg::read_u32(WINLOGON_USER, "RestartApps"), reg::read_error(WINLOGON_USER, "RestartApps").as_deref());
    if now.is_off() {
        return unchanged("Apps already don't come back after you sign in.");
    }
    if !now.is_on() {
        return Err("Windows wouldn't say how this is set, so nothing changed".into());
    }
    set_targets(backup, "restart-apps")?;
    Ok(None)
}

/// Turns off only the scheduled tasks the person picked. Each is matched by
/// its full name against what the check offers now (read again here), so a
/// task that's already off, Windows' own, protected or new since the scan is
/// left alone even if its name is sent. Each one is saved to the backup
/// first, then turned off, then read back. Nothing is deleted.
fn fix_sched_tasks(backup: &mut Backup, ids: &[String], admin: bool, report: &mut ApplyReport) -> FixResult {
    use frameforge_core::tasks;
    if ids.is_empty() {
        return Err("no tasks were picked".into());
    }
    if !admin {
        return Err("needs TweakHawk running as administrator".into());
    }
    let now = super::sched::read()?;
    let offer = tasks::task_offer(&now);
    let mut done = 0;
    for id in ids {
        let Some(task) = offer.iter().find(|t| tasks::task_id(t) == *id) else {
            report.problems.push(format!("{id}: not found, already off, or one TweakHawk leaves alone, so it was left alone."));
            continue;
        };
        let (path, name) = (task.path.as_str(), task.name.as_str());
        // Saved before the change, like every other fix.
        if backup.record_task(path, name) {
            if let Err(e) = files::save_backup(backup) {
                report.problems.push(format!("{id}: the backup couldn't be saved ({e}), so it was left on."));
                continue;
            }
        }
        // One task Windows refuses doesn't stop the others.
        match super::sched::turn_off(path, name) {
            Ok(()) => done += 1,
            Err(e) => report.problems.push(format!("{id}: {e}")),
        }
    }
    if done == 0 {
        return Err("none of the picked tasks could be turned off".into());
    }
    Ok(Some(format!(
        "Turned off {done} scheduled task{}. Undo turns {} back on, and so does Task Scheduler.",
        if done == 1 { "" } else { "s" },
        if done == 1 { "it" } else { "them" }
    )))
}

/// Turns off only the startup apps the person picked, the same way Task
/// Manager does. Each is matched by its id, the place it starts from plus its
/// name, against what the check offers now, so an app with the same name in
/// another place is never touched. Protected apps (security, audio, drivers)
/// are refused even if their id is sent.
fn fix_startup(backup: &mut Backup, ids: &[String], admin: bool, report: &mut ApplyReport) -> FixResult {
    if ids.is_empty() {
        return Err("no apps were picked".into());
    }
    let items = startup_items()?;
    let offer = rules::startup_offer(&items);
    let filetime = parse::filetime_from_unix(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs()),
    );
    let mut done = 0;
    for id in ids {
        let Some(item) = offer.iter().find(|i| rules::startup_id(&i.approved_key, &i.name) == *id) else {
            report.problems.push(format!(
                "{}: not found, already off, or protected, so it was left alone.",
                rules::startup_id_name(id)
            ));
            continue;
        };
        let name = &item.name;
        if item.machine && !admin {
            report.problems.push(format!(
                "{name}: installed for all users, so it needs TweakHawk running as administrator."
            ));
            continue;
        }
        // One app Windows refuses doesn't stop the others.
        match reg::set_with_backup(
            backup,
            &item.approved_key,
            &item.name,
            RegData::Binary(parse::startup_disabled_bytes(filetime)),
        ) {
            Ok(()) => done += 1,
            Err(e) => report.problems.push(format!("{name}: {e}")),
        }
    }
    if done == 0 {
        return Err("none of the picked apps could be turned off".into());
    }
    Ok(Some(format!(
        "Turned off {done} startup app{}. You can turn any back on in Task Manager > Startup.",
        if done == 1 { "" } else { "s" }
    )))
}

/// What a clean-up says when it deleted nothing, so it isn't counted as
/// applied or logged as "Deleted" in History. `None` when files went.
/// `why` says what usually keeps files in use there.
fn nothing_deleted(count: u64, left: usize, nothing_old: &str, why: &str) -> Option<FixResult> {
    use frameforge_core::cleanup::{clean_outcome, CleanOutcome};
    match clean_outcome(count, left) {
        CleanOutcome::Deleted => None,
        CleanOutcome::NothingOld => Some(unchanged(nothing_old)),
        CleanOutcome::NoneDeleted => Some(Err(format!(
            "{} old {} couldn't be deleted ({why}), so nothing was freed",
            parse::thousands(left as u64),
            if left == 1 { "file" } else { "files" }
        ))),
    }
}

/// Deleting can't be undone, so the folder is checked again right before.
fn fix_temp() -> FixResult {
    let root = safe_temp_root().ok_or("the temp folder didn't pass the safety check, so nothing was deleted")?;
    // Each file is deleted through an open file, after checking where it
    // really is (see temp_clean.rs).
    let (count, bytes) = temp_clean::clean(&root, temp::default_cutoff());
    // Count again: files that couldn't be deleted should be said, not
    // hidden. We can't tell why each one stayed, so don't claim a reason.
    let left = temp::old_files(&root, temp::default_cutoff()).len();
    if let Some(r) = nothing_deleted(
        count,
        left,
        "No temp files were older than a day, so there was nothing to delete.",
        "often because an open app is using them",
    ) {
        return r;
    }
    let mut note = format!(
        "Deleted {} old temp files and freed {} MB.",
        parse::thousands(count),
        parse::thousands(parse::mb(bytes))
    );
    if left > 0 {
        note.push_str(&format!(
            " {} {} couldn't be deleted (often because an open app is using {}), so {} stayed.",
            parse::thousands(left as u64),
            if left == 1 { "file" } else { "files" },
            if left == 1 { "it" } else { "them" },
            if left == 1 { "it" } else { "they" }
        ));
    }
    Ok(Some(note))
}

/// Windows' own Temp folder, files older than a week. Needs administrator.
/// The same checked deleter as your own temp folder: the folder is checked
/// again right before, and each file is deleted through an open file after
/// checking where it really is, so no link can send a delete elsewhere.
fn fix_windows_temp(admin: bool) -> FixResult {
    if !admin {
        return Err("needs TweakHawk running as administrator".into());
    }
    let root = windows_temp_root().ok_or("Windows' Temp folder didn't pass the safety check, so nothing was deleted")?;
    let cutoff = temp::cutoff_days(frameforge_core::cleanup::WINDOWS_TEMP_DAYS);
    let (count, bytes) = temp_clean::clean(&root, cutoff);
    let left = temp::old_files(&root, cutoff).len();
    if let Some(r) = nothing_deleted(
        count,
        left,
        "No files in Windows' Temp folder were older than a week, so there was nothing to delete.",
        "often because Windows or an installer is using them",
    ) {
        return r;
    }
    let mut note = format!(
        "Deleted {} old Windows temp files and freed {}.",
        parse::thousands(count),
        frameforge_core::cleanup::size_words(bytes)
    );
    if left > 0 {
        note.push_str(&format!(
            " {} {} couldn't be deleted (often because Windows or an installer is using {}), so {} stayed.",
            parse::thousands(left as u64),
            if left == 1 { "file" } else { "files" },
            if left == 1 { "it" } else { "them" },
            if left == 1 { "it" } else { "they" }
        ));
    }
    Ok(Some(note))
}

/// The launchers' web caches, files older than a day. Each launcher is
/// checked again right before: one that's open now is skipped. Then the
/// same checked deleter as temp files, folder by folder.
fn fix_launcher_cache() -> FixResult {
    let running = processes::running();
    let cutoff = temp::default_cutoff();
    let (mut count, mut bytes, mut left) = (0u64, 0u64, 0usize);
    let (mut cleared, mut skipped): (Vec<&str>, Vec<&str>) = (Vec::new(), Vec::new());
    for spot in &frameforge_core::cleanup::LAUNCHER_CACHES {
        let roots = launcher_cache_roots(spot);
        if roots.is_empty() {
            continue;
        }
        if frameforge_core::cleanup::launcher_open(spot, &running) {
            skipped.push(spot.name);
            continue;
        }
        for root in &roots {
            let (c, b) = temp_clean::clean(root, cutoff);
            count += c;
            bytes += b;
            left += temp::old_files(root, cutoff).len();
        }
        cleared.push(spot.name);
    }
    if cleared.is_empty() {
        return Err(if skipped.is_empty() {
            "no launcher cache folder passed the safety check, so nothing was deleted".into()
        } else {
            format!("{} is open, so its cache was left alone. Close it and try again", skipped.join(" and "))
        });
    }
    if let Some(r) = nothing_deleted(
        count,
        left,
        "No launcher cache files were older than a day, so there was nothing to delete.",
        "often because a launcher is using them",
    ) {
        return r;
    }
    let mut note = format!(
        "Deleted {} old launcher cache files and freed {}.",
        parse::thousands(count),
        frameforge_core::cleanup::size_words(bytes)
    );
    if !skipped.is_empty() {
        note.push_str(&format!(" {} was open, so its cache was skipped.", skipped.join(" and ")));
    }
    if left > 0 {
        note.push_str(&format!(
            " {} {} couldn't be deleted, so {} stayed.",
            parse::thousands(left as u64),
            if left == 1 { "file" } else { "files" },
            if left == 1 { "it" } else { "they" }
        ));
    }
    Ok(Some(note))
}

/// GPU shader caches, files older than a day. Like temp files: each folder
/// is checked again right before, and each file is deleted through an open
/// file after checking where it really is. Games rebuild these.
/// `confirmed` is the size the person ticked a second box to say yes to:
/// without it, or when the old files add up to more now, nothing is deleted.
fn fix_shader_cache(confirmed: Option<u64>) -> FixResult {
    let roots = shader_cache_roots();
    if roots.is_empty() {
        return Err("no shader cache folder passed the safety check, so nothing was deleted".into());
    }
    let cutoff = temp::default_cutoff();
    // Measured again with the same rule the delete uses (old files only).
    let now: u64 = roots.iter().flat_map(|r| temp::old_files(r, cutoff)).map(|(_, size)| size).sum();
    match confirmed {
        None => return Err("deleting the shader caches needs your OK on their size, so nothing was deleted".into()),
        Some(c) if now > c => {
            return Err(format!(
                "the old shader cache files add up to more now ({}) than when you said yes ({}), so nothing was deleted. Scan again to see the new size",
                frameforge_core::cleanup::size_words(now),
                frameforge_core::cleanup::size_words(c)
            ))
        }
        Some(_) => {}
    }
    let (mut count, mut bytes, mut left) = (0u64, 0u64, 0usize);
    for root in &roots {
        let (c, b) = temp_clean::clean(root, cutoff);
        count += c;
        bytes += b;
        left += temp::old_files(root, cutoff).len();
    }
    if let Some(r) = nothing_deleted(
        count,
        left,
        "No shader cache files were older than a day, so there was nothing to delete.",
        "often because a game or launcher is open",
    ) {
        return r;
    }
    let mut note = format!(
        "Deleted {} old shader cache files and freed {} MB. The first minutes of each game may stutter while it rebuilds them.",
        parse::thousands(count),
        parse::thousands(parse::mb(bytes))
    );
    if left > 0 {
        note.push_str(&format!(
            " {} {} couldn't be deleted (often because a game or launcher is open), so {} stayed.",
            parse::thousands(left as u64),
            if left == 1 { "file" } else { "files" },
            if left == 1 { "it" } else { "they" }
        ));
    }
    Ok(Some(note))
}

/// Your own crash dumps, files older than a day, the same way as temp
/// files: the folder is checked again right before, and each file is deleted
/// through an open file after checking where it really is.
fn fix_crash_dumps() -> FixResult {
    let root = crash_dumps_root().ok_or("the crash dumps folder didn't pass the safety check, so nothing was deleted")?;
    let cutoff = temp::default_cutoff();
    let (count, bytes) = temp_clean::clean(&root, cutoff);
    let left = temp::old_files(&root, cutoff).len();
    if let Some(r) = nothing_deleted(
        count,
        left,
        "No crash dumps were older than a day, so there was nothing to delete.",
        "often because an app is still writing them",
    ) {
        return r;
    }
    let mut note = format!(
        "Deleted {} old crash {} and freed {}.",
        parse::thousands(count),
        if count == 1 { "dump" } else { "dumps" },
        frameforge_core::cleanup::size_words(bytes)
    );
    if left > 0 {
        note.push_str(&format!(
            " {} {} couldn't be deleted, so {} stayed.",
            parse::thousands(left as u64),
            if left == 1 { "file" } else { "files" },
            if left == 1 { "it" } else { "they" }
        ));
    }
    Ok(Some(note))
}

/// Puts back everything: the script-style backup.json, then GPU settings and
/// the refresh rate from gpu-backup.json.
/// Undoes the fixes and the GPU preset. One part failing never stops the
/// other: each error goes into `left`, so the person sees what stayed.
pub fn undo_all() -> Result<UndoReport, String> {
    use frameforge_core::backup::{UndoPart, UNDO_ALL_ORDER};
    let mut report = UndoReport {
        nothing_to_undo: true,
        ..UndoReport::default()
    };
    for part in UNDO_ALL_ORDER {
        let (name, result) = match part {
            UndoPart::GameMode => {
                // Game mode's power plan (gamemode.json) and the background
                // apps it calmed (calm.json). An empty calm file still means
                // Game mode is on, so removing it is a change.
                if !game_mode_is_on() {
                    continue;
                }
                let result = game_mode(false, false, false, None).map(|r| UndoReport {
                    restored: r.restored,
                    notes: [r.note, "Game mode is off now.".to_string()].into_iter().filter(|n| !n.is_empty()).collect(),
                    ..UndoReport::default()
                });
                ("Game mode", result)
            }
            UndoPart::Fixes => ("Fixes", undo_backup_file()),
            UndoPart::GpuPreset => ("GPU preset", presets::undo()),
        };
        match result {
            Ok(r) => {
                report.restored += r.restored;
                report.left.extend(r.left);
                // Each part's notes (what it left as it is on purpose, say) go on too.
                report.notes.extend(r.notes);
                report.nothing_to_undo = report.nothing_to_undo && r.nothing_to_undo;
            }
            Err(e) => {
                report.left.push(format!("{name}: {e}"));
                report.nothing_to_undo = false;
            }
        }
    }
    Ok(report)
}

/// Settings > Display > Graphics > (game) > "High performance": Windows runs
/// that game on the graphics card instead of the built-in graphics. The game
/// has to be running, so Windows can say where it's installed. It takes
/// effect the next time the game starts. Backed up like any fix, so Undo
/// puts Windows' own choice back.
pub fn use_graphics_card(exe: &str) -> Result<GpuChoice, String> {
    let exe = frameforge_core::profiles::normalize_exe(exe).ok_or("that isn't a program name like game.exe")?;
    let path = processes::full_path(&exe).ok_or_else(|| format!("{exe} isn't running, or Windows won't say where it's installed"))?;
    let windows_dir = super::sys::windows_folder().to_string_lossy().trim_end_matches('\\').to_lowercase();
    if path.to_lowercase().starts_with(&format!("{windows_dir}\\")) {
        return Err(format!("{exe} is part of Windows, so TweakHawk leaves it alone"));
    }
    let now = reg::read_text(DIRECTX_USER, &path);
    if parse::directx_setting(now.as_deref(), "GpuPreference") == Some("2") {
        return Ok(GpuChoice { path, changed: false });
    }
    let _lock = files::lock_backup()?;
    let mut backup = files::load_backup()?;
    let new = parse::with_directx_setting(now.as_deref(), "GpuPreference", "2");
    reg::set_with_backup(&mut backup, DIRECTX_USER, &path, RegData::Str(new))?;
    Ok(GpuChoice { path, changed: true })
}

/// The programs TweakHawk set to the graphics card, by full path. Only reads.
pub fn gpu_choices() -> Result<Vec<String>, String> {
    Ok(frameforge_core::backup::gpu_choice_paths(&files::load_backup()?))
}

/// A DirectX settings text goes back entry by entry (and a compatibility
/// line flag by flag): only what TweakHawk
/// set, read against the value as it is now, so a setting changed since
/// (Auto HDR, say) isn't undone with it.
fn with_directx_merged(step: UndoStep) -> UndoStep {
    let target = match &step {
        UndoStep::SetRegistry { path, name, .. } | UndoStep::DeleteRegistry { path, name, .. } if path.eq_ignore_ascii_case(DIRECTX_USER) => {
            Some((path.clone(), name.clone()))
        }
        _ => None,
    };
    if let Some((path, name)) = target {
        let now = reg::read_text(&path, &name);
        return frameforge_core::backup::merge_directx(step, now.as_deref());
    }
    // Compatibility lines go back flag by flag the same way.
    let layers = match &step {
        UndoStep::SetRegistry { path, name, .. } | UndoStep::DeleteRegistry { path, name, .. } if path.eq_ignore_ascii_case(APPCOMPAT_LAYERS) => {
            Some((path.clone(), name.clone()))
        }
        _ => None,
    };
    let Some((path, name)) = layers else { return step };
    let now = reg::read_text(&path, &name);
    frameforge_core::backup::merge_layers(step, now.as_deref())
}

/// Puts one program's graphics choice back to how it was before TweakHawk,
/// and drops it from the backup. Only for a program TweakHawk set.
pub fn remove_gpu_choice(exe_path: &str) -> Result<(), String> {
    let _lock = files::lock_backup()?;
    let mut backup = files::load_backup()?;
    let Some(name) = frameforge_core::backup::gpu_choice_paths(&backup).into_iter().find(|p| p.eq_ignore_ascii_case(exe_path)) else {
        return Err("TweakHawk didn't set that program, so it was left alone".into());
    };
    let id = frameforge_core::backup::registry_id(DIRECTX_USER, &name);
    match backup.undo_step_for(DIRECTX_USER, &name).map(with_directx_merged) {
        Some(UndoStep::SetRegistry { path, name, data, .. }) => reg::restore(&path, &name, &data)?,
        Some(UndoStep::DeleteRegistry { path, name, .. }) => reg::delete(&path, &name)?,
        Some(UndoStep::Broken { reason, .. }) => return Err(reason),
        _ => return Err("its saved value can't be read, so it was left alone".into()),
    }
    backup.remove(&id);
    if backup.entries.is_empty() {
        files::retire_backup()
    } else {
        files::save_backup(&mut backup)
    }
}

/// The Compatibility tab for one game: "Disable fullscreen optimizations"
/// and the high DPI override "Application". Like the graphics card choice,
/// the game has to be running so Windows can say where it's installed. Only
/// TweakHawk's two flags are ever added; every word already on the line
/// stays. Backed up first, read back after, and Put back removes only what
/// TweakHawk added.
pub fn set_compat_flags(exe: &str, fullscreen_off: bool, dpi: bool) -> Result<CompatChoice, String> {
    let want: Vec<&str> = [(fullscreen_off, parse::LAYER_FULLSCREEN_OFF), (dpi, parse::LAYER_DPI_APP)]
        .into_iter()
        .filter_map(|(on, f)| on.then_some(f))
        .collect();
    if want.is_empty() {
        return Err("no compatibility switch is on for that game".into());
    }
    let exe = frameforge_core::profiles::normalize_exe(exe).ok_or("that isn't a program name like game.exe")?;
    let path = processes::full_path(&exe).ok_or_else(|| format!("{exe} isn't running, or Windows won't say where it's installed"))?;
    let windows_dir = super::sys::windows_folder().to_string_lossy().trim_end_matches('\\').to_lowercase();
    if path.to_lowercase().starts_with(&format!("{windows_dir}\\")) {
        return Err(format!("{exe} is part of Windows, so TweakHawk leaves it alone"));
    }
    let _lock = files::lock_backup()?;
    let now = match reg::read(APPCOMPAT_LAYERS, &path) {
        None => None,
        Some(RegData::Str(s)) => Some(s),
        Some(_) => return Err(format!("{exe}'s compatibility settings aren't plain text, so TweakHawk leaves them alone")),
    };
    let (line, added) = parse::with_layer_flags(now.as_deref(), &want);
    if added.is_empty() {
        return Ok(CompatChoice { path, flags: vec![] });
    }
    let mut backup = files::load_backup()?;
    reg::set_with_backup(&mut backup, APPCOMPAT_LAYERS, &path, RegData::Str(line))?;
    // Read back: every flag we added has to be on the line Windows kept.
    let kept = reg::read_text(APPCOMPAT_LAYERS, &path).unwrap_or_default();
    let words = parse::layer_words(Some(&kept));
    if !added.iter().all(|a| words.iter().any(|w| w.eq_ignore_ascii_case(a))) {
        return Err(format!("Windows didn't keep {exe}'s compatibility settings, so nothing changed"));
    }
    Ok(CompatChoice { path, flags: added })
}

/// The games TweakHawk added compatibility flags to, with the flags that
/// are on them now. Only reads.
pub fn compat_choices() -> Result<Vec<CompatChoice>, String> {
    let backup = files::load_backup()?;
    Ok(frameforge_core::backup::compat_choice_paths(&backup)
        .into_iter()
        .map(|path| {
            let now = reg::read_text(APPCOMPAT_LAYERS, &path);
            let flags = frameforge_core::backup::compat_flags_added(&backup, &path, now.as_deref());
            CompatChoice { path, flags }
        })
        .collect())
}

/// Takes TweakHawk's flags off one game's compatibility line, leaves every
/// other word, and drops it from the backup. Only for a game TweakHawk set.
pub fn remove_compat_choice(exe_path: &str) -> Result<(), String> {
    let _lock = files::lock_backup()?;
    let mut backup = files::load_backup()?;
    let Some(name) = frameforge_core::backup::compat_choice_paths(&backup).into_iter().find(|p| p.eq_ignore_ascii_case(exe_path)) else {
        return Err("TweakHawk didn't set that game, so it was left alone".into());
    };
    let id = frameforge_core::backup::registry_id(APPCOMPAT_LAYERS, &name);
    match backup.undo_step_for(APPCOMPAT_LAYERS, &name).map(with_directx_merged) {
        Some(UndoStep::SetRegistry { path, name, data, .. }) => reg::restore(&path, &name, &data)?,
        Some(UndoStep::DeleteRegistry { path, name, .. }) => {
            if reg::read(&path, &name).is_some() {
                reg::delete(&path, &name)?;
            }
        }
        Some(UndoStep::Broken { reason, .. }) => return Err(reason),
        _ => return Err("its saved value can't be read, so it was left alone".into()),
    }
    backup.remove(&id);
    if backup.entries.is_empty() {
        files::retire_backup()
    } else {
        files::save_backup(&mut backup)
    }
}

/// Puts back everything in backup.json.
fn undo_backup_file() -> Result<UndoReport, String> {
    undo_backup_entries(None)
}

/// Keep or Revert: undoes only these fixes (by id, like "hags"), the way
/// Undo all would, and leaves every other fix in place. Then the GPU preset
/// too, when `preset` is set. Each part's errors go into `left`.
pub fn revert_fixes(fixes: &[String], preset: bool) -> Result<UndoReport, String> {
    let mut report = UndoReport {
        nothing_to_undo: true,
        ..UndoReport::default()
    };
    let mut parts: Vec<(&str, Result<UndoReport, String>)> = Vec::new();
    if !fixes.is_empty() {
        parts.push(("Fixes", undo_backup_entries(Some(fixes))));
    }
    if preset {
        parts.push(("GPU preset", presets::undo_preset()));
    }
    for (part, result) in parts {
        match result {
            Ok(r) => {
                report.restored += r.restored;
                report.left.extend(r.left);
                report.notes.extend(r.notes);
                report.nothing_to_undo = report.nothing_to_undo && r.nothing_to_undo;
            }
            Err(e) => {
                report.left.push(format!("{part}: {e}"));
                report.nothing_to_undo = false;
            }
        }
    }
    Ok(report)
}

/// Puts back what backup.json holds: everything, or only the entries of
/// the fixes in `only`. Entries left out stay in the file for a later Undo.
fn undo_backup_entries(only: Option<&[String]>) -> Result<UndoReport, String> {
    // Held until the file is saved or retired, so a fix can't run in between.
    let _lock = files::lock_backup()?;
    if !files::backup_path()?.exists() {
        return Ok(UndoReport {
            nothing_to_undo: true,
            ..UndoReport::default()
        });
    }
    let mut backup = files::load_backup()?;
    let admin = is_admin();
    let mut report = UndoReport::default();
    let mut keep: Vec<String> = Vec::new();
    let mut restored_ids: Vec<String> = Vec::new();
    // Plans TweakHawk added itself (like its Ultimate Performance copy). A
    // USB or Wi-Fi setting changed on one of them has nothing to put back
    // once Undo removes the plan, so that needs no note.
    let own_plans: Vec<String> = backup
        .undo_steps()
        .iter()
        .filter_map(|s| match s {
            UndoStep::DeletePlanCopy { guid, .. } => Some(guid.to_lowercase()),
            _ => None,
        })
        .collect();
    let chosen = only.map(|fixes| frameforge_core::runs::entries_to_revert(&backup, fixes));
    if let Some(ids) = &chosen {
        if ids.is_empty() {
            return Ok(UndoReport {
                nothing_to_undo: true,
                ..UndoReport::default()
            });
        }
        // What isn't reverted stays in the backup, as it is.
        keep.extend(backup.entries.iter().filter(|e| !ids.contains(&e.id)).map(|e| e.id.clone()));
    }

    for step in backup.undo_steps() {
        let step = with_directx_merged(step);
        if chosen.as_ref().is_some_and(|ids| !ids.iter().any(|i| i == step.id())) {
            continue;
        }
        let result = match &step {
            UndoStep::PowerPlan { guid, label, .. } => {
                let plan = PowerPlan { guid: guid.clone(), name: label.clone() };
                match undo_power_plan(&plan) {
                    Ok(None) => Ok(()),
                    // The saved plan is gone: dealt with as well as it can
                    // be, so the step is dropped, with a note.
                    Ok(Some(note)) => {
                        report.notes.push(note);
                        continue;
                    }
                    Err(e) => Err(e),
                }
            }
            UndoStep::SetRegistry { path, name, data, .. } if !parse::undo_may_write_value(path, name, Some(data)) => {
                report.left.push(format!("{}: not a setting TweakHawk changes, so Undo skipped it", describe(&step)));
                continue;
            }
            UndoStep::DeleteRegistry { path, name, .. } if !parse::undo_may_write_value(path, name, None) => {
                // Not a key TweakHawk changes, so someone else put it in the
                // file. Skip it and drop it from the backup.
                report.left.push(format!("{}: not a setting TweakHawk changes, so Undo skipped it", describe(&step)));
                continue;
            }
            UndoStep::SetRegistry { path, name, data, .. } => needs_admin_check(path, admin).and_then(|_| reg::restore(path, name, data)),
            UndoStep::DeleteRegistry { path, name, .. } => needs_admin_check(path, admin).and_then(|_| reg::delete(path, name)),
            UndoStep::PowerSetting { scheme, subgroup, setting, value, label, on_battery, .. } => {
                // A plan that's gone (deleted, or a reset) can't be put back,
                // and trying on every Undo would never finish the backup.
                let gone = power::read().is_ok_and(|now| !now.plans.iter().any(|p| p.guid.eq_ignore_ascii_case(scheme)));
                if gone {
                    if !own_plans.contains(&scheme.to_lowercase()) {
                        report.notes.push(format!("{label}: that power plan isn't on this PC any more, so there was nothing to put back."));
                    }
                    continue;
                }
                if *on_battery {
                    power::write_dc(scheme, subgroup, setting, *value)
                } else {
                    power::write_ac(scheme, subgroup, setting, *value)
                }
            }
            UndoStep::EnableTask { .. } if !admin => Err(parse::NEEDS_ADMIN.into()),
            UndoStep::EnableTask { path, name, .. } => match super::sched::turn_on(path, name) {
                Ok(true) => Ok(()),
                // Its app was removed since: nothing to put back.
                Ok(false) => {
                    report.notes.push(format!("{path}{name}: that scheduled task isn't on this PC any more, so there was nothing to turn back on."));
                    continue;
                }
                Err(e) => Err(e),
            },
            UndoStep::Hibernate { .. } if !admin => Err(parse::NEEDS_ADMIN.into()),
            UndoStep::Hibernate { .. } => hibernation_on(),
            UndoStep::UsbHubPower { .. } if !admin => Err(parse::NEEDS_ADMIN.into()),
            UndoStep::UsbHubPower { instance, .. } => super::hub_power::turn_on(instance),
            UndoStep::DeletePlanCopy { guid, back_to, back_label, .. } => match undo_plan_copy(guid, back_to, back_label) {
                Ok(None) => Ok(()),
                Ok(Some(note)) => {
                    report.notes.push(note);
                    continue;
                }
                Err(e) => Err(e),
            },
            UndoStep::Broken { reason, .. } => Err(reason.clone()),
        };
        match result {
            Ok(()) => {
                report.restored += 1;
                restored_ids.push(step.id().to_string());
            }
            Err(e) => {
                report.left.push(format!("{}: {e}", describe(&step)));
                keep.push(step.id().to_string());
            }
        }
    }

    if report.restored > 0 {
        if let Err(e) = sync_live_settings() {
            // The registry is back, but Windows still runs the old way. Keep
            // that step, so the next Undo tries again instead of saying done.
            report.left.push(format!("Window animations: {e}"));
            let id = frameforge_core::backup::registry_id(WINDOW_METRICS, "MinAnimate");
            if backup.undo_steps().iter().any(|s| s.id() == id) && !keep.contains(&id) {
                keep.push(id);
                report.restored = report.restored.saturating_sub(1);
            }
        }
    }

    // The pointer speed-up changes now too, not only after a sign-out.
    if report.restored > 0 {
        if let Err(e) = sync_mouse() {
            report.notes.push(format!("Enhance pointer precision: {e}. It's back after you sign out."));
        }
    }

    // The Accessibility shortcuts change now too, for each one put back.
    if let Err(e) = sync_access_shortcuts(&restored_ids) {
        report.notes.push(format!("Accessibility shortcuts: {e}. They're back after you sign out."));
    }

    // Left only for want of administrator: say how to finish.
    if let Some(note) = parse::undo_admin_note(&report.left, admin) {
        report.notes.push(note.to_string());
    }

    if keep.is_empty() {
        files::retire_backup()?;
    } else {
        // Keep only what still needs restoring, so the next Undo tries again.
        backup.keep_only(&keep);
        files::save_backup(&mut backup)?;
    }
    Ok(report)
}

/// Puts the saved power plan back. If Game mode is on, it goes back to that
/// plan too, so turning it off doesn't bring the fix back.
///
/// The plan may have been deleted since (an OEM or custom plan, or a reset).
/// Switching to it would then fail on every Undo and the backup could never
/// be finished, so, like turning Game mode off, it goes to Balanced instead,
/// or is left as it is when Balanced is gone too. Ok(Some) is the note to
/// show then. If Windows can't list the plans, the saved one is tried as
/// before.
fn undo_power_plan(plan: &PowerPlan) -> Result<Option<String>, String> {
    let plans = power::read().map(|now| now.plans).ok();
    let gone = plans.as_ref().is_some_and(|list| !list.iter().any(|p| p.guid.eq_ignore_ascii_case(&plan.guid)));
    if !gone {
        power::set_active(plan)?;
        if files::game_mode_saved() {
            files::replace_game_mode_plan(plan)?;
        }
        return Ok(None);
    }
    let balanced = plans.unwrap_or_default().into_iter().find(|p| p.guid.eq_ignore_ascii_case(BALANCED));
    let Some(balanced) = balanced else {
        return Ok(Some(format!(
            "Your {} power plan isn't on this PC any more, and neither is Balanced, so the power plan was left as it is. Pick one in Windows' power settings.",
            plan.name
        )));
    };
    power::set_active(&balanced)?;
    if files::game_mode_saved() {
        files::replace_game_mode_plan(&balanced)?;
    }
    Ok(Some(format!(
        "Your {} power plan isn't on this PC any more, so it's back to {} instead.",
        plan.name, balanced.name
    )))
}

/// Windows' own Balanced plan, the same id on every PC.
const BALANCED: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";

/// After Undo, makes what's running match the restored registry, so window
/// animations and transparency come back now, not only after a sign-out.
/// An error means Windows answered and still shows the wrong state.
fn sync_live_settings() -> Result<(), String> {
    apply_now::tell_windows("ImmersiveColorSet");
    // No MinAnimate value means Windows' default, which is on.
    let on = reg::read_text(WINDOW_METRICS, "MinAnimate").is_none_or(|v| v.trim() != "0");
    match apply_now::animations_on() {
        // Windows won't say (no desktop to ask): the registry is back, and
        // it applies at the next sign-in.
        None => return Ok(()),
        Some(now) if now == on => return Ok(()),
        Some(_) => {}
    }
    apply_now::set_animations(on);
    match apply_now::animations_on() {
        Some(now) if now != on => Err(format!(
            "the setting is back, but Windows still has them {}",
            if on { "off" } else { "on" }
        )),
        _ => Ok(()),
    }
}

/// After Undo, makes each Accessibility shortcut Windows runs match the
/// value just put back, for the ones in `restored` only. Only the shortcut
/// bit changes live: a feature you switched on or off since stays as it is.
/// A missing value is Windows' default, shortcut on. An error means Windows
/// answered and still runs the other way.
fn sync_access_shortcuts(restored: &[String]) -> Result<(), String> {
    use frameforge_core::parse::{parse_flags, ACCESS_HOTKEY};
    let live = apply_now::access_flags();
    let mut wrong: Vec<&str> = Vec::new();
    for (i, (path, name)) in preview::hotkey_places().iter().enumerate() {
        let id = frameforge_core::backup::registry_id(path, name);
        if !restored.iter().any(|r| r.eq_ignore_ascii_case(&id)) {
            continue;
        }
        // Windows won't say: the saved value applies at the next sign-in.
        let Some(now) = live[i] else { continue };
        let want_shortcut = match reg::read_text(path, name) {
            None => true,
            Some(text) => match parse_flags(Some(&text)) {
                Some(f) => f & ACCESS_HOTKEY != 0,
                None => continue,
            },
        };
        let want = if want_shortcut { now | ACCESS_HOTKEY } else { now & !ACCESS_HOTKEY };
        if want == now {
            continue;
        }
        apply_now::set_access_flags(i, want);
        if apply_now::access_flags()[i] != Some(want) {
            wrong.push(preview::ACCESS_SHORTCUTS[i].0);
        }
    }
    if wrong.is_empty() {
        Ok(())
    } else {
        Err(format!("the setting is back, but Windows still runs the old switch for {}", wrong.join(", ")))
    }
}

/// Machine-wide values and your own policies (Copilot, Recall) can only be
/// put back as administrator, so Undo says so instead of "access denied".
fn needs_admin_check(path: &str, admin: bool) -> Result<(), String> {
    if !admin && parse::undo_needs_admin(path) {
        return Err(parse::NEEDS_ADMIN.into());
    }
    Ok(())
}

fn describe(step: &UndoStep) -> String {
    match step {
        UndoStep::PowerPlan { label, .. } => format!("Power plan ({label})"),
        UndoStep::SetRegistry { path, name, .. } | UndoStep::DeleteRegistry { path, name, .. } => format!("{path}\\{name}"),
        UndoStep::PowerSetting { label, .. } => label.clone(),
        UndoStep::EnableTask { path, name, .. } => format!("Scheduled task {path}{name}"),
        UndoStep::Hibernate { .. } => "Hibernation".into(),
        UndoStep::UsbHubPower { label, .. } => format!("USB hub power saving ({label})"),
        UndoStep::DeletePlanCopy { .. } => "Ultimate Performance plan".into(),
        UndoStep::Broken { id, .. } => id.clone(),
    }
}

/// TweakHawk's own Game mode (not the Windows setting of the same name):
/// on = switch to the fastest power plan (`power_plan`) and run background
/// apps in efficiency mode (`calm_apps`, see calm.rs); off = put both back.
/// `game` is a game profile's program, never calmed.
pub fn game_mode(on: bool, power_plan: bool, calm_apps: bool, game: Option<&str>) -> Result<GameModeReport, String> {
    if !on {
        // Wallpaper Engine first, only if Game mode stopped it (see bgapps.rs).
        let wallpaper = super::bgapps::wallpaper_play();
        // Background apps first: they never depend on the plan.
        let (restored, calm_err) = match calm::stop() {
            Ok(n) => (n, None),
            Err(e) => (0, Some(e)),
        };
        // Switch first, then forget the plan, so a failed switch can be retried.
        let plan = files::read_game_mode_plan().and_then(|saved| match saved {
            Some(plan) => {
                // The saved plan may have been deleted since Game mode turned
                // on. Switching to it would then fail every time and Game mode
                // could never turn off, so go to Balanced instead. If Windows
                // can't list the plans, just try the saved one as before.
                let plans = power::read().map(|now| now.plans).ok();
                let gone = plans.as_ref().is_some_and(|list| !list.iter().any(|p| p.guid.eq_ignore_ascii_case(&plan.guid)));
                if !gone {
                    power::set_active(&plan)?;
                    files::clear_game_mode_plan()?;
                    return Ok(format!("Back to {}.", plan.name));
                }
                let balanced = plans.unwrap_or_default().into_iter().find(|p| p.guid.eq_ignore_ascii_case(BALANCED));
                let Some(balanced) = balanced else {
                    // Nothing safe to switch to: leave the plan as it is.
                    files::clear_game_mode_plan()?;
                    return Ok(format!(
                        "Your {} power plan isn't on this PC any more, and neither is Balanced, so the power plan was left as it is. Pick one in Windows' power settings.",
                        plan.name
                    ));
                };
                power::set_active(&balanced)?;
                files::clear_game_mode_plan()?;
                Ok(format!(
                    "Your {} power plan isn't on this PC any more, so it's back to {} instead.",
                    plan.name, balanced.name
                ))
            }
            None => Ok(String::new()),
        });
        // Both problems are shown, so neither hides the other.
        return match (plan, calm_err) {
            (Ok(note), None) => Ok(GameModeReport {
                on: false,
                note: frameforge_core::calm::join_notes(&frameforge_core::calm::join_notes(&note, &frameforge_core::calm::note_off(restored)), &wallpaper),
                calmed: 0,
                restored: restored as u32,
            }),
            (Ok(_), Some(e)) => Err(format!("Game mode is off, but it {e}")),
            (Err(p), None) => Err(p),
            (Err(p), Some(e)) => Err(format!("{p} Also, it {e}")),
        };
    }

    let mut notes: Vec<String> = Vec::new();
    let mut calmed = 0;
    if power_plan {
        notes.push(plan_on()?);
    }
    if calm_apps {
        match calm::start(game) {
            Ok(c) => {
                calmed = c.count as u32;
                notes.push(frameforge_core::calm::note(c.count, c.freed));
            }
            // The plan already switched: say so instead of failing it all.
            Err(e) => notes.push(format!("Background apps weren't changed: {e}")),
        }
    }
    let note = notes.into_iter().filter(|n| !n.is_empty()).collect::<Vec<_>>().join(" ");
    Ok(GameModeReport {
        on: true,
        note: if note.is_empty() { "On. Nothing needed changing.".into() } else { note },
        calmed,
        restored: 0,
    })
}

fn plan_on() -> Result<String, String> {
    let now = power::read()?;
    let was_on = files::game_mode_saved();
    // Save the plan to go back to even when it is already the fastest,
    // so the switch still reads as on after the app restarts.
    files::save_game_mode_plan(&rules::active_plan(&now))?;
    if is_x3d() {
        return Ok(X3D_KEPT.into());
    }
    let Some(target) = rules::power_target_for(&now, is_portable_now()) else {
        return Ok("Your power plan is already set for speed.".into());
    };
    if let Err(e) = power::set_active(&target) {
        // set_active reads the plan back after switching, so an error can
        // mean the switch took and only that read failed. Forget the plan to
        // go back to only when the old plan is still the one running;
        // otherwise keep it, so turning Game mode off can still go back.
        let old = rules::active_plan(&now).guid;
        let still_old = power::read().is_ok_and(|after| after.active_guid.eq_ignore_ascii_case(&old));
        if !was_on && still_old {
            let _ = files::clear_game_mode_plan();
        }
        return Err(e);
    }
    Ok(format!("Using {} while you play.", target.name))
}

/// True if Game mode switched the plan and hasn't switched it back yet
/// (for example, the app was closed while it was on).
pub fn game_mode_is_on() -> bool {
    files::game_mode_saved() || calm::is_on() || files::wallpaper_marked()
}
