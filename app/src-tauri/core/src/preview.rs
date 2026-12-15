//! "What will this change?": the exact settings a fix changes, as they are
//! now and as they will be, before anything runs.
//!
//! The registry fixes are listed here once. The Windows code applies the
//! same list (see `registry_targets`), so the preview and what really
//! changes can't drift apart. Building the preview only reads.

use crate::backup::RegData;
use crate::model::{Fix, FixChange};
use crate::paths::*;

/// One registry value a fix sets.
#[derive(Debug, Clone, PartialEq)]
pub struct RegTarget {
    pub setting: &'static str,
    pub path: &'static str,
    pub name: &'static str,
    pub new: RegData,
    /// Set only when the value is already there, so TweakHawk never makes
    /// a value Windows doesn't keep on this PC. The preview skips it then.
    pub only_if_set: bool,
}

fn t(setting: &'static str, path: &'static str, name: &'static str, new: RegData) -> RegTarget {
    RegTarget { setting, path, name, new, only_if_set: false }
}

fn t_if_set(setting: &'static str, path: &'static str, name: &'static str, new: RegData) -> RegTarget {
    RegTarget { only_if_set: true, ..t(setting, path, name, new) }
}

/// True when this target is written on a PC where it reads as `now`.
pub fn applies(tg: &RegTarget, now: Option<&RegData>) -> bool {
    !tg.only_if_set || now.is_some()
}

/// HwSchMode: 2 = hardware-accelerated GPU scheduling on, 1 = off.
pub const HAGS_ON: u32 = 2;
pub const HAGS_OFF: u32 = 1;

/// HiberbootEnabled: 1 = Fast Startup on, 0 = off.
pub const FAST_STARTUP_ON: u32 = 1;
pub const FAST_STARTUP_OFF: u32 = 0;

/// NtfsDisableDeleteNotify: 0 = SSD TRIM on, 1 = off.
pub const TRIM_ON: u32 = 0;
pub const TRIM_OFF: u32 = 1;

/// Delivery Optimization download mode 0: HTTP only, no sharing with other
/// PCs. Windows Update keeps downloading from Microsoft.
pub const DO_HTTP_ONLY: u32 = 0;

/// The HAGS value the trial switches to: the other one from now.
pub fn hags_target(now: Option<u32>) -> Option<u32> {
    match now {
        Some(HAGS_ON) => Some(HAGS_OFF),
        Some(HAGS_OFF) => Some(HAGS_ON),
        _ => None,
    }
}

