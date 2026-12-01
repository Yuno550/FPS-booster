//! "Calm background apps": while Game mode is on, browsers, launchers,
//! cloud sync apps and RGB suites run in Windows' efficiency mode, so the game gets the CPU
//! first. Ported from the way AltHarbor calms Roblox clients.
//!
//! Efficiency mode is what Task Manager's leaf button does: EcoQoS plus a
//! lower priority. Microsoft measured 14% to 76% faster foreground response
//! with it on a busy PC:
//! https://devblogs.microsoft.com/performance-diagnostics/reduce-process-interference-with-task-manager-efficiency-mode/
//!
//! TweakHawk also gives those apps a very low memory priority, so when RAM
//! runs short Windows pages them out before the game. When RAM is already
//! tight as Game mode turns on, it trims their memory once. Never on a timer:
//! cleaners that empty memory every few seconds cause stutter.
//!
//! Every original value is saved before the change and put back when Game
//! mode turns off. This file holds the parts that need no Windows.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// The programs that get calmed, by file name. Chat, voice, music, capture
/// and anti-cheat programs are never on it: they need to keep up in real
/// time. Steam itself (steam.exe) isn't either, only its web pages. In-game
/// overlays (Discord, Overwolf, Steam's) never are: they draw inside the
/// game, so slowing them would make the overlay lag.
pub const CALM_APPS: &[&str] = &[
    // Browsers
    "chrome.exe",
    "msedge.exe",
    "firefox.exe",
    "brave.exe",
    "opera.exe",
    "vivaldi.exe",
    // Launchers when a game is already running
    "steamwebhelper.exe",
    "epicgameslauncher.exe",
    "epicwebhelper.exe",
    "battle.net.exe",
    "eadesktop.exe",
    "upc.exe",
    "galaxyclient.exe",
    // Cloud sync
    "onedrive.exe",
    "dropbox.exe",
    "googledrivefs.exe",
    // RGB and device suites: their lighting keeps running at low priority.
    "icue.exe",
    "armourycrate.exe",
    "lghub.exe",
    "steelseriesgg.exe",
    "signalrgb.exe",
    "nzxt cam.exe",
];

pub fn is_calm_app(name: &str) -> bool {
    CALM_APPS.iter().any(|a| a.eq_ignore_ascii_case(name))
}

/// The browsers on the list. They're only calmed when a game profile turned
/// Game mode on, because then TweakHawk knows the game isn't in a browser.
/// From the Home switch, someone may be about to play a browser game.
pub const BROWSERS: &[&str] = &["chrome.exe", "msedge.exe", "firefox.exe", "brave.exe", "opera.exe", "vivaldi.exe"];

pub fn is_browser(name: &str) -> bool {
    BROWSERS.iter().any(|a| a.eq_ignore_ascii_case(name))
}

/// Whether to calm a program, by file name. `game` is the game profile's
/// program when a profile turned Game mode on, and None from the Home switch.
pub fn should_calm(name: &str, game: Option<&str>) -> bool {
    match game {
        Some(g) => is_calm_app(name) && !name.eq_ignore_ascii_case(g),
        None => is_calm_app(name) && !is_browser(name),
    }
}

/// One calmed program and its values from before, so they can be put back.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct CalmedProcess {
    pub pid: u32,
    /// When it started (Windows FILETIME), so a new program that got the
    /// same id later is never touched.
    pub started: u64,
    pub exe: String,
    /// Priority class before (NORMAL_PRIORITY_CLASS is 0x20).
    pub priority: u32,
    /// Memory priority before (5 is normal).
    pub memory_priority: u32,
    /// Efficiency (EcoQoS) masks before: control and state. None when this
    /// Windows can't read them, and then they aren't changed.
    pub throttle: Option<(u32, u32)>,
}

/// What calm.json holds while Game mode is on.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct CalmState {
    pub processes: Vec<CalmedProcess>,
}

impl CalmState {
    /// Whether this exact program is saved: the same id AND the same start
    /// time. An id alone isn't enough, as Windows reuses ids once a program
    /// closes.
    pub fn has(&self, pid: u32, started: u64) -> bool {
        self.processes.iter().any(|p| p.pid == pid && p.started == started)
    }

    /// Forgets one saved program, by id and start time.
    pub fn forget(&mut self, pid: u32, started: u64) {
        self.processes.retain(|p| !(p.pid == pid && p.started == started));
    }
}

/// Trim once only when RAM is tight: under a quarter free, or under 2 GB.
/// With room to spare, trimming only makes those apps slow to come back.
pub fn should_trim(total: u64, available: u64) -> bool {
    const TWO_GB: u64 = 2 * 1024 * 1024 * 1024;
    total > 0 && (available < total / 4 || available < TWO_GB)
}

