//! The driver panel: reads the NVIDIA Control Panel or AMD Software settings
//! that matter most for fps, changes one at a time, and puts one back.
//!
//! Same order as the presets, so Undo never loses an original:
//! 1. Read the value now.
//! 2. Save it to gpu-backup.json (the first original is kept).
//! 3. Write the new one, then read it back from the driver.
//!
//! Which settings, which choices and which one FrameForge suggests live in
//! frameforge-core's driver_panel.rs, where they're tested.

use frameforge_core::driver_panel::{self as panel, Choice, DriverPanel, PcFacts, Reading, Setting, Target};
use frameforge_core::gpu::{self, AmdSetting, GpuCaps, Vendor};
use frameforge_core::gpu_backup::{ByHand, GpuBackup, Restore};
use frameforge_core::model::ApplyReport;
use frameforge_core::rules;

use super::adlx::{Adlx, Gpu, State};
use super::nvapi::{Current, Drs};
use super::presets::{amd_took, feature, match_moved, name_entries, open_amd, open_nvidia, same_gpu};
use super::{display, files, wmi_reads};

/// The GPU and screen right now. A scan from an hour ago may be out of date.
fn this_pc(laptop: bool, low_end: bool) -> Result<(GpuCaps, PcFacts), String> {
    let wmi = wmi_reads::connect(None)?;
    let gpus = wmi_reads::gpus(&wmi)?;
    let name = rules::main_gpu(&gpus).map(|g| g.name.clone()).unwrap_or_default();
    let displays = display::read().unwrap_or_default();
    let hz = gpu::main_display(&displays).map(|d| d.max_hz.max(d.current_hz)).unwrap_or(0);
    Ok((gpu::detect(&name), PcFacts { hz, laptop, low_end }))
}

fn app_name(v: Vendor) -> &'static str {
    match v {
        Vendor::Nvidia => "NVIDIA Control Panel",
        Vendor::Amd => "AMD Software",
        _ => "",
    }
}

/// What AMD switches off while Chill is on.
const CHILL_TURNS_OFF: [AmdSetting; 2] = [AmdSetting::AntiLag, AmdSetting::Boost];

fn by_hand(s: &Setting) -> ByHand {
    match s.target {
        Target::Nvidia(id) => ByHand::Nvidia(id),
        Target::Amd(a) => ByHand::Amd(a),
    }
}

/// What FrameForge saved for a setting. For Chill turned on by hand, also
/// the Anti-Lag and Boost originals saved then, but not ones a preset owns.
fn saved_for(backup: &GpuBackup, s: &Setting, first: &Choice) -> Vec<Restore> {
    let mut saved = backup.saved_for(&s.change(first));
    if s.target == Target::Amd(AmdSetting::Chill) && backup.is_by_hand(ByHand::Amd(AmdSetting::Chill)) {
        for other in CHILL_TURNS_OFF.into_iter().filter(|o| backup.is_by_hand(ByHand::Amd(*o))) {
            saved.extend(backup.saved_for(&gpu::Change::Amd {
                setting: other,
                on: false,
                value: None,
            }));
        }
    }
    saved
}

/// True when FrameForge saved an original AND the driver now holds
/// something else. A preset that wrote the value a setting already had
/// leaves a backup entry, but nothing actually changed.
fn changed(backup: &GpuBackup, s: &Setting, now: &Reading) -> bool {
    let Some(first) = s.choices.first() else { return false };
    let saved = backup.saved_for(&s.change(first));
    if saved.is_empty() {
        return false;
    }
    saved.iter().any(|step| match (step, now) {
        (Restore::Nvidia(x), Reading::Nvidia { existed, value, .. }) => *existed != x.existed || (*existed && *value != x.value),
        (Restore::Amd(x), Reading::Amd(Some((on, value)))) => {
            let value_counts = matches!(x.setting, AmdSetting::VSync) || (x.setting == AmdSetting::FrameCap && *on);
            *on != x.on || (value_counts && *value != x.value)
        }
        // Couldn't read it: say changed, so Put back stays offered.
        _ => true,
    })
}

fn read_nvidia(drs: &Drs, s: &Setting) -> Reading {
    match s.target {
        Target::Nvidia(id) => drs
            .read_found(id)
            .map(|(c, found)| Reading::Nvidia {
                existed: c.existed,
                found,
                value: c.value,
            })
            .unwrap_or(Reading::Failed),
        Target::Amd(_) => Reading::Failed,
    }
}

/// The first AMD GPU that has the setting decides what the panel shows.
fn read_amd(adlx: &Adlx, gpus: &[Gpu], s: &Setting) -> Reading {
    let Target::Amd(setting) = s.target else { return Reading::Failed };
    for g in gpus {
        match adlx.read(g, feature(setting)) {
            Ok(Some(st)) => return Reading::Amd(Some((st.on, st.value))),
            Ok(None) => continue,
            Err(_) => return Reading::Failed,
        }
    }
    Reading::Amd(None)
}

