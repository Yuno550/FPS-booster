//! The Look page (the rules are in core/src/look.rs): a few Windows
//! appearance settings in your own account. Each change is backed up in
//! backup.json first, written, read back, and put in History, so the card's
//! Undo and Undo everything both put it back.

use frameforge_core::backup::{registry_id, RegData, UndoStep};
use frameforge_core::history::Status;
use frameforge_core::look::{self, LookCard, LookReport, LookResult};
use frameforge_core::model::FixChange;
use frameforge_core::preview;

use super::{apply_now, files, history, registry as reg, scan};

/// One card, from the PC as it is now.
fn read_card(id: &str, build: u32, backup: &frameforge_core::backup::Backup) -> LookCard {
    let targets = look::targets(id);
    let mut reads = Vec::new();
    let mut problem = None;
    let mut ours = false;
    for t in &targets {
        if let Some(why) = reg::read_error(t.path, t.name) {
            problem = Some(why);
        } else if reg::read(t.path, t.name).is_some_and(|d| d.as_u32().is_none()) {
            problem = Some(format!("{} holds something other than a number", t.name));
        }
        reads.push(reg::read_u32(t.path, t.name));
        ours |= backup.has(&registry_id(t.path, t.name));
    }
    let changes: Vec<FixChange> = targets
        .iter()
        .map(|t| {
            let now = reg::read(t.path, t.name);
            FixChange {
                setting: t.setting.into(),
                place: format!("{}\\{}", t.path, t.name),
                now: preview::value_text(now.as_ref()),
                new: preview::value_text(Some(&RegData::Dword(t.new))),
            }
        })
        .collect();
    look::card(id, &reads, build, ours, problem.as_deref(), changes)
}

/// The whole page. Only reads.
pub fn read() -> LookReport {
    let backup = files::backup_or_empty();
    let build = scan::windows_build();
    LookReport { cards: look::CARD_IDS.iter().map(|id| read_card(id, build, &backup)).collect() }
}

fn result(changed: bool, note: impl Into<String>) -> LookResult {
    LookResult { changed, note: note.into(), report: read() }
}

fn join(note: String, extra: Option<String>) -> String {
    match extra {
        Some(e) => format!("{note} {e}"),
        None => note,
    }
}

fn values_text(id: &str) -> String {
    look::targets(id)
        .iter()
        .map(|t| format!("{}: {}", t.name, preview::value_text(reg::read(t.path, t.name).as_ref())))
        .collect::<Vec<_>>()
        .join("; ")
}

/// Turns one card on, backing up first.
pub fn set(id: &str) -> Result<LookResult, String> {
    let targets = look::targets(id);
    if targets.is_empty() {
        return Err(format!("\"{id}\" isn't a setting the Look page changes"));
    }
    let name = look::card_name(id);
    let build = scan::windows_build();
    if build > 0 && build < look::min_build(id) {
        return Err(format!("{name} needs Windows 11, so nothing changed"));
    }
    let _lock = files::lock_backup()?;
    let mut backup = files::load_backup()?;
    if targets.iter().all(|t| reg::read_u32(t.path, t.name) == Some(t.new)) {
        return Ok(result(false, format!("{name} was already set.")));
    }
    let before = values_text(id);
    let mut failed = None;
    for t in &targets {
        // Backed up and saved first, then written and read back.
        if let Err(e) = reg::set_with_backup(&mut backup, t.path, t.name, RegData::Dword(t.new)) {
            failed = Some(e);
            break;
        }
    }
    let after = values_text(id);
    match failed {
        None => {
            apply_now::tell_windows("ImmersiveColorSet");
            let note = format!("{name} is set. {}", look::after_note(id));
            let history_note = history::app_change(id, name, &before, &after, Status::Applied);
            Ok(result(true, join(note.trim().to_string(), history_note)))
        }
        Some(e) => {
            let _ = history::app_change(id, name, &before, "Partly applied, use Undo", Status::Failed);
            Err(e)
        }
    }
}

/// Puts one card back to how it was before TweakHawk.
pub fn undo(id: &str) -> Result<LookResult, String> {
    let targets = look::targets(id);
    if targets.is_empty() {
        return Err(format!("\"{id}\" isn't a setting the Look page changes"));
    }
    let name = look::card_name(id);
    let _lock = files::lock_backup()?;
    let mut backup = files::load_backup()?;
    if !targets.iter().any(|t| backup.has(&registry_id(t.path, t.name))) {
        return Ok(result(false, format!("TweakHawk hasn't changed {name}, so there's nothing to put back.")));
    }
    let before = values_text(id);
    let mut problems = Vec::new();
    for t in &targets {
        let outcome = match backup.undo_step_for(t.path, t.name) {
            None => continue,
            Some(UndoStep::SetRegistry { path, name, data, .. }) => reg::restore(&path, &name, &data),
            Some(UndoStep::DeleteRegistry { path, name, .. }) => reg::delete(&path, &name),
            Some(UndoStep::Broken { reason, .. }) => Err(reason),
            Some(_) => Err("the saved value can't be read, so it was left alone".into()),
        };
        match outcome {
            Ok(()) => backup.remove(&registry_id(t.path, t.name)),
            Err(e) => problems.push(format!("{}: {e}", t.name)),
        }
    }
    if backup.entries.is_empty() {
        files::retire_backup()?;
    } else {
        files::save_backup(&mut backup)?;
    }
    let after = values_text(id);
    if !problems.is_empty() {
        let _ = history::app_change(id, name, &before, "Partly put back, try Undo again", Status::Failed);
        return Err(problems.join(" "));
    }
    apply_now::tell_windows("ImmersiveColorSet");
    let history_note = history::app_change(id, name, &before, &after, Status::PutBack);
    Ok(result(true, join(format!("{name} is back to how it was."), history_note)))
}