/// The registry values a fix sets, in the order it sets them. Empty for
/// fixes that change something else (the power plan, startup apps, files).
/// `x3d`: a dual-CCD Ryzen X3D chip, where Game DVR's main switch stays on.
/// `hags_now`: HwSchMode as the scan read it.
pub fn registry_targets(id: &str, x3d: bool, hags_now: Option<u32>) -> Vec<RegTarget> {
    use RegData::{Dword, Str};
    match id {
        "gamemode" => vec![
            t("Game Mode", GAMEBAR, "AutoGameModeEnabled", Dword(1)),
            t("Game Mode (second switch)", GAMEBAR, "AllowAutoGameMode", Dword(1)),
        ],
        "dvr" => {
            let mut v = vec![
                t("Game Bar capture", GAMEDVR, "AppCaptureEnabled", Dword(0)),
                t("Background recording", GAMEDVR, "HistoricalCaptureEnabled", Dword(0)),
            ];
            if !x3d {
                v.push(t("Game DVR", GAMECONFIG, "GameDVR_Enabled", Dword(0)));
            }
            v
        }
        "vfx" => vec![
            t("Visual effects mode (3 = custom)", VISUAL_FX, "VisualFXSetting", Dword(3)),
            t("Animate windows", WINDOW_METRICS, "MinAnimate", Str("0".into())),
            t("Taskbar animations", EXPLORER_ADVANCED, "TaskbarAnimations", Dword(0)),
            t("See-through selection box", EXPLORER_ADVANCED, "ListviewAlphaSelect", Dword(0)),
            t("Shadows under icon labels", EXPLORER_ADVANCED, "ListviewShadow", Dword(0)),
            t("Peek at the desktop", DWM, "EnableAeroPeek", Dword(0)),
        ],
        "transparency" => vec![t("Transparency effects", PERSONALIZE, "EnableTransparency", Dword(0))],
        "bgapps" => vec![
            t("Background apps", BACKGROUND_APPS, "GlobalUserDisabled", Dword(1)),
            t("Background apps (Settings' copy)", SEARCH, "BackgroundAppGlobalToggle", Dword(0)),
        ],
        // Windows' own "off" values for Enhance pointer precision.
        "mouse" => vec![
            t("Enhance pointer precision", MOUSE, "MouseSpeed", Str("0".into())),
            t("Pointer speed-up, first step", MOUSE, "MouseThreshold1", Str("0".into())),
            t("Pointer speed-up, second step", MOUSE, "MouseThreshold2", Str("0".into())),
        ],
        // Calm Windows: Widgets and web results in Start search. TaskbarDa
        // is the taskbar's Widgets button; with it off, Widgets and its web
        // views stop waking up in the background. Newer Windows 11 builds
        // can refuse this write, and the read-back then says so.
        "widgets" => vec![
            t("Widgets on the taskbar", EXPLORER_ADVANCED, "TaskbarDa", Dword(0)),
            t("Web results in Start search", SEARCH, "BingSearchEnabled", Dword(0)),
        ],
        // Calm Windows: tips, suggested apps and ads. Your own switches only,
        // the same ones Settings > Privacy and Settings > Personalization flip.
        "tips" => vec![
            t("Suggestions in Start", CONTENT_DELIVERY, "SystemPaneSuggestionsEnabled", Dword(0)),
            t("Suggested apps in Start", CONTENT_DELIVERY, "SubscribedContent-338388Enabled", Dword(0)),
            t("Tips and tricks pop-ups", CONTENT_DELIVERY, "SubscribedContent-338389Enabled", Dword(0)),
            t("Tips about Windows", CONTENT_DELIVERY, "SoftLandingEnabled", Dword(0)),
            t("Suggested content in Settings", CONTENT_DELIVERY, "SubscribedContent-353694Enabled", Dword(0)),
            t("Suggested content in Settings (second switch)", CONTENT_DELIVERY, "SubscribedContent-353696Enabled", Dword(0)),
            t("Advertising ID", ADVERTISING, "Enabled", Dword(0)),
            t("Tailored experiences", PRIVACY, "TailoredExperiencesWithDiagnosticDataEnabled", Dword(0)),
        ],
        // Only ever 1 -> 0. Hibernation itself is left as it is.
        "fast-startup" => vec![t("Fast Startup", SESSION_POWER, "HiberbootEnabled", Dword(FAST_STARTUP_OFF))],
        // Only ever 1 -> 0 (turns NTFS TRIM on).
        "ssd-trim" => vec![t("SSD TRIM (NTFS)", FILE_SYSTEM, "NtfsDisableDeleteNotify", Dword(TRIM_ON))],
        // Sharing off only: download mode 0, HTTP only. Never the policy,
        // never a service, and Windows Update keeps working. Settings' copy
        // is kept in step only where Windows already keeps one.
        "delivery-opt" => vec![
            t("Share updates with other PCs", DO_CONFIG, "DODownloadMode", Dword(DO_HTTP_ONLY)),
            t_if_set("Share updates with other PCs (Settings' copy)", DO_SETTINGS, "DownloadMode", Dword(DO_HTTP_ONLY)),
        ],
        // Your own policy only, as administrator. The PC's policy is never
        // written. The new Copilot app ignores this one (Microsoft's note).
        "copilot-off" => vec![t("Older Copilot sidebar (your policy, as administrator)", COPILOT_POLICY_USER, "TurnOffWindowsCopilot", Dword(1))],
        // Your own policy only, as administrator. Windows stops saving Recall
        // snapshots and deletes the ones it has; Undo can't bring those back.
        "recall-off" => vec![t("Recall snapshots (your policy, as administrator)", WINDOWS_AI_POLICY_USER, "DisableAIDataAnalysis", Dword(1))],
        // Your own sign-in setting, the same switch Settings > Accounts >
        // Sign-in options flips. Off is Windows' default.
        "restart-apps" => vec![t("Restart apps after signing in", WINLOGON_USER, "RestartApps", Dword(0))],
        "hags" => match hags_target(hags_now) {
            Some(new) => vec![t("Hardware-accelerated GPU scheduling", GRAPHICS, "HwSchMode", Dword(new))],
            None => vec![],
        },
        _ => vec![],
    }
}

