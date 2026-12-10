//! The Bloatware Radar, and the background blockers for Store apps and
//! browsers.
//!
//! The radar only reads: which preinstalled Store apps are on this PC, what
//! each does, and the RAM it uses now. TweakHawk never removes an app. The
//! card opens Settings > Apps > Installed apps, where you remove it
//! yourself.
//!
//! The Store fix only adds noisy apps from the catalog below to the PC's
//! "never run in the background" list (LetAppsRunInBackground_ForceDeny-
//! TheseApps). Entries already there stay, in their order. The browser fix
//! only writes a policy value that isn't set yet. Windows Security, the
//! Store, Gaming Services, the Xbox app, graphics driver panels and Windows'
//! own parts are never listed, flagged or blocked.

use crate::backup::RegData;
use crate::model::BloatFinding;
use crate::paths::{APP_PRIVACY, CHROME_POLICY, EDGE_POLICY};
use crate::preview::RegTarget;
use crate::state::Verdict;

/// One preinstalled app the radar knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Known {
    /// The package name (the part of the full name before the first "_").
    pub name: &'static str,
    /// Its name as Windows shows it.
    pub label: &'static str,
    /// What it does, in plain words.
    pub what: &'static str,
    /// The Store fix may keep it from running in the background. Music and
    /// video apps aren't, so their downloads and background playback keep
    /// working, and the Copilot app is left to the Copilot row.
    pub background: bool,
}

const fn k(name: &'static str, label: &'static str, what: &'static str, background: bool) -> Known {
    Known { name, label, what, background }
}

/// Preinstalled apps many people never open. Only ever listed by the radar.
pub const CATALOG: &[Known] = &[
    k("Microsoft.YourPhone", "Phone Link", "Shows your phone's texts, calls and photos on the PC. It keeps running to stay in sync.", true),
    k("MicrosoftTeams", "Microsoft Teams (free)", "The free, personal Teams chat app. Not Teams for work or school.", true),
    k("Clipchamp.Clipchamp", "Microsoft Clipchamp", "A video editor that came with Windows.", true),
    k("Microsoft.BingNews", "Microsoft News", "A news reader. It can fetch stories in the background.", true),
    k("Microsoft.BingWeather", "MSN Weather", "A weather app. It can check the forecast in the background.", true),
    k("Microsoft.MicrosoftSolitaireCollection", "Microsoft Solitaire Collection", "Card games, with ads unless you pay.", true),
    k("Microsoft.WindowsFeedbackHub", "Feedback Hub", "Sends feedback and problem reports to Microsoft.", true),
    k("Microsoft.GetHelp", "Get Help", "Microsoft's support chat app.", true),
    k("Microsoft.Getstarted", "Tips", "Tours and tips for Windows.", true),
    k("Microsoft.WindowsMaps", "Maps", "Microsoft's map app. It can update maps in the background.", true),
    k("Microsoft.MicrosoftOfficeHub", "Microsoft 365 (Office)", "A launcher that points you to Office apps and offers.", true),
    k("Microsoft.549981C3F5F10", "Cortana", "Microsoft's older voice assistant, which Microsoft has retired.", true),
    k("Microsoft.PowerAutomateDesktop", "Power Automate", "Records and runs office automations.", true),
    k("Microsoft.ZuneVideo", "Films & TV", "Microsoft's older video player and store.", true),
    k("Microsoft.People", "People", "An older contacts app.", true),
    k("Microsoft.SkypeApp", "Skype", "Microsoft's video call app, which Microsoft closed in May 2025.", true),
    k("Microsoft.MixedReality.Portal", "Mixed Reality Portal", "Sets up Windows Mixed Reality headsets.", true),
    k("Microsoft.Microsoft3DViewer", "3D Viewer", "Opens 3D model files.", true),
    k("Microsoft.Copilot", "Microsoft Copilot", "Microsoft's AI chat app.", false),
    k("BytedancePte.Ltd.TikTok", "TikTok", "TikTok's video app, often preinstalled as a promotion.", true),
    k("Facebook.Instagram", "Instagram", "Instagram's app, often preinstalled as a promotion.", true),
    k("7EE7776C.LinkedInforWindows", "LinkedIn", "LinkedIn's app, often preinstalled as a promotion.", true),
    k("king.com.CandyCrushSaga", "Candy Crush Saga", "A game preinstalled as a promotion.", true),
    k("king.com.CandyCrushSodaSaga", "Candy Crush Soda Saga", "A game preinstalled as a promotion.", true),
    k("SpotifyAB.SpotifyMusic", "Spotify", "Spotify's music app, often preinstalled as a promotion.", false),
    k("Disney.37853FC22B2CE", "Disney+", "Disney's streaming app, often preinstalled as a promotion.", false),
    k("4DF9E0F8.Netflix", "Netflix", "Netflix's app, often preinstalled as a promotion.", false),
    k("AmazonVideo.PrimeVideo", "Prime Video", "Amazon's streaming app, often preinstalled as a promotion.", false),
    k("AD2F1837.HPJumpStarts", "HP JumpStart", "HP's welcome and offers app.", true),
];

