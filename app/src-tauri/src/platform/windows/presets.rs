//! Applying and undoing GPU presets (Max FPS, Balanced, Best Quality) and
//! the refresh rate fix.
//!
//! The order is always the same, so Undo can never lose an original:
//! 1. Read every value we're about to change.
//! 2. Save the originals to gpu-backup.json.
//! 3. Change them.
//!
//! The plan itself (which setting gets which value, and why) lives in
//! frameforge-core's gpu.rs, where it's tested.

use std::ffi::c_void;

use frameforge_core::gpu::{self, AmdSetting, Change, Plan, Preset, Vendor};
use frameforge_core::gpu_backup::{AmdSaved, ByHand, GpuBackup, Restore};
use frameforge_core::model::{ApplyReport, UndoReport};
use frameforge_core::rules;

use super::adlx::{self, Adlx, Feature, State};
use super::nvapi::{self, Current, Drs};
use super::sys::Library;
use super::{display, files, wmi_reads};

const NVAPI_DLL: &str = "nvapi64.dll";
const ADLX_DLL: &str = "amdadlx64.dll";

/// True when the NVIDIA or AMD driver library is there and has what we need.
/// Loading it only reads the driver; it changes nothing.
pub fn driver_found(gpu_name: &str) -> bool {
    match gpu::detect(gpu_name).vendor {
        Vendor::Nvidia => Library::system32(NVAPI_DLL).is_some_and(|l| l.function("nvapi_QueryInterface").is_some()),
        Vendor::Amd => Library::system32(ADLX_DLL).is_some_and(|l| l.function("ADLXInitialize").is_some()),
        _ => false,
    }
}

/// NVAPI plus the DLL it lives in. Rust drops struct fields top to bottom,
/// so the session closes before the DLL is unloaded.
pub(super) struct Nvidia {
    pub(super) drs: Drs,
    _lib: Library,
}

/// ADLX plus its DLL, closed in the same safe order.
pub(super) struct Amd {
    pub(super) adlx: Adlx,
    _lib: Library,
}

pub(super) fn open_nvidia() -> Result<Nvidia, String> {
    let lib = Library::system32(NVAPI_DLL).ok_or("FrameForge couldn't find the NVIDIA driver")?;
    let f = lib.function("nvapi_QueryInterface").ok_or("this NVIDIA driver is too old")?;
    // Safety: nvapi_QueryInterface is documented as `void* __cdecl (unsigned int)`.
    let query: nvapi::QueryInterface = unsafe { std::mem::transmute::<*mut c_void, nvapi::QueryInterface>(f) };
    let drs = unsafe { Drs::open(query)? };
    Ok(Nvidia { drs, _lib: lib })
}

/// NVAPI's slowdown reasons plus the DLL, closed in the same safe order.
pub(super) struct NvidiaPerf {
    pub(super) perf: nvapi::Perf,
    _lib: Library,
}

/// Opens NVAPI only to read why the card slows down (fps test). Changes nothing.
pub(super) fn open_nvidia_perf() -> Result<NvidiaPerf, String> {
    let lib = Library::system32(NVAPI_DLL).ok_or("FrameForge couldn't find the NVIDIA driver")?;
    let f = lib.function("nvapi_QueryInterface").ok_or("this NVIDIA driver is too old")?;
    // Safety: nvapi_QueryInterface is documented as `void* __cdecl (unsigned int)`.
    let query: nvapi::QueryInterface = unsafe { std::mem::transmute::<*mut c_void, nvapi::QueryInterface>(f) };
    let perf = unsafe { nvapi::Perf::open(query)? };
    Ok(NvidiaPerf { perf, _lib: lib })
}