/// Every panel setting with the value the driver holds now. Only reads.
pub fn read(laptop: bool, low_end: bool) -> Result<DriverPanel, String> {
    let (caps, pc) = this_pc(laptop, low_end)?;
    let settings = panel::settings(&caps, pc);
    let app = app_name(caps.vendor).to_string();
    if settings.is_empty() {
        return Ok(DriverPanel {
            app,
            rows: vec![],
            problem: "FrameForge can only show NVIDIA and AMD driver settings, and this PC has neither.".into(),
        });
    }
    let backup = files::load_gpu_backup()?;

    let readings: Result<Vec<Reading>, String> = match caps.vendor {
        Vendor::Nvidia => open_nvidia().map(|n| settings.iter().map(|s| read_nvidia(&n.drs, s)).collect()),
        _ => open_amd().and_then(|a| {
            let gpus = a.adlx.gpus()?;
            let out = settings.iter().map(|s| read_amd(&a.adlx, &gpus, s)).collect();
            drop(gpus); // release the GPUs before ADLX closes
            Ok(out)
        }),
    };
    Ok(match readings {
        Ok(r) => {
            let changed: Vec<bool> = settings.iter().zip(&r).map(|(s, now)| changed(&backup, s, now)).collect();
            DriverPanel {
                app,
                rows: panel::rows(&settings, &r, &changed),
                problem: String::new(),
            }
        }
        Err(e) => {
            let changed: Vec<bool> = settings.iter().map(|s| changed(&backup, s, &Reading::Failed)).collect();
            DriverPanel {
                problem: format!("FrameForge couldn't read {app}: {e}."),
                rows: panel::rows(&settings, &[], &changed),
                app,
            }
        }
    })
}

fn find<'a>(settings: &'a [Setting], key: &str, choice: Option<&str>) -> Result<(&'a Setting, Option<&'a Choice>), String> {
    let s = panel::find(settings, key).ok_or_else(|| format!("\"{key}\" isn't a setting FrameForge knows on this PC."))?;
    match choice {
        Some(id) => {
            let c = s.choice(id).ok_or_else(|| format!("\"{id}\" isn't a choice for {}.", s.label))?;
            Ok((s, Some(c)))
        }
        None => Ok((s, None)),
    }
}

/// A preset is a whole set. Changing one of its settings by hand means it
/// isn't "on" any more, so the Presets screen stops saying so.
fn preset_is_custom_now(backup: &mut GpuBackup, s: &Setting, report: &mut ApplyReport) {
    if s.preset_managed() {
        if let Some(id) = backup.preset.take() {
            let name = gpu::Preset::from_id(&id).map_or("Your preset", |p| p.name());
            report.notes.push(format!(
                "{name} isn't marked as on any more, since you changed one of its settings by hand."
            ));
        }
    }
}

/// Changes one setting to one choice.
pub fn set(key: &str, choice: &str, laptop: bool, low_end: bool) -> Result<ApplyReport, String> {
    let (caps, pc) = this_pc(laptop, low_end)?;
    let settings = panel::settings(&caps, pc);
    let (s, c) = find(&settings, key, Some(choice))?;
    let c = c.expect("asked for a choice");
    let mut backup = files::load_gpu_backup()?;
    let mut report = ApplyReport::default();
    let shown = format!("{}: {}", s.label, c.label);
    // Entries now back at their original value, and the Chill side effects
    // this call saved for the first time.
    let mut back_to_original: Vec<Restore> = Vec::new();
    let mut chill_saved: Vec<AmdSetting> = Vec::new();

    match s.target {
        Target::Nvidia(id) => {
            let nvidia = open_nvidia()?;
            let drs = &nvidia.drs;
            let now = drs.read(id)?;
            if backup.record_nvidia(id, now.existed, now.value) {
                files::save_gpu_backup(&mut backup)?;
            }
            let panel::Value::Nvidia(v) = c.value else {
                return Err("that choice doesn't fit an NVIDIA setting".into());
            };
            drs.write(id, v)?;
            drs.save()?;
            // A new session loads what the driver saved; this one would only
            // show its own copy.
            let back = open_nvidia().map(|f| read_nvidia(&f.drs, s)).unwrap_or(Reading::Failed);
            if panel::took(s, c, back) {
                // Set back to how it was before FrameForge: nothing to undo.
                if backup.nvidia.iter().any(|x| x.id == id && x.existed && x.value == v) {
                    back_to_original.push(Restore::Nvidia(
                        backup.nvidia.iter().find(|x| x.id == id).cloned().expect("just checked"),
                    ));
                }
                report.applied.push(shown);
                report.notes.push("Restart any game that's open so it picks this up.".into());
            } else {
                report
                    .problems
                    .push(format!("{}: the NVIDIA driver didn't keep this setting.", s.label));
            }
        }
        Target::Amd(setting) => {
            let amd = open_amd()?;
            let adlx = &amd.adlx;
            let gpus = adlx.gpus()?;
            if gpus.is_empty() {
                return Err("AMD Software didn't list a graphics card".into());
            }
            let panel::Value::Amd { on, value } = c.value else {
                return Err("that choice doesn't fit an AMD setting".into());
            };
            match_moved(&gpus, &mut backup);
            for g in &gpus {
                if let Some(now) = adlx.read(g, feature(setting))? {
                    backup.record_amd(&g.id, setting, now.on, now.value);
                }
                // Turning Chill on makes AMD switch Anti-Lag and Boost off, so
                // save those too, or Put back and Undo couldn't bring them back.
                if setting == AmdSetting::Chill && on {
                    for other in CHILL_TURNS_OFF {
                        if let Ok(Some(now)) = adlx.read(g, feature(other)) {
                            if backup.record_amd(&g.id, other, now.on, now.value) && !chill_saved.contains(&other) {
                                chill_saved.push(other);
                            }
                        }
                    }
                }
            }
            name_entries(&gpus, &mut backup);
            files::save_gpu_backup(&mut backup)?;
            let (mut done, mut kept) = (false, true);
            for g in &gpus {
                if adlx.write(g, feature(setting), State { on, value })? {
                    done = true;
                    let back = adlx.read(g, feature(setting))?;
                    kept &= panel::took(s, c, Reading::Amd(back.map(|b| (b.on, b.value))));
                }
            }
            drop(gpus);
            if !done {
                report.problems.push(format!("Your card or driver doesn't offer {}.", s.label));
            } else if kept {
                // Set back to how it was before FrameForge: nothing to undo.
                for x in backup.amd.iter().filter(|x| x.setting == setting && x.on == on && x.value == value) {
                    back_to_original.push(Restore::Amd(x.clone()));
                }
                report.applied.push(shown);
                if setting == AmdSetting::Chill && on {
                    report.notes.push("While Chill is on, AMD keeps Anti-Lag and Boost off.".into());
                }
            } else {
                report.problems.push(format!("{}: AMD Software didn't keep this setting.", s.label));
            }
        }
    }
    if !report.applied.is_empty() {
        preset_is_custom_now(&mut backup, s, &mut report);
        // A later preset switch leaves this setting as the user chose it.
        backup.mark_by_hand(by_hand(s));
        // Anti-Lag and Boost count as changed by hand only when this Chill
        // change is what saved them; a preset's own entries stay the preset's.
        for other in chill_saved {
            backup.mark_by_hand(ByHand::Amd(other));
        }
        for step in &back_to_original {
            backup.forget(step);
        }
    }
    files::save_gpu_backup(&mut backup)?;
    Ok(report)
}

