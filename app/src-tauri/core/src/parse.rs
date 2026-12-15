//! Small helpers that read text and numbers Windows gives us.
//! No regex crate: each one is a short loop, so you can follow it line by line.

use crate::model::PowerPlan;

pub const HIGH_PERF_GUID: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
pub const ULTIMATE_GUID: &str = "e9a42b02-d5df-448d-aa00-03f14749eb61";
pub const BALANCED_GUID: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";
pub const POWER_SAVER_GUID: &str = "a1841308-3bcb-4da5-9e48-79c6bbc64b3c";

/// Finds the first GUID (8-4-4-4-12 hex digits) in a line, in lower case.
pub fn find_guid(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    // A GUID is exactly 36 characters long.
    if bytes.len() < 36 {
        return None;
    }
    for start in 0..=bytes.len() - 36 {
        let window = &bytes[start..start + 36];
        let looks_right = window.iter().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => *b == b'-',
            _ => b.is_ascii_hexdigit(),
        });
        if looks_right {
            // Safe: every byte is ASCII, so this is valid text.
            return Some(String::from_utf8_lossy(window).to_lowercase());
        }
    }
    None
}

/// Reads `powercfg /list`. Lines look like:
/// `Power Scheme GUID: 381b4222-f694-41f0-9685-ff5bb260df2e  (Balanced) *`
pub fn parse_power_list(output: &str) -> Vec<PowerPlan> {
    let mut plans = Vec::new();
    for line in output.lines() {
        if let Some(guid) = find_guid(line) {
            // The name is whatever sits between the first "(" and the next ")".
            let name = match (line.find('('), line.find(')')) {
                (Some(open), Some(close)) if close > open => line[open + 1..close].to_string(),
                _ => String::new(),
            };
            plans.push(PowerPlan { guid, name });
        }
    }
    plans
}

/// Reads `powercfg /getactivescheme`: one line with the active GUID.
pub fn parse_active_scheme(output: &str) -> Option<String> {
    output.lines().find_map(find_guid)
}

/// NVIDIA drivers show up in Windows as 32.0.15.6094, but NVIDIA calls that
/// driver 560.94. The trick: take the last 5 digits of parts 3 and 4.
pub fn nvidia_version(windows_version: &str) -> Option<String> {
    let parts: Vec<&str> = windows_version.split('.').collect();
    if parts.len() < 4 {
        return None;
    }
    let digits = format!("{}{}", parts[2], parts[3]);
    if digits.len() < 5 || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let last5 = &digits[digits.len() - 5..];
    Some(format!("{}.{}", &last5[..3], &last5[3..]))
}

/// WMI dates look like `20240115000000.000000-000`. We only need the day.
pub fn parse_cim_date(text: &str) -> Option<(i32, u32, u32)> {
    // get() rather than [..8]: byte 8 can sit inside a non-English letter.
    if !text.get(..8)?.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let year: i32 = text[0..4].parse().ok()?;
    let month: u32 = text[4..6].parse().ok()?;
    let day: u32 = text[6..8].parse().ok()?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || year < 1990 {
        return None;
    }
    Some((year, month, day))
}

/// Days since 1970-01-01 for a calendar date. This is Howard Hinnant's
/// well-known "days_from_civil" formula, so we need no date crate.
pub fn days_from_civil(year: i32, month: u32, day: u32) -> i64 {
    let y = if month <= 2 { year - 1 } else { year } as i64;
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400; // year of era, 0..=399
    let m = month as i64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy; // day of era
    era * 146_097 + doe - 719_468
}

/// The other way round: days since 1970 back to (year, month, day).
pub fn civil_from_days(days: i64) -> (i32, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = (yoe + era * 400 + if month <= 2 { 1 } else { 0 }) as i32;
    (year, month, day)
}

/// Seconds since 1970 as `2026-11-24T10:05:00` (UTC), for the backup file.
pub fn iso_utc(unix_seconds: u64) -> String {
    let days = (unix_seconds / 86_400) as i64;
    let rest = unix_seconds % 86_400;
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}", rest / 3600, rest % 3600 / 60, rest % 60)
}

/// Same, but safe for a file name: `20261124-100500`.
pub fn file_stamp(unix_seconds: u64) -> String {
    iso_utc(unix_seconds).replace(['-', ':'], "").replace('T', "-")
}

/// Windows "FILETIME": 100-nanosecond steps since 1601-01-01.
pub fn filetime_from_unix(unix_seconds: u64) -> u64 {
    (unix_seconds + 11_644_473_600) * 10_000_000
}

// ---------------------------------------------------------------------------
// Startup apps
// ---------------------------------------------------------------------------

/// Never offered: security, audio, graphics and touchpad software.
/// (Same list as $ProtectedStartup in the script.)
pub const PROTECTED_STARTUP: &[&str] = &[
    "SecurityHealth",
    "Defender",
    "MsMpEng",
    "Realtek",
    "RtkAud",
    "RTHDVCPL",
    "Nahimic",
    "Waves",
    "MaxxAudio",
    "igfx",
    "Intel",
    "NVIDIA",
    "NvBackend",
    "AMD",
    "Radeon",
    "Synaptics",
    "SynTP",
    "ETD",
    "Elan",
    "ctfmon",
    "Avast",
    "AVG",
    "Norton",
    "McAfee",
    "Bitdefender",
    "Kaspersky",
    "ESET",
    "Malwarebytes",
    "Sophos",
    "Webroot",
    "Avira",
    "Trend Micro",
    "TrendMicro",
    "F-Secure",
    "FSecure",
    "WithSecure",
    "G DATA",
    "GDATA",
    "Emsisoft",
    "Comodo",
    "Xcitium",
    "ZoneAlarm",
    "CrowdStrike",
    "CSFalcon",
    "SentinelOne",
    "SentinelAgent",
];

/// Usually fine to start yourself when you need them.
pub const USUALLY_SAFE_STARTUP: &[&str] = &[
    "Discord",
    "Steam",
    "Epic",
    "Spotify",
    "OneDrive",
    "Teams",
    "Skype",
    "Adobe",
    "CCleaner",
    "EADesktop",
    "Origin",
    "Battle.net",
    "Ubisoft",
    "Opera",
    "Chrome",
    "Edge",
    "Zoom",
    "Slack",
    "Dropbox",
    "iCloud",
    "iCloudServices",
    "iCloudDrive",
    "GoogleDrive",
    "GoogleDriveFS",
    "Riot",
    "Overwolf",
    "Wallpaper",
    "uTorrent",
    "qBittorrent",
    "Cortana",
    "Medal",
    "Outplayed",
];

/// Is `word` in `text`, ignoring case? With `word_start`, the match must not
/// have a letter, digit or _ right before it (the `\b` in the script's
/// regex), so "Intel" matches "Intel Driver" but not "Bintel".
pub fn contains_word(text: &str, word: &str, word_start: bool) -> bool {
    let text = text.to_lowercase();
    let word = word.to_lowercase();
    let mut from = 0;
    while let Some(pos) = text[from..].find(&word) {
        let at = from + pos;
        let before = text[..at].chars().next_back();
        let boundary_ok = !word_start || !before.is_some_and(|c| c.is_alphanumeric() || c == '_');
        if boundary_ok {
            return true;
        }
        // Move on by one character (not one byte), so non-English names are fine.
        from = at + text[at..].chars().next().map_or(1, char::len_utf8);
    }
    false
}

pub fn is_protected_startup(name: &str, command: &str) -> bool {
    let text = format!("{name} {command}");
    PROTECTED_STARTUP.iter().any(|w| contains_word(&text, w, true))
}

/// Look alike the usually-safe names but are tools you may need running:
/// Steam Deck Tools drives the Deck's controls and fan on Windows.
const NOT_USUALLY_SAFE: &[&str] = &["Steam Deck Tools", "SteamDeckTools"];

/// Is `word` in `text` as a whole word, ignoring case? No letter, digit or
/// _ right before or right after it, so "Zoom" matches "Zoom.exe" and
/// "\Zoom\" but not "ZoomIt", and "Epic" not "Epicor".
pub fn contains_whole_word(text: &str, word: &str) -> bool {
    let text = text.to_lowercase();
    let word = word.to_lowercase();
    if word.is_empty() {
        return false;
    }
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let mut from = 0;
    while let Some(pos) = text[from..].find(&word) {
        let at = from + pos;
        let end = at + word.len();
        let before = text[..at].chars().next_back();
        let after = text[end..].chars().next();
        if !before.is_some_and(is_word) && !after.is_some_and(is_word) {
            return true;
        }
        from = at + text[at..].chars().next().map_or(1, char::len_utf8);
    }
    false
}

