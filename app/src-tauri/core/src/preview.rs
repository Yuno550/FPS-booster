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
}

fn t(setting: &'static str, path: &'static str, name: &'static str, new: RegData) -> RegTarget {
    RegTarget { setting, path, name, new }
}

/// HwSchMode: 2 = hardware-accelerated GPU scheduling on, 1 = off.
pub const HAGS_ON: u32 = 2;
pub const HAGS_OFF: u32 = 1;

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
        "hags" => match hags_target(hags_now) {
            Some(new) => vec![t("Hardware-accelerated GPU scheduling", GRAPHICS, "HwSchMode", Dword(new))],
            None => vec![],
        },
        _ => vec![],
    }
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
        .map(|tg| {
            let now = read(tg.path, tg.name);
            FixChange {
                setting: tg.setting.into(),
                place: format!("{}\\{}", tg.path, tg.name),
                now: value_text(now.as_ref()),
                new: if now.as_ref() == Some(&tg.new) {
                    format!("{} (already)", value_text(Some(&tg.new)))
                } else {
                    value_text(Some(&tg.new))
                },
            }
        })
        .collect()
}

/// Adds the registry lines to each fix that has them. Lines the fix list
/// already made (the power plan, startup apps) stay first.
pub fn fill_registry(fixes: &mut [Fix], x3d: bool, hags_now: Option<u32>, read: impl Fn(&str, &str) -> Option<RegData>) {
    for f in fixes.iter_mut().filter(|f| !f.info_only) {
        let targets = registry_targets(&f.id, x3d, hags_now);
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
        "startup" => Some("Next time Windows starts"),
        "hags" => Some("Restart your PC"),
        _ => None,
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
    fn restart_flags() {
        assert_eq!(restart_for("hags"), Some("Restart your PC"));
        assert_eq!(restart_for("mouse"), None);
        assert_eq!(restart_for("transparency"), None);
    }
}
