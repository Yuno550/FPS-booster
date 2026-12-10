//! "Game overlays": which in-game overlays are on right now, and whether
//! two or more are stacked on top of each other.
//!
//! Only reads. Steam's switch comes from its own per-account settings file
//! (`localconfig.vdf`); the others from the apps running now. TweakHawk
//! never blocks, renames, locks or hooks an overlay's files, never touches a
//! game's or launcher's program files, and never closes an app, so online
//! anti-cheat has nothing to object to. It only says where each overlay's
//! own switch is.

use crate::library::{vdf_tokens_capped, Token};
use crate::model::{Check, OverlayFiles, OverlayFinding, SettingState, Status};
use crate::noise::bare;
use crate::state::Verdict;

/// Largest settings file read. Steam's localconfig.vdf holds a little for
/// every game you own, so it can run to a few MB; anything bigger is
/// skipped as Unknown.
pub const MAX_CONFIG_BYTES: usize = 8 << 20;
/// At most this many Steam accounts on one PC are read.
pub const MAX_STEAM_ACCOUNTS: usize = 32;

pub const AREA: &str = "Game overlays";
pub const RGB_AREA: &str = "RGB and device apps";
/// How the Game overlays row was checked.
pub const SOURCE: &str = "Read from Steam's settings file and the apps running now";
const FROM_STEAM: &str = "Read from Steam's own settings file";
const SEEN_RUNNING: &str = "Seen running now";

/// Said whenever an overlay is named: why TweakHawk only points the way.
pub const SAFE_NOTE: &str =
    "TweakHawk never blocks, renames or changes overlay files and never closes apps, so online anti-cheat stays safe.";

/// One overlay TweakHawk knows how to spot.
pub struct Overlay {
    pub id: &'static str,
    pub name: &'static str,
    /// Its programs, lower case without ".exe". For Steam these run only
    /// while the overlay is up in a game; for Discord this is just the app.
    pub exes: &'static [&'static str],
    /// Where its own switch is.
    pub toggle: &'static str,
}

pub const KNOWN: [Overlay; 6] = [
    Overlay {
        id: "steam",
        name: "Steam overlay",
        exes: &["gameoverlayui", "gameoverlayui64"],
        toggle: "Steam > Settings > In game > Enable the Steam Overlay while in-game",
    },
    Overlay {
        id: "discord",
        name: "Discord overlay",
        exes: &["discord"],
        toggle: "Discord > User Settings > Game Overlay > Enable in-game overlay",
    },
    Overlay {
        id: "nvidia",
        name: "NVIDIA overlay",
        exes: &["nvidia overlay"],
        toggle: "NVIDIA App > Settings > Features > NVIDIA Overlay (GeForce Experience: Settings > General > In-Game Overlay)",
    },
    Overlay {
        id: "amd",
        name: "AMD overlay",
        exes: &["amdow"],
        toggle: "AMD Software > Settings > Preferences > In-Game Overlay",
    },
    Overlay {
        id: "overwolf",
        name: "Overwolf",
        exes: &["overwolf"],
        toggle: "Overwolf > Settings > Overlay & Hotkeys, then turn off each game's overlay",
    },
    Overlay {
        id: "rtss",
        name: "RivaTuner (RTSS)",
        exes: &["rtss"],
        toggle: "RivaTuner Statistics Server (tray icon) > Show On-Screen Display: Off",
    },
];

/// Steam's "EnableGameOverlay" in one localconfig.vdf: Some(true) for "1",
/// Some(false) for "0", None when Steam hasn't saved it. Err when the file
/// is too big or broken.
pub fn steam_flag(vdf: &str) -> Result<Option<bool>, String> {
    if vdf.len() > MAX_CONFIG_BYTES {
        return Err("Steam's settings file is too big to read".into());
    }
    let Some(tokens) = vdf_tokens_capped(vdf, MAX_CONFIG_BYTES) else {
        return Err("Steam's settings file couldn't be read".into());
    };
    for pair in tokens.windows(2) {
        if let [Token::Text(k), Token::Text(v)] = pair {
            if k.eq_ignore_ascii_case("EnableGameOverlay") {
                return Ok(match v.trim() {
                    "1" => Some(true),
                    "0" => Some(false),
                    _ => None,
                });
            }
        }
    }
    Ok(None)
}

