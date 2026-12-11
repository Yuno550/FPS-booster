//! Anti-cheat rows, all read only.
//!
//! "FACEIT and PawnIO": one known clash between an anti-cheat and a monitor
//! app. LibreHardwareMonitor and FanControl read sensors through the PawnIO
//! driver, and FACEIT's anti-cheat has blocked PawnIO. With both on the PC,
//! FACEIT may refuse to start. TweakHawk only says so: it never changes,
//! closes or removes either app, and it installs no driver of its own. The
//! row shows only when FACEIT is installed and one of those apps is
//! installed or running (LibreHardwareMonitor is often unzipped, not
//! installed). Either one alone shows nothing.
//!
//! "Anti-cheat: <name>": is the PC ready to play? FACEIT, Riot Vanguard,
//! Battlefield 6 and Call of Duty now ask for the security features many
//! optimizers tell people to turn off: TPM 2.0, Secure Boot, VBS, Memory
//! Integrity and IOMMU. Each line says Ready, Not ready or Couldn't verify,
//! and how to turn it back on. TweakHawk only reads these. It never changes
//! Memory Integrity, VBS, Secure Boot, the TPM, BIOS or Windows Security,
//! and never tells anyone to turn them off.

use crate::model::{Check, Status};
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

// --- Ready to play ----------------------------------------------------------

/// One security feature an anti-cheat asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Feature {
    Tpm2,
    SecureBoot,
    Vbs,
    MemoryIntegrity,
    Iommu,
}

impl Feature {
    pub fn label(self) -> &'static str {
        match self {
            Feature::Tpm2 => "TPM 2.0",
            Feature::SecureBoot => "Secure Boot",
            Feature::Vbs => "VBS",
            Feature::MemoryIntegrity => "Memory Integrity",
            Feature::Iommu => "IOMMU",
        }
    }
}

/// Needed to play, or asked for on some PCs or accounts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Needs,
    MayAsk,
}

/// What one anti-cheat says it needs, as its maker published it.
pub struct AntiCheat {
    /// The row reads "Anti-cheat: {name}".
    pub name: &'static str,
    /// Names in Windows' installed apps list (see `game_name_matches`).
    pub installed: &'static [&'static str],
    pub features: &'static [(Feature, Level)],
    /// Riot asks for TPM 2.0 and Secure Boot only on Windows 11. On
    /// Windows 10 those two count as "may ask".
    pub win11_only: bool,
    /// Who says so, for the tip ("FACEIT says", with the month we checked).
    pub says: &'static str,
    /// One more sentence for this anti-cheat, or "".
    pub note: &'static str,
}

/// Checked against each maker's support pages, Dec 2026. Makers change
/// these often, so each tip names who says so and when.
pub const ANTI_CHEATS: &[AntiCheat] = &[
    AntiCheat {
        name: "FACEIT",
        installed: FACEIT,
        features: &[
            (Feature::Tpm2, Level::Needs),
            (Feature::SecureBoot, Level::Needs),
            (Feature::Vbs, Level::Needs),
            (Feature::Iommu, Level::Needs),
            (Feature::MemoryIntegrity, Level::MayAsk),
        ],
        win11_only: false,
        says: "FACEIT's support pages say this (checked Dec 2026).",
        note: "",
    },
    AntiCheat {
        name: "Riot Vanguard",
        installed: &["riot vanguard", "valorant", "league of legends"],
        features: &[
            (Feature::Tpm2, Level::Needs),
            (Feature::SecureBoot, Level::Needs),
            (Feature::MemoryIntegrity, Level::MayAsk),
            (Feature::Iommu, Level::MayAsk),
        ],
        win11_only: true,
        says: "Riot's support pages say this for VALORANT and League of Legends (checked Dec 2026). Riot's own Vanguard Pre-Check can confirm it.",
        note: "Vanguard's on-demand mode, which loads it only while you play, also needs Windows 11 25H2, VBS, Memory Integrity and IOMMU.",
    },
    AntiCheat {
        name: "Battlefield 6",
        installed: &["battlefield 6"],
        features: &[(Feature::Tpm2, Level::Needs), (Feature::SecureBoot, Level::Needs)],
        win11_only: false,
        says: "EA says Battlefield 6 needs these (checked Dec 2026).",
        note: "",
    },
    AntiCheat {
        name: "Call of Duty",
        installed: &["call of duty"],
        features: &[(Feature::Tpm2, Level::Needs), (Feature::SecureBoot, Level::Needs)],
        win11_only: false,
        says: "Activision says Black Ops 7 and newer need these (checked Dec 2026).",
        note: "",
    },
];

