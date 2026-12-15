//! Drift Guard: "My Known-Good Setup".
//!
//! When the PC plays well, the person saves what the scan found. Later scans
//! are compared with that copy, only by reading, and a banner says what
//! changed since (Windows Update and driver installs like to turn things back).
//!
//! Nothing here changes Windows. "Restore my setup" only picks which normal
//! fixes and which GPU preset to offer; those then go through their own
//! "What will this change?", backup first, read-back and Undo.

use crate::model::{ScanReport, SettingState, Status};
use crate::runs::REVERTABLE_FIXES;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// Bumped when the saved shape changes. Another version reads as no copy.
pub const VERSION: u32 = 1;
/// Most checks kept in the copy. A scan has about 30.
pub const MAX_CHECKS: usize = 80;
/// Most changed rows the banner lists.
pub const MAX_ITEMS: usize = 12;
/// Longest detail kept per check.
pub const MAX_DETAIL: usize = 200;

/// One check as it was when the copy was saved.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct SavedCheck {
    pub area: String,
    pub status: Status,
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub state: Option<SettingState>,
    pub detail: String,
}

/// known-good.json: the saved copy. Holds no PC name, user name or path.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct KnownGood {
    pub version: u32,
    /// Seconds since 1970, UTC.
    pub saved_at: u64,
    pub score: u32,
    pub checks: Vec<SavedCheck>,
    /// The fixes the scan offered then. A fix that TweakHawk can undo and
    /// that wasn't offered then, but is now, is a setting that went back.
    pub fixes_offered: Vec<String>,
    /// The GPU preset TweakHawk had applied then.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub preset: Option<String>,
}

/// What the scan screen needs to know about the saved copy.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct KnownGoodInfo {
    pub saved_at: u64,
    pub score: u32,
    pub checks: u32,
}

/// One row of the Drift Banner.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct DriftItem {
    pub area: String,
    pub was: String,
    pub now: String,
}

/// What changed since the known-good copy.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct Drift {
    pub saved_at: u64,
    /// Checks that got worse or flipped between On and Off.
    pub items: Vec<DriftItem>,
    /// Fix ids that put the changed settings back, all offered by this scan.
    pub fixes: Vec<String>,
    /// The GPU preset to apply again, when it's no longer on.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub preset: Option<String>,
    /// Changed rows TweakHawk has no fix for (drivers, hardware, settings
    /// it only explains). Shown, never changed.
    pub explain_only: u32,
}

fn short(text: &str) -> String {
    let mut out: String = text.chars().take(MAX_DETAIL).collect();
    if text.chars().count() > MAX_DETAIL {
        out.push('…');
    }
    out
}

/// The copy to save from a scan. `saved_at` is seconds since 1970, UTC.
pub fn snapshot(report: &ScanReport, saved_at: u64) -> KnownGood {
    KnownGood {
        version: VERSION,
        saved_at,
        score: report.score,
        checks: report
            .checks
            .iter()
            .take(MAX_CHECKS)
            .map(|c| SavedCheck { area: c.area.clone(), status: c.status, state: c.state.clone(), detail: short(&c.detail) })
            .collect(),
        fixes_offered: report.fixes.iter().map(|f| f.id.clone()).collect(),
        preset: report.presets.applied.clone(),
    }
}

impl KnownGood {
    /// A copy from another version, or one too big to have come from us,
    /// reads as no copy.
    pub fn is_usable(&self) -> bool {
        self.version == VERSION && self.checks.len() <= MAX_CHECKS && self.fixes_offered.len() <= 64
    }

    pub fn info(&self) -> KnownGoodInfo {
        KnownGoodInfo { saved_at: self.saved_at, score: self.score, checks: self.checks.len() as u32 }
    }
}

/// Worse is higher. None for a check that couldn't be verified.
fn rank(s: Status) -> Option<u8> {
    match s {
        Status::Good | Status::Info => Some(0),
        Status::Warn => Some(1),
        Status::Bad => Some(2),
        Status::Unknown => None,
    }
}