/// The three Accessibility shortcuts, in the order Readings keeps them.
pub const ACCESS_SHORTCUTS: [(&str, &str); 3] = [
    ("Sticky Keys shortcut (press Shift five times)", ACCESS_STICKY),
    ("Filter Keys shortcut (hold right Shift)", ACCESS_FILTER),
    ("Toggle Keys shortcut (hold Num Lock)", ACCESS_TOGGLE),
];

/// What the shortcuts fix sets, from each feature's switches now: only the
/// shortcut bit goes, and only where it can pop up (shortcut on, feature
/// off). A feature you have running, an unread one, or one already off is
/// left out. The preview and the Windows code both use this.
pub fn hotkey_targets(flags: [Option<u32>; 3]) -> Vec<RegTarget> {
    ACCESS_SHORTCUTS
        .iter()
        .zip(flags)
        .filter_map(|((setting, path), f)| {
            let new = crate::parse::hotkey_cleared(f?)?;
            Some(t(setting, path, "Flags", RegData::Str(new.to_string())))
        })
        .collect()
}

/// Every place the shortcuts fix may set, for Keep or Revert.
pub fn hotkey_places() -> [(&'static str, &'static str); 3] {
    [(ACCESS_STICKY, "Flags"), (ACCESS_FILTER, "Flags"), (ACCESS_TOGGLE, "Flags")]
}

/// Extra values a fix sets only when TweakHawk runs as administrator,
/// because Windows lets only administrators write there. Never HKLM.
pub fn admin_targets(id: &str) -> Vec<RegTarget> {
    match id {
        "widgets" => vec![t(
            "Web suggestions in Start search (policy, as administrator)",
            EXPLORER_POLICY,
            "DisableSearchBoxSuggestions",
            RegData::Dword(1),
        )],
        _ => vec![],
    }
}

/// Everything a fix sets on this PC: its list, plus the administrator-only
/// values when TweakHawk runs as one. The preview and the Windows code
/// both use this, so they can't drift apart.
pub fn targets_for(id: &str, x3d: bool, hags_now: Option<u32>, admin: bool) -> Vec<RegTarget> {
    let mut v = registry_targets(id, x3d, hags_now);
    if admin {
        v.extend(admin_targets(id));
    }
    v
}

/// A registry value in words, for the preview.
pub fn value_text(v: Option<&RegData>) -> String {
    match v {
        None => "Not set (Windows default)".into(),
        Some(RegData::Dword(n)) => n.to_string(),
        Some(RegData::Qword(n)) => n.to_string(),
        Some(RegData::Str(s)) | Some(RegData::ExpandStr(s)) => format!("\"{s}\""),
        Some(RegData::Multi(v)) => v.join(", "),
        Some(RegData::Binary(b)) => format!("{} bytes", b.len()),
    }
}

/// The preview lines for registry targets, with `read` giving each value now.
pub fn registry_changes(targets: &[RegTarget], read: impl Fn(&str, &str) -> Option<RegData>) -> Vec<FixChange> {
    targets
        .iter()
        .filter_map(|tg| {
            let now = read(tg.path, tg.name);
            if !applies(tg, now.as_ref()) {
                return None;
            }
            Some(FixChange {
                setting: tg.setting.into(),
                place: format!("{}\\{}", tg.path, tg.name),
                now: value_text(now.as_ref()),
                new: if now.as_ref() == Some(&tg.new) {
                    format!("{} (already)", value_text(Some(&tg.new)))
                } else {
                    value_text(Some(&tg.new))
                },
            })
        })
        .collect()
}

/// Adds the registry lines to each fix that has them. Lines the fix list
/// already made (the power plan, startup apps) stay first.
pub fn fill_registry(fixes: &mut [Fix], x3d: bool, hags_now: Option<u32>, admin: bool, read: impl Fn(&str, &str) -> Option<RegData>) {
    for f in fixes.iter_mut().filter(|f| !f.info_only) {
        let targets = targets_for(&f.id, x3d, hags_now, admin);
        if !targets.is_empty() {
            f.changes.extend(registry_changes(&targets, &read));
        }
    }
}

