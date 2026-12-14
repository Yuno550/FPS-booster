//! "Background noise": what runs besides Windows itself, and the common
//! sources of background wake-ups in games (Widgets, cloud sync, Store apps,
//! tips and ads, overlays, RGB suites). Only reads and judges. Nothing here
//! closes, pauses or changes a program.
//!
//! Overlays and RGB suites are only ever listed. Overlays draw inside the
//! game, so TweakHawk never slows or closes them.

use crate::model::{BackgroundNoise, NoiseSource, NoisyApp, OverlayFinding, ProcessSample, RegReading};
use crate::parse::contains_word;
use crate::preview::{registry_targets, RegTarget};
use crate::backup::RegData;

/// How many programs the card lists.
pub const TOP: usize = 5;

/// Windows' own programs, without ".exe". They're part of Windows, so they
/// don't count as background noise and never show on the card. Defender's
/// programs are here too: they're listed, never changed.
pub const WINDOWS_OWN: &[&str] = &[
    "idle",
    "system",
    "system idle process",
    "registry",
    "memory compression",
    "secure system",
    "smss",
    "csrss",
    "wininit",
    "winlogon",
    "services",
    "lsass",
    "lsaiso",
    "svchost",
    "fontdrvhost",
    "dwm",
    "explorer",
    "sihost",
    "taskhostw",
    "ctfmon",
    "runtimebroker",
    "searchhost",
    "searchindexer",
    "searchapp",
    "searchprotocolhost",
    "searchfilterhost",
    "startmenuexperiencehost",
    "shellexperiencehost",
    "shellhost",
    "textinputhost",
    "lockapp",
    "applicationframehost",
    "systemsettings",
    "systemsettingsbroker",
    "useroobebroker",
    "dllhost",
    "conhost",
    "spoolsv",
    "wudfhost",
    "audiodg",
    "wmiprvse",
    "dashost",
    "sgrmbroker",
    "smartscreen",
    "msmpeng",
    "nissrv",
    "mpdefendercoreservice",
    "securityhealthservice",
    "securityhealthsystray",
    "wlanext",
    "unsecapp",
    "backgroundtaskhost",
    "crossdeviceresume",
    "dataexchangehost",
    "compattelrunner",
    "musnotification",
    "trustedinstaller",
    "tiworker",
    // Windows Update and its helpers, Defender's scanners and the Windows
    // installer: busy while they work, never something to close.
    "mousocoreworker",
    "usoclient",
    "wuauclt",
    "waasmedicagent",
    "sihclient",
    "mpcmdrun",
    "mssense",
    "msiexec",
    "dismhost",
    // This app, under its name since the rename and before it.
    "tweakhawk",
    "frameforge",
];

/// Widgets' own programs. Not the shared WebView2 runtime
/// ("msedgewebview2"): TweakHawk and many other apps run on it too, so it
/// says nothing about Widgets.
pub const WIDGETS: &[&str] = &["widgets", "widgetservice"];

/// Cloud sync apps.
pub const CLOUD: &[&str] = &["onedrive", "dropbox", "googledrivefs", "iclouddrive", "icloudservices", "boxsync", "megasync"];

/// In-game overlays. Listed only: they draw inside the game.
pub const OVERLAYS: &[&str] = &[
    "discord",
    "overwolf",
    "gameoverlayui",
    "nvidia overlay",
    "rtss",
    "msiafterburner",
    "gamebar",
    "medal",
    // Same names as overlays::KNOWN, so both cards agree.
    "gameoverlayui64",
    "amdow",
    "medalencoder",
    "gamebarpresencewriter",
];

/// RGB and device suites. Listed only here (Game mode may calm them).
pub const RGB: &[&str] = &[
    "icue",
    "armourycrate",
    "armourycrate.service",
    "asus_framework",
    "lightingservice",
    "lghub",
    "lghub_agent",
    "razer synapse",
    "razer synapse 3",
    "razer central",
    "steelseriesgg",
    "steelseriesengine",
    "nzxt cam",
    "signalrgb",
    "openrgb",
];