/// Matched as a whole word only, so "Patriot Viper RGB" isn't Riot,
/// "Ledger Live" isn't Edge, "ZoomIt" isn't Zoom and "Teamspeak" isn't Teams.
pub fn is_usually_safe_startup(name: &str, command: &str) -> bool {
    let text = format!("{name} {command}");
    !NOT_USUALLY_SAFE.iter().any(|w| contains_word(&text, w, true))
        && USUALLY_SAFE_STARTUP.iter().any(|w| contains_whole_word(&text, w))
}

/// Task Manager's on/off switch: first byte even = on, odd = off.
/// No value at all means the app was never switched, so it's on.
pub fn startup_enabled(approved: Option<&[u8]>) -> bool {
    match approved.and_then(|b| b.first()) {
        Some(first) => first & 1 == 0,
        None => true,
    }
}

/// The bytes Task Manager writes to turn an app off:
/// 03 00 00 00, then the time it was turned off (8 bytes).
pub fn startup_disabled_bytes(filetime: u64) -> Vec<u8> {
    let mut bytes = vec![3, 0, 0, 0];
    bytes.extend_from_slice(&filetime.to_le_bytes());
    bytes
}

// ---------------------------------------------------------------------------
// Registry paths
// ---------------------------------------------------------------------------

/// The two parts of the registry we use. HKCU = your account only.
/// HKLM = the whole PC (needs admin to change).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hive {
    CurrentUser,
    LocalMachine,
    /// HKEY_USERS. Only for the Network Service account's
    /// (`HKU:\S-1-5-20\...`) Delivery Optimization setting, which is where
    /// Windows Settings keeps it; the lists below allow nothing else there.
    Users,
}

/// Splits the script's path style, `HKCU:\Software\X`, into (hive, `Software\X`).
/// We keep the script's style in the backup file, so the script's -Undo and
/// the app's Undo can read each other's backups.
pub fn split_reg_path(path: &str) -> Option<(Hive, &str)> {
    let (hive, rest) = path.split_once(":\\")?;
    let hive = match hive.to_ascii_uppercase().as_str() {
        "HKCU" => Hive::CurrentUser,
        "HKLM" => Hive::LocalMachine,
        "HKU" => Hive::Users,
        _ => return None,
    };
    Some((hive, rest))
}

/// The only machine-wide (HKLM) keys TweakHawk or the script ever change:
/// the on/off switches for startup apps.
const UNDO_MACHINE_KEYS: [&str; 3] = [
    r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
    r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run32",
    r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder",
];

/// Whether Undo may write this key. backup.json sits in a folder any program
/// you run can edit, and Undo may run as administrator, so a planted
/// machine-wide entry must never be written. Your own (HKCU) keys are fine,
/// since any program you run can already change those, except your policy
/// keys: only administrators may write there (see `undo_may_write_value`).
pub fn undo_may_write(path: &str) -> bool {
    match split_reg_path(path) {
        Some((Hive::CurrentUser, rest)) => plain_key(rest) && !user_policy_key(rest) && user_key_listed(rest),
        Some((Hive::LocalMachine, rest)) => plain_key(rest) && startup_switch_key(rest),
        // Single values only (see `undo_may_write_value`), never a key.
        Some((Hive::Users, _)) | None => false,
    }
}

/// No empty part (a doubled or leading backslash), so a path can't be
/// spelled two ways to slip past the lists here.
fn plain_key(rest: &str) -> bool {
    let rest = rest.trim_end_matches('\\');
    !rest.is_empty() && rest.split('\\').all(|part| !part.trim().is_empty())
}

fn startup_switch_key(rest: &str) -> bool {
    let rest = rest.trim_end_matches('\\');
    UNDO_MACHINE_KEYS.iter().any(|k| k.eq_ignore_ascii_case(rest))
}

/// Your own policy keys. Windows lets only administrators write these, so
/// a planted backup entry there could change what an administrator decided.
const USER_POLICY_ROOTS: [&str; 2] = [r"Software\Policies", r"Software\Microsoft\Windows\CurrentVersion\Policies"];

fn user_policy_key(rest: &str) -> bool {
    let rest = rest.trim_end_matches('\\').to_ascii_lowercase();
    USER_POLICY_ROOTS.iter().any(|root| {
        let root = root.to_ascii_lowercase();
        rest == root || rest.starts_with(&format!("{root}\\"))
    })
}