pub(super) fn open_amd() -> Result<Amd, String> {
    let lib = Library::system32(ADLX_DLL).ok_or("FrameForge couldn't find AMD Software")?;
    let init = lib.function("ADLXInitialize").ok_or("this AMD driver is too old")?;
    let term = lib.function("ADLXTerminate").ok_or("this AMD driver is too old")?;
    let query = lib.function("ADLXQueryFullVersion");
    // Safety: all three are documented in ADLX.h with these exact C signatures.
    let (init, term, query) = unsafe {
        (
            std::mem::transmute::<*mut c_void, adlx::Initialize>(init),
            std::mem::transmute::<*mut c_void, adlx::Terminate>(term),
            query.map(|q| std::mem::transmute::<*mut c_void, adlx::QueryFullVersion>(q)),
        )
    };
    let adlx = unsafe { Adlx::open(init, term, query)? };
    Ok(Amd { adlx, _lib: lib })
}

pub(super) fn feature(s: AmdSetting) -> Feature {
    match s {
        AmdSetting::AntiLag => Feature::AntiLag,
        AmdSetting::Chill => Feature::Chill,
        AmdSetting::Boost => Feature::Boost,
        AmdSetting::VSync => Feature::VSync,
        AmdSetting::FrameCap => Feature::FrameCap,
        AmdSetting::Sharpening => Feature::Sharpening,
        AmdSetting::EnhancedSync => Feature::EnhancedSync,
    }
}

/// Reads the GPU and screens again, right now, and builds the plan.
/// A scan from a minute ago might be out of date.
fn fresh_plan(preset: Preset) -> Result<Plan, String> {
    let wmi = wmi_reads::connect(None)?;
    let gpus = wmi_reads::gpus(&wmi)?;
    let name = rules::main_gpu(&gpus).map(|g| g.name.clone()).unwrap_or_default();
    let displays = display::read();
    // Balanced's frame cap comes from the screen's top rate. Without it the
    // plan would have no cap at all, so stop before changing anything.
    if preset == Preset::Balanced && displays.as_ref().map_or(true, |d| gpu::main_display(d).is_none()) {
        return Err("Windows didn't say what your screen's refresh rate is, so Balanced's frame cap can't be worked out. Nothing was changed. Try again in a moment".into());
    }
    let displays = displays.unwrap_or_default();
    Ok(gpu::plan(preset, &gpu::detect(&name), gpu::main_display(&displays)))
}

/// Applies one preset. Switching presets first puts back what the old one
/// changed and the new one doesn't touch.
pub fn apply(id: &str) -> Result<ApplyReport, String> {
    let preset = Preset::from_id(id).ok_or_else(|| format!("\"{id}\" isn't a preset FrameForge knows."))?;
    let plan = fresh_plan(preset)?;
    let mut backup = files::load_gpu_backup()?;
    let mut report = ApplyReport::default();

    let has_nvidia = plan.changes.iter().any(|c| matches!(c, Change::Nvidia { .. }));
    let has_amd = plan.changes.iter().any(|c| matches!(c, Change::Amd { .. }));
    // True only when every driver setting was read back as written. A
    // preset where some didn't take isn't marked as on, so Apply stays there
    // to try again (Undo still has every original).
    let mut drivers_ok = false;
    // Only settings written and read back count as the preset's again.
    let mut kept = Vec::new();
    if has_nvidia {
        match apply_nvidia(&plan, &mut backup, &mut report, &mut kept) {
            Ok(all_kept) => drivers_ok = all_kept,
            Err(e) => report.problems.push(format!("NVIDIA settings: {e}.")),
        }
    } else if has_amd {
        match apply_amd(&plan, &mut backup, &mut report, &mut kept) {
            Ok(all_kept) => drivers_ok = all_kept,
            Err(e) => report.problems.push(format!("AMD settings: {e}.")),
        }
    } else {
        report
            .notes
            .push("FrameForge can't change this GPU's driver settings, so only the screen and in-game tips apply.".into());
    }
    // The preset set these, so they're no longer "changed by hand".
    backup.taken_by_preset(&kept);

    // Balanced's frame cap is worked out from the screen's top rate, so
    // Balanced isn't marked as on when the refresh change failed.
    let mut refresh_ok = true;
    for change in &plan.changes {
        if let Change::Refresh { device, hz } = change {
            match set_refresh(&mut backup, device, *hz, false) {
                Ok(()) => report.applied.push(format!("Screen refresh rate: {hz} Hz")),
                Err(e) => {
                    refresh_ok = false;
                    report.problems.push(format!("Screen refresh rate: {e}."));
                }
            }
        }
    }
    let drivers_ok = drivers_ok && (refresh_ok || preset != Preset::Balanced);
    report.marked_on = Some(drivers_ok);

    if drivers_ok {
        backup.preset = Some(preset.id().into());
        report.notes.push(format!(
            "{} is on. Restart any game that's open so it picks up the new settings. The in-game list on this page has what only the game can set.",
            preset.name()
        ));
    } else if has_nvidia || has_amd {
        // The old preset may be partly undone by now, so it isn't "on" either.
        backup.preset = None;
    }
    if !drivers_ok && (has_nvidia || has_amd) && !report.applied.is_empty() {
        report.notes.push(format!(
            "Some settings didn't take, so {} isn't marked as on. Apply it again to retry, or use Undo to put everything back.",
            preset.name()
        ));
    }
    files::save_gpu_backup(&mut backup)?;
    Ok(report)
}