/// Startup apps that keep running in the background after you sign in:
/// cloud sync, launchers, chat, updaters and RGB suites. Shown with a
/// "Runs in the background" tag on the startup fix. Never picked for you
/// because of it.
pub const NOISY_STARTUP: &[&str] = &[
    "OneDrive",
    "Teams",
    "Dropbox",
    "GoogleDrive",
    "iCloud",
    "Steam",
    "Epic",
    "EADesktop",
    "Battle.net",
    "Ubisoft",
    "Riot",
    "Overwolf",
    "Discord",
    "Spotify",
    "Skype",
    "Adobe",
    "Creative Cloud",
    "MicrosoftEdgeAutoLaunch",
    "iCUE",
    "Armoury",
    "LGHUB",
    "Razer",
    "SteelSeries",
    "NZXT",
    "SignalRGB",
    "Wallpaper",
];

pub fn is_noisy_startup(name: &str, command: &str) -> bool {
    let text = format!("{name} {command}");
    NOISY_STARTUP.iter().any(|w| contains_word(&text, w, false))
}

/// A program's name without ".exe", any case.
pub fn bare(name: &str) -> String {
    let lower = name.trim().to_lowercase();
    lower.strip_suffix(".exe").map(str::to_string).unwrap_or(lower)
}

fn on(list: &[&str], name: &str) -> bool {
    let b = bare(name);
    list.iter().any(|w| *w == b)
}

pub fn is_windows_own(name: &str) -> bool {
    on(WINDOWS_OWN, name)
}

/// Adds up programs that run as many processes (Chrome, Discord...), keeping
/// the first spelling seen, without ".exe". CPU to one decimal.
pub fn group(rows: &[ProcessSample]) -> Vec<ProcessSample> {
    let mut out: Vec<ProcessSample> = Vec::new();
    for row in rows {
        let name = row
            .name
            .strip_suffix(".exe")
            .or_else(|| row.name.strip_suffix(".EXE"))
            .unwrap_or(&row.name);
        if name.trim().is_empty() {
            continue;
        }
        match out.iter_mut().find(|p| p.name.eq_ignore_ascii_case(name)) {
            Some(p) => {
                p.cpu += row.cpu;
                p.ram_mb += row.ram_mb;
            }
            None => out.push(ProcessSample {
                name: name.to_string(),
                cpu: row.cpu,
                ram_mb: row.ram_mb,
            }),
        }
    }
    for p in &mut out {
        p.cpu = (p.cpu * 10.0).round() / 10.0;
    }
    out
}

/// The registry values the Calm Windows checks read: everything the
/// "widgets" and "tips" fixes set, so the check and the fix agree.
pub fn calm_reads() -> Vec<RegTarget> {
    let mut v = registry_targets("widgets", false, None);
    v.extend(registry_targets("tips", false, None));
    v
}

/// Whether a fix still has work to do: some value it sets reads differently
/// now. A value that wasn't read at all doesn't count, so a PC we couldn't
/// read is never flagged. Not set counts, because Windows' default is on.
pub fn still_on(id: &str, regs: &[RegReading]) -> bool {
    registry_targets(id, false, None).iter().any(|tg| {
        let want = match tg.new {
            RegData::Dword(n) => n,
            _ => return false,
        };
        regs.iter()
            .find(|r| r.path.eq_ignore_ascii_case(tg.path) && r.name.eq_ignore_ascii_case(tg.name))
            .is_some_and(|r| r.error.is_none() && r.value != Some(want))
    })
}

/// Why Windows wouldn't give one of the values a fix sets, if it didn't.
pub fn read_error(id: &str, regs: &[RegReading]) -> Option<String> {
    registry_targets(id, false, None).iter().find_map(|tg| {
        regs.iter()
            .find(|r| r.path.eq_ignore_ascii_case(tg.path) && r.name.eq_ignore_ascii_case(tg.name))
            .and_then(|r| r.error.clone())
    })
}

