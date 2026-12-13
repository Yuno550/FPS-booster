//! The game strip: a small see-through bar with CPU, GPU and RAM use that
//! sits in one corner of the screen while you play.
//!
//! It is a normal window on top of the others, so it shows over games in
//! windowed or borderless fullscreen only. It never hooks into a game and
//! needs no driver. This file only holds the rules: which corners exist and
//! where on the screen a corner is. The app in `src-tauri/src` opens it.

/// Strip size in logical pixels (before Windows' display scaling).
pub const WIDTH: f64 = 300.0;
pub const HEIGHT: f64 = 30.0;
/// Gap between the strip and the screen edge, in logical pixels.
pub const MARGIN: f64 = 12.0;

/// Which corner of the screen the strip sits in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Corner {
    TopLeft,
    #[default]
    TopRight,
    BottomLeft,
    BottomRight,
}

/// Reads the corner name the screen sends (`topLeft`...). Anything else is
/// `None`, so a bad value can't move the strip off screen.
pub fn parse_corner(name: &str) -> Option<Corner> {
    match name {
        "topLeft" => Some(Corner::TopLeft),
        "topRight" => Some(Corner::TopRight),
        "bottomLeft" => Some(Corner::BottomLeft),
        "bottomRight" => Some(Corner::BottomRight),
        _ => None,
    }
}

/// The usable part of a screen (without the taskbar), in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Where the strip's top-left point goes, in physical pixels.
///
/// `scale` is Windows' display scaling (1.0 = 100%). The strip always stays
/// inside `area`, even on a screen smaller than the strip.
pub fn place(corner: Corner, area: Area, scale: f64) -> (i32, i32) {
    let scale = if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
    let w = (WIDTH * scale).round() as i64;
    let h = (HEIGHT * scale).round() as i64;
    let m = (MARGIN * scale).round() as i64;
    let (ax, ay) = (area.x as i64, area.y as i64);
    let (aw, ah) = (area.width as i64, area.height as i64);

    let left = ax + m;
    let right = ax + aw - w - m;
    let top = ay + m;
    let bottom = ay + ah - h - m;
    let (x, y) = match corner {
        Corner::TopLeft => (left, top),
        Corner::TopRight => (right, top),
        Corner::BottomLeft => (left, bottom),
        Corner::BottomRight => (right, bottom),
    };
    // Too small a screen: keep it inside, starting at the area's edge.
    let x = x.min(ax + aw - w).max(ax);
    let y = y.min(ay + ah - h).max(ay);
    (x as i32, y as i32)
}

// --- Anti-cheat: hide the strip ---------------------------------------------

/// How often the app looks at the running programs while the strip is on,
/// in milliseconds. One process-list snapshot costs a few milliseconds.
pub const GUARD_EVERY_MS: u64 = 500;

/// A game (or anti-cheat) the strip hides for. Strict anti-cheats may treat
/// a window drawn over their game as suspect, so while one of these runs
/// the strip stays hidden, and it comes back when the game closes.
///
/// To add a game: add a row. `exes` are the program names Windows lists for
/// it (lower case, with ".exe"). `only_with` stays empty unless the game is
/// protected only some of the time, like CS2, which is strict only when
/// FACEIT's anti-cheat runs next to it.
pub struct Protected {
    /// The game's name, for the app's own notes.
    pub name: &'static str,
    /// The anti-cheat it uses.
    pub anti_cheat: &'static str,
    /// Any of these running hides the strip...
    pub exes: &'static [&'static str],
    /// ...but only if one of these runs too, when the list isn't empty.
    pub only_with: &'static [&'static str],
}