fn flipped(was: &Option<SettingState>, now: &Option<SettingState>) -> bool {
    matches!((was, now), (Some(SettingState::On), Some(SettingState::Off)) | (Some(SettingState::Off), Some(SettingState::On)))
}

/// Compares a scan with the saved copy. Only reads. None when nothing that
/// matters changed. A check that couldn't be verified now, or that is new
/// since the copy, is never counted as a change.
pub fn diff(known: &KnownGood, report: &ScanReport) -> Option<Drift> {
    if !known.is_usable() {
        return None;
    }
    let mut items: Vec<DriftItem> = Vec::new();
    for now in &report.checks {
        let Some(was) = known.checks.iter().find(|c| c.area == now.area) else { continue };
        let (Some(r_was), Some(r_now)) = (rank(was.status), rank(now.status)) else { continue };
        if r_now > r_was || (r_now > 0 && flipped(&was.state, &now.state)) {
            items.push(DriftItem { area: now.area.clone(), was: was.detail.clone(), now: short(&now.detail) });
        }
    }

    // Fixes TweakHawk can make and undo, offered now and not back then.
    let fixes: Vec<String> = report
        .fixes
        .iter()
        .filter(|f| !f.info_only && f.undoable && REVERTABLE_FIXES.contains(&f.id.as_str()))
        .filter(|f| !known.fixes_offered.iter().any(|id| id == &f.id))
        // Only when the fix's scan row was in the copy too. Some rows show
        // only sometimes (Wi-Fi power saving only on Wi-Fi), and a setting
        // that wasn't on the PC back then never "went back".
        .filter(|f| fix_area(&f.id).is_some_and(|area| known.checks.iter().any(|c| c.area == area)))
        .map(|f| f.id.clone())
        .collect();

    let p = &report.presets;
    let preset = known
        .preset
        .as_ref()
        .filter(|id| p.applied.as_ref() != Some(*id) && p.can_apply && p.presets.iter().any(|c| &c.id == *id))
        .cloned();

    if items.is_empty() && fixes.is_empty() && preset.is_none() {
        return None;
    }
    // A changed row with no fix of its own: its fix isn't one TweakHawk makes.
    let covered = |area: &str| report.fixes.iter().any(|f| fixes.contains(&f.id) && fix_area(&f.id) == Some(area));
    let explain_only = items.iter().filter(|i| !covered(&i.area)).count() as u32;
    items.truncate(MAX_ITEMS);
    Some(Drift { saved_at: known.saved_at, items, fixes, preset, explain_only })
}