fn finding(o: &Overlay, v: Verdict) -> OverlayFinding {
    OverlayFinding {
        id: o.id.into(),
        name: o.name.into(),
        state: v.state,
        source: v.source,
        toggle: o.toggle.into(),
    }
}

/// Steam's switch from every account's settings file. On when any account
/// has it on. Off only when every account read has it saved off: an account
/// that never saved it (Steam's default is on), a file that couldn't be
/// read, or accounts past the limit make it Unknown.
fn steam_from_files(files: &OverlayFiles) -> Verdict {
    let mut saved_off = false;
    let mut not_saved = false;
    let mut error = None;
    for read in files.steam_configs.iter().take(MAX_STEAM_ACCOUNTS) {
        match read.as_ref().map_err(String::clone).and_then(|t| steam_flag(t)) {
            Ok(Some(true)) => return Verdict::on(FROM_STEAM),
            Ok(Some(false)) => saved_off = true,
            Ok(None) => not_saved = true,
            Err(e) => {
                error.get_or_insert(e);
            }
        }
    }
    if files.steam_configs.len() > MAX_STEAM_ACCOUNTS {
        error.get_or_insert_with(|| format!("this PC has more than {MAX_STEAM_ACCOUNTS} Steam accounts, so not all were read"));
    }
    match (saved_off, not_saved, error) {
        (true, false, None) => Verdict::off(FROM_STEAM),
        (_, _, Some(e)) => Verdict::unknown(format!("Couldn't verify: {e}"), FROM_STEAM),
        (true, true, None) => {
            Verdict::unknown("Couldn't verify: some Steam accounts on this PC haven't saved this switch", FROM_STEAM)
        }
        (false, _, None) => Verdict::unknown("Couldn't verify: Steam hasn't saved this switch", FROM_STEAM),
    }
}

/// Every overlay found on this PC, in `KNOWN` order. `running` is the
/// programs running now (any case, with or without ".exe"), or None when
/// that list couldn't be read. An overlay that isn't installed or running
/// isn't listed.
pub fn find(files: &OverlayFiles, running: Option<&[String]>) -> Vec<OverlayFinding> {
    let names: Vec<String> = running.unwrap_or_default().iter().map(|n| bare(n)).collect();
    let is_running = |exes: &[&str]| exes.iter().any(|e| names.iter().any(|n| n == e));
    let mut out = Vec::new();
    for o in &KNOWN {
        let up = is_running(o.exes);
        let v = match o.id {
            "steam" if up => Verdict::on(SEEN_RUNNING),
            "steam" if files.steam_installed || is_running(&["steam"]) => steam_from_files(files),
            "discord" if up => Verdict::unknown(
                "Couldn't verify: Discord keeps this switch inside its own app, which TweakHawk doesn't read",
                SEEN_RUNNING,
            ),
            _ if up => Verdict::on(SEEN_RUNNING),
            _ => continue,
        };
        out.push(finding(o, v));
    }
    out
}

/// How many overlays are on at once.
pub fn stacked(found: &[OverlayFinding]) -> usize {
    found.iter().filter(|f| f.state == SettingState::On).count()
}

fn names(found: &[OverlayFinding], want: impl Fn(&SettingState) -> bool) -> Vec<&OverlayFinding> {
    found.iter().filter(|f| want(&f.state)).collect()
}

fn paths(list: &[&OverlayFinding]) -> String {
    list.iter().map(|f| format!("{}: {}.", f.name, f.toggle)).collect::<Vec<_>>().join(" ")
}

fn joined(list: &[&OverlayFinding]) -> String {
    list.iter().map(|f| f.name.as_str()).collect::<Vec<_>>().join(", ")
}

