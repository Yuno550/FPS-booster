//! The Look page: a few Windows appearance settings, each one switch with
//! its own Undo. This file holds the parts that need no Windows: which
//! values each card sets, and what a card shows. The Windows side
//! (src/platform/windows/look.rs) reads the PC, backs up first, makes the
//! change and reads it back.
//!
//! The rules:
//! - Your own account only (HKCU). Never administrator, never HKLM, never a
//!   service, a file, or anything running in the background.
//! - Plain settings Windows already has. They change how Windows looks and
//!   nothing about how games run, so there's nothing for anti-cheat to see.
//! - One card = one setting, backed up first in backup.json, so the card's
//!   Undo and "Undo everything" both put it back.
//!
//! Sources (Dec 13, 2026), the value and what each number means:
//! - Dark mode, AppsUseLightTheme and SystemUsesLightTheme, 0 = dark, 1 = light:
//!   https://www.elevenforum.com/t/change-to-dark-or-light-color-mode-in-windows-11.555/
//! - Taskbar on the left, TaskbarAl, 0 = left, 1 = centre (Windows 11 only):
//!   https://pureinfotech.com/align-taskbar-icons-left-windows-11
//! - Accent colour on Start and the taskbar, ColorPrevalence, 1 = on, 0 = off
//!   (shows only in dark mode):
//!   https://www.elevenforum.com/t/turn-on-or-off-show-accent-color-on-start-menu-and-taskbar-in-windows-11.1148/
//! - Search off the taskbar, SearchboxTaskbarMode, 0 = hidden, 1 = icon only:
//!   https://www.elevenforum.com/t/add-or-remove-search-button-on-taskbar-in-windows-11.1197/
//! - Task view button off the taskbar, ShowTaskViewButton, 0 = hidden, 1 = shown:
//!   https://www.elevenforum.com/t/add-or-remove-task-view-button-on-taskbar-in-windows-11.1037/
//! - File extensions shown, HideFileExt, 0 = shown, 1 = hidden:
//!   https://www.elevenforum.com/t/show-or-hide-file-name-extensions-for-known-file-types-in-windows-11.898/

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::model::FixChange;
use crate::paths::*;

/// The cards, in the order the page shows them.
pub const CARD_IDS: [&str; 6] = [
    "look-dark",
    "look-taskbar-left",
    "look-accent-taskbar",
    "look-search-hide",
    "look-taskview-hide",
    "look-extensions",
];

/// One number TweakHawk sets for a card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LookTarget {
    pub setting: &'static str,
    pub path: &'static str,
    pub name: &'static str,
    pub new: u32,
}

const fn lt(setting: &'static str, path: &'static str, name: &'static str, new: u32) -> LookTarget {
    LookTarget { setting, path, name, new }
}

/// The numbers a card sets. Empty for an id the page doesn't know.
pub fn targets(id: &str) -> Vec<LookTarget> {
    match id {
        "look-dark" => vec![
            lt("Windows mode (Start, taskbar, Settings)", PERSONALIZE, "SystemUsesLightTheme", 0),
            lt("App mode", PERSONALIZE, "AppsUseLightTheme", 0),
        ],
        "look-taskbar-left" => vec![lt("Taskbar alignment (0 = left)", EXPLORER_ADVANCED, "TaskbarAl", 0)],
        "look-accent-taskbar" => vec![lt("Accent colour on Start and the taskbar", PERSONALIZE, "ColorPrevalence", 1)],
        "look-search-hide" => vec![lt("Search on the taskbar (0 = hidden)", SEARCH, "SearchboxTaskbarMode", 0)],
        "look-taskview-hide" => vec![lt("Task view button (0 = hidden)", EXPLORER_ADVANCED, "ShowTaskViewButton", 0)],
        "look-extensions" => vec![lt("Hide file extensions (0 = show them)", EXPLORER_ADVANCED, "HideFileExt", 0)],
        _ => Vec::new(),
    }
}

/// The card's name on the page.
pub fn card_name(id: &str) -> &'static str {
    match id {
        "look-dark" => "Dark mode",
        "look-taskbar-left" => "Taskbar on the left",
        "look-accent-taskbar" => "Accent colour on the taskbar",
        "look-search-hide" => "Hide the search box",
        "look-taskview-hide" => "Hide the Task view button",
        "look-extensions" => "Show file extensions",
        _ => "Look setting",
    }
}