/// Packages TweakHawk never lists, flags or blocks, by exact name: Windows
/// Security, the Store, Gaming Services, the Xbox app and its parts, the
/// App Installer and graphics and audio driver panels.
pub const NEVER: &[&str] = &[
    "Microsoft.SecHealthUI",
    "Microsoft.WindowsStore",
    "Microsoft.StorePurchaseApp",
    "Microsoft.GamingServices",
    "Microsoft.GamingApp",
    "Microsoft.XboxApp",
    "Microsoft.XboxGamingOverlay",
    "Microsoft.XboxGameOverlay",
    "Microsoft.XboxIdentityProvider",
    "Microsoft.XboxSpeechToTextOverlay",
    "Microsoft.Xbox.TCUI",
    "Microsoft.DesktopAppInstaller",
    "Microsoft.MicrosoftEdge",
    "Microsoft.MicrosoftEdge.Stable",
    "Microsoft.WebExperience",
    "Microsoft.AAD.BrokerPlugin",
    "Microsoft.AccountsControl",
    "Microsoft.LockApp",
    "NVIDIACorp.NVIDIAControlPanel",
    "AdvancedMicroDevicesInc-2.AMDRadeonSoftware",
    "AppUp.IntelGraphicsExperience",
    "AppUp.IntelArcSoftware",
    "RealtekSemiconductorCorp.RealtekAudioControl",
];

/// Name starts that are always Windows' own parts or the libraries apps
/// run on.
pub const NEVER_PREFIXES: &[&str] = &[
    "Microsoft.Windows.",
    "MicrosoftWindows.",
    "Windows.",
    "Microsoft.VCLibs",
    "Microsoft.UI.Xaml",
    "Microsoft.NET.",
    "Microsoft.WindowsAppRuntime",
    "Microsoft.Services.Store",
];

/// True for a package TweakHawk must never touch, any case.
pub fn is_never(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    NEVER.iter().any(|n| n.to_ascii_lowercase() == lower) || NEVER_PREFIXES.iter().any(|p| lower.starts_with(&p.to_ascii_lowercase()))
}

/// The catalog entry for a package name, any case. Never one on `NEVER`.
pub fn known(name: &str) -> Option<&'static Known> {
    if is_never(name) {
        return None;
    }
    CATALOG.iter().find(|c| c.name.eq_ignore_ascii_case(name.trim()))
}

/// The package name from a full name: `Microsoft.BingNews` from
/// `Microsoft.BingNews_4.55.62231.0_x64__8wekyb3d8bbwe`.
pub fn package_name(full: &str) -> Option<&str> {
    let parts = full_parts(full)?;
    Some(parts[0])
}

/// The package family name (`Name_PublisherId`) from a full name, the form
/// the background policy lists. None for anything not shaped like one.
pub fn family_name(full: &str) -> Option<String> {
    let parts = full_parts(full)?;
    let family = format!("{}_{}", parts[0], parts[4]);
    valid_family(&family).then_some(family)
}

/// Name, version, architecture, resource id (often empty) and publisher id.
fn full_parts(full: &str) -> Option<Vec<&str>> {
    let parts: Vec<&str> = full.trim().split('_').collect();
    if parts.len() != 5 || parts[0].is_empty() || parts[1].is_empty() || parts[2].is_empty() || parts[4].is_empty() {
        return None;
    }
    Some(parts)
}

/// A package family name as Windows makes them: a name of 3 to 50 letters,
/// digits, dots or dashes, "_", then a 13-character publisher id.
pub fn valid_family(text: &str) -> bool {
    let Some((name, publisher)) = text.split_once('_') else { return false };
    let name_ok = (3..=50).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-');
    let publisher_ok = publisher.len() == 13 && publisher.bytes().all(|b| b.is_ascii_alphanumeric());
    name_ok && publisher_ok
}

/// The package full name from a program's path, when it runs from
/// `...\WindowsApps\<full name>\...`. None for any other program.
pub fn package_from_path(path: &str) -> Option<String> {
    let lower = path.to_ascii_lowercase();
    let at = lower.find("\\windowsapps\\")? + "\\windowsapps\\".len();
    let rest = &path[at..];
    let full = rest.split('\\').next()?;
    full_parts(full).map(|_| full.to_string())
}

