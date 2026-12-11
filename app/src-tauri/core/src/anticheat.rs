//! "FACEIT and PawnIO": a read-only row for one known clash between an
//! anti-cheat and a monitor app.
//!
//! LibreHardwareMonitor and FanControl read sensors through the PawnIO
//! driver, and FACEIT's anti-cheat has blocked PawnIO. With both on the PC,
//! FACEIT may refuse to start. TweakHawk only says so: it never changes,
//! closes or removes either app, and it installs no driver of its own.
//!
//! The row shows only when FACEIT is installed and one of those apps is
//! installed or running (LibreHardwareMonitor is often unzipped, not
//! installed). Either one alone shows nothing.

use crate::optimizers::{same_program, starts_as_words};

/// FACEIT's names in Windows' installed apps list, matched as whole words.
pub const FACEIT: &[&str] = &["faceit", "faceit anti-cheat", "faceit ac"];

/// One app that uses the PawnIO driver.
pub struct PawnIoApp {
    pub name: &'static str,
    pub installed: &'static [&'static str],
    pub exes: &'static [&'static str],
}

pub const PAWNIO_APPS: &[PawnIoApp] = &[
    PawnIoApp { name: "LibreHardwareMonitor", installed: &["librehardwaremonitor", "libre hardware monitor"], exes: &["librehardwaremonitor.exe"] },
    PawnIoApp { name: "FanControl", installed: &["fancontrol", "fan control"], exes: &["fancontrol.exe"] },
];

/// The row's tip.
pub const TIP: &str = "FACEIT has blocked the PawnIO driver these apps use. If FACEIT won't start, that's the likely reason. TweakHawk never changes or removes them.";

/// The PawnIO apps to name, in the list's order, or none when FACEIT isn't
/// installed.
pub fn faceit_clash(installed: &[String], running: &[String]) -> Vec<&'static str> {
    let faceit = installed.iter().any(|app| FACEIT.iter().any(|s| starts_as_words(app, s)));
    if !faceit {
        return Vec::new();
    }
    PAWNIO_APPS
        .iter()
        .filter(|a| {
            installed.iter().any(|app| a.installed.iter().any(|s| starts_as_words(app, s)))
                || running.iter().any(|exe| a.exes.iter().any(|e| same_program(exe, e)))
        })
        .map(|a| a.name)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn needs_faceit_and_a_pawnio_app() {
        assert_eq!(faceit_clash(&s(&["FACEIT", "LibreHardwareMonitor 0.9.4"]), &[]), vec!["LibreHardwareMonitor"]);
        assert_eq!(faceit_clash(&s(&["FACEIT Anti-Cheat"]), &s(&["LibreHardwareMonitor.exe"])), vec!["LibreHardwareMonitor"], "unzipped and running");
        assert_eq!(faceit_clash(&s(&["FACEIT AC", "Fan Control", "LibreHardwareMonitor"]), &[]), vec!["LibreHardwareMonitor", "FanControl"]);
        assert!(faceit_clash(&s(&["FACEIT"]), &[]).is_empty(), "FACEIT alone");
        assert!(faceit_clash(&s(&["LibreHardwareMonitor", "FanControl"]), &s(&["fancontrol.exe"])).is_empty(), "no FACEIT");
        assert!(faceit_clash(&s(&["Faceitfan Tools", "FanControl"]), &[]).is_empty(), "whole words only");
        assert!(faceit_clash(&[], &s(&["faceit.exe", "fancontrol.exe"])).is_empty(), "FACEIT must be installed");
    }

    #[test]
    fn the_tip_only_explains() {
        assert!(TIP.contains("never changes or removes"));
        assert!(!TIP.to_lowercase().contains("uninstall"));
    }
}
