//! Settings > History: what each change did, written to history.json right
//! after it ran, while the files lock is still held. Only reads Windows: the
//! changes themselves are made (and read back) by fixes.rs, presets.rs and
//! panel.rs, and Put back goes through their own Undo.

use frameforge_core::backup::{Backup, UndoStep};
use frameforge_core::history::{self, HistoryEntry, HistoryRow, Kind, Scrub, Status};
use frameforge_core::model::{ApplyReport, UndoReport};
use frameforge_core::{cleanup, gpu, parse, preview, runs};

use super::{files, panel, power, registry};

fn now() -> String {
    format!("{}Z", parse::iso_utc(files::now()))
}

fn computer() -> String {
    std::env::var("COMPUTERNAME").unwrap_or_default()
}

fn entry(kind: Kind, key: &str, name: &str, before: &str, after: &str, status: Status) -> HistoryEntry {
    let pc = computer();
    HistoryEntry::new(&now(), kind, key, name, before, after, status, "app", &Scrub { computer: &pc })
}

/// What Windows holds now for one backup entry, in words.
fn now_text(step: &UndoStep) -> String {
    match step {
        UndoStep::SetRegistry { path, name, .. } | UndoStep::DeleteRegistry { path, name, .. } => preview::value_text(registry::read(path, name).as_ref()),
        UndoStep::PowerPlan { .. } | UndoStep::DeletePlanCopy { .. } => match power::read() {
            Ok(r) => r
                .plans
                .iter()
                .find(|p| p.guid.eq_ignore_ascii_case(&r.active_guid))
                .map_or_else(|| r.active_guid.clone(), |p| p.name.clone()),
            Err(_) => "Couldn't read it back".into(),
        },
        UndoStep::PowerSetting { scheme, subgroup, setting, label, on_battery, .. } => match if *on_battery {
            power::read_dc(scheme, subgroup, setting)
        } else {
            power::read_ac(scheme, subgroup, setting)
        } {
            Some(v) => format!("{label}: {v}"),
            None => format!("{label}: couldn't read it back"),
        },
        UndoStep::EnableTask { .. } => "Off".into(),
        UndoStep::Hibernate { .. } => match super::scan::hibernation_now() {
            Some(true) => "On".into(),
            Some(false) => "Off".into(),
            None => "Couldn't read it back".into(),
        },
        UndoStep::UsbHubPower { instance, .. } => super::hub_power::now_text(instance),
        UndoStep::Broken { .. } => "Changed".into(),
    }
}

/// The words for a fix that saved nothing new or isn't a registry change.
fn plain_texts(id: &str) -> (&'static str, &'static str) {
    if cleanup::deletes_files(id) {
        ("Files were there", "Deleted (can't be undone)")
    } else {
        match id {
            "startup" => ("Starting with Windows", "Turned off"),
            "sched-tasks" => ("On", "Turned off"),
            "refresh" => ("Lower refresh rate", "Highest refresh rate"),
            _ => ("Saved by an earlier change", "Applied"),
        }
    }
}

/// After Apply: one entry per fix that changed something or didn't work.
pub fn after_fixes(before: &Backup, report: &mut ApplyReport) {
    let after = files::backup_or_empty();
    let mut entries = Vec::new();
    for (i, id) in report.applied_ids.iter().enumerate() {
        let name = report.applied.get(i).cloned().unwrap_or_else(|| id.clone());
        let (b, a) = history::fix_texts(id, before, &after, now_text).unwrap_or_else(|| {
            let (b, a) = plain_texts(id);
            (b.to_string(), a.to_string())
        });
        entries.push(entry(Kind::Fix, id, &name, &b, &a, Status::Applied));
    }
    for id in &report.failed_ids {
        // A fix that writes several values can stop partway. The backup then
        // holds what did change, so say so instead of "nothing changed".
        let one = std::slice::from_ref(id);
        let partly = runs::entries_to_revert(&after, one).len() > runs::entries_to_revert(before, one).len();
        let after_text = if partly { "Partly applied, use Undo" } else { "Didn't work, nothing changed" };
        entries.push(entry(Kind::Fix, id, &fix_name(id), "As it was", after_text, Status::Failed));
    }
    note(report, files::append_history(entries));
}