/// Puts one setting back to how it was before FrameForge changed it.
pub fn put_back(key: &str, laptop: bool, low_end: bool) -> Result<ApplyReport, String> {
    let (caps, pc) = this_pc(laptop, low_end)?;
    let settings = panel::settings(&caps, pc);
    let (s, _) = find(&settings, key, None)?;
    let first = s.choices.first().ok_or("this setting has no choices")?;
    let mut backup = files::load_gpu_backup()?;
    let saved = saved_for(&backup, s, first);
    let mut report = ApplyReport::default();
    if saved.is_empty() {
        report
            .notes
            .push(format!("FrameForge hasn't changed {}, so there's nothing to put back.", s.label));
        return Ok(report);
    }

    let mut back = Vec::new();
    match s.target {
        Target::Nvidia(_) => {
            let nvidia = open_nvidia()?;
            for step in &saved {
                let Restore::Nvidia(x) = step else { continue };
                nvidia.drs.restore(
                    x.id,
                    Current {
                        existed: x.existed,
                        value: x.value,
                    },
                )?;
            }
            nvidia.drs.save()?;
            let fresh = open_nvidia()?;
            for step in &saved {
                let Restore::Nvidia(x) = step else { continue };
                let now = fresh.drs.read(x.id)?;
                if now.existed == x.existed && (!x.existed || now.value == x.value) {
                    back.push(step.clone());
                }
            }
        }
        Target::Amd(_) => {
            let amd = open_amd()?;
            let gpus = amd.adlx.gpus()?;
            let moved = match_moved(&gpus, &mut backup);
            for step in &saved {
                let Restore::Amd(x) = step else { continue };
                let gpu = moved
                    .iter()
                    .find(|(old, _)| *old == x.gpu)
                    .map_or(x.gpu.as_str(), |(_, new)| new.as_str());
                let Some(g) = same_gpu(&gpus, gpu) else { continue };
                amd.adlx.write(g, feature(x.setting), State { on: x.on, value: x.value })?;
                if amd_took(amd.adlx.read(g, feature(x.setting))?, x.setting, x.on, x.value) {
                    // Under its new id, or forget wouldn't find it.
                    back.push(GpuBackup::moved_step(step, &moved));
                }
            }
            drop(gpus);
        }
    }
    for step in &back {
        backup.forget(step);
    }
    if !back.is_empty() {
        // Part of the preset is back to how it was, so the preset isn't on any more.
        preset_is_custom_now(&mut backup, s, &mut report);
    }
    if back.len() == saved.len() {
        report.applied.push(format!("{}: put back", s.label));
    } else {
        report
            .problems
            .push(format!("{}: the driver didn't put it all back. Undo can try again.", s.label));
    }
    files::save_gpu_backup(&mut backup)?;
    Ok(report)
}