/// What it takes before a fix shows. None = it shows right away.
pub fn restart_for(id: &str) -> Option<&'static str> {
    match id {
        "windowed" => Some("Restart the game"),
        "vfx" => Some("Some parts show after you sign out"),
        "bgapps" => Some("Sign out and back in"),
        "widgets" => Some("Sign out and back in"),
        "startup" => Some("Next time Windows starts"),
        "hags" => Some("Restart your PC"),
        "fast-startup" => Some("Next time you shut down"),
        "delivery-opt" => Some("Restart your PC"),
        "copilot-off" | "recall-off" => Some("Sign out and back in"),
        "store-bg-deny" => Some("Sign out and back in"),
        "browser-bg" => Some("Close the browser"),
        "restart-apps" => Some("Next time you sign out"),
        _ => None,
    }
}

/// True when applying `id` needs a Windows restart or sign-out to take full effect.
pub fn needs_restart_or_signout(id: &str) -> bool {
    matches!(
        id,
        "vfx"
            | "bgapps"
            | "widgets"
            | "startup"
            | "hags"
            | "delivery-opt"
            | "copilot-off"
            | "recall-off"
            | "store-bg-deny"
            | "restart-apps"
    )
}

/// Banner note after Apply: only asks to restart or sign out when at least
/// one applied fix needs it (not for immediate fixes like screen-off).
pub fn apply_restart_note<S: AsRef<str>>(applied_ids: &[S]) -> Option<&'static str> {
    if applied_ids.iter().any(|id| needs_restart_or_signout(id.as_ref())) {
        Some("Restart or sign out so every change kicks in.")
    } else {
        None
    }
}

/// The pointer speed-up Windows should be running, as SystemParametersInfo
/// takes it ([first step, second step, on]), from the three registry texts.
/// A missing or odd value counts as Windows' default (6, 10, on).
pub fn mouse_values(threshold1: Option<&str>, threshold2: Option<&str>, speed: Option<&str>) -> [i32; 3] {
    let num = |v: Option<&str>, default: i32| v.and_then(|t| t.trim().parse::<i32>().ok()).filter(|n| (0..=20).contains(n)).unwrap_or(default);
    [num(threshold1, 6), num(threshold2, 10), num(speed, 1)]
}

/// One preview line that isn't a registry value.
pub fn line(setting: impl Into<String>, place: impl Into<String>, now: impl Into<String>, new: impl Into<String>) -> FixChange {
    FixChange {
        setting: setting.into(),
        place: place.into(),
        now: now.into(),
        new: new.into(),
    }
}

/// The box the USB hub fix unticks, as Device Manager words it.
pub const HUB_POWER_BOX: &str = "Allow the computer to turn off this device to save power";