/// Ok(true) when every setting was read back as written.
fn apply_nvidia(plan: &Plan, backup: &mut GpuBackup, report: &mut ApplyReport, kept: &mut Vec<Change>) -> Result<bool, String> {
    let nvidia = open_nvidia()?;
    let drs = &nvidia.drs;

    // 1. Originals first.
    for c in &plan.changes {
        if let Change::Nvidia { id, .. } = c {
            let now = drs.read(*id)?;
            backup.record_nvidia(*id, now.existed, now.value);
        }
    }
    files::save_gpu_backup(backup)?;

    // 2. Settings the last preset changed and this one doesn't: put them back.
    let stale = backup.stale(&plan.changes);
    for step in &stale {
        if let Restore::Nvidia(s) = step {
            drs.restore(
                s.id,
                Current {
                    existed: s.existed,
                    value: s.value,
                },
            )?;
        }
    }

    // 3. The new values. Nothing reaches the driver until save().
    for c in &plan.changes {
        if let Change::Nvidia { id, value } = c {
            drs.write(*id, *value)?;
        }
    }
    drs.save()?;
    for step in &stale {
        backup.forget(step);
    }
    // 4. Read each one back from the driver, so a setting the driver didn't
    // keep is never shown as on. A new session loads what the driver saved;
    // this one would only show its own copy.
    let fresh = open_nvidia();
    let mut all_kept = true;
    for (c, shown) in plan.changes.iter().zip(&plan.auto) {
        if let Change::Nvidia { id, value } = c {
            match fresh.as_ref().map_err(|e| e.clone()).and_then(|f| f.drs.read(*id)) {
                Ok(now) if now.existed && now.value == *value => {
                    kept.push(c.clone());
                    report.applied.push(format!("{}: {}", shown.label, shown.value))
                }
                Ok(_) => {
                    all_kept = false;
                    report
                        .problems
                        .push(format!("{}: the NVIDIA driver didn't keep this setting.", shown.label));
                }
                Err(e) => {
                    all_kept = false;
                    report.problems.push(format!("{}: couldn't check it took ({e}).", shown.label));
                }
            }
        }
    }
    Ok(all_kept)
}

/// The GPU a saved AMD entry belongs to. Call `match_moved` first, so an
/// id that moved after a driver reinstall already points at the right card.
pub(super) fn same_gpu<'a>(gpus: &'a [adlx::Gpu], id: &str) -> Option<&'a adlx::Gpu> {
    gpus.iter().find(|g| g.id == id)
}

/// Moves backup entries whose GPU id changed to the same card, and names
/// new entries. Done once, before anything is put back or recorded, so the
/// mapping can't change halfway through.
pub(super) fn match_moved(gpus: &[adlx::Gpu], backup: &mut GpuBackup) -> Vec<(String, String)> {
    let now: Vec<(String, String)> = gpus.iter().map(|g| (g.id.clone(), g.name.clone())).collect();
    backup.match_moved_amd(&now)
}

