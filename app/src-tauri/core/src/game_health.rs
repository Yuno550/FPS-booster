//! Per-game health line for Game Profiles: three read-only checks for each
//! saved game.
//!
//! 1. Windows Game Mode (`HKCU\Software\Microsoft\GameBar`,
//!    `AutoGameModeEnabled`, falling back to `AllowAutoGameMode`). These
//!    values are not in Microsoft's registry docs; they are the ones the
//!    Settings app writes, and TweakHawk's live tests read them.
//! 2. Efficiency Mode (EcoQoS) on the running game, read with
//!    `GetProcessInformation(ProcessPowerThrottling)`:
//!    <https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getprocessinformation>
//!    and the state layout at
//!    <https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/ns-processthreadsapi-process_power_throttling_state>.
//!    It is on when `ControlMask & StateMask & PROCESS_POWER_THROTTLING_EXECUTION_SPEED`.
//! 3. Compatibility flags in
//!    `HKCU\Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers`,
//!    one value per program named by its full path (the same line Windows'
//!    Properties > Compatibility tab writes).
//!
//! Strictly read-only. None of this calls Windows: the platform reader
//! (`platform/windows/game_health.rs`) gathers the raw values and this
//! module turns them into short state codes the screen translates.

/// `PROCESS_POWER_THROTTLING_EXECUTION_SPEED` (processthreadsapi.h).
pub const EXECUTION_SPEED: u32 = 0x1;

/// At most this many games per check (Settings keep 30 profiles).
pub const MAX_GAMES: usize = 30;

/// At most this many flag words are sent to the screen per game.
pub const MAX_FLAGS: usize = 8;

/// What Windows said about Game Mode's two switches.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GameModeRaw {
    pub auto_game_mode: Option<u32>,
    pub allow_auto_game_mode: Option<u32>,
    /// Windows' build number (0 if unknown).
    pub build: u32,
    /// Why the key couldn't be read, if it couldn't.
    pub error: Option<String>,
}

/// One running copy of the game, as Windows reported its power throttling.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThrottleRead {
    /// `GetProcessInformation` answered with these masks.
    Read { control_mask: u32, state_mask: u32 },
    /// Windows wouldn't open or answer for this copy (anti-cheat, other user).
    Failed,
}

/// What the process list said about one game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProcessRaw {
    /// Windows couldn't list the running programs at all.
    ListFailed,
    /// Each running copy of the game (empty: not running).
    Copies(Vec<ThrottleRead>),
}

/// What the AppCompatFlags\Layers key held.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LayersRaw {
    /// Every (value name, text) in the key. Missing key = empty list.
    Values(Vec<(String, String)>),
    /// Why the key couldn't be read.
    Failed(String),
}

/// One check's answer. `state` is a short code the screen translates.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase"))]
pub struct HealthCheck {
    /// Game Mode: `on` / `off` / `unknown`.
    /// Efficiency Mode: `normal` / `eco` / `notRunning` / `unknown`.
    /// Compatibility flags: `none` / `flags` / `unknown`.
    pub state: String,
    /// Why it is `unknown`, in Windows' words, when known.
    pub reason: Option<String>,
}

/// The health line for one saved game.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase"))]
pub struct GameHealth {
    pub exe: String,
    pub game_mode: HealthCheck,
    pub efficiency: HealthCheck,
    pub compat: HealthCheck,
    /// The flag words found for this game, like `DISABLEDXMAXIMIZEDWINDOWEDMODE`
    /// (at most `MAX_FLAGS`). Untrusted text: the screen escapes it.
    pub flags: Vec<String>,
}

fn check(state: &str, reason: Option<String>) -> HealthCheck {
    HealthCheck { state: state.into(), reason }
}

/// Windows 10 1903, from which Game Mode is on when nothing is set.
const WIN10_1903: u32 = 18362;

/// Game Mode, the same rule as the Fixes scan (`state::game_mode`): a value
/// wins, a missing value is Windows' default (on from 1903), and an older
/// build with nothing set is not guessed.
pub fn game_mode(raw: &GameModeRaw) -> HealthCheck {
    if let Some(why) = &raw.error {
        return check("unknown", Some(why.clone()));
    }
    match raw.auto_game_mode.or(raw.allow_auto_game_mode) {
        Some(0) => check("off", None),
        Some(_) => check("on", None),
        None if raw.build >= WIN10_1903 => check("on", None),
        None => check("unknown", Some("Not set, and this Windows version's default isn't certain".into())),
    }
}