/// Less than this freed isn't worth a mention.
pub const FREED_WORTH_SAYING: u64 = 100 * 1024 * 1024;

/// The sentence for Home, after the power plan's.
pub fn note(calmed: usize, freed: u64) -> String {
    if calmed == 0 {
        return String::new();
    }
    let apps = if calmed == 1 { "1 background app runs".to_string() } else { format!("{calmed} background apps run") };
    let mut s = format!("{apps} in efficiency mode.");
    if freed >= FREED_WORTH_SAYING {
        s.push_str(&format!(" Freed {:.1} GB of RAM.", freed as f64 / 1_073_741_824.0));
    }
    s
}

/// The sentence for Home when Game mode turns off, after the power plan's.
pub fn note_off(restored: usize) -> String {
    match restored {
        0 => String::new(),
        1 => "1 background app is back to normal.".into(),
        n => format!("{n} background apps are back to normal."),
    }
}

/// Puts two Home sentences together, skipping an empty one.
pub fn join_notes(a: &str, b: &str) -> String {
    match (a.trim().is_empty(), b.trim().is_empty()) {
        (true, _) => b.trim().to_string(),
        (_, true) => a.trim().to_string(),
        _ => format!("{} {}", a.trim(), b.trim()),
    }
}

/// Reads `fsutil behavior query DisableDeleteNotify`. Some(true) means TRIM
/// is on for NTFS. The NTFS line wins; older Windows prints one line with
/// no file system name.
pub fn trim_on(fsutil: &str) -> Option<bool> {
    let value = |line: &str| -> Option<u32> {
        let (_, rest) = line.split_once('=')?;
        rest.split_whitespace().next()?.parse().ok()
    };
    let lines: Vec<&str> = fsutil.lines().filter(|l| l.to_ascii_lowercase().contains("disabledeletenotify")).collect();
    let pick = lines
        .iter()
        .find(|l| l.trim_start().to_ascii_uppercase().starts_with("NTFS"))
        .or_else(|| lines.iter().find(|l| !l.to_ascii_uppercase().contains("REFS")))?;
    match value(pick)? {
        0 => Some(true),
        1 => Some(false),
        _ => None,
    }
}

/// Whether Home should offer to put Game mode's changes back at start.
/// TweakHawk leaves a mark holding its process id while it runs and removes
/// it when it closes normally. A mark from another run that isn't running
/// any more means that run ended without closing (a crash, a power cut,
/// Task Manager). Only then, and only while Game mode is still on, is there
/// something to put back. `still_running`: the mark's process is a
/// TweakHawk running now, like a second window.
pub fn needs_recovery(mark: Option<u32>, own_pid: u32, still_running: bool, game_mode_on: bool) -> bool {
    mark.is_some_and(|pid| pid != own_pid) && !still_running && game_mode_on
}

/// The priority to put back on an app. calm.json can be edited by any
/// program you run, so only the four everyday levels are used (Idle, Below
/// normal, Normal, Above normal). High and Realtime, or anything unknown,
/// put back Normal: Realtime can freeze the whole PC.
pub fn priority_to_put_back(saved: u32) -> u32 {
    const NORMAL: u32 = 0x20;
    match saved {
        0x40 | 0x4000 | NORMAL | 0x8000 => saved,
        _ => NORMAL,
    }
}