/// The Background noise card, from the process list and the registry.
/// `processes` is None when the list couldn't be read.
/// `overlays` is what `overlays::find` judged, shown on the card with
/// where to turn each one off.
pub fn summary(processes: Option<&[ProcessSample]>, regs: &[RegReading], is_win11: bool, store_apps_fix: bool, overlays: Vec<OverlayFinding>) -> BackgroundNoise {
    let grouped: Vec<ProcessSample> = processes.map(group).unwrap_or_default().into_iter().filter(|p| !is_windows_own(&p.name)).collect();

    let mut top = grouped.clone();
    top.sort_by(|a, b| b.ram_mb.total_cmp(&a.ram_mb).then(b.cpu.total_cmp(&a.cpu)).then(a.name.cmp(&b.name)));
    let top: Vec<NoisyApp> = top
        .into_iter()
        .take(TOP)
        .map(|p| NoisyApp {
            name: p.name,
            ram_mb: p.ram_mb.max(0.0).round() as u32,
            cpu: p.cpu.max(0.0),
        })
        .collect();

    let running = |list: &[&str]| -> Vec<String> { grouped.iter().filter(|p| on(list, &p.name)).map(|p| p.name.clone()).collect() };
    let mut sources = Vec::new();
    let mut add = |id: &str, apps: Vec<String>, fix: Option<&str>| {
        sources.push(NoiseSource {
            id: id.into(),
            apps,
            fix: fix.map(str::to_string),
        })
    };

    let widgets_apps = running(WIDGETS);
    let widgets_fix = is_win11 && still_on("widgets", regs);
    if widgets_fix || !widgets_apps.is_empty() {
        add("widgets", widgets_apps, widgets_fix.then_some("widgets"));
    }
    let cloud = running(CLOUD);
    if !cloud.is_empty() {
        add("cloud", cloud, None);
    }
    if store_apps_fix {
        add("storeApps", Vec::new(), Some("bgapps"));
    }
    if still_on("tips", regs) {
        add("tips", Vec::new(), Some("tips"));
    }
    let overlay_apps = running(OVERLAYS);
    if !overlay_apps.is_empty() || !overlays.is_empty() {
        add("overlays", overlay_apps, None);
    }
    let rgb = running(RGB);
    if !rgb.is_empty() {
        add("rgb", rgb, None);
    }

    BackgroundNoise {
        count: processes.map(|_| grouped.len() as u32),
        top,
        sources,
        overlays,
        bloat: Vec::new(),
    }
}

/// Which suite each RGB program belongs to. One suite often runs several
/// programs (G HUB runs lghub and lghub_agent), so the RGB row counts suites.
const RGB_SUITE: &[(&str, &str)] = &[
    ("icue", "Corsair iCUE"),
    ("armourycrate", "ASUS Armoury Crate"),
    ("armourycrate.service", "ASUS Armoury Crate"),
    ("asus_framework", "ASUS Armoury Crate"),
    ("lightingservice", "ASUS Armoury Crate"),
    ("lghub", "Logitech G HUB"),
    ("lghub_agent", "Logitech G HUB"),
    ("razer synapse", "Razer Synapse"),
    ("razer synapse 3", "Razer Synapse"),
    ("razer central", "Razer Synapse"),
    ("steelseriesgg", "SteelSeries GG"),
    ("steelseriesengine", "SteelSeries GG"),
    ("nzxt cam", "NZXT CAM"),
    ("signalrgb", "SignalRGB"),
    ("openrgb", "OpenRGB"),
];