/// The PC's security features as read. None = couldn't verify.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Security {
    /// None, or what's wrong with the TPM when it isn't ready.
    pub tpm2: Option<Result<(), &'static str>>,
    pub secure_boot: Option<Result<(), &'static str>>,
    pub vbs: Option<bool>,
    pub memory_integrity: Option<bool>,
    pub iommu: Option<bool>,
}

impl Security {
    /// Builds it from the scan's readings.
    pub fn read(r: &crate::model::Readings) -> Security {
        let g = r.device_guard;
        Security {
            tpm2: r.tpm.and_then(tpm_state),
            secure_boot: match (r.secure_boot, r.uefi) {
                (_, Some(false)) => Some(Err("this PC starts in legacy BIOS mode")),
                (Some(1), _) => Some(Ok(())),
                (Some(0), _) => Some(Err("off")),
                _ => None,
            },
            vbs: g.map(|g| g.vbs_running).or(match r.memory_integrity {
                Some(1) => Some(true),
                _ => None,
            }),
            memory_integrity: g.map(|g| g.hvci_running).or(match r.memory_integrity {
                Some(1) => Some(true),
                Some(0) => Some(false),
                _ => None,
            }),
            iommu: g.and_then(|g| g.dma_protection),
        }
    }

    /// true = ready, false = not ready, None = couldn't verify.
    fn ready(&self, f: Feature) -> Option<bool> {
        match f {
            Feature::Tpm2 => self.tpm2.map(|t| t.is_ok()),
            Feature::SecureBoot => self.secure_boot.map(|t| t.is_ok()),
            Feature::Vbs => self.vbs,
            Feature::MemoryIntegrity => self.memory_integrity,
            Feature::Iommu => self.iommu,
        }
    }

    /// "off", "none found" and the like, for a feature that isn't ready.
    fn why_not(&self, f: Feature) -> &'static str {
        match f {
            Feature::Tpm2 => self.tpm2.and_then(|t| t.err()).unwrap_or("not ready"),
            Feature::SecureBoot => self.secure_boot.and_then(|t| t.err()).unwrap_or("off"),
            Feature::Iommu => "not found",
            Feature::Vbs | Feature::MemoryIntegrity => "off",
        }
    }
}

/// Some(Ok) = TPM 2.0 on and ready, Some(Err) = what's wrong, None =
/// couldn't verify.
pub fn tpm_state(t: crate::model::TpmReading) -> Option<Result<(), &'static str>> {
    if !t.present {
        return Some(Err("none found"));
    }
    if t.enabled == Some(false) || t.activated == Some(false) {
        return Some(Err("turned off"));
    }
    match t.major {
        Some(2) => Some(Ok(())),
        Some(_) => Some(Err("only TPM 1.2 found")),
        None => None,
    }
}

/// The TPM's main version from Win32_Tpm's SpecVersion ("2.0, 0, 1.59").
pub fn tpm_major(spec: &str) -> Option<u32> {
    let first = spec.split(',').next()?.trim();
    let major = first.split('.').next()?.trim();
    major.parse().ok().filter(|v| (1..=9).contains(v))
}

/// Game names as Windows lists them, made plain: lower case, without ™ ® ©,
/// with ':' and dashes read as spaces.
fn plain_name(s: &str) -> String {
    let s: String = s
        .to_lowercase()
        .chars()
        .filter(|c| !matches!(c, '™' | '®' | '©'))
        .map(|c| if matches!(c, ':' | '-' | '–' | '—' | '_') { ' ' } else { c })
        .collect();
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// "Call of Duty®: Black Ops 7" matches "call of duty", and "Battlefield™ 6"
/// matches "battlefield 6", but "Battlefield 60" and "Valorantish" don't.
pub fn game_name_matches(app: &str, name: &str) -> bool {
    let (app, name) = (plain_name(app), plain_name(name));
    app == name || app.strip_prefix(name.as_str()).is_some_and(|rest| rest.starts_with(' '))
}

/// The anti-cheats installed, in the list's order.
pub fn installed(apps: &[String]) -> Vec<&'static AntiCheat> {
    ANTI_CHEATS
        .iter()
        .filter(|a| apps.iter().any(|app| a.installed.iter().any(|n| game_name_matches(app, n))))
        .collect()
}