/// One Store app process running now.
#[derive(Debug, Clone, PartialEq)]
pub struct PackageProcess {
    /// Its package full name.
    pub package: String,
    /// Its working set in MB.
    pub ram_mb: f64,
}

/// What the radar shows: each catalog app installed for you, once, with
/// what it does and the RAM it uses now. Running ones first, biggest first.
/// `running` is None when the process list wasn't read.
pub fn radar(installed: &[String], running: Option<&[PackageProcess]>, denied: &[String]) -> Vec<BloatFinding> {
    let mut out: Vec<BloatFinding> = Vec::new();
    for full in installed {
        let Some(name) = package_name(full) else { continue };
        let Some(entry) = known(name) else { continue };
        if out.iter().any(|f| f.id.eq_ignore_ascii_case(entry.name)) {
            continue;
        }
        let procs: Vec<&PackageProcess> = running
            .unwrap_or_default()
            .iter()
            .filter(|p| package_name(&p.package).is_some_and(|n| n.eq_ignore_ascii_case(entry.name)))
            .collect();
        let ram: f64 = procs.iter().map(|p| p.ram_mb.max(0.0)).sum();
        let family = family_name(full);
        out.push(BloatFinding {
            id: entry.name.into(),
            name: entry.label.into(),
            what: entry.what.into(),
            running: !procs.is_empty(),
            ram_mb: (!procs.is_empty()).then(|| ram.round() as u32),
            background_blocked: family.is_some_and(|f| denied.iter().any(|d| d.trim().eq_ignore_ascii_case(&f))),
        });
    }
    out.sort_by(|a, b| b.running.cmp(&a.running).then(b.ram_mb.cmp(&a.ram_mb)).then(a.name.cmp(&b.name)));
    out
}

// ---------------------------------------------------------------------------
// The Store background blocker
// ---------------------------------------------------------------------------

pub const MODE_VALUE: &str = "LetAppsRunInBackground";
pub const DENY_VALUE: &str = "LetAppsRunInBackground_ForceDenyTheseApps";
/// LetAppsRunInBackground: you decide per app, every app may, no app may.
pub const MODE_USER: u32 = 0;
pub const MODE_ALLOW_ALL: u32 = 1;
pub const MODE_DENY_ALL: u32 = 2;
/// The most entries the list may hold for TweakHawk to work with it.
pub const MAX_DENY: usize = 256;

/// The list's entries as Windows keeps them: a list, or text split by ";".
/// Not set = empty. None for any other kind of value, so it's left alone.
pub fn deny_entries(data: Option<&RegData>) -> Option<Vec<String>> {
    let clean = |v: Vec<&str>| v.into_iter().map(str::trim).filter(|e| !e.is_empty()).map(str::to_string).collect();
    match data {
        None => Some(Vec::new()),
        Some(RegData::Multi(v)) => Some(clean(v.iter().map(String::as_str).collect())),
        Some(RegData::Str(s)) | Some(RegData::ExpandStr(s)) => Some(clean(s.split(';').collect())),
        Some(_) => None,
    }
}

/// True when every entry looks like a package family name and none is a
/// package TweakHawk never touches. Only then may the fix add to the list,
/// so Undo can always put it back exactly.
pub fn deny_list_ok(entries: &[String]) -> bool {
    entries.len() <= MAX_DENY
        && entries.iter().all(|e| valid_family(e.trim()) && e.split_once('_').is_some_and(|(name, _)| !is_never(name)))
}