/// The fix's name in words, the same as Apply's report uses.
fn fix_name(id: &str) -> String {
    super::fixes::title(id).to_string()
}

fn note(report: &mut ApplyReport, n: Option<String>) {
    if let Some(n) = n {
        report.notes.push(n);
    }
}

fn undo_note(report: &mut UndoReport, n: Option<String>) {
    if let Some(n) = n {
        report.notes.push(n);
    }
}

/// Before Put back or Keep or Revert: each fix's Windows value now and its
/// saved original, to write once the Undo has run.
pub struct Reverting {
    fixes: Vec<(String, Vec<String>, String, String)>,
    preset: Option<String>,
}

pub fn before_revert(fixes: &[String], preset: bool) -> Reverting {
    let backup = files::backup_or_empty();
    let steps = backup.undo_steps();
    let mut out = Vec::new();
    for id in fixes {
        let ids = runs::entries_to_revert(&backup, std::slice::from_ref(id));
        if ids.is_empty() {
            continue;
        }
        let mine: Vec<&UndoStep> = steps.iter().filter(|s| ids.iter().any(|i| i == s.id())).collect();
        let now = mine.iter().map(|s| now_text(s)).collect::<Vec<_>>().join("; ");
        let saved = mine.iter().map(|s| history::saved_text(s)).collect::<Vec<_>>().join("; ");
        out.push((id.clone(), ids, now, saved));
    }
    Reverting {
        fixes: out,
        preset: if preset { files::gpu_backup_or_empty().preset } else { None },
    }
}

/// After Put back or Keep or Revert: one entry per fix, and the preset.
/// A fix whose originals are all gone from the backup was put back.
pub fn after_revert(was: Reverting, report: &mut UndoReport) {
    let after = files::backup_or_empty();
    let mut entries = Vec::new();
    for (id, ids, now, saved) in was.fixes {
        let back = ids.iter().all(|i| !after.has(i));
        let status = if back { Status::PutBack } else { Status::Failed };
        let shown = if back { saved } else { "Not all of it went back. Undo all can try again.".into() };
        entries.push(entry(Kind::Fix, &id, &fix_name(&id), &now, &shown, status));
    }
    if let Some(id) = was.preset {
        let failed = report.left.iter().any(|l| l.starts_with("GPU preset"));
        entries.push(preset_back(&id, failed));
    }
    undo_note(report, files::append_history(entries));
}

fn preset_name(id: &str) -> String {
    gpu::Preset::from_id(id).map_or_else(|| id.to_string(), |p| format!("{} preset", p.name()))
}

fn preset_back(id: &str, failed: bool) -> HistoryEntry {
    let (after, status) = if failed {
        ("Not all of it went back. Undo can try again.", Status::Failed)
    } else {
        ("Your driver settings and refresh rate from before", Status::PutBack)
    };
    entry(Kind::Preset, id, &preset_name(id), &preset_name(id), after, status)
}

/// After old installers went to the Recycle Bin: one line with how many
/// and how big, never the names. Put back is Windows' own Recycle Bin.
pub fn after_sweep(report: &mut frameforge_core::installers::SweepReport) {
    if report.moved.is_empty() {
        return;
    }
    let after = frameforge_core::installers::history_text(report);
    let e = entry(Kind::Fix, "old-installers", "Old installers", "In your Downloads folder", &after, Status::Applied);
    report.note = files::append_history(vec![e]);
}