/// Every game the strip hides for, in one place.
pub const PROTECTED: &[Protected] = &[
    // Riot Vanguard
    Protected { name: "Valorant", anti_cheat: "Riot Vanguard", exes: &["valorant-win64-shipping.exe", "valorant.exe"], only_with: &[] },
    Protected { name: "League of Legends", anti_cheat: "Riot Vanguard", exes: &["league of legends.exe"], only_with: &[] },
    // FACEIT (CS2 matches played through FACEIT)
    Protected { name: "Counter-Strike 2 with FACEIT", anti_cheat: "FACEIT", exes: &["cs2.exe"], only_with: &["faceit.exe", "faceitservice.exe"] },
    // Easy Anti-Cheat
    Protected {
        name: "Fortnite",
        anti_cheat: "Easy Anti-Cheat / BattlEye",
        exes: &[
            "fortniteclient-win64-shipping.exe",
            "fortniteclient-win64-shipping_eac.exe",
            "fortniteclient-win64-shipping_eac_eos.exe",
            "fortniteclient-win64-shipping_be.exe",
        ],
        only_with: &[],
    },
    Protected { name: "Apex Legends", anti_cheat: "Easy Anti-Cheat", exes: &["r5apex.exe", "r5apex_dx12.exe"], only_with: &[] },
    Protected { name: "Rust", anti_cheat: "Easy Anti-Cheat", exes: &["rustclient.exe"], only_with: &[] },
    Protected { name: "Dead by Daylight", anti_cheat: "Easy Anti-Cheat", exes: &["deadbydaylight-win64-shipping.exe"], only_with: &[] },
    Protected { name: "Elden Ring", anti_cheat: "Easy Anti-Cheat", exes: &["eldenring.exe"], only_with: &[] },
    // BattlEye
    Protected { name: "PUBG: Battlegrounds", anti_cheat: "BattlEye", exes: &["tslgame.exe"], only_with: &[] },
    Protected { name: "Rainbow Six Siege", anti_cheat: "BattlEye", exes: &["rainbowsix.exe", "rainbowsix_be.exe", "rainbowsix_vulkan.exe"], only_with: &[] },
    Protected { name: "Escape from Tarkov", anti_cheat: "BattlEye", exes: &["escapefromtarkov.exe"], only_with: &[] },
    Protected { name: "Destiny 2", anti_cheat: "BattlEye", exes: &["destiny2.exe"], only_with: &[] },
    Protected { name: "DayZ", anti_cheat: "BattlEye", exes: &["dayz_x64.exe"], only_with: &[] },
    Protected { name: "Arma 3", anti_cheat: "BattlEye", exes: &["arma3_x64.exe"], only_with: &[] },
    // Call of Duty (Ricochet)
    Protected { name: "Call of Duty", anti_cheat: "Ricochet", exes: &["cod.exe"], only_with: &[] },
    // Any other game: these anti-cheat programs run only while their game
    // does, so one of them running is enough. (Riot's vgc.exe isn't here:
    // it runs all the time, game or not.)
    Protected { name: "A game with Easy Anti-Cheat", anti_cheat: "Easy Anti-Cheat", exes: &["easyanticheat.exe", "easyanticheat_eos.exe"], only_with: &[] },
    Protected { name: "A game with BattlEye", anti_cheat: "BattlEye", exes: &["beservice.exe", "beservice_x64.exe"], only_with: &[] },
];

/// The first protected game in `running` (program names as Windows lists
/// them, any case), or None when the strip may show.
pub fn protected_game(running: &[String]) -> Option<&'static Protected> {
    let names: Vec<String> = running.iter().filter_map(|n| crate::profiles::normalize_exe(n)).collect();
    let runs = |exe: &&str| names.iter().any(|n| n == exe);
    PROTECTED
        .iter()
        .find(|p| p.exes.iter().any(runs) && (p.only_with.is_empty() || p.only_with.iter().any(runs)))
}

/// Whether the strip must stay hidden. `running` is None when Windows
/// couldn't list the running programs; then the answer is `if_unknown`
/// (the last answer for the background check, hidden for a fresh start),
/// never "no game", so a failed look can't show the strip over a game.
pub fn blocked(running: Option<&[String]>, if_unknown: bool) -> bool {
    match running {
        Some(names) => protected_game(names).is_some(),
        None => if_unknown,
    }
}