/// The memory priority to put back: 1 (very low) to 5 (normal), else 5.
pub fn memory_priority_to_put_back(saved: u32) -> u32 {
    if (1..=5).contains(&saved) {
        saved
    } else {
        5
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn put_back_never_raises_an_app_above_normal_plus() {
        use super::{memory_priority_to_put_back as mem, priority_to_put_back as pri};
        assert_eq!(pri(0x20), 0x20);
        assert_eq!(pri(0x8000), 0x8000, "Above normal is allowed");
        assert_eq!(pri(0x40), 0x40);
        assert_eq!(pri(0x100), 0x20, "Realtime becomes Normal");
        assert_eq!(pri(0x80), 0x20, "High becomes Normal");
        assert_eq!(pri(7), 0x20);
        assert_eq!(mem(3), 3);
        assert_eq!(mem(0), 5);
        assert_eq!(mem(99), 5);
    }


    #[test]
    fn recovery_only_after_an_unclean_exit_in_game_mode() {
        assert!(needs_recovery(Some(10), 20, false, true));
        assert!(!needs_recovery(None, 20, false, true), "closed normally");
        assert!(!needs_recovery(Some(20), 20, false, true), "our own mark");
        assert!(!needs_recovery(Some(10), 20, true, true), "another window is open");
        assert!(!needs_recovery(Some(10), 20, false, false), "nothing left to put back");
    }

    use super::*;

    fn calmed(pid: u32, started: u64) -> CalmedProcess {
        CalmedProcess {
            pid,
            started,
            exe: "chrome.exe".into(),
            priority: 0x20,
            memory_priority: 5,
            throttle: None,
        }
    }

    #[test]
    fn a_reused_id_is_a_different_program() {
        let mut state = CalmState {
            processes: vec![calmed(100, 1), calmed(200, 2)],
        };
        assert!(state.has(100, 1));
        assert!(!state.has(100, 9), "same id, started later: another program");
        state.forget(100, 9);
        assert_eq!(state.processes.len(), 2, "forgetting the other one leaves this one");
        state.forget(100, 1);
        assert_eq!(state.processes, [calmed(200, 2)]);
    }

    #[test]
    fn only_known_background_apps() {
        assert!(is_calm_app("Chrome.exe"));
        assert!(is_calm_app("ONEDRIVE.EXE"));
        assert!(is_calm_app("iCUE.exe") && is_calm_app("lghub.exe"));
        for never in [
            "discord.exe",
            "spotify.exe",
            "obs64.exe",
            "steam.exe",
            "explorer.exe",
            "dwm.exe",
            "svchost.exe",
            "frameforge.exe",
            "tweakhawk.exe",
            "overwolf.exe",
            "gameoverlayui.exe",
            "rtss.exe",
            "nvidia overlay.exe",
            "gamebar.exe",
        ] {
            assert!(!is_calm_app(never), "{never}");
        }
        assert!(CALM_APPS.iter().all(|a| *a == a.to_lowercase()));
    }

    #[test]
    fn browsers_only_with_a_game_profile() {
        assert!(BROWSERS.iter().all(|b| is_calm_app(b)));
        assert!(!should_calm("chrome.exe", None));
        assert!(should_calm("onedrive.exe", None));
        assert!(should_calm("Chrome.exe", Some("cs2.exe")));
        assert!(!should_calm("chrome.exe", Some("Chrome.exe")), "a browser game's own browser");
        assert!(!should_calm("discord.exe", Some("cs2.exe")));
    }

    #[test]
    fn trims_only_when_ram_is_tight() {
        let gb = 1024 * 1024 * 1024u64;
        assert!(!should_trim(16 * gb, 8 * gb));
        assert!(should_trim(16 * gb, 3 * gb));
        assert!(should_trim(8 * gb, gb));
        assert!(!should_trim(64 * gb, 17 * gb));
        assert!(should_trim(64 * gb, gb));
        assert!(!should_trim(0, 0));
    }

    #[test]
    fn notes() {
        assert_eq!(note(0, 5_000_000_000), "");
        assert_eq!(note(1, 0), "1 background app runs in efficiency mode.");
        assert_eq!(note(4, 50 * 1024 * 1024), "4 background apps run in efficiency mode.");
        assert_eq!(note(4, 1_288_490_189), "4 background apps run in efficiency mode. Freed 1.2 GB of RAM.");
    }

    #[test]
    fn notes_when_game_mode_turns_off() {
        assert_eq!(note_off(0), "");
        assert_eq!(note_off(1), "1 background app is back to normal.");
        assert_eq!(note_off(14), "14 background apps are back to normal.");
        assert_eq!(join_notes("Back to Balanced.", &note_off(3)), "Back to Balanced. 3 background apps are back to normal.");
        assert_eq!(join_notes("", &note_off(3)), "3 background apps are back to normal.");
        assert_eq!(join_notes("Back to Balanced.", ""), "Back to Balanced.");
    }

    #[test]
    fn overlays_are_never_calmed() {
        for overlay in crate::noise::OVERLAYS {
            assert!(!is_calm_app(&format!("{overlay}.exe")), "{overlay}");
        }
    }

    #[test]
    fn reads_fsutil() {
        let on = "NTFS DisableDeleteNotify = 0  (Allows TRIM operations to be sent to the storage device)\r\nReFS DisableDeleteNotify = 1  (Disallows TRIM operations)\r\n";
        assert_eq!(trim_on(on), Some(true));
        let off = "NTFS DisableDeleteNotify = 1  (Disallows TRIM operations to be sent to the storage device)\nReFS DisableDeleteNotify = 0\n";
        assert_eq!(trim_on(off), Some(false));
        assert_eq!(trim_on("DisableDeleteNotify = 0\n"), Some(true));
        assert_eq!(trim_on("ReFS DisableDeleteNotify = 0\n"), None);
        assert_eq!(trim_on("NTFS DisableDeleteNotify is not currently set\n"), None);
        assert_eq!(trim_on("Error: Access is denied."), None);
    }
}