/// The RGB and device suites running now, each named once.
pub fn rgb_running(processes: Option<&[ProcessSample]>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for p in processes.map(group).unwrap_or_default() {
        let b = bare(&p.name);
        let Some((_, suite)) = RGB_SUITE.iter().find(|(exe, _)| *exe == b) else { continue };
        if !out.iter().any(|s| s == suite) {
            out.push((*suite).to_string());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paths::*;

    fn p(name: &str, cpu: f64, ram: f64) -> ProcessSample {
        ProcessSample { name: name.into(), cpu, ram_mb: ram }
    }

    fn reg(path: &str, name: &str, value: Option<u32>) -> RegReading {
        RegReading { path: path.into(), name: name.into(), value, error: None }
    }

    /// Every Calm Windows value read, all set to `value`.
    fn all_regs(value: Option<u32>) -> Vec<RegReading> {
        calm_reads().iter().map(|tg| reg(tg.path, tg.name, value)).collect()
    }

    #[test]
    fn counts_programs_not_processes_and_skips_windows() {
        let rows = vec![
            p("chrome.exe", 1.0, 300.0),
            p("chrome.exe", 2.0, 200.0),
            p("svchost.exe", 9.0, 900.0),
            p("System", 1.0, 1.0),
            p("TweakHawk.exe", 3.0, 80.0),
            p("Discord.exe", 0.5, 250.0),
            p("OneDrive.exe", 0.1, 90.0),
        ];
        let n = summary(Some(rows.as_slice()), &[], true, false, Vec::new());
        assert_eq!(n.count, Some(3), "chrome, Discord, OneDrive");
        assert_eq!(n.top[0].name, "chrome");
        assert_eq!(n.top[0].ram_mb, 500);
        assert_eq!(n.top[0].cpu, 3.0);
        assert!(n.top.iter().all(|a| !is_windows_own(&a.name)));
    }

    #[test]
    fn top_list_is_short_and_ordered() {
        let rows: Vec<ProcessSample> = (0..9).map(|i| p(&format!("app{i}.exe"), i as f64, 100.0 * i as f64)).collect();
        let n = summary(Some(rows.as_slice()), &[], true, false, Vec::new());
        assert_eq!(n.top.len(), TOP);
        assert_eq!(n.top[0].name, "app8");
        assert!(n.top.windows(2).all(|w| w[0].ram_mb >= w[1].ram_mb));
    }

    #[test]
    fn no_process_list_means_no_count() {
        let n = summary(None, &[], true, false, Vec::new());
        assert_eq!(n.count, None);
        assert!(n.top.is_empty());
    }

    #[test]
    fn overlays_and_rgb_are_listed_without_a_fix() {
        let rows = vec![p("Discord.exe", 0.2, 200.0), p("Overwolf.exe", 0.1, 150.0), p("iCUE.exe", 0.3, 120.0), p("lghub.exe", 0.1, 90.0)];
        let n = summary(Some(rows.as_slice()), &[], true, false, Vec::new());
        let overlays = n.sources.iter().find(|s| s.id == "overlays").unwrap();
        assert_eq!(overlays.apps, vec!["Discord", "Overwolf"]);
        assert_eq!(overlays.fix, None);
        let rgb = n.sources.iter().find(|s| s.id == "rgb").unwrap();
        assert_eq!(rgb.apps, vec!["iCUE", "lghub"]);
        assert_eq!(rgb.fix, None);
    }

    #[test]
    fn widgets_are_flagged_from_the_registry_or_a_running_widget() {
        // Not set: Windows' default, so Widgets are on.
        let n = summary(Some(&[][..]), &all_regs(None), true, false, Vec::new());
        let w = n.sources.iter().find(|s| s.id == "widgets").unwrap();
        assert_eq!(w.fix.as_deref(), Some("widgets"));
        // Already off, but Widgets is still running: info only.
        let rows = vec![p("Widgets.exe", 0.4, 120.0), p("WidgetService.exe", 0.1, 60.0)];
        let n = summary(Some(rows.as_slice()), &all_regs(Some(0)), true, false, Vec::new());
        let w = n.sources.iter().find(|s| s.id == "widgets").unwrap();
        assert_eq!(w.apps, vec!["Widgets", "WidgetService"]);
        assert_eq!(w.fix, None);
        // WebView2 alone (TweakHawk itself, Teams, many apps) is not Widgets.
        let rows = vec![p("msedgewebview2.exe", 0.4, 120.0)];
        let n = summary(Some(rows.as_slice()), &all_regs(Some(0)), true, false, Vec::new());
        assert!(n.sources.iter().all(|s| s.id != "widgets"));
        // Windows 10 has no Widgets button: no fix.
        let n = summary(Some(&[][..]), &all_regs(None), false, false, Vec::new());
        assert!(n.sources.iter().all(|s| s.id != "widgets"));
    }

    #[test]
    fn tips_flagged_until_every_switch_is_off() {
        assert!(!still_on("tips", &[]), "nothing read, nothing flagged");
        assert!(still_on("tips", &all_regs(None)));
        assert!(still_on("tips", &all_regs(Some(1))));
        assert!(!still_on("tips", &all_regs(Some(0))));
        let mut regs = all_regs(Some(0));
        regs.iter_mut().find(|r| r.path == ADVERTISING).unwrap().value = Some(1);
        assert!(still_on("tips", &regs));
        assert!(!still_on("widgets", &regs));
        let n = summary(Some(&[][..]), &regs, true, false, Vec::new());
        assert_eq!(n.sources.iter().find(|s| s.id == "tips").unwrap().fix.as_deref(), Some("tips"));
    }

    #[test]
    fn cloud_and_store_apps() {
        let rows = vec![p("OneDrive.exe", 0.1, 90.0), p("Dropbox.exe", 0.1, 80.0)];
        let n = summary(Some(rows.as_slice()), &all_regs(Some(0)), true, true, Vec::new());
        let ids: Vec<&str> = n.sources.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, vec!["cloud", "storeApps"]);
        assert_eq!(n.sources[0].apps, vec!["OneDrive", "Dropbox"]);
        assert_eq!(n.sources[0].fix, None);
        assert_eq!(n.sources[1].fix.as_deref(), Some("bgapps"));
    }

    #[test]
    fn a_quiet_pc_has_no_sources() {
        let rows = vec![p("svchost.exe", 1.0, 50.0), p("notepad.exe", 0.0, 10.0)];
        let n = summary(Some(rows.as_slice()), &all_regs(Some(0)), true, false, Vec::new());
        assert!(n.sources.is_empty());
        assert_eq!(n.count, Some(1));
    }

    #[test]
    fn noisy_startup_apps() {
        assert!(is_noisy_startup("OneDrive", r#""C:\Users\a\AppData\Local\Microsoft\OneDrive\OneDrive.exe" /background"#));
        assert!(is_noisy_startup("com.squirrel.Teams.Teams", ""));
        assert!(is_noisy_startup("Steam", ""));
        assert!(is_noisy_startup("Corsair iCUE5 Software", ""));
        assert!(!is_noisy_startup("Realtek HD Audio Manager", "RtkAudUService64.exe"));
        assert!(!is_noisy_startup("SecurityHealth", "SecurityHealthSystray.exe"));
    }

    #[test]
    fn calm_reads_cover_both_fixes() {
        let reads = calm_reads();
        assert_eq!(reads.len(), registry_targets("widgets", false, None).len() + registry_targets("tips", false, None).len());
        assert!(reads.iter().all(|tg| tg.path.starts_with(r"HKCU:\")));
        assert!(reads.iter().any(|tg| tg.path == EXPLORER_ADVANCED && tg.name == "TaskbarDa"));
    }

    #[test]
    fn names_compare_without_exe_or_case() {
        assert_eq!(bare(" OneDrive.EXE "), "onedrive");
        assert!(is_windows_own("SvcHost.exe"));
        assert!(!is_windows_own("chrome.exe"));
    }

    #[test]
    fn every_rgb_program_has_a_suite_and_one_suite_counts_once() {
        for name in RGB {
            assert!(RGB_SUITE.iter().any(|(exe, _)| exe == name), "{name} has no suite");
        }
        let rows = [p("lghub.exe", 1.0, 50.0), p("lghub_agent.exe", 1.0, 40.0), p("chrome.exe", 1.0, 40.0)];
        assert_eq!(rgb_running(Some(&rows)), vec!["Logitech G HUB".to_string()]);
        let rows = [p("lghub.exe", 1.0, 50.0), p("iCUE.exe", 1.0, 40.0), p("ArmouryCrate.Service.exe", 1.0, 40.0)];
        assert_eq!(rgb_running(Some(&rows)).len(), 3);
    }

    #[test]
    fn the_overlays_list_holds_every_known_overlay_program() {
        for o in &crate::overlays::KNOWN {
            for exe in o.exes {
                assert!(OVERLAYS.contains(exe), "{exe} missing from OVERLAYS");
            }
        }
    }

}