/// How to turn one feature back on. None of these are changed by TweakHawk.
fn how_to(f: Feature, legacy_bios: bool) -> &'static str {
    match f {
        Feature::Tpm2 => "TPM 2.0 is a setting in your PC's UEFI (BIOS), often called fTPM, PTT or Security Device. Your PC or motherboard maker's guide shows how to turn it on.",
        Feature::SecureBoot if legacy_bios => "Secure Boot needs UEFI mode, and moving a PC from legacy mode to UEFI can stop Windows starting unless its disk is converted first. Only do it with your PC or motherboard maker's guide.",
        Feature::SecureBoot => "Secure Boot is a setting in your PC's UEFI (BIOS). Your PC or motherboard maker's guide shows how to turn it on.",
        Feature::Vbs | Feature::MemoryIntegrity => "Turn Memory Integrity back on in Windows Security > Device security > Core isolation, then restart. That also starts VBS. Another tool or guide may have turned it off for fps.",
        Feature::Iommu => "IOMMU (VT-d on Intel, AMD-Vi on AMD) is a setting in your PC's UEFI (BIOS). Your PC or motherboard maker's guide shows how to turn it on. Windows calls it Kernel DMA Protection in System Information.",
    }
}

/// Said on every row.
pub const NEVER: &str = "TweakHawk only reads these and never changes them. It will never tell you to turn off Memory Integrity, VBS or Secure Boot.";

/// The source shown under the row.
pub const READY_SOURCE: &str = "Read from your installed apps and Windows' security status";

