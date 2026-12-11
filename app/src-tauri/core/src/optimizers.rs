//! "Other optimizers found": a read-only row that says when another
//! optimizer or game booster is installed or running. Two tools that change
//! the same settings can undo each other's changes, and Drift Guard then shows
//! changes TweakHawk didn't make. TweakHawk never changes, closes or
//! removes any of them.
//!
//! The list is TweakHawk's own and short on purpose: tools that change
//! Windows settings, services or process priorities for speed. Monitoring
//! and overclocking tools (like MSI Afterburner) aren't on it, and neither
//! are antivirus apps.

/// One tool: its name as shown, the start of its name in Windows' installed
/// apps list (matched as whole words), and the program names it runs as, for
/// copies that aren't installed. All lower case.
pub struct Known {
    pub name: &'static str,
    pub installed: &'static [&'static str],
    pub exes: &'static [&'static str],
}

pub const KNOWN: &[Known] = &[
    Known { name: "Razer Cortex", installed: &["razer cortex"], exes: &["razercortex.exe"] },
    Known { name: "Advanced SystemCare", installed: &["advanced systemcare", "iobit advanced systemcare"], exes: &[] },
    Known { name: "Wise Game Booster", installed: &["wise game booster"], exes: &["wisegamebooster.exe"] },
    Known { name: "Wise Care 365", installed: &["wise care 365"], exes: &[] },
    Known { name: "Smart Game Booster", installed: &["smart game booster"], exes: &[] },
    Known { name: "Game Fire", installed: &["game fire"], exes: &[] },
    Known { name: "Process Lasso", installed: &["process lasso"], exes: &["processlasso.exe", "processgovernor.exe"] },
    Known { name: "Hone", installed: &["hone"], exes: &[] },
    Known { name: "optimizerDuck", installed: &["optimizerduck"], exes: &["optimizerduck.exe"] },
    Known { name: "CCleaner", installed: &["ccleaner"], exes: &[] },
    Known { name: "Ashampoo WinOptimizer", installed: &["ashampoo winoptimizer"], exes: &[] },
    Known { name: "AVG TuneUp", installed: &["avg tuneup", "avg pc tuneup"], exes: &[] },
    Known { name: "Avast Cleanup", installed: &["avast cleanup", "avast cleanup premium"], exes: &[] },
    Known { name: "Glary Utilities", installed: &["glary utilities"], exes: &[] },
    Known { name: "Auslogics BoostSpeed", installed: &["auslogics boostspeed"], exes: &[] },
    Known { name: "Norton Utilities", installed: &["norton utilities", "norton utilities premium", "norton utilities ultimate"], exes: &[] },
];

/// `name` is `start`, maybe with a version or "(x64)" after it: "Hone" and
/// "Process Lasso 15.0" match, "Honeywell Home" and "CCleaner Browser" (a
/// web browser) don't.
pub(crate) fn starts_as_words(name: &str, start: &str) -> bool {
    let n = name.trim().to_lowercase();
    let Some(rest) = n.strip_prefix(start) else { return false };
    let rest = rest.trim_start();
    rest.is_empty() || rest.starts_with(|c: char| c.is_ascii_digit() || c == '(' || c == 'v' && rest[1..].starts_with(|d: char| d.is_ascii_digit()))
}

/// "RazerCortex.exe" and "razercortex" are the same program.
pub(crate) fn same_program(running: &str, known: &str) -> bool {
    let plain = |x: &str| {
        let x = x.trim().to_lowercase();
        x.strip_suffix(".exe").map(str::to_string).unwrap_or(x)
    };
    plain(running) == plain(known)
}

/// The tools on the list found in `installed` (names from Windows' installed
/// apps list) or `running` (program names, like "razercortex.exe"), in the
/// list's order, each once.
pub fn found(installed: &[String], running: &[String]) -> Vec<&'static str> {
    KNOWN
        .iter()
        .filter(|k| {
            installed.iter().any(|app| k.installed.iter().any(|s| starts_as_words(app, s)))
                || running.iter().any(|exe| k.exes.iter().any(|e| same_program(exe, e)))
        })
        .map(|k| k.name)
        .collect()
}

/// The row's tip.
pub const TIP: &str = "TweakHawk never changes, closes or removes these. Two tools that change the same settings can undo each other's changes, and Drift Guard may then show changes TweakHawk didn't make. If you keep one, turn off its game tweaks while you test TweakHawk's";

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn finds_tools_by_installed_name_or_program() {
        let installed = s(&["Razer Cortex", "Process Lasso 15.0", "Steam", "Hone"]);
        assert_eq!(found(&installed, &[]), vec!["Razer Cortex", "Process Lasso", "Hone"]);
        assert_eq!(found(&[], &s(&["OptimizerDuck.exe", "discord.exe"])), vec!["optimizerDuck"]);
        assert_eq!(found(&s(&["Process Lasso"]), &s(&["ProcessLasso.exe"])), vec!["Process Lasso"], "once each");
        assert_eq!(found(&[], &s(&["RazerCortex"])), vec!["Razer Cortex"], "with or without .exe");
    }

    #[test]
    fn whole_words_only() {
        assert!(found(&s(&["Honeywell Home", "CCleaner Browser", "Wise Game Boosters Club"]), &[]).is_empty());
        assert_eq!(found(&s(&["CCleaner (x64)", "Avast Cleanup Premium", "Glary Utilities v6"]), &[]), vec!["CCleaner", "Avast Cleanup", "Glary Utilities"]);
        assert!(found(&s(&["MSI Afterburner", "Windows Defender", "TweakHawk"]), &[]).is_empty(), "not on the list");
        assert!(starts_as_words("AVG TuneUp", "avg tuneup"));
        assert!(starts_as_words("CCleaner6", "ccleaner"), "a version number right after");
        assert!(!starts_as_words("Hone", "hones"));
    }

    #[test]
    fn the_tip_promises_nothing_is_changed() {
        assert!(TIP.contains("never changes, closes or removes"));
        assert!(!TIP.to_lowercase().contains("uninstall"), "TweakHawk never suggests removing an app");
    }
}