/// The oldest Windows build that has the setting. The taskbar alignment
/// switch is Windows 11 only (build 22000 and newer).
pub fn min_build(id: &str) -> u32 {
    if id == "look-taskbar-left" {
        22000
    } else {
        0
    }
}

/// What the person may need to know after it's set.
pub fn after_note(id: &str) -> &'static str {
    match id {
        "look-dark" => "Open apps may take a moment, or a restart, to switch over.",
        "look-taskbar-left" => "The taskbar moves at once. If it doesn't, sign out and back in.",
        "look-accent-taskbar" => "You only see the colour in dark mode, and it uses the accent colour you chose in Settings.",
        "look-search-hide" | "look-taskview-hide" => "The taskbar updates at once. If it doesn't, sign out and back in.",
        "look-extensions" => "File Explorer shows it the next time a folder window refreshes (press F5).",
        _ => "",
    }
}

/// One card as the page shows it.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct LookCard {
    pub id: String,
    /// "on" (already set this way), "off" (Windows' own look), "unsupported"
    /// (this Windows doesn't have it) or "unknown" (couldn't be read).
    pub state: String,
    /// One line: what's set now, in words.
    pub detail: String,
    /// TweakHawk set it, so the card's Undo has something to put back.
    pub ours: bool,
    /// "What will this change?": each value as it is now and as it will be.
    #[cfg_attr(feature = "serde", serde(default))]
    pub changes: Vec<FixChange>,
}

#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct LookReport {
    pub cards: Vec<LookCard>,
}

#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct LookResult {
    pub changed: bool,
    pub note: String,
    pub report: LookReport,
}

/// What a card shows, from the values as they read now (`reads`, in the
/// order of `targets`). `problem` is why a value couldn't be read.
pub fn card(id: &str, reads: &[Option<u32>], build: u32, ours: bool, problem: Option<&str>, changes: Vec<FixChange>) -> LookCard {
    let make = |state: &str, detail: String| LookCard { id: id.into(), state: state.into(), detail, ours, changes: changes.clone() };
    if build > 0 && build < min_build(id) {
        return make("unsupported", "This Windows doesn't have this setting. It needs Windows 11.".into());
    }
    if let Some(why) = problem {
        return make("unknown", format!("Couldn't read it: {why}"));
    }
    let t = targets(id);
    let on = !t.is_empty() && t.iter().zip(reads).all(|(tg, r)| *r == Some(tg.new));
    if on {
        make("on", "Set.".into())
    } else {
        make("off", "Windows' own look.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_card_has_targets_in_a_safe_place() {
        for id in CARD_IDS {
            let t = targets(id);
            assert!(!t.is_empty(), "{id} sets something");
            for tg in t {
                assert!(tg.path.starts_with(r"HKCU:\"), "{id} stays in your own account");
                assert!(tg.new <= 1, "{id} sets a plain 0 or 1");
            }
            assert_ne!(card_name(id), "Look setting");
        }
        assert!(targets("gamemode").is_empty());
    }

    #[test]
    fn a_card_is_on_only_when_every_value_matches() {
        let c = |reads: &[Option<u32>]| card("look-dark", reads, 26100, false, None, vec![]).state;
        assert_eq!(c(&[Some(0), Some(0)]), "on");
        assert_eq!(c(&[Some(0), Some(1)]), "off");
        assert_eq!(c(&[None, None]), "off");
    }

    #[test]
    fn taskbar_alignment_needs_windows_11() {
        assert_eq!(card("look-taskbar-left", &[None], 19045, false, None, vec![]).state, "unsupported");
        assert_eq!(card("look-taskbar-left", &[None], 26100, false, None, vec![]).state, "off");
        assert_eq!(card("look-taskbar-left", &[Some(0)], 26100, true, None, vec![]).state, "on");
        // An unread build never blocks a card.
        assert_eq!(card("look-taskbar-left", &[None], 0, false, None, vec![]).state, "off");
    }

    #[test]
    fn an_unreadable_value_is_unknown() {
        assert_eq!(card("look-search-hide", &[None], 26100, false, Some("access denied"), vec![]).state, "unknown");
    }
}