/// After a preset: which one, from which.
pub fn after_preset(id: &str, was: Option<String>, report: &mut ApplyReport) {
    let before = was.map_or_else(|| "Your own driver settings".to_string(), |p| preset_name(&p));
    let on = report.marked_on == Some(true);
    let (after, status) = if on {
        (preset_name(id), Status::Applied)
    } else if !report.applied.is_empty() {
        (format!("{}, but not every setting took", preset_name(id)), Status::Applied)
    } else {
        ("Didn't work, nothing changed".to_string(), Status::Failed)
    };
    let e = entry(Kind::Preset, id, &preset_name(id), &before, &after, status);
    note(report, files::append_history(vec![e]));
}

/// After Undo for presets: the preset that was on, put back.
pub fn after_undo_preset(was: Option<String>, report: &mut UndoReport) {
    if let Some(id) = was {
        if report.nothing_to_undo {
            return;
        }
        let failed = !report.left.is_empty();
        undo_note(report, files::append_history(vec![preset_back(&id, failed)]));
    }
}

/// A driver panel setting's value now, in words, and its name.
pub fn driver_now(key: &str, laptop: bool, low_end: bool) -> Option<(String, String)> {
    let p = panel::read(laptop, low_end).ok()?;
    let row = p.rows.into_iter().find(|r| r.key == key)?;
    Some((row.label, row.now_text))
}

/// After a driver panel change or its Put back.
pub fn after_driver(key: &str, was: Option<(String, String)>, put_back: bool, laptop: bool, low_end: bool, report: &mut ApplyReport) {
    if report.applied.is_empty() && report.problems.is_empty() {
        return; // Nothing changed and nothing failed ("already set", "nothing to put back").
    }
    let now = driver_now(key, laptop, low_end);
    let name = now.as_ref().or(was.as_ref()).map_or_else(|| key.to_string(), |(l, _)| l.clone());
    let before = was.map_or_else(|| "Couldn't read it".to_string(), |(_, v)| v);
    let ok = !report.applied.is_empty() && report.problems.is_empty();
    let after = if ok {
        now.map_or_else(|| "Changed".to_string(), |(_, v)| v)
    } else {
        "Didn't all take. Undo can try again.".to_string()
    };
    let status = match (ok, put_back) {
        (false, _) => Status::Failed,
        (true, true) => Status::PutBack,
        (true, false) => Status::Applied,
    };
    let e = entry(Kind::Driver, key, &name, &before, &after, status);
    note(report, files::append_history(vec![e]));
}

/// A Background apps change (Chrome, Edge or Discord): one line. Its key
/// is the card's id, so Settings offers no Put back for it: the card's own
/// Undo does that.
pub fn app_change(key: &str, name: &str, before: &str, after: &str, status: Status) -> Option<String> {
    files::append_history(vec![entry(Kind::Fix, key, name, before, after, status)])
}

/// After Undo all: one line, with how many settings went back.
pub fn after_undo_all(report: &mut UndoReport) {
    if report.nothing_to_undo && report.left.is_empty() {
        return;
    }
    let after = if report.left.is_empty() {
        "Everything TweakHawk changed is back to how it was".to_string()
    } else {
        format!("{} setting(s) still need putting back", report.left.len())
    };
    let status = if report.left.is_empty() { Status::PutBack } else { Status::Failed };
    let before = format!("{} setting(s) changed by TweakHawk", report.restored as usize + report.left.len());
    let e = entry(Kind::Fix, "all", "Undo all", &before, &after, status);
    undo_note(report, files::append_history(vec![e]));
}

/// The timeline for Settings, newest first. Put back is offered only while
/// the backup still holds the original for it.
pub fn rows() -> Vec<HistoryRow> {
    let backup = files::backup_or_empty();
    let gpu = files::gpu_backup_or_empty();
    files::load_history().rows(|kind, key| match kind {
        Kind::Fix => runs::REVERTABLE_FIXES.contains(&key) && !runs::entries_to_revert(&backup, &[key.to_string()]).is_empty(),
        Kind::Preset => gpu.preset.as_deref() == Some(key),
        Kind::Driver => !gpu.nvidia.is_empty() || !gpu.amd.is_empty(),
    })
}