/// The family names of the noisy catalog apps installed for you, once each,
/// in catalog order.
pub fn noisy_families(installed: &[String]) -> Vec<(String, &'static str)> {
    let mut out: Vec<(String, &'static str)> = Vec::new();
    for entry in CATALOG.iter().filter(|c| c.background && !is_never(c.name)) {
        for full in installed {
            if !package_name(full).is_some_and(|n| n.eq_ignore_ascii_case(entry.name)) {
                continue;
            }
            if let Some(f) = family_name(full) {
                if !out.iter().any(|(o, _)| o.eq_ignore_ascii_case(&f)) {
                    out.push((f, entry.label));
                }
            }
        }
    }
    out
}

/// The noisy apps not on the list yet, as (family name, label).
pub fn pending(installed: &[String], entries: &[String]) -> Vec<(String, &'static str)> {
    noisy_families(installed)
        .into_iter()
        .filter(|(f, _)| !entries.iter().any(|e| e.trim().eq_ignore_ascii_case(f)))
        .collect()
}

/// What the Store fix writes, from the policy as it reads now: the list
/// with the pending apps added after what's there, then
/// LetAppsRunInBackground 0 only where it isn't set. Ok(empty) = nothing to
/// do. Err = a policy decides this or the list has something TweakHawk
/// can't put back, so it's left alone. The preview and the Windows code
/// both use this.
pub fn store_targets(mode: Option<u32>, deny: Option<&RegData>, installed: &[String]) -> Result<Vec<RegTarget>, String> {
    match mode {
        None | Some(MODE_USER) => {}
        Some(MODE_DENY_ALL) => return Ok(Vec::new()),
        Some(MODE_ALLOW_ALL) => return Err("A policy on this PC lets every app run in the background, so TweakHawk leaves it alone.".into()),
        Some(n) => return Err(format!("The background apps policy has a value TweakHawk doesn't know ({n}), so it leaves it alone.")),
    }
    let Some(entries) = deny_entries(deny) else {
        return Err("The blocked apps list is a kind of value TweakHawk doesn't know, so it leaves it alone.".into());
    };
    if !deny_list_ok(&entries) {
        return Err("The blocked apps list holds entries TweakHawk can't check, so it leaves it alone.".into());
    }
    let add = pending(installed, &entries);
    if add.is_empty() {
        return Ok(Vec::new());
    }
    let mut merged = entries;
    merged.extend(add.into_iter().map(|(f, _)| f));
    let new = match deny {
        Some(RegData::Str(_)) => RegData::Str(merged.join(";")),
        Some(RegData::ExpandStr(_)) => RegData::ExpandStr(merged.join(";")),
        _ => RegData::Multi(merged),
    };
    let mut v = vec![RegTarget {
        setting: "Apps that may never run in the background (PC policy, as administrator)",
        path: APP_PRIVACY,
        name: DENY_VALUE,
        new,
        only_if_set: false,
    }];
    if mode.is_none() {
        v.push(RegTarget {
            setting: "Let apps run in the background: you decide per app (PC policy)",
            path: APP_PRIVACY,
            name: MODE_VALUE,
            new: RegData::Dword(MODE_USER),
            only_if_set: false,
        });
    }
    Ok(v)
}

/// Every place the Store fix may set, for Keep or Revert.
pub fn store_places() -> [(&'static str, &'static str); 2] {
    [(APP_PRIVACY, DENY_VALUE), (APP_PRIVACY, MODE_VALUE)]
}

pub const STORE_FROM_POLICY: &str = "Set by a policy on this PC (Let Windows apps run in the background)";
const STORE_SOURCE: &str = "Read from your Store app list and the PC's background apps policy";

/// Whether noisy preinstalled Store apps may run in the background (On =
/// some may). None when the app list wasn't read or none is installed.
pub fn store_background(mode: Option<u32>, deny: Option<&RegData>, installed: Option<&[String]>, failed: Option<&str>) -> Option<Verdict> {
    if let Some(why) = failed {
        return Some(crate::state::blocked(why));
    }
    let installed = installed?;
    if noisy_families(installed).is_empty() {
        return None;
    }
    Some(match mode {
        Some(MODE_DENY_ALL) => Verdict::off(STORE_FROM_POLICY),
        Some(MODE_ALLOW_ALL) => Verdict::on(STORE_FROM_POLICY),
        Some(n) if n != MODE_USER => Verdict::unknown(format!("Couldn't verify: the background apps policy has an unexpected value ({n})"), STORE_FROM_POLICY),
        _ => match deny_entries(deny) {
            None => Verdict::unknown("Couldn't verify: the blocked apps list is an unexpected kind of value", STORE_FROM_POLICY),
            Some(entries) if pending(installed, &entries).is_empty() => Verdict::off(STORE_SOURCE),
            Some(_) => Verdict::on(STORE_SOURCE),
        },
    })
}

/// True on editions where Windows follows the policy: not Home
/// (EditionID "Core..."). An edition we couldn't read is a no.
pub fn policy_edition(edition: Option<&str>) -> bool {
    edition.is_some_and(|e| !e.trim().is_empty() && !e.trim().to_ascii_lowercase().starts_with("core"))
}

// ---------------------------------------------------------------------------
// Browsers in the background
// ---------------------------------------------------------------------------

/// Edge and Chrome, as the scan read them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BrowserReads {
    /// Installed (listed under App Paths). None = not read.
    pub edge: Option<bool>,
    pub chrome: Option<bool>,
    /// The policy values now. None = not set.
    pub edge_startup_boost: Option<u32>,
    pub edge_background: Option<u32>,
    pub chrome_background: Option<u32>,
}