/// Machine-wide values Undo may write, one by one, with the values each may
/// take. Hardware-accelerated GPU scheduling: 1 = off, 2 = on. Fast
/// Startup: 0 = off, 1 = on. Delivery Optimization: Microsoft's download
/// modes only (0, 1, 2, 3, 99, 100), never its policy.
const DO_MODES: &[u32] = &[0, 1, 2, 3, 99, 100];
const UNDO_MACHINE_VALUES: [(&str, &str, &[u32]); 15] = [
    (r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers", "HwSchMode", &[1, 2]),
    (r"SYSTEM\CurrentControlSet\Control\Session Manager\Power", "HiberbootEnabled", &[0, 1]),
    // NTFS TRIM: 0 = TRIM on, 1 = TRIM off.
    (r"SYSTEM\CurrentControlSet\Control\FileSystem", "NtfsDisableDeleteNotify", &[0, 1]),
    (r"SOFTWARE\Microsoft\Windows\CurrentVersion\DeliveryOptimization\Config", "DODownloadMode", DO_MODES),
    // Older backups only: TweakHawk read the Settings app's copy here
    // before Dec 5. It's never written now, but Undo may still put back a
    // value saved from it.
    (r"SOFTWARE\Microsoft\Windows\CurrentVersion\DeliveryOptimization\Settings", "DownloadMode", DO_MODES),
    // Let Windows apps run in the background: 0 = you decide, 1 = all may,
    // 2 = none may. Its list of blocked apps is checked on its own (see
    // `deny_list_value`).
    (r"SOFTWARE\Policies\Microsoft\Windows\AppPrivacy", "LetAppsRunInBackground", &[0, 1, 2]),
    // Edge startup boost and Edge and Chrome running after you close them:
    // 0 = off, 1 = on.
    (r"SOFTWARE\Policies\Microsoft\Edge", "StartupBoostEnabled", &[0, 1]),
    (r"SOFTWARE\Policies\Microsoft\Edge", "BackgroundModeEnabled", &[0, 1]),
    (r"SOFTWARE\Policies\Google\Chrome", "BackgroundModeEnabled", &[0, 1]),
    // The Background apps tab (bgapps.rs): Chrome's Memory Saver (0 off,
    // 1 on) and its level (0 moderate, 1 balanced, 2 maximum), graphics
    // acceleration in Chrome and Edge, and Edge's sleeping tabs with the
    // timeouts Edge takes.
    (r"SOFTWARE\Policies\Google\Chrome", "HighEfficiencyModeEnabled", &[0, 1]),
    (r"SOFTWARE\Policies\Google\Chrome", "MemorySaverModeSavings", &[0, 1, 2]),
    (r"SOFTWARE\Policies\Google\Chrome", "HardwareAccelerationModeEnabled", &[0, 1]),
    (r"SOFTWARE\Policies\Microsoft\Edge", "HardwareAccelerationModeEnabled", &[0, 1]),
    (r"SOFTWARE\Policies\Microsoft\Edge", "SleepingTabsEnabled", &[0, 1]),
    (r"SOFTWARE\Policies\Microsoft\Edge", "SleepingTabsTimeout", &crate::bgapps::SLEEP_TIMEOUTS),
];

/// The PC's list of apps that may never run in the background. Undo may
/// delete it, or put back a list (or text split by ";") of package family
/// names only, never one naming Windows Security, the Store, Gaming
/// Services or another package TweakHawk never touches.
fn deny_list_value(rest: &str, name: &str, data: Option<&crate::backup::RegData>) -> bool {
    use crate::backup::RegData;
    let place = rest.trim_end_matches('\\').eq_ignore_ascii_case(r"SOFTWARE\Policies\Microsoft\Windows\AppPrivacy")
        && name.eq_ignore_ascii_case(crate::bloat::DENY_VALUE);
    place
        && match data {
            None => true,
            Some(d @ (RegData::Multi(_) | RegData::Str(_) | RegData::ExpandStr(_))) => crate::bloat::deny_entries(Some(d)).is_some_and(|e| crate::bloat::deny_list_ok(&e)),
            Some(_) => false,
        }
}

/// Values under HKEY_USERS that Undo may write: only the download mode
/// Windows Settings keeps for Delivery Optimization, in the Network Service
/// account (S-1-5-20), the account Delivery Optimization runs as.
const UNDO_USERS_VALUES: [(&str, &str, &[u32]); 1] = [(
    r"S-1-5-20\Software\Microsoft\Windows\CurrentVersion\DeliveryOptimization\Settings",
    "DownloadMode",
    DO_MODES,
)];

/// The policy values in your own account that TweakHawk sets (as
/// administrator only), with the values each may take: web suggestions in
/// Start search, 0 = shown, 1 = hidden; the older Copilot sidebar, 0 = on,
/// 1 = off; Recall snapshots, 0 = allowed, 1 = not saved.
const UNDO_USER_POLICY_VALUES: [(&str, &str, &[u32]); 3] = [
    (r"Software\Policies\Microsoft\Windows\Explorer", "DisableSearchBoxSuggestions", &[0, 1]),
    (r"Software\Policies\Microsoft\Windows\WindowsCopilot", "TurnOffWindowsCopilot", &[0, 1]),
    (r"Software\Policies\Microsoft\Windows\WindowsAI", "DisableAIDataAnalysis", &[0, 1]),
];

/// The Accessibility shortcut switches (dwFlags of STICKYKEYS, FILTERKEYS
/// and TOGGLEKEYS). ON = the feature is running. HOTKEY = its keyboard
/// shortcut can switch it on. Every other bit is left as it is.
pub const ACCESS_ON: u32 = 0x1;
pub const ACCESS_HOTKEY: u32 = 0x4;

/// The Flags text Windows saves ("510"), as a number. Only plain decimal
/// that fits; anything else is None, so an odd value is never guessed at.
pub fn parse_flags(text: Option<&str>) -> Option<u32> {
    let t = text?.trim();
    if t.is_empty() || t.len() > 10 || !t.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    t.parse::<u32>().ok()
}

/// True when the shortcut can switch the feature on while it's off: the
/// case that pops up a box mid-game.
pub fn hotkey_armed(flags: u32) -> bool {
    flags & ACCESS_HOTKEY != 0 && flags & ACCESS_ON == 0
}

/// The switches with only the shortcut turned off. None when there's
/// nothing to do: the shortcut is already off, or the feature is running
/// (you use it, so TweakHawk leaves it alone).
pub fn hotkey_cleared(flags: u32) -> Option<u32> {
    hotkey_armed(flags).then_some(flags & !ACCESS_HOTKEY)
}

/// Your own (HKCU) keys Undo may write any value in: the keys TweakHawk's
/// fixes and the script ever set (see paths.rs and preview.rs), and the two
/// startup switch keys. Nothing else in your account, so a planted backup
/// entry can't set things like Environment or Software\Classes.
const UNDO_USER_KEYS: [&str; 20] = [
    r"Software\Microsoft\GameBar",
    r"Software\Microsoft\Windows\CurrentVersion\GameDVR",
    r"System\GameConfigStore",
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\VisualEffects",
    r"Control Panel\Desktop\WindowMetrics",
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
    r"Software\Microsoft\Windows\DWM",
    r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
    r"Software\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications",
    r"Software\Microsoft\Windows\CurrentVersion\Search",
    r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager",
    r"Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo",
    r"Software\Microsoft\Windows\CurrentVersion\Privacy",
    r"Software\Microsoft\DirectX\UserGpuPreferences",
    r"Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers",
    r"Control Panel\Mouse",
    r"Control Panel\Accessibility\StickyKeys",
    r"Control Panel\Accessibility\Keyboard Response",
    r"Control Panel\Accessibility\ToggleKeys",
    r"Software\Microsoft\Windows NT\CurrentVersion\Winlogon",
];

/// Your own startup switch keys (Settings > Apps > Startup), any app's switch.
const UNDO_USER_STARTUP_KEYS: [&str; 2] = [
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder",
];

/// Your own Run key: only TweakHawk's own "start with Windows" entry.
fn own_run_value(rest: &str, name: &str) -> bool {
    let run = crate::startup::RUN_KEY.trim_start_matches(r"HKCU:\");
    rest.trim_end_matches('\\').eq_ignore_ascii_case(run) && name.eq_ignore_ascii_case(crate::startup::RUN_NAME)
}

fn user_key_listed(rest: &str) -> bool {
    let rest = rest.trim_end_matches('\\');
    UNDO_USER_KEYS.iter().chain(UNDO_USER_STARTUP_KEYS.iter()).any(|k| k.eq_ignore_ascii_case(rest))
}

/// In two listed keys only some values are TweakHawk's, so Undo is limited
/// further: in Winlogon only RestartApps (a number), and in the
/// Compatibility list (Layers) only a line for a program, named by its full
/// .exe path, holding text. Layers Undo also only ever takes TweakHawk's own
/// flags off (see layers_undo). Every other key in the list: any value.
fn user_value_listed(rest: &str, name: &str, data: Option<&crate::backup::RegData>) -> bool {
    let rest = rest.trim_end_matches('\\');
    let key = |p: &str| rest.eq_ignore_ascii_case(p.trim_start_matches(r"HKCU:\"));
    if key(crate::paths::WINLOGON_USER) {
        return name.eq_ignore_ascii_case("RestartApps") && matches!(data, None | Some(crate::backup::RegData::Dword(_)));
    }
    if key(crate::paths::APPCOMPAT_LAYERS) {
        let b = name.as_bytes();
        let full_path = (b.len() > 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\') || name.starts_with(r"\\");
        return full_path
            && name.to_ascii_lowercase().ends_with(".exe")
            && matches!(data, None | Some(crate::backup::RegData::Str(_)));
    }
    true
}

fn listed_value(list: &[(&str, &str, &[u32])], rest: &str, name: &str, data: Option<&crate::backup::RegData>) -> bool {
    let rest = rest.trim_end_matches('\\');
    list.iter().any(|(k, n, allowed)| {
        k.eq_ignore_ascii_case(rest)
            && n.eq_ignore_ascii_case(name)
            && match data {
                None => true,
                Some(crate::backup::RegData::Dword(v)) => allowed.contains(v),
                Some(_) => false,
            }
    })
}

/// Whether Undo may put this value back (`data`) or delete it (None).
/// Your own keys: only the keys TweakHawk writes (`UNDO_USER_KEYS`), its own
/// Run entry, and in your policy keys only the values TweakHawk sets.
/// Machine-wide: a startup switch only back to "on" (TweakHawk only
/// ever turns apps off, so Undo never needs to turn one off), and single
/// values TweakHawk changes, only with a value they normally hold.
pub fn undo_may_write_value(path: &str, name: &str, data: Option<&crate::backup::RegData>) -> bool {
    match split_reg_path(path) {
        Some((Hive::CurrentUser, rest)) if plain_key(rest) => {
            if user_policy_key(rest) {
                listed_value(&UNDO_USER_POLICY_VALUES, rest, name, data)
            } else {
                (user_key_listed(rest) && user_value_listed(rest, name, data)) || own_run_value(rest, name)
            }
        }
        Some((Hive::LocalMachine, rest)) if plain_key(rest) => {
            if startup_switch_key(rest) {
                return match data {
                    None => true,
                    Some(crate::backup::RegData::Binary(b)) => !b.is_empty() && startup_enabled(Some(b)),
                    Some(_) => false,
                };
            }
            listed_value(&UNDO_MACHINE_VALUES, rest, name, data) || deny_list_value(rest, name, data)
        }
        Some((Hive::Users, rest)) if plain_key(rest) => listed_value(&UNDO_USERS_VALUES, rest, name, data),
        _ => false,
    }
}

/// A GUID's parts the way Windows lays it out (data1, data2, data3, data4),
/// from text like 48e6b7a6-50f5-4782-a5d4-53bb8f07e226. Only that exact form.
pub fn guid_parts(text: &str) -> Option<(u32, u16, u16, [u8; 8])> {
    let t = text.trim().trim_start_matches('{').trim_end_matches('}');
    let g: Vec<&str> = t.split('-').collect();
    let lens = [8, 4, 4, 4, 12];
    if g.len() != 5 || g.iter().zip(lens).any(|(p, n)| p.len() != n || !p.bytes().all(|b| b.is_ascii_hexdigit())) {
        return None;
    }
    let mut d4 = [0u8; 8];
    let tail = format!("{}{}", g[3], g[4]);
    for (i, byte) in d4.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&tail[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some((
        u32::from_str_radix(g[0], 16).ok()?,
        u16::from_str_radix(g[1], 16).ok()?,
        u16::from_str_radix(g[2], 16).ok()?,
        d4,
    ))
}

/// The other way: lower-case text.
pub fn guid_text(d1: u32, d2: u16, d3: u16, d4: [u8; 8]) -> String {
    format!(
        "{d1:08x}-{d2:04x}-{d3:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        d4[0], d4[1], d4[2], d4[3], d4[4], d4[5], d4[6], d4[7]
    )
}

pub fn gb(bytes: u64) -> u64 {
    // Round to the nearest whole GB, like [math]::Round in the script.
    (bytes as f64 / 1_073_741_824.0).round() as u64
}

pub fn mb(bytes: u64) -> u64 {
    (bytes as f64 / 1_048_576.0).round() as u64
}

/// 1840 -> "1,840", so big numbers are easy to read.
pub fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

// ---------------------------------------------------------------------------
// DirectX settings ("Optimizations for windowed games")
// ---------------------------------------------------------------------------

/// Windows keeps its graphics settings as one text value, like
/// "SwapEffectUpgradeEnable=1;VRROptimizeEnable=0;". This finds one entry.
pub fn directx_setting<'a>(settings: Option<&'a str>, key: &str) -> Option<&'a str> {
    settings?
        .split(';')
        .filter_map(|part| part.split_once('='))
        .find(|(k, _)| k.trim().eq_ignore_ascii_case(key))
        .map(|(_, v)| v.trim())
}

/// The same text with one entry set, every other entry kept as it was.
pub fn with_directx_setting(settings: Option<&str>, key: &str, value: &str) -> String {
    let mut out = String::new();
    let mut found = false;
    for part in settings.unwrap_or("").split(';').filter(|p| !p.trim().is_empty()) {
        match part.split_once('=') {
            Some((k, _)) if k.trim().eq_ignore_ascii_case(key) => {
                if !found {
                    out.push_str(&format!("{key}={value};"));
                    found = true;
                }
            }
            _ => {
                out.push_str(part);
                out.push(';');
            }
        }
    }
    if !found {
        out.push_str(&format!("{key}={value};"));
    }
    out
}

/// The same text without one entry.
pub fn without_directx_setting(settings: &str, key: &str) -> String {
    settings
        .split(';')
        .filter(|p| !p.trim().is_empty())
        .filter(|p| !p.split_once('=').is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case(key)))
        .map(|p| format!("{p};"))
        .collect()
}

/// The entries TweakHawk itself sets in DirectX's settings texts.
pub const DIRECTX_KEYS_FRAMEFORGE_SETS: &[&str] = &["SwapEffectUpgradeEnable", "GpuPreference"];

/// Undo for one of DirectX's settings texts. `now` is the text today and
/// `saved` the one from before TweakHawk (None: there was no value). Only
/// TweakHawk's own entries go back to how they were; anything Windows or
/// you changed since (Auto HDR, say) stays. None means delete the value.
pub fn directx_undo(now: Option<&str>, saved: Option<&str>) -> Option<String> {
    let mut out = now.unwrap_or("").to_string();
    for key in DIRECTX_KEYS_FRAMEFORGE_SETS {
        out = match directx_setting(saved, key) {
            Some(v) => with_directx_setting(Some(&out), key, v),
            None => without_directx_setting(&out, key),
        };
    }
    if out.is_empty() && saved.is_none() {
        None
    } else {
        Some(out)
    }
}

/// "Disable fullscreen optimizations" on the Compatibility tab.
pub const LAYER_FULLSCREEN_OFF: &str = "DISABLEDXMAXIMIZEDWINDOWEDMODE";
/// "Override high DPI scaling behavior: Application" on the Compatibility tab.
pub const LAYER_DPI_APP: &str = "HIGHDPIAWARE";
/// The only compatibility flags TweakHawk ever adds, or takes away on Undo.
pub const LAYER_FLAGS_FRAMEFORGE_SETS: &[&str] = &[LAYER_FULLSCREEN_OFF, LAYER_DPI_APP];
/// The other two answers to the high DPI question (System, System
/// (Enhanced)). With one of them on the line, yours stays and TweakHawk
/// adds no DPI flag.
const LAYER_DPI_OTHERS: &[&str] = &["DPIUNAWARE", "GDIDPISCALING"];

/// The words on a compatibility line, as Windows wrote them.
pub fn layer_words(line: Option<&str>) -> Vec<&str> {
    line.unwrap_or("").split_whitespace().collect()
}

/// True when a word is a marker Windows puts in front ("~", "$"), not a flag.
fn layer_marker(w: &str) -> bool {
    w == "~" || w == "$"
}

/// A compatibility line with `want` added. Every word already there stays,
/// in its place; a new line starts with "~" the way Windows writes your own
/// ones. Returns the line and the flags that were really added. The DPI flag
/// is never added when another DPI answer is already on the line.
pub fn with_layer_flags(now: Option<&str>, want: &[&str]) -> (String, Vec<String>) {
    let mut words: Vec<String> = layer_words(now).iter().map(|w| w.to_string()).collect();
    let has = |words: &[String], f: &str| words.iter().any(|w| w.eq_ignore_ascii_case(f));
    let mut added = Vec::new();
    for f in LAYER_FLAGS_FRAMEFORGE_SETS.iter().filter(|f| want.iter().any(|w| w.eq_ignore_ascii_case(f))) {
        if has(&words, f) || (*f == LAYER_DPI_APP && LAYER_DPI_OTHERS.iter().any(|o| has(&words, o))) {
            continue;
        }
        if words.is_empty() {
            words.push("~".into());
        }
        words.push((*f).to_string());
        added.push((*f).to_string());
    }
    (words.join(" "), added)
}

/// The TweakHawk flags on the line now that weren't on the saved one.
pub fn layer_flags_added(now: Option<&str>, saved: Option<&str>) -> Vec<String> {
    let before = layer_words(saved);
    layer_words(now)
        .into_iter()
        .filter(|w| LAYER_FLAGS_FRAMEFORGE_SETS.iter().any(|f| f.eq_ignore_ascii_case(w)))
        .filter(|w| !before.iter().any(|b| b.eq_ignore_ascii_case(w)))
        .map(str::to_string)
        .collect()
}

/// Undo for one compatibility line. `now` is the line today and `saved` the
/// one from before TweakHawk. Only the flags TweakHawk added come off,
/// read against the line as it is now: whatever else is on it (yours, a
/// game's installer's) stays, and the saved text itself is never written
/// back. None means delete the value: no flag is left on it.
pub fn layers_undo(now: Option<&str>, saved: Option<&str>) -> Option<String> {
    let added = layer_flags_added(now, saved);
    let left: Vec<&str> = layer_words(now).into_iter().filter(|w| !added.iter().any(|a| a.eq_ignore_ascii_case(w))).collect();
    if left.iter().all(|w| layer_marker(w)) {
        None
    } else {
        Some(left.join(" "))
    }
}

/// "Optimizations for windowed games": Some(true) on, Some(false) off,
/// None when Windows has no setting saved yet.
pub fn windowed_optimizations(settings: Option<&str>) -> Option<bool> {
    directx_setting(settings, "SwapEffectUpgradeEnable").map(|v| v == "1")
}

/// Windows' "Variable refresh rate" for games (Settings > System > Display >
/// Graphics): Some(true) on, Some(false) off, None when nothing is saved.
pub fn variable_refresh(settings: Option<&str>) -> Option<bool> {
    directx_setting(settings, "VRROptimizeEnable").map(|v| v == "1")
}

/// How one of TweakHawk's files is named in a message, without the
/// user's own folder (and so their Windows user name) in it.
pub fn app_file_shown(name: &str) -> String {
    format!(r"%LOCALAPPDATA%\FpsBooster\{name}")
}

/// Caps a list the screens send in: at most `items` entries, each at most
/// `len` letters. Longer entries are dropped, not cut, so a cut name can't
/// turn into another one.
pub fn capped(list: Vec<String>, items: usize, len: usize) -> Vec<String> {
    list.into_iter().filter(|s| s.chars().count() <= len).take(items).collect()
}

/// The settings a program TweakHawk starts as administrator (Windows
/// PowerShell, powercfg) keeps from TweakHawk's own. Everything else is
/// left out: COR_PROFILER, DOTNET_* and the like make .NET load a DLL of
/// someone else's choosing into it. PATH, SystemRoot and windir are set
/// from Windows' own folders instead.
pub fn child_env_keep(name: &str) -> bool {
    const KEEP: &[&str] = &[
        "ALLUSERSPROFILE", "APPDATA", "COMPUTERNAME", "ComSpec", "HOMEDRIVE", "HOMEPATH",
        "LOCALAPPDATA", "NUMBER_OF_PROCESSORS", "OS", "PATHEXT", "PROCESSOR_ARCHITECTURE",
        "ProgramData", "ProgramFiles", "ProgramFiles(x86)", "ProgramW6432", "PUBLIC",
        "SystemDrive", "TEMP", "TMP", "USERDOMAIN", "USERNAME", "USERPROFILE",
    ];
    KEEP.iter().any(|k| k.eq_ignore_ascii_case(name))
}

/// What Undo says for a setting it can't put back without administrator.
pub const NEEDS_ADMIN: &str = "needs TweakHawk running as administrator";

/// Said once under Undo or Put back when something was left only because
/// TweakHawk wasn't running as administrator.
pub const UNDO_ADMIN_NOTE: &str = "Some settings need administrator to put back, like the older Copilot sidebar and Recall switches. Right-click TweakHawk, pick Run as administrator, and Undo again.";

/// True when putting this registry value back needs TweakHawk running as
/// administrator: anything machine-wide (or another account's, under
/// HKEY_USERS), and your own policies under
/// HKCU\Software\Policies (Windows lets only administrators change those,
/// which is where the Copilot and Recall switches are).
pub fn undo_needs_admin(path: &str) -> bool {
    match split_reg_path(path) {
        Some((Hive::LocalMachine | Hive::Users, _)) => true,
        Some((Hive::CurrentUser, rest)) => {
            let r = rest.trim_end_matches('\\').to_ascii_lowercase();
            r == r"software\policies" || r.starts_with(r"software\policies\")
        }
        _ => false,
    }
}

/// The note for an Undo that left settings only for want of administrator.
/// None when TweakHawk runs as administrator or nothing was left that way.
pub fn undo_admin_note(left: &[String], admin: bool) -> Option<&'static str> {
    (!admin && left.iter().any(|l| l.ends_with(NEEDS_ADMIN))).then_some(UNDO_ADMIN_NOTE)
}

/// FILE_ATTRIBUTE_REPARSE_POINT: a link or junction. TweakHawk's own
/// folder and files must never be one (see files::folder).
pub fn is_reparse_point(attributes: u32) -> bool {
    attributes & 0x400 != 0
}

#[cfg(test)]
mod tests {
    #[test]
    fn copilot_and_recall_undo_needs_admin() {
        use super::{undo_admin_note, undo_needs_admin, NEEDS_ADMIN};
        assert!(undo_needs_admin(crate::paths::COPILOT_POLICY_USER));
        assert!(undo_needs_admin(crate::paths::WINDOWS_AI_POLICY_USER));
        assert!(undo_needs_admin(r"HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Run"));
        assert!(!undo_needs_admin(r"HKCU:\Software\Microsoft\GameBar"));
        assert!(!undo_needs_admin(r"HKCU:\Software\PoliciesNot\X"), "only the Policies key itself");
        let left = vec![format!(r"{}\TurnOffWindowsCopilot: {NEEDS_ADMIN}", crate::paths::COPILOT_POLICY_USER)];
        let note = undo_admin_note(&left, false).expect("a note when not admin");
        assert!(note.contains("Copilot") && note.contains("Recall") && note.contains("Run as administrator"));
        assert!(undo_admin_note(&left, true).is_none(), "admin: the reason is something else");
        assert!(undo_admin_note(&["Power plan (Balanced): it failed".to_string()], false).is_none());
        assert!(undo_admin_note(&[], false).is_none());
    }

    #[test]
    fn directx_undo_puts_back_only_frameforges_entries() {
        use super::directx_undo;
        // Auto HDR was turned on after the fix: it stays.
        assert_eq!(
            directx_undo(Some("SwapEffectUpgradeEnable=1;AutoHDREnable=1;"), Some("SwapEffectUpgradeEnable=0;")).as_deref(),
            Some("SwapEffectUpgradeEnable=0;AutoHDREnable=1;")
        );
        // No value before: TweakHawk's entry goes, the rest stays.
        assert_eq!(directx_undo(Some("GpuPreference=2;AutoHDREnable=1;"), None).as_deref(), Some("AutoHDREnable=1;"));
        // No value before and nothing else since: the value is deleted.
        assert_eq!(directx_undo(Some("GpuPreference=2;"), None), None);
        // The saved text had no GpuPreference: it's removed, not left at 2.
        assert_eq!(directx_undo(Some("VRROptimizeEnable=0;GpuPreference=2;"), Some("VRROptimizeEnable=1;")).as_deref(), Some("VRROptimizeEnable=0;"));
    }

    #[test]
    fn a_list_from_the_screens_is_capped() {
        let many: Vec<String> = (0..500).map(|i| format!("fix{i}")).collect();
        assert_eq!(super::capped(many, 64, 100).len(), 64);
        let long = vec!["a".repeat(101), "power".into()];
        assert_eq!(super::capped(long, 64, 100), vec!["power".to_string()]);
    }

    #[test]
    fn a_child_program_doesnt_get_a_profiler_or_path() {
        for bad in ["COR_ENABLE_PROFILING", "COR_PROFILER", "COR_PROFILER_PATH", "CORECLR_PROFILER", "DOTNET_STARTUP_HOOKS", "PATH", "PSModulePath", "SystemRoot", "windir"] {
            assert!(!super::child_env_keep(bad), "{bad}");
        }
        assert!(super::child_env_keep("TEMP"));
        assert!(super::child_env_keep("userprofile"));
    }

    #[test]
    fn a_file_in_a_message_has_no_user_name() {
        assert_eq!(super::app_file_shown("backup.json"), r"%LOCALAPPDATA%\FpsBooster\backup.json");
    }

    #[test]
    fn a_junction_or_link_is_spotted() {
        assert!(super::is_reparse_point(0x10 | 0x400), "junction (folder + reparse)");
        assert!(super::is_reparse_point(0x400 | 0x20));
        assert!(!super::is_reparse_point(0x10), "plain folder");
        assert!(!super::is_reparse_point(0x20 | 0x80), "plain file");
    }

    #[test]
    fn undo_writes_only_delivery_optimization_under_hkey_users() {
        use super::{undo_may_write, undo_may_write_value, undo_needs_admin};
        use crate::backup::RegData;
        let ok = crate::paths::DO_SETTINGS;
        assert!(undo_may_write_value(ok, "DownloadMode", Some(&RegData::Dword(1))));
        assert!(undo_may_write_value(&ok.to_lowercase(), "downloadmode", Some(&RegData::Dword(3))));
        assert!(undo_may_write_value(ok, "DownloadMode", None), "it wasn't there before");
        assert!(!undo_may_write_value(ok, "DownloadMode", Some(&RegData::Dword(7))), "not a download mode");
        assert!(!undo_may_write_value(ok, "Other", Some(&RegData::Dword(0))));
        assert!(!undo_may_write(ok), "never a whole key");
        assert!(undo_needs_admin(ok));
        // Another account, another key, or a doubled backslash: never.
        assert!(!undo_may_write_value(r"HKU:\S-1-5-21-1-2-3-1001\Software\Microsoft\Windows\CurrentVersion\DeliveryOptimization\Settings", "DownloadMode", Some(&RegData::Dword(0))));
        assert!(!undo_may_write_value(r"HKU:\S-1-5-20\Software\Microsoft\Windows\CurrentVersion\Run", "DownloadMode", Some(&RegData::Dword(0))));
        assert!(!undo_may_write_value(r"HKU:\S-1-5-20\\Software\Microsoft\Windows\CurrentVersion\DeliveryOptimization\Settings", "DownloadMode", Some(&RegData::Dword(0))));
        assert!(!undo_may_write_value(r"HKU:\.DEFAULT\Software\Microsoft\Windows\CurrentVersion\Run", "x", None));
        // The old HKLM place stays allowed for older backups.
        assert!(undo_may_write_value(crate::paths::DO_SETTINGS_OLD, "DownloadMode", Some(&RegData::Dword(1))));
    }

    #[test]
    fn undo_leaves_your_policy_keys_alone() {
        use super::{undo_may_write, undo_may_write_value};
        use crate::backup::RegData;
        let explorer = r"HKCU:\Software\Policies\Microsoft\Windows\Explorer";
        assert!(!undo_may_write(explorer), "the key as a whole is off limits");
        assert!(undo_may_write_value(explorer, "DisableSearchBoxSuggestions", Some(&RegData::Dword(0))));
        assert!(undo_may_write_value(explorer, "DisableSearchBoxSuggestions", None));
        assert!(!undo_may_write_value(explorer, "DisableSearchBoxSuggestions", Some(&RegData::Dword(7))));
        assert!(!undo_may_write_value(explorer, "NoRun", Some(&RegData::Dword(0))), "another policy");
        for planted in [
            r"HKCU:\Software\Policies\Microsoft\Windows\System",
            r"hkcu:\software\policies",
            r"HKCU:\Software\Microsoft\Windows\CurrentVersion\Policies\System",
            r"HKCU:\Software\\Policies\Microsoft\Windows\Explorer",
            r"HKCU:\\Software\Policies\Microsoft\Windows\Explorer",
        ] {
            assert!(!undo_may_write_value(planted, "DisableTaskMgr", Some(&RegData::Dword(0))), "{planted}");
            assert!(!undo_may_write_value(planted, "DisableTaskMgr", None), "{planted}");
        }
        assert!(!undo_may_write_value(r"HKCU:\Software\PoliciesNot\X", "A", Some(&RegData::Dword(1))), "not a key TweakHawk writes");
        assert!(undo_may_write_value(r"HKCU:\Software\Microsoft\GameBar", "AutoGameModeEnabled", Some(&RegData::Dword(1))));
    }

    #[test]
    fn undo_writes_only_your_keys_tweakhawk_uses() {
        use super::undo_may_write_value as ok;
        use crate::backup::RegData;
        let d = RegData::Dword(0);
        // Every key a fix sets, so Undo of existing backups still works.
        for id in ["gamemode", "dvr", "vfx", "transparency", "bgapps", "mouse", "widgets", "tips", "restart-apps"] {
            let targets = crate::preview::registry_targets(id, false, None);
            assert!(!targets.is_empty(), "{id} has no registry targets");
            for tg in targets.iter().filter(|t| t.path.starts_with("HKCU:")) {
                assert!(ok(tg.path, tg.name, Some(&tg.new)), "{id}: {} {}", tg.path, tg.name);
                assert!(ok(tg.path, tg.name, None), "{id}: {} {}", tg.path, tg.name);
            }
        }
        // "tips" covers the three keys of the ads and tips fix.
        let tips: Vec<&str> = crate::preview::registry_targets("tips", false, None).iter().map(|t| t.path).collect();
        for key in [crate::paths::CONTENT_DELIVERY, crate::paths::ADVERTISING, crate::paths::PRIVACY] {
            assert!(tips.contains(&key), "tips misses {key}");
        }
        // Winlogon: only RestartApps, as a number.
        let wl = crate::paths::WINLOGON_USER;
        assert!(ok(wl, "RestartApps", Some(&RegData::Dword(1))));
        assert!(!ok(wl, "RestartApps", Some(&RegData::Str("1".into()))));
        for name in ["Shell", "Userinit", "AutoAdminLogon"] {
            assert!(!ok(wl, name, Some(&RegData::Str(r"C:\evil.exe".into()))), "{name}");
            assert!(!ok(wl, name, None), "{name}");
        }
        // Compatibility list: a program's full .exe path holding text only.
        let layers = crate::paths::APPCOMPAT_LAYERS;
        assert!(ok(layers, r"C:\Games\g.exe", Some(&RegData::Str("~ HIGHDPIAWARE".into()))));
        assert!(ok(layers, r"\\server\share\g.exe", None));
        assert!(!ok(layers, r"C:\Games\g.exe", Some(&d)));
        for name in ["g.exe", r"C:\Games\g.dll", "Evil", ""] {
            assert!(!ok(layers, name, Some(&RegData::Str("~ RUNASADMIN".into()))), "{name}");
        }
        for (path, name) in crate::preview::hotkey_places() {
            assert!(ok(path, name, Some(&RegData::Str("510".into()))));
        }
        assert!(ok(crate::paths::DIRECTX_USER, r"C:\Games\g.exe", Some(&RegData::Str("GpuPreference=2;".into()))));
        assert!(ok(crate::paths::APPCOMPAT_LAYERS, r"C:\Games\g.exe", None));
        assert!(ok(r"hkcu:\control panel\mouse\", "MouseSpeed", Some(&RegData::Str("1".into()))));
        assert!(ok(r"HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder", "x.lnk", None));
        // TweakHawk's own start-with-Windows entry, and nothing else in Run.
        assert!(ok(crate::startup::RUN_KEY, crate::startup::RUN_NAME, None));
        assert!(!ok(crate::startup::RUN_KEY, "Evil", Some(&RegData::Str(r"C:\evil.exe".into()))));
        // Planted entries elsewhere in your account.
        for (path, name) in [
            (r"HKCU:\Environment", "Path"),
            (r"HKCU:\Software\Classes\exefile\shell\open\command", ""),
            (r"HKCU:\Software\Microsoft\Windows\CurrentVersion\RunOnce", "x"),
            (r"HKCU:\Software\Microsoft\GameBar\Sub", "x"),
            (r"HKCU:\Software\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\x.exe", "Debugger"),
        ] {
            assert!(!ok(path, name, Some(&d)), "{path}");
            assert!(!ok(path, name, None), "{path}");
        }
    }

    #[test]
    fn undo_only_turns_startup_apps_back_on() {
        use super::{startup_disabled_bytes, undo_may_write_value};
        use crate::backup::RegData;
        let run = r"HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
        let on = vec![2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        assert!(undo_may_write_value(run, "SomeApp", Some(&RegData::Binary(on))));
        assert!(undo_may_write_value(run, "SomeApp", None), "deleting means on");
        assert!(!undo_may_write_value(run, "SecurityHealth", Some(&RegData::Binary(startup_disabled_bytes(1)))), "never off");
        assert!(!undo_may_write_value(run, "SomeApp", Some(&RegData::Binary(vec![]))));
        assert!(!undo_may_write_value(run, "SomeApp", Some(&RegData::Dword(2))));
        let user_run = r"HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
        assert!(undo_may_write_value(user_run, "SomeApp", Some(&RegData::Binary(startup_disabled_bytes(1)))), "your own: any value");
    }

    #[test]
    fn undo_writes_only_known_machine_keys() {
        use super::undo_may_write;
        assert!(undo_may_write(r"HKCU:\Software\Microsoft\GameBar"));
        assert!(undo_may_write(r"HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"));
        assert!(undo_may_write(r"hklm:\software\microsoft\windows\currentversion\explorer\startupapproved\Run32\"));
        assert!(undo_may_write(r"HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder"));
        assert!(!undo_may_write(r"HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Run"), "a planted startup program");
        assert!(!undo_may_write(r"HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\x.exe"));
        assert!(!undo_may_write(r"HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run\Sub"));
        assert!(!undo_may_write(r"HKCR:\exefile"));
        assert!(!undo_may_write("nonsense"));
        let g = "48e6b7a6-50f5-4782-a5d4-53bb8f07e226";
        let p = super::guid_parts(g).unwrap();
        assert_eq!(p.0, 0x48e6_b7a6);
        assert_eq!(p.3, [0xa5, 0xd4, 0x53, 0xbb, 0x8f, 0x07, 0xe2, 0x26]);
        assert_eq!(super::guid_text(p.0, p.1, p.2, p.3), g);
        assert_eq!(super::guid_parts("{48E6B7A6-50F5-4782-A5D4-53BB8F07E226}").unwrap(), p);
        assert!(super::guid_parts("48e6b7a6-50f5-4782-a5d4-53bb8f07e22").is_none());
        assert!(super::guid_parts("48e6b7a6-50f5-4782-a5d4-53bb8f07e22z").is_none());
        use super::undo_may_write_value;
        use crate::backup::RegData;
        let g = r"HKLM:\SYSTEM\CurrentControlSet\Control\GraphicsDrivers";
        assert!(!undo_may_write(g), "the key as a whole stays off limits");
        assert!(undo_may_write_value(g, "HwSchMode", Some(&RegData::Dword(2))));
        assert!(undo_may_write_value(g, "HwSchMode", None));
        assert!(!undo_may_write_value(g, "HwSchMode", Some(&RegData::Dword(0))));
        assert!(!undo_may_write_value(g, "TdrLevel", Some(&RegData::Dword(0))));
        let fs = r"HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Power";
        assert!(!undo_may_write(fs), "Fast Startup's key as a whole stays off limits");
        assert!(undo_may_write_value(fs, "HiberbootEnabled", Some(&RegData::Dword(1))));
        assert!(undo_may_write_value(fs, "HiberbootEnabled", Some(&RegData::Dword(0))));
        assert!(undo_may_write_value(fs, "HiberbootEnabled", None));
        assert!(!undo_may_write_value(fs, "HiberbootEnabled", Some(&RegData::Dword(2))));
        assert!(!undo_may_write_value(fs, "HiberbootEnabled", Some(&RegData::Str("1".into()))));
        assert!(!undo_may_write_value(fs, "SomethingElse", Some(&RegData::Dword(0))));
        let hib = r"HKLM:\SYSTEM\CurrentControlSet\Control\Power";
        assert!(!undo_may_write_value(hib, "HibernateEnabled", Some(&RegData::Dword(0))), "hibernation is never written");
        assert!(!undo_may_write_value(hib, "HiberbootEnabled", Some(&RegData::Dword(0))), "only under Session Manager");
        assert!(undo_may_write_value(r"HKCU:\Control Panel\Mouse", "MouseSpeed", Some(&RegData::Str("1".into()))));
        // Delivery Optimization: only Microsoft's download modes, only these
        // two values, and never its policy.
        for (key, name) in [
            (r"HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\DeliveryOptimization\Config", "DODownloadMode"),
            (r"HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\DeliveryOptimization\Settings", "DownloadMode"),
        ] {
            assert!(!undo_may_write(key), "the key as a whole stays off limits");
            for mode in [0, 1, 2, 3, 99, 100] {
                assert!(undo_may_write_value(key, name, Some(&RegData::Dword(mode))), "{name} {mode}");
            }
            assert!(undo_may_write_value(key, name, None));
            for bad in [4, 63, 64, 101] {
                assert!(!undo_may_write_value(key, name, Some(&RegData::Dword(bad))), "{name} {bad}");
            }
            assert!(!undo_may_write_value(key, name, Some(&RegData::Str("0".into()))));
            assert!(!undo_may_write_value(key, "DOMaxUploadBandwidth", Some(&RegData::Dword(0))));
        }
        let dop = r"HKLM:\SOFTWARE\Policies\Microsoft\Windows\DeliveryOptimization";
        assert!(!undo_may_write_value(dop, "DODownloadMode", Some(&RegData::Dword(0))), "the policy is never written");
        assert!(!undo_may_write_value(dop, "DODownloadMode", None));
    }

    #[test]
    fn accessibility_shortcut_bits_change_only_the_shortcut() {
        // Windows' usual saved texts: Sticky 510, Filter 126, Toggle 62.
        assert_eq!(parse_flags(Some("510")), Some(510));
        assert_eq!(parse_flags(Some(" 126 ")), Some(126));
        for odd in [None, Some(""), Some("-1"), Some("0x1FE"), Some("5 10"), Some("99999999999"), Some("1e3")] {
            assert_eq!(parse_flags(odd), None, "{odd:?}");
        }
        // Only bit 0x4 goes; every other bit stays exactly as it was.
        for (flags, want) in [(510, 506), (126, 122), (62, 58), (0x4, 0), (0xFFFF_FFFE, 0xFFFF_FFFA)] {
            assert_eq!(hotkey_cleared(flags), Some(want), "{flags}");
            assert_eq!(hotkey_cleared(flags).unwrap() ^ flags, ACCESS_HOTKEY);
        }
        // Already off: nothing to do.
        for flags in [506, 122, 58, 0, 2] {
            assert_eq!(hotkey_cleared(flags), None, "{flags}");
            assert!(!hotkey_armed(flags));
        }
        // The feature is running: left alone, shortcut and all.
        for flags in [511, 127, 63, 0x5, 0x1] {
            assert_eq!(hotkey_cleared(flags), None, "{flags}");
            assert!(!hotkey_armed(flags));
        }
        assert!(hotkey_armed(510) && hotkey_armed(126) && hotkey_armed(62));
    }

    #[test]
    fn undo_may_put_back_the_copilot_and_recall_policies_only_as_on_or_off() {
        use crate::backup::RegData;
        for (key, name) in [
            (r"HKCU:\Software\Policies\Microsoft\Windows\WindowsCopilot", "TurnOffWindowsCopilot"),
            (r"HKCU:\Software\Policies\Microsoft\Windows\WindowsAI", "DisableAIDataAnalysis"),
        ] {
            assert!(!undo_may_write(key), "the policy key as a whole stays off limits");
            assert!(undo_may_write_value(key, name, Some(&RegData::Dword(0))));
            assert!(undo_may_write_value(key, name, Some(&RegData::Dword(1))));
            assert!(undo_may_write_value(key, name, None));
            assert!(!undo_may_write_value(key, name, Some(&RegData::Dword(2))));
            assert!(!undo_may_write_value(key, name, Some(&RegData::Str("1".into()))));
            assert!(!undo_may_write_value(key, "SomethingElse", Some(&RegData::Dword(1))));
        }
        // The PC's policies are never written, nor Recall's removal switch.
        for (key, name) in [
            (r"HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsCopilot", "TurnOffWindowsCopilot"),
            (r"HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsAI", "DisableAIDataAnalysis"),
            (r"HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsAI", "AllowRecallEnablement"),
            (r"HKCU:\Software\Policies\Microsoft\Windows\WindowsAI", "AllowRecallEnablement"),
        ] {
            assert!(!undo_may_write_value(key, name, Some(&RegData::Dword(0))), "{key} {name}");
            assert!(!undo_may_write_value(key, name, None), "{key} {name}");
        }
        // The Accessibility switches are plain settings in your own account.
        for key in [
            r"HKCU:\Control Panel\Accessibility\StickyKeys",
            r"HKCU:\Control Panel\Accessibility\Keyboard Response",
            r"HKCU:\Control Panel\Accessibility\ToggleKeys",
        ] {
            assert!(undo_may_write_value(key, "Flags", Some(&RegData::Str("510".into()))));
        }
    }

    use super::*;

    #[test]
    fn reads_power_plans() {
        let list = "Existing Power Schemes (* Active)\n-----------------------------------\n\
            Power Scheme GUID: 381b4222-f694-41f0-9685-ff5bb260df2e  (Balanced) *\n\
            Power Scheme GUID: 8C5E7FDA-E8BF-4A96-9A85-A6E23A8C635C  (High performance)\n";
        let plans = parse_power_list(list);
        assert_eq!(plans.len(), 2);
        assert_eq!(plans[0].name, "Balanced");
        assert_eq!(plans[1].guid, HIGH_PERF_GUID);
        let active = parse_active_scheme("Power Scheme GUID: 381b4222-f694-41f0-9685-ff5bb260df2e  (Balanced)");
        assert_eq!(active.as_deref(), Some("381b4222-f694-41f0-9685-ff5bb260df2e"));
        assert_eq!(find_guid("no guid here"), None);
    }

    #[test]
    fn nvidia_versions() {
        assert_eq!(nvidia_version("32.0.15.6094").as_deref(), Some("560.94"));
        assert_eq!(nvidia_version("31.0.15.3623").as_deref(), Some("536.23"));
        assert_eq!(nvidia_version("1.2"), None);
    }

    #[test]
    fn dates() {
        assert_eq!(parse_cim_date("20240115000000.000000-000"), Some((2024, 1, 15)));
        assert_eq!(parse_cim_date("garbage"), None);
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(2000, 3, 1), 11_017);
        for d in [-1000, 0, 59, 11_017, 20_000, 21_000] {
            let (y, m, dd) = civil_from_days(d);
            assert_eq!(days_from_civil(y, m, dd), d);
        }
        assert_eq!(iso_utc(0), "1970-01-01T00:00:00");
        assert_eq!(iso_utc(1_795_521_600), "2026-11-24T12:00:00");
        assert_eq!(file_stamp(1_795_521_600), "20261124-120000");
    }

    #[test]
    fn startup_lists() {
        assert!(is_protected_startup("RtkAudUService", "C:\\Windows\\rtk.exe"));
        assert!(is_protected_startup("SecurityHealth", "x"));
        assert!(!is_protected_startup("Bintel", "C:\\apps\\bintel.exe"), "needs a word start");
        assert!(is_usually_safe_startup("Discord", "Update.exe --processStart Discord.exe"));
        assert!(is_usually_safe_startup(
            "x",
            "C:\\Program Files (x86)\\Battle.net\\Battle.net Launcher.exe"
        ));
        assert!(!is_usually_safe_startup("MyTool", "C:\\tools\\mytool.exe"));
        assert!(contains_word("ünïcode Intel", "intel", true));
    }

    #[test]
    fn startup_switch_bytes() {
        assert!(startup_enabled(None));
        assert!(startup_enabled(Some(&[2, 0, 0, 0])));
        assert!(!startup_enabled(Some(&[3, 0, 0, 0])));
        let bytes = startup_disabled_bytes(0x0102_0304_0506_0708);
        assert_eq!(bytes, vec![3, 0, 0, 0, 8, 7, 6, 5, 4, 3, 2, 1]);
        assert!(!startup_enabled(Some(&bytes)));
        assert_eq!(filetime_from_unix(0), 116_444_736_000_000_000);
    }

    #[test]
    fn registry_paths() {
        assert_eq!(split_reg_path("HKCU:\\Software\\X"), Some((Hive::CurrentUser, "Software\\X")));
        assert_eq!(split_reg_path("hklm:\\SYSTEM"), Some((Hive::LocalMachine, "SYSTEM")));
        assert_eq!(split_reg_path("HKCR:\\x"), None);
        assert_eq!(split_reg_path("HKU:\\S-1-5-20\\Software"), Some((Hive::Users, "S-1-5-20\\Software")));
        assert_eq!(split_reg_path("Software\\X"), None);
    }

    #[test]
    fn numbers() {
        assert_eq!(thousands(1840), "1,840");
        assert_eq!(thousands(12), "12");
        assert_eq!(thousands(1_234_567), "1,234,567");
        assert_eq!(gb(17_179_869_184), 16);
    }

    #[test]
    fn directx_settings_keep_other_entries() {
        assert_eq!(windowed_optimizations(None), None);
        assert_eq!(windowed_optimizations(Some("")), None);
        assert_eq!(windowed_optimizations(Some("SwapEffectUpgradeEnable=1;")), Some(true));
        assert_eq!(windowed_optimizations(Some("AutoHDREnable=1;SwapEffectUpgradeEnable=0;")), Some(false));
        assert_eq!(variable_refresh(Some("SwapEffectUpgradeEnable=1;VRROptimizeEnable=1;")), Some(true));
        assert_eq!(variable_refresh(Some("VRROptimizeEnable=0;")), Some(false));
        assert_eq!(variable_refresh(Some("SwapEffectUpgradeEnable=1;")), None);
        assert_eq!(with_directx_setting(None, "SwapEffectUpgradeEnable", "1"), "SwapEffectUpgradeEnable=1;");
        assert_eq!(
            with_directx_setting(Some("AutoHDREnable=1;SwapEffectUpgradeEnable=0;VRROptimizeEnable=0"), "SwapEffectUpgradeEnable", "1"),
            "AutoHDREnable=1;SwapEffectUpgradeEnable=1;VRROptimizeEnable=0;"
        );
        // A value written twice by something else ends up once.
        assert_eq!(
            with_directx_setting(Some("swapeffectupgradeenable=0;X=2;SwapEffectUpgradeEnable=0;"), "SwapEffectUpgradeEnable", "1"),
            "SwapEffectUpgradeEnable=1;X=2;"
        );
    }

    #[test]
    fn compatibility_flags_add_only_ours_and_undo_takes_only_ours() {
        // A new line gets Windows' own "~" in front.
        assert_eq!(with_layer_flags(None, &[LAYER_FULLSCREEN_OFF]), ("~ DISABLEDXMAXIMIZEDWINDOWEDMODE".to_string(), vec![LAYER_FULLSCREEN_OFF.to_string()]));
        // Other flags stay, in their place, and nothing is added twice.
        let (line, added) = with_layer_flags(Some("~ RUNASADMIN WIN7RTM"), &[LAYER_FULLSCREEN_OFF, LAYER_DPI_APP]);
        assert_eq!(line, "~ RUNASADMIN WIN7RTM DISABLEDXMAXIMIZEDWINDOWEDMODE HIGHDPIAWARE");
        assert_eq!(added.len(), 2);
        let (same, none) = with_layer_flags(Some("~ HIGHDPIAWARE"), &[LAYER_DPI_APP]);
        assert_eq!(same, "~ HIGHDPIAWARE");
        assert!(none.is_empty(), "already on");
        // Your own DPI answer is kept.
        let (kept, dpi) = with_layer_flags(Some("~ GDIDPISCALING DPIUNAWARE"), &[LAYER_DPI_APP]);
        assert_eq!(kept, "~ GDIDPISCALING DPIUNAWARE");
        assert!(dpi.is_empty());
        // Only TweakHawk's flags are ever added, whatever is asked.
        assert!(with_layer_flags(None, &["RUNASADMIN"]).1.is_empty());

        // Undo: ours come off, yours and ones added since stay.
        assert_eq!(layers_undo(Some("~ RUNASADMIN DISABLEDXMAXIMIZEDWINDOWEDMODE WIN8RTM"), Some("~ RUNASADMIN")).as_deref(), Some("~ RUNASADMIN WIN8RTM"));
        assert_eq!(layers_undo(Some("~ DISABLEDXMAXIMIZEDWINDOWEDMODE HIGHDPIAWARE"), None), None, "nothing left: delete");
        // A flag that was there before TweakHawk stays.
        assert_eq!(layers_undo(Some("~ HIGHDPIAWARE DISABLEDXMAXIMIZEDWINDOWEDMODE"), Some("~ HIGHDPIAWARE")).as_deref(), Some("~ HIGHDPIAWARE"));
        // The saved text is never written back, whatever it says.
        assert_eq!(layers_undo(Some("~ DISABLEDXMAXIMIZEDWINDOWEDMODE"), Some("~ RUNASADMIN")), None);
        assert_eq!(layers_undo(None, Some("~ RUNASADMIN")), None);
        assert_eq!(layer_flags_added(Some("~ X HIGHDPIAWARE"), Some("~ X")), vec!["HIGHDPIAWARE".to_string()]);
    }

    #[test]
    fn cim_dates_with_odd_letters_dont_panic() {
        assert_eq!(parse_cim_date("1234567\u{e9}00000"), None);
        assert_eq!(parse_cim_date("\u{e9}"), None);
        assert_eq!(parse_cim_date("20240115000000.000000-000"), Some((2024, 1, 15)));
    }

    #[test]
    fn usually_safe_startup_matches_whole_word_starts_only() {
        for (name, command) in [
            ("Patriot Viper RGB", r"C:\Program Files\Patriot\viper.exe"),
            ("Ledger Live", r"C:\Program Files\Ledger Live\Ledger Live.exe"),
            ("Knowledge Base Agent", r"C:\kb\agent.exe"),
        ] {
            assert!(!is_usually_safe_startup(name, command), "{name}");
        }
        assert!(is_usually_safe_startup("RiotClient", r"C:\Riot Games\RiotClientServices.exe"));
        assert!(is_usually_safe_startup(
            "MicrosoftEdgeAutoLaunch_1",
            r#""C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe" --no-startup-window"#
        ));
        assert!(is_usually_safe_startup("Discord", r"C:\Users\a\AppData\Local\Discord\Update.exe"));
    }

    #[test]
    fn usually_safe_startup_needs_the_whole_word() {
        for (name, command) in [
            ("ZoomIt", r"C:\Tools\ZoomIt64.exe"),
            ("OriginLab Pro", r"C:\Program Files\OriginLab\OriginPro\Origin64.exe"),
            ("Epicor Client", r"C:\Epicor\Client\Epicor.exe"),
            ("Edgecast Agent", r"C:\Program Files\Edgecast\agent.exe"),
            ("Steam Deck Tools", r"C:\Program Files\SteamDeckTools\PowerControl.exe"),
            ("Teamspeak 3", r"C:\Program Files\TeamSpeak 3 Client\ts3client_win64.exe"),
        ] {
            assert!(!is_usually_safe_startup(name, command), "{name}");
        }
        for (name, command) in [
            ("Steam", r#""C:\Program Files (x86)\Steam\steam.exe" -silent"#),
            ("EpicGamesLauncher", r"C:\Program Files (x86)\Epic Games\Launcher\Portal\Binaries\Win64\EpicGamesLauncher.exe"),
            ("Zoom", r"C:\Users\a\AppData\Roaming\Zoom\bin\Zoom.exe"),
            ("com.squirrel.Teams.Teams", r"C:\Users\a\AppData\Local\Microsoft\Teams\Update.exe"),
            ("GoogleDriveFS", r"C:\Program Files\Google\Drive File Stream\GoogleDriveFS.exe"),
            ("EADesktop", r"C:\Program Files\Electronic Arts\EA Desktop\EADesktop.exe"),
            ("Origin", r"C:\Program Files (x86)\Origin\Origin.exe"),
        ] {
            assert!(is_usually_safe_startup(name, command), "{name}");
        }
        assert!(contains_whole_word("ünïcode Zoom", "zoom"));
        assert!(!contains_whole_word("x", ""));
    }

    #[test]
    fn security_suites_are_protected_at_startup() {
        for (name, command) in [
            ("Trend Micro Client", r"C:\Program Files\Trend Micro\uiTray.exe"),
            ("F-Secure", r"C:\Program Files\F-Secure\fshoster.exe"),
            ("G DATA AntiVirus", r"C:\Program Files\G DATA\AVKTray.exe"),
            ("Emsisoft", r"C:\Program Files\Emsisoft Anti-Malware\a2guard.exe"),
            ("COMODO Internet Security", r"C:\Program Files\COMODO\cistray.exe"),
            ("Xcitium", r"C:\Program Files\Xcitium\tray.exe"),
            ("ZoneAlarm", r"C:\Program Files\CheckPoint\ZoneAlarm\zatray.exe"),
            ("CrowdStrike", r"C:\Program Files\CrowdStrike\CSFalconService.exe"),
            ("SentinelOne", r"C:\Program Files\SentinelOne\Sentinel Agent\SentinelUI.exe"),
            ("Sophos", r"C:\Program Files\Sophos\tray.exe"),
        ] {
            assert!(is_protected_startup(name, command), "{name}");
        }
    }
}