/// Efficiency Mode on the running game. Any copy throttled counts as on;
/// copies Windows wouldn't answer for are skipped while one answered.
pub fn efficiency(raw: &ProcessRaw) -> HealthCheck {
    let copies = match raw {
        ProcessRaw::ListFailed => return check("unknown", Some("Windows didn't list the running programs".into())),
        ProcessRaw::Copies(c) => c,
    };
    if copies.is_empty() {
        return check("notRunning", None);
    }
    let read: Vec<(u32, u32)> = copies
        .iter()
        .filter_map(|c| match c {
            ThrottleRead::Read { control_mask, state_mask } => Some((*control_mask, *state_mask)),
            ThrottleRead::Failed => None,
        })
        .collect();
    if read.is_empty() {
        return check("unknown", Some("Windows wouldn't let TweakHawk look at the running game".into()));
    }
    if read.iter().any(|(c, s)| c & s & EXECUTION_SPEED != 0) {
        check("eco", None)
    } else {
        check("normal", None)
    }
}

/// The file name of a Layers value name (a full path), lowercased.
fn file_name(path: &str) -> String {
    path.rsplit(['\\', '/']).next().unwrap_or(path).trim().to_lowercase()
}

/// The flag words in a Layers line, without the leading `~` marker, upper-
/// cased, de-duplicated, in order.
pub fn flag_words(line: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for w in line.split_whitespace() {
        if w == "~" || w == "$" {
            continue;
        }
        let w = w.trim_start_matches('~').to_uppercase();
        if !w.is_empty() && !out.contains(&w) {
            out.push(w);
        }
    }
    out
}

/// Compatibility flags for `exe`: every Layers line whose program file name
/// is `exe` (case-insensitive), wherever it's installed.
pub fn compat(exe: &str, raw: &LayersRaw) -> (HealthCheck, Vec<String>) {
    let values = match raw {
        LayersRaw::Failed(why) => return (check("unknown", Some(why.clone())), vec![]),
        LayersRaw::Values(v) => v,
    };
    let want = exe.to_lowercase();
    let mut flags: Vec<String> = Vec::new();
    for (name, text) in values {
        if file_name(name) != want {
            continue;
        }
        for w in flag_words(text) {
            if !flags.contains(&w) {
                flags.push(w);
            }
        }
    }
    if flags.is_empty() {
        (check("none", None), vec![])
    } else {
        flags.truncate(MAX_FLAGS);
        (check("flags", None), flags)
    }
}

/// The whole health line for one game.
pub fn interpret(exe: &str, gm: &GameModeRaw, process: &ProcessRaw, layers: &LayersRaw) -> GameHealth {
    let (compat, flags) = compat(exe, layers);
    GameHealth { exe: exe.into(), game_mode: game_mode(gm), efficiency: efficiency(process), compat, flags }
}