pub const STARTUP_BOOST: &str = "StartupBoostEnabled";
pub const BACKGROUND_MODE: &str = "BackgroundModeEnabled";

/// Every value the browser fix may set: (setting, place, name, Chrome).
pub const BROWSER_PLACES: [(&str, &str, &str, bool); 3] = [
    ("Edge startup boost (policy, as administrator)", EDGE_POLICY, STARTUP_BOOST, false),
    ("Edge keeps running after you close it (policy, as administrator)", EDGE_POLICY, BACKGROUND_MODE, false),
    ("Chrome keeps running after you close it (policy, as administrator)", CHROME_POLICY, BACKGROUND_MODE, true),
];

fn browser_now(r: &BrowserReads, i: usize) -> Option<u32> {
    [r.edge_startup_boost, r.edge_background, r.chrome_background][i]
}

fn browser_found(r: &BrowserReads, chrome: bool) -> bool {
    if chrome { r.chrome == Some(true) } else { r.edge == Some(true) }
}

/// What the browser fix writes: 0 for each value of an installed browser
/// that isn't set yet. A value a policy already set (either way) is left
/// alone. The preview and the Windows code both use this.
pub fn browser_targets(r: &BrowserReads) -> Vec<RegTarget> {
    BROWSER_PLACES
        .iter()
        .enumerate()
        .filter(|(i, (_, _, _, chrome))| browser_found(r, *chrome) && browser_now(r, *i).is_none())
        .map(|(_, (setting, path, name, _))| RegTarget { setting, path, name, new: RegData::Dword(0), only_if_set: false })
        .collect()
}

/// Every place the browser fix may set, for Keep or Revert.
pub fn browser_places() -> Vec<(&'static str, &'static str)> {
    BROWSER_PLACES.iter().map(|(_, p, n, _)| (*p, *n)).collect()
}

pub const BROWSER_FROM_POLICY: &str = "Set by a policy on this PC (Edge or Chrome)";

/// Whether an installed browser may keep running in the background (On =
/// a value isn't set, so the browser's default, on, applies). None when
/// neither browser was found.
pub fn browser_background(r: &BrowserReads, failed: Option<&str>) -> Option<Verdict> {
    if let Some(why) = failed {
        return Some(crate::state::blocked(why));
    }
    if !browser_found(r, false) && !browser_found(r, true) {
        return None;
    }
    let found: Vec<Option<u32>> = BROWSER_PLACES
        .iter()
        .enumerate()
        .filter(|(_, (_, _, _, chrome))| browser_found(r, *chrome))
        .map(|(i, _)| browser_now(r, i))
        .collect();
    Some(if found.iter().any(Option::is_none) {
        Verdict::on("Browser default: on (no policy set)")
    } else if found.iter().any(|v| *v != Some(0)) {
        Verdict::on(BROWSER_FROM_POLICY)
    } else {
        Verdict::off(BROWSER_FROM_POLICY)
    })
}

/// The browsers the fix would change now (one value of theirs isn't set),
/// by name, for the fix's message. A browser a policy already set is left
/// out, so the message never claims a change TweakHawk didn't make.
pub fn browser_target_names(r: &BrowserReads) -> Vec<&'static str> {
    let changes = |chrome: bool| {
        BROWSER_PLACES
            .iter()
            .enumerate()
            .any(|(i, (_, _, _, c))| *c == chrome && browser_found(r, chrome) && browser_now(r, i).is_none())
    };
    let mut v = Vec::new();
    if changes(false) {
        v.push("Edge");
    }
    if changes(true) {
        v.push("Chrome");
    }
    v
}

/// "closes" for one browser, "close" for two.
pub fn closes(names: &[&str]) -> &'static str {
    if names.len() > 1 { "close" } else { "closes" }
}

/// "it" for one browser, "them" for two.
pub fn it_or_them(names: &[&str]) -> &'static str {
    if names.len() > 1 { "them" } else { "it" }
}