/// The "Game overlays" row. Good for 0 or 1 on, Warn (no points off, since
/// TweakHawk has nothing to fix) for 2 or more. Unknown when nothing could
/// be read at all.
pub fn row(found: &[OverlayFinding], processes_read: bool) -> Check {
    let on = names(found, |s| *s == SettingState::On);
    // Without the running apps, NVIDIA, AMD, Overwolf and RTSS weren't
    // checked, so "None on" can't be said, and "One on" says so.
    if !processes_read && on.is_empty() {
        return Check::unknown(AREA, &Verdict::unknown("Couldn't verify: the list of running apps couldn't be read", SOURCE));
    }
    let unclear = names(found, |s| matches!(s, SettingState::Unknown { .. }));
    let mut unclear_note = if unclear.is_empty() { String::new() } else { format!(". Couldn't tell for: {}", joined(&unclear)) };
    if !processes_read {
        unclear_note.push_str(". The running apps couldn't be read, so the others weren't checked");
    }
    let check = if on.len() >= 2 {
        let mut tip = format!(
            "Each overlay hooks into the game to draw on top of it, and stacking them can hurt your 1% lows. Turn off the ones you don't use in their own settings. {}",
            paths(&on)
        );
        if !unclear.is_empty() {
            tip.push_str(&format!(" Check this one too: {}", paths(&unclear)));
        }
        tip.push(' ');
        tip.push_str(SAFE_NOTE);
        Check::new(AREA, Status::Warn, format!("{} stacked: {}{unclear_note}", on.len(), joined(&on)), 0, tip)
    } else {
        let detail = match on.first() {
            Some(f) => format!("One on: {}{unclear_note}", f.name),
            None => format!("None on{unclear_note}"),
        };
        let shown: Vec<&OverlayFinding> = on.iter().chain(unclear.iter()).copied().collect();
        let tip = if shown.is_empty() {
            String::new()
        } else {
            format!("Not stacked. If you don't use it, turn it off in its own settings. {} {SAFE_NOTE}", paths(&shown))
        };
        Check::new(AREA, Status::Good, detail, 0, tip)
    };
    check.from_source(SOURCE)
}