/// Names the entries just recorded for these GPUs.
pub(super) fn name_entries(gpus: &[adlx::Gpu], backup: &mut GpuBackup) {
    for g in gpus {
        backup.name_amd_gpu(&g.id, &g.name);
    }
}

/// True when AMD Software now shows the setting the way it was written.
/// Only on/off is compared, plus the mode for VSync: AMD may round a frame
/// cap or sharpness to what the card allows, and that still counts.
pub(super) fn amd_took(now: Option<State>, setting: AmdSetting, on: bool, value: Option<i32>) -> bool {
    match now {
        // V-Sync is a mode, and AMD decides for itself what "enabled" means
        // for each mode, so only the mode counts.
        Some(now) if setting == AmdSetting::VSync && value.is_some() => now.value == value,
        Some(now) => now.on == on,
        None => false,
    }
}

/// Ok(true) when every setting the card offers was read back as written.
fn apply_amd(plan: &Plan, backup: &mut GpuBackup, report: &mut ApplyReport, kept_changes: &mut Vec<Change>) -> Result<bool, String> {
    let amd = open_amd()?;
    let adlx = &amd.adlx;
    // Declared after `amd`, so the GPUs are released before ADLX closes.
    let gpus = adlx.gpus()?;
    if gpus.is_empty() {
        return Err("AMD Software didn't list a graphics card".into());
    }

    match_moved(&gpus, backup);
    // 1. Originals first, for every AMD GPU.
    for g in &gpus {
        for c in &plan.changes {
            if let Change::Amd { setting, .. } = c {
                if let Some(now) = adlx.read(g, feature(*setting))? {
                    backup.record_amd(&g.id, *setting, now.on, now.value);
                }
            }
        }
    }
    name_entries(&gpus, backup);
    files::save_gpu_backup(backup)?;

    // 2. Put back what the new preset doesn't use. Only entries that were
    // written and read back are dropped; the rest stay for Undo.
    let stale = backup.stale(&plan.changes);
    let mut back = Vec::new();
    for step in &stale {
        if let Restore::Amd(s) = step {
            if let Some(g) = same_gpu(&gpus, &s.gpu) {
                if adlx.write(g, feature(s.setting), State { on: s.on, value: s.value })?
                    && amd_took(adlx.read(g, feature(s.setting))?, s.setting, s.on, s.value)
                {
                    back.push(step.clone());
                }
            }
        }
    }
    for step in &back {
        backup.forget(step);
    }

    // 3. The new values. AMD applies each one straight away.
    let mut skipped = Vec::new();
    let mut all_kept = true;
    for (c, shown) in plan.changes.iter().zip(&plan.auto) {
        let Change::Amd { setting, on, value } = c else { continue };
        let mut done = false;
        let mut kept = true;
        for g in &gpus {
            if adlx.write(g, feature(*setting), State { on: *on, value: *value })? {
                done = true;
                // Read it back from AMD Software before calling it on.
                kept &= amd_took(adlx.read(g, feature(*setting))?, *setting, *on, *value);
            }
        }
        if !done {
            skipped.push(setting.name());
        } else if kept {
            kept_changes.push(c.clone());
            report.applied.push(format!("{}: {}", shown.label, shown.value));
        } else {
            all_kept = false;
            report
                .problems
                .push(format!("{}: AMD Software didn't keep this setting.", shown.label));
        }
    }
    if !skipped.is_empty() {
        report.notes.push(format!(
            "Your card or driver doesn't offer {}, so those were skipped.",
            skipped.join(", ")
        ));
    }
    // A preset where the card offers none of its settings changed nothing.
    Ok(all_kept && !kept_changes.is_empty())
}

fn set_refresh(backup: &mut GpuBackup, device: &str, hz: u32, from_fix: bool) -> Result<(), String> {
    let now = display::current_hz(device).ok_or("Windows didn't say how the screen is set up")?;
    if now == hz {
        return Ok(());
    }
    if backup.record_display(device, now) {
        let monitor = monitor_name(device).unwrap_or_default();
        backup.tag_display(device, &monitor, from_fix);
        files::save_gpu_backup(backup)?;
    }
    display::set_refresh(device, hz)
}