/// The installed browsers, by name, for the row and the fix.
pub fn browser_names(r: &BrowserReads) -> Vec<&'static str> {
    let mut v = Vec::new();
    if browser_found(r, false) {
        v.push("Edge");
    }
    if browser_found(r, true) {
        v.push("Chrome");
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    const NEWS: &str = "Microsoft.BingNews_4.55.62231.0_x64__8wekyb3d8bbwe";
    const PHONE: &str = "Microsoft.YourPhone_1.24012.105.0_x64__8wekyb3d8bbwe";
    const SPOTIFY: &str = "SpotifyAB.SpotifyMusic_1.230.1135.0_x64__zpdnekdrzrea0";
    const STORE: &str = "Microsoft.WindowsStore_22401.1401.4.0_x64__8wekyb3d8bbwe";
    const SECURITY: &str = "Microsoft.SecHealthUI_1000.26100.1.0_x64__8wekyb3d8bbwe";

    fn list(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn the_catalog_never_holds_a_protected_package() {
        for c in CATALOG {
            assert!(!is_never(c.name), "{} is protected", c.name);
            assert!(known(c.name).is_some());
        }
        for n in ["Microsoft.SecHealthUI", "microsoft.windowsstore", "Microsoft.GamingServices", "Microsoft.GamingApp", "NVIDIACorp.NVIDIAControlPanel", "AdvancedMicroDevicesInc-2.AMDRadeonSoftware", "AppUp.IntelGraphicsExperience", "Microsoft.VCLibs.140.00", "Microsoft.UI.Xaml.2.8", "Microsoft.Windows.ShellExperienceHost", "MicrosoftWindows.Client.CBS"] {
            assert!(is_never(n), "{n}");
            assert!(known(n).is_none());
        }
        let mut names: Vec<String> = CATALOG.iter().map(|c| c.name.to_ascii_lowercase()).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), CATALOG.len(), "no app listed twice");
    }

    #[test]
    fn full_names_give_the_package_and_family() {
        assert_eq!(package_name(NEWS), Some("Microsoft.BingNews"));
        assert_eq!(family_name(NEWS).as_deref(), Some("Microsoft.BingNews_8wekyb3d8bbwe"));
        assert_eq!(family_name("Microsoft.BingNews_1.0_neutral_~_8wekyb3d8bbwe").as_deref(), Some("Microsoft.BingNews_8wekyb3d8bbwe"));
        for bad in ["", "Microsoft.BingNews", "a_b_c_d", "Microsoft.BingNews_1.0_x64__short", "x_1_x64__8wekyb3d8bbwe", "Bad Name_1_x64__8wekyb3d8bbwe"] {
            assert_eq!(family_name(bad), None, "{bad}");
        }
        assert!(valid_family("Microsoft.BingNews_8wekyb3d8bbwe"));
        assert!(!valid_family("Microsoft.BingNews_8wekyb3d8bbw"));
        assert!(!valid_family("C:\\evil_8wekyb3d8bbwe"));
        assert!(!valid_family("Microsoft.BingNews"));
    }

    #[test]
    fn a_program_path_names_its_package() {
        let path = format!(r"C:\Program Files\WindowsApps\{PHONE}\PhoneExperienceHost.exe");
        assert_eq!(package_from_path(&path).as_deref(), Some(PHONE));
        assert_eq!(package_from_path(r"C:\Program Files\Steam\steam.exe"), None);
        assert_eq!(package_from_path(r"C:\Program Files\WindowsApps\notapackage\x.exe"), None);
    }

    #[test]
    fn the_radar_lists_known_apps_once_with_their_ram() {
        let installed = list(&[NEWS, PHONE, STORE, SECURITY, "Microsoft.YourPhone_1.1.0.0_x64__8wekyb3d8bbwe", "Some.Unknown_1_x64__8wekyb3d8bbwe"]);
        let running = vec![
            PackageProcess { package: PHONE.into(), ram_mb: 120.4 },
            PackageProcess { package: PHONE.into(), ram_mb: 30.2 },
            PackageProcess { package: STORE.into(), ram_mb: 50.0 },
        ];
        let found = radar(&installed, Some(&running), &list(&["Microsoft.BingNews_8wekyb3d8bbwe"]));
        let ids: Vec<&str> = found.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(ids, ["Microsoft.YourPhone", "Microsoft.BingNews"], "running first; Store and Security never listed");
        assert_eq!(found[0].ram_mb, Some(151));
        assert!(found[0].running && !found[0].background_blocked);
        assert_eq!(found[1].ram_mb, None);
        assert!(found[1].background_blocked);
        assert!(radar(&installed, None, &[]).iter().all(|f| !f.running), "no process list: nothing shown as running");
    }

    #[test]
    fn the_store_fix_adds_to_the_list_and_keeps_what_is_there() {
        let installed = list(&[NEWS, PHONE, SPOTIFY, STORE]);
        let existing = RegData::Multi(list(&["Contoso.App_abcdefghijklm"]));
        let t = store_targets(None, Some(&existing), &installed).unwrap();
        assert_eq!(t.len(), 2);
        assert_eq!(t[0].name, DENY_VALUE);
        assert_eq!(
            t[0].new,
            RegData::Multi(list(&["Contoso.App_abcdefghijklm", "Microsoft.YourPhone_8wekyb3d8bbwe", "Microsoft.BingNews_8wekyb3d8bbwe"])),
            "the admin's entry stays first, Spotify and the Store are never added"
        );
        assert_eq!(t[1].name, MODE_VALUE);
        assert_eq!(t[1].new, RegData::Dword(MODE_USER));
        // Already 0: only the list.
        let t = store_targets(Some(0), None, &installed).unwrap();
        assert_eq!(t.len(), 1);
        // Text split by ";" stays text.
        let t = store_targets(Some(0), Some(&RegData::Str("Microsoft.BingNews_8wekyb3d8bbwe".into())), &installed).unwrap();
        assert_eq!(t[0].new, RegData::Str("Microsoft.BingNews_8wekyb3d8bbwe;Microsoft.YourPhone_8wekyb3d8bbwe".into()));
        // Nothing left to add.
        let done = RegData::Multi(list(&["microsoft.yourphone_8wekyb3d8bbwe", "Microsoft.BingNews_8wekyb3d8bbwe"]));
        assert!(store_targets(Some(0), Some(&done), &installed).unwrap().is_empty());
        assert!(store_targets(Some(MODE_DENY_ALL), None, &installed).unwrap().is_empty());
    }

    #[test]
    fn the_store_fix_leaves_a_policy_or_an_odd_list_alone() {
        let installed = list(&[NEWS]);
        assert!(store_targets(Some(MODE_ALLOW_ALL), None, &installed).is_err());
        assert!(store_targets(Some(7), None, &installed).is_err());
        assert!(store_targets(None, Some(&RegData::Dword(1)), &installed).is_err());
        let protected = RegData::Multi(list(&["Microsoft.WindowsStore_8wekyb3d8bbwe"]));
        assert!(store_targets(None, Some(&protected), &installed).is_err(), "Undo couldn't put that back");
        let junk = RegData::Multi(list(&["not a family"]));
        assert!(store_targets(None, Some(&junk), &installed).is_err());
        assert!(store_targets(None, None, &list(&[STORE, SECURITY, SPOTIFY])).unwrap().is_empty(), "nothing noisy installed");
    }

    #[test]
    fn the_store_row_follows_the_policy() {
        let installed = list(&[NEWS]);
        let some = Some(installed.as_slice());
        assert!(store_background(None, None, some, None).unwrap().is_on());
        assert!(store_background(Some(MODE_DENY_ALL), None, some, None).unwrap().is_off());
        assert_eq!(store_background(Some(MODE_ALLOW_ALL), None, some, None).unwrap().source, STORE_FROM_POLICY);
        let done = RegData::Multi(list(&["Microsoft.BingNews_8wekyb3d8bbwe"]));
        assert!(store_background(Some(0), Some(&done), some, None).unwrap().is_off());
        assert!(store_background(Some(9), None, some, None).unwrap().is_unknown());
        assert!(store_background(None, None, some, Some("access denied")).unwrap().is_unknown());
        assert_eq!(store_background(None, None, None, None), None, "list not read: no row");
        assert_eq!(store_background(None, None, Some(&list(&[SPOTIFY])), None), None, "nothing noisy: no row");
        assert!(policy_edition(Some("Professional")));
        assert!(!policy_edition(Some("Core")));
        assert!(!policy_edition(Some("CoreSingleLanguage")));
        assert!(!policy_edition(None));
    }

    #[test]
    fn undo_can_put_back_what_these_fixes_change_and_nothing_odd() {
        use crate::backup::{Backup, UndoStep};
        use crate::parse::undo_may_write_value;
        let installed = list(&[NEWS, PHONE]);
        let reads = BrowserReads { edge: Some(true), chrome: Some(true), ..Default::default() };
        let mut all = store_targets(None, None, &installed).unwrap();
        all.extend(browser_targets(&reads));
        all.extend(crate::preview::targets_for("restart-apps", false, None, true));
        assert_eq!(all.len(), 6);
        for tg in &all {
            assert!(undo_may_write_value(tg.path, tg.name, Some(&tg.new)), "{} {}", tg.path, tg.name);
            for before in [None, Some(RegData::Dword(1))] {
                let mut b = Backup::new("PC");
                let before = if tg.name == DENY_VALUE { before.map(|_| RegData::Multi(list(&["Contoso.App_abcdefghijklm"]))) } else { before };
                assert!(b.record_registry(tg.path, tg.name, before.as_ref()));
                let ok = match &b.undo_steps()[0] {
                    UndoStep::SetRegistry { path, name, data, .. } => undo_may_write_value(path, name, Some(data)),
                    UndoStep::DeleteRegistry { path, name, .. } => undo_may_write_value(path, name, None),
                    other => panic!("unexpected {other:?}"),
                };
                assert!(ok, "{} {}", tg.path, tg.name);
                let (checked, skipped) = crate::recovery::checked_backup(&b);
                assert_eq!((checked.entries.len(), skipped), (1, 0), "the recovery kit keeps {}", tg.name);
            }
        }
        // A list kept as text, plain or expandable, can go back too.
        assert!(undo_may_write_value(APP_PRIVACY, DENY_VALUE, Some(&RegData::ExpandStr("Microsoft.BingNews_8wekyb3d8bbwe".into()))));
        // Planted values are refused.
        assert!(!undo_may_write_value(APP_PRIVACY, DENY_VALUE, Some(&RegData::Multi(list(&["Microsoft.SecHealthUI_8wekyb3d8bbwe"])))));
        assert!(!undo_may_write_value(APP_PRIVACY, DENY_VALUE, Some(&RegData::Multi(list(&["C:\\x.exe"])))));
        assert!(!undo_may_write_value(APP_PRIVACY, DENY_VALUE, Some(&RegData::Dword(1))));
        assert!(!undo_may_write_value(APP_PRIVACY, MODE_VALUE, Some(&RegData::Dword(9))));
        assert!(!undo_may_write_value(APP_PRIVACY, "LetAppsAccessCamera", Some(&RegData::Dword(2))));
        assert!(!undo_may_write_value(EDGE_POLICY, BACKGROUND_MODE, Some(&RegData::Dword(5))));
        assert!(!undo_may_write_value(EDGE_POLICY, "ExtensionInstallForcelist", None));
        // Keep or Revert knows which entries belong to which fix.
        let mut b = Backup::new("PC");
        for tg in &all {
            b.record_registry(tg.path, tg.name, None);
        }
        let fixes = crate::runs::fix_entries(&b);
        for (id, n) in [("store-bg-deny", 2), ("browser-bg", 3), ("restart-apps", 1)] {
            let found = fixes.iter().find(|(f, _)| f == id).unwrap_or_else(|| panic!("{id}"));
            assert_eq!(found.1.len(), n, "{id}");
            assert!(crate::runs::REVERTABLE_FIXES.contains(&id));
            assert!(crate::drift::fix_area(id).is_some());
        }
    }

    #[test]
    fn the_browser_message_names_only_what_changes() {
        let both = BrowserReads { edge: Some(true), chrome: Some(true), chrome_background: Some(1), ..Default::default() };
        assert_eq!(browser_target_names(&both), ["Edge"], "a policy set Chrome, so it isn't named");
        assert_eq!(closes(&browser_target_names(&both)), "closes");
        let none_set = BrowserReads { edge: Some(true), chrome: Some(true), ..Default::default() };
        assert_eq!(browser_target_names(&none_set), ["Edge", "Chrome"]);
        assert_eq!(closes(&browser_target_names(&none_set)), "close");
        let done = BrowserReads { edge: Some(true), edge_startup_boost: Some(0), edge_background: Some(0), ..Default::default() };
        assert!(browser_target_names(&done).is_empty());
    }

    #[test]
    fn the_browser_fix_only_writes_values_that_are_not_set() {
        let mut r = BrowserReads { edge: Some(true), chrome: Some(false), ..Default::default() };
        let t = browser_targets(&r);
        assert_eq!(t.iter().map(|x| (x.path, x.name)).collect::<Vec<_>>(), [(EDGE_POLICY, STARTUP_BOOST), (EDGE_POLICY, BACKGROUND_MODE)], "no Chrome: no Chrome value");
        assert!(browser_background(&r, None).unwrap().is_on());
        r.chrome = Some(true);
        r.edge_startup_boost = Some(1);
        r.edge_background = Some(0);
        let t = browser_targets(&r);
        assert_eq!(t.len(), 1, "a value a policy set is left alone");
        assert_eq!((t[0].path, t[0].name, &t[0].new), (CHROME_POLICY, BACKGROUND_MODE, &RegData::Dword(0)));
        r.chrome_background = Some(0);
        assert!(browser_targets(&r).is_empty());
        assert_eq!(browser_background(&r, None).unwrap().source, BROWSER_FROM_POLICY, "a policy keeps startup boost on");
        assert!(browser_background(&r, None).unwrap().is_on());
        r.edge_startup_boost = Some(0);
        assert!(browser_background(&r, None).unwrap().is_off());
        assert_eq!(browser_background(&BrowserReads::default(), None), None);
        assert!(browser_background(&r, Some("denied")).unwrap().is_unknown());
        assert_eq!(browser_names(&r), ["Edge", "Chrome"]);
    }
}
