//! Game profiles: "when this game starts, turn on this preset, and put things
//! back when it closes". The app checks the running programs every few
//! seconds while it's open. This file holds the parts that need no Windows:
//! cleaning up the game's file name and matching it to what's running.

/// Turns what the person typed or picked ("C:\Games\CS2\cs2.exe", "CS2.EXE")
/// into the bare file name Windows lists for a running program ("cs2.exe").
/// None when it isn't a program name.
pub fn normalize_exe(input: &str) -> Option<String> {
    let name = input.trim().trim_matches('"');
    let name = name.rsplit(['\\', '/']).next().unwrap_or(name).trim().to_lowercase();
    let stem = name.strip_suffix(".exe")?;
    let ok = !stem.is_empty()
        // Letters, not bytes, the same as the app's screens count them.
        && name.chars().count() <= 100
        && stem.chars().all(|c| c.is_alphanumeric() || " ._-+()[]".contains(c));
    ok.then_some(name)
}

/// Which of the `wanted` games are running. `running` is the list of program
/// names from Windows, in any case. The answer keeps the order of `wanted`.
pub fn running_games(running: &[String], wanted: &[String]) -> Vec<String> {
    let running: Vec<String> = running.iter().map(|r| r.to_lowercase()).collect();
    wanted
        .iter()
        .filter_map(|w| normalize_exe(w))
        .filter(|w| running.contains(w))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_names_count_letters_like_the_screens_do() {
        let cyrillic = format!("{}.exe", "и".repeat(96));
        assert_eq!(normalize_exe(&cyrillic).as_deref(), Some(cyrillic.as_str()), "100 letters, 196 bytes");
        assert_eq!(normalize_exe(&format!("{}.exe", "и".repeat(97))), None);
    }

    #[test]
    fn cleans_up_names() {
        assert_eq!(normalize_exe(r"C:\Games\Counter-Strike 2\cs2.exe").as_deref(), Some("cs2.exe"));
        assert_eq!(normalize_exe("  \"FortniteClient-Win64-Shipping.EXE\" ").as_deref(), Some("fortniteclient-win64-shipping.exe"));
        assert_eq!(normalize_exe("RobloxPlayerBeta.exe").as_deref(), Some("robloxplayerbeta.exe"));
        assert_eq!(normalize_exe("cs2"), None, "needs .exe");
        assert_eq!(normalize_exe(".exe"), None);
        assert_eq!(normalize_exe("game;rm.exe"), None);
        assert_eq!(normalize_exe(""), None);
    }

    #[test]
    fn matches_running_programs() {
        let running = vec!["explorer.exe".to_string(), "CS2.exe".to_string(), "Discord.exe".to_string()];
        let wanted = vec!["valorant.exe".to_string(), r"D:\Steam\cs2.exe".to_string()];
        assert_eq!(running_games(&running, &wanted), vec!["cs2.exe".to_string()]);
        assert!(running_games(&running, &["notepad.exe".to_string()]).is_empty());
    }
}