/// The scan row each fix that Drift Guard can restore belongs to.
pub fn fix_area(id: &str) -> Option<&'static str> {
    Some(match id {
        "power" | "x3d-balanced" => "Power plan",
        "gamemode" => "Game Mode",
        "dvr" => "Game Bar capture",
        "vfx" => "Visual effects",
        "transparency" => "Transparency",
        "bgapps" => "Background apps",
        "widgets" => "Widgets",
        "tips" => "Tips and ads",
        "mouse" => "Mouse",
        "hags" => "GPU scheduling",
        "windowed" => "Windowed games",
        "usb-suspend" => "USB power saving",
        "usb-hub-power" => "USB hub power saving",
        "wifi-power" => "Wi-Fi power saving",
        "pcie-aspm" => "PCIe power saving",
        "ssd-trim" => "SSD TRIM",
        "screen-off-battery" => crate::battery::AREA,
        "fast-startup" => "Fast Startup",
        "delivery-opt" => "Delivery Optimization",
        "access-hotkeys" => "Accessibility shortcuts",
        "copilot-off" => "Copilot",
        "recall-off" => "Recall",
        "store-bg-deny" => "Store apps in background",
        "browser-bg" => "Browsers in background",
        "restart-apps" => "Restart apps",
        "ultimate-plan" => "Power plan",
        "hibernate-off" => "Hibernation",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Check, Fix, Risk};
    use crate::model::Readings;
    use crate::rules::build_report;

    fn report() -> ScanReport {
        build_report(&Readings::blank())
    }

    fn fix(id: &str) -> Fix {
        Fix {
            id: id.into(),
            title: id.into(),
            why: String::new(),
            risk: Risk::Safe,
            undoable: true,
            needs_admin: false,
            info_only: false,
            gain: 1,
            how_to: None,
            selected: true,
            apps: None,
            tasks: None,
            bytes: None,
            changes: Vec::new(),
            restart: None,
            trial: false,
            tier: crate::model::Tier::Safe,
        }
    }

    #[test]
    fn every_restorable_fix_has_a_row_and_every_row_is_real() {
        for id in REVERTABLE_FIXES {
            assert!(fix_area(id).is_some(), "{id} has no scan row");
        }
        assert_eq!(fix_area("startup"), None, "startup apps need the person's own picks");
        assert_eq!(fix_area("sched-tasks"), None, "so do scheduled tasks");
        assert!(!REVERTABLE_FIXES.contains(&"sched-tasks"), "Restore my setup can't pick tasks for you");
        assert_eq!(fix_area("temp"), None, "cleaning isn't a setting to restore");
        for id in ["crash-dumps", "recycle-bin"] {
            assert_eq!(fix_area(id), None, "{id}: deleting isn't a setting to restore");
            assert!(!REVERTABLE_FIXES.contains(&id));
        }
        // The names match rows the scan really makes.
        let rules = [include_str!("rules.rs"), include_str!("battery.rs")].concat();
        for id in REVERTABLE_FIXES {
            let area = fix_area(id).unwrap();
            // battery.rs names its one row in its AREA constant.
            let made = rules.contains(&format!("\"{area}\",")) || rules.contains(&format!("(\"{area}\"")) || rules.contains(&format!("AREA: &str = \"{area}\";"));
            assert!(made, "{id}: no row called {area}");
        }
    }

    #[test]
    fn the_same_scan_has_no_drift() {
        let r = report();
        let k = snapshot(&r, 1_700_000_000);
        assert_eq!(k.version, VERSION);
        assert_eq!(k.checks.len(), r.checks.len());
        assert_eq!(diff(&k, &r), None);
    }

    #[test]
    fn a_setting_that_went_back_is_found_with_its_fix() {
        let mut r = report();
        r.fixes.retain(|f| f.id != "gamemode");
        let gm = r.checks.iter_mut().find(|c| c.area == "Game Mode").unwrap();
        gm.status = Status::Good;
        gm.state = Some(SettingState::On);
        gm.detail = "On".into();
        let k = snapshot(&r, 5);

        // Windows Update turned Game Mode off again.
        let gm = r.checks.iter_mut().find(|c| c.area == "Game Mode").unwrap();
        gm.status = Status::Bad;
        gm.state = Some(SettingState::Off);
        gm.detail = "Off".into();
        r.fixes.push(fix("gamemode"));
        let d = diff(&k, &r).expect("drift");
        assert_eq!(d.saved_at, 5);
        assert_eq!(d.items, vec![DriftItem { area: "Game Mode".into(), was: "On".into(), now: "Off".into() }]);
        assert_eq!(d.fixes, vec!["gamemode".to_string()]);
        assert_eq!(d.explain_only, 0);
        assert_eq!(d.preset, None);
    }

    #[test]
    fn unverified_new_and_better_rows_are_not_drift() {
        let mut r = report();
        r.checks.retain(|c| c.area != "Mouse acceleration");
        let k = snapshot(&r, 1);
        // Can't verify now: not a change.
        let first = r.checks[0].area.clone();
        r.checks[0].status = Status::Unknown;
        r.checks[0].state = Some(SettingState::Unknown { reason: "access denied".into() });
        // New since the copy: not a change.
        r.checks.push(Check::new("Mouse acceleration", Status::Bad, "On", 5, ""));
        // Better than before: not a change.
        for c in r.checks.iter_mut().filter(|c| c.area != first && c.status == Status::Bad) {
            c.status = Status::Good;
        }
        assert_eq!(diff(&k, &r), None);
    }

    #[test]
    fn only_fixes_frameforge_can_undo_are_offered() {
        let mut r = report();
        r.fixes.clear();
        let k = snapshot(&r, 1);
        let mut info = fix("driver");
        info.info_only = true;
        r.fixes = vec![fix("startup"), fix("temp"), info, fix("vfx")];
        let d = diff(&k, &r).expect("drift");
        assert_eq!(d.fixes, vec!["vfx".to_string()]);
    }

    #[test]
    fn a_fix_whose_row_wasnt_in_the_copy_is_not_offered() {
        // Saved on a cable: no Wi-Fi row back then. On Wi-Fi now, the
        // Wi-Fi fix was never applied, so it never "went back".
        let mut r = report();
        r.checks.retain(|c| c.area != "Wi-Fi power saving");
        r.fixes.clear();
        let k = snapshot(&r, 1);
        r.checks.push(Check::new("Wi-Fi power saving", Status::Warn, "On", 0, ""));
        r.fixes = vec![fix("wifi-power")];
        assert_eq!(diff(&k, &r), None);
    }

    #[test]
    fn a_row_with_no_fix_is_explain_only() {
        let mut r = report();
        let k = snapshot(&r, 1);
        let row = r.checks.iter_mut().find(|c| rank(c.status) == Some(0)).unwrap();
        row.status = Status::Warn;
        row.detail = "Now worse".into();
        let d = diff(&k, &r).expect("drift");
        assert_eq!(d.items.len(), 1);
        assert_eq!(d.items[0].now, "Now worse");
        assert_eq!(d.fixes, Vec::<String>::new());
        assert_eq!(d.explain_only, 1);
    }

    #[test]
    fn the_preset_comes_back_only_when_it_can() {
        let mut r = report();
        let id = r.presets.presets[0].id.clone();
        r.presets.applied = Some(id.clone());
        r.presets.can_apply = true;
        let k = snapshot(&r, 1);
        r.presets.applied = None;
        assert_eq!(diff(&k, &r).unwrap().preset, Some(id.clone()));
        r.presets.can_apply = false;
        assert_eq!(diff(&k, &r), None, "a PC where TweakHawk can't set the driver");
        r.presets.can_apply = true;
        r.presets.applied = Some(id);
        assert_eq!(diff(&k, &r), None);
    }

    #[test]
    fn an_odd_copy_reads_as_none() {
        let r = report();
        let mut k = snapshot(&r, 1);
        k.version = 99;
        assert!(!k.is_usable());
        let mut changed = r.clone();
        changed.checks[0].status = Status::Bad;
        assert_eq!(diff(&k, &changed), None);
        let mut k = snapshot(&r, 1);
        k.checks = vec![k.checks[0].clone(); MAX_CHECKS + 1];
        assert!(!k.is_usable());
        // Long details are cut, so the file stays small.
        let mut long = r.clone();
        long.checks[0].detail = "x".repeat(500);
        assert_eq!(snapshot(&long, 1).checks[0].detail.chars().count(), MAX_DETAIL + 1);
    }

    #[test]
    fn the_banner_lists_at_most_twelve_rows() {
        let mut r = report();
        for c in r.checks.iter_mut() {
            c.status = Status::Good;
        }
        let k = snapshot(&r, 1);
        for c in r.checks.iter_mut() {
            c.status = Status::Bad;
        }
        let d = diff(&k, &r).unwrap();
        assert_eq!(d.items.len(), r.checks.len().min(MAX_ITEMS));
    }
}