/// The games to check: valid `.exe` names only, de-duplicated, at most
/// `MAX_GAMES`. Anything else from the screen is dropped.
pub fn clean_list(exes: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for e in exes {
        if let Some(n) = crate::profiles::normalize_exe(e) {
            if !out.contains(&n) {
                out.push(n);
            }
        }
        if out.len() >= MAX_GAMES {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gm(auto: Option<u32>, allow: Option<u32>, build: u32) -> GameModeRaw {
        GameModeRaw { auto_game_mode: auto, allow_auto_game_mode: allow, build, error: None }
    }

    #[test]
    fn game_mode_states() {
        assert_eq!(game_mode(&gm(Some(1), None, 22631)).state, "on");
        assert_eq!(game_mode(&gm(Some(0), Some(1), 22631)).state, "off", "AutoGameModeEnabled wins");
        assert_eq!(game_mode(&gm(None, Some(0), 22631)).state, "off", "falls back to AllowAutoGameMode");
        assert_eq!(game_mode(&gm(None, None, 22631)).state, "on", "Windows default from 1903");
        let old = game_mode(&gm(None, None, 17763));
        assert_eq!(old.state, "unknown");
        assert!(old.reason.is_some());
        let denied = GameModeRaw { error: Some("Windows said access denied".into()), ..gm(Some(1), None, 22631) };
        assert_eq!(game_mode(&denied), check("unknown", Some("Windows said access denied".into())));
    }

    #[test]
    fn efficiency_states() {
        assert_eq!(efficiency(&ProcessRaw::Copies(vec![])).state, "notRunning");
        assert_eq!(efficiency(&ProcessRaw::ListFailed).state, "unknown");
        let normal = ProcessRaw::Copies(vec![ThrottleRead::Read { control_mask: 0, state_mask: 0 }]);
        assert_eq!(efficiency(&normal).state, "normal", "left to Windows");
        let off = ProcessRaw::Copies(vec![ThrottleRead::Read { control_mask: EXECUTION_SPEED, state_mask: 0 }]);
        assert_eq!(efficiency(&off).state, "normal", "explicitly not throttled");
        let eco = ProcessRaw::Copies(vec![ThrottleRead::Read { control_mask: EXECUTION_SPEED | 0x4, state_mask: EXECUTION_SPEED }]);
        assert_eq!(efficiency(&eco).state, "eco");
        let timer_only = ProcessRaw::Copies(vec![ThrottleRead::Read { control_mask: 0x4, state_mask: 0x4 }]);
        assert_eq!(efficiency(&timer_only).state, "normal", "timer resolution alone isn't Efficiency Mode");
    }

    #[test]
    fn efficiency_survives_anti_cheat() {
        let blocked = ProcessRaw::Copies(vec![ThrottleRead::Failed]);
        let r = efficiency(&blocked);
        assert_eq!(r.state, "unknown");
        assert!(r.reason.is_some());
        // One copy blocked, one answered: the answer counts.
        let mixed = ProcessRaw::Copies(vec![ThrottleRead::Failed, ThrottleRead::Read { control_mask: 1, state_mask: 1 }]);
        assert_eq!(efficiency(&mixed).state, "eco");
        // A blocked game doesn't hide the other two checks.
        let h = interpret("cs2.exe", &gm(Some(1), None, 22631), &blocked, &LayersRaw::Values(vec![]));
        assert_eq!((h.game_mode.state.as_str(), h.efficiency.state.as_str(), h.compat.state.as_str()), ("on", "unknown", "none"));
    }

    #[test]
    fn compat_flags() {
        let layers = LayersRaw::Values(vec![
            (r"C:\Games\CS2\cs2.exe".into(), "~ DISABLEDXMAXIMIZEDWINDOWEDMODE HIGHDPIAWARE".into()),
            (r"D:\Other\CS2.EXE".into(), "~ RUNASADMIN HIGHDPIAWARE".into()),
            (r"C:\Games\notcs2.exe".into(), "~ WIN7RTM".into()),
            (r"C:\Games\cs2.exe.bak".into(), "~ WIN8RTM".into()),
        ]);
        let (c, flags) = compat("cs2.exe", &layers);
        assert_eq!(c.state, "flags");
        assert_eq!(flags, vec!["DISABLEDXMAXIMIZEDWINDOWEDMODE", "HIGHDPIAWARE", "RUNASADMIN"]);
        let (c, flags) = compat("valorant.exe", &layers);
        assert_eq!((c.state.as_str(), flags.len()), ("none", 0));
        let (c, _) = compat("cs2.exe", &LayersRaw::Values(vec![(r"C:\cs2.exe".into(), "~".into())]));
        assert_eq!(c.state, "none", "an empty line is no flags");
        let (c, flags) = compat("cs2.exe", &LayersRaw::Failed("Windows said access denied".into()));
        assert_eq!((c.state.as_str(), c.reason.as_deref(), flags.len()), ("unknown", Some("Windows said access denied"), 0));
    }

    #[test]
    fn flag_list_is_capped() {
        let line = (0..20).map(|i| format!("FLAG{i}")).collect::<Vec<_>>().join(" ");
        let (_, flags) = compat("a.exe", &LayersRaw::Values(vec![(r"C:\a.exe".into(), format!("~ {line}"))]));
        assert_eq!(flags.len(), MAX_FLAGS);
    }

    #[test]
    fn flag_words_drop_markers() {
        assert_eq!(flag_words("~ RUNASINVOKER"), vec!["RUNASINVOKER"]);
        assert_eq!(flag_words("$ ~WIN7RTM win7rtm"), vec!["WIN7RTM"]);
        assert!(flag_words("   ").is_empty());
    }

    #[test]
    fn list_is_cleaned_and_capped() {
        let input: Vec<String> = vec!["CS2.exe".into(), "cs2.exe".into(), "../evil".into(), "".into(), "notes.txt".into()];
        let out = clean_list(&input);
        assert_eq!(out, vec!["cs2.exe"]);
        let many: Vec<String> = (0..50).map(|i| format!("g{i}.exe")).collect();
        assert_eq!(clean_list(&many).len(), MAX_GAMES);
    }

    #[test]
    fn states_are_plain_codes() {
        let h = interpret("a.exe", &gm(None, None, 22631), &ProcessRaw::Copies(vec![]), &LayersRaw::Values(vec![]));
        for s in [&h.game_mode.state, &h.efficiency.state, &h.compat.state] {
            assert!(!s.contains('\u{2014}') && !s.contains(' '));
        }
    }
}