/// The monitor's name on that display output now, like "DELL S2721DGF".
fn monitor_name(device: &str) -> Option<String> {
    display::read().ok()?.into_iter().find(|d| d.device == device).map(|d| d.name)
}

/// The "Set your screen to N Hz" fix from the Fixes list.
pub fn fix_refresh() -> Result<Option<String>, String> {
    let displays = display::read()?;
    let Some(d) = gpu::main_display(&displays).filter(|d| gpu::refresh_is_low(d)) else {
        return super::fixes::unchanged("Your screen was already at its top refresh rate.");
    };
    let mut backup = files::load_gpu_backup()?;
    let result = set_refresh(&mut backup, &d.device, d.max_hz, true);
    files::save_gpu_backup(&mut backup)?;
    result.map(|_| None)
}

/// Puts back every driver setting and refresh rate FrameForge changed.
pub fn undo() -> Result<UndoReport, String> {
    undo_steps(false)
}

/// Undo preset: puts back what presets changed, but leaves settings the
/// user changed by hand in the driver panel (their own Put back does those).
/// A game profile uses this when its game closes.
pub fn undo_preset() -> Result<UndoReport, String> {
    undo_steps(true)
}

fn undo_steps(keep_by_hand: bool) -> Result<UndoReport, String> {
    let mut backup = files::load_gpu_backup()?;
    if backup.is_empty() {
        return Ok(UndoReport {
            nothing_to_undo: true,
            ..UndoReport::default()
        });
    }
    let mut report = UndoReport::default();
    let dropped = backup.drop_unknown();
    if dropped > 0 {
        report.notes.push(format!(
            "{dropped} saved {} in the GPU backup FrameForge never changes, so Undo left {} alone.",
            if dropped == 1 { "entry was for a setting" } else { "entries were for settings" },
            if dropped == 1 { "it" } else { "them" },
        ));
    }
    let mut steps = backup.restore_steps();
    if keep_by_hand {
        // Undo preset turns the preset off, whatever it leaves in place.
        backup.preset = None;
        let mut kept: Vec<ByHand> = Vec::new();
        steps.retain(|s| {
            let hand = match s {
                Restore::Nvidia(x) => Some(ByHand::Nvidia(x.id)),
                Restore::Amd(x) => Some(ByHand::Amd(x.setting)),
                // The Fixes list's refresh fix is its own change.
                Restore::Display(d) => return !d.from_fix,
            };
            match hand {
                Some(h) if backup.is_by_hand(h) => {
                    if !kept.contains(&h) {
                        kept.push(h);
                    }
                    false
                }
                _ => true,
            }
        });
        let kept = kept.len();
        if kept > 0 {
            report.notes.push(format!(
                "{kept} driver {} you changed by hand stayed as you set {}. Put back in the driver panel restores {}.",
                if kept == 1 { "setting" } else { "settings" },
                if kept == 1 { "it" } else { "them" },
                if kept == 1 { "it" } else { "each one" },
            ));
        }
        if steps.is_empty() {
            report.nothing_to_undo = true;
            files::save_gpu_backup(&mut backup)?;
            return Ok(report);
        }
    }

    // NVIDIA: one session for all of them, saved once.
    let nv: Vec<&Restore> = steps.iter().filter(|s| matches!(s, Restore::Nvidia(_))).collect();
    if !nv.is_empty() {
        let result = open_nvidia().and_then(|nvidia| {
            for step in &nv {
                if let Restore::Nvidia(s) = step {
                    nvidia.drs.restore(
                        s.id,
                        Current {
                            existed: s.existed,
                            value: s.value,
                        },
                    )?;
                }
            }
            nvidia.drs.save()?;
            // Check every one is back how it was before calling Undo done,
            // in a new session that loads what the driver saved.
            let fresh = open_nvidia()?;
            for step in &nv {
                if let Restore::Nvidia(s) = step {
                    let now = fresh.drs.read(s.id)?;
                    if now.existed != s.existed || (s.existed && now.value != s.value) {
                        return Err(format!("the driver didn't put back {}", step.describe()));
                    }
                }
            }
            Ok(())
        });
        match result {
            Ok(()) => {
                for step in &nv {
                    backup.forget(step);
                    report.restored += 1;
                }
            }
            Err(e) => report.left.push(format!("NVIDIA settings: {e}")),
        }
    }

    let amd: Vec<&Restore> = steps.iter().filter(|s| matches!(s, Restore::Amd(_))).collect();
    if !amd.is_empty() {
        match open_amd() {
            Ok(session) => match session.adlx.gpus() {
                Ok(gpus) => {
                    // Once, before anything is put back, so the mapping holds.
                    let moved = match_moved(&gpus, &mut backup);
                    let amd: Vec<Restore> = amd
                        .iter()
                        .filter_map(|s| match s {
                            Restore::Amd(x) => {
                                let gpu = moved
                                    .iter()
                                    .find(|(old, _)| *old == x.gpu)
                                    .map_or(x.gpu.clone(), |(_, new)| new.clone());
                                Some(Restore::Amd(AmdSaved { gpu, ..x.clone() }))
                            }
                            _ => None,
                        })
                        .collect();
                    for step in &amd {
                        let Restore::Amd(s) = step else { continue };
                        let result = match same_gpu(&gpus, &s.gpu) {
                            Some(g) => session
                                .adlx
                                .write(g, feature(s.setting), State { on: s.on, value: s.value })
                                .and_then(|_| session.adlx.read(g, feature(s.setting)))
                                .and_then(|now| {
                                    if amd_took(now, s.setting, s.on, s.value) {
                                        Ok(())
                                    } else {
                                        Err("AMD Software didn't put it back".into())
                                    }
                                }),
                            None => Err("that graphics card isn't in the PC any more".into()),
                        };
                        match result {
                            Ok(()) => {
                                backup.forget(step);
                                report.restored += 1;
                            }
                            Err(e) => report.left.push(format!("{}: {e}", step.describe())),
                        }
                    }
                    drop(gpus); // release the GPUs before ADLX closes
                }
                Err(e) => report.left.push(format!("AMD settings: {e}")),
            },
            Err(e) => report.left.push(format!("AMD settings: {e}")),
        }
    }

    for step in steps.iter().filter(|s| matches!(s, Restore::Display(_))) {
        let Restore::Display(d) = step else { continue };
        // \\.\DISPLAY2 can be another screen after a dock or cable change.
        if !d.monitor.is_empty() {
            if let Some(now) = monitor_name(&d.device).filter(|n| *n != d.monitor) {
                report.left.push(format!(
                    "{}: a different screen ({now}) is plugged in there now, so it was left alone",
                    step.describe()
                ));
                continue;
            }
        }
        match display::set_refresh_always(&d.device, d.hz) {
            Ok(()) => {
                backup.forget(step);
                report.restored += 1;
            }
            Err(e) => report.left.push(format!("{}: {e}", step.describe())),
        }
    }

    files::save_gpu_backup(&mut backup)?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amd_counts_only_what_the_driver_kept() {
        let on = |value| Some(State { on: true, value });
        let off = Some(State { on: false, value: None });
        assert!(amd_took(on(None), AmdSetting::AntiLag, true, None));
        assert!(!amd_took(off, AmdSetting::AntiLag, true, None), "still off is not done");
        assert!(!amd_took(None, AmdSetting::Chill, false, None), "no answer is not done");
        // A frame cap the card rounded to what it allows still counts.
        assert!(amd_took(on(Some(141)), AmdSetting::FrameCap, true, Some(140)));
        // VSync is a mode, so the mode has to match.
        assert!(amd_took(on(Some(2)), AmdSetting::VSync, true, Some(2)));
        assert!(!amd_took(on(Some(1)), AmdSetting::VSync, true, Some(2)));
        // Balanced's "Off, unless the game asks" reads back as not enabled.
        let mode1 = Some(State { on: false, value: Some(1) });
        assert!(amd_took(mode1, AmdSetting::VSync, true, Some(1)));
    }
}
