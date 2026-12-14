//! "Game overlays": which in-game overlays are on right now, and whether
//! two or more are stacked on top of each other.
//!
//! Only reads. Steam's switch comes from its own per-account settings file
//! (`localconfig.vdf`), Medal's from its own settings file, Xbox Game Bar's
//! from Windows' GameDVR values (read only); the rest from the apps running
//! now. Anything unclear is Unknown ("Couldn't verify"), never Off. TweakHawk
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

pub const KNOWN: [Overlay; 8] = [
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
    Overlay {
        id: "medal",
        name: "Medal overlay",
        exes: &["medal", "medalencoder"],
        toggle: "Medal > Settings > Overlay, then turn off the in-game overlay",
    },
    Overlay {
        id: "gamebar",
        name: "Xbox Game Bar",
        // Only Game Bar itself. GameBarPresenceWriter.exe is a background
        // helper Windows starts on its own, so it never counts as the overlay.
        exes: &["gamebar"],
        toggle: "Windows Settings > Gaming > Xbox Game Bar, and Gaming > Captures",
    },
];

/// Medal's settings keys that clearly name its in-game overlay switch. Only a
/// plain `true` or `false` after one of these counts. Medal's settings file
/// isn't documented, so anything else stays Unknown.
const MEDAL_OVERLAY_KEYS: [&str; 4] = ["overlayEnabled", "enableOverlay", "inGameOverlay", "showOverlay"];
const FROM_MEDAL: &str = "Read from Medal's own settings file";
const FROM_GAMEBAR: &str = "Read from Windows' Game Bar settings";
const FROM_POLICY: &str = "Read from a Windows policy";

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

/// Medal's overlay switch in one settings file: Some(true) or Some(false)
/// only for a plain boolean under one of `MEDAL_OVERLAY_KEYS` (any case),
/// None when no such key is there. Err when the file is too big, or when
/// the keys in one file disagree.
pub fn medal_flag(json: &str) -> Result<Option<bool>, String> {
    if json.len() > MAX_CONFIG_BYTES {
        return Err("Medal's settings file is too big to read".into());
    }
    let lower = json.to_ascii_lowercase();
    let mut seen: Option<bool> = None;
    for key in MEDAL_OVERLAY_KEYS {
        let quoted = format!("\"{}\"", key.to_ascii_lowercase());
        let mut from = 0;
        while let Some(at) = lower[from..].find(&quoted) {
            let after = from + at + quoted.len();
            from = after;
            let rest = lower[after..].trim_start();
            let Some(rest) = rest.strip_prefix(':') else { continue };
            let rest = rest.trim_start();
            let value = if rest.starts_with("true") {
                (true, 4)
            } else if rest.starts_with("false") {
                (false, 5)
            } else {
                continue;
            };
            // "trueish" or "false_x" isn't a JSON boolean.
            if rest[value.1..].chars().next().is_some_and(|c| c.is_ascii_alphanumeric() || c == '_') {
                continue;
            }
            match seen {
                Some(v) if v != value.0 => return Err("Medal's settings file says both on and off".into()),
                _ => seen = Some(value.0),
            }
        }
    }
    Ok(seen)
}

/// Medal's switch from its settings files, only asked when Medal is running
/// (its overlay can't draw otherwise). Unknown unless a file clearly says.
fn medal_from_files(files: &OverlayFiles) -> Verdict {
    let mut on = false;
    let mut off = false;
    let mut error = None;
    for read in &files.medal_configs {
        match read.as_ref().map_err(String::clone).and_then(|t| medal_flag(t)) {
            Ok(Some(true)) => on = true,
            Ok(Some(false)) => off = true,
            Ok(None) => {}
            Err(e) => {
                error.get_or_insert(e);
            }
        }
    }
    match (on, off, error) {
        (true, true, _) => Verdict::unknown("Couldn't verify: Medal's settings files disagree", FROM_MEDAL),
        (true, false, _) => Verdict::on(FROM_MEDAL),
        (false, true, None) => Verdict::off(FROM_MEDAL),
        (_, _, Some(e)) => Verdict::unknown(format!("Couldn't verify: {e}"), FROM_MEDAL),
        (false, false, None) => Verdict::unknown(
            "Couldn't verify: Medal keeps this switch inside its own app, which TweakHawk doesn't read",
            SEEN_RUNNING,
        ),
    }
}