/// The "RGB and device apps" row, only when 2 or more suites run at once.
pub fn rgb_row(running: &[String]) -> Option<Check> {
    if running.len() < 2 {
        return None;
    }
    Some(Check::new(
        RGB_AREA,
        Status::Info,
        format!("{} running at once: {}", running.len(), running.join(", ")),
        0,
        "TweakHawk never closes these. Game mode lowers the priority of the common ones while you play, and your lighting and fans keep working.",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steam_file(value: &str) -> String {
        format!("\"UserLocalConfigStore\"\n{{\n\t\"system\"\n\t{{\n\t\t\"EnableGameOverlay\"\t\t\"{value}\"\n\t}}\n}}\n")
    }

    fn files(configs: Vec<Result<String, String>>) -> OverlayFiles {
        OverlayFiles { steam_installed: true, steam_configs: configs }
    }

    fn run(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| n.to_string()).collect()
    }

    fn state_of<'a>(found: &'a [OverlayFinding], id: &str) -> &'a SettingState {
        &found.iter().find(|f| f.id == id).unwrap_or_else(|| panic!("{id} not found")).state
    }

    #[test]
    fn steam_flag_reads_on_off_and_missing() {
        assert_eq!(steam_flag(&steam_file("1")), Ok(Some(true)));
        assert_eq!(steam_flag(&steam_file("0")), Ok(Some(false)));
        assert_eq!(steam_flag(&steam_file("yes")), Ok(None));
        assert_eq!(steam_flag("\"UserLocalConfigStore\" { \"friends\" { \"x\" \"1\" } }"), Ok(None));
        // Any case, and a key that holds a block isn't the switch.
        assert_eq!(steam_flag("\"a\" { \"enablegameoverlay\" { } \"EnableGameOverlay\" \"0\" }"), Ok(Some(false)));
    }

    #[test]
    fn steam_flag_refuses_broken_and_oversized_files() {
        assert!(steam_flag("\"UserLocalConfigStore\" { \"EnableGameOverlay\" \"1").is_err(), "cut off mid-string");
        assert!(steam_flag("not a vdf file at all").is_err());
        let big = format!("\"a\" {{ \"pad\" \"{}\" }}", "x".repeat(10));
        assert!(steam_flag(&big).is_ok());
        let huge = " ".repeat(MAX_CONFIG_BYTES + 1);
        assert_eq!(steam_flag(&huge), Err("Steam's settings file is too big to read".into()));
        // Steam keeps long JSON text in some values: a long string is fine.
        let long = format!("\"a\" {{ \"json\" \"{}\" \"EnableGameOverlay\" \"0\" }}", "x".repeat(50_000));
        assert_eq!(steam_flag(&long), Ok(Some(false)));
    }

    #[test]
    fn steam_from_its_settings_file() {
        let found = find(&files(vec![Ok(steam_file("1"))]), Some(&[]));
        assert_eq!(state_of(&found, "steam"), &SettingState::On);
        assert_eq!(found[0].source, FROM_STEAM);
        let found = find(&files(vec![Ok(steam_file("0"))]), Some(&[]));
        assert_eq!(state_of(&found, "steam"), &SettingState::Off);
        // Two accounts: on in either means on.
        let found = find(&files(vec![Ok(steam_file("0")), Ok(steam_file("1"))]), Some(&[]));
        assert_eq!(state_of(&found, "steam"), &SettingState::On);
        // Not saved, or the file couldn't be read: Unknown, never Off.
        let found = find(&files(vec![Ok("\"UserLocalConfigStore\" { }".into())]), Some(&[]));
        assert!(matches!(state_of(&found, "steam"), SettingState::Unknown { .. }));
        let found = find(&files(vec![Err("it's a link, so it wasn't read".into())]), Some(&[]));
        match state_of(&found, "steam") {
            SettingState::Unknown { reason } => assert!(reason.contains("it's a link"), "{reason}"),
            other => panic!("{other:?}"),
        }
        // Off only when every account says off: a broken file, or an account
        // that never saved it (Steam's default is on), makes it Unknown.
        let found = find(&files(vec![Err("too big".into()), Ok(steam_file("0"))]), Some(&[]));
        assert!(matches!(state_of(&found, "steam"), SettingState::Unknown { .. }));
        let found = find(&files(vec![Ok(steam_file("0")), Ok("\"UserLocalConfigStore\" { }".into())]), Some(&[]));
        match state_of(&found, "steam") {
            SettingState::Unknown { reason } => assert!(reason.contains("some Steam accounts"), "{reason}"),
            other => panic!("{other:?}"),
        }
        let found = find(&files(vec![Ok(steam_file("0")), Ok(steam_file("0"))]), Some(&[]));
        assert_eq!(state_of(&found, "steam"), &SettingState::Off);
    }

    #[test]
    fn steam_overlay_running_wins_and_no_steam_means_no_row() {
        let found = find(&files(vec![Ok(steam_file("0"))]), Some(&run(&["GameOverlayUI64.exe"])));
        assert_eq!(state_of(&found, "steam"), &SettingState::On);
        assert_eq!(found[0].source, SEEN_RUNNING);
        let found = find(&OverlayFiles::default(), Some(&run(&["chrome.exe"])));
        assert!(found.is_empty());
        // Steam running but its folder not found: shown as Unknown.
        let found = find(&OverlayFiles::default(), Some(&run(&["steam.exe"])));
        assert!(matches!(state_of(&found, "steam"), SettingState::Unknown { .. }));
    }

    #[test]
    fn only_the_accounts_cap_is_read() {
        let mut configs: Vec<Result<String, String>> = (0..MAX_STEAM_ACCOUNTS).map(|_| Ok(steam_file("0"))).collect();
        configs.push(Ok(steam_file("1")));
        let found = find(&files(configs), Some(&[]));
        match state_of(&found, "steam") {
            SettingState::Unknown { reason } => assert!(reason.contains("not all were read"), "{reason}"),
            other => panic!("the account past the cap isn't read, so it can't be Off: {other:?}"),
        }
    }

    #[test]
    fn process_overlays_and_discord() {
        let found = find(
            &OverlayFiles::default(),
            Some(&run(&["NVIDIA Overlay.exe", "amdow.exe", "Overwolf.exe", "RTSS.exe", "Discord.exe", "Discord.exe"])),
        );
        let ids: Vec<&str> = found.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(ids, ["discord", "nvidia", "amd", "overwolf", "rtss"]);
        for id in ["nvidia", "amd", "overwolf", "rtss"] {
            assert_eq!(state_of(&found, id), &SettingState::On, "{id}");
        }
        // Discord running doesn't say whether its overlay is on.
        assert!(matches!(state_of(&found, "discord"), SettingState::Unknown { .. }));
        assert_eq!(stacked(&found), 4);
        assert!(found.iter().all(|f| !f.toggle.is_empty() && !f.source.is_empty()));
    }

    #[test]
    fn stacked_counts_only_overlays_that_are_on() {
        let found = find(&files(vec![Ok(steam_file("0"))]), Some(&run(&["Discord.exe", "rtss.exe"])));
        assert_eq!(stacked(&found), 1, "Steam off, Discord unclear, RTSS on");
        assert_eq!(stacked(&[]), 0);
    }

    #[test]
    fn row_is_good_for_none_or_one() {
        let c = row(&[], true);
        assert_eq!((c.area.as_str(), c.status, c.penalty, c.detail.as_str()), (AREA, Status::Good, 0, "None on"));
        assert_eq!(c.tip, None);
        assert_eq!(c.source.as_deref(), Some(SOURCE));

        let found = find(&files(vec![Ok(steam_file("1"))]), Some(&run(&["Discord.exe"])));
        let c = row(&found, true);
        assert_eq!(c.status, Status::Good);
        assert_eq!(c.penalty, 0);
        assert_eq!(c.detail, "One on: Steam overlay. Couldn't tell for: Discord overlay");
        let tip = c.tip.unwrap();
        assert!(tip.contains("Steam > Settings > In game"), "{tip}");
        assert!(tip.contains("Discord > User Settings > Game Overlay"), "{tip}");
        assert!(tip.contains(SAFE_NOTE));
    }

    #[test]
    fn row_warns_when_two_or_more_are_stacked() {
        let found = find(&files(vec![Ok(steam_file("1"))]), Some(&run(&["NVIDIA Overlay.exe", "RTSS.exe", "Discord.exe"])));
        let c = row(&found, true);
        assert_eq!(c.status, Status::Warn);
        assert_eq!(c.penalty, 0, "nothing to fix, so no points off");
        assert_eq!(c.detail, "3 stacked: Steam overlay, NVIDIA overlay, RivaTuner (RTSS). Couldn't tell for: Discord overlay");
        let tip = c.tip.unwrap();
        assert!(tip.contains("1% lows"), "{tip}");
        for f in &found {
            assert!(tip.contains(&f.toggle), "{} path missing: {tip}", f.name);
        }
        assert!(tip.contains("never blocks, renames or changes overlay files"));
        assert!(!tip.contains('\u{2014}'), "no em dash");
    }

    #[test]
    fn row_is_unknown_when_nothing_could_be_read() {
        let c = row(&[], false);
        assert_eq!((c.status, c.penalty), (Status::Unknown, 0));
        assert!(c.tip.is_none());
        assert!(c.source.as_deref().is_some_and(|s| !s.is_empty()));
        // Steam's file alone is still enough for a row, and it says the
        // others weren't checked.
        let found = find(&files(vec![Ok(steam_file("1"))]), None);
        let c = row(&found, false);
        assert_eq!(c.status, Status::Good);
        assert!(c.detail.contains("the others weren't checked"), "{}", c.detail);
        // Steam saved off and nothing else could be read: not "None on".
        let found = find(&files(vec![Ok(steam_file("0"))]), None);
        assert_eq!(row(&found, false).status, Status::Unknown);
    }

    #[test]
    fn rgb_row_only_for_two_or_more() {
        assert!(rgb_row(&[]).is_none());
        assert!(rgb_row(&run(&["iCUE"])).is_none());
        let c = rgb_row(&run(&["iCUE", "lghub", "SignalRGB"])).unwrap();
        assert_eq!((c.area.as_str(), c.status, c.penalty), (RGB_AREA, Status::Info, 0));
        assert_eq!(c.detail, "3 running at once: iCUE, lghub, SignalRGB");
        assert!(c.tip.unwrap().contains("never closes"));
    }

    #[test]
    fn words_never_promise_fps_or_use_em_dashes() {
        for o in &KNOWN {
            assert!(!o.toggle.contains('\u{2014}') && !o.name.contains('\u{2014}'));
        }
        assert!(!SAFE_NOTE.contains("fps"));
    }
}