/// One look of the background check. `last` is whether the strip is hidden
/// now; `apply(hide)` hides or shows it and says whether that worked. The
/// answer is the new "hidden" state: it changes only when `apply` worked,
/// so a failed hide or show is tried again on the next look.
pub fn guard_step(last: bool, running: Option<&[String]>, apply: impl FnOnce(bool) -> bool) -> bool {
    let now = blocked(running, last);
    if now != last && apply(now) {
        now
    } else {
        last
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(names: &[&str]) -> Option<&'static str> {
        protected_game(&names.iter().map(|s| s.to_string()).collect::<Vec<_>>()).map(|p| p.name)
    }

    #[test]
    fn a_failed_look_never_counts_as_no_game() {
        // Couldn't list programs: keep whatever the caller says.
        assert!(blocked(None, true));
        assert!(!blocked(None, false));
        // A real list decides by itself, whatever the last answer was.
        let game = vec!["r5apex.exe".to_string()];
        let none = vec!["explorer.exe".to_string()];
        assert!(blocked(Some(&game), false));
        assert!(!blocked(Some(&none), true));
        // An empty list that Windows did give means nothing runs.
        assert!(!blocked(Some(&[]), true));
    }

    #[test]
    fn guard_retries_a_failed_hide_and_does_nothing_without_a_change() {
        let game = vec!["valorant.exe".to_string()];
        let none = vec!["explorer.exe".to_string()];
        let mut calls = Vec::new();
        // The hide fails: still shown, so the next look tries again.
        let state = guard_step(false, Some(&game), |hide| {
            calls.push(hide);
            false
        });
        assert!(!state);
        let state = guard_step(state, Some(&game), |hide| {
            calls.push(hide);
            true
        });
        assert!(state);
        assert_eq!(calls, vec![true, true]);
        // Same answer as before: the window isn't touched.
        assert!(guard_step(true, Some(&game), |_| panic!("no change needed")));
        assert!(!guard_step(false, Some(&none), |_| panic!("no change needed")));
        // Couldn't look: keep the state, touch nothing.
        assert!(guard_step(true, None, |_| panic!("no change needed")));
        assert!(!guard_step(false, None, |_| panic!("no change needed")));
        // The game closed and the show worked.
        assert!(!guard_step(true, Some(&none), |hide| !hide));
    }

    #[test]
    fn hides_for_valorant_fortnite_and_faceit_cs2() {
        assert_eq!(run(&["explorer.exe", "VALORANT-Win64-Shipping.exe"]), Some("Valorant"));
        assert_eq!(run(&["FortniteClient-Win64-Shipping.exe"]), Some("Fortnite"));
        assert_eq!(run(&["FortniteClient-Win64-Shipping_EAC_EOS.exe"]), Some("Fortnite"));
        assert_eq!(run(&["cs2.exe", "FACEIT.exe"]), Some("Counter-Strike 2 with FACEIT"));
        assert_eq!(run(&["faceitservice.exe", "CS2.EXE"]), Some("Counter-Strike 2 with FACEIT"));
    }

    #[test]
    fn cs2_without_faceit_keeps_the_strip() {
        assert_eq!(run(&["cs2.exe", "steam.exe"]), None);
        // FACEIT alone, no game, keeps it too.
        assert_eq!(run(&["faceit.exe"]), None);
    }

    #[test]
    fn any_easy_anti_cheat_or_battleye_game_hides_it() {
        assert_eq!(run(&["SomeNewGame.exe", "EasyAntiCheat_EOS.exe"]), Some("A game with Easy Anti-Cheat"));
        assert_eq!(run(&["BEService.exe"]), Some("A game with BattlEye"));
    }

    #[test]
    fn vanguard_service_alone_keeps_it() {
        // vgc.exe runs all day on a PC with Valorant, game or not.
        assert_eq!(run(&["vgc.exe", "vgtray.exe", "RiotClientServices.exe"]), None);
    }

    #[test]
    fn other_games_and_look_alikes_keep_it() {
        assert_eq!(run(&[]), None);
        assert_eq!(run(&["eldenring_launcher.exe", "minecraft.exe", "notcs2.exe", "valorant-win64-shipping.exe.bak"]), None);
        assert_eq!(run(&["javaw.exe", "Cyberpunk2077.exe"]), None);
    }

    #[test]
    fn full_paths_and_spaces_match_too() {
        assert_eq!(run(&[r"C:\Riot Games\League of Legends\League of Legends.exe"]), Some("League of Legends"));
    }

    #[test]
    fn the_list_is_well_formed() {
        for p in PROTECTED {
            assert!(!p.name.is_empty() && !p.anti_cheat.is_empty() && !p.exes.is_empty(), "{}", p.name);
            for exe in p.exes.iter().chain(p.only_with) {
                // Same form Windows' names get after normalize_exe, or a row could never match.
                assert_eq!(crate::profiles::normalize_exe(exe).as_deref(), Some(*exe), "{} in {}", exe, p.name);
            }
        }
    }

    const FHD: Area = Area { x: 0, y: 0, width: 1920, height: 1040 };

    #[test]
    fn reads_the_four_corners_and_nothing_else() {
        assert_eq!(parse_corner("topLeft"), Some(Corner::TopLeft));
        assert_eq!(parse_corner("topRight"), Some(Corner::TopRight));
        assert_eq!(parse_corner("bottomLeft"), Some(Corner::BottomLeft));
        assert_eq!(parse_corner("bottomRight"), Some(Corner::BottomRight));
        for bad in ["", "TopLeft", "center", "top-left", "topRight "] {
            assert_eq!(parse_corner(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn top_right_is_the_default() {
        assert_eq!(Corner::default(), Corner::TopRight);
    }

    #[test]
    fn places_each_corner_with_a_margin() {
        assert_eq!(place(Corner::TopLeft, FHD, 1.0), (12, 12));
        assert_eq!(place(Corner::TopRight, FHD, 1.0), (1920 - 300 - 12, 12));
        assert_eq!(place(Corner::BottomLeft, FHD, 1.0), (12, 1040 - 30 - 12));
        assert_eq!(place(Corner::BottomRight, FHD, 1.0), (1608, 998));
    }

    #[test]
    fn follows_display_scaling() {
        // 150%: strip is 450 x 45, margin 18.
        assert_eq!(place(Corner::TopRight, FHD, 1.5), (1920 - 450 - 18, 18));
        assert_eq!(place(Corner::BottomLeft, FHD, 1.5), (18, 1040 - 45 - 18));
    }

    #[test]
    fn works_on_a_second_screen_left_of_the_main_one() {
        let left = Area { x: -1280, y: 100, width: 1280, height: 984 };
        assert_eq!(place(Corner::TopLeft, left, 1.0), (-1268, 112));
        assert_eq!(place(Corner::BottomRight, left, 1.0), (-312, 1042));
    }

    #[test]
    fn stays_on_a_tiny_screen() {
        let tiny = Area { x: 0, y: 0, width: 200, height: 20 };
        for c in [Corner::TopLeft, Corner::TopRight, Corner::BottomLeft, Corner::BottomRight] {
            assert_eq!(place(c, tiny, 1.0), (0, 0), "{c:?}");
        }
    }

    #[test]
    fn a_broken_scale_counts_as_100_percent() {
        for s in [0.0, -2.0, f64::NAN, f64::INFINITY] {
            assert_eq!(place(Corner::TopLeft, FHD, s), (12, 12));
        }
    }
}