/// Xbox Game Bar from Windows' own switches and the running apps. A policy
/// with AllowGameDVR = 0 turns it off for everyone. Otherwise On only while
/// GameBar.exe itself runs. AppCaptureEnabled is only the capture switch,
/// not the overlay (Win+G still opens it), so it never makes Game Bar Off;
/// it and Game Bar's background helper only give Couldn't verify. None when
/// there's nothing to say (not saved and nothing running).
fn gamebar(files: &OverlayFiles, up: bool, helper_up: bool, processes_read: bool) -> Option<Verdict> {
    if files.gamebar_policy == Some(0) {
        return Some(Verdict::off(FROM_POLICY));
    }
    if let Some(e) = &files.gamebar_error {
        return Some(Verdict::unknown(format!("Couldn't verify: {e}"), FROM_GAMEBAR));
    }
    if up {
        return Some(Verdict::on(SEEN_RUNNING));
    }
    match files.gamebar_capture {
        Some(0) => Some(Verdict::unknown(
            "Couldn't verify: Game Bar capture is off, but Game Bar itself can still open with Win+G",
            FROM_GAMEBAR,
        )),
        Some(1) if !processes_read => {
            Some(Verdict::unknown("Couldn't verify: the list of running apps couldn't be read", FROM_GAMEBAR))
        }
        Some(1) | None if helper_up => Some(Verdict::unknown(
            "Couldn't verify: only Game Bar's background helper is running, not Game Bar itself",
            FROM_GAMEBAR,
        )),
        Some(1) => Some(Verdict::unknown("Couldn't verify: Game Bar capture is on, but Game Bar isn't running now", FROM_GAMEBAR)),
        None => None,
        Some(v) => Some(Verdict::unknown(format!("Couldn't verify: Game Bar's capture switch holds an unexpected value ({v})"), FROM_GAMEBAR)),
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
            "medal" if up => medal_from_files(files),
            "medal" => continue,
            "gamebar" => match gamebar(files, up, is_running(&["gamebarpresencewriter"]), running.is_some()) {
                Some(v) => v,
                None => continue,
            },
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
        OverlayFiles { steam_installed: true, steam_configs: configs, ..Default::default() }
    }

    fn medal(configs: Vec<Result<String, String>>) -> OverlayFiles {
        OverlayFiles { medal_configs: configs, ..Default::default() }
    }

    fn bar(capture: Option<u32>, policy: Option<u32>, error: Option<&str>) -> OverlayFiles {
        OverlayFiles { gamebar_capture: capture, gamebar_policy: policy, gamebar_error: error.map(str::to_string), ..Default::default() }
    }

    fn unknown_reason(state: &SettingState) -> &str {
        match state {
            SettingState::Unknown { reason } => reason,
            other => panic!("expected Unknown, got {other:?}"),
        }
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
    fn known_matches_the_noise_overlays_list() {
        let ids: Vec<&str> = KNOWN.iter().map(|o| o.id).collect();
        assert_eq!(ids, ["steam", "discord", "nvidia", "amd", "overwolf", "rtss", "medal", "gamebar"]);
        for exe in ["medal", "medalencoder", "gamebar", "gamebarpresencewriter"] {
            assert!(crate::noise::OVERLAYS.contains(&exe), "{exe}");
        }
    }

    #[test]
    fn medal_flag_reads_only_a_plain_boolean_under_an_overlay_key() {
        assert_eq!(medal_flag(r#"{"overlayEnabled": true}"#), Ok(Some(true)));
        assert_eq!(medal_flag(r#"{ "general": { "EnableOverlay" :false } }"#), Ok(Some(false)));
        assert_eq!(medal_flag(r#"{"overlayEnabled": "true"}"#), Ok(None), "a string isn't a boolean");
        assert_eq!(medal_flag(r#"{"myOverlayEnabled": true}"#), Ok(None), "only the whole key");
        assert_eq!(medal_flag(r#"{"overlayEnabled": trueish}"#), Ok(None));
        assert_eq!(medal_flag(r#"{"overlayPosition": "top"}"#), Ok(None));
        assert_eq!(medal_flag(""), Ok(None));
        assert_eq!(medal_flag(r#"{"overlayEnabled": true, "showOverlay": true}"#), Ok(Some(true)));
        assert!(medal_flag(r#"{"overlayEnabled": true, "showOverlay": false}"#).is_err(), "one file, both ways");
        let huge = " ".repeat(MAX_CONFIG_BYTES + 1);
        assert_eq!(medal_flag(&huge), Err("Medal's settings file is too big to read".into()));
    }

    #[test]
    fn medal_only_when_running_and_unknown_unless_its_file_says() {
        let on = || Ok(r#"{"overlayEnabled": true}"#.to_string());
        let off = || Ok(r#"{"overlayEnabled": false}"#.to_string());
        // Not running: its overlay can't draw, so not listed, whatever the file says.
        assert!(find(&medal(vec![on()]), Some(&run(&["chrome.exe"]))).is_empty());
        let found = find(&medal(vec![on()]), Some(&run(&["Medal.exe"])));
        assert_eq!(state_of(&found, "medal"), &SettingState::On);
        assert_eq!(found[0].source, FROM_MEDAL);
        let found = find(&medal(vec![off()]), Some(&run(&["MedalEncoder.exe"])));
        assert_eq!(state_of(&found, "medal"), &SettingState::Off);
        // Running with no file, a file without the switch, a broken file,
        // or two files that disagree: Unknown, never Off.
        let found = find(&OverlayFiles::default(), Some(&run(&["medal.exe"])));
        assert!(unknown_reason(state_of(&found, "medal")).contains("inside its own app"));
        let found = find(&medal(vec![Ok("{}".into())]), Some(&run(&["medal.exe"])));
        assert!(matches!(state_of(&found, "medal"), SettingState::Unknown { .. }));
        let found = find(&medal(vec![Err("it's a link, so TweakHawk didn't follow it".into())]), Some(&run(&["medal.exe"])));
        assert!(unknown_reason(state_of(&found, "medal")).contains("it's a link"));
        let found = find(&medal(vec![Err("too big".into()), off()]), Some(&run(&["medal.exe"])));
        assert!(matches!(state_of(&found, "medal"), SettingState::Unknown { .. }), "off only when every file read says off");
        let found = find(&medal(vec![on(), off()]), Some(&run(&["medal.exe"])));
        assert!(unknown_reason(state_of(&found, "medal")).contains("disagree"));
        // On in a readable file still counts when the other couldn't be read.
        let found = find(&medal(vec![Err("too big".into()), on()]), Some(&run(&["medal.exe"])));
        assert_eq!(state_of(&found, "medal"), &SettingState::On);
    }

    #[test]
    fn gamebar_from_windows_switches_and_the_running_apps() {
        // Nothing saved and not running: not listed.
        assert!(find(&bar(None, None, None), Some(&[])).is_empty());
        // A policy turning it off wins over everything.
        let found = find(&bar(Some(1), Some(0), Some("access denied")), Some(&run(&["GameBar.exe"])));
        assert_eq!(state_of(&found, "gamebar"), &SettingState::Off);
        assert_eq!(found[0].source, FROM_POLICY);
        // A policy that allows it says nothing on its own.
        assert!(find(&bar(None, Some(1), None), Some(&[])).is_empty());
        // Capture saved off is only the capture switch, never "overlay off".
        let found = find(&bar(Some(0), None, None), Some(&[]));
        let reason = unknown_reason(state_of(&found, "gamebar"));
        assert!(reason.contains("capture is off") && reason.contains("Win+G"), "{reason}");
        assert_eq!(found[0].source, FROM_GAMEBAR);
        // GameBar.exe itself running: On, whatever the capture switch says.
        for capture in [Some(0), Some(1), None] {
            let found = find(&bar(capture, None, None), Some(&run(&["GameBar.exe"])));
            assert_eq!(state_of(&found, "gamebar"), &SettingState::On, "{capture:?}");
            assert_eq!(found[0].source, SEEN_RUNNING);
        }
        // Only the background helper running: Couldn't verify, never On.
        for capture in [Some(1), None] {
            let found = find(&bar(capture, None, None), Some(&run(&["GameBarPresenceWriter.exe"])));
            let reason = unknown_reason(state_of(&found, "gamebar"));
            assert!(reason.contains("background helper"), "{capture:?}: {reason}");
            assert_eq!(stacked(&found), 0);
        }
        // Nothing saved and the running apps unreadable: not listed.
        assert!(find(&bar(None, None, None), None).is_empty());
        // Saved on but not running, the running apps unreadable, a value
        // Windows wouldn't give, or an odd value: Couldn't verify.
        let found = find(&bar(Some(1), None, None), Some(&[]));
        assert!(unknown_reason(state_of(&found, "gamebar")).contains("isn't running now"));
        let found = find(&bar(Some(1), None, None), None);
        assert!(unknown_reason(state_of(&found, "gamebar")).contains("running apps couldn't be read"));
        let found = find(&bar(Some(0), None, Some("Windows said access denied")), Some(&[]));
        assert!(unknown_reason(state_of(&found, "gamebar")).contains("access denied"));
        let found = find(&bar(Some(7), None, None), Some(&[]));
        assert!(unknown_reason(state_of(&found, "gamebar")).contains("unexpected value (7)"));
    }

    #[test]
    fn medal_and_gamebar_stack_with_the_others() {
        let mut files = bar(None, None, None);
        files.medal_configs = vec![Ok(r#"{"overlayEnabled": true}"#.into())];
        let found = find(&files, Some(&run(&["RTSS.exe", "Medal.exe", "GameBar.exe"])));
        let ids: Vec<&str> = found.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(ids, ["rtss", "medal", "gamebar"]);
        let c = row(&found, true);
        assert_eq!((c.status, c.penalty), (Status::Warn, 0));
        assert_eq!(c.detail, "3 stacked: RivaTuner (RTSS), Medal overlay, Xbox Game Bar");
        let tip = c.tip.unwrap();
        assert!(tip.contains("Medal > Settings > Overlay") && tip.contains("Gaming > Xbox Game Bar"), "{tip}");
    }

    #[test]
    fn gamebar_helper_alone_is_not_stacked() {
        let found = find(&bar(None, None, None), Some(&run(&["RTSS.exe", "GameBarPresenceWriter.exe"])));
        assert_eq!(stacked(&found), 1);
        let c = row(&found, true);
        assert_eq!(c.status, Status::Good, "{}", c.detail);
        assert!(!c.detail.contains("stacked"), "{}", c.detail);
        assert!(c.detail.contains("Xbox Game Bar"), "{}", c.detail);
    }

    #[test]
    fn words_never_promise_fps_or_use_em_dashes() {
        for o in &KNOWN {
            assert!(!o.toggle.contains('\u{2014}') && !o.name.contains('\u{2014}'));
        }
        assert!(!SAFE_NOTE.contains("fps"));
    }
}