/// "What will this change?" for the USB hub fix: one line per hub, by the
/// exact name Device Manager shows and its instance id. Only hubs that are
/// on now (`usb::hub_fix_targets`) are passed in.
pub fn usb_hub_lines(hubs: &[crate::usb::HubPower]) -> Vec<FixChange> {
    hubs.iter()
        .map(|h| {
            let id = h.instance.as_deref().and_then(crate::usb::instance_device).unwrap_or(h.id.as_str());
            line(
                h.name.clone(),
                format!("Device Manager > {} > Power Management > {HUB_POWER_BOX} ({id})", h.name),
                "Ticked (Windows may turn it off)",
                "Unticked",
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_preview_reads_now_and_marks_no_ops() {
        let targets = registry_targets("gamemode", false, None);
        let lines = registry_changes(&targets, |_, name| (name == "AutoGameModeEnabled").then_some(RegData::Dword(1)));
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].place, r"HKCU:\Software\Microsoft\GameBar\AutoGameModeEnabled");
        assert_eq!(lines[0].new, "1 (already)");
        assert_eq!(lines[1].now, "Not set (Windows default)");
        assert_eq!(lines[1].new, "1");
    }

    #[test]
    fn x3d_keeps_game_dvr_and_hags_flips() {
        assert_eq!(registry_targets("dvr", false, None).len(), 3);
        assert!(registry_targets("dvr", true, None).iter().all(|t| t.name != "GameDVR_Enabled"));
        assert_eq!(registry_targets("hags", false, Some(1))[0].new, RegData::Dword(2));
        assert_eq!(registry_targets("hags", false, Some(2))[0].new, RegData::Dword(1));
        assert!(registry_targets("hags", false, None).is_empty(), "unsupported: nothing to try");
        assert!(registry_targets("power", false, None).is_empty());
    }

    #[test]
    fn mouse_values_are_windows_off_values() {
        let m = registry_targets("mouse", false, None);
        assert!(m.iter().all(|t| t.path == MOUSE && t.new == RegData::Str("0".into())));
        let lines = registry_changes(&m, |_, name| Some(RegData::Str(if name == "MouseSpeed" { "1" } else { "6" }.into())));
        assert_eq!(lines[0].now, "\"1\"");
        assert_eq!(lines[0].new, "\"0\"");
    }

    #[test]
    fn mouse_values_follow_the_registry() {
        assert_eq!(mouse_values(Some("0"), Some("0"), Some("0")), [0, 0, 0]);
        assert_eq!(mouse_values(None, None, None), [6, 10, 1]);
        assert_eq!(mouse_values(Some(" 4 "), Some("junk"), Some("2")), [4, 10, 2]);
        assert_eq!(mouse_values(Some("-1"), Some("99"), Some("0")), [6, 10, 0]);
    }

    #[test]
    fn calm_windows_fixes_stay_in_your_own_keys() {
        for id in ["widgets", "tips"] {
            let all = targets_for(id, false, None, true);
            assert!(!all.is_empty());
            for tg in &all {
                assert!(tg.path.starts_with(r"HKCU:\"), "{id}: {} isn't your own key", tg.path);
                assert!(matches!(tg.new, RegData::Dword(_)));
            }
        }
        assert_eq!(registry_targets("widgets", false, None).len(), 2);
        assert_eq!(registry_targets("tips", false, None).len(), 8);
        assert!(registry_targets("tips", false, None).iter().all(|tg| tg.new == RegData::Dword(0)));
    }

    #[test]
    fn the_search_policy_only_as_administrator() {
        let plain = targets_for("widgets", false, None, false);
        let admin = targets_for("widgets", false, None, true);
        assert!(plain.iter().all(|tg| tg.path != EXPLORER_POLICY));
        assert_eq!(admin.len(), plain.len() + 1);
        assert_eq!(admin.last().unwrap().name, "DisableSearchBoxSuggestions");
        assert!(admin_targets("tips").is_empty() && admin_targets("gamemode").is_empty());

        // The preview shows the policy line only when it will be set.
        let fix = |id: &str| Fix {
            id: id.into(),
            title: String::new(),
            why: String::new(),
            risk: crate::model::Risk::Safe,
            undoable: true,
            needs_admin: false,
            info_only: false,
            gain: 0,
            how_to: None,
            selected: false,
            apps: None,
            tasks: None,
            bytes: None,
            changes: Vec::new(),
            restart: None,
            trial: false,
            tier: crate::model::Tier::Safe,
        };
        let mut fixes = vec![fix("widgets")];
        fill_registry(&mut fixes, false, None, false, |_, _| None);
        assert_eq!(fixes[0].changes.len(), 2);
        let mut fixes = vec![fix("widgets")];
        fill_registry(&mut fixes, false, None, true, |_, _| None);
        assert_eq!(fixes[0].changes.len(), 3);
        assert!(fixes[0].changes[2].place.ends_with("DisableSearchBoxSuggestions"));
        assert_eq!(fixes[0].changes[0].now, "Not set (Windows default)");
    }

    #[test]
    fn calm_windows_backup_and_undo_plan() {
        // Saved before each change, "wasn't there" included, and Undo puts
        // each one back: a set value goes back, a missing one is deleted.
        let mut b = crate::backup::Backup::new("PC");
        let all = targets_for("widgets", false, None, true).into_iter().chain(targets_for("tips", false, None, true));
        let mut expect_delete = 0;
        let mut expect_set = 0;
        for (i, tg) in all.enumerate() {
            let before = (i % 2 == 0).then_some(RegData::Dword(1));
            if before.is_some() { expect_set += 1 } else { expect_delete += 1 }
            assert!(b.record_registry(tg.path, tg.name, before.as_ref()));
            // A second change never overwrites the original.
            assert!(!b.record_registry(tg.path, tg.name, Some(&tg.new)));
        }
        let steps = b.undo_steps();
        use crate::backup::UndoStep;
        let sets = steps.iter().filter(|s| matches!(s, UndoStep::SetRegistry { data: RegData::Dword(1), .. })).count();
        let deletes = steps.iter().filter(|s| matches!(s, UndoStep::DeleteRegistry { .. })).count();
        assert_eq!((sets, deletes), (expect_set, expect_delete));
        assert!(steps.iter().any(|s| matches!(s, UndoStep::DeleteRegistry { name, .. } | UndoStep::SetRegistry { name, .. } if name == "DisableSearchBoxSuggestions")));
    }

    #[test]
    fn restart_flags() {
        assert_eq!(restart_for("hags"), Some("Restart your PC"));
        assert_eq!(restart_for("mouse"), None);
        assert_eq!(restart_for("widgets"), Some("Sign out and back in"));
        assert_eq!(restart_for("tips"), None);
        assert_eq!(restart_for("transparency"), None);
        assert_eq!(restart_for("fast-startup"), Some("Next time you shut down"));
        assert_eq!(restart_for("screen-off-battery"), None);
    }

    #[test]
    fn apply_restart_note_only_when_needed() {
        assert_eq!(apply_restart_note::<&str>(&[]), None);
        assert_eq!(apply_restart_note(&["screen-off-battery"]), None);
        assert_eq!(apply_restart_note(&["power", "gamemode", "screen-off-battery"]), None);
        assert_eq!(
            apply_restart_note(&["vfx"]),
            Some("Restart or sign out so every change kicks in.")
        );
        assert_eq!(
            apply_restart_note(&["screen-off-battery", "hags"]),
            Some("Restart or sign out so every change kicks in.")
        );
    }

    #[test]
    fn fast_startup_sets_one_machine_value_and_undo_puts_it_back() {
        let all = targets_for("fast-startup", false, None, true);
        assert_eq!(all, targets_for("fast-startup", false, None, false), "no extra admin-only values");
        assert_eq!(all.len(), 1);
        let tg = &all[0];
        assert_eq!((tg.path, tg.name, &tg.new), (SESSION_POWER, "HiberbootEnabled", &RegData::Dword(FAST_STARTUP_OFF)));
        assert!(all.iter().all(|t| t.path != POWER_CONTROL), "hibernation itself is never changed");

        // The preview shows it as it is now and as it will be.
        let lines = registry_changes(&all, |_, _| Some(RegData::Dword(FAST_STARTUP_ON)));
        assert_eq!(lines[0].place, r"HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Power\HiberbootEnabled");
        assert_eq!((lines[0].now.as_str(), lines[0].new.as_str()), ("1", "0"));
        assert_eq!(registry_changes(&all, |_, _| None)[0].now, "Not set (Windows default)");

        // Backup, then Undo: a saved 1 goes back to 1, a missing value is
        // deleted again, and both are writes Undo is allowed to make.
        use crate::backup::{Backup, UndoStep};
        for before in [Some(RegData::Dword(FAST_STARTUP_ON)), None] {
            let mut b = Backup::new("PC");
            assert!(b.record_registry(tg.path, tg.name, before.as_ref()));
            assert!(!b.record_registry(tg.path, tg.name, Some(&tg.new)), "the original is never overwritten");
            let steps = b.undo_steps();
            assert_eq!(steps.len(), 1);
            match (&steps[0], &before) {
                (UndoStep::SetRegistry { path, name, data, .. }, Some(old)) => {
                    assert_eq!((path.as_str(), name.as_str(), data), (tg.path, tg.name, old));
                    assert!(crate::parse::undo_may_write_value(path, name, Some(data)));
                }
                (UndoStep::DeleteRegistry { path, name, .. }, None) => {
                    assert_eq!((path.as_str(), name.as_str()), (tg.path, tg.name));
                    assert!(crate::parse::undo_may_write_value(path, name, None));
                }
                other => panic!("unexpected undo step {other:?}"),
            }
        }
    }

    #[test]
    fn delivery_optimization_sets_sharing_off_and_undo_puts_it_back() {
        let all = targets_for("delivery-opt", false, None, true);
        assert_eq!(all, targets_for("delivery-opt", false, None, false), "no extra admin-only values");
        assert_eq!(all.len(), 2);
        assert_eq!((all[0].path, all[0].name, &all[0].new, all[0].only_if_set), (DO_CONFIG, "DODownloadMode", &RegData::Dword(0), false));
        assert_eq!((all[1].path, all[1].name, &all[1].new, all[1].only_if_set), (DO_SETTINGS, "DownloadMode", &RegData::Dword(0), true));
        assert!(all.iter().all(|t| t.path != DO_POLICY), "the policy is never written");
        assert!(all.iter().all(|t| !t.path.contains("Services")), "no service is touched");
        assert_eq!(restart_for("delivery-opt"), Some("Restart your PC"));

        // Settings' copy shows (and is set) only where Windows keeps one.
        let none = registry_changes(&all, |_, _| None);
        assert_eq!(none.len(), 1);
        assert_eq!(none[0].place, r"HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\DeliveryOptimization\Config\DODownloadMode");
        assert_eq!((none[0].now.as_str(), none[0].new.as_str()), ("Not set (Windows default)", "0"));
        let both = registry_changes(&all, |_, _| Some(RegData::Dword(1)));
        assert_eq!(both.len(), 2);
        assert!(both.iter().all(|l| l.now == "1" && l.new == "0"));
        assert!(applies(&all[0], None) && !applies(&all[1], None) && applies(&all[1], Some(&RegData::Dword(3))));

        // Backup, then Undo: each saved mode goes back, a missing value is
        // deleted again, and Undo may write only Microsoft's modes there.
        use crate::backup::{Backup, UndoStep};
        for tg in &all {
            for before in [Some(RegData::Dword(1)), Some(RegData::Dword(3)), Some(RegData::Dword(99)), None] {
                let mut b = Backup::new("PC");
                assert!(b.record_registry(tg.path, tg.name, before.as_ref()));
                assert!(!b.record_registry(tg.path, tg.name, Some(&tg.new)), "the original is never overwritten");
                let steps = b.undo_steps();
                assert_eq!(steps.len(), 1);
                match (&steps[0], &before) {
                    (UndoStep::SetRegistry { path, name, data, .. }, Some(old)) => {
                        assert_eq!((path.as_str(), name.as_str(), data), (tg.path, tg.name, old));
                        assert!(crate::parse::undo_may_write_value(path, name, Some(data)));
                    }
                    (UndoStep::DeleteRegistry { path, name, .. }, None) => {
                        assert_eq!((path.as_str(), name.as_str()), (tg.path, tg.name));
                        assert!(crate::parse::undo_may_write_value(path, name, None));
                    }
                    other => panic!("unexpected undo step {other:?}"),
                }
            }
        }
    }

    #[test]
    fn hotkey_targets_clear_only_the_shortcut_bit_and_skip_features_in_use() {
        // Windows' usual values: all three, each with only 0x4 gone.
        let all = hotkey_targets([Some(510), Some(126), Some(62)]);
        assert_eq!(all.len(), 3);
        let got: Vec<(&str, &str, RegData)> = all.iter().map(|t| (t.path, t.name, t.new.clone())).collect();
        assert_eq!(
            got,
            [
                (ACCESS_STICKY, "Flags", RegData::Str("506".into())),
                (ACCESS_FILTER, "Flags", RegData::Str("122".into())),
                (ACCESS_TOGGLE, "Flags", RegData::Str("58".into())),
            ]
        );
        // Sticky Keys running, Filter unread, Toggle already off: none set.
        assert!(hotkey_targets([Some(511), None, Some(58)]).is_empty());
        // Only the armed one.
        let one = hotkey_targets([Some(506), Some(126), Some(63)]);
        assert_eq!(one.len(), 1);
        assert_eq!((one[0].path, &one[0].new), (ACCESS_FILTER, &RegData::Str("122".into())));
        assert!(all.iter().all(|t| !t.only_if_set));
        assert!(registry_targets("access-hotkeys", false, None).is_empty(), "built from the live switches, not a fixed list");
        assert_eq!(restart_for("access-hotkeys"), None, "it changes right away");

        // Preview: the saved text now, the new text.
        let lines = registry_changes(&all, |p, _| Some(RegData::Str(if p == ACCESS_STICKY { "510" } else { "126" }.into())));
        assert_eq!(lines[0].place, r"HKCU:\Control Panel\Accessibility\StickyKeys\Flags");
        assert_eq!((lines[0].now.as_str(), lines[0].new.as_str()), ("\"510\"", "\"506\""));

        // Backup, then Undo puts the exact text back.
        use crate::backup::{Backup, UndoStep};
        for tg in &all {
            let mut b = Backup::new("PC");
            assert!(b.record_registry(tg.path, tg.name, Some(&RegData::Str("510".into()))));
            match &b.undo_steps()[0] {
                UndoStep::SetRegistry { path, name, data, .. } => {
                    assert_eq!((path.as_str(), name.as_str(), data), (tg.path, "Flags", &RegData::Str("510".into())));
                    assert!(crate::parse::undo_may_write_value(path, name, Some(data)));
                }
                other => panic!("unexpected undo step {other:?}"),
            }
        }
        let places: Vec<(&str, &str)> = all.iter().map(|t| (t.path, t.name)).collect();
        assert_eq!(places, hotkey_places());
    }

    #[test]
    fn copilot_and_recall_set_your_own_policy_only() {
        for (id, path, name) in [
            ("copilot-off", COPILOT_POLICY_USER, "TurnOffWindowsCopilot"),
            ("recall-off", WINDOWS_AI_POLICY_USER, "DisableAIDataAnalysis"),
        ] {
            let all = targets_for(id, false, None, true);
            assert_eq!(all, targets_for(id, false, None, false));
            assert_eq!(all.len(), 1);
            assert_eq!((all[0].path, all[0].name, &all[0].new), (path, name, &RegData::Dword(1)));
            assert!(all[0].path.starts_with("HKCU:"), "never the PC's policy");
            assert_eq!(restart_for(id), Some("Sign out and back in"));
            let lines = registry_changes(&all, |_, _| None);
            assert_eq!((lines[0].now.as_str(), lines[0].new.as_str()), ("Not set (Windows default)", "1"));

            use crate::backup::{Backup, UndoStep};
            for before in [None, Some(RegData::Dword(0)), Some(RegData::Dword(1))] {
                let mut b = Backup::new("PC");
                assert!(b.record_registry(path, name, before.as_ref()));
                match (&b.undo_steps()[0], &before) {
                    (UndoStep::SetRegistry { path: p, name: n, data, .. }, Some(old)) => {
                        assert_eq!(data, old);
                        assert!(crate::parse::undo_may_write_value(p, n, Some(data)));
                    }
                    (UndoStep::DeleteRegistry { path: p, name: n, .. }, None) => {
                        assert!(crate::parse::undo_may_write_value(p, n, None));
                    }
                    other => panic!("unexpected undo step {other:?}"),
                }
            }
        }
    }

    #[test]
    fn usb_hub_lines_name_each_hub_exactly() {
        let h = crate::usb::HubPower {
            id: r"USB\ROOT_HUB30\4&1".into(),
            name: "USB Root Hub (USB 3.0) on Controller 1".into(),
            controller: Some("Controller 1".into()),
            root: true,
            holds: vec![],
            device_ids: vec![],
            instance: Some(r"USB\ROOT_HUB30\4&1_0".into()),
            state: crate::model::SettingState::On,
            source: String::new(),
        };
        let l = usb_hub_lines(&[h]);
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].setting, "USB Root Hub (USB 3.0) on Controller 1");
        assert_eq!(
            l[0].place,
            r"Device Manager > USB Root Hub (USB 3.0) on Controller 1 > Power Management > Allow the computer to turn off this device to save power (USB\ROOT_HUB30\4&1)"
        );
        assert!(usb_hub_lines(&[]).is_empty());
    }
}