/// One row for each anti-cheat installed. Ready = Good, anything it needs
/// that's off = Warn, and couldn't verify = Unknown. No points off: the
/// score is about speed, and these are never changed by a fix.
pub fn ready_rows(apps: &[String], sec: &Security, windows_build: u32) -> Vec<Check> {
    let win11 = windows_build >= 22000;
    let legacy = sec.secure_boot == Some(Err("this PC starts in legacy BIOS mode"));
    installed(apps)
        .into_iter()
        .map(|a| {
            let mut ready = Vec::new();
            let mut not_ready = Vec::new();
            let mut unknown = Vec::new();
            let mut also = Vec::new();
            let mut steps: Vec<&str> = Vec::new();
            for &(f, level) in a.features {
                let level = if a.win11_only && !win11 && matches!(f, Feature::Tpm2 | Feature::SecureBoot) { Level::MayAsk } else { level };
                match (sec.ready(f), level) {
                    (Some(true), _) => ready.push(f.label().to_string()),
                    (Some(false), Level::Needs) => not_ready.push(format!("{} ({})", f.label(), sec.why_not(f))),
                    (None, Level::Needs) => unknown.push(f.label().to_string()),
                    (Some(false), Level::MayAsk) => also.push(format!("{} ({})", f.label(), sec.why_not(f))),
                    (None, Level::MayAsk) => {}
                }
                if sec.ready(f) == Some(false) {
                    let step = how_to(f, legacy);
                    if !steps.contains(&step) {
                        steps.push(step);
                    }
                }
            }
            let status = if !not_ready.is_empty() {
                Status::Warn
            } else if !unknown.is_empty() {
                Status::Unknown
            } else {
                Status::Good
            };
            let mut parts = Vec::new();
            if !not_ready.is_empty() {
                parts.push(format!("Not ready: {}.", not_ready.join(", ")));
            }
            if !unknown.is_empty() {
                parts.push(format!("Couldn't verify: {}.", unknown.join(", ")));
            }
            if !ready.is_empty() {
                let lead = if status == Status::Good { "Ready to play" } else { "Ready" };
                parts.push(format!("{lead}: {}.", ready.join(", ")));
            }
            if !also.is_empty() {
                parts.push(format!("It may also ask for {}.", also.join(", ")));
            }
            let mut tip: Vec<&str> = steps;
            if !unknown.is_empty() && unknown.iter().any(|u| u == "TPM 2.0") {
                tip.push("Windows lets only admins read the TPM. Run TweakHawk as admin, or open Windows Security > Device security to see it.");
            }
            if a.name == "FACEIT" && !win11 {
                tip.push("FACEIT says Windows 10 PCs need 22H2 with Extended Security Updates from Oct 14, 2026, and Windows 11 by October 2027.");
            }
            if !a.note.is_empty() {
                tip.push(a.note);
            }
            tip.push(a.says);
            tip.push(NEVER);
            Check::new(&format!("Anti-cheat: {}", a.name), status, parts.join(" "), 0, tip.join(" ")).from_source(READY_SOURCE)
        })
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
    use crate::model::TpmReading;

    fn tip_of(c: &Check) -> String {
        c.tip.clone().unwrap_or_default()
    }

    fn all_ready() -> Security {
        Security { tpm2: Some(Ok(())), secure_boot: Some(Ok(())), vbs: Some(true), memory_integrity: Some(true), iommu: Some(true) }
    }

    #[test]
    fn finds_anti_cheats_by_whole_names() {
        let names = |v: &[&str]| installed(&s(v)).iter().map(|a| a.name).collect::<Vec<_>>();
        assert_eq!(names(&["Call of Duty®: Black Ops 7", "Battlefield™ 6"]), vec!["Battlefield 6", "Call of Duty"]);
        assert_eq!(names(&["VALORANT", "FACEIT AC"]), vec!["FACEIT", "Riot Vanguard"]);
        assert_eq!(names(&["Riot Vanguard"]), vec!["Riot Vanguard"]);
        assert_eq!(names(&["League of Legends"]), vec!["Riot Vanguard"]);
        assert!(names(&["Battlefield 1", "Battlefield 60", "Valorantish", "Call of Dutyfree", "Faceitfan"]).is_empty());
        assert!(names(&[]).is_empty());
    }

    #[test]
    fn ready_when_everything_is_on() {
        let rows = ready_rows(&s(&["FACEIT"]), &all_ready(), 26100);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].area, "Anti-cheat: FACEIT");
        assert_eq!(rows[0].status, Status::Good);
        assert_eq!(rows[0].penalty, 0);
        assert!(rows[0].detail.starts_with("Ready to play: TPM 2.0, Secure Boot, VBS, IOMMU, Memory Integrity."), "{}", rows[0].detail);
        assert!(rows[0].tip.as_deref().unwrap_or_default().contains(NEVER));
        assert_eq!(rows[0].source.as_deref(), Some(READY_SOURCE));
    }

    #[test]
    fn says_what_is_not_ready_and_how_to_fix_it() {
        let sec = Security { secure_boot: Some(Err("off")), memory_integrity: Some(false), vbs: Some(false), ..all_ready() };
        let rows = ready_rows(&s(&["FACEIT"]), &sec, 26100);
        let r = &rows[0];
        assert_eq!(r.status, Status::Warn);
        assert_eq!(r.penalty, 0, "no points off");
        assert!(r.detail.starts_with("Not ready: Secure Boot (off), VBS (off)."), "{}", r.detail);
        assert!(r.detail.contains("It may also ask for Memory Integrity (off)."), "{}", r.detail);
        assert!(tip_of(r).contains("Core isolation"));
        assert_eq!(tip_of(r).matches("Turn Memory Integrity back on").count(), 1, "one step for VBS and Memory Integrity");
        assert!(tip_of(r).contains("UEFI (BIOS)"));
        for bad in ["turn off", "disable", "bcdedit"] {
            let without_never = tip_of(r).replace(NEVER, "");
            assert!(!without_never.to_lowercase().contains(bad), "never suggests {bad}");
        }
    }

    #[test]
    fn couldnt_verify_is_honest() {
        let sec = Security { tpm2: None, iommu: None, ..all_ready() };
        let r = &ready_rows(&s(&["FACEIT"]), &sec, 26100)[0];
        assert_eq!(r.status, Status::Unknown);
        assert!(r.detail.starts_with("Couldn't verify: TPM 2.0, IOMMU."), "{}", r.detail);
        assert!(tip_of(r).contains("only admins read the TPM"));
        let r = &ready_rows(&s(&["Battlefield 6"]), &Security::default(), 26100)[0];
        assert_eq!(r.status, Status::Unknown);
        assert!(!r.detail.contains("Ready"), "{}", r.detail);
    }

    #[test]
    fn riot_asks_for_tpm_and_secure_boot_only_on_windows_11() {
        let sec = Security { tpm2: Some(Err("none found")), secure_boot: Some(Err("off")), ..all_ready() };
        let w11 = &ready_rows(&s(&["VALORANT"]), &sec, 22631)[0];
        assert_eq!(w11.status, Status::Warn);
        assert!(w11.detail.contains("Not ready: TPM 2.0 (none found), Secure Boot (off)."), "{}", w11.detail);
        let w10 = &ready_rows(&s(&["VALORANT"]), &sec, 19045)[0];
        assert_eq!(w10.status, Status::Good, "{}", w10.detail);
        assert!(w10.detail.contains("It may also ask for TPM 2.0 (none found), Secure Boot (off)."), "{}", w10.detail);
        assert!(tip_of(w11).contains("on-demand mode"));
    }

    #[test]
    fn legacy_bios_gets_the_careful_step() {
        let sec = Security { secure_boot: Some(Err("this PC starts in legacy BIOS mode")), ..all_ready() };
        let r = &ready_rows(&s(&["Call of Duty"]), &sec, 26100)[0];
        assert!(r.detail.contains("Secure Boot (this PC starts in legacy BIOS mode)"));
        assert!(tip_of(r).contains("converted first"));
    }

    #[test]
    fn faceit_on_windows_10_gets_the_date() {
        let r = &ready_rows(&s(&["FACEIT"]), &all_ready(), 19045)[0];
        assert!(tip_of(r).contains("Oct 14, 2026"));
        let r = &ready_rows(&s(&["FACEIT"]), &all_ready(), 26100)[0];
        assert!(!tip_of(r).contains("Oct 14, 2026"));
    }

    #[test]
    fn reads_the_tpm() {
        assert_eq!(tpm_major("2.0, 0, 1.59"), Some(2));
        assert_eq!(tpm_major("1.2, 2, 3"), Some(1));
        assert_eq!(tpm_major(""), None);
        assert_eq!(tpm_major("Not Supported"), None);
        let t = |present, major, enabled, activated| tpm_state(TpmReading { present, major, enabled, activated });
        assert_eq!(t(true, Some(2), Some(true), Some(true)), Some(Ok(())));
        assert_eq!(t(true, Some(2), None, None), Some(Ok(())));
        assert_eq!(t(false, None, None, None), Some(Err("none found")));
        assert_eq!(t(true, Some(1), Some(true), Some(true)), Some(Err("only TPM 1.2 found")));
        assert_eq!(t(true, Some(2), Some(false), Some(true)), Some(Err("turned off")));
        assert_eq!(t(true, None, Some(true), Some(true)), None);
    }

    #[test]
    fn security_from_readings() {
        use crate::model::{DeviceGuardReading, Readings};
        let mut r = Readings::blank();
        assert_eq!(Security::read(&r), Security::default());
        r.secure_boot = Some(1);
        r.device_guard = Some(DeviceGuardReading { vbs_running: true, hvci_running: false, dma_protection: Some(true) });
        r.tpm = Some(TpmReading { present: true, major: Some(2), enabled: Some(true), activated: Some(true) });
        assert_eq!(Security::read(&r), Security { tpm2: Some(Ok(())), secure_boot: Some(Ok(())), vbs: Some(true), memory_integrity: Some(false), iommu: Some(true) });
        r.device_guard = None;
        r.memory_integrity = Some(0);
        r.uefi = Some(false);
        let s = Security::read(&r);
        assert_eq!((s.vbs, s.memory_integrity, s.iommu), (None, Some(false), None));
        assert_eq!(s.secure_boot, Some(Err("this PC starts in legacy BIOS mode")));
    }
}
